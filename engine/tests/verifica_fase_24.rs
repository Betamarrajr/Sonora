//! Verifica funzionale delle distorsioni e degli effetti specializzati (Fase 24).
//!
//! Come per le Fasi 22 e 23, ogni effetto viene elaborato a blocchi di 128
//! campioni (come il motore audio reale) e l'uscita viene *misurata*: livelli,
//! contenuto armonico (Goertzel), quantizzazione e ritardi. Non basta che la
//! finestra si apra.

use engine::audiofx::{self, AudioFx, FxEffState};

const SR: f32 = 48000.0;
const BLOCK: usize = 128;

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
            ((s >> 8) as f32 / 8_388_608.0 - 1.0) * amp
        })
        .collect()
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

fn run_l(kind: u8, params: &[(u8, f32)], input: &[f32]) -> Vec<f32> {
    run(kind, params, input).0
}

/// Processa con segnale chiave sidechain (usato dal Ducker).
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

/// Processa ingressi L/R distinti a blocchi di `BLOCK` campioni.
fn run_stereo(
    kind: u8,
    params: &[(u8, f32)],
    l: &[f32],
    r: &[f32],
) -> (Vec<f32>, Vec<f32>) {
    let mut fx = FxEffState::default();
    let f = make(kind, params);
    let mut lo = l.to_vec();
    let mut ro = r.to_vec();
    let n = l.len().min(r.len());
    let mut pos = 0;
    while pos < n {
        let end = (pos + BLOCK).min(n);
        fx.process(0, &mut lo[pos..end], &mut ro[pos..end], SR, std::slice::from_ref(&f));
        pos = end;
    }
    (lo, ro)
}

/// Processa un effetto già configurato (per le prove che impostano campi
/// che non sono parametri automatizzabili, come i singoli slot della Pedaliera).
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

// ── Bitcrusher ──────────────────────────────────────────────────────────────

#[test]
fn bitcrusher_quantizza_i_livelli() {
    let n = 24000;
    let s = sine(n, 200.0, 0.9);
    // Modo Clip, 2 bit, nessun downsampling, mix 100 %, clip 0 dB.
    let out = run_l(
        audiofx::K_BITCRUSHER,
        &[(0, 1.0), (2, 2.0), (3, 1.0), (4, 100.0), (5, 0.0)],
        &s,
    );
    let tail = &out[n / 2..];
    let mut livelli: Vec<i32> = tail.iter().map(|v| (v * 1000.0).round() as i32).collect();
    livelli.sort_unstable();
    livelli.dedup();
    // 2 bit con passo 2/3 danno al più 3 livelli utili.
    assert!(livelli.len() <= 3, "livelli distinti inattesi: {livelli:?}");
    assert!(
        tail.iter().zip(&s[n / 2..]).any(|(a, b)| (a - b).abs() > 0.05),
        "il Bitcrusher non altera il segnale"
    );
}

#[test]
fn bitcrusher_a_piena_risoluzione_e_trasparente() {
    let n = 8192;
    let s = sine(n, 300.0, 0.8);
    let out = run_l(
        audiofx::K_BITCRUSHER,
        &[(0, 1.0), (2, 24.0), (3, 1.0), (4, 100.0), (5, 0.0)],
        &s,
    );
    for i in 0..n {
        assert!(
            (out[i] - s[i]).abs() < 1e-4,
            "a 24 bit il segnale cambia al campione {i}"
        );
    }
}

// ── ChromaGlow ──────────────────────────────────────────────────────────────

#[test]
fn chromaglow_aggiunge_armoniche() {
    let n = 24000;
    let s = sine(n, 300.0, 0.7);
    // Tubo retrò, stile Clean, drive massimo, mix 100 %.
    let out = run_l(
        audiofx::K_CHROMAGLOW,
        &[(0, 0.0), (1, 0.0), (2, 24.0), (7, 100.0)],
        &s,
    );
    let tail = &out[n / 2..];
    let h1 = goertzel(tail, 300.0);
    let h3 = goertzel(tail, 900.0);
    let clean = goertzel(&s[n / 2..], 900.0);
    assert!(h3 > 0.05, "nessuna terza armonica ({h3:.4})");
    assert!(
        h3 > clean * 5.0 + 0.02,
        "il ChromaGlow non armonizza (pulito {clean:.4}, dist. {h3:.4})"
    );
    assert!(h1 > 0.05, "fondamentale sparita ({h1:.4})");
}

// ── Clip Distortion ─────────────────────────────────────────────────────────

#[test]
fn clip_distortion_limita_e_armonizza() {
    let n = 24000;
    let s = sine(n, 300.0, 0.8);
    let out = run_l(
        audiofx::K_CLIP_DISTORTION,
        &[(0, 12.0), (1, 100.0), (4, 20000.0), (5, 100.0), (8, 20000.0)],
        &s,
    );
    let tail = &out[n / 2..];
    assert!(peak(tail) < 1.1, "il clip non limita: picco {:.3}", peak(tail));
    assert!(peak(tail) > 0.4, "livello troppo basso: picco {:.3}", peak(tail));
    let h3 = goertzel(tail, 900.0);
    assert!(h3 > 0.05, "nessuna terza armonica ({h3:.4})");
}

// ── Distortion / Overdrive ──────────────────────────────────────────────────

/// Rapporto d'armoniche (3ª + 5ª) / fondamentale a 300 Hz.
fn thd(kind: u8, params: &[(u8, f32)], n: usize) -> f32 {
    let s = sine(n, 300.0, 0.8);
    let out = run_l(kind, params, &s);
    let tail = &out[n / 2..];
    let h1 = goertzel(tail, 300.0).max(1e-6);
    (goertzel(tail, 900.0) + goertzel(tail, 1500.0)) / h1
}

#[test]
fn distortion_aumenta_le_armoniche_col_drive() {
    let n = 24000;
    let basso = thd(audiofx::K_DISTORTION, &[(0, 0.0), (1, 20000.0)], n);
    let alto = thd(audiofx::K_DISTORTION, &[(0, 100.0), (1, 20000.0)], n);
    assert!(alto > basso * 1.2 + 0.02, "drive ininfluente: {basso:.3} → {alto:.3}");
    assert!(alto > 0.1, "distorsione debole: THD {alto:.3}");
}

#[test]
fn overdrive_aumenta_le_armoniche_col_drive() {
    let n = 24000;
    let basso = thd(audiofx::K_OVERDRIVE, &[(0, 0.0), (1, 20000.0)], n);
    let alto = thd(audiofx::K_OVERDRIVE, &[(0, 100.0), (1, 20000.0)], n);
    assert!(alto > basso * 1.2 + 0.02, "drive ininfluente: {basso:.3} → {alto:.3}");
}

#[test]
fn distortion_e_overdrive_hanno_curve_diverse() {
    let n = 24000;
    let s = sine(n, 300.0, 0.8);
    let d = run_l(audiofx::K_DISTORTION, &[(0, 60.0)], &s);
    let o = run_l(audiofx::K_OVERDRIVE, &[(0, 60.0)], &s);
    let diff = rms(&d[n / 2..].iter().zip(&o[n / 2..]).map(|(a, b)| a - b).collect::<Vec<_>>());
    assert!(diff > 0.01, "Distortion e Overdrive identici (diff {diff:.4})");
}

// ── Distortion II ───────────────────────────────────────────────────────────

#[test]
fn distorsione_ii_i_tipi_differiscono() {
    let n = 24000;
    let s = sine(n, 300.0, 0.8);
    let mut out = Vec::new();
    for t in 0..5u8 {
        let o = run_l(audiofx::K_DISTORTION_II, &[(1, 80.0), (3, t as f32), (5, 100.0)], &s);
        let tail = &o[n / 2..];
        assert!(tail.iter().all(|v| v.is_finite()), "tipo {t}: campioni non finiti");
        assert!(rms(tail) > 0.05, "tipo {t}: nessun segnale");
        out.push(o);
    }
    // Ogni tipo deve dare una curva diversa.
    for a in 0..5 {
        for b in (a + 1)..5 {
            let diff = rms(
                &out[a][n / 2..]
                    .iter()
                    .zip(&out[b][n / 2..])
                    .map(|(x, y)| x - y)
                    .collect::<Vec<_>>(),
            );
            assert!(diff > 0.002, "tipi {a} e {b} identici (diff {diff:.4})");
        }
    }
    // Nasty (2) raddrizza il segnale: seconda armonica molto maggiore di Growl (0).
    let h2 = |k: usize| goertzel(&out[k][n / 2..], 600.0);
    assert!(h2(2) > h2(0) * 3.0 + 0.01, "Nasty non raddrizza: {:.4} vs {:.4}", h2(2), h2(0));
}

// ── Phase Distortion ────────────────────────────────────────────────────────

#[test]
fn distorsione_di_fase_ritarda_e_inverte() {
    let n = 8192;
    let s = sine(n, 300.0, 0.5);
    // Intensity 0 e ritardo 0 → ritardo di un campione.
    let out = run_l(
        audiofx::K_PHASE_DISTORTION,
        &[(3, 0.0), (5, 0.0), (6, 100.0)],
        &s,
    );
    let c = corr(&out[1..], &s[..n - 1]);
    assert!(c > 0.98, "il ritardo non è pulito (corr {c:.3})");
    // Phase Reverse (manuale): non inverte la polarità ma riduce il ritardo del canale
    // destro dove il sinistro cresce; con Intensity 0 il canale sinistro resta un ritardo pulito.
    let inv = run_l(
        audiofx::K_PHASE_DISTORTION,
        &[(3, 0.0), (4, 1.0), (5, 0.0), (6, 100.0)],
        &s,
    );
    let ci = corr(&inv[1..], &s[..n - 1]);
    assert!(ci > 0.98, "Phase Reverse non deve invertire la polarità (corr {ci:.3})");
}

// ── Exciter ─────────────────────────────────────────────────────────────────

#[test]
fn exciter_genera_armoniche() {
    let n = 24000;
    let s = sine(n, 300.0, 0.5);
    // Dry spento, armoniche 100 %, soglia 200 Hz.
    let out = run_l(
        audiofx::K_EXCITER,
        &[(0, 200.0), (1, 0.0), (2, 100.0), (3, 1.0)],
        &s,
    );
    let tail = &out[n / 2..];
    assert!(rms(tail) > 0.05, "l'Exciter non produce segnale ({:.4})", rms(tail));
    assert!(goertzel(tail, 900.0) > 0.02, "nessuna armonica generata");
    // Armoniche a zero con dry spento → silenzio.
    let zero = run_l(
        audiofx::K_EXCITER,
        &[(0, 200.0), (1, 0.0), (2, 0.0), (3, 1.0)],
        &s,
    );
    assert!(rms(&zero[n / 2..]) < 1e-3, "armoniche a zero ma non silenzioso");
}

// ── SubBass ─────────────────────────────────────────────────────────────────

#[test]
fn subbass_genera_la_sotto_ottava() {
    let n = 48000;
    let s = sine(n, 100.0, 0.5);
    // Ratio 2 = un'ottava sotto (manuale): 100 Hz → 50 Hz. Banda alta centrata a 100 Hz.
    let out = run_l(audiofx::K_SUBBASS, &[(0, 2.0), (1, 100.0), (3, 100.0), (7, 0.0), (8, 100.0)], &s);
    let tail = &out[n / 2..];
    let sub = goertzel(tail, 50.0);
    assert!(sub > 0.1, "nessuna sotto-ottava a 50 Hz ({sub:.4})");
    assert!(goertzel(tail, 33.3) < sub * 0.3, "sub non alla frequenza attesa");
    // Ratio 3 → 33,3 Hz (trasposizione come rapporto della frequenza originale).
    let out3 = run_l(audiofx::K_SUBBASS, &[(0, 3.0), (1, 100.0), (3, 100.0), (7, 0.0), (8, 100.0)], &s);
    let t3 = &out3[n / 2..];
    assert!(goertzel(t3, 33.33) > goertzel(t3, 50.0) * 3.0, "Ratio 3 non trasporta a f/3");
    // Freq Mix a 0 = solo banda bassa (centrata a 40 Hz, lontana dal segnale) → quasi silenzio.
    let solo_basso = run_l(audiofx::K_SUBBASS, &[(0, 2.0), (1, 100.0), (3, 0.0), (5, 40.0), (6, 0.3), (7, 0.0), (8, 100.0)], &s);
    assert!(rms(&solo_basso[n / 2..]) < rms(tail) * 0.3, "Freq Mix senza effetto");
}

// ── AutoFilter ──────────────────────────────────────────────────────────────

/// AutoFilter: passa-basso lascia i bassi e taglia gli alti.
#[test]
fn autofilter_passa_basso_taglia_gli_alti() {
    let n = 24000;
    // Cutoff 200 Hz, tipo LP (0), risonanza bassa, dry 0 %.
    let basso = run_l(
        audiofx::K_AUTO_FILTER,
        &[(0, 1.0), (1, 200.0), (2, 5.0), (3, 0.0), (28, 0.0)],
        &sine(n, 100.0, 0.5),
    );
    let alto = run_l(
        audiofx::K_AUTO_FILTER,
        &[(0, 1.0), (1, 200.0), (2, 5.0), (3, 0.0), (28, 0.0)],
        &sine(n, 4000.0, 0.5),
    );
    let rb = rms(&basso[n / 2..]) / rms(&sine(n, 100.0, 0.5)[n / 2..]);
    let ra = rms(&alto[n / 2..]) / rms(&sine(n, 4000.0, 0.5)[n / 2..]);
    assert!(rb > 0.7, "il passa-basso taglia i bassi (×{rb:.3})");
    assert!(ra < 0.2, "il passa-basso non taglia gli alti (×{ra:.3})");
}

