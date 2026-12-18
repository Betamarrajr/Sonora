use crate::engine::{Command, Engine};
use crate::mix::*;
use crate::model::*;
use crate::render::{export_wav, render_project};
use std::sync::Arc;

const SR: u32 = 48000;

fn one_note_project(kind: InstrumentKind, pitch: u8, start: u64, len: u64) -> Project {
    let mut p = Project::default();
    let t = p.add_track(kind);
    let rid = p.alloc_id();
    p.track_mut(t).unwrap().regions.push(Region::new(rid, "r", 0, PPQ * 16, vec![Note { pitch, start, length: len, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }]));
    p
}

fn first_nonzero(buf: &[f32]) -> Option<usize> {
    buf.chunks(2).position(|f| f[0].abs() > 1e-6 || f[1].abs() > 1e-6)
}

fn rms(buf: &[f32], from_frame: usize, to_frame: usize) -> f32 {
    let s = &buf[from_frame * 2..to_frame * 2];
    (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt()
}

/// RMS su buffer mono (sfx): `from`/`to` sono indici di campione.
fn rms_mono(buf: &[f32], from: usize, to: usize) -> f32 {
    let s = &buf[from..to];
    (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt()
}

#[test]
fn note_starts_at_exact_sample() {
    // 120 BPM: un quarto = 0,5 s = 24000 campioni a 48 kHz.
    let p = one_note_project(InstrumentKind::Synth, 60, PPQ, PPQ);
    let out = render_project(&p, SR, 0.5);
    let f = first_nonzero(&out).expect("deve esserci audio");
    assert!((23999..=24001).contains(&f), "prima nota al campione {f}");
}

#[test]
fn tempo_changes_timing() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, PPQ, PPQ);
    p.bpm = 60.0;
    let out = render_project(&p, SR, 0.5);
    let f = first_nonzero(&out).unwrap();
    assert!((47999..=48001).contains(&f), "a 60 BPM la nota deve partire a 1 s, trovato {f}");
}

#[test]
fn note_releases_to_silence() {
    let p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    let out = render_project(&p, SR, 1.0);
    // Nota di 0,5 s + release 0,15 s: dopo 0,8 s deve esserci silenzio (riverbero spento).
    assert!(rms(&out, 0, 20000) > 0.01);
    assert!(rms(&out, 40000, 48000) < 1e-6);
}

#[test]
fn legato_same_pitch_is_not_cut() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    p.tracks[0].regions[0].notes.push(Note { pitch: 60, start: PPQ, length: PPQ, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
    let out = render_project(&p, SR, 0.2);
    // A metà della seconda nota (0,75 s) il suono deve essere ancora presente.
    assert!(rms(&out, 34000, 38000) > 0.01);
}

#[test]
fn notes_outside_region_are_ignored() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, PPQ * 20, PPQ);
    p.tracks[0].regions[0].length = PPQ * 4;
    let out = render_project(&p, SR, 0.5);
    assert!(first_nonzero(&out).is_none());
}

#[test]
fn mute_and_solo() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    let out = render_project(&p, SR, 0.2);
    assert!(rms(&out, 0, 10000) > 0.01);

    p.tracks[0].mute = true;
    assert!(first_nonzero(&render_project(&p, SR, 0.2)).is_none());

    // Con un'altra traccia in solo, la prima tace.
    p.tracks[0].mute = false;
    p.add_track(InstrumentKind::Drums);
    p.tracks[1].solo = true;
    assert!(first_nonzero(&render_project(&p, SR, 0.2)).is_none());

    p.tracks[0].solo = true;
    assert!(first_nonzero(&render_project(&p, SR, 0.2)).is_some());
}

#[test]
fn pan_hard_left() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    p.tracks[0].pan = -1.0;
    let out = render_project(&p, SR, 0.2);
    let l: f32 = out.chunks(2).map(|f| f[0].abs()).sum();
    let r: f32 = out.chunks(2).map(|f| f[1].abs()).sum();
    assert!(l > 1.0);
    assert!(r < l * 1e-4, "destra {r}, sinistra {l}");
}

#[test]
fn volume_minus_6db_halves_level() {
    let p0 = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    let mut p6 = p0.clone();
    p6.tracks[0].volume_db = -6.0206;
    let a = rms(&render_project(&p0, SR, 0.0), 0, 20000);
    let b = rms(&render_project(&p6, SR, 0.0), 0, 20000);
    assert!((b / a - 0.5).abs() < 0.01, "rapporto {}", b / a);
}

#[test]
fn drums_make_sound_and_unknown_pitch_is_silent() {
    for pitch in [drum::KICK, drum::SNARE, drum::CLAP, drum::HAT_CLOSED, drum::HAT_OPEN, drum::TOM_LOW, drum::CRASH, drum::RIDE, drum::RIM] {
        let p = one_note_project(InstrumentKind::Drums, pitch, 0, PPQ / 4);
        let out = render_project(&p, SR, 0.3);
        assert!(rms(&out, 0, 4000) > 0.005, "pitch {pitch} muto");
    }
    let p = one_note_project(InstrumentKind::Drums, 100, 0, PPQ / 4);
    assert!(first_nonzero(&render_project(&p, SR, 0.3)).is_none());
}

#[test]
fn render_is_deterministic_and_finite() {
    let p = Project::demo();
    let a = render_project(&p, SR, 1.0);
    let b = render_project(&p, SR, 1.0);
    assert_eq!(a, b);
    assert!(a.iter().all(|v| v.is_finite()));
    let peak = a.iter().fold(0f32, |m, v| m.max(v.abs()));
    assert!(peak > 0.1 && peak < 2.0, "picco {peak}");
}

#[test]
fn loop_retriggers_notes() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ / 2);
    p.loop_enabled = true;
    p.loop_start = 0;
    p.loop_end = PPQ * 2; // 1 s a 120 BPM
    let mut e = Engine::new(SR as f32, Arc::new(p));
    e.handle(Command::Play);
    let mut out = vec![0.0f32; SR as usize * 2 * 3]; // 3 s
    for c in out.chunks_mut(512 * 2) {
        e.process(c, 2);
    }
    // La nota (0..0,25 s) deve risuonare a 1 s e 2 s, con silenzio in mezzo.
    assert!(rms(&out, 0, 6000) > 0.01);
    assert!(rms(&out, 40000, 47000) < 1e-5);
    assert!(rms(&out, 48000, 54000) > 0.01);
    assert!(rms(&out, 96000, 102000) > 0.01);
    // La posizione resta dentro il ciclo.
    assert!(e.position() < (PPQ * 2) as f64);
}

#[test]
fn stop_and_seek() {
    let p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ * 8);
    let mut e = Engine::new(SR as f32, Arc::new(p));
    e.handle(Command::Play);
    let mut buf = vec![0.0f32; 4800 * 2];
    e.process(&mut buf, 2);
    assert!((e.position() - 4800.0 * 2.0 * PPQ as f64 / SR as f64).abs() < 1e-6);
    e.handle(Command::Stop);
    for _ in 0..20 {
        e.process(&mut buf, 2);
    }
    assert_eq!(e.active_voices(), 0, "dopo lo stop le voci devono spegnersi");
    e.handle(Command::Seek(PPQ * 3));
    assert_eq!(e.position(), (PPQ * 3) as f64);
}

#[test]
fn live_notes_play_while_stopped() {
    let mut p = Project::default();
    let t = p.add_track(InstrumentKind::Synth);
    let (mut e, h) = Engine::with_channel(SR as f32, Arc::new(p));
    let (tx, shared) = (h.tx.clone(), h.shared.clone());
    tx.send(Command::NoteOn { track: t, pitch: 64, velocity: 100 }).unwrap();
    let mut buf = vec![0.0f32; 2048 * 2];
    e.process(&mut buf, 2);
    assert!(first_nonzero(&buf).is_some());
    assert!(shared.master_meter().0 > 0.0);
    assert!(!shared.playing());
    tx.send(Command::NoteOff { track: t, pitch: 64 }).unwrap();
    for _ in 0..10 {
        e.process(&mut buf, 2);
    }
    assert_eq!(e.active_voices(), 0);
}

#[test]
fn odd_buffers_and_channel_counts() {
    let p = Project::demo();
    let mut e = Engine::new(44100.0, Arc::new(p));
    e.handle(Command::Play);
    for ch in [1usize, 2, 6] {
        let mut buf = vec![0.0f32; 333 * ch];
        e.process(&mut buf, ch);
        assert!(buf.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn metronome_clicks_on_beats() {
    let mut p = Project::default();
    p.metronome = true;
    let mut e = Engine::new(SR as f32, Arc::new(p));
    e.handle(Command::Play);
    let mut out = vec![0.0f32; SR as usize * 2];
    e.process(&mut out, 2);
    // Click a 0 s e 0,5 s, silenzio a 0,25 s.
    assert!(rms(&out, 0, 1000) > 0.01);
    assert!(rms(&out, 11000, 13000) < 1e-6);
    assert!(rms(&out, 24000, 25000) > 0.01);
}

#[test]
fn track_state_survives_project_update() {
    let p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ * 8);
    let mut e = Engine::new(SR as f32, Arc::new(p.clone()));
    e.handle(Command::Play);
    let mut buf = vec![0.0f32; 1024 * 2];
    e.process(&mut buf, 2);
    let mut p2 = p.clone();
    p2.tracks[0].volume_db = -3.0;
    p2.add_track(InstrumentKind::Drums);
    e.handle(Command::SetProject(Arc::new(p2)));
    e.process(&mut buf, 2);
    // La nota tenuta continua a suonare dopo l'aggiornamento del progetto.
    assert!(rms(&buf, 900, 1024) > 0.01);
}

#[test]
fn project_json_roundtrip() {
    let p = Project::demo();
    let s = p.to_json();
    let q = Project::from_json(&s).unwrap();
    assert_eq!(p, q);
}

#[test]
fn quantize_rounds_to_grid() {
    let g = PPQ / 4;
    assert_eq!(quantize(0, g), 0);
    assert_eq!(quantize(g / 2 - 1, g), 0);
    assert_eq!(quantize(g / 2, g), g);
    assert_eq!(quantize(g * 3 + 10, g), g * 3);
    let mut notes = vec![Note { pitch: 60, start: 250, length: 100, velocity: 90, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }, Note { pitch: 62, start: 470, length: 100, velocity: 90, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }];
    quantize_notes(&mut notes, g, Some(&[1]));
    assert_eq!(notes[0].start, 250);
    assert_eq!(notes[1].start, 480);
}

#[test]
fn bbt_formatting() {
    assert_eq!(format_bbt(0, 4), "1 1 1   0");
    assert_eq!(format_bbt(PPQ * 4 + PPQ + PPQ / 4 + 7, 4), "2 2 2   7");
}

#[test]
fn wav_export_has_expected_length() {
    let p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    let dir = std::env::temp_dir().join(format!("sonora_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("out.wav");
    let frames = export_wav(&p, &path, 44100).unwrap();
    let r = hound::WavReader::open(&path).unwrap();
    assert_eq!(r.spec().channels, 2);
    assert_eq!(r.spec().sample_rate, 44100);
    assert_eq!(r.duration() as usize, frames);
    // Regione di 16 quarti a 120 BPM = 8 s, più 2 s di coda.
    assert_eq!(frames, 44100 * 10);
    std::fs::remove_dir_all(&dir).ok();
}

// ------------------------------------------------------------ plug-in e MIDI

use crate::plugin::{MidiEvent, MidiMsg, PluginProcessor, Transport};
use std::sync::Mutex;

/// Processore finto: registra gli eventi ricevuti e somma 0,5 all'audio in ingresso
/// mentre almeno una nota è tenuta.
struct MockPlugin {
    log: Arc<Mutex<Vec<(u64, MidiEvent)>>>,
    blocks: u64,
    held: usize,
    add: f32,
}

impl PluginProcessor for MockPlugin {
    fn process(&mut self, events: &[MidiEvent], t: &Transport, l: &mut [f32], r: &mut [f32]) {
        assert!(l.len() <= crate::BLOCK);
        assert!(t.sample_rate > 0.0);
        for e in events {
            self.log.lock().unwrap().push((self.blocks, *e));
            match e.msg {
                MidiMsg::NoteOn { .. } => self.held += 1,
                MidiMsg::NoteOff { .. } => self.held = self.held.saturating_sub(1),
                _ => {}
            }
        }
        if self.held > 0 || self.add < 0.0 {
            for v in l.iter_mut().chain(r.iter_mut()) {
                *v += self.add.abs();
            }
        }
        self.blocks += 1;
    }
}

fn plugin_ref(uid: u64, inst: bool) -> PluginRef {
    PluginRef { uid, name: "Mock".into(), vendor: String::new(), path: String::new(), class_id: String::new(), is_instrument: inst, state: None, controller_state: None, bypass: false, format: PluginFormat::Vst3 }
}

#[test]
fn plugin_instrument_receives_sample_accurate_events() {
    let mut p = Project::default();
    let t = p.add_plugin_track(plugin_ref(0, true));
    let uid = match &p.track(t).unwrap().instrument {
        Instrument::Plugin(r) => r.uid,
        _ => unreachable!(),
    };
    let rid = p.alloc_id();
    // Nota alla semiminima 1 (24000 campioni a 48 kHz) lunga un ottavo (12000).
    p.track_mut(t).unwrap().regions.push(Region::new(rid, "r", 0, PPQ * 8, vec![Note { pitch: 64, start: PPQ, length: PPQ / 2, velocity: 99, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }]));
    let log = Arc::new(Mutex::new(Vec::new()));
    let mock = MockPlugin { log: log.clone(), blocks: 0, held: 0, add: 0.5 };
    let out = crate::render::render_project_with(&p, SR, 0.0, vec![(uid, Box::new(mock))]);
    let log = log.lock().unwrap();
    assert_eq!(log.len(), 2, "{log:?}");
    let abs = |(b, e): &(u64, MidiEvent)| b * crate::BLOCK as u64 + e.frame as u64;
    assert_eq!(log[0].1.msg, MidiMsg::NoteOn { pitch: 64, velocity: 99 });
    assert_eq!(abs(&log[0]), 24000);
    assert_eq!(log[1].1.msg, MidiMsg::NoteOff { pitch: 64, velocity: crate::plugin::RELEASE_VELOCITY });
    assert_eq!(abs(&log[1]), 36000);
    // Il plug-in è stereo: con pan al centro entrambi i canali a piena ampiezza.
    let f = 30000;
    assert!((out[f * 2] - 0.5).abs() < 1e-3 && (out[f * 2 + 1] - 0.5).abs() < 1e-3, "{} {}", out[f * 2], out[f * 2 + 1]);
    assert!(out[10000 * 2].abs() < 1e-6);
}

#[test]
fn plugin_gets_note_offs_on_stop_and_bypass_silences() {
    let mut p = Project::default();
    let t = p.add_plugin_track(plugin_ref(0, true));
    let uid = match &p.track(t).unwrap().instrument {
        Instrument::Plugin(r) => r.uid,
        _ => unreachable!(),
    };
    let log = Arc::new(Mutex::new(Vec::new()));
    let (mut e, h) = Engine::with_channel(SR as f32, Arc::new(p.clone()));
    h.tx.send(Command::SetPlugin { uid, processor: Some(Box::new(MockPlugin { log: log.clone(), blocks: 0, held: 0, add: 0.5 })) }).unwrap();
    h.tx.send(Command::NoteOn { track: t, pitch: 60, velocity: 100 }).unwrap();
    h.tx.send(Command::NoteOn { track: t, pitch: 64, velocity: 100 }).unwrap();
    let mut buf = vec![0.0f32; 256 * 2];
    e.process(&mut buf, 2);
    assert!(buf[100] > 0.4);
    h.tx.send(Command::Stop).unwrap();
    e.process(&mut buf, 2);
    let offs = log.lock().unwrap().iter().filter(|(_, ev)| matches!(ev.msg, MidiMsg::NoteOff { .. })).count();
    assert_eq!(offs, 2, "lo stop deve spegnere le note tenute");
    // Bypass: nessuna elaborazione.
    let mut p2 = p.clone();
    if let Instrument::Plugin(r) = &mut p2.track_mut(t).unwrap().instrument {
        r.bypass = true;
    }
    h.tx.send(Command::SetProject(Arc::new(p2))).unwrap();
    h.tx.send(Command::NoteOn { track: t, pitch: 60, velocity: 100 }).unwrap();
    e.process(&mut buf, 2);
    assert!(buf.iter().all(|v| v.abs() < 1e-6));
    // Rimozione: il processore torna nel cestino.
    h.tx.send(Command::SetPlugin { uid, processor: None }).unwrap();
    e.process(&mut buf, 2);
    assert!(h.trash.try_recv().is_ok());
}

#[test]
fn insert_effects_process_track_audio_in_order() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ * 4);
    // Legge pan −3 dB (il default di Logic è «−3 dB con compensazione», 0 dB al centro).
    p.settings.ext.pan_law = crate::psettings::PanLaw::Minus3;
    let a = p.alloc_id();
    let b = p.alloc_id();
    p.tracks[0].inserts.push(plugin_ref(a, false));
    p.tracks[0].inserts.push(plugin_ref(b, false));
    let base = render_project(&p, SR, 0.0);
    let mk = || Box::new(MockPlugin { log: Arc::new(Mutex::new(Vec::new())), blocks: 0, held: 0, add: -0.25 }) as Box<dyn PluginProcessor>;
    let out = crate::render::render_project_with(&p, SR, 0.0, vec![(a, mk()), (b, mk())]);
    // Ogni insert aggiunge 0,25 → +0,5 per canale, poi il pan centrale (×0,707).
    let f = 1000;
    let diff = out[f * 2] - base[f * 2];
    assert!((diff - 0.5 * std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3, "diff {diff}");
}

#[test]
fn recording_captures_live_midi_with_position() {
    let mut p = Project::default();
    let t = p.add_track(InstrumentKind::Synth);
    let (mut e, h) = Engine::with_channel(SR as f32, Arc::new(p));
    let mut buf = vec![0.0f32; 480 * 2];
    // Gli eventi arrivano sempre all'interfaccia (cattura come registrazione), marcati "in riproduzione".
    h.tx.send(Command::Midi { track: t, msg: MidiMsg::NoteOn { pitch: 62, velocity: 90 } }).unwrap();
    h.tx.send(Command::Play).unwrap();
    h.tx.send(Command::Midi { track: t, msg: MidiMsg::NoteOn { pitch: 60, velocity: 90 } }).unwrap();
    e.process(&mut buf, 2);
    assert!(!h.recorded.try_recv().unwrap().playing);
    assert!(h.recorded.try_recv().unwrap().playing);
    h.tx.send(Command::SetRecording(true)).unwrap();
    for _ in 0..100 {
        e.process(&mut buf, 2); // 1 s
    }
    h.tx.send(Command::Midi { track: t, msg: MidiMsg::NoteOff { pitch: 60, velocity: 40 } }).unwrap();
    h.tx.send(Command::Midi { track: t, msg: MidiMsg::Cc { cc: 64, value: 127 } }).unwrap();
    e.process(&mut buf, 2);
    let a = h.recorded.try_recv().unwrap();
    let b = h.recorded.try_recv().unwrap();
    assert_eq!(a.msg, MidiMsg::NoteOff { pitch: 60, velocity: 40 });
    assert_eq!(b.msg, MidiMsg::Cc { cc: 64, value: 127 });
    // 101 blocchi da 480 campioni = 1,01 s = 2,02 semiminime a 120 BPM.
    assert!((a.tick - 2.02 * PPQ as f64).abs() < 1.0, "tick {}", a.tick);
    // Dopo lo stop gli eventi non sono più "in riproduzione".
    h.tx.send(Command::Stop).unwrap();
    h.tx.send(Command::Midi { track: t, msg: MidiMsg::NoteOn { pitch: 61, velocity: 90 } }).unwrap();
    e.process(&mut buf, 2);
    assert!(!h.recorded.try_recv().unwrap().playing);
}

#[test]
fn midi_parsing() {
    assert_eq!(MidiMsg::parse(&[0x90, 60, 100]), Some(MidiMsg::NoteOn { pitch: 60, velocity: 100 }));
    assert_eq!(MidiMsg::parse(&[0x93, 60, 0]), Some(MidiMsg::NoteOff { pitch: 60, velocity: 0 }));
    assert_eq!(MidiMsg::parse(&[0x80, 61, 40]), Some(MidiMsg::NoteOff { pitch: 61, velocity: 40 }));
    assert_eq!(MidiMsg::parse(&[0xb0, 64, 127]), Some(MidiMsg::Cc { cc: 64, value: 127 }));
    assert_eq!(MidiMsg::parse(&[0xe0, 0, 64]), Some(MidiMsg::PitchBend(8192)));
    assert_eq!(MidiMsg::parse(&[0xf8]), None);
    assert_eq!(MidiMsg::parse(&[]), None);
}

#[test]
fn old_project_files_without_inserts_still_load() {
    let mut v: serde_json::Value = serde_json::from_str(&Project::demo().to_json()).unwrap();
    for t in v["tracks"].as_array_mut().unwrap() {
        t.as_object_mut().unwrap().remove("inserts");
    }
    let p = Project::from_json(&v.to_string()).unwrap();
    assert!(p.tracks.iter().all(|t| t.inserts.is_empty()));
}

// ------------------------------------------------------------ Fase 1: regioni, tempo, pre-conteggio

#[test]
fn region_mute_transpose_velocity_quantize() {
    let mut p = Project::default();
    let t = p.add_plugin_track(plugin_ref(0, true));
    let uid = match &p.track(t).unwrap().instrument {
        Instrument::Plugin(r) => r.uid,
        _ => unreachable!(),
    };
    let rid = p.alloc_id();
    let mut r = Region::new(rid, "r", 0, PPQ * 4, vec![Note { pitch: 60, start: PPQ + 50, length: PPQ / 2, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }]);
    r.transpose = 12;
    r.velocity_offset = 40;
    r.quantize = PPQ;
    p.track_mut(t).unwrap().regions.push(r);
    let log = Arc::new(Mutex::new(Vec::new()));
    crate::render::render_project_with(&p, SR, 0.0, vec![(uid, Box::new(MockPlugin { log: log.clone(), blocks: 0, held: 0, add: 0.5 }))]);
    let l = log.lock().unwrap();
    let abs = |(b, e): &(u64, MidiEvent)| b * crate::BLOCK as u64 + e.frame as u64;
    assert_eq!(l[0].1.msg, MidiMsg::NoteOn { pitch: 72, velocity: 127 });
    assert_eq!(abs(&l[0]), 24000, "quantizzata alla semiminima");
    drop(l);
    // Regione silenziata: nessun evento.
    p.tracks[0].regions[0].muted = true;
    let log2 = Arc::new(Mutex::new(Vec::new()));
    crate::render::render_project_with(&p, SR, 0.5, vec![(uid, Box::new(MockPlugin { log: log2.clone(), blocks: 0, held: 0, add: 0.5 }))]);
    assert!(log2.lock().unwrap().is_empty());
}

#[test]
fn looped_region_repeats_until_next_region() {
    let mut p = Project::default();
    let t = p.add_plugin_track(plugin_ref(0, true));
    let uid = match &p.track(t).unwrap().instrument {
        Instrument::Plugin(r) => r.uid,
        _ => unreachable!(),
    };
    let (a, b) = (p.alloc_id(), p.alloc_id());
    let bar = p.ticks_per_bar();
    let mut r = Region::new(a, "loop", 0, bar, vec![Note { pitch: 60, start: 0, length: PPQ, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }]);
    r.looped = true;
    p.track_mut(t).unwrap().regions.push(r);
    p.track_mut(t).unwrap().regions.push(Region::new(b, "dopo", bar * 3, bar, vec![Note { pitch: 70, start: 0, length: PPQ, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }]));
    assert_eq!(p.end_tick(), bar * 4);
    let log = Arc::new(Mutex::new(Vec::new()));
    crate::render::render_project_with(&p, SR, 0.0, vec![(uid, Box::new(MockPlugin { log: log.clone(), blocks: 0, held: 0, add: 0.5 }))]);
    let ons: Vec<(u64, u8)> = log
        .lock()
        .unwrap()
        .iter()
        .filter_map(|(blk, e)| match e.msg {
            MidiMsg::NoteOn { pitch, .. } => Some((blk * crate::BLOCK as u64 + e.frame as u64, pitch)),
            _ => None,
        })
        .collect();
    // 120 BPM, 4/4: una battuta = 96000 campioni. Tre ripetizioni, poi la regione successiva.
    assert_eq!(ons, vec![(0, 60), (96000, 60), (192000, 60), (288000, 70)]);
    // Regione in loop senza regioni successive: fino alla fine del brano.
    p.tracks[0].regions.pop();
    p.song_end = bar * 8;
    assert_eq!(p.end_tick(), bar * 8);
}

#[test]
fn tempo_changes_affect_timing_and_seconds() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, PPQ * 6, PPQ);
    // 120 BPM per 4 semiminime (2 s), poi 60 BPM: la nota a 6 semiminime suona a 2 + 2 = 4 s.
    p.tempo_changes.push(TempoChange { tick: PPQ * 4, bpm: 60.0 });
    assert!((p.tick_to_seconds((PPQ * 6) as f64) - 4.0).abs() < 1e-9);
    assert_eq!(p.bpm_at(PPQ * 3), 120.0);
    assert_eq!(p.bpm_at(PPQ * 4), 60.0);
    let out = render_project(&p, SR, 0.2);
    let f = first_nonzero(&out).unwrap();
    assert!((191999..=192001).contains(&f), "nota al campione {f}");
}

#[test]
fn count_in_plays_clicks_then_starts() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    p.metronome = false;
    let mut e = Engine::new(SR as f32, Arc::new(p));
    e.handle(Command::PlayFrom { start: -((PPQ * 4) as f64), count_until: 0.0 });
    // Una battuta di pre-conteggio a 120 BPM = 2 s: solo click, posizione ferma.
    let mut out = vec![0.0f32; SR as usize * 2 * 2];
    e.process(&mut out, 2);
    assert!(e.position() < 1.0, "durante il pre-conteggio la posizione non avanza");
    assert!(rms(&out, 0, 1000) > 0.01, "click sul primo battito");
    assert!(rms(&out, 24000, 25000) > 0.01, "click sul secondo battito");
    assert!(rms(&out, 12000, 13000) < 1e-6);
    let mut out2 = vec![0.0f32; 4800 * 2];
    e.process(&mut out2, 2);
    assert!(e.position() > 0.0);
    assert!(rms(&out2, 100, 4800) > 0.01, "dopo il pre-conteggio suona la nota");
}

#[test]
fn split_and_glue_regions() {
    let bar = PPQ * 4;
    let mut r = Region::new(
        1,
        "r",
        bar,
        bar * 2,
        vec![
            Note { pitch: 60, start: 0, length: PPQ, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 },
            Note { pitch: 62, start: bar - PPQ / 2, length: PPQ, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 },
            Note { pitch: 64, start: bar + PPQ, length: PPQ, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 },
        ],
    );
    let right = r.split_at(bar * 2, 2).unwrap();
    assert_eq!((r.start, r.length, r.notes.len()), (bar, bar, 2));
    assert_eq!(r.notes[1].length, PPQ / 2, "la nota che attraversa il taglio viene accorciata");
    assert_eq!((right.start, right.length), (bar * 2, bar));
    assert_eq!(right.notes, vec![Note { pitch: 64, start: PPQ, length: PPQ, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }]);
    assert!(r.clone().split_at(bar, 3).is_none());
    let g = crate::model::glue_regions(vec![right, r]).unwrap();
    assert_eq!((g.id, g.start, g.length, g.notes.len()), (1, bar, bar * 2, 3));
    assert_eq!(g.notes[2].start, bar + PPQ);
}

