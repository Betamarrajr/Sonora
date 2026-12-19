//! Menu degli slot strumento ed effetto audio del channel strip, come in Logic (s4_014–020):
//! campo Cerca (elenco piatto dei risultati mentre si scrive), Recenti, categorie con i nomi
//! inglesi di Logic, sottomenu dei formati per ogni voce e plug-in esterni per produttore.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText, Ui};
use engine::audiofx::AudioFx;
use engine::lang::tx;
use engine::{DrumParams, Instrument, SynthParams};

/// Scelta fatta nel menu di uno slot effetto.
pub enum FxPick {
    /// Effetto di Sonora (tipo, dual mono).
    Sonora(u8, bool),
    /// Plug-in esterno.
    Ext(vst3host::PluginInfo),
    /// Apri il gestore dei plug-in (nessun plug-in trovato).
    Manager,
}

/// Categorie del menu effetti di Logic, nell'ordine del menu, con le categorie interne di Sonora.
/// I nomi restano in inglese anche in Logic in italiano.
pub const FX_CATEGORIES: [(&str, &[u8]); 14] = [
    ("Amps and Pedals", &[13]),
    ("Delay", &[4]),
    ("Distortion", &[8]),
    ("Dynamics", &[1]),
    ("EQ", &[0]),
    ("Filter", &[10]),
    ("Imaging", &[11]),
    ("Metering", &[2]),
    ("Modulation", &[6]),
    ("Multi Effects", &[14]),
    ("Pitch", &[7]),
    ("Reverb", &[5]),
    ("Specialized", &[9]),
    ("Utility", &[3]),
];

/// Categoria interna dei plug-in Legacy (solo con Alt+clic sullo slot, come in Logic).
const LEGACY: u8 = 12;

/// Effetti di Sonora di una categoria del menu, in ordine alfabetico come in Logic.
pub fn kinds_of(cats: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = (0..engine::audiofx::KINDS).filter(|k| cats.contains(&AudioFx::category_of(*k))).collect();
    v.sort_by_key(|k| AudioFx::label_of(*k).to_lowercase());
    v
}

/// Voce con il sottomenu dei formati: `Some(false)` Stereo, `Some(true)` Dual mono.
fn fx_item(ui: &mut Ui, label: &str, dual_mono: bool) -> Option<bool> {
    let mut pick = None;
    crate::theme::menu_btn(ui, label, |ui| {
        if crate::theme::btn(ui, tx("Stereo", "Stereo")).clicked() {
            pick = Some(false);
        }
        if dual_mono && crate::theme::btn(ui, tx("Dual mono", "Dual Mono")).clicked() {
            pick = Some(true);
        }
    });
    pick
}

/// Campo Cerca in cima ai menu degli slot (con ⓧ per azzerarlo). Restituisce il testo in minuscolo.
pub(crate) fn search_field(ui: &mut Ui, id: egui::Id) -> String {
    let mut q: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        let r = ui.add(egui::TextEdit::singleline(&mut q).hint_text(tx("Cerca", "Search")).desired_width(170.0));
        if !q.is_empty() {
            let (cr, cresp) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
            ui.painter().circle_filled(cr.center(), 6.0, theme::TEXT_DIM);
            let st = egui::Stroke::new(1.3, theme::PANEL);
            let c = cr.center();
            ui.painter().line_segment([c + egui::vec2(-2.5, -2.5), c + egui::vec2(2.5, 2.5)], st);
            ui.painter().line_segment([c + egui::vec2(-2.5, 2.5), c + egui::vec2(2.5, -2.5)], st);
            if cresp.clicked() {
                q.clear();
            }
        }
        // Il campo prende il fuoco all'apertura, come in Logic.
        if !r.has_focus() && ui.data(|d| d.get_temp::<bool>(id.with("f")).is_none()) {
            r.request_focus();
            ui.data_mut(|d| d.insert_temp(id.with("f"), true));
        }
    });
    ui.data_mut(|d| d.insert_temp(id, q.clone()));
    q.trim().to_lowercase()
}

pub(crate) fn reset_search(ui: &mut Ui, id: egui::Id) {
    ui.data_mut(|d| {
        d.remove::<String>(id);
        d.remove::<bool>(id.with("f"));
    });
}

