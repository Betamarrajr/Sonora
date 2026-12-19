//! Finestre e menu della registrazione, come in Logic Pro:
//! Impostazioni > Registrazione, Impostazioni progetto > Registrazione e > Metronomo, menu
//! Conteggio, Registrazioni MIDI/audio sovrapposte, pulsanti Metronomo e Sostituisci.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText, Ui};
use engine::lang::tx;
use engine::{CountIn, MetronomeSettings, RecordingSettings, ReplaceMode};

fn heading(ui: &mut Ui, s: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(s).strong());
}

/// Impostazioni progetto > Registrazione. Restituisce true se si chiede "Impostazioni Registrazione…".
pub fn recording_project_settings(ui: &mut Ui, s: &mut RecordingSettings) -> bool {
    heading(ui, tx("Generali", "General"));
    ui.horizontal(|ui| {
        if ui.radio(!s.use_pre_roll, tx("Conteggio", "Count-in")).clicked() {
            s.use_pre_roll = false;
        }
        ui.add_enabled_ui(!s.use_pre_roll, |ui| {
            egui::ComboBox::from_id_salt("ps_count").selected_text(s.count_in.label()).show_ui(ui, |ui| {
                for c in CountIn::all() {
                    crate::theme::sel_value(ui, &mut s.count_in, c, c.label());
                }
            });
        });
    });
    ui.horizontal(|ui| {
        if ui.radio(s.use_pre_roll, tx("Anticipo", "Pre-roll")).clicked() {
            s.use_pre_roll = true;
        }
        ui.add_enabled(s.use_pre_roll, egui::DragValue::new(&mut s.pre_roll_secs).range(0.0..=60.0).speed(0.1).fixed_decimals(1).suffix(tx(" s", " sec")));
    });
    crate::theme::check_box(ui, &mut s.allow_tempo_rec, tx("Consenti registrazione variazione ritmo", "Allow tempo change recording"));
    crate::theme::check_box(ui, &mut s.colorize_takes, tx("Colora automaticamente le registrazioni", "Automatically colorize takes"));
    heading(ui, "MIDI");
    crate::theme::check_box(ui, &mut s.midi_reduction, tx("Riduzione dati MIDI", "MIDI data reduction"));
    crate::theme::check_box(ui, &mut s.erase_duplicates, tx("Cancella automaticamente i duplicati", "Automatically erase duplicates"));
    heading(ui, tx("Percorso registrazioni audio", "Audio Recording Path"));
    ui.horizontal(|ui| {
        let label = s.path.clone().unwrap_or_else(|| tx("Progetto", "Project").into());
        ui.label(RichText::new(label).color(theme::TEXT_DIM));
    });
    let mut open_prefs = false;
    ui.horizontal(|ui| {
        if crate::theme::btn(ui, tx("Imposta…", "Set…")).clicked() {
            if let Some(d) = crate::ctlsurf::file_dialog().pick_folder() {
                s.path = Some(d.to_string_lossy().into_owned());
            }
        }
        if ui.add_enabled(s.path.is_some(), crate::theme::btnw(ui, tx("Progetto", "Project"))).clicked() {
            s.path = None;
        }
        if crate::theme::btn(ui, tx("Impostazioni Registrazione…", "Recording Settings…")).clicked() {
            open_prefs = true;
        }
    });
    open_prefs
}

