//! Verifica della Fase 25: i dieci plug-in MIDI.
//!
//! Ogni test misura l'effetto reale sugli eventi MIDI prodotti (non l'apertura
//! di una finestra), passando dai tipi pubblici del motore.

use ::engine::midifx::{take_learnt_chords, FxClock, MidiFxState};
use ::engine::*;

const N: usize = 128;

fn clock<'a>(segs: &'a [(usize, usize, f64)]) -> FxClock<'a> {
    FxClock { n: N, segments: segs, tps: 0.5, sr: 48000.0 }
}

fn played() -> [(usize, usize, f64); 1] {
    [(0, N, 0.0)]
}

/// Elabora `blocks` blocchi consecutivi (l'ingresso solo nel primo) e raccoglie
/// le note premute, in ordine.
fn run_note_ons(fx: MidiFx, input: &[(usize, MidiMsg)], blocks: usize) -> Vec<u8> {
    let mut st = MidiFxState::default();
    let segs = played();
    let mut out = Vec::new();
    for b in 0..blocks {
        let mut ev = if b == 0 { input.to_vec() } else { Vec::new() };
        st.process(std::slice::from_ref(&fx), &mut ev, &clock(&segs));
        out.extend(ev.iter().filter_map(|(_, m)| match m {
            MidiMsg::NoteOn { pitch, .. } => Some(*pitch),
            _ => None,
        }));
    }
    out
}

fn run_once(fx: MidiFx, input: &[(usize, MidiMsg)]) -> Vec<(usize, MidiMsg)> {
    let mut st = MidiFxState::default();
    let segs = played();
    let mut ev = input.to_vec();
    st.process(std::slice::from_ref(&fx), &mut ev, &clock(&segs));
    ev
}

/// Elabora `blocks` blocchi con il tick iniziale `t0` e restituisce tutti gli
/// eventi con il campione assoluto dall'inizio della prima elaborazione.
fn run_all_seg(fx: MidiFx, input: &[(usize, MidiMsg)], blocks: usize, t0: f64) -> Vec<(usize, MidiMsg)> {
    let mut st = MidiFxState::default();
    let segs = [(0usize, N, t0)];
    let mut out = Vec::new();
    for b in 0..blocks {
        let mut ev = if b == 0 { input.to_vec() } else { Vec::new() };
        st.process(std::slice::from_ref(&fx), &mut ev, &clock(&segs));
        out.extend(ev.into_iter().map(|(f, m)| (b * N + f, m)));
    }
    out
}

fn run_all(fx: MidiFx, input: &[(usize, MidiMsg)], blocks: usize) -> Vec<(usize, MidiMsg)> {
    run_all_seg(fx, input, blocks, 0.0)
}

fn vel_of(ev: &[(usize, MidiMsg)]) -> Option<u8> {
    ev.iter().find_map(|(_, m)| match m {
        MidiMsg::NoteOn { velocity, .. } => Some(*velocity),
        _ => None,
    })
}

// ───────────────────────────── Arpeggiator ─────────────────────────────

#[test]
fn f25_arpeggiator_ordina_le_note() {
    let p = ArpeggiatorParams { rate: ArpRate::Q32, octaves: 1, ..Default::default() };
    let notes = run_note_ons(
        MidiFx::Arpeggiator(p),
        &[(0, MidiMsg::NoteOn { pitch: 64, velocity: 90 }), (0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })],
        3,
    );
    assert_eq!(&notes[..2], &[60, 64]);
}

#[test]
fn f25_arpeggiator_latch_continua_dopo_il_rilascio() {
    let p = ArpeggiatorParams { rate: ArpRate::Q32, latch: true, ..Default::default() };
    let mut st = MidiFxState::default();
    let segs = played();
    let mut after_release = 0;
    for b in 0..8 {
        let mut ev = if b == 0 {
            vec![(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })]
        } else if b == 1 {
            vec![(0, MidiMsg::NoteOff { pitch: 60, velocity: RELEASE_VELOCITY })]
        } else {
            Vec::new()
        };
        st.process(&[MidiFx::Arpeggiator(p.clone())], &mut ev, &clock(&segs));
        if b >= 2 {
            after_release += ev.iter().filter(|(_, m)| matches!(m, MidiMsg::NoteOn { .. })).count();
        }
    }
    assert!(after_release >= 2, "l'arpeggio deve continuare dopo il rilascio: {after_release}");
}

