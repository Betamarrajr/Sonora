//! Finestra Impostazioni (Sonora ▸ Impostazioni, Ctrl+,): un'unica finestra con le schede di
//! Logic (Generali, Audio, Registrazione, MIDI, Partitura, Filmato, Automazione, Superfici di
//! controllo, Vista, Informazioni personali) e le sottoschede di ciascuna.

use crate::app::SonoraApp;
use crate::prefs::{Prefs, StartupAction};
use crate::prefsui::{self as pu, check, label_col, row, row_dim};
use crate::theme;
use eframe::egui::{self, Ui};
use engine::lang::tx;
use engine::psettings::PdcMode;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    General,
    Audio,
    Recording,
    Midi,
    Score,
    Movie,
    Automation,
    ControlSurfaces,
    View,
    MyInfo,
}

impl Tab {
    pub const ALL: [Tab; 10] = [Tab::General, Tab::Audio, Tab::Recording, Tab::Midi, Tab::Score, Tab::Movie, Tab::Automation, Tab::ControlSurfaces, Tab::View, Tab::MyInfo];
    pub fn label(self) -> &'static str {
        match self {
            Tab::General => tx("Generali", "General"),
            Tab::Audio => tx("Audio", "Audio"),
            Tab::Recording => tx("Registrazione", "Recording"),
            Tab::Midi => "MIDI",
            Tab::Score => tx("Partitura", "Score"),
            Tab::Movie => tx("Filmato", "Movie"),
            Tab::Automation => tx("Automazione", "Automation"),
            Tab::ControlSurfaces => tx("Superfici di controllo", "Control Surfaces"),
            Tab::View => tx("Vista", "View"),
            Tab::MyInfo => tx("Le mie info", "My Info"),
        }
    }
    fn subtabs(self) -> Vec<&'static str> {
        match self {
            Tab::General => vec![tx("Gestione progetti", "Project Handling"), tx("Modifiche", "Editing"), tx("Ciclo", "Cycle"), tx("Segui", "Catch"), tx("Notifiche", "Notifications"), tx("Accessibilità", "Accessibility"), tx("Libreria suoni", "Sound Library")],
            Tab::Audio => vec![tx("Dispositivi", "Devices"), tx("Generali", "General"), tx("Campionatore", "Sampler"), tx("Modifica", "Editing"), tx("Assegnazioni I/O", "I/O Assignments"), tx("Editor file", "Audio File Editor")],
            Tab::Midi => vec![tx("Generali", "General"), tx("Messaggi di reimpostazione", "Reset Messages"), tx("Sincronizzazione", "Sync"), tx("Input", "Inputs")],
            Tab::ControlSurfaces => vec![tx("Generali", "General"), tx("Etichette di aiuto", "Help Tags"), tx("Controller MIDI", "MIDI Controllers")],
            Tab::View => vec![tx("Generali", "General"), tx("Tracce", "Tracks"), tx("Mixer", "Mixer"), tx("Editor", "Editors")],
            _ => vec![],
        }
    }
}

#[derive(Default)]
pub struct PrefsWin {
    pub open: bool,
    pub tab: Tab,
    pub sub: [u8; 10],
    /// Sotto-sottoschede: Audio ▸ Campionatore (Altro/Memoria virtuale) e Assegnazioni I/O.
    pub subsub: [u8; 2],
    /// Ultime preferenze del motore inviate (None = da reinviare).
    pub engine_sent: Option<engine::psettings::EnginePrefs>,
    /// Righe selezionate in Notifiche.
    notice_sel: Vec<usize>,
    /// Dialogo «Chiedi» all'avvio e all'apertura di un progetto.
    pub startup_ask: bool,
    pub open_ask: Option<std::path::PathBuf>,
    /// Stile di partenza e opzioni di Vista già applicate.
    pub base_style: Option<egui::Style>,
    pub view_applied: Option<(bool, bool, bool, bool)>,
    /// Plug-in appena inseriti di cui aprire la finestra quando sono caricati.
    pub pending_editors: Vec<u64>,
    /// Tracce già viste (per il colore automatico delle tracce nuove) e contatore dei colori.
    known_tracks: Option<std::collections::BTreeSet<u64>>,
    color_counter: usize,
    /// Ultimo valore di «Sposta automazione con le regioni» del progetto.
    move_auto_seen: Option<bool>,
    /// Ultimo scarto di allineamento dell'automazione visto (Allinea ⇄ Impostazioni).
    snap_off_seen: Option<i64>,
    /// Marcatori già visti e contatore dei colori (Colore marcatori automatico).
    known_markers: Option<std::collections::BTreeSet<u64>>,
    marker_counter: usize,
    /// Stato di riproduzione/registrazione al fotogramma prima (annunci di accessibilità).
    was: (bool, bool),
}

impl PrefsWin {
    pub fn open_at(&mut self, tab: Tab, sub: u8) {
        self.open = true;
        self.tab = tab;
        self.sub[Tab::ALL.iter().position(|t| *t == tab).unwrap_or(0)] = sub;
    }
}

fn idx(t: Tab) -> usize {
    Tab::ALL.iter().position(|x| *x == t).unwrap_or(0)
}

/// Vecchi indicatori delle finestre separate → schede della finestra unica.
fn route(app: &mut SonoraApp) {
    let w = &mut app.prefswin;
    if std::mem::take(&mut app.win.general) {
        w.open_at(Tab::General, 0);
    }
    if std::mem::take(&mut app.show_audio_settings) {
        w.open_at(Tab::Audio, 0);
    }
    if std::mem::take(&mut app.show_rec_settings) {
        w.open_at(Tab::Recording, 0);
    }
    if std::mem::take(&mut app.show_midi_settings) {
        w.open_at(Tab::Midi, 0);
    }
    if std::mem::take(&mut app.movie.settings_open) {
        w.open_at(Tab::Movie, 0);
    }
    // Assegnazioni I/O del surround: ora sono la sottoscheda Audio ▸ Assegnazioni I/O.
    if std::mem::take(&mut app.surpan.io_open) {
        w.open_at(Tab::Audio, 4);
    }
    if std::mem::take(&mut app.surpan.view_open) {
        w.open_at(Tab::View, 2);
    }
}

/// Effetti delle impostazioni che seguono lo stato dell'app a ogni fotogramma.
fn tick(app: &mut SonoraApp) {
    // Finestre dei plug-in appena inseriti.
    let pend = std::mem::take(&mut app.prefswin.pending_editors);
    for uid in pend {
        if app.plugins.is_loaded(uid) {
            if !app.plugin_editor_shown(uid) {
                app.toggle_plugin_editor(uid);
            }
        } else if app.project.plugin_refs().iter().any(|(_, p)| p.uid == uid) || app.project.master_inserts.iter().any(|p| p.uid == uid) {
            app.prefswin.pending_editors.push(uid);
        }
    }
    // Colore delle tracce nuove (Vista ▸ Tracce ▸ Colore traccia).
    let ids: std::collections::BTreeSet<u64> = app.project.tracks.iter().map(|t| t.id).collect();
    let fresh: Vec<u64> = match &app.prefswin.known_tracks {
        // Progetto appena aperto o sostituito (nessuna traccia in comune): niente da colorare.
        Some(k) if k.iter().any(|x| ids.contains(x)) => ids.iter().filter(|x| !k.contains(x)).copied().collect(),
        _ => Vec::new(),
    };
    for id in fresh {
        let n = app.prefswin.color_counter;
        if let Some(t) = app.project.track_mut(id) {
            if let Some(c) = crate::prefs::new_track_color(app.prefs.track_color, &t.instrument, t.ext_midi.is_some(), n) {
                t.color = c;
                app.prefswin.color_counter += 1;
            }
        }
    }
    app.prefswin.known_tracks = Some(ids);
    // Automazione ▸ Sposta l'automazione della traccia con le regioni (Mai/Sempre) ⇄ voce del menu Mix.
    let cur = app.project.settings.move_automation_with_regions;
    match app.prefswin.move_auto_seen {
        Some(prev) if prev != cur => {
            app.prefs.move_auto = cur as u8;
            crate::prefs::save(&app.prefs);
        }
        _ => {
            if app.prefs.move_auto < 2 {
                app.project.settings.move_automation_with_regions = app.prefs.move_auto == 1;
            }
        }
    }
    app.prefswin.move_auto_seen = Some(app.project.settings.move_automation_with_regions);
    // Automazione ▸ Scarto allineamento ⇄ Allinea ▸ Scarto allineamento automazione (stesso valore).
    let cur = app.snap.auto_offset;
    match app.prefswin.snap_off_seen {
        Some(prev) if prev != cur => {
            app.prefs.snap_offset = cur as i32;
            crate::prefs::save(&app.prefs);
        }
        _ => app.snap.auto_offset = app.prefs.snap_offset as i64,
    }
    app.prefswin.snap_off_seen = Some(app.snap.auto_offset);
    // Vista ▸ Tracce ▸ Colore marcatori: i marcatori nuovi prendono un colore a rotazione.
    if app.prefs.marker_color > 0 {
        let known = app.prefswin.known_markers.take();
        let ids: std::collections::BTreeSet<u64> = app.project.markers.iter().map(|m| m.id).collect();
        if let Some(k) = &known {
            let fresh = ids.iter().filter(|x| !k.contains(x)).count();
            // Progetto appena aperto (nessun marcatore in comune): non si ricolora.
            if k.iter().any(|x| ids.contains(x)) || (k.is_empty() && fresh == 1) {
                let mode = app.prefs.marker_color;
                let mut n = app.prefswin.marker_counter;
                for m in app.project.markers.iter_mut().filter(|m| !k.contains(&m.id) && m.color.is_none()) {
                    m.color = crate::prefs::new_marker_color(mode, n);
                    n += 1;
                }
                app.prefswin.marker_counter = n;
            }
        }
        app.prefswin.known_markers = Some(ids);
    } else {
        app.prefswin.known_markers = None;
    }
    crate::prefs::set_pr_bright(app.prefs.pr_bright);
    // Partitura ▸ Colore selezione.
    crate::notation::set_sel_color(app.prefs.score_selection_color);
    // Generali ▸ Accessibilità: annuncio della posizione all'avvio/arresto (barra di stato,
    // letta dall'Assistente vocale tramite AccessKit).
    let now = (app.playing(), app.recording());
    // Automazione ▸ I cambi della modalità di scrittura vanno in: allo stop le tracce in Write passano
    // alla modalità scelta (Touch, Latch o Read).
    if app.prefswin.was.0 && !now.0 {
        let m = match app.prefs.write_mode_after {
            1 => engine::AutoMode::Latch,
            2 => engine::AutoMode::Read,
            _ => engine::AutoMode::Touch,
        };
        for t in app.project.tracks.iter_mut().filter(|t| t.auto_mode == engine::AutoMode::Write) {
            t.auto_mode = m;
        }
    }
    if now != app.prefswin.was {
        let pos = app.project.format_position(app.position().max(0.0) as u64);
        if now.1 != app.prefswin.was.1 && app.prefs.announce_rec {
            app.status = if now.1 { engine::tf!("Registrazione: {pos}", "Recording: {pos}") } else { engine::tf!("Registrazione interrotta: {pos}", "Recording stopped: {pos}") };
        } else if now.0 != app.prefswin.was.0 && app.prefs.announce_play {
            app.status = if now.0 { engine::tf!("Riproduzione: {pos}", "Playing: {pos}") } else { engine::tf!("Interrotto: {pos}", "Stopped: {pos}") };
        }
        app.prefswin.was = now;
    }
}

