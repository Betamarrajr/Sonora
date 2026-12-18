//! Istanza di un plug-in VST3: parte "interfaccia" (controller, editor, stato)
//! e parte "audio" (`Vst3Processor`, eseguita nel thread audio).

use std::ffi::c_void;
use std::sync::atomic::AtomicI32;
use std::sync::{Arc, Mutex};

use engine::{MidiEvent, MidiMsg, PluginProcessor, Transport};
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{ComPtr, ComWrapper};

use crate::com::*;
use crate::module::{Module, hex_to_tuid, load_module};

/// Oggetti COM condivisi tra lato interfaccia e lato audio. Vengono rilasciati
/// (setActive(false), disconnessione, terminate) quando entrambi i lati li lasciano.
struct Core {
    component: ComPtr<IComponent>,
    controller: Option<ComPtr<IEditController>>,
    separate_controller: bool,
    connection: Option<(ComPtr<IConnectionPoint>, ComPtr<IConnectionPoint>)>,
    handler: ComWrapper<ComponentHandler>,
    _module: Arc<Module>,
}

unsafe impl Send for Core {}
unsafe impl Sync for Core {}

impl Drop for Core {
    fn drop(&mut self) {
        unsafe {
            self.component.setActive(0);
            if let Some((a, b)) = &self.connection {
                a.disconnect(b.as_ptr());
                b.disconnect(a.as_ptr());
            }
            if let Some(c) = &self.controller {
                c.setComponentHandler(std::ptr::null_mut());
                if self.separate_controller {
                    c.terminate();
                }
            }
            self.component.terminate();
        }
    }
}

pub struct LoadOptions<'a> {
    pub path: &'a str,
    pub class_id: &'a str,
    pub sample_rate: f64,
    pub max_block: usize,
    pub offline: bool,
    pub state: Option<&'a [u8]>,
    pub controller_state: Option<&'a [u8]>,
    /// Attiva anche le uscite supplementari (strumenti multi-uscita).
    pub multi_out: bool,
}

/// Parametro di un plug-in (per automazione e Smart Controls).
#[derive(Clone, Debug)]
pub struct ParamInfo {
    pub id: u32,
    pub title: String,
    pub units: String,
    pub default: f64,
    pub steps: i32,
    pub automatable: bool,
}

/// Lato interfaccia del plug-in.
pub struct Vst3Instance {
    core: Arc<Core>,
    pub editor: Option<crate::editor::Editor>,
    pub name: String,
}

/// Lato audio del plug-in.
pub struct Vst3Processor {
    core: Arc<Core>,
    processor: ComPtr<IAudioProcessor>,
    events: ComWrapper<EventList>,
    params: ComWrapper<ParameterChanges>,
    ui_params: Arc<Mutex<Vec<(u32, f64)>>>,
    midi_map: Vec<Option<u32>>,
    in_bufs: Vec<Vec<Vec<f32>>>,
    out_bufs: Vec<Vec<Vec<f32>>>,
    in_ptrs: Vec<Vec<*mut f32>>,
    out_ptrs: Vec<Vec<*mut f32>>,
    in_buses: Vec<AudioBusBuffers>,
    out_buses: Vec<AudioBusBuffers>,
    max_block: usize,
    sample_rate: f64,
    process_mode: i32,
    started: bool,
    continuous: i64,
    /// Valori di automazione da inviare al prossimo blocco.
    auto: Vec<(u32, f64)>,
    /// Bus di uscita attivi oltre al principale.
    extra_outs: usize,
}

unsafe impl Send for Vst3Processor {}

fn read_state(stream: &ComWrapper<MemoryStream>) -> Vec<u8> {
    stream.data.borrow().clone()
}

fn channel_count(arr: SpeakerArrangement) -> usize {
    (arr as u64).count_ones() as usize
}

