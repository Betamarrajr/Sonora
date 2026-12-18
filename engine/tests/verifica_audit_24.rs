//! Verifica indipendente delle correzioni della Fase 24 (e di alcuni effetti delle
//! Fasi 22–23) trovate con l'audit dei parametri: ogni prova misura l'uscita.

use engine::audiofx::{self, AudioFx, FxEffState};

const SR: f32 = 48000.0;

fn sine(n: usize, hz: f32, a: f32) -> Vec<f32> {
    (0..n).map(|i| (i as f32 * hz * std::f32::consts::TAU / SR).sin() * a).collect()
}

fn noise(n: usize, a: f32) -> Vec<f32> {
    let mut s: u32 = 0x2468_ace1;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            ((s >> 8) as f32 / 8388608.0 - 1.0) * a
        })
        .collect()
}

fn fx(kind: u8, set: &[(u8, f32)]) -> AudioFx {
    let mut f = AudioFx::default_of(kind);
    for &(i, v) in set {
        f.set_param(i, v);
    }
    f
}

fn run2(f: &AudioFx, l: &[f32], r: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut st = FxEffState::default();
    let (mut l, mut r) = (l.to_vec(), r.to_vec());
    let mut p = 0;
    while p < l.len() {
        let e = (p + 256).min(l.len());
        st.process(0, &mut l[p..e], &mut r[p..e], SR, std::slice::from_ref(f));
        p = e;
    }
    (l, r)
}

fn run(f: &AudioFx, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
    run2(f, x, x)
}

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
}

fn maxdiff(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max)
}

fn finite(o: &(Vec<f32>, Vec<f32>)) -> bool {
    o.0.iter().chain(o.1.iter()).all(|x| x.is_finite())
}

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

const STOMP: u8 = 78;

/// Spin Box: prima la linea di ritardo non veniva mai scritta (uscita = 0,3 × ingresso,
/// tutti i controlli morti). Ora il rotore modula e Slow/Brake/Fast cambiano il suono.
#[test]
fn spin_box_rotore_vivo() {
    let x = sine(48000, 440.0, 0.4);
    let k = STOMP + 29;
    let fast = run(&fx(k, &[(5, 2.0)]), &x);
    let brake = run(&fx(k, &[(5, 1.0)]), &x);
    let slow = run(&fx(k, &[(5, 0.0)]), &x);
    assert!(rms(&fast.0[24000..]) > 0.1, "Spin Box quasi muto");
    assert!(maxdiff(&fast.0[24000..], &brake.0[24000..]) > 0.05, "Fast = Brake");
    assert!(maxdiff(&slow.0[24000..], &brake.0[24000..]) > 0.02, "Slow = Brake");
    // Response: con risposta lenta il rotore non è ancora a regime.
    let lenta = run(&fx(k, &[(5, 2.0), (2, 10.0)]), &x);
    assert!(maxdiff(&lenta.0[..24000], &fast.0[..24000]) > 0.02, "Response senza effetto");
    for (i, v) in [(0u8, 3.0f32), (3, 10.0), (4, 1.0)] {
        let o = run(&fx(k, &[(i, v)]), &x);
        assert!(maxdiff(&o.0, &fast.0) > 1e-3, "parametro {i} senza effetto");
    }
}

/// Filtri dei pedali: lo stesso biquad processava L e R (stato condiviso), quindi con
/// L = R la risposta si spostava di un'ottava. Ora la banda da 800 Hz dell'EQ grafico
/// alza davvero gli 800 Hz e L = R.
#[test]
fn pedale_eq_grafico_banda_giusta_e_canali_separati() {
    let k = STOMP + 19;
    let x = sine(24000, 800.0, 0.1);
    let o = run(&fx(k, &[(3, 12.0)]), &x);
    let g = rms(&o.0[12000..]) / rms(&x[12000..]);
    assert!(g > 3.0, "+12 dB a 800 Hz misurati come ×{g:.2}");
    assert!(maxdiff(&o.0, &o.1) < 1e-6, "L e R diversi con ingresso mono");
    let x2 = sine(24000, 400.0, 0.1);
    let o2 = run(&fx(k, &[(3, 12.0)]), &x2);
    let g2 = rms(&o2.0[12000..]) / rms(&x2[12000..]);
    assert!(g2 < g * 0.7, "la banda 800 Hz alza troppo i 400 Hz (×{g2:.2})");
}