/// Invia al motore le preferenze che gli servono quando cambiano.
fn sync_engine(app: &mut SonoraApp) {
    if app.prefswin.engine_sent.as_ref() != Some(&app.prefs.engine) {
        app.audio.send(engine::Command::SetPrefs(app.prefs.engine.clone()));
        app.prefswin.engine_sent = Some(app.prefs.engine.clone());
    }
}

/// Larghezza della finestra per scheda/sottoscheda (misure degli screenshot s4_049–080 × 1,41).
fn win_width(tab: Tab, sub: u8) -> f32 {
    match (tab, sub) {
        (Tab::General, 0) => 650.0,
        (Tab::General, 2..=5) => 1000.0,
        (Tab::MyInfo, _) => 850.0,
        _ => 1350.0,
    }
}

/// Altezza minima del riquadro (gli screenshot mostrano pannelli di altezza fissa).
fn min_panel_h(tab: Tab, sub: u8) -> f32 {
    match (tab, sub) {
        (Tab::General, 0 | 2) => 0.0,
        (Tab::General, 6) => 0.0,
        (Tab::General, _) => 420.0,
        (Tab::Audio, 4) => 0.0,
        (Tab::Audio, _) => 500.0,
        (Tab::Midi, _) => 0.0,
        (Tab::ControlSurfaces, _) => 480.0,
        (Tab::View, 0) => 0.0,
        (Tab::View, _) => 560.0,
        _ => 0.0,
    }
}

/// Apre la finestra su una scheda all'avvio (SONORA_PREFS=scheda,sottoscheda[,sotto-sottoscheda]):
/// serve alle prove a schermo.
fn env_open(app: &mut SonoraApp) {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let Ok(v) = std::env::var("SONORA_PREFS") else { return };
    let n: Vec<u8> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
    if let Some(t) = n.first().and_then(|t| Tab::ALL.get(*t as usize)) {
        app.prefswin.open_at(*t, n.get(1).copied().unwrap_or(0));
        if let Some(s) = n.get(2) {
            app.prefswin.subsub = [*s, *s];
        }
    }
}

/// Finestre delle impostazioni chiare? (Vista ▸ Aspetto: sistema, scuro o chiaro).
pub fn light(app: &SonoraApp, ctx: &egui::Context) -> bool {
    match app.prefs.appearance {
        2 => true,
        1 => false,
        _ => ctx.system_theme() == Some(egui::Theme::Light),
    }
}

pub fn window(app: &mut SonoraApp, ctx: &egui::Context) {
    env_open(app);
    route(app);
    sync_engine(app);
    tick(app);
    crate::prefs::apply_view(app, ctx);
    if !app.prefswin.open {
        return;
    }
    let before = app.prefs.clone();
    let cs_before = app.cs.clone();
    let mut open = true;
    // Vista ▸ Aspetto: la finestra delle impostazioni segue lo schema scelto.
    let light = match app.prefs.appearance {
        2 => true,
        1 => false,
        _ => ctx.system_theme() == Some(egui::Theme::Light),
    };
    let mut style = (*ctx.global_style()).clone();
    if light {
        style.visuals = egui::Visuals::light();
    }
    style.visuals.window_fill = if light { egui::Color32::from_gray(236) } else { egui::Color32::from_gray(40) };
    let tab = app.prefswin.tab;
    let k = idx(tab);
    let w = win_width(tab, app.prefswin.sub[k]);
    egui::Window::new(tx("Impostazioni", "Settings"))
        .id(egui::Id::new("prefs_window"))
        .open(&mut open)
        .collapsible(false)
        .frame(egui::Frame::window(&style).inner_margin(egui::Margin::symmetric(14, 8)))
        .resizable(false)
        .min_width(w)
        .max_width(w)
        .show(ctx, |ui| {
            if light {
                ui.style_mut().visuals = egui::Visuals::light();
            }
            pu::apply_style(ui);
            let labels: Vec<&str> = Tab::ALL.iter().map(|t| t.label()).collect();
            if let Some(i) = pu::icon_tabs(ui, &labels, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9], k) {
                app.prefswin.tab = Tab::ALL[i];
            }
            ui.add_space(6.0);
            let tab = app.prefswin.tab;
            let k = idx(tab);
            let subs = tab.subtabs();
            let mut sub = app.prefswin.sub[k];
            let mh = min_panel_h(tab, sub);
            if subs.is_empty() {
                ui.add_space(4.0);
                tab_body(app, ui, tab, 0);
            } else {
                pu::tabbed_panel(ui, &subs, &mut sub, "pf_sub", |ui| {
                    ui.set_min_height(mh);
                    tab_body(app, ui, tab, app.prefswin.sub[k]);
                });
                app.prefswin.sub[k] = sub;
            }
            // Superfici di controllo: i due pulsanti stanno sotto il riquadro in tutte le sottoschede.
            if tab == Tab::ControlSurfaces {
                ui.add_space(4.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::theme::btn(ui, tx("Configurazione…", "Setup…")).clicked() {
                        app.ctl.setup_open = true;
                    }
                    if crate::theme::btn(ui, tx("Assegnazioni controller…", "Controller Assignments…")).clicked() {
                        app.ctl.assign_open = true;
                    }
                });
            }
            ui.add_space(4.0);
        });
    if app.prefs != before {
        app.prefs.publish();
        crate::prefs::save(&app.prefs);
    }
    if app.cs != cs_before {
        app.cs.save();
    }
    app.prefswin.open = open;
}

fn tab_body(app: &mut SonoraApp, ui: &mut Ui, tab: Tab, sub: u8) {
    match tab {
        Tab::General => general(app, ui, sub),
        Tab::Audio => audio(app, ui, sub),
        Tab::Recording => recording(app, ui),
        Tab::Midi => midi(app, ui, sub),
        Tab::Score => score(app, ui),
        Tab::Movie => movie(app, ui),
        Tab::Automation => automation(app, ui),
        Tab::ControlSurfaces => control_surfaces(app, ui, sub),
        Tab::View => view(app, ui, sub),
        Tab::MyInfo => my_info(&mut app.prefs, ui),
    }
}

// ------------------------------------------------------------------ Generali