#[test]
fn f25_arpeggiator_ottave() {
    let p = ArpeggiatorParams { rate: ArpRate::Q32, octaves: 3, ..Default::default() };
    let notes = run_note_ons(MidiFx::Arpeggiator(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })], 5);
    assert_eq!(&notes[..3], &[60, 72, 84]);
}

#[test]
fn f25_arpeggiator_spento_passa_gli_eventi() {
    let p = ArpeggiatorParams { play: false, ..Default::default() };
    let ev = run_once(MidiFx::Arpeggiator(p), &[(10, MidiMsg::NoteOn { pitch: 60, velocity: 90 })]);
    assert_eq!(ev, vec![(10, MidiMsg::NoteOn { pitch: 60, velocity: 90 })]);
}

// ───────────────────────────── Chord Trigger ─────────────────────────────

#[test]
fn f25_chord_trigger_singolo() {
    let p = ChordTriggerParams { mode: CtMode::Single, single: vec![0, 4, 7], ..Default::default() };
    let ev = run_once(MidiFx::ChordTrigger(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })]);
    let pitches: Vec<u8> = ev.iter().filter_map(|(_, m)| match m {
        MidiMsg::NoteOn { pitch, .. } => Some(*pitch),
        _ => None,
    }).collect();
    assert_eq!(pitches, vec![60, 64, 67]);
}

#[test]
fn f25_chord_trigger_multiplo_per_tasto() {
    let p = ChordTriggerParams { mode: CtMode::Multi, chords: vec![(60, vec![0, 4, 7]), (62, vec![0, 3, 7])], ..Default::default() };
    let ev = run_once(MidiFx::ChordTrigger(p), &[(0, MidiMsg::NoteOn { pitch: 62, velocity: 90 })]);
    let pitches: Vec<u8> = ev.iter().filter_map(|(_, m)| match m {
        MidiMsg::NoteOn { pitch, .. } => Some(*pitch),
        _ => None,
    }).collect();
    assert_eq!(pitches, vec![62, 65, 69]);
}

#[test]
fn f25_chord_trigger_apprende() {
    let _ = take_learnt_chords();
    let p = ChordTriggerParams { mode: CtMode::Single, learn: true, ..Default::default() };
    let mut st = MidiFxState::default();
    let segs = played();
    let mut ev = vec![
        (0, MidiMsg::NoteOn { pitch: 60, velocity: 90 }),
        (1, MidiMsg::NoteOn { pitch: 64, velocity: 90 }),
        (2, MidiMsg::NoteOn { pitch: 67, velocity: 90 }),
    ];
    st.process(&[MidiFx::ChordTrigger(p)], &mut ev, &clock(&segs));
    let mut ev2 = vec![
        (0, MidiMsg::NoteOff { pitch: 60, velocity: RELEASE_VELOCITY }),
        (1, MidiMsg::NoteOff { pitch: 64, velocity: RELEASE_VELOCITY }),
        (2, MidiMsg::NoteOff { pitch: 67, velocity: RELEASE_VELOCITY }),
    ];
    st.process(&[MidiFx::ChordTrigger(ChordTriggerParams { mode: CtMode::Single, learn: true, ..Default::default() })], &mut ev2, &clock(&segs));
    let learnt = take_learnt_chords();
    assert_eq!(learnt.len(), 1);
    assert_eq!(learnt[0].key, 60);
    assert_eq!(learnt[0].intervals, vec![0, 4, 7]);
}

// ───────────────────────────── Modifier ─────────────────────────────

#[test]
fn f25_modifier_riassegna_il_controllore() {
    let p = ModifierParams { input_thru: false, input: ModEvent::Cc, input_num: 1, output: ModEvent::Cc, output_num: 74, scale: 50.0, add: 0 };
    let ev = run_once(MidiFx::Modifier(p), &[(0, MidiMsg::Cc { cc: 1, value: 100 })]);
    assert_eq!(ev, vec![(0, MidiMsg::Cc { cc: 74, value: 50 })]);
}

#[test]
fn f25_modifier_filtra_con_spento() {
    let p = ModifierParams { input: ModEvent::Cc, input_num: 1, output: ModEvent::Off, ..Default::default() };
    let ev = run_once(MidiFx::Modifier(p), &[(0, MidiMsg::Cc { cc: 1, value: 100 })]);
    assert!(ev.is_empty(), "l'evento doveva essere filtrato: {ev:?}");
}