/// Phaze 2: con feedback al massimo l'uscita esplodeva (NaN). Order e Tone ora agiscono.
#[test]
fn phaze2_stabile_e_controlli_vivi() {
    let k = STOMP + 24;
    let x = noise(48000, 0.5);
    let base = fx(k, &[(4, 100.0), (10, 100.0), (2, 4.3)]);
    let o = run(&base, &x);
    assert!(finite(&o) && rms(&o.0) < 4.0, "Phaze 2 instabile");
    for (i, v) in [(3u8, 3.0f32), (9, 3.0), (5, 0.0), (11, 10.0), (12, 0.0)] {
        let mut f = base.clone();
        f.set_param(i, v);
        assert!(maxdiff(&run(&f, &x).0, &o.0) > 1e-3, "parametro {i} senza effetto");
    }
}

/// Ringshifter: Frequency −8000 con feedback 100 % dava NaN.
#[test]
fn ringshifter_feedback_massimo_stabile() {
    let x = noise(48000, 0.5);
    let o = run(&fx(audiofx::K_RINGSHIFTER, &[(0, -8000.0), (5, 100.0)]), &x);
    assert!(finite(&o), "Ringshifter non finito");
}

/// Flange Factory: Wave, Symmetry e Curve erano morti.
#[test]
fn flange_factory_forma_lfo() {
    let k = STOMP + 21;
    let x = noise(48000, 0.3);
    let o = run(&fx(k, &[]), &x);
    for (i, v) in [(4u8, 1.0f32), (5, 10.0), (6, 0.0)] {
        assert!(maxdiff(&run(&fx(k, &[(i, v)]), &x).0, &o.0) > 1e-3, "parametro {i} senza effetto");
    }
    let sq = run(&fx(k, &[(4, 2.0)]), &x);
    assert!(maxdiff(&run(&fx(k, &[(4, 2.0), (6, 100.0)]), &x).0, &sq.0) > 1e-3, "Curve sulla quadra");
}

/// Distorsioni a pedale: Hi-Drive Treble/Full, Monster Fuzz Texture/Grain,
/// Tube Burner Fat/Bias/Squash ora cambiano l'uscita.
#[test]
fn distorsioni_pedale_controlli_vivi() {
    let x = sine(24000, 110.0, 0.5);
    for (k, i, v) in [(STOMP + 10, 1u8, 1.0f32), (STOMP + 11, 3, 0.0), (STOMP + 11, 4, 0.0), (STOMP + 14, 0, 1.0), (STOMP + 14, 6, 0.0), (STOMP + 14, 6, 10.0), (STOMP + 14, 7, 10.0)] {
        let a = run(&fx(k, &[]), &x);
        let b = run(&fx(k, &[(i, v)]), &x);
        assert!(maxdiff(&a.0, &b.0) > 1e-3, "pedale {k} parametro {i} senza effetto");
    }
    // Hi-Drive Treble: i bassi passano quasi indistorti → meno armoniche dispari dai 110 Hz.
    let full = run(&fx(STOMP + 10, &[(1, 0.0)]), &x);
    let treb = run(&fx(STOMP + 10, &[(1, 1.0)]), &x);
    assert!(goertzel(&treb.0[12000..], 330.0) < goertzel(&full.0[12000..], 330.0), "Treble non limita la banda saturata");
}

/// Phase Distortion: Monitor fa sentire la catena laterale filtrata; Phase Reverse
/// rende diversi i due canali (prima il destro era copia del sinistro).
#[test]
fn phase_distortion_monitor_e_reverse() {
    let x: Vec<f32> = sine(24000, 100.0, 0.4).iter().zip(sine(24000, 6000.0, 0.4)).map(|(a, b)| a + b).collect();
    let mon = run(&fx(audiofx::K_PHASE_DISTORTION, &[(0, 1.0), (1, 500.0)]), &x);
    let t = &mon.0[12000..];
    assert!(goertzel(t, 6000.0) < goertzel(t, 100.0) * 0.1, "Monitor non è il segnale filtrato");
    let rev = run(&fx(audiofx::K_PHASE_DISTORTION, &[(4, 1.0), (5, 5.0), (3, 100.0)]), &x);
    assert!(maxdiff(&rev.0, &rev.1) > 1e-2, "Phase Reverse: canali identici");
}

