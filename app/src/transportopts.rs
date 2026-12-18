//! Opzioni dei pulsanti della barra di controllo (clic destro), come in Logic Pro:
//! Interrompi, Riproduci, Registra, Ciclo (con Imposta localizzatori automaticamente) e le
//! voci comuni "Personalizza barra di controllo e schermo…", "Applica default", "Salva come default".

use eframe::egui;
use engine::lang::tx;
use serde::{Deserialize, Serialize};

use crate::app::SonoraApp;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TransportOpts {
    /// Interrompi: 0 = resta dove si è fermato, 1 = vai al localizzatore sinistro, 2 = vai all'ultima posizione individuata.
    pub stop_mode: u8,
    /// "Vai a … e inizio progetto se non in riproduzione".
    pub goto_marquee: bool,
    pub goto_cycle: bool,
    pub goto_region: bool,
    pub goto_last: bool,
    /// "Riproduci da …".
    pub play_marquee: bool,
    pub play_cycle: bool,
    pub play_region: bool,
    pub play_last: bool,
    /// Registra: 0 = Registra, 1 = Registra/Disattiva registrazione, 2 = Registra/Ripeti registrazione.
    pub record_mode: u8,
    /// Acquisizione flashback: "MIDI acquisizione flashback in modalità interrotta".
    pub flash_stop_mode: bool,
    /// Punch automatico: la selezione a cornice (o la linea) imposta la zona di punch.
    pub marquee_punch: bool,
    pub marquee_line_punch: bool,
    /// Imposta localizzatori automaticamente e per quali selezioni.
    pub auto_locators: bool,
    pub auto_marquee: bool,
    pub auto_region: bool,
    pub auto_marker: bool,
    pub auto_note: bool,
}

impl Default for TransportOpts {
    fn default() -> Self {
        // Valori di default di Logic (vedi le schermate di riferimento).
        TransportOpts {
            stop_mode: 0,
            goto_marquee: true,
            goto_cycle: true,
            goto_region: false,
            goto_last: false,
            play_marquee: true,
            play_cycle: true,
            play_region: false,
            play_last: false,
            record_mode: 0,
            flash_stop_mode: true,
            marquee_punch: false,
            marquee_line_punch: false,
            auto_locators: false,
            auto_marquee: true,
            auto_region: true,
            auto_marker: false,
            auto_note: false,
        }
    }
}

/// Voci comuni in fondo a tutti i menu dei pulsanti.
pub fn common_items(app: &mut SonoraApp, ui: &mut egui::Ui) {
    ui.separator();
    if crate::theme::btn(ui, tx("Personalizza barra di controllo e schermo…", "Customize Control Bar and Display…")).clicked() {
        app.bar_prefs.open = true;
        ui.close();
    }
    if crate::theme::btn(ui, tx("Applica default", "Apply Defaults")).clicked() {
        app.topts = crate::settings::transport_opts();
        ui.close();
    }
    if crate::theme::btn(ui, tx("Salva come default", "Save As Defaults")).clicked() {
        crate::settings::set_transport_opts(&app.topts);
        ui.close();
    }
}

fn check(ui: &mut egui::Ui, v: &mut bool, label: &str) {
    if crate::theme::sel_label(ui, *v, label).clicked() {
        *v = !*v;
    }
}

pub fn stop_menu(app: &mut SonoraApp, ui: &mut egui::Ui) {
    let o = &mut app.topts;
    for (k, l) in [
        (0u8, tx("Interrompi", "Stop")),
        (1, tx("Interrompi e vai al localizzatore sinistro", "Stop and Go to Left Locator")),
        (2, tx("Interrompi e vai all’ultima posizione individuata", "Stop and Go to Last Locate Position")),
    ] {
        if crate::theme::sel_label(ui, o.stop_mode == k, l).clicked() {
            o.stop_mode = k;
        }
    }
    ui.separator();
    check(ui, &mut o.goto_marquee, tx("Vai a inizio selezione a cornice e inizio progetto se non in riproduzione", "Jump between Marquee- and Project Start if stopped"));
    check(ui, &mut o.goto_cycle, tx("Vai a inizio ciclo e inizio progetto se non in riproduzione", "Jump between Cycle- and Project Start if stopped"));
    check(ui, &mut o.goto_region, tx("Vai a regione selezionata e inizio progetto se non in riproduzione", "Jump between Selected Region- and Project Start if stopped"));
    check(ui, &mut o.goto_last, tx("Vai a ultima posizione e inizio progetto se non in riproduzione", "Jump between Last Locate Position and Project Start if stopped"));
    common_items(app, ui);
}