/// Impostazioni progetto > Metronomo.
pub fn metronome_settings(ui: &mut Ui, c: &mut MetronomeSettings, ports: &[String]) {
    heading(ui, tx("Opzioni", "Options"));
    crate::theme::check_box(ui, &mut c.simple, tx("Modalità semplice", "Simple mode"));
    ui.add_enabled_ui(!c.simple, |ui| {
        crate::theme::check_box(ui, &mut c.click_rec, tx("Clic durante la registrazione", "Click while recording"));
        ui.add_enabled_ui(c.click_rec, |ui| {
            crate::theme::check_box(ui, &mut c.only_count_in, tx("solo durante il conteggio", "only during count-in"));
        });
        crate::theme::check_box(ui, &mut c.polyphonic, tx("Clic polifonici", "Polyphonic clicks"));
    });
    heading(ui, tx("Sorgente", "Source"));
    let names = [tx("Misura", "Bar"), tx("Gruppo", "Group"), tx("Battito", "Beat"), tx("Divisione", "Division")];
    ui.add_enabled_ui(!c.simple, |ui| {
        crate::theme::check_box(ui, &mut c.audio_click, tx("Clic audio", "Audio Click"));
        ui.add_enabled_ui(c.audio_click, |ui| {
            egui::Grid::new("metro_audio").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label("");
                ui.label(RichText::new(tx("Nota", "Note")).color(theme::TEXT_DIM));
                ui.label(RichText::new(tx("Velocity", "Velocity")).color(theme::TEXT_DIM));
                ui.label("");
                ui.end_row();
                for k in 0..4 {
                    crate::theme::check_box(ui, &mut c.units[k], names[k]);
                    let mut n = c.notes[k] as i32;
                    if ui.add(egui::DragValue::new(&mut n).range(0..=127).custom_formatter(|v, _| crate::piano::note_name(v as u8))).changed() {
                        c.notes[k] = n as u8;
                    }
                    ui.add(egui::DragValue::new(&mut c.velocities[k]).range(1..=127));
                    ui.label("");
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.label(tx("Tono", "Tone"));
                ui.add(egui::Slider::new(&mut c.tone, 0.0..=1.0).show_value(false));
            });
            ui.horizontal(|ui| {
                ui.label(tx("Volume", "Volume"));
                ui.add(egui::Slider::new(&mut c.volume_db, -40.0..=6.0).suffix(" dB").fixed_decimals(1));
            });
        });
        ui.add_space(4.0);
        crate::theme::check_box(ui, &mut c.midi_click, tx("Clic MIDI", "MIDI Click"));
        ui.add_enabled_ui(c.midi_click, |ui| {
            egui::Grid::new("metro_midi").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label("");
                ui.label(RichText::new(tx("Canale", "Channel")).color(theme::TEXT_DIM));
                ui.label(RichText::new(tx("Nota", "Note")).color(theme::TEXT_DIM));
                ui.label(RichText::new(tx("Velocity", "Velocity")).color(theme::TEXT_DIM));
                ui.end_row();
                for k in 0..4 {
                    ui.label(names[k]);
                    ui.add(egui::DragValue::new(&mut c.midi_channels[k]).range(1..=16));
                    let mut n = c.midi_notes[k] as i32;
                    if ui.add(egui::DragValue::new(&mut n).range(0..=127).custom_formatter(|v, _| crate::piano::note_name(v as u8))).changed() {
                        c.midi_notes[k] = n as u8;
                    }
                    ui.add(egui::DragValue::new(&mut c.midi_velocities[k]).range(1..=127));
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.label(tx("Porta", "Port"));
                let cur = if c.midi_port.is_empty() { tx("Nessuna", "None").to_string() } else { c.midi_port.clone() };
                egui::ComboBox::from_id_salt("metro_port").selected_text(cur).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut c.midi_port, String::new(), tx("Nessuna", "None"));
                    for p in ports {
                        crate::theme::sel_value(ui, &mut c.midi_port, p.clone(), p);
                    }
                });
            });
        });
    });
    ui.label(RichText::new(tx("Il clic audio è un suono di Sonora (né campioni né strumenti di Apple).", "The audio click is a Sonora sound (no Apple samples or instruments).")).size(10.5).color(theme::TEXT_DIM));
}

/// Menu Registra > Conteggio.
pub fn count_in_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let s = &mut app.project.settings.recording;
    for c in CountIn::all() {
        let sel = !s.use_pre_roll && s.count_in == c && (c == CountIn::None || app.project.count_in_on);
        if crate::theme::sel_label(ui, sel, c.label()).clicked() {
            s.count_in = c;
            s.use_pre_roll = false;
            app.project.count_in_on = c != CountIn::None;
            ui.close();
        }
    }
}

/// Pulsante Metronomo (clic destro): condizioni del clic.
pub fn metronome_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let c = &mut app.project.click;
    if crate::theme::sel_label(ui, c.simple, tx("Modalità semplice", "Simple mode")).clicked() {
        c.simple = !c.simple;
    }
    ui.separator();
    let simple = c.simple;
    ui.add_enabled_ui(!simple, |ui| {
        if crate::theme::sel_label(ui, c.click_rec, tx("Clic durante la registrazione", "Click while recording")).clicked() {
            c.click_rec = !c.click_rec;
        }
        ui.add_enabled_ui(c.click_rec, |ui| {
            if crate::theme::sel_label(ui, c.only_count_in, tx("solo durante il conteggio", "only During Count-In")).clicked() {
                c.only_count_in = !c.only_count_in;
            }
        });
        if crate::theme::sel_label(ui, app.project.metronome, tx("Clic durante la riproduzione", "Click while playing")).clicked() {
            app.project.metronome = !app.project.metronome;
        }
    });
    ui.separator();
    if crate::theme::btn(ui, tx("Impostazioni Metronomo…", "Metronome Settings…")).clicked() {
        app.pm.settings = true;
        app.pm.settings_tab = crate::projmgmt::TAB_METRONOME;
        ui.close();
    }
    crate::transportopts::common_items(app, ui);
}

/// Pulsante Sostituisci (clic destro o clic prolungato): comportamento per il MIDI.
pub fn replace_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let mut p = app.rec_prefs.clone();
    for m in ReplaceMode::ALL {
        if crate::theme::sel_label(ui, p.replace == m, m.label()).clicked() {
            p.replace = m;
        }
    }
    if p != app.rec_prefs {
        crate::settings::set_recording_prefs(&p);
        app.rec_prefs = p;
    }
    crate::transportopts::common_items(app, ui);
}

/// Pulsante Conteggio (clic destro): durata.
pub fn count_in_button_menu(app: &mut SonoraApp, ui: &mut Ui) {
    count_in_menu(app, ui);
    crate::transportopts::common_items(app, ui);
}

/// Pulsante Metronomo premuto (tasto K): durante la registrazione cambia "Clic durante la
/// registrazione", altrimenti "Clic durante la riproduzione" (come in Logic).
pub fn toggle_metronome(app: &mut SonoraApp) {
    if app.recording() && !app.project.click.simple {
        app.project.click.click_rec = !app.project.click.click_rec;
    } else {
        app.project.metronome = !app.project.metronome;
    }
}