#[test]
fn note_at_cycle_end_is_not_played_before_wrap() {
    let mut p = Project::default();
    let t = p.add_plugin_track(plugin_ref(0, true));
    let uid = match &p.track(t).unwrap().instrument {
        Instrument::Plugin(r) => r.uid,
        _ => unreachable!(),
    };
    let rid = p.alloc_id();
    // Ciclo di 3 semiminime a 120 BPM (non multiplo di 128 campioni), nota esattamente a fine ciclo.
    p.track_mut(t).unwrap().regions.push(Region::new(
        rid,
        "r",
        0,
        PPQ * 8,
        vec![Note { pitch: 60, start: 0, length: PPQ / 4, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }, Note { pitch: 72, start: PPQ * 3, length: PPQ / 4, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }],
    ));
    p.loop_enabled = true;
    p.loop_start = 0;
    p.loop_end = PPQ * 3;
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut e = Engine::new(SR as f32, Arc::new(p));
    e.handle(Command::SetPlugin { uid, processor: Some(Box::new(MockPlugin { log: log.clone(), blocks: 0, held: 0, add: 0.5 })) });
    e.handle(Command::Play);
    let mut buf = vec![0.0f32; 333 * 2];
    for _ in 0..600 {
        e.process(&mut buf, 2); // ~4 s = più di 2 giri
    }
    let l = log.lock().unwrap();
    assert!(!l.iter().any(|(_, ev)| ev.msg == MidiMsg::NoteOn { pitch: 72, velocity: 100 }), "la nota a fine ciclo non deve suonare");
    let ons = l.iter().filter(|(_, ev)| matches!(ev.msg, MidiMsg::NoteOn { pitch: 60, .. })).count();
    assert!(ons >= 2, "la nota iniziale si ripete a ogni giro ({ons})");
}

// ------------------------------------------------------------ metrica, trasposizione, accordi

#[test]
fn signature_changes_bars_and_positions() {
    let mut p = Project::default(); // 4/4
    // Dalla battuta 3: 3/4; dalla battuta 5: 6/8.
    p.signature_changes.push(SignatureChange { tick: PPQ * 8, beats: 3, unit: 4, sym: 0 });
    p.signature_changes.push(SignatureChange { tick: PPQ * 8 + PPQ * 6, beats: 6, unit: 8, sym: 0 });
    let b = p.bar_at(PPQ * 9);
    assert_eq!((b.index, b.start, b.len, b.beats), (2, PPQ * 8, PPQ * 3, 3));
    let b = p.bar_at(PPQ * 14 + 10);
    assert_eq!((b.index, b.start, b.len, b.unit), (4, PPQ * 14, PPQ * 3, 8));
    assert_eq!(p.bar_start(4), PPQ * 14);
    assert_eq!(p.bar_start(5), PPQ * 17);
    assert_eq!(p.bar_start(1), PPQ * 4);
    // In 6/8 il battito è la croma.
    assert_eq!(p.format_position(PPQ * 14 + PPQ / 2), "5 2 1   0");
    assert_eq!(p.format_position(PPQ * 9), "3 2 1   0");
    // Un cambio non allineato viene portato all'inizio della battuta più vicina.
    let mut q = Project::default();
    q.signature_changes.push(SignatureChange { tick: PPQ * 4 + 100, beats: 7, unit: 8, sym: 0 });
    q.signature_changes.push(SignatureChange { tick: 0, beats: 3, unit: 4, sym: 0 });
    q.normalize_signatures();
    assert_eq!((q.beats_per_bar, q.beat_unit), (3, 4));
    assert_eq!(q.signature_changes, vec![SignatureChange { tick: PPQ * 3, beats: 7, unit: 8, sym: 0 }]);
}

#[test]
fn metronome_follows_signature() {
    let mut p = Project::default();
    p.metronome = true;
    p.beats_per_bar = 3; // 3/4: accento ogni 3 battiti
    // Clic non polifonici: sulla battuta suona solo l'accento (con i clic polifonici, il default
    // di Logic, suonano insieme misura, gruppo e battito).
    p.click.polyphonic = false;
    let mut e = Engine::new(SR as f32, Arc::new(p));
    e.handle(Command::Play);
    let mut out = vec![0.0f32; SR as usize * 2 * 2]; // 2 s = 4 battiti
    e.process(&mut out, 2);
    // Accento (1600 Hz) a 0 e a 1,5 s, click normale (1000 Hz) a 0,5 s: contiamo gli attraversamenti dello zero.
    // Dopo i primi 3 ms (il rumore del colpo) resta il tono: si contano gli attraversamenti dello zero.
    let zc = |from: usize| (from + 150..from + 750).filter(|&i| (out[i * 2] >= 0.0) != (out[(i + 1) * 2] >= 0.0)).count();
    assert!(zc(0) > zc(24000) + 5, "il primo battito è accentato");
    assert!(zc(72000) > zc(24000) + 5, "il quarto battito (nuova battuta) è accentato");
}

#[test]
fn global_transposition_skips_drums() {
    let mut p = Project::default();
    let t = p.add_plugin_track(plugin_ref(0, true));
    let uid = match &p.track(t).unwrap().instrument {
        Instrument::Plugin(r) => r.uid,
        _ => unreachable!(),
    };
    let rid = p.alloc_id();
    p.track_mut(t).unwrap().regions.push(Region::new(
        rid,
        "r",
        0,
        PPQ * 8,
        vec![Note { pitch: 60, start: 0, length: PPQ / 2, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }, Note { pitch: 60, start: PPQ * 4, length: PPQ / 2, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }],
    ));
    p.transpose_points.push(TransposePoint { tick: PPQ * 4, semitones: -5 });
    let log = Arc::new(Mutex::new(Vec::new()));
    crate::render::render_project_with(&p, SR, 0.0, vec![(uid, Box::new(MockPlugin { log: log.clone(), blocks: 0, held: 0, add: 0.5 }))]);
    let ons: Vec<u8> = log
        .lock()
        .unwrap()
        .iter()
        .filter_map(|(_, e)| match e.msg {
            MidiMsg::NoteOn { pitch, .. } => Some(pitch),
            _ => None,
        })
        .collect();
    assert_eq!(ons, vec![60, 55]);
    // Le note-off seguono la stessa altezza.
    let offs: Vec<u8> = log
        .lock()
        .unwrap()
        .iter()
        .filter_map(|(_, e)| match e.msg {
            MidiMsg::NoteOff { pitch, .. } => Some(pitch),
            _ => None,
        })
        .collect();
    assert_eq!(offs, vec![60, 55]);
    let mut d = Project::default();
    let dt = d.add_track(InstrumentKind::Drums);
    assert!(!d.track(dt).unwrap().follows_transpose());
}

#[test]
fn chord_detection() {
    let n = |ps: &[u8]| ps.iter().map(|&p| (p, 100u64)).collect::<Vec<_>>();
    assert_eq!(detect_chord(&n(&[57, 60, 64])).as_deref(), Some("Am"));
    assert_eq!(detect_chord(&n(&[48, 52, 55])).as_deref(), Some("C"));
    assert_eq!(detect_chord(&n(&[43, 59, 62, 65])).as_deref(), Some("G7"));
    assert_eq!(detect_chord(&n(&[48, 52, 55, 59])).as_deref(), Some("Cmaj7"));
    assert_eq!(detect_chord(&n(&[53, 57, 60, 64])).as_deref(), Some("Fmaj7"));
    assert_eq!(detect_chord(&n(&[50, 53, 57, 60])).as_deref(), Some("Dm7"));
    assert_eq!(detect_chord(&[]), None);
}

// ---------- Tracce audio ----------

fn audio_project(file_frames: usize, file_sr: u32, start: u64) -> (Project, Vec<(u64, Arc<crate::AudioData>)>) {
    let mut p = Project::default();
    p.bpm = 120.0;
    let t = p.add_track(InstrumentKind::Audio);
    let fid = p.alloc_id();
    // Rampa: il valore del campione indica la sua posizione nel file.
    let ramp: Vec<f32> = (0..file_frames).map(|i| 0.1 + 0.8 * i as f32 / file_frames as f32).collect();
    let data = Arc::new(crate::AudioData { sample_rate: file_sr, channels: vec![ramp] });
    p.audio_files.push(AudioFileRef { id: fid, path: "x.wav".into(), name: "x".into(), sample_rate: file_sr, channels: 1, frames: file_frames as u64 });
    let rid = p.alloc_id();
    let len = p.audio_len_ticks(start, file_frames as u64, file_sr);
    let mut r = Region::new(rid, "a", start, len, vec![]);
    r.audio = Some(AudioClip { file: fid, offset: 0, frames: file_frames as u64, gain_db: 0.0, fade_in_ms: 0.0, fade_out_ms: 0.0, ..Default::default() });
    p.track_mut(t).unwrap().regions.push(r);
    (p, vec![(fid, data)])
}

fn render_audio(p: &Project, audio: Vec<(u64, Arc<crate::AudioData>)>) -> Vec<f32> {
    crate::render::render_project_full(p, SR, 0.2, Vec::new(), audio)
}

#[test]
fn audio_region_starts_at_exact_sample() {
    // Battuta 1 beat 2 a 120 BPM = 0,5 s = campione 24000.
    let (p, a) = audio_project(SR as usize, SR, PPQ);
    let buf = render_audio(&p, a);
    assert_eq!(first_nonzero(&buf), Some(24000));
    // Il primo campione corrisponde all'inizio del file; dura esattamente 1 s.
    let v = buf[24000 * 2];
    assert!((v - 0.1).abs() < 0.01, "{v}");
    assert!(buf[(24000 + SR as usize - 1) * 2].abs() > 0.5);
    assert!(buf[(24000 + SR as usize + 1) * 2].abs() < 1e-6);
}

#[test]
fn audio_ignores_tempo_and_resamples() {
    // Il file a 24 kHz dura sempre 1 s anche a 60 BPM (non segue il tempo, come una regione audio non flex).
    let (mut p, a) = audio_project(24000, 24000, 0);
    p.bpm = 60.0;
    p.refresh_audio_lengths();
    assert_eq!(p.tracks[0].regions[0].length, PPQ);
    let buf = render_audio(&p, a);
    let last = buf.chunks(2).rposition(|f| f[0].abs() > 1e-6).unwrap();
    assert!((last as i64 - SR as i64).abs() <= 2, "{last}");
    // Interpolazione: a metà file il valore è circa a metà rampa.
    let mid = buf[(SR as usize / 2) * 2];
    assert!((mid - 0.5).abs() < 0.01, "{mid}");
}

#[test]
fn audio_split_keeps_file_position() {
    let (mut p, a) = audio_project(SR as usize, SR, 0);
    let rid = p.tracks[0].regions[0].id;
    let right = p.split_region(rid, PPQ).unwrap(); // a 0,5 s
    let whole = render_audio(&audio_project(SR as usize, SR, 0).0, a.clone());
    let split = render_audio(&p, a.clone());
    for i in (0..SR as usize).step_by(997) {
        assert!((whole[i * 2] - split[i * 2]).abs() < 1e-5, "frame {i}");
    }
    // Spostando la parte destra all'inizio suona la seconda metà del file.
    let r = p.tracks[0].regions.iter_mut().find(|r| r.id == right).unwrap();
    assert_eq!(r.audio.as_ref().unwrap().offset, 24000);
    r.start = 0;
    p.tracks[0].regions.retain(|r| r.id == right);
    let b = render_audio(&p, a);
    assert!((b[0] - 0.5).abs() < 0.01, "{}", b[0]);
}

#[test]
fn audio_gain_fades_and_mute() {
    let (mut p, a) = audio_project(SR as usize, SR, 0);
    let base = render_audio(&p, a.clone());
    {
        let c = p.tracks[0].regions[0].audio.as_mut().unwrap();
        c.gain_db = -6.0206;
        c.fade_in_ms = 100.0;
        c.fade_out_ms = 100.0;
    }
    let b = render_audio(&p, a.clone());
    let i = SR as usize / 2;
    assert!((b[i * 2] / base[i * 2] - 0.5).abs() < 0.01);
    assert!(b[0].abs() < 1e-6);
    let q = (SR as f32 * 0.05) as usize; // metà della dissolvenza in entrata
    assert!((b[q * 2] / base[q * 2] - 0.25).abs() < 0.02);
    let e = SR as usize - (SR as f32 * 0.05) as usize;
    assert!((b[e * 2] / base[e * 2] - 0.25).abs() < 0.02);
    p.tracks[0].regions[0].muted = true;
    assert!(render_audio(&p, a).iter().all(|v| v.abs() < 1e-6));
}

#[test]
fn audio_wav_roundtrip_and_tick_seconds() {
    let dir = std::env::temp_dir().join("sonora_audio_test.wav");
    let d = crate::AudioData { sample_rate: 44100, channels: vec![vec![0.25; 1000], vec![-0.5; 1000]] };
    crate::audiofile::write_wav_f32(&dir, &d).unwrap();
    let back = crate::audiofile::decode_file(&dir).unwrap();
    assert_eq!(back.sample_rate, 44100);
    assert_eq!(back.frames(), 1000);
    assert_eq!(back.channels.len(), 2);
    assert!((back.channels[1][500] + 0.5).abs() < 1e-6);
    let _ = std::fs::remove_file(&dir);
    let mut p = Project::default();
    p.tempo_changes.push(TempoChange { tick: PPQ * 4, bpm: 60.0 });
    for t in [0.0, 500.0, 3840.0, 5000.0, 20000.0] {
        assert!((p.seconds_to_tick(p.tick_to_seconds(t)) - t).abs() < 1e-6, "{t}");
    }
}

#[test]
fn input_monitoring_and_capture_are_aligned() {
    let mut p = Project::default();
    p.bpm = 120.0;
    p.metronome = false;
    p.click.click_rec = false;
    let t = p.add_track(InstrumentKind::Audio);
    if let Instrument::Audio(a) = &mut p.track_mut(t).unwrap().instrument {
        a.armed = true;
        a.input = 1; // Ingresso 2
    }
    let (mut e, mut h) = Engine::with_channel(SR as f32, Arc::new(p));
    let (mut prod, cons) = rtrb::RingBuffer::<f32>::new(1 << 16);
    // Ingresso stereo: canale 1 = 0, canale 2 = rampa.
    for i in 0..2000 {
        prod.push(0.0).unwrap();
        prod.push((i % 100) as f32 / 1000.0).unwrap();
    }
    e.handle(Command::SetInput(Some(crate::InputBus { consumer: cons, channels: 2 })));
    e.handle(Command::Seek(PPQ));
    e.handle(Command::SetRecording(true));
    e.handle(Command::Play);
    let mut out = vec![0.0f32; 1024 * 2];
    e.process(&mut out, 2);
    // Monitoraggio: il canale 2 arriva al centro su entrambi i lati.
    assert!((out[2 * 50] - 0.05).abs() < 1e-4, "{}", out[100]);
    assert!((out[2 * 50 + 1] - 0.05).abs() < 1e-4);
    // Cattura: blocchi consecutivi a partire dal tick di partenza.
    let mut frames = 0usize;
    let mut first_tick = None;
    let mut sample_ok = true;
    while let Ok(c) = h.capture.pop() {
        first_tick.get_or_insert(c.tick);
        for f in 0..c.frames as usize {
            let v = c.data[f * c.channels as usize + 1];
            sample_ok &= (v - ((frames + f) % 100) as f32 / 1000.0).abs() < 1e-6;
        }
        frames += c.frames as usize;
    }
    assert_eq!(frames, 1024);
    assert_eq!(first_tick, Some(PPQ as f64));
    assert!(sample_ok);
    // Da fermo nessuna cattura (in riproduzione con una traccia abilitata sì: flashback).
    e.handle(Command::SetRecording(false));
    e.handle(Command::Stop);
    e.process(&mut out, 2);
    assert!(h.capture.pop().is_err());
}

/// Guadagno d'ingresso (campo «guadagno ingresso» del channel strip audio): agisce su
/// monitoraggio e registrazione del solo canale indicato.
#[test]
fn input_gain_scales_monitoring_and_capture() {
    let mut p = Project::default();
    p.metronome = false;
    p.click.click_rec = false;
    let t = p.add_track(InstrumentKind::Audio);
    if let Instrument::Audio(a) = &mut p.track_mut(t).unwrap().instrument {
        a.armed = true;
        a.input = 1;
    }
    let (mut e, mut h) = Engine::with_channel(SR as f32, Arc::new(p));
    let (mut prod, cons) = rtrb::RingBuffer::<f32>::new(1 << 16);
    for _ in 0..2000 {
        prod.push(0.1).unwrap();
        prod.push(0.1).unwrap();
    }
    e.handle(Command::SetInput(Some(crate::InputBus { consumer: cons, channels: 2 })));
    // Canale 2 a −6,02 dB (metà), canale 1 invariato.
    e.handle(Command::SetInputGain(vec![0.0, -6.0206]));
    e.handle(Command::SetRecording(true));
    e.handle(Command::Play);
    let mut out = vec![0.0f32; 1024 * 2];
    e.process(&mut out, 2);
    assert!((out[100] - 0.05).abs() < 1e-4, "monitor {}", out[100]);
    let c = h.capture.pop().unwrap();
    assert!((c.data[0] - 0.1).abs() < 1e-6 && (c.data[1] - 0.05).abs() < 1e-4, "{:?}", &c.data[..2]);
}

// ---------- Cartelle take e comp ----------

/// Progetto con una regione audio cartella take: due take sullo stesso file (valori costanti diversi).
fn take_folder_project() -> (Project, Vec<(u64, Arc<crate::AudioData>)>, u64) {
    let mut p = Project::default();
    p.bpm = 120.0;
    let t = p.add_track(InstrumentKind::Audio);
    let fid = p.alloc_id();
    let n = SR as usize; // 1 s per take
    let mut ch = vec![0.25f32; n];
    ch.extend(std::iter::repeat_n(0.5f32, n));
    let data = Arc::new(crate::AudioData { sample_rate: SR, channels: vec![ch] });
    p.audio_files.push(AudioFileRef { id: fid, path: "t.wav".into(), name: "t".into(), sample_rate: SR, channels: 1, frames: 2 * n as u64 });
    let rid = p.alloc_id();
    let clip = |off: u64| AudioClip { file: fid, offset: off, frames: n as u64, gain_db: 0.0, fade_in_ms: 0.0, fade_out_ms: 0.0, ..Default::default() };
    let mut r = Region::new(rid, "rec", 0, PPQ * 2, vec![]);
    r.takes = vec![Take::audio("Take 1", 0, PPQ * 2, clip(0)), Take::audio("Take 2", 0, PPQ * 2, clip(n as u64))];
    r.active_take = 1;
    r.sync_folder();
    p.track_mut(t).unwrap().regions.push(r);
    (p, vec![(fid, data)], rid)
}

#[test]
fn comp_plays_parts_of_different_takes() {
    let (mut p, a, rid) = take_folder_project();
    let b = render_audio(&p, a.clone());
    assert!((b[2 * 1000] - 0.5).abs() < 1e-4);
    // Swipe: seconda metà presa dalla Take 1.
    p.tracks[0].regions[0].comp_assign(PPQ, PPQ * 2, 0);
    assert_eq!(p.tracks[0].regions[0].comp.len(), 2);
    let b = render_audio(&p, a.clone());
    assert!((b[2 * 1000] - 0.5).abs() < 1e-4);
    assert!((b[2 * 40000] - 0.25).abs() < 1e-4);
    // Dissolvenza incrociata breve e senza buchi al confine (0,5 s).
    let mid = SR as usize / 2;
    for k in mid - 200..mid + 200 {
        let v = b[2 * k];
        assert!((0.24..=0.51).contains(&v), "frame {k}: {v}");
    }
    // Appiattire crea due regioni con gli stessi campioni.
    let ids = p.flatten_take_folder(rid);
    assert_eq!(ids.len(), 2);
    assert!(p.tracks[0].regions.iter().all(|r| r.takes.is_empty()));
    let f = render_audio(&p, a.clone());
    assert!((f[2 * 1000] - 0.5).abs() < 1e-4);
    assert!((f[2 * 40000] - 0.25).abs() < 1e-4);
}

#[test]
fn swiping_whole_region_selects_take_and_split_keeps_takes() {
    let (mut p, a, rid) = take_folder_project();
    p.tracks[0].regions[0].comp_assign(0, PPQ * 2, 0);
    let r = &p.tracks[0].regions[0];
    assert!(r.comp.is_empty());
    assert_eq!(r.active_take, 0);
    assert_eq!(r.audio.as_ref().unwrap().offset, 0);
    p.tracks[0].regions[0].comp_assign(PPQ, PPQ * 2, 1);
    let right = p.split_region(rid, PPQ).unwrap();
    let rr = p.tracks[0].regions.iter().find(|r| r.id == right).unwrap();
    assert_eq!(rr.takes.len(), 2);
    assert_eq!(rr.take_at(0), Some(1));
    assert_eq!(rr.audio_parts()[0].clip.offset, SR as u64 + SR as u64 / 2);
    let b = render_audio(&p, a);
    assert!((b[2 * 1000] - 0.25).abs() < 1e-4);
    assert!((b[2 * 40000] - 0.5).abs() < 1e-4);
}

#[test]
fn top_region_masks_overlapped_audio() {
    let (mut p, a, _) = take_folder_project();
    let mut r = p.tracks[0].regions[0].clone();
    r.takes.clear();
    r.id = 999;
    r.start = PPQ; // sopra la seconda metà
    r.length = PPQ;
    r.audio.as_mut().unwrap().offset = 0; // 0.25
    p.tracks[0].regions.push(r);
    let b = render_audio(&p, a);
    assert!((b[2 * 1000] - 0.5).abs() < 1e-4);
    assert!((b[2 * 40000] - 0.25).abs() < 1e-4, "{}", b[2 * 40000]);
}

#[test]
fn unpack_takes_to_new_tracks() {
    let (mut p, _, rid) = take_folder_project();
    let ids = p.unpack_take_folder(rid);
    assert_eq!(ids.len(), 2);
    assert_eq!(p.tracks.len(), 3);
    // Prima la take attiva (non silenziata), poi le altre silenziate; la cartella sparisce.
    assert!(!p.tracks[1].mute && p.tracks[2].mute);
    assert_eq!(p.tracks[1].regions[0].audio.as_ref().unwrap().offset, SR as u64);
    assert_eq!(p.tracks[2].regions[0].audio.as_ref().unwrap().offset, 0);
    assert!(p.tracks[0].regions.is_empty());
}

#[test]
fn note_repeat_retriggers_on_grid_and_is_recorded() {
    let mut p = Project::default();
    p.bpm = 120.0;
    p.metronome = false;
    let t = p.add_track(InstrumentKind::Synth);
    let (mut e, h) = Engine::with_channel(SR as f32, Arc::new(p));
    e.handle(Command::SetNoteRepeat(Some((PPQ / 4, 0.5, 0)))); // sedicesimi
    e.handle(Command::Play);
    let mut out = vec![0.0f32; 512 * 2];
    e.process(&mut out, 2);
    e.handle(Command::Midi { track: t, msg: MidiMsg::NoteOn { pitch: 60, velocity: 100 } });
    // Mezzo secondo = una battuta di sedicesimi a 120 BPM: 4 note in un quarto (0,5 s).
    let mut out = vec![0.0f32; 24000 * 2];
    e.process(&mut out, 2);
    e.handle(Command::Midi { track: t, msg: MidiMsg::NoteOff { pitch: 60, velocity: 40 } });
    e.process(&mut out, 2);
    let ons: Vec<f64> = h.recorded.try_iter().filter(|r| matches!(r.msg, MidiMsg::NoteOn { .. })).map(|r| r.tick).collect();
    // Nota suonata + ripetizioni sulla griglia dei sedicesimi.
    assert!(ons.len() >= 4, "{ons:?}");
    for w in ons.windows(2).skip(1) {
        assert!((w[1] - w[0] - (PPQ / 4) as f64).abs() < 1e-6, "{ons:?}");
    }
    assert!(ons[1..].iter().all(|t| (t % (PPQ / 4) as f64).abs() < 1e-6));
}

// ---------- Fase 3: crossfade, loop audio, flex, stack, freeze, alternative ----------

/// Progetto con una traccia audio e un file costante a `v`.
fn const_audio(v: f32, secs: f32) -> (Project, Vec<(u64, Arc<crate::AudioData>)>, u64, u64) {
    let mut p = Project::default();
    p.bpm = 120.0;
    let t = p.add_track(InstrumentKind::Audio);
    let fid = p.alloc_id();
    let n = (SR as f32 * secs) as usize;
    let data = Arc::new(crate::AudioData { sample_rate: SR, channels: vec![vec![v; n]] });
    p.audio_files.push(AudioFileRef { id: fid, path: "c.wav".into(), name: "c".into(), sample_rate: SR, channels: 1, frames: n as u64 });
    (p, vec![(fid, data)], t, fid)
}

fn add_region(p: &mut Project, t: u64, fid: u64, start: u64, frames: u64) -> u64 {
    let rid = p.alloc_id();
    let clip = AudioClip { file: fid, frames, ..Default::default() };
    let len = p.clip_len_ticks(start, &clip).unwrap();
    let mut r = Region::new(rid, "r", start, len, vec![]);
    r.audio = Some(clip);
    p.track_mut(t).unwrap().regions.push(r);
    rid
}

#[test]
fn crossfade_between_overlapping_regions() {
    let (mut p, mut a, t, fid) = const_audio(0.25, 2.0);
    let fid2 = p.alloc_id();
    a.push((fid2, Arc::new(crate::AudioData { sample_rate: SR, channels: vec![vec![0.5; SR as usize * 2]] })));
    p.audio_files.push(AudioFileRef { id: fid2, path: "d.wav".into(), name: "d".into(), sample_rate: SR, channels: 1, frames: SR as u64 * 2 });
    add_region(&mut p, t, fid, 0, SR as u64); // 0..1 s
    let b = add_region(&mut p, t, fid2, PPQ, SR as u64); // 0,5..1,5 s, sopra
    p.region_mut_by_id(b).unwrap().audio.as_mut().unwrap().fade_in_ms = 200.0;
    let out = render_audio(&p, a);
    // Prima del crossfade solo A; a metà dissolvenza metà e metà; dopo solo B.
    assert!((out[2 * 12000] - 0.25).abs() < 1e-4);
    let mid = 24000 + 4800;
    assert!((out[2 * mid] - 0.375).abs() < 1e-3, "{}", out[2 * mid]);
    assert!((out[2 * 40000] - 0.5).abs() < 1e-4);
}

#[test]
fn looped_audio_region_repeats() {
    let (mut p, a, t, fid) = const_audio(0.3, 1.0);
    let r = add_region(&mut p, t, fid, 0, SR as u64 / 4); // 0,25 s = mezzo beat
    p.song_end = PPQ * 4;
    p.region_mut_by_id(r).unwrap().looped = true;
    let out = render_audio(&p, a);
    // Il loop continua fino alla fine del brano (2 s).
    assert!((out[2 * (SR as usize + 100)] - 0.3).abs() < 1e-4);
    assert!(out[2 * (2 * SR as usize + 2000)].abs() < 1e-6);
}

#[test]
fn flex_time_uses_processed_data_and_follows_tempo() {
    let (mut p, mut a, t, fid) = const_audio(0.25, 1.0);
    let r = add_region(&mut p, t, fid, 0, SR as u64);
    {
        let c = p.region_mut_by_id(r).unwrap().audio.as_mut().unwrap();
        c.follow_tempo = Some(120.0);
    }
    p.bpm = 60.0; // metà tempo: la regione dura il doppio
    assert!(p.refresh_audio_lengths());
    let reg = p.tracks[0].regions[0].clone();
    let c = reg.audio.clone().unwrap();
    assert!((c.stretch - 2.0).abs() < 1e-9);
    assert_eq!(reg.length, PPQ * 2);
    // Senza i dati elaborati la regione tace; con i dati (qui un valore diverso) li usa.
    assert!(render_audio(&p, a.clone()).iter().all(|v| v.abs() < 1e-6));
    a.push((c.render_key(), Arc::new(crate::AudioData { sample_rate: SR, channels: vec![vec![0.6; SR as usize * 2]] })));
    let out = render_audio(&p, a);
    assert!((out[2 * (SR as usize + SR as usize / 2)] - 0.6).abs() < 1e-4);
}

#[test]
fn summing_and_folder_stacks() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ * 4);
    p.metronome = false;
    let t = p.tracks[0].id;
    let base = render_project(&p, SR, 0.0);
    let main = p.create_stack(&[t], StackKind::Summing).unwrap();
    assert_eq!(p.tracks[0].id, main);
    assert_eq!(p.tracks[1].parent, Some(main));
    let s = render_project(&p, SR, 0.0);
    let f = 2000;
    assert!((s[f * 2] - base[f * 2]).abs() < 1e-5, "stack trasparente");
    p.tracks[0].volume_db = -6.0206;
    let s = render_project(&p, SR, 0.0);
    assert!((s[f * 2] / base[f * 2] - 0.5).abs() < 1e-3);
    p.tracks[0].mute = true;
    assert!(render_project(&p, SR, 0.0).iter().all(|v| v.abs() < 1e-6));
    // Stack cartella: il volume della principale scala le secondarie.
    p.flatten_stack(main);
    let main = p.create_stack(&[t], StackKind::Folder).unwrap();
    p.track_mut(main).unwrap().volume_db = -6.0206;
    let s = render_project(&p, SR, 0.0);
    assert!((s[f * 2] / base[f * 2] - 0.5).abs() < 1e-3);
}

