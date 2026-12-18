//! Verifica della Fase 26: funzioni di analisi.
//!
//! Ogni prova misura il risultato reale (separazione in stem, rilevamento loop, riconoscimento
//! accordi dall'audio) passando dai tipi pubblici del motore, non l'apertura di una finestra.

use ::engine::chords::{chord_from_chroma, chroma};
use ::engine::flex;
use ::engine::stems::{self, STEM_COUNT, Stem, StemOptions};
use ::engine::*;

const SR: u32 = 22050;

fn tone(freq: f32, secs: f32, amp: f32) -> Vec<f32> {
    let n = (secs * SR as f32) as usize;
    (0..n).map(|i| (i as f32 / SR as f32 * freq * std::f32::consts::TAU).sin() * amp).collect()
}

/// Treno di impulsi a banda larga (percussivo) ogni `interval` campioni.
fn clicks(secs: f32, interval: usize) -> Vec<f32> {
    let n = (secs * SR as f32) as usize;
    let mut v = vec![0f32; n];
    let mut t = 0usize;
    let mut alt = 1.0f32;
    while t < n {
        for k in 0..160usize {
            if t + k < n {
                v[t + k] += 0.9f32.powi(k as i32) * alt;
            }
        }
        alt = -alt;
        t += interval;
    }
    v
}

fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

fn all_want() -> StemOptions {
    StemOptions { want: [true; STEM_COUNT], preset: 0, detail: 0.5 }
}

#[test]
fn f26_gli_stem_ricostruiscono_l_originale() {
    // Mix stereo con basso centrale, una voce centrale e un treno di click.
    let n = (1.0 * SR as f32) as usize;
    let bass = tone(60.0, 1.0, 0.35);
    let vocal = tone(440.0, 1.0, 0.25);
    let clk = clicks(1.0, (SR / 8) as usize);
    let mut l = vec![0f32; n];
    let mut r = vec![0f32; n];
    for i in 0..n {
        l[i] = bass[i] + vocal[i] + clk[i];
        r[i] = bass[i] + vocal[i] * 1.1 + clk[i];
    }
    let data = AudioData { sample_rate: SR, channels: vec![l, r] };
    let stems = stems::split_stems(&data, &all_want());
    let (a, b) = (4096.min(n / 4), n - 4096.min(n / 4));
    for ch in 0..2 {
        let mut sum = vec![0f32; n];
        for (s, st) in stems.iter().enumerate() {
            let st = st.as_ref().unwrap_or_else(|| panic!("stem {s} mancante"));
            for i in 0..n {
                sum[i] += st.channels[ch][i];
            }
        }
        let err = rms(&(a..b).map(|i| sum[i] - data.channels[ch][i]).collect::<Vec<_>>());
        let refr = rms(&data.channels[ch][a..b]);
        assert!(err < 0.02 * refr.max(1e-6), "ricostruzione {err} vs {refr}");
    }
}

#[test]
fn f26_il_submix_e_la_somma_degli_stem_non_estratti() {
    // Se si estrae solo la voce, il submix (originale − voce) deve coincidere con la somma degli
    // altri cinque stem: è la proprietà su cui si basa il "submix" del pannello.
    let n = (0.7 * SR as f32) as usize;
    let bass = tone(70.0, 0.7, 0.4);
    let vocal = tone(500.0, 0.7, 0.3);
    let mut l = vec![0f32; n];
    let mut r = vec![0f32; n];
    for i in 0..n {
        l[i] = bass[i] + vocal[i];
        r[i] = bass[i] + vocal[i];
    }
    let data = AudioData { sample_rate: SR, channels: vec![l, r] };
    let stems = stems::split_stems(&data, &all_want());
    let voc = stems[Stem::Vocals.index()].as_ref().unwrap();
    // Submix = originale − voce.
    let mut sub = data.clone();
    stems::subtract(&mut sub, voc);
    // Somma degli altri stem.
    let mut others = AudioData { sample_rate: SR, channels: vec![vec![0f32; n], vec![0f32; n]] };
    for (s, st) in stems.iter().enumerate() {
        if s == Stem::Vocals.index() {
            continue;
        }
        stems::add(&mut others, st.as_ref().unwrap());
    }
    let (a, b) = (2048.min(n / 4), n - 2048.min(n / 4));
    let err = rms(&(a..b).map(|i| sub.channels[0][i] - others.channels[0][i]).collect::<Vec<_>>());
    assert!(err < 1e-3, "submix non coincide con la somma degli altri stem: {err}");
}

#[test]
fn f26_i_click_vanno_alla_batteria() {
    let clk = clicks(1.0, (SR / 8) as usize);
    let data = AudioData { sample_rate: SR, channels: vec![clk.clone(), clk] };
    let stems = stems::split_stems(&data, &all_want());
    let drums = rms(&stems[Stem::Drums.index()].as_ref().unwrap().channels[0]);
    let bass = rms(&stems[Stem::Bass.index()].as_ref().unwrap().channels[0]);
    assert!(drums > 0.02, "batteria vuota: {drums}");
    assert!(drums > bass * 1.5, "i click devono andare alla batteria: {drums} vs {bass}");
}