/// AutoFilter: passa-alto fa l'opposto.
#[test]
fn autofilter_passa_alto_lascia_gli_alti() {
    let n = 24000;
    // Cutoff 4000 Hz, tipo HP (2), dry 0 %.
    let basso = run_l(
        audiofx::K_AUTO_FILTER,
        &[(0, 1.0), (1, 4000.0), (2, 5.0), (3, 2.0), (28, 0.0)],
        &sine(n, 200.0, 0.5),
    );
    let alto = run_l(
        audiofx::K_AUTO_FILTER,
        &[(0, 1.0), (1, 4000.0), (2, 5.0), (3, 2.0), (28, 0.0)],
        &sine(n, 10000.0, 0.5),
    );
    let rb = rms(&basso[n / 2..]) / rms(&sine(n, 200.0, 0.5)[n / 2..]);
    let ra = rms(&alto[n / 2..]) / rms(&sine(n, 10000.0, 0.5)[n / 2..]);
    assert!(rb < 0.15, "il passa-alto non taglia i bassi (×{rb:.3})");
    assert!(ra > 0.7, "il passa-alto taglia gli alti (×{ra:.3})");
}

/// AutoFilter: la pendenza a 24 dB attenua più di quella a 6 dB.
#[test]
fn autofilter_la_pendenza_aumenta_il_taglio() {
    let n = 24000;
    let s = sine(n, 4000.0, 0.5);
    let p6 = run_l(
        audiofx::K_AUTO_FILTER,
        &[(0, 1.0), (1, 300.0), (2, 5.0), (3, 0.0), (4, 0.0), (28, 0.0)],
        &s,
    );
    let p24 = run_l(
        audiofx::K_AUTO_FILTER,
        &[(0, 1.0), (1, 300.0), (2, 5.0), (3, 0.0), (4, 3.0), (28, 0.0)],
        &s,
    );
    let r6 = rms(&p6[n / 2..]);
    let r24 = rms(&p24[n / 2..]);
    assert!(r24 < r6 * 0.6, "24 dB non attenua più di 6 dB ({r24:.4} vs {r6:.4})");
}

// ── Fuzz-Wah ────────────────────────────────────────────────────────────────

#[test]
fn fuzz_wah_il_fuzz_aggiunge_armoniche() {
    let n = 24000;
    let s = sine(n, 300.0, 0.5);
    // Compressore off, fuzz on al massimo, wah off.
    let out = run_l(
        audiofx::K_FUZZ_WAH,
        &[(0, 0.0), (2, 1.0), (3, 100.0), (4, 50.0), (5, 0.0)],
        &s,
    );
    let tail = &out[n / 2..];
    let h3 = goertzel(tail, 900.0);
    let clean = goertzel(&s[n / 2..], 900.0);
    assert!(h3 > 0.05, "il fuzz non genera armoniche ({h3:.4})");
    assert!(h3 > clean * 5.0 + 0.02, "il fuzz non distorce (pulito {clean:.4})");
    // Fuzz a zero, segnale lasciato passare.
    let off = run_l(
        audiofx::K_FUZZ_WAH,
        &[(0, 0.0), (2, 0.0), (5, 0.0), (7, 0.0)],
        &s,
    );
    assert!(corr(&off[n / 2..], &s[n / 2..]) > 0.99, "con fuzz e wah spenti il segnale cambia");
}

#[test]
fn fuzz_wah_il_wah_modula_il_tono() {
    let n = 48000;
    // Onda quadra: alterna passaggi forti e deboli per muovere l'inviluppo del wah.
    let s: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / SR;
            let env = if (t * 4.0) as i32 % 2 == 0 { 0.9 } else { 0.05 };
            (std::f32::consts::TAU * 300.0 * t).sin() * env
        })
        .collect();
    // Fuzz off, wah on, profondità massima.
    let out = run_l(
        audiofx::K_FUZZ_WAH,
        &[(0, 0.0), (2, 0.0), (5, 1.0), (10, 100.0), (7, 0.0)],
        &s,
    );
    // Il wah colora il segnale: l'uscita non è più una semplice copia.
    let c = corr(&out[n / 2..], &s[n / 2..]);
    assert!(c < 0.98, "il wah non colora il segnale (corr {c:.4})");
}

// ── Spectral Gate ───────────────────────────────────────────────────────────

#[test]
fn spectral_gate_apre_solo_sopra_soglia() {
    let n = 24000;
    let s = sine(n, 1000.0, 0.5);
    // Soglia alta, sub energy 0 → il gate resta chiuso.
    let chiuso = run_l(
        audiofx::K_SPECTRAL_GATE,
        &[(0, 0.9), (4, 1000.0), (5, 2000.0), (8, 0.0), (7, 100.0)],
        &s,
    );
    // Soglia a zero, super energy 100 → il gate lascia passare la banda.
    let aperto = run_l(
        audiofx::K_SPECTRAL_GATE,
        &[(0, 0.0), (4, 1000.0), (5, 2000.0), (8, 0.0), (7, 100.0)],
        &s,
    );
    assert!(rms(&chiuso[n / 2..]) < 1e-2, "gate chiuso ma passano campioni ({:.4})", rms(&chiuso[n / 2..]));
    assert!(rms(&aperto[n / 2..]) > 0.05, "gate aperto ma non passa nulla ({:.4})", rms(&aperto[n / 2..]));
}

// ── EVOC 20 Filterbank ──────────────────────────────────────────────────────

#[test]
fn evoc_filterbank_il_fade_ab_seleziona_i_banchi() {
    let n = 24000;
    let s = sine(n, 700.0, 0.4);
    // Solo banco A (Fade AB = 0): il segnale passa.
    let a = run_l(
        audiofx::K_EVOC_FILTERBANK,
        &[(2, 6.0), (10, 0.0), (11, 100.0)],
        &s,
    );
    // Solo banco B, con tutti i livelli B a zero: silenzio.
    let mut p: Vec<(u8, f32)> = vec![(2, 6.0), (10, 100.0)];
    for i in 31..=50u8 {
        p.push((i, 0.0));
    }
    let b = run_l(audiofx::K_EVOC_FILTERBANK, &p, &s);
    assert!(rms(&a[n / 2..]) > 0.02, "il banco A non produce segnale");
    assert!(rms(&b[n / 2..]) < 1e-3, "il banco B vuoto non è silenzioso");
}

#[test]
fn evoc_filterbank_sposta_i_formanti() {
    let n = 24000;
    let s = noise(n, 0.4);
    let base = run_l(audiofx::K_EVOC_FILTERBANK, &[(2, 10.0), (3, 0.0)], &s);
    let su = run_l(audiofx::K_EVOC_FILTERBANK, &[(2, 10.0), (3, 12.0)], &s);
    let c = corr(&base[n / 2..], &su[n / 2..]);
    assert!(
        c < 0.95,
        "lo spostamento dei formanti non altera lo spettro (corr {c:.3})"
    );
}

// ── EVOC 20 TrackOscillator ─────────────────────────────────────────────────

#[test]
fn evoc_trackosc_loscillatore_segue_l_intonazione() {
    let n = 48000;
    let s = sine(n, 220.0, 0.5);
    // Sintesi dall'oscillatore, uscita di sintesi.
    let out = run_l(
        audiofx::K_EVOC_TRACK_OSC,
        &[(0, 2.0), (1, 12.0), (2, 1.0), (22, 1.0), (23, 0.0)],
        &s,
    );
    let tail = &out[n / 2..];
    let hz = peak_hz(tail, 150.0, 320.0);
    assert!((hz - 220.0).abs() < 6.0, "l'oscillatore non segue 220 Hz (trovato {hz:.1} Hz)");
    assert!(goertzel(tail, 220.0) > 0.02, "oscillatore troppo debole");
}

// ── Direction Mixer ─────────────────────────────────────────────────────────

#[test]
fn direction_mixer_a_neutro_e_trasparente() {
    let n = 24000;
    let l = sine(n, 300.0, 0.5);
    let r = sine(n, 900.0, 0.5);
    // Direzione 0, spread 1 → identità.
    let (ol, or) = run_stereo(audiofx::K_DIRECTION_MIXER, &[(1, 0.0), (2, 1.0)], &l, &r);
    assert!(corr(&ol[n / 2..], &l[n / 2..]) > 0.999, "L non trasparente");
    assert!(corr(&or[n / 2..], &r[n / 2..]) > 0.999, "R non trasparente");
}

#[test]
fn direction_mixer_a_180_scambia_i_lati() {
    let n = 24000;
    let l = sine(n, 300.0, 0.5);
    let r = sine(n, 900.0, 0.5);
    let (ol, or) = run_stereo(audiofx::K_DIRECTION_MIXER, &[(1, 180.0), (2, 1.0)], &l, &r);
    // Il lato sinistro deve ora contenere il segnale destro e viceversa.
    assert!(
        corr(&ol[n / 2..], &r[n / 2..]).abs() > 0.99,
        "a 180° i lati non sono scambiati (L↔R)"
    );
    assert!(
        corr(&or[n / 2..], &l[n / 2..]).abs() > 0.99,
        "a 180° i lati non sono scambiati (R↔L)"
    );
}

#[test]
fn direction_mixer_spread_zero_riduce_a_mono() {
    let n = 24000;
    let l = sine(n, 300.0, 0.5);
    let r = sine(n, 900.0, 0.5);
    let (ol, or) = run_stereo(audiofx::K_DIRECTION_MIXER, &[(1, 0.0), (2, 0.0)], &l, &r);
    // Spread 0: entrambi i lati ricevono la somma mono.
    assert!(
        corr(&ol[n / 2..], &or[n / 2..]) > 0.999,
        "spread 0 non porta a mono"
    );
}

#[test]
fn direction_mixer_ms_decodifica_il_centro() {
    let n = 24000;
    let m = sine(n, 400.0, 0.5);
    let s = vec![0.0f32; n];
    // Ingresso MS: M sul canale sinistro, S (nullo) sul destro.
    let (ol, or) = run_stereo(audiofx::K_DIRECTION_MIXER, &[(0, 1.0), (1, 0.0), (2, 1.0)], &m, &s);
    // Con side nullo, entrambe le uscite riproducono il centro.
    assert!(corr(&ol[n / 2..], &m[n / 2..]) > 0.99, "MS: L non decodifica M");
    assert!(corr(&or[n / 2..], &m[n / 2..]) > 0.99, "MS: R non decodifica M");
}

// ── Stereo Spread ───────────────────────────────────────────────────────────

#[test]
fn stereo_spread_allarga_il_fronte() {
    let n = 24000;
    let mono = noise(n, 0.4);
    // Intensità piene: il fronte si allarga, L e R si decorrelano.
    let (ol, or) = run_stereo(
        audiofx::K_STEREO_SPREAD,
        &[(0, 100.0), (1, 100.0), (2, 300.0), (3, 8000.0), (4, 8.0)],
        &mono,
        &mono,
    );
    let c = corr(&ol[n / 2..], &or[n / 2..]);
    assert!(c < 0.9, "lo Stereo Spread non allarga il fronte (corr {c:.3})");
    // Intensità nulle: il segnale resta identico sui due lati.
    let (zl, zr) = run_stereo(
        audiofx::K_STEREO_SPREAD,
        &[(0, 0.0), (1, 0.0), (2, 300.0), (3, 8000.0), (4, 8.0)],
        &mono,
        &mono,
    );
    assert!(corr(&zl[n / 2..], &zr[n / 2..]) > 0.999, "intensità 0 non è trasparente");
}

#[test]
fn stereo_spread_conserva_la_somma_mono() {
    let n = 24000;
    let mono = noise(n, 0.4);
    let (ol, or) = run_stereo(
        audiofx::K_STEREO_SPREAD,
        &[(0, 60.0), (1, 60.0), (2, 300.0), (3, 8000.0), (4, 8.0)],
        &mono,
        &mono,
    );
    let sum: Vec<f32> = ol[n / 2..].iter().zip(&or[n / 2..]).map(|(a, b)| a + b).collect();
    let want: Vec<f32> = mono[n / 2..].iter().map(|m| 2.0 * m).collect();
    assert!(
        corr(&sum, &want) > 0.99,
        "la somma mono non è conservata dallo Stereo Spread"
    );
}

// ── Binaural Post-Processing ────────────────────────────────────────────────

#[test]
fn binaural_ctc_genera_diafonia() {
    let n = 24000;
    let l = sine(n, 1000.0, 0.5);
    let r = vec![0.0f32; n];
    // Modo diffusori CTC: una copia attenuata e ritardata compare sul canale opposto.
    let (ol, or) = run_stereo(audiofx::K_BINAURAL_POST, &[(0, 3.0), (1, 60.0)], &l, &r);
    assert!(rms(&or[n / 2..]) > 0.05, "CTC non genera diafonia sul canale opposto");
    // Il canale di ingresso resta quasi invariato (nessuna diafonia da R).
    assert!(rms(&ol[n / 2..]) > 0.3, "CTC attenua troppo il canale diretto");
}

#[test]
fn binaural_df_esalta_gli_acuti_rispetto_a_ff() {
    let n = 24000;
    let s = noise(n, 0.4);
    let ff = run_l(audiofx::K_BINAURAL_POST, &[(0, 0.0)], &s);
    let df = run_l(audiofx::K_BINAURAL_POST, &[(0, 2.0)], &s);
    let hf_ff = goertzel(&ff[n / 2..], 6000.0);
    let hf_df = goertzel(&df[n / 2..], 6000.0);
    assert!(
        hf_df > hf_ff * 1.3,
        "la compensazione a campo diffuso non esalta gli acuti ({hf_df:.4} vs {hf_ff:.4})"
    );
}

// ── Legacy AVerb ────────────────────────────────────────────────────────────