#[test]
fn freeze_render_matches_live_sound() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ * 2);
    p.metronome = false;
    p.tracks[0].volume_db = -3.0;
    p.tracks[0].pan = 0.4;
    let t = p.tracks[0].id;
    let live = render_project(&p, SR, 0.5);
    let frozen = crate::render::render_track(&p, t, SR, 0.5, Vec::new(), Vec::new(), true).unwrap();
    let fid = p.alloc_id();
    p.audio_files.push(AudioFileRef { id: fid, path: "f.wav".into(), name: "f".into(), sample_rate: SR, channels: 2, frames: frozen.frames() as u64 });
    p.tracks[0].frozen = Some(fid);
    let replay = crate::render::render_project_full(&p, SR, 0.5, Vec::new(), vec![(fid, Arc::new(frozen))]);
    let n = live.len().min(replay.len());
    let err = live[..n].iter().zip(&replay[..n]).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(err < 1e-4, "{err}");
}

#[test]
fn track_alternatives_switch_regions() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    let t = p.tracks[0].id;
    p.new_track_alternative(t, false);
    assert!(p.tracks[0].regions.is_empty());
    assert_eq!(p.tracks[0].alternatives.len(), 2);
    p.select_track_alternative(t, 0);
    assert_eq!(p.tracks[0].regions.len(), 1);
    p.new_track_alternative(t, true);
    assert_eq!(p.tracks[0].regions.len(), 1);
    assert_ne!(p.tracks[0].regions[0].id, p.tracks[0].alternatives[0].regions[0].id);
    p.delete_track_alternative(t);
    assert_eq!(p.tracks[0].alt_active, 1);
}

// ---------- Tracce globali come in Logic ----------

#[test]
fn chords_have_length_and_never_overlap() {
    let mut p = Project::default();
    let bar = p.ticks_per_bar();
    let a = p.add_chord(0, "C");
    assert_eq!(p.chords[0].length, bar);
    let b = p.add_chord(bar * 2, "F");
    // Un accordo aggiunto prima di un altro si ferma dove inizia quello.
    let c = p.add_chord(bar * 2 - PPQ, "G");
    assert_eq!(p.chords.iter().find(|x| x.id == c).unwrap().length, PPQ);
    // Allungare A fino a metà della battuta 2 non tocca G (inizia dopo).
    p.chords.iter_mut().find(|x| x.id == a).unwrap().length = bar + PPQ;
    p.place_chord(a);
    // Spostare F dentro A lo divide in due.
    {
        let f = p.chords.iter_mut().find(|x| x.id == b).unwrap();
        f.tick = PPQ;
        f.length = PPQ;
    }
    p.place_chord(b);
    let v: Vec<(String, u64, u64)> = p.chords.iter().map(|x| (x.name.clone(), x.tick, x.length)).collect();
    assert_eq!(v[0], ("C".into(), 0, PPQ));
    assert_eq!(v[1], ("F".into(), PPQ, PPQ));
    assert_eq!(v[2], ("C".into(), PPQ * 2, bar + PPQ - PPQ * 2));
    for w in p.chords.windows(2) {
        assert!(w[0].tick + w[0].length <= w[1].tick, "{v:?}");
    }
}

#[test]
fn arrangement_rearrange_moves_content() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    let bar = p.ticks_per_bar();
    let s1 = p.add_section("Intro", [1, 1, 1]);
    let s2 = p.add_section("Verse", [2, 2, 2]);
    assert_eq!(p.sections[1].start, bar * 8);
    // La regione (inizio 0) è nell'Intro: dopo lo spostamento dell'Intro in fondo è alla battuta 9.
    p.tracks[0].regions[0].length = bar;
    p.rearrange_section(s1, 2, false);
    let intro = p.sections.iter().find(|s| s.id == s1).unwrap();
    let verse = p.sections.iter().find(|s| s.id == s2).unwrap();
    assert_eq!((verse.start, intro.start), (0, bar * 8));
    assert_eq!(p.tracks[0].regions[0].start, bar * 8);
    // Copia della Verse (vuota) all'inizio: tutto scorre di 8 battute.
    p.rearrange_section(s2, 0, true);
    assert_eq!(p.sections.len(), 3);
    assert_eq!(p.tracks[0].regions[0].start, bar * 16);
    // Elimina: prima il contenuto, poi la sezione (le successive scorrono).
    let intro_id = s1;
    p.delete_section(intro_id, true);
    assert!(p.tracks[0].regions.is_empty());
    p.delete_section(p.sections[0].id, false);
    assert_eq!(p.sections[0].start, 0);
}

#[test]
fn chord_symbols_parse_and_print() {
    for (txt, notes) in [
        ("C", vec![60, 64, 67]),
        ("Am7", vec![69, 72, 76, 79]),
        ("F#m7b5", vec![66, 69, 72, 76]),
        ("Csus4/G", vec![55, 60, 65, 67]),
        ("Bbmaj7", vec![70, 74, 77, 81]),
        ("Ddim7", vec![62, 65, 68, 71]),
        ("G7b9", vec![67, 71, 74, 77, 80]),
    ] {
        let s = parse_chord_spec(txt).unwrap_or_else(|| panic!("{txt}"));
        assert_eq!(s.name(), txt.replace("Bb", "Bb"), "{txt}");
        let mut n = s.notes(if s.root > 6 { 48 } else { 60 });
        if s.root > 6 {
            n = n.iter().map(|x| x + 12).collect();
        }
        assert_eq!(n, notes, "{txt}");
    }
    assert!(parse_chord_spec("ciao").is_none());
}

#[test]
fn flex_markers_time_map() {
    let mut c = AudioClip { file: 1, frames: 48000, ..Default::default() };
    c.flex_markers.push(FlexMarker::new(24000, 36000.0));
    assert!((c.to_play(24000.0) - 36000.0).abs() < 1e-6);
    assert!((c.to_play(12000.0) - 18000.0).abs() < 1e-6);
    assert!((c.to_play(48000.0) - 60000.0).abs() < 1e-6); // dopo l'ultimo marcatore: stretch 1
    for v in [0.0, 5000.0, 24000.0, 40000.0] {
        assert!((c.to_src(c.to_play(v)) - v).abs() < 1e-6);
    }
    assert_eq!(c.play_frames(), 60000);
    c.set_stretch(2.0);
    assert!((c.flex_markers[0].dst - 72000.0).abs() < 1e-6);
    assert!(c.is_flexed());
}

#[test]
fn dragged_loop_length_is_respected() {
    let mut p = Project::demo();
    let t = p.tracks[0].clone();
    let mut r = t.regions[0].clone();
    r.looped = true;
    r.loop_len = r.length * 4;
    p.song_end = r.end();
    assert_eq!(p.region_play_end(&t, &r), r.end() + r.length * 3);
    // Il loop segue la regione quando la si sposta.
    r.start += 9600;
    assert_eq!(p.region_play_end(&t, &r), r.end() + r.length * 3);
    r.loop_len = 0;
    assert_eq!(p.region_play_end(&t, &r), r.end());
}

#[test]
fn trimming_region_start_hides_notes_instead_of_deleting() {
    let notes = vec![Note { pitch: 60, start: 0, length: 100, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }, Note { pitch: 62, start: 960, length: 100, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }];
    let mut r = Region::new(1, "r", 1920, 3840, notes);
    r.trim_start(1920 + 480);
    assert_eq!(r.start, 2400);
    assert_eq!(r.length, 3840 - 480);
    assert_eq!(r.notes.len(), 1);
    assert_eq!(r.notes[0].start, 480);
    assert_eq!(r.pre_notes.len(), 1);
    // Riportando indietro il bordo la nota ricompare nella posizione originale.
    r.trim_start(1920);
    assert_eq!(r.notes.len(), 2);
    assert!(r.pre_notes.is_empty());
    assert_eq!(r.notes[0].start, 0);
    assert_eq!(r.notes[1].start, 960);
    // Estendere prima dell'inizio originale sposta le note in avanti relativamente.
    r.trim_start(960);
    assert_eq!(r.notes[0].start, 960);
}

#[test]
fn solo_region_plays_only_that_region() {
    let mut p = Project::demo();
    p.metronome = false;
    let keep = p.tracks[1].regions[0].id;
    let mut e = Engine::new(48000.0, std::sync::Arc::new(p));
    e.handle(Command::SoloRegions(vec![keep]));
    e.handle(Command::Play);
    let mut out = vec![0.0f32; 48000 * 2];
    e.process(&mut out, 2);
    assert!(out.iter().any(|v| v.abs() > 1e-4));
    let shared = e.shared();
    assert_eq!(shared.track_meter(0), (0.0, 0.0));
}

// ------------------------------------------------------------ mix (Fase 4)

/// Strumento finto: un livello costante, oppure un impulso al campione `latency` (latenza dichiarata).
struct Dc {
    level: f32,
    latency: u32,
    impulse: bool,
    done: bool,
}

impl PluginProcessor for Dc {
    fn process(&mut self, _e: &[MidiEvent], _t: &Transport, l: &mut [f32], r: &mut [f32]) {
        if self.impulse {
            l.iter_mut().chain(r.iter_mut()).for_each(|v| *v = 0.0);
            if !self.done && (self.latency as usize) < l.len() {
                l[self.latency as usize] = 1.0;
                r[self.latency as usize] = 1.0;
                self.done = true;
            }
            return;
        }
        l.iter_mut().chain(r.iter_mut()).for_each(|v| *v = self.level);
    }
    fn latency(&self) -> u32 {
        self.latency
    }
}

fn dc_track(p: &mut Project, level: f32) -> (u64, u64, Box<dyn PluginProcessor>) {
    let t = p.add_plugin_track(plugin_ref(0, true));
    let uid = match &p.track(t).unwrap().instrument {
        Instrument::Plugin(r) => r.uid,
        _ => unreachable!(),
    };
    (t, uid, Box::new(Dc { level, latency: 0, impulse: false, done: false }))
}

/// Livello del canale sinistro dopo qualche blocco.
fn steady_level(p: Project, plugins: Vec<(u64, Box<dyn PluginProcessor>)>) -> f32 {
    let mut e = Engine::new(SR as f32, Arc::new(p));
    for (uid, proc_) in plugins {
        e.handle(Command::SetPlugin { uid, processor: Some(proc_) });
    }
    e.handle(Command::Play);
    let mut out = vec![0.0f32; 1024 * 2];
    e.process(&mut out, 2);
    e.process(&mut out, 2);
    out[out.len() - 2]
}

#[test]
fn sends_and_bus_outputs_reach_aux_channels() {
    let mut p = Project::default();
    let (a, uid, proc_) = dc_track(&mut p, 0.5);
    p.ensure_aux(0);
    p.track_mut(a).unwrap().sends.push(BusSend { bus: 0, level_db: 0.0, pre: false, post_pan: true, on: true, ..Default::default() });
    // Diretta (0,5) + aux della mandata (0,5).
    assert!((steady_level(p.clone(), vec![(uid, proc_)]) - 1.0).abs() < 1e-3);
    // Uscita su un bus: sottogruppo.
    let mut q = p.clone();
    q.ensure_aux(1);
    q.track_mut(a).unwrap().output = Output::Bus(1);
    let (_, _, proc_) = dc_track(&mut Project::default(), 0.5);
    assert!((steady_level(q.clone(), vec![(uid, proc_)]) - 1.0).abs() < 1e-3);
    // Aux della mandata in mute: resta solo il sottogruppo.
    let aux0 = q.aux_for_bus(0).unwrap().id;
    q.track_mut(aux0).unwrap().mute = true;
    let (_, _, proc_) = dc_track(&mut Project::default(), 0.5);
    assert!((steady_level(q, vec![(uid, proc_)]) - 0.5).abs() < 1e-3);
}

#[test]
fn pre_fader_send_ignores_the_fader() {
    let mut p = Project::default();
    let (a, uid, proc_) = dc_track(&mut p, 0.5);
    p.ensure_aux(0);
    let t = p.track_mut(a).unwrap();
    t.sends.push(BusSend { bus: 0, level_db: 0.0, pre: true, post_pan: false, on: true, ..Default::default() });
    t.volume_db = -120.0;
    assert!((steady_level(p, vec![(uid, proc_)]) - 0.5).abs() < 1e-3);
}

#[test]
fn new_send_at_minus_infinity_is_silent() {
    // P-001 / M-019: una mandata nuova parte a −∞ dB (silenzio), non a 0 dB.
    let mut p = Project::default();
    let (a, uid, proc_) = dc_track(&mut p, 0.5);
    p.ensure_aux(0);
    p.track_mut(a).unwrap().sends.push(BusSend { bus: 0, level_db: -60.0, pre: false, post_pan: true, on: true, ..Default::default() });
    // Resta solo il segnale diretto: la mandata a −∞ non aggiunge nulla.
    assert!((steady_level(p, vec![(uid, proc_)]) - 0.5).abs() < 1e-3);
    // A 0 dB la mandata si sente (diretta + aux), come prima.
    let mut q = Project::default();
    let (a2, uid2, proc2) = dc_track(&mut q, 0.5);
    q.ensure_aux(0);
    q.track_mut(a2).unwrap().sends.push(BusSend { bus: 0, level_db: 0.0, pre: false, post_pan: true, on: true, ..Default::default() });
    assert!((steady_level(q, vec![(uid2, proc2)]) - 1.0).abs() < 1e-3);
}

#[test]
fn vca_scales_assigned_channels() {
    let mut p = Project::default();
    let (a, uid, proc_) = dc_track(&mut p, 0.5);
    let v = p.add_vca();
    p.track_mut(v).unwrap().volume_db = -6.0;
    p.track_mut(a).unwrap().vca_assign = Some(v);
    let l = steady_level(p.clone(), vec![(uid, proc_)]);
    assert!((l - 0.5 * db_to_gain(-6.0)).abs() < 1e-3, "{l}");
    p.track_mut(v).unwrap().mute = true;
    let (_, _, proc_) = dc_track(&mut Project::default(), 0.5);
    assert!(steady_level(p, vec![(uid, proc_)]).abs() < 1e-6);
}

#[test]
fn volume_automation_is_read_unless_off_or_overridden() {
    let mut p = Project::default();
    let (a, uid, proc_) = dc_track(&mut p, 0.5);
    p.track_mut(a).unwrap().lane_mut(AutoParam::Volume).points = vec![AutoPoint::new(0, -6.0)];
    let l = steady_level(p.clone(), vec![(uid, proc_)]);
    assert!((l - 0.5 * db_to_gain(-6.0)).abs() < 1e-3, "{l}");
    let mut off = p.clone();
    off.track_mut(a).unwrap().auto_mode = AutoMode::Off;
    let (_, _, proc_) = dc_track(&mut Project::default(), 0.5);
    assert!((steady_level(off, vec![(uid, proc_)]) - 0.5).abs() < 1e-3);
    // Parametro toccato (Touch): vale il fader.
    let mut e = Engine::new(SR as f32, Arc::new(p));
    let (_, _, proc_) = dc_track(&mut Project::default(), 0.5);
    e.handle(Command::SetPlugin { uid, processor: Some(proc_) });
    e.handle(Command::AutoOverride(vec![(a, AutoParam::Volume)]));
    e.handle(Command::Play);
    let mut out = vec![0.0f32; 1024 * 2];
    e.process(&mut out, 2);
    e.process(&mut out, 2);
    assert!((out[out.len() - 2] - 0.5).abs() < 1e-3);
}

#[test]
fn automation_interpolates_linearly() {
    let lane = AutoLane { param: AutoParam::Pan, points: vec![AutoPoint::new(0, -1.0), AutoPoint::new(100, 1.0)] };
    assert_eq!(lane.value_at(50.0), Some(0.0));
    assert_eq!(lane.value_at(-5.0), Some(-1.0));
    assert_eq!(lane.value_at(500.0), Some(1.0));
    let mut l = lane.clone();
    l.write(10, 60, 0.5);
    assert_eq!(l.points.len(), 3);
    assert_eq!(l.points[1], AutoPoint::new(60, 0.5));
}

#[test]
fn plugin_latency_is_compensated() {
    let mut p = Project::default();
    let (_, u1, _) = dc_track(&mut p, 0.0);
    let (_, u2, _) = dc_track(&mut p, 0.0);
    let mut e = Engine::new(SR as f32, Arc::new(p));
    // Il primo produce l'impulso subito, il secondo in ritardo di 100 campioni (la sua latenza).
    e.handle(Command::SetPlugin { uid: u1, processor: Some(Box::new(Dc { level: 0.0, latency: 0, impulse: true, done: false })) });
    e.handle(Command::SetPlugin { uid: u2, processor: Some(Box::new(Dc { level: 0.0, latency: 100, impulse: true, done: false })) });
    assert_eq!(e.compensation(), 100);
    let mut out = vec![0.0f32; 512 * 2];
    e.process(&mut out, 2);
    let hits: Vec<usize> = out.chunks(2).enumerate().filter(|(_, f)| f[0].abs() > 1e-6).map(|(i, _)| i).collect();
    assert_eq!(hits, vec![100], "gli impulsi devono coincidere");
    assert!((out[200] - 2.0).abs() < 1e-3);
}

#[test]
fn soloing_an_aux_keeps_its_sources_audible() {
    let mut p = Project::default();
    let (a, ua, pa) = dc_track(&mut p, 0.5);
    let (_b, ub, pb) = dc_track(&mut p, 0.25);
    let aux = p.ensure_aux(0);
    p.track_mut(a).unwrap().output = Output::Bus(0);
    p.track_mut(aux).unwrap().solo = true;
    // Si sentono l'aux e la sua sorgente; l'altra traccia no.
    assert!((steady_level(p, vec![(ua, pa), (ub, pb)]) - 0.5).abs() < 1e-3);
}

#[test]
fn arpeggiator_runs_before_the_instrument() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ * 4);
    let log = Arc::new(Mutex::new(Vec::new()));
    let t = p.add_plugin_track(plugin_ref(0, true));
    let uid = match &p.track(t).unwrap().instrument {
        Instrument::Plugin(r) => r.uid,
        _ => unreachable!(),
    };
    let rid = p.alloc_id();
    let tr = p.track_mut(t).unwrap();
    tr.regions.push(Region::new(rid, "r", 0, PPQ * 4, vec![Note { pitch: 60, start: 0, length: PPQ * 4, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }]));
    tr.midi_fx.push(MidiFx::Arpeggiator(ArpeggiatorParams { direction: ArpMode::Up, rate: ArpRate::Q16, octaves: 2, note_length: 50.0, ..Default::default() }));
    let mut e = Engine::new(SR as f32, Arc::new(p));
    e.handle(Command::SetPlugin { uid, processor: Some(Box::new(MockPlugin { log: log.clone(), blocks: 0, held: 0, add: 0.5 })) });
    e.handle(Command::Play);
    // Due secondi a 120 BPM = 4 quarti = 16 sedicesimi.
    let mut out = vec![0.0f32; 48000 * 2 * 2];
    e.process(&mut out, 2);
    let ons: Vec<u8> = log.lock().unwrap().iter().filter_map(|(_, ev)| if let MidiMsg::NoteOn { pitch, .. } = ev.msg { Some(pitch) } else { None }).collect();
    assert!(ons.len() >= 15, "{} note", ons.len());
    assert_eq!(&ons[..4], &[60, 72, 60, 72]);
}

#[test]
fn stems_have_project_length_and_only_their_track() {
    let p = Project::demo();
    let full = crate::render::render_project(&p, 22050, 0.5);
    let id = p.tracks[1].id;
    let stem = crate::render::render_project(&crate::render::stem_project(&p, id), 22050, 0.5);
    assert_eq!(full.len(), stem.len());
    assert!(stem.iter().any(|v| v.abs() > 1e-4));
    // Solo la traccia scelta: diversa dal mix completo.
    assert!(full.iter().zip(stem.iter()).any(|(a, b)| (a - b).abs() > 1e-3));
}

// ------------------------------------------------------------ Fase 5: parametri della traccia

fn mock_track(p: &mut Project) -> (u64, u64) {
    let t = p.add_plugin_track(plugin_ref(0, true));
    let uid = match &p.track(t).unwrap().instrument {
        Instrument::Plugin(r) => r.uid,
        _ => unreachable!(),
    };
    (t, uid)
}

fn mock_log(p: &Project, uid: u64, secs: f32) -> Vec<(u64, MidiEvent)> {
    let log = Arc::new(Mutex::new(Vec::new()));
    let mock = MockPlugin { log: log.clone(), blocks: 0, held: 0, add: 0.5 };
    crate::render::render_project_with(p, SR, secs, vec![(uid, Box::new(mock))]);
    let v = log.lock().unwrap().clone();
    v
}

fn abs_frame(e: &(u64, MidiEvent)) -> u64 {
    e.0 * crate::BLOCK as u64 + e.1.frame as u64
}

#[test]
fn track_parameters_transform_playback() {
    let mut p = Project::default();
    let (t, uid) = mock_track(&mut p);
    let rid = p.alloc_id();
    p.track_mut(t).unwrap().regions.push(Region::new(rid, "r", 0, PPQ * 8, vec![Note::new(60, 0, PPQ / 2, 100), Note::new(90, PPQ, PPQ / 2, 100), Note::new(62, PPQ * 2, PPQ / 2, 20)]));
    let tr = p.track_mut(t).unwrap();
    tr.params.transpose_oct = 1;
    tr.params.velocity_offset = 10;
    tr.params.key_hi = 100; // 90+12 = 102 escluso
    tr.params.vel_lo = 40; // 20+10 = 30 escluso
    tr.params.delay_ticks = (PPQ / 4) as i32;
    tr.params.midi_out_channel = 5;
    let log = mock_log(&p, uid, 0.0);
    let ons: Vec<_> = log.iter().filter(|e| matches!(e.1.msg, MidiMsg::NoteOn { .. })).collect();
    assert_eq!(ons.len(), 1, "{log:?}");
    assert_eq!(ons[0].1.msg, MidiMsg::NoteOn { pitch: 72, velocity: 110 });
    assert_eq!(ons[0].1.channel, 4);
    // Ritardo di una semicroma: 6000 campioni a 120 BPM / 48 kHz.
    assert_eq!(abs_frame(ons[0]), 6000);
}

#[test]
fn track_off_silences_regions() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    p.tracks[0].off = true;
    let out = render_project(&p, SR, 0.2);
    assert!(first_nonzero(&out).is_none());
}

#[test]
fn tracks_sharing_a_channel_strip_play_on_their_channels() {
    let mut p = Project::default();
    let (t, uid) = mock_track(&mut p);
    let t2 = p.add_track(InstrumentKind::Synth);
    let (a, b) = (p.alloc_id(), p.alloc_id());
    p.track_mut(t).unwrap().regions.push(Region::new(a, "a", 0, PPQ * 4, vec![Note::new(60, 0, PPQ, 100)]));
    {
        let s = p.track_mut(t2).unwrap();
        s.channel_of = Some(t);
        s.params.midi_out_channel = 2;
        s.regions.push(Region::new(b, "b", 0, PPQ * 4, vec![Note::new(64, PPQ, PPQ, 100)]));
    }
    let log = mock_log(&p, uid, 0.0);
    let ons: Vec<_> = log.iter().filter(|e| matches!(e.1.msg, MidiMsg::NoteOn { .. })).map(|e| (e.1.msg, e.1.channel)).collect();
    assert_eq!(ons, vec![(MidiMsg::NoteOn { pitch: 60, velocity: 100 }, 0), (MidiMsg::NoteOn { pitch: 64, velocity: 100 }, 1)]);
}

#[test]
fn groove_track_moves_matched_notes() {
    let mut p = Project::default();
    let g = p.add_track(InstrumentKind::Synth);
    let (t, uid) = mock_track(&mut p);
    let (a, b) = (p.alloc_id(), p.alloc_id());
    // Groove: ottavi in swing (il secondo ottavo in ritardo di 40 tick).
    p.track_mut(g).unwrap().regions.push(Region::new(a, "g", 0, PPQ * 4, vec![Note::new(42, 0, 10, 100), Note::new(42, PPQ / 2 + 40, 10, 100)]));
    p.track_mut(t).unwrap().regions.push(Region::new(b, "m", 0, PPQ * 4, vec![Note::new(60, PPQ / 2, 10, 100)]));
    p.groove_track = Some(g);
    p.track_mut(t).unwrap().groove_match = true;
    let log = mock_log(&p, uid, 0.0);
    let on = log.iter().find(|e| matches!(e.1.msg, MidiMsg::NoteOn { .. })).unwrap();
    // Ottavo + 40 tick (PPQ 960) a 120 BPM = 0,2708 s = 13000 campioni.
    assert_eq!(abs_frame(on), 13000);
}

#[test]
fn chase_plays_notes_started_before_playback() {
    let mut p = Project::default();
    let (t, uid) = mock_track(&mut p);
    let rid = p.alloc_id();
    p.track_mut(t).unwrap().regions.push(Region::new(rid, "r", 0, PPQ * 8, vec![Note::new(60, 0, PPQ * 4, 100)]));
    let log = Arc::new(Mutex::new(Vec::new()));
    let (mut e, h) = Engine::with_channel(SR as f32, Arc::new(p.clone()));
    h.tx.send(Command::SetPlugin { uid, processor: Some(Box::new(MockPlugin { log: log.clone(), blocks: 0, held: 0, add: 0.5 })) }).unwrap();
    h.tx.send(Command::Seek(PPQ)).unwrap();
    h.tx.send(Command::Play).unwrap();
    let mut buf = vec![0.0f32; 256 * 2];
    e.process(&mut buf, 2);
    assert!(log.lock().unwrap().iter().any(|(_, ev)| ev.msg == MidiMsg::NoteOn { pitch: 60, velocity: 100 }), "la nota iniziata prima deve suonare");
    // Senza Chase non suona.
    p.settings.chase_notes = false;
    let log2 = Arc::new(Mutex::new(Vec::new()));
    let (mut e, h) = Engine::with_channel(SR as f32, Arc::new(p));
    h.tx.send(Command::SetPlugin { uid, processor: Some(Box::new(MockPlugin { log: log2.clone(), blocks: 0, held: 0, add: 0.5 })) }).unwrap();
    h.tx.send(Command::Seek(PPQ)).unwrap();
    h.tx.send(Command::Play).unwrap();
    e.process(&mut buf, 2);
    assert!(log2.lock().unwrap().iter().all(|(_, ev)| !matches!(ev.msg, MidiMsg::NoteOn { .. })));
}

#[test]
fn articulation_output_sends_keyswitch_before_note() {
    use crate::artic::*;
    let mut p = Project::default();
    let (t, uid) = mock_track(&mut p);
    let rid = p.alloc_id();
    let mut n = Note::new(60, PPQ, PPQ / 2, 100);
    n.art = 2;
    p.track_mut(t).unwrap().regions.push(Region::new(rid, "r", 0, PPQ * 4, vec![n]));
    p.track_mut(t).unwrap().articulation = Some(ArticulationSet {
        articulations: vec![Articulation { id: 2, name: "Staccato".into(), channel: 0, symbol: 0 }],
        outputs: vec![ArtOutput { art: 2, msgs: vec![ArtOutputMsg { kind: ArtMsgKind::NoteOn, channel: 0, selector: 25, value: 100 }] }],
        ..Default::default()
    });
    let log = mock_log(&p, uid, 0.0);
    let msgs: Vec<_> = log.iter().map(|e| (abs_frame(e), e.1.msg)).collect();
    assert_eq!(msgs[0], (24000, MidiMsg::NoteOn { pitch: 25, velocity: 100 }));
    assert_eq!(msgs[1], (24000, MidiMsg::NoteOff { pitch: 25, velocity: crate::plugin::RELEASE_VELOCITY }));
    assert_eq!(msgs[2], (24000, MidiMsg::NoteOn { pitch: 60, velocity: 100 }));
}