/// Menu di uno slot effetto audio (Cerca · Recenti · categorie · Legacy con Alt · VST3).
/// `room` = c'è posto per un altro effetto di Sonora; `legacy` = slot aperto con Alt+clic.
pub fn audio_fx_menu(app: &mut SonoraApp, ui: &mut Ui, key: u64, room: bool, legacy: bool) -> Option<FxPick> {
    ui.set_min_width(190.0);
    let qid = egui::Id::unique(("fx_slot_search", key));
    let q = search_field(ui, qid);
    let effects: Vec<vst3host::PluginInfo> = app.plugins.effects().into_iter().cloned().collect();
    let mut pick: Option<FxPick> = None;
    if !q.is_empty() {
        // Elenco piatto dei risultati, ognuno con i formati.
        let mut any = false;
        for k in (0..engine::audiofx::KINDS).filter(|k| room && (legacy || AudioFx::category_of(*k) != LEGACY) && AudioFx::category_of(*k) != 15 && AudioFx::label_of(*k).to_lowercase().contains(&q)) {
            any = true;
            if let Some(d) = fx_item(ui, &AudioFx::label_of(k), true) {
                pick = Some(FxPick::Sonora(k, d));
            }
        }
        for info in effects.iter().filter(|i| crate::plugins::display_name(i).to_lowercase().contains(&q)) {
            any = true;
            if fx_item(ui, &crate::plugins::display_name(info), false).is_some() {
                pick = Some(FxPick::Ext(info.clone()));
            }
        }
        if !any {
            ui.add_enabled(false, crate::theme::btnw(ui, tx("Nessun risultato", "No Results")));
        }
    } else {
        // Recenti (Impostazioni ▸ Vista ▸ Mixer ▸ elenco dei plug-in recenti).
        if app.prefs.recent_plugins {
            let rec: Vec<String> = app.prefs.recent_plugin_ids.iter().take(5).cloned().collect();
            let mut header = false;
            for r in rec {
                let item: Option<(String, Option<u8>, Option<vst3host::PluginInfo>)> = if let Some(k) = r.strip_prefix("sfx:").and_then(|k| k.parse::<u8>().ok()) {
                    (k < engine::audiofx::KINDS && room).then(|| (AudioFx::label_of(k), Some(k), None))
                } else {
                    effects.iter().find(|i| format!("{}|{}", i.path, i.class_id) == r).map(|i| (crate::plugins::display_name(i), None, Some(i.clone())))
                };
                let Some((label, k, info)) = item else { continue };
                if !header {
                    ui.label(RichText::new(tx("Recenti", "Recent")).size(10.5).color(theme::TEXT_DIM));
                    header = true;
                }
                if let Some(d) = fx_item(ui, &label, k.is_some()) {
                    pick = match (k, info) {
                        (Some(k), _) => Some(FxPick::Sonora(k, d)),
                        (_, Some(i)) => Some(FxPick::Ext(i)),
                        _ => None,
                    };
                }
            }
            if header {
                ui.separator();
            }
        }
        ui.add_enabled_ui(room, |ui| {
            for (name, cats) in FX_CATEGORIES {
                crate::theme::menu_btn(ui, name, |ui| {
                    for k in kinds_of(cats) {
                        if let Some(d) = fx_item(ui, &AudioFx::label_of(k), true) {
                            pick = Some(FxPick::Sonora(k, d));
                        }
                    }
                });
            }
            if legacy {
                crate::theme::menu_btn(ui, "Legacy", |ui| {
                    for k in kinds_of(&[LEGACY]) {
                        if let Some(d) = fx_item(ui, &AudioFx::label_of(k), true) {
                            pick = Some(FxPick::Sonora(k, d));
                        }
                    }
                });
            }
        });
        ui.separator();
        // Plug-in esterni per produttore (in Logic «Audio Units ▸»; su Windows i VST3).
        crate::theme::menu_btn(ui, "VST3", |ui| {
            if effects.is_empty() {
                ui.add_enabled(false, crate::theme::btnw(ui, tx("Nessun effetto plug-in trovato", "No plug-in effects found")));
                if crate::theme::btn(ui, tx("Gestore plugin…", "Plug-in Manager…")).clicked() {
                    pick = Some(FxPick::Manager);
                }
            }
            let mut vendors: Vec<String> = effects.iter().map(|i| i.vendor.clone()).collect();
            vendors.sort();
            vendors.dedup();
            for v in vendors {
                crate::theme::menu_btn(ui, if v.is_empty() { tx("Altri", "Other").to_string() } else { v.clone() }, |ui| {
                    for info in effects.iter().filter(|i| i.vendor == v) {
                        if fx_item(ui, &crate::plugins::display_name(info), false).is_some() {
                            pick = Some(FxPick::Ext(info.clone()));
                        }
                    }
                });
            }
        });
    }
    if let Some(p) = &pick {
        match p {
            FxPick::Sonora(k, _) => crate::prefs::note_recent_plugin(&mut app.prefs, &format!("sfx:{k}")),
            FxPick::Ext(i) => crate::prefs::note_recent_plugin(&mut app.prefs, &format!("{}|{}", i.path, i.class_id)),
            FxPick::Manager => {}
        }
        reset_search(ui, qid);
        ui.close();
    }
    pick
}