#[test]
fn legacy_averb_crea_una_coda_di_riverbero() {
    let n = 48000;
    // Segnale presente solo all'inizio: la coda deve restare dopo l'ingresso.
    let mut s = sine(n, 500.0, 0.5);
    for x in s.iter_mut().skip(2400) {
        *x = 0.0;
    }
    let out = run_l(audiofx::K_LEGACY_AVERB, &[(1, 80.0), (2, 80.0), (3, 80.0), (4, 100.0)], &s);
    let tail = &out[n / 2..];
    assert!(
        rms(tail) > 0.002,
        "AVerb non produce coda dopo la fine del segnale (rms {:.5})",
        rms(tail)
    );
}

// ── Legacy Bass Amp ─────────────────────────────────────────────────────────

#[test]
fn legacy_bass_amp_il_pregain_aggiunge_armoniche() {
    let n = 24000;
    let s = sine(n, 220.0, 0.5);
    let clean = run_l(audiofx::K_LEGACY_BASS_AMP, &[(1, 0.0)], &s);
    let hot = run_l(audiofx::K_LEGACY_BASS_AMP, &[(1, 100.0)], &s);
    let h3 = |v: &[f32]| goertzel(&v[n / 2..], 660.0);
    assert!(
        h3(&hot) > h3(&clean) * 1.5,
        "il Pre Gain non aggiunge armoniche ({:.4} vs {:.4})",
        h3(&hot),
        h3(&clean)
    );
}

#[test]
fn legacy_bass_amp_il_modello_cambia_il_tono() {
    let n = 24000;
    let s = noise(n, 0.4);
    // American Basic (0) è piatto; American Deep (1) enfatizza i bassi medi (500 Hz);
    // American Bright (3) enfatizza gli alti medi (5 kHz).
    let basic = run_l(audiofx::K_LEGACY_BASS_AMP, &[(0, 0.0)], &s);
    let deep = run_l(audiofx::K_LEGACY_BASS_AMP, &[(0, 1.0)], &s);
    let bright = run_l(audiofx::K_LEGACY_BASS_AMP, &[(0, 3.0)], &s);
    let ratio = |v: &[f32]| goertzel(&v[n / 2..], 500.0) / (goertzel(&v[n / 2..], 5000.0) + 1e-9);
    assert!(
        ratio(&deep) > ratio(&basic) * 1.15,
        "American Deep non enfatizza i bassi medi ({:.3} vs {:.3})",
        ratio(&deep),
        ratio(&basic)
    );
    assert!(
        ratio(&basic) > ratio(&bright) * 1.15,
        "American Bright non enfatizza gli alti medi ({:.3} vs {:.3})",
        ratio(&basic),
        ratio(&bright)
    );
}

// ── Legacy DeEsser ──────────────────────────────────────────────────────────

#[test]
fn legacy_deesser_riduce_la_banda_degli_acuti() {
    let n = 24000;
    let s = sine(n, 8000.0, 0.5);
    let off = run_l(audiofx::K_LEGACY_DEESSER, &[(0, 8000.0), (3, 8000.0), (4, 0.0)], &s);
    let on = run_l(audiofx::K_LEGACY_DEESSER, &[(0, 8000.0), (3, 8000.0), (4, 100.0)], &s);
    assert!(
        rms(&on[n / 2..]) < rms(&off[n / 2..]) * 0.8,
        "il DeEsser non riduce gli acuti ({:.4} vs {:.4})",
        rms(&on[n / 2..]),
        rms(&off[n / 2..])
    );
}

// ── Legacy Denoiser ─────────────────────────────────────────────────────────

#[test]
fn legacy_denoiser_abbassa_il_rumore_sotto_soglia() {
    let n = 48000;
    let s = noise(n, 0.01);
    let out = run_l(
        audiofx::K_LEGACY_DENOISER,
        &[(0, -30.0), (1, 40.0), (4, 20.0)],
        &s,
    );
    assert!(
        rms(&out[n / 2..]) < rms(&s[n / 2..]) * 0.2,
        "il Denoiser non abbassa il rumore ({:.5} vs {:.5})",
        rms(&out[n / 2..]),
        rms(&s[n / 2..])
    );
}

#[test]
fn legacy_denoiser_il_tipo_di_rumore_pesa_la_riduzione() {
    let n = 48000;
    // Due toni sotto soglia: uno in basso e uno in alto.
    let mut s = sine(n, 200.0, 0.01);
    for (i, v) in sine(n, 8000.0, 0.01).iter().enumerate() {
        s[i] += v;
    }
    let p = |ty: f32| run_l(audiofx::K_LEGACY_DENOISER, &[(0, -30.0), (1, 40.0), (2, ty)], &s);
    let pink = p(100.0);
    let blue = p(-100.0);
    let ratio = |v: &[f32]| {
        let lo = goertzel(&v[n / 2..], 200.0);
        let hi = goertzel(&v[n / 2..], 8000.0);
        lo / hi.max(1e-9)
    };
    // Rosa (positivo) riduce di più i bassi; blu (negativo) gli acuti.
    assert!(
        ratio(&pink) < ratio(&blue) * 0.7,
        "il tipo di rumore non pesa la riduzione (rosa {:.4} vs blu {:.4})",
        ratio(&pink),
        ratio(&blue)
    );
}

// ── Legacy Ducker ───────────────────────────────────────────────────────────

#[test]
fn legacy_ducker_abbassa_col_segnale_chiave() {
    let n = 48000;
    let prog = sine(n, 300.0, 0.5);
    let loud_key = sine(n, 300.0, 0.8);
    let silent_key = vec![0.0f32; n];

    let ducked = run_key(audiofx::K_LEGACY_DUCKER, &[(1, 30.0), (2, -30.0)], &prog, &loud_key);
    let open = run_key(audiofx::K_LEGACY_DUCKER, &[(1, 30.0), (2, -30.0)], &prog, &silent_key);
    assert!(
        rms(&ducked[n / 2..]) < rms(&open[n / 2..]) * 0.5,
        "il Ducker non abbassa il programma col segnale chiave ({:.4} vs {:.4})",
        rms(&ducked[n / 2..]),
        rms(&open[n / 2..])
    );
}

// ── Legacy DJ EQ ────────────────────────────────────────────────────────────

#[test]
fn legacy_dj_eq_il_shelf_alti_esalta_gli_acuti() {
    let n = 24000;
    let s = sine(n, 8000.0, 0.3);
    let flat = run_l(audiofx::K_LEGACY_DJ_EQ, &[(0, 0.0)], &s);
    let boost = run_l(audiofx::K_LEGACY_DJ_EQ, &[(0, 24.0)], &s);
    assert!(
        rms(&boost[n / 2..]) > rms(&flat[n / 2..]) * 2.0,
        "il DJ EQ non esalta gli acuti ({:.4} vs {:.4})",
        rms(&boost[n / 2..]),
        rms(&flat[n / 2..])
    );
}

// ── Legacy Fat EQ ───────────────────────────────────────────────────────────

#[test]
fn legacy_fat_eq_la_banda_esalta_la_sua_frequenza() {
    let n = 24000;
    let s = sine(n, 1000.0, 0.3);
    // Banda 3 (indice 2, 1 kHz): guadagno +24 dB (parametro 2*4+1 = 9).
    let flat = run_l(audiofx::K_LEGACY_FAT_EQ, &[(9, 0.0)], &s);
    let boost = run_l(audiofx::K_LEGACY_FAT_EQ, &[(9, 24.0)], &s);
    assert!(
        rms(&boost[n / 2..]) > rms(&flat[n / 2..]) * 3.0,
        "la banda del Fat EQ non esalta la sua frequenza ({:.4} vs {:.4})",
        rms(&boost[n / 2..]),
        rms(&flat[n / 2..])
    );
}

#[test]
fn legacy_fat_eq_il_tipo_di_banda_cambia_il_filtro() {
    let n = 24000;
    // Banda 1: highpass (tipo 0) contro low shelf a guadagno 0 (tipo 1).
    let s = sine(n, 30.0, 0.5);
    let hp = run_l(
        audiofx::K_LEGACY_FAT_EQ,
        &[(0, 1.0), (21, 0.0)],
        &s,
    );
    let flat = run_l(
        audiofx::K_LEGACY_FAT_EQ,
        &[(0, 1.0), (21, 1.0)],
        &s,
    );
    assert!(
        rms(&hp[n / 2..]) < rms(&flat[n / 2..]) * 0.85,
        "il tipo highpass della banda 1 non taglia i bassi ({:.4} vs {:.4})",
        rms(&hp[n / 2..]),
        rms(&flat[n / 2..])
    );
    // Banda 5: lowpass (tipo 1) contro high shelf a guadagno 0 (tipo 0).
    let h = sine(n, 16000.0, 0.5);
    let lp = run_l(
        audiofx::K_LEGACY_FAT_EQ,
        &[(16, 1.0), (24, 1.0)],
        &h,
    );
    let flat = run_l(
        audiofx::K_LEGACY_FAT_EQ,
        &[(16, 1.0), (24, 0.0)],
        &h,
    );
    assert!(
        rms(&lp[n / 2..]) < rms(&flat[n / 2..]) * 0.85,
        "il tipo lowpass della banda 5 non taglia gli acuti ({:.4} vs {:.4})",
        rms(&lp[n / 2..]),
        rms(&flat[n / 2..])
    );
}

// ── Legacy Single-Band EQ ───────────────────────────────────────────────────

#[test]
fn legacy_single_eq_passa_alto_taglia_i_bassi() {
    let n = 24000;
    let s = sine(n, 100.0, 0.5);
    // Tipo 0 = shelf bassi a guadagno 0 → trasparente; tipo 6 = passa alto a 1 kHz.
    let flat = run_l(audiofx::K_LEGACY_SINGLE_EQ, &[(0, 0.0), (2, 1000.0)], &s);
    let hp = run_l(audiofx::K_LEGACY_SINGLE_EQ, &[(0, 6.0), (2, 1000.0)], &s);
    assert!(
        rms(&hp[n / 2..]) < rms(&flat[n / 2..]) * 0.2,
        "il passa alto del Single-Band EQ non taglia i bassi ({:.4} vs {:.4})",
        rms(&hp[n / 2..]),
        rms(&flat[n / 2..])
    );
}

// ── Legacy Silver EQ ────────────────────────────────────────────────────────

#[test]
fn legacy_silver_eq_il_shelf_bassi_esalta_i_bassi() {
    let n = 24000;
    let s = sine(n, 60.0, 0.3);
    let flat = run_l(audiofx::K_LEGACY_SILVER_EQ, &[(5, 0.0), (6, 100.0)], &s);
    let boost = run_l(audiofx::K_LEGACY_SILVER_EQ, &[(5, 24.0), (6, 100.0)], &s);
    assert!(
        rms(&boost[n / 2..]) > rms(&flat[n / 2..]) * 2.0,
        "il shelf bassi del Silver EQ non esalta i bassi ({:.4} vs {:.4})",
        rms(&boost[n / 2..]),
        rms(&flat[n / 2..])
    );
}

// ── Legacy Grooveshifter ────────────────────────────────────────────────────

#[test]
fn legacy_grooveshifter_lo_swing_sposta_il_materiale() {
    let n = 48000;
    // Il rumore non ha periodicità col ritardo di swing, quindi decorre davvero.
    let s = noise(n, 0.4);
    let straight = run_l(audiofx::K_LEGACY_GROOVE, &[(3, 50.0), (5, 120.0)], &s);
    let swung = run_l(audiofx::K_LEGACY_GROOVE, &[(3, 75.0), (5, 120.0)], &s);
    assert!(
        corr(&straight[n / 2..], &swung[n / 2..]) < 0.9,
        "lo swing del Grooveshifter non sposta il materiale"
    );
}

// ── Legacy Guitar Amp Pro ───────────────────────────────────────────────────

#[test]
fn legacy_guitar_amp_il_gain_aggiunge_armoniche() {
    let n = 24000;
    let s = sine(n, 220.0, 0.4);
    let clean = run_l(audiofx::K_LEGACY_GUITAR_AMP, &[(3, 5.0)], &s);
    let hot = run_l(audiofx::K_LEGACY_GUITAR_AMP, &[(3, 100.0)], &s);
    let h3 = |v: &[f32]| goertzel(&v[n / 2..], 660.0);
    assert!(
        h3(&hot) > h3(&clean) * 1.5,
        "il Gain del Guitar Amp non aggiunge armoniche ({:.4} vs {:.4})",
        h3(&hot),
        h3(&clean)
    );
}

#[test]
fn legacy_guitar_amp_ha_bassi_medi_e_acuti_separati() {
    let n = 24000;
    let s = noise(n, 0.4);
    let at = |idx: u8, v: f32, hz: f32| {
        let out = run_l(audiofx::K_LEGACY_GUITAR_AMP, &[(idx, v)], &s);
        goertzel(&out[n / 2..], hz)
    };
    assert!(
        at(4, 100.0, 120.0) > at(4, 0.0, 120.0) * 1.5,
        "il controllo Bassi del Guitar Amp non agisce"
    );
    assert!(
        at(5, 100.0, 700.0) > at(5, 0.0, 700.0) * 1.3,
        "il controllo Medi del Guitar Amp non agisce"
    );
    assert!(
        at(6, 100.0, 3000.0) > at(6, 0.0, 3000.0) * 1.3,
        "il controllo Acuti del Guitar Amp non agisce"
    );
}

#[test]
fn legacy_guitar_amp_presence_agisce_sullo_stadio_di_uscita() {
    let n = 24000;
    let s = noise(n, 0.4);
    let flat = run_l(audiofx::K_LEGACY_GUITAR_AMP, &[(7, 0.0)], &s);
    let bright = run_l(audiofx::K_LEGACY_GUITAR_AMP, &[(7, 100.0)], &s);
    let hi = |v: &[f32]| goertzel(&v[n / 2..], 6000.0);
    assert!(
        hi(&bright) > hi(&flat) * 1.4,
        "il Presence non esalta gli acuti ({:.4} vs {:.4})",
        hi(&flat),
        hi(&bright)
    );
}