fn general(app: &mut SonoraApp, ui: &mut Ui, sub: u8) {
    let mut e = app.editing.clone();
    match sub {
        0 => {
            let lw = 183.0;
            // Sonora: lingua dell'interfaccia (in Logic la dà il sistema operativo; prima era un
            // menu «Lingua» nella barra dei menu, che Logic non ha).
            row(ui, lw, tx("Lingua:", "Language:"), |ui| {
                let cur = engine::lang::current();
                let mut l = cur;
                let opts: Vec<(engine::lang::Lang, &str)> = vec![(engine::lang::Lang::Italian, "Italiano"), (engine::lang::Lang::English, "English")];
                pu::popup(ui, "pf_lang", 260.0, &mut l, &opts);
                if l != cur {
                    crate::settings::set_language(l);
                }
            });
            let p = &mut app.prefs;
            row(ui, lw, tx("Azione di avvio:", "Startup Action:"), |ui| {
                let opts: Vec<(StartupAction, &str)> = StartupAction::ALL.iter().map(|a| (*a, a.label())).collect();
                pu::popup(ui, "pf_startup", 260.0, &mut p.startup, &opts);
            });
            // Modello di default: attivo solo con «Crea un nuovo progetto usando il modello predefinito».
            row(ui, lw, tx("Modello di default:", "Default Template:"), |ui| {
                let name = p.default_template.as_ref().and_then(|t| t.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| tx("Seleziona modello", "Select Template").into());
                if ui.add_enabled(p.startup == StartupAction::DefaultTemplate, crate::theme::btnw(ui, name).min_size(egui::vec2(190.0, 18.0))).clicked() {
                    let mut d = crate::ctlsurf::file_dialog().add_filter("Sonora", &["sonora"]);
                    let dir = crate::projmgmt::templates_dir();
                    if dir.exists() {
                        d = d.set_directory(dir);
                    }
                    if let Some(f) = d.pick_file() {
                        p.default_template = Some(f);
                    }
                }
            });
            row(ui, lw, tx("Quando viene aperto un progetto:", "When Opening a Project:"), |ui| {
                pu::popup(ui, "pf_whenopen", 185.0, &mut p.when_opening, &[(0, tx("Chiudi progetto attuale", "Close Current Project")), (1, tx("Mantieni aperto il progetto corrente", "Keep Current Project Open")), (2, tx("Chiedi", "Ask"))]);
            });
            row(ui, lw, "", |ui| check(ui, &mut e.midi_format0, tx("Il comando \"Esporta file MIDI\" salva una singola regione MIDI come formato 0.", "\"Export MIDI File\" command saves single MIDI region as format 0.")));
            row(ui, lw, "", |ui| check(ui, &mut app.prefs.save_undo_history, tx("Salva cronologia annullamenti con progetto", "Save undo history with project")));
            let p = &mut app.prefs;
            row(ui, lw, tx("Backup automatico:", "Auto Backup:"), |ui| {
                let opts: Vec<(u8, String)> = [0u8, 1, 2, 3, 5, 10, 20, 50, 100].iter().map(|n| (*n, if *n == 0 { tx("Nessuno", "None").to_string() } else if *n == 1 { tx("Ultima versione alternativa", "Last Alternative").to_string() } else { engine::tf!("Ultime {} versioni alternative", "Last {} Alternatives", n) })).collect();
                let o: Vec<(u8, &str)> = opts.iter().map(|(a, b)| (*a, b.as_str())).collect();
                pu::popup(ui, "pf_backup", 185.0, &mut p.auto_backup, &o);
            });
            row(ui, lw, tx("Elementi recenti:", "Recent Items:"), |ui| {
                let opts: Vec<(u8, String)> = [0u8, 5, 10, 15, 20].iter().map(|n| (*n, if *n == 0 { tx("Default di sistema", "System Default").to_string() } else { n.to_string() })).collect();
                let o: Vec<(u8, &str)> = opts.iter().map(|(a, b)| (*a, b.as_str())).collect();
                pu::popup(ui, "pf_recent", 185.0, &mut p.recent_items, &o);
            });
        }
        1 => {
            let lw = 345.0;
            row(ui, lw, tx("Numero di passaggi di annullamento:", "Number of Undo Steps:"), |ui| pu::stepper(ui, &mut e.undo_steps, 1.0, 200.0, 1.0, 0, 134.0));
            let p = &mut app.prefs;
            row(ui, lw, "", |ui| check(ui, &mut p.groove_update, tx("Le modifiche ai modelli groove aggiornano immediatamente tutte le regioni associate", "Groove template edits immediately update all associated regions")));
            row(ui, lw, "", |ui| check(ui, &mut p.split_loop_regions, tx("Crea nuove regioni dopo aver suddiviso i loop", "Create new regions after splitting loops")));
            row(ui, lw, "", |ui| check(ui, &mut p.adv_midi_split, tx("Gestione avanzata di suddivisione e selezione a cornice delle regioni MIDI", "Advanced split and marquee handling of MIDI regions")));
            row(ui, lw, "", |ui| check(ui, &mut e.select_regions_on_track, tx("Seleziona regioni quando si selezionano le tracce", "Select regions on track selection")));
            row(ui, lw, "", |ui| check(ui, &mut p.select_tracks_on_region, tx("Seleziona le tracce quando si selezionano le regioni", "Select tracks on region/marquee selection")));
            row(ui, lw, tx("Pulsante destro del mouse:", "Right Mouse Button:"), |ui| {
                pu::popup(ui, "pf_rmb", 345.0, &mut e.right_button, &[(2, tx("Assegnabile a uno strumento", "Is Assignable to a Tool")), (1, tx("Apre il menu Strumenti", "Opens Tool Menu")), (0, tx("Apre il menu Abbreviazione", "Opens Shortcut Menu")), (3, tx("Apre il menu Strumenti e il menu Abbreviazione", "Opens Tool and Shortcut Menu"))]);
            });
            // Trackpad Force Touch: non esiste su Windows (disattivato come in Logic senza trackpad).
            row_dim(ui, lw, tx("Trackpad:", "Trackpad:"), false, |ui| check(ui, &mut false.clone(), tx("Abilita trackpad Force Touch", "Enable Force Touch trackpad")));
            row(ui, lw, tx("Azione strumento Puntatore nelle tracce:", "Pointer Tool in Tracks Area Provides:"), |ui| check(ui, &mut e.fade_zones, tx("Zone di clic dello strumento Dissolvenza", "Fade Tool Click Zones")));
            row(ui, lw, "", |ui| check(ui, &mut e.marquee_zones, tx("Zone di clic dello strumento \"Selezione a cornice\"", "Marquee Tool Click Zones")));
            row(ui, lw, "", |ui| check(ui, &mut p.swipe_zones, tx("Zone di clic per scorrimento rapido e modifica registrazioni", "Quick Swipe and Take Editing Click Zones")));
            row(ui, lw, tx("Limita trascinamento a una direzione in:", "Limit Dragging to One Direction In:"), |ui| check(ui, &mut p.limit_drag_editors, tx("Editor \"Piano roll\" ed editor Partitura", "Piano Roll and Score")));
            row(ui, lw, "", |ui| check(ui, &mut p.limit_drag_tracks, tx("Area tracce", "Tracks")));
            row(ui, lw, tx("Il doppio clic su una regione MIDI apre:", "Double-Clicking a MIDI Region Opens:"), |ui| {
                pu::popup(ui, "pf_dbl", 345.0, &mut p.dblclick_midi, &[(1, tx("Editor Partitura", "Score Editor")), (2, tx("Elenco eventi", "Event List")), (0, tx("Editor \"Piano roll\"", "Piano Roll Editor"))]);
            });
            row(ui, lw, tx("Editor \"Piano roll\":", "Piano Roll Editor:"), |ui| check(ui, &mut p.pr_border_trim, tx("Taglio bordo regione", "Region border trimming")));
        }
        2 => {
            let p = &mut app.prefs;
            let lw = 183.0;
            row(ui, lw, tx("Pre-elaborazione ciclo:", "Cycle Pre-Processing:"), |ui| {
                pu::popup(ui, "pf_cyc", 105.0, &mut p.cycle_preproc, &[(0, tx("Non attiva", "Off")), (1, "10 ms"), (2, "20 ms"), (3, "50 ms"), (4, "100 ms")]);
            });
            row(ui, lw, "", |ui| check(ui, &mut p.cycle_smooth, tx("Algoritmo di armonizzazione cicli", "Smooth Cycle Algorithm")));
        }
        3 => {
            ui.label(tx("Impostazioni di default della modalità Segui", "Catch Mode Default Settings"));
            pu::note(ui, tx("Gli editor con il pulsante Segui aggiorneranno la vista per seguire la posizione della testina di riproduzione. Le opzioni seguenti modificano le impostazioni di default di Segui per tutti gli editor. Puoi anche modificare le impostazioni di Segui per i singoli editor facendo clic tenendo premuto il tasto Control sul pulsante Segui.", "Editors with a Catch button update their view to follow the playhead position. The following options change the Catch defaults for all editors. You can also change the Catch settings of individual editors by Control-clicking the Catch button."));
            check(ui, &mut e.catch_on_play, tx("Segui quando viene avviata la riproduzione", "Catch when starting playback"));
            check(ui, &mut e.catch_on_move, tx("Segui quando sposti la testina di riproduzione", "Catch when moving playhead"));
            check(ui, &mut app.prefs.catch_by_position, tx("Segui i contenuti in base alla posizione se le modalità Segui e Link sono abilitate", "Catch content by position if Catch and Link are enabled"));
        }
        4 => notifications(app, ui),
        5 => {
            let p = &mut app.prefs;
            ui.label(tx("Abilita annuncio posizione testina di riproduzione quando", "Announce Playhead Position When"));
            check(ui, &mut p.announce_play, tx("Riproduzione", "Playing"));
            check(ui, &mut p.announce_rec, tx("Registrazione", "Recording"));
            check(ui, &mut p.announce_scrub, tx("Scorrimento", "Scrubbing"));
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                pu::note(ui, tx("Quando queste opzioni sono selezionate, l'Assistente vocale comunica la posizione della testina di riproduzione all'inizio e alla fine della registrazione o della riproduzione.", "When selected, Narrator announces the playhead position at the start and end of recording or playback."));
            });
            ui.add_space(8.0);
            check(ui, &mut p.plugin_controls_view, tx("Apri le finestre dei plugin nella vista Controlli di default", "Open Plug-in windows in Controls view by default"));
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                pu::note(ui, tx("Quando l'opzione è selezionata, tutte le finestre dei plugin si aprono nella vista Controlli, rendendo i parametri disponibili per l'utilizzo con l'Assistente vocale.", "When selected, all plug-in windows open in Controls view, making their parameters available to Narrator."));
            });
        }
        _ => {
            let p = &mut app.prefs;
            let cur = p.library_path.clone().unwrap_or_else(crate::prefs::default_library);
            let lw = 70.0;
            row(ui, lw, tx("Posizione:", "Location:"), |ui| {
                // Percorso a briciole (cartella › cartella › libreria) in un campo bianco.
                let crumbs: Vec<String> = cur.components().filter_map(|c| match c {
                    std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                    _ => None,
                }).collect();
                let txt = crumbs.iter().rev().take(3).rev().cloned().collect::<Vec<_>>().join("  ›  ");
                let bw = 110.0;
                egui::Frame::new().fill(pu::pal(ui).field).stroke(egui::Stroke::new(1.0, pu::pal(ui).border)).corner_radius(3).inner_margin(egui::Margin::symmetric(6, 2)).show(ui, |ui| {
                    ui.set_width(ui.available_width() - bw - 20.0);
                    ui.label(txt).on_hover_text(cur.display().to_string());
                });
                if crate::theme::btn(ui, tx("Individua…", "Locate…")).clicked() {
                    if let Some(d) = crate::ctlsurf::file_dialog().set_title(tx("Libreria suoni di Sonora", "Sonora Sound Library")).pick_folder() {
                        p.library_path = Some(d);
                    }
                }
            });
            row(ui, lw, "", |ui| pu::note(ui, tx("Il pacchetto della libreria di Sonora può essere spostato utilizzando Esplora risorse.", "The Sonora library package can be moved using File Explorer.")));
            ui.horizontal(|ui| {
                label_col(ui, lw, "", true);
                if crate::theme::btn(ui, tx("Mostra in Esplora risorse", "Show in Explorer")).clicked() {
                    crate::prefs::reveal(&cur);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let r = ui.add(crate::theme::btnw(ui, "?").corner_radius(10.0).min_size(egui::vec2(20.0, 20.0)));
                    let id = egui::Id::new("pf_lib_help");
                    if r.clicked() {
                        ui.data_mut(|d| d.insert_temp(id, !d.get_temp::<bool>(id).unwrap_or(false)));
                    }
                    if ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) {
                        pu::note(ui, tx("La libreria contiene impostazioni dei plug-in e dei channel strip, patch e loop dell'utente.", "The library holds plug-in and channel strip settings, patches and user loops."));
                    }
                });
            });
        }
    }
    if e != app.editing {
        app.editing = e;
        crate::settings::set_editing(&app.editing);
    }
}

fn notifications(app: &mut SonoraApp, ui: &mut Ui) {
    ui.label(tx("Avvisi e notifiche impostati precedentemente su \"Non mostrare più\".", "Alerts and notices previously set to “Do not show again”."));
    let sel = &mut app.prefswin.notice_sel;
    let p = &mut app.prefs;
    let n = p.notices.len();
    let mut toggle = None;
    pu::table(ui, "pf_notices", &[(tx("Testo", "Text"), 0.0), (tx("Pulsante attivato", "Triggered Button"), 135.0)], n, 11, |ui, i, c| {
        let nt = &mut p.notices[i];
        let on = sel.contains(&i);
        if ui.put(c[0].shrink2(egui::vec2(6.0, 0.0)), crate::theme::selb(ui, on, nt.text.as_str()).frame(false)).clicked() {
            toggle = Some(i);
        }
        if nt.buttons.len() > 1 {
            let mut ch = nt.chosen;
            ui.scope_builder(egui::UiBuilder::new().max_rect(c[1].shrink(1.0)), |ui| {
                egui::ComboBox::from_id_salt(("pf_nbtn", i)).width(c[1].width() - 10.0).selected_text(nt.buttons.get(ch).cloned().unwrap_or_default()).show_ui(ui, |ui| {
                    for (k, b) in nt.buttons.iter().enumerate() {
                        crate::theme::sel_value(ui, &mut ch, k, b);
                    }
                });
            });
            nt.chosen = ch;
        } else {
            ui.put(c[1].shrink2(egui::vec2(6.0, 0.0)), egui::Label::new(nt.buttons.first().cloned().unwrap_or_default()));
        }
    });
    if let Some(i) = toggle {
        if sel.contains(&i) {
            sel.retain(|x| *x != i);
        } else {
            sel.push(i);
        }
    }
    let del = ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) && !sel.is_empty();
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.add_enabled(!sel.is_empty(), crate::theme::btnw(ui, tx("Reimposta gli avvisi selezionati", "Reset Selected Warnings"))).clicked() || del {
            let mut k = 0;
            p.notices.retain(|_| {
                k += 1;
                !sel.contains(&(k - 1))
            });
            sel.clear();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(crate::theme::btnw(ui, tx("Azzera tutti gli avvisi", "Reset All Warnings")).min_size(egui::vec2(232.0, 18.0))).clicked() {
                p.notices.clear();
                sel.clear();
                // Come in Logic: si dimenticano anche i controller MIDI riconosciuti.
                app.cs.controllers.clear();
            }
        });
    });
}

// ------------------------------------------------------------------ Audio

