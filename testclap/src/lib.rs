//! Plug-in CLAP di prova per l'host di Sonora: synth sinusoidale con un parametro (Gain, 0..2),
//! stato, latenza di 32 campioni e due porte di uscita stereo (la seconda a metà volume).
//! Al primo blocco segnala una modifica del Gain come se l'utente l'avesse fatta nella sua interfaccia.

#![allow(clippy::missing_safety_doc)]

use std::ffi::{CStr, c_char, c_void};

use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::*;
use clap_sys::ext::audio_ports::*;
use clap_sys::ext::latency::*;
use clap_sys::ext::note_ports::*;
use clap_sys::ext::params::*;
use clap_sys::ext::state::*;
use clap_sys::factory::plugin_factory::*;
use clap_sys::host::clap_host;
use clap_sys::plugin::{clap_plugin, clap_plugin_descriptor};
use clap_sys::process::*;
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::CLAP_VERSION;

const GAIN_ID: u32 = 7;

struct Plug {
    plugin: clap_plugin,
    _host: *const clap_host,
    gain: f64,
    sr: f64,
    voices: Vec<(i16, f32)>,
    sent_edit: bool,
}

#[repr(transparent)]
struct Sync<T>(T);
unsafe impl<T> std::marker::Sync for Sync<T> {}

static FEATURES: Sync<[*const c_char; 3]> = Sync([c"instrument".as_ptr(), c"synthesizer".as_ptr(), std::ptr::null()]);

static DESC: Sync<clap_plugin_descriptor> = Sync(clap_plugin_descriptor {
    clap_version: CLAP_VERSION,
    id: c"org.sonora.testclap".as_ptr(),
    name: c"Sonora Test CLAP".as_ptr(),
    vendor: c"Sonora".as_ptr(),
    url: c"".as_ptr(),
    manual_url: c"".as_ptr(),
    support_url: c"".as_ptr(),
    version: c"1.0".as_ptr(),
    description: c"".as_ptr(),
    features: &FEATURES.0 as *const [*const c_char; 3] as *const *const c_char,
});

unsafe fn me<'a>(p: *const clap_plugin) -> &'a mut Plug {
    unsafe { &mut *((*p).plugin_data as *mut Plug) }
}

unsafe extern "C" fn p_init(_p: *const clap_plugin) -> bool {
    true
}
unsafe extern "C" fn p_destroy(p: *const clap_plugin) {
    drop(unsafe { Box::from_raw((*p).plugin_data as *mut Plug) });
}
unsafe extern "C" fn p_activate(p: *const clap_plugin, sr: f64, _min: u32, _max: u32) -> bool {
    unsafe { me(p) }.sr = sr;
    true
}
unsafe extern "C" fn p_deactivate(_p: *const clap_plugin) {}
unsafe extern "C" fn p_start(_p: *const clap_plugin) -> bool {
    true
}
unsafe extern "C" fn p_stop(_p: *const clap_plugin) {}
unsafe extern "C" fn p_reset(_p: *const clap_plugin) {}