#[test]
fn legacy_guitar_amp_il_master_aumenta_il_livello() {
    let n = 24000;
    let s = sine(n, 220.0, 0.3);
    let basso = run_l(audiofx::K_LEGACY_GUITAR_AMP, &[(8, 10.0)], &s);
    let alto = run_l(audiofx::K_LEGACY_GUITAR_AMP, &[(8, 100.0)], &s);
    assert!(
        rms(&alto[n / 2..]) > rms(&basso[n / 2..]) * 1.5,
        "il Master del Guitar Amp non aumenta il livello ({:.4} vs {:.4})",
        rms(&basso[n / 2..]),
        rms(&alto[n / 2..])
    );
}

#[test]
fn legacy_guitar_amp_il_vibrato_modula_l_intonazione() {
    let n = 48000;
    let s = sine(n, 220.0, 0.5);
    let win = 2400;
    let trem = run_l(
        audiofx::K_LEGACY_GUITAR_AMP,
        &[(10, 1.0), (11, 0.0), (13, 100.0), (12, 5.0)],
        &s,
    );
    let vib = run_l(
        audiofx::K_LEGACY_GUITAR_AMP,
        &[(10, 1.0), (11, 1.0), (13, 100.0), (12, 5.0)],
        &s,
    );
    let r_trem = window_rms_ratio(&trem[n / 2..], win);
    let r_vib = window_rms_ratio(&vib[n / 2..], win);
    assert!(r_trem < 0.5, "il tremolo non modula l'ampiezza ({r_trem:.3})");
    assert!(
        r_vib > r_trem * 1.8,
        "il vibrato modula l'ampiezza come il tremolo ({r_trem:.3} vs {r_vib:.3})"
    );
}

#[test]
fn legacy_guitar_amp_sync_usa_rate_e_bpm() {
    let n = 48000;
    let s = sine(n, 220.0, 0.5);
    let base = [(10, 1.0), (13, 100.0), (14, 1.0)];
    let slow = run_l(
        audiofx::K_LEGACY_GUITAR_AMP,
        &[&base[..], &[(12, 0.1), (15, 60.0)]].concat(),
        &s,
    );
    let fast = run_l(
        audiofx::K_LEGACY_GUITAR_AMP,
        &[&base[..], &[(12, 20.0), (15, 60.0)]].concat(),
        &s,
    );
    assert!(
        corr(&slow[n / 2..], &fast[n / 2..]) < 0.9,
        "con Sync il controllo Rate non cambia la velocità"
    );
    let b60 = run_l(
        audiofx::K_LEGACY_GUITAR_AMP,
        &[&base[..], &[(12, 10.0), (15, 60.0)]].concat(),
        &s,
    );
    let b240 = run_l(
        audiofx::K_LEGACY_GUITAR_AMP,
        &[&base[..], &[(12, 10.0), (15, 240.0)]].concat(),
        &s,
    );
    assert!(
        corr(&b60[n / 2..], &b240[n / 2..]) < 0.9,
        "con Sync il BPM non cambia la velocità"
    );
}

#[test]
fn legacy_guitar_amp_tre_tipi_di_riverbero() {
    let n = 96000;
    let mut s = vec![0.0f32; n];
    for (i, x) in s.iter_mut().take(2400).enumerate() {
        *x = (std::f32::consts::TAU * 300.0 * i as f32 / SR).sin() * 0.5;
    }
    let corto = run_l(
        audiofx::K_LEGACY_GUITAR_AMP,
        &[(16, 1.0), (17, 0.0), (18, 100.0)],
        &s,
    );
    let lungo = run_l(
        audiofx::K_LEGACY_GUITAR_AMP,
        &[(16, 1.0), (17, 2.0), (18, 100.0)],
        &s,
    );
    assert!(
        rms(&lungo[n / 2..]) > rms(&corto[n / 2..]) * 1.3 + 1e-4,
        "la molla lunga non dura più della corta ({:.5} vs {:.5})",
        rms(&corto[n / 2..]),
        rms(&lungo[n / 2..])
    );
}

#[test]
fn legacy_guitar_amp_microfono_e_posizione() {
    let n = 24000;
    let s = noise(n, 0.4);
    let cond = run_l(audiofx::K_LEGACY_GUITAR_AMP, &[(20, 0.0)], &s);
    let dynm = run_l(audiofx::K_LEGACY_GUITAR_AMP, &[(20, 1.0)], &s);
    let hi = |v: &[f32]| goertzel(&v[n / 2..], 4000.0);
    assert!(
        hi(&dynm) > hi(&cond) * 1.15,
        "il microfono dinamico non è più brillante ({:.4} vs {:.4})",
        hi(&cond),
        hi(&dynm)
    );
    let centro = run_l(audiofx::K_LEGACY_GUITAR_AMP, &[(19, 0.0)], &s);
    let bordo = run_l(audiofx::K_LEGACY_GUITAR_AMP, &[(19, 1.0)], &s);
    let tilt = |v: &[f32]| hi(v) / (goertzel(&v[n / 2..], 120.0) + 1e-9);
    assert!(
        tilt(&bordo) > tilt(&centro) * 1.1,
        "il microfono fuori asse non è più sottile ({:.3} vs {:.3})",
        tilt(&centro),
        tilt(&bordo)
    );
}

// ── Legacy Speech Enhancer ──────────────────────────────────────────────────

#[test]
fn legacy_speech_denoise_riduce_il_rumore_di_fondo() {
    let n = 48000;
    let s = noise(n, 0.02);
    let pass = run_l(audiofx::K_LEGACY_SPEECH, &[(0, -60.0)], &s);
    let cut = run_l(audiofx::K_LEGACY_SPEECH, &[(0, -20.0)], &s);
    assert!(
        rms(&cut[n / 2..]) < rms(&pass[n / 2..]) * 0.5,
        "il Denoise dello Speech Enhancer non riduce il rumore ({:.5} vs {:.5})",
        rms(&cut[n / 2..]),
        rms(&pass[n / 2..])
    );
}

// ── Amp Designer ────────────────────────────────────────────────────────────
//
// Indici dei parametri: 0 Modello, 1 Amplificatore, 2 Diffusore, 3 Tipo EQ,
// 4 Gain, 5 Presence, 6 Master, 7 Bassi, 8 Medi, 9 Acuti, 10 Uscita,
// 11 Riverbero, 12 Tipo riverbero, 13 Livello riverbero, 14 Tremolo,
// 15 Tremolo/Vibrato, 16 Profondità, 17 Velocità, 18 Sync, 19 Tipo microfono,
// 20 Posizione microfono, 21 Distanza microfono.

/// Scarto fra il massimo e il minimo RMS di finestre consecutive (dinamica
/// dell'inviluppo): valore piccolo = ampiezza costante.
fn window_rms_ratio(v: &[f32], win: usize) -> f32 {
    let mut mn = f32::INFINITY;
    let mut mx = 0.0f32;
    let mut p = 0;
    while p + win <= v.len() {
        let w = rms(&v[p..p + win]);
        mn = mn.min(w);
        mx = mx.max(w);
        p += win;
    }
    if mx <= 1e-9 {
        0.0
    } else {
        mn / mx
    }
}

#[test]
fn amp_designer_il_gain_aggiunge_armoniche() {
    let n = 24000;
    let basso = thd(audiofx::K_AMP_DESIGNER, &[(4, 0.0)], n);
    let alto = thd(audiofx::K_AMP_DESIGNER, &[(4, 10.0)], n);
    assert!(
        alto > basso * 1.5 + 0.05,
        "il Gain dell'Amp Designer non aggiunge armoniche ({basso:.3} → {alto:.3})"
    );
}

#[test]
fn amp_designer_il_diffusore_taglia_gli_acuti() {
    let n = 24000;
    let s = noise(n, 0.4);
    // Diffusore 0 (1x12) ha il passa-basso a ~5 kHz; il 25 (Direct) resta a banda piena.
    let cab = run_l(audiofx::K_AMP_DESIGNER, &[(2, 0.0)], &s);
    let direct = run_l(audiofx::K_AMP_DESIGNER, &[(2, 25.0)], &s);
    let hi = |v: &[f32]| goertzel(&v[n / 2..], 8000.0);
    assert!(
        hi(&direct) > hi(&cab) * 1.5,
        "il diffusore non taglia gli acuti ({:.4} vs {:.4})",
        hi(&cab),
        hi(&direct)
    );
}

#[test]
fn amp_designer_eq_bassi_esalta_i_bassi() {
    let n = 24000;
    let s = noise(n, 0.4);
    let cut = run_l(audiofx::K_AMP_DESIGNER, &[(7, -24.0)], &s);
    let boost = run_l(audiofx::K_AMP_DESIGNER, &[(7, 24.0)], &s);
    let low = |v: &[f32]| goertzel(&v[n / 2..], 70.0);
    assert!(
        low(&boost) > low(&cut) * 1.5,
        "l'EQ Bassi non esalta i bassi ({:.4} vs {:.4})",
        low(&cut),
        low(&boost)
    );
}

#[test]
fn amp_designer_la_posizione_del_microfono_cambia_il_tono() {
    let n = 24000;
    let s = noise(n, 0.4);
    let centro = run_l(audiofx::K_AMP_DESIGNER, &[(20, 0.0)], &s);
    let bordo = run_l(audiofx::K_AMP_DESIGNER, &[(20, 100.0)], &s);
    let tilt = |v: &[f32]| goertzel(&v[n / 2..], 8000.0) / (goertzel(&v[n / 2..], 100.0) + 1e-9);
    assert!(
        tilt(&bordo) > tilt(&centro) * 1.2,
        "spostare il microfono sul bordo non schiarisce il tono ({:.3} vs {:.3})",
        tilt(&centro),
        tilt(&bordo)
    );
}

#[test]
fn amp_designer_il_riverbero_aggiunge_una_coda() {
    let n = 96000;
    let mut s = vec![0.0f32; n];
    for (i, x) in s.iter_mut().take(2400).enumerate() {
        *x = (std::f32::consts::TAU * 300.0 * i as f32 / SR).sin() * 0.5;
    }
    let dry = run_l(audiofx::K_AMP_DESIGNER, &[(11, 0.0)], &s);
    let wet = run_l(audiofx::K_AMP_DESIGNER, &[(11, 1.0), (13, 100.0)], &s);
    assert!(
        rms(&wet[n / 2..]) > rms(&dry[n / 2..]) * 5.0 + 1e-3,
        "il riverbero non aggiunge una coda ({:.5} vs {:.5})",
        rms(&dry[n / 2..]),
        rms(&wet[n / 2..])
    );
}

#[test]
fn amp_designer_il_tremolo_modula_l_ampiezza_il_vibrato_no() {
    let n = 48000;
    let s = sine(n, 220.0, 0.5);
    let win = 2400;
    let trem = run_l(audiofx::K_AMP_DESIGNER, &[(14, 1.0), (15, 0.0), (16, 100.0), (17, 5.0)], &s);
    let vib = run_l(audiofx::K_AMP_DESIGNER, &[(14, 1.0), (15, 1.0), (16, 100.0), (17, 5.0)], &s);
    let r_trem = window_rms_ratio(&trem[n / 2..], win);
    let r_vib = window_rms_ratio(&vib[n / 2..], win);
    assert!(
        r_trem < 0.5,
        "il tremolo non modula l'ampiezza (min/max RMS {r_trem:.3})"
    );
    assert!(
        r_vib > r_trem * 1.8,
        "il vibrato modula l'ampiezza come il tremolo ({r_trem:.3} vs {r_vib:.3})"
    );
}

// ── Bass Amp Designer ───────────────────────────────────────────────────────
//
// Indici dei parametri: 0 Amplificatore, 1 Diffusore, 2 Canale, 3 Bright,
// 4 Gain, 5 Master, 6 Uscita, 7 EQ, 8 Bassi, 9 Medi, 10 Acuti, 11 Low,
// 12 Medi 1-2-3, 13 High, 14 Boost D.I., 15 Taglio alti D.I., 16 Tono D.I.,
// 17 Tono D.I. attivo, 18 Blend, 19 Compressore, 20 Hard/Soft, 21 Compressione,
// 22 Gain compressore, 23 EQ aggiuntivo, 24 Tipo EQ agg., 25 EQ agg. pre/post,
// 26..30 Graphic EQ, 31..33 HiMid, 34..36 LoMid, 37 Tipo mic, 38 Posizione X,
// 39 Distanza.

#[test]
fn bass_amp_il_gain_aggiunge_armoniche() {
    let n = 24000;
    let basso = thd(audiofx::K_BASS_AMP_DESIGNER, &[(4, 0.0)], n);
    let alto = thd(audiofx::K_BASS_AMP_DESIGNER, &[(4, 10.0)], n);
    assert!(
        alto > basso * 1.5 + 0.05,
        "il Gain del Bass Amp non aggiunge armoniche ({basso:.3} → {alto:.3})"
    );
}

#[test]
fn bass_amp_il_blend_separa_amplificatore_e_di() {
    let n = 24000;
    let s = noise(n, 0.4);
    let amp = run_l(audiofx::K_BASS_AMP_DESIGNER, &[(1, 0.0), (18, -100.0)], &s);
    let di = run_l(audiofx::K_BASS_AMP_DESIGNER, &[(1, 0.0), (18, 100.0)], &s);
    let hi = |v: &[f32]| goertzel(&v[n / 2..], 8000.0);
    assert!(
        hi(&di) > hi(&amp) * 1.5,
        "il Blend non separa amplificatore e D.I. ({:.4} vs {:.4})",
        hi(&amp),
        hi(&di)
    );
}