#[test]
fn f25_modifier_ingresso_passa() {
    let p = ModifierParams { input_thru: true, input: ModEvent::Cc, input_num: 1, output: ModEvent::Cc, output_num: 74, scale: 100.0, add: 0 };
    let ev = run_once(MidiFx::Modifier(p), &[(0, MidiMsg::Cc { cc: 1, value: 100 })]);
    assert_eq!(ev.len(), 2);
    assert_eq!(ev[0], (0, MidiMsg::Cc { cc: 1, value: 100 }));
    assert_eq!(ev[1], (0, MidiMsg::Cc { cc: 74, value: 100 }));
}

// ───────────────────────────── Modulator ─────────────────────────────

#[test]
fn f25_modulator_lfo_scrive_il_controllore() {
    let mut p = ModulatorParams::default();
    p.lfo.sync = false;
    p.lfo.hz = 1.0;
    p.lfo.level = 100.0;
    p.lfo.target = ModOut::Cc;
    p.lfo.cc = 1;
    let ev = run_once(MidiFx::Modulator(p), &[]);
    let cc: Vec<u8> = ev.iter().filter_map(|(_, m)| match m {
        MidiMsg::Cc { cc: 1, value } => Some(*value),
        _ => None,
    }).collect();
    assert!(!cc.is_empty(), "nessun controllore generato");
}

#[test]
fn f25_modulator_inviluppo_attacca_dopo_note_on() {
    let mut p = ModulatorParams::default();
    p.lfo.on = false;
    p.env.on = true;
    p.env.trigger = EnvTrigger::Single;
    p.env.attack = 0.0;
    p.env.hold = 5.0;
    p.env.target = ModOut::Aftertouch;
    let ev = run_once(MidiFx::Modulator(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })]);
    assert!(ev.iter().any(|(_, m)| matches!(m, MidiMsg::Aftertouch(_))), "nessun aftertouch dall'inviluppo");
}

// ───────────────────────────── Note Repeater ─────────────────────────────

#[test]
fn f25_note_repeater_ripete() {
    let p = NoteRepeaterParams { sync: true, div: ArpRate::Q32, repeats: 4, ..Default::default() };
    let notes = run_note_ons(MidiFx::NoteRepeater(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })], 6);
    assert!(notes.len() >= 4, "ripetizioni: {}", notes.len());
}

#[test]
fn f25_note_repeater_trasposizione_per_copia() {
    let p = NoteRepeaterParams { sync: true, div: ArpRate::Q32, repeats: 3, transpose: 2, ..Default::default() };
    let notes = run_note_ons(MidiFx::NoteRepeater(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })], 6);
    // nota originale (Input Thru) e tre ripetizioni, ognuna due semitoni sopra la precedente
    assert_eq!(&notes[..4], &[60, 62, 64, 66]);
}

// ───────────────────────────── Randomizer ─────────────────────────────

#[test]
fn f25_randomizer_ampiezza_zero_non_cambia() {
    let p = RandomizerParams { event: RandEvent::NoteVelocity, amount: 0.0, offset: 0, ..Default::default() };
    let ev = run_once(MidiFx::Randomizer(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 100 })]);
    assert_eq!(vel_of(&ev), Some(100));
}

#[test]
fn f25_randomizer_fuori_intervallo_non_cambia() {
    let p = RandomizerParams { event: RandEvent::NoteVelocity, in_lo: 0, in_hi: 10, amount: 60.0, ..Default::default() };
    let ev = run_once(MidiFx::Randomizer(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 100 })]);
    assert_eq!(vel_of(&ev), Some(100));
}

#[test]
fn f25_randomizer_dentro_intervallo_varia() {
    let p = RandomizerParams { event: RandEvent::NoteVelocity, in_lo: 0, in_hi: 127, amount: 60.0, seed: 7, ..Default::default() };
    let ev = run_once(MidiFx::Randomizer(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 100 })]);
    let v = vel_of(&ev).unwrap();
    assert_ne!(v, 100, "la casualizzazione non ha avuto effetto");
}

// ───────────────────────────── Transposer ─────────────────────────────

#[test]
fn f25_transposer_trasporta() {
    let p = TransposerParams { semitones: 7, ..Default::default() };
    let ev = run_once(MidiFx::Transposer(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })]);
    let notes: Vec<u8> = ev.iter().filter_map(|(_, m)| match m {
        MidiMsg::NoteOn { pitch, .. } => Some(*pitch),
        _ => None,
    }).collect();
    assert_eq!(notes, vec![67]);
}

