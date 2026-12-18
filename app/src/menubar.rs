//! Barra dei menu principale come in Logic Pro 12.3 (audit ax/menu/menubar_IT_*.json, condizione
//! per condizione): Sonora · File · Modifica · Traccia · Navigazione · Registra · Mix · Vista ·
//! Finestra · 1 (insiemi di schermate) · Aiuto.
//!
//! Le voci sono scritte con `Mb` (menumodel.rs): lo stesso codice disegna il menu e, nei test,
//! ne registra l'albero per confrontarlo con il JSON dell'audit. Lo stato attivo/disattivo segue
//! la condizione (area in primo piano, selezione) come nei dump di Logic.
//!
//! Voci di Logic non replicate (sistema macOS o servizi Apple): Scopri di più su Apple Creator
//! Studio…, Informazioni su Logic Remote…, Libreria suoni… (contenuti Apple), Invia feedback su
//! Logic Pro, Servizi, Nascondi Logic Pro, Nascondi altre, Mostra tutti; Condividi ▸ Brano su
//! iTunes…, Brano su Memo vocali…, AirDrop…, Mail…, Progetto in GarageBand per iOS…; Finestra ▸
//! Riempi, Al centro, Sposta e ridimensiona, Allarga a tutto schermo, Rimuovi finestra dal gruppo,
//! Scorri tra le finestre, Porta tutto in primo piano, Porta in primo piano; Aiuto ▸ Strumenti /
//! Effetti / Supporto per le superfici di controllo di Logic Pro, Novità, Note sulla versione,
//! Supporto, Logic Pro sul web, Discussioni, Crea profilo per l’assistenza… (pagine Apple).
//! L'elenco è anche in `EXCLUDED`, usato dal test.

use eframe::egui::{self, RichText};
use engine::lang::tx;
use engine::InstrumentKind;

use crate::app::{BottomTab, SonoraApp};
use crate::keys::Action as A;
use crate::menumodel::Mb;
use crate::theme;

/// Area con il fuoco della tastiera: cambia il menu Modifica e lo stato di molte voci (come in Logic).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    Tracks,
    Mixer,
    PianoRoll,
    Score,
    StepSeq,
    SessionPlayer,
    LiveLoops,
}

/// Voci di Logic escluse (percorso «Menu > Voce», titoli di Logic).
pub const EXCLUDED: &[&str] = &[
    "Logic Pro > Scopri di più su Apple Creator Studio…",
    "Logic Pro > Informazioni su Logic Remote…",
    "Logic Pro > Libreria suoni…",
    "Logic Pro > Invia feedback su Logic Pro",
    "Logic Pro > Servizi",
    "Logic Pro > Nascondi Logic Pro",
    "Logic Pro > Nascondi altre",
    "Logic Pro > Mostra tutti",
    "File > Condividi > Brano su iTunes…",
    "File > Condividi > Brano su Musica…",
    "File > Condividi > Brano su Memo vocali…",
    "File > Condividi > AirDrop…",
    "File > Condividi > Mail…",
    "File > Condividi > Progetto in GarageBand per iOS…",
    "Finestra > Riempi",
    "Finestra > Al centro",
    "Finestra > Sposta e ridimensiona",
    "Finestra > Allarga a tutto schermo",
    "Finestra > Rimuovi finestra dal gruppo",
    "Finestra > Scorri tra le finestre",
    "Finestra > Porta tutto in primo piano",
    "Finestra > Porta in primo piano",
    "Aiuto > Strumenti di Logic Pro",
    "Aiuto > Effetti di Logic Pro",
    "Aiuto > Supporto per le superfici di controllo di Logic Pro",
    "Aiuto > Novità di Logic Pro",
    "Aiuto > Note sulla versione",
    "Aiuto > Supporto di Logic Pro",
    "Aiuto > Logic Pro sul web",
    "Aiuto > Discussioni su Logic Pro",
    "Aiuto > Crea profilo per l’assistenza…",
];

impl SonoraApp {
    /// Area in primo piano per i menu (piano roll, partitura, step sequencer e Session Player
    /// secondo la scheda dell'editor).
    pub fn menu_focus(&self) -> Focus {
        match self.kfocus {
            "mixer" | "mixer_win" => Focus::Mixer,
            "live_loops" if self.show_live_loops => Focus::LiveLoops,
            "piano" if self.bottom == Some(BottomTab::PianoRoll) || self.detached_piano => match self.pr_editor_tab {
                1 if self.selected_region_ref().is_some_and(|r| r.pattern.is_some()) => Focus::StepSeq,
                2 => Focus::SessionPlayer,
                3 => Focus::Score,
                _ => Focus::PianoRoll,
            },
            _ => Focus::Tracks,
        }
    }
}

fn has_region(app: &SonoraApp) -> bool {
    !app.selected_region_ids().is_empty()
}

fn sel_track_audio(app: &SonoraApp) -> bool {
    app.selected_track.and_then(|t| app.project.track(t)).is_none_or(|t| matches!(t.instrument, engine::Instrument::Audio(_)))
}

fn has_midi_tracks(app: &SonoraApp) -> bool {
    app.project.tracks.iter().any(|t| !matches!(t.instrument, engine::Instrument::Audio(_) | engine::Instrument::Aux) && !t.channel_only)
}

fn any_region(app: &SonoraApp) -> bool {
    app.project.tracks.iter().any(|t| !t.regions.is_empty())
}

pub fn menu_bar(app: &mut SonoraApp, ui: &mut egui::Ui) {
    egui::MenuBar::new().ui(ui, |ui| {
        // Titoli attaccati: la distanza la danno solo i 10 pt di margine per lato (macOS).
        ui.spacing_mut().item_spacing.x = 0.0;
        let mut m = Mb::bar(ui);
        build(app, &mut m);
    });
}

/// Albero della barra dei menu senza interfaccia (test di parità).
pub fn describe(app: &mut SonoraApp) -> Vec<crate::menumodel::Node> {
    let mut m = Mb::rec();
    build(app, &mut m);
    m.rec
}

fn build(app: &mut SonoraApp, m: &mut Mb) {
    let f = app.menu_focus();
    m.sub(true, "Sonora", |m| app_menu(app, m));
    m.sub(true, tx("File", "File"), |m| file_menu(app, m, f));
    m.sub(true, tx("Modifica", "Edit"), |m| match f {
        Focus::Mixer => edit_mixer(app, m),
        Focus::PianoRoll => edit_piano(app, m),
        // Logic 13 (menubar_IT_partitura_focus_editor letto a menu aperti): con la Partitura davanti
        // il menu Modifica è quello locale della Partitura.
        Focus::Score => crate::scoremenus::edit_mb(app, m),
        Focus::StepSeq => edit_minimal(app, m, false),
        Focus::SessionPlayer => edit_minimal(app, m, true),
        Focus::Tracks | Focus::LiveLoops => edit_tracks(app, m, f),
    });
    m.sub(true, tx("Traccia", "Track"), |m| track_menu(app, m, f));
    m.sub(true, tx("Navigazione", "Navigate"), |m| navigate_menu(app, m, f));
    m.sub(true, tx("Registra", "Record"), |m| record_menu(app, m));
    m.sub(true, tx("Mix", "Mix"), |m| mix_menu(app, m, f));
    m.sub(true, tx("Vista", "View"), |m| view_menu(app, m, f));
    m.sub(true, tx("Finestra", "Window"), |m| window_menu(app, m, f));
    let cur = app.screensets.current.max(1);
    m.sub(true, &format!("{cur}"), |m| screenset_menu(app, m));
    m.sub(true, tx("Aiuto", "Help"), |m| help_menu(app, m));
}

// ------------------------------------------------------------------ Sonora

fn app_menu(app: &mut SonoraApp, m: &mut Mb) {
    if m.item(true, tx("Informazioni su Sonora", "About Sonora"), "") {
        app.splash_about = true;
    }
    m.sep();
    m.sub(true, tx("Impostazioni", "Settings"), |m| {
        if m.cmd(app, true, tx("Generali…", "General…"), A::Settings) {
            app.win.general = true;
        }
        if m.item(true, tx("Audio…", "Audio…"), "") {
            app.show_audio_settings = true;
        }
        if m.item(true, tx("Registrazione…", "Recording…"), "") {
            app.show_rec_settings = true;
        }
        if m.item(true, tx("MIDI…", "MIDI…"), "") {
            app.show_midi_settings = true;
        }
        if m.item(true, tx("Partitura…", "Score…"), "") {
            app.prefswin.open_at(crate::prefswin::Tab::Score, 0);
        }
        if m.item(true, tx("Filmato…", "Movie…"), "") {
            app.movie.settings_open = true;
        }
        // ⌥A compare solo con mixer o partitura davanti (nell'area tracce ⌥A non è di questa voce).
        let f = app.menu_focus();
        let sc = if matches!(f, Focus::Mixer) { app.keys.text(A::OpenAutomationSettings) } else { String::new() };
        if m.item(true, tx("Automazione…", "Automation…"), &sc) {
            app.prefswin.open_at(crate::prefswin::Tab::Automation, 0);
        }
        if m.item(true, tx("Superfici di controllo…", "Control Surfaces…"), "") {
            app.prefswin.open_at(crate::prefswin::Tab::ControlSurfaces, 0);
        }
        if m.item(true, tx("Vista…", "View…"), "") {
            app.prefswin.open_at(crate::prefswin::Tab::View, 0);
        }
        if m.item(true, tx("Informazioni personali…", "My Info…"), "") {
            app.prefswin.open_at(crate::prefswin::Tab::MyInfo, 0);
        }
        m.sep();
        if m.item(true, tx("Ripristina tutte le impostazioni, eccetto le assegnazioni dei comandi da tastiera…", "Reset All Settings Except Key Command Assignments…"), "") {
            app.reset_settings_confirm();
        }
        m.sep();
        if m.item(true, tx("Gestore plugin…", "Plug-in Manager…"), "") {
            app.show_plugin_manager = true;
        }
        if m.item(true, tx("Libreria griglie di accordi…", "Chord Grid Library…"), "") {
            app.show_chord_grid_lib = true;
        }
    });
    m.sub(true, tx("Superfici di controllo", "Control Surfaces"), |m| crate::ctlsurf::menu(app, m));
    // Logic: attivo solo nella condizione base (dump senza le voci); qui sempre attivo.
    m.sub(true, tx("Comandi da tastiera", "Key Commands"), |m| {
        if m.cmd(app, true, tx("Modifica assegnazioni…", "Edit Assignments…"), A::KeyCommands) {
            app.keys.open = true;
        }
        m.sub(true, tx("Preset", "Presets"), |m| m.custom(|ui| crate::keywin::presets_menu(app, ui)));
    });
    m.sep();
    if m.cmd(app, true, tx("Esci da Sonora", "Quit Sonora"), A::Quit) {
        m.ctx().send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
    }
}

// ------------------------------------------------------------------ File