unsafe extern "C" fn p_process(p: *const clap_plugin, pr: *const clap_process) -> clap_process_status {
    let s = unsafe { me(p) };
    let pr = unsafe { &*pr };
    let n = pr.frames_count as usize;
    let ins = unsafe { &*pr.in_events };
    let count = unsafe { ins.size.map(|f| f(ins)).unwrap_or(0) };
    let mut evs: Vec<(u32, *const clap_event_header)> = (0..count).map(|i| unsafe { ins.get.unwrap()(ins, i) }).map(|h| (unsafe { (*h).time }, h)).collect();
    evs.sort_by_key(|e| e.0);
    let outs = unsafe { std::slice::from_raw_parts_mut(pr.audio_outputs, pr.audio_outputs_count as usize) };
    let mut k = 0;
    for i in 0..n {
        while k < evs.len() && evs[k].0 as usize <= i {
            let h = evs[k].1;
            unsafe {
                match (*h).type_ {
                    CLAP_EVENT_NOTE_ON => {
                        let e = &*(h as *const clap_event_note);
                        s.voices.push((e.key, 0.0));
                    }
                    CLAP_EVENT_NOTE_OFF => {
                        let e = &*(h as *const clap_event_note);
                        s.voices.retain(|v| v.0 != e.key);
                    }
                    CLAP_EVENT_PARAM_VALUE => {
                        let e = &*(h as *const clap_event_param_value);
                        if e.param_id == GAIN_ID {
                            s.gain = e.value;
                        }
                    }
                    _ => {}
                }
            }
            k += 1;
        }
        let mut v = 0.0f32;
        for vo in s.voices.iter_mut() {
            let f = 440.0 * 2f32.powf((vo.0 as f32 - 69.0) / 12.0);
            v += (vo.1 * std::f32::consts::TAU).sin() * 0.25;
            vo.1 = (vo.1 + f / s.sr as f32) % 1.0;
        }
        v *= s.gain as f32;
        for (b, out) in outs.iter_mut().enumerate() {
            let g = if b == 0 { 1.0 } else { 0.5 };
            for c in 0..out.channel_count as usize {
                unsafe { *(*out.data32.add(c)).add(i) = v * g };
            }
        }
    }
    // Primo blocco: una modifica "dall'interfaccia" (gesto + valore).
    if !s.sent_edit {
        s.sent_edit = true;
        s.gain = 1.5;
        let out = unsafe { &*pr.out_events };
        let hdr = |t: u16, size: usize| clap_event_header { size: size as u32, time: 0, space_id: CLAP_CORE_EVENT_SPACE_ID, type_: t, flags: 0 };
        let b = clap_event_param_gesture { header: hdr(CLAP_EVENT_PARAM_GESTURE_BEGIN, std::mem::size_of::<clap_event_param_gesture>()), param_id: GAIN_ID };
        let val = clap_event_param_value { header: hdr(CLAP_EVENT_PARAM_VALUE, std::mem::size_of::<clap_event_param_value>()), param_id: GAIN_ID, cookie: std::ptr::null_mut(), note_id: -1, port_index: -1, channel: -1, key: -1, value: 1.5 };
        unsafe {
            out.try_push.unwrap()(out, &b.header);
            out.try_push.unwrap()(out, &val.header);
        }
    }
    CLAP_PROCESS_CONTINUE
}

// ---- estensioni

unsafe extern "C" fn par_count(_p: *const clap_plugin) -> u32 {
    1
}
unsafe extern "C" fn par_info(_p: *const clap_plugin, i: u32, info: *mut clap_param_info) -> bool {
    if i != 0 {
        return false;
    }
    let info = unsafe { &mut *info };
    info.id = GAIN_ID;
    info.flags = CLAP_PARAM_IS_AUTOMATABLE;
    info.cookie = std::ptr::null_mut();
    for (d, c) in info.name.iter_mut().zip(b"Gain\0".iter()) {
        *d = *c as c_char;
    }
    info.module[0] = 0;
    info.min_value = 0.0;
    info.max_value = 2.0;
    info.default_value = 1.0;
    true
}
unsafe extern "C" fn par_value(p: *const clap_plugin, id: u32, out: *mut f64) -> bool {
    if id != GAIN_ID {
        return false;
    }
    unsafe { *out = me(p).gain };
    true
}
unsafe extern "C" fn par_text(_p: *const clap_plugin, _id: u32, v: f64, buf: *mut c_char, cap: u32) -> bool {
    let s = format!("{:.1}x\0", v);
    let n = s.len().min(cap as usize);
    unsafe { std::ptr::copy_nonoverlapping(s.as_ptr() as *const c_char, buf, n) };
    true
}
unsafe extern "C" fn par_from_text(_p: *const clap_plugin, _id: u32, _t: *const c_char, _v: *mut f64) -> bool {
    false
}
unsafe extern "C" fn par_flush(_p: *const clap_plugin, _i: *const clap_input_events, _o: *const clap_output_events) {}

static PARAMS: clap_plugin_params = clap_plugin_params { count: Some(par_count), get_info: Some(par_info), get_value: Some(par_value), value_to_text: Some(par_text), text_to_value: Some(par_from_text), flush: Some(par_flush) };

unsafe extern "C" fn st_save(p: *const clap_plugin, s: *const clap_ostream) -> bool {
    let g = unsafe { me(p) }.gain.to_le_bytes();
    unsafe { (*s).write.unwrap()(s, g.as_ptr() as *const c_void, 8) == 8 }
}
unsafe extern "C" fn st_load(p: *const clap_plugin, s: *const clap_istream) -> bool {
    let mut g = [0u8; 8];
    let n = unsafe { (*s).read.unwrap()(s, g.as_mut_ptr() as *mut c_void, 8) };
    if n == 8 {
        unsafe { me(p) }.gain = f64::from_le_bytes(g);
    }
    n == 8
}
static STATE: clap_plugin_state = clap_plugin_state { save: Some(st_save), load: Some(st_load) };

unsafe extern "C" fn lat_get(_p: *const clap_plugin) -> u32 {
    32
}
static LATENCY: clap_plugin_latency = clap_plugin_latency { get: Some(lat_get) };

