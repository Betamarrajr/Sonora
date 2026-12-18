//! Fase 19: schede delle Impostazioni progetto aggiunte o completate (Generali, Audio, Ritmo smart,
//! MIDI con Generali / Filtro ingresso / Chase / Lunghezza clip, Accordatura, Risorse).

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText, Ui};
use engine::lang::tx;
use engine::psettings::{FIXED_SCALES, FlexDefault, FreeTempoDefault, HMT_TYPES, PanLaw, TuningMode};
use engine::{ProjectSettings, SmartTempoMode};

pub const TAB_TUNING: u8 = 20;

fn heading(ui: &mut Ui, s: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(s).strong());
}

fn note(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).size(10.5).color(theme::TEXT_DIM));
}

fn combo<T: PartialEq + Copy>(ui: &mut Ui, id: &str, v: &mut T, opts: &[(T, &str)]) {
    let cur = opts.iter().find(|o| o.0 == *v).map(|o| o.1).unwrap_or("");
    egui::ComboBox::from_id_salt(id).selected_text(cur).show_ui(ui, |ui| {
        for (k, l) in opts {
            crate::theme::sel_value(ui, v, *k, *l);
        }
    });
}

const KEYS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// Generali (s4_105): Tipo di progetto · Apertura progetto · Automazione.
pub fn general(s: &mut ProjectSettings, division: &mut u32, ui: &mut Ui) {
    use crate::prefsui::{self as pu, check, row};
    let lw = 140.0;
    row(ui, lw, tx("Tipo di progetto:", "Project Type:"), |ui| check(ui, &mut s.musical_grid, tx("Usa griglia musicale", "Use musical grid")));
    row(ui, lw, "", |ui| pu::note(ui, tx("Il righello principale mostra le misure e i battiti. Le informazioni sul ritmo sono registrate nei file audio.", "The main ruler shows bars and beats. Tempo information is recorded in audio files.")));
    pu::section(ui, tx("Apertura progetto", "Project Open"), true);
    row(ui, lw, "", |ui| check(ui, &mut s.dynamic_plugins, tx("Carica solo i plugin necessari alla riproduzione del progetto", "Only load plug-ins needed for project playback")));
    row(ui, lw, "", |ui| check(ui, &mut s.ext.reset_rec_enable_inst, tx("Reimposta lo stato di abilitazione alla registrazione delle tracce di strumento software", "Reset record enable state of Software Instrument tracks")));
    pu::section(ui, tx("Automazione", "Automation"), true);
    row(ui, lw, "", |ui| check(ui, &mut s.ext.region_auto_priority, tx("Le automazioni delle regioni hanno la priorità sulle automazioni delle tracce", "Region automation has priority over track automation")));
    row(ui, lw, "", |ui| check(ui, &mut s.ext.preset_value_without_region_auto, tx("Usa il valore parametro preimpostato per le regioni senza automazioni della regione (se non sono presenti automazioni della traccia)", "Use preset parameter value for regions without region automation (if no track automation is present)")));
    // Divisione: in Logic si sceglie nell'LCD; qui resta in fondo alla scheda.
    pu::section(ui, "", true);
    row(ui, lw, tx("Divisione:", "Division:"), |ui| {
        let opts: Vec<(u32, String)> = [2u32, 4, 8, 16, 32, 64, 128, 256, 512, 1024].iter().map(|d| (*d, format!("/{d}"))).collect();
        let o: Vec<(u32, &str)> = opts.iter().map(|(a, b)| (*a, b.as_str())).collect();
        pu::popup(ui, "ps_div", 90.0, division, &o);
    });
}