fn file_menu(app: &mut SonoraApp, m: &mut Mb, f: Focus) {
    // Dump 12.3 (menu chiusi) dello Step sequencer: voci del documento disattivate; nella 13 con la
    // Partitura davanti sono attive.
    let doc = !matches!(f, Focus::StepSeq);
    if m.cmd(app, true, tx("Nuovo", "New"), A::NewEmptyProject) {
        app.file_new_empty();
    }
    if m.cmd(app, true, tx("Nuovo da modello…", "New from Template…"), A::New) {
        app.open_chooser();
    }
    if m.cmd(app, true, tx("Apri…", "Open…"), A::Open) {
        app.file_open();
    }
    crate::projmgmt::recent_menu(app, m);
    m.sep();
    if m.cmd(app, doc, tx("Chiudi", "Close"), A::CloseWindow) {
        let ctx = m.ctx();
        app.run_action(&ctx, A::CloseWindow);
    }
    if m.cmd(app, true, tx("Chiudi progetto", "Close Project"), A::CloseProject) {
        app.close_project();
    }
    if m.cmd(app, doc, tx("Salva", "Save"), A::Save) {
        app.file_save(false);
    }
    if m.cmd(app, doc, tx("Salva come…", "Save As…"), A::SaveAs) {
        app.file_save(true);
    }
    if m.item(doc, tx("Salva una copia come…", "Save A Copy As…"), "") {
        app.save_copy_as();
    }
    if m.cmd(app, true, tx("Salva come modello…", "Save as Template…"), A::SaveTemplate) {
        app.save_as_template_dialog();
    }
    crate::projmgmt::project_menus(app, m);
    m.sep();
    let score = f == Focus::Score;
    if m.item(score, tx("Formato di stampa…", "Page Setup…"), "") {
        app.show_score_settings = true;
    }
    if m.cmd(app, score, tx("Stampa", "Print"), A::Print) {
        app.show_print = true;
    }
    m.sep();
    m.sub(true, tx("Filmato", "Movie"), |m| {
        m.sep();
        if m.cmd(app, true, tx("Apri filmato…", "Open Movie…"), A::OpenMovie) {
            crate::movie::open_movie(app);
        }
        let loaded = app.project.movie.loaded();
        if m.cmd(app, loaded, tx("Rimuovi filmato", "Remove Movie"), A::RemoveMovie) {
            crate::movie::remove_movie(app);
        }
        m.sep();
        if m.item(loaded && app.path.is_some(), tx("Mostra in Esplora file", "Show in File Explorer"), "") {
            crate::projmgmt::reveal_in_explorer(app.project.movie.path.as_deref().map(std::path::Path::new));
        }
        if m.item(loaded, tx("Sposta file di filmato fuori dal progetto…", "Move Movie File Out of Project…"), "") {
            move_movie_out(app);
        }
        m.sep();
        crate::movieaudio::file_menu_items(app, m);
    });
    m.sep();
    m.sub(true, tx("Importa", "Import"), |m| {
        if m.item(true, tx("Progetti di Logic…", "Logic Projects…"), "") {
            app.import_logic_project();
        }
        if m.item(true, tx("Griglia Live Loops…", "Live Loops Grid…"), "") {
            app.import_live_loops_grid();
        }
        if m.cmd(app, sel_track_audio(app) && !matches!(f, Focus::Score | Focus::StepSeq | Focus::PianoRoll), tx("File audio…", "Audio File…"), A::ImportAudio) {
            app.import_audio_dialog();
        }
        if m.item(true, tx("File MIDI…", "MIDI File…"), "") {
            if let Some(p) = crate::ctlsurf::file_dialog().add_filter("MIDI", &["mid", "midi"]).pick_file() {
                app.import_midi_file(&p);
            }
        }
        if m.item(true, tx("MusicXML…", "MusicXML…"), "") {
            app.show_import_musicxml = true;
        }
        m.sep();
        if m.item(true, tx("XML di Final Cut Pro…", "Final Cut Pro XML…"), "") {
            if let Some(p) = crate::ctlsurf::file_dialog().add_filter("Final Cut Pro XML", &["fcpxml", "xml", "fcpxmld"]).pick_file() {
                app.import_path(&p);
            }
        }
        if m.item(true, tx("AAF…", "AAF…"), "") {
            if let Some(p) = crate::ctlsurf::file_dialog().add_filter("AAF", &["aaf"]).pick_file() {
                app.import_path(&p);
            }
        }
        if m.item(true, tx("Crea progetto da ADM BWF…", "Create Project from ADM BWF…"), "") {
            app.create_project_from_adm();
        }
        if m.cmd(app, true, tx("Altro…", "Other…"), A::Import) {
            app.import_other();
        }
    });
    m.sub(true, tx("Esporta", "Export"), |m| {
        let rsel = has_region(app);
        // Logic 13: «Aggiungi al browser…» (Browser unico), attiva anche senza selezione.
        if m.cmd(app, f != Focus::Score, tx("Aggiungi al browser…", "Add to Browser…"), A::AddToLoopLibrary) {
            app.add_to_loop_library_dialog();
        }
        // Logic 13: con regioni selezionate il titolo dice quante («1 regione come file audio…»).
        let nreg = if rsel { app.selected_region_ids().len() } else { 0 };
        let reg_l = match nreg {
            0 => tx("Regioni come file audio…", "Regions as Audio Files…").to_string(),
            1 => tx("1 regione come file audio…", "1 Region as Audio File…").to_string(),
            n => engine::tf!("{} regioni come file audio…", "{} Regions as Audio Files…", n),
        };
        if m.cmd(app, rsel, &reg_l, A::ExportRegions) {
            app.open_bounce_dialog(crate::bounce::BounceKind::ExportRegions);
        }
        let audio_sel = app.selected_region_ids().iter().any(|&r| app.region_ref(r).is_some_and(|g| g.audio.is_some()));
        if m.item(audio_sel, tx("File audio come…", "Audio Files As…"), "") {
            app.export_audio_files_as();
        }
        m.sep();
        if m.item(rsel, tx("Selezione come file audio…", "Selection as Audio File…"), "") {
            app.open_bounce_dialog(crate::bounce::BounceKind::ExportRegions);
        }
        if m.cmd(app, rsel, tx("Selezione come file MIDI…", "Selection as MIDI File…"), A::ExportMidi) {
            app.export_midi_file();
        }
        // MainStage (app di Apple per il live) non esiste su Windows: voci presenti ma disattivate.
        m.item(false, tx("Tracce selezionate come patch di MainStage…", "Selected Tracks as MainStage Patch…"), "");
        m.item(false, tx("Tracce selezionate come set di MainStage…", "Selected Tracks as MainStage Set…"), "");
        m.sep();
        // Logic 13: il testo dice quante tracce sono selezionate («1 traccia come file audio…»).
        let nt = app.track_sel.len().max(usize::from(app.selected_track.is_some()));
        let tl = if nt == 1 { tx("1 traccia come file audio…", "1 Track as Audio File…").to_string() } else { engine::tf!("{} tracce come file audio…", "{} Tracks as Audio Files…", nt) };
        if m.cmd(app, true, &tl, A::ExportTrack) {
            app.open_bounce_dialog(crate::bounce::BounceKind::ExportTracks);
        }
        if m.cmd(app, true, tx("Tutte le tracce come file audio…", "All Tracks as Audio Files…"), A::ExportAllTracks) {
            app.open_bounce_dialog(crate::bounce::BounceKind::ExportAllTracks);
        }
        if m.item(has_midi_tracks(app), tx("Tutte le tracce MIDI come file MIDI…", "All MIDI Tracks as MIDI File…"), "") {
            app.export_all_midi_file();
        }
        m.sep();
        if m.item(true, tx("Progetto come file AAF…", "Project as AAF File…"), "") {
            app.open_aaf_export();
        }
        if m.item(true, tx("Progetto in XML di Final Cut Pro…", "Project to Final Cut Pro XML…"), "") {
            app.show_export_fcpxml = true;
        }
        if m.item(app.project.surround.atmos(), tx("Progetto come audio spaziale…", "Project as Spatial Audio…"), "") {
            app.open_spatial_export();
        }
        if m.item(score, tx("Partitura come MusicXML…", "Score as MusicXML…"), "") {
            app.show_musicxml_export = true;
        }
    });
    m.sub(true, tx("Esegui il bounce", "Bounce"), |m| {
        if m.cmd(app, has_region(app), tx("Regioni in posizione…", "Regions in Place…"), A::BounceInPlace) {
            app.open_bounce_dialog(crate::bounce::BounceKind::RegionsInPlace);
        }
        // Logic 13: singolare con una sola traccia nel progetto.
        let nt = app.project.tracks.len();
        if m.cmd(app, true, if nt <= 1 { tx("Traccia in posizione…", "Track in Place…") } else { tx("Tracce in posizione…", "Tracks in Place…") }, A::BounceTracksInPlace) {
            app.open_bounce_dialog(crate::bounce::BounceKind::TrackInPlace);
        }
        if m.cmd(app, true, tx("E sostituisci tutte le tracce…", "And Replace All Tracks…"), A::BounceAllInPlace) {
            crate::msgbox::yes_no(app, tx("Vuoi salvare il progetto prima?", "Do you want to save the project first?"), |a, save| {
                if save {
                    a.file_save(false);
                }
                a.open_bounce_dialog(crate::bounce::BounceKind::AllInPlace);
            });
        }
        m.sep();
        if m.cmd(app, true, tx("Progetto o sezione…", "Project or Section…"), A::Export) {
            app.open_bounce_dialog(crate::bounce::BounceKind::Project);
        }
    });
    // Condividi: in Logic solo servizi Apple (iTunes, Memo vocali, AirDrop, Mail, GarageBand per
    // iOS), quindi in Sonora il menu non c'è.
}

// ------------------------------------------------------------------ Modifica

/// Nome del passo di annullamento (come in Logic: «Annulla Crea nuove tracce»), ricavato dal
/// confronto fra due stati del progetto.
pub fn step_name(before: &engine::Project, after: &engine::Project) -> Option<&'static str> {
    let notes = |p: &engine::Project| p.tracks.iter().flat_map(|t| t.regions.iter()).map(|r| r.notes.len()).sum::<usize>();
    let regions = |p: &engine::Project| p.tracks.iter().map(|t| t.regions.len()).sum::<usize>();
    let pattern_regions = |p: &engine::Project| p.tracks.iter().flat_map(|t| t.regions.iter()).filter(|r| r.pattern.is_some()).count();
    if after.tracks.len() > before.tracks.len() {
        Some(tx("Crea nuove tracce", "Create New Tracks"))
    } else if after.tracks.len() < before.tracks.len() {
        Some(tx("Elimina tracce", "Delete Tracks"))
    } else if before.live_grid.scenes.is_empty() && !after.live_grid.scenes.is_empty() {
        Some(tx("Crea griglia Live Loops", "Create Live Loops Grid"))
    } else if pattern_regions(after) > pattern_regions(before) {
        Some(tx("Regione motivo creata", "Create Pattern Region"))
    } else if notes(after) > notes(before) || regions(after) > regions(before) {
        Some(tx("Inserisci", "Insert"))
    } else {
        None
    }
}

pub(crate) fn undo_items(app: &mut SonoraApp, m: &mut Mb, named: bool) {
    let u = if !app.can_undo() {
        tx("Impossibile annullare", "Can’t Undo").to_string()
    } else {
        match app.undo.last().and_then(|b| step_name(b, &app.project)).filter(|_| named) {
            Some(n) => engine::tf!("Annulla {}", "Undo {}", n),
            None => tx("Annulla", "Undo").to_string(),
        }
    };
    let r = if !app.can_redo() {
        if named { tx("Impossibile ripristinare", "Can’t Redo").to_string() } else { tx("Ripristina", "Redo").to_string() }
    } else {
        match app.redo.last().and_then(|n| step_name(&app.project, n)).filter(|_| named) {
            Some(n) => engine::tf!("Ripristina {}", "Redo {}", n),
            None => tx("Ripristina", "Redo").to_string(),
        }
    };
    if m.cmd(app, app.can_undo(), &u, A::Undo) {
        app.undo();
    }
    if m.cmd(app, app.can_redo(), &r, A::Redo) {
        app.redo();
    }
    if m.cmd(app, true, tx("Cronologia annullamenti…", "Undo History…"), A::UndoHistory) {
        app.win.undo_history = true;
    }
    if m.item(app.can_undo() || app.can_redo(), tx("Elimina cronologia annullamenti", "Delete Undo History"), "") {
        app.undo.clear();
        app.redo.clear();
    }
}