/// AutoFilter: Decay, Sustain e Retrigger erano morti; ora l'inviluppo è un ADSR
/// innescato dalla soglia.
#[test]
fn autofilter_adsr_e_retrigger() {
    let k = audiofx::K_AUTO_FILTER;
    let mut x = noise(48000, 0.5);
    for (i, v) in x.iter_mut().enumerate() {
        if (i / 6000) % 2 == 1 {
            *v *= 0.01;
        }
    }
    let base = fx(k, &[(1, 200.0), (7, 100.0), (9, 1.0), (13, 50.0)]);
    let o = run(&base, &x);
    for (i, v) in [(13u8, 1000.0f32), (14, 100.0), (14, 0.0)] {
        let mut f = base.clone();
        f.set_param(i, v);
        assert!(maxdiff(&run(&f, &x).0, &o.0) > 1e-3, "parametro {i} senza effetto");
    }
    let lfo = fx(k, &[(1, 300.0), (8, 100.0), (20, 1.0), (22, 0.7), (9, 1.0)]);
    let mut lr = lfo.clone();
    lr.set_param(25, 1.0);
    assert!(maxdiff(&run(&lr, &x).0, &run(&lfo, &x).0) > 1e-3, "Retrigger senza effetto");
    // Stereo Phase, Pulse Width (onda impulso) e Sync Phase (con Sync) agiscono.
    let o = run(&lfo, &x);
    let mut sp = lfo.clone();
    sp.set_param(24, 90.0);
    let os = run(&sp, &x);
    assert!(maxdiff(&os.1, &o.1) > 1e-3, "Stereo Phase senza effetto");
    let pulse = fx(k, &[(1, 300.0), (8, 100.0), (20, 1.0), (22, 0.7), (26, 3.0)]);
    let mut pw = pulse.clone();
    pw.set_param(27, 20.0);
    assert!(maxdiff(&run(&pw, &x).0, &run(&pulse, &x).0) > 1e-3, "Pulse Width senza effetto");
    let sy = fx(k, &[(1, 300.0), (8, 100.0), (20, 1.0), (21, 1.0), (22, 9.0)]);
    let mut sph = sy.clone();
    sph.set_param(23, 50.0);
    assert!(maxdiff(&run(&sph, &x).0, &run(&sy, &x).0) > 1e-3, "Sync Phase senza effetto");
}

/// Fuzz-Wah: lo slider Range (posizione del pedale) era morto.
#[test]
fn fuzz_wah_range() {
    let x = noise(24000, 0.3);
    let a = run(&fx(audiofx::K_FUZZ_WAH, &[(13, 0.0)]), &x);
    let b = run(&fx(audiofx::K_FUZZ_WAH, &[(13, 100.0)]), &x);
    assert!(maxdiff(&a.0, &b.0) > 1e-3, "Range senza effetto");
}

/// Bass Amp Designer: l'EQ aggiuntivo stava sul D.I.; ora è nel pre-amp, prima o
/// dopo il compressore (Pre/Post conta solo con il compressore acceso).
#[test]
fn bass_amp_eq_aggiuntivo_pre_post() {
    let k = audiofx::K_BASS_AMP_DESIGNER;
    let x = sine(24000, 80.0, 0.5);
    let base = [(23u8, 1.0f32), (24, 0.0), (26, 18.0)];
    let mut on: Vec<(u8, f32)> = base.to_vec();
    on.push((19, 1.0));
    let mut pre = on.clone();
    pre.push((25, 0.0));
    let mut post = on.clone();
    post.push((25, 1.0));
    let a = run(&fx(k, &pre), &x);
    let b = run(&fx(k, &post), &x);
    assert!(maxdiff(&a.0, &b.0) > 1e-3, "Pre/Post senza effetto con compressore acceso");
    let mut off_pre = base.to_vec();
    off_pre.push((25, 0.0));
    let mut off_post = base.to_vec();
    off_post.push((25, 1.0));
    let c = run(&fx(k, &off_pre), &x);
    let d = run(&fx(k, &off_post), &x);
    assert!(maxdiff(&c.0, &d.0) < 1e-6, "Pre/Post deve contare solo con il compressore");
}

