//! Verifica della Fase 27 (audit di parità P-001, P-007): mandata nuova a −∞, impostazioni
//! channel strip con gli effetti di Sonora, gruppi con la proprietà Colore.

use engine::audiofx::AudioFx;
use engine::{BusSend, ChannelStripSetting, Group, InstrumentKind, Project};

/// P-001 (B-014): la mandata nuova nasce a −∞ dB, cioè guadagno nullo.
#[test]
fn mandata_nuova_a_meno_infinito() {
    let s = BusSend { bus: 0, level_db: -60.0, pre: false, post_pan: false, on: true, ..Default::default() };
    assert_eq!(engine::send_gain(s.level_db), 0.0);
    assert!(engine::send_gain(0.0) > 0.99);
}

/// M-055: Copia/Incolla impostazione channel strip porta anche gli effetti di Sonora.
#[test]
fn impostazione_channel_strip_con_effetti() {
    let mut p = Project::default();
    let a = p.add_track(InstrumentKind::Audio);
    let b = p.add_track(InstrumentKind::Audio);
    let mut t = p.track(a).unwrap().clone();
    t.sfx.push(AudioFx::default_of(0));
    t.sends.push(BusSend { bus: 2, level_db: -6.0, pre: false, post_pan: false, on: true, ..Default::default() });
    let cst = ChannelStripSetting::from_track("A", &t);
    assert_eq!(cst.sfx.len(), 1);
    let mut u = p.track(b).unwrap().clone();
    cst.apply_to(&mut u);
    assert_eq!(u.sfx.len(), 1);
    assert_eq!(u.sends.len(), 1);
    // Un'impostazione salvata senza il campo (file vecchi) si legge con zero effetti.
    let mut j = serde_json::to_value(&cst).unwrap();
    j.as_object_mut().unwrap().remove("sfx");
    let old: ChannelStripSetting = serde_json::from_value(j).unwrap();
    assert!(old.sfx.is_empty());
}

/// M-054: la proprietà Colore dei gruppi è spenta di default e si salva.
#[test]
fn gruppo_colore_salvato() {
    let mut g = Group::new(0);
    assert!(!g.color);
    g.color = true;
    let back: Group = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
    assert!(back.color);
    let mut j = serde_json::to_value(&g).unwrap();
    j.as_object_mut().unwrap().remove("color");
    let old: Group = serde_json::from_value(j).unwrap();
    assert!(!old.color);
}

/// B-068: legge pan di default «−3 dB con compensazione»; Pan stereo a larghezza piena con legge
/// 0 dB lascia L e R ai propri lati.
#[test]
fn panning_di_default_e_pan_stereo() {
    use engine::psettings::PanLaw;
    let p = Project::default();
    assert_eq!(p.settings.ext.pan_law, PanLaw::Minus3Comp);
    let (ll, lr) = PanLaw::Zero.mono_gains(-1.0);
    let (rl, rr) = PanLaw::Zero.mono_gains(1.0);
    assert!((ll - 1.0).abs() < 1e-4 && lr.abs() < 1e-4 && rl.abs() < 1e-4 && (rr - 1.0).abs() < 1e-4);
    let mut q = Project::default();
    let id = q.add_track(InstrumentKind::Audio);
    let t = q.track(id).unwrap();
    assert!(!t.pan_stereo && (t.pan_spread - 1.0).abs() < 1e-6);
}

/// M-054: le proprietà nuove dei gruppi sono spente di default.
#[test]
fn gruppo_proprieta_nuove() {
    let g = Group::new(1);
    assert!(!g.quantize_lock && !g.input && !g.zoom && !g.alternatives);
}

/// Formato Dual mono degli slot: il formato segue l'effetto quando si tolgono slot.
#[test]
fn slot_dual_mono_allineati() {
    let mut p = Project::default();
    let id = p.add_track(InstrumentKind::Audio);
    let t = p.track_mut(id).unwrap();
    for _ in 0..3 {
        t.sfx.push(AudioFx::default_of(0));
    }
    t.set_sfx_dual(2, true);
    assert!(t.sfx_is_dual(2) && !t.sfx_is_dual(0));
    t.remove_sfx(0);
    assert!(t.sfx_is_dual(1), "il formato scorre con l'effetto");
    t.sfx[0].set_enabled(false);
    t.retain_sfx(|f| f.enabled());
    assert_eq!(t.sfx.len(), 1);
    assert!(t.sfx_is_dual(0));
    let cst = ChannelStripSetting::from_track("x", t);
    assert_eq!(cst.sfx_dual, vec![true]);
}

