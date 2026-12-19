//! Qualità audio degli effetti interni: test a misura.
//!
//! Prima parte: Pitch Shifter (clic, picchi, THD, modulazione d'ampiezza alla
//! frequenza dei grani, indipendenza dalla dimensione del blocco, transitori al
//! cambio di parametro). Seconda parte: audit di tutti gli effetti
//! (`audit_qualita`, ignorato: scrive l'elenco dei casi sospetti).

use engine::audiofx::{self, AudioFx, FxEffState};

const SR: f32 = 48000.0;
const TAU: f32 = std::f32::consts::TAU;

type Stereo = (Vec<f32>, Vec<f32>);

fn sine(n: usize, hz: f32, amp: f32) -> Stereo {
    let v: Vec<f32> = (0..n).map(|i| (i as f32 * hz / SR * TAU).sin() * amp).collect();
    (v.clone(), v)
}

/// Somma di armoniche (voce/strumento intonato).
fn harmonics(n: usize, hz: f32, amp: f32) -> Stereo {
    let v: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / SR;
            let mut s = 0.0;
            for k in 1..=6 {
                s += (t * hz * k as f32 * TAU).sin() / k as f32;
            }
            s * amp * 0.45
        })
        .collect();
    (v.clone(), v)
}

fn sweep(n: usize, f0: f32, f1: f32, amp: f32) -> Stereo {
    let mut ph = 0.0f32;
    let v: Vec<f32> = (0..n)
        .map(|i| {
            let f = f0 * (f1 / f0).powf(i as f32 / n as f32);
            ph += f / SR * TAU;
            ph.sin() * amp
        })
        .collect();
    (v.clone(), v)
}

/// Rumore rosa a raffiche con attacchi netti (transienti).
fn pink_bursts(n: usize, amp: f32) -> Stereo {
    let mut s: u32 = 0x2468_ACE1;
    let mut b = [0.0f32; 3];
    let v: Vec<f32> = (0..n)
        .map(|i| {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            let w = ((s >> 8) as f32 / 8388608.0) - 1.0;
            b[0] = 0.99765 * b[0] + w * 0.0990460;
            b[1] = 0.96300 * b[1] + w * 0.2965164;
            b[2] = 0.57000 * b[2] + w * 1.0526913;
            let pink = (b[0] + b[1] + b[2] + w * 0.1848) * 0.25;
            let ph = (i % 12000) as f32 / 12000.0;
            let env = if ph < 0.5 { (1.0 - ph * 2.0).powi(2) } else { 0.0 };
            pink * env * amp
        })
        .collect();
    (v.clone(), v)
}

fn run_blocks(fx: &mut FxEffState, f: &AudioFx, sig: &Stereo, block: usize) -> Stereo {
    let mut l = sig.0.clone();
    let mut r = sig.1.clone();
    let n = l.len();
    let mut pos = 0;
    while pos < n {
        let end = (pos + block).min(n);
        fx.process(0, &mut l[pos..end], &mut r[pos..end], SR, std::slice::from_ref(f));
        pos = end;
    }
    (l, r)
}

fn run(f: &AudioFx, sig: &Stereo, block: usize) -> Stereo {
    run_blocks(&mut FxEffState::default(), f, sig, block)
}

/// Elabora cambiando l'effetto a metà (`a` fino a `at`, poi `b`).
fn run_switch(a: &AudioFx, b: &AudioFx, at: usize, sig: &Stereo, block: usize) -> Stereo {
    let mut fx = FxEffState::default();
    let mut l = sig.0.clone();
    let mut r = sig.1.clone();
    let n = l.len();
    let mut pos = 0;
    while pos < n {
        let end = (pos + block).min(n);
        let f = if pos < at { a } else { b };
        fx.process(0, &mut l[pos..end], &mut r[pos..end], SR, std::slice::from_ref(f));
        pos = end;
    }
    (l, r)
}

fn peak(v: &[f32]) -> f32 {
    v.iter().fold(0.0f32, |a, x| a.max(x.abs()))
}

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>() / v.len().max(1) as f64).sqrt() as f32
}

fn max_step(v: &[f32]) -> f32 {
    v.windows(2).fold(0.0f32, |a, w| a.max((w[1] - w[0]).abs()))
}

