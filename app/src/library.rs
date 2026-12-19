//! Libreria: patch (strumento + effetti + plug-in con stato) da applicare
//! alla traccia selezionata. Patch di fabbrica integrate e patch dell'utente
//! salvate in %APPDATA%\Sonora\Patches.

use crate::app::SonoraApp;
use eframe::egui::{self, Color32};
use engine::lang::tx;
use engine::{DrumParams, FxSettings, Instrument, PluginRef, SynthParams, Waveform};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Patch {
    pub name: String,
    pub category: String,
    pub instrument: Instrument,
    pub fx: FxSettings,
    #[serde(default)]
    pub inserts: Vec<PluginRef>,
    #[serde(default)]
    pub volume_db: f32,
    /// Effetti MIDI e mandate (salvati con le patch dell'utente).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub midi_fx: Vec<engine::MidiFx>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sends: Option<Vec<engine::BusSend>>,
}

/// Patch dell'utente nella libreria suoni (Impostazioni ▸ Generali ▸ Libreria suoni ▸ Posizione).
fn patches_dir() -> PathBuf {
    crate::prefs::library_dir().join("Patches")
}

fn synth(name: &str, cat: &str, f: impl FnOnce(&mut SynthParams, &mut FxSettings)) -> Patch {
    let mut p = SynthParams::default();
    let mut fx = FxSettings::default();
    f(&mut p, &mut fx);
    Patch { name: name.into(), category: cat.into(), instrument: Instrument::Synth(p), fx, inserts: Vec::new(), volume_db: -4.0, midi_fx: Vec::new(), sends: None }
}

fn drums(name: &str, f: impl FnOnce(&mut DrumParams, &mut FxSettings)) -> Patch {
    let mut p = DrumParams::default();
    let mut fx = FxSettings::default();
    f(&mut p, &mut fx);
    Patch { name: name.into(), category: tx("Batteria", "Drums").into(), instrument: Instrument::Drums(p), fx, inserts: Vec::new(), volume_db: 0.0, midi_fx: Vec::new(), sends: None }
}

