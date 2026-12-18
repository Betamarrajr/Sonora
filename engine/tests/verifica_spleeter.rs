//! Opzione neurale dello Stem Splitter (pesi pubblici di Spleeter, non inclusi).
//! La prova con i pesi gira solo se `SONORA_SPLEETER` indica la cartella estratta di
//! `4stems.tar.gz` (o `5stems`) dalle Releases di deezer/spleeter.

use ::engine::spleeter::{stem_names, SpleeterModel};
use ::engine::stems;
use ::engine::*;

#[test]
fn cartella_senza_pesi_da_errore_e_resta_il_dsp() {
    let dir = std::env::temp_dir().join("sonora_spleeter_vuota");
    let _ = std::fs::create_dir_all(&dir);
    assert!(SpleeterModel::load(&dir).is_err());
    assert!(stems::set_neural_model(Some(&dir)).is_err());
    assert_eq!(stems::neural_stems(), 0);
}

fn energy_at(x: &[f32], hz: f32, sr: f32) -> f32 {
    let w = std::f32::consts::TAU * hz / sr;
    let c = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for &v in x {
        let s0 = v + c * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0).sqrt() / x.len() as f32
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

#[test]
#[ignore]
fn spleeter_separa_basso_e_batteria() {
    let Ok(dir) = std::env::var("SONORA_SPLEETER") else { return };
    let m = SpleeterModel::load(std::path::Path::new(&dir)).expect("pesi Spleeter");
    let names = stem_names(m.stems());
    let sr = 44100u32;
    let n = sr as usize * 3;
    // basso a 55 Hz continuo + colpi di rumore (batteria) ogni 0,25 s
    let mut seed: u32 = 1;
    let mut x = vec![0f32; n];
    for (i, v) in x.iter_mut().enumerate() {
        let t = i as f32 / sr as f32;
        *v = (t * 55.0 * std::f32::consts::TAU).sin() * 0.3 + (t * 110.0 * std::f32::consts::TAU).sin() * 0.1;
        let ph = i % (sr as usize / 4);
        if ph < 2000 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            *v += ((seed >> 8) as f32 / 8388608.0 - 1.0) * 0.5 * (1.0 - ph as f32 / 2000.0);
        }
    }
    let data = AudioData { sample_rate: sr, channels: vec![x.clone(), x.clone()] };
    let t0 = std::time::Instant::now();
    let parts = m.separate_with(&data, 128, 1024);
    eprintln!("separazione: {:?}", t0.elapsed());
    assert_eq!(parts.len(), names.len());
    let idx = |s: &str| names.iter().position(|v| *v == s).unwrap();
    for (p, nme) in parts.iter().zip(names.iter()) {
        let c = &p.channels[0];
        assert!(c.iter().all(|v| v.is_finite()), "{nme}: non finito");
        eprintln!("{nme}: rms {:.4} · 55 Hz {:.4}", rms(c), energy_at(c, 55.0, sr as f32));
    }
    // la somma degli stem ricostruisce l'originale
    let mut sum = vec![0f32; n];
    for p in &parts {
        for (s, v) in sum.iter_mut().zip(&p.channels[0]) {
            *s += v;
        }
    }
    let err = sum.iter().zip(&x).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(err < 1e-4, "ricostruzione: {err}");
    let bass = &parts[idx("bass")].channels[0];
    let drums = &parts[idx("drums")].channels[0];
    let voc = &parts[idx("vocals")].channels[0];
    // il 55 Hz va al basso, i colpi di rumore alla batteria
    assert!(energy_at(bass, 55.0, sr as f32) > energy_at(drums, 55.0, sr as f32) * 2.0, "55 Hz non nel basso");
    assert!(energy_at(bass, 55.0, sr as f32) > energy_at(voc, 55.0, sr as f32) * 2.0, "55 Hz nella voce");
    let hi = |v: &[f32]| rms(&v.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>());
    assert!(hi(drums) > hi(bass) * 2.0, "i colpi non sono nella batteria");
}