/// Modifica con il fuoco su area tracce (o Live Loops).
thread_local! {
    /// Vero mentre si costruisce il menu locale Modifica della griglia Live Loops
    /// (locale_IT_liveloops_Modifica.json): stesse voci del menu Modifica della barra con i nomi
    /// riferiti alle celle.
    static LL_LOCAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Menu locale Modifica con la griglia Live Loops in primo piano.
pub fn edit_live_loops_local(app: &mut SonoraApp, m: &mut Mb) {
    LL_LOCAL.with(|c| c.set(true));
    edit_tracks(app, m, Focus::LiveLoops);
    LL_LOCAL.with(|c| c.set(false));
}

/// Vero nel menu locale Modifica della griglia Live Loops.
pub fn ll_local() -> bool {
    LL_LOCAL.with(|c| c.get())
}

fn edit_tracks(app: &mut SonoraApp, m: &mut Mb, f: Focus) {
    let has = has_region(app);
    let loc = ll_local();
    let clip = app.clipboard.is_some();
    let ll = f == Focus::LiveLoops;
    undo_items(app, m, true);
    m.sep();
    m.run(app, !ll, tx("Taglia", "Cut"), A::Cut);
    m.run(app, !ll, tx("Copia", "Copy"), A::Copy);
    let _ = clip;
    m.run(app, !ll, tx("Incolla", "Paste"), A::Paste);
    m.run(app, true, tx("Incolla e sostituisci", "Paste Replace"), A::PasteReplace);
    m.run(app, true, tx("Incolla in posizione originale", "Paste at Original Position"), A::PasteOriginal);
    // Elimina: tasto Canc/Backspace, che Logic non mostra nel menu.
    if m.item(true, tx("Elimina", "Delete"), "") {
        app.run_action(&m.ctx(), A::Delete);
    }
    m.run(app, has || ll, tx("Elimina e sposta", "Delete and Move"), A::DeleteAndMove);
    // Logic 13: il testo cambia con la selezione (manuale 13 p. 695): regioni selezionate →
    // «Copia selezione regione…», ciclo acceso senza selezione → «Copia ciclo…».
    let cyc = app.project.loop_enabled && !has;
    // Logic 13 (dump liveloops_cella_vuota_selezionata e locale_IT_liveloops_Modifica, ciclo acceso):
    // anche con il fuoco su Live Loops il titolo segue regioni selezionate / ciclo.
    let l = if has { tx("Copia selezione regione in scena Live Loops", "Copy Region Selection to Live Loops Scene") } else if cyc { tx("Copia ciclo in scena Live Loops", "Copy Cycle to Live Loops Scene") } else { tx("Copia in scena Live Loops", "Copy to Live Loops Scene") };
    if m.cmd(app, crate::llops::copy_source(app) != crate::llops::CopySource::None && !ll, l, A::CopyToLiveLoopsScene) {
        crate::llops::copy_to_scene(app);
    }
    m.sub(true, tx("Seleziona", "Select"), |m| select_regions_menu(app, m, loc || ll));
    m.sub(true, tx("Seleziona tracce", "Select Tracks"), |m| select_tracks_menu(app, m));
    m.sep();
    let fl = if app.show_flex { tx("Nascondi Flex Pitch/Time", "Hide Flex Pitch/Time") } else { tx("Mostra Flex Pitch/Time", "Show Flex Pitch/Time") };
    if m.cmd(app, true, fl, A::ShowFlex) {
        app.show_flex = !app.show_flex;
    }
    m.sep();
    // Con la griglia Live Loops davanti Ripeti e Lunghezza agiscono sulle celle selezionate.
    let cells = ll && !app.ll_multi.is_empty();
    // Logic 13: i sottomenu che agiscono sulle regioni sono disattivati senza selezione; nel menu
    // locale della griglia sono attivi, nella barra dei menu con il fuoco su Live Loops e una cella
    // vuota no (dump liveloops_cella_vuota_selezionata).
    let any = has || loc;
    m.sub(has || cells, tx("Ripeti", "Repeat"), |m| {
        m.run(app, has || cells, tx("Una volta", "Once"), A::Duplicate);
        m.run(app, has && !ll, tx("Multipli…", "Multiple…"), A::RepeatMultiple);
    });
    m.sub(has || cells, tx("Lunghezza", "Length"), |m| {
        m.run(app, has || cells, tx("Raddoppia", "Double"), A::LengthDouble);
        m.run(app, has || cells, tx("Dimezza", "Halve"), A::LengthHalve);
        m.run(app, has || cells, tx("Modifica…", "Change…"), A::LengthChange);
    });
    m.sub(true, tx("Suddividi", "Split"), |m| {
        m.run(app, true, tx("Regioni alla testina di riproduzione", "Regions at Playhead"), A::SplitAtPlayhead);
        m.run(app, true, tx("Regioni in corrispondenza dei localizzatori", "Regions at Locators"), A::SplitByLocators);
    });
    m.sub(any, tx("Esegui bounce o unisci", "Bounce or Join"), |m| {
        if loc {
            // Griglia Live Loops: il bounce agisce sulle celle e mostra ⌃B; Unisci riempie la cella.
            let full: Vec<(usize, u64)> = app.ll_multi.iter().copied().filter(|&(s, t)| app.project.live_grid.scenes.get(s).and_then(|x| x.cells.get(&t)).is_some_and(|c| c.content.is_some())).collect();
            if m.cmd(app, !full.is_empty(), tx("Esegui bounce delle regioni in posizione…", "Bounce Regions in Place…"), A::BounceInPlace) {
                crate::liveloops::bounce_cells(app, &full);
            }
            let midi = full.iter().any(|&(s, t)| app.project.live_grid.scenes[s].cells[&t].content.as_ref().is_some_and(|r| r.audio.is_none()));
            if m.cmd(app, midi, tx("Unisci regioni e riempi cella", "Join Regions and Fill Cell"), A::Join) {
                crate::liveloops::join_fill(app, &full);
            }
        } else {
            if m.item(has && !ll, tx("Esegui bounce delle regioni in posizione…", "Bounce Regions in Place…"), "") {
                app.run_action(&m.ctx(), A::BounceInPlace);
            }
            let many = app.selected_region_ids().len() > 1;
            // Logic 13: con il fuoco su Live Loops la voce è quella della griglia.
            m.run(app, many, if ll { tx("Unisci regioni e riempi cella", "Join Regions and Fill Cell") } else { tx("Unisci", "Join") }, A::Join);
        }
        let many = app.selected_region_ids().len() > 1;
        m.run(app, many, tx("Unisci per tracce", "Join per Tracks"), A::JoinPerTrack);
    });
    m.sub(true, tx("Sposta", "Move"), |m| move_regions_menu(app, m, ll));
    m.sub(!ll, tx("Taglia", "Trim"), |m| crate::arrmenus::trim_items(app, m));
    // Logic 13: con una cella vuota selezionata «Alla cella Session Player» è attiva, quindi anche il sottomenu.
    m.sub(any || ll, tx("Converti", "Convert"), |m| crate::arrmenus::convert_items(app, m, ll));
    m.sub(any, tx("Allungamento tempo", "Time Stretch"), |m| crate::arrmenus::stretch_items(app, m, ll));
    m.sep();
    let midi = crate::arrmenus::sel_midi(app);
    let sp = crate::arrmenus::sel_session_player(app);
    if m.item(midi && !ll && !sp, tx("Copia eventi MIDI…", "Copy MIDI Events…"), "") {
        crate::copymidi::open(app);
    }
    m.sub(true, tx("Elimina eventi MIDI", "Delete MIDI Events"), |m| crate::arrmenus::delete_midi_items(app, m, !ll));
    // Logic 13: disattivato con la sola regione Session Player selezionata (dump 3tracce).
    let plain_midi = loc || app.selected_region_ids().iter().filter_map(|&id| app.region_ref(id)).any(|r| r.audio.is_none() && r.session_player.is_none());
    m.sub(any && plain_midi, tx("Separa eventi MIDI", "Separate MIDI Events"), |m| crate::arrmenus::separate_midi_items(app, m, !ll));
    m.sep();
    m.sub(true, tx("Taglia/Inserisci tempo", "Cut/Insert Time"), |m| crate::arrmenus::cut_insert_time_items(app, m));
    m.sep();
    m.sub(true, tx("Ritmo", "Tempo"), |m| crate::arrmenus::tempo_items(app, m, ll));
    m.sep();
    if m.cmd(app, false, tx("Apri in editor campioni esterno", "Open in External Sample Editor"), A::OpenExternalEditor) {
        app.run_action(&m.ctx(), A::OpenExternalEditor);
    }
    let audio = crate::arrmenus::sel_audio(app);
    if m.item((midi && !sp) || audio || ll, tx("Apri editor “Ritmo smart”", "Open Smart Tempo Editor"), "") {
        app.show_smart_tempo = true;
    }
}

/// `cells`: menu locale della griglia o (Logic 13) barra dei menu con il fuoco su Live Loops: le voci
/// parlano di celle (dump 13 liveloops_cella_vuota_selezionata).
fn select_regions_menu(app: &mut SonoraApp, m: &mut Mb, cells: bool) {
    let has = has_region(app);
    m.run(app, true, tx("Tutto", "All"), A::SelectAll);
    m.run(app, true, tx("Tutti gli elementi successivi", "All Following"), A::SelectAllFollowing);
    m.run(app, true, tx("Tutti gli elementi successivi della stessa traccia", "All Following of Same Track"), A::SelectAllFollowingSameTrack);
    m.run(app, true, tx("Tutto all’interno dei localizzatori", "All Inside Locators"), A::SelectInsideLocators);
    m.sep();
    m.run(app, true, if cells { tx("Celle mute", "Muted Cells") } else { tx("Regioni mute", "Muted Regions") }, A::SelectMuted);
    let overl = crate::arrmenus::any_overlap(app);
    m.run(app, overl, tx("Regioni sovrapposte", "Overlapped Regions"), A::SelectOverlapped);
    m.run(app, true, if cells { tx("Celle dello stesso colore", "Same-Colored Cells") } else { tx("Regioni dello stesso colore", "Same-Colored Regions") }, A::SelectSameColored);
    m.sep();
    m.run(app, true, if cells { tx("Celle vuote", "Empty Cells") } else { tx("Regioni vuote", "Empty Regions") }, A::SelectEmptyRegions);
    if m.item(true, tx("Regioni agganciate al timecode SMPTE", "SMPTE-Locked Regions"), "") {
        crate::arrmenus::select_smpte_locked(app);
    }
    m.run(app, has, tx("Regioni simili", "Similar Regions"), A::SelectSimilar);
    m.run(app, has, tx("Regioni uguali", "Equal Regions"), A::SelectEqual);
    m.sep();
    m.run(app, true, if cells { tx("Cella successiva", "Next Cell") } else { tx("Regione successiva", "Next Region") }, A::NextRegion);
    m.run(app, true, if cells { tx("Cella precedente", "Previous Cell") } else { tx("Regione precedente", "Previous Region") }, A::PrevRegion);
    m.sep();
    m.run(app, true, tx("Deseleziona tutto", "Deselect All"), A::DeselectAll);
    let gsel = app.selected_marker.is_some() || !app.selected_chords.is_empty() || app.selected_chord.is_some() || app.selected_section.is_some();
    if m.item(gsel, tx("Deseleziona tracce globali", "Deselect Global Tracks"), "") {
        app.selected_marker = None;
        app.selected_chords.clear();
        app.selected_chord = None;
    }
    if m.item(true, tx("Deseleziona fuori dai localizzatori", "Deselect Outside Locators"), "") {
        crate::arrmenus::deselect_outside_locators(app);
    }
    m.run(app, true, tx("Inverti selezione", "Invert Selection"), A::InvertSelection);
}

/// Modifica ▸ Seleziona tracce: attive solo le voci con almeno una traccia corrispondente.
fn select_tracks_menu(app: &mut SonoraApp, m: &mut Mb) {
    for (k, l) in crate::arrmenus::SELECT_TRACKS {
        let en = !crate::arrmenus::tracks_matching(app, k).is_empty();
        if m.item(en, l(), "") {
            crate::arrmenus::select_tracks(app, k);
        }
    }
}

fn move_regions_menu(app: &mut SonoraApp, m: &mut Mb, ll: bool) {
    let has = has_region(app);
    m.run(app, true, tx("Sulla testina di riproduzione", "To Playhead"), A::MoveToPlayhead);
    m.run(app, has && app.selected_region_ids().iter().any(|&r| app.region_ref(r).is_some_and(|g| g.audio.is_some())), tx("Sulla posizione di registrazione", "To Recorded Position"), A::MoveToRecordedPosition);
    if m.item(has && !ll, tx("Sul battito", "To Beat"), "") {
        crate::arrmenus::move_to_beat(app, false);
    }
    if m.item(has && crate::arrmenus::sel_audio(app), tx("Primo transiente al battito più vicino", "First Transient to Nearest Beat"), "") {
        crate::arrmenus::move_to_beat(app, true);
    }
    let other_track = app.selected_region_ids().iter().any(|&r| app.track_of_region(r) != app.selected_track);
    m.run(app, has && other_track, tx("Sulla traccia in evidenza", "To Focused Track"), A::MoveToSelectedTrack);
    m.sep();
    m.run(app, has && !ll, tx("Ridistribuzione a sinistra", "Shuffle Left"), A::ShuffleLeft);
    m.run(app, has && !ll, tx("Ridistribuzione a destra", "Shuffle Right"), A::ShuffleRight);
    m.sep();
    m.run(app, true, tx("Sposta a sinistra", "Nudge Left"), A::NudgeLeft);
    m.run(app, true, tx("Sposta a destra", "Nudge Right"), A::NudgeRight);
    m.run(app, true, tx("Scivolamento a sinistra", "Slip Left"), A::SlipLeft);
    m.run(app, true, tx("Scivolamento a destra", "Slip Right"), A::SlipRight);
    m.run(app, true, tx("Ruota a sinistra", "Rotate Left"), A::RotateLeft);
    m.run(app, true, tx("Ruota a destra", "Rotate Right"), A::RotateRight);
    m.sub(true, tx("Imposta valore di spostamento su", "Set Nudge Value to"), |m| crate::arrcmds::nudge_value_items(app, m));
}

/// Modifica con il fuoco sul mixer (finestra Mixer davanti).
fn edit_mixer(app: &mut SonoraApp, m: &mut Mb) {
    undo_items(app, m, true);
    m.sep();
    let mu = !app.mixer_undo.is_empty();
    let mr = !app.mixer_redo.is_empty();
    let ul = match app.mixer_undo.last().and_then(|s| s.describe(&app.project)) {
        Some(n) => engine::tf!("Annulla mixer {}", "Undo Mixer {}", n),
        None => tx("Annulla mixer", "Undo Mixer").to_string(),
    };
    if m.item(mu, &ul, "") {
        app.mixer_undo();
    }
    if m.item(mr, tx("Ripristina mixer", "Redo Mixer"), "") {
        app.mixer_redo();
    }
    let strips = app.selected_tracks();
    if m.item(mu, tx("Annulla channel strip selezionate", "Undo Selected Channel Strips"), "") {
        app.mixer_undo_strips(&strips);
    }
    if m.item(mr && !strips.is_empty(), tx("Ripristina channel strip selezionate", "Redo Selected Channel Strips"), "") {
        app.mixer_redo_strips(&strips);
    }
    if m.item(true, tx("Elimina cronologia annullamenti del mixer", "Delete Mixer Undo History"), "") {
        app.mixer_undo.clear();
        app.mixer_redo.clear();
    }
    let inc = app.prefs.mixer_undo_in_project;
    if m.check(true, inc, tx("Includi passaggi di annullamento del mixer nella cronologia degli annullamenti del progetto", "Include Mixer Undo Steps in Project Undo History"), "") {
        app.prefs.mixer_undo_in_project = !inc;
        crate::prefs::save(&app.prefs);
    }
    m.sep();
    // Taglia/Copia/Incolla agiscono sulle regioni: con il mixer davanti sono disattivate (come in Logic).
    m.run(app, false, tx("Taglia", "Cut"), A::Cut);
    m.run(app, false, tx("Copia", "Copy"), A::Copy);
    m.run(app, false, tx("Incolla", "Paste"), A::Paste);
    if m.item(true, tx("Elimina", "Delete"), "") {
        app.delete_selected_track();
    }
    m.sep();
    let all: Vec<u64> = app.project.tracks.iter().map(|t| t.id).collect();
    if m.cmd(app, true, tx("Seleziona tutto", "Select All"), A::SelectAll) {
        app.selected_track = all.first().copied();
        app.track_sel = all.clone();
    }
    if m.cmd(app, true, tx("Deseleziona tutto", "Deselect All"), A::DeselectAll) {
        app.track_sel.clear();
    }
    if m.cmd(app, true, tx("Inverti selezione", "Invert Selection"), A::InvertSelection) {
        let sel = app.selected_tracks();
        app.track_sel = all.iter().copied().filter(|t| !sel.contains(t)).collect();
        app.selected_track = app.track_sel.first().copied();
    }
    for (k, l, sc) in crate::mixer::SELECT_STRIPS {
        if k == 9 {
            m.sep();
        }
        let en = crate::mixer::select_strips_enabled(app, k);
        if m.item(en, l(), sc) {
            crate::mixer::select_strips(app, k);
        }
    }
}

/// Modifica con il fuoco sul Piano roll.
pub(crate) fn edit_piano(app: &mut SonoraApp, m: &mut Mb) {
    let has = !app.selected_notes.is_empty();
    let reg = app.selected_region_ref().is_some();
    let clip = matches!(app.clipboard, Some(crate::app::Clipboard::Notes(_)));
    undo_items(app, m, true);
    m.sep();
    m.run(app, true, tx("Taglia", "Cut"), A::Cut);
    m.run(app, true, tx("Copia", "Copy"), A::Copy);
    m.run(app, true, tx("Incolla", "Paste"), A::Paste);
    m.run(app, clip || true, tx("Incolla e sostituisci", "Paste Replace"), A::PasteReplace);
    m.run(app, true, tx("Incolla in posizione originale", "Paste at Original Position"), A::PasteOriginal);
    if m.item(true, tx("Elimina", "Delete"), "") {
        app.run_action(&m.ctx(), A::Delete);
    }
    m.sep();
    m.sub(true, tx("Seleziona", "Select"), |m| crate::pianomenus::select_items(app, m));
    m.sub(true, tx("Ripeti", "Repeat"), |m| {
        if m.cmd(app, reg, tx("Una volta", "Once"), A::Duplicate) {
            crate::pianomenus::repeat_notes(app, 1);
        }
        if m.item(reg, tx("Multipli…", "Multiple…"), "") {
            app.arr.repeat = Some(crate::arrcmds::RepeatDialog { paste: false, copies: 1, adjust: 0, aliases: false });
        }
    });
    m.sub(true, tx("Lunghezza", "Length"), |m| crate::pianomenus::length_items(app, m, reg));
    m.sub(true, tx("Suddividi", "Split"), |m| crate::pianomenus::split_items(app, m, reg));
    let pitches = crate::pianomenus::joinable(app);
    if m.cmd(app, has && pitches, tx("Unisci note", "Join Notes"), A::Join) {
        crate::pianomenus::join_notes(app);
    }
    m.sub(true, tx("Sposta", "Move"), |m| crate::pianomenus::move_items(app, m));
    m.sub(true, tx("Taglia", "Trim"), |m| crate::pianomenus::trim_items_mb(app, m));
    m.sub(true, tx("Trasponi", "Transpose"), |m| crate::pianomenus::transpose_items_mb(app, m));
    m.sep();
    if m.item(reg, tx("Copia eventi MIDI…", "Copy MIDI Events…"), "") {
        crate::copymidi::open(app);
    }
    m.sub(true, tx("Elimina eventi MIDI", "Delete MIDI Events"), |m| crate::pianomenus::delete_midi_items(app, m));
}

/// Modifica con il fuoco su Partitura, Step Sequencer (`all` falso: «Seleziona tutto») o
/// editor Session Player (`all`: «Tutto»): in Logic solo annulla, appunti ed elimina.
fn edit_minimal(app: &mut SonoraApp, m: &mut Mb, all: bool) {
    undo_items(app, m, all);
    m.sep();
    let sel = f_has_sel(app);
    m.run(app, sel, tx("Taglia", "Cut"), A::Cut);
    m.run(app, sel, tx("Copia", "Copy"), A::Copy);
    m.run(app, sel && app.clipboard.is_some(), tx("Incolla", "Paste"), A::Paste);
    if m.item(sel, tx("Elimina", "Delete"), "") {
        app.run_action(&m.ctx(), A::Delete);
    }
    m.sep();
    if all {
        m.run(app, true, tx("Tutto", "All"), A::SelectAll);
    } else {
        m.run(app, sel, tx("Seleziona tutto", "Select All"), A::SelectAll);
    }
}

fn f_has_sel(app: &SonoraApp) -> bool {
    !app.selected_notes.is_empty()
}

// ------------------------------------------------------------------ Traccia

fn track_menu(app: &mut SonoraApp, m: &mut Mb, f: Focus) {
    // Voci che agiscono sull'area tracce: disattivate con il mixer davanti (dump finestra_mixer_davanti).
    let ta = f != Focus::Mixer;
    if m.cmd(app, true, tx("Nuove tracce…", "New Tracks…"), A::NewTracks) {
        app.open_new_tracks();
    }
    if m.cmd(app, true, tx("Nuova traccia audio", "New Audio Track"), A::NewAudioTrack) {
        app.new_track_below(InstrumentKind::Audio);
    }
    if m.cmd(app, true, tx("Nuova traccia di strumento software", "New Software Instrument Track"), A::NewInstrumentTrack) {
        app.new_track_below(InstrumentKind::Synth);
    }
    if m.cmd(app, true, tx("Nuova traccia SI Session Player…", "New Session Player SI Track…"), A::NewSessionPlayerTrack) {
        app.open_new_session_player();
    }
    m.run(app, true, tx("Nuova traccia MIDI esterno", "New External MIDI Track"), A::NewExternalMidiTrack);
    m.sub(true, tx("Altro", "Other"), |m| {
        let ch = !matches!(f, Focus::LiveLoops | Focus::StepSeq);
        m.run(app, true, tx("Nuova traccia con impostazioni duplicate", "New Track With Duplicate Settings"), A::DuplicateTrack);
        m.run(app, true, tx("Nuova traccia con impostazioni e contenuti duplicati", "New Track With Duplicate Settings and Content"), A::DuplicateTrackContent);
        // Logic 13: con una traccia di strumento selezionata «strumento», con una audio «canale».
        let inst = app.selected_track.and_then(|t| app.project.track(t)).is_some_and(|t| !t.is_audio());
        if inst {
            m.run(app, ch, tx("Nuova traccia con strumento successivo", "New Track With Next Instrument"), A::NewTrackNextChannel);
            m.run(app, ch, tx("Nuova traccia con stesso strumento", "New Track With Same Instrument"), A::NewTrackSameChannel);
        } else {
            m.run(app, ch, tx("Nuova traccia con canale successivo", "New Track With Next Channel"), A::NewTrackNextChannel);
            m.run(app, ch, tx("Nuova traccia con stesso canale", "New Track With Same Channel"), A::NewTrackSameChannel);
        }
        m.sep();
        let overl = crate::arrmenus::selected_overlap(app);
        m.run(app, overl, tx("Nuova traccia per le regioni sovrapposte", "New Track For Overlapped Regions"), A::NewTrackOverlapped);
        let editor = matches!(f, Focus::PianoRoll | Focus::StepSeq | Focus::Score);
        m.run(app, has_region(app) && editor, tx("Nuova traccia per le regioni selezionate", "New Track For Selected Regions"), A::NewTrackSelRegions);
    });
    let n = app.selected_tracks().len();
    if n > 1 {
        if m.item(ta, &engine::tf!("Rinomina {n} tracce…", "Rename {n} Tracks…"), "") {
            app.rename_many = app.selected_track.and_then(|t| app.project.track(t)).map(|t| t.name.clone());
        }
    } else {
        m.run(app, ta && app.selected_track.is_some(), tx("Rinomina traccia", "Rename Track"), A::RenameTrack);
    }
    m.sep();
    if m.cmd(app, app.selected_track.is_some(), tx("Elimina traccia", "Delete Track"), A::DeleteTrack) {
        app.delete_selected_track();
    }
    if m.cmd(app, true, tx("Elimina tracce non usate", "Delete Unused Tracks"), A::DeleteUnusedTracks) {
        app.delete_unused_tracks();
    }
    m.sep();
    if m.cmd(app, ta, tx("Crea pila di tracce…", "Create Track Stack…"), A::CreateStack) {
        app.stack_dialog = Some(engine::StackKind::Folder);
    }
    let main = app.selected_track.and_then(|id| app.project.track(id)).and_then(|t| if t.stack.is_some() { Some(t.id) } else { t.parent });
    if m.cmd(app, main.is_some(), tx("Compatta pila", "Flatten Stack"), A::FlattenStack) {
        if let Some(mm) = main {
            app.project.flatten_stack(mm);
            app.fix_selection_pub();
        }
    }
    let folder_stack = main.is_some_and(|mm| app.project.track(mm).is_some_and(|t| t.stack == Some(engine::StackKind::Folder)));
    if m.item(folder_stack, tx("Converti pila cartella in pila somma", "Convert Folder Stack to Summing Stack"), "") {
        if let Some(mm) = main {
            app.project.convert_to_summing(mm);
        }
    }
    m.sep();
    // Logic 13: attivo anche con l'editor Session Player davanti (dump 3tracce_…_editor_SessionPlayer).
    m.sub(true, tx("Tracce globali", "Global Tracks"), |m| global_tracks_menu(app, m, ta));
    if m.item(ta, &sh(app.project.settings.header.alternatives, "Tracce alternative", "Track Alternatives"), "") {
        app.project.settings.header.alternatives = !app.project.settings.header.alternatives;
    }
    let sot = app.show_output_track;
    m.run(app, true, &sh(sot, "traccia master", "Master Track"), A::ShowOutputTrack);
    m.sep();
    // Non ancora in Sonora (Drum Replacement, conversione in campionatore): disattivate.
    m.item(false, tx("Sostituisci o duplica traccia di percussioni…", "Replace or Double Drum Track…"), "");
    m.item(false, tx("Converti regioni in nuova traccia campionatore…", "Convert Regions to New Sampler Track…"), "");
    m.sep();
    if m.cmd(app, true, tx("Cerca e seleziona traccia…", "Search and Select Track…"), A::SearchTrack) {
        app.track_search = Some(String::new());
    }
    // Logic 13 (dump letti a menu aperti): con il fuoco su un editor (Piano roll, Partitura,
    // Session Player) «Nascondi/mostra tracce (non) selezionate»; altrimenti singolare o plurale
    // secondo quante tracce sono selezionate / non selezionate (base: 1 e 0; liveloops e 3tracce: 1 e 2).
    let editor = matches!(f, Focus::PianoRoll | Focus::Score | Focus::SessionPlayer);
    let nsel = app.track_sel.len().max(app.selected_track.is_some() as usize);
    let nuns = app.project.tracks.len().saturating_sub(nsel);
    let l_sel = if editor { tx("Nascondi/mostra tracce selezionate", "Hide/Show Selected Tracks") } else if nsel <= 1 { tx("Nascondi traccia selezionata", "Hide Selected Track") } else { tx("Nascondi tracce selezionate", "Hide Selected Tracks") };
    let l_uns = if editor { tx("Nascondi/mostra tracce non selezionate", "Hide/Show Unselected Tracks") } else if nuns <= 1 { tx("Nascondi traccia non selezionata", "Hide Unselected Track") } else { tx("Nascondi tracce non selezionate", "Hide Unselected Tracks") };
    if m.cmd(app, ta, l_sel, A::HideSelected) {
        app.hide_tracks(true);
    }
    if m.cmd(app, ta, l_uns, A::HideUnselected) {
        app.hide_tracks(false);
    }
    let hidden = app.project.tracks.iter().any(|t| t.hidden);
    if m.cmd(app, hidden, tx("Mostra tutte le tracce", "Unhide All Tracks"), A::UnhideAll) {
        app.unhide_all();
    }
    if m.cmd(app, ta, tx("Mostra/nascondi vista", "Toggle Hide View"), A::ToggleHideView) {
        app.hide_view = !app.hide_view;
    }
    m.sep();
    m.sub(true, tx("Ordina tracce per", "Sort Tracks by"), |m| {
        for (k, l) in [
            (0u8, tx("Canale MIDI", "MIDI Channel")),
            (2, tx("Canale audio", "Audio Channel")),
            (1, tx("Canale di uscita", "Output Channel")),
            (3, tx("Nome strumento", "Instrument Name")),
            (4, tx("Nome traccia", "Track Name")),
            (5, tx("Usate, non usate", "Used, Unused")),
            (6, tx("Data di creazione", "Creation Date")),
        ] {
            if m.item(ta, l, "") {
                app.sort_tracks(k);
            }
        }
    });
    if m.item(ta, tx("Assegna colore traccia…", "Assign Track Color…"), "") {
        app.win_color = true;
    }
    if m.item(ta, tx("Assegna icona traccia…", "Assign Track Icon…"), "") {
        app.win_icon = true;
    }
    if m.cmd(app, ta, tx("Configura intestazione traccia…", "Configure Track Header…"), A::ConfigureHeader) {
        app.show_header_config = true;
    }
}

/// Traccia ▸ Tracce globali (voci senza spunta, come in Logic: ogni voce mostra/nasconde).
fn global_tracks_menu(app: &mut SonoraApp, m: &mut Mb, ta: bool) {
    // Logic 13: ogni voce dice «Mostra …»/«Nascondi …» secondo lo stato.
    let g = app.show_global;
    let row = |k: usize| g && app.global_rows[k];
    let (r0, r1, r2, r4, r5) = (row(0), row(1), row(2), row(4), row(5));
    let mv = g && app.movie.show_track;
    let bm = app.show_beat_map;
    m.run(app, ta, &sh(g, "Tracce globali", "Global Tracks"), A::GlobalTracks);
    if m.cmd(app, ta, tx("Configura tracce globali…", "Configure Global Tracks…"), A::ConfigureGlobalTracks) {
        app.global_config = true;
    }
    if m.cmd(app, ta, tx("Mostra traccia globale singola", "Show Single Global Track"), A::SingleGlobalTrack) {
        app.global_single = !app.global_single;
    }
    m.sep();
    // Indici di `global_rows`: 0 arrangiamento, 1 marcatore, 2 accordo, 3 trasposizione, 4 ritmo, 5 metro.
    if m.cmd(app, ta, &sh(r0, "traccia arrangiamento", "Arrangement Track"), A::ShowArrangementTrack) {
        app.toggle_global_row(0);
    }
    if m.cmd(app, ta, &sh(r1, "Traccia marcatore", "Marker Track"), A::ShowMarkerTrack) {
        app.toggle_global_row(1);
    }
    if m.cmd(app, ta, &sh(mv, "traccia filmato", "Movie Track"), A::ShowMovieTrack) {
        crate::movie::toggle_track(app);
    }
    if m.cmd(app, ta, &sh(r5, "traccia metro e armatura", "Signature Track"), A::ShowSignatureTrack) {
        app.toggle_global_row(5);
    }
    if m.cmd(app, ta, &sh(r2, "traccia Accordo", "Chord Track"), A::ShowChordTrack) {
        app.toggle_global_row(2);
    }
    if m.cmd(app, ta, &sh(r4, "traccia ritmo", "Tempo Track"), A::ShowTempoTrack) {
        app.toggle_global_row(4);
    }
    if m.cmd(app, ta, &sh(bm, "traccia mappatura battiti", "Beat Mapping Track"), A::ShowBeatMapTrack) {
        app.show_beat_map = !app.show_beat_map;
        if app.show_beat_map {
            app.show_global = true;
        }
    }
}

// ------------------------------------------------------------------ Navigazione

fn navigate_menu(app: &mut SonoraApp, m: &mut Mb, f: Focus) {
    let reg = has_region(app) && !matches!(f, Focus::Mixer | Focus::LiveLoops);
    m.sub(true, tx("Vai a", "Go To"), |m| {
        m.run(app, true, tx("Posizione…", "Position…"), A::GoToPosition);
        m.sep();
        // Spunta: il localizzatore verso cui va «Vai a» quando non c'è una selezione (Logic: sinistro).
        // Spunta quando la testina è sul localizzatore sinistro (dump: sì con la testina a 1 1 1 1).
        let left = app.position().max(0.0) as u64 == app.project.loop_start;
        if m.cmd_check(app, true, left, tx("Localizzatore sinistro", "Left Locator"), A::GoToLeftLocator) {
            app.run_action(&m.ctx(), A::GoToLeftLocator);
        }
        m.run(app, true, tx("Localizzatore destro", "Right Locator"), A::GoToRightLocator);
        m.sep();
        m.run(app, reg, tx("Inizio selezione", "Selection Start"), A::GoToSelectionStart);
        m.run(app, reg, tx("Fine selezione", "Selection End"), A::GoToSelectionEnd);
        m.sep();
        let markers = !app.project.markers.is_empty();
        m.run(app, markers, tx("Marcatore successivo", "Next Marker"), A::NextMarker);
        m.run(app, markers, tx("Marcatore precedente", "Previous Marker"), A::PrevMarker);
        if m.cmd(app, true, tx("Numero di marcatore…", "Marker Number…"), A::GoToMarkerNumber) {
            app.win.marker_number = Some(String::new());
        }
    });
    m.sep();
    let scroll = reg || f == Focus::Mixer || (f == Focus::LiveLoops && !app.ll_queue.is_empty()) || crate::liveloops::grid_focus(app);
    if m.cmd(app, scroll, tx("Scorri fino alla selezione", "Scroll to Selection"), A::ScrollToSelection) {
        app.scroll_to_selection();
    }
    m.run(app, reg, tx("Imposta localizzatori sulla selezione e abilita ciclo", "Set Locators by Selection and Enable Cycle"), A::LocatorsExact);
    m.run(app, reg, tx("Imposta localizzatori arrotondati sulla selezione e abilita ciclo", "Set Rounded Locators by Selection and Enable Cycle"), A::LocatorsByRegions);
    m.sep();
    m.run(app, true, tx("Sposta avanti localizzatori della lunghezza del ciclo", "Move Locators Forward by Cycle Length"), A::LocatorsForward);
    m.run(app, app.project.loop_start >= app.project.loop_end.saturating_sub(app.project.loop_start) && app.project.loop_start > 0, tx("Sposta indietro localizzatori della lunghezza del ciclo", "Move Locators Backwards by Cycle Length"), A::LocatorsBackward);
    m.sep();
    m.run(app, true, tx("Crea marcatore", "Create Marker"), A::AddMarker);
    m.sub(true, tx("Altro", "Other"), |m| {
        // Logic 13: disattivata con la Partitura davanti (dump partitura_focus_editor).
        if m.cmd(app, reg && f != Focus::Score, tx("Crea marcatore per selezione regione", "Create Marker for Region Selection"), A::MarkersForSelection) {
            app.markers_for_selection();
        }
        if m.cmd(app, true, tx("Crea senza arrotondamento", "Create without Rounding"), A::AddMarkerUnrounded) {
            app.add_marker_unrounded();
        }
        m.sep();
        let audio = crate::arrmenus::sel_audio(app);
        if m.item(audio, tx("Importa segnalibro da file audio", "Import Marker from Audio File"), "") {
            crate::arrmenus::import_markers_from_audio(app);
        }
        if m.item(audio && app.selected_marker.is_some(), tx("Esporta marcatore in file audio", "Export Marker to Audio File"), "") {
            crate::arrmenus::export_markers_to_audio(app);
        }
        if m.item(audio && crate::arrmenus::audio_has_markers(app), tx("Rimuovi marcatore dal file audio", "Remove Marker from Audio File"), "") {
            crate::arrmenus::remove_markers_from_audio(app);
        }
        m.sep();
        crate::movieaudio::navigate_menu(app, m);
    });
    let marker_here = app.marker_for_command().is_some();
    m.run(app, marker_here, tx("Rinomina marcatore", "Rename Marker"), A::RenameMarker);
    m.run(app, marker_here, tx("Elimina marcatore sulla posizione della testina di riproduzione", "Delete Marker at Playhead Position"), A::DeleteMarker);
    m.sep();
    if m.item(true, tx("Apri elenco marcatori", "Open Marker List"), "") {
        app.win.list_editors = true;
        app.win.list_tab = 1;
    }
    if m.item(true, tx("Apri testo marcatore", "Open Marker Text"), "") {
        app.win.note_pad = true;
    }
    m.sep();
    m.sub(true, tx("Opzioni pulsante Riproduci", "Play Button Options"), |m| {
        let o = &mut app.topts;
        for (v, l) in [
            (&mut o.play_marquee, tx("Riproduci da selezione a cornice", "Play from Marquee Selection")),
            (&mut o.play_cycle, tx("Riproduci dall’inizio del ciclo", "Play from Cycle Start")),
            (&mut o.play_region, tx("Riproduci dalla regione selezionata", "Play From Selected Region")),
            (&mut o.play_last, tx("Riproduci dall’ultima posizione", "Play From Last Locate Position")),
        ] {
            if m.check(true, *v, l, "") {
                *v = !*v;
            }
        }
    });
    m.sub(true, tx("Opzioni pulsante Interrompi", "Stop Button Options"), |m| {
        let o = &mut app.topts;
        for (k, l) in [(0u8, tx("Interrompi", "Stop")), (1, tx("Interrompi e vai al localizzatore sinistro", "Stop and Go to Left Locator")), (2, tx("Interrompi e vai all’ultima posizione individuata", "Stop and Go to Last Locate Position"))] {
            if m.check(true, o.stop_mode == k, l, "") {
                o.stop_mode = k;
            }
        }
        m.sep();
        for (v, l) in [
            (&mut o.goto_marquee, tx("Vai a inizio selezione a cornice e inizio progetto se non in riproduzione", "Jump between Marquee- and Project Start if stopped")),
            (&mut o.goto_cycle, tx("Vai a inizio ciclo e inizio progetto se non in riproduzione", "Jump between Cycle- and Project Start if stopped")),
            (&mut o.goto_region, tx("Vai a regione selezionata e inizio progetto se non in riproduzione", "Jump between Selected Region- and Project Start if stopped")),
            (&mut o.goto_last, tx("Vai a ultima posizione e inizio progetto se non in riproduzione", "Jump between Last Locate Position and Project Start if stopped")),
        ] {
            if m.check(true, *v, l, "") {
                *v = !*v;
            }
        }
    });
    m.sep();
    m.sub(true, tx("Imposta localizzatori automaticamente", "Auto Set Locators"), |m| {
        let o = &mut app.topts;
        let on = o.auto_locators;
        for (v, l) in [
            (&mut o.auto_marquee, tx("Per selezione a cornice", "By Marquee Selection")),
            (&mut o.auto_region, tx("Per selezione regione", "By Region Selection")),
            (&mut o.auto_marker, tx("Per selezione marcatori/accordi", "By Marker/Chord Selection")),
            (&mut o.auto_note, tx("Per selezione nota", "By Note Selection")),
        ] {
            if m.check(on, *v, l, "") {
                *v = !*v;
            }
        }
        m.sep();
        if m.check(true, on, tx("Abilita “Imposta localizzatori automaticamente”", "Enable “Auto Set Locators”"), "") {
            o.auto_locators = !on;
        }
    });
}

// ------------------------------------------------------------------ Registra

fn record_menu(app: &mut SonoraApp, m: &mut Mb) {
    m.sub(true, tx("Conteggio", "Count-in"), |m| {
        for c in engine::CountIn::all() {
            if c == engine::CountIn::Beats(1) {
                m.sep();
            }
            let s = &app.project.settings.recording;
            // Spunta sulla durata scelta anche con il conteggio spento (come nel dump di Logic).
            let sel = !s.use_pre_roll && s.count_in == c;
            if m.check(true, sel, &c.label(), "") {
                let s = &mut app.project.settings.recording;
                s.count_in = c;
                s.use_pre_roll = false;
                app.project.count_in_on = c != engine::CountIn::None;
            }
        }
    });
    if m.item(true, tx("Impostazioni Metronomo…", "Metronome Settings…"), "") {
        app.pm.settings = true;
        app.pm.settings_tab = crate::projmgmt::TAB_METRONOME;
    }
    m.sep();
    let p = &mut app.project;
    if m.check(true, p.settings.musical_grid, tx("Usa griglia musicale", "Use musical grid"), "") {
        p.settings.musical_grid = !p.settings.musical_grid;
    }
    if m.check(true, p.quick_punch, tx("Consenti punch rapido", "Allow Quick Punch-In"), "") {
        p.quick_punch = !p.quick_punch;
    }
    if m.check(true, p.auto_monitor, tx("Monitoraggio ingresso automatico", "Auto Input Monitoring"), "") {
        p.auto_monitor = !p.auto_monitor;
    }
    let ll = app.project.low_latency;
    if m.cmd_check(app, true, ll, tx("Modalità di monitoraggio a bassa latenza", "Low Latency Monitoring Mode"), A::LowLatency) {
        app.project.low_latency = !ll;
    }
    m.sep();
    m.sub(true, tx("Opzioni pulsante Registra", "Record Button Options"), |m| {
        let o = &mut app.topts;
        for (k, l) in [(0u8, tx("Registra", "Record")), (1, tx("Registra/Disattiva registrazione", "Record / Record Toggle")), (2, tx("Registra/Ripeti registrazione", "Record / Record Repeat"))] {
            if m.check(true, o.record_mode == k, l, "") {
                o.record_mode = k;
            }
        }
    });
    let mut pr = app.rec_prefs.clone();
    m.sub(true, tx("Registrazioni MIDI sovrapposte", "Overlapping MIDI Recordings"), |m| {
        use engine::{MidiCycleOff, MidiCycleOn, ReplaceMode};
        m.item(false, tx("Ciclo non attivo", "Cycle Off"), "");
        for v in MidiCycleOff::ALL {
            if m.check(true, pr.midi_cycle_off == v, v.label(), "") {
                pr.midi_cycle_off = v;
            }
        }
        m.sep();
        m.item(false, tx("Ciclo attivo", "Cycle On"), "");
        for v in MidiCycleOn::ALL {
            if m.check(true, pr.midi_cycle_on == v, v.label(), "") {
                pr.midi_cycle_on = v;
            }
        }
        m.sep();
        m.item(false, tx("Sostituisci", "Replace"), "");
        for v in ReplaceMode::ALL {
            if m.check(true, pr.replace == v, v.label(), "") {
                pr.replace = v;
            }
        }
    });
    m.sub(true, tx("Registrazioni audio sovrapposte", "Overlapping Audio Recordings"), |m| {
        use engine::{AudioCycleOff, AudioCycleOn};
        m.item(false, tx("Ciclo non attivo", "Cycle Off"), "");
        for v in AudioCycleOff::ALL {
            if m.check(true, pr.audio_cycle_off == v, v.label(), "") {
                pr.audio_cycle_off = v;
            }
        }
        m.sep();
        m.item(false, tx("Ciclo attivo", "Cycle On"), "");
        for v in AudioCycleOn::ALL {
            if m.check(true, pr.audio_cycle_on == v, v.label(), "") {
                pr.audio_cycle_on = v;
            }
        }
    });
    if pr != app.rec_prefs {
        crate::settings::set_recording_prefs(&pr);
        app.rec_prefs = pr;
    }
    if m.item(true, tx("Impostazioni Registrazione…", "Recording Settings…"), "") {
        app.show_rec_settings = true;
    }
}

// ------------------------------------------------------------------ Mix

fn mix_menu(app: &mut SonoraApp, m: &mut Mb, f: Focus) {
    let ta = f != Focus::Mixer;
    m.run(app, ta, tx("Mostra automazione", "Show Automation"), A::ShowAutomation);
    m.sub(true, tx("Crea automazione traccia", "Create Track Automation"), |m| {
        let vis = app.show_automation && app.selected_track.is_some();
        for (k, l, a) in [
            (0u8, tx("Crea 1 punto di automazione ai bordi della regione", "Create 1 Automation Point at Region Borders"), Some(A::AutoPoint1)),
            (1, tx("Crea 2 punti di automazione ai bordi della regione", "Create 2 Automation Points at Region Borders"), Some(A::AutoPoint2)),
            (99, "", None),
            (2, tx("Crea 1 punto di automazione per ogni volume, panning, mandata", "Create 1 Automation Point each for Volume, Pan, Sends"), None),
            (3, tx("Crea 2 punti di automazione per ogni volume, panning, mandata", "Create 2 Automation Points each for Volume, Pan, Sends"), None),
            (4, tx("Crea 1 punto di automazione per parametro visibile", "Create 1 Automation Point for Visible Parameter"), None),
            (5, tx("Crea 2 punti di automazione per parametro visibile", "Create 2 Automation Points for Visible Parameter"), None),
            (98, "", None),
            (6, tx("Crea dissolvenza volume in uscita sull’output principale", "Create Volume Fade-Out on Main Output"), None),
        ] {
            if k >= 98 {
                m.sep();
                continue;
            }
            let en = match k {
                2 | 3 => ta,
                4 | 5 => vis,
                6 => any_region(app),
                _ => true,
            };
            let hit = match a {
                Some(a) => m.cmd(app, en, l, a),
                None => m.item(en, l, ""),
            };
            if hit {
                crate::automenu::create_track_automation(app, k);
            }
        }
    });
    // Logic 13: disattivato senza regioni selezionate.
    let conv = matches!(f, Focus::Tracks | Focus::PianoRoll | Focus::SessionPlayer) && has_region(app);
    m.sub(conv, tx("Converti automazione", "Convert Automation"), |m| {
        let reg = has_region(app) && f != Focus::Score;
        for (k, l, a) in [
            (0u8, tx("Converti tutte le automazioni delle tracce visibili in automazioni delle regioni", "Convert Visible Track Automation to Region Automation"), A::AutoTrackToRegionVisible),
            (1, tx("Converti automazioni delle regioni visibili in automazioni delle tracce", "Convert Visible Region Automation to Track Automation"), A::AutoRegionToTrackVisible),
            (9, "", A::Undo),
            (2, tx("Converti tutte le automazioni delle tracce in automazioni delle regioni", "Convert All Track Automation to Region Automation"), A::AutoTrackToRegionAll),
            (3, tx("Converti tutte le automazioni delle regioni in automazioni delle tracce", "Convert All Region Automation to Track Automation"), A::AutoRegionToTrackAll),
        ] {
            if k == 9 {
                m.sep();
                continue;
            }
            m.run(app, reg, l, a);
        }
    });
    // Logic 13: singolare con una sola traccia selezionata.
    let one = app.track_sel.len() <= 1;
    m.sub(true, tx("Elimina automazione", "Delete Automation"), |m| {
        for (k, l, a) in [
            (0u8, if one { tx("Elimina automazioni visibili sulla traccia selezionata", "Delete Visible Automation on Selected Track") } else { tx("Elimina automazioni visibili sulle tracce selezionate", "Delete Visible Automation on Selected Tracks") }, Some(A::DeleteVisibleAutomation)),
            (1, if one { tx("Elimina tutte le automazioni sulla traccia selezionata", "Delete All Automation on Selected Track") } else { tx("Elimina tutte le automazioni sulle tracce selezionate", "Delete All Automation on Selected Tracks") }, Some(A::DeleteAllAutomationSel)),
            (2, if one { tx("Elimina automazione non collegata sulla traccia selezionata", "Delete Orphaned Automation on Selected Track") } else { tx("Elimina automazione non collegata sulle tracce selezionate", "Delete Orphaned Automation on Selected Tracks") }, Some(A::DeleteOrphanAutomation)),
            (3, tx("Elimina punti di automazione ridondanti", "Delete Redundant Automation Points"), Some(A::DeleteRedundantAutomation)),
            (4, tx("Elimina tutte le automazioni della traccia", "Delete All Track Automation"), None),
        ] {
            let hit = match a {
                Some(a) => m.cmd(app, true, l, a),
                None => m.item(true, l, ""),
            };
            if hit {
                crate::automenu::delete_automation(app, k);
            }
        }
    });
    m.sep();
    m.sub(true, tx("Sposta automazione traccia con regioni", "Move Track Automation with Regions"), |m| {
        for (k, l) in [(0u8, tx("Mai", "Never")), (1, tx("Sempre", "Always")), (2, tx("Chiedi", "Ask"))] {
            if m.check(true, app.prefs.move_auto == k, l, "") {
                app.prefs.move_auto = k;
                if k < 2 {
                    app.project.settings.move_automation_with_regions = k == 1;
                }
                crate::prefs::save(&app.prefs);
            }
        }
    });
    if m.cmd(app, true, tx("Abilita accesso rapido alle automazioni", "Enable Automation Quick Access"), A::AutomationQuickAccess) {
        app.run_action(&m.ctx(), A::AutomationQuickAccess);
    }
    let auto_sel = app.editing.auto_select_read;
    if m.check(true, auto_sel, tx("Seleziona automaticamente automazione in modalità Read", "Autoselect Automation Parameter in Read Mode"), "") {
        app.editing.auto_select_read = !auto_sel;
        crate::settings::set_editing(&app.editing);
    }
    if m.item(true, tx("Impostazioni automazione…", "Automation Settings…"), "") {
        app.prefswin.open_at(crate::prefswin::Tab::Automation, 0);
    }
    m.sep();
    if m.cmd(app, true, tx("Impostazioni gruppo", "Group Settings"), A::GroupSettings) {
        app.groups_win = true;
        app.group_settings = app.project.groups.first().map(|g| g.id);
    }
    let ga = app.project.settings.groups_active;
    if m.cmd_check(app, true, ga, tx("Attivi gruppi", "Groups Active"), A::GroupsActive) {
        app.project.settings.groups_active = !ga;
    }
    if m.item(true, tx("Crea gruppo", "Create Group"), "") {
        let g = app.new_group();
        app.group_settings = Some(g);
    }
    if m.item(true, tx("Etichette I/O…", "I/O Labels…"), "") {
        app.show_io_labels = true;
    }
    if m.item(true, tx("Assegnazioni I/O…", "I/O Assignments…"), "") {
        app.surpan.io_open = true;
    }
    let pf = app.project.settings.pre_fader_metering;
    if m.item(true, tx("Misurazione pre-fader", "Pre-Fader Metering"), "") {
        app.project.settings.pre_fader_metering = !pf;
    }
    m.sep();
    if m.cmd(app, true, tx("Cerca e aggiungi plugin…", "Search and Add Plug-in…"), A::SearchPlugin) {
        app.plugin_search = Some(String::new());
    }
    if m.item(true, tx("Assistente di masterizzazione…", "Mastering Assistant…"), "") {
        open_mastering_assistant(app);
    }
    m.sep();
    if m.item(true, tx("Dolby Atmos…", "Dolby Atmos…"), "") {
        crate::spatialui::open_dolby_atmos(app);
    }
}

/// Mix ▸ Assistente di masterizzazione…: lo inserisce sull'uscita principale (se manca) e ne apre la finestra.
pub fn open_mastering_assistant(app: &mut SonoraApp) {
    let pos = app.project.master_sfx.iter().position(|f| matches!(f, engine::audiofx::AudioFx::MasteringAssistant { .. }));
    let slot = match pos {
        Some(s) => s,
        None => {
            app.project.master_sfx.push(engine::audiofx::AudioFx::default_of(engine::audiofx::K_MASTERING));
            app.project.master_sfx.len() - 1
        }
    };
    crate::pluginwin::open(app, crate::pluginwin::PluginWin::Fx(crate::ctlsurf::MASTER, slot as u8));
}

// ------------------------------------------------------------------ Vista

fn view_menu(app: &mut SonoraApp, m: &mut Mb, f: Focus) {
    // Voci della finestra principale: disattivate con mixer o partitura davanti (dump Logic).
    let main = !matches!(f, Focus::Mixer);
    // Logic 13 (menubar_IT_base_1traccia_audio.json letto con i menu aperti): ogni voce dice
    // «Mostra …» o «Nascondi …» secondo lo stato; Browser unico (B) e File di progetto (O).
    if m.cmd(app, true, &sh(app.show_library, "Browser", "Browser"), A::Library) {
        app.show_library = !app.show_library;
    }
    if m.cmd(app, main, &sh(app.show_inspector, "inspector", "Inspector"), A::Inspector) {
        app.show_inspector = !app.show_inspector;
    }
    m.sep();
    if m.cmd(app, true, &sh(app.bottom == Some(BottomTab::Mixer), "mixer", "Mixer"), A::Mixer) {
        let on = app.bottom == Some(BottomTab::Mixer);
        app.bottom = if on { None } else { Some(BottomTab::Mixer) };
    }
    if m.cmd(app, true, &sh(app.bottom == Some(BottomTab::Smart), "Smart Control", "Smart Controls"), A::SmartControls) {
        let on = app.bottom == Some(BottomTab::Smart);
        app.bottom = if on { None } else { Some(BottomTab::Smart) };
    }
    if m.cmd(app, true, &sh(app.bottom == Some(BottomTab::PianoRoll), "editor", "Editor"), A::EditorToggle) {
        let on = app.bottom == Some(BottomTab::PianoRoll);
        app.bottom = if on { None } else { Some(BottomTab::PianoRoll) };
    }
    m.sep();
    if m.cmd(app, true, &sh(app.win.list_editors, "editor elenchi", "List Editors"), A::ListEditors) {
        app.win.list_editors = !app.win.list_editors;
    }
    if m.cmd(app, true, &sh(app.win.note_pad, "blocchi note", "Note Pads"), A::NotePad) {
        app.win.note_pad = !app.win.note_pad;
    }
    if m.cmd(app, true, &sh(app.show_browser, "File di progetto", "Project Files"), A::Browser) {
        app.show_browser = !app.show_browser;
    }
    m.sep();
    if m.item(main, &sh(app.show_control_bar, "Barra di controllo", "Control Bar"), "") {
        app.show_control_bar = !app.show_control_bar;
    }
    if m.item(main, tx("Personalizza barra di controllo e schermo…", "Customize Control Bar and Display…"), "") {
        app.bar_prefs.open = true;
    }
    m.sep();
    if m.cmd(app, main, &sh(app.show_toolbar, "barra strumenti", "Toolbar"), A::ToggleToolbar) {
        app.show_toolbar = !app.show_toolbar;
    }
    if m.item(main, tx("Personalizza barra strumenti…", "Customize Toolbar…"), "") {
        app.toolbar_custom = true;
        app.show_toolbar = true;
    }
    m.sep();
    if m.cmd(app, app.project.movie.loaded(), &sh(app.movie.window_open, "finestra filmato", "Movie Window"), A::ShowMovieWindow) {
        crate::movie::toggle_window(app);
    }
    if m.cmd(app, true, &sh(app.win_color, "colori", "Colors"), A::ShowColors) {
        app.win_color = !app.win_color;
    }
    m.sep();
    let full = m.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));
    let l = if full { tx("Esci dalla modalità a tutto schermo", "Exit Full Screen") } else { tx("Attiva modalità a tutto schermo", "Enter Full Screen") };
    if m.cmd(app, true, l, A::FullScreen) {
        app.run_action(&m.ctx(), A::FullScreen);
    }
}