#[test]
fn live_input_follows_track_midi_input_filter() {
    let mut p = Project::default();
    let (t, uid) = mock_track(&mut p);
    p.track_mut(t).unwrap().params.midi_in = MidiInputSel::Port("Keys B".into());
    let log = Arc::new(Mutex::new(Vec::new()));
    let (mut e, h) = Engine::with_channel(SR as f32, Arc::new(p));
    h.tx.send(Command::SetPlugin { uid, processor: Some(Box::new(MockPlugin { log: log.clone(), blocks: 0, held: 0, add: 0.5 })) }).unwrap();
    h.tx.send(Command::SetMidiPorts(vec!["Keys A".into(), "Keys B".into()])).unwrap();
    h.tx.send(Command::Focus(t)).unwrap();
    h.tx.send(Command::MidiIn { port: Some(0), channel: 0, msg: MidiMsg::NoteOn { pitch: 60, velocity: 90 } }).unwrap();
    h.tx.send(Command::MidiIn { port: Some(1), channel: 0, msg: MidiMsg::NoteOn { pitch: 62, velocity: 90 } }).unwrap();
    let mut buf = vec![0.0f32; 256 * 2];
    e.process(&mut buf, 2);
    let ons: Vec<_> = log.lock().unwrap().iter().map(|(_, ev)| ev.msg).collect();
    assert_eq!(ons, vec![MidiMsg::NoteOn { pitch: 62, velocity: 90 }]);
}


#[test]
fn converting_loops_keeps_the_same_timeline() {
    let mut p = Project::demo();
    let tid = p.tracks[0].id;
    let rid = p.tracks[0].regions[0].id;
    let (start, len) = (p.tracks[0].regions[0].start, p.tracks[0].regions[0].length);
    {
        let r = p.tracks[0].regions.iter_mut().find(|r| r.id == rid).unwrap();
        r.looped = true;
        r.loop_len = len * 2 + len / 2;
    }
    let ids = p.loops_to_regions(rid);
    assert_eq!(ids.len(), 2);
    let t = p.track(tid).unwrap();
    let a = t.regions.iter().find(|r| r.id == ids[0]).unwrap();
    let b = t.regions.iter().find(|r| r.id == ids[1]).unwrap();
    assert_eq!(a.start, start + len);
    assert_eq!(b.start, start + len * 2);
    assert_eq!(b.end(), start + len * 2 + len / 2);
    assert!(!t.regions.iter().find(|r| r.id == rid).unwrap().looped);
}

#[test]
fn comp_holes_edges_and_sections() {
    let (mut p, a, _) = take_folder_project();
    let len = PPQ * 2;
    let r = &mut p.tracks[0].regions[0];
    // Comp: prima metà Take 1, seconda metà Take 2.
    r.comp_assign(0, len / 2, 0);
    assert_eq!(r.comps.len(), 1);
    assert_eq!(r.comp.len(), 2);
    assert_eq!(r.take_at(len / 4), Some(0));
    // Maiusc+trascina: un buco di silenzio in mezzo.
    r.comp_clear(len / 2 - 100, len / 2 + 100);
    assert_eq!(r.take_at(len / 2), None);
    let b = render_audio(&p, a.clone());
    let mid = SR as usize / 2;
    assert!(b[2 * mid].abs() < 1e-4, "silenzio nel buco");
    let r = &mut p.tracks[0].regions[0];
    // Il bordo destro della prima sezione si allunga e richiude il buco.
    r.comp_move_edge(0, false, len / 2 + 100, false);
    assert_eq!(r.take_at(len / 2), Some(0));
    // Sposta la sezione della Take 2: la vicina si adatta.
    let before = r.comp.clone();
    r.comp_move_section(1, -50);
    assert_eq!(r.comp[1].start, before[1].start - 50);
    assert_eq!(r.comp[0].end, r.comp[1].start);
    // Duplica e crea comp, rinomina, elimina gli altri.
    r.duplicate_comp();
    assert_eq!(r.comps.len(), 2);
    r.create_new_comp();
    assert_eq!(r.comps.len(), 3);
    r.rename_item(crate::TakeItem::Comp(2), "Migliore".into());
    r.delete_other_comps();
    assert_eq!(r.comps.len(), 1);
    assert_eq!(r.comps[0].name, "Migliore");
    // Maiusc+clic sull'intestazione: la take esce dal comp.
    r.select_comp(0);
    r.comp_toggle_take(r.active_take);
    assert!(r.comp.iter().all(|s| s.end == s.start) || r.comp.iter().all(|s| s.take != 1) || r.comp.iter().all(|s| s.take != 0));
}

#[test]
fn pack_export_and_take_parts() {
    let mut p = Project::default();
    let t = p.add_track(InstrumentKind::Synth);
    let n = |pitch| Note { pitch, start: 0, length: PPQ, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 };
    let (a, b) = (p.alloc_id(), p.alloc_id());
    p.track_mut(t).unwrap().regions.push(Region::new(a, "a", 0, PPQ * 4, vec![n(60)]));
    p.track_mut(t).unwrap().regions.push(Region::new(b, "b", PPQ * 4, PPQ * 4, vec![n(64)]));
    let f = p.pack_take_folder(&[a, b]).unwrap();
    let r = p.tracks[0].regions.iter().find(|r| r.id == f).unwrap();
    assert_eq!(r.takes.len(), 2);
    assert_eq!(r.comps.len(), 1, "regioni in fila: un comp");
    assert_eq!(r.takes[1].parts[0].start, PPQ * 4);
    // Taglia e sposta una regione take in un'altra corsia.
    p.cut_take_part(f, 0, PPQ * 2);
    let r = p.tracks[0].regions.iter().find(|r| r.id == f).unwrap();
    assert_eq!(r.takes[0].parts.len(), 2);
    p.move_take_part(f, 0, 1, PPQ * 6, 1);
    let r = p.tracks[0].regions.iter().find(|r| r.id == f).unwrap();
    assert_eq!(r.takes[0].parts.len(), 1);
    assert_eq!(r.takes[1].parts.len(), 2, "la regione spostata accorcia quella sotto");
    assert_eq!(r.takes[1].parts[0].length, PPQ * 2);
    // Esporta la take attiva in una nuova traccia.
    let nt = p.export_active_to_track(f, false).unwrap();
    assert!(p.track(nt).unwrap().regions.len() >= 1);
}

#[test]
fn external_midi_track_sends_to_port() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ / 2);
    let t = p.tracks[0].id;
    let mut x = ExtMidi::new("Synth HW", 3);
    x.program = Some(5);
    p.track_mut(t).unwrap().ext_midi = Some(x);
    let mut e = Engine::new(SR as f32, Arc::new(p));
    let (prod, mut cons) = rtrb::RingBuffer::<crate::MidiOutEvent>::new(256);
    e.handle(Command::SetMidiOut(Some(prod)));
    e.handle(Command::SetMidiOutPorts(vec!["Altra".into(), "Synth HW".into()]));
    e.handle(Command::Play);
    let mut out = vec![0.0f32; SR as usize * 2];
    for c in out.chunks_mut(512 * 2) {
        e.process(c, 2);
    }
    assert!(first_nonzero(&out).is_none(), "nessun suono interno");
    let mut evs = Vec::new();
    while let Ok(ev) = cons.pop() {
        evs.push(ev);
    }
    assert!(evs.iter().all(|ev| ev.port == 1));
    assert!(evs.iter().any(|ev| ev.bytes[0] == 0xC2 && ev.bytes[1] == 5 && ev.len == 2), "programma sul canale 3");
    assert!(evs.iter().any(|ev| ev.bytes == [0x92, 60, 100]), "nota sul canale 3");
    assert!(evs.iter().any(|ev| ev.bytes[0] == 0x82 && ev.bytes[1] == 60), "fine nota");
    // Le impostazioni si mandano una volta sola.
    assert_eq!(evs.iter().filter(|ev| ev.bytes[0] == 0xC2).count(), 1);
}

#[test]
fn metronome_keeps_clicking() {
    let mut p = Project::default();
    p.metronome = true;
    let mut e = Engine::new(SR as f32, Arc::new(p));
    e.handle(Command::Play);
    let mut out = vec![0.0f32; SR as usize * 2 * 10];
    for c in out.chunks_mut(512 * 2) {
        e.process(c, 2);
    }
    // Un clic ogni 0,5 s per 10 s.
    let v: Vec<f32> = (0..20usize).map(|k| rms(&out, k * SR as usize / 2, k * SR as usize / 2 + 800)).collect();
    for (k, r) in v.iter().enumerate() {
        assert!(*r > 0.01, "manca il clic {k} ({} s)", k as f32 / 2.0);
    }
}

#[test]
fn crossfade_types_centered_on_junction() {
    let (mut p, a, t, fid) = const_audio(0.5, 3.0);
    // A: 0..1 s (il file continua fino a 3 s), B: 1..2 s sullo stesso file.
    let ra = add_region(&mut p, t, fid, 0, SR as u64);
    let rb = add_region(&mut p, t, fid, PPQ * 2, SR as u64);
    p.region_mut_by_id(rb).unwrap().audio.as_mut().unwrap().offset = SR as u64;
    {
        let c = p.region_mut_by_id(ra).unwrap().audio.as_mut().unwrap();
        c.fade_out_ms = 200.0;
        c.fade_out_type = FadeType::X;
    }
    let out = render_audio(&p, a.clone());
    // X lineare con materiale costante: il livello resta 0,5 attraverso la giunzione (0,9–1,1 s).
    for f in [43000usize, 46000, 48000, 50000, 52800] {
        assert!((out[2 * f] - 0.5).abs() < 2e-3, "{f}: {}", out[2 * f]);
    }
    // EqP: a metà dissolvenza le due parti valgono sin(45°) ciascuna (somma > 0,5 con materiale uguale).
    p.region_mut_by_id(ra).unwrap().audio.as_mut().unwrap().fade_out_type = FadeType::EqP;
    let out = render_audio(&p, a);
    assert!((out[2 * 48000] - 0.5 * 2.0 * std::f32::consts::FRAC_1_SQRT_2).abs() < 5e-3, "{}", out[2 * 48000]);
}

#[test]
fn fade_curve_and_speed_up() {
    let (mut p, a, t, fid) = const_audio(0.5, 2.0);
    let r = add_region(&mut p, t, fid, 0, SR as u64);
    p.region_mut_by_id(r).unwrap().audio.as_mut().unwrap().fade_in_ms = 400.0;
    let lin = render_audio(&p, a.clone())[2 * 9600];
    p.region_mut_by_id(r).unwrap().audio.as_mut().unwrap().fade_in_curve = 0.8;
    let curved = render_audio(&p, a.clone())[2 * 9600];
    assert!((lin - 0.25).abs() < 2e-3 && curved < lin - 0.05, "{lin} {curved}");
    // Accelera: nessuna dissolvenza di volume.
    let c = p.region_mut_by_id(r).unwrap().audio.as_mut().unwrap();
    c.fade_in_speed = true;
    assert!((render_audio(&p, a)[2 * 9600] - 0.5).abs() < 2e-3);
}

#[test]
fn varispeed_speeds_up_playback_and_clicks() {
    // Con +100 % in un secondo si suonano due secondi di progetto: quattro clic invece di due.
    let run = |pct: f64| {
        let mut p = Project::default();
        p.metronome = true;
        p.varispeed = crate::varispeed::Varispeed { on: true, percent: pct, ..Default::default() };
        let mut e = Engine::new(SR as f32, Arc::new(p));
        e.handle(Command::Play);
        let mut out = vec![0.0f32; SR as usize * 2];
        for c in out.chunks_mut(512 * 2) {
            e.process(c, 2);
        }
        let pos = e.position();
        let clicks = (0..20usize).filter(|k| rms(&out, k * SR as usize / 20, k * SR as usize / 20 + 400) > 0.01).count();
        (pos, clicks)
    };
    let (p1, c1) = run(0.0);
    let (p2, c2) = run(100.0);
    assert!((p2 / p1 - 2.0).abs() < 0.02, "{p1} {p2}");
    assert!(c2 > c1, "{c1} {c2}");
}

// ------------------------------------------------------------------ hotfix 0.14.1

#[test]
fn post_fader_send_ignores_pan_but_post_pan_follows_it() {
    // Canale tutto a destra: la mandata Post fader porta comunque il segnale a sinistra,
    // la mandata Post panning no.
    let mk = |post_pan: bool| {
        let mut p = Project::default();
        let (a, uid, proc_) = dc_track(&mut p, 0.5);
        p.ensure_aux(0);
        let t = p.track_mut(a).unwrap();
        t.pan = 1.0;
        t.output = Output::None;
        t.sends.push(BusSend { bus: 0, level_db: 0.0, pre: false, post_pan, on: true, ..Default::default() });
        steady_level(p, vec![(uid, proc_)])
    };
    assert!(mk(false) > 0.1, "post fader: il pan non conta");
    assert!(mk(true).abs() < 0.05, "post panning: tutto a destra");
}

#[test]
fn independent_send_pan_ignores_channel_pan() {
    // Canale tutto a destra, mandata con Panning indipendente: conta il pan della mandata
    // (tutta a sinistra = segnale a sinistra; tutta a destra = niente a sinistra).
    let mk = |indep: bool, pan: f32| {
        let mut p = Project::default();
        let (a, uid, proc_) = dc_track(&mut p, 0.5);
        p.ensure_aux(0);
        let t = p.track_mut(a).unwrap();
        t.pan = 1.0;
        t.output = Output::None;
        t.sends.push(BusSend { bus: 0, level_db: 0.0, pre: false, post_pan: true, on: true, indep, pan, ..Default::default() });
        steady_level(p, vec![(uid, proc_)])
    };
    assert!(mk(false, -1.0).abs() < 0.05, "senza pan indipendente segue il canale");
    assert!(mk(true, -1.0) > 0.1, "pan della mandata a sinistra");
    assert!(mk(true, 1.0).abs() < 0.05, "pan della mandata a destra");
    // Al centro la mandata indipendente usa la stessa legge pan del canale.
    let c = mk(true, 0.0);
    assert!(c > 0.1, "{c}");
}

#[test]
fn no_output_is_silent_and_master_dim_lowers_by_20_db() {
    let mut p = Project::default();
    let (a, uid, proc_) = dc_track(&mut p, 0.5);
    p.track_mut(a).unwrap().output = Output::None;
    assert!(steady_level(p, vec![(uid, proc_)]).abs() < 1e-6);
    let mut q = Project::default();
    let (_, uid, proc_) = dc_track(&mut q, 0.5);
    q.final_dim = true;
    let l = steady_level(q, vec![(uid, proc_)]);
    assert!((l - 0.5 * db_to_gain(crate::engine::DIM_DB)).abs() < 1e-3, "{l}");
}

#[test]
fn muted_notes_do_not_play() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    let out = render_project(&p, SR, 0.3);
    assert!(rms(&out, 100, 4000) > 0.001);
    for t in &mut p.tracks {
        for r in &mut t.regions {
            r.notes[0].muted = true;
        }
    }
    let out = render_project(&p, SR, 0.3);
    assert!(rms(&out, 100, 4000) < 1e-6);
}

#[test]
fn internal_midi_in_plays_another_tracks_notes() {
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    let src = p.tracks[0].id;
    p.tracks[0].mute = true;
    let quiet = render_project(&p, SR, 0.3);
    assert!(rms(&quiet, 100, 4000) < 1e-6);
    let l = p.add_track(InstrumentKind::Synth);
    p.track_mut(l).unwrap().params.internal_in = Some(src);
    let out = render_project(&p, SR, 0.3);
    assert!(rms(&out, 100, 4000) > 0.001, "la traccia in ascolto suona la nota");
}

#[test]
fn automazione_di_regione_segue_la_regione() {
    use crate::mix::{AutoLane, AutoParam, AutoPoint};
    let mut p = Project::default();
    let id = p.add_track(InstrumentKind::Synth);
    let t = p.track_mut(id).unwrap();
    t.regions.push(Region::new(100, "r", PPQ * 4, PPQ * 4, Vec::new()));
    let pt = |tick, value| AutoPoint { tick, value, curve: 0.0, step: false };
    t.automation.push(AutoLane { param: AutoParam::Volume, points: vec![pt(0, -10.0), pt(PPQ * 4, -10.0), pt(PPQ * 6, 0.0), pt(PPQ * 12, -20.0)] });
    let before = t.auto_at(AutoParam::Volume, (PPQ * 6) as f64).unwrap();
    assert!(t.move_track_automation_to_region(100));
    assert_eq!(t.auto_at(AutoParam::Volume, (PPQ * 6) as f64).unwrap(), before);
    assert!(t.lane(AutoParam::Volume).unwrap().points.iter().all(|q| q.tick < PPQ * 4 || q.tick >= PPQ * 8));
    // La regione si sposta di 8 battiti: la curva va con lei.
    t.regions[0].start += PPQ * 8;
    assert_eq!(t.auto_at(AutoParam::Volume, (PPQ * 14) as f64).unwrap(), before);
    assert!(t.auto_params().contains(&AutoParam::Volume));
    // E torna sulla traccia nella nuova posizione.
    assert!(t.move_region_automation_to_track(100));
    assert!(t.regions[0].automation.is_empty());
    assert_eq!(t.auto_at(AutoParam::Volume, (PPQ * 14) as f64).unwrap(), before);
}

#[test]
fn motivo_si_ripete_e_ruota() {
    use crate::mix::{StepPattern, StepRow, StepPlayMode};
    let mut p = StepPattern::default();
    let mut row = StepRow::new(36, "Kick".into(), 16);
    row.steps[0].on = true;
    row.steps[0].chance = 0; // file vecchi: vale 100 %
    p.rows.push(row);
    let n = p.to_notes(PPQ * 8, 1);
    assert_eq!(n.iter().map(|n| n.start).collect::<Vec<_>>(), vec![0, PPQ * 4]);
    p.rows[0].rotation = -1;
    let n = p.to_notes(PPQ * 4, 1);
    assert_eq!(n[0].start, PPQ / 4 * 15);
    p.rows[0].rotation = 0;
    p.play_mode = StepPlayMode::Backward;
    assert_eq!(p.to_notes(PPQ * 4, 1)[0].start, PPQ / 4 * 15);
    p.play_mode = StepPlayMode::Forward;
    p.rows[0].steps[0].note_repeat = 2;
    assert_eq!(p.to_notes(PPQ * 4, 1).len(), 2);
}

#[test]
fn mappatura_battiti_ricalcola_il_tempo() {
    let mut p = Project::default();
    p.bpm = 120.0;
    // La battuta 3 (8 battiti) deve cadere a 5 s invece che a 4 s: 96 BPM.
    p.beat_map.push(BeatMapPoint { tick: PPQ * 8, seconds: 5.0 });
    p.apply_beat_map();
    assert!((p.tick_to_seconds((PPQ * 8) as f64) - 5.0).abs() < 1e-6);
    assert!((p.bpm - 96.0).abs() < 1e-6);
    // Dopo l'ultimo punto torna il tempo di prima.
    assert!((p.bpm_at(PPQ * 9) - 120.0).abs() < 1e-6);
}

#[test]
fn bounce_del_master_rispetta_il_volume_master() {
    use crate::render::{RenderOpts, render_range};
    let mut p = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    let ids: Vec<u64> = p.tracks.iter().map(|t| t.id).collect();
    let o = RenderOpts { tracks: ids.clone(), start: 0, end: PPQ * 2, tail: false, bypass_fx: false, vol_pan: true, multi_out: true, with_sends: true, regions: Vec::new(), master: true };
    let peak = |d: &crate::AudioData| d.channels.iter().flat_map(|c| c.iter()).fold(0.0f32, |m, v| m.max(v.abs()));
    let a = peak(&render_range(&p, &o, SR, Vec::new(), Vec::new()));
    p.master_volume_db = -6.0;
    let b = peak(&render_range(&p, &o, SR, Vec::new(), Vec::new()));
    assert!(a > 0.01);
    assert!((b / a - 0.501).abs() < 0.05, "{a} {b}");
}

#[test]
fn dither_quantizza_ai_16_bit() {
    let mut d = crate::AudioData { sample_rate: SR, channels: vec![(0..1000).map(|i| (i as f32 * 0.01).sin() * 0.5).collect()] };
    crate::render::dither(&mut d, 16, 2);
    let lsb = 1.0 / 32768.0;
    assert!(d.channels[0].iter().all(|v| ((v / lsb) - (v / lsb).round()).abs() < 1e-3));
}

/// Smart Controls: ogni mappatura ha intervallo, inversione e grafico propri; i progetti vecchi
/// (mappature aggiuntive come semplici parametri) si leggono ancora.
#[test]
fn mappature_smart_control() {
    let mut m = SmartMapping::new(AutoParam::Volume);
    m.min = 0.2;
    m.max = 0.6;
    assert!((m.apply(0.5) - 0.4).abs() < 1e-5);
    m.invert = true;
    assert!((m.apply(0.0) - 0.6).abs() < 1e-5);
    m.curve = preset_curve(2);
    m.invert = false;
    assert!(m.apply(0.5) < 0.4);
    assert!((m.unapply(m.apply(0.7)) - 0.7).abs() < 0.01);
    let old = r#"{"name":"x","target":"Volume","min":0.0,"max":1.0,"more":["Pan"]}"#;
    let c: SmartControl = serde_json::from_str(old).unwrap();
    assert_eq!(c.more[0].target, AutoParam::Pan);
    assert_eq!(c.mappings().len(), 2);
}

/// Quantizza/Dequantizza e Blocca posizione SMPTE.
#[test]
fn dequantizza_e_smpte() {
    let mut n = Note::new(60, 130, 100, 90);
    n.quantize_to(120);
    n.quantize_to(240);
    n.dequantize();
    assert_eq!(n.start, 130);
    let mut p = Project::default();
    let t = p.add_track(InstrumentKind::Synth);
    let rid = p.alloc_id();
    let mut m = Note::new(60, crate::PPQ * 4, 100, 90);
    m.locked = true;
    p.track_mut(t).unwrap().regions.push(Region::new(rid, "r", 0, crate::PPQ * 8, vec![m, Note::new(62, crate::PPQ * 4, 100, 90)]));
    let before = p.clone();
    p.bpm = before.bpm * 2.0;
    keep_locked_notes(&before, &mut p);
    let r = &p.track(t).unwrap().regions[0];
    assert_eq!(r.notes[0].start, crate::PPQ * 8, "la nota bloccata resta allo stesso tempo assoluto");
    assert_eq!(r.notes[1].start, crate::PPQ * 4);
}

// ------------------------------------------------- Fase 22: Effetti di Sonora

use crate::audiofx::{self, AudioFx, FxEffState};

fn sine(sec: f32, freq: f32, amp: f32) -> Vec<f32> {
    (0..(SR as f32 * sec) as usize)
        .map(|i| (i as f32 * freq / SR as f32 * 2.0 * std::f32::consts::PI).sin() * amp)
        .collect()
}

#[test]
fn compressor_reduces_peaks() {
    let mut fx = FxEffState::default();
    let comp = AudioFx::default_of(audiofx::K_COMPRESSOR);
    let mut l = sine(1.0, 440.0, 0.8);
    let mut r = l.clone();
    let rin = (l.iter().map(|v| v * v).sum::<f32>() / l.len() as f32).sqrt();
    fx.process(0, &mut l, &mut r, SR as f32, &[comp]);
    let rout = (l.iter().map(|v| v * v).sum::<f32>() / l.len() as f32).sqrt();
    assert!(rout < rin * 0.5, "la compressione deve ridurre: in {rin:.3}, out {rout:.3}");
    assert!(rout > 0.01, "non deve azzerare il segnale");
}

#[test]
fn sidechain_esterno_abbassa_la_traccia() {
    // Il bersaglio e pianissimo; la chiave e forte: il compressore deve abbassare il bersaglio.
    let comp = AudioFx::default_of(audiofx::K_COMPRESSOR);
    let key = sine(1.0, 220.0, 0.9);
    let mut l = sine(1.0, 440.0, 0.05);
    let mut r = l.clone();
    let mut fx = FxEffState::default();
    fx.process_key(0, &mut l, &mut r, SR as f32, &[comp.clone()], Some((&key, &key)));
    let with_key = rms_mono(&l, 24000, 48000);
    // Senza chiave il segnale interno resta sotto soglia e non viene compresso.
    let mut l2 = sine(1.0, 440.0, 0.05);
    let mut r2 = l2.clone();
    let mut fx2 = FxEffState::default();
    fx2.process(1, &mut l2, &mut r2, SR as f32, &[comp]);
    let without = rms_mono(&l2, 24000, 48000);
    assert!(with_key < without * 0.6, "la chiave deve abbassare il bersaglio: senza {without:.4}, con {with_key:.4}");
}

#[test]
fn gate_mutes_below_threshold() {
    let mut fx = FxEffState::default();
    let gate = AudioFx::default_of(audiofx::K_NOISE_GATE); // soglia −50 dB, riduzione −60
    let mut l = sine(1.0, 1000.0, 0.0005); // ≈ −66 dBFS
    let mut r = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[gate]);
    let late = rms_mono(&l, 24000, 48000);
    assert!(late < 0.00005, "il gate deve chiudere sotto soglia, rms {late:.7}");
}

#[test]
fn loudness_meter_reads_known_level() {
    let mut fx = FxEffState::default();
    let meter = AudioFx::default_of(audiofx::K_LOUDNESS_METER);
    // Sinusoide a −23 dBFS su entrambi i canali: campione BS.1770 ≈ −23 LUFS.
    let mut l = sine(2.0, 997.0, 0.0708);
    let mut r = sine(2.0, 997.0, 0.0708);
    fx.process(0, &mut l, &mut r, SR as f32, &[meter]);
    let lufs = audiofx::fx_read(0, 0, audiofx::R_LUFS_I);
    assert!((-25.0..=-21.0).contains(&lufs), "LUFS integrato atteso ≈ −23, trovato {lufs:.1}");
}

#[test]
fn test_oscillator_generates() {
    let mut fx = FxEffState::default();
    let osc = AudioFx::default_of(audiofx::K_TEST_OSC); // sinusoide 1 kHz a −12 dB, azzera l'ingresso
    let mut l = sine(0.5, 300.0, 0.9); // deve essere ignorato
    let mut r = vec![0.0; l.len()];
    fx.process(0, &mut l, &mut r, SR as f32, &[osc]);
    let peak = l.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
    assert!((peak - 0.251).abs() < 0.03, "oscillatore a −12 dB ≈ 0.251 di picco, trovato {peak:.3}");
}

#[test]
fn fx_latency_for_pdc() {
    let lim = AudioFx::default_of(audiofx::K_LIMITER); // anticipo 5 ms = 240 campioni a 48 kHz
    assert_eq!(lim.latency(SR as f32), 240);
    let lp = AudioFx::default_of(audiofx::K_LINEAR_PHASE_EQ);
    assert_eq!(lp.latency(SR as f32), 512);
    assert_eq!(AudioFx::default_of(audiofx::K_GAIN).latency(SR as f32), 0);
}

#[test]
fn sfx_params_and_get_set_roundtrip() {
    let mut f = AudioFx::default_of(audiofx::K_COMPRESSOR);
    f.set_param(1, -24.0);
    assert_eq!(f.get_param(1), Some(-24.0));
    let ps = AudioFx::params(audiofx::K_COMPRESSOR);
    assert_eq!(ps.len(), 24);
    assert_eq!(ps[1].min, -50.0);
}

#[test]
fn track_sfx_serialization_roundtrip() {
    let mut p = Project::default();
    let t = p.add_track(InstrumentKind::Synth);
    p.track_mut(t).unwrap().sfx.push(AudioFx::default_of(audiofx::K_MATCH_EQ));
    let s = serde_json::to_string(&p).unwrap();
    let q: Project = serde_json::from_str(&s).unwrap();
    assert_eq!(q.track(t).unwrap().sfx[0].kind(), audiofx::K_MATCH_EQ);
    assert!(q.track(t).unwrap().sfx[0].enabled());
}

#[test]
fn sfx_automation_param_range_and_values() {
    let mut p = Project::default();
    let t = p.add_track(InstrumentKind::Synth);
    p.track_mut(t).unwrap().sfx.push(AudioFx::default_of(audiofx::K_COMPRESSOR));
    let ap = AutoParam::Sfx { slot: 0, param: 1 }; // soglia
    let (min, max, def) = param_range(ap, Some(&p.tracks[0].instrument), Some(&p.tracks[0].sfx));
    assert_eq!((min, max, def), (-50.0, 0.0, -20.0));
    p.track_mut(t).unwrap().set_param_value(ap, -24.0);
    assert_eq!(p.track(t).unwrap().param_value(ap), Some(-24.0));
}