fn finite(o: &Stereo) -> bool {
    o.0.iter().chain(o.1.iter()).all(|x| x.is_finite())
}

/// Residuo (rumore + distorsione) rispetto alla sinusoide di frequenza `hz`,
/// come frazione dell'energia totale; restituisce anche l'ampiezza stimata.
fn residual(v: &[f32], hz: f32) -> (f32, f32) {
    let (mut ss, mut cc, mut sc, mut xs, mut xc, mut xx) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for (i, x) in v.iter().enumerate() {
        let ph = i as f64 * hz as f64 / SR as f64 * std::f64::consts::TAU;
        let (s, c) = ph.sin_cos();
        ss += s * s;
        cc += c * c;
        sc += s * c;
        xs += *x as f64 * s;
        xc += *x as f64 * c;
        xx += (*x as f64) * (*x as f64);
    }
    let det = ss * cc - sc * sc;
    let a = (xs * cc - xc * sc) / det;
    let b = (xc * ss - xs * sc) / det;
    let fit = a * xs + b * xc;
    ((((xx - fit) / xx.max(1e-30)).max(0.0)).sqrt() as f32, (a * a + b * b).sqrt() as f32)
}

/// Profondità della modulazione d'ampiezza: (max-min)/(max+min) dell'RMS su
/// finestre scorrevoli di `win` campioni.
fn am_depth(v: &[f32], win: usize) -> f32 {
    let mut lo = f32::MAX;
    let mut hi = 0.0f32;
    let mut i = 0;
    while i + win <= v.len() {
        let e = rms(&v[i..i + win]);
        lo = lo.min(e);
        hi = hi.max(e);
        i += win / 4;
    }
    (hi - lo) / (hi + lo).max(1e-9)
}

fn pitch(semi: f32, mix: f32, timing: f32) -> AudioFx {
    let mut f = AudioFx::default_of(audiofx::K_PITCH_SHIFTER);
    set_named(&mut f, "Semi Tones", semi);
    set_named(&mut f, "Mix", mix);
    set_named(&mut f, "Timing", timing);
    f
}

fn set_named(f: &mut AudioFx, en: &str, v: f32) {
    let ps = AudioFx::params(f.kind());
    let i = ps.iter().position(|p| p.en == en).unwrap_or_else(|| panic!("parametro {en} assente: {:?}", ps.iter().map(|p| p.en).collect::<Vec<_>>()));
    f.set_param(i as u8, v);
}

// ── Pitch Shifter ───────────────────────────────────────────────────────────

/// Misure del Pitch Shifter su sinusoide: stampa una riga per configurazione.
#[test]
#[ignore]
fn pitch_shifter_misure() {
    let n = 96000;
    for &hz in &[110.0f32, 220.0, 445.0, 1000.0] {
        let sig = sine(n, hz, 0.5);
        for &semi in &[12.0f32, 7.0, 3.0, 1.0, -5.0, -12.0] {
            for &tm in &[0.0f32, 1.0, 2.0, 4.0] {
                let o = run(&pitch(semi, 100.0, tm), &sig, 128);
                let r = 2.0f32.powf(semi / 12.0);
                let tail = &o.0[24000..];
                let (res, amp) = residual(tail, hz * r);
                let exp_step = 0.5 * TAU * hz * r / SR;
                eprintln!(
                    "hz={hz} semi={semi} timing={tm} picco={:.3} amp={:.3} residuo={:.3} am={:.3} salto/atteso={:.2}",
                    peak(tail),
                    amp,
                    res,
                    am_depth(tail, (SR / (hz * r) * 4.0) as usize),
                    max_step(tail) / exp_step
                );
            }
        }
    }
}

/// Armoniche con glissando (voce che cambia nota): mette alla prova il
/// rilevatore e l'allineamento della grana al periodo.
fn harmonics_glide(n: usize, f0: f32, f1: f32, amp: f32) -> Stereo {
    let mut ph = 0.0f32;
    let v: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            // vibrato + glissando a scalini (cambi di nota)
            let note = if t < 0.33 { f0 } else if t < 0.66 { f1 } else { f0 * 1.26 };
            let f = note * (1.0 + 0.01 * (i as f32 / SR * 5.5 * TAU).sin());
            ph += f / SR;
            ph -= ph.floor();
            let mut s = 0.0;
            for k in 1..=6 {
                s += (ph * k as f32 * TAU).sin() / k as f32;
            }
            s * amp * 0.45
        })
        .collect();
    (v.clone(), v)
}

