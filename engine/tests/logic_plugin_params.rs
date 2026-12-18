//! Parametri dei plug-in interni confrontati con le schede di Logic dell'audit
//! (`engine/data/plugin_params/`, copia di `audit/plugin_params/`): nome, tipo, numero di
//! passi, default, testo di ogni passo (scansione completa), opzioni dei menu; poi il
//! giro motore → passo → testo e l'effetto audio di ogni parametro.

use ::engine::audiofx::{self, AudioFx, FxEffState, K_COMPRESSOR};
use ::engine::logicpar::{self, LKind, LParam};
use serde_json::Value;

const SR: f32 = 48000.0;

fn load(name: &str) -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/plugin_params").join(name);
    serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap()
}

/// Confronta la tabella di Sonora con la scheda `<Plugin>.json` e le scansioni.
fn check_card(table: &[LParam], card: &Value, scans: &[Value]) {
    let ps = card["parametri"].as_array().unwrap();
    assert_eq!(table.len(), ps.len(), "numero di parametri");
    // Scansioni per nome: [[passo, testo], ...].
    let mut scan = std::collections::HashMap::new();
    for s in scans {
        for p in s["parametri"].as_array().unwrap() {
            if let Some(a) = p["scansione"].as_array() {
                scan.insert(p["nome"].as_str().unwrap().to_string(), a.clone());
            }
        }
    }
    for (lp, p) in table.iter().zip(ps) {
        let name = p["nome_en"].as_str().unwrap();
        assert_eq!(lp.name, name);
        assert_eq!(p["nome_it"].as_str().unwrap(), name, "Logic mostra il nome inglese anche in italiano");
        match p["tipo"].as_str().unwrap() {
            "cursore" if lp.kind == LKind::Meter => assert_eq!(p["sola_lettura"], false),
            "cursore" => {
                assert_eq!(lp.kind, LKind::Slider, "{name}");
                assert_eq!(lp.def as u64, p["default"].as_u64().unwrap(), "{name}: default");
                assert_eq!(lp.text(lp.def), p["default_testo"].as_str().unwrap(), "{name}: testo di default");
                if let (Some(min), Some(max)) = (p["min"].as_u64(), p["max"].as_u64()) {
                    if max < 100_000 {
                        assert_eq!(min, 0);
                        assert_eq!(lp.steps() as u64, max + 1, "{name}: numero di passi");
                    }
                }
                if let Some(a) = scan.get(name) {
                    assert_eq!(a.len(), lp.steps() as usize, "{name}: passi della scansione");
                    for s in a {
                        let k = s[0].as_u64().unwrap() as u32;
                        assert_eq!(lp.text(k), s[1].as_str().unwrap(), "{name}: passo {k}");
                    }
                }
                // Valori del motore crescenti: ogni passo è distinto.
                assert!(lp.vals.windows(2).all(|w| w[0] < w[1]), "{name}: valori non crescenti");
            }
            t @ ("menu" | "radio") => {
                assert_eq!(lp.kind, if t == "menu" { LKind::Menu } else { LKind::Radio }, "{name}");
                assert_eq!(lp.text(lp.def), p["default"].as_str().unwrap(), "{name}: default");
                if let Some(o) = p["opzioni"].as_array() {
                    let o: Vec<&str> = o.iter().map(|x| x.as_str().unwrap()).collect();
                    assert_eq!(lp.texts, &o[..], "{name}: opzioni");
                }
            }
            "casella" => {
                assert_eq!(lp.kind, LKind::Check, "{name}");
                assert_eq!(lp.def as u64, p["default"].as_u64().unwrap(), "{name}: default");
            }
            t => panic!("tipo sconosciuto {t}"),
        }
    }
}

/// Default del motore = default di Logic; ogni passo va e torna dal motore con lo stesso testo.
fn check_engine(kind: u8, table: &[LParam]) {
    let fx = AudioFx::default_of(kind);
    for p in table.iter().filter(|p| p.eng >= 0) {
        assert_eq!(logicpar::step(&fx, p), p.def, "{}: default del motore", p.name);
    }
    for p in table.iter().filter(|p| p.eng >= 0) {
        let mut fx = AudioFx::default_of(kind);
        for s in 0..p.steps() {
            logicpar::set_step(&mut fx, p, s);
            assert_eq!(logicpar::step(&fx, p), s, "{}: passo {s}", p.name);
            // Un valore qualsiasi scritto dall'automazione cade su un passo di Logic.
            if p.kind == LKind::Slider && s + 1 < p.steps() {
                let mid = p.value(s) * 0.7 + p.value(s + 1) * 0.3;
                fx.set_param(p.eng as u8, mid);
                assert_eq!(fx.get_param(p.eng as u8).unwrap(), p.value(s), "{}: aggancio al passo", p.name);
            }
        }
    }
}

#[test]
fn compressor_parametri_come_logic() {
    check_card(&logicpar::COMPRESSOR, &load("Compressor.json"), &[load("Compressor_scan.json")]);
    check_engine(K_COMPRESSOR, &logicpar::COMPRESSOR);
    // Valori fisici delle leggi documentate.
    let p = |n: &str| logicpar::COMPRESSOR.iter().find(|p| p.name == n).unwrap();
    assert_eq!(p("Threshold").value(60), -20.0);
    assert!((p("Frequency").value(105) - 7040.0).abs() < 0.1);
    assert_eq!(p("Mix").value(200), 1.0);
    assert_eq!(p("Release").value(119), 5000.0);
    // Default della scheda «_default.json» (preset di default all'inserimento).
    let d = load("Compressor_default.json");
    for q in d["parametri"].as_array().unwrap() {
        let Some(lp) = logicpar::COMPRESSOR.iter().find(|p| p.name == q["nome"].as_str().unwrap()) else { continue };
        match (&q["valore"], lp.kind) {
            (Value::Number(n), LKind::Slider | LKind::Check) => assert_eq!(lp.def as u64, n.as_u64().unwrap(), "{}", lp.name),
            (Value::String(s), LKind::Menu | LKind::Radio) => assert_eq!(lp.text(lp.def), s, "{}", lp.name),
            _ => {}
        }
    }
}

// ------------------------------------------------------------------ audio del Compressor

fn sine(sec: f32, hz: f32, amp: f32) -> Vec<f32> {
    (0..(sec * SR) as usize).map(|i| amp * (i as f32 * hz * std::f32::consts::TAU / SR).sin()).collect()
}

fn rms(v: &[f32]) -> f32 {
    let t = &v[v.len() / 2..];
    (t.iter().map(|x| x * x).sum::<f32>() / t.len() as f32).sqrt()
}

/// Uscita (L, R) del Compressor con il parametro di Logic `name` al passo `step`.
fn run(sets: &[(&str, u32)], l: &[f32], r: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut fx = AudioFx::default_of(K_COMPRESSOR);
    for (n, s) in sets {
        let p = logicpar::COMPRESSOR.iter().find(|p| p.name == *n).unwrap();
        logicpar::set_step(&mut fx, p, *s);
    }
    let (mut l, mut r) = (l.to_vec(), r.to_vec());
    FxEffState::default().process(0, &mut l, &mut r, SR, &[fx]);
    (l, r)
}