#[test]
fn f25_transposer_conserva_la_release_velocity() {
    let p = TransposerParams { semitones: 5, ..Default::default() };
    let ev = run_once(MidiFx::Transposer(p), &[(0, MidiMsg::NoteOff { pitch: 60, velocity: 77 })]);
    assert_eq!(ev[0].1, MidiMsg::NoteOff { pitch: 65, velocity: 77 });
}

#[test]
fn f25_transposer_corregge_alla_scala() {
    // Scala maggiore di Do: il Do# viene corretto al Re.
    let p = TransposerParams { semitones: 1, root: 0, scale: 1, custom: [true; 12] };
    let ev = run_once(MidiFx::Transposer(p), &[(0, MidiMsg::NoteOn { pitch: 61, velocity: 90 })]);
    let notes: Vec<u8> = ev.iter().filter_map(|(_, m)| match m {
        MidiMsg::NoteOn { pitch, .. } => Some(*pitch),
        _ => None,
    }).collect();
    assert_eq!(notes, vec![62]);
}

// ───────────────────────────── Velocity Processor ─────────────────────────────

#[test]
fn f25_velocity_aggiungi_scala() {
    let p = VelocityProcessorParams { mode: VpMode::AddScale, scale: 50.0, add: 10, ..Default::default() };
    let ev = run_once(MidiFx::VelocityProcessor(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 100 })]);
    assert_eq!(vel_of(&ev), Some(60));
}

#[test]
fn f25_velocity_intervallo() {
    let p = VelocityProcessorParams { mode: VpMode::ValueRange, value: 40, range_lo: 0, range_hi: 127, ..Default::default() };
    let ev = run_once(MidiFx::VelocityProcessor(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 100 })]);
    assert_eq!(vel_of(&ev), Some(40));
}

#[test]
fn f25_velocity_compressore_riduce_i_picchi() {
    let p = VelocityProcessorParams { mode: VpMode::CompressExpand, threshold: 64, ratio: 4.0, makeup: 0, auto: false, ..Default::default() };
    let ev = run_once(MidiFx::VelocityProcessor(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 120 })]);
    let v = vel_of(&ev).unwrap();
    assert!(v < 120 && v > 64, "compressione attesa, ottenuto {v}");
}

#[test]
fn f25_velocity_intervallo_di_note_esclude() {
    let p = VelocityProcessorParams { mode: VpMode::ValueRange, value: 40, note_lo: 61, note_hi: 127, ..Default::default() };
    let ev = run_once(MidiFx::VelocityProcessor(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 100 })]);
    assert_eq!(vel_of(&ev), Some(100), "nota fuori intervallo non deve essere elaborata");
}

#[test]
fn f25_velocity_elabora_la_release_velocity() {
    // Solo le note-off: la release velocity 100 diventa 40, la nota-on resta intatta.
    let p = VelocityProcessorParams {
        mode: VpMode::ValueRange,
        value: 40,
        on_note_on: false,
        on_note_off: true,
        note_lo: 0,
        ..Default::default()
    };
    let ev = run_once(
        MidiFx::VelocityProcessor(p.clone()),
        &[
            (0, MidiMsg::NoteOn { pitch: 60, velocity: 100 }),
            (10, MidiMsg::NoteOff { pitch: 60, velocity: 100 }),
        ],
    );
    assert_eq!(ev[0].1, MidiMsg::NoteOn { pitch: 60, velocity: 100 });
    assert_eq!(ev[1].1, MidiMsg::NoteOff { pitch: 60, velocity: 40 });
    // Con il processamento delle note-off disattivato la release velocity non cambia.
    let p2 = VelocityProcessorParams { on_note_off: false, ..p };
    let ev = run_once(MidiFx::VelocityProcessor(p2), &[(0, MidiMsg::NoteOff { pitch: 60, velocity: 100 })]);
    assert_eq!(ev[0].1, MidiMsg::NoteOff { pitch: 60, velocity: 100 });
}