/// Amp Designer: il pulsante Sync del tremolo era morto.
#[test]
fn amp_designer_tremolo_sync() {
    let k = audiofx::K_AMP_DESIGNER;
    let x = sine(48000, 220.0, 0.2);
    let free = run(&fx(k, &[(14, 1.0), (16, 100.0), (17, 5.0)]), &x);
    let sync = run(&fx(k, &[(14, 1.0), (16, 100.0), (17, 5.0), (18, 1.0)]), &x);
    assert!(maxdiff(&free.0, &sync.0) > 1e-3, "Sync senza effetto");
}

/// Modulation Delay: D-Mode era morto; Filter è il passa-tutto del manuale.
#[test]
fn modulation_delay_dmode_e_filter() {
    let k = audiofx::K_MODULATION_DELAY;
    let x = noise(24000, 0.3);
    let a = run(&fx(k, &[]), &x);
    assert!(maxdiff(&run(&fx(k, &[(5, 1.0)]), &x).0, &a.0) > 1e-3, "D-Mode senza effetto");
    let f = run(&fx(k, &[(12, 1.0)]), &x);
    assert!(maxdiff(&f.0, &a.0) > 1e-3, "Filter senza effetto");
    // Low/High Cut agiscono solo con Filter acceso (sono le frequenze del passa-tutto).
    assert!(maxdiff(&run(&fx(k, &[(13, 2000.0)]), &x).0, &a.0) < 1e-6, "Low Cut attivo senza Filter");
    assert!(maxdiff(&run(&fx(k, &[(12, 1.0), (13, 2000.0)]), &x).0, &f.0) > 1e-3, "Low Cut senza effetto");
}

/// Step FX / Phat FX: un ordine con unità ripetute faceva esplodere l'uscita.
#[test]
fn multieffetti_ordine_con_doppioni_stabile() {
    let x = noise(48000, 0.5);
    let o = run(&fx(audiofx::K_STEP_FX, &[(5, 0.0), (7, 0.0), (9, 0.1), (12, 78.0), (13, 74.0)]), &x);
    assert!(finite(&o) && rms(&o.0) < 4.0, "Step FX instabile");
    let p = run(&fx(audiofx::K_PHAT_FX, &[(4, 0.0), (5, 0.0), (6, 0.0)]), &x);
    assert!(finite(&p), "Phat FX non finito");
}

/// Channel EQ: l'accensione delle bande è ora un parametro (in coda, indici 25–32);
/// accendendo il Low Cut la frequenza della banda 1 agisce davvero.
#[test]
fn channel_eq_accensione_bande() {
    let k = audiofx::K_CHANNEL_EQ;
    // 33 parametri delle bande + 13 della vista Controlli di Logic (sessione 18, plugin_params/ChannelEQ.json).
    assert_eq!(AudioFx::params(k).len(), 46);
    let x = sine(24000, 60.0, 0.3);
    let spento = run(&fx(k, &[(0, 500.0)]), &x);
    let acceso = run(&fx(k, &[(25, 1.0), (0, 500.0)]), &x);
    assert!(rms(&acceso.0[12000..]) < rms(&spento.0[12000..]) * 0.3, "Low Cut acceso non taglia i 60 Hz");
    // i default della tabella coincidono con lo stato iniziale
    let d = AudioFx::default_of(k);
    for (i, p) in AudioFx::params(k).iter().enumerate() {
        let v = d.get_param(i as u8).unwrap();
        assert!((v - p.default).abs() < 1e-3, "default del parametro {i}: {v} ≠ {}", p.default);
    }
}