/// Effetti MIDI che corrispondono alla ricerca (manuale 13 «Search for a plug-in from an empty
/// slot»: i risultati sono del tipo dello slot).
pub fn midi_fx_matches(q: &str) -> Vec<engine::MidiFx> {
    let q = q.trim().to_lowercase();
    engine::MidiFx::all_defaults().into_iter().filter(|f| q.is_empty() || f.name().to_lowercase().contains(&q)).collect()
}

/// Effetti audio di Sonora che corrispondono alla ricerca (Mix ▸ Cerca e aggiungi plugin e campo
/// Cerca dello slot): senza i Legacy e senza la categoria nascosta, in ordine alfabetico.
pub fn sonora_fx_matches(q: &str) -> Vec<u8> {
    let q = q.trim().to_lowercase();
    let mut v: Vec<u8> = (0..engine::audiofx::KINDS).filter(|k| AudioFx::category_of(*k) != LEGACY && AudioFx::category_of(*k) != 15 && (q.is_empty() || AudioFx::label_of(*k).to_lowercase().contains(&q))).collect();
    v.sort_by_key(|k| AudioFx::label_of(*k).to_lowercase());
    v
}

/// Categoria di Logic dello strumento interno (Drums, Synthesizer).
fn inst_category(i: &Instrument) -> Option<&'static str> {
    match i {
        Instrument::Drums(_) => Some("Drums"),
        Instrument::Synth(_) => Some("Synthesizer"),
        _ => None,
    }
}