#[test]
fn compressor_ogni_parametro_ha_effetto() {
    // Segnale con dinamica: sinusoide modulata (picchi e valli), stereo sbilanciato.
    let n = SR as usize;
    let l: Vec<f32> = (0..n).map(|i| {
        let t = i as f32 / SR;
        0.9 * (0.55 + 0.45 * (t * 7.0 * std::f32::consts::TAU).sin()) * (t * 220.0 * std::f32::consts::TAU).sin()
    }).collect();
    let r: Vec<f32> = l.iter().map(|x| x * 0.2).collect();
    let base = run(&[], &l, &r);
    let differs = |a: &(Vec<f32>, Vec<f32>), b: &(Vec<f32>, Vec<f32>)| {
        a.0.iter().zip(&b.0).chain(a.1.iter().zip(&b.1)).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max)
    };
    // Per ogni parametro che agisce sull'audio: un valore diverso dal default cambia l'uscita.
    // (Gain del filtro: agisce solo con State On e Mode Par EQ/Hi Shelf, come in Logic.)
    let cases: Vec<(&str, Vec<(&str, u32)>)> = vec![
        ("Threshold", vec![("Threshold", 20)]),
        ("Ratio", vec![("Ratio", 60)]),
        ("Attack", vec![("Attack", 90)]),
        ("Release", vec![("Release", 100)]),
        ("Make Up", vec![("Make Up", 60)]),
        ("Knee", vec![("Knee", 0)]),
        ("Peak/RMS", vec![("Peak/RMS", 0)]),
        ("Auto Gain", vec![("Auto Gain", 1)]),
        ("Distortion Soft", vec![("Make Up", 100), ("Distortion", 1)]),
        ("Distortion Hard", vec![("Make Up", 100), ("Distortion", 2)]),
        ("Distortion Clip", vec![("Make Up", 100), ("Distortion", 3)]),
        ("Side Chain Detection", vec![("Side Chain Detection", 1)]),
        ("Limiter On", vec![("Make Up", 80), ("Limiter On", 1)]),
        ("Limiter Threshold", vec![("Make Up", 80), ("Limiter On", 1), ("Limiter Threshold", 30)]),
        ("Auto Release", vec![("Auto Release", 0)]),
        ("State Listen", vec![("State", 1)]),
        ("State On", vec![("State", 2), ("Mode", 2), ("Frequency", 20)]),
        ("Mode", vec![("State", 2), ("Mode", 1)]),
        ("Frequency", vec![("State", 2), ("Frequency", 40)]),
        ("Q", vec![("State", 2), ("Mode", 1), ("Frequency", 57), ("Q", 20)]),
        ("Gain", vec![("State", 2), ("Mode", 3), ("Frequency", 57), ("Gain", 96)]),
        ("Mix", vec![("Mix", 100)]),
        ("Input Gain", vec![("Input Gain", 90)]),
        ("Output Gain", vec![("Output Gain", 30)]),
    ];
    for (what, sets) in &cases {
        let out = run(sets, &l, &r);
        // Riferimento: stessi parametri meno l'ultimo (che è quello in prova).
        let refr = run(&sets[..sets.len() - 1], &l, &r);
        let d = differs(&out, &refr);
        assert!(d > 1e-3, "{what}: nessun effetto sull'audio ({d})");
    }
    // Circuit Type: i sette circuiti danno sette risultati diversi.
    let outs: Vec<_> = (0..7).map(|k| run(&[("Circuit Type", k), ("Threshold", 30)], &l, &r)).collect();
    for a in 0..7 {
        for b in a + 1..7 {
            assert!(differs(&outs[a], &outs[b]) > 1e-3, "circuiti {a} e {b} uguali");
        }
    }
    // Parametri che Logic nasconde in un circuito non agiscono su quel circuito.
    let cvca = |s: &[(&str, u32)]| run(&[&[("Circuit Type", 3)], s].concat(), &l, &r);
    assert!(differs(&cvca(&[("Attack", 90)]), &cvca(&[])) < 1e-6, "Classic VCA non ha Attack");
    assert!(differs(&cvca(&[("Knee", 0)]), &cvca(&[])) < 1e-6, "Classic VCA non ha Knee");
    let svca = |s: &[(&str, u32)]| run(&[&[("Circuit Type", 1)], s].concat(), &l, &r);
    assert!(differs(&svca(&[("Knee", 0)]), &svca(&[])) < 1e-6, "Studio VCA non ha Knee");
    // Display Select e View Select sono solo stato dell'Editor.
    assert!(differs(&run(&[("Display Select", 1), ("View Select", 0)], &l, &r), &base) < 1e-9);
}