#[test]
fn bass_amp_il_compressore_riduce_il_livello() {
    let n = 24000;
    let s = sine(n, 110.0, 0.6);
    let off = run_l(audiofx::K_BASS_AMP_DESIGNER, &[(19, 0.0)], &s);
    let on = run_l(audiofx::K_BASS_AMP_DESIGNER, &[(19, 1.0), (21, 10.0)], &s);
    assert!(
        rms(&on[n / 2..]) < rms(&off[n / 2..]) * 0.9,
        "il compressore del Bass Amp non riduce il livello ({:.4} vs {:.4})",
        rms(&on[n / 2..]),
        rms(&off[n / 2..])
    );
}

#[test]
fn bass_amp_il_bright_esalta_gli_acuti() {
    let n = 24000;
    let s = noise(n, 0.4);
    let dry = run_l(audiofx::K_BASS_AMP_DESIGNER, &[(3, 0.0)], &s);
    let bright = run_l(audiofx::K_BASS_AMP_DESIGNER, &[(3, 1.0)], &s);
    let hi = |v: &[f32]| goertzel(&v[n / 2..], 4000.0);
    assert!(
        hi(&bright) > hi(&dry) * 1.2,
        "l'interruttore Bright non esalta gli acuti ({:.4} vs {:.4})",
        hi(&dry),
        hi(&bright)
    );
}

#[test]
fn bass_amp_eq_aggiuntivo_grafico_esalta_una_banda() {
    let n = 24000;
    let s = noise(n, 0.4);
    let flat = run_l(audiofx::K_BASS_AMP_DESIGNER, &[(23, 1.0), (30, 0.0)], &s);
    let boost = run_l(audiofx::K_BASS_AMP_DESIGNER, &[(23, 1.0), (30, 24.0)], &s);
    let hi = |v: &[f32]| goertzel(&v[n / 2..], 5000.0);
    assert!(
        hi(&boost) > hi(&flat) * 1.5,
        "l'EQ grafico aggiuntivo non esalta la sua banda ({:.4} vs {:.4})",
        hi(&flat),
        hi(&boost)
    );
}

#[test]
fn bass_amp_i_mic_hanno_voci_diverse() {
    let n = 24000;
    let s = noise(n, 0.4);
    // Solo percorso amplificatore: il microfono non deve agire sul D.I.
    let cond = run_l(audiofx::K_BASS_AMP_DESIGNER, &[(18, -100.0), (37, 0.0)], &s);
    let dyn20 = run_l(audiofx::K_BASS_AMP_DESIGNER, &[(18, -100.0), (37, 1.0)], &s);
    let hi = |v: &[f32]| goertzel(&v[n / 2..], 4000.0);
    assert!(
        hi(&dyn20) > hi(&cond) * 1.2,
        "il Dynamic 20 non è più brillante del Condenser 87 ({:.4} vs {:.4})",
        hi(&cond),
        hi(&dyn20)
    );
}

#[test]
fn bass_amp_la_posizione_del_mic_cambia_il_tono() {
    let n = 24000;
    let s = noise(n, 0.4);
    let centro = run_l(audiofx::K_BASS_AMP_DESIGNER, &[(18, -100.0), (38, 0.0)], &s);
    let bordo = run_l(audiofx::K_BASS_AMP_DESIGNER, &[(18, -100.0), (38, 100.0)], &s);
    let hi = |v: &[f32]| goertzel(&v[n / 2..], 4000.0);
    let lo = |v: &[f32]| goertzel(&v[n / 2..], 120.0);
    assert!(
        hi(&bordo) > hi(&centro) * 1.1,
        "spostare il mic sul bordo non schiarisce il tono ({:.4} vs {:.4})",
        hi(&centro),
        hi(&bordo)
    );
    assert!(
        lo(&centro) > lo(&bordo) * 1.05,
        "il mic al centro non ha più corpo ({:.4} vs {:.4})",
        lo(&bordo),
        lo(&centro)
    );
}

// ── Stompbox (Fase 24) ──────────────────────────────────────────────────────
//
// Ogni pedale è il tipo `K_STOMP_BASE + id`; i parametri sono quelli della
// tabella `audiofx::params`. Gli indici citati sono quelli delle tabelle.
// 0 Eco Semplice, 1 Molla a Cassa, 2 Eco Psichedelico, 3 Eco a Nastro,
// 4 Fuzz Dolce, 16 Compressore Squash, 18 Wah Classico, 19 EQ Grafico,
// 20 Wah Moderno, 32 Tremolo Semplice, 33 Ottavatore, 34 Pitch Wham.

/// Segnale di prova: burst di `n_burst` campioni seguito da silenzio.
fn burst(total: usize, n_burst: usize, hz: f32, amp: f32) -> Vec<f32> {
    let mut s = vec![0.0f32; total];
    for (i, x) in s.iter_mut().take(n_burst).enumerate() {
        *x = (std::f32::consts::TAU * hz * i as f32 / SR).sin() * amp;
    }
    s
}

#[test]
fn stomp_fuzz_aggiunge_armoniche() {
    let n = 24000;
    // Fuzz Dolce (id 4): Drive 0 vs 10.
    let basso = thd(audiofx::K_STOMP_BASE + 4, &[(0, 0.0)], n);
    let alto = thd(audiofx::K_STOMP_BASE + 4, &[(0, 10.0)], n);
    assert!(
        alto > basso + 0.05,
        "il Drive del fuzz non aumenta le armoniche ({basso:.3} → {alto:.3})"
    );
    assert!(alto > 0.1, "fuzz debole: THD {alto:.3}");
}

#[test]
fn stomp_eco_semplice_ripete_il_segnale() {
    let n = 96000; // 2 s
    let s = burst(n, 2400, 400.0, 0.5);
    // Tempo 200 ms, ripetizioni 60 %, mix 80 %, taglio spento, mute off, sync off.
    let wet = run_l(
        audiofx::K_STOMP_BASE,
        &[(0, 200.0), (1, 60.0), (2, 80.0), (3, 0.0), (4, 0.0), (5, 0.0)],
        &s,
    );
    let dry = run_l(
        audiofx::K_STOMP_BASE,
        &[(0, 200.0), (1, 60.0), (2, 0.0), (3, 0.0), (4, 0.0), (5, 0.0)],
        &s,
    );
    // Finestra del primo eco: 200–260 ms.
    let w = 9600..12480;
    let e = rms(&wet[w.clone()]);
    assert!(e > 0.02, "l'eco non ripete il segnale ({e:.4})");
    assert!(e > rms(&dry[w]) * 5.0, "il Mix non introduce l'eco");
}

#[test]
fn stomp_eco_sync_usa_la_posizione_del_tempo() {
    let n = 96000;
    let s = burst(n, 2400, 400.0, 0.5);
    // Sync attivo a 120 BPM: il knob Time deve scegliere la divisione.
    let corto = run_l(
        audiofx::K_STOMP_BASE,
        &[(0, 20.0), (1, 0.0), (2, 100.0), (3, 0.0), (4, 0.0), (5, 1.0), (6, 120.0)],
        &s,
    );
    let lungo = run_l(
        audiofx::K_STOMP_BASE,
        &[(0, 1000.0), (1, 0.0), (2, 100.0), (3, 0.0), (4, 0.0), (5, 1.0), (6, 120.0)],
        &s,
    );
    let primo_eco = |v: &[f32]| {
        v.iter()
            .enumerate()
            .skip(1200)
            .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap())
            .map(|(i, _)| i)
            .unwrap_or(0)
    };
    let (a, b) = (primo_eco(&corto), primo_eco(&lungo));
    assert!(
        (a as i64 - b as i64).abs() > 2000,
        "con Sync il Time non cambia la divisione ({a} vs {b})"
    );
}

#[test]
fn stomp_double_dragon_ha_il_mix() {
    let n = 24000;
    let s = sine(n, 220.0, 0.3);
    // Mix 0: il pedale deve essere trasparente.
    let dry = run_l(audiofx::K_STOMP_BASE + 5, &[(7, 0.0)], &s);
    assert!(
        corr(&dry, &s) > 0.99,
        "con Mix 0 il Double Dragon non è trasparente ({:.3})",
        corr(&dry, &s)
    );
    // Mix 100 + drive alto: il segnale cambia.
    let wet = run_l(audiofx::K_STOMP_BASE + 5, &[(0, 10.0), (7, 100.0)], &s);
    assert!(
        corr(&wet, &s) < 0.95,
        "il Double Dragon non distorce col Mix al 100% ({:.3})",
        corr(&wet, &s)
    );
}

#[test]
fn stomp_molla_a_cassa_aggiunge_coda() {
    let n = 96000;
    let s = burst(n, 2400, 400.0, 0.5);
    let dry = run_l(audiofx::K_STOMP_BASE + 1, &[(3, 0.0)], &s);
    let wet = run_l(audiofx::K_STOMP_BASE + 1, &[(0, 5.0), (1, 5.0), (2, 0.0), (3, 100.0)], &s);
    let tail = n / 2;
    assert!(
        rms(&wet[tail..]) > rms(&dry[tail..]) * 5.0 + 1e-4,
        "la Molla a Cassa non aggiunge una coda ({:.5} vs {:.5})",
        rms(&dry[tail..]),
        rms(&wet[tail..])
    );
}

#[test]
fn stomp_wah_classico_sposta_il_filtro() {
    let n = 24000;
    let s = noise(n, 0.4);
    let basso = run_l(audiofx::K_STOMP_BASE + 18, &[(0, 0.0)], &s);
    let alto = run_l(audiofx::K_STOMP_BASE + 18, &[(0, 100.0)], &s);
    let lo = |v: &[f32]| goertzel(&v[n / 2..], 300.0);
    let hi = |v: &[f32]| goertzel(&v[n / 2..], 3000.0);
    let r_basso = lo(&basso) / (hi(&basso) + 1e-9);
    let r_alto = lo(&alto) / (hi(&alto) + 1e-9);
    assert!(
        r_basso > r_alto * 3.0,
        "il pedale del Wah non sposta il filtro ({r_basso:.3} vs {r_alto:.3})"
    );
}

#[test]
fn stomp_eq_grafico_esalta_una_banda() {
    let n = 24000;
    let s = noise(n, 0.4);
    let flat = run_l(audiofx::K_STOMP_BASE + 19, &[(4, 0.0)], &s);
    let boost = run_l(audiofx::K_STOMP_BASE + 19, &[(4, 24.0)], &s);
    let hi = |v: &[f32]| goertzel(&v[n / 2..], 1600.0);
    assert!(
        hi(&boost) > hi(&flat) * 2.0,
        "l'EQ Grafico non esalta la banda dei 1600 Hz ({:.4} vs {:.4})",
        hi(&flat),
        hi(&boost)
    );
}

#[test]
fn stomp_compressore_squash_riduce_il_livello() {
    let n = 24000;
    let s = sine(n, 200.0, 0.6);
    let off = run_l(audiofx::K_STOMP_BASE + 16, &[(0, 0.0)], &s);
    let on = run_l(audiofx::K_STOMP_BASE + 16, &[(0, 10.0)], &s);
    assert!(
        rms(&on[n / 2..]) < rms(&off[n / 2..]) * 0.9,
        "lo Squash non comprime ({:.4} vs {:.4})",
        rms(&on[n / 2..]),
        rms(&off[n / 2..])
    );
}

#[test]
fn stomp_tremolo_modula_ampiezza() {
    let n = 48000;
    let s = sine(n, 400.0, 0.5);
    let out = run_l(audiofx::K_STOMP_BASE + 32, &[(0, 6.0), (1, 100.0)], &s);
    let r = window_rms_ratio(&out[n / 2..], 1200);
    assert!(r < 0.5, "il tremolo non modula l'ampiezza (min/max {r:.3})");
}

#[test]
fn stomp_ottavatore_genera_un_ottava_sotto() {
    let n = 48000;
    let s = sine(n, 400.0, 0.5);
    let out = run_l(
        audiofx::K_STOMP_BASE + 33,
        &[(0, 10.0), (1, 0.0), (2, 0.0), (3, 0.0)],
        &s,
    );
    let sub = goertzel(&out[n / 2..], 200.0);
    let base = goertzel(&s[n / 2..], 200.0);
    assert!(
        sub > 0.02 && sub > base * 8.0,
        "l'Ottavatore non genera l'ottava sotto ({sub:.4} vs {base:.4})"
    );
}

#[test]
fn stomp_wham_trasporta_la_tonalita() {
    let n = 48000;
    let s = sine(n, 400.0, 0.5);
    // Pedale al massimo: +12 semitoni → 800 Hz.
    let up = run_l(audiofx::K_STOMP_BASE + 34, &[(0, 100.0), (1, 5.0), (2, 100.0)], &s);
    let h800 = goertzel(&up[n / 2..], 800.0);
    let h400 = goertzel(&up[n / 2..], 400.0);
    assert!(h800 > h400, "il Wham non alza la tonalità ({h800:.4} vs {h400:.4})");
}

// ── Pedalboard (Fase 24) ────────────────────────────────────────────────────

#[test]
fn pedalboard_vuoto_e_trasparente() {
    let n = 4800;
    let s = sine(n, 400.0, 0.5);
    let out = run_l(audiofx::K_PEDALBOARD, &[], &s);
    assert!(corr(&out, &s) > 0.999, "il Pedalboard vuoto altera il segnale ({:.4})", corr(&out, &s));
}

#[test]
fn pedalboard_applica_la_catena() {
    let n = 96000;
    let s = burst(n, 2400, 400.0, 0.5);
    let empty = run_l(audiofx::K_PEDALBOARD, &[], &s);
    // Slot 1 = Molla a Cassa (id 1 → selettore 2), con parametri di fabbrica.
    let board = run_l(audiofx::K_PEDALBOARD, &[(0, 2.0)], &s);
    let tail = n / 2;
    assert!(
        rms(&board[tail..]) > rms(&empty[tail..]) * 5.0 + 1e-4,
        "il Pedalboard non applica la molla in catena ({:.5} vs {:.5})",
        rms(&empty[tail..]),
        rms(&board[tail..])
    );
}

