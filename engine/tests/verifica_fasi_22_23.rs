//! Verifica funzionale degli effetti delle Fasi 22 e 23.
//!
//! Ogni effetto viene elaborato a blocchi di 128 campioni, come fa il motore
//! audio reale, e l'uscita viene *misurata* (livello, correlazione, contenuto
//! spettrale, tempi). Non basta che la finestra si apra: l'effetto deve
//! produrre il risultato sonoro previsto.
//!
//! Le verifiche sono state scritte dopo aver trovato tre difetti reali:
//! lo stato DSP azzerato a ogni blocco audio (guardia sul sample rate),
//! il traspositore con grana non allineata al periodo e il convolutore dello
//! Space Designer che assumeva blocchi della stessa lunghezza della partizione.

use engine::audiofx::{self, AudioFx, FxEffState};

const SR: f32 = 48000.0;
const BLOCK: usize = 128;

// ── Segnali di prova ────────────────────────────────────────────────────────

fn sine(n: usize, hz: f32, amp: f32) -> Vec<f32> {
    (0..n)
        .map(|i| (std::f32::consts::TAU * hz * i as f32 / SR).sin() * amp)
        .collect()
}

fn noise(n: usize, amp: f32) -> Vec<f32> {
    let mut s = 0x1234_5678u32;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            ((s >> 8) as f32 / 8388608.0 - 1.0) * amp
        })
        .collect()
}

fn impulse(n: usize, amp: f32) -> Vec<f32> {
    let mut v = vec![0.0f32; n];
    v[0] = amp;
    v
}

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
}

fn peak(v: &[f32]) -> f32 {
    v.iter().fold(0.0f32, |m, x| m.max(x.abs()))
}

fn corr(a: &[f32], b: &[f32]) -> f32 {
    let (ma, mb) = (rms(a), rms(b));
    if ma < 1e-9 || mb < 1e-9 {
        return 0.0;
    }
    a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() / (a.len() as f32 * ma * mb)
}

/// Ampiezza a una frequenza (algoritmo di Goertzel).
fn goertzel(v: &[f32], hz: f32) -> f32 {
    let w = std::f32::consts::TAU * hz / SR;
    let c = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for &x in v {
        let s0 = x + c * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0).sqrt() / v.len() as f32
}

/// Frequenza del picco spettrale fra `lo` e `hi` (passo 0.25 Hz).
fn peak_hz(v: &[f32], lo: f32, hi: f32) -> f32 {
    let mut best = (0.0f32, lo);
    let mut f = lo;
    while f <= hi {
        let m = goertzel(v, f);
        if m > best.0 {
            best = (m, f);
        }
        f += 0.25;
    }
    best.1
}

// ── Esecuzione a blocchi, come il motore audio ──────────────────────────────

/// Indice del parametro con nome inglese (o `None`).
fn idx(kind: u8, en: &str) -> Option<u8> {
    AudioFx::params(kind)
        .iter()
        .position(|p| p.en == en)
        .map(|i| i as u8)
}

fn make(kind: u8, params: &[(u8, f32)]) -> AudioFx {
    let mut f = AudioFx::default_of(kind);
    for (i, v) in params {
        f.set_param(*i, *v);
    }
    f
}

/// Processa un segnale a blocchi di `BLOCK` campioni; restituisce L e R.
fn run(kind: u8, params: &[(u8, f32)], input: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut fx = FxEffState::default();
    let f = make(kind, params);
    let mut l = input.to_vec();
    let mut r = input.to_vec();
    let mut pos = 0;
    while pos < input.len() {
        let end = (pos + BLOCK).min(input.len());
        fx.process(0, &mut l[pos..end], &mut r[pos..end], SR, std::slice::from_ref(&f));
        pos = end;
    }
    (l, r)
}

/// Come `run`, ma restituisce solo il canale sinistro.
fn run_l(kind: u8, params: &[(u8, f32)], input: &[f32]) -> Vec<f32> {
    run(kind, params, input).0
}