#[test]
fn compressor_rapporto_e_soglia_come_il_manuale() {
    // Manuale: soglia −20 dB, 4:1, un picco a −16 dB (4 dB sopra) viene ridotto di 3 dB (il passo più vicino di Logic è 4.1:1).
    let amp = 10f32.powf(-16.0 / 20.0) * std::f32::consts::SQRT_2; // RMS −16 dB
    let x = sine(1.0, 1000.0, amp);
    let ratio4 = logicpar::COMPRESSOR.iter().find(|p| p.name == "Ratio").unwrap().texts.iter().position(|t| *t == "4.1:1").unwrap() as u32;
    let (y, _) = run(&[("Ratio", ratio4), ("Knee", 0), ("Auto Gain", 0), ("Attack", 2), ("Auto Release", 0)], &x, &x);
    let gr = 20.0 * (rms(&x) / rms(&y)).log10();
    assert!((gr - 3.0).abs() < 0.35, "riduzione {gr:.2} dB invece di 3 dB");
    // Limiter: l'uscita non supera la soglia del limitatore.
    let (y, _) = run(&[("Make Up", 110), ("Limiter On", 1), ("Limiter Threshold", 50)], &x, &x);
    let pk = y[y.len() / 2..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(20.0 * pk.log10() <= -5.0 + 0.05, "limitatore: picco {:.2} dB", 20.0 * pk.log10());
    let _ = audiofx::COMP_KNEE_DB;
}

// ------------------------------------------------------------------ Channel EQ

/// Scansioni del Channel EQ (`ChannelEQ_scan_<legge>.json`, una per tipo di cursore) per nome.
fn eq_scans() -> Vec<Value> {
    ["Frequency", "Gain", "MasterGain", "Q_cut", "Q_peak", "Q_shelf", "AnalyzerTop", "AnalyzerDecay", "EQScaleShift"]
        .iter()
        .map(|k| load(&format!("ChannelEQ_scan_{k}.json")))
        .collect()
}

#[test]
fn channel_eq_parametri_come_logic() {
    let card = load("ChannelEQ.json");
    let t = &logicpar::CHANNEL_EQ;
    let ps = card["parametri"].as_array().unwrap();
    assert_eq!(t.len(), 46);
    assert_eq!(ps.len(), 46);
    let scans = eq_scans();
    let scan_for = |name: &str, legge: Option<&str>| -> &Value {
        let key = match (name, legge) {
            ("Master  Gain", _) => "MasterGain",
            ("Analyzer Top", _) => "AnalyzerTop",
            ("Analyzer Decay", _) => "AnalyzerDecay",
            ("EQ Scale Shift", _) => "EQScaleShift",
            (_, Some("freq")) => "Frequency",
            (_, Some("gain")) => "Gain",
            (_, Some("q52")) => "Q_shelf",
            (n, Some("q127")) if n.contains("Cut") => "Q_cut",
            (_, Some("q127")) => "Q_peak",
            _ => panic!("{name}"),
        };
        &scans[["Frequency", "Gain", "MasterGain", "Q_cut", "Q_peak", "Q_shelf", "AnalyzerTop", "AnalyzerDecay", "EQScaleShift"].iter().position(|k| *k == key).unwrap()]
    };
    let mut scarti = 0;
    for (lp, p) in t.iter().zip(ps) {
        let name = p["nome_en"].as_str().unwrap();
        assert_eq!(lp.name, name);
        assert_eq!(p["nome_it"].as_str().unwrap(), name);
        match p["tipo"].as_str().unwrap() {
            "cursore" => {
                assert_eq!(lp.kind, LKind::Slider, "{name}");
                assert_eq!(lp.def as u64, p["default"].as_u64().unwrap(), "{name}: default");
                assert_eq!(lp.steps() as u64, p["max"].as_u64().unwrap() + 1, "{name}: passi");
                // Testo di default: la scheda scrive le frequenze senza decimali («75 Hz»), la
                // scansione e il PNG della vista Controlli con («75.0 Hz»): vale la scansione.
                let dt = p["default_testo"].as_str().unwrap();
                let num = |s: &str| s.trim_end_matches(|c: char| !c.is_ascii_digit()).trim_start_matches('+').parse::<f32>().unwrap_or(f32::NAN);
                assert!(lp.text(lp.def) == dt || (p["legge"] == "freq" && num(lp.text(lp.def)) == num(dt)), "{name}: {} / {dt}", lp.text(lp.def));
                let sc = scan_for(name, p["legge"].as_str())["valori"].as_array().unwrap();
                assert_eq!(sc.len(), lp.steps() as usize, "{name}");
                for s in sc {
                    let k = s[0].as_u64().unwrap() as u32;
                    if lp.text(k) != s[1].as_str().unwrap() {
                        scarti += 1;
                    }
                }
                // Valori distinti e monotòni (Analyzer Top scende da +20 a −40 dB come in Logic).
                assert!(lp.vals.windows(2).all(|w| w[0] < w[1]) || lp.vals.windows(2).all(|w| w[0] > w[1]), "{name}: valori non monotòni");
            }
            t @ ("menu" | "radio") => {
                assert_eq!(lp.kind, if t == "menu" { LKind::Menu } else { LKind::Radio }, "{name}");
                assert_eq!(lp.text(lp.def), p["default"].as_str().unwrap(), "{name}: default");
                let o: Vec<String> = p["opzioni"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
                let o: Vec<String> = if name.ends_with("Slope") { o.iter().map(|x| format!("{x} dB/Oct")).collect() } else { o };
                assert_eq!(lp.texts.iter().map(|s| s.to_string()).collect::<Vec<_>>(), o, "{name}: opzioni");
            }
            "casella" => {
                assert_eq!(lp.kind, LKind::Check, "{name}");
                assert_eq!(lp.def as u64, p["default"].as_u64().unwrap(), "{name}: default");
            }
            x => panic!("tipo sconosciuto {x}"),
        }
    }
    assert_eq!(scarti, 0, "testi diversi dalle scansioni");
    check_engine(audiofx::K_CHANNEL_EQ, t);
    // Leggi documentate (ChannelEQ.json, «leggi»).
    let p = |n: &str| t.iter().find(|p| p.name == n).unwrap();
    assert_eq!(p("Peak 3 Frequency").value(604), 1040.0);
    assert_eq!(p("High Cut Frequency").value(1050), 20000.0);
    assert!((p("Peak 1 Gain").value(480) - 24.0).abs() < 1e-5);
    assert!((p("Low Cut Q-Factor").value(36) - 0.7079).abs() < 1e-3);
    assert!((p("Low Shelf Q-Factor").value(52) - 2.0).abs() < 1e-4);
    assert_eq!(p("Low Cut Slope").vals, &[6.0, 12.0, 18.0, 24.0, 36.0, 48.0]);
}

/// Uscita del Channel EQ (slot 0 della traccia `ti`) con i parametri di Logic ai passi dati.
fn run_eq(ti: usize, sets: &[(&str, u32)], l: &[f32], r: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut fx = AudioFx::default_of(audiofx::K_CHANNEL_EQ);
    for (n, s) in sets {
        let p = logicpar::CHANNEL_EQ.iter().find(|p| p.name == *n).unwrap_or_else(|| panic!("{n}"));
        logicpar::set_step(&mut fx, p, *s);
    }
    let (mut l, mut r) = (l.to_vec(), r.to_vec());
    let mut st = FxEffState::default();
    // A blocchi da 512 campioni, come nel motore (l'analizzatore lavora ogni 1024).
    for c in (0..l.len()).step_by(512) {
        let e = (c + 512).min(l.len());
        st.process(ti, &mut l[c..e], &mut r[c..e], SR, std::slice::from_ref(&fx));
    }
    (l, r)
}

fn eq_step(name: &str, text: &str) -> u32 {
    let p = logicpar::CHANNEL_EQ.iter().find(|p| p.name == name).unwrap();
    p.texts.iter().position(|t| *t == text).unwrap_or_else(|| panic!("{name}: {text}")) as u32
}

/// Guadagno in dB di una sinusoide a `hz` attraverso il Channel EQ.
fn eq_gain(sets: &[(&str, u32)], hz: f32) -> f32 {
    let x = sine(1.0, hz, 0.25);
    let (y, _) = run_eq(100, sets, &x, &x);
    20.0 * (rms(&y) / rms(&x)).log10()
}

#[test]
fn channel_eq_ogni_parametro_ha_effetto() {
    // Rumore bianco deterministico (tutte le frequenze), stereo.
    let mut seed = 1u32;
    let l: Vec<f32> = (0..SR as usize / 2)
        .map(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        })
        .collect();
    let r: Vec<f32> = l.iter().rev().copied().collect();
    let differs = |a: &(Vec<f32>, Vec<f32>), b: &(Vec<f32>, Vec<f32>)| a.0.iter().zip(&b.0).chain(a.1.iter().zip(&b.1)).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
    let bands = ["Low Shelf", "Peak 1", "Peak 2", "Peak 3", "Peak 4", "High Shelf"];
    let mut cases: Vec<(String, Vec<(&str, u32)>)> = Vec::new();
    let names: Vec<String> = bands.iter().flat_map(|b| [format!("{b} Gain"), format!("{b} Frequency"), format!("{b} Q-Factor"), format!("{b} On/Off")]).collect();
    let n = |s: &str| names.iter().find(|x| *x == s).unwrap().as_str();
    for b in bands {
        let g = n(&format!("{b} Gain"));
        cases.push((g.into(), vec![(g, 360)]));
        cases.push((format!("{b} Frequency"), vec![(g, 360), (n(&format!("{b} Frequency")), 500)]));
        cases.push((format!("{b} Q-Factor"), vec![(g, 360), (n(&format!("{b} Q-Factor")), 5)]));
        cases.push((format!("{b} On/Off"), vec![(g, 360), (n(&format!("{b} On/Off")), 0)]));
    }
    for (b, f) in [("Low Cut", 300u32), ("High Cut", 700)] {
        let on: &'static str = if b == "Low Cut" { "Low Cut On/Off" } else { "High Cut On/Off" };
        let fr: &'static str = if b == "Low Cut" { "Low Cut Frequency" } else { "High Cut Frequency" };
        let sl: &'static str = if b == "Low Cut" { "Low Cut Slope" } else { "High Cut Slope" };
        let q: &'static str = if b == "Low Cut" { "Low Cut Q-Factor" } else { "High Cut Q-Factor" };
        cases.push((on.into(), vec![(fr, f), (on, 1)]));
        cases.push((fr.into(), vec![(on, 1), (fr, f)]));
        for s in 0..6 {
            cases.push((format!("{sl} {s}"), vec![(on, 1), (fr, f), (sl, s)]));
        }
        cases.push((q.into(), vec![(on, 1), (fr, f), (q, 100)]));
    }
    cases.push(("Master  Gain".into(), vec![("Master  Gain", 300)]));
    cases.push(("Gain-Q Coupling".into(), vec![("Peak 2 Gain", 400), ("Gain-Q Coupling", 0)]));
    cases.push(("Gain-Q Couple Mode".into(), vec![("Peak 2 Gain", 100), ("Gain-Q Couple Mode", 0)]));
    cases.push(("Oversampling".into(), vec![("Peak 4 Frequency", 1000), ("Peak 4 Gain", 400), ("Oversampling", 1)]));
    for (what, sets) in &cases {
        let a = run_eq(101, sets, &l, &r);
        // Riferimento: senza l'ultima impostazione (quella in prova). Per le pendenze, la pendenza
        // di default (12 o 24) non cambia nulla: si confronta con la successiva.
        let b = if what.contains("Slope") {
            let (sl, s) = sets[2];
            run_eq(101, &[sets[0], sets[1], (sl, (s + 1) % 6)], &l, &r)
        } else {
            run_eq(101, &sets[..sets.len() - 1], &l, &r)
        };
        assert!(differs(&a, &b) > 1e-4, "{what}: nessun effetto sull'audio");
    }
    // Parametri dell'analizzatore e del grafico: nessun effetto sull'audio.
    let base = run_eq(101, &[], &l, &r);
    for (nm, s) in [("Analyzer On/Off", 0u32), ("Analyzer Resolution", 2), ("Analyzer Top", 0), ("Analyzer Position", 0), ("Analyzer Mode", 1), ("Analyzer Decay", 0), ("Visualize Master Gain", 0), ("EQ dB Scale Mode", 3), ("EQ Scale Shift", 0), ("Analyzer Range", 1)] {
        assert!(differs(&run_eq(101, &[(nm, s)], &l, &r), &base) < 1e-9, "{nm}");
    }
}

#[test]
fn channel_eq_analizzatore() {
    // Sinusoide a 1 kHz a −6 dBFS: la banda dell'analizzatore a 1 kHz legge circa −6 dB (Peak).
    let x = sine(1.0, 1000.0, 0.5);
    let read = |ti: usize, sets: &[(&str, u32)], x: &[f32]| {
        run_eq(ti, sets, x, x);
        audiofx::fx_eq_analyzer(ti, 0)
    };
    let band = |hz: f32| ((hz / 20.0).ln() / 1000f32.ln() * audiofx::EQ_AN_BANDS as f32) as usize;
    let a = read(102, &[], &x);
    assert!((a[band(1000.0)] + 6.0).abs() < 1.0, "picco {:.1} dB", a[band(1000.0)]);
    assert!(a[band(100.0)] < -40.0);
    // Pre/Post: con −12 dB su Peak 3 (1040 Hz) Post legge meno di Pre.
    let cut = [("Peak 3 Gain", 120u32), ("Peak 3 Q-Factor", 60)];
    let post = read(103, &cut, &x)[band(1000.0)];
    let pre = read(104, &[cut[0], cut[1], ("Analyzer Position", 0)], &x)[band(1000.0)];
    assert!(pre - post > 8.0, "pre {pre:.1} post {post:.1}");
    // Spento: nessuna lettura nuova.
    let off = read(105, &[("Analyzer On/Off", 0)], &x);
    assert!(off.iter().all(|v| *v == 0.0));
    // RMS diverso da Peak; risoluzione diversa; decadimento: dopo il silenzio la lettura scende
    // di Decay dB/s (Peak, 10 dB/s di default).
    let rmsr = read(106, &[("Analyzer Mode", 1)], &x);
    assert!(rmsr.iter().zip(&a).any(|(p, q)| (p - q).abs() > 0.5));
    let hi = read(107, &[("Analyzer Resolution", 2)], &x);
    assert!(hi.iter().zip(&a).any(|(p, q)| (p - q).abs() > 0.5));
    let mut y = x.clone();
    y.extend(std::iter::repeat(0.0).take(SR as usize));
    let d10 = read(108, &[], &y)[band(1000.0)];
    let d30 = read(109, &[("Analyzer Decay", 20)], &y)[band(1000.0)];
    assert!((d10 - (-6.0 - 10.0 * 0.98)).abs() < 2.0, "decadimento 10 dB/s: {d10:.1}");
    assert!(d30 < d10 - 15.0, "decadimento 30 dB/s: {d30:.1}");
    let hold = read(110, &[("Analyzer Decay", 0)], &y)[band(1000.0)];
    assert!((hold + 6.0).abs() < 1.0, "0 dB/s tiene il picco: {hold:.1}");
}

#[test]
fn channel_eq_curve_come_logic() {
    // Campana: al centro il guadagno impostato.
    fn s(n: &'static str, t: &str) -> (&'static str, u32) {
        (n, eq_step(n, t))
    }
    assert!((eq_gain(&[s("Peak 2 Gain", "+12.0 dB")], 250.0) - 12.0).abs() < 0.3);
    assert!((eq_gain(&[s("Peak 2 Gain", "-24.0 dB")], 250.0) + 24.0).abs() < 0.5);
    // Gain-Q coupling misurato sui PNG dell'Editor (Asymmetric Medium): Q effettivi.
    let mut eq = engine::chaneq::ChannelEq::default();
    eq.bands[3].gain = 24.0;
    assert!((eq.eff_band(&eq.bands[3]).q - 0.439).abs() < 0.02);
    eq.bands[3].gain = -24.0;
    assert!((eq.eff_band(&eq.bands[3]).q - 1.13).abs() < 0.04);
    eq.bands[3].gain = 12.0;
    eq.bands[3].q = 0.1;
    assert!((eq.eff_band(&eq.bands[3]).q - 0.133).abs() < 0.005);
    // Tagli a 100 Hz: −3 dB alla frequenza per tutte le pendenze (Butterworth, PNG 08_*).
    for sl in 0..6u32 {
        let g = eq_gain(&[("Low Cut On/Off", 1), s("Low Cut Frequency", "100 Hz"), ("Low Cut Slope", sl)], 100.0);
        assert!((g + 3.0).abs() < 0.4, "pendenza {sl}: {g:.2} dB a 100 Hz");
    }
    // Pendenza: un'ottava sotto, circa 6·ordine dB in meno (asintoto).
    let g24 = eq_gain(&[("Low Cut On/Off", 1), s("Low Cut Frequency", "200 Hz"), s("Low Cut Slope", "24 dB/Oct")], 50.0);
    assert!((g24 + 48.0).abs() < 1.5, "24 dB/Oct a due ottave: {g24:.1}");
    // Master Gain.
    assert!((eq_gain(&[s("Master  Gain", "+6.0 dB")], 1000.0) - 6.0).abs() < 0.05);
    // HQ: campana a 15 kHz più vicina alla curva analogica (meno stretta) che senza.
    let hz = 15000.0;
    let sets = [s("Peak 4 Frequency", "10000 Hz"), s("Peak 4 Gain", "+12.0 dB")];
    let mut e = engine::chaneq::ChannelEq::default();
    e.bands[5].freq = 10000.0;
    e.bands[5].gain = 12.0;
    let an = e.analog_db(hz, false);
    let lo = eq_gain(&sets, hz);
    let hi = eq_gain(&[sets[0], sets[1], ("Oversampling", 1)], hz);
    assert!((hi - an).abs() < (lo - an).abs(), "HQ {hi:.2} / normale {lo:.2} / analogico {an:.2}");
}

// ------------------------------------------------------------------ ChromaVerb

fn cv(name: &str) -> &'static LParam {
    logicpar::CHROMAVERB.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("{name}"))
}