fn audio(app: &mut SonoraApp, ui: &mut Ui, sub: u8) {
    match sub {
        0 => {
            let mut lists = app.device_lists.take();
            crate::audioprefs::devices_ui(app, ui, &mut lists);
            app.device_lists = lists;
        }
        1 => {
            let lw = 335.0;
            let p = &mut app.prefs;
            row(ui, lw, "", |ui| check(ui, &mut p.overload_msg, tx("Visualizza messaggio di sovraccarico del motore audio", "Display Audio Engine overload message")));
            row(ui, lw, tx("Automazione precisa al campione:", "Sample Accurate Automation:"), |ui| {
                pu::popup(ui, "pf_saa", 375.0, &mut p.sample_accurate, &[(0, tx("Non attiva", "Off")), (1, tx("Volume, panning, mandata", "Volume, Pan, Sends")), (2, tx("Volume, panning, mandata, parametri plugin", "Volume, Pan, Sends, Plug-in Parameters"))]);
            });
            row(ui, lw, tx("L'assegnazione automatica del bus usa:", "Automatic Bus Assignment Uses:"), |ui| {
                let opts: Vec<(u8, String)> = (0..8u8).map(|k| (k * 8, if k == 0 { tx("Tutti i bus", "All Busses").to_string() } else { engine::tf!("Bus dal {}", "Busses from {}", k as u32 * 8 + 1) })).collect();
                let o: Vec<(u8, &str)> = opts.iter().map(|(a, b)| (*a, b.as_str())).collect();
                pu::popup(ui, "pf_bus", 375.0, &mut p.auto_bus_from, &o);
            });
            row(ui, lw, "", |ui| check(ui, &mut app.project.settings.software_monitoring, tx("Monitoraggio software", "Software monitoring")));
            let p = &mut app.prefs;
            row(ui, lw, "", |ui| check(ui, &mut p.engine.monitor_focused_only, tx("Monitoraggio dell'ingresso solo per la traccia in evidenza e solo quando il monitoraggio dell'ingresso è abilitato", "Input monitoring only for focused track and only when input monitoring is enabled")));
            row(ui, lw, "", |ui| {
                ui.add_space(20.0);
                ui.label(tx("(come in GarageBand)", "(as in GarageBand)"));
            });
            row(ui, lw, "", |ui| check(ui, &mut p.indep_monitor_level, tx("Livello di monitoraggio indipendente per le channel strip abilitate alla registrazione", "Independent monitoring level for record-enabled channel strips")));
            row(ui, lw, tx("Livello attenuazione:", "Dim Level:"), |ui| pu::slider_step(ui, &mut p.engine.dim_db, -30.0, 0.0, 1.0, 0, 280.0, "dB", false));
            pu::section(ui, tx("Latenza plugin", "Plug-in Latency"), true);
            row(ui, lw, tx("Compensazione:", "Compensation:"), |ui| {
                let o: Vec<(PdcMode, &str)> = PdcMode::ALL.iter().map(|m| (*m, m.label())).collect();
                pu::popup(ui, "pf_pdc", 375.0, &mut p.engine.pdc, &o);
            });
            row(ui, lw, "", |ui| check(ui, &mut p.engine.playback_preroll, tx("Anticipo riproduzione", "Playback pre-roll")));
            row(ui, lw, "", |ui| check(ui, &mut app.project.low_latency, tx("Modalità di monitoraggio a bassa latenza", "Low Latency Monitoring Mode")));
            let on = app.project.low_latency;
            row_dim(ui, lw, tx("Limite:", "Limit:"), on, |ui| pu::slider_step(ui, &mut app.prefs.engine.low_latency_ms, 0.0, 30.0, 1.0, 0, 280.0, "ms", false));
        }
        2 => {
            let mut s = app.prefswin.subsub[0];
            let cur = s;
            pu::tabbed_panel(ui, &[tx("Altro", "Other"), tx("Memoria virtuale", "Virtual Memory")], &mut s, "pf_smp", |ui| {
                ui.set_min_height(420.0);
                let p = &mut app.prefs;
                if cur == 0 {
                    let lw = 366.0;
                    row(ui, lw, tx("Archiviazione campioni:", "Sample Storage:"), |ui| pu::popup(ui, "pf_smp_st", 215.0, &mut p.smp_storage, &[(0, tx("Originale", "Original")), (1, tx("32 bit a virgola mobile", "32 Bit Float")), (2, tx("16 bit", "16 Bit"))]));
                    row(ui, lw, tx("Cerca campioni su:", "Search Samples On:"), |ui| pu::popup(ui, "pf_smp_se", 215.0, &mut p.smp_search, &[(0, tx("Volumi locali", "Local Volumes")), (1, tx("Volumi esterni", "External Volumes")), (2, tx("Tutti i volumi", "All Volumes"))]));
                    row(ui, lw, tx("Leggi fondamentale da:", "Read Root Key From:"), |ui| pu::popup(ui, "pf_smp_rf", 215.0, &mut p.smp_root_from, &[(0, tx("File/analisi", "File/Analysis")), (1, tx("Nome file/analisi", "Filename/Analysis")), (2, tx("Solo file", "File Only")), (3, tx("Solo nome file", "Filename Only"))]));
                    row(ui, lw, tx("Fondamentale nella posizione del nome file:", "Root Key Position in Filename:"), |ui| pu::popup(ui, "pf_smp_rp", 215.0, &mut p.smp_root_pos, &[(0, tx("Automatico", "Automatic")), (1, tx("Inizio", "Start")), (2, tx("Fine", "End"))]));
                    row(ui, lw, "", |ui| check(ui, &mut p.smp_keep, tx("Mantieni i campioni comuni in memoria quando passi da un progetto all'altro", "Keep common samples in memory when switching projects")));
                } else {
                    let lw = 324.0;
                    row(ui, lw, "", |ui| check(ui, &mut p.vm_on, tx("Attiva", "On")));
                    pu::section(ui, tx("Impostazioni", "Settings"), true);
                    let on = p.vm_on;
                    row_dim(ui, lw, tx("Intervallo buffer:", "Buffer Range:"), on, |ui| pu::popup(ui, "pf_vm_b", 110.0, &mut p.vm_buffer, &[(0, tx("Piccolo", "Small")), (1, tx("Medio", "Medium")), (2, tx("Grande", "Large"))]));
                    row_dim(ui, lw, tx("Attività disco host:", "Host Disk Activity:"), on, |ui| pu::popup(ui, "pf_vm_d", 110.0, &mut p.vm_disk, &[(0, tx("Bassa", "Low")), (1, tx("Media", "Average")), (2, tx("Alta", "High"))]));
                    let mb = [162.0f32, 324.0, 648.0][p.vm_buffer.min(2) as usize];
                    row(ui, lw, tx("Richiede allocazione RAM costante di:", "Requires constant RAM allocation of:"), |ui| ui.label(engine::tf!("{:.1} MB", "{:.1} MB", mb).replace('.', if engine::lang::english() { "." } else { "," })));
                    pu::section(ui, tx("Statistiche", "Statistics"), true);
                    row(ui, lw, tx("Traffico I/O disco:", "Disk I/O Traffic:"), |ui| ui.label("0"));
                    row(ui, lw, tx("Non letti dal disco in tempo:", "Not Read from Disk in Time:"), |ui| ui.label("0"));
                }
            });
            app.prefswin.subsub[0] = s;
        }
        3 => {
            let lw = 264.0;
            let p = &mut app.prefs;
            pu::section(ui, tx("Dissolvenze incrociate per unione e composizione registrazioni", "Crossfades for Merge and Take Comping"), false);
            row(ui, lw, tx("Durata dissolvenza incrociata:", "Crossfade Time:"), |ui| pu::slider_step(ui, &mut p.xfade_ms, 0.0, 2000.0, 1.0, 0, 340.0, "ms", true));
            row(ui, lw, tx("Curva dissolvenza incrociata:", "Crossfade Curve:"), |ui| {
                let mut c = (p.xfade_curve * 100.0).round();
                if pu::slider_step(ui, &mut c, -100.0, 100.0, 1.0, 0, 340.0, "", false) {
                    p.xfade_curve = c / 100.0;
                }
            });
            pu::section(ui, tx("Scorrimento", "Scrubbing"), true);
            row(ui, lw, "", |ui| check(ui, &mut p.scrub_audio, tx("Scorrimento con audio nell'area Tracce", "Scrub with audio in Tracks area")));
            row(ui, lw, tx("Velocità massima scorrimento:", "Scrub Speed Maximum:"), |ui| pu::popup(ui, "pf_scs", 335.0, &mut p.scrub_speed, &[(0, tx("Normale", "Normal")), (1, tx("Doppia", "Double"))]));
            row(ui, lw, tx("Risposta scorrimento:", "Scrub Response:"), |ui| pu::popup(ui, "pf_scr", 335.0, &mut p.scrub_resp, &[(0, tx("Normale", "Normal")), (1, tx("Lenta", "Slow")), (2, tx("Veloce", "Fast")), (3, tx("Più veloce", "Faster"))]));
        }
        4 => io_assignments(app, ui),
        _ => {
            let lw = 344.0;
            let p = &mut app.prefs;
            row(ui, lw, "", |ui| check(ui, &mut p.afe_warn_kc, tx("Avviso prima di elaborare la funzione tramite comando da tastiera", "Warning before processing function by key command")));
            row(ui, lw, "", |ui| check(ui, &mut p.afe_clear_undo, tx("Cancella la cronologia degli annullamenti quando chiudi un progetto", "Clear Undo History when closing project")));
            row(ui, lw, "", |ui| check(ui, &mut p.afe_undo_sel, tx("Registra le modifiche alle selezioni nella cronologia degli annullamenti", "Record selection changes in Undo History")));
            row(ui, lw, "", |ui| check(ui, &mut p.afe_undo_norm, tx("Registra operazioni di normalizzazione nella cronologia degli annullamenti", "Record normalization operations in Undo History")));
            row(ui, lw, tx("Numero di passaggi di annullamento:", "Number of Undo Steps:"), |ui| pu::stepper(ui, &mut p.afe_undo_steps, 1.0, 30.0, 1.0, 0, 95.0));
            row(ui, lw, tx("Editor campioni esterno:", "External Sample Editor:"), |ui| {
                let name = p.external_editor.as_ref().map(|e| e.display().to_string()).unwrap_or_default();
                egui::Frame::new().fill(pu::pal(ui).field).stroke(egui::Stroke::new(1.0, pu::pal(ui).border)).inner_margin(egui::Margin::symmetric(4, 2)).show(ui, |ui| {
                    ui.set_width(ui.available_width() - 90.0);
                    ui.label(name);
                });
                if crate::theme::btn(ui, tx("Scegli…", "Choose…")).clicked() {
                    if let Some(f) = crate::ctlsurf::file_dialog().add_filter(tx("Programma", "Application"), &["exe"]).pick_file() {
                        p.external_editor = Some(f);
                    }
                }
            });
            row(ui, lw, "", |ui| {
                if ui.add_enabled(p.external_editor.is_some(), crate::theme::btnw(ui, tx("Rimuovi", "Remove"))).clicked() {
                    p.external_editor = None;
                }
            });
        }
    }
}

/// Posizione degli altoparlanti nella griglia di Assegnazioni I/O (colonna 0–4, riga 0–5) e
/// canale mostrato quando l'altoparlante non fa parte del formato (s4_061/063).
const SPK_GRID: [(engine::surround::Spk, usize, usize, u8); 17] = {
    use engine::surround::Spk::*;
    [(L, 0, 0, 1), (Lc, 1, 0, 7), (C, 2, 0, 5), (Rc, 3, 0, 8), (R, 4, 0, 2), (Lm, 0, 1, 7), (Lfe, 2, 1, 6), (Rm, 4, 1, 8), (Ls, 0, 2, 3), (S, 2, 2, 7), (Rs, 4, 2, 4), (Lt, 1, 3, 9), (Rt, 3, 3, 10), (Ltm, 1, 4, 13), (Rtm, 3, 4, 14), (Lts, 1, 5, 11), (Rts, 3, 5, 12)]
};

fn spk_label(s: engine::surround::Spk) -> &'static str {
    use engine::surround::Spk::*;
    match s {
        L => tx("Sinistra:", "Left:"),
        Lc => tx("S. centro:", "Left Center:"),
        C => tx("Centro:", "Center:"),
        Rc => tx("D. centro:", "Right Center:"),
        R => tx("Destra:", "Right:"),
        Lm => tx("S. mediano:", "Left Middle:"),
        Lfe => "LFE:",
        Rm => tx("D. mediano:", "Right Middle:"),
        Ls => tx("S. surround:", "Left Surround:"),
        S => tx("Surround:", "Surround:"),
        Rs => tx("D. surround:", "Right Surround:"),
        Lt => tx("S. alto:", "Left Top:"),
        Rt => tx("D. alto:", "Right Top:"),
        Ltm => tx("S. alto mediano:", "Left Top Middle:"),
        Rtm => tx("D. alto mediano:", "Right Top Middle:"),
        Lts => tx("S. alto surround:", "Left Top Surround:"),
        Rts => tx("D. alto surround:", "Right Top Surround:"),
    }
}