/// Processa con segnale di side-chain (per il Ringshifter in modalità 3).
fn run_key(kind: u8, params: &[(u8, f32)], input: &[f32], key: &[f32]) -> Vec<f32> {
    let mut fx = FxEffState::default();
    let f = make(kind, params);
    let mut l = input.to_vec();
    let mut r = input.to_vec();
    let n = input.len();
    let mut pos = 0;
    while pos < n {
        let end = (pos + BLOCK).min(n);
        let k = &key[pos..end];
        fx.process_key(
            0,
            &mut l[pos..end],
            &mut r[pos..end],
            SR,
            std::slice::from_ref(&f),
            Some((k, k)),
        );
        pos = end;
    }
    l
}

/// Imposta Dry al 0 % e Wet al 100 % (o Mix/Output Mix) e restituisce i parametri.
fn solo_wet(kind: u8) -> Vec<(u8, f32)> {
    let mut v = Vec::new();
    for name in ["Dry", "Wet", "Mix", "Output Mix"] {
        if let Some(i) = idx(kind, name) {
            let val = if name.starts_with("Dry") { 0.0 } else { 100.0 };
            v.push((i, val));
        }
    }
    v
}

/// Processa un effetto già configurato (campi non automatizzabili).
fn run_fx(f: &AudioFx, input: &[f32]) -> Vec<f32> {
    let mut fx = FxEffState::default();
    let mut l = input.to_vec();
    let mut r = input.to_vec();
    let n = input.len();
    let mut pos = 0;
    while pos < n {
        let end = (pos + BLOCK).min(n);
        fx.process(0, &mut l[pos..end], &mut r[pos..end], SR, std::slice::from_ref(f));
        pos = end;
    }
    l
}

// ── Fase 22: EQ, dinamica, utility ─────────────────────────────────────────

#[test]
fn eq_a_banda_singola_alza_e_taglia() {
    let n = 24000;
    let s = sine(n, 1000.0, 0.3);
    let base = rms(&s);
    let su = run_l(audiofx::K_SINGLE_BAND_EQ, &[(1, 12.0)], &s);
    let giu = run_l(audiofx::K_SINGLE_BAND_EQ, &[(1, -12.0)], &s);
    let r_su = rms(&su[n / 2..]) / base;
    let r_giu = rms(&giu[n / 2..]) / base;
    // +12 dB ≈ ×3,98, −12 dB ≈ ×0,25.
    assert!((r_su - 3.98).abs() < 0.8, "boost errato: ×{r_su:.2}");
    assert!((r_giu - 0.25).abs() < 0.08, "taglio errato: ×{r_giu:.2}");
}

#[test]
fn compressore_riduce_il_livello_sopra_soglia() {
    let n = 48000;
    let s = sine(n, 440.0, 0.8);
    let base = rms(&s);
    let out = run_l(
        audiofx::K_COMPRESSOR,
        &[(1, -30.0), (2, 10.0), (3, 1.0), (4, 30.0)],
        &s,
    );
    let r = rms(&out[n / 2..]) / base;
    assert!(r < 0.7, "il compressore non riduce il livello: ×{r:.2}");
    assert!(r > 0.05, "il compressore azzera il segnale: ×{r:.3}");
}

#[test]
fn limitatore_rispetta_il_soffitto() {
    let n = 24000;
    let s = sine(n, 440.0, 0.5);
    let out = run_l(
        audiofx::K_LIMITER,
        &[(0, -6.0), (1, 12.0), (2, 0.0)],
        &s,
    );
    let p = peak(&out[n / 4..]);
    assert!(p < 0.62, "il limitatore non limita: picco {p:.3}");
    assert!(p > 0.3, "il limitatore taglia troppo: picco {p:.3}");
}

#[test]
fn noise_gate_chiude_sotto_soglia() {
    let n = 48000;
    let s = noise(n, 0.002); // circa −54 dB
    let out = run_l(audiofx::K_NOISE_GATE, &[(0, -30.0), (1, -60.0), (6, 0.0)], &s);
    let r = rms(&out[n / 2..]) / rms(&s[n / 2..]);
    assert!(r < 0.1, "il gate non chiude: ×{r:.3}");
}

#[test]
fn guadagno_applica_i_decibel() {
    let n = 24000;
    let s = sine(n, 440.0, 0.5);
    let out = run_l(audiofx::K_GAIN, &[(0, -6.0)], &s);
    let r = rms(&out[n / 2..]) / rms(&s[n / 2..]);
    assert!((r - 0.5).abs() < 0.05, "guadagno errato: ×{r:.3}");
}