/// Audio ▸ Generali: Audio spaziale e Formato surround (s4_106). Restituisce la frequenza dei
/// fotogrammi quando Dolby Atmos la porta a 24 fps.
pub fn spatial_rows(ui: &mut Ui, p: &mut engine::Project) -> Option<f32> {
    use crate::prefsui::{self as pu, row};
    use engine::surround::{self as sur, SurroundFormat};
    let lw = 230.0;
    let mut fps = None;
    let mut spatial = p.surround.spatial;
    let mut f = p.surround.format;
    row(ui, lw, tx("Audio spaziale:", "Spatial Audio:"), |ui| pu::popup(ui, "ps_spatial", 235.0, &mut spatial, &[(sur::SpatialAudio::Off, tx("Non attivo", "Off")), (sur::SpatialAudio::DolbyAtmos, "Dolby Atmos")]));
    row(ui, lw, tx("Formato surround:", "Surround Format:"), |ui| {
        let list: &[SurroundFormat] = if p.surround.atmos() { &SurroundFormat::ATMOS } else { &SurroundFormat::ALL };
        let o: Vec<(SurroundFormat, &str)> = list.iter().map(|x| (*x, x.name())).collect();
        pu::popup(ui, "ps_surfmt", 235.0, &mut f, &o);
    });
    if f != p.surround.format {
        p.surround.format = f;
    }
    if spatial != p.surround.spatial {
        sur::set_spatial(p, spatial);
        if spatial == sur::SpatialAudio::DolbyAtmos {
            fps = Some(24.0);
        }
    }
    fps
}

/// Audio ▸ Generali (legge pan, loop).
pub fn audio_extra(s: &mut ProjectSettings, ui: &mut Ui) {
    use crate::prefsui::{self as pu, check, row};
    let lw = 230.0;
    let e = &mut s.ext;
    row(ui, lw, tx("Legge di ripartizione stereo:", "Pan Law:"), |ui| {
        let o: Vec<(PanLaw, &str)> = PanLaw::ALL.iter().map(|l| (*l, l.label())).collect();
        pu::popup(ui, "pp_panlaw", 235.0, &mut e.pan_law, &o);
    });
    row(ui, lw, "", |ui| check(ui, &mut e.pan_law_balancers, tx("Applica legge di ripartizione stereo ai bilanciatori stereo", "Apply Pan Law compensation to stereo balancers")));
    row(ui, lw, tx("Apple Loop:", "Apple Loops:"), |ui| check(ui, &mut e.loops_hq, tx("Alta qualità", "High Quality")));
}

/// Audio ▸ Channel strip (s4_107).
pub fn channel_strips(s: &mut ProjectSettings, ui: &mut Ui) {
    use crate::prefsui::{check, row};
    let lw = 230.0;
    row(ui, lw, "", |ui| check(ui, &mut s.ext.auto_channel_strips, tx("Gestione automatica degli oggetti delle channel strip", "Automatic management of channel strip objects")));
    row(ui, lw, "", |ui| check(ui, &mut s.ext.auto_channel_names, tx("Denominazione automatica", "Automatic naming")));
}

/// Ritmo smart.
pub fn smart_tempo(app: &mut SonoraApp, s: &mut ProjectSettings, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(tx("Modalità ritmo progetto:", "Project Tempo Mode:"));
        let mut m = app.project.smart_tempo_mode;
        let o: Vec<(SmartTempoMode, &str)> = SmartTempoMode::ALL.iter().map(|m| (*m, m.label())).collect();
        combo(ui, "pp_stm", &mut m, &o);
        app.project.smart_tempo_mode = m;
    });
    let e = &mut s.ext;
    let fo: Vec<(FlexDefault, &str)> = FlexDefault::ALL.iter().map(|f| (*f, f.label())).collect();
    heading(ui, tx("Valori di default per Flex e Ritmo smart della regione", "Defaults for Flex and Smart Tempo Region Setting"));
    egui::Grid::new("pp_st").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label(tx("Imposta file importati su:", "Set Imported Files To:"));
        combo(ui, "pp_imp", &mut e.imported, &fo);
        ui.end_row();
    });
    // Il comportamento esistente per i file importati segue il menu.
    s.flex_imported = s.ext.imported.smart_tempo();
    let e = &mut s.ext;
    heading(ui, tx("Opzioni", "Options"));
    crate::theme::check_box(ui, &mut e.loop_detection, tx("Rileva i loop all'importazione (ritmo costante e inizio sul battere)", "Detect loops on import (constant tempo and downbeat start)"));
    heading(ui, tx("Registrazione ritmo libera", "Free Tempo Recording"));
    ui.horizontal(|ui| {
        ui.label(tx("Comportamento ritmo di default:", "Default Tempo Behavior:"));
        let o: Vec<(FreeTempoDefault, &str)> = FreeTempoDefault::ALL.iter().map(|f| (*f, f.label())).collect();
        combo(ui, "pp_ftd", &mut e.free_tempo, &o);
    });
}