// ------------------------------------------------------------------ Finestra

fn window_menu(app: &mut SonoraApp, m: &mut Mb, f: Focus) {
    let win = true;
    if m.cmd(app, win, tx("Contrai", "Minimize"), A::MinimizeWindow) {
        app.run_action(&m.ctx(), A::MinimizeWindow);
    }
    if m.cmd(app, true, tx("Contrai tutto", "Minimize All"), A::MinimizeAll) {
        app.run_action(&m.ctx(), A::MinimizeAll);
    }
    if m.cmd(app, win, tx("Ridimensiona", "Zoom"), A::ZoomWindow) {
        app.run_action(&m.ctx(), A::ZoomWindow);
    }
    if m.cmd(app, true, tx("Ridimensiona tutto", "Zoom All"), A::ZoomAll) {
        app.run_action(&m.ctx(), A::ZoomAll);
    }
    m.sep();
    m.run(app, true, tx("Apri finestra principale", "Open Main Window"), A::OpenMainWindow);
    if m.cmd(app, true, tx("Apri mixer", "Open Mixer"), A::OpenMixer) {
        app.detached_mixer = true;
    }
    m.sep();
    if m.cmd(app, true, tx("Apri Smart Control", "Open Smart Controls"), A::OpenSmartControls) {
        app.bottom = Some(BottomTab::Smart);
    }
    if m.cmd(app, true, tx("Apri “Piano roll”", "Open Piano Roll"), A::OpenPianoRoll) {
        app.detached_piano = true;
    }
    if m.cmd(app, true, tx("Apri editor partitura", "Open Score Editor"), A::OpenScoreEditor) {
        app.show_score_editor = true;
    }
    // Logic 13: ⌘3 passa da Apri Smart Control ad Apri step sequencer.
    m.run(app, true, tx("Apri step sequencer", "Open Step Sequencer"), A::OpenStepSequencer);
    let midi_reg = app.selected_region_ref().is_some_and(|r| r.audio.is_none() && r.pattern.is_none() && r.session_player.is_none());
    if m.item(midi_reg && matches!(f, Focus::PianoRoll | Focus::Tracks | Focus::Score), tx("Apri editor step", "Open Step Editor"), "") {
        app.bottom = Some(BottomTab::PianoRoll);
        app.pr_editor_tab = 1;
    }
    if m.item(true, tx("Apri editor traccia audio", "Open Audio Track Editor"), "") {
        app.bottom = Some(BottomTab::PianoRoll);
        app.audio_editor_mode = 0;
    }
    let audio = crate::arrmenus::sel_audio(app);
    m.run(app, audio, tx("Apri editor file audio", "Open Audio File Editor"), A::OpenAudioFileEditor);
    let st = audio || (midi_reg && f == Focus::Tracks) || f == Focus::LiveLoops;
    if m.item(st, tx("Apri editor “Ritmo smart”", "Open Smart Tempo Editor"), "") {
        app.show_smart_tempo = true;
    }
    m.sep();
    m.run(app, true, tx("Apri elenco eventi", "Open Event List"), A::OpenEventList);
    if m.item(true, tx("Apri elenco metri e armature", "Open Signature List"), "") {
        app.win.list_editors = true;
        app.win.list_tab = 3;
    }
    m.run(app, true, tx("Apri audio progetto", "Open Project Audio"), A::OpenProjectAudio);
    m.sep();
    if m.cmd(app, midi_reg && matches!(f, Focus::Tracks | Focus::PianoRoll | Focus::Score), tx("Apri trasformazione MIDI", "Open MIDI Transform"), A::OpenMidiTransform) {
        app.win.transform = Some(Default::default());
    }
    m.sep();
    if m.item(true, tx("Apri finestra fluttuante dei controlli di riproduzione", "Open Transport Float"), "") {
        app.win.transport_float = !app.win.transport_float;
    }
    // Logic 13: «Mostra/Nascondi …» secondo lo stato; «tastiera» diventa «Superficie sonora» (⌘K)
    // e la tastiera musicale non ha più il tasto.
    if m.cmd(app, true, &sh(app.win.event_float, "finestra fluttuante Evento", "Event Float"), A::EventFloat) {
        app.win.event_float = !app.win.event_float;
    }
    let rif = app.win.region_float;
    m.run(app, true, &sh(rif, "finestra fluttuante inspector regione", "Region Inspector Float"), A::RegionInspectorFloat);
    m.sep();
    if m.cmd(app, true, &sh(app.show_keyboard, "Superficie sonora", "Play Surface"), A::OnscreenKeyboard) {
        app.show_keyboard = !app.show_keyboard;
    }
    if m.cmd(app, true, &sh(app.musical_typing, "tastiera musicale", "Musical Typing"), A::MusicalTyping) {
        app.musical_typing = !app.musical_typing;
    }
    if m.cmd(app, true, &sh(app.show_step_keyboard, "tastiera di inserimento step", "Step Input Keyboard"), A::StepInputKeyboard) {
        app.show_step_keyboard = !app.show_step_keyboard;
    }
    m.sep();
    m.run(app, true, &if !app.plugins_hidden { tx("Nascondi tutte le finestre dei plugin", "Hide All Plug-in Windows").to_string() } else { tx("Mostra tutte le finestre dei plugin", "Show All Plug-in Windows").to_string() }, A::TogglePluginWindows);
    m.sep();
    // Elenco delle finestre aperte, in ordine alfabetico come in macOS; la finestra principale
    // del progetto ha sempre la spunta, il Mixer quando è davanti.
    let name = app.project.name.clone();
    if app.detached_mixer {
        let l = engine::tf!("{} - Mixer: Tracce", "{} - Mixer: Tracks", name);
        if m.check(true, f == Focus::Mixer, &l, "") {
            m.ctx().send_viewport_cmd_to(egui::ViewportId::from_hash_of("mixer_window"), egui::ViewportCommand::Focus);
        }
    }
    let tracks_l = engine::tf!("{} - Tracce", "{} - Tracks", name);
    if m.check(true, true, &tracks_l, "") {
        m.ctx().send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
    }
}