#[test]
fn oscillatore_di_prova_genera_un_tono() {
    let n = 24000;
    let silence = vec![0.0f32; n];
    let out = run_l(audiofx::K_TEST_OSC, &[(2, 1000.0), (3, -12.0)], &silence);
    let tail = &out[n / 2..];
    assert!(rms(tail) > 0.05, "l'oscillatore non genera nulla");
    let hz = peak_hz(tail, 900.0, 1100.0);
    assert!((hz - 1000.0).abs() < 5.0, "frequenza errata: {hz:.1} Hz");
}

// ── Fase 23: delay ─────────────────────────────────────────────────────────

/// Indice del massimo (assoluto) in un intervallo.
fn argmax(v: &[f32], from: usize, to: usize) -> (usize, f32) {
    let mut best = (from, 0.0f32);
    for (i, x) in v.iter().enumerate().take(to.min(v.len())).skip(from) {
        if x.abs() > best.1 {
            best = (i, x.abs());
        }
    }
    best
}

#[test]
fn ritardo_di_campioni_sposta_il_segnale() {
    let n = 4000;
    let imp = impulse(n, 1.0);
    // Unità 0 = campioni, Link L&R disattivato, ritardo L 100, R 200.
    let out = run_l(
        audiofx::K_SAMPLE_DELAY,
        &[(0, 0.0), (1, 0.0), (2, 100.0), (3, 200.0)],
        &imp,
    );
    let (i, a) = argmax(&out, 0, n);
    assert_eq!(i, 100, "ritardo errato: campione {i}");
    assert!((a - 1.0).abs() < 1e-3, "ampiezza eco {a:.3}");
}

#[test]
fn tape_delay_produce_un_eco_al_tempo_giusto() {
    let n = (1.2 * SR) as usize;
    let imp = impulse(n, 1.0);
    let out = run_l(
        audiofx::K_TAPE_DELAY,
        &[(0, 0.0), (2, 500.0), (14, 0.0), (16, 0.0), (17, 100.0)],
        &imp,
    );
    let d = (0.5 * SR) as usize;
    let (i, a) = argmax(&out, 0, n);
    assert!(
        (i as i64 - d as i64).abs() < 240,
        "eco a {:.1} ms invece di 500 ms",
        i as f32 / SR * 1000.0
    );
    assert!(a > 0.5, "eco troppo debole: {a:.3}");
}

#[test]
fn ritardo_stereo_sposta_i_due_canali() {
    // I tempi del Ritardo stereo sono in millisecondi.
    let n = 24000;
    let imp = impulse(n, 1.0);
    let (l, r) = run(
        audiofx::K_STEREO_DELAY,
        &[(1, 0.0), (2, 1.0), (6, 20.0), (7, 40.0), (14, 0.0), (15, 0.0)],
        &imp,
    );
    // 20 ms = 960 campioni, 40 ms = 1920 campioni.
    let (il, al) = argmax(&l, 200, n);
    let (ir, ar) = argmax(&r, 200, n);
    assert!((il as i64 - 960).abs() < 24, "ritardo L {il} campioni");
    assert!((ir as i64 - 1920).abs() < 24, "ritardo R {ir} campioni");
    assert!(al > 0.9 && ar > 0.9, "eco debole L {al:.3} R {ar:.3}");
}

#[test]
fn echo_produce_un_eco() {
    // L'Echo è sempre sincronizzato al tempo: a 120 BPM una nota produce un eco
    // misurabile. Si controlla che ci sia energia oltre il dry.
    let n = (2.0 * SR) as usize;
    let imp = impulse(n, 1.0);
    let out = run_l(
        audiofx::K_ECHO,
        &[(0, 12.0), (1, 0.0), (3, 0.0), (4, 100.0)],
        &imp,
    );
    let dopo = rms(&out[SR as usize / 2..]);
    assert!(dopo > 1e-3, "l'Echo non produce eco (rms {dopo:.5})");
}

#[test]
fn delay_designer_produce_i_tap() {
    let n = (1.5 * SR) as usize;
    let imp = impulse(n, 1.0);
    let out = run_l(audiofx::K_DELAY_DESIGNER, &[(6, 0.0), (7, 100.0)], &imp);
    let dopo = rms(&out[SR as usize / 4..]);
    assert!(dopo > 1e-3, "il Delay Designer non produce tap (rms {dopo:.5})");
}

// ── Fase 23: riverberi ─────────────────────────────────────────────────────