impl Vst3Instance {
    /// Crea e attiva il plug-in. Va chiamata dal thread dell'interfaccia.
    pub fn load(o: &LoadOptions) -> Result<(Vst3Instance, Vst3Processor), String> {
        let module = load_module(std::path::Path::new(o.path))?;
        let cid = hex_to_tuid(o.class_id).ok_or(engine::lang::tx("class id non valido", "invalid class id"))?;
        unsafe {
            // Componente.
            let mut obj: *mut c_void = std::ptr::null_mut();
            let iid = tuid_from_guid(<IComponent as vst3::Interface>::IID);
            if module.factory.createInstance(cid.as_ptr(), iid.as_ptr(), &mut obj) != kResultOk || obj.is_null() {
                return Err(engine::lang::tx("il plug-in non ha creato il componente", "the plug-in did not create its component").into());
            }
            let component = ComPtr::from_raw(obj as *mut IComponent).ok_or(engine::lang::tx("componente nullo", "null component"))?;
            if component.initialize(host_context()) != kResultOk {
                return Err(engine::lang::tx("inizializzazione del componente fallita", "component initialization failed").into());
            }

            // Controller: nello stesso oggetto o in una classe separata.
            let mut separate = false;
            let controller = match component.cast::<IEditController>() {
                Some(c) => Some(c),
                None => {
                    let mut ccid: TUID = [0; 16];
                    if component.getControllerClassId(&mut ccid) == kResultOk {
                        let mut obj: *mut c_void = std::ptr::null_mut();
                        let iid = tuid_from_guid(<IEditController as vst3::Interface>::IID);
                        if module.factory.createInstance(ccid.as_ptr(), iid.as_ptr(), &mut obj) == kResultOk && !obj.is_null() {
                            let c = ComPtr::from_raw(obj as *mut IEditController);
                            if let Some(c) = &c {
                                c.initialize(host_context());
                                separate = true;
                            }
                            c
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
            };

            // Collegamento componente ↔ controller.
            let mut connection = None;
            if separate {
                if let (Some(a), Some(b)) = (component.cast::<IConnectionPoint>(), controller.as_ref().and_then(|c| c.cast::<IConnectionPoint>())) {
                    a.connect(b.as_ptr());
                    b.connect(a.as_ptr());
                    connection = Some((a, b));
                }
            }

            let handler = ComWrapper::new(ComponentHandler { queue: Arc::new(Mutex::new(Vec::new())), restart_flags: AtomicI32::new(0), ui_edits: Arc::new(Mutex::new(Vec::new())), touched: Arc::new(Mutex::new(Vec::new())) });
            if let Some(c) = &controller {
                c.setComponentHandler(handler.as_com_ref::<IComponentHandler>().unwrap().as_ptr());
            }

            // Stato salvato, oppure sincronizza il controller con lo stato iniziale.
            if let Some(st) = o.state {
                let s = ComWrapper::new(MemoryStream::from_bytes(st));
                component.setState(s.as_com_ref::<IBStream>().unwrap().as_ptr());
                if let Some(c) = &controller {
                    s.rewind();
                    c.setComponentState(s.as_com_ref::<IBStream>().unwrap().as_ptr());
                    if let Some(cs) = o.controller_state {
                        let s2 = ComWrapper::new(MemoryStream::from_bytes(cs));
                        c.setState(s2.as_com_ref::<IBStream>().unwrap().as_ptr());
                    }
                }
            } else if let Some(c) = &controller {
                let s = ComWrapper::new(MemoryStream::default());
                if component.getState(s.as_com_ref::<IBStream>().unwrap().as_ptr()) == kResultOk {
                    s.rewind();
                    c.setComponentState(s.as_com_ref::<IBStream>().unwrap().as_ptr());
                }
            }

            let processor = component.cast::<IAudioProcessor>().ok_or(engine::lang::tx("il plug-in non elabora audio", "the plug-in does not process audio"))?;

            // Bus: attiva quelli principali e chiede lo stereo.
            let n_ain = component.getBusCount(MediaTypes_::kAudio as i32, BusDirections_::kInput as i32).max(0) as usize;
            let n_aout = component.getBusCount(MediaTypes_::kAudio as i32, BusDirections_::kOutput as i32).max(0) as usize;
            let n_ein = component.getBusCount(MediaTypes_::kEvent as i32, BusDirections_::kInput as i32).max(0) as usize;
            if n_aout == 0 {
                return Err(engine::lang::tx("il plug-in non ha uscite audio", "the plug-in has no audio outputs").into());
            }
            if n_ein > 0 {
                component.activateBus(MediaTypes_::kEvent as i32, BusDirections_::kInput as i32, 0, 1);
            }
            // Tutte le uscite: le principali e quelle supplementari degli strumenti multi-uscita.
            for i in 0..n_aout {
                if i == 0 || o.multi_out {
                    component.activateBus(MediaTypes_::kAudio as i32, BusDirections_::kOutput as i32, i as i32, 1);
                }
            }
            if n_ain > 0 {
                component.activateBus(MediaTypes_::kAudio as i32, BusDirections_::kInput as i32, 0, 1);
            }
            let arrangement = |dir: i32, n: usize| -> Vec<SpeakerArrangement> {
                (0..n)
                    .map(|i| {
                        if i == 0 {
                            SpeakerArr::kStereo
                        } else {
                            let mut a: SpeakerArrangement = 0;
                            processor.getBusArrangement(dir, i as i32, &mut a);
                            a
                        }
                    })
                    .collect()
            };
            let mut ins = arrangement(BusDirections_::kInput as i32, n_ain);
            let mut outs = arrangement(BusDirections_::kOutput as i32, n_aout);
            processor.setBusArrangements(ins.as_mut_ptr(), n_ain as i32, outs.as_mut_ptr(), n_aout as i32);
            let counts = |dir: i32, n: usize| -> Vec<usize> {
                (0..n)
                    .map(|i| {
                        let mut a: SpeakerArrangement = 0;
                        if processor.getBusArrangement(dir, i as i32, &mut a) == kResultOk { channel_count(a) } else { 2 }
                    })
                    .collect()
            };
            let in_counts = counts(BusDirections_::kInput as i32, n_ain);
            let out_counts = counts(BusDirections_::kOutput as i32, n_aout);

            let mode = if o.offline { ProcessModes_::kOffline } else { ProcessModes_::kRealtime } as i32;
            let mut setup = ProcessSetup { processMode: mode, symbolicSampleSize: SymbolicSampleSizes_::kSample32 as i32, maxSamplesPerBlock: o.max_block as i32, sampleRate: o.sample_rate };
            if processor.setupProcessing(&mut setup) != kResultOk {
                return Err(engine::lang::tx("il plug-in non accetta la configurazione audio", "the plug-in rejected the audio setup").into());
            }
            if component.setActive(1) != kResultOk {
                return Err(engine::lang::tx("attivazione del plug-in fallita", "plug-in activation failed").into());
            }

            // Mappatura MIDI CC → parametri (es. sustain, modulazione, pitch bend).
            // 16 canali × (128 CC + aftertouch 128, pitch bend 129, program change 130).
            let mut midi_map = vec![None; 16 * MIDI_MAP_W];
            if let Some(mm) = controller.as_ref().and_then(|c| c.cast::<IMidiMapping>()).or_else(|| component.cast::<IMidiMapping>()) {
                for ch in 0..16usize {
                    for cc in 0..MIDI_MAP_W {
                        let mut id: ParamID = 0;
                        if mm.getMidiControllerAssignment(0, ch as i16, cc as i16, &mut id) == kResultTrue {
                            midi_map[ch * MIDI_MAP_W + cc] = Some(id);
                        }
                    }
                }
            }

            let mut name_info: PClassInfo = std::mem::zeroed();
            let mut name = String::new();
            for i in 0..module.factory.countClasses() {
                if module.factory.getClassInfo(i, &mut name_info) == kResultOk && name_info.cid == cid {
                    name = c_buf_to_string(&name_info.name);
                }
            }

            let ui_params = handler.queue.clone();
            let core = Arc::new(Core { component, controller, separate_controller: separate, connection, handler, _module: module });

            let mk = |counts: &[usize]| -> Vec<Vec<Vec<f32>>> { counts.iter().map(|&c| (0..c).map(|_| vec![0.0; o.max_block]).collect()).collect() };
            let mut p = Vst3Processor {
                core: core.clone(),
                processor,
                events: ComWrapper::new(EventList::new()),
                params: ComWrapper::new(ParameterChanges::new(64)),
                ui_params,
                midi_map,
                in_bufs: mk(&in_counts),
                out_bufs: mk(&out_counts),
                in_ptrs: Vec::new(),
                out_ptrs: Vec::new(),
                in_buses: Vec::new(),
                out_buses: Vec::new(),
                max_block: o.max_block,
                sample_rate: o.sample_rate,
                process_mode: mode,
                started: false,
                continuous: 0,
                auto: Vec::with_capacity(64),
                extra_outs: if o.multi_out { n_aout.saturating_sub(1) } else { 0 },
            };
            p.build_bus_pointers();
            Ok((Vst3Instance { core, editor: None, name }, p))
        }
    }

    /// Stato corrente (componente, controller) da salvare nel progetto.
    pub fn get_state(&self) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        unsafe {
            let s = ComWrapper::new(MemoryStream::default());
            let comp = (self.core.component.getState(s.as_com_ref::<IBStream>().unwrap().as_ptr()) == kResultOk).then(|| read_state(&s));
            let ctrl = self.core.controller.as_ref().and_then(|c| {
                let s = ComWrapper::new(MemoryStream::default());
                (c.getState(s.as_com_ref::<IBStream>().unwrap().as_ptr()) == kResultOk).then(|| read_state(&s)).filter(|v| !v.is_empty())
            });
            (comp, ctrl)
        }
    }

    pub fn controller(&self) -> Option<&ComPtr<IEditController>> {
        self.core.controller.as_ref()
    }

    /// Imposta un parametro come se fosse mosso dall'interfaccia del plug-in.
    pub fn set_parameter(&self, id: u32, value: f64) {
        unsafe {
            if let Some(c) = &self.core.controller {
                c.setParamNormalized(id, value);
            }
            self.core.handler.performEdit(id, value);
        }
    }

    /// Elenco dei parametri del plug-in.
    pub fn params(&self) -> Vec<ParamInfo> {
        let Some(c) = self.core.controller.as_ref() else { return Vec::new() };
        let mut v = Vec::new();
        unsafe {
            for i in 0..c.getParameterCount() {
                let mut info: ParameterInfo = std::mem::zeroed();
                if c.getParameterInfo(i, &mut info) != kResultOk {
                    continue;
                }
                let flags = info.flags;
                if flags & ParameterInfo_::ParameterFlags_::kIsHidden as i32 != 0 {
                    continue;
                }
                v.push(ParamInfo {
                    id: info.id,
                    title: string128(&info.title),
                    units: string128(&info.units),
                    default: info.defaultNormalizedValue,
                    steps: info.stepCount,
                    automatable: flags & ParameterInfo_::ParameterFlags_::kCanAutomate as i32 != 0,
                });
            }
        }
        v
    }

    /// Valore normalizzato corrente di un parametro.
    pub fn param_value(&self, id: u32) -> f64 {
        self.core.controller.as_ref().map(|c| unsafe { c.getParamNormalized(id) }).unwrap_or(0.0)
    }

    /// Testo del valore (es. "-6.0 dB").
    pub fn param_text(&self, id: u32, value: f64) -> String {
        let Some(c) = self.core.controller.as_ref() else { return String::new() };
        let mut s: String128 = [0; 128];
        unsafe {
            if c.getParamStringByValue(id, value, &mut s) == kResultOk {
                return string128(&s);
            }
        }
        format!("{:.2}", value)
    }

    /// Aggiorna l'interfaccia del plug-in (lettura dell'automazione) senza registrare una modifica.
    pub fn show_value(&self, id: u32, value: f64) {
        if let Some(c) = &self.core.controller {
            unsafe {
                c.setParamNormalized(id, value);
            }
        }
    }

    /// Modifiche fatte nell'interfaccia del plug-in dall'ultima chiamata.
    pub fn take_edits(&self) -> Vec<(u32, f64)> {
        self.core.handler.ui_edits.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
    }

    /// Parametri che l'utente sta muovendo adesso.
    pub fn touched(&self) -> Vec<u32> {
        self.core.handler.touched.lock().map(|t| t.clone()).unwrap_or_default()
    }

    /// Numero di coppie stereo di uscita supplementari.
    pub fn output_buses(&self) -> usize {
        unsafe { self.core.component.getBusCount(MediaTypes_::kAudio as i32, BusDirections_::kOutput as i32).max(1) as usize - 1 }
    }

    pub fn parameter_count(&self) -> i32 {
        self.core.controller.as_ref().map(|c| unsafe { c.getParameterCount() }).unwrap_or(0)
    }

    pub fn open_editor(&mut self, title: &str) -> Result<(), String> {
        if self.editor.as_ref().is_some_and(|e| e.is_open()) {
            if let Some(e) = &self.editor {
                e.focus();
            }
            return Ok(());
        }
        let c = self.core.controller.as_ref().ok_or(engine::lang::tx("il plug-in non ha un'interfaccia", "the plug-in has no editor"))?;
        self.editor = Some(crate::editor::Editor::open(c, title)?);
        Ok(())
    }

    pub fn editor_open(&self) -> bool {
        self.editor.as_ref().is_some_and(|e| e.is_open())
    }

    /// Da chiamare a ogni fotogramma: chiude l'editor se l'utente ha chiuso la finestra.
    pub fn poll(&mut self) {
        if self.editor.as_ref().is_some_and(|e| !e.is_open()) {
            self.editor = None;
        }
    }

    pub fn close_editor(&mut self) {
        self.editor = None;
    }
}

impl Drop for Vst3Instance {
    fn drop(&mut self) {
        self.editor = None;
    }
}

fn string128(s: &[u16]) -> String {
    let end = s.iter().position(|c| *c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..end])
}

/// Voci della mappatura MIDI per canale.
const MIDI_MAP_W: usize = 131;

pub fn tuid_from_guid(g: [u8; 16]) -> TUID {
    let mut t: TUID = [0; 16];
    for (d, s) in t.iter_mut().zip(g.iter()) {
        *d = *s as _;
    }
    t
}

impl Vst3Processor {
    fn build_bus_pointers(&mut self) {
        self.in_ptrs = self.in_bufs.iter_mut().map(|b| b.iter_mut().map(|c| c.as_mut_ptr()).collect()).collect();
        self.out_ptrs = self.out_bufs.iter_mut().map(|b| b.iter_mut().map(|c| c.as_mut_ptr()).collect()).collect();
        let mk = |ptrs: &mut Vec<Vec<*mut f32>>| -> Vec<AudioBusBuffers> {
            ptrs.iter_mut().map(|p| AudioBusBuffers { numChannels: p.len() as i32, silenceFlags: 0, __field0: AudioBusBuffers__type0 { channelBuffers32: p.as_mut_ptr() } }).collect()
        };
        self.in_buses = mk(&mut self.in_ptrs);
        self.out_buses = mk(&mut self.out_ptrs);
    }