#[test]
fn f26_il_tono_centrale_va_alla_voce() {
    let v = tone(440.0, 0.8, 0.4);
    let data = AudioData { sample_rate: SR, channels: vec![v.clone(), v] };
    let stems = stems::split_stems(&data, &all_want());
    let voc = rms(&stems[Stem::Vocals.index()].as_ref().unwrap().channels[0]);
    let guit = rms(&stems[Stem::Guitar.index()].as_ref().unwrap().channels[0]);
    assert!(voc > guit * 2.0, "il segnale centrale deve andare alla voce: {voc} vs {guit}");
}

#[test]
fn f26_rileva_un_loop_di_due_battute() {
    // 120 BPM, 2 battute (4 s), con un attacco a ogni battere.
    let clk = clicks(4.0, (SR / 2) as usize);
    let data = AudioData { sample_rate: SR, channels: vec![clk.clone(), clk] };
    let est = flex::detect_loop(&data).expect("loop rilevato");
    assert!(est.is_loop, "dovrebbe essere un loop");
    assert!((est.bpm - 120.0).abs() < 4.0, "BPM {:.2}", est.bpm);
    assert!((est.bars - 2.0).abs() < 0.6, "battute {}", est.bars);
}

#[test]
fn f26_un_file_non_loop_non_viene_marcato() {
    // 10 battiti a 120 BPM: non è un numero intero di battute (4/4).
    let clk = clicks(5.0, (SR / 2) as usize);
    let data = AudioData { sample_rate: SR, channels: vec![clk.clone(), clk] };
    if let Some(est) = flex::detect_loop(&data) {
        assert!(!est.is_loop, "10 battiti non sono un loop completo");
    }
}

#[test]
fn f26_chord_id_dall_audio() {
    // Accordo di Do maggiore (Do4, Mi4, Sol4, Do3) in audio: il cromagramma deve darne "C".
    let n = (0.6 * SR as f32) as usize;
    let mut ch = vec![0f32; n];
    for f in [261.63f32, 329.63, 392.0, 130.81] {
        for (i, s) in ch.iter_mut().enumerate() {
            *s += (i as f32 / SR as f32 * f * std::f32::consts::TAU).sin() * 0.2;
        }
    }
    let data = AudioData { sample_rate: SR, channels: vec![ch] };
    let c = chroma(&data, 0, n);
    assert_eq!(chord_from_chroma(&c).as_deref(), Some("C"));
}

// ── Prove aggiunte dalla verifica indipendente ──────────────────────────────

#[test]
fn f26_il_basso_centrale_va_al_basso() {
    // Un 55 Hz al centro è un basso, non una voce: la suddivisione in bande deve prevalere.
    let v = tone(55.0, 1.0, 0.4);
    let data = AudioData { sample_rate: SR, channels: vec![v.clone(), v] };
    let stems = stems::split_stems(&data, &all_want());
    let bass = rms(&stems[Stem::Bass.index()].as_ref().unwrap().channels[0]);
    let voc = rms(&stems[Stem::Vocals.index()].as_ref().unwrap().channels[0]);
    assert!(bass > voc * 2.0, "il 55 Hz deve andare al basso: {bass} vs {voc}");
}

#[test]
fn f26_chord_id_accordo_minore() {
    // La minore (La3, Do4, Mi4) → "Am".
    let n = (0.6 * SR as f32) as usize;
    let mut ch = vec![0f32; n];
    for f in [220.0f32, 261.63, 329.63] {
        for (i, s) in ch.iter_mut().enumerate() {
            *s += (i as f32 / SR as f32 * f * std::f32::consts::TAU).sin() * 0.2;
        }
    }
    let data = AudioData { sample_rate: SR, channels: vec![ch] };
    let c = chroma(&data, 0, n);
    assert_eq!(chord_from_chroma(&c).as_deref(), Some("Am"));
}

#[test]
fn f26_loop_di_quattro_battute_a_100_bpm() {
    // 100 BPM: un battito ogni 0,6 s; 4 battute = 16 battiti = 9,6 s.
    let clk = clicks(9.6, (SR as f32 * 0.6) as usize);
    let data = AudioData { sample_rate: SR, channels: vec![clk.clone(), clk] };
    let est = flex::detect_loop(&data).expect("loop rilevato");
    assert!(est.is_loop, "dovrebbe essere un loop");
    assert!((est.bpm - 100.0).abs() < 4.0, "BPM {:.2}", est.bpm);
    assert!((est.bars - 4.0).abs() < 0.6, "battute {}", est.bars);
}