/// EVOC 20 TrackOscillator: Root, Glide, Stereo Mode e Track Mode erano morti.
#[test]
fn evoc_track_osc_controlli_vivi() {
    let k = audiofx::K_EVOC_TRACK_OSC;
    let x = sine(48000, 233.0, 0.4);
    let r = noise(48000, 0.2);
    let base = fx(k, &[(6, 100.0), (9, 1.0)]);
    let o = run2(&base, &x, &r);
    for (i, v) in [(8u8, 5.0f32), (7, 100.0), (24, 1.0), (26, 0.0)] {
        let mut f = base.clone();
        f.set_param(i, v);
        assert!(maxdiff(&run2(&f, &x, &r).0, &o.0) > 1e-4, "parametro {i} senza effetto");
    }
}

/// I nomi dei plug-in non sono tradotti in Logic italiano (menu degli slot nell'audit:
/// «Channel EQ», «Compressor», …).
#[test]
fn nomi_plugin_come_in_logic() {
    for k in [audiofx::K_COMPRESSOR, audiofx::K_CHANNEL_EQ, audiofx::K_STEREO_DELAY, audiofx::K_PHAT_FX] {
        let l = AudioFx::label_of(k);
        assert!(["Compressor", "Channel EQ", "Stereo Delay", "Phat FX"].contains(&l.as_str()), "{l}");
    }
}

// ── Completamenti richiesti dopo la verifica ─────────────────────────────────

/// Quantec: parametri secondari ed estesi del manuale con effetto reale.
#[test]
fn quantec_parametri_secondari_ed_estesi() {
    let k = audiofx::K_QUANTEC;
    assert_eq!(AudioFx::params(k).len(), 31);
    assert_eq!(AudioFx::params(k)[18].en, "Reverb Density");
    let l = noise(48000, 0.3);
    let r: Vec<f32> = sine(48000, 330.0, 0.3);
    // YardStick: densità, modo, crossover agiscono
    let ys = fx(k, &[(0, 1.0), (3, 4.0), (4, 0.2)]);
    let o = run2(&ys, &l, &r);
    for (i, v) in [(18u8, 180.0f32), (20, 2.0), (21, 150.0), (22, 6000.0), (23, 1.0), (24, 1.0), (25, 1.0), (26, 5.0), (28, 1.0)] {
        let mut f = ys.clone();
        f.set_param(i, v);
        assert!(maxdiff(&run2(&f, &l, &r).0, &o.0) > 1e-4 || maxdiff(&run2(&f, &l, &r).1, &o.1) > 1e-4, "parametro {i} senza effetto");
    }
    // stesso pattern sui due canali → coda mono; Off → canale della coda muto
    let wet = |set: &[(u8, f32)]| {
        let mut s = vec![(0u8, 1.0f32), (9, 0.0), (10, 0.0)];
        s.extend_from_slice(set);
        run2(&fx(k, &s), &l, &r)
    };
    let mono = wet(&[(26, 3.0), (27, 3.0)]);
    assert!(maxdiff(&mono.0, &mono.1) < 1e-5, "pattern uguali ma uscita non mono");
    let off = wet(&[(26, 0.0)]);
    assert!(rms(&off.0) < 1e-6 && rms(&off.1) > 1e-3, "pattern Off non muta il canale");
    // Dry Source R L: con solo dry il sinistro diventa il destro
    let dry = run2(&fx(k, &[(0, 1.0), (10, 0.0), (11, 0.0), (23, 1.0)]), &l, &r);
    assert!(maxdiff(&dry.0, &r) < 1e-5, "Dry Source non scambia i canali");
}

/// Quantec: Freeze con Add e Clear.
#[test]
fn quantec_freeze_add_e_clear() {
    let k = audiofx::K_QUANTEC;
    let x = noise(24000, 0.3);
    let silence = vec![0.0f32; 24000];
    let mut st = FxEffState::default();
    let mut f = fx(k, &[(9, 0.0), (10, 0.0)]);
    let mut go = |f: &AudioFx, inp: &[f32]| {
        let (mut l, mut r) = (inp.to_vec(), inp.to_vec());
        for p in (0..l.len()).step_by(256) {
            let e = (p + 256).min(l.len());
            st.process(0, &mut l[p..e], &mut r[p..e], SR, std::slice::from_ref(f));
        }
        l
    };
    go(&f, &x);
    f.set_param(5, 1.0); // Freeze
    let held = go(&f, &silence);
    assert!(rms(&held[12000..]) > 1e-3, "Freeze non sostiene");
    f.set_param(30, 1.0); // Clear
    let cleared = go(&f, &silence);
    assert!(rms(&cleared[12000..]) < 1e-5, "Clear non svuota");
    f.set_param(30, 0.0);
    let ignored = go(&f, &x);
    assert!(rms(&ignored[12000..]) < 1e-5, "in Freeze l'ingresso non deve entrare senza Add");
    f.set_param(29, 1.0); // Add
    let added = go(&f, &x);
    assert!(rms(&added[12000..]) > 1e-3, "Add non cattura l'ingresso");
}

