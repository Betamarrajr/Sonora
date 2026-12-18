//! Host CLAP (con le dichiarazioni di clap-sys).

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::*;
use clap_sys::ext::audio_ports::*;
use clap_sys::ext::gui::*;
use clap_sys::ext::latency::*;
use clap_sys::ext::note_ports::*;
use clap_sys::ext::params::*;
use clap_sys::ext::state::*;
use clap_sys::factory::plugin_factory::*;
use clap_sys::fixedpoint::{CLAP_BEATTIME_FACTOR, CLAP_SECTIME_FACTOR};
use clap_sys::host::clap_host;
use clap_sys::plugin::clap_plugin;
use clap_sys::process::clap_process;
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::CLAP_VERSION;

use engine::{MidiEvent, MidiMsg, PluginProcessor, Transport};
use vst3host::window::HostWindow;
use vst3host::{ParamInfo, PluginInfo};

use crate::PluginInstance;

struct Module {
    entry: *const clap_plugin_entry,
    _lib: libloading::Library,
}

unsafe impl Send for Module {}
unsafe impl Sync for Module {}

/// Moduli caricati e inizializzati (mai scaricati).
static MODULES: OnceLock<Mutex<HashMap<PathBuf, Arc<Module>>>> = OnceLock::new();

fn load_module(path: &Path) -> Result<Arc<Module>, String> {
    let map = MODULES.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(m) = map.lock().unwrap().get(path) {
        return Ok(m.clone());
    }
    let lib = unsafe { libloading::Library::new(path) }.map_err(|e| engine::tf!("impossibile caricare {}: {e}", "couldn't load {}: {e}", path.display()))?;
    let entry = unsafe { lib.get::<*const clap_plugin_entry>(b"clap_entry\0") }.map_err(|_| engine::lang::tx("non è un plug-in CLAP", "not a CLAP plug-in").to_string())?;
    let entry: *const clap_plugin_entry = *entry;
    if entry.is_null() {
        return Err(engine::lang::tx("non è un plug-in CLAP", "not a CLAP plug-in").into());
    }
    let cpath = CString::new(path.to_string_lossy().as_bytes()).unwrap_or_default();
    unsafe {
        if let Some(init) = (*entry).init {
            if !init(cpath.as_ptr()) {
                return Err(engine::lang::tx("il plug-in CLAP non si è inizializzato", "the CLAP plug-in failed to initialize").into());
            }
        }
    }
    let m = Arc::new(Module { entry, _lib: lib });
    map.lock().unwrap().insert(path.to_path_buf(), m.clone());
    Ok(m)
}

fn factory(m: &Module) -> Option<*const clap_plugin_factory> {
    unsafe {
        let get = (*m.entry).get_factory?;
        let f = get(CLAP_PLUGIN_FACTORY_ID.as_ptr()) as *const clap_plugin_factory;
        (!f.is_null()).then_some(f)
    }
}