/// Audio ▸ Assegnazioni I/O: Uscita · Estensioni bounce · Ingresso (s4_061–063).
fn io_assignments(app: &mut SonoraApp, ui: &mut Ui) {
    use engine::surround::{self as sur, IoInit, SurroundFormat};
    let mut s = app.prefswin.subsub[1];
    let mut prefs = app.surpan.prefs.clone();
    let mut ap = app.audio_prefs.clone();
    let stereo_names = |input: bool, i: u8| -> String {
        if input { engine::tf!("Ingresso {}", "Input {}", i) } else { engine::tf!("Output {}", "Output {}", i) }
    };
    let cur = s;
    pu::tabbed_panel(ui, &[tx("Uscita", "Output"), tx("Estensioni bounce", "Bounce Extensions"), tx("Ingresso", "Input")], &mut s, "pf_io", |ui| {
        let f = prefs.io.show_as;
        let fmt_row = |ui: &mut Ui, prefs: &mut crate::surpan::SurPrefs| {
            row(ui, 445.0, tx("Mostra come:", "Show As:"), |ui| {
                let o: Vec<(SurroundFormat, &str)> = SurroundFormat::ALL.iter().map(|x| (*x, x.name())).collect();
                pu::popup(ui, "pf_io_fmt", 250.0, &mut prefs.io.show_as, &o);
            });
        };
        if cur == 0 {
            pu::section(ui, "Stereo", false);
            let names = app.audio.output_names.clone();
            let n = names.len().max(2);
            let pair = |i: usize| -> String { engine::tf!("Uscita {}-{}", "Output {}-{}", i + 1, i + 2) };
            row(ui, 445.0, "Output:", |ui| {
                pu::popup_with(ui, "pf_stout", 250.0, &pair(ap.asio_out as usize), |ui| {
                    for i in (0..n.saturating_sub(1)).step_by(2) {
                        crate::theme::sel_value(ui, &mut ap.asio_out, i as u8, pair(i));
                    }
                });
            });
            row(ui, 445.0, "", |ui| ui.add_enabled_ui(ap.asio_out > 0, |ui| check(ui, &mut ap.mirror, tx("Duplicazione", "Mirroring"))));
            pu::section(ui, "Surround", true);
        } else if cur == 1 {
            pu::section(ui, "Stereo", false);
            pu::panel(ui, 10.0, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(ui.available_width() / 2.0 - 140.0);
                    for (k, l) in [(0usize, tx("Sinistra:", "Left:")), (1, tx("Destra:", "Right:"))] {
                        ui.vertical(|ui| {
                            ui.label(l);
                            ui.add(egui::TextEdit::singleline(&mut app.prefs.stereo_ext[k]).desired_width(125.0));
                        });
                        ui.add_space(14.0);
                    }
                });
            });
            pu::section(ui, "Surround", false);
        } else {
            pu::section(ui, "Surround", false);
        }
        fmt_row(ui, &mut prefs);
        let input = cur == 2;
        row(ui, 445.0, tx("Inizializza:", "Initialize:"), |ui| {
            if cur == 1 {
                if crate::theme::btn(ui, tx("Reimposta le estensioni", "Reset Extensions")).clicked() {
                    prefs.io.ext = sur::default_exts();
                }
            } else {
                for (b, l) in [(IoInit::Default, tx("Default", "Default")), (IoInit::Itu, "ITU"), (IoInit::Wg4, "WG-4")] {
                    if ui.add(crate::theme::btnw(ui, l).min_size(egui::vec2(70.0, 18.0))).clicked() {
                        if input {
                            prefs.io.set_input(f, b.map(f));
                        } else {
                            prefs.io.set_output(f, b.map(f));
                        }
                    }
                }
            }
        });
        // Griglia degli altoparlanti: quelli che non fanni parte del formato sono disattivati.
        let mut map = if input { prefs.io.input_of(f) } else { prefs.io.output_of(f) };
        if prefs.io.ext.len() < sur::NSPK {
            prefs.io.ext.resize(sur::NSPK, String::new());
        }
        let mut changed = false;
        pu::panel(ui, 14.0, |ui| {
            let cw = 137.0;
            let x0 = ui.min_rect().left() + (ui.available_width() - cw * 5.0) / 2.0;
            let y0 = ui.cursor().top();
            let rh = 42.0;
            for (spk, cx, cy, def) in SPK_GRID {
                let k = f.speakers().iter().position(|x| *x == spk);
                let r = egui::Rect::from_min_size(egui::pos2(x0 + cx as f32 * cw, y0 + cy as f32 * rh), egui::vec2(cw - 8.0, rh));
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt(("pf_spk", cur, cx, cy)));
                c.spacing_mut().item_spacing.y = 1.0;
                c.label(spk_label(spk));
                c.add_enabled_ui(k.is_some(), |ui| {
                    if cur == 1 {
                        let mut t = if k.is_some() { prefs.io.ext[spk.idx()].clone() } else { sur::default_exts()[spk.idx()].clone() };
                        if ui.add(egui::TextEdit::singleline(&mut t).desired_width(if matches!(cx, 0 | 4) { 90.0 } else { 125.0 })).changed() && k.is_some() {
                            prefs.io.ext[spk.idx()] = t;
                        }
                    } else {
                        let cur = k.map(|k| map[k]).unwrap_or(def);
                        let lbl = if cur == 0 { tx("Nessuno", "None").to_string() } else { stereo_names(input, cur) };
                        pu::popup_with(ui, ("pf_spkc", input, cx, cy), 72.0, &lbl, |ui| {
                            if let Some(k) = k {
                                if crate::theme::sel_label(ui, cur == 0, tx("Nessuno", "None")).clicked() {
                                    map[k] = 0;
                                    changed = true;
                                }
                                for ch in 1..=16u8 {
                                    if crate::theme::sel_label(ui, cur == ch, stereo_names(input, ch)).clicked() {
                                        map[k] = ch;
                                        changed = true;
                                    }
                                }
                            }
                        });
                    }
                });
            }
            ui.allocate_space(egui::vec2(ui.available_width(), rh * 6.0));
        });
        if changed {
            if input {
                prefs.io.set_input(f, map);
            } else {
                prefs.io.set_output(f, map);
            }
        }
        if cur == 1 {
            pu::note(ui, tx("Le estensioni sopra riportate verranno aggiunte ai nomi dei file audio quando viene eseguito il bounce in formato suddiviso. Determineranno anche l'assegnazione dei canali quando verranno importati file surround suddivisi.", "The extensions above are appended to audio file names when bouncing in split format. They also determine channel assignment when importing split surround files."));
        }
    });
    app.prefswin.subsub[1] = s;
    if prefs != app.surpan.prefs {
        app.surpan.prefs = prefs;
        app.surpan.save();
    }
    if ap != app.audio_prefs {
        app.audio_prefs = ap;
        crate::settings::set_audio_prefs(&app.audio_prefs);
        app.status = tx("L'uscita cambia al prossimo Applica (Dispositivi).", "The output changes at the next Apply (Devices).").into();
    }
}

fn recording(app: &mut SonoraApp, ui: &mut Ui) {
    use engine::{AudioCycleOff, AudioCycleOn, AutoRecEnable, MidiCycleOff, MidiCycleOn, RecBitDepth, RecFileType, ReplaceMode};
    let mut p = app.rec_prefs.clone();
    let lw = 300.0;
    pu::section(ui, tx("Registrazione audio", "Audio Recording"), false);
    row(ui, lw, tx("Tipo di file:", "File Type:"), |ui| {
        let o: Vec<(RecFileType, &str)> = RecFileType::ALL.iter().map(|x| (*x, x.label())).collect();
        pu::popup(ui, "rec_ft", 205.0, &mut p.file_type, &o);
    });
    row(ui, lw, tx("Profondità bit:", "Bit Depth:"), |ui| {
        let o: Vec<(RecBitDepth, &str)> = RecBitDepth::ALL.iter().map(|x| (*x, x.label())).collect();
        pu::popup(ui, "rec_bd", 205.0, &mut p.bit_depth, &o);
    });
    pu::section(ui, tx("Registrazione MIDI", "MIDI Recording"), true);
    row(ui, lw, tx("Abilitazione registrazione automatica:", "Auto Record Enable:"), |ui| {
        pu::popup(ui, "rec_are", 215.0, &mut p.auto_rec_enable, &[(AutoRecEnable::Focused, tx("La traccia in evidenza", "Focused Track")), (AutoRecEnable::AllSelected, tx("Tutte le tracce selezionate", "All Selected Tracks"))]);
    });
    pu::section(ui, tx("Registrazioni tracce sovrapposte", "Overlapping Track Recordings"), true);
    row(ui, lw, "", |ui| {
        ui.add_sized([325.0, 16.0], egui::Label::new("MIDI"));
        ui.label(tx("Audio", "Audio"));
    });
    row(ui, lw, tx("Ciclo non attivo:", "Cycle Off:"), |ui| {
        let o: Vec<(MidiCycleOff, &str)> = MidiCycleOff::ALL.iter().map(|x| (*x, x.label())).collect();
        pu::popup(ui, "rec_mco", 300.0, &mut p.midi_cycle_off, &o);
        let o: Vec<(AudioCycleOff, &str)> = AudioCycleOff::ALL.iter().map(|x| (*x, x.label())).collect();
        pu::popup(ui, "rec_aco", 300.0, &mut p.audio_cycle_off, &o);
    });
    row(ui, lw, tx("Ciclo attivo:", "Cycle On:"), |ui| {
        let o: Vec<(MidiCycleOn, &str)> = MidiCycleOn::ALL.iter().map(|x| (*x, x.label())).collect();
        pu::popup(ui, "rec_mcn", 300.0, &mut p.midi_cycle_on, &o);
        let o: Vec<(AudioCycleOn, &str)> = AudioCycleOn::ALL.iter().map(|x| (*x, x.label())).collect();
        pu::popup(ui, "rec_acn", 300.0, &mut p.audio_cycle_on, &o);
    });
    row(ui, lw, tx("Sostituisci:", "Replace:"), |ui| {
        let o: Vec<(ReplaceMode, &str)> = ReplaceMode::ALL.iter().map(|x| (*x, x.label())).collect();
        pu::popup(ui, "rec_rep", 300.0, &mut p.replace, &o);
    });
    ui.add_space(8.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if crate::theme::btn(ui, tx("Impostazioni progetto Registrazione…", "Recording Project Settings…")).clicked() {
            app.pm.settings = true;
            app.pm.settings_tab = 1;
        }
    });
    if p != app.rec_prefs {
        crate::settings::set_recording_prefs(&p);
        app.rec_prefs = p;
    }
}

// ------------------------------------------------------------------ MIDI