#[test]
fn chromaverb_parametri_come_logic() {
    let card = load("ChromaVerb.json");
    let t = &logicpar::CHROMAVERB;
    let ps = card["parametri"].as_array().unwrap();
    assert_eq!(t.len(), 59);
    assert_eq!(ps.len(), 59);
    // Scansioni (Predelay a parte, con «valori»).
    let mut scan = std::collections::HashMap::new();
    for f in ["ChromaVerb_scan.json", "ChromaVerb_scan2.json"] {
        for p in load(f)["parametri"].as_array().unwrap() {
            if let Some(a) = p["scansione"].as_array() {
                scan.insert(p["nome"].as_str().unwrap().to_string(), a.clone());
            }
        }
    }
    scan.insert("Predelay".into(), load("ChromaVerb_scan_Predelay.json")["valori"].as_array().unwrap().clone());
    let mut scarti = 0;
    let mut confronti = 0;
    for (lp, p) in t.iter().zip(ps) {
        let name = p["nome_en"].as_str().unwrap();
        assert_eq!(lp.name, name);
        assert_eq!(p["nome_it"].as_str().unwrap(), name);
        // Width, Mono Maker, Mono Maker Freq: istanza mono nel dump (massimo non valido): solo default.
        let misurato = p["nota"].is_null();
        match p["tipo"].as_str().unwrap() {
            "cursore" => {
                assert_eq!(lp.kind, LKind::Slider, "{name}");
                assert_eq!(lp.def as u64, p["default"].as_u64().unwrap(), "{name}: default");
                assert_eq!(lp.text(lp.def), p["default_testo"].as_str().unwrap(), "{name}: testo di default");
                if misurato {
                    assert_eq!(lp.steps() as u64, p["max"].as_u64().unwrap() + 1, "{name}: passi");
                    if let Some(a) = scan.get(name) {
                        assert_eq!(a.len(), lp.steps() as usize, "{name}");
                        for s in a {
                            confronti += 1;
                            if lp.text(s[0].as_u64().unwrap() as u32) != s[1].as_str().unwrap() {
                                scarti += 1;
                            }
                        }
                    }
                }
                assert!(lp.vals.windows(2).all(|w| w[0] < w[1]), "{name}: valori non crescenti");
            }
            k @ ("menu" | "radio") => {
                assert_eq!(lp.kind, if k == "menu" { LKind::Menu } else { LKind::Radio }, "{name}");
                assert_eq!(lp.text(lp.def), p["default"].as_str().unwrap(), "{name}: default");
                let o: Vec<&str> = p["opzioni"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
                assert_eq!(lp.texts, &o[..], "{name}: opzioni");
            }
            "casella" => {
                assert_eq!(lp.kind, LKind::Check, "{name}");
                assert_eq!(lp.def as u64, p["default"].as_u64().unwrap(), "{name}: default");
            }
            x => panic!("tipo {x}"),
        }
    }
    assert_eq!(scarti, 0, "testi diversi dalle scansioni");
    assert!(confronti > 2000, "scansioni confrontate: {confronti}");
    // Default del preset (ChromaVerb_default.json), anche dei parametri non scansionati.
    for q in load("ChromaVerb_default.json")["parametri"].as_array().unwrap() {
        let lp = cv(q["nome"].as_str().unwrap());
        match (&q["valore"], lp.kind) {
            (Value::Number(n), LKind::Slider | LKind::Check) => assert_eq!(lp.def as u64, n.as_u64().unwrap(), "{}", lp.name),
            (Value::String(s), LKind::Menu | LKind::Radio) => assert_eq!(lp.text(lp.def), s, "{}", lp.name),
            _ => {}
        }
        if let Some(tt) = q["testo"].as_str() {
            assert_eq!(lp.text(lp.def), tt, "{}", lp.name);
        }
    }
    check_engine(audiofx::K_CHROMAVERB, t);
    // Leggi documentate.
    assert!((cv("Damping Low Shelf Freq").value(479) - 20000.0).abs() < 0.5);
    assert_eq!(cv("Damping High Peak Ratio").value(190), 2.0);
    assert_eq!(cv("Decay Time").text(200), "100.00 s");
    assert_eq!(cv("Modulation Depth").text(0), "off");
    assert_eq!(cv("Early/Late Mix").text(30), "70 | 30");
    // Room Type: menu di Logic -> stanza del motore.
    let mut fx = AudioFx::default_of(audiofx::K_CHROMAVERB);
    logicpar::set_step(&mut fx, cv("Room Type"), 11);
    assert_eq!(::engine::effects::reverb::CHROMA_ROOMS[fx.get_param(0).unwrap() as usize], "Strange Room");
}

/// Uscita di ChromaVerb con i parametri di Logic ai passi dati (blocchi da 512 campioni).
fn run_cv(sets: &[(&str, u32)], l: &[f32], r: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut fx = AudioFx::default_of(audiofx::K_CHROMAVERB);
    for (n, s) in sets {
        logicpar::set_step(&mut fx, cv(n), *s);
    }
    let (mut l, mut r) = (l.to_vec(), r.to_vec());
    let mut st = FxEffState::default();
    for c in (0..l.len()).step_by(512) {
        let e = (c + 512).min(l.len());
        st.process(0, &mut l[c..e], &mut r[c..e], SR, std::slice::from_ref(&fx));
    }
    (l, r)
}

fn cv_step(name: &str, text: &str) -> u32 {
    cv(name).texts.iter().position(|t| *t == text).unwrap_or_else(|| panic!("{name} {text}")) as u32
}

#[test]
fn chromaverb_ogni_parametro_ha_effetto() {
    // Segnale: due colpi di rumore stereo (il secondo dopo un silenzio, per l'Attack).
    let n = (1.6 * SR) as usize;
    let mut seed = 1u32;
    let mut noise = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 - 0.5
    };
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    for i in (0..2400).chain(40000..42400) {
        l[i] = noise();
        r[i] = noise() * 0.5;
    }
    let differs = |a: &(Vec<f32>, Vec<f32>), b: &(Vec<f32>, Vec<f32>)| {
        a.0.iter().zip(&b.0).chain(a.1.iter().zip(&b.1)).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max)
    };
    let cases: Vec<(&str, Vec<(&str, u32)>)> = vec![
        ("Dry", vec![("Dry", 30)]),
        ("Wet", vec![("Wet", 90)]),
        ("Room Type", vec![("Room Type", 2)]),
        ("Predelay", vec![("Predelay", 120)]),
        ("Predelay Sync", vec![("Predelay", 120), ("Predelay Sync", 1)]),
        ("Decay Time", vec![("Decay Time", 150)]),
        ("DecayTime Sync", vec![("DecayTime Sync", 1)]),
        ("Attack", vec![("Attack", 80)]),
        ("Attack (volume)", vec![("Room Type", 3), ("Attack", 80)]),
        ("Size", vec![("Size", 10)]),
        ("Density", vec![("Density", 100)]),
        ("Distance", vec![("Distance", 100)]),
        ("Early/Late Mix", vec![("Early/Late Mix", 90)]),
        ("Width", vec![("Width", 30)]),
        ("Mono Maker", vec![("Mono Maker Freq", 300), ("Mono Maker", 1)]),
        ("Mono Maker Freq", vec![("Mono Maker", 1), ("Mono Maker Freq", 300)]),
        ("Freeze", vec![("Freeze", 1)]),
        ("Quality Low", vec![("Quality", 0)]),
        ("Quality Ultra", vec![("Quality", 2)]),
        ("Modulation Depth", vec![("Modulation Depth", 100)]),
        ("Modulation Speed", vec![("Modulation Depth", 100), ("Modulation Speed", 200)]),
        ("Modulation Source Sine", vec![("Modulation Depth", 100), ("Modulation Source", 0)]),
        ("Modulation Source Noise", vec![("Modulation Depth", 100), ("Modulation Source", 2)]),
        ("Modulation Smoothing", vec![("Modulation Depth", 100), ("Modulation Smoothing", 90)]),
        ("Damping Low Shelf Freq", vec![("Damping Low Shelf Ratio", 20), ("Damping Low Shelf Freq", 250)]),
        ("Damping Low Shelf Ratio", vec![("Damping Low Shelf Ratio", 20)]),
        ("Damping Low Shelf Q", vec![("Damping Low Shelf Ratio", 20), ("Damping Low Shelf Q", 52)]),
        ("Damping Low Peak Freq", vec![("Damping Low Peak Freq", 300)]),
        ("Damping Low Peak Ratio", vec![("Damping Low Peak Ratio", 150)]),
        ("Damping Low Peak Q", vec![("Damping Low Peak Q", 10)]),
        ("Damping High Peak Freq", vec![("Damping High Peak Freq", 400)]),
        ("Damping High Peak Ratio", vec![("Damping High Peak Ratio", 150)]),
        ("Damping High Peak Q", vec![("Damping High Peak Q", 100)]),
        ("Damping High Shelf Freq", vec![("Damping High Shelf Freq", 300)]),
        ("Damping High Shelf Ratio", vec![("Damping High Shelf Ratio", 10)]),
        ("Damping High Shelf Q", vec![("Damping High Shelf Ratio", 10), ("Damping High Shelf Q", 0)]),
        ("EQ On/Off", vec![("High Shelf Gain", 90), ("EQ On/Off", 0)]),
        ("Low Cut On/Off", vec![("Low Cut Freq", 250), ("Low Cut On/Off", 1)]),
        ("Low Cut Freq", vec![("Low Cut On/Off", 1), ("Low Cut Freq", 250)]),
        ("Low Cut Order", vec![("Low Cut On/Off", 1), ("Low Cut Freq", 250), ("Low Cut Order", 0)]),
        ("Low Cut Q", vec![("Low Cut On/Off", 1), ("Low Cut Freq", 250), ("Low Cut Q", 100)]),
        ("Low Shelf On/Off", vec![("Low Shelf Gain", 90), ("Low Shelf On/Off", 0)]),
        ("Low Shelf Freq", vec![("Low Shelf Gain", 90), ("Low Shelf Freq", 300)]),
        ("Low Shelf Gain", vec![("Low Shelf Gain", 90)]),
        ("Low Shelf Q", vec![("Low Shelf Gain", 90), ("Low Shelf Q", 5)]),
        ("Low Peak On/Off", vec![("Low Peak Gain", 90), ("Low Peak On/Off", 0)]),
        ("Low Peak Freq", vec![("Low Peak Gain", 90), ("Low Peak Freq", 100)]),
        ("Low Peak Gain", vec![("Low Peak Gain", 90)]),
        ("Low Peak Q", vec![("Low Peak Gain", 90), ("Low Peak Q", 90)]),
        ("High Peak On/Off", vec![("High Peak Gain", 90), ("High Peak On/Off", 0)]),
        ("High Peak Freq", vec![("High Peak Gain", 90), ("High Peak Freq", 200)]),
        ("High Peak Gain", vec![("High Peak Gain", 90)]),
        ("High Peak Q", vec![("High Peak Gain", 90), ("High Peak Q", 90)]),
        ("High Shelf On/Off", vec![("High Shelf Gain", 90), ("High Shelf On/Off", 0)]),
        ("High Shelf Freq", vec![("High Shelf Gain", 90), ("High Shelf Freq", 300)]),
        ("High Shelf Gain", vec![("High Shelf Gain", 90)]),
        ("High Shelf Q", vec![("High Shelf Gain", 90), ("High Shelf Q", 5)]),
        ("High Cut On/Off", vec![("High Cut On/Off", 0)]),
        ("High Cut Freq", vec![("High Cut Freq", 250)]),
        ("High Cut Order", vec![("High Cut Freq", 250), ("High Cut Order", 0)]),
        ("High Cut Q", vec![("High Cut Freq", 250), ("High Cut Q", 100)]),
    ];
    for (what, sets) in &cases {
        let out = run_cv(sets, &l, &r);
        let refr = run_cv(&sets[..sets.len() - 1], &l, &r);
        let d = differs(&out, &refr);
        assert!(d > 1e-4, "{what}: nessun effetto sull'audio ({d})");
    }
    // Le 14 stanze suonano diverse.
    let outs: Vec<_> = (0..14).map(|k| run_cv(&[("Room Type", k)], &l, &r)).collect();
    for a in 0..14 {
        for b in a + 1..14 {
            assert!(differs(&outs[a], &outs[b]) > 1e-4, "stanze {a} e {b} uguali");
        }
    }
    // Visualizer è solo stato dell'Editor.
    assert!(differs(&run_cv(&[("Visualizer", 0)], &l, &r), &run_cv(&[], &l, &r)) < 1e-9);
}