/// MIDI: Generali, Filtro ingresso, Chase, Lunghezza clip.
pub fn midi(app: &SonoraApp, s: &mut ProjectSettings, ui: &mut Ui) {
    let id = egui::Id::unique("pp_midi_sub");
    let mut sub: u8 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(0);
    ui.horizontal(|ui| {
        for (k, l) in [(0u8, tx("Generali", "General")), (1, tx("Filtro ingresso", "Input Filter")), (2, "Chase"), (3, tx("Lunghezza clip", "Clip Length"))] {
            if crate::theme::sel_label(ui, sub == k, l).clicked() {
                sub = k;
            }
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(id, sub));
    ui.separator();
    match sub {
        0 => {
            let e = &mut s.ext;
            heading(ui, tx("Invia dopo il caricamento del progetto:", "Miscellaneous — Send After Loading Project:"));
            crate::theme::check_box(ui, &mut e.send_faders_on_load, tx("Tutti i valori dei fader", "All fader values"));
            heading(ui, "MIDI Thru");
            ui.horizontal(|ui| {
                ui.label(tx("Strumento senza funzione MIDI Thru:", "Instrument Without MIDI Thru Function:"));
                let name = |id: Option<u64>| id.and_then(|i| app.project.track(i)).map(|t| t.name.clone()).unwrap_or_else(|| tx("Non assegnata", "Not Assigned").into());
                egui::ComboBox::from_id_salt("pp_nothru").selected_text(name(e.no_thru_track)).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut e.no_thru_track, None, tx("Non assegnata", "Not Assigned"));
                    for t in app.project.tracks.iter().filter(|t| !t.is_audio() && t.channel_of.is_none()) {
                        crate::theme::sel_value(ui, &mut e.no_thru_track, Some(t.id), &t.name);
                    }
                });
            });
        }
        1 => {
            let f = &mut s.ext.input_filter;
            note(ui, tx("Gli eventi selezionati non arrivano all'ingresso delle tracce MIDI.", "Selected event types don't reach the MIDI track input."));
            crate::theme::check_box(ui, &mut f.notes, tx("Note", "Notes"));
            crate::theme::check_box(ui, &mut f.program, tx("Modifiche di programma", "Program changes"));
            crate::theme::check_box(ui, &mut f.pitch_bend, "Pitch Bend");
            crate::theme::check_box(ui, &mut f.control, tx("Modifiche di controllo", "Control Changes"));
            crate::theme::check_box(ui, &mut f.aftertouch, "Aftertouch");
            crate::theme::check_box(ui, &mut f.poly_aftertouch, tx("Aftertouch polifonico", "Polyphonic Aftertouch"));
            crate::theme::check_box(ui, &mut f.sysex, tx("Esclusivo del sistema", "System Exclusive"));
        }
        2 => {
            crate::theme::check_box(ui, &mut s.chase_notes, tx("Note", "Notes"));
            let c = &mut s.ext.chase;
            ui.indent("pp_ch_n", |ui| {
                crate::theme::check_box(ui, &mut c.sustained, tx("Con sustain", "Sustained"));
                crate::theme::check_box(ui, &mut s.chase_no_transpose, tx("Nelle channel strip strumento senza trasposizione", "In No Transpose instrument channel strips"));
            });
            crate::theme::check_box(ui, &mut c.program, "Program Change");
            crate::theme::check_box(ui, &mut c.pitch_bend, "Pitch Bend");
            ui.label(tx("Modifiche di controllo:", "Control Changes:"));
            ui.indent("pp_ch_cc", |ui| {
                ui.horizontal(|ui| {
                    crate::theme::check_box(ui, &mut c.cc_0_15, "0-15");
                    crate::theme::check_box(ui, &mut c.cc_64_71, "64-71");
                    crate::theme::check_box(ui, &mut c.cc_other, tx("Tutti gli altri", "All Other"));
                });
            });
            crate::theme::check_box(ui, &mut c.aftertouch, "Aftertouch");
            crate::theme::check_box(ui, &mut c.poly_aftertouch, tx("Aftertouch polifonico", "Polyphonic Aftertouch"));
            crate::theme::check_box(ui, &mut c.sysex, tx("Esclusivo del sistema", "System Exclusive"));
            crate::theme::check_box(ui, &mut c.separate_channels, tx("Insegui canali separati negli strumenti impostati su tutti i canali", "Chase separate channels in All Channels instruments"));
            crate::theme::check_box(ui, &mut c.on_cycle_jump, tx("Insegui su salto ciclo", "Chase on cycle jump"));
            ui.indent("pp_ch_cy", |ui| {
                ui.add_enabled(c.on_cycle_jump, egui::Checkbox::new(&mut c.cycle_notes, tx("Note", "Notes")));
            });
            crate::theme::check_box(ui, &mut c.full_reset, tx("Invia reimpostazione MIDI completa prima di seguire", "Send full MIDI reset before chasing"));
        }
        _ => {
            let c = &mut s.ext.clip_length;
            note(ui, tx("Valori inviati alla fine di una regione per i tipi di evento che contiene.", "Values sent at the end of a region for the event types it contains."));
            crate::theme::check_box(ui, &mut c.aftertouch, tx("Aftertouch a zero", "Aftertouch to zero"));
            crate::theme::check_box(ui, &mut c.pitch_bend, tx("Pitch bend al centro", "Pitch Bend to center position"));
            crate::theme::check_box(ui, &mut c.cc1, tx("Controllo 1 (Modulazione) a zero", "Control 1 (Modulation) to zero"));
            crate::theme::check_box(ui, &mut c.cc2, tx("Controllo 2 (Fiato) a zero", "Control 2 (Breath Control) to zero"));
            crate::theme::check_box(ui, &mut c.cc4, tx("Controllo 4 (Pedale) a zero", "Control 4 (Foot Control) to zero"));
            crate::theme::check_box(ui, &mut c.cc11, tx("Controllo 11 (Espressione) al massimo", "Control 11 (Expression) to max"));
        }
    }
}