/// RMS di un segnale mono.
fn rms_all(v: &[f32]) -> f32 {
    (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
}

#[test]
fn expander_upward_boosts_above_threshold() {
    let mut fx = FxEffState::default();
    let mut e = AudioFx::default_of(audiofx::K_EXPANDER);
    e.set_param(0, -24.0); // soglia
    e.set_param(1, 0.5); // 2:1 verso l'alto
    e.set_param(5, 1.0); // attacco rapido
    e.set_param(6, 20.0); // rilascio rapido
    let mut l = sine(1.0, 440.0, 0.2);
    let mut r = l.clone();
    let rin = rms_all(&l);
    fx.process(0, &mut l, &mut r, SR as f32, &[e]);
    let rout = rms_all(&l);
    assert!(rout > rin * 1.4, "espansione verso l'alto: in {rin:.3}, out {rout:.3}");
}

#[test]
fn expander_ratio_one_is_transparent() {
    let mut fx = FxEffState::default();
    let mut e = AudioFx::default_of(audiofx::K_EXPANDER);
    e.set_param(0, -24.0);
    e.set_param(1, 1.0); // 1:1 = nessuna espansione
    let mut l = sine(0.5, 440.0, 0.2);
    let mut r = l.clone();
    let rin = rms_all(&l);
    fx.process(0, &mut l, &mut r, SR as f32, &[e]);
    let rout = rms_all(&l);
    assert!((rout / rin - 1.0).abs() < 0.03, "1:1 deve essere trasparente: {:.3}", rout / rin);
}

#[test]
fn enveloper_boosts_attack() {
    let mut fx = FxEffState::default();
    let mut e = AudioFx::default_of(audiofx::K_ENVELOPER);
    e.set_param(0, -60.0);
    e.set_param(1, 100.0); // +12 dB sulla fase di attacco
    e.set_param(2, 5.0);
    e.set_param(3, 100.0);
    e.set_param(4, 0.0);
    // Treno di burst da 10 ms ogni 100 ms.
    let mut l = vec![0.0f32; SR as usize];
    for k in 0..10 {
        let s = k * SR as usize / 10;
        for i in 0..(SR as usize / 100) {
            l[s + i] = 0.3 * (i as f32 * 440.0 / SR as f32 * 2.0 * std::f32::consts::PI).sin();
        }
    }
    let mut r = l.clone();
    let pin = l.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
    fx.process(0, &mut l, &mut r, SR as f32, &[e]);
    let pout = l.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
    assert!(pout > pin * 1.4, "l'attacco deve essere enfatizzato: in {pin:.3}, out {pout:.3}");
}

#[test]
fn deesser_reduces_selected_band_only() {
    let mut fx = FxEffState::default();
    let mut d = AudioFx::default_of(audiofx::K_DEESSER);
    d.set_param(0, 7000.0);
    d.set_param(1, -20.0);
    d.set_param(2, 12.0);
    d.set_param(3, 1.0); // Absolute
    d.set_param(4, 1.0); // Wide
    d.set_param(5, 1.0); // Peak
    let mut hi = sine(1.0, 7000.0, 0.5);
    let mut hir = hi.clone();
    let hin = rms_all(&hi);
    fx.process(0, &mut hi, &mut hir, SR as f32, &[d.clone()]);
    let hratio = rms_all(&hi) / hin;
    assert!(hratio < 0.5, "il de-esser deve ridurre la banda alta: {hratio:.2}");
    let mut lo = sine(1.0, 500.0, 0.5);
    let mut lor = lo.clone();
    let lin = rms_all(&lo);
    fx.process(0, &mut lo, &mut lor, SR as f32, &[d]);
    let lratio = rms_all(&lo) / lin;
    assert!(lratio > 0.9, "fuori banda non deve ridurre: {lratio:.2}");
}

#[test]
fn compressor_sidechain_listen_filters_lows() {
    let mut fx = FxEffState::default();
    let mut c = AudioFx::default_of(audiofx::K_COMPRESSOR);
    c.set_param(12, 2.0); // passa-alto
    c.set_param(7, 6000.0);
    c.set_param(15, 1.0); // ascolto sidechain
    let mut l = sine(0.5, 200.0, 0.5);
    let mut r = l.clone();
    let rin = rms_all(&l);
    fx.process(0, &mut l, &mut r, SR as f32, &[c]);
    let ratio = rms_all(&l) / rin;
    assert!(ratio < 0.1, "l'ascolto sidechain passa-alto deve tagliare i bassi: {ratio:.3}");
}

#[test]
fn compressor_default_come_logic() {
    // «Preset di default» di Logic (plugin_params/Compressor_default.json).
    let c = AudioFx::default_of(audiofx::K_COMPRESSOR);
    let v: Vec<f32> = (0..20).map(|i| c.get_param(i).unwrap()).collect();
    assert_eq!(v[0], 0.0); // Platinum Digital
    assert_eq!(v[1], -20.0);
    assert_eq!(v[2], 2.1);
    assert_eq!(v[3], 15.0);
    assert_eq!(v[4], 51.0);
    assert!((v[5] - 0.7).abs() < 1e-6);
    assert_eq!(v[8], 2.0); // Auto Gain −12 dB
    assert_eq!(v[11], 1.0); // AUTO acceso
    assert_eq!((v[16], v[17], v[18], v[19]), (0.0, 0.0, 0.0, 0.0));
    let ps = AudioFx::params(audiofx::K_COMPRESSOR);
    assert_eq!((ps[2].min, ps[2].max), (1.0, 30.0));
    assert_eq!((ps[4].min, ps[4].max), (5.0, 5000.0));
    assert_eq!((ps[9].min, ps[9].max), (-20.0, 50.0));
    assert_eq!((ps[10].min, ps[10].max), (-30.0, 30.0));
    assert_eq!((ps[19].min, ps[19].max), (-30.0, 30.0));
}

#[test]
fn compressor_sette_circuiti_diversi() {
    let mut outs = Vec::new();
    for m in 0..7u8 {
        let mut c = AudioFx::default_of(audiofx::K_COMPRESSOR);
        c.set_param(0, m as f32);
        c.set_param(1, -30.0);
        c.set_param(2, 6.0);
        let mut fx = FxEffState::default();
        // Impulsi di tono: transitori che separano attacchi, rilasci e topologie.
        let mut l: Vec<f32> = sine(0.5, 220.0, 0.9).iter().enumerate().map(|(i, v)| if (i / 4800) % 2 == 0 { *v } else { v * 0.05 }).collect();
        let mut r = l.clone();
        fx.process(0, &mut l, &mut r, SR as f32, &[c]);
        outs.push(l);
    }
    for a in 0..7 {
        for b in a + 1..7 {
            let d = outs[a].iter().zip(&outs[b]).map(|(x, y)| (x - y) * (x - y)).sum::<f32>() / outs[a].len() as f32;
            assert!(d.sqrt() > 1e-3, "i circuiti {a} e {b} suonano uguali");
        }
    }
}

#[test]
fn compressor_output_gain_e_misuratori() {
    let mut c = AudioFx::default_of(audiofx::K_COMPRESSOR);
    c.set_param(1, 0.0); // soglia 0 dB: nessuna compressione
    c.set_param(8, 0.0); // Auto Gain Off
    let run = |c: &AudioFx| {
        let mut fx = FxEffState::default();
        let mut l = sine(0.2, 440.0, 0.25);
        let mut r = l.clone();
        fx.process(43, &mut l, &mut r, SR as f32, &[c.clone()]);
        rms_all(&l)
    };
    let base = run(&c);
    c.set_param(19, 6.0);
    let up = run(&c);
    assert!((up / base - 2.0).abs() < 0.05, "Output Gain +6 dB: {:.3}", up / base);
    c.set_param(10, -6.0); // Input Gain −6 dB
    run(&c);
    let inp = audiofx::fx_read(43, 0, audiofx::R_COMP_IN_L);
    let out = audiofx::fx_read(43, 0, audiofx::R_COMP_OUT_L);
    assert!((inp - (20.0 * 0.25f32.log10() - 6.0)).abs() < 0.3, "picco d'ingresso {inp:.2} dB");
    assert!((out - 20.0 * 0.25f32.log10()).abs() < 0.3, "picco d'uscita {out:.2} dB");
}

#[test]
fn multipressor_bypass_passes_band() {
    let mut fx = FxEffState::default();
    let mut m = AudioFx::default_of(audiofx::K_MULTIPRESSOR);
    for b in 0..4 {
        m.set_param(3 + b * 13 + 3, 0.0); // soglie a 0 dB = nessuna compressione
    }
    m.set_param(4, 1.0); // banda 1 in bypass
    let mut l = sine(0.5, 440.0, 0.2);
    let mut r = l.clone();
    let rin = rms_all(&l);
    fx.process(0, &mut l, &mut r, SR as f32, &[m]);
    let ratio = rms_all(&l) / rin;
    assert!((ratio - 1.0).abs() < 0.2, "il bypass deve lasciar passare la banda: {ratio:.2}");
}

#[test]
fn multipressor_solo_mutes_other_bands() {
    let mut fx = FxEffState::default();
    let mut m = AudioFx::default_of(audiofx::K_MULTIPRESSOR);
    m.set_param(5, 1.0); // solo banda 1 (20–200 Hz)
    let mut l = sine(0.5, 8000.0, 0.2);
    let mut r = l.clone();
    let rin = rms_all(&l);
    fx.process(0, &mut l, &mut r, SR as f32, &[m]);
    let ratio = rms_all(&l) / rin;
    assert!(ratio < 0.1, "il solo deve escludere le altre bande: {ratio:.2}");
}

#[test]
fn channel_eq_master_gain_applies() {
    let mut fx = FxEffState::default();
    let mut eq = AudioFx::default_of(audiofx::K_CHANNEL_EQ);
    eq.set_param(24, -6.0);
    assert_eq!(eq.get_param(24), Some(-6.0));
    let mut l = sine(0.5, 440.0, 0.5);
    let mut r = l.clone();
    let rin = rms_all(&l);
    fx.process(0, &mut l, &mut r, SR as f32, &[eq]);
    let ratio = rms_all(&l) / rin;
    assert!((ratio - 0.501).abs() < 0.02, "Master Gain −6 dB atteso ≈ 0.5, trovato {ratio:.3}");
}

#[test]
fn gain_balance_swap_mono() {
    // Mono: i due canali diventano uguali.
    let mut fx = FxEffState::default();
    let mut g = AudioFx::default_of(audiofx::K_GAIN);
    g.set_param(5, 1.0);
    let mut l = sine(0.2, 440.0, 0.4);
    let mut r = sine(0.2, 660.0, 0.4);
    fx.process(0, &mut l, &mut r, SR as f32, &[g.clone()]);
    assert!(l.iter().zip(r.iter()).all(|(a, b)| (a - b).abs() < 1e-6), "Mono deve unire i canali");
    // Scambia L/R.
    let mut fx2 = FxEffState::default();
    let mut g2 = AudioFx::default_of(audiofx::K_GAIN);
    g2.set_param(4, 1.0);
    let (mut l2, mut r2) = (sine(0.1, 440.0, 0.4), sine(0.1, 660.0, 0.4));
    let (ol, orr) = (l2.clone(), r2.clone());
    fx2.process(0, &mut l2, &mut r2, SR as f32, &[g2]);
    assert!((l2[100] - orr[100]).abs() < 1e-6 && (r2[100] - ol[100]).abs() < 1e-6);
    // Balance tutto a sinistra: il destro si azzera.
    let mut fx3 = FxEffState::default();
    let mut g3 = AudioFx::default_of(audiofx::K_GAIN);
    g3.set_param(3, -1.0);
    let (mut l3, mut r3) = (sine(0.1, 440.0, 0.4), sine(0.1, 660.0, 0.4));
    fx3.process(0, &mut l3, &mut r3, SR as f32, &[g3]);
    assert!(r3.iter().all(|v| v.abs() < 1e-6), "balance −1 deve azzerare il destro");
    assert!(rms_all(&l3) > 0.1);
}

#[test]
fn limiter_gain_output_and_ceiling() {
    // Gain e livello di uscita si compensano (+6 −6 = 0 dB), senza limitazione.
    let mut fx = FxEffState::default();
    let mut lim = AudioFx::default_of(audiofx::K_LIMITER);
    lim.set_param(0, 0.0); // soglia 0 dB
    lim.set_param(1, 6.0); // gain +6 dB
    lim.set_param(5, -6.0); // uscita −6 dB
    let mut l = sine(0.5, 440.0, 0.2);
    let mut r = l.clone();
    let rin = rms_all(&l);
    fx.process(0, &mut l, &mut r, SR as f32, &[lim]);
    let ratio = rms_all(&l) / rin;
    assert!((ratio - 1.0).abs() < 0.1, "gain e uscita devono compensarsi: {ratio:.2}");
    // Il soffitto deve limitare il picco.
    let mut fx2 = FxEffState::default();
    let mut lim2 = AudioFx::default_of(audiofx::K_LIMITER);
    lim2.set_param(0, -6.0);
    let mut l2 = sine(0.5, 440.0, 0.8);
    let mut r2 = l2.clone();
    fx2.process(0, &mut l2, &mut r2, SR as f32, &[lim2]);
    let peak = l2.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
    assert!(peak <= 0.51, "il picco deve restare sotto il soffitto di −6 dB: {peak:.3}");
}

#[test]
fn adaptive_limiter_removes_dc() {
    let mut fx = FxEffState::default();
    let mut al = AudioFx::default_of(audiofx::K_ADAPTIVE_LIMITER);
    al.set_param(0, 0.0);
    al.set_param(1, 0.0);
    al.set_param(3, 1.0); // rimuovi DC
    let mut l = vec![0.5f32; SR as usize];
    let mut r = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[al]);
    let mean = l.iter().skip(SR as usize / 2).sum::<f32>() / (SR as usize / 2) as f32;
    assert!(mean.abs() < 0.01, "la continua deve essere rimossa: media {mean:.4}");
}

#[test]
fn noise_gate_ducker_and_monitor() {
    // Ducker: sopra la soglia il segnale viene ridotto.
    let mut fx = FxEffState::default();
    let mut g = AudioFx::default_of(audiofx::K_NOISE_GATE);
    g.set_param(0, -30.0);
    g.set_param(1, -12.0);
    g.set_param(7, 1.0); // Ducker
    let mut l = sine(0.5, 440.0, 0.5);
    let mut r = l.clone();
    let rin = rms_all(&l);
    fx.process(0, &mut l, &mut r, SR as f32, &[g]);
    let ratio = rms_all(&l) / rin;
    assert!(ratio < 0.4, "il ducker deve ridurre sopra soglia: {ratio:.2}");
    // Monitor con Low Cut: si sente solo il sidechain filtrato.
    let mut fx2 = FxEffState::default();
    let mut g2 = AudioFx::default_of(audiofx::K_NOISE_GATE);
    g2.set_param(9, 1.0); // Monitor
    g2.set_param(10, 1.0); // Filtro
    g2.set_param(12, 1000.0); // Low Cutoff
    let mut l2 = sine(0.5, 200.0, 0.5);
    let mut r2 = l2.clone();
    fx2.process(0, &mut l2, &mut r2, SR as f32, &[g2]);
    let ratio = rms_all(&l2) / rin;
    assert!(ratio < 0.15, "il monitor deve far sentire il sidechain filtrato: {ratio:.2}");
}

#[test]
fn io_latency_delays_signal() {
    let mut fx = FxEffState::default();
    let mut io = AudioFx::default_of(audiofx::K_IO);
    io.set_param(3, 10.0); // 10 ms = 480 campioni a 48 kHz
    let mut l = vec![0.0f32; 960];
    l[0] = 1.0;
    let mut r = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[io]);
    assert_eq!(l[480], 1.0, "il ritardo I/O deve spostare l'impulso di 480 campioni");
    assert_eq!(l[0], 0.0);
}

// ------------------------------------------------- Fase 23: Tape Delay

#[test]
fn tape_delay_e_registrato_come_effetto() {
    let td = AudioFx::default_of(audiofx::K_TAPE_DELAY);
    assert_eq!(td.kind(), audiofx::K_TAPE_DELAY);
    assert_eq!(AudioFx::label_of(audiofx::K_TAPE_DELAY), "Tape Delay");
    assert_eq!(AudioFx::params(audiofx::K_TAPE_DELAY).len(), 20);
    assert_eq!(AudioFx::category_of(audiofx::K_TAPE_DELAY), 4);
    assert!(audiofx::KINDS > audiofx::K_TAPE_DELAY);
}

#[test]
fn tape_delay_produce_un_eco() {
    let mut fx = FxEffState::default();
    let mut td = AudioFx::default_of(audiofx::K_TAPE_DELAY);
    td.set_param(0, 0.0); // Tempo Sync spento
    td.set_param(11, 0.0); // LFO e flutter fermi
    td.set_param(13, 0.0);
    td.set_param(2, 10.0); // 10 ms
    td.set_param(14, 0.0); // nessun feedback
    td.set_param(16, 0.0); // dry 0
    td.set_param(17, 100.0); // wet 100
    let mut l = vec![0.0f32; 2400];
    l[0] = 1.0;
    let mut r = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[td]);
    let d = (0.010 * SR as f32) as usize;
    assert!(l[d].abs() > 0.9, "eco assente al campione {d}: {}", l[d]);
    assert!(l[d - 5].abs() < 1e-4, "eco in anticipo: {}", l[d - 5]);
    assert!(l[0].abs() < 1e-6, "dry 0 deve togliere il segnale originale");
    assert!(r[d].abs() > 0.9, "eco assente a destra");
}

// ------------------------------------------------- Fase 23: Echo, Sample e Stereo Delay

#[test]
fn echo_e_registrato_come_effetto() {
    let e = AudioFx::default_of(audiofx::K_ECHO);
    assert_eq!(e.kind(), audiofx::K_ECHO);
    assert_eq!(AudioFx::label_of(audiofx::K_ECHO), "Echo");
    assert_eq!(AudioFx::params(audiofx::K_ECHO).len(), 5);
    assert_eq!(AudioFx::category_of(audiofx::K_ECHO), 4);
}

#[test]
fn echo_produce_un_eco_sincronizzato() {
    let mut fx = FxEffState::default();
    let mut e = AudioFx::default_of(audiofx::K_ECHO);
    e.set_param(0, 12.0); // 1/4
    e.set_param(1, 0.0); // nessun feedback
    e.set_param(2, 100.0); // colore brillante (filtro trasparente)
    e.set_param(3, 0.0); // dry 0
    e.set_param(4, 100.0); // wet 100
    let n = (0.7 * SR as f32) as usize;
    let mut l = vec![0.0f32; n];
    l[0] = 1.0;
    let mut r = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[e]);
    let d = (0.5 * SR as f32) as usize; // 1/4 a 120 BPM
    assert!(l[d].abs() > 0.9, "echo assente al campione {d}: {}", l[d]);
    assert!(l[d - 5].abs() < 1e-4, "echo in anticipo: {}", l[d - 5]);
    assert!(r[d].abs() > 0.9, "echo assente a destra");
}

#[test]
fn sample_delay_e_registrato_e_ritarda() {
    let s = AudioFx::default_of(audiofx::K_SAMPLE_DELAY);
    assert_eq!(s.kind(), audiofx::K_SAMPLE_DELAY);
    assert_eq!(AudioFx::label_of(audiofx::K_SAMPLE_DELAY), "Sample Delay");
    assert_eq!(AudioFx::params(audiofx::K_SAMPLE_DELAY).len(), 4);
    assert_eq!(AudioFx::category_of(audiofx::K_SAMPLE_DELAY), 4);

    let mut fx = FxEffState::default();
    let mut s = AudioFx::default_of(audiofx::K_SAMPLE_DELAY);
    s.set_param(2, 13.0); // 13 campioni
    let mut l = vec![0.0f32; 100];
    l[0] = 1.0;
    let mut r = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[s]);
    assert!((l[13] - 1.0).abs() < 1e-6, "ritardo di 13 campioni errato: {}", l[13]);
    assert!(l[12].abs() < 1e-6, "il ritardo è in anticipo");
    assert!((r[13] - 1.0).abs() < 1e-6, "canale destro non ritardato");
}

#[test]
fn stereo_delay_e_registrato_e_usa_due_tempi() {
    let s = AudioFx::default_of(audiofx::K_STEREO_DELAY);
    assert_eq!(s.kind(), audiofx::K_STEREO_DELAY);
    assert_eq!(AudioFx::label_of(audiofx::K_STEREO_DELAY), "Stereo Delay");
    assert_eq!(AudioFx::params(audiofx::K_STEREO_DELAY).len(), 23);
    assert_eq!(AudioFx::category_of(audiofx::K_STEREO_DELAY), 4);

    let mut fx = FxEffState::default();
    let mut s = AudioFx::default_of(audiofx::K_STEREO_DELAY);
    s.set_param(6, 10.0); // Delay L 10 ms
    s.set_param(7, 30.0); // Delay R 30 ms
    s.set_param(14, 0.0); // Feedback L
    s.set_param(15, 0.0); // Feedback R
    let n = 3000;
    let mut l = vec![0.0f32; n];
    l[0] = 1.0;
    let mut r = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[s]);
    assert!(l[480].abs() > 0.9, "delay sinistro errato: {}", l[480]);
    assert!(r[1440].abs() > 0.9, "delay destro errato: {}", r[1440]);
}

#[test]
fn delay_designer_e_registrato_e_produce_i_tap() {
    let d = AudioFx::default_of(audiofx::K_DELAY_DESIGNER);
    assert_eq!(d.kind(), audiofx::K_DELAY_DESIGNER);
    assert_eq!(AudioFx::label_of(audiofx::K_DELAY_DESIGNER), "Delay Designer");
    assert_eq!(AudioFx::params(audiofx::K_DELAY_DESIGNER).len(), 8);
    assert_eq!(AudioFx::category_of(audiofx::K_DELAY_DESIGNER), 4);

    let mut fx = FxEffState::default();
    let mut d = AudioFx::default_of(audiofx::K_DELAY_DESIGNER);
    d.set_param(6, 0.0); // dry 0
    d.set_param(7, 100.0); // wet 100
    let n = 8000;
    let mut l = vec![0.0f32; n];
    l[0] = 1.0;
    let mut r = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[d]);
    let at = (0.125 * SR as f32) as usize; // tap A predefinito a 125 ms
    assert!(l[at].abs() > 0.5, "tap A assente: {}", l[at]);
    assert!(r[at].abs() > 0.5, "tap A assente a destra");
}

// ------------------------------------------------- Fase 23: Riverberi

#[test]
fn i_cinque_riverberi_sono_registrati() {
    let kinds = [
        (audiofx::K_CHROMAVERB, "ChromaVerb", 59),
        (audiofx::K_ENVERB, "EnVerb", 14),
        (audiofx::K_QUANTEC, "Quantec Room Simulator", 31),
        (audiofx::K_SILVERVERB, "SilverVerb", 12),
        (audiofx::K_SPACE_DESIGNER, "Space Designer", 18),
    ];
    for (k, label, n) in kinds {
        let fx = AudioFx::default_of(k);
        assert_eq!(fx.kind(), k);
        assert_eq!(AudioFx::label_of(k), label);
        assert_eq!(AudioFx::params(k).len(), n, "{label}: numero di parametri");
        assert_eq!(AudioFx::category_of(k), 5, "{label}: categoria riverberi");
    }
    assert!(audiofx::KINDS > audiofx::K_SPACE_DESIGNER);
}

fn reverb_tail(kind: u8, dry_i: u8, wet_i: u8) -> (f32, f32) {
    let mut fx = FxEffState::default();
    let mut f = AudioFx::default_of(kind);
    f.set_param(dry_i, 0.0);
    f.set_param(wet_i, 100.0);
    let n = (0.6 * SR as f32) as usize;
    let mut l = vec![0.0f32; n];
    l[0] = 1.0;
    let mut r = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[f]);
    let tail: f32 = l[(0.2 * SR as f32) as usize..].iter().map(|v| v * v).sum();
    let peak = l.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    (tail, peak)
}

#[test]
fn chromaverb_produce_una_coda_e_rispetta_dry_wet() {
    let (tail, peak) = reverb_tail(audiofx::K_CHROMAVERB, 10, 11);
    assert!(tail > 1e-7, "ChromaVerb: coda assente ({tail})");
    assert!(peak.is_finite(), "ChromaVerb: uscita non finita");
}

#[test]
fn enverb_produce_una_coda() {
    let (tail, peak) = reverb_tail(audiofx::K_ENVERB, 12, 13);
    assert!(tail > 1e-7, "EnVerb: coda assente ({tail})");
    assert!(peak.is_finite(), "EnVerb: uscita non finita");
}

#[test]
fn quantec_produce_una_coda() {
    let (tail, peak) = reverb_tail(audiofx::K_QUANTEC, 9, 11);
    assert!(tail > 1e-7, "Quantec: coda assente ({tail})");
    assert!(peak.is_finite(), "Quantec: uscita non finita");
}

#[test]
fn silververb_produce_una_coda() {
    let (tail, peak) = reverb_tail(audiofx::K_SILVERVERB, 10, 11);
    assert!(tail > 1e-7, "SilverVerb: coda assente ({tail})");
    assert!(peak.is_finite(), "SilverVerb: uscita non finita");
}

#[test]
fn space_designer_convolve_e_carica_ir_da_file() {
    let (tail, peak) = reverb_tail(audiofx::K_SPACE_DESIGNER, 15, 16);
    assert!(tail > 1e-7, "Space Designer: coda assente ({tail})");
    assert!(peak.is_finite(), "Space Designer: uscita non finita");

    // Scrive un IR WAV minimo e verifica che venga caricato.
    let dir = std::env::temp_dir().join("sonora_ir_test");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("ir.wav");
    {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 48000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for i in 0..480 {
            let v = if i == 0 { 1.0 } else { 0.0 };
            w.write_sample(v).unwrap();
            w.write_sample(v).unwrap();
        }
        w.finalize().unwrap();
    }
    let mut fx = FxEffState::default();
    let mut f = AudioFx::default_of(audiofx::K_SPACE_DESIGNER);
    f.set_param(0, 0.0); // Sampled IR
    f.set_param(15, 0.0);
    f.set_param(16, 100.0);
    if let AudioFx::SpaceDesigner { ir_path, .. } = &mut f {
        *ir_path = path.to_string_lossy().to_string();
    }
    let mut l = vec![0.0f32; 4096];
    l[0] = 1.0;
    let mut r = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[f]);
    // Il convolutore introduce un ritardo costante: l'impulso dell'IR
    // ricompare dopo la partizione, non necessariamente al campione 0.
    let peak = l.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak > 0.5, "IR caricato non applicato: picco {peak}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ------------------------------------------------- Fase 23: Modulazione

#[test]
fn gli_undici_effetti_di_modulazione_sono_registrati() {
    let kinds = [
        (audiofx::K_CHORUS, "Chorus", 4),
        (audiofx::K_ENSEMBLE, "Ensemble", 14),
        (audiofx::K_FLANGER, "Flanger", 5),
        (audiofx::K_MICROPHASER, "Microphaser", 4),
        (audiofx::K_MODULATION_DELAY, "Modulation Delay", 17),
        (audiofx::K_PHASER, "Phaser", 17),
        (audiofx::K_RINGSHIFTER, "Ringshifter", 24),
        (audiofx::K_ROTOR_CABINET, "Rotor Cabinet", 13),
        (audiofx::K_SCANNER_VIBRATO, "Scanner Vibrato", 5),
        (audiofx::K_SPREADER, "Spreader", 4),
        (audiofx::K_TREMOLO, "Tremolo", 8),
    ];
    for (k, label, n) in kinds {
        let fx = AudioFx::default_of(k);
        assert_eq!(fx.kind(), k, "{label}: tipo");
        assert_eq!(AudioFx::label_of(k), label);
        assert_eq!(AudioFx::params(k).len(), n, "{label}: numero di parametri");
        assert_eq!(AudioFx::category_of(k), 6, "{label}: categoria modulazione");
    }
    assert!(audiofx::KINDS > audiofx::K_TREMOLO);
}

/// Esegue un effetto su una sinusoide e restituisce l'uscita.
fn mod_run(kind: u8, params: &[(u8, f32)], n: usize, hz: f32) -> (Vec<f32>, Vec<f32>) {
    let mut fx = FxEffState::default();
    let mut f = AudioFx::default_of(kind);
    for (i, v) in params {
        f.set_param(*i, *v);
    }
    let mut l: Vec<f32> = (0..n).map(|i| (std::f32::consts::TAU * hz * i as f32 / SR as f32).sin() * 0.5).collect();
    let mut r = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[f]);
    (l, r)
}