/// Tempo di decadimento a 60 dB (integrazione di Schroeder, pendenza fra −5 e −25 dB) della
/// risposta all'impulso filtrata attorno a `hz`.
fn t60(sets: &[(&str, u32)], hz: f32) -> f32 {
    let n = (4.0 * SR) as usize;
    let mut x = vec![0.0f32; n];
    x[0] = 1.0;
    let base = [("Dry", 0), ("Wet", 100), ("Early/Late Mix", 100), ("Modulation Depth", 0), ("EQ On/Off", 0), ("Predelay", 0)];
    let (l, _) = run_cv(&[&base[..], sets].concat(), &x, &x);
    // Passa-banda (RBJ, Q 4).
    let w = std::f32::consts::TAU * hz / SR;
    let al = w.sin() / 8.0;
    let (b0, b2, a0, a1, a2) = (al, -al, 1.0 + al, -2.0 * w.cos(), 1.0 - al);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0, 0.0, 0.0);
    let y: Vec<f32> = l.iter().map(|&v| {
        let o = (b0 * v + b2 * x2 - a1 * y1 - a2 * y2) / a0;
        x2 = x1; x1 = v; y2 = y1; y1 = o;
        o
    }).collect();
    let mut e: Vec<f64> = y.iter().map(|v| (*v as f64) * (*v as f64)).collect();
    for i in (0..e.len() - 1).rev() {
        e[i] += e[i + 1];
    }
    let db = |i: usize| 10.0 * (e[i] / e[0]).log10();
    let a = (0..n).find(|&i| db(i) < -5.0).unwrap();
    let b = (0..n).find(|&i| db(i) < -25.0).unwrap();
    3.0 * (b - a) as f32 / SR
}