// ------------------------------------------------------------------ 1 (insiemi di schermate)

/// Menu degli insiemi di schermate (menu «1» di Logic): «Insieme di schermate 1 (Tracce)» con la
/// spunta e il tasto 1, Duplica…, Rinomina…, Elimina, Blocca, Ripristina versione salvata.
fn screenset_menu(app: &mut SonoraApp, m: &mut Mb) {
    let cur = app.screensets.current.max(1);
    let mut ids: Vec<u8> = app.screensets.slots.keys().copied().collect();
    if !ids.contains(&cur) {
        ids.push(cur);
    }
    ids.sort();
    for n in ids {
        let name = app.screensets.names.get(&n).cloned().unwrap_or_else(|| screenset_auto_name(app));
        let label = engine::tf!("Insieme di schermate {n} ({name})", "Screenset {n} ({name})");
        if m.check(true, cur == n, &label, &format!("{n}")) {
            crate::keys::switch_screenset(app, n);
        }
    }
    m.sep();
    if m.item(true, tx("Duplica…", "Duplicate…"), "") {
        if let Some(free) = (1..=99u8).find(|k| *k != cur && !app.screensets.slots.contains_key(k)) {
            let l = crate::keys::Layout::capture(app);
            app.screensets.slots.insert(cur, l.clone());
            app.screensets.slots.insert(free, l);
            if let Some(nm) = app.screensets.names.get(&cur).cloned() {
                app.screensets.names.insert(free, nm);
            }
            app.screensets.current = free;
            app.screensets.save();
        }
    }
    if m.item(true, tx("Rinomina…", "Rename…"), "") {
        app.screensets.names.entry(cur).or_insert_with(|| tx("Tracce", "Tracks").to_string());
        app.win.screenset_rename = Some(app.screensets.names.get(&cur).cloned().unwrap_or_default());
    }
    m.sep();
    if m.item(true, tx("Elimina", "Delete"), "") {
        app.screensets.slots.remove(&cur);
        app.screensets.names.remove(&cur);
        app.screensets.locked.remove(&cur);
        if let Some(&n) = app.screensets.slots.keys().next() {
            crate::keys::switch_screenset(app, n);
        }
        app.screensets.save();
    }
    m.sep();
    let locked = app.screensets.locked.contains(&cur);
    if m.check(true, locked, tx("Blocca", "Lock"), "") {
        if locked {
            app.screensets.locked.remove(&cur);
        } else {
            app.screensets.slots.insert(cur, crate::keys::Layout::capture(app));
            app.screensets.locked.insert(cur);
        }
        app.screensets.save();
    }
    if m.item(true, tx("Ripristina versione salvata", "Revert to Saved"), "") {
        if let Some(l) = app.screensets.slots.get(&cur).cloned() {
            l.apply(app);
        }
    }
}