#[test]
fn f25_velocity_conserva_la_release_velocity_se_non_elaborata() {
    // Solo note-on attive: la release velocity in ingresso deve passare invariata.
    let p = VelocityProcessorParams { mode: VpMode::AddScale, scale: 50.0, add: 0, on_note_off: false, ..Default::default() };
    let ev = run_once(MidiFx::VelocityProcessor(p), &[(0, MidiMsg::NoteOff { pitch: 60, velocity: 90 })]);
    assert_eq!(ev[0].1, MidiMsg::NoteOff { pitch: 60, velocity: 90 });
}

// ───────────────────────────── Scripter ─────────────────────────────

#[test]
fn f25_scripter_script_predefinito_trasporta_di_una_ottava() {
    let p = ScripterParams::default();
    let ev = run_once(MidiFx::Scripter(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })]);
    let notes: Vec<u8> = ev.iter().filter_map(|(_, m)| match m {
        MidiMsg::NoteOn { pitch, .. } => Some(*pitch),
        _ => None,
    }).collect();
    assert_eq!(notes, vec![72]);
}

#[test]
fn f25_scripter_script_personalizzato_e_parametri() {
    let script = r#"
var PluginParameters = [{name: "Trasporto", type: "linear", minValue: -24, maxValue: 24, numberOfSteps: 48, defaultValue: 12}];
function HandleMIDI(event) {
    if (event instanceof NoteOn) { event.pitch += GetParameter("Trasporto"); }
    event.send();
}
"#;
    let p = ScripterParams { script: script.to_string(), values: vec![5.0] };
    let ev = run_once(MidiFx::Scripter(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })]);
    let notes: Vec<u8> = ev.iter().filter_map(|(_, m)| match m {
        MidiMsg::NoteOn { pitch, .. } => Some(*pitch),
        _ => None,
    }).collect();
    assert_eq!(notes, vec![65]);
}

#[test]
fn f25_scripter_evento_non_inviato_viene_scartato() {
    let script = r#"
function HandleMIDI(event) {
    // Nessun event.send(): l'evento deve sparire.
}
"#;
    let p = ScripterParams { script: script.to_string(), values: Vec::new() };
    let ev = run_once(MidiFx::Scripter(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })]);
    assert!(ev.is_empty(), "l'evento doveva essere scartato: {ev:?}");
}

#[test]
fn f25_scripter_errore_di_compilazione_non_blocca() {
    let p = ScripterParams { script: "function ( {".to_string(), values: Vec::new() };
    let ev = run_once(MidiFx::Scripter(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })]);
    // Nessun HandleMIDI valido: l'evento passa invariato.
    assert_eq!(ev, vec![(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })]);
}

// ───────────────────────────── Record MIDI ─────────────────────────────

#[test]
fn f25_record_midi_passa_invariato() {
    let input = vec![
        (0, MidiMsg::NoteOn { pitch: 60, velocity: 90 }),
        (64, MidiMsg::Cc { cc: 1, value: 20 }),
    ];
    let ev = run_once(MidiFx::RecordMidi, &input);
    assert_eq!(ev, input);
}

// ───────────────────────────── Catena ─────────────────────────────

#[test]
fn f25_catena_arpeggiatore_piu_traspositore() {
    // Arpeggiatore (una nota) seguito da Transposer +12: le note escono trasposte.
    let arp = MidiFx::Arpeggiator(ArpeggiatorParams { rate: ArpRate::Q32, ..Default::default() });
    let tr = MidiFx::Transposer(TransposerParams { semitones: 12, ..Default::default() });
    let mut st = MidiFxState::default();
    let segs = played();
    let mut out = Vec::new();
    for b in 0..3 {
        let mut ev = if b == 0 { vec![(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })] } else { Vec::new() };
        st.process(&[arp.clone(), tr.clone()], &mut ev, &clock(&segs));
        out.extend(ev.iter().filter_map(|(_, m)| match m {
            MidiMsg::NoteOn { pitch, .. } => Some(*pitch),
            _ => None,
        }));
    }
    assert!(out.iter().all(|p| *p >= 72), "note non trasposte: {out:?}");
}

// ───────────────── Correzioni dell'audit (Fase 25) ─────────────────

// Note Repeater: le note passate mantengono la loro nota-off e l'intervallo
// invertito processa solo le note esterne.