/// Energia di un intervallo.
fn energy(v: &[f32], a: usize, b: usize) -> f32 {
    v[a..b.min(v.len())].iter().map(|x| x * x).sum::<f32>().sqrt()
}

#[test]
fn i_cinque_riverberi_hanno_una_coda_decrescente() {
    let n = (1.0 * SR) as usize;
    let imp = impulse(n, 1.0);
    for k in [
        audiofx::K_CHROMAVERB,
        audiofx::K_ENVERB,
        audiofx::K_QUANTEC,
        audiofx::K_SILVERVERB,
        audiofx::K_SPACE_DESIGNER,
    ] {
        let out = run_l(k, &solo_wet(k), &imp);
        let e1 = energy(&out, 0, 4800); // 0–0,1 s
        let e2 = energy(&out, 4800, 14400); // 0,1–0,3 s
        let e3 = energy(&out, 14400, 28800); // 0,3–0,6 s
        let label = AudioFx::label_of(k);
        assert!(out.iter().all(|v| v.is_finite()), "{label}: campioni non finiti");
        assert!(e1 > 1e-3, "{label}: nessuna coda iniziale ({e1:.5})");
        assert!(e2 > 1e-5, "{label}: coda troncata dopo 0,1 s ({e2:.6})");
        assert!(e2 <= e1 * 1.5, "{label}: coda che cresce ({e1:.4} → {e2:.4})");
        assert!(e3 <= e2 * 1.5, "{label}: coda che cresce ({e2:.4} → {e3:.4})");
        assert!(e1 < 30.0, "{label}: livello esploso ({e1:.3})");
    }
}

#[test]
fn space_designer_la_lunghezza_allunga_la_coda() {
    let n = (2.0 * SR) as usize;
    let imp = impulse(n, 1.0);
    let corta = run_l(
        audiofx::K_SPACE_DESIGNER,
        &solo_wet(audiofx::K_SPACE_DESIGNER)
            .into_iter()
            .chain([(7, 0.2)]) // Lunghezza 0,2 s
            .collect::<Vec<_>>(),
        &imp,
    );
    let lunga = run_l(
        audiofx::K_SPACE_DESIGNER,
        &solo_wet(audiofx::K_SPACE_DESIGNER)
            .into_iter()
            .chain([(7, 5.0)]) // Lunghezza 5 s
            .collect::<Vec<_>>(),
        &imp,
    );
    let tardi = |v: &[f32]| energy(v, SR as usize, (1.5 * SR) as usize);
    assert!(
        tardi(&lunga) > tardi(&corta) * 5.0 + 1e-5,
        "la lunghezza non allunga la coda: corta {:.6}, lunga {:.6}",
        tardi(&corta),
        tardi(&lunga)
    );
}

// ── Fase 23: modulazione ───────────────────────────────────────────────────

#[test]
fn tremolo_modula_l_ampiezza() {
    let n = (1.0 * SR) as usize;
    let s = sine(n, 440.0, 0.5);
    // Sync off, 5 Hz, profondità 100 %, uscita 100 % wet.
    let out = run_l(
        audiofx::K_TREMOLO,
        &[(0, 0.0), (1, 5.0), (2, 100.0)],
        &s,
    );
    // Inviluppo a finestre di 20 ms: deve variare molto.
    let w = 960;
    let mut mn = f32::MAX;
    let mut mx = 0.0f32;
    for st in (n / 2..n - w).step_by(w) {
        let e = rms(&out[st..st + w]);
        mn = mn.min(e);
        mx = mx.max(e);
    }
    assert!(mn < 0.03, "minimo dell'inviluppo troppo alto: {mn:.3}");
    assert!(mx > 0.2, "massimo dell'inviluppo troppo basso: {mx:.3}");
}

#[test]
fn spreader_allarga_il_campo_stereo() {
    let n = (1.0 * SR) as usize;
    let s = noise(n, 0.3);
    let (l, r) = run(
        audiofx::K_SPREADER,
        &[(0, 0.5), (1, 100.0), (2, 0.0), (3, 100.0)],
        &s,
    );
    let c = corr(&l[n / 2..], &r[n / 2..]);
    assert!(c < 0.75, "lo Spreader non allarga il campo: corr {c:.2}");
    assert!(rms(&l[n / 2..]) > 0.05, "lo Spreader azzera il segnale");
}