fn cstr(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

fn cbuf(b: &[c_char]) -> String {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    let bytes: Vec<u8> = b[..end].iter().map(|c| *c as u8).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Plug-in contenuti in un file .clap.
pub fn scan(path: &Path) -> Result<Vec<PluginInfo>, String> {
    let m = load_module(path)?;
    let f = factory(&m).ok_or(engine::lang::tx("il plug-in CLAP non ha una factory", "the CLAP plug-in has no factory"))?;
    let mut out = Vec::new();
    unsafe {
        let n = (*f).get_plugin_count.map(|g| g(f)).unwrap_or(0);
        for i in 0..n {
            let Some(get) = (*f).get_plugin_descriptor else { continue };
            let d = get(f, i);
            if d.is_null() {
                continue;
            }
            let d = &*d;
            let mut features = Vec::new();
            if !d.features.is_null() {
                let mut k = 0;
                loop {
                    let p = *d.features.add(k);
                    if p.is_null() {
                        break;
                    }
                    features.push(cstr(p));
                    k += 1;
                }
            }
            let is_instrument = features.iter().any(|f| f == "instrument");
            out.push(PluginInfo {
                name: cstr(d.name),
                vendor: cstr(d.vendor),
                path: path.to_string_lossy().into_owned(),
                class_id: cstr(d.id),
                sub_categories: features.join("|"),
                is_instrument,
                format: engine::PluginFormat::Clap,
            });
        }
    }
    Ok(out)
}

/// Cartelle standard dei plug-in CLAP.
pub fn default_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    #[cfg(windows)]
    {
        if let Ok(c) = std::env::var("CommonProgramFiles") {
            v.push(PathBuf::from(c).join("CLAP"));
        }
        if let Ok(l) = std::env::var("LOCALAPPDATA") {
            v.push(PathBuf::from(l).join("Programs").join("Common").join("CLAP"));
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(h) = std::env::var("HOME") {
            v.push(PathBuf::from(h).join(".clap"));
        }
        v.push(PathBuf::from("/usr/lib/clap"));
    }
    if let Ok(extra) = std::env::var("CLAP_PATH") {
        v.extend(std::env::split_paths(&extra));
    }
    v
}

pub fn find(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    crate::walk(dirs, &mut out, &|p: &Path| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("clap")));
    out
}

// ------------------------------------------------------------ host

/// Dati dell'host per un'istanza (puntati da `clap_host::host_data`).
struct HostData {
    host: clap_host,
    edits: Mutex<Vec<(u32, f64)>>,
    touched: Mutex<Vec<u32>>,
    callback: AtomicBool,
    resize: AtomicU64,
    latency_changed: AtomicBool,
    gui_closed: AtomicBool,
}

unsafe fn data<'a>(h: *const clap_host) -> Option<&'a HostData> {
    if h.is_null() {
        return None;
    }
    unsafe { ((*h).host_data as *const HostData).as_ref() }
}

unsafe extern "C" fn h_get_extension(_h: *const clap_host, id: *const c_char) -> *const c_void {
    let id = unsafe { CStr::from_ptr(id) };
    if id == CLAP_EXT_PARAMS {
        &HOST_PARAMS as *const clap_host_params as *const c_void
    } else if id == CLAP_EXT_GUI {
        &HOST_GUI as *const clap_host_gui as *const c_void
    } else if id == CLAP_EXT_LATENCY {
        &HOST_LATENCY as *const clap_host_latency as *const c_void
    } else if id == CLAP_EXT_STATE {
        &HOST_STATE as *const clap_host_state as *const c_void
    } else if id == CLAP_EXT_AUDIO_PORTS {
        &HOST_AUDIO_PORTS as *const clap_host_audio_ports as *const c_void
    } else if id == CLAP_EXT_NOTE_PORTS {
        &HOST_NOTE_PORTS as *const clap_host_note_ports as *const c_void
    } else {
        std::ptr::null()
    }
}
unsafe extern "C" fn h_request_restart(_h: *const clap_host) {}
unsafe extern "C" fn h_request_process(_h: *const clap_host) {}
unsafe extern "C" fn h_request_callback(h: *const clap_host) {
    if let Some(d) = unsafe { data(h) } {
        d.callback.store(true, Ordering::Relaxed);
    }
}
unsafe extern "C" fn hp_rescan(_h: *const clap_host, _f: clap_param_rescan_flags) {}
unsafe extern "C" fn hp_clear(_h: *const clap_host, _id: u32, _f: clap_param_clear_flags) {}
unsafe extern "C" fn hp_request_flush(_h: *const clap_host) {}
unsafe extern "C" fn hg_hints(_h: *const clap_host) {}
unsafe extern "C" fn hg_request_resize(h: *const clap_host, w: u32, hh: u32) -> bool {
    if let Some(d) = unsafe { data(h) } {
        d.resize.store(((w as u64) << 32) | hh as u64, Ordering::Relaxed);
    }
    true
}
unsafe extern "C" fn hg_show(_h: *const clap_host) -> bool {
    true
}
unsafe extern "C" fn hg_hide(_h: *const clap_host) -> bool {
    true
}
unsafe extern "C" fn hg_closed(h: *const clap_host, _destroyed: bool) {
    if let Some(d) = unsafe { data(h) } {
        d.gui_closed.store(true, Ordering::Relaxed);
    }
}
unsafe extern "C" fn hl_changed(h: *const clap_host) {
    if let Some(d) = unsafe { data(h) } {
        d.latency_changed.store(true, Ordering::Relaxed);
    }
}
unsafe extern "C" fn hs_dirty(_h: *const clap_host) {}
unsafe extern "C" fn ha_supported(_h: *const clap_host, _f: u32) -> bool {
    false
}
unsafe extern "C" fn ha_rescan(_h: *const clap_host, _f: u32) {}
unsafe extern "C" fn hn_dialects(_h: *const clap_host) -> clap_note_dialect {
    CLAP_NOTE_DIALECT_CLAP | CLAP_NOTE_DIALECT_MIDI
}
unsafe extern "C" fn hn_rescan(_h: *const clap_host, _f: u32) {}

static HOST_PARAMS: clap_host_params = clap_host_params { rescan: Some(hp_rescan), clear: Some(hp_clear), request_flush: Some(hp_request_flush) };
static HOST_GUI: clap_host_gui = clap_host_gui { resize_hints_changed: Some(hg_hints), request_resize: Some(hg_request_resize), request_show: Some(hg_show), request_hide: Some(hg_hide), closed: Some(hg_closed) };
static HOST_LATENCY: clap_host_latency = clap_host_latency { changed: Some(hl_changed) };
static HOST_STATE: clap_host_state = clap_host_state { mark_dirty: Some(hs_dirty) };
static HOST_AUDIO_PORTS: clap_host_audio_ports = clap_host_audio_ports { is_rescan_flag_supported: Some(ha_supported), rescan: Some(ha_rescan) };
static HOST_NOTE_PORTS: clap_host_note_ports = clap_host_note_ports { supported_dialects: Some(hn_dialects), rescan: Some(hn_rescan) };

const HOST_NAME: &CStr = c"Sonora";
const HOST_VENDOR: &CStr = c"Sonora";
const HOST_URL: &CStr = c"";
const HOST_VERSION: &CStr = c"0.9";

/// Oggetti condivisi dai due lati.
struct Core {
    plugin: *const clap_plugin,
    host: Box<HostData>,
    params: Option<*const clap_plugin_params>,
    /// Parametri: (id, minimo, massimo).
    ranges: Vec<(u32, f64, f64)>,
    latency: AtomicU32,
    _module: Arc<Module>,
}

unsafe impl Send for Core {}
unsafe impl Sync for Core {}

impl Core {
    fn ext<T>(&self, id: &CStr) -> Option<*const T> {
        unsafe {
            let g = (*self.plugin).get_extension?;
            let p = g(self.plugin, id.as_ptr()) as *const T;
            (!p.is_null()).then_some(p)
        }
    }
    fn range(&self, id: u32) -> (f64, f64) {
        self.ranges.iter().find(|r| r.0 == id).map(|r| (r.1, r.2)).unwrap_or((0.0, 1.0))
    }
    fn to_plain(&self, id: u32, v: f64) -> f64 {
        let (a, b) = self.range(id);
        a + v.clamp(0.0, 1.0) * (b - a)
    }
    fn to_norm(&self, id: u32, v: f64) -> f64 {
        let (a, b) = self.range(id);
        if b > a { ((v - a) / (b - a)).clamp(0.0, 1.0) } else { 0.0 }
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        unsafe {
            if let Some(d) = (*self.plugin).deactivate {
                d(self.plugin);
            }
            if let Some(d) = (*self.plugin).destroy {
                d(self.plugin);
            }
        }
    }
}

// ------------------------------------------------------------ eventi

/// Un evento qualsiasi (tutti iniziano con l'intestazione).
#[repr(C)]
#[derive(Clone, Copy)]
union AnyEvent {
    header: clap_event_header,
    note: clap_event_note,
    param: clap_event_param_value,
    midi: clap_event_midi,
    gesture: clap_event_param_gesture,
}

struct InList {
    events: Vec<AnyEvent>,
}

unsafe extern "C" fn in_size(l: *const clap_input_events) -> u32 {
    unsafe { (*((*l).ctx as *const InList)).events.len() as u32 }
}
unsafe extern "C" fn in_get(l: *const clap_input_events, i: u32) -> *const clap_event_header {
    unsafe {
        let list = &*((*l).ctx as *const InList);
        match list.events.get(i as usize) {
            Some(e) => &e.header as *const clap_event_header,
            None => std::ptr::null(),
        }
    }
}

/// Eventi in uscita dal plug-in: modifiche ai parametri fatte nella sua interfaccia.
struct OutList {
    params: Vec<(u32, f64)>,
    begin: Vec<u32>,
    end: Vec<u32>,
}

unsafe extern "C" fn out_push(l: *const clap_output_events, e: *const clap_event_header) -> bool {
    unsafe {
        let list = &mut *((*l).ctx as *mut OutList);
        let h = &*e;
        if h.space_id != CLAP_CORE_EVENT_SPACE_ID {
            return true;
        }
        match h.type_ {
            CLAP_EVENT_PARAM_VALUE => {
                let p = &*(e as *const clap_event_param_value);
                if list.params.len() < list.params.capacity() {
                    list.params.push((p.param_id, p.value));
                }
            }
            CLAP_EVENT_PARAM_GESTURE_BEGIN => {
                let g = &*(e as *const clap_event_param_gesture);
                if list.begin.len() < list.begin.capacity() {
                    list.begin.push(g.param_id);
                }
            }
            CLAP_EVENT_PARAM_GESTURE_END => {
                let g = &*(e as *const clap_event_param_gesture);
                if list.end.len() < list.end.capacity() {
                    list.end.push(g.param_id);
                }
            }
            _ => {}
        }
        true
    }
}

fn header(size: usize, time: u32, kind: u16) -> clap_event_header {
    clap_event_header { size: size as u32, time, space_id: CLAP_CORE_EVENT_SPACE_ID, type_: kind, flags: 0 }
}

// ------------------------------------------------------------ istanza

pub struct ClapInstance {
    core: Arc<Core>,
    window: Option<HostWindow>,
    gui: Option<*const clap_plugin_gui>,
    gui_created: bool,
    /// Modifiche dall'interfaccia di Sonora da inviare al processore: (id, valore reale).
    pending: Arc<Mutex<Vec<(u32, f64)>>>,
}

pub struct ClapProcessor {
    core: Arc<Core>,
    in_bufs: Vec<Vec<Vec<f32>>>,
    out_bufs: Vec<Vec<Vec<f32>>>,
    in_ptrs: Vec<Vec<*mut f32>>,
    out_ptrs: Vec<Vec<*mut f32>>,
    in_audio: Vec<clap_audio_buffer>,
    out_audio: Vec<clap_audio_buffer>,
    in_list: Box<InList>,
    out_list: Box<OutList>,
    in_events: clap_input_events,
    out_events: clap_output_events,
    pending: Arc<Mutex<Vec<(u32, f64)>>>,
    auto: Vec<(u32, f64)>,
    midi_notes: bool,
    started: bool,
    steady: i64,
    block: usize,
    multi_out: bool,
}

unsafe impl Send for ClapProcessor {}

pub fn load(path: &str, id: &str, sample_rate: f64, block: usize, state: Option<&[u8]>, multi_out: bool) -> Result<(ClapInstance, ClapProcessor), String> {
    let m = load_module(Path::new(path))?;
    let f = factory(&m).ok_or(engine::lang::tx("il plug-in CLAP non ha una factory", "the CLAP plug-in has no factory"))?;
    let mut host = Box::new(HostData {
        host: clap_host {
            clap_version: CLAP_VERSION,
            host_data: std::ptr::null_mut(),
            name: HOST_NAME.as_ptr(),
            vendor: HOST_VENDOR.as_ptr(),
            url: HOST_URL.as_ptr(),
            version: HOST_VERSION.as_ptr(),
            get_extension: Some(h_get_extension),
            request_restart: Some(h_request_restart),
            request_process: Some(h_request_process),
            request_callback: Some(h_request_callback),
        },
        edits: Mutex::new(Vec::new()),
        touched: Mutex::new(Vec::new()),
        callback: AtomicBool::new(false),
        resize: AtomicU64::new(0),
        latency_changed: AtomicBool::new(false),
        gui_closed: AtomicBool::new(false),
    });
    host.host.host_data = &*host as *const HostData as *mut c_void;
    let cid = CString::new(id).map_err(|e| e.to_string())?;
    let plugin = unsafe {
        let create = (*f).create_plugin.ok_or("create_plugin")?;
        create(f, &host.host, cid.as_ptr())
    };
    if plugin.is_null() {
        return Err(engine::lang::tx("il plug-in CLAP non si è creato", "the CLAP plug-in was not created").into());
    }
    unsafe {
        if let Some(init) = (*plugin).init {
            if !init(plugin) {
                if let Some(d) = (*plugin).destroy {
                    d(plugin);
                }
                return Err(engine::lang::tx("il plug-in CLAP non si è inizializzato", "the CLAP plug-in failed to initialize").into());
            }
        }
    }
    let mut core = Core { plugin, host, params: None, ranges: Vec::new(), latency: AtomicU32::new(0), _module: m };
    core.params = core.ext::<clap_plugin_params>(CLAP_EXT_PARAMS);
    if let Some(p) = core.params {
        unsafe {
            let n = (*p).count.map(|c| c(plugin)).unwrap_or(0);
            for i in 0..n {
                let mut info: clap_param_info = std::mem::zeroed();
                if (*p).get_info.is_some_and(|g| g(plugin, i, &mut info)) {
                    core.ranges.push((info.id, info.min_value, info.max_value));
                }
            }
        }
    }
    if let Some(st) = state {
        if let Some(s) = core.ext::<clap_plugin_state>(CLAP_EXT_STATE) {
            let mut cur = Reader { data: st, pos: 0 };
            let stream = clap_istream { ctx: &mut cur as *mut Reader as *mut c_void, read: Some(read_cb) };
            unsafe {
                if let Some(load) = (*s).load {
                    load(plugin, &stream);
                }
            }
        }
    }
    // Porte audio: quante e di quanti canali.
    let ports = |input: bool| -> Vec<usize> {
        match core.ext::<clap_plugin_audio_ports>(CLAP_EXT_AUDIO_PORTS) {
            Some(a) => unsafe {
                let n = (*a).count.map(|c| c(plugin, input)).unwrap_or(0);
                (0..n)
                    .map(|i| {
                        let mut info: clap_audio_port_info = std::mem::zeroed();
                        if (*a).get.is_some_and(|g| g(plugin, i, input, &mut info)) { info.channel_count.max(1) as usize } else { 2 }
                    })
                    .collect()
            },
            None => {
                if input {
                    Vec::new()
                } else {
                    vec![2]
                }
            }
        }
    };
    let ins = ports(true);
    let outs = ports(false);
    if outs.is_empty() {
        return Err(engine::lang::tx("il plug-in non ha uscite audio", "the plug-in has no audio outputs").into());
    }
    // Note: dialetto CLAP se supportato, altrimenti MIDI.
    let midi_notes = match core.ext::<clap_plugin_note_ports>(CLAP_EXT_NOTE_PORTS) {
        Some(np) => unsafe {
            let mut info: clap_note_port_info = std::mem::zeroed();
            if (*np).count.map(|c| c(plugin, true)).unwrap_or(0) > 0 && (*np).get.is_some_and(|g| g(plugin, 0, true, &mut info)) { info.supported_dialects & CLAP_NOTE_DIALECT_CLAP == 0 } else { false }
        },
        None => false,
    };
    unsafe {
        let ok = (*plugin).activate.is_some_and(|a| a(plugin, sample_rate, 1, block as u32));
        if !ok {
            return Err(engine::lang::tx("attivazione del plug-in fallita", "plug-in activation failed").into());
        }
    }
    if let Some(l) = core.ext::<clap_plugin_latency>(CLAP_EXT_LATENCY) {
        unsafe { core.latency.store((*l).get.map(|g| g(plugin)).unwrap_or(0), Ordering::Relaxed) };
    }
    let core = Arc::new(core);
    let pending = Arc::new(Mutex::new(Vec::new()));
    let mk = |v: &[usize]| -> Vec<Vec<Vec<f32>>> { v.iter().map(|&c| (0..c).map(|_| vec![0.0; block]).collect()).collect() };
    let mut p = ClapProcessor {
        core: core.clone(),
        in_bufs: mk(&ins),
        out_bufs: mk(&outs),
        in_ptrs: Vec::new(),
        out_ptrs: Vec::new(),
        in_audio: Vec::new(),
        out_audio: Vec::new(),
        in_list: Box::new(InList { events: Vec::with_capacity(1024) }),
        out_list: Box::new(OutList { params: Vec::with_capacity(1024), begin: Vec::with_capacity(64), end: Vec::with_capacity(64) }),
        in_events: clap_input_events { ctx: std::ptr::null_mut(), size: Some(in_size), get: Some(in_get) },
        out_events: clap_output_events { ctx: std::ptr::null_mut(), try_push: Some(out_push) },
        pending: pending.clone(),
        auto: Vec::with_capacity(256),
        midi_notes,
        started: false,
        steady: 0,
        block,
        multi_out,
    };
    p.in_ptrs = p.in_bufs.iter_mut().map(|b| b.iter_mut().map(|c| c.as_mut_ptr()).collect()).collect();
    p.out_ptrs = p.out_bufs.iter_mut().map(|b| b.iter_mut().map(|c| c.as_mut_ptr()).collect()).collect();
    let mkb = |ptrs: &mut Vec<Vec<*mut f32>>| -> Vec<clap_audio_buffer> { ptrs.iter_mut().map(|v| clap_audio_buffer { data32: v.as_mut_ptr(), data64: std::ptr::null_mut(), channel_count: v.len() as u32, latency: 0, constant_mask: 0 }).collect() };
    p.in_audio = mkb(&mut p.in_ptrs);
    p.out_audio = mkb(&mut p.out_ptrs);
    p.in_events.ctx = &mut *p.in_list as *mut InList as *mut c_void;
    p.out_events.ctx = &mut *p.out_list as *mut OutList as *mut c_void;
    let gui = core.ext::<clap_plugin_gui>(CLAP_EXT_GUI);
    Ok((ClapInstance { core, window: None, gui, gui_created: false, pending }, p))
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

unsafe extern "C" fn read_cb(s: *const clap_istream, buf: *mut c_void, size: u64) -> i64 {
    unsafe {
        let r = &mut *((*s).ctx as *mut Reader);
        let n = (size as usize).min(r.data.len() - r.pos);
        std::ptr::copy_nonoverlapping(r.data.as_ptr().add(r.pos), buf as *mut u8, n);
        r.pos += n;
        n as i64
    }
}

unsafe extern "C" fn write_cb(s: *const clap_ostream, buf: *const c_void, size: u64) -> i64 {
    unsafe {
        let v = &mut *((*s).ctx as *mut Vec<u8>);
        v.extend_from_slice(std::slice::from_raw_parts(buf as *const u8, size as usize));
        size as i64
    }
}

impl PluginProcessor for ClapProcessor {
    fn process(&mut self, events: &[MidiEvent], t: &Transport, left: &mut [f32], right: &mut [f32]) {
        let n = left.len().min(right.len()).min(self.block);
        if n == 0 {
            return;
        }
        let plugin = self.core.plugin;
        if !self.started {
            unsafe {
                if let Some(s) = (*plugin).start_processing {
                    s(plugin);
                }
            }
            self.started = true;
        }
        // Eventi in ingresso: parametri (interfaccia e automazione), poi le note.
        let list = &mut self.in_list.events;
        list.clear();
        if let Ok(mut q) = self.pending.try_lock() {
            let room = self.auto.capacity() - self.auto.len();
            let take = q.len().min(room);
            self.auto.extend(q.drain(..take));
        }
        for (id, v) in self.auto.drain(..) {
            let e = clap_event_param_value { header: header(std::mem::size_of::<clap_event_param_value>(), 0, CLAP_EVENT_PARAM_VALUE), param_id: id, cookie: std::ptr::null_mut(), note_id: -1, port_index: -1, channel: -1, key: -1, value: v };
            list.push(AnyEvent { param: e });
        }
        for ev in events {
            let time = ev.frame.min(n as u32 - 1);
            let ch = (ev.channel & 15) as i16;
            let note = |kind: u16, key: u8, vel: f64| clap_event_note { header: header(std::mem::size_of::<clap_event_note>(), time, kind), note_id: -1, port_index: 0, channel: ch, key: key as i16, velocity: vel };
            let midi = |d: [u8; 3]| clap_event_midi { header: header(std::mem::size_of::<clap_event_midi>(), time, CLAP_EVENT_MIDI), port_index: 0, data: d };
            let e = match ev.msg {
                MidiMsg::NoteOn { pitch, velocity } if !self.midi_notes => AnyEvent { note: note(CLAP_EVENT_NOTE_ON, pitch, velocity as f64 / 127.0) },
                MidiMsg::NoteOff { pitch, velocity } if !self.midi_notes => AnyEvent { note: note(CLAP_EVENT_NOTE_OFF, pitch, velocity as f64 / 127.0) },
                m => AnyEvent { midi: midi(m.bytes(ev.channel).0) },
            };
            if list.len() < list.capacity() {
                list.push(e);
            }
        }
        // Tempo.
        let secs = t.ppq_position * 60.0 / t.bpm.max(1.0);
        let mut flags = CLAP_TRANSPORT_HAS_TEMPO | CLAP_TRANSPORT_HAS_BEATS_TIMELINE | CLAP_TRANSPORT_HAS_SECONDS_TIMELINE | CLAP_TRANSPORT_HAS_TIME_SIGNATURE;
        if t.playing {
            flags |= CLAP_TRANSPORT_IS_PLAYING;
        }
        if t.cycle.is_some() {
            flags |= CLAP_TRANSPORT_IS_LOOP_ACTIVE;
        }
        let beats = |b: f64| (b * CLAP_BEATTIME_FACTOR as f64) as i64;
        let transport = clap_event_transport {
            header: header(std::mem::size_of::<clap_event_transport>(), 0, CLAP_EVENT_TRANSPORT),
            flags,
            song_pos_beats: beats(t.ppq_position),
            song_pos_seconds: (secs * CLAP_SECTIME_FACTOR as f64) as i64,
            tempo: t.bpm,
            tempo_inc: 0.0,
            loop_start_beats: beats(t.cycle.map(|c| c.0).unwrap_or(0.0)),
            loop_end_beats: beats(t.cycle.map(|c| c.1).unwrap_or(0.0)),
            loop_start_seconds: 0,
            loop_end_seconds: 0,
            bar_start: beats(t.bar_start_ppq),
            bar_number: 0,
            tsig_num: t.beats_per_bar as u16,
            tsig_denom: t.beat_unit.max(1) as u16,
        };
        // Audio.
        for (bi, bus) in self.in_bufs.iter_mut().enumerate() {
            for (ci, ch) in bus.iter_mut().enumerate() {
                match (bi, ci) {
                    (0, 0) => ch[..n].copy_from_slice(&left[..n]),
                    (0, 1) => ch[..n].copy_from_slice(&right[..n]),
                    _ => ch[..n].iter_mut().for_each(|v| *v = 0.0),
                }
            }
        }
        for bus in self.out_bufs.iter_mut() {
            for ch in bus.iter_mut() {
                ch[..n].iter_mut().for_each(|v| *v = 0.0);
            }
        }
        self.out_list.params.clear();
        self.out_list.begin.clear();
        self.out_list.end.clear();
        let proc_ = clap_process {
            steady_time: self.steady,
            frames_count: n as u32,
            transport: &transport,
            audio_inputs: if self.in_audio.is_empty() { std::ptr::null() } else { self.in_audio.as_ptr() },
            audio_outputs: self.out_audio.as_mut_ptr(),
            audio_inputs_count: self.in_audio.len() as u32,
            audio_outputs_count: self.out_audio.len() as u32,
            in_events: &self.in_events,
            out_events: &self.out_events,
        };
        unsafe {
            if let Some(p) = (*plugin).process {
                p(plugin, &proc_);
            }
        }
        self.steady += n as i64;
        let main = &self.out_bufs[0];
        left[..n].copy_from_slice(&main[0][..n]);
        right[..n].copy_from_slice(&main[main.len().min(2) - 1][..n]);
        // Modifiche fatte nell'interfaccia del plug-in (per Sonora: valori normalizzati).
        if !self.out_list.params.is_empty() || !self.out_list.begin.is_empty() || !self.out_list.end.is_empty() {
            let h = &self.core.host;
            if let Ok(mut q) = h.edits.try_lock() {
                for &(id, v) in &self.out_list.params {
                    if q.len() < 4096 {
                        q.push((id, self.core.to_norm(id, v)));
                    }
                }
            }
            if let Ok(mut t) = h.touched.try_lock() {
                for id in &self.out_list.begin {
                    if !t.contains(id) {
                        t.push(*id);
                    }
                }
                t.retain(|x| !self.out_list.end.contains(x));
            }
        }
    }

    fn set_param(&mut self, id: u32, value: f64) {
        let v = self.core.to_plain(id, value);
        if let Some(e) = self.auto.iter_mut().find(|e| e.0 == id) {
            e.1 = v;
        } else if self.auto.len() < self.auto.capacity() {
            self.auto.push((id, v));
        }
    }

    fn latency(&self) -> u32 {
        self.core.latency.load(Ordering::Relaxed)
    }

    fn aux_outputs(&self) -> usize {
        if self.multi_out { self.out_bufs.len() - 1 } else { 0 }
    }

    fn aux_output(&self, pair: usize) -> Option<(&[f32], &[f32])> {
        let b = self.out_bufs.get(pair + 1)?;
        let l = b.first()?;
        let r = b.get(1).unwrap_or(l);
        Some((&l[..], &r[..]))
    }
}

impl Drop for ClapProcessor {
    fn drop(&mut self) {
        if self.started {
            unsafe {
                if let Some(s) = (*self.core.plugin).stop_processing {
                    s(self.core.plugin);
                }
            }
        }
    }
}

impl PluginInstance for ClapInstance {
    fn get_state(&self) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        let Some(s) = self.core.ext::<clap_plugin_state>(CLAP_EXT_STATE) else { return (None, None) };
        let mut v: Vec<u8> = Vec::new();
        let stream = clap_ostream { ctx: &mut v as *mut Vec<u8> as *mut c_void, write: Some(write_cb) };
        let ok = unsafe { (*s).save.is_some_and(|f| f(self.core.plugin, &stream)) };
        (ok.then_some(v), None)
    }

    fn set_parameter(&self, id: u32, v: f64) {
        let plain = self.core.to_plain(id, v);
        if let Ok(mut q) = self.pending.lock() {
            q.push((id, plain));
        }
        if let Ok(mut q) = self.core.host.edits.lock() {
            q.push((id, v));
        }
    }

    fn params(&self) -> Vec<ParamInfo> {
        let Some(p) = self.core.params else { return Vec::new() };
        let mut v = Vec::new();
        unsafe {
            let n = (*p).count.map(|c| c(self.core.plugin)).unwrap_or(0);
            for i in 0..n {
                let mut info: clap_param_info = std::mem::zeroed();
                if !(*p).get_info.is_some_and(|g| g(self.core.plugin, i, &mut info)) {
                    continue;
                }
                if info.flags & CLAP_PARAM_IS_HIDDEN != 0 {
                    continue;
                }
                let stepped = info.flags & CLAP_PARAM_IS_STEPPED != 0;
                v.push(ParamInfo {
                    id: info.id,
                    title: cbuf(&info.name),
                    units: String::new(),
                    default: self.core.to_norm(info.id, info.default_value),
                    steps: if stepped { (info.max_value - info.min_value).round() as i32 } else { 0 },
                    automatable: info.flags & CLAP_PARAM_IS_AUTOMATABLE != 0,
                });
            }
        }
        v
    }

    fn param_value(&self, id: u32) -> f64 {
        let Some(p) = self.core.params else { return 0.0 };
        let mut v = 0.0;
        unsafe {
            if (*p).get_value.is_some_and(|g| g(self.core.plugin, id, &mut v)) {
                return self.core.to_norm(id, v);
            }
        }
        0.0
    }

    fn param_text(&self, id: u32, v: f64) -> String {
        let Some(p) = self.core.params else { return String::new() };
        let mut buf = [0 as c_char; 128];
        unsafe {
            if (*p).value_to_text.is_some_and(|f| f(self.core.plugin, id, self.core.to_plain(id, v), buf.as_mut_ptr(), buf.len() as u32)) {
                return cbuf(&buf);
            }
        }
        format!("{:.2}", self.core.to_plain(id, v))
    }

    fn show_value(&self, _id: u32, _v: f64) {
        // Il plug-in riceve i valori dell'automazione nel processo e aggiorna da sé la sua interfaccia.
    }

    fn take_edits(&self) -> Vec<(u32, f64)> {
        self.core.host.edits.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
    }

    fn touched(&self) -> Vec<u32> {
        self.core.host.touched.lock().map(|t| t.clone()).unwrap_or_default()
    }

    fn output_buses(&self) -> usize {
        match self.core.ext::<clap_plugin_audio_ports>(CLAP_EXT_AUDIO_PORTS) {
            Some(a) => unsafe { ((*a).count.map(|c| c(self.core.plugin, false)).unwrap_or(1) as usize).saturating_sub(1) },
            None => 0,
        }
    }

    fn open_editor(&mut self, title: &str) -> Result<(), String> {
        if let Some(w) = &self.window {
            if w.is_open() {
                w.show();
                return Ok(());
            }
        }
        self.close_editor();
        let gui = self.gui.ok_or(engine::lang::tx("questo plug-in non ha un'interfaccia grafica", "this plug-in has no graphical interface"))?;
        let plugin = self.core.plugin;
        unsafe {
            let api = CLAP_WINDOW_API_WIN32;
            if !(*gui).is_api_supported.is_some_and(|f| f(plugin, api.as_ptr(), false)) {
                return Err(engine::lang::tx("interfaccia non compatibile con Windows", "editor not compatible with Windows").into());
            }
            if !(*gui).create.is_some_and(|f| f(plugin, api.as_ptr(), false)) {
                return Err(engine::lang::tx("il plug-in non ha aperto la sua interfaccia", "the plug-in did not open its editor").into());
            }
            self.gui_created = true;
            let (mut w, mut h) = (640u32, 480u32);
            if let Some(gs) = (*gui).get_size {
                gs(plugin, &mut w, &mut h);
            }
            let win = HostWindow::create(title, w as i32, h as i32)?;
            let cw = clap_window { api: api.as_ptr(), specific: clap_window_handle { win32: win.hwnd() as *mut c_void } };
            if !(*gui).set_parent.is_some_and(|f| f(plugin, &cw)) {
                return Err(engine::lang::tx("il plug-in non ha aperto la sua interfaccia", "the plug-in did not open its editor").into());
            }
            if let Some(s) = (*gui).show {
                s(plugin);
            }
            win.show();
            self.window = Some(win);
        }
        Ok(())
    }

    fn editor_open(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.is_open())
    }

    fn close_editor(&mut self) {
        if self.gui_created {
            if let Some(gui) = self.gui {
                unsafe {
                    if let Some(d) = (*gui).destroy {
                        d(self.core.plugin);
                    }
                }
            }
            self.gui_created = false;
        }
        self.window = None;
    }

    fn poll(&mut self) {
        let core = self.core.clone();
        let h = &core.host;
        if h.callback.swap(false, Ordering::Relaxed) {
            unsafe {
                if let Some(f) = (*self.core.plugin).on_main_thread {
                    f(self.core.plugin);
                }
            }
        }
        if h.latency_changed.swap(false, Ordering::Relaxed) {
            if let Some(l) = self.core.ext::<clap_plugin_latency>(CLAP_EXT_LATENCY) {
                unsafe { self.core.latency.store((*l).get.map(|g| g(self.core.plugin)).unwrap_or(0), Ordering::Relaxed) };
            }
        }
        if self.window.as_ref().is_some_and(|w| !w.is_open()) || h.gui_closed.swap(false, Ordering::Relaxed) {
            self.close_editor();
        }
        let r = h.resize.swap(0, Ordering::Relaxed);
        if r != 0 {
            if let Some(w) = &self.window {
                w.resize((r >> 32) as i32, (r & 0xffff_ffff) as i32);
            }
        }
    }
}

impl Drop for ClapInstance {
    fn drop(&mut self) {
        self.close_editor();
    }
}