#[test]
fn f25_note_repeater_input_thru_conserva_la_nota_off() {
    let p = NoteRepeaterParams { input_thru: true, repeats: 2, div: ArpRate::Q32, ..Default::default() };
    let ev = run_once(
        MidiFx::NoteRepeater(p),
        &[
            (0, MidiMsg::NoteOn { pitch: 60, velocity: 90 }),
            (40, MidiMsg::NoteOff { pitch: 60, velocity: 40 }),
        ],
    );
    assert!(
        ev.iter().any(|(f, m)| *f == 40 && *m == MidiMsg::NoteOff { pitch: 60, velocity: 40 }),
        "nota-off di ingresso persa con Input Thru: {ev:?}"
    );
}

#[test]
fn f25_note_repeater_fuori_intervallo_passa_on_e_off() {
    let p = NoteRepeaterParams { range_lo: 1, range_hi: 50, repeats: 3, div: ArpRate::Q32, ..Default::default() };
    let ev = run_once(
        MidiFx::NoteRepeater(p),
        &[
            (0, MidiMsg::NoteOn { pitch: 60, velocity: 90 }),
            (20, MidiMsg::NoteOff { pitch: 60, velocity: 33 }),
        ],
    );
    let on = ev.iter().filter(|(_, m)| matches!(m, MidiMsg::NoteOn { pitch: 60, .. })).count();
    assert_eq!(on, 1, "una nota fuori intervallo non deve essere ripetuta: {ev:?}");
    assert!(
        ev.iter().any(|(f, m)| *f == 20 && *m == MidiMsg::NoteOff { pitch: 60, velocity: 33 }),
        "nota-off fuori intervallo persa: {ev:?}"
    );
}

#[test]
fn f25_note_repeater_intervallo_invertito() {
    // Min 100, Max 50 (invertito): solo le note sotto 50 o sopra 100 sono processate.
    let p = NoteRepeaterParams { range_lo: 100, range_hi: 50, repeats: 3, div: ArpRate::Q32, ..Default::default() };
    let ev = run_once(MidiFx::NoteRepeater(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })]);
    assert_eq!(
        ev.iter().filter(|(_, m)| matches!(m, MidiMsg::NoteOn { .. })).count(),
        1,
        "la nota 60 rientra nella finestra invertita e non va ripetuta: {ev:?}"
    );
    let notes = run_note_ons(MidiFx::NoteRepeater(p), &[(0, MidiMsg::NoteOn { pitch: 30, velocity: 90 })], 4);
    assert!(notes.len() >= 3, "la nota 30 è fuori dalla finestra invertita e va ripetuta: {notes:?}");
}

// Randomizer: seme riproducibile e intervallo invertito.

#[test]
fn f25_randomizer_seme_riproducibile() {
    let vel = |seed: u32| {
        let p = RandomizerParams { event: RandEvent::NoteVelocity, amount: 60.0, seed, ..Default::default() };
        let ev = run_once(MidiFx::Randomizer(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 100 })]);
        vel_of(&ev).unwrap()
    };
    assert_eq!(vel(7), vel(7), "lo stesso seme deve dare lo stesso risultato");
    let seeds: [u32; 8] = [1, 42, 1000, 99999, 0x1234_5678, 0xdead_beef, 0x0bad_f00d, 0x9e37_79b9];
    let vals: Vec<u8> = seeds.iter().map(|s| vel(*s)).collect();
    let mut uniq = vals.clone();
    uniq.sort_unstable();
    uniq.dedup();
    assert!(uniq.len() >= 2, "il seme deve influenzare l'uscita: {vals:?}");
}

#[test]
fn f25_randomizer_intervallo_invertito() {
    // In 100..50 (invertito): solo i valori sotto 50 o sopra 100 sono casualizzati.
    let p = RandomizerParams { event: RandEvent::NoteVelocity, in_lo: 100, in_hi: 50, amount: 60.0, seed: 5, ..Default::default() };
    let ev = run_once(MidiFx::Randomizer(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 60 })]);
    assert_eq!(vel_of(&ev), Some(60), "il valore 60 rientra nella finestra invertita e non va casualizzato: {ev:?}");
}

// Velocity Processor: intervallo note e intervallo valori invertiti.

#[test]
fn f25_velocity_intervallo_note_invertito() {
    // Nota min 65, max 55 (invertito): le note fuori da [55, 65] sono elaborate.
    let p = VelocityProcessorParams { mode: VpMode::ValueRange, value: 40, note_lo: 65, note_hi: 55, ..Default::default() };
    let ev = run_once(MidiFx::VelocityProcessor(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 100 })]);
    assert_eq!(vel_of(&ev), Some(100), "la nota 60 è nella finestra invertita e non va elaborata: {ev:?}");
    let ev = run_once(MidiFx::VelocityProcessor(p), &[(0, MidiMsg::NoteOn { pitch: 70, velocity: 100 })]);
    assert_eq!(vel_of(&ev), Some(40), "la nota 70 è fuori dalla finestra invertita e va elaborata: {ev:?}");
}

