//! Plug-in VST2 di prova per l'host di Sonora: un synth sinusoidale con un parametro (Gain),
//! stato a "chunk", latenza dichiarata di 64 campioni e due coppie di uscite (la seconda a metà volume).

#![allow(clippy::missing_safety_doc)]

use std::ffi::c_void;

type Dispatcher = unsafe extern "C" fn(*mut AEffect, i32, i32, isize, *mut c_void, f32) -> isize;
type ProcessFn = unsafe extern "C" fn(*mut AEffect, *const *const f32, *mut *mut f32, i32);
type SetParam = unsafe extern "C" fn(*mut AEffect, i32, f32);
type GetParam = unsafe extern "C" fn(*mut AEffect, i32) -> f32;
type HostCb = unsafe extern "C" fn(*mut AEffect, i32, i32, isize, *mut c_void, f32) -> isize;

#[repr(C)]
pub struct AEffect {
    magic: i32,
    dispatcher: Option<Dispatcher>,
    process: *const c_void,
    set_parameter: Option<SetParam>,
    get_parameter: Option<GetParam>,
    num_programs: i32,
    num_params: i32,
    num_inputs: i32,
    num_outputs: i32,
    flags: i32,
    reserved1: isize,
    reserved2: isize,
    initial_delay: i32,
    real_qualities: i32,
    off_qualities: i32,
    io_ratio: f32,
    object: *mut c_void,
    user: *mut c_void,
    unique_id: i32,
    version: i32,
    process_replacing: Option<ProcessFn>,
    process_double_replacing: *const c_void,
    future: [u8; 56],
}

#[repr(C)]
struct VstMidiEvent {
    kind: i32,
    byte_size: i32,
    delta_frames: i32,
    flags: i32,
    note_length: i32,
    note_offset: i32,
    midi_data: [u8; 4],
    detune: i8,
    note_off_velocity: u8,
    reserved1: u8,
    reserved2: u8,
}

#[repr(C)]
struct VstEvents {
    num_events: i32,
    reserved: isize,
    events: [*mut VstMidiEvent; 2],
}

#[repr(C)]
struct VstTimeInfo {
    sample_pos: f64,
    sample_rate: f64,
    nano_seconds: f64,
    ppq_pos: f64,
    tempo: f64,
}

struct Plugin {
    effect: AEffect,
    host: HostCb,
    gain: f32,
    sr: f32,
    /// Note tenute: (altezza, fase).
    voices: Vec<(u8, f32)>,
    /// Eventi del blocco: (campione, nota, on).
    pending: Vec<(usize, u8, bool)>,
    chunk: Vec<u8>,
    /// Tempo letto dall'host (audioMasterGetTime) nell'ultimo blocco.
    tempo: f64,
}

unsafe fn plugin<'a>(e: *mut AEffect) -> &'a mut Plugin {
    unsafe { &mut *((*e).object as *mut Plugin) }
}

fn write_str(ptr: *mut c_void, s: &str) {
    let b = s.as_bytes();
    unsafe {
        std::ptr::copy_nonoverlapping(b.as_ptr(), ptr as *mut u8, b.len());
        *(ptr as *mut u8).add(b.len()) = 0;
    }
}

unsafe extern "C" fn dispatcher(e: *mut AEffect, op: i32, index: i32, value: isize, ptr: *mut c_void, opt: f32) -> isize {
    let p = unsafe { plugin(e) };
    match op {
        1 => {
            // effClose
            drop(unsafe { Box::from_raw(p as *mut Plugin) });
            1
        }
        6 => {
            write_str(ptr, "dB");
            0
        }
        7 => {
            write_str(ptr, &format!("{:.2}", p.gain));
            0
        }
        8 => {
            write_str(ptr, "Gain");
            0
        }
        10 => {
            p.sr = opt;
            0
        }
        23 => {
            p.chunk = p.gain.to_le_bytes().to_vec();
            unsafe { *(ptr as *mut *mut c_void) = p.chunk.as_mut_ptr() as *mut c_void };
            p.chunk.len() as isize
        }
        24 => {
            let d = unsafe { std::slice::from_raw_parts(ptr as *const u8, value as usize) };
            if d.len() >= 4 {
                p.gain = f32::from_le_bytes([d[0], d[1], d[2], d[3]]);
            }
            0
        }
        25 => {
            let ev = unsafe { &*(ptr as *const VstEvents) };
            for k in 0..ev.num_events as usize {
                let m = unsafe { &*(*ev.events.as_ptr().add(k)) };
                if m.kind != 1 {
                    continue;
                }
                let st = m.midi_data[0] & 0xf0;
                let on = st == 0x90 && m.midi_data[2] > 0;
                if st == 0x90 || st == 0x80 {
                    p.pending.push((m.delta_frames.max(0) as usize, m.midi_data[1], on));
                }
            }
            1
        }
        35 => 2,
        45 => {
            write_str(ptr, "Sonora Test VST2");
            1
        }
        47 => {
            write_str(ptr, "Sonora");
            1
        }
        48 => {
            write_str(ptr, "Sonora Test VST2");
            1
        }
        _ => {
            let _ = index;
            0
        }
    }
}

