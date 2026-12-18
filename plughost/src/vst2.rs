//! Host VST2: interfaccia binaria (AEffect) scritta a mano, senza SDK.

use std::cell::UnsafeCell;
use std::collections::HashMap;
use std::ffi::{CStr, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use engine::{MidiEvent, MidiMsg, PluginProcessor, Transport};
use vst3host::window::HostWindow;
use vst3host::{ParamInfo, PluginInfo};

use crate::PluginInstance;

const MAGIC: i32 = i32::from_be_bytes(*b"VstP");

type Dispatcher = unsafe extern "C" fn(*mut AEffect, i32, i32, isize, *mut c_void, f32) -> isize;
type ProcessFn = unsafe extern "C" fn(*mut AEffect, *const *const f32, *mut *mut f32, i32);
type SetParam = unsafe extern "C" fn(*mut AEffect, i32, f32);
type GetParam = unsafe extern "C" fn(*mut AEffect, i32) -> f32;
type HostCb = unsafe extern "C" fn(*mut AEffect, i32, i32, isize, *mut c_void, f32) -> isize;
type Entry = unsafe extern "C" fn(HostCb) -> *mut AEffect;

#[repr(C)]
pub struct AEffect {
    pub magic: i32,
    pub dispatcher: Option<Dispatcher>,
    pub process: *const c_void,
    pub set_parameter: Option<SetParam>,
    pub get_parameter: Option<GetParam>,
    pub num_programs: i32,
    pub num_params: i32,
    pub num_inputs: i32,
    pub num_outputs: i32,
    pub flags: i32,
    pub reserved1: isize,
    pub reserved2: isize,
    pub initial_delay: i32,
    pub real_qualities: i32,
    pub off_qualities: i32,
    pub io_ratio: f32,
    pub object: *mut c_void,
    pub user: *mut c_void,
    pub unique_id: i32,
    pub version: i32,
    pub process_replacing: Option<ProcessFn>,
    pub process_double_replacing: *const c_void,
    pub future: [u8; 56],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VstMidiEvent {
    pub kind: i32,
    pub byte_size: i32,
    pub delta_frames: i32,
    pub flags: i32,
    pub note_length: i32,
    pub note_offset: i32,
    pub midi_data: [u8; 4],
    pub detune: i8,
    pub note_off_velocity: u8,
    pub reserved1: u8,
    pub reserved2: u8,
}

const MAX_EVENTS: usize = 512;

#[repr(C)]
pub struct VstEvents {
    pub num_events: i32,
    pub reserved: isize,
    pub events: [*mut VstMidiEvent; MAX_EVENTS],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VstTimeInfo {
    pub sample_pos: f64,
    pub sample_rate: f64,
    pub nano_seconds: f64,
    pub ppq_pos: f64,
    pub tempo: f64,
    pub bar_start_pos: f64,
    pub cycle_start_pos: f64,
    pub cycle_end_pos: f64,
    pub time_sig_numerator: i32,
    pub time_sig_denominator: i32,
    pub smpte_offset: i32,
    pub smpte_frame_rate: i32,
    pub samples_to_next_clock: i32,
    pub flags: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ERect {
    top: i16,
    left: i16,
    bottom: i16,
    right: i16,
}

// Codici del dispatcher.
const EFF_OPEN: i32 = 0;
const EFF_CLOSE: i32 = 1;
const EFF_GET_PARAM_LABEL: i32 = 6;
const EFF_GET_PARAM_DISPLAY: i32 = 7;
const EFF_GET_PARAM_NAME: i32 = 8;
const EFF_SET_SAMPLE_RATE: i32 = 10;
const EFF_SET_BLOCK_SIZE: i32 = 11;
const EFF_MAINS_CHANGED: i32 = 12;
const EFF_EDIT_GET_RECT: i32 = 13;
const EFF_EDIT_OPEN: i32 = 14;
const EFF_EDIT_CLOSE: i32 = 15;
const EFF_EDIT_IDLE: i32 = 19;
const EFF_GET_CHUNK: i32 = 23;
const EFF_SET_CHUNK: i32 = 24;
const EFF_PROCESS_EVENTS: i32 = 25;
const EFF_GET_PLUG_CATEGORY: i32 = 35;
const EFF_GET_EFFECT_NAME: i32 = 45;
const EFF_GET_VENDOR_STRING: i32 = 47;
const EFF_GET_PRODUCT_STRING: i32 = 48;
const EFF_START_PROCESS: i32 = 71;
const EFF_STOP_PROCESS: i32 = 72;

const FLAG_HAS_EDITOR: i32 = 1;
const FLAG_CAN_REPLACING: i32 = 1 << 4;
const FLAG_PROGRAM_CHUNKS: i32 = 1 << 5;
const FLAG_IS_SYNTH: i32 = 1 << 8;

/// Dati dell'host per un'istanza (puntati da `AEffect::user`).
struct HostCtx {
    sample_rate: f64,
    block: usize,
    time: UnsafeCell<VstTimeInfo>,
    edits: Mutex<Vec<(u32, f64)>>,
    touched: Mutex<Vec<u32>>,
    /// Richiesta di ridimensionamento della finestra: (larghezza << 32) | altezza.
    resize: AtomicU64,
    io_changed: AtomicBool,
}

unsafe impl Sync for HostCtx {}

fn write_str(ptr: *mut c_void, s: &str, max: usize) {
    if ptr.is_null() {
        return;
    }
    let b = s.as_bytes();
    let n = b.len().min(max - 1);
    unsafe {
        std::ptr::copy_nonoverlapping(b.as_ptr(), ptr as *mut u8, n);
        *(ptr as *mut u8).add(n) = 0;
    }
}

unsafe extern "C" fn host_callback(effect: *mut AEffect, opcode: i32, index: i32, value: isize, ptr: *mut c_void, opt: f32) -> isize {
    let ctx: Option<&HostCtx> = if effect.is_null() { None } else { unsafe { ((*effect).user as *const HostCtx).as_ref() } };
    match opcode {
        // audioMasterAutomate: l'utente ha mosso un parametro nell'interfaccia del plug-in.
        0 => {
            if let Some(c) = ctx {
                if let Ok(mut q) = c.edits.lock() {
                    if q.len() < 4096 {
                        q.push((index as u32, opt as f64));
                    }
                }
            }
            0
        }
        1 => 2400,
        3 => 0,
        6 => 1,
        7 => ctx.map(|c| c.time.get() as isize).unwrap_or(0),
        13 => {
            if let Some(c) = ctx {
                c.io_changed.store(true, Ordering::Relaxed);
            }
            1
        }
        15 => {
            if let Some(c) = ctx {
                c.resize.store(((index as u64) << 32) | (value as u64 & 0xffff_ffff), Ordering::Relaxed);
            }
            1
        }
        16 => ctx.map(|c| c.sample_rate as isize).unwrap_or(44100),
        17 => ctx.map(|c| c.block as isize).unwrap_or(128),
        23 => 0,
        32 | 33 => {
            write_str(ptr, "Sonora", 64);
            1
        }
        34 => 1,
        37 => {
            if ptr.is_null() {
                return 0;
            }
            let s = unsafe { CStr::from_ptr(ptr as *const std::ffi::c_char) }.to_string_lossy();
            matches!(s.as_ref(), "sendVstEvents" | "sendVstMidiEvent" | "sendVstTimeInfo" | "receiveVstEvents" | "receiveVstMidiEvent" | "sizeWindow" | "supplyIdle") as isize
        }
        38 => 1,
        42 => 1,
        43 => {
            if let Some(c) = ctx {
                if let Ok(mut t) = c.touched.lock() {
                    if !t.contains(&(index as u32)) {
                        t.push(index as u32);
                    }
                }
            }
            1
        }
        44 => {
            if let Some(c) = ctx {
                if let Ok(mut t) = c.touched.lock() {
                    t.retain(|x| *x != index as u32);
                }
            }
            1
        }
        _ => 0,
    }
}

/// Librerie caricate: non vengono mai scaricate (molti plug-in non lo tollerano).
static LIBS: OnceLock<Mutex<HashMap<PathBuf, Arc<libloading::Library>>>> = OnceLock::new();

fn load_lib(path: &Path) -> Result<Arc<libloading::Library>, String> {
    let map = LIBS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(l) = map.lock().unwrap().get(path) {
        return Ok(l.clone());
    }
    let lib = unsafe { libloading::Library::new(path) }.map_err(|e| engine::tf!("impossibile caricare {}: {e}", "couldn't load {}: {e}", path.display()))?;
    let lib = Arc::new(lib);
    map.lock().unwrap().insert(path.to_path_buf(), lib.clone());
    Ok(lib)
}

fn entry(lib: &libloading::Library) -> Option<Entry> {
    unsafe {
        if let Ok(f) = lib.get::<Entry>(b"VSTPluginMain\0") {
            return Some(*f);
        }
        if let Ok(f) = lib.get::<Entry>(b"main\0") {
            return Some(*f);
        }
    }
    None
}

/// Oggetti condivisi dal lato interfaccia e dal lato audio.
struct Core {
    effect: *mut AEffect,
    ctx: Box<HostCtx>,
    _lib: Arc<libloading::Library>,
}

unsafe impl Send for Core {}
unsafe impl Sync for Core {}

impl Core {
    fn dispatch(&self, op: i32, index: i32, value: isize, ptr: *mut c_void, opt: f32) -> isize {
        unsafe {
            match (*self.effect).dispatcher {
                Some(d) => d(self.effect, op, index, value, ptr, opt),
                None => 0,
            }
        }
    }
    fn flags(&self) -> i32 {
        unsafe { (*self.effect).flags }
    }
    fn get_param(&self, i: i32) -> f32 {
        unsafe { (*self.effect).get_parameter.map(|f| f(self.effect, i)).unwrap_or(0.0) }
    }
    fn set_param(&self, i: i32, v: f32) {
        unsafe {
            if let Some(f) = (*self.effect).set_parameter {
                f(self.effect, i, v);
            }
        }
    }
    fn string(&self, op: i32, index: i32) -> String {
        let mut buf = [0u8; 256];
        self.dispatch(op, index, 0, buf.as_mut_ptr() as *mut c_void, 0.0);
        let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
        String::from_utf8_lossy(&buf[..end]).trim().to_string()
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.dispatch(EFF_STOP_PROCESS, 0, 0, std::ptr::null_mut(), 0.0);
        self.dispatch(EFF_MAINS_CHANGED, 0, 0, std::ptr::null_mut(), 0.0);
        self.dispatch(EFF_CLOSE, 0, 0, std::ptr::null_mut(), 0.0);
    }
}

/// Crea l'istanza (effOpen, frequenza, blocco). `ctx` deve restare in vita quanto l'effetto.
fn create(path: &Path, sample_rate: f64, block: usize) -> Result<Core, String> {
    let lib = load_lib(path)?;
    let e = entry(&lib).ok_or(engine::lang::tx("non è un plug-in VST2", "not a VST2 plug-in"))?;
    let ctx = Box::new(HostCtx {
        sample_rate,
        block,
        time: UnsafeCell::new(VstTimeInfo::default()),
        edits: Mutex::new(Vec::new()),
        touched: Mutex::new(Vec::new()),
        resize: AtomicU64::new(0),
        io_changed: AtomicBool::new(false),
    });
    let effect = unsafe { e(host_callback) };
    if effect.is_null() || unsafe { (*effect).magic } != MAGIC {
        return Err(engine::lang::tx("il plug-in VST2 non si è creato", "the VST2 plug-in was not created").into());
    }
    unsafe { (*effect).user = &*ctx as *const HostCtx as *mut c_void };
    let core = Core { effect, ctx, _lib: lib };
    core.dispatch(EFF_OPEN, 0, 0, std::ptr::null_mut(), 0.0);
    core.dispatch(EFF_SET_SAMPLE_RATE, 0, 0, std::ptr::null_mut(), sample_rate as f32);
    core.dispatch(EFF_SET_BLOCK_SIZE, 0, block as isize, std::ptr::null_mut(), 0.0);
    Ok(core)
}

/// Descrizione per il catalogo (eseguita nel sottoprocesso di scansione).
pub fn scan(path: &Path) -> Result<Vec<PluginInfo>, String> {
    let lib = load_lib(path)?;
    if entry(&lib).is_none() {
        // Una DLL qualsiasi nella cartella dei plug-in: non è un errore.
        return Ok(Vec::new());
    }
    let core = create(path, 44100.0, 512)?;
    let category = core.dispatch(EFF_GET_PLUG_CATEGORY, 0, 0, std::ptr::null_mut(), 0.0);
    if category == 10 {
        return Err(engine::lang::tx("i plug-in «shell» VST2 non sono supportati", "VST2 shell plug-ins are not supported").into());
    }
    if core.flags() & FLAG_CAN_REPLACING == 0 {
        return Err(engine::lang::tx("plug-in VST2 troppo vecchio (manca processReplacing)", "VST2 plug-in too old (no processReplacing)").into());
    }
    let mut name = core.string(EFF_GET_EFFECT_NAME, 0);
    if name.is_empty() {
        name = core.string(EFF_GET_PRODUCT_STRING, 0);
    }
    if name.is_empty() {
        name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    }
    let vendor = core.string(EFF_GET_VENDOR_STRING, 0);
    let is_instrument = core.flags() & FLAG_IS_SYNTH != 0 || category == 2;
    let uid = unsafe { (*core.effect).unique_id } as u32;
    Ok(vec![PluginInfo {
        name,
        vendor,
        path: path.to_string_lossy().into_owned(),
        class_id: format!("{uid:08X}"),
        sub_categories: if is_instrument { "Instrument".into() } else { "Fx".into() },
        is_instrument,
        format: engine::PluginFormat::Vst2,
    }])
}

/// Cartelle standard dei plug-in VST2.
pub fn default_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    #[cfg(windows)]
    {
        if let Some(p) = crate::registry_string("SOFTWARE\\VST", "VSTPluginsPath") {
            v.push(PathBuf::from(p));
        }
        if let Ok(pf) = std::env::var("ProgramFiles") {
            v.push(PathBuf::from(&pf).join("VSTPlugins"));
            v.push(PathBuf::from(&pf).join("Steinberg").join("VSTPlugins"));
        }
        if let Ok(c) = std::env::var("CommonProgramFiles") {
            v.push(PathBuf::from(&c).join("VST2"));
            v.push(PathBuf::from(&c).join("Steinberg").join("VST2"));
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(h) = std::env::var("HOME") {
            v.push(PathBuf::from(h).join(".vst"));
        }
        v.push(PathBuf::from("/usr/lib/vst"));
        v.push(PathBuf::from("/usr/local/lib/vst"));
    }
    v.dedup();
    v
}

/// File candidati (.dll su Windows, .so su Linux) nelle cartelle.
pub fn find(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let ext = if cfg!(windows) { "dll" } else { "so" };
    let mut out = Vec::new();
    crate::walk(dirs, &mut out, &|p: &Path| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)));
    out
}

// ------------------------------------------------------------ istanza

pub struct Vst2Instance {
    core: Arc<Core>,
    window: Option<HostWindow>,
}

pub struct Vst2Processor {
    core: Arc<Core>,
    in_bufs: Vec<Vec<f32>>,
    out_bufs: Vec<Vec<f32>>,
    in_ptrs: Vec<*const f32>,
    out_ptrs: Vec<*mut f32>,
    midi: Vec<VstMidiEvent>,
    events: Box<VstEvents>,
    auto: Vec<(u32, f32)>,
    started: bool,
    sample_pos: f64,
    pairs: usize,
}

unsafe impl Send for Vst2Processor {}

const STATE_CHUNK: &[u8; 8] = b"VST2CHNK";
const STATE_PARAMS: &[u8; 8] = b"VST2PARM";

pub fn load(path: &str, sample_rate: f64, block: usize, state: Option<&[u8]>, multi_out: bool) -> Result<(Vst2Instance, Vst2Processor), String> {
    let core = create(Path::new(path), sample_rate, block)?;
    if core.flags() & FLAG_CAN_REPLACING == 0 {
        return Err(engine::lang::tx("plug-in VST2 troppo vecchio (manca processReplacing)", "VST2 plug-in too old (no processReplacing)").into());
    }
    if let Some(st) = state {
        restore(&core, st);
    }
    core.dispatch(EFF_MAINS_CHANGED, 0, 1, std::ptr::null_mut(), 0.0);
    let (ni, no) = unsafe { ((*core.effect).num_inputs.max(0) as usize, (*core.effect).num_outputs.max(0) as usize) };
    let core = Arc::new(core);
    let mut events = Box::new(VstEvents { num_events: 0, reserved: 0, events: [std::ptr::null_mut(); MAX_EVENTS] });
    events.num_events = 0;
    let mut p = Vst2Processor {
        core: core.clone(),
        in_bufs: (0..ni).map(|_| vec![0.0; block]).collect(),
        out_bufs: (0..no.max(1)).map(|_| vec![0.0; block]).collect(),
        in_ptrs: Vec::new(),
        out_ptrs: Vec::new(),
        midi: vec![VstMidiEvent::default(); MAX_EVENTS],
        events,
        auto: Vec::with_capacity(64),
        started: false,
        sample_pos: 0.0,
        pairs: if multi_out { no.saturating_sub(2) / 2 } else { 0 },
    };
    p.in_ptrs = p.in_bufs.iter().map(|b| b.as_ptr()).collect();
    p.out_ptrs = p.out_bufs.iter_mut().map(|b| b.as_mut_ptr()).collect();
    Ok((Vst2Instance { core, window: None }, p))
}

fn restore(core: &Core, st: &[u8]) {
    if st.len() >= 8 && &st[..8] == STATE_CHUNK {
        let data = &st[8..];
        core.dispatch(EFF_SET_CHUNK, 0, data.len() as isize, data.as_ptr() as *mut c_void, 0.0);
    } else if st.len() >= 8 && &st[..8] == STATE_PARAMS {
        for (i, c) in st[8..].chunks_exact(4).enumerate() {
            core.set_param(i as i32, f32::from_le_bytes([c[0], c[1], c[2], c[3]]));
        }
    }
}

impl PluginProcessor for Vst2Processor {
    fn process(&mut self, events: &[MidiEvent], t: &Transport, left: &mut [f32], right: &mut [f32]) {
        let n = left.len().min(right.len()).min(self.core.ctx.block);
        if n == 0 {
            return;
        }
        if !self.started {
            self.core.dispatch(EFF_START_PROCESS, 0, 0, std::ptr::null_mut(), 0.0);
            self.started = true;
        }
        for (id, v) in self.auto.drain(..) {
            self.core.set_param(id as i32, v);
        }
        // Tempo per il plug-in (audioMasterGetTime).
        let ti = unsafe { &mut *self.core.ctx.time.get() };
        let sr = self.core.ctx.sample_rate;
        self.sample_pos = t.ppq_position * 60.0 / t.bpm.max(1.0) * sr;
        *ti = VstTimeInfo {
            sample_pos: self.sample_pos,
            sample_rate: sr,
            ppq_pos: t.ppq_position,
            tempo: t.bpm,
            bar_start_pos: t.bar_start_ppq,
            cycle_start_pos: t.cycle.map(|c| c.0).unwrap_or(0.0),
            cycle_end_pos: t.cycle.map(|c| c.1).unwrap_or(0.0),
            time_sig_numerator: t.beats_per_bar as i32,
            time_sig_denominator: t.beat_unit.max(1) as i32,
            flags: (if t.playing { 2 } else { 0 }) | (if t.cycle.is_some() { 4 } else { 0 }) | (1 << 9) | (1 << 10) | (1 << 11) | (1 << 13) | (if t.cycle.is_some() { 1 << 12 } else { 0 }),
            ..Default::default()
        };
        // Eventi MIDI.
        let mut k = 0;
        for e in events.iter().take(MAX_EVENTS) {
            let (b, _) = e.msg.bytes(e.channel);
            let data = [b[0], b[1], b[2], 0];
            self.midi[k] = VstMidiEvent { kind: 1, byte_size: 32, delta_frames: e.frame as i32, midi_data: data, ..Default::default() };
            self.events.events[k] = &mut self.midi[k];
            k += 1;
        }
        if k > 0 {
            self.events.num_events = k as i32;
            self.core.dispatch(EFF_PROCESS_EVENTS, 0, 0, &mut *self.events as *mut VstEvents as *mut c_void, 0.0);
        }
        // Ingressi: audio della traccia sui primi due canali.
        for (i, b) in self.in_bufs.iter_mut().enumerate() {
            match i {
                0 => b[..n].copy_from_slice(&left[..n]),
                1 => b[..n].copy_from_slice(&right[..n]),
                _ => b[..n].iter_mut().for_each(|v| *v = 0.0),
            }
        }
        for b in self.out_bufs.iter_mut() {
            b[..n].iter_mut().for_each(|v| *v = 0.0);
        }
        unsafe {
            if let Some(f) = (*self.core.effect).process_replacing {
                f(self.core.effect, self.in_ptrs.as_ptr(), self.out_ptrs.as_mut_ptr(), n as i32);
            }
        }
        left[..n].copy_from_slice(&self.out_bufs[0][..n]);
        let r = if self.out_bufs.len() > 1 { 1 } else { 0 };
        right[..n].copy_from_slice(&self.out_bufs[r][..n]);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if let Some(e) = self.auto.iter_mut().find(|e| e.0 == id) {
            e.1 = value as f32;
        } else if self.auto.len() < self.auto.capacity() {
            self.auto.push((id, value as f32));
        }
    }

    fn latency(&self) -> u32 {
        unsafe { (*self.core.effect).initial_delay.max(0) as u32 }
    }

    fn aux_outputs(&self) -> usize {
        self.pairs
    }

    fn aux_output(&self, pair: usize) -> Option<(&[f32], &[f32])> {
        let l = self.out_bufs.get(2 + pair * 2)?;
        let r = self.out_bufs.get(3 + pair * 2).unwrap_or(l);
        Some((&l[..], &r[..]))
    }
}

impl PluginInstance for Vst2Instance {
    fn get_state(&self) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        let c = &self.core;
        if c.flags() & FLAG_PROGRAM_CHUNKS != 0 {
            let mut ptr: *mut c_void = std::ptr::null_mut();
            let size = c.dispatch(EFF_GET_CHUNK, 0, 0, &mut ptr as *mut *mut c_void as *mut c_void, 0.0);
            if size > 0 && !ptr.is_null() {
                let mut v = STATE_CHUNK.to_vec();
                v.extend_from_slice(unsafe { std::slice::from_raw_parts(ptr as *const u8, size as usize) });
                return (Some(v), None);
            }
        }
        let n = unsafe { (*c.effect).num_params };
        let mut v = STATE_PARAMS.to_vec();
        for i in 0..n {
            v.extend_from_slice(&c.get_param(i).to_le_bytes());
        }
        (Some(v), None)
    }

    fn set_parameter(&self, id: u32, v: f64) {
        self.core.set_param(id as i32, v as f32);
        if let Ok(mut q) = self.core.ctx.edits.lock() {
            q.push((id, v));
        }
    }

    fn params(&self) -> Vec<ParamInfo> {
        let n = unsafe { (*self.core.effect).num_params };
        (0..n)
            .map(|i| {
                let title = self.core.string(EFF_GET_PARAM_NAME, i);
                ParamInfo { id: i as u32, title: if title.is_empty() { format!("Param {}", i + 1) } else { title }, units: self.core.string(EFF_GET_PARAM_LABEL, i), default: 0.0, steps: 0, automatable: true }
            })
            .collect()
    }

    fn param_value(&self, id: u32) -> f64 {
        self.core.get_param(id as i32) as f64
    }

    fn param_text(&self, id: u32, v: f64) -> String {
        // Il VST2 sa descrivere solo il valore corrente.
        if (self.core.get_param(id as i32) as f64 - v).abs() < 1e-4 {
            let d = self.core.string(EFF_GET_PARAM_DISPLAY, id as i32);
            let l = self.core.string(EFF_GET_PARAM_LABEL, id as i32);
            return format!("{d} {l}").trim().to_string();
        }
        format!("{:.0} %", v * 100.0)
    }

    fn show_value(&self, _id: u32, _v: f64) {
        // Un VST2 ha un solo valore per parametro: l'automazione lo imposta già dal motore.
    }

    fn take_edits(&self) -> Vec<(u32, f64)> {
        self.core.ctx.edits.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
    }

    fn touched(&self) -> Vec<u32> {
        self.core.ctx.touched.lock().map(|t| t.clone()).unwrap_or_default()
    }

    fn output_buses(&self) -> usize {
        unsafe { ((*self.core.effect).num_outputs.max(0) as usize).saturating_sub(2) / 2 }
    }

    fn open_editor(&mut self, title: &str) -> Result<(), String> {
        if let Some(w) = &self.window {
            if w.is_open() {
                w.show();
                return Ok(());
            }
        }
        self.close_editor();
        if self.core.flags() & FLAG_HAS_EDITOR == 0 {
            return Err(engine::lang::tx("questo plug-in non ha un'interfaccia grafica", "this plug-in has no graphical interface").into());
        }
        let w = HostWindow::create(title, 400, 300)?;
        self.core.dispatch(EFF_EDIT_OPEN, 0, 0, w.hwnd() as *mut c_void, 0.0);
        let mut rect: *mut ERect = std::ptr::null_mut();
        self.core.dispatch(EFF_EDIT_GET_RECT, 0, 0, &mut rect as *mut *mut ERect as *mut c_void, 0.0);
        if !rect.is_null() {
            let r = unsafe { *rect };
            w.resize((r.right - r.left) as i32, (r.bottom - r.top) as i32);
        }
        w.show();
        self.window = Some(w);
        Ok(())
    }

    fn editor_open(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.is_open())
    }

    fn close_editor(&mut self) {
        if self.window.take().is_some() {
            self.core.dispatch(EFF_EDIT_CLOSE, 0, 0, std::ptr::null_mut(), 0.0);
        }
    }

    fn poll(&mut self) {
        if self.window.as_ref().is_some_and(|w| !w.is_open()) {
            self.close_editor();
        }
        if let Some(w) = &self.window {
            self.core.dispatch(EFF_EDIT_IDLE, 0, 0, std::ptr::null_mut(), 0.0);
            let r = self.core.ctx.resize.swap(0, Ordering::Relaxed);
            if r != 0 {
                w.resize((r >> 32) as i32, (r & 0xffff_ffff) as i32);
            }
        }
    }
}

impl Drop for Vst2Instance {
    fn drop(&mut self) {
        self.close_editor();
    }
}
