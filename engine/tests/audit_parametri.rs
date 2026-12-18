//! Audit dei parametri degli effetti interni: nessun controllo finto.
//!
//! Per ogni tipo di effetto e per ogni parametro automatizzabile si cambia il
//! valore (minimo, massimo, punto intermedio) e si misura se l'uscita cambia.
//! Con `SONORA_AUDIT_OUT=<file>` scrive anche l'elenco completo in TSV.

use engine::audiofx::{self, AudioFx, FxEffState};

const SR: f32 = 48000.0;
const BLOCK: usize = 128;
const N: usize = 36000;

/// Segnale ricco: raffiche di rumore, sinusoidi e transienti, diverso su L e R.
fn signal() -> (Vec<f32>, Vec<f32>) {
    let mut s: u32 = 0x1234_5678;
    let mut l = Vec::with_capacity(N);
    let mut r = Vec::with_capacity(N);
    for i in 0..N {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        let nz = ((s >> 8) as f32 / 8388608.0) - 1.0;
        let t = i as f32 / SR;
        // inviluppo a raffiche: 4 colpi con livelli diversi e pause
        let ph = (i % 9000) as f32 / 9000.0;
        let lev = [0.9, 0.05, 0.4, 0.15][(i / 9000) % 4];
        let env = if ph < 0.6 { lev * (1.0 - ph * 0.8) } else { 0.002 };
        let a = (t * 220.0 * std::f32::consts::TAU).sin() * 0.5 + (t * 3300.0 * std::f32::consts::TAU).sin() * 0.2 + (t * 7200.0 * std::f32::consts::TAU).sin() * 0.15;
        let b = (t * 330.0 * std::f32::consts::TAU).sin() * 0.5 + (t * 5100.0 * std::f32::consts::TAU).sin() * 0.2;
        l.push(env * (a + nz * 0.3));
        r.push(env * (b * 0.8 - nz * 0.25));
    }
    (l, r)
}

fn run(f: &AudioFx, sig: &(Vec<f32>, Vec<f32>)) -> (Vec<f32>, Vec<f32>) {
    let mut fx = FxEffState::default();
    let mut l = sig.0.clone();
    let mut r = sig.1.clone();
    let mut pos = 0;
    while pos < N {
        let end = (pos + BLOCK).min(N);
        fx.process(0, &mut l[pos..end], &mut r[pos..end], SR, std::slice::from_ref(f));
        pos = end;
    }
    (l, r)
}

fn diff(a: &(Vec<f32>, Vec<f32>), b: &(Vec<f32>, Vec<f32>)) -> f32 {
    let mut d = 0.0f32;
    for i in 0..N {
        d = d.max((a.0[i] - b.0[i]).abs()).max((a.1[i] - b.1[i]).abs());
    }
    d
}

/// Sensibilità di ogni parametro partendo dalla configurazione `base`.
fn sens(kind: u8, base: &AudioFx, sig: &(Vec<f32>, Vec<f32>)) -> Vec<f32> {
    let ps = AudioFx::params(kind);
    let ref_out = run(base, sig);
    let mut out = Vec::new();
    for (i, p) in ps.iter().enumerate() {
        let cur = base.get_param(i as u8).unwrap_or(p.default);
        let mut best = 0.0f32;
        for v in [p.min, p.max, (p.min + p.max) * 0.5, p.min + (p.max - p.min) * 0.25] {
            if (v - cur).abs() < 1e-6 {
                continue;
            }
            let mut f = base.clone();
            f.set_param(i as u8, v);
            best = best.max(diff(&run(&f, sig), &ref_out));
            if best > 1e-4 {
                break;
            }
        }
        out.push(best);
    }
    out
}

#[test]
#[ignore]
fn audit_elenco_e_sensibilita() {
    let sig = signal();
    let mut tsv = String::new();
    let only: Option<u8> = std::env::var("SONORA_AUDIT_KIND").ok().and_then(|s| s.parse().ok());
    for kind in 0..audiofx::KINDS {
        if only.map(|k| k != kind).unwrap_or(false) {
            continue;
        }
        eprintln!("tipo {kind}");
        if let Ok(path) = std::env::var("SONORA_AUDIT_OUT") {
            std::fs::write(path, &tsv).unwrap();
        }
        let base = AudioFx::default_of(kind);
        let ps = AudioFx::params(kind);
        let mut s = sens(kind, &base, &sig);
        // secondo passaggio: i parametri che dipendono da altri (bande spente, modalità)
        // si riprovano partendo da configurazioni casuali
        let mut seed: u32 = 0x9E37_79B9 ^ (kind as u32 * 7919);
        for _ in 0..24 {
            if s.iter().all(|x| *x > 1e-5) {
                break;
            }
            let mut b = base.clone();
            for (i, p) in ps.iter().enumerate() {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let u = (seed >> 8) as f32 / 16777216.0;
                // metà delle volte un estremo, così gli interruttori si accendono
                let v = if u < 0.3 { p.min } else if u < 0.6 { p.max } else { p.min + (p.max - p.min) * (u - 0.6) / 0.4 };
                b.set_param(i as u8, v);
            }
            let ro = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&b, &sig))) {
                Ok(o) => o,
                Err(_) => {
                    tsv.push_str(&format!("!\t{}\tPANICO con parametri casuali\n", kind));
                    continue;
                }
            };
            if !ro.0.iter().chain(ro.1.iter()).all(|x| x.is_finite()) {
                tsv.push_str(&format!("!\t{}\tNONFINITO con parametri casuali\n", kind));
                continue;
            }
            for (i, p) in ps.iter().enumerate() {
                if s[i] > 1e-5 {
                    continue;
                }
                let cur = b.get_param(i as u8).unwrap_or(p.default);
                for v in [p.min, p.max, (p.min + p.max) * 0.5] {
                    if (v - cur).abs() < 1e-6 {
                        continue;
                    }
                    let mut f = b.clone();
                    f.set_param(i as u8, v);
                    s[i] = s[i].max(diff(&run(&f, &sig), &ro));
                    if s[i] > 1e-5 {
                        break;
                    }
                }
            }
        }
        let o = run(&base, &sig);
        let fin = o.0.iter().chain(o.1.iter()).all(|x| x.is_finite());
        tsv.push_str(&format!("#\t{}\t{}\t{}\tfinite={}\tdiff_in={:.4}\n", kind, AudioFx::label_of(kind), ps.len(), fin, diff(&o, &sig)));
        for (i, p) in ps.iter().enumerate() {
            let roundtrip = {
                let mut f = base.clone();
                f.set_param(i as u8, p.max);
                (f.get_param(i as u8).unwrap_or(f32::NAN) - p.max).abs() < 1e-3 * p.max.abs().max(1.0)
            };
            let def = base.get_param(i as u8).unwrap_or(f32::NAN);
            tsv.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                kind, i, p.en, p.it, p.min, p.max, p.default, p.unit, if s[i] > 1e-5 { "ok" } else { "MORTO" }, if roundtrip { "" } else { "NO_RT" }, if (def - p.default).abs() > 1e-3 * p.default.abs().max(1.0) { format!("DEF!={}", def) } else { String::new() }
            ));
        }
    }
    if let Ok(path) = std::env::var("SONORA_AUDIT_OUT") {
        std::fs::write(path, &tsv).unwrap();
    }
}