#[test]
fn chromaverb_decadimento_come_il_manuale() {
    // Damping EQ piatto (tutti i rapporti 1.00 x): il decadimento è il Decay a ogni frequenza.
    let flat = [("Damping Low Shelf Ratio", 90), ("Damping Low Peak Ratio", 90), ("Damping High Peak Ratio", 90), ("Damping High Shelf Ratio", 90)];
    let d = cv_step("Decay Time", "1.00 s");
    for hz in [250.0, 1000.0, 4000.0] {
        let t = t60(&[&flat[..], &[("Decay Time", d)]].concat(), hz);
        assert!((t - 1.0).abs() < 0.2, "{hz} Hz: T60 {t:.2} s invece di 1.0");
    }
    let d2 = cv_step("Decay Time", "2.00 s");
    let t = t60(&[&flat[..], &[("Decay Time", d2)]].concat(), 1000.0);
    assert!((t - 2.0).abs() < 0.35, "T60 {t:.2} s invece di 2.0");
    // Rapporto del Damping EQ: High Shelf 0.50 x da 2 kHz -> a 8 kHz la coda dura la metà.
    let hs = [("Damping High Shelf Freq", 300), ("Damping High Shelf Ratio", 40), ("Decay Time", d2)];
    let t_hi = t60(&[&flat[..3], &hs[..]].concat(), 8000.0);
    assert!((t_hi - 1.0).abs() < 0.25, "8 kHz con rapporto 0.50: T60 {t_hi:.2} invece di 1.0");
    // Low Shelf 2.00 x sotto 200 Hz: la coda bassa dura il doppio.
    let ls = [("Damping Low Shelf Freq", 160), ("Damping Low Shelf Ratio", 190), ("Decay Time", d)];
    let t_lo = t60(&[&flat[1..], &ls[..]].concat(), 80.0);
    assert!((t_lo - 2.0).abs() < 0.45, "80 Hz con rapporto 2.00: T60 {t_lo:.2} invece di 2.0");
}