/// Nome automatico dell'insieme di schermate non rinominato (come Logic): contenuto della finestra
/// principale («Tracce/Piano roll/Libreria») e poi le finestre separate («, Mixer»).
pub fn screenset_auto_name(app: &SonoraApp) -> String {
    let mut parts = vec![tx("Tracce", "Tracks").to_string()];
    match app.bottom {
        Some(BottomTab::Mixer) => parts.push(tx("Mixer", "Mixer").into()),
        Some(BottomTab::Smart) => parts.push(tx("Smart Control", "Smart Controls").into()),
        Some(BottomTab::PianoRoll) if !app.detached_piano => parts.push(
            match app.pr_editor_tab {
                1 if app.selected_region_ref().is_some_and(|r| r.pattern.is_some()) => tx("Step sequencer", "Step Sequencer"),
                1 => tx("Editor step", "Step Editor"),
                2 => "Session Player",
                3 => tx("Partitura", "Score"),
                _ => tx("Piano roll", "Piano Roll"),
            }
            .into(),
        ),
        _ => {}
    }
    if app.show_browser && app.browser.tab == 2 {
        parts.push(tx("Loop", "Loops").into());
    }
    if app.show_library {
        parts.push(tx("Libreria", "Library").into());
    }
    let mut s = parts.join("/");
    if app.detached_mixer {
        s += &format!(", {}", tx("Mixer", "Mixer"));
    }
    if app.detached_piano {
        s += &format!(", {}", tx("Piano roll", "Piano Roll"));
    }
    s
}