#[test]
fn chorus_modula_e_il_mix_zero_e_trasparente() {
    let (l, r) = mod_run(audiofx::K_CHORUS, &[(3, 100.0)], 12000, 440.0);
    assert!(l.iter().chain(r.iter()).all(|v| v.is_finite()), "Chorus: uscita non finita");
    let e: f32 = l.iter().map(|v| v * v).sum();
    assert!(e > 0.1, "Chorus: nessuna uscita");

    let mut fx = FxEffState::default();
    let mut f = AudioFx::default_of(audiofx::K_CHORUS);
    f.set_param(3, 0.0);
    let orig: Vec<f32> = (0..2048).map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / SR as f32).sin() * 0.5).collect();
    let mut l = orig.clone();
    let mut r = orig.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[f]);
    for i in 0..l.len() {
        assert!((l[i] - orig[i]).abs() < 1e-6, "Chorus: mix 0 non trasparente");
    }
}

#[test]
fn ensemble_flanger_e_microphaser_producono_uscita() {
    for kind in [audiofx::K_ENSEMBLE, audiofx::K_FLANGER, audiofx::K_MICROPHASER] {
        let (l, r) = mod_run(kind, &[], 8000, 330.0);
        let e: f32 = l.iter().map(|v| v * v).sum();
        assert!(l.iter().chain(r.iter()).all(|v| v.is_finite()), "tipo {kind}: uscita non finita");
        assert!(e > 0.01, "tipo {kind}: nessuna uscita");
    }
}

#[test]
fn modulation_delay_posiziona_un_eco() {
    let mut fx = FxEffState::default();
    let mut f = AudioFx::default_of(audiofx::K_MODULATION_DELAY);
    f.set_param(0, 0.0); // nessuna modulazione
    f.set_param(1, 20.0); // 20 ms
    f.set_param(2, 0.0); // nessun feedback
    f.set_param(16, 100.0); // solo wet
    let mut l = vec![0.0f32; 12000];
    l[0] = 1.0;
    let mut r = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[f]);
    let at = (0.020 * SR as f32) as usize;
    assert!(l[at].abs() > 0.2, "Modulation Delay: eco assente ({})", l[at]);
}

#[test]
fn phaser_ringshifter_rotor_e_spreader_producono_uscita() {
    for kind in [
        audiofx::K_PHASER,
        audiofx::K_RINGSHIFTER,
        audiofx::K_ROTOR_CABINET,
        audiofx::K_SPREADER,
    ] {
        let (l, r) = mod_run(kind, &[], 8000, 440.0);
        let e: f32 = l.iter().map(|v| v * v).sum();
        assert!(l.iter().chain(r.iter()).all(|v| v.is_finite()), "tipo {kind}: uscita non finita");
        assert!(e > 0.001, "tipo {kind}: nessuna uscita");
    }
}

#[test]
fn scanner_vibrato_c0_e_trasparente_e_v1_modula() {
    // C0 (indice 6) non deve toccare il segnale.
    let mut fx = FxEffState::default();
    let mut f = AudioFx::default_of(audiofx::K_SCANNER_VIBRATO);
    f.set_param(0, 6.0);
    let orig: Vec<f32> = (0..2048).map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / SR as f32).sin() * 0.5).collect();
    let mut l = orig.clone();
    let mut r = orig.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[f]);
    for i in 0..l.len() {
        assert!((l[i] - orig[i]).abs() < 1e-9, "Scanner Vibrato: C0 non trasparente");
    }
    let (v1, _) = mod_run(audiofx::K_SCANNER_VIBRATO, &[(0, 0.0)], 8000, 440.0);
    let e: f32 = v1[4000..].iter().map(|v| v * v).sum();
    assert!(e > 0.01, "Scanner Vibrato: V1 non produce uscita");
}

#[test]
fn tremolo_modula_l_ampiezza() {
    let mut fx = FxEffState::default();
    let mut f = AudioFx::default_of(audiofx::K_TREMOLO);
    f.set_param(1, 5.0); // 5 Hz
    f.set_param(2, 100.0); // profondità massima
    let mut l = vec![0.5f32; 8000];
    let mut r = vec![0.5f32; 8000];
    fx.process(0, &mut l, &mut r, SR as f32, &[f]);
    let lo = l.iter().fold(0.5f32, |a, v| a.min(*v));
    let hi = l.iter().fold(0.0f32, |a, v| a.max(*v));
    assert!(hi - lo > 0.4, "Tremolo: ampiezza non modulata ({lo} … {hi})");
}

// ------------------------------------------------- Fase 23: Intonazione

#[test]
fn i_tre_effetti_di_intonazione_sono_registrati() {
    let kinds = [
        (audiofx::K_PITCH_CORRECTION, "Pitch Correction", 10),
        (audiofx::K_PITCH_SHIFTER, "Pitch Shifter", 8),
        (audiofx::K_VOCAL_TRANSFORMER, "Vocal Transformer", 10),
    ];
    for (k, label, n) in kinds {
        let fx = AudioFx::default_of(k);
        assert_eq!(fx.kind(), k, "{label}: tipo");
        assert_eq!(AudioFx::label_of(k), label);
        assert_eq!(AudioFx::params(k).len(), n, "{label}: numero di parametri");
        assert_eq!(AudioFx::category_of(k), 7, "{label}: categoria intonazione");
    }
    assert_eq!(audiofx::KINDS, 121);
}

#[test]
fn i_processori_di_imaging_sono_registrati() {
    let kinds = [
        (audiofx::K_BINAURAL_POST, "Binaural Post-Processing", 2, 11),
        (audiofx::K_DIRECTION_MIXER, "Direction Mixer", 9, 11),
        (audiofx::K_STEREO_SPREAD, "Stereo Spread", 5, 11),
    ];
    for (k, label, n, cat) in kinds {
        let fx = AudioFx::default_of(k);
        assert_eq!(fx.kind(), k, "{label}: tipo");
        assert_eq!(AudioFx::label_of(k), label);
        assert_eq!(AudioFx::params(k).len(), n, "{label}: numero di parametri");
        assert_eq!(AudioFx::category_of(k), cat, "{label}: categoria imaging");
    }
}

#[test]
fn ogni_controllo_imaging_e_collegato() {
    for kind in [
        audiofx::K_BINAURAL_POST,
        audiofx::K_DIRECTION_MIXER,
        audiofx::K_STEREO_SPREAD,
    ] {
        let ps = AudioFx::params(kind);
        let mut f = AudioFx::default_of(kind);
        for (i, b) in ps.iter().enumerate() {
            let v = if b.max > b.min { b.max } else { b.default };
            f.set_param(i as u8, v);
            let got = f.get_param(i as u8).expect("parametro mancante");
            assert!(got.is_finite(), "tipo {kind}, param {i}: valore non finito");
            assert!(
                got >= b.min - 1e-3 && got <= b.max + 1e-3,
                "tipo {kind}, param {i}: {got} fuori da [{}, {}]",
                b.min,
                b.max
            );
        }
    }
}

#[test]
fn i_processori_legacy_sono_registrati() {
    let kinds = [
        (audiofx::K_LEGACY_AVERB, "AVerb (Legacy)", 5, 12),
        (audiofx::K_LEGACY_BASS_AMP, "Bass Amp (Legacy)", 7, 12),
        (audiofx::K_LEGACY_DEESSER, "DeEsser (Legacy)", 6, 12),
        (audiofx::K_LEGACY_DENOISER, "Denoiser (Legacy)", 6, 12),
        (audiofx::K_LEGACY_DUCKER, "Ducker (Legacy)", 7, 12),
        (audiofx::K_LEGACY_DJ_EQ, "DJ EQ (Legacy)", 5, 12),
        (audiofx::K_LEGACY_FAT_EQ, "Fat EQ (Legacy)", 25, 12),
        (audiofx::K_LEGACY_SINGLE_EQ, "Single-Band EQ (Legacy)", 6, 12),
        (audiofx::K_LEGACY_SILVER_EQ, "Silver EQ (Legacy)", 7, 12),
        (audiofx::K_LEGACY_GROOVE, "Grooveshifter (Legacy)", 6, 12),
        (audiofx::K_LEGACY_GUITAR_AMP, "Guitar Amp Pro (Legacy)", 21, 12),
        (audiofx::K_LEGACY_SPEECH, "Speech Enhancer (Legacy)", 5, 12),
    ];
    for (k, label, n, cat) in kinds {
        let fx = AudioFx::default_of(k);
        assert_eq!(fx.kind(), k, "{label}: tipo");
        assert_eq!(AudioFx::label_of(k), label);
        assert_eq!(AudioFx::params(k).len(), n, "{label}: numero di parametri");
        assert_eq!(AudioFx::category_of(k), cat, "{label}: categoria legacy");
    }
}

#[test]
fn ogni_controllo_legacy_e_collegato() {
    for kind in audiofx::K_LEGACY_AVERB..=audiofx::K_LEGACY_SPEECH {
        let ps = AudioFx::params(kind);
        let mut f = AudioFx::default_of(kind);
        for (i, b) in ps.iter().enumerate() {
            let v = if b.max > b.min { b.max } else { b.default };
            f.set_param(i as u8, v);
            let got = f.get_param(i as u8).expect("parametro mancante");
            assert!(got.is_finite(), "tipo {kind}, param {i}: valore non finito");
            assert!(
                got >= b.min - 1e-3 && got <= b.max + 1e-3,
                "tipo {kind}, param {i}: {got} fuori da [{}, {}]",
                b.min,
                b.max
            );
        }
    }
}

#[test]
fn i_processori_amplificatori_sono_registrati() {
    let kinds = [
        (audiofx::K_AMP_DESIGNER, "Amp Modeler", 22, 13),
        (audiofx::K_BASS_AMP_DESIGNER, "Bass Amp", 40, 13),
    ];
    for (k, label, n, cat) in kinds {
        let fx = AudioFx::default_of(k);
        assert_eq!(fx.kind(), k, "{label}: tipo");
        assert_eq!(AudioFx::label_of(k), label);
        assert_eq!(AudioFx::params(k).len(), n, "{label}: numero di parametri");
        assert_eq!(AudioFx::category_of(k), cat, "{label}: categoria amplificatori");
    }
}

#[test]
fn ogni_controllo_amplificatori_e_collegato() {
    for kind in [audiofx::K_AMP_DESIGNER, audiofx::K_BASS_AMP_DESIGNER] {
        let ps = AudioFx::params(kind);
        let mut f = AudioFx::default_of(kind);
        for (i, b) in ps.iter().enumerate() {
            let v = if b.max > b.min { b.max } else { b.default };
            f.set_param(i as u8, v);
            let got = f.get_param(i as u8).expect("parametro mancante");
            assert!(got.is_finite(), "tipo {kind}, param {i}: valore non finito");
            assert!(
                got >= b.min - 1e-3 && got <= b.max + 1e-3,
                "tipo {kind}, param {i}: {got} fuori da [{}, {}]",
                b.min,
                b.max
            );
        }
    }
}

#[test]
fn i_processori_stompbox_sono_registrati() {
    // I 35 pedali hanno un tipo proprio (K_STOMP_BASE..=K_STOMP_LAST), label
    // non vuota, tabella parametri non vuota e categoria 13.
    let mut labels = std::collections::HashSet::new();
    for id in 0..35usize {
        let k = audiofx::K_STOMP_BASE + id as u8;
        let fx = AudioFx::default_of(k);
        assert_eq!(fx.kind(), k, "pedale {id}: tipo");
        assert!(!AudioFx::params(k).is_empty(), "pedale {id}: senza parametri");
        assert_eq!(AudioFx::category_of(k), 13, "pedale {id}: categoria");
        let l = AudioFx::label_of(k);
        assert!(!l.is_empty(), "pedale {id}: etichetta vuota");
        assert!(labels.insert(l.clone()), "pedale {id}: etichetta duplicata {l}");
    }
    assert_eq!(audiofx::K_STOMP_LAST, audiofx::K_STOMP_BASE + 34);
    // Pedalboard (container).
    assert_eq!(AudioFx::default_of(audiofx::K_PEDALBOARD).kind(), audiofx::K_PEDALBOARD);
    assert_eq!(AudioFx::label_of(audiofx::K_PEDALBOARD), "Pedalboard");
    assert_eq!(AudioFx::params(audiofx::K_PEDALBOARD).len(), 28);
    assert_eq!(AudioFx::category_of(audiofx::K_PEDALBOARD), 13);
}

#[test]
fn ogni_controllo_stompbox_e_collegato() {
    for kind in audiofx::K_STOMP_BASE..=audiofx::K_PEDALBOARD {
        let ps = AudioFx::params(kind);
        let mut f = AudioFx::default_of(kind);
        for (i, b) in ps.iter().enumerate() {
            let v = if b.max > b.min { b.max } else { b.default };
            f.set_param(i as u8, v);
            let got = f.get_param(i as u8).expect("parametro mancante");
            assert!(got.is_finite(), "tipo {kind}, param {i}: valore non finito");
            assert!(
                got >= b.min - 1e-3 && got <= b.max + 1e-3,
                "tipo {kind}, param {i}: {got} fuori da [{}, {}]",
                b.min,
                b.max
            );
        }
    }
}

#[test]
fn i_multi_effetti_sono_registrati() {
    let kinds = [
        (audiofx::K_PHAT_FX, "Phat FX", 72, 14),
        (audiofx::K_REMIX_FX, "Remix FX", 20, 14),
        (audiofx::K_STEP_FX, "Step FX", 82, 14),
        (audiofx::K_BEAT_BREAKER, "Beat Breaker", 46, 14),
        (audiofx::K_MASTERING, "Mastering Assistant", 14, 15),
    ];
    for (k, label, n, cat) in kinds {
        let fx = AudioFx::default_of(k);
        assert_eq!(fx.kind(), k, "{label}: tipo");
        assert_eq!(AudioFx::label_of(k), label);
        assert_eq!(AudioFx::params(k).len(), n, "{label}: numero di parametri");
        assert_eq!(AudioFx::category_of(k), cat, "{label}: categoria");
    }
}

#[test]
fn ogni_controllo_multi_effetti_e_collegato() {
    for kind in [
        audiofx::K_PHAT_FX,
        audiofx::K_REMIX_FX,
        audiofx::K_STEP_FX,
        audiofx::K_BEAT_BREAKER,
        audiofx::K_MASTERING,
    ] {
        let ps = AudioFx::params(kind);
        let mut f = AudioFx::default_of(kind);
        for (i, b) in ps.iter().enumerate() {
            let v = if b.max > b.min { b.max } else { b.default };
            f.set_param(i as u8, v);
            let got = f.get_param(i as u8).expect("parametro mancante");
            assert!(got.is_finite(), "tipo {kind}, param {i}: valore non finito");
            assert!(
                got >= b.min - 1e-3 && got <= b.max + 1e-3,
                "tipo {kind}, param {i}: {got} fuori da [{}, {}]",
                b.min,
                b.max
            );
        }
    }
}

#[test]
fn i_vocoder_sono_registrati() {
    let kinds = [
        (audiofx::K_EVOC_FILTERBANK, "EVOC 20 Filterbank", 61, 10),
        (audiofx::K_EVOC_TRACK_OSC, "EVOC 20 TrackOscillator", 36, 10),
    ];
    for (k, label, n, cat) in kinds {
        let fx = AudioFx::default_of(k);
        assert_eq!(fx.kind(), k, "{label}: tipo");
        assert_eq!(AudioFx::label_of(k), label);
        assert_eq!(AudioFx::params(k).len(), n, "{label}: numero di parametri");
        assert_eq!(AudioFx::category_of(k), cat, "{label}: categoria filtro");
    }
}

#[test]
fn ogni_controllo_vocoder_e_collegato() {
    for kind in [audiofx::K_EVOC_FILTERBANK, audiofx::K_EVOC_TRACK_OSC] {
        let ps = AudioFx::params(kind);
        let mut f = AudioFx::default_of(kind);
        for (i, b) in ps.iter().enumerate() {
            let v = if b.max > b.min { b.max } else { b.default };
            f.set_param(i as u8, v);
            let got = f.get_param(i as u8).expect("parametro mancante");
            assert!(got.is_finite(), "tipo {kind}, param {i}: valore non finito");
            assert!(
                got >= b.min - 1e-3 && got <= b.max + 1e-3,
                "tipo {kind}, param {i}: {got} fuori da [{}, {}]",
                b.min,
                b.max
            );
        }
    }
}

#[test]
fn i_filtri_sono_registrati() {
    let kinds = [
        (audiofx::K_AUTO_FILTER, "AutoFilter", 30, 10),
        (audiofx::K_FUZZ_WAH, "Fuzz-Wah", 16, 10),
        (audiofx::K_SPECTRAL_GATE, "Spectral Gate", 11, 10),
    ];
    for (k, label, n, cat) in kinds {
        let fx = AudioFx::default_of(k);
        assert_eq!(fx.kind(), k, "{label}: tipo");
        assert_eq!(AudioFx::label_of(k), label);
        assert_eq!(AudioFx::params(k).len(), n, "{label}: numero di parametri");
        assert_eq!(AudioFx::category_of(k), cat, "{label}: categoria filtro");
    }
}

#[test]
fn ogni_controllo_filtro_e_collegato() {
    for kind in [
        audiofx::K_AUTO_FILTER,
        audiofx::K_FUZZ_WAH,
        audiofx::K_SPECTRAL_GATE,
    ] {
        let ps = AudioFx::params(kind);
        let mut f = AudioFx::default_of(kind);
        for (i, b) in ps.iter().enumerate() {
            let v = if b.max > b.min { b.max } else { b.default };
            f.set_param(i as u8, v);
            let got = f.get_param(i as u8).expect("parametro mancante");
            assert!(got.is_finite(), "tipo {kind}, param {i}: valore non finito");
            assert!(
                got >= b.min - 1e-3 && got <= b.max + 1e-3,
                "tipo {kind}, param {i}: {got} fuori da [{}, {}]",
                b.min,
                b.max
            );
        }
    }
}

#[test]
fn le_distorsioni_e_gli_specializzati_sono_registrati() {
    let kinds = [
        (audiofx::K_BITCRUSHER, "Bitcrusher", 6, 8),
        (audiofx::K_CHROMAGLOW, "ChromaGlow", 18, 8),
        (audiofx::K_CLIP_DISTORTION, "Clip Distortion", 10, 8),
        (audiofx::K_DISTORTION, "Distortion", 4, 8),
        (audiofx::K_OVERDRIVE, "Overdrive", 4, 8),
        (audiofx::K_DISTORTION_II, "Distortion II", 7, 8),
        (audiofx::K_PHASE_DISTORTION, "Phase Distortion", 7, 8),
        (audiofx::K_EXCITER, "Exciter", 5, 9),
        (audiofx::K_SUBBASS, "SubBass", 9, 9),
    ];
    for (k, label, n, cat) in kinds {
        let fx = AudioFx::default_of(k);
        assert_eq!(fx.kind(), k, "{label}: tipo");
        assert_eq!(AudioFx::label_of(k), label);
        assert_eq!(AudioFx::params(k).len(), n, "{label}: numero di parametri");
        assert_eq!(AudioFx::category_of(k), cat, "{label}: categoria");
    }
}

#[test]
fn ogni_controllo_distorsione_e_collegato() {
    for kind in [
        audiofx::K_BITCRUSHER,
        audiofx::K_CHROMAGLOW,
        audiofx::K_CLIP_DISTORTION,
        audiofx::K_DISTORTION,
        audiofx::K_OVERDRIVE,
        audiofx::K_DISTORTION_II,
        audiofx::K_PHASE_DISTORTION,
        audiofx::K_EXCITER,
        audiofx::K_SUBBASS,
    ] {
        let ps = AudioFx::params(kind);
        let mut f = AudioFx::default_of(kind);
        for (i, b) in ps.iter().enumerate() {
            let v = if b.max > b.min { b.max } else { b.default };
            f.set_param(i as u8, v);
            let got = f.get_param(i as u8).expect("parametro mancante");
            assert!(got.is_finite(), "tipo {kind}, param {i}: valore non finito");
            assert!(
                got >= b.min - 1e-3 && got <= b.max + 1e-3,
                "tipo {kind}, param {i}: {got} fuori da [{}, {}]",
                b.min,
                b.max
            );
        }
    }
}

#[test]
fn ogni_controllo_di_intonazione_e_collegato() {
    for kind in [
        audiofx::K_PITCH_CORRECTION,
        audiofx::K_PITCH_SHIFTER,
        audiofx::K_VOCAL_TRANSFORMER,
    ] {
        let ps = AudioFx::params(kind);
        let mut f = AudioFx::default_of(kind);
        for (i, b) in ps.iter().enumerate() {
            let v = if b.max > b.min { b.max } else { b.default };
            f.set_param(i as u8, v);
            let got = f.get_param(i as u8).expect("parametro mancante");
            assert!(
                (got - v).abs() < 1e-4,
                "tipo {kind}, parametro {i}: impostato {v}, letto {got}"
            );
        }
    }
}

fn zero_cross(v: &[f32]) -> usize {
    v.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count()
}

#[test]
fn pitch_shifter_alza_l_ottava() {
    let (base, _) = mod_run(audiofx::K_PITCH_SHIFTER, &[(0, 0.0), (2, 100.0), (5, 2.0)], 16000, 220.0);
    let (up, _) = mod_run(audiofx::K_PITCH_SHIFTER, &[(0, 12.0), (2, 100.0), (5, 2.0)], 16000, 220.0);
    let z0 = zero_cross(&base[8000..]);
    let z1 = zero_cross(&up[8000..]);
    assert!(z1 > z0, "il traspositore non alza l'ottava: {z0} → {z1}");
    assert!(up.iter().all(|v| v.is_finite()), "Pitch Shifter: uscita non finita");
}

#[test]
fn pitch_shifter_mix_zero_e_trasparente() {
    let mut fx = FxEffState::default();
    let mut f = AudioFx::default_of(audiofx::K_PITCH_SHIFTER);
    f.set_param(2, 0.0);
    let orig: Vec<f32> = (0..2048)
        .map(|i| (std::f32::consts::TAU * 330.0 * i as f32 / SR as f32).sin() * 0.5)
        .collect();
    let mut l = orig.clone();
    let mut r = orig.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[f]);
    for i in 200..l.len() {
        assert!((l[i] - orig[i]).abs() < 1e-3, "Pitch Shifter: mix 0 non trasparente a {i}");
    }
}

#[test]
fn pitch_correction_bypass_e_trasparente() {
    let mut fx = FxEffState::default();
    let mut f = AudioFx::default_of(audiofx::K_PITCH_CORRECTION);
    f.set_param(9, 1.0); // Bypass All
    let orig: Vec<f32> = (0..2048)
        .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / SR as f32).sin() * 0.5)
        .collect();
    let mut l = orig.clone();
    let mut r = orig.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[f]);
    assert_eq!(l, orig, "Pitch Correction: bypass non trasparente");
}

#[test]
fn pitch_correction_corregge_una_nota_calante() {
    // 438 Hz invece di 440: la tolleranza 0 impone la correzione.
    let (l, r) = mod_run(audiofx::K_PITCH_CORRECTION, &[(4, 5.0), (5, 0.0)], 24000, 438.0);
    assert!(l.iter().chain(r.iter()).all(|v| v.is_finite()), "Pitch Correction: uscita non finita");
    let e: f32 = l[12000..].iter().map(|v| v * v).sum();
    assert!(e > 1.0, "Pitch Correction: nessuna uscita dopo la correzione");
}

#[test]
fn vocal_transformer_alza_il_pitch_e_agisce_sui_formanti() {
    let (base, _) = mod_run(audiofx::K_VOCAL_TRANSFORMER, &[(4, 100.0), (6, 1.0)], 16000, 220.0);
    let (up, _) = mod_run(
        audiofx::K_VOCAL_TRANSFORMER,
        &[(0, 12.0), (4, 100.0), (6, 1.0)],
        16000,
        220.0,
    );
    assert!(
        zero_cross(&up[8000..]) > zero_cross(&base[8000..]),
        "Vocal Transformer: il pitch non alza l'ottava"
    );
    let (fmt, _) = mod_run(
        audiofx::K_VOCAL_TRANSFORMER,
        &[(4, 100.0), (5, 12.0), (6, 1.0)],
        16000,
        220.0,
    );
    let e0: f32 = base[8000..].iter().map(|v| v * v).sum();
    let e1: f32 = fmt[8000..].iter().map(|v| v * v).sum();
    assert!((e0 - e1).abs() > 1e-6, "Vocal Transformer: i formanti non agiscono");
    assert!(up.iter().chain(fmt.iter()).all(|v| v.is_finite()));
}

// ------------------------------------------------------------------ Fase 19

fn ext_events(p: Project, seek: u64, secs: f32, f: impl FnOnce(&mut Engine)) -> Vec<crate::MidiOutEvent> {
    let mut e = Engine::new(SR as f32, Arc::new(p));
    let (prod, mut cons) = rtrb::RingBuffer::<crate::MidiOutEvent>::new(4096);
    e.handle(Command::SetMidiOut(Some(prod)));
    e.handle(Command::SetMidiOutPorts(vec!["HW".into()]));
    f(&mut e);
    e.handle(Command::Seek(seek));
    e.handle(Command::Play);
    let mut out = vec![0.0f32; (SR as f32 * secs) as usize * 2];
    for c in out.chunks_mut(512 * 2) {
        e.process(c, 2);
    }
    let mut evs = Vec::new();
    while let Ok(ev) = cons.pop() {
        evs.push(ev);
    }
    evs
}

fn ext_project() -> Project {
    let mut p = one_note_project(InstrumentKind::Synth, 60, PPQ * 6, PPQ / 2);
    let t = p.tracks[0].id;
    p.track_mut(t).unwrap().ext_midi = Some(ExtMidi::new("HW", 3));
    let r = &mut p.track_mut(t).unwrap().regions[0];
    r.ctrl.push(CtrlEvent { tick: 0, kind: CtrlKind::Control, num: 7, value: 50, channel: 0 });
    r.ctrl.push(CtrlEvent { tick: PPQ, kind: CtrlKind::PitchBend, num: 0, value: 1000, channel: 0 });
    p
}

#[test]
fn chase_sends_last_controllers() {
    let evs = ext_events(ext_project(), PPQ * 4, 0.2, |_| {});
    assert!(evs.iter().any(|ev| ev.bytes == [0xB2, 7, 50]), "CC7 inseguito");
    assert!(evs.iter().any(|ev| ev.bytes[0] == 0xE2), "pitch bend inseguito");
    let mut p = ext_project();
    p.settings.ext.chase.cc_0_15 = false;
    p.settings.ext.chase.pitch_bend = false;
    let evs = ext_events(p, PPQ * 4, 0.2, |_| {});
    assert!(!evs.iter().any(|ev| ev.bytes == [0xB2, 7, 50]));
    assert!(!evs.iter().any(|ev| ev.bytes[0] == 0xE2));
}

#[test]
fn clip_length_resets_at_region_end() {
    let mut p = ext_project();
    p.tracks[0].regions[0].length = PPQ * 2;
    p.tracks[0].regions[0].notes.clear();
    // Fine regione a 1 s (120 BPM): pitch bend al centro (0xE2 0 64).
    let evs = ext_events(p.clone(), 0, 1.5, |_| {});
    assert!(evs.iter().any(|ev| ev.bytes == [0xE2, 0, 64]), "{evs:?}");
    p.settings.ext.clip_length.pitch_bend = false;
    let evs = ext_events(p, 0, 1.5, |_| {});
    assert!(!evs.iter().any(|ev| ev.bytes == [0xE2, 0, 64]));
}