/// Panning binaurale: si salva con la traccia; senza il campo la traccia resta col pan normale.
#[test]
fn panning_binaurale_salvato() {
    let mut p = Project::default();
    let id = p.add_track(InstrumentKind::Audio);
    p.track_mut(id).unwrap().binaural = Some(engine::binpan::BinPan { angle: 45.0, ..Default::default() });
    let j = serde_json::to_string(p.track(id).unwrap()).unwrap();
    let back: engine::Track = serde_json::from_str(&j).unwrap();
    assert_eq!(back.binaural.unwrap().angle, 45.0);
    let mut v = serde_json::to_value(p.track(id).unwrap()).unwrap();
    v.as_object_mut().unwrap().remove("binaural");
    let old: engine::Track = serde_json::from_value(v).unwrap();
    assert!(old.binaural.is_none());
}

/// Progetto con una nota tenuta su una traccia synth.
fn progetto_nota() -> Project {
    let mut p = Project::default();
    let t = p.add_track(InstrumentKind::Synth);
    let rid = p.alloc_id();
    let mut r = engine::Region::new(rid, "r", 0, engine::PPQ * 8, Vec::new());
    r.notes.push(engine::Note { pitch: 60, start: 0, length: engine::PPQ * 8, velocity: 110, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
    p.track_mut(t).unwrap().regions.push(r);
    p
}

/// Slot Dual mono: le letture dal vivo dell'istanza destra stanno nel secondo banco
/// (`TI_DUAL_R`) e sono indipendenti da quelle dell'istanza sinistra. Un Gain con il
/// bilanciamento tutto a sinistra lascia muto il canale destro: il Level Meter in Dual mono
/// legge segnale a sinistra e silenzio a destra.
#[test]
fn dual_mono_letture_di_entrambe_le_istanze() {
    use engine::audiofx::{self, AudioFx, R_PEAK_L, TI_DUAL_R};
    let mut p = progetto_nota();
    let t = &mut p.tracks[0];
    let mut g = AudioFx::default_of(audiofx::K_GAIN);
    if let AudioFx::Gain { balance, .. } = &mut g {
        *balance = -1.0;
    }
    t.sfx.push(g);
    t.sfx.push(AudioFx::default_of(audiofx::K_LEVEL_METER));
    t.set_sfx_dual(1, true);
    let out = engine::render::render_project(&p, 48000, 0.0);
    assert!(out.iter().step_by(2).any(|x| x.abs() > 0.01), "il canale sinistro suona");
    let l = audiofx::fx_read(0, 1, R_PEAK_L);
    let r = audiofx::fx_read(TI_DUAL_R, 1, R_PEAK_L);
    // Le letture di picco sono in dB.
    assert!(l > -40.0, "istanza sinistra: picco {l} dB");
    assert!(r < l - 40.0, "istanza destra muta: picco {r} dB (sinistra {l} dB)");
    // Stesso slot in formato Stereo: una sola istanza, il secondo banco non viene scritto.
    audiofx::fx_reset_readings();
    p.tracks[0].set_sfx_dual(1, false);
    engine::render::render_project(&p, 48000, 0.0);
    assert!(audiofx::fx_read(0, 1, R_PEAK_L) > -40.0);
    assert_eq!(audiofx::fx_read(TI_DUAL_R, 1, R_PEAK_L), 0.0);
}

/// Panning binaurale nel rendering del progetto: puck a destra → più energia a destra; Size più
/// grande → livello più basso; senza panning binaurale il canale resta al centro.
#[test]
fn panning_binaurale_nel_rendering() {
    use engine::binpan::BinPan;
    let en = |p: &Project| {
        let o = engine::render::render_project(p, 48000, 0.0);
        let l: f32 = o.iter().step_by(2).map(|x| x * x).sum();
        let r: f32 = o.iter().skip(1).step_by(2).map(|x| x * x).sum();
        (l, r)
    };
    let mut p = progetto_nota();
    let (l, r) = en(&p);
    assert!((l - r).abs() < 0.02 * l, "centro: {l} {r}");
    p.tracks[0].binaural = Some(BinPan { angle: 90.0, ..Default::default() });
    let (l1, r1) = en(&p);
    assert!(r1 > l1 * 1.5, "a destra: {l1} {r1}");
    p.tracks[0].binaural = Some(BinPan { angle: 90.0, size: 6.0, ..Default::default() });
    let (_, r2) = en(&p);
    assert!(r2 < r1 * 0.2, "Size 6 m: {r2} contro {r1}");
}