// ------------------------------------------------------------------ Aiuto

fn help_menu(app: &mut SonoraApp, m: &mut Mb) {
    let on = app.qh.on;
    if m.cmd(app, true, tx("Aiuto rapido", "Quick Help"), A::QuickHelp) {
        app.qh.on = !on;
    }
    m.sub(true, tx("L’aiuto rapido viene visualizzato come", "Quick Help appears as"), |m| {
        use crate::quickhelp::Mode;
        let cur = app.qh.mode;
        for (mode, l) in [(Mode::Inspector, tx("Pannello inspector", "Inspector Pane")), (Mode::Floating, tx("Finestra fluttuante", "Floating Window")), (Mode::Balloons, tx("Fumetti nella posizione del puntatore", "Bubbles at Pointer Location"))] {
            // Spunta solo su una scelta esplicita (in Logic nessuna voce è spuntata di default).
            if m.check(true, cur == Some(mode), l, "") {
                app.qh.mode = Some(mode);
                app.qh.on = true;
            }
        }
    });
    m.sep();
    if m.item(true, tx("Aiuto di Sonora", "Sonora Help"), "") {
        app.show_help = true;
    }
}

impl SonoraApp {
    /// Mostra o nasconde una traccia globale (indice di `global_rows`), aprendo le tracce globali.
    pub fn toggle_global_row(&mut self, i: usize) {
        if !self.show_global {
            self.show_global = true;
            self.global_rows[i] = true;
        } else {
            self.global_rows[i] = !self.global_rows[i];
        }
        if self.global_rows[i] {
            self.global_single_row = i;
        }
    }

    /// Impostazioni ▸ Ripristina tutte le impostazioni, eccetto le assegnazioni dei comandi da tastiera…
    pub fn reset_settings_confirm(&mut self) {
        let q = tx(
            "Vuoi ripristinare tutte le impostazioni ai valori iniziali? Le assegnazioni dei comandi da tastiera non cambiano.",
            "Do you want to reset all settings to their initial values? Key command assignments are not changed.",
        );
        crate::msgbox::ok_cancel(self, q, |a| a.reset_settings_now());
    }

    fn reset_settings_now(&mut self) {
        crate::settings::reset_all_but_keys();
        self.editing = crate::settings::editing();
        self.topts = crate::settings::transport_opts();
        self.rec_prefs = crate::settings::recording_prefs();
        // Fase 19: anche le altre impostazioni, le superfici di controllo, filmato e vista surround.
        self.prefs = crate::prefs::load();
        let _ = std::fs::remove_file(crate::csprefs::CsPrefs::file());
        self.cs = crate::csprefs::CsPrefs::default();
        self.movie.prefs = Default::default();
        self.movie.save();
        self.surpan.prefs = Default::default();
        self.surpan.save();
        self.prefswin.view_applied = None;
        self.status = tx("Impostazioni ripristinate. Le impostazioni audio valgono dal prossimo avvio.", "Settings reset. Audio settings apply from the next launch.").into();
    }

    /// File ▸ Esporta ▸ Tutte le tracce MIDI come file MIDI…
    pub fn export_all_midi_file(&mut self) {
        let all: Vec<u64> = self.project.tracks.iter().flat_map(|t| t.regions.iter().filter(|r| r.audio.is_none()).map(|r| r.id)).collect();
        if all.is_empty() {
            self.status = tx("Nessuna regione MIDI da esportare", "No MIDI regions to export").into();
            return;
        }
        self.export_midi_regions(&all);
    }

    /// Navigazione ▸ Scorri fino alla selezione: l'area tracce mostra l'inizio della selezione
    /// (regioni, cornice o note) e la traccia selezionata.
    pub fn scroll_to_selection(&mut self) {
        if let Some((a, _)) = self.selection_span() {
            let ppt = self.px_per_beat / engine::PPQ as f32;
            self.scroll_x = (a as f32 * ppt - 40.0).max(0.0);
        }
        let track = self.selected_region_ids().first().and_then(|&r| self.track_of_region(r)).or(self.selected_track);
        self.reveal_track = track;
    }

    /// Navigazione ▸ Altro ▸ Crea marcatore per regione/selezione a cornice: un marcatore lungo
    /// quanto la cornice, o uno per ogni regione selezionata (con il nome della regione).
    pub fn markers_for_selection(&mut self) {
        if let Some(m) = &self.marquee {
            let (s, e) = (m.start, m.end);
            let id = self.project.alloc_id();
            let n = self.project.markers.len() + 1;
            self.project.markers.retain(|m| m.tick != s);
            self.project.markers.push(engine::Marker { id, tick: s, name: engine::tf!("Marker {n}", "Marker {n}"), length: e - s, text: String::new(), color: None });
        } else {
            let regs: Vec<engine::Region> = self.selected_region_ids().into_iter().filter_map(|r| self.region_ref(r).cloned()).collect();
            if regs.is_empty() {
                self.status = tx("Seleziona delle regioni o un'area con la cornice", "Select regions or a marquee area").into();
                return;
            }
            for r in regs {
                let id = self.project.alloc_id();
                self.project.markers.retain(|m| m.tick != r.start);
                self.project.markers.push(engine::Marker { id, tick: r.start, name: r.name.clone(), length: r.length, text: String::new(), color: None });
            }
        }
        self.project.normalize_markers();
        self.show_global = true;
        self.global_rows[1] = true;
    }

    /// Navigazione ▸ Altro ▸ Crea senza arrotondamento: marcatore esattamente alla testina.
    pub fn add_marker_unrounded(&mut self) {
        let tick = self.position().max(0.0) as u64;
        let id = self.project.alloc_id();
        let n = self.project.markers.len() + 1;
        self.project.markers.retain(|m| m.tick != tick);
        self.project.markers.push(engine::Marker { id, tick, name: engine::tf!("Marker {n}", "Marker {n}"), length: 0, text: String::new(), color: None });
        self.project.normalize_markers();
        self.show_global = true;
        self.global_rows[1] = true;
    }

    /// Finestra ▸ Mostra tutte le finestre dei plugin: le finestre dei plug-in della traccia selezionata.
    pub fn hide_all_plugin_windows(&mut self) {
        self.plugin_win = None;
        let uids: Vec<u64> = self.project.tracks.iter().flat_map(|t| crate::automation::track_plugins(t).into_iter().map(|(u, _)| u)).collect();
        for uid in uids {
            if self.plugins.editor_open(uid) {
                let _ = self.plugins.toggle_editor(uid, "");
            }
        }
    }

    /// Almeno una finestra di plug-in aperta (Finestra ▸ tutte le finestre dei plugin).
    pub fn any_plugin_window_open(&self) -> bool {
        self.plugin_win.is_some() || self.project.tracks.iter().flat_map(|t| crate::automation::track_plugins(t).into_iter().map(|(u, _)| u)).any(|u| self.plugins.editor_open(u))
    }

    pub fn show_all_plugin_windows(&mut self) {
        let Some(t) = self.selected_track.and_then(|t| self.project.track(t)).cloned() else { return };
        // In Logic c'è una sola finestra di plug-in alla volta (B-062): si apre la prima.
        self.plugin_win = None;
        self.plugins.close_all_editors();
        for (uid, name) in crate::automation::track_plugins(&t) {
            if self.plugins.is_loaded(uid) {
                let _ = self.plugins.toggle_editor(uid, &format!("{} — {name}", t.name));
                break;
            }
        }
    }
}

/// Finestre aperte dai menu principali.
pub fn windows(app: &mut SonoraApp, ctx: &egui::Context) {
    track_icon_window(app, ctx);
    help_window(app, ctx);
    crate::splash::about_window(app, ctx);
    crate::toolbar::customize_window(app, ctx);
    global_config(app, ctx);
    plugin_search(app, ctx);
    crate::smarttempo::smart_tempo_editor(app, ctx);
    crate::tempoops::tempo_operations(app, ctx);
    crate::tempoops::interpreter_window(app, ctx);
    crate::smart::graph_window(app, ctx);
    crate::copymidi::window(app, ctx);
    crate::score::score_window(app, ctx);
    crate::score::text_edit_window(app, ctx);
    crate::score::multirest_window(app, ctx);
    crate::scorecfg::chord_grid_library(app, ctx);
    crate::scorecfg::score_settings_window(app, ctx);
    crate::scorecfg::staff_styles_window(app, ctx);
    crate::scorecfg::score_sets_window(app, ctx);
    crate::scorecfg::print_dialog(app, ctx);
    crate::scorecfg::musicxml_export(app, ctx);
    crate::shareexport::export_fcpxml(app, ctx);
    crate::shareexport::import_musicxml(app, ctx);
}

/// Traccia ▸ Tracce globali ▸ Configura tracce globali… (Alt+G).
fn global_config(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.global_config {
        return;
    }
    let mut open = true;
    let mut done = false;
    egui::Window::new(tx("Configurazione delle tracce globali", "Global Track Configuration")).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
        // Ordine della finestra di Logic.
        for (i, l) in [
            (0usize, tx("Arrangiamento", "Arrangement")),
            (1, tx("Marcatore", "Marker")),
            (2, tx("Accordo", "Chord")),
            (3, tx("Trasposizione", "Transposition")),
            (4, tx("Ritmo", "Tempo")),
            (5, tx("Metro e armatura", "Signature")),
            (6, tx("Volume", "Volume")),
        ] {
            crate::theme::check_box(ui, &mut app.global_rows[i], l);
            if i == 1 {
                crate::theme::check_box(ui, &mut app.movie.show_track, tx("Filmato", "Movie"));
            }
        }
        crate::theme::check_box(ui, &mut app.show_beat_map, tx("Mappatura battiti", "Beat Mapping"));
        ui.separator();
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Mostra tutto", "Show All")).clicked() {
                app.global_rows = [true; 7];
                app.movie.show_track = true;
            }
            if crate::theme::btn(ui, tx("Fine", "Done")).clicked() {
                done = true;
            }
        });
    });
    if !open || done {
        app.global_config = false;
        app.show_global = true;
    }
}