/// Patch di fabbrica (suoni dei synth interni di Sonora).
pub fn factory() -> Vec<Patch> {
    vec![
        synth(tx("Basso analogico", "Analog Bass"), tx("Bassi", "Bass"), |p, fx| {
            p.waveform = Waveform::Saw;
            p.cutoff = 600.0;
            p.resonance = 0.35;
            p.filter_env = 2.5;
            p.decay = 0.3;
            p.sustain = 0.5;
            p.release = 0.08;
            p.detune_cents = 4.0;
            fx.eq_low_db = 3.0;
        }),
        synth(tx("Basso sub", "Sub Bass"), tx("Bassi", "Bass"), |p, _| {
            p.waveform = Waveform::Sine;
            p.cutoff = 400.0;
            p.filter_env = 0.0;
            p.sustain = 0.9;
            p.release = 0.1;
            p.detune_cents = 0.0;
            p.gain_db = -2.0;
        }),
        synth(tx("Basso quadro", "Square Bass"), tx("Bassi", "Bass"), |p, _| {
            p.waveform = Waveform::Square;
            p.cutoff = 900.0;
            p.resonance = 0.2;
            p.filter_env = 1.8;
            p.decay = 0.2;
            p.sustain = 0.4;
        }),
        synth(tx("Pad caldo", "Warm Pad"), "Pad", |p, fx| {
            p.waveform = Waveform::Saw;
            p.attack = 0.6;
            p.decay = 1.0;
            p.sustain = 0.8;
            p.release = 1.2;
            p.cutoff = 1400.0;
            p.filter_env = 0.8;
            p.detune_cents = 14.0;
            p.gain_db = -9.0;
            fx.reverb_send = 0.5;
        }),
        synth(tx("Pad lucente", "Bright Pad"), "Pad", |p, fx| {
            p.waveform = Waveform::Square;
            p.attack = 0.4;
            p.sustain = 0.75;
            p.release = 1.5;
            p.cutoff = 4200.0;
            p.detune_cents = 18.0;
            p.gain_db = -11.0;
            fx.eq_high_db = 3.0;
            fx.reverb_send = 0.6;
        }),
        synth(tx("Archi sintetici", "Synth Strings"), "Pad", |p, fx| {
            p.waveform = Waveform::Saw;
            p.attack = 0.25;
            p.sustain = 0.85;
            p.release = 0.7;
            p.cutoff = 3000.0;
            p.filter_env = 0.3;
            p.detune_cents = 22.0;
            p.gain_db = -10.0;
            fx.reverb_send = 0.4;
        }),
        synth(tx("Lead dente di sega", "Saw Lead"), "Lead", |p, fx| {
            p.waveform = Waveform::Saw;
            p.cutoff = 2500.0;
            p.resonance = 0.3;
            p.filter_env = 1.5;
            p.sustain = 0.7;
            p.detune_cents = 9.0;
            fx.reverb_send = 0.2;
        }),
        synth(tx("Lead quadra", "Square Lead"), "Lead", |p, fx| {
            p.waveform = Waveform::Square;
            p.cutoff = 3200.0;
            p.sustain = 0.8;
            p.detune_cents = 3.0;
            fx.reverb_send = 0.15;
        }),
        synth("Pluck", tx("Tastiere", "Keyboards"), |p, fx| {
            p.waveform = Waveform::Saw;
            p.attack = 0.002;
            p.decay = 0.18;
            p.sustain = 0.0;
            p.release = 0.2;
            p.cutoff = 900.0;
            p.filter_env = 3.5;
            fx.reverb_send = 0.3;
        }),
        synth(tx("Organo sinusoidale", "Sine Organ"), tx("Tastiere", "Keyboards"), |p, _| {
            p.waveform = Waveform::Sine;
            p.attack = 0.01;
            p.sustain = 1.0;
            p.release = 0.05;
            p.filter_env = 0.0;
            p.cutoff = 8000.0;
            p.detune_cents = 1200.0 / 100.0;
        }),
        synth(tx("Campane", "Bells"), tx("Tastiere", "Keyboards"), |p, fx| {
            p.waveform = Waveform::Triangle;
            p.attack = 0.001;
            p.decay = 1.2;
            p.sustain = 0.0;
            p.release = 1.2;
            p.cutoff = 6000.0;
            p.detune_cents = 7.0;
            fx.reverb_send = 0.45;
        }),
        drums(tx("Kit standard", "Standard Kit"), |_, _| {}),
        drums(tx("Kit elettronico", "Electronic Kit"), |p, fx| {
            p.tune = 0.8;
            p.decay = 1.4;
            fx.eq_low_db = 4.0;
            fx.comp_enabled = true;
        }),
        drums(tx("Kit secco", "Dry Kit"), |p, _| {
            p.decay = 0.6;
            p.tune = 1.1;
        }),
        drums(tx("Kit ambiente", "Room Kit"), |p, fx| {
            p.decay = 1.2;
            fx.reverb_send = 0.35;
        }),
    ]
}

pub fn user_patches() -> Vec<Patch> {
    let mut v: Vec<Patch> = std::fs::read_dir(patches_dir()).map(|rd| rd.flatten().filter_map(|e| std::fs::read_to_string(e.path()).ok()).filter_map(|s| serde_json::from_str(&s).ok()).collect()).unwrap_or_default();
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    v
}

fn safe_file_name(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect()
}

/// File di una patch dell'utente (se esiste).
pub fn user_patch_file(name: &str) -> Option<PathBuf> {
    let f = patches_dir().join(format!("{}.json", safe_file_name(name)));
    f.exists().then_some(f)
}

pub fn save_user_patch(p: &Patch) -> std::io::Result<PathBuf> {
    let dir = patches_dir();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{}.json", safe_file_name(&p.name)));
    std::fs::write(&path, serde_json::to_string_pretty(p).unwrap_or_default())?;
    Ok(path)
}

/// Tipi di impostazioni dell'area di unione delle patch: effetti MIDI, strumento, effetti audio, mandate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MergeParts {
    pub midi_fx: bool,
    pub instrument: bool,
    pub audio_fx: bool,
    pub sends: bool,
}

impl MergeParts {
    pub const ALL: MergeParts = MergeParts { midi_fx: true, instrument: true, audio_fx: true, sends: true };
}