pub fn play_menu(app: &mut SonoraApp, ui: &mut egui::Ui) {
    let o = &mut app.topts;
    check(ui, &mut o.play_marquee, tx("Riproduci da selezione a cornice", "Play from Marquee Selection"));
    check(ui, &mut o.play_cycle, tx("Riproduci dall’inizio del ciclo", "Play from Cycle Start"));
    check(ui, &mut o.play_region, tx("Riproduci dalla regione selezionata", "Play From Selected Region"));
    check(ui, &mut o.play_last, tx("Riproduci dall’ultima posizione", "Play From Last Locate Position"));
    common_items(app, ui);
}

pub fn record_menu(app: &mut SonoraApp, ui: &mut egui::Ui) {
    let o = &mut app.topts;
    for (k, l) in [(0u8, tx("Registra", "Record")), (1, tx("Registra/Disattiva registrazione", "Record / Record Toggle")), (2, tx("Registra/Ripeti registrazione", "Record / Record Repeat"))] {
        if crate::theme::sel_label(ui, o.record_mode == k, l).clicked() {
            o.record_mode = k;
        }
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Registrazione ritmo libera", "Free Tempo Recording")).clicked() {
        app.free_tempo_record();
        ui.close();
    }
    let fb = app.flashback_available();
    if ui.add_enabled(fb, crate::theme::btnw(ui, tx("Acquisizione flashback", "Flashback Capture")).shortcut_text("⇧R")).clicked() {
        app.flashback_capture();
        ui.close();
    }
    ui.separator();
    if crate::theme::sel_label(ui, app.project.quick_punch, tx("Consenti punch rapido", "Allow Quick Punch-In")).clicked() {
        app.project.quick_punch = !app.project.quick_punch;
    }
    if crate::theme::sel_label(ui, app.project.auto_monitor, tx("Monitoraggio ingresso automatico", "Auto Input Monitoring")).clicked() {
        app.project.auto_monitor = !app.project.auto_monitor;
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Impostazioni progetto Registrazione…", "Recording Project Settings…")).clicked() {
        app.pm.settings = true;
        app.pm.settings_tab = 1;
        ui.close();
    }
    if crate::theme::btn(ui, tx("Impostazioni Registrazione…", "Recording Settings…")).clicked() {
        app.show_audio_settings = true;
        ui.close();
    }
    common_items(app, ui);
}

/// Pulsante Acquisizione flashback.
pub fn flashback_menu(app: &mut SonoraApp, ui: &mut egui::Ui) {
    check(ui, &mut app.topts.flash_stop_mode, tx("MIDI acquisizione flashback in modalità interrotta", "Flashback Capture MIDI in Stop Mode"));
    common_items(app, ui);
}

/// Pulsante Punch automatico.
pub fn autopunch_menu(app: &mut SonoraApp, ui: &mut egui::Ui) {
    check(ui, &mut app.topts.marquee_punch, tx("La selezione a cornice attiva la registrazione con punch automatico", "Marquee Selection Engages Autopunch Recording"));
    check(ui, &mut app.topts.marquee_line_punch, tx("La linea di selezione a cornice attiva la registrazione con punch automatico", "Marquee Line Engages Autopunch Recording"));
    common_items(app, ui);
}

/// Pulsanti con le sole voci comuni (Registrazione ritmo libera, Accordatore…).
pub fn plain_menu(app: &mut SonoraApp, ui: &mut egui::Ui) {
    common_items(app, ui);
}

pub fn cycle_menu(app: &mut SonoraApp, ui: &mut egui::Ui) {
    if crate::theme::sel_label(ui, app.project.skip_cycle, tx("Salta ciclo", "Skip Cycle")).clicked() {
        app.project.skip_cycle = !app.project.skip_cycle;
    }
    let o = &mut app.topts;
    check(ui, &mut o.auto_locators, tx("Imposta localizzatori automaticamente", "Auto Set Locators"));
    ui.separator();
    let on = o.auto_locators;
    ui.add_enabled_ui(on, |ui| {
        check(ui, &mut o.auto_marquee, tx("… per selezione a cornice", "… by Marquee Selection"));
        check(ui, &mut o.auto_region, tx("… per selezione di regione", "… by Region Selection"));
        check(ui, &mut o.auto_marker, tx("… per selezione di marcatori/accordi", "… by Marker/Chord Selection"));
        check(ui, &mut o.auto_note, tx("… per selezione di nota", "… by Note Selection"));
    });
    common_items(app, ui);
}