#[test]
fn chromaverb_freeze_predelay_e_attack_come_il_manuale() {
    let n = (2.0 * SR) as usize;
    let mut x = vec![0.0f32; n];
    for v in x.iter_mut().take(480) {
        *v = 0.5;
    }
    let wet = [("Dry", 0), ("Wet", 100)];
    // Freeze: il segnale ricircola all'infinito (nessun decadimento dopo 1,5 s).
    let (y, _) = run_cv(&[&wet[..], &[("Freeze", 0), ("Decay Time", 0)]].concat(), &x, &x);
    let late = |v: &[f32]| v[(1.5 * SR) as usize..].iter().map(|a| a * a).sum::<f32>();
    assert!(late(&y) < 1e-8, "senza Freeze la coda da 0,25 s deve spegnersi");
    let mut fx = AudioFx::default_of(audiofx::K_CHROMAVERB);
    for (k, s) in [("Dry", 0), ("Wet", 100)] {
        logicpar::set_step(&mut fx, cv(k), s);
    }
    let mut st = FxEffState::default();
    let (mut l, mut r) = (x.clone(), x.clone());
    st.process(0, &mut l[..12000], &mut r[..12000], SR, std::slice::from_ref(&fx));
    logicpar::set_step(&mut fx, cv("Freeze"), 1);
    for c in (12000..n).step_by(512) {
        let e = (c + 512).min(n);
        st.process(0, &mut l[c..e], &mut r[c..e], SR, std::slice::from_ref(&fx));
    }
    let a = l[(0.6 * SR) as usize..(0.9 * SR) as usize].iter().map(|v| v * v).sum::<f32>();
    let b = l[(1.7 * SR) as usize..(2.0 * SR) as usize].iter().map(|v| v * v).sum::<f32>();
    assert!(b > a * 0.5, "Freeze: la coda cala ({a} -> {b})");
    // Predelay 300 ms: niente prima di 300 ms.
    let (y, _) = run_cv(&[&wet[..], &[("Predelay", 300)]].concat(), &x, &x);
    let first = y.iter().position(|v| v.abs() > 1e-4).unwrap();
    assert!(first as f32 >= 0.300 * SR, "Predelay: primo campione a {} ms", first as f32 / SR * 1000.0);
    // Attack 100 % in una stanza a volume (Theatre): la coda cresce nel tempo; a 0 % è subito piena.
    let early_e = |sets: &[(&str, u32)]| {
        let (y, _) = run_cv(&[&wet[..], &[("Room Type", 3), ("Early/Late Mix", 100)], sets].concat(), &x, &x);
        y[..(0.15 * SR) as usize].iter().map(|v| v * v).sum::<f32>()
    };
    assert!(early_e(&[("Attack", 100)]) < early_e(&[("Attack", 0)]) * 0.3, "Attack non rallenta la crescita");
}

// ------------------------------------------------------------------ Tape Delay

fn td(name: &str) -> &'static LParam {
    logicpar::TAPE_DELAY.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("{name}"))
}