fn midi(app: &mut SonoraApp, ui: &mut Ui, sub: u8) {
    match sub {
        0 => {
            let lw = 141.0;
            let p = &mut app.prefs;
            // MIDI 2.0: Sonora gestisce solo MIDI 1.0 (Windows MIDI Services non ancora usato).
            row_dim(ui, lw, "", false, |ui| check(ui, &mut p.midi2, "MIDI 2.0")).on_hover_text(tx("Non ancora disponibile in Sonora", "Not yet available in Sonora"));
            row(ui, lw, "", |ui| check(ui, &mut p.ext_stop_ends_rec, tx("Messaggio di interruzione esterno termina la registrazione", "External stop message ends recording")));
            row(ui, lw, "", |ui| {
                if crate::theme::btn(ui, tx("Reimposta tutti i driver MIDI", "Reset All MIDI Drivers")).clicked() {
                    app.midi.connect(app.audio.tx.clone());
                    app.midi_out.connect(app.audio.tx.clone());
                    app.midi_out_ports = app.midi_out.port_names.clone();
                    app.status = tx("Driver MIDI ripristinati", "MIDI drivers reset").into();
                }
            });
            pu::section(ui, tx("Interruttori articolazione", "Articulation Switches"), true);
            let p = &mut app.prefs;
            let set = [(0u8, tx("Globale", "Global")), (1, tx("Per channel strip", "Per Channel Strip"))];
            row(ui, lw, "", |ui| {
                ui.add_space(95.0);
                ui.label(tx("Imposta", "Set"));
            });
            row(ui, lw, tx("MIDI Remote:", "MIDI Remote:"), |ui| {
                pu::popup(ui, "pf_art_r", 85.0, &mut p.art_remote, &[(0, tx("Non attivo", "Off")), (1, tx("Attivo", "On"))]);
                pu::popup(ui, "pf_art_rs", 120.0, &mut p.art_remote_set, &set);
            });
            row(ui, lw, tx("Canale MIDI:", "MIDI Channel:"), |ui| {
                let ch: Vec<(u8, String)> = (0..=16u8).map(|c| (c, if c == 0 { tx("Tutti", "All").to_string() } else { c.to_string() })).collect();
                let o: Vec<(u8, &str)> = ch.iter().map(|(a, b)| (*a, b.as_str())).collect();
                pu::popup(ui, "pf_art_c", 85.0, &mut p.art_channel, &o);
                pu::popup(ui, "pf_art_cs", 120.0, &mut p.art_channel_set, &set);
            });
            row_dim(ui, lw, tx("Scarto ottava:", "Octave Offset:"), p.art_octave_set == 0, |ui| {
                let oc: Vec<(i8, String)> = (-2..=2i8).map(|c| (c, c.to_string())).collect();
                let o: Vec<(i8, &str)> = oc.iter().map(|(a, b)| (*a, b.as_str())).collect();
                pu::popup(ui, "pf_art_o", 85.0, &mut p.art_octave, &o);
            });
            // Il secondo menu dell'ottava resta attivo anche quando il primo è disattivato.
            ui.add_space(-pu::ROW_H - 3.0);
            row(ui, lw, "", |ui| {
                ui.add_space(91.0);
                pu::popup(ui, "pf_art_os", 120.0, &mut p.art_octave_set, &set);
            });
        }
        1 => {
            let r = &mut app.prefs.engine.reset;
            pu::section(ui, tx("Strumenti software", "Software Instruments"), false);
            check(ui, &mut r.sw_sustain, tx("Controllo 64 (sustain) disattivato", "Control 64 (Sustain) off"));
            check(ui, &mut r.sw_foot, tx("Controllo 4 (controllo pedale) a zero", "Control 4 (Foot Control) to zero"));
            check(ui, &mut r.sw_breath, tx("Controllo 2 (respirazione) a zero", "Control 2 (Breath) to zero"));
            check(ui, &mut r.sw_mod, tx("Controllo 1 (modulazione) a zero", "Control 1 (Modulation) to zero"));
            check(ui, &mut r.sw_aftertouch, tx("Aftertouch a zero", "Aftertouch to zero"));
            check(ui, &mut r.sw_pitch, tx("Pitch bend alla posizione centrale", "Pitch Bend to center position"));
            pu::section(ui, tx("MIDI esterno", "External MIDI"), true);
            check(ui, &mut r.ext_all_notes_off, tx("Controllo 123 (tutte le note disattivate)", "Control 123 (All Notes Off)"));
            check(ui, &mut r.ext_reset_controls, tx("Controllo 121 (reimposta controlli)", "Control 121 (Reset Controls)"));
            check(ui, &mut r.ext_sustain, tx("Controllo 64 (sustain) disattivato", "Control 64 (Sustain) off"));
            check(ui, &mut r.ext_foot, tx("Controllo 4 (controllo pedale) a zero", "Control 4 (Foot Control) to zero"));
            check(ui, &mut r.ext_breath, tx("Controllo 2 (controllo respirazione) a zero", "Control 2 (Breath Control) to zero"));
            check(ui, &mut r.ext_mod, tx("Controllo 1 (modulazione) a zero", "Control 1 (Modulation) to zero"));
            check(ui, &mut r.ext_aftertouch, tx("Aftertouch a zero", "Aftertouch to zero"));
            check(ui, &mut r.ext_pitch, tx("Pitch bend alla posizione centrale", "Pitch Bend to center position"));
            check(ui, &mut r.ext_send_inst_settings, tx("Invia impostazioni strumento utilizzate alla reimpostazione", "Send used instrument settings on reset"));
        }
        2 => midi_sync(app, ui),
        _ => {
            ui.label(tx("Abilita le porte MIDI da utilizzare come ingressi in Sonora", "Enable the MIDI ports to use as inputs in Sonora"));
            let ports = app.midi.port_names.clone();
            let mut off = app.prefs.midi_in_off.clone();
            let mut all: Vec<String> = ports.clone();
            for o in &off {
                if !all.contains(o) {
                    all.push(o.clone());
                }
            }
            let mut flip = None;
            let mut remove = None;
            let text = pu::pal(ui).text;
            let dim = pu::pal(ui).dim;
            pu::table(ui, "pf_mi", &[(tx("Attiva", "On"), 58.0), (tx("Dispositivo o porta", "Device or Port"), 0.0)], all.len(), 15, |ui, i, c| {
                let name = &all[i];
                let present = ports.contains(name);
                let mut on = !off.contains(name);
                let cr = egui::Rect::from_center_size(c[0].center(), egui::vec2(16.0, 16.0));
                let mut cu = ui.new_child(egui::UiBuilder::new().max_rect(cr));
                if check(&mut cu, &mut on, "").changed() {
                    flip = Some(i);
                }
                let r = ui.put(c[1].shrink2(egui::vec2(6.0, 0.0)), egui::Label::new(egui::RichText::new(name).color(if present { text } else { dim })).sense(egui::Sense::click()));
                // Porta assente: si elimina dall'elenco selezionandola e premendo Canc.
                if !present && r.hovered() && ui.input(|i| i.key_pressed(egui::Key::Delete)) {
                    remove = Some(i);
                }
            });
            if let Some(i) = flip {
                let n = &all[i];
                if off.contains(n) {
                    off.retain(|x| x != n);
                } else {
                    off.push(n.clone());
                }
            }
            if let Some(i) = remove {
                off.retain(|x| *x != all[i]);
            }
            if off != app.prefs.midi_in_off {
                app.prefs.midi_in_off = off;
                crate::prefs::save(&app.prefs);
                app.midi.connect(app.audio.tx.clone());
            }
            if let Some(e) = &app.midi.error {
                ui.colored_label(theme::METER_RED, e);
            }
        }
    }
}

/// MIDI ▸ Sincronizzazione (s4_068).
fn midi_sync(app: &mut SonoraApp, ui: &mut Ui) {
    let mut q = app.sync.prefs.clone();
    let lw = 371.0;
    pu::section(ui, tx("Tutto l'output MIDI", "All MIDI Output"), false);
    row(ui, lw, tx("Ritardo:", "Delay:"), |ui| {
        pu::stepper(ui, &mut q.out_delay_ms, -200.0, 200.0, 1.0, 0, 134.0);
        ui.label("ms");
    });
    pu::section(ui, tx("Timecode MIDI (MTC)", "MIDI Time Code (MTC)"), true);
    row(ui, lw, tx("Ritardo di rilevamento timecode MIDI:", "MTC Detection Delay:"), |ui| {
        pu::stepper(ui, &mut q.mtc_pickup_frames, 0.0, 120.0, 1.0, 0, 134.0);
        ui.label(tx("Fotogrammi", "Frames"));
    });
    row(ui, lw, tx("Ritarda trasmissione timecode MIDI di:", "Delay MTC Transmission By:"), |ui| {
        pu::stepper(ui, &mut q.mtc_delay_ms, -200.0, 200.0, 1.0, 0, 134.0);
        ui.label("ms");
    });
    pu::section(ui, "MIDI Machine Control (MMC)", true);
    row(ui, lw, tx("Utilizzi MMC:", "MMC Uses:"), |ui| {
        pu::popup(ui, "pf_mmc", 230.0, &mut q.mmc_fostex, &[(false, tx("Messaggi standard MMC", "Standard MMC Messages")), (true, tx("Messaggi Fostex", "Fostex Messages"))]);
    });
    // Gli ID valgono solo quando il progetto trasmette o ascolta l'MMC.
    let mmc_on = app.project.sync.transmit_mmc || app.project.sync.listen_mmc;
    for (label, all_l, v) in [(tx("ID output (trasporto):", "Output ID (Transport):"), tx("Tutto", "All"), &mut q.mmc_out_id), (tx("ID input (trasporto):", "Input ID (Transport):"), tx("Tutti", "All"), &mut q.mmc_in_id)] {
        row_dim(ui, lw, label, mmc_on, |ui| {
            let mut all = v.is_none();
            if check(ui, &mut all, all_l).changed() {
                *v = if all { None } else { Some(0) };
            }
            let mut id = v.unwrap_or(127);
            ui.add_enabled_ui(v.is_some(), |ui| {
                if pu::stepper(ui, &mut id, 0.0, 126.0, 1.0, 0, 70.0).changed() {
                    *v = Some(id);
                }
            });
        });
    }
    row(ui, lw, tx("Trasmetti comandi di localizzazione quando:", "Transmit Locate Commands When:"), |ui| check(ui, &mut q.locate_double_stop, tx("Si preme Interrompi due volte", "Pressing Stop twice")));
    row(ui, lw, "", |ui| check(ui, &mut q.locate_drag, tx("Si trascinano regioni o eventi", "Dragging regions or events")));
    row(ui, lw, "", |ui| check(ui, &mut q.mmc_audio_rec, tx("Si trasmettono comandi di abilitazione registrazione per le tracce audio", "Transmitting record enable commands for audio tracks")));
    ui.add_space(6.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if crate::theme::btn(ui, tx("Impostazioni progetto Sincronizzazione MIDI…", "MIDI Sync Project Settings…")).clicked() {
            app.pm.settings = true;
            app.pm.settings_tab = 5;
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("sync_settings_sub"), 2u8));
        }
    });
    if q != app.sync.prefs {
        crate::settings::set_midi_sync_prefs(&q);
        app.sync.prefs = q;
    }
}

// ------------------------------------------------------------------ Partitura, Filmato, Automazione

fn score(app: &mut SonoraApp, ui: &mut Ui) {
    let p = &mut app.prefs;
    let lw = 233.0;
    row(ui, lw, tx("Il doppio clic apre:", "Double-Click to Open:"), |ui| {
        pu::popup(ui, "pf_scd", 205.0, &mut p.score_dblclick, &[(0, tx("Attributi nota", "Note Attributes")), (1, tx("Elenco eventi", "Event List")), (2, tx("Editor \"Piano roll\"", "Piano Roll Editor")), (3, tx("Editor step", "Step Editor"))]);
    });
    row(ui, lw, tx("Colore selezione:", "Selection Color:"), |ui| {
        ui.color_edit_button_srgb(&mut p.score_selection_color);
        if crate::theme::btn(ui, tx("Ripristina", "Reset")).clicked() {
            p.score_selection_color = Prefs::default().score_selection_color;
        }
    });
    ui.add_space(6.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if crate::theme::btn(ui, tx("Impostazioni progetto Partitura…", "Score Project Settings…")).clicked() {
            app.show_score_settings = true;
        }
    });
}