    /// Parametro collegato a un controller sul canale `ch` (o, se manca, sul canale 1).
    fn mapped(&self, ch: u8, cc: usize) -> Option<u32> {
        self.midi_map.get(ch as usize * MIDI_MAP_W + cc).copied().flatten().or_else(|| self.midi_map.get(cc).copied().flatten())
    }

    fn fill_events(&mut self, events: &[MidiEvent], ppq: f64) {
        let list = unsafe { &mut *self.events.events.get() };
        list.clear();
        for e in events {
            let ch = e.channel & 15;
            let mut ev: Event = unsafe { std::mem::zeroed() };
            ev.busIndex = 0;
            ev.sampleOffset = e.frame as i32;
            ev.ppqPosition = ppq;
            ev.flags = Event_::EventFlags_::kIsLive as u16;
            match e.msg {
                MidiMsg::NoteOn { pitch, velocity } => {
                    ev.r#type = Event_::EventTypes_::kNoteOnEvent as u16;
                    ev.__field0.noteOn = NoteOnEvent { channel: ch as i16, pitch: pitch as i16, tuning: 0.0, velocity: velocity as f32 / 127.0, length: 0, noteId: -1 };
                }
                MidiMsg::NoteOff { pitch, velocity } => {
                    ev.r#type = Event_::EventTypes_::kNoteOffEvent as u16;
                    ev.__field0.noteOff = NoteOffEvent { channel: ch as i16, pitch: pitch as i16, velocity: velocity as f32 / 127.0, noteId: -1, tuning: 0.0 };
                }
                MidiMsg::PolyAftertouch { pitch, value } => {
                    ev.r#type = Event_::EventTypes_::kPolyPressureEvent as u16;
                    ev.__field0.polyPressure = PolyPressureEvent { channel: ch as i16, pitch: pitch as i16, pressure: value as f32 / 127.0, noteId: -1 };
                }
                MidiMsg::Cc { cc, value } => {
                    if let Some(id) = self.mapped(ch, cc as usize) {
                        self.params.add(id, e.frame as i32, value as f64 / 127.0);
                    }
                    continue;
                }
                MidiMsg::Aftertouch(v) => {
                    if let Some(id) = self.mapped(ch, 128) {
                        self.params.add(id, e.frame as i32, v as f64 / 127.0);
                    }
                    continue;
                }
                MidiMsg::PitchBend(v) => {
                    if let Some(id) = self.mapped(ch, 129) {
                        self.params.add(id, e.frame as i32, v as f64 / 16383.0);
                    }
                    continue;
                }
                MidiMsg::Program(v) => {
                    if let Some(id) = self.mapped(ch, 130) {
                        self.params.add(id, e.frame as i32, v as f64 / 127.0);
                    }
                    continue;
                }
            }
            if list.len() < list.capacity() {
                list.push(ev);
            }
        }
    }
}

impl PluginProcessor for Vst3Processor {
    fn set_param(&mut self, id: u32, value: f64) {
        if let Some(e) = self.auto.iter_mut().find(|e| e.0 == id) {
            e.1 = value;
        } else if self.auto.len() < self.auto.capacity() {
            self.auto.push((id, value));
        }
    }