/// Pedaliera con uno slot, i parametri dello slot e le utility impostati.
fn board_with(
    slots: &[u8],
    params: &[Vec<f32>],
    bus: &[u8],
    macros: &[[f32; 2]],
) -> AudioFx {
    let mut f = AudioFx::default_of(audiofx::K_PEDALBOARD);
    if let AudioFx::Pedalboard { slots: s, params: p, bus: b, macros: m, .. } = &mut f {
        *s = slots.to_vec();
        *p = params.to_vec();
        *b = bus.to_vec();
        *m = macros.to_vec();
    }
    f
}

fn thd_at(v: &[f32], hz: f32) -> f32 {
    let h1 = goertzel(v, hz).max(1e-9);
    let h3 = goertzel(v, hz * 3.0);
    let h5 = goertzel(v, hz * 5.0);
    (h3 * h3 + h5 * h5).sqrt() / h1
}

#[test]
fn pedalboard_bus_a_e_b_instradano_i_pedali() {
    let n = 96000;
    let s = burst(n, 2400, 400.0, 0.5);
    let tail = n / 2;
    let spring = audiofx::pedal_defaults(1); // Molla a Cassa (id 1)
    let mixer_b = vec![2.0, 50.0, 50.0, 50.0]; // solo B
    let mixer_a = vec![0.0, 50.0, 50.0, 50.0]; // solo A
    // Molla sul bus B e Mixer solo B: coda di riverbero presente.
    let b = board_with(&[2, audiofx::BOARD_MIXER], &[spring.clone(), mixer_b.clone()], &[1, 0], &[]);
    let out_b = run_fx(&b, &s);
    // Molla sul bus A e Mixer solo A: stessa coda.
    let a = board_with(&[2, audiofx::BOARD_MIXER], &[spring.clone(), mixer_a.clone()], &[0, 0], &[]);
    let out_a = run_fx(&a, &s);
    // Molla sul bus B ma Mixer solo A: il segnale del bus B è scartato.
    let wrong = board_with(&[2, audiofx::BOARD_MIXER], &[spring, mixer_a], &[1, 0], &[]);
    let out_wrong = run_fx(&wrong, &s);
    let dry = run_l(audiofx::K_PEDALBOARD, &[], &s);
    assert!(rms(&out_b[tail..]) > rms(&dry[tail..]) * 5.0 + 1e-4, "bus B non elabora la molla");
    assert!(rms(&out_a[tail..]) > rms(&dry[tail..]) * 5.0 + 1e-4, "bus A non elabora la molla");
    assert!(
        rms(&out_wrong[tail..]) < rms(&out_b[tail..]) * 0.2,
        "il Mixer solo A non scarta il bus B ({:.5} vs {:.5})",
        rms(&out_wrong[tail..]),
        rms(&out_b[tail..])
    );
}

#[test]
fn pedalboard_splitter_per_frequenza() {
    let n = 48000;
    let mut s = sine(n, 200.0, 0.4);
    for (i, v) in s.iter_mut().enumerate() {
        *v += (std::f32::consts::TAU * 5000.0 * i as f32 / SR).sin() * 0.4;
    }
    // Splitter a 800 Hz, fuzz sul solo bus B, Mixer solo B.
    let f = board_with(
        &[audiofx::BOARD_SPLITTER, 5, audiofx::BOARD_MIXER],
        &[vec![1.0, 800.0], vec![10.0, 5.0], vec![2.0, 50.0, 50.0, 50.0]],
        &[0, 1, 0],
        &[],
    );
    let out = run_fx(&f, &s);
    let lo = goertzel(&out[n / 2..], 200.0);
    let hi = goertzel(&out[n / 2..], 5000.0);
    assert!(
        hi > lo * 4.0,
        "lo Splitter per frequenza non separa le bande (200 Hz {lo:.5}, 5 kHz {hi:.5})"
    );
}

#[test]
fn pedalboard_mixer_bilancia_i_bus() {
    let n = 48000;
    let mut s = sine(n, 200.0, 0.4);
    for (i, v) in s.iter_mut().enumerate() {
        *v += (std::f32::consts::TAU * 5000.0 * i as f32 / SR).sin() * 0.4;
    }
    let split = vec![1.0, 800.0];
    let f0 = board_with(
        &[audiofx::BOARD_SPLITTER, audiofx::BOARD_MIXER],
        &[split.clone(), vec![1.0, 0.0, 50.0, 50.0]],
        &[0, 0],
        &[],
    );
    let f100 = board_with(
        &[audiofx::BOARD_SPLITTER, audiofx::BOARD_MIXER],
        &[split, vec![1.0, 100.0, 50.0, 50.0]],
        &[0, 0],
        &[],
    );
    let o0 = run_fx(&f0, &s);
    let o100 = run_fx(&f100, &s);
    let (lo0, hi0) = (goertzel(&o0[n / 2..], 200.0), goertzel(&o0[n / 2..], 5000.0));
    let (lo1, hi1) = (goertzel(&o100[n / 2..], 200.0), goertzel(&o100[n / 2..], 5000.0));
    assert!(lo0 > hi0 * 4.0, "Mix 0 % non sceglie il bus A ({lo0:.5} vs {hi0:.5})");
    assert!(hi1 > lo1 * 4.0, "Mix 100 % non sceglie il bus B ({lo1:.5} vs {hi1:.5})");
}

#[test]
fn pedalboard_parametri_per_slot() {
    let n = 24000;
    let s = sine(n, 400.0, 0.6);
    // Slot 1 = Fuzz Dolce (id 4 → selettore 5), drive 0 e drive 10.
    let quiet = board_with(&[5], &[vec![0.0, 5.0]], &[0], &[]);
    let loud = board_with(&[5], &[vec![10.0, 5.0]], &[0], &[]);
    let t0 = thd_at(&run_fx(&quiet, &s)[n / 2..], 400.0);
    let t1 = thd_at(&run_fx(&loud, &s)[n / 2..], 400.0);
    assert!(t1 > t0 + 0.05, "i parametri dello slot non sono applicati ({t0:.3} → {t1:.3})");
}

#[test]
fn pedalboard_macro_controlla_il_parametro() {
    let n = 24000;
    let s = sine(n, 400.0, 0.6);
    let pedal = vec![5.0, 5.0];
    // Macro A → Slot 1, parametro 1 (Drive): 0 % e 100 %.
    let m0 = board_with(&[5], &[pedal.clone()], &[0], &[[1.0, 0.0]]);
    let m1 = board_with(&[5], &[pedal], &[0], &[[1.0, 100.0]]);
    let t0 = thd_at(&run_fx(&m0, &s)[n / 2..], 400.0);
    let t1 = thd_at(&run_fx(&m1, &s)[n / 2..], 400.0);
    assert!(t1 > t0 + 0.05, "la Macro non modula il Drive ({t0:.3} → {t1:.3})");
}

#[test]
fn distorsione_sovracampionata_riduce_l_alias() {
    use engine::effects::pedals::StompEngine;
    let n = 48000;
    let s = sine(n, 10000.0, 0.8);
    let mut on = StompEngine::new(SR);
    on.set_pedal(4, &[10.0, 5.0]); // Fuzz Dolce, drive massimo
    let mut off = on.clone();
    off.set_oversampling(false);
    let mut lo_on = s.clone();
    let mut ro_on = s.clone();
    let mut lo_off = s.clone();
    let mut ro_off = s.clone();
    let mut pos = 0;
    while pos < n {
        let end = (pos + BLOCK).min(n);
        on.process(&mut lo_on[pos..end], &mut ro_on[pos..end]);
        off.process(&mut lo_off[pos..end], &mut ro_off[pos..end]);
        pos = end;
    }
    // La terza armonica di 10 kHz (30 kHz) ricade a 18 kHz senza oversampling.
    let a_on = goertzel(&lo_on[n / 2..], 18000.0);
    let a_off = goertzel(&lo_off[n / 2..], 18000.0);
    assert!(
        a_off > a_on * 2.0 + 1e-4,
        "il sovracampionamento non riduce l'alias (18 kHz: {a_on:.5} vs {a_off:.5})"
    );
}

// ═══════════════════════════════════════════════════════════════════════════
// Multi-effetti e Mastering Assistant (Fase 24)
// ═══════════════════════════════════════════════════════════════════════════

/// Due sinusoidi indipendenti (L a 300 Hz, R a 700 Hz) per le prove stereo.
fn stereo_pair(n: usize, amp: f32) -> (Vec<f32>, Vec<f32>) {
    (sine(n, 300.0, amp), sine(n, 700.0, amp))
}

#[test]
fn phat_fx_la_distorsione_aggiunge_armoniche() {
    let n = 24000;
    let basso = thd(audiofx::K_PHAT_FX, &[(0, 0.0)], n);
    let alto = thd(audiofx::K_PHAT_FX, &[(0, 10.0)], n);
    assert!(alto > basso + 0.05, "distorsione ininfluente ({basso:.3} → {alto:.3})");
    assert!(alto > 0.1, "distorsione debole: THD {alto:.3}");
}

#[test]
fn phat_fx_il_filtro_taglia_gli_acuti() {
    let n = 24000;
    let s = sine(n, 6000.0, 0.6);
    // Passa-basso (tipo 0): filtro aperto (10) contro chiuso (3).
    let aperto = run_l(audiofx::K_PHAT_FX, &[(0, 0.0), (3, 10.0)], &s);
    let chiuso = run_l(audiofx::K_PHAT_FX, &[(0, 0.0), (3, 3.0)], &s);
    let ta = &aperto[n / 2..];
    let tc = &chiuso[n / 2..];
    assert!(
        goertzel(tc, 6000.0) < goertzel(ta, 6000.0) * 0.3 + 1e-4,
        "il filtro non attenua gli acuti ({:.4} vs {:.4})",
        goertzel(ta, 6000.0),
        goertzel(tc, 6000.0)
    );
}

#[test]
fn phat_fx_l_esaltatore_di_bassi_esalta_i_bassi() {
    let n = 24000;
    let s = sine(n, 80.0, 0.5);
    let spento = run_l(audiofx::K_PHAT_FX, &[(0, 0.0), (6, 0.0)], &s);
    let acceso = run_l(audiofx::K_PHAT_FX, &[(0, 0.0), (6, 10.0)], &s);
    let a = goertzel(&spento[n / 2..], 80.0);
    let b = goertzel(&acceso[n / 2..], 80.0);
    assert!(b > a * 1.5 + 1e-4, "l'esaltatore di bassi è ininfluente ({a:.4} → {b:.4})");
}

#[test]
fn phat_fx_il_compressore_riduce_il_livello() {
    let n = 24000;
    let s = sine(n, 300.0, 0.9);
    let spento = run_l(audiofx::K_PHAT_FX, &[(0, 0.0), (7, 0.0)], &s);
    let acceso = run_l(audiofx::K_PHAT_FX, &[(0, 0.0), (7, 10.0)], &s);
    assert!(
        rms(&acceso[n / 2..]) < rms(&spento[n / 2..]) * 0.9,
        "il compressore non riduce il livello ({:.4} vs {:.4})",
        rms(&spento[n / 2..]),
        rms(&acceso[n / 2..])
    );
}

#[test]
fn phat_fx_lfo_modula_un_parametro() {
    let n = 48000;
    let s = sine(n, 440.0, 0.3);
    // LFO 1 → Uscita, profondità massima, 4 Hz.
    let mut p = vec![(0, 0.0), (12, -20.0)];
    let fermo = run_l(audiofx::K_PHAT_FX, &p, &s);
    p.extend([(38, 1.0), (40, 12.0), (44, 10.0), (41, 4.0)]);
    let modulato = run_l(audiofx::K_PHAT_FX, &p, &s);
    // Il livello deve oscillare molto più che senza LFO.
    let spread = |v: &[f32]| {
        let mut lo = f32::MAX;
        let mut hi = 0.0f32;
        for w in v.chunks(1000) {
            let r = rms(w);
            lo = lo.min(r);
            hi = hi.max(r);
        }
        hi / lo.max(1e-9)
    };
    assert!(spread(&fermo) < 1.2, "senza LFO il livello è già instabile");
    assert!(
        spread(&modulato) > 3.0,
        "l'LFO non modula l'uscita (rapporto {:.2})",
        spread(&modulato)
    );
}

#[test]
fn phat_fx_envelope_follower_modula() {
    let n = 24000;
    let s = sine(n, 440.0, 0.5);
    let spento = run_l(audiofx::K_PHAT_FX, &[(0, 0.0), (12, -20.0)], &s);
    // Inviluppo → Uscita, profondità massima, attacco/rilascio rapidi.
    let acceso = run_l(
        audiofx::K_PHAT_FX,
        &[(0, 0.0), (12, -20.0), (33, 1.0), (34, 12.0), (37, 10.0)],
        &s,
    );
    let a = rms(&spento[n / 2..]);
    let b = rms(&acceso[n / 2..]);
    assert!(b > a * 2.0, "l'envelope follower non modula ({a:.4} → {b:.4})");
}

#[test]
fn phat_fx_xy_pad_modula() {
    let n = 24000;
    let s = sine(n, 440.0, 0.3);
    let centro = run_l(
        audiofx::K_PHAT_FX,
        &[(0, 0.0), (12, -24.0), (52, 1.0), (53, 12.0), (54, 100.0), (62, 50.0)],
        &s,
    );
    let alto = run_l(
        audiofx::K_PHAT_FX,
        &[(0, 0.0), (12, -24.0), (52, 1.0), (53, 12.0), (54, 100.0), (62, 100.0)],
        &s,
    );
    let a = rms(&centro[n / 2..]);
    let b = rms(&alto[n / 2..]);
    assert!(b > a * 4.0, "il pad XY non modula ({a:.4} → {b:.4})");
}