/// Filmato (s4_070): «Dal filmato al progetto» in quarti di fotogramma.
fn movie(app: &mut SonoraApp, ui: &mut Ui) {
    let b = app.movie.prefs.clone();
    let p = &mut app.movie.prefs;
    let lw = 233.0;
    pu::section(ui, tx("Regolazioni", "Adjustments"), false);
    row(ui, lw, tx("Dal filmato al progetto:", "Movie to Project:"), |ui| {
        let mut q = (p.fine_frames * 4.0).round();
        if pu::slider_step(ui, &mut q, -40.0, 40.0, 1.0, 0, 480.0, tx("Quarti di fotogramma", "Quarter Frames"), false) {
            p.fine_frames = q / 4.0;
        }
    });
    pu::section(ui, tx("Traccia filmato", "Movie Track"), true);
    row(ui, lw, tx("Risoluzione cache:", "Cache Resolution:"), |ui| {
        pu::popup(ui, "movie_cache_res", 75.0, &mut p.cache_res, &[(0, tx("Bassa", "Low")), (1, tx("Media", "Medium")), (2, tx("Alta", "High"))]);
    });
    row(ui, lw, tx("Dimensione massima cache:", "Maximum Cache Size:"), |ui| pu::slider_step(ui, &mut p.cache_mb, 10.0, 1000.0, 1.0, 0, 480.0, "MB", true));
    row(ui, lw, "", |ui| check(ui, &mut p.use_app_output, tx("Usa uscita audio di Sonora", "Use Sonora audio output")));
    row(ui, lw, "", |ui| check(ui, &mut p.lock_screenset, tx("Blocca finestra filmato quando cambi insieme di schermate", "Lock movie window when changing screensets")));
    ui.add_space(6.0);
    let mut proj = false;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        proj = crate::theme::btn(ui, tx("Impostazioni progetto Filmato…", "Movie Project Settings…")).clicked();
    });
    if proj {
        app.pm.settings = true;
        app.pm.settings_tab = crate::movie::TAB_MOVIE;
    }
    if app.movie.prefs != b {
        app.movie.save();
    }
}

fn automation(app: &mut SonoraApp, ui: &mut Ui) {
    let p = &mut app.prefs;
    let lw = 322.0;
    row(ui, lw, tx("Sposta automazione traccia con regioni:", "Move Track Automation with Regions:"), |ui| {
        pu::popup(ui, "pf_mv", 400.0, &mut p.move_auto, &[(0, tx("Mai", "Never")), (1, tx("Sempre", "Always")), (2, tx("Chiedi", "Ask"))]);
    });
    row(ui, lw, "", |ui| check(ui, &mut p.auto_include_tails, tx("Includi code, se possibile", "Include trails, if possible")));
    row(ui, lw, tx("Automazione regione:", "Region Automation:"), |ui| check(ui, &mut p.auto_node_on_trim, tx("Crea nodo quando si taglia a valori costanti", "Create node when trimming at constant values")));
    row(ui, lw, tx("Strumento Matita:", "Pencil Tool:"), |ui| {
        pu::popup(ui, "pf_pen", 400.0, &mut p.pencil_mode, &[(0, tx("Tieni premuto Opzione per la modifica con step", "Hold Option for step editing")), (1, tx("Modifica con step; tieni premuto Opzione per la modifica a mano libera", "Step editing; hold Option for freehand"))]);
    });
    row(ui, lw, tx("Scarto allineamento:", "Snap Offset:"), |ui| {
        pu::stepper(ui, &mut p.snap_offset, -480.0, 480.0, 1.0, 0, 110.0);
        ui.label("Tick");
    });
    row(ui, lw, tx("Durata modifica:", "Ramp Time:"), |ui| {
        pu::stepper(ui, &mut p.auto_edit_ms, 0.0, 2000.0, 10.0, 0, 110.0);
        ui.label("ms");
    });
    row(ui, lw, tx("La modalità Write diventa:", "Write Mode Changes To:"), |ui| {
        pu::popup(ui, "pf_wm", 400.0, &mut p.write_mode_after, &[(0, "Touch"), (1, "Latch"), (2, "Read")]);
    });
    // Due colonne: Volume/Panning/Muto e Mandata/Plugin/Assolo.
    let names = [(0usize, tx("Volume", "Volume")), (3, tx("Mandata", "Send")), (1, tx("Panning", "Pan")), (4, tx("Plugin", "Plug-in")), (2, tx("Muto", "Mute"))];
    for r in 0..3 {
        let label = if r == 0 { tx("Automazione Write per:", "Write Automation For:") } else { "" };
        row(ui, lw, label, |ui| {
            for c in 0..2 {
                let k = r * 2 + c;
                if let Some((i, l)) = names.get(k) {
                    ui.scope(|ui| {
                        ui.set_min_width(86.0);
                        check(ui, &mut p.write_for[*i], *l);
                    });
                } else {
                    // Assolo: Sonora non ha ancora la corsia di automazione dell'assolo.
                    ui.add_enabled_ui(false, |ui| check(ui, &mut false.clone(), tx("Assolo", "Solo"))).response.on_disabled_hover_text(tx("Automazione dell'assolo non ancora disponibile in Sonora", "Solo automation not yet available in Sonora"));
                }
            }
        });
    }
    row(ui, lw, tx("Accesso rapido automazioni:", "Automation Quick Access:"), |ui| {
        if pu::radio(ui, !p.quick_access, tx("Non attivo", "Off")).clicked() {
            p.quick_access = false;
        }
        if pu::radio(ui, p.quick_access, tx("Attivo", "On")).clicked() {
            p.quick_access = true;
        }
    });
    row(ui, lw, "", |ui| {
        ui.add_enabled(p.quick_access, crate::theme::btnw(ui, tx("Apprendi messaggio", "Learn Message")));
        ui.label(tx("Fai clic sul pulsante \"Apprendi messaggio\" per assegnare un nuovo controllo.", "Click “Learn Message” to assign a new control."));
    });
    row(ui, lw, "", |ui| {
        ui.add_enabled(false, crate::theme::btnw(ui, tx("Modifica…", "Edit…")).min_size(egui::vec2(185.0, 18.0)));
    });
}

// ------------------------------------------------------------------ Superfici di controllo

fn control_surfaces(app: &mut SonoraApp, ui: &mut Ui, sub: u8) {
    let c = &mut app.cs;
    match sub {
        0 => {
            let lw = 310.0;
            row(ui, lw, "", |ui| check(ui, &mut c.bypass_in_background, tx("Ignora tutto quando in background", "Bypass all while in background")));
            row(ui, lw, tx("Risoluzione dei controlli relativi:", "Resolution of Relative Controls:"), |ui| pu::slider_step(ui, &mut c.relative_resolution, 128.0, 4096.0, 1.0, 0, 380.0, "", true));
            row(ui, lw, tx("Larghezza di banda MIDI massima:", "Maximum MIDI Bandwidth:"), |ui| pu::slider_step(ui, &mut c.max_bandwidth, 1.0, 100.0, 1.0, 0, 380.0, "%", false));
            row(ui, lw, "", |ui| check(ui, &mut c.touch_selects_track, tx("Toccando il fader, selezioni la traccia", "Touching fader selects track")));
            row(ui, lw, "", |ui| check(ui, &mut c.follows_track_selection, tx("La superficie di controllo segue la selezione della traccia", "Control surface follows track selection")));
            row(ui, lw, "", |ui| check(ui, &mut c.plugin_window_follows, tx("Apri o chiudi la finestra del plugin in seguito a una modifica alla superficie di controllo", "Open or close plug-in window following change to control surface")));
            row(ui, lw, "", |ui| check(ui, &mut c.follows_focused_view, tx("La superficie di controllo segue la vista selezionata", "Control surface follows focused view")));
            row(ui, lw, "", |ui| check(ui, &mut c.jog_depends_on_zoom, tx("La risoluzione della manopola dipende dallo zoom orizzontale", "Jog resolution depends on horizontal zoom")));
            row(ui, lw, "", |ui| check(ui, &mut c.pickup_mode, tx("Modalità Ripresa", "Pickup mode")));
            row(ui, lw, "", |ui| check(ui, &mut c.flash_mute_solo, tx("Fai lampeggiare i pulsanti Muto e Assolo", "Flash Mute and Solo buttons")));
            row(ui, lw, tx("Più controlli per parametro:", "Multiple Controls per Parameter:"), |ui| pu::popup(ui, "pf_cpp", 45.0, &mut c.controls_per_param, &[(1, "1"), (2, "2"), (3, "3"), (4, "4")]));
            row(ui, lw, "", |ui| pu::note(ui, tx("Per etichette e visualizzazioni valori più lunghe", "For longer labels and value displays")));
            row(ui, lw, "", |ui| check(ui, &mut c.only_when_fit, tx("Solo quando tutti i parametri entrano in una pagina", "Only when all parameters fit on one page")));
            row(ui, lw, tx("Mostra unità di misura per:", "Show Value Units For:"), |ui| check(ui, &mut c.units_plugins, tx("Parametri strumento/plugin", "Instrument and plug-in parameters")));
            row(ui, lw, "", |ui| check(ui, &mut c.units_volume, tx("Volume e altri parametri", "Volume and other parameters")));
        }
        1 => {
            let lw = 385.0;
            row(ui, lw, tx("Durante la modifica, mostra i nomi completi di:", "While Editing Show Long Names For:"), |ui| check(ui, &mut c.long_param_name, tx("Nome del parametro", "Parameter name")));
            row(ui, lw, "", |ui| check(ui, &mut c.long_param_value, tx("Valore parametro", "Parameter value")));
            let on = c.long_param_name || c.long_param_value;
            row_dim(ui, lw, tx("Durata visualizzazione:", "Display Duration:"), on, |ui| pu::slider_step(ui, &mut c.display_duration, 0.1, 10.0, 0.1, 1, 340.0, "s", true));
            ui.add_enabled_ui(on, |ui| {
                row(ui, lw, "", |ui| check(ui, &mut c.info_multiple, tx("Mostra informazioni per più parametri", "Show info for multiple parameters")));
                row(ui, lw, "", |ui| check(ui, &mut c.info_select_track, tx("Mostra informazioni quando selezioni le tracce", "Show info when selecting tracks")));
                row(ui, lw, "", |ui| check(ui, &mut c.info_volume, tx("Mostra informazioni durante la modifica del volume", "Show info when editing volume")));
                row(ui, lw, tx("Mostra unità di misura per:", "Show Value Units For:"), |ui| check(ui, &mut c.tag_units_plugins, tx("Parametri strumento/plugin", "Instrument and plug-in parameters")));
                row(ui, lw, "", |ui| check(ui, &mut c.tag_units_volume, tx("Volume e altri parametri", "Volume and other parameters")));
            });
        }
        _ => {
            ui.label(tx("I pulsanti, le manopole e gli altri controlli dei seguenti controller MIDI USB possono essere assegnati automaticamente a Smart Control e ad altre funzioni. Seleziona Automatica per abilitare l'assegnazione automatica per un dispositivo.", "Buttons, knobs and other controls of the following USB MIDI controllers can be assigned automatically to Smart Controls and other functions. Select Auto to enable automatic assignment for a device."));
            ui.add_space(14.0);
            let n = c.controllers.len();
            let text = pu::pal(ui).text;
            let dim = pu::pal(ui).dim;
            pu::table(ui, "pf_ctl", &[(tx("Automatica", "Auto"), 98.0), (tx("Produttore", "Manufacturer"), 305.0), (tx("Nome modello", "Model Name"), 0.0)], n, 10, |ui, i, r| {
                let m = &mut c.controllers[i];
                let mut cu = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(r[0].center(), egui::vec2(16.0, 16.0))));
                check(&mut cu, &mut m.auto, "");
                let col = if m.online { text } else { dim };
                ui.put(r[1].shrink2(egui::vec2(6.0, 0.0)), egui::Label::new(egui::RichText::new(&m.manufacturer).color(col)));
                ui.put(r[2].shrink2(egui::vec2(6.0, 0.0)), egui::Label::new(egui::RichText::new(&m.model).color(col)));
            });
        }
    }
}