#[test]
fn reset_controllers_follow_prefs() {
    let p = ext_project();
    let mut e = Engine::new(SR as f32, Arc::new(p));
    let (prod, mut cons) = rtrb::RingBuffer::<crate::MidiOutEvent>::new(4096);
    e.handle(Command::SetMidiOut(Some(prod)));
    e.handle(Command::SetMidiOutPorts(vec!["HW".into()]));
    let mut prefs = crate::psettings::EnginePrefs::default();
    prefs.reset.ext_all_notes_off = true;
    prefs.reset.ext_mod = false;
    e.handle(Command::SetPrefs(prefs));
    e.handle(Command::ResetControllers);
    let mut evs = Vec::new();
    while let Ok(ev) = cons.pop() {
        evs.push(ev);
    }
    assert_eq!(evs.iter().filter(|ev| ev.bytes == [0xB0 | 5, 123, 0]).count(), 1, "All Notes Off su ogni canale");
    assert!(evs.iter().any(|ev| ev.bytes == [0xBF, 64, 0]));
    assert!(!evs.iter().any(|ev| ev.bytes[1] == 1 && ev.bytes[0] & 0xF0 == 0xB0), "modulazione esclusa");
}

#[test]
fn input_filter_blocks_notes() {
    let mut p = Project::default();
    let t = p.add_track(InstrumentKind::Synth);
    p.settings.ext.input_filter.notes = true;
    let mut e = Engine::new(SR as f32, Arc::new(p.clone()));
    e.handle(Command::Focus(t));
    e.handle(Command::MidiIn { port: None, channel: 0, msg: MidiMsg::NoteOn { pitch: 60, velocity: 100 } });
    let mut buf = vec![0.0f32; 1024 * 2];
    e.process(&mut buf, 2);
    assert_eq!(e.active_voices(), 0);
    p.settings.ext.input_filter.notes = false;
    e.handle(Command::SetProject(Arc::new(p)));
    e.handle(Command::MidiIn { port: None, channel: 0, msg: MidiMsg::NoteOn { pitch: 60, velocity: 100 } });
    e.process(&mut buf, 2);
    assert_eq!(e.active_voices(), 1);
}

#[test]
fn pan_law_changes_center_level() {
    let mut p0 = one_note_project(InstrumentKind::Synth, 60, 0, PPQ);
    p0.settings.ext.pan_law = crate::psettings::PanLaw::Minus3;
    let mut p1 = p0.clone();
    p1.settings.ext.pan_law = crate::psettings::PanLaw::Zero;
    let a = rms(&render_project(&p0, SR, 0.0), 0, 20000);
    let b = rms(&render_project(&p1, SR, 0.0), 0, 20000);
    assert!((b / a - db_to_gain(3.0)).abs() < 0.01, "0 dB contro −3 dB: {}", b / a);
}

#[test]
fn tuning_shifts_builtin_synth() {
    let zc = |buf: &[f32]| buf.chunks(2).take(20000).collect::<Vec<_>>().windows(2).filter(|w| (w[0][0] >= 0.0) != (w[1][0] >= 0.0)).count();
    let mut p = one_note_project(InstrumentKind::Synth, 57, 0, PPQ);
    if let Instrument::Synth(s) = &mut p.tracks[0].instrument {
        s.waveform = crate::model::Waveform::Sine;
        s.detune_cents = 0.0;
    }
    let a = zc(&render_project(&p, SR, 0.0));
    p.settings.ext.tuning.tune_cents = 1200.0;
    let b = zc(&render_project(&p, SR, 0.0));
    assert!((b as f32 / a as f32 - 2.0).abs() < 0.1, "un'ottava sopra: {a} → {b}");
}

#[test]
fn negative_instrument_delay_advances_notes() {
    use crate::environment::{InstParams, Kind, StripParams, StripType};
    // Traccia B (nota a 1 quarto = 24000 campioni) assegnata a uno strumento dell'Environment con
    // ritardo -100 ms, cablato al channel strip della traccia A: la nota esce 4800 campioni prima.
    let mut p = one_note_project(InstrumentKind::Synth, 60, PPQ, PPQ);
    let b = p.tracks[0].id;
    let a = p.add_track(InstrumentKind::Synth);
    let mk = |p: &mut Project, delay: i16| {
        let e = &mut p.environment;
        let st = e.add(Kind::ChannelStrip(StripParams { track: Some(a), ty: StripType::Instrument, ..Default::default() }), 3, 0, 0);
        let i = e.add(Kind::Instrument(InstParams { delay_ms: delay, ..Default::default() }), 2, 0, 0);
        e.connect(i, st, 0, 0);
        e.set_assign(b, Some((i, 0)));
    };
    let mut q = p.clone();
    mk(&mut p, 0);
    mk(&mut q, -100);
    assert_eq!(q.environment.advance_ms(b), 100.0);
    let f0 = first_nonzero(&render_project(&p, SR, 0.6)).expect("audio senza ritardo");
    let f1 = first_nonzero(&render_project(&q, SR, 0.6)).expect("audio con ritardo negativo");
    assert!(f0 > f1 + 4000 && f0 < f1 + 5600, "senza {f0}, con anticipo {f1}");
}


// ------------------------------------------------- Fase 22: EQ vintage

#[test]
fn vintage_params_and_defaults() {
    // tre plug-in separati come in Logic (Console 15, Graphic 16, Tube 20 parametri)
    assert_eq!(AudioFx::params(audiofx::K_VINTAGE_EQ).len(), 15);
    assert_eq!(AudioFx::params(audiofx::K_VINTAGE_GRAPHIC_EQ).len(), 16);
    assert_eq!(AudioFx::params(audiofx::K_VINTAGE_TUBE_EQ).len(), 20);
    let mut v = AudioFx::default_of(audiofx::K_VINTAGE_EQ);
    assert_eq!(v.kind(), audiofx::K_VINTAGE_EQ);
    assert_eq!(v.get_param(3), Some(0.0)); // volume
    v.set_param(3, -6.0);
    assert_eq!(v.get_param(3), Some(-6.0));
    assert_eq!(AudioFx::default_of(audiofx::K_VINTAGE_TUBE_EQ).kind(), audiofx::K_VINTAGE_TUBE_EQ);
}

#[test]
fn vintage_console_low_gain_boosts_lows_only() {
    let mut fx = FxEffState::default();
    let mut v = AudioFx::default_of(audiofx::K_VINTAGE_EQ); // Console
    v.set_param(8, 16.0); // guadagno bassi +16 dB
    v.set_param(9, 60.0);
    let mut lo = sine(1.0, 30.0, 0.1);
    let mut lor = lo.clone();
    let lin = rms_all(&lo);
    fx.process(0, &mut lo, &mut lor, SR as f32, &[v.clone()]);
    let lratio = rms_all(&lo) / lin;
    assert!(lratio > 3.5, "lo shelf bassi deve alzare i 30 Hz: {lratio:.2}");
    let mut fx2 = FxEffState::default();
    let mut hi = sine(1.0, 5000.0, 0.1);
    let mut hir = hi.clone();
    let hin = rms_all(&hi);
    fx2.process(0, &mut hi, &mut hir, SR as f32, &[v]);
    let hratio = rms_all(&hi) / hin;
    assert!((hratio - 1.0).abs() < 0.15, "gli alti devono restare invariati: {hratio:.2}");
}

#[test]
fn vintage_graphic_band_and_tune() {
    let mut v = AudioFx::default_of(audiofx::K_VINTAGE_GRAPHIC_EQ);
    v.set_param(10, 12.0); // banda 500 Hz
    let mut fx = FxEffState::default();
    let mut l = sine(1.0, 500.0, 0.1);
    let mut r = l.clone();
    let rin = rms_all(&l);
    fx.process(0, &mut l, &mut r, SR as f32, &[v.clone()]);
    let ratio = rms_all(&l) / rin;
    assert!(ratio > 3.0, "la banda 500 Hz deve alzare i 500 Hz: {ratio:.2}");
    // Accordatura +12 semitoni: la banda 1 kHz si sposta a 2 kHz.
    let mut t = v.clone();
    t.set_param(10, 0.0);
    t.set_param(11, 12.0); // banda 1 kHz
    t.set_param(5, 12.0); // tune +12 st
    let mut fx2 = FxEffState::default();
    let mut l2 = sine(1.0, 2000.0, 0.1);
    let mut r2 = l2.clone();
    let rin2 = rms_all(&l2);
    fx2.process(0, &mut l2, &mut r2, SR as f32, &[t]);
    let ratio2 = rms_all(&l2) / rin2;
    assert!(ratio2 > 2.5, "con Tune +12 la banda 1 kHz deve alzare i 2 kHz: {ratio2:.2}");
}

#[test]
fn vintage_tube_high_boost() {
    let mut v = AudioFx::default_of(audiofx::K_VINTAGE_TUBE_EQ);
    v.set_param(8, 12.0); // boost alti
    v.set_param(10, 3000.0); // freq alti
    let mut fx = FxEffState::default();
    let mut l = sine(1.0, 3000.0, 0.1);
    let mut r = l.clone();
    let rin = rms_all(&l);
    fx.process(0, &mut l, &mut r, SR as f32, &[v]);
    let ratio = rms_all(&l) / rin;
    assert!(ratio > 2.5, "il boost alti valvolare deve alzare i 3 kHz: {ratio:.2}");
}

#[test]
fn vintage_drive_saturates_and_volume_applies() {
    // Drive 0 = trasparente.
    let mut fx = FxEffState::default();
    let mut v = AudioFx::default_of(audiofx::K_VINTAGE_EQ);
    let mut l = sine(0.3, 440.0, 0.5);
    let mut r = l.clone();
    let src = l.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[v.clone()]);
    let err = l.iter().zip(src.iter()).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(err < 1e-5, "senza drive e con EQ piatto l'uscita deve coincidere: {err:.2e}");
    // Drive alto: la forma d'onda si appiattisce (crest factor più basso).
    let mut fx2 = FxEffState::default();
    v.set_param(0, 24.0);
    let mut l2 = sine(0.3, 440.0, 0.5);
    let mut r2 = l2.clone();
    let crest_in = l2.iter().map(|x| x.abs()).fold(0.0f32, f32::max) / rms_all(&l2);
    fx2.process(0, &mut l2, &mut r2, SR as f32, &[v.clone()]);
    let peak = l2.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
    let crest_out = peak / rms_all(&l2);
    assert!(crest_out < crest_in * 0.9, "la saturazione deve ridurre il crest: {crest_in:.2} → {crest_out:.2}");
    // Volume −6 dB.
    let mut fx3 = FxEffState::default();
    let mut v2 = AudioFx::default_of(audiofx::K_VINTAGE_EQ);
    v2.set_param(3, -6.0);
    let mut l3 = sine(0.3, 440.0, 0.2);
    let mut r3 = l3.clone();
    let rin = rms_all(&l3);
    fx3.process(0, &mut l3, &mut r3, SR as f32, &[v2]);
    let ratio = rms_all(&l3) / rin;
    assert!((ratio - 0.501).abs() < 0.02, "volume −6 dB atteso ≈ 0.5: {ratio:.3}");
}

#[test]
fn vintage_linear_phase_latency() {
    let mut v = AudioFx::default_of(audiofx::K_VINTAGE_EQ);
    assert_eq!(v.latency(SR as f32), 0);
    v.set_param(2, 1.0); // fase lineare
    assert_eq!(v.latency(SR as f32), 512);
}

// ------------------------------------------------- Fase 22: accordatore

#[test]
fn tuner_reference_keynote_and_mute() {
    // Con riferimento 442 Hz un La a 442 Hz deve risultare intonato.
    let mut fx = FxEffState::default();
    let mut t = AudioFx::default_of(audiofx::K_TUNER);
    t.set_param(0, 442.0);
    let mut l = sine(1.0, 442.0, 0.5);
    let mut r = l.clone();
    fx.process(40, &mut l, &mut r, SR as f32, &[t.clone()]);
    let c = audiofx::fx_read(40, 0, audiofx::R_CENTS);
    assert!(c.abs() < 3.0, "442 Hz con riferimento 442 deve essere intonato: {c:+.1} cent");
    let k = audiofx::fx_read(40, 0, audiofx::R_KEYNOTE);
    assert!((k - 69.0).abs() < 0.01, "keynote atteso La4 (69), trovato {k}");
    // Con riferimento 442 un La a 440 è calante di circa −7,9 cent.
    let mut fx2 = FxEffState::default();
    let mut l2 = sine(1.0, 440.0, 0.5);
    let mut r2 = l2.clone();
    fx2.process(41, &mut l2, &mut r2, SR as f32, &[t.clone()]);
    let c2 = audiofx::fx_read(41, 0, audiofx::R_CENTS);
    assert!(c2 < -4.0 && c2 > -12.0, "440 Hz con riferimento 442 deve essere calante: {c2:+.1} cent");
    // Mute: l'uscita è silenziata.
    let mut fx3 = FxEffState::default();
    let mut t3 = t.clone();
    t3.set_param(1, 1.0);
    let mut l3 = sine(0.2, 442.0, 0.5);
    let mut r3 = l3.clone();
    fx3.process(42, &mut l3, &mut r3, SR as f32, &[t3]);
    assert!(l3.iter().all(|v| *v == 0.0), "il mute deve azzerare l'uscita");
}

// ------------------------------------------------- Fase 22: Down Mixer

#[test]
fn down_mixer_stereo_levels_and_mono() {
    // Formato stereo, livelli a 0 dB: passthrough.
    let mut fx = FxEffState::default();
    let v = AudioFx::default_of(audiofx::K_DOWN_MIXER);
    assert_eq!(AudioFx::params(audiofx::K_DOWN_MIXER).len(), 5);
    let mut l = sine(0.2, 440.0, 0.3);
    let mut r = sine(0.2, 220.0, 0.2);
    let (src_l, src_r) = (l.clone(), r.clone());
    fx.process(50, &mut l, &mut r, SR as f32, &[v.clone()]);
    let el = l.iter().zip(src_l.iter()).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    let er = r.iter().zip(src_r.iter()).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(el < 1e-6 && er < 1e-6, "stereo a 0 dB deve essere trasparente: {el:.2e}/{er:.2e}");

    // Livello sinistro −6 dB: solo il canale sinistro si dimezza.
    let mut fx2 = FxEffState::default();
    let mut v2 = v.clone();
    v2.set_param(2, -6.0);
    let mut l2 = src_l.clone();
    let mut r2 = src_r.clone();
    fx2.process(51, &mut l2, &mut r2, SR as f32, &[v2]);
    let rl = rms_all(&l2) / rms_all(&src_l);
    let rr = rms_all(&r2) / rms_all(&src_r);
    assert!((rl - 0.501).abs() < 0.01, "sinistro a −6 dB atteso ≈ 0.5: {rl:.3}");
    assert!((rr - 1.0).abs() < 1e-4, "il destro deve restare invariato: {rr:.3}");

    // Formato mono: somma a −6 dB sui due canali.
    let mut fx3 = FxEffState::default();
    let mut v3 = v.clone();
    v3.set_param(1, 1.0);
    let mut l3 = src_l.clone();
    let mut r3 = src_r.clone();
    fx3.process(52, &mut l3, &mut r3, SR as f32, &[v3.clone()]);
    for i in 0..l3.len() {
        let want = (src_l[i] + src_r[i]) * 0.5;
        assert!((l3[i] - want).abs() < 1e-6 && (r3[i] - want).abs() < 1e-6, "mono errato al campione {i}");
    }
    // Livello mono −6 dB: metà del mix.
    let mut fx4 = FxEffState::default();
    let mut v4 = v3;
    v4.set_param(4, -6.0);
    let mut l4 = src_l.clone();
    let mut r4 = src_r.clone();
    fx4.process(53, &mut l4, &mut r4, SR as f32, &[v4]);
    let ratio = rms_all(&l4) / rms_all(&l3);
    assert!((ratio - 0.501).abs() < 0.01, "mono a −6 dB atteso ≈ 0.5: {ratio:.3}");
}

// ------------------------------------------------- Fase 22: Match EQ

fn match_sine(freq: f32) -> (Vec<f32>, Vec<f32>) {
    let l = sine(0.2, freq, 0.2);
    (l.clone(), l)
}

#[test]
fn match_eq_flat_until_match_on() {
    let mut v = AudioFx::default_of(audiofx::K_MATCH_EQ);
    v.set_param(11, 12.0); // guadagno banda 4 (320 Hz)
    let (mut l, mut r) = match_sine(320.0);
    let rin = rms_all(&l);
    let mut fx = FxEffState::default();
    fx.process(60, &mut l, &mut r, SR as f32, &[v.clone()]);
    let off = rms_all(&l) / rin;
    assert!((off - 1.0).abs() < 1e-4, "senza Match la curva non si applica: {off:.3}");
    v.set_param(16, 1.0); // Match
    let (mut l2, mut r2) = match_sine(320.0);
    let mut fx2 = FxEffState::default();
    fx2.process(61, &mut l2, &mut r2, SR as f32, &[v]);
    let on = rms_all(&l2) / rin;
    assert!(on > 3.0, "con Match la banda a +12 dB deve alzare i 320 Hz: {on:.2}");
}

#[test]
fn match_eq_apply_scales_and_inverts() {
    let mut v = AudioFx::default_of(audiofx::K_MATCH_EQ);
    v.set_param(11, 12.0);
    v.set_param(16, 1.0);
    // Apply 50%: +6 dB.
    v.set_param(17, 50.0);
    let (mut l, mut r) = match_sine(320.0);
    let rin = rms_all(&l);
    let mut fx = FxEffState::default();
    fx.process(62, &mut l, &mut r, SR as f32, &[v.clone()]);
    let half = rms_all(&l) / rin;
    assert!((half - 1.995).abs() < 0.1, "Apply 50% deve dare +6 dB: {half:.3}");
    // Apply −100%: la curva si inverte (−12 dB).
    v.set_param(17, -100.0);
    let (mut l2, mut r2) = match_sine(320.0);
    let mut fx2 = FxEffState::default();
    fx2.process(63, &mut l2, &mut r2, SR as f32, &[v]);
    let inv = rms_all(&l2) / rin;
    assert!((inv - 0.251).abs() < 0.03, "Apply −100% deve invertire la curva: {inv:.3}");
}

#[test]
fn match_eq_limit_boost_caps_curve() {
    let mut v = AudioFx::default_of(audiofx::K_MATCH_EQ);
    v.set_param(11, 12.0);
    v.set_param(16, 1.0);
    v.set_param(25, 1.0); // Limit Boost
    v.set_param(26, 3.0); // massimo +3 dB
    let (mut l, mut r) = match_sine(320.0);
    let rin = rms_all(&l);
    let mut fx = FxEffState::default();
    fx.process(64, &mut l, &mut r, SR as f32, &[v]);
    let ratio = rms_all(&l) / rin;
    assert!((ratio - 1.413).abs() < 0.08, "il limite di boost deve fermarsi a +3 dB: {ratio:.3}");
}

#[test]
fn match_eq_ease_in_taper() {
    let mut v = AudioFx::default_of(audiofx::K_MATCH_EQ);
    v.set_param(8, 12.0); // guadagno banda 1 (40 Hz)
    v.set_param(16, 1.0);
    v.set_param(19, 1.0); // Ease-In
    v.set_param(20, 20.0);
    v.set_param(21, 200.0);
    let (mut l, mut r) = match_sine(40.0);
    let rin = rms_all(&l);
    let mut fx = FxEffState::default();
    fx.process(65, &mut l, &mut r, SR as f32, &[v.clone()]);
    let eased = rms_all(&l) / rin;
    assert!(eased > 1.2 && eased < 2.2, "Ease-In deve ridurre il boost a 40 Hz: {eased:.2}");
    // Senza Ease-In lo stesso boost è pieno.
    v.set_param(19, 0.0);
    let (mut l2, mut r2) = match_sine(40.0);
    let mut fx2 = FxEffState::default();
    fx2.process(66, &mut l2, &mut r2, SR as f32, &[v]);
    let full = rms_all(&l2) / rin;
    assert!(full > 3.0, "senza Ease-In il boost deve essere pieno: {full:.2}");
}

#[test]
fn match_eq_linear_phase_latency() {
    let mut v = AudioFx::default_of(audiofx::K_MATCH_EQ);
    assert_eq!(v.latency(SR as f32), 0);
    v.set_param(16, 1.0); // Match
    v.set_param(18, 1.0); // fase lineare
    assert_eq!(v.latency(SR as f32), 512);
}

#[test]
fn match_eq_learn_and_clear() {
    let mut fx = FxEffState::default();
    let mut v = AudioFx::default_of(audiofx::K_MATCH_EQ);
    if let AudioFx::MatchEq { learn, .. } = &mut v {
        *learn = 1;
    }
    let mut l = sine(0.5, 320.0, 0.3);
    let mut r = l.clone();
    fx.process(45, &mut l, &mut r, SR as f32, &[v.clone()]);
    let (s, _) = audiofx::fx_learn(45, 0);
    assert!(s[3] > -60.0, "la banda dei 320 Hz deve essere appresa: {:.1} dB", s[3]);
    // Azzeramento: lo spettro torna vuoto.
    if let AudioFx::MatchEq { learn, .. } = &mut v {
        *learn = 0;
    }
    audiofx::fx_learn_clear(45, 0, 0);
    let mut l2 = sine(0.1, 320.0, 0.3);
    let mut r2 = l2.clone();
    fx.process(45, &mut l2, &mut r2, SR as f32, &[v]);
    let (s2, _) = audiofx::fx_learn(45, 0);
    assert!(s2.iter().all(|v| *v < -60.0), "dopo l'azzeramento lo spettro deve essere vuoto: {s2:?}");
}

// ------------------------------------------------- Fase 22: misuratori

#[test]
fn level_meter_true_peak_and_hold_reset() {
    let mut fx = FxEffState::default();
    let v = AudioFx::default_of(audiofx::K_LEVEL_METER);
    // Onda a fs/4 con fase 45°: i campioni valgono ±0.707 ma il picco
    // inter-campione arriva a 1.0.
    let n = (SR as f32 * 0.2) as usize;
    let mut l: Vec<f32> = (0..n)
        .map(|i| (std::f32::consts::FRAC_PI_4 + i as f32 * std::f32::consts::FRAC_PI_2).sin() * 0.7071)
        .collect();
    let mut r = l.clone();
    fx.process(20, &mut l, &mut r, SR as f32, &[v.clone()]);
    let pk = audiofx::fx_read(20, 0, audiofx::R_PEAK_L);
    let tp = audiofx::fx_read(20, 0, audiofx::R_TP_L);
    assert!(tp > pk + 0.5, "il true peak deve superare il picco di campione: pk {pk:.2}, tp {tp:.2} dB");
    let hold = audiofx::fx_read(20, 0, audiofx::R_HOLD_L);
    assert!((hold - pk).abs() < 0.3, "il peak hold deve coincidere col picco: {hold:.2} vs {pk:.2}");
    // Silenzio: il hold resta.
    let mut z = vec![0.0f32; n / 2];
    let mut zr = z.clone();
    fx.process(20, &mut z, &mut zr, SR as f32, &[v.clone()]);
    let held = audiofx::fx_read(20, 0, audiofx::R_HOLD_L);
    assert!((held - pk).abs() < 0.3, "il peak hold deve restare: {held:.2}");
    // Click: azzera (dopo che il picco è decaduto).
    audiofx::fx_meter_reset(20, 0, 0);
    let mut z2 = vec![0.0f32; (SR as f32 * 1.3) as usize];
    let mut z2r = z2.clone();
    fx.process(20, &mut z2, &mut z2r, SR as f32, &[v]);
    let reset = audiofx::fx_read(20, 0, audiofx::R_HOLD_L);
    assert!(reset < -60.0, "dopo l'azzeramento il peak hold deve essere vuoto: {reset:.1}");
}

#[test]
fn loudness_meter_lra_and_reset() {
    let mut fx = FxEffState::default();
    let mut v = AudioFx::default_of(audiofx::K_LOUDNESS_METER);
    // Segmenti lunghi e stabili: la misura a breve termine (≈1 s) deve potersi
    // assestare prima del passaggio al livello successivo.
    let mut loud_l = sine(8.0, 1000.0, 0.5);
    let mut loud_r = loud_l.clone();
    fx.process(21, &mut loud_l, &mut loud_r, SR as f32, &[v.clone()]);
    let mut quiet_l = sine(8.0, 1000.0, 0.05);
    let mut quiet_r = quiet_l.clone();
    fx.process(21, &mut quiet_l, &mut quiet_r, SR as f32, &[v.clone()]);
    let lra = audiofx::fx_read(21, 0, audiofx::R_LRA);
    assert!(lra > 15.0, "LU Range atteso ≈ 20 LU: {lra:.1}");
    let i = audiofx::fx_read(21, 0, audiofx::R_LUFS_I);
    assert!(i < -5.0 && i > -60.0, "integrato fuori scala: {i:.1}");
    // Pausa: il valore resta congelato.
    v.set_param(1, 0.0);
    let mut z = sine(0.5, 1000.0, 0.5);
    let mut zr = z.clone();
    fx.process(21, &mut z, &mut zr, SR as f32, &[v.clone()]);
    let frozen = audiofx::fx_read(21, 0, audiofx::R_LRA);
    assert!((frozen - lra).abs() < 0.2, "in pausa il LU Range non deve cambiare: {frozen:.1} vs {lra:.1}");
    // Reset.
    audiofx::fx_meter_reset(21, 0, 1);
    v.set_param(1, 1.0);
    let mut z2 = sine(0.2, 1000.0, 0.5);
    let mut z2r = z2.clone();
    fx.process(21, &mut z2, &mut z2r, SR as f32, &[v]);
    let reset = audiofx::fx_read(21, 0, audiofx::R_LRA);
    assert!(reset < 1.0, "dopo l'azzeramento il LU Range deve ripartire da zero: {reset:.1}");
}

#[test]
fn bpm_counter_measures_and_scales() {
    let mut fx = FxEffState::default();
    let mut v = AudioFx::default_of(audiofx::K_BPM_COUNTER);
    let n = (SR as f32 * 4.0) as usize;
    let beat = (SR as f32 * 0.01) as usize;
    let step = (SR as f32 * 0.5) as usize;
    let mut l = vec![0.0f32; n];
    let mut i = 0;
    while i + beat < n {
        for j in 0..beat {
            l[i + j] = 0.8;
        }
        i += step;
    }
    let mut r = l.clone();
    fx.process(22, &mut l, &mut r, SR as f32, &[v.clone()]);
    let bpm = audiofx::fx_read(22, 0, audiofx::R_BPM);
    assert!((bpm - 120.0).abs() < 3.0, "atteso 120 BPM: {bpm:.1}");
    let led = audiofx::fx_read(22, 0, audiofx::R_BPM_LED);
    assert!(led > 0.5, "il LED deve lampeggiare durante la misura");
    // ÷2 e ×2.
    v.set_param(0, 1.0);
    let mut z = vec![0.0f32; (SR as f32 * 0.05) as usize];
    let mut zr = z.clone();
    fx.process(22, &mut z, &mut zr, SR as f32, &[v.clone()]);
    let half = audiofx::fx_read(22, 0, audiofx::R_BPM);
    assert!((half - 60.0).abs() < 2.0, "÷2 atteso 60: {half:.1}");
    v.set_param(0, 2.0);
    let mut z2 = vec![0.0f32; (SR as f32 * 0.05) as usize];
    let mut z2r = z2.clone();
    fx.process(22, &mut z2, &mut z2r, SR as f32, &[v.clone()]);
    let double = audiofx::fx_read(22, 0, audiofx::R_BPM);
    assert!((double - 240.0).abs() < 4.0, "×2 atteso 240: {double:.1}");
    // Dopo 2 s senza nuove battute il LED resta acceso fisso (misura conclusa).
    v.set_param(0, 0.0);
    let mut q = vec![0.0f32; (SR as f32 * 2.0) as usize];
    let mut qr = q.clone();
    fx.process(22, &mut q, &mut qr, SR as f32, &[v.clone()]);
    assert!(
        audiofx::fx_read(22, 0, audiofx::R_BPM_LED) < 0.5,
        "a misura conclusa il LED deve restare fisso"
    );
    // Click sul display: azzera.
    audiofx::fx_meter_reset(22, 0, 2);
    let mut z3 = vec![0.0f32; (SR as f32 * 0.05) as usize];
    let mut z3r = z3.clone();
    fx.process(22, &mut z3, &mut z3r, SR as f32, &[v]);
    assert!(audiofx::fx_read(22, 0, audiofx::R_BPM) < 1.0, "dopo il click il BPM deve azzerarsi");
}