/// Accordatura.
pub fn tuning(s: &mut ProjectSettings, ui: &mut Ui) {
    let t = &mut s.ext.tuning;
    heading(ui, tx("Tono strumento software", "Software Instrument Pitch"));
    ui.horizontal(|ui| {
        ui.label(tx("Accordatura:", "Tune:"));
        ui.add(egui::Slider::new(&mut t.tune_cents, -100.0..=100.0).suffix(" cent").fixed_decimals(1));
        ui.label(RichText::new(format!("A = {:.2} Hz", t.a4_hz())).color(theme::TEXT_DIM));
    });
    heading(ui, tx("Tabella accordatura", "Software Instrument Tuning Table"));
    ui.radio_value(&mut t.mode, TuningMode::Equal, tx("Temperamento equabile", "Equal Tempered"));
    ui.radio_value(&mut t.mode, TuningMode::Fixed, tx("Fisso", "Fixed"));
    ui.add_enabled_ui(t.mode == TuningMode::Fixed, |ui| {
        ui.indent("pp_fix", |ui| {
            ui.horizontal(|ui| {
                ui.label(tx("Tipo:", "Type:"));
                let o: Vec<(u8, &str)> = FIXED_SCALES.iter().enumerate().map(|(i, s)| (i as u8, s.0)).collect();
                combo(ui, "pp_ft", &mut t.fixed_type, &o);
                ui.label(tx("Fondamentale:", "Root Key:"));
                let o: Vec<(u8, &str)> = KEYS.iter().enumerate().map(|(i, k)| (i as u8, *k)).collect();
                combo(ui, "pp_fr", &mut t.fixed_root, &o);
                if crate::theme::btn(ui, tx("Copia su Utente", "Copy to User")).clicked() {
                    if let Some(sc) = FIXED_SCALES.get(t.fixed_type as usize) {
                        t.user = sc.1;
                        t.user_root = t.fixed_root;
                    }
                }
            });
        });
    });
    ui.radio_value(&mut t.mode, TuningMode::User, tx("Utente", "User"));
    ui.add_enabled_ui(t.mode == TuningMode::User, |ui| {
        ui.indent("pp_user", |ui| {
            egui::Grid::new("pp_semis").num_columns(12).spacing([4.0, 2.0]).show(ui, |ui| {
                for k in KEYS {
                    ui.label(RichText::new(k).size(10.5).color(theme::TEXT_DIM));
                }
                ui.end_row();
                for (i, c) in t.user.iter_mut().enumerate() {
                    // La prima casella (nota base) non si cambia.
                    let enabled = i != t.user_root as usize;
                    ui.add_enabled(enabled, egui::DragValue::new(c).range(-100.0..=100.0).speed(0.1).fixed_decimals(1));
                }
                ui.end_row();
            });
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Reimposta", "Reset")).clicked() {
                    t.user = [0.0; 12];
                }
                if crate::theme::btn(ui, tx("Esporta…", "Export…")).clicked() {
                    let dir = crate::settings::dir().join("Tuning Tables");
                    let _ = std::fs::create_dir_all(&dir);
                    if let Some(f) = crate::ctlsurf::file_dialog().set_directory(&dir).set_file_name("Tuning.json").add_filter("JSON", &["json"]).save_file() {
                        let _ = std::fs::write(f, serde_json::to_string_pretty(&t.user).unwrap_or_default());
                    }
                }
                ui.label(tx("Fondamentale:", "Root Key:"));
                let o: Vec<(u8, &str)> = KEYS.iter().enumerate().map(|(i, k)| (i as u8, *k)).collect();
                combo(ui, "pp_ur", &mut t.user_root, &o);
            });
            ui.horizontal(|ui| {
                ui.label(tx("Altera alto:", "Stretch Upper:"));
                ui.add(egui::Slider::new(&mut t.stretch_upper, 0.0..=50.0).fixed_decimals(1));
                ui.label(tx("Altera basso:", "Stretch Lower:"));
                ui.add(egui::Slider::new(&mut t.stretch_lower, 0.0..=50.0).fixed_decimals(1));
            });
        });
    });
    ui.radio_value(&mut t.mode, TuningMode::Hermode, tx("Accordatura Hermode", "Hermode Tuning (HMT)"));
    ui.add_enabled_ui(t.mode == TuningMode::Hermode, |ui| {
        ui.indent("pp_hmt", |ui| {
            ui.horizontal(|ui| {
                ui.label(tx("Tipo:", "Type:"));
                let o: Vec<(u8, &str)> = HMT_TYPES.iter().enumerate().map(|(i, s)| (i as u8, *s)).collect();
                combo(ui, "pp_ht", &mut t.hmt_type, &o);
                ui.label(tx("Profondità:", "Depth:"));
                ui.add(egui::Slider::new(&mut t.hmt_depth, 0.0..=100.0).suffix(" %").fixed_decimals(0));
            });
        });
    });
    note(ui, tx("L'accordatura vale per gli strumenti inclusi in Sonora (i plug-in esterni usano la propria).", "Tuning applies to the instruments included with Sonora (external plug-ins use their own)."));
}

/// Risorse: caselle aggiunte.
pub fn assets_extra(_s: &mut ProjectSettings, _ui: &mut Ui) {}
