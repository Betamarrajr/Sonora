//! Collaudo dell'host VST2 e CLAP con i plug-in di prova (compilati con
//! `cargo build -p sonora-testvst2 -p sonora-testclap`).

use engine::{MidiEvent, MidiMsg, PluginFormat, PluginRef, Transport};
use std::path::PathBuf;

fn lib(name: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/debug");
    let p = dir.join(format!("lib{name}.so"));
    if p.exists() { Some(p) } else { eprintln!("manca {}: test saltato", p.display()); None }
}

fn transport() -> Transport {
    Transport { playing: true, bpm: 97.0, ppq_position: 0.0, beats_per_bar: 4, beat_unit: 4, bar_start_ppq: 0.0, sample_rate: 48000.0, cycle: None }
}

fn pref(path: &PathBuf, id: &str, format: PluginFormat) -> PluginRef {
    PluginRef { uid: 1, name: "t".into(), vendor: String::new(), path: path.to_string_lossy().into_owned(), class_id: id.into(), is_instrument: true, state: None, controller_state: None, bypass: false, format }
}

fn run(proc_: &mut dyn engine::PluginProcessor) -> (f32, f32) {
    let ev = [MidiEvent { frame: 10, msg: MidiMsg::NoteOn { pitch: 69, velocity: 100 }, channel: 0 }];
    let (mut l, mut r) = (vec![0.0f32; 128], vec![0.0f32; 128]);
    proc_.process(&ev, &transport(), &mut l, &mut r);
    assert!(l[..10].iter().all(|v| *v == 0.0), "la nota deve iniziare al campione 10");
    let mut peak = l.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    for _ in 0..4 {
        proc_.process(&[], &transport(), &mut l, &mut r);
        peak = peak.max(l.iter().fold(0.0f32, |a, v| a.max(v.abs())));
    }
    let aux = proc_.aux_output(0).map(|(a, _)| a.iter().fold(0.0f32, |m, v| m.max(v.abs()))).unwrap_or(0.0);
    (peak, aux)
}

#[test]
fn vst2_host_loads_scans_plays_and_saves() {
    let Some(p) = lib("sonora_testvst2") else { return };
    let info = plughost::scan(PluginFormat::Vst2, &p).unwrap();
    assert_eq!(info.len(), 1);
    assert_eq!(info[0].name, "Sonora Test VST2");
    assert!(info[0].is_instrument);
    let (inst, mut proc_) = plughost::load(&pref(&p, &info[0].class_id, PluginFormat::Vst2), 48000.0, 128, false).unwrap();
    assert_eq!(proc_.latency(), 64);
    assert_eq!(proc_.aux_outputs(), 1);
    assert_eq!(inst.output_buses(), 1);
    let (peak, aux) = run(proc_.as_mut());
    assert!(peak > 0.2, "{peak}");
    assert!((aux - peak * 0.5).abs() < 0.02, "{aux} {peak}");
    // Parametri e automazione.
    let ps = inst.params();
    assert_eq!(ps[0].title, "Gain");
    proc_.set_param(0, 0.5);
    let (mut l, mut r) = (vec![0.0f32; 128], vec![0.0f32; 128]);
    proc_.process(&[], &transport(), &mut l, &mut r);
    assert!((inst.param_value(0) - 0.5).abs() < 1e-6);
    // Stato (chunk).
    let (st, _) = inst.get_state();
    let st = st.unwrap();
    assert_eq!(&st[..8], b"VST2CHNK");
    drop(proc_);
    drop(inst);
}

#[test]
fn clap_host_loads_scans_plays_and_reports_edits() {
    let Some(p) = lib("sonora_testclap") else { return };
    let info = plughost::scan(PluginFormat::Clap, &p).unwrap();
    assert_eq!(info.len(), 1);
    assert_eq!(info[0].class_id, "org.sonora.testclap");
    assert!(info[0].is_instrument);
    let (inst, mut proc_) = plughost::load(&pref(&p, &info[0].class_id, PluginFormat::Clap), 48000.0, 128, false).unwrap();
    assert_eq!(proc_.latency(), 32);
    assert_eq!(proc_.aux_outputs(), 1);
    let (peak, aux) = run(proc_.as_mut());
    // Il plug-in porta il Gain a 1,5 al primo blocco.
    assert!(peak > 0.3, "{peak}");
    assert!((aux - peak * 0.5).abs() < 0.02);
    let edits = inst.take_edits();
    assert!(edits.iter().any(|(id, v)| *id == 7 && (*v - 0.75).abs() < 1e-9), "{edits:?}");
    assert_eq!(inst.touched(), vec![7]);
    let ps = inst.params();
    assert_eq!(ps[0].title, "Gain");
    assert!((inst.param_value(7) - 0.75).abs() < 1e-9);
    assert_eq!(inst.param_text(7, 0.5), "1.0x");
    // Automazione: 0,25 normalizzato = 0,5 reale.
    proc_.set_param(7, 0.25);
    let (mut l, mut r) = (vec![0.0f32; 128], vec![0.0f32; 128]);
    proc_.process(&[], &transport(), &mut l, &mut r);
    assert!((inst.param_value(7) - 0.25).abs() < 1e-9);
    // Stato.
    let (st, _) = inst.get_state();
    assert_eq!(st.unwrap(), 0.5f64.to_le_bytes().to_vec());
}