/// Limite al salto tra campioni: quello dell'ingresso scalato dal rapporto.
fn step_limit(sig: &Stereo, semi: f32) -> f32 {
    max_step(&sig.0) * 2.0f32.powf(semi / 12.0).max(1.0) * 1.3 + 1e-3
}

fn segnali() -> Vec<(&'static str, Stereo)> {
    let n = 72000;
    vec![
        ("sinusoide", sine(n, 445.0, 0.7)),
        ("armoniche", harmonics(n, 196.0, 0.8)),
        ("glissando", harmonics_glide(n, 180.0, 240.0, 0.8)),
        ("sweep", sweep(n, 60.0, 3000.0, 0.6)),
        ("raffiche", pink_bursts(n, 0.9)),
    ]
}

#[test]
fn pitch_shifter_niente_clic_ne_picchi() {
    let mut errori = Vec::new();
    for (nome, sig) in segnali() {
        let pin = peak(&sig.0);
        for &semi in &[12.0f32, 7.0, 3.0, -5.0, -12.0] {
            for &tm in &[0.0f32, 1.0, 2.0, 3.0, 4.0] {
                for &mix in &[50.0f32, 100.0] {
                    let o = run(&pitch(semi, mix, tm), &sig, 128);
                    assert!(finite(&o));
                    let pk = peak(&o.0).max(peak(&o.1));
                    let st = max_step(&o.0);
                    let lim = step_limit(&sig, semi);
                    if pk > pin * 1.01 || st > lim {
                        errori.push(format!("{nome} semi={semi} timing={tm} mix={mix}: picco {pk:.3}/{pin:.3} salto {st:.4}/{lim:.4}"));
                    }
                }
            }
        }
    }
    assert!(errori.is_empty(), "{}", errori.join("\n"));
}

#[test]
fn pitch_shifter_indipendente_dal_blocco() {
    for (nome, sig) in segnali() {
        let f = pitch(7.0, 100.0, 1.0);
        let a = run(&f, &sig, 64);
        for &b in &[128usize, 512, 1024] {
            let o = run(&f, &sig, b);
            let d = a.0.iter().zip(&o.0).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
            assert!(d < 1e-4, "{nome}: blocco {b} differisce di {d}");
        }
    }
}

#[test]
fn pitch_shifter_cambio_parametri_senza_clic() {
    let sig = harmonics(72000, 220.0, 0.8);
    let casi = [
        (pitch(0.0, 100.0, 1.0), pitch(7.0, 100.0, 1.0)),
        (pitch(7.0, 100.0, 1.0), pitch(0.0, 100.0, 1.0)),
        (pitch(7.0, 100.0, 1.0), pitch(-5.0, 100.0, 1.0)),
        (pitch(7.0, 0.0, 1.0), pitch(7.0, 100.0, 1.0)),
        (pitch(7.0, 100.0, 0.0), pitch(7.0, 100.0, 2.0)),
        (pitch(-12.0, 50.0, 4.0), pitch(12.0, 50.0, 3.0)),
    ];
    for (a, b) in casi.iter() {
        let o = run_switch(a, b, 36000, &sig, 128);
        let st = max_step(&o.0[30000..]);
        let lim = step_limit(&sig, 12.0);
        assert!(st <= lim, "{:?} -> {:?}: salto {st} > {lim}", a.kind(), b.kind());
        assert!(peak(&o.0) <= peak(&sig.0) * 1.01);
    }
}

