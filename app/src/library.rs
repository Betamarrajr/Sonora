//! Libreria: patch (strumento + effetti + plug-in con stato) da applicare
//! alla traccia selezionata. Patch di fabbrica integrate e patch dell'utente
//! salvate in %APPDATA%\Sonora\Patches.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Color32, RichText, Ui};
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

/// Frecce su/giù dei menu a comparsa di macOS (disegnate: ⌃ non è nei font di egui).
fn updown(p: &egui::Painter, c: egui::Pos2, col: Color32) {
    let st = egui::Stroke::new(1.2, col);
    for (dy, s) in [(-2.5f32, -1.0f32), (2.5, 1.0)] {
        let m = c + egui::vec2(0.0, dy + s * 1.5);
        p.line_segment([m + egui::vec2(-2.5, -s * 2.5), m], st);
        p.line_segment([m, m + egui::vec2(2.5, -s * 2.5)], st);
    }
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

/// Impronta delle impostazioni della traccia che una patch cambia (per «Ripristina»).
fn track_print(app: &SonoraApp, track: u64) -> u64 {
    use std::hash::{Hash, Hasher};
    let Some(t) = app.project.track(track) else { return 0 };
    let s = serde_json::to_string(&(&t.instrument, &t.fx, &t.inserts, &t.midi_fx, t.volume_db, &t.sends)).unwrap_or_default();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// Patch caricata per ogni traccia e impronta della traccia subito dopo il caricamento.
type Loaded = std::collections::HashMap<u64, (Patch, u64, bool)>;

fn load(app: &mut SonoraApp, ui: &Ui, track: u64, p: &Patch, user: bool) {
    apply_patch(app, track, p);
    let print = track_print(app, track);
    ui.data_mut(|d| {
        d.get_temp_mut_or_default::<Loaded>(egui::Id::new("lib_loaded")).insert(track, (p.clone(), print, user));
    });
}

/// Gruppi (categoria, patch) della Libreria: di fabbrica, dell'utente e strumenti plug-in.
fn groups(app: &SonoraApp) -> Vec<(String, Vec<Patch>, bool)> {
    let mut groups: Vec<(String, Vec<Patch>, bool)> = Vec::new();
    for p in factory() {
        match groups.iter_mut().find(|(c, _, _)| *c == p.category) {
            Some((_, v, _)) => v.push(p),
            None => groups.push((p.category.clone(), vec![p], false)),
        }
    }
    let user = user_patches();
    if !user.is_empty() {
        groups.push((tx("Le mie patch", "User Patches").into(), user, true));
    }
    // Plug-in VST3 come "patch" vuote (strumento con suono di default).
    let vst: Vec<Patch> = app
        .plugins
        .instruments()
        .into_iter()
        .map(|i| Patch {
            name: i.name.clone(),
            category: tx("Strumenti plug-in", "Plug-in Instruments").into(),
            instrument: Instrument::Plugin(crate::plugins::plugin_ref_from(i)),
            fx: FxSettings::default(),
            inserts: Vec::new(),
            volume_db: 0.0,
            midi_fx: Vec::new(),
            sends: None,
        })
        .collect();
    if !vst.is_empty() {
        groups.push((tx("Strumenti plug-in", "Plug-in Instruments").into(), vst, false));
    }
    groups
}

/// Libreria come in Logic (s4_005, s4_038): «Libreria» con il menu Tutti i suoni, icona grande e nome
/// della patch con ‹ ›, Cerca suoni, due colonne (categorie · patch) e in fondo ⊖ · Ripristina · Elimina · Salva….
pub fn show(app: &mut SonoraApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        // Larghezza stimata per difetto: un valore troppo basso faceva crescere il pannello.
        ui.add_space((ui.available_width() - 200.0).max(0.0) / 2.0);
        ui.label(tx("Libreria", "Library"));
        let r = crate::theme::menu_btn(ui, format!("{}   ", tx("Tutti i suoni", "All Sounds")), |ui| {
            let _ = crate::theme::sel_label(ui, true, tx("Tutti i suoni", "All Sounds"));
            ui.separator();
            // Nessun pacchetto installato: voci disattivate come in Logic senza pacchetti.
            ui.add_enabled(false, crate::theme::btnw(ui, tx("Pacchetti di suoni", "Sound Packs")));
            ui.add_enabled(false, crate::theme::btnw(ui, tx("Pacchetti produttori", "Producer Packs")));
        });
        updown(ui.painter(), r.response.rect.right_center() - egui::vec2(8.0, 0.0), theme::TEXT);
    });
    let Some(track) = app.selected_track else {
        ui.label(RichText::new(tx("Seleziona una traccia per caricare un suono", "Select a track to load a sound")).color(theme::TEXT_DIM));
        return;
    };
    let tname = app.project.track(track).map(|t| t.name.clone()).unwrap_or_default();
    let all = groups(app);
    let search_id = egui::Id::new("lib_search");
    let cat_id = egui::Id::new("lib_cat");
    let mut search: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();
    let q = search.to_lowercase();
    // Elenco piatto visibile (per ‹ › e per la ricerca).
    let flat: Vec<(Patch, bool)> = all.iter().flat_map(|(_, l, u)| l.iter().map(move |p| (p.clone(), *u))).filter(|(p, _)| q.is_empty() || p.name.to_lowercase().contains(&q) || p.category.to_lowercase().contains(&q)).collect();
    let mut apply: Option<(Patch, bool)> = None;
    // Icona grande e nome della patch, con ‹ › (patch precedente/successiva).
    ui.vertical_centered(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(120.0, 100.0), egui::Sense::hover());
        if let Some(t) = app.project.track(track) {
            crate::icons::paint(ui.painter(), r, crate::icons::icon_of(t), Color32::from_rgb(0x32, 0xd0, 0x4c));
        }
    });
    ui.horizontal(|ui| {
        let idx = flat.iter().position(|(p, _)| p.name == tname);
        if ui.add_enabled(!flat.is_empty(), crate::theme::btnw(ui, "‹").frame(false)).on_hover_text(tx("Patch precedente", "Previous Patch")).clicked() {
            let i = idx.map(|i| (i + flat.len() - 1) % flat.len()).unwrap_or(0);
            apply = flat.get(i).cloned();
        }
        // Spazio per «›» e le spaziature: altrimenti il pannello si allarga a ogni fotogramma.
        let w = (ui.available_width() - 24.0 - 2.0 * ui.spacing().item_spacing.x).max(10.0);
        ui.add_sized(egui::vec2(w, 18.0), egui::Label::new(RichText::new(&tname).strong()).truncate());
        if ui.add_enabled(!flat.is_empty(), crate::theme::btnw(ui, "›").frame(false)).on_hover_text(tx("Patch successiva", "Next Patch")).clicked() {
            let i = idx.map(|i| (i + 1) % flat.len()).unwrap_or(0);
            apply = flat.get(i).cloned();
        }
    });
    // Area di unione delle patch (menu ⊖ > Abilita unione patch).
    if let Some(mut m) = app.patch_merge {
        let summing = app.project.track(track).is_some_and(|t| t.stack == Some(engine::StackKind::Summing));
        egui::Frame::new().fill(theme::PANEL_DARK).inner_margin(4.0).corner_radius(4.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("x").on_hover_text(tx("Chiudi l'area di unione delle patch", "Close the patch merging area")).clicked() {
                    app.patch_merge = None;
                }
                ui.add_enabled_ui(!summing, |ui| {
                    ui.toggle_value(&mut m.midi_fx, tx("Effetti MIDI", "MIDI Effects"));
                    ui.toggle_value(&mut m.instrument, tx("Strumento", "Instrument"));
                    ui.toggle_value(&mut m.audio_fx, tx("Effetti audio", "Audio Effects"));
                    ui.toggle_value(&mut m.sends, tx("Mandate", "Sends"));
                });
            });
        });
        if app.patch_merge.is_some() {
            app.patch_merge = Some(m);
        }
    }
    ui.add(egui::TextEdit::singleline(&mut search).hint_text(tx("Cerca suoni", "Search Sounds")).desired_width(f32::INFINITY));
    ui.data_mut(|d| d.insert_temp(search_id, search.clone()));

    // Categoria attiva: quella scelta, altrimenti quella della patch della traccia.
    let mut cat: String = ui.data(|d| d.get_temp(cat_id)).unwrap_or_else(|| all.iter().find(|(_, l, _)| l.iter().any(|p| p.name == tname)).or(all.first()).map(|(c, _, _)| c.clone()).unwrap_or_default());
    let foot = 64.0;
    let h = (ui.available_height() - foot).max(60.0);
    let col_w = (ui.available_width() - 6.0 - ui.spacing().item_spacing.x) / 2.0;
    ui.horizontal_top(|ui| {
        // Colonna delle categorie (nascosta durante la ricerca: si vede l'elenco piatto dei risultati).
        ui.allocate_ui(egui::vec2(col_w, h), |ui| {
            egui::ScrollArea::vertical().id_salt("lib_cats").auto_shrink([false, false]).max_height(h).show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                    for (c, l, _) in &all {
                        let hit = l.iter().any(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.category.to_lowercase().contains(&q));
                        if hit && crate::theme::sel_label(ui, *c == cat && q.is_empty(), c).clicked() {
                            cat = c.clone();
                        }
                    }
                });
            });
        });
        ui.separator();
        ui.allocate_ui(egui::vec2(col_w, h), |ui| {
            egui::ScrollArea::vertical().id_salt("lib_patches").auto_shrink([false, false]).max_height(h).show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                    for (p, u) in flat.iter().filter(|(p, _)| !q.is_empty() || p.category == cat || all.iter().any(|(c, l, _)| *c == cat && l.iter().any(|x| x.name == p.name))) {
                        if crate::theme::sel_label(ui, p.name == tname, &p.name).clicked() {
                            apply = Some((p.clone(), *u));
                        }
                    }
                });
            });
        });
    });
    ui.data_mut(|d| d.insert_temp(cat_id, cat));
    if let Some((p, u)) = apply {
        load(app, ui, track, &p, u);
    }
    ui.separator();
    let loaded: Option<(Patch, u64, bool)> = ui.data(|d| d.get_temp::<Loaded>(egui::Id::new("lib_loaded")).and_then(|m| m.get(&track).cloned()));
    let modified = loaded.as_ref().is_some_and(|(_, h, _)| *h != track_print(app, track));
    let is_user = loaded.as_ref().is_some_and(|(p, _, u)| *u && p.name == tname);
    let save_id = egui::Id::new("lib_save_dialog");
    ui.horizontal(|ui| {
        let r = crate::theme::menu_btn(ui, "        ", |ui| {
            let on = app.patch_merge.is_some();
            if crate::theme::btn(ui, if on { tx("Disabilita unione patch", "Disable Patch Merging") } else { tx("Abilita unione patch", "Enable Patch Merging") }).clicked() {
                app.patch_merge = if on { None } else { Some(MergeParts::ALL) };
                ui.close();
            }
        });
        action_glyph(ui.painter(), r.response.rect, theme::TEXT);
        // Ripristina: torna alla patch caricata dopo una modifica.
        if ui.add_enabled(modified, crate::theme::btnw(ui, tx("Ripristina", "Revert"))).clicked() {
            if let Some((p, _, u)) = loaded.clone() {
                load(app, ui, track, &p, u);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::theme::btn(ui, tx("Salva…", "Save…")).on_hover_text(tx("Salva strumento, effetti e plug-in di questa traccia come patch", "Save this track's instrument, effects and plug-ins as a patch")).clicked() {
                ui.data_mut(|d| d.insert_temp(save_id, Some(tname.clone())));
            }
            // Elimina: solo per le patch dell'utente (quelle di fabbrica non si cancellano).
            if ui.add_enabled(is_user, crate::theme::btnw(ui, tx("Elimina", "Delete"))).clicked() {
                let path = patches_dir().join(format!("{}.json", safe_file_name(&tname)));
                app.status = match std::fs::remove_file(&path) {
                    Ok(_) => engine::tf!("Patch «{}» eliminata", "Patch “{}” deleted", tname),
                    Err(e) => engine::tf!("Impossibile eliminare la patch: {e}", "Couldn't delete the patch: {e}"),
                };
                ui.data_mut(|d| {
                    if let Some(m) = d.get_temp_mut_or_default::<Loaded>(egui::Id::new("lib_loaded")).get_mut(&track) {
                        m.2 = false;
                    }
                });
            }
        });
    });
    // Finestra «Salva…» con il nome della patch.
    let mut dlg: Option<String> = ui.data(|d| d.get_temp(save_id)).flatten();
    if let Some(name) = dlg.as_mut() {
        let mut close = false;
        egui::Modal::new(egui::Id::new("lib_save_modal")).show(ui.ctx(), |ui| {
            ui.label(tx("Salva patch come:", "Save Patch as:"));
            ui.add(egui::TextEdit::singleline(name).desired_width(260.0));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    close = true;
                }
                if ui.add_enabled(!name.trim().is_empty(), crate::theme::btnw(ui, tx("Salva", "Save"))).clicked() {
                    if let Some(mut p) = patch_from_track(app, track, name.trim()) {
                        p.category = tx("Le mie patch", "User Patches").into();
                        match save_user_patch(&p) {
                            Ok(_) => {
                                app.status = engine::tf!("Patch «{}» salvata", "Patch “{}” saved", p.name);
                                if let Some(t) = app.project.track_mut(track) {
                                    t.name = p.name.clone();
                                }
                                let print = track_print(app, track);
                                ui.data_mut(|d| {
                                    d.get_temp_mut_or_default::<Loaded>(egui::Id::new("lib_loaded")).insert(track, (p.clone(), print, true));
                                });
                            }
                            Err(e) => app.status = engine::tf!("Impossibile salvare la patch: {e}", "Couldn't save the patch: {e}"),
                        }
                    }
                    close = true;
                }
            });
        });
        ui.data_mut(|d| d.insert_temp(save_id, if close { None } else { dlg.clone() }));
    }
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