/// Menu dello slot strumento (s4_014–017): Cerca · strumento attuale ▸ formati · Nessun plugin ·
/// categorie (– sulla categoria attuale) · Strumenti VST3 ▸ produttore ▸ ….
pub fn instrument_menu(app: &mut SonoraApp, ui: &mut Ui, tid: u64) {
    ui.set_min_width(200.0);
    let Some(inst) = app.project.track(tid).map(|t| t.instrument.clone()) else { return };
    let current = match &inst {
        Instrument::Synth(_) => tx("Synth Sonora", "Sonora Synth").to_string(),
        Instrument::Drums(_) => tx("Drum machine Sonora", "Sonora Drum Machine").to_string(),
        Instrument::Plugin(p) => p.name.clone(),
        Instrument::SessionPlayer(_) => "Session Player".to_string(),
        _ => String::new(),
    };
    let instruments: Vec<vst3host::PluginInfo> = app.plugins.instruments().into_iter().cloned().collect();
    let qid = egui::Id::unique(("inst_slot_search", tid));
    let q = search_field(ui, qid);
    let builtin: [(&str, &str, u8); 2] = [("Drums", tx("Drum machine Sonora", "Sonora Drum Machine"), 1), ("Synthesizer", tx("Synth Sonora", "Sonora Synth"), 0)];
    let make = |k: u8| if k == 0 { Instrument::Synth(SynthParams::default()) } else { Instrument::Drums(DrumParams::default()) };
    let mut choice: Option<Instrument> = None;
    // Voce con il sottomenu del formato del canale (gli strumenti di Sonora e i VST3 sono stereo).
    let item = |ui: &mut Ui, label: &str, cur: bool| -> bool {
        let mut hit = false;
        crate::theme::menu_btn(ui, label, |ui| {
            if crate::theme::sel_label(ui, cur, tx("Stereo", "Stereo")).clicked() {
                hit = true;
            }
        });
        hit
    };
    if !q.is_empty() {
        for (_, n, k) in builtin {
            if n.to_lowercase().contains(&q) && item(ui, n, current == n) {
                choice = Some(make(k));
            }
        }
        for info in instruments.iter().filter(|i| crate::plugins::display_name(i).to_lowercase().contains(&q)) {
            if item(ui, &crate::plugins::display_name(info), current == info.name) {
                choice = Some(Instrument::Plugin(crate::plugins::plugin_ref_from(info)));
            }
        }
    } else {
        if !current.is_empty() {
            // Strumento attuale ▸ ✓Stereo (il formato attuale; scegliendolo non cambia nulla).
            if item(ui, &current, true) {
                ui.close();
            }
            ui.separator();
        }
        // Nessun plugin: Sonora non ha ancora tracce strumento senza strumento.
        ui.add_enabled(false, crate::theme::btnw(ui, tx("Nessun plugin", "No Plug-in")));
        ui.separator();
        let cur_cat = inst_category(&inst);
        for (cat, n, k) in builtin {
            // Il trattino indica la categoria dello strumento attuale, come in Logic.
            let label = if cur_cat == Some(cat) { format!("– {cat}") } else { cat.to_string() };
            crate::theme::menu_btn(ui, label, |ui| {
                if item(ui, n, current == n) {
                    choice = Some(make(k));
                }
            });
        }
        ui.separator();
        // In Logic «Strumenti AU ▸ produttore ▸ …»; su Windows i VST3.
        crate::theme::menu_btn(ui, tx("Strumenti VST3", "VST3 Instruments"), |ui| {
            if instruments.is_empty() {
                ui.add_enabled(false, crate::theme::btnw(ui, tx("Nessuno strumento plug-in trovato", "No plug-in instruments found")));
            }
            let mut vendors: Vec<String> = instruments.iter().map(|i| i.vendor.clone()).collect();
            vendors.sort();
            vendors.dedup();
            for v in vendors {
                crate::theme::menu_btn(ui, if v.is_empty() { tx("Altri", "Other").to_string() } else { v.clone() }, |ui| {
                    for info in instruments.iter().filter(|i| i.vendor == v) {
                        if item(ui, &crate::plugins::display_name(info), current == info.name) {
                            choice = Some(Instrument::Plugin(crate::plugins::plugin_ref_from(info)));
                        }
                    }
                });
            }
        });
    }
    if let Some(i) = choice {
        reset_search(ui, qid);
        app.set_instrument(tid, i);
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categorie_effetti_come_logic() {
        // Ogni effetto di Sonora (esclusi Legacy e Mastering) sta in una categoria del menu di Logic.
        for k in 0..engine::audiofx::KINDS {
            let c = AudioFx::category_of(k);
            if c == LEGACY || c == 15 {
                continue;
            }
            assert!(FX_CATEGORIES.iter().any(|(_, cs)| cs.contains(&c)), "effetto {k} senza categoria");
        }
        let names: Vec<&str> = FX_CATEGORIES.iter().map(|(n, _)| *n).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted, "ordine alfabetico come in Logic");
        assert!(kinds_of(&[1]).iter().any(|k| AudioFx::label_of(*k) == "Compressor"));
    }

    /// Campo Cerca dello slot degli effetti MIDI (manuale 13): risultati del tipo dello slot.
    #[test]
    fn cerca_negli_effetti_midi() {
        let v: Vec<&str> = midi_fx_matches("arp").iter().map(|f| f.name()).collect();
        assert_eq!(v, ["Arpeggiator"]);
        assert_eq!(midi_fx_matches("").len(), engine::MidiFx::all_defaults().len());
        assert!(midi_fx_matches("zzz").is_empty());
        // Effetti audio di Sonora per Cerca e aggiungi plugin.
        let v: Vec<String> = sonora_fx_matches("compre").iter().map(|k| AudioFx::label_of(*k)).collect();
        assert!(v.iter().any(|x| x == "Compressor"), "{v:?}");
        assert!(sonora_fx_matches("zzz").is_empty());
    }
}