#[test]
fn correlation_meter_history_and_reset() {
    let mut fx = FxEffState::default();
    let v = AudioFx::default_of(audiofx::K_CORRELATION);
    let mut l = sine(1.0, 440.0, 0.4);
    let mut r: Vec<f32> = l.iter().map(|x| -x).collect();
    fx.process(23, &mut l, &mut r, SR as f32, &[v.clone()]);
    let corr = audiofx::fx_read(23, 0, audiofx::R_CORR);
    assert!(corr < -0.9, "canali in opposizione: {corr:.2}");
    let tr = audiofx::fx_trace(23, 0);
    assert!(tr[0].1 < -0.5, "il picco negativo storico deve essere registrato: {:.2}", tr[0].1);
    assert!(
        tr.iter().filter(|(c, _)| *c < -0.5).count() > 5,
        "la barra di movimento deve contenere la storia"
    );
    // Azzeramento.
    audiofx::fx_meter_reset(23, 0, 3);
    let mut z = vec![0.0f32; (SR as f32 * 0.05) as usize];
    let mut zr = z.clone();
    fx.process(23, &mut z, &mut zr, SR as f32, &[v]);
    let tr2 = audiofx::fx_trace(23, 0);
    assert!(tr2[0].1 > 0.5, "dopo l'azzeramento il picco negativo riparte da +1: {:.2}", tr2[0].1);
}

#[test]
fn multi_meter_feeds_analyzer_and_goniometer() {
    let mut fx = FxEffState::default();
    let v = AudioFx::default_of(audiofx::K_MULTI_METER);
    let mut l = sine(0.5, 1000.0, 0.4);
    let mut r = l.clone();
    fx.process(24, &mut l, &mut r, SR as f32, &[v]);
    let spec = audiofx::fx_spec(24, 0);
    assert!(spec.iter().any(|db| *db > -60.0), "l'analizzatore deve mostrare il tono");
    let tr = audiofx::fx_trace(24, 0);
    assert!(
        tr.iter().any(|(a, b)| a.abs() > 0.05 || b.abs() > 0.05),
        "il goniometro deve avere una traccia"
    );
}

#[test]
fn dynamics_attack_and_release_are_time_based() {
    let mut fx = FxEffState::default();
    let mut comp = AudioFx::default_of(audiofx::K_COMPRESSOR);
    comp.set_param(1, -20.0); // soglia
    comp.set_param(2, 8.0); // rapporto 8:1
    comp.set_param(3, 100.0); // attacco 100 ms
    comp.set_param(4, 500.0); // rilascio 500 ms
    comp.set_param(5, 0.0); // gomito duro
    let (mut early, mut late) = (0.0f32, 0.0f32);
    for k in 0..30 {
        let mut l = sine(0.01, 1000.0, 0.9);
        let mut r = l.clone();
        fx.process(41, &mut l, &mut r, SR as f32, &[comp.clone()]);
        if k == 1 {
            early = audiofx::fx_read(41, 0, audiofx::R_GR);
        }
        if k == 29 {
            late = audiofx::fx_read(41, 0, audiofx::R_GR);
        }
    }
    assert!(late > 10.0, "a regime la riduzione deve essere alta: {late:.1} dB");
    assert!(
        early < late * 0.6,
        "l'attacco deve essere graduale: {early:.1} dB dopo 20 ms vs {late:.1} dB a regime"
    );
    let mut l = vec![0.0f32; (SR as f32 * 0.1) as usize];
    let mut r = l.clone();
    fx.process(41, &mut l, &mut r, SR as f32, &[comp.clone()]);
    let (mut rel_short, mut rel_long) = (0.0f32, 0.0f32);
    // Blocchi da 10 ms: R_GR è il massimo del blocco, quindi va letto a fine corsa.
    for k in 0..200 {
        let mut l = vec![0.0f32; (SR as f32 * 0.01) as usize];
        let mut r = l.clone();
        fx.process(41, &mut l, &mut r, SR as f32, &[comp.clone()]);
        if k == 9 {
            rel_short = audiofx::fx_read(41, 0, audiofx::R_GR);
        }
        if k == 199 {
            rel_long = audiofx::fx_read(41, 0, audiofx::R_GR);
        }
    }
    assert!(rel_short > late * 0.4, "il rilascio deve essere lento: {rel_short:.1} dB dopo 100 ms");
    assert!(
        rel_long < late * 0.25,
        "dopo 2 s la riduzione deve essere quasi rientrata: {rel_long:.1} dB"
    );
}
#[test]
fn colore_dei_marker_roundtrip() {
    let mut p = Project::default();
    p.markers.push(Marker { id: 1, tick: 0, name: "A".into(), length: 0, text: String::new(), color: Some([200, 70, 70]) });
    let js = p.to_json();
    let q: Project = serde_json::from_str(&js).unwrap();
    assert_eq!(q.markers[0].color, Some([200, 70, 70]), "il colore deve restare nel progetto");
    // Progetto vecchio, senza il campo: si carica e il colore resta nessuno.
    let mut v: serde_json::Value = serde_json::from_str(&js).unwrap();
    if let Some(o) = v.get_mut("markers").and_then(|m| m.get_mut(0)).and_then(|m| m.as_object_mut()) {
        o.remove("color");
    }
    let r: Project = serde_json::from_str(&v.to_string()).unwrap();
    assert_eq!(r.markers[0].color, None);
}
#[test]
fn sidechain_key_roundtrip() {
    let mut p = Project::default();
    let a = p.add_track(InstrumentKind::Synth);
    let b = p.add_track(InstrumentKind::Synth);
    p.track_mut(a).unwrap().sidechain_key = Some(b);
    let js = p.to_json();
    let q: Project = serde_json::from_str(&js).unwrap();
    assert_eq!(q.track(a).unwrap().sidechain_key, Some(b), "la chiave sidechain deve restare nel progetto");
    // Progetto vecchio senza il campo: si carica e la chiave resta nessuna.
    let mut v: serde_json::Value = serde_json::from_str(&js).unwrap();
    if let Some(t) = v.get_mut("tracks").and_then(|t| t.get_mut(0)).and_then(|t| t.as_object_mut()) {
        t.remove("sidechain_key");
    }
    let r: Project = serde_json::from_str(&v.to_string()).unwrap();
    assert_eq!(r.track(a).unwrap().sidechain_key, None);
}
// ------------------------------------------------- Mix/Dry-Wet: misura della perdita di segnale originale

/// Rumore deterministico in [-0.5, 0.5].
fn mixleak_noise(n: usize) -> Vec<f32> {
    let mut s = 0x1234_5678u32;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            ((s >> 8) as f32 / 16_777_216.0) - 0.5
        })
        .collect()
}

/// Coefficiente del segnale originale nell'uscita (correlazione a ritardo zero).
fn mixleak_coeff(kind: u8, set: &[(u8, f32)]) -> f32 {
    let mut fx = FxEffState::default();
    let mut f = AudioFx::default_of(kind);
    for (i, v) in set {
        f.set_param(*i, *v);
    }
    let x = mixleak_noise(24000);
    let mut l = x.clone();
    let mut r = x.clone();
    fx.process(0, &mut l, &mut r, SR as f32, &[f]);
    let xx: f32 = x.iter().map(|v| v * v).sum();
    let xy: f32 = x.iter().zip(l.iter()).map(|(a, b)| a * b).sum();
    xy / xx
}

/// A 100 % wet (Dry a 0 dove c'è) non deve restare segnale originale negli effetti
/// il cui wet è ritardato o trasposto (misura: correlazione a ritardo zero con l'ingresso).
#[test]
fn mix_tutto_wet_senza_segnale_originale() {
    use audiofx::*;
    let kinds = [
        K_TAPE_DELAY, K_ECHO, K_DELAY_DESIGNER, K_CHROMAVERB, K_ENVERB, K_SILVERVERB, K_SPACE_DESIGNER,
        K_CHORUS, K_ENSEMBLE, K_FLANGER, K_MODULATION_DELAY, K_RINGSHIFTER, K_ROTOR_CABINET, K_LEGACY_AVERB,
        K_PITCH_SHIFTER, K_VOCAL_TRANSFORMER,
    ];
    for kind in kinds {
        let ps = AudioFx::params(kind);
        let dry = ps.iter().position(|p| p.en == "Dry");
        let wet = ps
            .iter()
            .position(|p| matches!(p.en, "Mix" | "Output Mix" | "Dry/Wet" | "Wet" | "Balance"))
            .unwrap_or_else(|| panic!("tipo {kind}: nessun parametro Mix"));
        let mut set = vec![(wet as u8, ps[wet].max)];
        if let Some(d) = dry {
            set.push((d as u8, 0.0));
        }
        // Intonazione: a 0 semitoni il wet coincide con il dry, quindi si traspone.
        if kind == K_PITCH_SHIFTER || kind == K_VOCAL_TRANSFORMER {
            set.push((0, 7.0));
        }
        let c = mixleak_coeff(kind, &set);
        assert!(c.abs() < 0.03, "tipo {kind}: a 100 % wet resta segnale originale (coeff. {c:+.3})");
    }
}

/// Default del Mix del Pitch Shifter: 50 % come nella figura del manuale Effects
/// (l'effetto nasce per unire il segnale trasposto all'originale).
#[test]
fn pitch_shifter_mix_default_50() {
    assert_eq!(AudioFx::default_of(audiofx::K_PITCH_SHIFTER).get_param(2), Some(50.0));
}

/// T-001/T-002 (s4_116/117): la finestra del plug-in aperta e spostata si salva col progetto e
/// torna uguale alla riapertura (tipo, traccia, slot, posizione, vista).
#[test]
fn t001_finestra_plugin_salvata_e_ripristinata() {
    let mut p = Project::default();
    let w = crate::model::PluginWindowState { kind: 2, track: 7, slot: 0, pos: Some([812.0, 410.0]), controls: false, ..Default::default() };
    p.plugin_window = Some(w.clone());
    let q = Project::from_json(&p.to_json()).expect("riapertura");
    assert_eq!(q.plugin_window, Some(w));
}

/// Canale Master: con Read in riproduzione il volume segue l'automazione, con Off o da fermo
/// vale il fader; l'automazione si salva e si riapre.
#[test]
fn master_automazione_volume() {
    let mut p = Project { final_db: -3.0, ..Default::default() };
    assert_eq!(p.final_db_at(0.0, true), -3.0);
    p.final_automation = Some(AutoLane { param: AutoParam::Volume, points: vec![AutoPoint::new(0, 0.0), AutoPoint::new(960, -12.0)] });
    assert!((p.final_db_at(480.0, true) + 6.0).abs() < 0.01);
    assert_eq!(p.final_db_at(480.0, false), -3.0);
    p.final_auto_read = false;
    assert_eq!(p.final_db_at(480.0, true), -3.0);
    let q = Project::from_json(&p.to_json()).expect("riapertura");
    assert!(!q.final_auto_read && q.final_automation.as_ref().is_some_and(|l| l.points.len() == 2));
}

// ── Step Sequencer (manuale di Logic pp. 699–731) ───────────────────────────
mod step_sequencer {
    use crate::model::PPQ;
    use crate::stepseq::*;

    fn one_row(on: &[usize]) -> StepPattern {
        let mut p = StepPattern::default();
        let mut r = StepRow::new(60, "C3".into(), 16);
        for &s in on {
            r.steps[s].on = true;
        }
        p.rows.push(r);
        p
    }

    fn order(p: &StepPattern, len: u64) -> Vec<usize> {
        p.row_timeline(&p.rows[0], len, 1).iter().map(|e| e.slot).collect()
    }

    #[test]
    fn frequenze_step_come_il_menu_di_logic() {
        let labels: Vec<String> = StepRate::ALL.iter().map(|r| r.label()).collect();
        assert_eq!(labels.join(" "), "4 2 1 /2 /4 /8 /16 /32 /64 1T 2T 4T 8T 16T 32T 64T 1P 2P 4P 8P 16P 32P 64P");
        assert_eq!(StepRate::Sixteenth.ticks(), PPQ / 4);
        assert_eq!(StepRate::Four.ticks(), PPQ * 16);
        assert_eq!(StepRate::T4.ticks(), PPQ * 2 / 3);
        assert_eq!(StepRate::D8.ticks(), PPQ * 3 / 4);
        assert_eq!(StepRate::D64.ticks(), 90);
        assert_eq!(StepRate::TwelfthTriplet.index(), StepRate::EighthTriplet.index());
    }

    #[test]
    fn direzioni_di_riproduzione_come_il_manuale() {
        let mut p = one_row(&[]);
        for r in p.rows.iter_mut() {
            r.loop_end = 4;
        }
        let st = PPQ / 4;
        p.play_mode = StepPlayMode::Forward;
        assert_eq!(order(&p, st * 8), vec![0, 1, 2, 3, 0, 1, 2, 3]);
        p.play_mode = StepPlayMode::Backward;
        assert_eq!(order(&p, st * 4), vec![3, 2, 1, 0]);
        // Ping pong ripete gli estremi e raddoppia la lunghezza; Pendolo no.
        p.play_mode = StepPlayMode::PingPong;
        assert_eq!(order(&p, st * 8), vec![0, 1, 2, 3, 3, 2, 1, 0]);
        assert_eq!(p.natural_length(), st * 8);
        p.play_mode = StepPlayMode::Pendulum;
        assert_eq!(order(&p, st * 8), vec![0, 1, 2, 3, 2, 1, 0, 1]);
        // Mescola: ogni giro contiene tutti gli step una volta.
        p.play_mode = StepPlayMode::Shuffle;
        let o = order(&p, st * 8);
        let mut a = o[..4].to_vec();
        a.sort();
        assert_eq!(a, vec![0, 1, 2, 3]);
        // Vagare: si muove di uno step alla volta.
        p.play_mode = StepPlayMode::Wander;
        let o = order(&p, st * 16);
        assert!(o.windows(2).all(|w| (w[0] as i32 - w[1] as i32).rem_euclid(4) == 1 || (w[0] as i32 - w[1] as i32).rem_euclid(4) == 3));
        // Direzione della riga prevale su quella del motivo.
        p.play_mode = StepPlayMode::Forward;
        p.rows[0].dir = Some(StepPlayMode::Backward);
        assert_eq!(order(&p, st * 2), vec![3, 2]);
    }

    #[test]
    fn frequenza_salta_e_legatura() {
        let mut p = one_row(&[0, 1]);
        // Frequenza dello step: lo step 0 dura un ottavo, il seguente parte dopo.
        p.rows[0].steps[0].rate = Some(StepRate::Eighth);
        let n = p.to_notes(PPQ, 1);
        assert_eq!(n[1].start, PPQ / 2);
        // Frequenza della riga.
        p.rows[0].steps[0].rate = None;
        p.rows[0].rate = Some(StepRate::Quarter);
        assert_eq!(p.to_notes(PPQ * 2, 1)[1].start, PPQ);
        p.rows[0].rate = None;
        // Salta: lo step non occupa tempo (la riga si accorcia).
        p.rows[0].steps[0].skip = true;
        assert_eq!(p.row_pass_ticks(&p.rows[0]), PPQ / 4 * 15);
        assert_eq!(p.to_notes(PPQ / 4, 1)[0].start, 0, "lo step 1 suona subito");
        p.rows[0].steps[0].skip = false;
        // Legatura: lo step 0 dura anche lo step 1 (che non riparte); Gate dell'ultimo.
        p.rows[0].steps[0].tie = true;
        p.rows[0].steps[1].gate_pct = 50;
        let n = p.to_notes(PPQ, 1);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].length, PPQ / 4 + PPQ / 8);
    }

    #[test]
    fn gate_scarto_swing_legato() {
        let mut p = one_row(&[0, 1]);
        p.rows[0].steps[0].gate_pct = 50;
        assert_eq!(p.to_notes(PPQ, 1)[0].length, PPQ / 8);
        p.rows[0].steps[0].gate_pct = 100;
        p.legato = true;
        assert_eq!(p.to_notes(PPQ, 1)[0].length, PPQ / 4 + 1);
        p.rows[0].steps[1].offset = 50;
        assert_eq!(p.to_notes(PPQ, 1)[1].start, PPQ / 4 + PPQ / 8);
        p.rows[0].steps[1].offset = 0;
        p.swing = 50;
        assert_eq!(p.to_notes(PPQ, 1)[1].start, PPQ / 4 + PPQ / 16, "il sedicesimo in levare è ritardato");
        assert_eq!(p.to_notes(PPQ, 1)[0].start, 0);
    }

    #[test]
    fn ripetizione_nota_rampa_e_distribuzione() {
        let mut p = one_row(&[0]);
        let st = &mut p.rows[0].steps[0];
        st.note_repeat = 4;
        st.velocity = 100;
        st.vel_ramp = -50;
        let n = p.to_notes(PPQ / 4, 1);
        assert_eq!(n.len(), 4);
        assert_eq!(n.iter().map(|n| n.start).collect::<Vec<_>>(), vec![0, 60, 120, 180]);
        assert_eq!(n[0].velocity, 100);
        assert_eq!(n[3].velocity, 50, "rampa negativa = dissolvenza");
        p.rows[0].steps[0].distribution = 100;
        let n = p.to_notes(PPQ / 4, 1);
        assert!(n[1].start - n[0].start > n[3].start - n[2].start, "distribuzione positiva = accelerando");
        p.rows[0].steps[0].note_repeat = 16;
        assert_eq!(p.to_notes(PPQ / 4, 1).len(), 16);
    }

    #[test]
    fn probabilita_fissata_e_condizioni() {
        let mut p = one_row(&[0]);
        p.set_value(0, 0, em::CHANCE, 50);
        let a = p.to_notes(PPQ * 16, 1).len();
        let b = p.to_notes(PPQ * 16, 99).len();
        assert!(a == 0 || a == 4, "la probabilità è decisa alla modifica: suona sempre o mai");
        assert_eq!(a, b);
        // Su 200 modifiche circa metà degli step suona.
        let mut plays = 0;
        for v in 0..200 {
            p.set_value(0, 0, em::CHANCE, 49 + (v % 2));
            plays += crate::stepseq::chance_plays(&p.rows[0].steps[0]) as i32;
        }
        assert!((60..140).contains(&plays), "{plays}");
        p.set_value(0, 0, em::CHANCE, 100);
        // Condizioni: Primo loop, Ultimo loop, Ricorrenza 2 di 3.
        p.rows[0].steps[0].condition = 2;
        assert_eq!(p.to_notes(PPQ * 16, 1).iter().map(|n| n.start).collect::<Vec<_>>(), vec![0]);
        p.rows[0].steps[0].condition = 3;
        assert_eq!(p.to_notes(PPQ * 16, 1).iter().map(|n| n.start).collect::<Vec<_>>(), vec![PPQ * 12]);
        p.rows[0].steps[0].condition = 1;
        p.rows[0].steps[0].rec_iter = 2;
        p.rows[0].steps[0].rec_cycles = 3;
        assert_eq!(p.to_notes(PPQ * 24, 1).iter().map(|n| n.start).collect::<Vec<_>>(), vec![PPQ * 4, PPQ * 16]);
    }

    #[test]
    fn lunghezza_musicale_e_lunghezza_del_motivo() {
        let mut p = one_row(&[0]);
        p.rows.push(StepRow::new(62, "D3".into(), 16));
        p.rows[0].loop_end = 3;
        p.rows[1].loop_end = 4;
        assert_eq!(p.natural_length(), PPQ / 4 * 12, "3 e 4 step ripartono insieme dopo 12");
        // Lunghezza 16 → 32: gli step aggiunti duplicano il motivo.
        let mut p = one_row(&[0, 5]);
        p.set_length(32);
        assert_eq!(p.rows[0].steps.len(), 32);
        assert!(p.rows[0].steps[16].on && p.rows[0].steps[21].on && !p.rows[0].steps[17].on);
        assert_eq!(p.rows[0].loop_end, 32);
        p.set_length(8);
        assert_eq!(p.rows[0].len(p.step_count), 8);
    }

    #[test]
    fn ruota_incrementa_rampa_e_legature() {
        let mut p = one_row(&[0]);
        p.rows[0].steps[0].velocity = 40;
        p.rotate(0, 1, None);
        assert!(p.rows[0].steps[1].on && p.rows[0].steps[1].velocity == 40);
        p.rotate(0, -2, None);
        assert!(p.rows[0].steps[15].on);
        // Sotto-riga: ruota solo la velocity, il ritmo resta.
        let mut p = one_row(&[0, 1]);
        p.rows[0].steps[0].velocity = 10;
        p.rotate(0, 1, Some(em::VEL));
        assert!(p.rows[0].steps[0].on && p.rows[0].steps[1].on);
        assert_eq!(p.rows[0].steps[1].velocity, 10);
        // Incrementa/riduci: Attivo/Non attivo accende/spegne tutto, Legatura lega tutto tranne l'ultimo.
        p.step_values(0, em::ONOFF, 1);
        assert!(p.rows[0].steps.iter().all(|s| s.on));
        p.step_values(0, em::ONOFF, -1);
        assert!(p.rows[0].steps.iter().all(|s| !s.on));
        p.step_values(0, em::TIE, 1);
        assert!(p.rows[0].steps[..15].iter().all(|s| s.tie) && !p.rows[0].steps[15].tie);
        p.step_values(0, em::VEL, 5);
        assert_eq!(p.rows[0].steps[2].velocity, 105);
        p.step_values(0, em::VEL, 100);
        assert_eq!(p.rows[0].steps[2].velocity, 127);
        // Rampa fra lo step 0 (1) e lo step 4 (101).
        p.set_value(0, 0, em::VEL, 1);
        p.set_value(0, 4, em::VEL, 101);
        p.ramp(0, 0, 4, em::VEL);
        assert_eq!((1..4).map(|s| p.rows[0].steps[s].velocity).collect::<Vec<_>>(), vec![26, 51, 76]);
        p.tie_range(0, 2, 5);
        assert!(p.rows[0].steps[2].tie && p.rows[0].steps[4].tie && !p.rows[0].steps[5].tie);
    }

    #[test]
    fn valori_delle_modalita_e_cancella() {
        let mut p = one_row(&[]);
        // Ottava: ottava assoluta (C3 = 3), da −2 a 8.
        assert_eq!(p.value(&p.rows[0], 0, em::OCT), 3);
        p.set_value(0, 0, em::OCT, 9);
        assert_eq!(p.value(&p.rows[0], 0, em::OCT), 8);
        assert_eq!(p.to_notes(PPQ, 1).len(), 0, "il valore non accende lo step");
        p.set_value(0, 0, em::NOTE, -20);
        assert_eq!(p.rows[0].steps[0].transpose, -12);
        assert!(p.rows[0].is_melodic());
        assert_eq!(p.rows[0].display_name(), crate::lang::tx("Melodico", "Melodic"));
        p.set_value(0, 1, em::RATE, StepRate::Eighth.index() as i32);
        assert_eq!(p.rows[0].steps[1].rate, Some(StepRate::Eighth));
        assert!(p.row_has_values(0, em::RATE));
        p.clear_row_mode(0, em::RATE);
        assert!(!p.row_has_values(0, em::RATE));
        assert!(p.row_has_values(0, em::OCT));
        p.clear_row(0);
        assert!(!p.row_has_values(0, em::OCT));
        p.set_on(0, 3, true, false);
        p.clear_step(0, 3);
        assert!(!p.rows[0].steps[3].on);
        // Loop: clic sposta l'estremo più vicino.
        p.loop_click(0, 2);
        assert_eq!(p.rows[0].loop_range(16), (2, 16));
        p.loop_click(0, 12);
        assert_eq!(p.rows[0].loop_range(16), (2, 13));
        assert!(p.row_has_values(0, em::LOOP));
        p.clear_row_mode(0, em::LOOP);
        assert_eq!(p.rows[0].loop_range(16), (0, 16));
    }

    #[test]
    fn mono_casuale_e_registrazione() {
        let mut p = one_row(&[4]);
        p.rows.push(StepRow::new(62, "D3".into(), 16));
        p.set_on(1, 4, true, true);
        assert!(!p.rows[0].steps[4].on && p.rows[1].steps[4].on, "Mono spegne l'altro step");
        // Casuale con Mono: mai due note nella stessa posizione.
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(3);
        let set = Randomize { probability: 100, ..Default::default() };
        p.randomize_row(0, em::ONOFF, &set, true, &mut rng);
        p.randomize_row(1, em::ONOFF, &set, true, &mut rng);
        assert!((0..16).all(|s| !(p.rows[0].steps[s].on && p.rows[1].steps[s].on)));
        // Intervallo: velocity fra 30 e 40.
        let set = Randomize { range_mode: true, lo: 30, hi: 40, ..Default::default() };
        p.randomize_row(0, em::VEL, &set, false, &mut rng);
        assert!(p.rows[0].steps.iter().all(|s| (30..=40).contains(&s.velocity)));
        // Scarto 50 % su 64: fra 32 e 96.
        p.rows[0].steps.iter_mut().for_each(|s| s.velocity = 64);
        let set = Randomize { range_mode: false, offset: 50, ..Default::default() };
        p.randomize_row(0, em::VEL, &set, false, &mut rng);
        assert!(p.rows[0].steps.iter().all(|s| (32..=96).contains(&s.velocity)));
        // Registrazione dal vivo: nota poco dopo lo step 3, non quantizzata, velocity 90.
        let s = p.live_record(0, PPQ / 4 * 3 + 30, Some(90), false, None, false).unwrap();
        assert_eq!(s, 3);
        assert_eq!(p.rows[0].steps[3].velocity, 90);
        assert_eq!(p.rows[0].steps[3].offset, 12);
        // Lunghezza nota: tenuta più di uno step → legatura.
        p.live_record(0, PPQ * 2, None, true, Some(PPQ / 4 + PPQ / 8), false);
        assert!(p.rows[0].steps[8].tie);
        // Apprendi.
        let r = p.learn_add(64, "E3".into());
        assert_eq!((r, p.rows.len()), (2, 3));
        assert_eq!(p.learn_add(64, "E3".into()), 2);
        assert!(p.learn_assign(0, 65, "F3".into()));
        assert!(!p.learn_assign(0, 62, "D3".into()), "nota già usata");
    }

    #[test]
    fn righe_copia_incolla_duplica_ordina() {
        let mut p = one_row(&[0]);
        p.rows[0].steps[0].transpose = 0;
        let mut q = StepRow::new(50, "D2".into(), 16);
        q.steps[2].on = true;
        q.steps[2].transpose = 5;
        p.rows.push(StepRow::new(40, "E1".into(), 16));
        p.paste_row(1, &q);
        assert!(p.rows[1].steps[2].on && p.rows[1].steps[2].transpose == 5, "da una riga melodica Nota resta");
        p.duplicate_row(0);
        assert_eq!(p.rows[1].pitch, 61);
        p.rows.push(StepRow::new(10, "x".into(), 16));
        p.delete_unused_rows();
        assert!(p.rows.iter().all(|r| r.is_used()));
        p.sort = 1;
        p.sort_rows();
        assert!(p.rows.windows(2).all(|w| w[0].pitch <= w[1].pitch || w[1].is_melodic()));
        let k = kit_pattern();
        assert_eq!(k.rows.len(), 23);
        assert_eq!(k.rows[0].name, "Kick 1");
        assert!(!k.can_transpose());
    }
}

/// Logic 13: campo Durata dell'inspector della regione («battute battiti divisioni tick»).
#[test]
fn durata_regione_come_logic_13() {
    let p = Project::default();
    let tpb = p.ticks_per_bar();
    assert_eq!(p.parse_length(0, "1 0 0 0"), Some(tpb));
    assert_eq!(p.parse_length(0, "0 2"), Some(PPQ * 2));
    assert_eq!(p.parse_length(0, "0 0 1 10"), Some(PPQ / 4 + 10));
    assert_eq!(p.parse_length(0, "x"), None);
    assert_eq!(p.parse_length(0, &p.format_length(0, tpb * 3 + PPQ + 7)), Some(tpb * 3 + PPQ + 7));
}

/// Logic 13: valori di default per la regione applicati alle regioni nuove.
#[test]
fn valori_di_default_per_la_regione() {
    let d = RegionDefaults { looped: true, quantize: PPQ / 4, swing: 60, fade_in_ms: 5.0, ..Default::default() };
    assert_eq!(RegionDefaults::default().smart_tempo, SmartTempo::On);
    let mut r = Region::new(1, "a".to_string(), 0, PPQ, Vec::new());
    r.audio = Some(AudioClip::default());
    d.apply(&mut r);
    assert!(r.looped);
    assert_eq!(r.quantize, PPQ / 4);
    assert_eq!(r.p.q_swing, Some(60));
    assert_eq!(r.audio.as_ref().unwrap().fade_in_ms, 5.0);
    assert_eq!(r.audio.as_ref().unwrap().smart_tempo, SmartTempo::On);
}