#[test]
fn phat_fx_il_bandpass_taglia_fuori_banda() {
    let n = 24000;
    let basso = sine(n, 300.0, 0.5);
    let acuto = sine(n, 5000.0, 0.5);
    let spento = run_l(audiofx::K_PHAT_FX, &[(0, 0.0)], &acuto);
    let acceso = run_l(
        audiofx::K_PHAT_FX,
        &[(0, 0.0), (19, 1.0), (21, 3.0), (22, 5.0)],
        &acuto,
    );
    assert!(
        goertzel(&acceso[n / 2..], 5000.0) < goertzel(&spento[n / 2..], 5000.0) * 0.2,
        "il bandpass non taglia fuori banda"
    );
    // Dentro la banda (≈ 160–630 Hz) il segnale passa.
    let dentro = run_l(
        audiofx::K_PHAT_FX,
        &[(0, 0.0), (19, 1.0), (21, 3.0), (22, 5.0)],
        &basso,
    );
    assert!(
        goertzel(&dentro[n / 2..], 300.0) > 0.1,
        "il bandpass attenua anche dentro la banda"
    );
}

#[test]
fn phat_fx_il_limitatore_contiene_il_picco() {
    let n = 24000;
    let s = sine(n, 440.0, 0.8);
    // Ingresso +24 dB: il segnale arriverebbe a ≈ 12,6.
    let duro = run_l(audiofx::K_PHAT_FX, &[(0, 0.0), (65, 24.0), (64, 2.0)], &s);
    let morbido = run_l(audiofx::K_PHAT_FX, &[(0, 0.0), (65, 24.0), (64, 1.0)], &s);
    assert!(peak(&duro) <= 0.981, "limitatore hard: picco {:.3}", peak(&duro));
    assert!(peak(&morbido) <= 1.001, "limitatore soft: picco {:.3}", peak(&morbido));
}

#[test]
fn phat_fx_l_ordine_delle_unita_cambia_il_suono() {
    let n = 24000;
    let s = sine(n, 220.0, 0.4);
    let dist_prima = run_l(
        audiofx::K_PHAT_FX,
        &[(0, 8.0), (3, 4.0), (66, 2.0), (67, 1.0), (68, 3.0), (69, 4.0), (70, 5.0), (71, 0.0)],
        &s,
    );
    let filtro_prima = run_l(
        audiofx::K_PHAT_FX,
        &[(0, 8.0), (3, 4.0), (66, 1.0), (67, 2.0), (68, 3.0), (69, 4.0), (70, 5.0), (71, 0.0)],
        &s,
    );
    assert!(
        corr(&dist_prima, &filtro_prima) < 0.995,
        "l'ordine delle unità non ha effetto"
    );
}

#[test]
fn phat_fx_i_tipi_di_distorsione_sono_diversi() {
    let n = 24000;
    let s = sine(n, 440.0, 0.5);
    let soft = run_l(audiofx::K_PHAT_FX, &[(0, 8.0), (13, 0.0)], &s);
    let crush = run_l(audiofx::K_PHAT_FX, &[(0, 8.0), (13, 7.0)], &s);
    assert!(
        corr(&soft, &crush) < 0.99,
        "i tipi di distorsione suonano uguali"
    );
    // Il bitcrusher aggiunge rumore di quantizzazione a banda larga.
    let q = goertzel(&crush[n / 2..], 3000.0);
    let s = goertzel(&soft[n / 2..], 3000.0);
    assert!(q > s * 1.5, "il bitcrusher non quantizza ({s:.4} → {q:.4})");
}

#[test]
fn remix_fx_il_gater_segue_il_tempo() {
    let n = 24000;
    let s = sine(n, 220.0, 0.5);
    // 1/4 (divisione 2): primo mezzo ciclo chiuso per 6000 campioni.
    let lento = run_l(
        audiofx::K_REMIX_FX,
        &[(6, 100.0), (12, 2.0), (13, 0.0)],
        &s,
    );
    // 1/32 (divisione 5): il gate si riapre dopo ~375 campioni.
    let veloce = run_l(
        audiofx::K_REMIX_FX,
        &[(6, 100.0), (12, 5.0), (13, 0.0)],
        &s,
    );
    let a = rms(&lento[..4000]);
    let b = rms(&veloce[..4000]);
    assert!(
        b > a * 3.0 + 1e-4,
        "il gater non segue la divisione ({a:.4} vs {b:.4})"
    );
}

#[test]
fn remix_fx_il_gater_aggiunge_rumore() {
    let n = 12000;
    let silenzio = vec![0.0f32; n];
    let mut p = vec![(6, 100.0), (12, 3.0), (13, 0.0)];
    let pulito = run_l(audiofx::K_REMIX_FX, &p, &silenzio);
    p[2].1 = 100.0;
    let rumoroso = run_l(audiofx::K_REMIX_FX, &p, &silenzio);
    assert!(rms(&pulito) < 1e-6, "senza rumore l'uscita deve essere muta");
    assert!(rms(&rumoroso) > 0.002, "il rumore del gater non è stato iniettato");
}

#[test]
fn remix_fx_il_reverse_riproduce_al_contrario() {
    let n = 24000;
    // Rampa crescente.
    let s: Vec<f32> = (0..n).map(|i| i as f32 / n as f32).collect();
    // 1/8 = 0,5 beat = 12000 campioni a 120 BPM: il secondo blocco è il
    // primo riprodotto al contrario.
    let out = run_l(audiofx::K_REMIX_FX, &[(8, 1.0), (15, 3.0)], &s);
    let a = rms(&out[12000..13500]);
    let b = rms(&out[22500..24000]);
    assert!(a > 0.05, "il reverse non produce uscita ({a:.4})");
    assert!(
        a > b * 3.0,
        "il blocco invertito non è decrescente ({a:.4} vs {b:.4})"
    );
}

#[test]
fn remix_fx_il_filtro_scurisce() {
    let n = 24000;
    let s = sine(n, 6000.0, 0.6);
    let aperto = run_l(audiofx::K_REMIX_FX, &[(1, 100.0)], &s);
    let chiuso = run_l(audiofx::K_REMIX_FX, &[(1, 20.0)], &s);
    assert!(
        goertzel(&chiuso[n / 2..], 6000.0) < goertzel(&aperto[n / 2..], 6000.0) * 0.3 + 1e-4,
        "il filtro del Remix FX non attenua gli acuti"
    );
}

#[test]
fn remix_fx_il_gater_modula_l_ampiezza() {
    let n = 24000;
    let s = sine(n, 300.0, 0.7);
    let spento = run_l(audiofx::K_REMIX_FX, &[(6, 0.0)], &s);
    let acceso = run_l(audiofx::K_REMIX_FX, &[(6, 100.0)], &s);
    let r0 = window_rms_ratio(&spento[n / 2..], 512);
    let r1 = window_rms_ratio(&acceso[n / 2..], 512);
    assert!(r1 < r0 * 0.8, "il Gater non modula l'ampiezza ({r0:.3} → {r1:.3})");
}

#[test]
fn remix_fx_l_orbita_separa_i_canali() {
    let n = 24000;
    let (l, r) = stereo_pair(n, 0.6);
    // Pad sinistro = Orbita (tipo 2), profondità Y = 100 %.
    let (lo, ro) = run_stereo(audiofx::K_REMIX_FX, &[(0, 2.0), (2, 100.0)], &l, &r);
    let c = corr(&lo[n / 2..], &ro[n / 2..]);
    assert!(c.abs() < 0.5, "l'orbita non separa i canali (correlazione {c:.3})");
}

#[test]
fn remix_fx_il_downsampler_alter_a_il_segnale() {
    let n = 24000;
    let s = sine(n, 300.0, 0.7);
    let pulito = run_l(audiofx::K_REMIX_FX, &[(7, 0.0)], &s);
    let crudo = run_l(audiofx::K_REMIX_FX, &[(7, 100.0)], &s);
    let diff: Vec<f32> = crudo.iter().zip(&pulito).map(|(a, b)| a - b).collect();
    assert!(
        rms(&diff[n / 2..]) > 0.02,
        "il Downsampler non altera il segnale ({:.4})",
        rms(&diff[n / 2..])
    );
}

/// Elabora un `AudioFx` già costruito su due canali identici e restituisce L e R.
fn run_fx_stereo(f: &AudioFx, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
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
    (l, r)
}

/// Step FX con il primo modulatore impostato su `target` e passi alternati.
fn step_fx_mod(target: u8, depth: f32, hi: f32, lo: f32, on: bool) -> AudioFx {
    let mut f = AudioFx::default_of(audiofx::K_STEP_FX);
    if let AudioFx::StepFx { params, .. } = &mut f {
        // Isola il modulatore: niente chorus, che decorrella i canali.
        params.modfx_on = false;
        let m = &mut params.mods[0];
        m.on = on;
        m.target = target;
        m.depth = depth;
        m.steps = 16;
        for (i, v) in m.levels.iter_mut().enumerate() {
            *v = if i % 2 == 0 { hi } else { lo };
        }
    }
    f
}

#[test]
fn step_fx_il_gate_del_modulatore_modula_l_ampiezza() {
    let n = 48000;
    let s = sine(n, 300.0, 0.8);
    let spento = run_fx(&step_fx_mod(22, 100.0, 100.0, 0.0, false), &s);
    let acceso = run_fx(&step_fx_mod(22, 100.0, 100.0, 0.0, true), &s);
    let r0 = window_rms_ratio(&spento[n / 2..], 1200);
    let r1 = window_rms_ratio(&acceso[n / 2..], 1200);
    assert!(r1 < r0 * 0.6, "il gate a passi è ininfluente ({r0:.3} → {r1:.3})");
}

#[test]
fn step_fx_il_pan_del_modulatore_separa_i_canali() {
    let n = 48000;
    let s = sine(n, 300.0, 0.6);
    let (lo, ro) = run_fx_stereo(&step_fx_mod(23, 100.0, 100.0, 0.0, true), &s);
    let (l0, r0) = run_fx_stereo(&step_fx_mod(23, 100.0, 100.0, 0.0, false), &s);
    let c1 = corr(&lo[n / 2..], &ro[n / 2..]);
    let c0 = corr(&l0[n / 2..], &r0[n / 2..]);
    assert!(c0 > 0.95, "senza modulazione i canali dovrebbero coincidere ({c0:.3})");
    assert!(c1.abs() < c0.abs() * 0.5, "il pan a passi non separa i canali ({c0:.3} → {c1:.3})");
}

#[test]
fn step_fx_il_filtro_a_passi_scurisce() {
    let n = 24000;
    let s = sine(n, 6000.0, 0.6);
    let spento = run_l(audiofx::K_STEP_FX, &[(24, 1.0), (26, 18000.0)], &s);
    let acceso = run_l(audiofx::K_STEP_FX, &[(24, 1.0), (26, 300.0)], &s);
    assert!(
        goertzel(&acceso[n / 2..], 6000.0) < goertzel(&spento[n / 2..], 6000.0) * 0.6 + 1e-4,
        "il filtro a passi non attenua gli acuti"
    );
}

/// Imposta il parametro di sezione `idx` (15–30) su tutte le sezioni del
/// pattern attivo: si seleziona ogni sezione (indice 7) e si scrive il valore.
fn bb_all(idx: u8, v: f32) -> Vec<(u8, f32)> {
    let mut p = Vec::new();
    for k in 0..8u8 {
        p.push((7, k as f32));
        p.push((idx, v));
    }
    p
}

/// Imposta il parametro `idx` con valori alternati su otto sezioni.
fn bb_alt(idx: u8, a: f32, b: f32) -> Vec<(u8, f32)> {
    let mut p = Vec::new();
    for k in 0..8u8 {
        p.push((7, k as f32));
        p.push((idx, if k % 2 == 0 { a } else { b }));
    }
    p
}

#[test]
fn beat_breaker_neutro_a_valore_zero() {
    let n = 24000;
    let s = sine(n, 300.0, 0.7);
    let out = run_l(audiofx::K_BEAT_BREAKER, &[], &s);
    assert!(corr(&out[n / 2..], &s[n / 2..]) > 0.99, "Beat Breaker non neutro ({:.4})", corr(&out[n / 2..], &s[n / 2..]));
}

#[test]
fn beat_breaker_il_volume_crea_gradini() {
    let n = 48000;
    let s = sine(n, 300.0, 0.8);
    // Volume alternato 100/0 sulle otto sezioni: l'inviluppo deve "gradinare".
    let spento = run_l(audiofx::K_BEAT_BREAKER, &bb_all(25, 100.0), &s);
    let acceso = run_l(audiofx::K_BEAT_BREAKER, &bb_alt(25, 100.0, 0.0), &s);
    let r0 = window_rms_ratio(&spento[n / 2..], 1500);
    let r1 = window_rms_ratio(&acceso[n / 2..], 1500);
    assert!(r1 < r0 * 0.7, "il modo Volume non crea gradini ({r0:.3} → {r1:.3})");
}

#[test]
fn beat_breaker_il_taglio_scurisce() {
    let n = 48000;
    let s = sine(n, 6000.0, 0.6);
    // Cutoff 15 % ≈ 56 Hz su tutte le sezioni: i 6 kHz devono sparire.
    let spento = run_l(audiofx::K_BEAT_BREAKER, &bb_all(21, 100.0), &s);
    let acceso = run_l(audiofx::K_BEAT_BREAKER, &bb_all(21, 15.0), &s);
    assert!(
        goertzel(&acceso[n / 2..], 6000.0) < goertzel(&spento[n / 2..], 6000.0) * 0.8 + 1e-4,
        "il modo Taglio non attenua gli acuti"
    );
}