/// EVOC 20 TrackOscillator: Analysis In (Attack, Release, Freeze, sorgente) e U/V Detection.
#[test]
fn evoc_track_osc_analisi_e_uv() {
    let k = audiofx::K_EVOC_TRACK_OSC;
    assert_eq!(AudioFx::params(k).len(), 36);
    // vocale a 233 Hz con una «s» (rumore acuto) in mezzo
    let mut x = sine(48000, 233.0, 0.4);
    let hiss = noise(48000, 0.4);
    x[16000..32000].copy_from_slice(&hiss[16000..32000]);
    let base = fx(k, &[]);
    let o = run(&base, &x);
    for (i, v) in [(29u8, 200.0f32), (30, 1000.0), (31, 1.0), (33, 100.0)] {
        let mut f = base.clone();
        f.set_param(i, v);
        assert!(maxdiff(&run(&f, &x).0, &o.0) > 1e-4, "parametro {i} senza effetto");
    }
    let uv = fx(k, &[(33, 100.0)]);
    let ou = run(&uv, &x);
    for (i, v) in [(34u8, 1.0f32), (35, 100.0)] {
        let mut f = uv.clone();
        f.set_param(i, v);
        assert!(maxdiff(&run(&f, &x).0, &ou.0) > 1e-4, "parametro {i} senza effetto");
    }
    // Blend agisce anche senza sensibilità (manuale)
    assert!(maxdiff(&run(&fx(k, &[(34, 2.0)]), &x).0, &o.0) > 1e-4, "Blend senza effetto");
    // Analysis In = Side Chain senza catena laterale: torna a Track (manuale)
    assert!(maxdiff(&run(&fx(k, &[(32, 1.0)]), &x).0, &o.0) < 1e-6, "SideCh senza chiave deve valere Track");
}

/// Vintage EQ: tre plug-in come in Logic; un progetto col plug-in unico si riapre
/// come il plug-in del suo modello.
#[test]
fn vintage_eq_tre_plugin() {
    use audiofx::{K_VINTAGE_EQ as C, K_VINTAGE_GRAPHIC_EQ as G, K_VINTAGE_TUBE_EQ as T};
    assert_eq!(AudioFx::label_of(C), "Vintage Console EQ");
    assert_eq!(AudioFx::label_of(G), "Vintage Graphic EQ");
    assert_eq!(AudioFx::label_of(T), "Vintage Tube EQ");
    for k in [C, G, T] {
        assert_eq!(AudioFx::category_of(k), 0);
        assert_eq!(AudioFx::default_of(k).kind(), k);
        assert!(AudioFx::params(k).iter().all(|p| p.en != "Model"), "il modello non è un parametro");
    }
    // vecchio salvataggio: plug-in unico con modello Tube
    let mut v = AudioFx::default_of(C);
    if let AudioFx::VintageEq { model, .. } = &mut v {
        *model = 2;
    }
    let json = serde_json::to_string(&v).unwrap();
    let back: AudioFx = serde_json::from_str(&json).unwrap();
    assert_eq!(back.kind(), T);
    // Output Model «Off» spegne lo stadio d'uscita
    let x = sine(24000, 220.0, 0.6);
    let on = run(&fx(C, &[(0, 24.0)]), &x);
    let off = run(&fx(C, &[(0, 24.0), (1, 3.0)]), &x);
    assert!(maxdiff(&on.0, &off.0) > 1e-3 && maxdiff(&off.0, &x) < 1e-3, "Output Model Off");
}