#[test]
fn modulanti_trasformano_il_segnale() {
    // Chorus, Ensemble, Flanger, Microphaser, Phaser, ModDelay, Rotor,
    // Scanner, Ringshifter: ciascuno deve cambiare il segnale e restare stabile.
    let n = (1.0 * SR) as usize;
    let s = noise(n, 0.3);
    let tests: &[(u8, &str)] = &[
        (audiofx::K_CHORUS, "Chorus"),
        (audiofx::K_ENSEMBLE, "Ensemble"),
        (audiofx::K_FLANGER, "Flanger"),
        (audiofx::K_MICROPHASER, "Microphaser"),
        (audiofx::K_MODULATION_DELAY, "Modulation Delay"),
        (audiofx::K_PHASER, "Phaser"),
        (audiofx::K_RINGSHIFTER, "Ringshifter"),
        (audiofx::K_ROTOR_CABINET, "Rotor Cabinet"),
        (audiofx::K_SCANNER_VIBRATO, "Scanner Vibrato"),
    ];
    for (k, label) in tests {
        let out = run_l(*k, &solo_wet(*k), &s);
        assert!(out.iter().all(|v| v.is_finite()), "{label}: campioni non finiti");
        let a = &out[n / 2..];
        let b = &s[n / 2..];
        let c = corr(a, b);
        assert!(rms(a) > 0.02, "{label}: uscita quasi muta (rms {:.4})", rms(a));
        assert!(peak(a) < 5.0, "{label}: livello esploso (picco {:.2})", peak(a));
        assert!(c < 0.995, "{label}: il segnale non viene trasformato (corr {c:.3})");
    }
}

#[test]
fn ringshifter_produce_nuove_frequenze() {
    let n = 24000;
    let s = sine(n, 1000.0, 0.5);
    // Frequenza 200 Hz, dry/wet 100 %.
    let out = run_l(
        audiofx::K_RINGSHIFTER,
        &[(0, 0.0), (1, 200.0), (19, 100.0)],
        &s,
    );
    let tail = &out[n / 2..];
    let nuovo = goertzel(tail, 1200.0).max(goertzel(tail, 800.0));
    let orig = goertzel(tail, 1000.0);
    assert!(
        nuovo > 0.02 && nuovo > orig,
        "il Ringshifter non crea bande laterali (orig {orig:.4}, nuovo {nuovo:.4})"
    );
}

#[test]
fn ringshifter_side_chain_usa_il_segnale_esterno() {
    let n = 24000;
    let s = sine(n, 1000.0, 0.5);
    let key = sine(n, 300.0, 0.8);
    // Modalità 3 (Side Chain Ring Mod), Dry/Wet 100 %.
    let out = run_key(audiofx::K_RINGSHIFTER, &[(0, 3.0), (19, 100.0)], &s, &key);
    let tail = &out[n / 2..];
    // 1000 ± 300 Hz: il modulatore è la chiave, non l'oscillatore interno.
    let somma = goertzel(tail, 1300.0);
    let diff = goertzel(tail, 700.0);
    let orig = goertzel(tail, 1000.0);
    assert!(
        somma > 0.02 && diff > 0.02 && somma.max(diff) > orig,
        "la modalità Side Chain non usa la chiave (700 {diff:.4}, 1300 {somma:.4}, 1000 {orig:.4})"
    );
}

#[test]
fn match_eq_profilo_appreso_salvato_nel_progetto() {
    // Il profilo appreso deve sopravvivere alla serializzazione del progetto.
    let mut f = AudioFx::default_of(audiofx::K_MATCH_EQ);
    if let AudioFx::MatchEq { learn_src, learn_ref, .. } = &mut f {
        *learn_src = [-30.0, -20.0, -10.0, 0.0, 3.0, 6.0, 9.0, 12.0];
        *learn_ref = [-12.0, -6.0, 0.0, 6.0, 12.0, 18.0, 24.0, 30.0];
    }
    let json = serde_json::to_string(&f).unwrap();
    let back: AudioFx = serde_json::from_str(&json).unwrap();
    let (src, rfr) = match &back {
        AudioFx::MatchEq { learn_src, learn_ref, .. } => (*learn_src, *learn_ref),
        _ => panic!("tipo errato"),
    };
    assert_eq!(src[7], 12.0, "profilo sorgente non salvato");
    assert_eq!(rfr[0], -12.0, "profilo riferimento non salvato");

    // Alla riapertura il profilo viene ricaricato nel misuratore dell'effetto.
    let mut fx = FxEffState::default();
    let mut l = sine(BLOCK * 2, 1000.0, 0.2);
    let mut r = l.clone();
    fx.process(9, &mut l[..BLOCK], &mut r[..BLOCK], SR, std::slice::from_ref(&back));
    let (s2, _) = audiofx::fx_learn(9, 0);
    assert!((s2[7] - 12.0).abs() < 0.01, "profilo non ripristinato all'avvio ({:.2})", s2[7]);
}