#[test]
fn pitch_shifter_sinusoide_pulita() {
    // Sinusoide stabile: trasposizione esatta, poca modulazione d'ampiezza.
    for &hz in &[220.0f32, 445.0, 1000.0] {
        let sig = sine(96000, hz, 0.5);
        for &semi in &[7.0f32, 12.0, -5.0] {
            let o = run(&pitch(semi, 100.0, 1.0), &sig, 256);
            let r = 2.0f32.powf(semi / 12.0);
            let tail = &o.0[24000..];
            let (res, amp) = residual(tail, hz * r);
            let am = am_depth(tail, (SR / (hz * r) * 4.0) as usize);
            assert!(res < 0.15 && amp > 0.4 && am < 0.15, "hz={hz} semi={semi}: residuo {res} amp {amp} am {am}");
        }
    }
}

// ── Audit di tutti gli effetti ──────────────────────────────────────────────

fn tono(n: usize) -> Stereo {
    let l: Vec<f32> = (0..n).map(|i| {
        let t = i as f32 / SR;
        (t * 220.0 * TAU).sin() * 0.3 + (t * 1000.0 * TAU).sin() * 0.15
    }).collect();
    let r: Vec<f32> = (0..n).map(|i| {
        let t = i as f32 / SR;
        (t * 330.0 * TAU).sin() * 0.3 + (t * 1500.0 * TAU).sin() * 0.1
    }).collect();
    (l, r)
}

fn mean(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len().max(1) as f32
}

/// Salto massimo nell'intorno `[a, b)` di entrambi i canali.
fn step_in(o: &Stereo, a: usize, b: usize) -> f32 {
    max_step(&o.0[a..b]).max(max_step(&o.1[a..b]))
}

fn safe_run<F: FnOnce() -> Stereo>(f: F) -> Option<Stereo> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok()
}

/// Audit: scrive i casi sospetti (`SONORA_QA_OUT`, oppure stderr).
/// `SONORA_QA_KIND` limita a un tipo.
#[test]
#[ignore]
fn audit_qualita() {
    let n = 24000;
    let at = 12000;
    let sig = tono(n);
    let _pin = peak(&sig.0).max(peak(&sig.1));
    let sin_step = step_in(&sig, 0, n);
    let only: Option<u8> = std::env::var("SONORA_QA_KIND").ok().and_then(|s| s.parse().ok());
    let mut rep = String::new();
    for kind in 0..audiofx::KINDS {
        if only.map(|k| k != kind).unwrap_or(false) {
            continue;
        }
        let nome = AudioFx::label_of(kind);
        let mut note = Vec::new();
        let base = AudioFx::default_of(kind);
        let Some(o) = safe_run(|| run(&base, &sig, 128)) else {
            note.push("PANICO default".to_string());
            rep.push_str(&format!("{kind}\t{nome}\t{}\n", note.join(" | ")));
            continue;
        };
        if !finite(&o) {
            note.push("NaN/inf default".into());
        }
        let pk = peak(&o.0[4000..]).max(peak(&o.1[4000..]));
        let g = (rms(&o.0[4000..]) + rms(&o.1[4000..])) / (rms(&sig.0[4000..]) + rms(&sig.1[4000..]));
        if pk > 1.0 || g > 2.0 || (g < 0.05 && g > 0.0) {
            note.push(format!("guadagno default {:.2} picco {pk:.2}", g));
        }
        let ref_step = step_in(&o, 4000, n);
        if ref_step > sin_step * 4.0 && ref_step > 0.1 {
            note.push(format!("salto default {ref_step:.3} (ingresso {sin_step:.3})"));
        }
        let dc = mean(&o.0[4000..]).abs().max(mean(&o.1[4000..]).abs());
        if dc > 0.01 {
            note.push(format!("DC {dc:.3}"));
        }
        if let Some(o2) = safe_run(|| run(&base, &sig, 1024)) {
            let o3 = run(&base, &sig, 64);
            let d = o2.0.iter().zip(&o3.0).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
            if d > 0.05 * pk.max(1e-3) {
                note.push(format!("blocco 64/1024 diff {d:.3}"));
            }
        }
        // Bypass a metà.
        let mut off = base.clone();
        off.set_enabled(false);
        for (a, b, t) in [(&base, &off, "bypass on"), (&off, &base, "bypass off")] {
            if let Some(o) = safe_run(|| run_switch(a, b, at, &sig, 128)) {
                let s = step_in(&o, at - 256, at + 2048);
                if s > ref_step.max(sin_step) * 2.0 + 0.02 {
                    note.push(format!("clic {t} {s:.3}"));
                }
            }
        }
        // Parametri agli estremi e in movimento.
        let ps = AudioFx::params(kind);
        for (i, p) in ps.iter().enumerate() {
            for v in [p.min, p.max] {
                let mut f = base.clone();
                f.set_param(i as u8, v);
                let Some(e) = safe_run(|| run(&f, &sig, 128)) else {
                    note.push(format!("PANICO {}={v}", p.en));
                    continue;
                };
                if !finite(&e) {
                    note.push(format!("NaN {}={v}", p.en));
                    continue;
                }
                let pe = peak(&e.0[4000..]).max(peak(&e.1[4000..]));
                if pe > 4.0 {
                    note.push(format!("picco {pe:.1} {}={v}", p.en));
                }
                let se = step_in(&e, 4000, n);
                if let Some(sw) = safe_run(|| run_switch(&base, &f, at, &sig, 128)) {
                    let s = step_in(&sw, at - 256, at + 2048);
                    let lim = ref_step.max(se).max(sin_step) * 2.0 + 0.02;
                    if finite(&sw) && s > lim {
                        note.push(format!("clic cambio {}→{v} {s:.3}/{lim:.3}", p.en));
                    }
                }
            }
        }
        if !note.is_empty() {
            let riga = format!("{kind}\t{nome}\t{}\n", note.join(" | "));
            eprint!("{riga}");
            rep.push_str(&riga);
        }
        if let Ok(path) = std::env::var("SONORA_QA_OUT") {
            std::fs::write(path, &rep).unwrap();
        }
    }
}