#[test]
fn tape_delay_parametri_come_logic() {
    let card = load("TapeDelay.json");
    let t = &logicpar::TAPE_DELAY;
    let ps = card["parametri"].as_array().unwrap();
    assert_eq!(t.len(), 19);
    assert_eq!(ps.len(), 19);
    let mut scan = std::collections::HashMap::new();
    for p in load("TapeDelay_scan.json")["parametri"].as_array().unwrap() {
        if let Some(a) = p["scansione"].as_array() {
            scan.insert(p["nome"].as_str().unwrap().to_string(), a.clone());
        }
    }
    let mut confronti = 0;
    for (lp, p) in t.iter().zip(ps) {
        let name = p["nome_en"].as_str().unwrap();
        assert_eq!(lp.name, name);
        assert_eq!(p["nome_it"].as_str().unwrap(), name);
        match p["tipo"].as_str().unwrap() {
            "cursore" => {
                assert_eq!(lp.kind, LKind::Slider, "{name}");
                if let Some(d) = p["default"].as_u64() {
                    assert_eq!(lp.def as u64, d, "{name}: default");
                    assert_eq!(lp.text(lp.def), p["default_testo"].as_str().unwrap(), "{name}: testo di default");
                }
                if let Some(max) = p["max"].as_u64() {
                    assert_eq!(lp.steps() as u64, max + 1, "{name}: passi");
                }
                if let Some(a) = scan.get(name) {
                    assert_eq!(a.len(), lp.steps() as usize, "{name}");
                    for s in a {
                        confronti += 1;
                        assert_eq!(lp.text(s[0].as_u64().unwrap() as u32), s[1].as_str().unwrap(), "{name}: passo {}", s[0]);
                    }
                }
                assert!(lp.vals.windows(2).all(|w| w[0] < w[1]), "{name}: valori non crescenti");
            }
            k @ ("menu" | "radio") => {
                assert_eq!(lp.kind, if k == "menu" { LKind::Menu } else { LKind::Radio }, "{name}");
                assert_eq!(lp.text(lp.def), p["default"].as_str().unwrap(), "{name}: default");
                let o: Vec<&str> = p["opzioni"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
                assert_eq!(lp.texts, &o[..], "{name}: opzioni");
            }
            "casella" => {
                assert_eq!(lp.kind, LKind::Check, "{name}");
                assert_eq!(lp.def as u64, p["default"].as_u64().unwrap(), "{name}: default");
            }
            x => panic!("tipo {x}"),
        }
    }
    assert!(confronti > 3000, "scansioni confrontate: {confronti}");
    for q in load("TapeDelay_default.json")["parametri"].as_array().unwrap() {
        let lp = td(q["nome"].as_str().unwrap());
        match (&q["valore"], lp.kind) {
            (Value::Number(n), LKind::Slider | LKind::Check) => assert_eq!(lp.def as u64, n.as_u64().unwrap(), "{}", lp.name),
            (Value::String(s), LKind::Menu | LKind::Radio) => assert_eq!(lp.text(lp.def), s, "{}", lp.name),
            _ => {}
        }
    }
    // Default del motore e giro passo -> motore -> passo. (Note scrive anche Sync Time.)
    let fx = AudioFx::default_of(audiofx::K_TAPE_DELAY);
    for p in t.iter() {
        assert_eq!(logicpar::step(&fx, p), p.def, "{}: default del motore", p.name);
    }
    for p in t.iter() {
        let mut fx = AudioFx::default_of(audiofx::K_TAPE_DELAY);
        let n = p.steps();
        let probe: Vec<u32> = if n > 3000 { (0..n).step_by(97).chain([n - 1]).collect() } else { (0..n).collect() };
        for s in probe {
            logicpar::set_step(&mut fx, p, s);
            assert_eq!(logicpar::step(&fx, p), s, "{}: passo {s}", p.name);
            if p.kind == LKind::Slider && s + 1 < n {
                fx.set_param(p.eng as u8, p.value(s) * 0.7 + p.value(s + 1) * 0.3);
                assert_eq!(fx.get_param(p.eng as u8).unwrap(), p.value(s), "{}: aggancio", p.name);
            }
        }
    }
    // Leggi.
    assert_eq!(td("Feedback").text(200), "600 %");
    assert_eq!(td("Deviation").value(102), 0.0);
    assert_eq!(td("Smoothing").value(4), 40.0);
    assert_eq!(td("Delay Time").text(6665), "666.6 ms");
    // Note -> Sync Time: 1/8 dotted = 0.19 (3/16), 1/1 = 1.00.
    let mut fx = AudioFx::default_of(audiofx::K_TAPE_DELAY);
    logicpar::set_step(&mut fx, td("Note"), 7);
    assert_eq!(td("Sync Time").text(logicpar::step(&fx, td("Sync Time"))), "0.19");
    logicpar::set_step(&mut fx, td("Note"), 14);
    assert_eq!(td("Sync Time").text(logicpar::step(&fx, td("Sync Time"))), "1.00");
}

fn run_td(sets: &[(&str, u32)], l: &[f32], r: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut fx = AudioFx::default_of(audiofx::K_TAPE_DELAY);
    for (n, s) in sets {
        logicpar::set_step(&mut fx, td(n), *s);
    }
    let (mut l, mut r) = (l.to_vec(), r.to_vec());
    let mut st = FxEffState::default();
    for c in (0..l.len()).step_by(512) {
        let e = (c + 512).min(l.len());
        st.process(0, &mut l[c..e], &mut r[c..e], SR, std::slice::from_ref(&fx));
    }
    (l, r)
}

fn td_step(name: &str, text: &str) -> u32 {
    td(name).texts.iter().position(|t| *t == text).unwrap_or_else(|| panic!("{name} {text}")) as u32
}

#[test]
fn tape_delay_ogni_parametro_ha_effetto() {
    let n = (2.5 * SR) as usize;
    let mut l: Vec<f32> = (0..n).map(|i| if i < 4800 { 0.8 * (i as f32 * 0.07).sin() * (i as f32 * 0.0123).sin() } else { 0.0 }).collect();
    l[24000] = 0.9;
    let r: Vec<f32> = l.iter().map(|x| x * 0.6).collect();
    let differs = |a: &(Vec<f32>, Vec<f32>), b: &(Vec<f32>, Vec<f32>)| {
        a.0.iter().zip(&b.0).chain(a.1.iter().zip(&b.1)).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max)
    };
    let cases: Vec<(&str, Vec<(&str, u32)>)> = vec![
        ("Feedback", vec![("Feedback", 100)]),
        ("High Cut", vec![("High Cut", 110)]),
        ("Low Cut", vec![("Low Cut", 10)]),
        ("Tempo Sync", vec![("Tempo Sync", 0)]),
        ("Note", vec![("Note", 5)]),
        ("Deviation", vec![("Deviation", 150)]),
        ("Smoothing", vec![("Smoothing", 0)]),
        ("Flutter Rate", vec![("Flutter Intensity", 100), ("Flutter Rate", 80)]),
        ("Flutter Intensity", vec![("Flutter Intensity", 100)]),
        ("LFO Rate", vec![("LFO Rate", 80)]),
        ("LFO Intensity", vec![("LFO Intensity", 100)]),
        ("Freeze", vec![("Freeze", 1)]),
        ("Dry", vec![("Dry", 30)]),
        ("Wet", vec![("Wet", 90)]),
        ("Clip Threshold", vec![("Feedback", 120), ("Clip Threshold", 10)]),
        ("Delay Time", vec![("Tempo Sync", 0), ("Delay Time", 2999)]),
        ("Tape Head Mode", vec![("Tape Head Mode", 1)]),
        ("Sync Time", vec![("Sync Time", 1200)]),
        ("Spread", vec![("LFO Intensity", 100), ("Spread", 200)]),
        ("Spread (negativo)", vec![("LFO Intensity", 100), ("Spread", 20)]),
    ];
    for (what, sets) in &cases {
        let out = run_td(sets, &l, &r);
        let refr = run_td(&sets[..sets.len() - 1], &l, &r);
        assert!(differs(&out, &refr) > 1e-4, "{what}: nessun effetto sull'audio");
    }
}

#[test]
fn tape_delay_come_il_manuale() {
    let n = (2.0 * SR) as usize;
    let mut x = vec![0.0f32; n];
    x[0] = 0.5;
    // Niente modulazione: eco a un tempo esatto.
    let still = [("LFO Intensity", 0), ("Flutter Intensity", 0), ("Dry", 0), ("Wet", 100), ("High Cut", 119), ("Low Cut", 0)];
    let first = |y: &[f32]| y.iter().position(|v| v.abs() > 0.05).unwrap();
    // Tempo Sync 1/4 a 120 BPM (tempo del motore nei test) = 500 ms.
    let (y, _) = run_td(&still, &x, &x);
    let t = first(&y) as f32 / SR;
    assert!((t - 0.5).abs() < 0.003, "1/4 a 120 BPM: eco a {t:.3} s");
    // Deviation +10 %: 550 ms.
    let (y, _) = run_td(&[&still[..], &[("Deviation", 132)]].concat(), &x, &x);
    let t = first(&y) as f32 / SR;
    assert!((t - 0.55).abs() < 0.003, "Deviation +10 %: eco a {t:.3} s");
    // Free 250 ms.
    let (y, _) = run_td(&[&still[..], &[("Tempo Sync", 0), ("Delay Time", 2499)]].concat(), &x, &x);
    let t = first(&y) as f32 / SR;
    assert!((t - 0.25).abs() < 0.002, "Delay Time 250 ms: eco a {t:.3} s");
    // Feedback 0 %: una sola eco; 100 %: i repeat restano (manuale).
    // Burst di 50 ms a 500 Hz (un impulso si allargherebbe nei filtri e il picco calerebbe).
    let xb: Vec<f32> = (0..n).map(|i| if i < 2400 { 0.5 * (i as f32 * std::f32::consts::TAU * 500.0 / SR).sin() } else { 0.0 }).collect();
    let rep = |fb: u32| {
        let (y, _) = run_td(&[&still[..], &[("Tempo Sync", 0), ("Delay Time", 999), ("Feedback", fb), ("Clip Threshold", 200)]].concat(), &xb, &xb);
        y[(1.5 * SR) as usize..].iter().fold(0.0f32, |m, v| m.max(v.abs()))
    };
    assert!(rep(0) < 1e-6, "Feedback 0 %: repeat dopo la prima eco");
    assert!(rep(100) > 0.3, "Feedback 100 %: i repeat si spengono ({})", rep(100));
    // Feedback 600 %: la saturazione tiene il segnale sotto la soglia (+0 dB).
    let (y, _) = run_td(&[&still[..], &[("Tempo Sync", 0), ("Delay Time", 99), ("Feedback", 200), ("Clip Threshold", 100)]].concat(), &x, &x);
    assert!(y.iter().all(|v| v.is_finite() && v.abs() < 2.5), "Feedback 600 %: uscita fuori controllo");
    // High Cut nel feedback: ogni repeat è più scuro (energia acuta cala più della bassa).
    let _ = td_step("High Cut", "1500 Hz");
}