// ── Fase 23: intonazione ───────────────────────────────────────────────────

#[test]
fn traspositore_intonazione_precisa() {
    let n = (1.0 * SR) as usize;
    let s = sine(n, 220.0, 0.5);
    for semi in [12.0f32, 7.0, -12.0, 5.0, -7.0] {
        let out = run_l(audiofx::K_PITCH_SHIFTER, &[(0, semi), (2, 100.0)], &s);
        let tail = &out[n / 2..];
        let atteso = 220.0 * 2.0f32.powf(semi / 12.0);
        let hz = peak_hz(tail, atteso * 0.7, atteso * 1.4);
        let err = (hz / atteso - 1.0).abs();
        assert!(
            err < 0.01,
            "semi {semi}: atteso {atteso:.1} Hz, misurato {hz:.1} Hz (errore {:.2} %)",
            err * 100.0
        );
        assert!(rms(tail) > 0.3, "semi {semi}: livello basso ({:.3})", rms(tail));
    }
}

#[test]
fn traspositore_a_zero_semitoni_e_trasparente() {
    let n = 8192;
    let s = sine(n, 300.0, 0.5);
    let out = run_l(
        audiofx::K_PITCH_SHIFTER,
        &[(0, 0.0), (1, 0.0), (2, 100.0)],
        &s,
    );
    for i in 200..n {
        assert!(
            (out[i] - s[i]).abs() < 1e-3,
            "a zero semitoni il segnale cambia al campione {i}"
        );
    }
}

#[test]
fn correzione_intonazione_porta_438_a_440() {
    let n = (1.0 * SR) as usize;
    let s = sine(n, 438.0, 0.5);
    // Scala cromatica, tolleranza 0, accordatura globale.
    let out = run_l(audiofx::K_PITCH_CORRECTION, &[(1, 0.0), (5, 0.0), (6, 1.0)], &s);
    let tail = &out[n / 2..];
    let hz = peak_hz(tail, 425.0, 455.0);
    assert!((hz - 440.0).abs() < 2.0, "438 Hz corretto a {hz:.1} Hz");
    assert!(goertzel(tail, 440.0) > goertzel(tail, 438.0) * 4.0);
}

#[test]
fn correzione_intonazione_e_trasparente_in_bypass() {
    let n = 4096;
    let s = sine(n, 300.0, 0.5);
    let out = run_l(audiofx::K_PITCH_CORRECTION, &[(9, 1.0)], &s);
    for i in 0..n {
        assert!((out[i] - s[i]).abs() < 1e-4, "bypass non trasparente in {i}");
    }
}

#[test]
fn trasformatore_vocale_trasporta() {
    let n = (1.0 * SR) as usize;
    let s = sine(n, 220.0, 0.5);
    for semi in [12.0f32, -12.0, 7.0] {
        let out = run_l(
            audiofx::K_VOCAL_TRANSFORMER,
            &[(0, semi), (4, 100.0), (6, 0.0)],
            &s,
        );
        let tail = &out[n / 2..];
        let atteso = 220.0 * 2.0f32.powf(semi / 12.0);
        let hz = peak_hz(tail, atteso * 0.7, atteso * 1.4);
        assert!(
            (hz / atteso - 1.0).abs() < 0.02,
            "semi {semi}: atteso {atteso:.1} Hz, misurato {hz:.1} Hz"
        );
    }
}

#[test]
fn trasformatore_vocale_neutro_e_trasparente() {
    let n = 8192;
    let s = sine(n, 300.0, 0.5);
    let out = run_l(
        audiofx::K_VOCAL_TRANSFORMER,
        &[(0, 0.0), (4, 100.0), (5, 0.0), (6, 0.0)],
        &s,
    );
    for i in 0..n {
        assert!(
            (out[i] - s[i]).abs() < 1e-3,
            "a parametri neutri il segnale cambia al campione {i}"
        );
    }
}