/// Ritardo (campioni) di un impulso attraverso l'EQ a fase lineare piatto.
fn lp_delay(block: usize) -> (usize, f32) {
    let n = 8192;
    let mut l = vec![0.0f32; n];
    l[3000] = 1.0;
    let sig = (l.clone(), l);
    let o = run(&AudioFx::default_of(audiofx::K_LINEAR_PHASE_EQ), &sig, block);
    let (i, v) = o.0.iter().enumerate().fold((0, 0.0f32), |b, (i, x)| if x.abs() > b.1 { (i, x.abs()) } else { b });
    (i - 3000, v)
}

#[test]
fn eq_fase_lineare_latenza_fissa() {
    let lat = AudioFx::default_of(audiofx::K_LINEAR_PHASE_EQ).latency(SR) as usize;
    for b in [64usize, 128, 256, 512, 1024, 2048] {
        let (d, v) = lp_delay(b);
        assert!(d == lat && (v - 1.0).abs() < 1e-3, "blocco {b}: ritardo {d} (dichiarato {lat}) ampiezza {v}");
    }
}

// ── Correzioni dall'audit ──────────────────────────────────────────────────

fn default_out(kind: u8, sig: &Stereo) -> Stereo {
    run(&AudioFx::default_of(kind), sig, 128)
}

#[test]
fn distorsioni_senza_offset_dc() {
    let sig = tono(48000);
    // Bitcrusher (fold raddrizzava), Distortion e i pedali di distorsione.
    let mut kinds = vec![audiofx::K_BITCRUSHER, audiofx::K_DISTORTION];
    kinds.extend(82u8..=93);
    for k in kinds {
        let o = default_out(k, &sig);
        let dc = mean(&o.0[24000..]).abs().max(mean(&o.1[24000..]).abs());
        assert!(dc < 0.01, "{}: DC {dc}", AudioFx::label_of(k));
    }
}

#[test]
fn modulazioni_senza_clic_di_default() {
    let sig = tono(48000);
    let lim = step_in(&sig, 0, 48000) * 2.5;
    // Tremolo (onda quadra), Scanner Vibrato (salto tap 5→0), Ring Modulator a pedale (dente di sega).
    for k in [audiofx::K_TREMOLO, audiofx::K_SCANNER_VIBRATO, 105] {
        let o = default_out(k, &sig);
        let s = step_in(&o, 2000, 48000);
        assert!(s < lim, "{}: salto {s} > {lim}", AudioFx::label_of(k));
    }
}

