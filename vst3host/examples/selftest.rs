//! Collaudo dell'host con un plug-in reale: `selftest <percorso.vst3|.so|.dll> [--editor]`.
use engine::{MidiEvent, MidiMsg, PluginProcessor, Transport};
use vst3host::*;

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
}

fn main() {
    let path = std::env::args().nth(1).expect("percorso del plug-in");
    let want_editor = std::env::args().any(|a| a == "--editor");
    let classes = scan_path(std::path::Path::new(&path)).expect("scansione");
    for c in &classes {
        println!("CLASSE {} | {} | strumento={} | {}", c.name, c.vendor, c.is_instrument, c.sub_categories);
    }
    let inst = classes.iter().find(|c| c.is_instrument).expect("nessuno strumento");
    let opts = LoadOptions { path: &path, class_id: &inst.class_id, sample_rate: 48000.0, max_block: 128, offline: false, state: None, controller_state: None, multi_out: true };
    let (mut ui, mut proc_) = Vst3Instance::load(&opts).expect("caricamento");
    println!("CARICATO {} parametri={}", ui.name, ui.parameter_count());
    let t = Transport { playing: true, bpm: 120.0, ppq_position: 0.0, beats_per_bar: 4, beat_unit: 4, bar_start_ppq: 0.0, sample_rate: 48000.0, cycle: None };
    let (mut l, mut r) = (vec![0.0f32; 128], vec![0.0f32; 128]);
    proc_.process(&[], &t, &mut l, &mut r);
    println!("SILENZIO rms={:.4}", rms(&l));
    proc_.process(&[MidiEvent { frame: 0, msg: MidiMsg::NoteOn { pitch: 69, velocity: 127 }, channel: 0 }], &t, &mut l, &mut r);
    let mut acc = Vec::new();
    for _ in 0..20 {
        proc_.process(&[], &t, &mut l, &mut r);
        acc.extend_from_slice(&l);
    }
    println!("NOTA rms={:.4}", rms(&acc));
    proc_.process(&[MidiEvent { frame: 0, msg: MidiMsg::Cc { cc: 7, value: 0 }, channel: 0 }], &t, &mut l, &mut r);
    proc_.process(&[], &t, &mut l, &mut r);
    println!("CC7=0 rms={:.4}", rms(&l));
    ui.set_parameter(0, 1.0);
    proc_.process(&[], &t, &mut l, &mut r);
    println!("PARAM=1 rms={:.4}", rms(&l));
    let (st, _) = ui.get_state();
    println!("STATO {:?}", st);
    drop(proc_);
    let (st, cst) = ui.get_state();
    drop(ui);
    let opts2 = LoadOptions { state: st.as_deref(), controller_state: cst.as_deref(), ..opts };
    let (ui2, mut p2) = Vst3Instance::load(&opts2).expect("ricaricamento");
    p2.process(&[MidiEvent { frame: 0, msg: MidiMsg::NoteOn { pitch: 69, velocity: 127 }, channel: 0 }], &t, &mut l, &mut r);
    let mut acc = Vec::new();
    for _ in 0..20 {
        p2.process(&[], &t, &mut l, &mut r);
        acc.extend_from_slice(&l);
    }
    println!("RIPRISTINATO rms={:.4}", rms(&acc));
    drop(p2);
    drop(ui2);
    if want_editor {
        let (mut ui, _p) = Vst3Instance::load(&opts).expect("caricamento");
        match ui.open_editor("Sonora — prova editor") {
            Ok(()) => println!("EDITOR aperto"),
            Err(e) => println!("EDITOR errore: {e}"),
        }
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            let start = std::time::Instant::now();
            let mut msg: MSG = std::mem::zeroed();
            while start.elapsed().as_secs() < 15 && ui.editor_open() {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        ui.close_editor();
        println!("EDITOR chiuso");
    }
    println!("FINE");
}