    fn latency(&self) -> u32 {
        unsafe { self.processor.getLatencySamples() }
    }

    fn aux_outputs(&self) -> usize {
        self.extra_outs
    }

    fn aux_output(&self, pair: usize) -> Option<(&[f32], &[f32])> {
        let bus = self.out_bufs.get(pair + 1)?;
        let l = bus.first()?;
        let r = bus.get(1).unwrap_or(l);
        Some((&l[..], &r[..]))
    }

    fn process(&mut self, events: &[MidiEvent], t: &Transport, left: &mut [f32], right: &mut [f32]) {
        let n = left.len().min(right.len()).min(self.max_block);
        if n == 0 {
            return;
        }
        unsafe {
            if !self.started {
                self.processor.setProcessing(1);
                self.started = true;
            }
        }
        self.params.clear();
        if let Ok(mut q) = self.ui_params.try_lock() {
            for (id, v) in q.drain(..) {
                self.params.add(id, 0, v);
            }
        }
        for (id, v) in self.auto.drain(..) {
            self.params.add(id, 0, v);
        }
        self.fill_events(events, t.ppq_position);

        // Ingresso: audio della traccia sul primo bus, silenzio sugli altri.
        for (bi, bus) in self.in_bufs.iter_mut().enumerate() {
            for (ci, ch) in bus.iter_mut().enumerate() {
                let src: Option<&[f32]> = match (bi, ci) {
                    (0, 0) => Some(&left[..n]),
                    (0, 1) => Some(&right[..n]),
                    _ => None,
                };
                match src {
                    Some(s) => ch[..n].copy_from_slice(s),
                    None => ch[..n].iter_mut().for_each(|v| *v = 0.0),
                }
            }
        }
        for bus in self.out_bufs.iter_mut() {
            for ch in bus.iter_mut() {
                ch[..n].iter_mut().for_each(|v| *v = 0.0);
            }
        }

        let mut state = ProcessContext_::StatesAndFlags_::kTempoValid
            | ProcessContext_::StatesAndFlags_::kTimeSigValid
            | ProcessContext_::StatesAndFlags_::kProjectTimeMusicValid
            | ProcessContext_::StatesAndFlags_::kBarPositionValid
            | ProcessContext_::StatesAndFlags_::kContTimeValid;
        if t.playing {
            state |= ProcessContext_::StatesAndFlags_::kPlaying;
        }
        let mut ctx: ProcessContext = unsafe { std::mem::zeroed() };
        ctx.state = state as u32;
        ctx.sampleRate = self.sample_rate;
        ctx.projectTimeSamples = (t.ppq_position * 60.0 / t.bpm.max(1.0) * self.sample_rate) as i64;
        ctx.continousTimeSamples = self.continuous;
        ctx.projectTimeMusic = t.ppq_position;
        ctx.barPositionMusic = t.bar_start_ppq;
        if let Some((a, b)) = t.cycle {
            ctx.state |= (ProcessContext_::StatesAndFlags_::kCycleValid | ProcessContext_::StatesAndFlags_::kCycleActive) as u32;
            ctx.cycleStartMusic = a;
            ctx.cycleEndMusic = b;
        }
        ctx.tempo = t.bpm;
        ctx.timeSigNumerator = t.beats_per_bar as i32;
        ctx.timeSigDenominator = t.beat_unit.max(1) as i32;

        let mut data = ProcessData {
            processMode: self.process_mode,
            symbolicSampleSize: SymbolicSampleSizes_::kSample32 as i32,
            numSamples: n as i32,
            numInputs: self.in_buses.len() as i32,
            numOutputs: self.out_buses.len() as i32,
            inputs: if self.in_buses.is_empty() { std::ptr::null_mut() } else { self.in_buses.as_mut_ptr() },
            outputs: self.out_buses.as_mut_ptr(),
            inputParameterChanges: self.params.as_com_ref::<IParameterChanges>().unwrap().as_ptr(),
            outputParameterChanges: std::ptr::null_mut(),
            inputEvents: self.events.as_com_ref::<IEventList>().unwrap().as_ptr(),
            outputEvents: std::ptr::null_mut(),
            processContext: &mut ctx,
        };
        for b in self.out_buses.iter_mut() {
            b.silenceFlags = 0;
        }
        unsafe { self.processor.process(&mut data) };
        self.continuous += n as i64;

        // Uscita principale (bus 0): stereo, o mono duplicato.
        let main = &self.out_bufs[0];
        match main.len() {
            0 => {}
            1 => {
                left[..n].copy_from_slice(&main[0][..n]);
                right[..n].copy_from_slice(&main[0][..n]);
            }
            _ => {
                left[..n].copy_from_slice(&main[0][..n]);
                right[..n].copy_from_slice(&main[1][..n]);
            }
        }
    }
}

impl Drop for Vst3Processor {
    fn drop(&mut self) {
        if self.started {
            unsafe { self.processor.setProcessing(0) };
        }
        let _ = &self.core;
    }
}