#[test]
fn beat_breaker_il_pan_separa_i_canali() {
    let n = 48000;
    // Stesso segnale sui due canali: senza pan la correlazione è 1, con il pan
    // alternato le sezioni finiscono su un solo canale per volta.
    let s = sine(n, 300.0, 0.6);
    let (lo, ro) = run_stereo(audiofx::K_BEAT_BREAKER, &bb_alt(28, -100.0, 100.0), &s, &s);
    let (l0, r0) = run_stereo(audiofx::K_BEAT_BREAKER, &bb_all(28, 0.0), &s, &s);
    let c1 = corr(&lo[n / 2..], &ro[n / 2..]);
    let c0 = corr(&l0[n / 2..], &r0[n / 2..]);
    assert!(c0 > 0.95, "senza pan i canali dovrebbero coincidere ({c0:.3})");
    assert!(c1.abs() < c0.abs() * 0.5, "il modo Pan non separa i canali ({c0:.3} → {c1:.3})");
}

/// Pendenza media di un tratto (differenza media fra campioni consecutivi).
fn slope(v: &[f32]) -> f32 {
    if v.len() < 2 {
        return 0.0;
    }
    v.windows(2).map(|w| w[1] - w[0]).sum::<f32>() / (v.len() - 1) as f32
}

#[test]
fn beat_breaker_la_velocita_invertita_legge_al_contrario() {
    let n = 48000;
    // Rampa crescente: in avanti l'uscita sale, a −100 % scende.
    let ramp: Vec<f32> = (0..n).map(|i| (i as f32 / n as f32) * 1.6 - 0.8).collect();
    let mut fwd = vec![(2, 1.0), (3, 0.0)];
    fwd.extend(bb_all(17, 100.0));
    let mut rev = vec![(2, 1.0), (3, 0.0)];
    rev.extend(bb_all(17, -100.0));
    let a = run_l(audiofx::K_BEAT_BREAKER, &fwd, &ramp);
    let b = run_l(audiofx::K_BEAT_BREAKER, &rev, &ramp);
    // Sezione 4: campioni 12000–15000 (loop di una battuta = 24000).
    let sa = slope(&a[12200..14800]);
    let sb = slope(&b[12200..14800]);
    assert!(sa > 0.0, "in avanti la rampa non sale ({sa:.2e})");
    assert!(sb < 0.0, "a velocità invertita la rampa non scende ({sb:.2e})");
}

#[test]
fn beat_breaker_il_repeat_ripete_la_sezione() {
    let n = 48000;
    let s = noise(n, 0.5);
    // Con Repeat 4 i quattro quarti della sezione leggono lo stesso materiale.
    let mut rep = vec![(2, 1.0), (3, 0.0)];
    rep.extend(bb_all(19, 4.0));
    let mut one = vec![(2, 1.0), (3, 0.0)];
    one.extend(bb_all(19, 1.0));
    let a = run_l(audiofx::K_BEAT_BREAKER, &rep, &s);
    let b = run_l(audiofx::K_BEAT_BREAKER, &one, &s);
    let diff = |v: &[f32]| -> f32 {
        let (p, _q) = (12200, 12700);
        (0..500).map(|i| (v[p + i] - v[p + 750 + i]).abs()).fold(0.0f32, f32::max)
    };
    assert!(diff(&a) < 0.02, "con Repeat 4 i quarti non coincidono ({:.3})", diff(&a));
    assert!(diff(&b) > 0.2, "senza Repeat i quarti non dovrebbero coincidere ({:.3})", diff(&b));
}

#[test]
fn beat_breaker_lo_snap_aggancia_alla_griglia() {
    use engine::effects::multifx::BeatBreakerParams;
    let mut p = BeatBreakerParams::default();
    p.sel = 0;
    p.snap_out = 3; // quarti
    p.snap_in = 3;
    let mut s = p.cur();
    s.ob = 0.37;
    s.ib = 0.62;
    p.set_cur(s);
    p.snap_slice();
    let s = p.cur();
    assert!((s.ob - 0.25).abs() < 1e-4, "Output Beat non agganciato: {}", s.ob);
    assert!((s.ib - 0.5).abs() < 1e-4, "Input Beat non agganciato: {}", s.ib);
}

#[test]
fn beat_breaker_la_randomizzazione_rispetta_le_probabilita() {
    use engine::effects::multifx::BeatBreakerParams;
    let mut p = BeatBreakerParams::default();
    p.rnd_multiple = true;
    p.rnd_prob = [0.0; 7];
    let before = p.pats[0].slices.clone();
    p.randomize();
    assert_eq!(before, p.pats[0].slices, "probabilità 0 non deve cambiare le sezioni");
    p.rnd_prob = [100.0; 7];
    p.rnd_int = [100.0; 7];
    p.randomize();
    assert_ne!(before, p.pats[0].slices, "la randomizzazione non cambia le sezioni");
}

#[test]
fn beat_breaker_il_declick_ammorbidisce_i_bordi() {
    let n = 48000;
    // Segnale costante: l'unica variazione sono le dissolvenze ai bordi.
    let s = vec![0.5f32; n];
    let mut on = vec![(2, 1.0)];
    on.extend(bb_all(0, 0.0));
    on.push((3, 100.0));
    let mut off = vec![(2, 1.0)];
    off.extend(bb_all(0, 0.0));
    off.push((3, 0.0));
    let a = run_l(audiofx::K_BEAT_BREAKER, &on, &s);
    let b = run_l(audiofx::K_BEAT_BREAKER, &off, &s);
    // Bordo fra sezione 0 e 1: 3000 campioni (loop di una battuta).
    let mn = |v: &[f32]| v[3000..3300].iter().fold(f32::INFINITY, |m, x| m.min(x.abs()));
    assert!(mn(&a) < 0.1, "De-Click assente al bordo ({:.3})", mn(&a));
    assert!(mn(&b) > 0.4, "senza De-Click il bordo non deve dissolversi ({:.3})", mn(&b));
}

#[test]
fn beat_breaker_il_bypass_below_lascia_passare_i_bassi() {
    let n = 48000;
    let s = sine(n, 100.0, 0.6);
    let mut spento = vec![(2, 1.0)];
    spento.extend(bb_all(21, 0.0));
    spento.push((4, 20.0));
    let mut acceso = vec![(2, 1.0)];
    acceso.extend(bb_all(21, 0.0));
    acceso.push((4, 500.0));
    let a = run_l(audiofx::K_BEAT_BREAKER, &spento, &s);
    let b = run_l(audiofx::K_BEAT_BREAKER, &acceso, &s);
    let g0 = goertzel(&a[n / 2..], 100.0);
    let g1 = goertzel(&b[n / 2..], 100.0);
    assert!(g1 > g0 * 1.5 + 1e-4, "Bypass Below non preserva i bassi ({g0:.4} → {g1:.4})");
}

#[test]
fn beat_breaker_il_pattern_off_passa_il_segnale() {
    let n = 24000;
    let s = noise(n, 0.5);
    let out = run_l(audiofx::K_BEAT_BREAKER, &[(1, 1.0)], &s);
    let d = out.iter().zip(&s).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(d < 1e-6, "Pattern Off non passa il segnale ({d:.2e})");
}

#[test]
fn beat_breaker_i_dieci_pattern_sono_diversi() {
    let n = 24000;
    let s = noise(n, 0.5);
    let a = run_l(audiofx::K_BEAT_BREAKER, &[], &s);
    let b = run_l(audiofx::K_BEAT_BREAKER, &[(0, 1.0)], &s);
    assert!(corr(&a[n / 2..], &b[n / 2..]) < 0.5, "i pattern 1 e 2 coincidono");
}

#[test]
fn mastering_excite_aggiunge_armoniche() {
    let n = 48000;
    let s = sine(n, 4000.0, 0.5);
    // Loudness fisso così il guadagno automatico non maschera l'Excite.
    let spento = run_l(audiofx::K_MASTERING, &[(2, 0.0), (3, 0.0)], &s);
    let acceso = run_l(audiofx::K_MASTERING, &[(2, 0.0), (3, 1.0)], &s);
    let h0 = goertzel(&spento[n / 2..], 12000.0);
    let h1 = goertzel(&acceso[n / 2..], 12000.0);
    let f0 = goertzel(&spento[n / 2..], 4000.0).max(1e-6);
    let f1 = goertzel(&acceso[n / 2..], 4000.0).max(1e-6);
    assert!(
        h1 / f1 > h0 / f0 * 1.5,
        "Excite non aggiunge armoniche (rapporto {:.4} → {:.4})",
        h0 / f0,
        h1 / f1
    );
}

#[test]
fn mastering_la_larghezza_modifica_lo_stereo() {
    let n = 24000;
    let (l, r) = stereo_pair(n, 0.6);
    let (l0, r0) = run_stereo(audiofx::K_MASTERING, &[(4, 100.0)], &l, &r);
    let (l1, r1) = run_stereo(audiofx::K_MASTERING, &[(4, 200.0)], &l, &r);
    let c0 = corr(&l0[n / 2..], &r0[n / 2..]);
    let c1 = corr(&l1[n / 2..], &r1[n / 2..]);
    assert!(c1 < c0 - 0.2, "la larghezza non amplia lo stereo ({c0:.3} → {c1:.3})");
}

#[test]
fn mastering_auto_eq_riduce_il_basso_dominante() {
    let n = 96000;
    let s = sine(n, 100.0, 0.8);
    // Loudness fisso (0) così il guadagno automatico non maschera l'EQ.
    let spento = run_l(audiofx::K_MASTERING, &[(1, 0.0), (2, 0.0)], &s);
    let acceso = run_l(audiofx::K_MASTERING, &[(1, 100.0), (2, 0.0)], &s);
    let a = goertzel(&spento[n / 2..], 100.0);
    let b = goertzel(&acceso[n / 2..], 100.0);
    assert!(b < a * 0.85, "l'Auto EQ non riduce il basso dominante ({a:.4} → {b:.4})");
}

#[test]
fn mastering_il_carattere_valvola_aggiunge_armoniche() {
    let n = 24000;
    let s = sine(n, 300.0, 0.8);
    let pulito = run_l(audiofx::K_MASTERING, &[(0, 0.0)], &s);
    let valvola = run_l(audiofx::K_MASTERING, &[(0, 1.0)], &s);
    let t = |v: &[f32]| {
        let h1 = goertzel(&v[n / 2..], 300.0).max(1e-6);
        (goertzel(&v[n / 2..], 600.0) + goertzel(&v[n / 2..], 900.0)) / h1
    };
    assert!(t(&valvola) > t(&pulito) + 0.02, "il carattere Valvola non aggiunge armoniche");
}

/// Elabora a blocchi su uno slot di lettura dedicato, così le misure scritte in
/// `FX_SPEC`/`FX_CURVE`/`FX_READ` non interferiscono con gli altri test.
fn run_at(
    ti: usize,
    kind: u8,
    params: &[(u8, f32)],
    l: &[f32],
    r: &[f32],
) -> (Vec<f32>, Vec<f32>) {
    let mut fx = FxEffState::default();
    let f = make(kind, params);
    let mut lo = l.to_vec();
    let mut ro = r.to_vec();
    let n = l.len().min(r.len());
    let mut pos = 0;
    while pos < n {
        let end = (pos + BLOCK).min(n);
        fx.process(ti, &mut lo[pos..end], &mut ro[pos..end], SR, std::slice::from_ref(&f));
        pos = end;
    }
    (lo, ro)
}

#[test]
fn mastering_lo_spettro_e_la_curva_sono_popolati() {
    let n = 48000;
    let s = sine(n, 1000.0, 0.5);
    // EQ personalizzato con +6 dB sui bassi: la curva non è piatta.
    let _ = run_at(55, audiofx::K_MASTERING, &[(7, 1.0), (9, 6.0)], &s, &s);
    let spec = audiofx::fx_spec(55, 0);
    let top = spec.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    assert!(top > -20.0, "spettro vuoto (massimo {top:.1} dB)");
    // La banda più energica deve essere quella che contiene 1 kHz.
    let k = (31.0 * ((1000.0f32 / 40.0).ln() / (20000.0f32 / 40.0).ln())) as usize;
    let mut best = 0usize;
    for (i, v) in spec.iter().enumerate() {
        if *v > spec[best] {
            best = i;
        }
    }
    assert!(best.abs_diff(k) <= 2, "picco spettrale in banda {best}, atteso {k}");
    let curve = audiofx::fx_curve(55, 0);
    assert!(curve[0] > 3.0, "la curva EQ non esalta i bassi ({:.2} dB)", curve[0]);
    assert!(curve[63].abs() < 3.0, "la curva EQ altera anche gli acuti ({:.2} dB)", curve[63]);
}

#[test]
fn mastering_le_misure_di_loudness_e_correlazione_sono_scritte() {
    let n = 48000;
    let s = sine(n, 500.0, 0.5);
    let _ = run_at(56, audiofx::K_MASTERING, &[(2, 5.0)], &s, &s);
    let m = audiofx::fx_read(56, 0, audiofx::R_LUFS_M);
    let sh = audiofx::fx_read(56, 0, audiofx::R_LUFS_S);
    let i = audiofx::fx_read(56, 0, audiofx::R_LUFS_I);
    assert!(m > -30.0 && m < 0.0, "loudness momentanea fuori scala: {m:.1}");
    assert!(sh > -40.0 && sh < 0.0, "loudness breve fuori scala: {sh:.1}");
    assert!(i > -40.0 && i < 0.0, "loudness integrata fuori scala: {i:.1}");
    let c = audiofx::fx_read(56, 0, audiofx::R_CORR);
    assert!(c > 0.9, "correlazione con canali identici: {c:.3}");
    // Canali opposti: la correlazione deve essere negativa.
    let inv: Vec<f32> = s.iter().map(|x| -x).collect();
    let _ = run_at(57, audiofx::K_MASTERING, &[(2, 5.0)], &s, &inv);
    let c2 = audiofx::fx_read(57, 0, audiofx::R_CORR);
    assert!(c2 < -0.9, "correlazione con canali opposti: {c2:.3}");
}