// ------------------------------------------------------------------ Vista

fn view(app: &mut SonoraApp, ui: &mut Ui, sub: u8) {
    match sub {
        0 => {
            let lw = 260.0;
            let p = &mut app.prefs;
            row(ui, lw, tx("Aspetto:", "Appearance:"), |ui| pu::popup(ui, "pf_app", 225.0, &mut p.appearance, &[(0, tx("Impostazione di sistema", "System Setting")), (1, tx("Scuro", "Dark")), (2, tx("Chiaro", "Light"))]));
            pu::section(ui, tx("Finestre", "Windows"), true);
            row(ui, lw, "", |ui| check(ui, &mut p.large_menus, tx("Menu delle finestre locali grandi", "Large local window menus")));
            row(ui, lw, "", |ui| check(ui, &mut p.large_inspectors, tx("Inspector grandi", "Large inspectors")));
            row(ui, lw, "", |ui| check(ui, &mut p.wide_playhead, tx("Testina di riproduzione ampia", "Wide playhead")));
            row(ui, lw, "", |ui| check(ui, &mut p.help_tags, tx("Mostra etichette di aiuto", "Show help tags")));
            let on = p.help_tags;
            row_dim(ui, lw, "", on, |ui| check(ui, &mut p.tags_beats_tempo, tx("Mostra battiti e tempo nelle etichette di aiuto", "Show beats and tempo in help tags")));
            row_dim(ui, lw, "", on, |ui| check(ui, &mut p.tags_default_values, tx("Mostra valori di default", "Show default values")));
            row(ui, lw, "", |ui| check(ui, &mut p.animations, tx("Mostra animazioni", "Show animations")));
            pu::section(ui, tx("Schermi", "Displays"), true);
            row(ui, lw, tx("Mostra il Do centrale come:", "Display Middle C As:"), |ui| pu::popup(ui, "pf_mc", 335.0, &mut p.middle_c, &[(0, tx("Do3 (Yamaha)", "C3 (Yamaha)")), (1, tx("Do4 (Roland)", "C4 (Roland)"))]));
            row(ui, lw, tx("Mostra tempo come:", "Display Time As:"), |ui| {
                pu::popup(ui, "pf_tf", 335.0, &mut p.time_format, &[(0, tx("SMPTE/EBU con sottofotogrammi", "SMPTE/EBU with Subframes")), (1, tx("SMPTE/EBU senza sottofotogrammi", "SMPTE/EBU without Subframes")), (2, tx("SMPTE/EBU con spazi", "SMPTE/EBU Spaced")), (3, tx("Ore, minuti, secondi e millisecondi", "Hours, Minutes, Seconds and Milliseconds"))]);
                check(ui, &mut p.zeros_as_spaces, tx("Zeri come spazi", "Zeros as spaces"));
            });
            row(ui, lw, tx("Mostra ritmo come:", "Display Tempo As:"), |ui| pu::popup(ui, "pf_tp", 335.0, &mut p.tempo_format, &[(0, tx("Battiti al minuto (BPM, Maelzel)", "Beats per Minute (BPM, Maelzel)")), (1, tx("Fotogrammi per clic con ottavi (traccia clic)", "Frames per Click with Eighths (Click Track)")), (2, tx("Fotogrammi per clic con decimali", "Frames per Click with Decimals"))]));
            row(ui, lw, tx("Formato orologio:", "Clock Format:"), |ui| pu::popup(ui, "pf_cf", 335.0, &mut p.clock_format, &[(0, "1 1 1 1"), (1, "1 1 1"), (2, "1 1")]));
            row(ui, lw, tx("Visualizza dati MIDI come:", "Display MIDI Data As:"), |ui| pu::popup(ui, "pf_md", 335.0, &mut p.midi_display, &[(0, "MIDI 1.0"), (1, "0.0 - 127.9"), (2, tx("Percentuale", "Percent"))]));
        }
        1 => {
            let lw = 162.0;
            let p = &mut app.prefs;
            row(ui, lw, "", |ui| check(ui, &mut p.scroll_info, tx("Mostra numero di traccia o misura durante lo scorrimento", "Show track or bar number while scrolling")));
            pu::section(ui, tx("Aspetto", "Appearance"), true);
            let auto = [(0u8, tx("Statico", "Static")), (1, tx("Assegnazione automatica — 24 colori", "Auto-assign—24 Colors")), (2, tx("Assegnazione automatica — 96 colori", "Auto-assign—96 Colors"))];
            row(ui, lw, tx("Colore traccia:", "Track Color:"), |ui| pu::popup(ui, "pf_tc", 230.0, &mut p.track_color, &auto));
            row(ui, lw, tx("Colore regioni:", "Region Color:"), |ui| pu::popup(ui, "pf_rc", 230.0, &mut p.region_color, &[(0, tx("Individuale", "Individual")), (1, tx("Come il colore della traccia", "As Track Color"))]));
            row(ui, lw, tx("Colore marcatori:", "Marker Color:"), |ui| pu::popup(ui, "pf_mkc", 230.0, &mut p.marker_color, &auto));
            row(ui, lw, tx("Sfondo:", "Background:"), |ui| pu::popup(ui, "pf_bg", 230.0, &mut p.background, &[(0, tx("Scuro", "Dark")), (1, tx("Chiaro", "Light")), (2, tx("Personalizzato", "Custom"))]));
            if p.background == 2 {
                row(ui, lw, "", |ui| ui.add(egui::Slider::new(&mut p.background_gray, 0.0..=1.0).show_value(false)));
            }
            // «Come il colore della traccia» toglie «Colora automaticamente le take» (progetto).
            if p.region_color == 1 {
                app.project.settings.recording.colorize_takes = false;
            }
            let p = &mut app.prefs;
            pu::section(ui, tx("Griglia", "Grid"), true);
            row(ui, lw, tx("Posizionamento:", "Placement:"), |ui| pu::popup(ui, "pf_gp", 230.0, &mut p.grid_foreground, &[(false, tx("Sfondo", "Background")), (true, tx("Primo piano", "Foreground"))]));
            row(ui, lw, tx("Colore:", "Color:"), |ui| check(ui, &mut p.grid_auto, tx("Automatica", "Automatic")));
            if !p.grid_auto {
                row(ui, lw, tx("Orizzontale:", "Horizontal:"), |ui| {
                    ui.add(egui::Slider::new(&mut p.grid_h, 0.0..=1.0).show_value(false));
                    check(ui, &mut p.grid_h_black, tx("Nero", "Black"));
                });
                row(ui, lw, tx("Verticale:", "Vertical:"), |ui| {
                    ui.add(egui::Slider::new(&mut p.grid_v, 0.0..=1.0).show_value(false));
                    check(ui, &mut p.grid_v_black, tx("Nero", "Black"));
                });
            } else {
                ui.add_space(2.0 * pu::ROW_H);
            }
            pu::section(ui, tx("Regioni", "Regions"), true);
            row(ui, lw, "", |ui| check(ui, &mut p.shaded_loops, tx("Loop ombreggiati", "Shaded loops")));
            row(ui, lw, "", |ui| check(ui, &mut p.sp_plus_button, tx("Mostra il pulsante \"+\" accanto alle regioni Session Player", "Show “+” button next to Session Player regions")));
        }
        2 => {
            let lw = 254.0;
            let p = &mut app.prefs;
            row(ui, lw, "", |ui| check(ui, &mut p.mastering_button, tx("Mostra il pulsante \"Assistente di masterizzazione\" nell'uscita stereo", "Show Mastering Assistant button on Stereo Out")));
            pu::section(ui, tx("Finestra plugin", "Plug-in Window"), true);
            row(ui, lw, "", |ui| check(ui, &mut p.open_plugin_on_insert, tx("Apri finestra del plugin all'inserimento", "Open plug-in window on insertion")));
            row(ui, lw, "", |ui| check(ui, &mut p.recent_plugins, tx("Mostra l'elenco dei plugin recenti nel menu dei plugin", "Show recent plug-in list in plug-in menu")));
            pu::section(ui, tx("Misuratori livello", "Level Meters"), true);
            row(ui, lw, tx("Durata visualizzazione picco:", "Peak Hold Time:"), |ui| pu::popup(ui, "pf_ph", 300.0, &mut p.peak_hold, &[(0, "800 ms"), (1, tx("2 secondi", "2 seconds")), (2, tx("4 secondi", "4 seconds")), (3, tx("Infinito", "Infinite"))]));
            row(ui, lw, tx("Durata ritorno:", "Return Time:"), |ui| {
                let o: Vec<(u8, &str)> = crate::prefs::RETURN_TIMES.iter().enumerate().map(|(i, r)| (i as u8, tx(r.1, r.2))).collect();
                pu::popup(ui, "pf_rt", 300.0, &mut p.return_time, &o);
            });
            let mut order = app.surpan.prefs.meter_order;
            row(ui, lw, tx("Ordine canali:", "Channel Order:"), |ui| {
                let names: Vec<(engine::surround::MeterOrder, String)> = engine::surround::MeterOrder::ALL.iter().map(|o| (*o, meter_order_label(*o))).collect();
                let opts: Vec<(engine::surround::MeterOrder, &str)> = names.iter().map(|(a, b)| (*a, b.as_str())).collect();
                pu::popup(ui, "pf_mo", 300.0, &mut order, &opts);
            });
            if order != app.surpan.prefs.meter_order {
                app.surpan.prefs.meter_order = order;
                app.surpan.save();
            }
        }
        _ => {
            pu::section(ui, tx("Piano roll", "Piano Roll"), false);
            check(ui, &mut app.prefs.pr_bright, tx("Sfondo chiaro", "Bright background"));
        }
    }
}

/// Nome dell'ordine dei canali con l'elenco degli altoparlanti (come in Logic).
fn meter_order_label(o: engine::surround::MeterOrder) -> String {
    use engine::surround::MeterOrder as M;
    let list = match o {
        M::Clockwise => "Ls L C R Rs LFE",
        _ => "",
    };
    if list.is_empty() { o.name().to_string() } else { format!("{} ({list})", o.name()) }
}

fn my_info(p: &mut Prefs, ui: &mut Ui) {
    ui.label(tx("Sonora utilizzerà queste informazioni per identificare i tuoi brani quando li condividi.", "Sonora uses this information to identify your songs when you share them."));
    let lw = 105.0;
    for (l, v) in [(tx("Compositore:", "Composer Name:"), &mut p.composer), (tx("Nome artista:", "Artist Name:"), &mut p.artist), (tx("Album:", "Album Name:"), &mut p.album), (tx("Playlist:", "Playlist:"), &mut p.playlist)] {
        row(ui, lw, l, |ui| ui.add(egui::TextEdit::singleline(v).desired_width(ui.available_width())));
    }
}