unsafe extern "C" fn set_parameter(e: *mut AEffect, i: i32, v: f32) {
    if i == 0 {
        unsafe { plugin(e) }.gain = v;
    }
}

unsafe extern "C" fn get_parameter(e: *mut AEffect, i: i32) -> f32 {
    if i == 0 { unsafe { plugin(e) }.gain } else { 0.0 }
}

unsafe extern "C" fn process_replacing(e: *mut AEffect, _ins: *const *const f32, outs: *mut *mut f32, n: i32) {
    let p = unsafe { plugin(e) };
    let n = n.max(0) as usize;
    // Tempo dall'host.
    let ti = unsafe { (p.host)(e, 7, 0, 0, std::ptr::null_mut(), 0.0) } as *const VstTimeInfo;
    if !ti.is_null() {
        p.tempo = unsafe { (*ti).tempo };
    }
    let o: Vec<&mut [f32]> = (0..4).map(|c| unsafe { std::slice::from_raw_parts_mut(*outs.add(c), n) }).collect();
    let mut o = o;
    let mut pending = std::mem::take(&mut p.pending);
    pending.sort_by_key(|x| x.0);
    let mut k = 0;
    for i in 0..n {
        while k < pending.len() && pending[k].0 <= i {
            let (_, note, on) = pending[k];
            if on {
                p.voices.push((note, 0.0));
            } else {
                p.voices.retain(|v| v.0 != note);
            }
            k += 1;
        }
        let mut s = 0.0;
        for v in p.voices.iter_mut() {
            let f = 440.0 * 2f32.powf((v.0 as f32 - 69.0) / 12.0);
            s += (v.1 * std::f32::consts::TAU).sin() * 0.25;
            v.1 = (v.1 + f / p.sr.max(1.0)) % 1.0;
        }
        s *= p.gain;
        o[0][i] = s;
        o[1][i] = s;
        o[2][i] = s * 0.5;
        o[3][i] = s * 0.5;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn VSTPluginMain(host: HostCb) -> *mut AEffect {
    let p = Box::new(Plugin {
        effect: AEffect {
            magic: i32::from_be_bytes(*b"VstP"),
            dispatcher: Some(dispatcher),
            process: std::ptr::null(),
            set_parameter: Some(set_parameter),
            get_parameter: Some(get_parameter),
            num_programs: 1,
            num_params: 1,
            num_inputs: 0,
            num_outputs: 4,
            flags: (1 << 4) | (1 << 5) | (1 << 8),
            reserved1: 0,
            reserved2: 0,
            initial_delay: 64,
            real_qualities: 0,
            off_qualities: 0,
            io_ratio: 1.0,
            object: std::ptr::null_mut(),
            user: std::ptr::null_mut(),
            unique_id: i32::from_be_bytes(*b"SnT2"),
            version: 1,
            process_replacing: Some(process_replacing),
            process_double_replacing: std::ptr::null(),
            future: [0; 56],
        },
        host,
        gain: 1.0,
        sr: 44100.0,
        voices: Vec::new(),
        pending: Vec::new(),
        chunk: Vec::new(),
        tempo: 0.0,
    });
    // La versione dell'host deve essere quella del VST 2.4.
    let v = unsafe { host(std::ptr::null_mut(), 1, 0, 0, std::ptr::null_mut(), 0.0) };
    let raw = Box::into_raw(p);
    unsafe {
        (*raw).effect.object = raw as *mut c_void;
        if v < 2400 {
            (*raw).effect.num_params = 0;
        }
        &mut (*raw).effect
    }
}

/// Tempo visto dall'ultima istanza (solo per i test: letto con `dlsym`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sonora_test_tempo(e: *mut AEffect) -> f64 {
    unsafe { plugin(e) }.tempo
}