// ── Stabilità generale ─────────────────────────────────────────────────────

#[test]
fn tutti_gli_effetti_sono_finiti_e_stabili() {
    let n = 48000;
    let s = noise(n, 0.3);
    let (silence, _) = (vec![0.0f32; 64], ());
    for k in 0..audiofx::KINDS {
        let (l, r) = run(k, &[], &s);
        let label = AudioFx::label_of(k);
        assert!(
            l.iter().chain(r.iter()).all(|v| v.is_finite()),
            "{label}: campioni non finiti"
        );
        assert!(peak(&l) < 20.0, "{label}: picco eccessivo {:.2}", peak(&l));
        // Anche con ingresso nullo non devono comparire NaN/inf.
        let (l0, r0) = run(k, &[], &silence);
        assert!(
            l0.iter().chain(r0.iter()).all(|v| v.is_finite()),
            "{label}: non finiti con ingresso nullo"
        );
    }
}

// -- Space Designer: IR salvata nel progetto ---------------------------------

/// Costruisce Space Designer in modalita' Sampled con i campioni della IR
/// gia' nel progetto e un percorso che non esiste piu'.
fn space_salvato(ir: &[f32]) -> AudioFx {
    AudioFx::SpaceDesigner {
        enabled: true,
        mode: 0,
        quality: 2,
        ir_offset: 0.0,
        reverse: false,
        input: 0.0,
        predelay_sync: false,
        predelay: 0.0,
        length: 2.0,
        size: 100.0,
        refl_shape: 50.0,
        xover: 1000.0,
        lo_spread: 100.0,
        hi_spread: 100.0,
        volume_comp: 50.0,
        latency_comp: false,
        dry: 0.0,
        wet: 100.0,
        ir_path: "C:\\cartella_inesistente\\ir.wav".to_string(),
        ir_type: 1,
        ir_l: ir.to_vec(),
        ir_r: ir.to_vec(),
        ir_lr: Vec::new(),
        ir_rl: Vec::new(),
        ir_sr: 0,
    }
}

#[test]
fn space_designer_ir_salvata_nel_progetto() {
    const LAT: usize = 32; // latenza del convolutore a partizioni di 32
    let n = 4096;
    let mut ir = vec![0.0f32; 512];
    ir[0] = 1.0;
    let inp = impulse(n, 1.0);
    let out = run_fx(&space_salvato(&ir), &inp);
    // Se il percorso mancante facesse scattare la IR sintetizzata, l'uscita
    // sarebbe una coda diffusa di due secondi; con i campioni salvati e' un
    // singolo impulso ritardato.
    let p = peak(&out);
    assert!(p > 0.3, "IR salvata ignorata: uscita quasi muta ({p:.3})");
    let pos = out
        .iter()
        .position(|v| v.abs() > p * 0.5)
        .expect("nessun impulso in uscita");
    assert!(
        pos.abs_diff(LAT) <= 2,
        "impulso a {pos}, atteso circa {LAT}"
    );
    // Nessuna coda oltre la lunghezza della IR salvata.
    let coda = peak(&out[LAT + ir.len() + 64..]);
    assert!(coda < 0.01, "coda sintetica residua: {coda:.4}");
    // Prima della latenza il wet deve essere ancora nullo.
    assert!(peak(&out[..LAT]) < 1e-3, "uscita prima della latenza");
}

#[test]
fn space_designer_ir_salvata_determina_la_risposta() {
    const LAT: usize = 32;
    let n = 4096;
    let mut ir = vec![0.0f32; 512];
    ir[100] = 1.0; // ritardo interno di 100 campioni
    let out = run_fx(&space_salvato(&ir), &impulse(n, 1.0));
    let p = peak(&out);
    assert!(p > 0.3, "IR salvata ignorata ({p:.3})");
    let pos = out
        .iter()
        .position(|v| v.abs() > p * 0.5)
        .expect("nessun impulso in uscita");
    assert!(
        pos.abs_diff(LAT + 100) <= 2,
        "impulso a {pos}, atteso circa {}",
        LAT + 100
    );
}