#[test]
fn f25_velocity_intervallo_valori_invertito() {
    // Range 100..50 (invertito): le velocity fuori da [50, 100] vanno limitate al valore.
    let p = VelocityProcessorParams { mode: VpMode::ValueRange, range_mode: true, value: 40, range_lo: 100, range_hi: 50, ..Default::default() };
    let ev = run_once(MidiFx::VelocityProcessor(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 60 })]);
    assert_eq!(vel_of(&ev), Some(60), "il valore 60 è nella finestra invertita e non va limitato: {ev:?}");
    let ev = run_once(MidiFx::VelocityProcessor(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 30 })]);
    assert_eq!(vel_of(&ev), Some(40), "il valore 30 è fuori dalla finestra invertita e va limitato: {ev:?}");
}

// Arpeggiator: parametri aggiunti del manuale.

#[test]
fn f25_arp_cattura_silenziosa() {
    let mut st = MidiFxState::default();
    let segs = played();
    // Blocco 0: cattura silenziosa, nessuna nota in uscita.
    let mut ev = vec![(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })];
    let p_on = ArpeggiatorParams { rate: ArpRate::Q32, silent_capture: true, ..Default::default() };
    st.process(&[MidiFx::Arpeggiator(p_on)], &mut ev, &clock(&segs));
    assert!(ev.is_empty(), "la cattura silenziosa non deve suonare: {ev:?}");
    // Blocchi successivi: cattura spenta, la nota trattenuta viene arpeggiata.
    let p_off = ArpeggiatorParams { rate: ArpRate::Q32, silent_capture: false, ..Default::default() };
    let mut total = 0;
    for _ in 0..4 {
        let mut ev = Vec::new();
        st.process(&[MidiFx::Arpeggiator(p_off.clone())], &mut ev, &clock(&segs));
        total += ev.iter().filter(|(_, m)| matches!(m, MidiMsg::NoteOn { .. })).count();
    }
    assert!(total >= 1, "terminata la cattura la nota deve essere arpeggiata");
}

#[test]
fn f25_arp_snap_alla_scala() {
    // Pentatonica maggiore di Do: il Do# (61) viene corretto al Re (62).
    let p = ArpeggiatorParams { rate: ArpRate::Q32, scale: 2, scale_root: 0, octaves: 1, ..Default::default() };
    let notes = run_note_ons(MidiFx::Arpeggiator(p), &[(0, MidiMsg::NoteOn { pitch: 61, velocity: 90 })], 3);
    assert!(!notes.is_empty() && notes.iter().all(|n| *n == 62), "snap alla scala errato: {notes:?}");
}

#[test]
fn f25_arp_swing_ritarda_i_dispari() {
    let frames = |swing: f32| -> Vec<usize> {
        let p = ArpeggiatorParams { rate: ArpRate::Q32, octaves: 1, swing, ..Default::default() };
        run_all(
            MidiFx::Arpeggiator(p),
            &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 }), (0, MidiMsg::NoteOn { pitch: 64, velocity: 90 })],
            4,
        )
        .into_iter()
        .filter_map(|(f, m)| if matches!(m, MidiMsg::NoteOn { .. }) { Some(f) } else { None })
        .collect()
    };
    let base = frames(0.0);
    let swung = frames(100.0);
    assert!(base.len() >= 2 && swung.len() >= 2, "note insufficienti: {base:?} / {swung:?}");
    assert!(swung[1] - swung[0] > base[1] - base[0], "lo swing deve ritardare la nota dispari: {base:?} vs {swung:?}");
}

#[test]
fn f25_arp_ciclo_limita_le_note() {
    let input = [
        (0, MidiMsg::NoteOn { pitch: 60, velocity: 90 }),
        (0, MidiMsg::NoteOn { pitch: 64, velocity: 90 }),
        (0, MidiMsg::NoteOn { pitch: 67, velocity: 90 }),
    ];
    let p = ArpeggiatorParams { rate: ArpRate::Q32, octaves: 1, cycle: ArpCycle::Notes(1), ..Default::default() };
    let notes = run_note_ons(MidiFx::Arpeggiator(p), &input, 6);
    assert!(!notes.is_empty() && notes.iter().all(|n| *n == 60), "un ciclo di una nota deve suonare solo la prima: {notes:?}");
}