#[test]
fn scanner_vibrato_livello_unitario() {
    let sig = tono(48000);
    for v in 0..6 {
        let mut f = AudioFx::default_of(audiofx::K_SCANNER_VIBRATO);
        f.set_param(0, v as f32);
        let o = run(&f, &sig, 128);
        let g = rms(&o.0[4000..]) / rms(&sig.0[4000..]);
        // Chorus (3–5): dry e ritardato si sommano, qualche cancellazione.
        assert!((0.5..1.4).contains(&g), "tipo {v}: guadagno {g}");
    }
}

#[test]
fn bypass_con_dissolvenza() {
    let sig = tono(48000);
    let mut on = AudioFx::default_of(audiofx::K_GAIN);
    set_named(&mut on, "Gain", 24.0);
    let mut off = on.clone();
    off.set_enabled(false);
    let lim = step_in(&run(&on, &sig, 128), 0, 48000) * 1.2;
    for (a, b) in [(&on, &off), (&off, &on)] {
        let o = run_switch(a, b, 24000, &sig, 128);
        let s = step_in(&o, 23000, 26000);
        assert!(s <= lim, "salto al bypass {s} > {lim}");
    }
}

// ── Livellamento parametri e riaccensione dal bypass ───────────────────────

/// Un salto brusco di un parametro di livello/mix non deve fare clic:
/// tutti gli effetti, tutti i parametri livellati, verso min e max.
#[test]
fn parametri_di_livello_senza_clic() {
    let n = 24000;
    let at = 12000;
    let sig = tono(n);
    let sin_step = step_in(&sig, 0, n);
    let mut errori = Vec::new();
    for kind in 0..audiofx::KINDS {
        let base = AudioFx::default_of(kind);
        let ps = AudioFx::params(kind);
        if !ps.iter().any(audiofx::smoothed_param) {
            continue;
        }
        let o = run(&base, &sig, 128);
        let ref_step = step_in(&o, 4000, n);
        for (i, p) in ps.iter().enumerate() {
            if !audiofx::smoothed_param(p) {
                continue;
            }
            for v in [p.min, p.max] {
                let mut f = base.clone();
                f.set_param(i as u8, v);
                let e = run(&f, &sig, 128);
                let se = step_in(&e, 4000, n);
                let sw = run_switch(&base, &f, at, &sig, 128);
                let s = step_in(&sw, at - 256, at + 2048);
                let lim = ref_step.max(se).max(sin_step) * 1.5 + 0.01;
                if !finite(&sw) || s > lim {
                    errori.push(format!("{} {}→{v}: {s:.3}/{lim:.3}", AudioFx::label_of(kind), p.en));
                }
            }
        }
    }
    assert!(errori.is_empty(), "{} casi:\n{}", errori.len(), errori.join("\n"));
}

/// Riaccensione dal bypass degli effetti a linea di ritardo: lo stato viene
/// scaldato con l'ingresso recente, nessun gradino quando arriva il ritardato.
#[test]
fn riaccensione_dal_bypass_senza_transitorio() {
    let n = 48000;
    let sig = tono(n);
    let sin_step = step_in(&sig, 0, n);
    for kind in [44u8, 33, 35, 37, audiofx::K_PITCH_SHIFTER, 6, 1] {
        let on = AudioFx::default_of(kind);
        let mut off = on.clone();
        off.set_enabled(false);
        let ref_step = step_in(&run(&on, &sig, 128), 4000, n);
        // acceso → spento → acceso: anche lo stato vecchio va sostituito
        let mut fx = FxEffState::default();
        let mut l = sig.0.clone();
        let mut r = sig.1.clone();
        let mut pos = 0;
        while pos < n {
            let end = (pos + 128).min(n);
            let f = if (12000..30000).contains(&pos) { &off } else { &on };
            fx.process(0, &mut l[pos..end], &mut r[pos..end], SR, std::slice::from_ref(f));
            pos = end;
        }
        let o = (l, r);
        let s = step_in(&o, 29000, 34000);
        let lim = ref_step.max(sin_step) * 1.5 + 0.01;
        assert!(s <= lim, "{}: salto alla riaccensione {s:.3} > {lim:.3}", AudioFx::label_of(kind));
    }
}