/// Mix ▸ Cerca e aggiungi plugin…: cerca nel catalogo e aggiunge alla traccia selezionata
/// (uno strumento sostituisce quello di una traccia di strumento software, un effetto va nel
/// primo slot libero).
fn plugin_search(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut q) = app.plugin_search.take() else { return };
    let mut keep = !ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let track = app.selected_track.and_then(|t| app.project.track(t)).map(|t| (t.id, t.is_audio(), t.name.clone()));
    egui::Window::new(tx("Cerca e aggiungi plugin", "Search and Add Plug-in")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 120.0]).show(ctx, |ui| {
        ui.set_width(420.0);
        let r = ui.add(egui::TextEdit::singleline(&mut q).hint_text(tx("Cerca", "Search")));
        r.request_focus();
        let Some((tid, is_audio, tname)) = track.clone() else {
            ui.label(tx("Seleziona prima una traccia.", "Select a track first."));
            return;
        };
        ui.label(RichText::new(engine::tf!("Traccia: {tname}", "Track: {tname}")).size(11.0).color(theme::TEXT_DIM));
        let ql = q.to_lowercase();
        // Manuale 13 «Search for an audio effect plug-in and add it to the focused channel strip»:
        // i risultati sono effetti audio (prima quelli di Sonora), aggiunti al primo slot libero.
        let ours: Vec<u8> = if ql.is_empty() { Vec::new() } else { crate::slotmenu::sonora_fx_matches(&ql) };
        let mut picked_fx: Option<u8> = None;
        for (k, fx) in ours.iter().take(14).enumerate() {
            if crate::theme::btn(ui, format!("{} — Sonora", engine::audiofx::AudioFx::label_of(*fx))).clicked() || (k == 0 && r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                picked_fx = Some(*fx);
            }
        }
        if let Some(fx) = picked_fx {
            if let Some(t) = app.project.track_mut(tid) {
                t.sfx.push(engine::audiofx::AudioFx::default_of(fx));
            }
            app.status = engine::tf!("{} aggiunto a {tname}", "{} added to {tname}", engine::audiofx::AudioFx::label_of(fx));
            keep = false;
            return;
        }
        let found: Vec<vst3host::PluginInfo> = app
            .plugins
            .catalog
            .iter()
            .filter(|p| !p.is_instrument || !is_audio && ours.is_empty())
            .filter(|p| ql.is_empty() || p.name.to_lowercase().contains(&ql) || p.vendor.to_lowercase().contains(&ql))
            .take(14)
            .cloned()
            .collect();
        if found.is_empty() && ours.is_empty() {
            ui.label(RichText::new(if app.plugins.catalog.is_empty() && !ql.is_empty() { tx("Nessun plug-in nel catalogo: Impostazioni ▸ Gestore plugin…", "No plug-ins in the catalog: Settings ▸ Plug-in Manager…") } else { tx("Nessun risultato", "No results") }).color(theme::TEXT_DIM));
        }
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && ours.is_empty();
        for (k, p) in found.iter().enumerate() {
            let kind = if p.is_instrument { tx("Strumento", "Instrument") } else { tx("Effetto", "Effect") };
            if crate::theme::btn(ui, format!("{} — {} ({kind})", crate::plugins::display_name(p), p.vendor)).clicked() || (enter && k == 0) {
                if p.is_instrument {
                    app.set_instrument(tid, engine::Instrument::Plugin(crate::plugins::plugin_ref_from(p)));
                } else {
                    app.add_insert(tid, p);
                }
                app.status = engine::tf!("{} aggiunto a {tname}", "{} added to {tname}", p.name);
                keep = false;
            }
        }
    });
    if keep {
        app.plugin_search = Some(q);
    }
}

/// Esegue i comandi aggiunti per le voci della barra dei menu; false se `a` non è uno di questi.
pub fn run_action(app: &mut SonoraApp, ctx: &egui::Context, a: A) -> bool {
    use egui::ViewportCommand as V;
    match a {
        A::NewSessionPlayerTrack => app.open_new_session_player(),
        A::ShowBeatMapTrack => {
            app.show_beat_map = !app.show_beat_map;
            if app.show_beat_map {
                app.show_global = true;
            }
        }
        A::GoToMarkerNumber => app.win.marker_number = Some(String::new()),
        A::ScrollToSelection => app.scroll_to_selection(),
        A::MarkersForSelection => app.markers_for_selection(),
        A::AddMarkerUnrounded => app.add_marker_unrounded(),
        A::AutoPoint1 => crate::automenu::create_track_automation(app, 0),
        A::AutoPoint2 => crate::automenu::create_track_automation(app, 1),
        A::AutoTrackToRegionVisible => crate::arrmenus::move_region_automation(app, true, false),
        A::AutoRegionToTrackVisible => crate::arrmenus::move_region_automation(app, true, true),
        A::AutoTrackToRegionAll => crate::arrmenus::move_region_automation(app, false, false),
        A::AutoRegionToTrackAll => crate::arrmenus::move_region_automation(app, false, true),
        A::DeleteVisibleAutomation => crate::automenu::delete_automation(app, 0),
        A::DeleteAllAutomationSel => crate::automenu::delete_automation(app, 1),
        A::DeleteOrphanAutomation => crate::automenu::delete_automation(app, 2),
        A::DeleteRedundantAutomation => crate::automenu::delete_automation(app, 3),
        A::AutomationQuickAccess => {
            app.prefs.quick_access = !app.prefs.quick_access;
            crate::prefs::save(&app.prefs);
        }
        A::GroupSettings => {
            app.groups_win = true;
            app.group_settings = app.project.groups.first().map(|g| g.id);
        }
        A::GroupsActive => app.project.settings.groups_active = !app.project.settings.groups_active,
        A::SearchPlugin => app.plugin_search = Some(String::new()),
        A::ToggleToolbar => app.show_toolbar = !app.show_toolbar,
        A::ShowColors => app.win_color = !app.win_color,
        A::FullScreen => {
            let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(V::Fullscreen(!full));
        }
        A::MinimizeWindow => ctx.send_viewport_cmd(V::Minimized(true)),
        A::MinimizeAll => {
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, V::Minimized(true));
            for w in ["mixer_window", "piano_window"] {
                ctx.send_viewport_cmd_to(egui::ViewportId::from_hash_of(w), V::Minimized(true));
            }
        }
        A::ZoomWindow => {
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(V::Maximized(!max));
        }
        A::ZoomAll => {
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, V::Maximized(!max));
            for w in ["mixer_window", "piano_window"] {
                ctx.send_viewport_cmd_to(egui::ViewportId::from_hash_of(w), V::Maximized(!max));
            }
        }
        A::OpenSmartControls => app.bottom = Some(BottomTab::Smart),
        A::SingleGlobalTrack => app.global_single = !app.global_single,
        A::OpenStepSequencer => {
            app.bottom = Some(BottomTab::PianoRoll);
            app.pr_editor_tab = 1;
        }
        A::OpenMidiTransform => app.win.transform = Some(Default::default()),
        A::EventFloat => app.win.event_float = !app.win.event_float,
        A::TogglePluginWindows => {
            if !app.plugins_hidden {
                app.plugins_hidden = true;
                app.hide_all_plugin_windows();
            } else {
                app.plugins_hidden = false;
                app.show_all_plugin_windows();
            }
        }
        A::AudioToNewRegions => crate::arrmenus::audio_to_new_regions(app),
        A::AudioToNewFiles => app.open_bounce_dialog(crate::bounce::BounceKind::RegionsInPlace),
        A::DeleteDuplicateEvents => crate::arrmenus::delete_midi_events(app, 0),
        A::InsertSceneAtPlayhead => crate::liveloops::insert_scene_at_playhead(app),
        A::ShowTempoList => {
            app.win.list_editors = true;
            app.win.list_tab = 2;
        }
        A::TransposeOctUp | A::TransposeOctDown => {
            let one = if a == A::TransposeOctUp { A::TransposeUp } else { A::TransposeDown };
            for _ in 0..12 {
                app.run_action(ctx, one);
            }
        }
        A::SelectHighest | A::SelectLowest | A::SelectSameChannel | A::SelectSameSubposition => crate::pianomenus::select_cmd(app, a),
        A::CopyToLiveLoopsScene => {
            crate::llops::copy_to_scene(app);
        }
        A::Quit => ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, V::Close),
        A::Print => {
            if app.menu_focus() == Focus::Score {
                app.show_print = true;
            }
        }
        _ => return false,
    }
    true
}

/// Traccia ▸ Assegna icona traccia…: tavolozza delle icone per le tracce selezionate.
fn track_icon_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.win_icon {
        return;
    }
    let mut open = true;
    let cur = app.selected_track.and_then(|t| app.project.track(t)).map(|t| t.icon).unwrap_or(0);
    egui::Window::new(tx("Icona traccia", "Track Icon")).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
        if let Some(i) = crate::icons::palette(ui, cur, egui::Color32::from_gray(215)) {
            for id in app.selected_tracks() {
                if let Some(t) = app.project.track_mut(id) {
                    t.icon = i;
                }
            }
        }
    });
    app.win_icon = open;
}

/// Aiuto ▸ Aiuto di Sonora: i comandi principali.
fn help_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_help {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Aiuto di Sonora", "Sonora Help")).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| crate::transport::key_help(app, ui));
    app.show_help = open;
}

/// Fine del fotogramma: un clic in un'area (area tracce, editor, mixer, Live Loops…) le dà il
/// fuoco della tastiera, che decide il contenuto del menu Modifica (come in Logic).
pub fn update_focus(app: &mut SonoraApp, ctx: &egui::Context) {
    let areas = std::mem::take(&mut app.kf_areas);
    let Some(p) = ctx.input(|i| if i.pointer.primary_pressed() { i.pointer.interact_pos() } else { None }) else { return };
    // Clic su un menu o su una finestra sopra le aree: il fuoco non cambia.
    if ctx.layer_id_at(p).is_some_and(|l| l.order != egui::Order::Background) {
        return;
    }
    if let Some((_, k)) = areas.iter().rev().find(|(r, _)| r.contains(p)) {
        app.kfocus = match *k {
            "list_editors" | "note_pad" | "smart" => return,
            // Con la Partitura in primo piano l'Inspector mostra il suo Riquadro parti: un clic
            // lì (tavolozza, valori) non toglie il fuoco alla Partitura.
            "inspector" if app.menu_focus() == Focus::Score => return,
            "inspector" => "tracks",
            k => k,
        };
    }
}

impl SonoraApp {
    /// File ▸ Importa ▸ Griglia Live Loops…: importa le tracce (con le celle) di un altro progetto
    /// e apre la griglia.
    pub fn import_live_loops_grid(&mut self) {
        if let Some(p) = crate::ctlsurf::file_dialog().add_filter(tx("Progetto Sonora", "Sonora Project"), &["sonora"]).pick_file() {
            self.import_live_loops_grid_from(&p);
        }
    }

    /// File ▸ Esporta ▸ File audio come…: copia i file audio delle regioni selezionate in una cartella.
    pub fn export_audio_files_as(&mut self) {
        let files: Vec<u64> = self.selected_region_ids().iter().filter_map(|&r| self.region_ref(r).and_then(|g| g.audio.as_ref()).map(|c| c.file)).collect();
        let Some(dir) = crate::ctlsurf::file_dialog().pick_folder() else { return };
        let mut n = 0;
        for id in files {
            let Some(f) = self.project.audio_file(id) else { continue };
            let src = crate::audiopool::resolve(&f.path, self.path.as_deref());
            if let Some(name) = src.file_name() {
                if std::fs::copy(&src, dir.join(name)).is_ok() {
                    n += 1;
                }
            }
        }
        self.status = engine::tf!("File audio esportati: {n}", "Audio files exported: {n}");
    }
}

/// File ▸ Filmato ▸ Sposta file di filmato fuori dal progetto…: il file copiato nel progetto va in
/// una cartella scelta e il progetto lo usa da lì.
pub fn move_movie_out(app: &mut SonoraApp) {
    let Some(src) = app.project.movie.path.clone().map(std::path::PathBuf::from) else { return };
    let Some(dir) = crate::ctlsurf::file_dialog().pick_folder() else { return };
    let Some(name) = src.file_name() else { return };
    let dst = dir.join(name);
    if std::fs::rename(&src, &dst).is_ok() || std::fs::copy(&src, &dst).is_ok() {
        app.project.movie.path = Some(dst.to_string_lossy().into_owned());
        app.project.movie.copy_into_project = false;
    }
}

/// Con il mixer davanti, Maiusc+lettera seleziona le channel strip (Modifica ▸ Seleziona channel
/// strip…, come in Logic); il tasto non arriva agli altri comandi.
pub fn mixer_keys(app: &mut SonoraApp, ctx: &egui::Context) {
    if app.menu_focus() != Focus::Mixer {
        return;
    }
    // Tasti dei menu locali Opzioni e Vista (⌃N, ⇧⌥I, ⌃⇧L, ⌃⇧G…, ⌥X).
    if crate::menumodel::key_fired(app, ctx, &[crate::mixmenus::options_mb, crate::mixmenus::view_mb]) {
        return;
    }
    for (k, _, sc) in crate::mixer::SELECT_STRIPS {
        let Some(key) = sc.strip_prefix("Shift+").and_then(egui::Key::from_name) else { continue };
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, key)) {
            if crate::mixer::select_strips_enabled(app, k) {
                crate::mixer::select_strips(app, k);
            }
        }
    }
}

/// Voce «Mostra …»/«Nascondi …» di Logic 13 secondo lo stato.
fn sh(on: bool, what: &'static str, en: &'static str) -> String {
    if on { engine::tf!("Nascondi {}", "Hide {}", tx(what, en)) } else { engine::tf!("Mostra {}", "Show {}", tx(what, en)) }
}