unsafe extern "C" fn ap_count(_p: *const clap_plugin, input: bool) -> u32 {
    if input { 0 } else { 2 }
}
unsafe extern "C" fn ap_get(_p: *const clap_plugin, i: u32, input: bool, info: *mut clap_audio_port_info) -> bool {
    if input || i > 1 {
        return false;
    }
    let info = unsafe { &mut *info };
    info.id = i;
    info.name[0] = 0;
    info.flags = if i == 0 { CLAP_AUDIO_PORT_IS_MAIN } else { 0 };
    info.channel_count = 2;
    info.port_type = CLAP_PORT_STEREO.as_ptr();
    info.in_place_pair = u32::MAX;
    true
}
static AUDIO_PORTS: clap_plugin_audio_ports = clap_plugin_audio_ports { count: Some(ap_count), get: Some(ap_get) };

unsafe extern "C" fn np_count(_p: *const clap_plugin, input: bool) -> u32 {
    if input { 1 } else { 0 }
}
unsafe extern "C" fn np_get(_p: *const clap_plugin, i: u32, input: bool, info: *mut clap_note_port_info) -> bool {
    if !input || i != 0 {
        return false;
    }
    let info = unsafe { &mut *info };
    info.id = 0;
    info.supported_dialects = CLAP_NOTE_DIALECT_CLAP;
    info.preferred_dialect = CLAP_NOTE_DIALECT_CLAP;
    info.name[0] = 0;
    true
}
static NOTE_PORTS: clap_plugin_note_ports = clap_plugin_note_ports { count: Some(np_count), get: Some(np_get) };

unsafe extern "C" fn p_ext(_p: *const clap_plugin, id: *const c_char) -> *const c_void {
    let id = unsafe { CStr::from_ptr(id) };
    if id == CLAP_EXT_PARAMS {
        &PARAMS as *const _ as *const c_void
    } else if id == CLAP_EXT_STATE {
        &STATE as *const _ as *const c_void
    } else if id == CLAP_EXT_LATENCY {
        &LATENCY as *const _ as *const c_void
    } else if id == CLAP_EXT_AUDIO_PORTS {
        &AUDIO_PORTS as *const _ as *const c_void
    } else if id == CLAP_EXT_NOTE_PORTS {
        &NOTE_PORTS as *const _ as *const c_void
    } else {
        std::ptr::null()
    }
}
unsafe extern "C" fn p_main(_p: *const clap_plugin) {}

// ---- factory ed entry

unsafe extern "C" fn f_count(_f: *const clap_plugin_factory) -> u32 {
    1
}
unsafe extern "C" fn f_desc(_f: *const clap_plugin_factory, i: u32) -> *const clap_plugin_descriptor {
    if i == 0 { &DESC.0 } else { std::ptr::null() }
}
unsafe extern "C" fn f_create(_f: *const clap_plugin_factory, host: *const clap_host, id: *const c_char) -> *const clap_plugin {
    if unsafe { CStr::from_ptr(id) } != c"org.sonora.testclap" {
        return std::ptr::null();
    }
    let b = Box::new(Plug {
        plugin: clap_plugin {
            desc: &DESC.0,
            plugin_data: std::ptr::null_mut(),
            init: Some(p_init),
            destroy: Some(p_destroy),
            activate: Some(p_activate),
            deactivate: Some(p_deactivate),
            start_processing: Some(p_start),
            stop_processing: Some(p_stop),
            reset: Some(p_reset),
            process: Some(p_process),
            get_extension: Some(p_ext),
            on_main_thread: Some(p_main),
        },
        _host: host,
        gain: 1.0,
        sr: 44100.0,
        voices: Vec::new(),
        sent_edit: false,
    });
    let raw = Box::into_raw(b);
    unsafe {
        (*raw).plugin.plugin_data = raw as *mut c_void;
        &(*raw).plugin
    }
}

static FACTORY: clap_plugin_factory = clap_plugin_factory { get_plugin_count: Some(f_count), get_plugin_descriptor: Some(f_desc), create_plugin: Some(f_create) };

unsafe extern "C" fn e_init(_path: *const c_char) -> bool {
    true
}
unsafe extern "C" fn e_deinit() {}
unsafe extern "C" fn e_factory(id: *const c_char) -> *const c_void {
    if unsafe { CStr::from_ptr(id) } == CLAP_PLUGIN_FACTORY_ID { &FACTORY as *const _ as *const c_void } else { std::ptr::null() }
}

#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static clap_entry: clap_plugin_entry = clap_plugin_entry { clap_version: CLAP_VERSION, init: Some(e_init), deinit: Some(e_deinit), get_factory: Some(e_factory) };