/// Navigazione ▸ Imposta localizzatori automaticamente ▸ (come in Logic, la voce che li attiva
/// è in fondo).
pub fn nav_auto_locators_menu(app: &mut SonoraApp, ui: &mut egui::Ui) {
    let o = &mut app.topts;
    let on = o.auto_locators;
    ui.add_enabled_ui(on, |ui| {
        check(ui, &mut o.auto_marquee, tx("… per selezione a cornice", "… by Marquee Selection"));
        check(ui, &mut o.auto_region, tx("… per selezione di regione", "… by Region Selection"));
        check(ui, &mut o.auto_marker, tx("… per selezione di marcatori/accordi", "… by Marker/Chord Selection"));
        check(ui, &mut o.auto_note, tx("… per selezione di nota", "… by Note Selection"));
    });
    ui.separator();
    check(ui, &mut o.auto_locators, tx("Imposta localizzatori automaticamente", "Auto Set Locators"));
}

impl SonoraApp {
    /// Pulsante Riproduci con le opzioni di Logic.
    pub fn play_pressed(&mut self) {
        if self.playing() {
            self.toggle_play();
            return;
        }
        let o = self.topts.clone();
        let from = if o.play_marquee && self.marquee.is_some() {
            self.marquee.as_ref().map(|m| m.start)
        } else if o.play_cycle && self.project.loop_enabled {
            None
        } else if o.play_region {
            self.selected_region_ids().iter().filter_map(|&r| self.region_ref(r).map(|g| g.start)).min()
        } else if o.play_last {
            self.last_locate
        } else {
            None
        };
        if let Some(t) = from {
            self.seek(t);
        }
        self.last_locate = Some(self.position().max(0.0) as u64);
        self.toggle_play();
    }

    /// Pulsante Interrompi con le opzioni di Logic.
    pub fn stop_pressed(&mut self) {
        let o = self.topts.clone();
        if self.playing() || self.recording() {
            self.stop_recording();
            self.audio.send(engine::Command::Stop);
            match o.stop_mode {
                1 => self.seek(self.project.loop_start),
                2 => {
                    if let Some(t) = self.last_locate {
                        self.seek(t);
                    }
                }
                _ => {}
            }
            return;
        }
        // Fermo: va al primo punto previsto dalle opzioni; se è già lì, all'inizio del progetto.
        let here = self.position().max(0.0) as u64;
        let target = if o.goto_marquee && self.marquee.is_some() {
            self.marquee.as_ref().map(|m| m.start)
        } else if o.goto_cycle && self.project.loop_enabled {
            Some(self.project.loop_start)
        } else if o.goto_region {
            self.selected_region_ids().iter().filter_map(|&r| self.region_ref(r).map(|g| g.start)).min()
        } else if o.goto_last {
            self.last_locate
        } else {
            None
        };
        match target {
            Some(t) if t != here => self.seek(t),
            _ => self.seek(0),
        }
    }

    /// Imposta localizzatori automaticamente: il ciclo segue la selezione.
    pub fn auto_set_locators(&mut self) {
        let o = &self.topts;
        if !o.auto_locators {
            return;
        }
        let span = if o.auto_marquee && self.marquee.is_some() {
            self.marquee.as_ref().map(|m| (m.start, m.end))
        } else if o.auto_note && !self.selected_notes.is_empty() {
            self.selected_region_ref().map(|r| {
                let ns: Vec<_> = self.selected_notes.iter().filter_map(|&i| r.notes.get(i)).collect();
                (r.start + ns.iter().map(|n| n.start).min().unwrap_or(0), r.start + ns.iter().map(|n| n.start + n.length).max().unwrap_or(0))
            })
        } else if o.auto_region {
            let ids = self.selected_region_ids();
            let a = ids.iter().filter_map(|&r| self.region_ref(r).map(|g| g.start)).min();
            let b = ids.iter().filter_map(|&r| self.region_ref(r).map(|g| g.end())).max();
            a.zip(b)
        } else if o.auto_marker {
            self.selected_marker.and_then(|id| {
                let i = self.project.markers.iter().position(|m| m.id == id)?;
                Some((self.project.markers[i].tick, self.project.marker_end(i)))
            })
        } else {
            None
        };
        if let Some((a, b)) = span.filter(|(a, b)| b > a) {
            if (self.project.loop_start, self.project.loop_end) != (a, b) || !self.project.loop_enabled {
                self.project.loop_start = a;
                self.project.loop_end = b;
                self.project.loop_enabled = true;
            }
        }
    }
}