#[test]
fn f25_arp_input_snap_ritarda_l_avvio() {
    let first = |snap: ArpSnap| -> Option<usize> {
        let p = ArpeggiatorParams { rate: ArpRate::Q32, octaves: 1, input_snap: snap, ..Default::default() };
        run_all_seg(MidiFx::Arpeggiator(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })], 20, 100.0)
            .into_iter()
            .find_map(|(f, m)| if matches!(m, MidiMsg::NoteOn { .. }) { Some(f) } else { None })
    };
    let off = first(ArpSnap::Off).expect("nessuna nota senza snap");
    let snapped = first(ArpSnap::Q8).expect("nessuna nota con lo snap");
    assert_eq!(off, 0, "senza snap la prima nota parte subito");
    assert!(snapped > off, "lo snap deve ritardare l'avvio: {off} vs {snapped}");
}

// Modulator: inviluppo a passi, innesco dall'LFO e somiglianza dell'onda casuale.

#[test]
fn f25_modulator_inviluppo_a_passi() {
    let mut p = ModulatorParams::default();
    p.lfo.on = false;
    p.env.on = true;
    p.env.trigger = EnvTrigger::Single;
    p.env.attack = 1.0;
    p.env.hold = 1.0;
    p.env.release = 1.0;
    p.env.step = 4;
    p.env.level = 100.0;
    p.env.target = ModOut::Aftertouch;
    let ev = run_all(MidiFx::Modulator(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })], 60);
    let mut vals: Vec<u8> = ev.iter().filter_map(|(_, m)| if let MidiMsg::Aftertouch(v) = m { Some(*v) } else { None }).collect();
    vals.sort_unstable();
    vals.dedup();
    // Passi di 25 % → aftertouch 0, 32, 64, 95, 127.
    let allowed = [0u8, 32, 64, 95, 127];
    assert!(vals.iter().all(|v| allowed.contains(v)), "livelli non quantizzati: {vals:?}");
    assert!(vals.len() >= 3, "attesi più gradini dall'inviluppo a passi: {vals:?}");
}

#[test]
fn f25_modulator_inviluppo_innescato_dall_lfo() {
    let mut p = ModulatorParams::default();
    p.lfo.on = true;
    p.lfo.wave = ModWave::Sine;
    p.lfo.sync = false;
    p.lfo.hz = 200.0;
    p.lfo.similarity = 0.0;
    p.lfo.target = ModOut::Cc;
    p.env.on = true;
    p.env.trigger = EnvTrigger::Lfo;
    p.env.attack = 0.0;
    p.env.hold = 2.0;
    p.env.release = 1.0;
    p.env.level = 100.0;
    p.env.target = ModOut::Aftertouch;
    let ev = run_all(MidiFx::Modulator(p), &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })], 40);
    assert!(
        ev.iter().any(|(_, m)| matches!(m, MidiMsg::Aftertouch(v) if *v > 0)),
        "l'inviluppo non è stato innescato dal picco dell'LFO: {ev:?}"
    );
}

#[test]
fn f25_modulator_somiglianza_onda_casuale() {
    let mk = |similarity: f32| {
        let mut p = ModulatorParams::default();
        p.lfo.on = true;
        p.lfo.wave = ModWave::Random;
        p.lfo.similarity = similarity;
        p.lfo.target = ModOut::Cc;
        p.lfo.cc = 1;
        p.env.on = false;
        p
    };
    let cc = |similarity: f32| -> Vec<u8> {
        run_all(MidiFx::Modulator(mk(similarity)), &[], 32)
            .into_iter()
            .filter_map(|(_, m)| if let MidiMsg::Cc { cc: 1, value } = m { Some(value) } else { None })
            .collect()
    };
    let full = cc(100.0);
    assert!(!full.is_empty() && full.iter().all(|v| *v == full[0]), "somiglianza 100% deve dare uscita costante: {full:?}");
    let none = cc(0.0);
    let mut uniq = none.clone();
    uniq.sort_unstable();
    uniq.dedup();
    assert!(uniq.len() >= 2, "senza somiglianza l'onda casuale deve variare: {none:?}");
}