/// Applica una patch a una traccia (nuovi id per i plug-in).
pub fn apply_patch(app: &mut SonoraApp, track: u64, patch: &Patch) {
    let parts = app.patch_merge.filter(|_| !app.project.track(track).is_some_and(|t| t.stack == Some(engine::StackKind::Summing))).unwrap_or(MergeParts::ALL);
    apply_patch_parts(app, track, patch, parts);
}

/// Unione delle patch: cambiano solo i tipi di impostazioni selezionati, gli altri restano.
pub fn apply_patch_parts(app: &mut SonoraApp, track: u64, patch: &Patch, parts: MergeParts) {
    let mut instrument = patch.instrument.clone();
    if let Instrument::Plugin(p) = &mut instrument {
        p.uid = app.project.alloc_id();
    }
    let inserts: Vec<PluginRef> = patch
        .inserts
        .iter()
        .map(|p| {
            let mut p = p.clone();
            p.uid = app.project.alloc_id();
            p
        })
        .collect();
    let all = parts == MergeParts::ALL;
    if let Some(t) = app.project.track_mut(track) {
        if parts.instrument && !t.is_audio() && !matches!(t.instrument, Instrument::Aux) {
            t.instrument = instrument;
        }
        if parts.audio_fx {
            t.fx = patch.fx.clone();
            t.inserts = inserts;
        }
        if parts.midi_fx {
            t.midi_fx = patch.midi_fx.clone();
        }
        if parts.sends {
            if let Some(s) = &patch.sends {
                t.sends = s.clone();
            }
        }
        if all {
            t.volume_db = patch.volume_db;
        }
        if all || parts.instrument {
            t.name = patch.name.clone();
        }
    }
    app.status = if all { engine::tf!("Patch «{}» caricata", "Patch “{}” loaded", patch.name) } else { engine::tf!("Patch «{}» unita", "Patch “{}” merged", patch.name) };
}

/// Patch ricavata dalla traccia (con lo stato attuale dei plug-in).
pub fn patch_from_track(app: &mut SonoraApp, track: u64, name: &str) -> Option<Patch> {
    app.plugins.store_states(&mut app.project);
    let t = app.project.track(track)?;
    let category = match &t.instrument {
        Instrument::Synth(_) => tx("Synth Sonora", "Sonora Synth").to_string(),
        Instrument::Drums(_) => tx("Batteria", "Drums").to_string(),
        Instrument::Audio(_) => tx("Audio", "Audio").to_string(),
        Instrument::Aux => tx("Stack", "Stack").to_string(),
        Instrument::SessionPlayer(_) => "Session Player".to_string(),
        Instrument::Plugin(p) => {
            if p.vendor.is_empty() {
                "Plug-in".to_string()
            } else {
                p.vendor.clone()
            }
        }
    };
    Some(Patch { name: name.into(), category, instrument: t.instrument.clone(), fx: t.fx.clone(), inserts: t.inserts.clone(), volume_db: t.volume_db, midi_fx: t.midi_fx.clone(), sends: Some(t.sends.clone()) })
}

/// Pulsante ⊖⌄ del menu azioni (cerchio con il trattino e freccia giù).
pub fn action_glyph(p: &egui::Painter, r: egui::Rect, col: Color32) {
    let st = egui::Stroke::new(1.2, col);
    let c = r.left_center() + egui::vec2(10.0, 0.0);
    p.circle_stroke(c, 5.5, st);
    p.line_segment([c - egui::vec2(3.0, 0.0), c + egui::vec2(3.0, 0.0)], st);
    let a = c + egui::vec2(12.0, 0.0);
    p.line_segment([a + egui::vec2(-2.5, -1.2), a + egui::vec2(0.0, 1.3)], st);
    p.line_segment([a + egui::vec2(0.0, 1.3), a + egui::vec2(2.5, -1.2)], st);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factory_patches_roundtrip_json() {
        let f = factory();
        assert!(f.len() >= 12);
        for p in &f {
            let s = serde_json::to_string(p).unwrap();
            let q: Patch = serde_json::from_str(&s).unwrap();
            assert_eq!(&q, p);
        }
        assert_eq!(safe_file_name("Pad: caldo/2"), "Pad_ caldo_2");
    }
}
