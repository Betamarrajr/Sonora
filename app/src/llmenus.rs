//! Menu della griglia Live Loops come in Logic Pro 12.3: menu locali Modifica, Funzioni e Vista
//! con la griglia in primo piano (`ax/menu/locale_IT_liveloops_*.json`) e menu contestuale della
//! cella vuota (`contestuale_IT_liveloops_cella_vuota.json`). Lo stesso codice disegna i menu,
//! li registra per i test di parità e risponde alle scorciatoie (`Mb`).

use crate::app::SonoraApp;
use crate::keys::Action as A;
use crate::menumodel::Mb;
use eframe::egui::Key;
use engine::lang::tx;
use engine::{CellType, LiveCell};

/// Scorciatoia di Logic come la mostra Sonora: ⌃ e ⌥ diventano Alt, ⌘ e ⌃ diventano Ctrl
/// (stessa conversione dei test di parità).
fn lk(k: Key, shift: bool, opt: bool, ctl: bool, cmd: bool) -> String {
    crate::keys::Binding::new(k, cmd || ctl, shift, opt || ctl).text()
}

/// Celle selezionate con contenuto.
fn full_cells(app: &SonoraApp) -> Vec<(usize, u64)> {
    let mut v: Vec<(usize, u64)> = app.ll_multi.clone();
    if let Some(c) = app.ll_selected_cell {
        if !v.contains(&c) {
            v.push(c);
        }
    }
    v.retain(|&(s, t)| app.project.live_grid.scenes.get(s).and_then(|x| x.cells.get(&t)).is_some_and(|c| c.content.is_some()));
    v
}

fn content_of(app: &SonoraApp, cells: &[(usize, u64)]) -> Vec<engine::Region> {
    cells.iter().filter_map(|&(s, t)| app.project.live_grid.scenes[s].cells[&t].content.as_deref().cloned()).collect()
}

/// Cella vuota selezionata e tipo della sua traccia: (scena, traccia, audio, Session Player).
fn empty_sel(app: &SonoraApp) -> Option<(usize, u64, bool, bool)> {
    let (s, t) = app.ll_selected_cell?;
    let empty = app.project.live_grid.scenes.get(s).is_none_or(|sc| sc.cells.get(&t).is_none_or(|c| c.content.is_none()));
    let tr = app.project.track(t)?;
    empty.then(|| (s, t, tr.is_audio(), tr.session_player().is_some()))
}

// ------------------------------------------------------------------ Modifica

/// Modifica (locale_IT_liveloops_Modifica.json): il menu Modifica della barra con le voci
/// riferite alle celle.
pub fn edit_mb(app: &mut SonoraApp, m: &mut Mb) {
    crate::menubar::edit_live_loops_local(app, m);
}

// ------------------------------------------------------------------ Funzioni

/// Funzioni (locale_IT_liveloops_Funzioni.json).
pub fn functions_mb(app: &mut SonoraApp, m: &mut Mb) {
    let es = empty_sel(app);
    let inst = es.is_some_and(|(_, _, audio, _)| !audio);
    if m.item(inst, tx("Crea cella MIDI", "Create MIDI Cell"), "") {
        crate::liveloops::create_selected(app, CellType::Midi);
    }
    if m.item(inst, tx("Crea cella motivo", "Create Pattern Cell"), "") {
        crate::liveloops::create_selected(app, CellType::Pattern);
    }
    if m.item(es.is_some_and(|e| e.3), tx("Crea cella Session Player", "Create Session Player Cell"), "") {
        crate::liveloops::create_selected(app, CellType::SessionPlayer);
    }
    m.sep();
    let cells = full_cells(app);
    let has = !cells.is_empty();
    let regs = content_of(app, &cells);
    let audio = regs.iter().any(|r| r.audio.is_some());
    let midi = regs.iter().any(|r| r.audio.is_none());
    if m.cmd(app, has, tx("Rinomina regioni/celle/scene", "Rename Regions/Cells/Scenes"), A::RenameRegion) {
        if let Some(&(s, t)) = cells.first() {
            crate::liveloops::start_rename(app, s, t);
        }
    }
    if m.cmd(app, has, tx("Assegna nomi alle regioni/celle in base al nome della traccia", "Name Regions/Cells by Track Name"), A::NameRegionsByTrack) {
        crate::liveloops::name_by_track(app, &cells);
    }
    if m.item(has, tx("Assegna nome alla traccia in base al nome della regione/cella", "Name Track by Region/Cell Name"), &lk(Key::N, true, true, false, true)) {
        for &(s, t) in &cells {
            let name = app.project.live_grid.scenes[s].cells[&t].content.as_ref().map(|r| r.name.clone()).unwrap_or_default();
            if let Some(tr) = app.project.track_mut(t) {
                tr.name = name;
            }
        }
    }
    if m.cmd(app, has, tx("Colora regioni/celle in base al colore della traccia", "Color Regions/Cells by Track Color"), A::ColorByTrack) {
        crate::liveloops::color_by_track(app, &cells);
    }
    if m.cmd(app, has, tx("Colora traccia in base al colore della regione/cella", "Color Track by Region/Cell Color"), A::ColorTracksByRegion) {
        for &(s, t) in &cells {
            if let Some(c) = app.project.live_grid.scenes[s].cells[&t].content.as_ref().and_then(|r| r.p.color) {
                if let Some(tr) = app.project.track_mut(t) {
                    tr.color = c;
                }
            }
        }
    }
    m.sep();
    // Elaborazione e dissolvenze: agiscono sulla regione della cella audio selezionata (la cella
    // selezionata è la regione selezionata, vedi `select_cell`).
    m.run(app, audio, tx("Elaborazione sulla selezione…", "Selection-Based Processing…"), A::SelectionProcessing);
    if m.item(audio && app.sbp.is_some(), tx("Applica di nuovo elaborazione sulla selezione", "Apply Selection-Based Processing Again"), &lk(Key::P, false, true, true, false)) {
        app.run_action(&m.ctx(), A::SelectionProcessingAgain);
    }
    if m.item(audio, tx("Rimuovi silenzio dalla regione audio…", "Remove Silence from Audio Region…"), &lk(Key::X, false, false, true, false)) {
        app.run_action(&m.ctx(), A::RemoveSilence);
    }
    if has {
        // Celle selezionate: «Normalizza guadagno cella…» (manuale 13), sulle celle audio.
        if m.cmd(app, audio, tx("Normalizza guadagno cella…", "Normalize Cell Gain…"), A::NormalizeRegionGain) {
            crate::llops::open_normalize_cells(app);
        }
    } else {
        m.run(app, audio, tx("Normalizza guadagno regione…", "Normalize Region Gain…"), A::NormalizeRegionGain);
    }
    if m.item(audio && app.arr.normalize_last.is_some(), tx("Applica di nuovo “Normalizza guadagno regione”", "Apply Normalize Region Gain Again"), &lk(Key::G, false, false, true, false)) {
        crate::arrcmds::normalize_again(app);
    }
    if m.item(audio, tx("Applica dissolvenza incrociata di default", "Apply Default Crossfade"), &lk(Key::X, false, true, true, false)) {
        app.run_action(&m.ctx(), A::ApplyDefaultCrossfade);
    }
    m.run(app, audio && app.arr.last_fade.is_some(), tx("Applica di nuovo ultima dissolvenza modificata", "Apply Last Edited Fade Again"), A::ApplyLastFade);
    for (k, l) in [(0u8, tx("Rimuovi dissolvenze", "Remove Fades")), (1, tx("Rimuovi dissolvenza in entrata", "Remove Fade In")), (2, tx("Rimuovi dissolvenza incrociata", "Remove Crossfade")), (3, tx("Rimuovi dissolvenza in uscita", "Remove Fade Out"))] {
        if m.item(audio, l, "") {
            crate::arrmenus::remove_fades(app, k);
        }
    }
    if m.item(audio, tx("Mostra file audio in Esplora file", "Show Audio File in File Explorer"), &lk(Key::R, true, false, false, true)) {
        crate::arrmenus::show_audio_file(app);
    }
    m.sep();
    m.sub(true, tx("Parametri regione MIDI", "MIDI Region Parameters"), |m| {
        // Logic la tiene attiva anche senza celle MIDI (dump con una cella audio vuota).
        if m.item(true, tx("Applica quantizzazione in modo permanente", "Apply Quantization Permanently"), &lk(Key::Q, false, false, true, false)) {
            app.run_action(&m.ctx(), A::ApplyQuantization);
        }
        if m.item(midi, tx("Applica tutti i parametri in modo permanente", "Apply All Parameters Permanently"), &lk(Key::N, false, false, true, false)) {
            app.run_action(&m.ctx(), A::ApplyParamsPermanently);
        }
        if m.item(midi, tx("Applica tutto tranne il canale", "Apply All except Channel"), "") {
            app.run_action(&m.ctx(), A::ApplyParamsPermanently);
        }
        if m.item(midi, tx("Applica tutto tranne il canale e il ritardo", "Apply All except Channel and Delay"), "") {
            app.run_action(&m.ctx(), A::ApplyParamsExceptDelay);
        }
    });
    m.sub(true, tx("Trasformazione MIDI", "MIDI Transform"), |m| {
        for (k, (it, en)) in XF.iter().enumerate() {
            if m.item(midi, tx(it, en), "") {
                apply_xf(app, &cells, k);
            }
        }
    });
    m.sub(true, tx("Alias regione", "Region Alias"), |m| {
        m.item(false, tx("Crea alias", "Make Alias"), "");
        m.item(false, tx("Riassegna alias", "Re-Assign Alias"), "");
        m.item(false, tx("Converti alias in copia", "Convert Alias to a Real Copy"), &lk(Key::A, false, false, true, false));
        m.sep();
        m.item(false, tx("Seleziona regione originale", "Select Original Region"), "");
        m.item(false, tx("Seleziona alias della regione", "Select All Aliases of Region"), "");
        m.sep();
        // Le celle non hanno alias: le voci restano spente come nel dump.
        m.item(false, tx("Seleziona alias senza originale", "Select Orphan Aliases"), "");
        m.item(false, tx("Elimina alias senza originale", "Delete Orphan Aliases"), "");
    });
    if m.item(midi, tx("Inserisci impostazioni MIDI dello strumento come eventi", "Insert Instrument MIDI Settings as Events"), "") {
        for r in &regs {
            crate::pianomenus::insert_instrument_settings(app, r.id);
        }
    }
    m.sep();
    for (on, l, k) in [(true, tx("Blocca posizione SMPTE", "Lock SMPTE Position"), Key::PageDown), (false, tx("Sblocca posizione SMPTE", "Unlock SMPTE Position"), Key::PageUp)] {
        if m.item(has, l, &lk(k, false, false, false, true)) {
            for &(s, t) in &cells {
                if let Some(r) = app.project.live_grid.scenes[s].cells.get_mut(&t).and_then(|c| c.content.as_deref_mut()) {
                    r.smpte_locked = on;
                }
            }
        }
    }
    m.sep();
    m.sub(true, tx("Cartella", "Folder"), |m| {
        m.run(app, true, tx("Crea cartella", "Pack Folder"), A::PackFolder);
        m.item(false, tx("Comprimi cartella di registrazioni", "Pack Take Folder"), &lk(Key::F, false, true, true, true));
        m.sep();
        m.item(false, tx("Estrai cartella in nuove tracce", "Unpack Folder to New Tracks"), &lk(Key::U, true, false, true, true));
        m.item(false, tx("Estrai cartella in tracce esistenti", "Unpack Folder to Existing Tracks"), &lk(Key::U, false, false, true, true));
    });
}

/// Trasformazione MIDI ▸ (nomi del dump, nell'ordine).
const XF: [(&str, &str); 18] = [
    ("Velocity fissa", "Fixed Velocity"),
    ("Tono casuale", "Random Pitch"),
    ("Velocity casuale", "Random Velocity"),
    ("Tono, velocity, lunghezza casuali", "Random Pitch, Velocity, Length"),
    ("Crescendo", "Crescendo"),
    ("Scala pitch bend 14 bit", "Scale 14 Bit Pitch Bend"),
    ("Velocità doppia", "Double Speed"),
    ("Velocità al 50%", "Half Speed"),
    ("Umanizza", "Humanize"),
    ("Inverti posizione", "Reverse Position"),
    ("Inverti tono", "Reverse Pitch"),
    ("Trasposizione", "Transposition"),
    ("Velocity esponenziale", "Exponential Velocity"),
    ("Limitatore velocity", "Velocity Limiter"),
    ("Lunghezza nota fissa", "Fixed Note Length"),
    ("Lunghezza massima nota", "Maximum Note Length"),
    ("Lunghezza minima nota", "Minimum Note Length"),
    ("Quantizza lunghezza note", "Quantize Note Length"),
];

/// Applica il preset `k` di Trasformazione MIDI alle note delle celle MIDI.
pub fn apply_xf(app: &mut SonoraApp, cells: &[(usize, u64)], k: usize) {
    use crate::midixform::{self as mx, Defaults as D};
    for &(s, t) in cells {
        let Some(r) = app.project.live_grid.scenes.get_mut(s).and_then(|x| x.cells.get_mut(&t)).and_then(|c| c.content.as_deref_mut()) else { continue };
        if r.audio.is_some() {
            continue;
        }
        let all: Vec<usize> = (0..r.notes.len()).collect();
        let n = &mut r.notes;
        match k {
            0 => mx::fixed_velocity(n, &all, D::VELOCITY),
            1 => mx::random_pitch(n, &all, D::PITCH_LO, D::PITCH_HI),
            2 => mx::random_velocity(n, &all, D::VEL_LO, D::VEL_HI),
            3 => mx::random_all(n, &all, D::PITCH_LO, D::PITCH_HI, D::VEL_LO, D::VEL_HI, D::NOTE_LEN_MIN, D::NOTE_LEN),
            4 => mx::crescendo(n, &all, D::CRESC_START, D::CRESC_END),
            5 => mx::scale_14bit_pitch_bend(n, &all, 1.0),
            6 => mx::double_speed(n, &all),
            7 => mx::half_speed(n, &all),
            8 => mx::humanize(n, &all, D::HUMANIZE_POS, D::HUMANIZE_VEL, D::HUMANIZE_LEN),
            9 => mx::reverse_position(n, &all),
            10 => mx::reverse_pitch(n, &all),
            11 => mx::transposition(n, &all, D::TRANSPOSE),
            12 => mx::exponential_velocity(n, &all, D::EXP_CURVE),
            13 => mx::velocity_limiter(n, &all, D::VEL_LO, D::VEL_HI),
            14 => mx::fixed_note_length(n, &all, D::NOTE_LEN),
            15 => mx::maximum_note_length(n, &all, D::NOTE_LEN_MAX),
            16 => mx::minimum_note_length(n, &all, D::NOTE_LEN_MIN),
            _ => mx::quantize_note_length(n, &all, D::GRID),
        }
    }
}

// ------------------------------------------------------------------ Vista

/// Vista (locale_IT_liveloops_Vista.json).
pub fn view_mb(app: &mut SonoraApp, m: &mut Mb) {
    m.sub(true, tx("Link", "Link"), |m| {
        for (k, l) in [tx("Non attivo", "Off"), tx("Stesso livello", "Same Level"), tx("Contenuto", "Content")].iter().enumerate() {
            if m.check(true, app.ll.link == k as u8, l, "") {
                app.ll.link = k as u8;
            }
        }
    });
    m.run(app, true, tx("Zoom traccia in evidenza", "Zoom Focused Track"), A::ZoomFocusedTrack);
    let zoomed = app.project.tracks.iter().any(|t| (t.zoom - 1.0).abs() > 1e-3);
    m.run(app, zoomed, tx("Reimposta zoom traccia individuale", "Reset Individual Track Zoom"), A::TrackZoomReset);
    m.sep();
    m.item(false, "Live Loops", "");
    if m.check(true, app.ll.square, tx("Tenta di mantenere le celle quadrate durante lo zoom", "Try to Keep Cells Square While Zooming"), "") {
        app.ll.square = !app.ll.square;
        if app.ll.square {
            app.ll.hzoom = false;
        }
    }
    if m.check(true, app.ll.start_offset, tx("Mostra posizioni iniziali come scarto", "Show Start Positions as Offset"), "") {
        app.ll.start_offset = !app.ll.start_offset;
    }
    if m.check(true, app.ll.len_as_pos, tx("Mostra lunghezza come posizione", "Show Length as Position"), "") {
        app.ll.len_as_pos = !app.ll.len_as_pos;
    }
    m.sub(true, tx("Risoluzione posizione e lunghezza", "Position and Length Resolution"), |m| {
        for (k, l) in [tx("Solo misure", "Bars Only"), tx("Misure e battiti", "Bars and Beats"), tx("Misure, battiti e divisione", "Bars, Beats, and Division"), tx("Misure, battiti, divisione e tick", "Bars, Beats, Division, and Ticks")].iter().enumerate() {
            if m.check(true, app.ll.res == k as u8, l, "") {
                app.ll.res = k as u8;
            }
        }
    });
    m.sep();
    m.item(false, tx("Tracce", "Tracks"), "");
    if m.check(true, app.arr.secondary_ruler, tx("Righello secondario", "Secondary Ruler"), &lk(Key::R, false, true, true, true)) {
        app.arr.secondary_ruler = !app.arr.secondary_ruler;
    }
    if m.check(true, app.arr.marquee_ruler, tx("Righello selezione a cornice", "Marquee Ruler"), "") {
        app.arr.marquee_ruler = !app.arr.marquee_ruler;
    }
    if m.check(true, !app.arr.no_grid, tx("Griglia", "Grid Lines"), "") {
        app.arr.no_grid = !app.arr.no_grid;
    }
    if m.check(true, app.arr.marker_lines, tx("Linee dei marcatori", "Marker Lines"), "") {
        app.arr.marker_lines = !app.arr.marker_lines;
    }
    if m.cmd_check(app, true, app.win.scroll_in_play, tx("Riproduzione con scorrimento", "Scroll in Play"), A::ScrollInPlay) {
        app.win.scroll_in_play = !app.win.scroll_in_play;
    }
    m.sep();
    m.item(false, tx("Regioni", "Regions"), "");
    if m.check(true, !app.arr.hide_chords, tx("Accordi", "Chords"), "") {
        app.arr.hide_chords = !app.arr.hide_chords;
    }
    if m.check(true, app.arr.show_created, tx("Mostra data di creazione", "Show Creation Date"), "") {
        app.arr.show_created = !app.arr.show_created;
    }
    if m.check(true, app.arr.show_modified, tx("Mostra data di ultima modifica", "Show Last Modified Date"), "") {
        app.arr.show_modified = !app.arr.show_modified;
    }
}

// ------------------------------------------------------------------ cella vuota

/// Menu contestuale di una cella vuota (contestuale_IT_liveloops_cella_vuota.json; su una traccia
/// di strumento le voci Crea sono quelle della cella MIDI/motivo/Session Player).
pub fn empty_cell_mb(app: &mut SonoraApp, m: &mut Mb, scene: usize, track: u64) {
    let (audio, sp) = app.project.track(track).map(|t| (t.is_audio(), t.session_player().is_some())).unwrap_or((true, false));
    if audio {
        if m.cmd(app, true, tx("Aggiungi file audio…", "Add Audio File…"), A::ImportAudio) {
            add_audio_file(app, scene, track);
        }
        if m.item(true, tx("Crea cella", "Create Cell"), "") {
            create_empty_audio_cell(app, scene, track);
        }
    } else {
        for (ct, label) in [(CellType::Midi, tx("Crea cella MIDI", "Create MIDI Cell")), (CellType::Pattern, tx("Crea cella motivo", "Create Pattern Cell"))] {
            if m.item(true, label, "") {
                app.ll_selected_cell = Some((scene, track));
                crate::liveloops::create_selected(app, ct);
            }
        }
        if sp && m.item(true, tx("Crea cella Session Player", "Create Session Player Cell"), "") {
            app.ll_selected_cell = Some((scene, track));
            crate::liveloops::create_selected(app, CellType::SessionPlayer);
        }
    }
    if m.cmd(app, true, tx("Registra nella cella", "Record into Cell"), A::LiveLoops(18)) {
        crate::liveloops::start_record(app, scene, track);
    }
    let clip = !app.ll.clip.is_empty() || app.ll_clipboard.is_some();
    if m.cmd(app, clip, tx("Incolla", "Paste"), A::Paste) {
        crate::liveloops::paste_cells(app, scene, track);
    }
    m.sep();
    let no_stop = app.project.live_grid.scenes.get(scene).is_some_and(|s| s.no_stop.contains(&track));
    if m.check(true, !no_stop, tx("Interrompi riproduzione cella", "Stop Cell Playback"), "") {
        if let Some(s) = app.project.live_grid.scenes.get_mut(scene) {
            if no_stop {
                s.no_stop.remove(&track);
            } else {
                s.no_stop.insert(track);
            }
        }
    }
    m.sub(true, tx("Registrazione", "Recording"), |m| record_mb(app, m, &[(scene, track)], !audio));
}

/// Registrazione ▸ Modalità / Lunghezza registrazione / Azione fine registrazione (ordine e
/// nomi del menu di Logic; Unisci solo per gli strumenti software, come nel manuale).
pub fn record_mb(app: &mut SonoraApp, m: &mut Mb, cells: &[(usize, u64)], midi: bool) {
    let Some(&(scene, track)) = cells.first() else { return };
    let o = app.project.live_grid.scenes.get(scene).and_then(|s| s.cells.get(&track)).map(|c| c.opts.clone()).unwrap_or_default();
    let mut pick: Option<Box<dyn Fn(&mut engine::CellOpts)>> = None;
    m.sub(true, tx("Modalità", "Mode"), |m| {
        let modes: &[(u8, &str)] = if midi { &[(2, tx("Sostituisci", "Replace")), (1, tx("Unisci", "Merge")), (0, tx("Registrazioni", "Takes"))] } else { &[(2, tx("Sostituisci", "Replace")), (0, tx("Registrazioni", "Takes"))] };
        for &(k, l) in modes {
            if m.check(true, o.rec_mode == k, l, "") {
                pick = Some(Box::new(move |x| x.rec_mode = k));
            }
        }
    });
    m.sub(true, tx("Lunghezza registrazione", "Rec-Length"), |m| {
        for (k, l) in [(2u8, tx("Lunghezza cella", "Cell Length")), (0, tx("Automatico (misure)", "Automatic (Bars)")), (1, tx("Automatico (battiti)", "Automatic (Beats)"))] {
            if m.check(true, o.rec_len_mode == k, l, "") {
                pick = Some(Box::new(move |x| x.rec_len_mode = k));
            }
        }
    });
    m.sub(true, tx("Azione fine registrazione", "Rec-End Action"), |m| {
        for (k, l) in [(0u8, tx("Riproduci cella", "Play Cell")), (1, tx("Continua registrazione", "Continue Recording"))] {
            if m.check(true, o.at_rec_end == k, l, "") {
                pick = Some(Box::new(move |x| x.at_rec_end = k));
            }
        }
    });
    if let Some(f) = pick {
        // Le opzioni valgono anche per una cella vuota (prima della registrazione).
        for &(s, t) in cells {
            if let Some(sc) = app.project.live_grid.scenes.get_mut(s) {
                let c = sc.cells.entry(t).or_insert_with(|| LiveCell { cell_type: if midi { CellType::Midi } else { CellType::Audio }, region_id: None, queued: false, playing: false, recording: false, content: None, opts: Default::default(), takes: Vec::new() });
                f(&mut c.opts);
            }
        }
    }
}

/// Crea cella (traccia audio): cella audio definita ma ancora senza contenuto, con le opzioni di
/// registrazione pronte (Cella audio vuota nell'Inspector).
pub fn create_empty_audio_cell(app: &mut SonoraApp, scene: usize, track: u64) {
    crate::liveloops::ensure_scene(app, scene);
    if let Some(sc) = app.project.live_grid.scenes.get_mut(scene) {
        sc.cells.entry(track).or_insert_with(|| LiveCell { cell_type: CellType::Audio, region_id: None, queued: false, playing: false, recording: false, content: None, opts: Default::default(), takes: Vec::new() });
    }
    app.ll_selected_cell = Some((scene, track));
    app.ll_multi = vec![(scene, track)];
}

/// Aggiungi file audio… (manuale: «Control-click an empty audio cell and choose Add Audio
/// File»): il file scelto diventa il contenuto della cella.
pub fn add_audio_file(app: &mut SonoraApp, scene: usize, track: u64) {
    let Some(f) = crate::ctlsurf::file_dialog().add_filter(tx("File audio", "Audio Files"), crate::audiopool::EXTENSIONS).pick_file() else { return };
    add_audio_path(app, scene, track, &f);
}

/// Importa `path` nella cella: il file entra nel progetto come regione, che passa nella cella.
pub fn add_audio_path(app: &mut SonoraApp, scene: usize, track: u64, path: &std::path::Path) -> bool {
    let before: Vec<u64> = app.project.track(track).map(|t| t.regions.iter().map(|r| r.id).collect()).unwrap_or_default();
    let name = app.project.track(track).map(|t| t.name.clone());
    app.import_audio_files(&[path.to_path_buf()], Some(track), 0);
    // L'importazione rinomina la traccia audio vuota: con la cella il nome resta.
    if let (Some(n), Some(t)) = (name, app.project.track_mut(track)) {
        t.name = n;
    }
    let Some(new) = app.project.track(track).and_then(|t| t.regions.iter().find(|r| !before.contains(&r.id) && r.audio.is_some()).cloned()) else { return false };
    if let Some(t) = app.project.track_mut(track) {
        t.regions.retain(|r| r.id != new.id);
    }
    crate::liveloops::ensure_scene(app, scene);
    crate::liveloops::drop_region_value(app, scene, track, &new);
    true
}

#[cfg(test)]
mod tests {
    use crate::app::SonoraApp;
    use crate::menumodel::parity::{base_app, diff_context, diff_local, none};
    use crate::menumodel::{Mb, Node};

    /// Condizione dei dump: griglia Live Loops in primo piano, cella vuota (Audio 1, scena 1)
    /// selezionata, passo di annullamento «Crea griglia Live Loops».
    fn ll_app() -> (SonoraApp, u64) {
        let mut app = base_app();
        let before = app.project.clone();
        app.show_live_loops = true;
        crate::liveloops::ensure_scenes(&mut app);
        app.undo.clear();
        app.undo.push(before);
        let t = app.project.tracks[0].id;
        crate::liveloops::select_cell(&mut app, 0, t);
        app.ll_multi = vec![(0, t)];
        app.ll.focus = true;
        app.kfocus = "live_loops";
        (app, t)
    }

    fn rec(app: &mut SonoraApp, f: impl FnOnce(&mut SonoraApp, &mut Mb)) -> Vec<Node> {
        let mut m = Mb::rec();
        f(app, &mut m);
        m.rec
    }

    fn check(name: &str, d: Vec<String>) {
        for l in &d {
            eprintln!("{name}: {l}");
        }
        assert!(d.is_empty(), "{name}: {} differenze", d.len());
    }

    #[test]
    fn menu_locali_live_loops_come_logic() {
        let (mut app, _) = ll_app();
        // Progetto dell'audit 13: ciclo acceso (1…5).
        app.project.loop_enabled = true;
        let n = rec(&mut app, super::edit_mb);
        let mut ex = none();
        // Come nel test della barra dei menu: progetto del dump con strumenti, pila somma e
        // regioni (qui una sola traccia audio vuota).
        ex.en.extend([" > Seleziona tracce > Strumento", " > Seleziona tracce > Pila somma", " > Converti > Separa per componente"]);
        // Il dump legge il sottomenu spento Taglia (Trim) come voce senza figli.
        ex.extra.push(" > Taglia");
        check("Modifica", diff_local("liveloops_Modifica", &n, &ex));
        let n = rec(&mut app, super::functions_mb);
        check("Funzioni", diff_local("liveloops_Funzioni", &n, &none()));
        let n = rec(&mut app, super::view_mb);
        check("Vista", diff_local("liveloops_Vista", &n, &none()));
    }

    /// Logic 13: contestuale della cella piena (cella motivo su una traccia di strumento, trascritto
    /// dai PNG). I sottomenu di terzo livello di Riproduzione non sono stati aperti nell'audit.
    #[test]
    fn menu_contestuale_cella_piena_come_logic() {
        let (mut app, _) = ll_app();
        app.new_track_below(engine::InstrumentKind::Synth);
        let t = app.selected_track.unwrap();
        crate::liveloops::ensure_scenes(&mut app);
        app.ll_selected_cell = Some((0, t));
        crate::liveloops::create_selected(&mut app, engine::CellType::Pattern);
        crate::liveloops::select_cell(&mut app, 0, t);
        app.ll_multi = vec![(0, t)];
        let n = rec(&mut app, |a, m| crate::liveloops::full_cell_mb(a, m, 0, t));
        assert_eq!(n.iter().filter(|x| !x.sep).count(), 9, "voci di primo livello");
        let mut ex = none();
        for g in [" > Riproduzione > Velocità", " > Riproduzione > Inizio quantizzazione", " > Riproduzione > Quantizza fino all’inizio del loop", " > Riproduzione > Modalità attivazione", " > Riproduzione > Riproduci da", " > Registrazione"] {
            ex.gaps.push(g);
            ex.extra.push(g);
        }
        check("Cella piena", diff_context("liveloops_cella_piena", &n, &ex));
    }

    /// Logic 13: contestuale della scena (clic destro sul pulsante della scena 1, trascritto dai PNG).
    /// I sottomenu di Imposta tutte le attivazioni scena non sono stati aperti nell'audit.
    #[test]
    fn menu_contestuale_scena_come_logic() {
        let (mut app, _) = ll_app();
        let n = rec(&mut app, |a, m| {
            crate::liveloops::scene_mb(a, m, 0);
        });
        let mut ex = none();
        for g in [" > Imposta tutte le attivazioni scena > Inizio quantizzazione", " > Imposta tutte le attivazioni scena > Modalità attivazione"] {
            ex.gaps.push(g);
            ex.extra.push(g);
        }
        check("Scena", diff_context("liveloops_scena", &n, &ex));
        // Comportamento: Inizio quantizzazione e Modalità attivazione della scena, poi per tutte.
        let pick = |app: &mut SonoraApp, s: usize, path: &[&str]| {
            let mut m = Mb::pick(path);
            let a = crate::liveloops::scene_mb(app, &mut m, s);
            assert!(m.hit, "{path:?}");
            a
        };
        pick(&mut app, 0, &["Inizio quantizzazione", "4 misure"]);
        assert_eq!(app.project.live_grid.scenes[0].quantize, 4);
        assert_eq!(app.project.live_grid.scenes[1].quantize, 255);
        pick(&mut app, 1, &["Modalità attivazione", "Avvia/Interrompi"]);
        assert_eq!(app.project.live_grid.scenes[1].trigger, 0);
        pick(&mut app, 0, &["Imposta tutte le attivazioni scena", "Modalità attivazione", "Momentaneo"]);
        assert!(app.project.live_grid.scenes.iter().all(|s| s.trigger == 2));
        pick(&mut app, 0, &["Imposta tutte le attivazioni scena", "Inizio quantizzazione", "Globale"]);
        assert!(app.project.live_grid.scenes.iter().all(|s| s.quantize == 255));
        let n = app.project.live_grid.scenes.len();
        pick(&mut app, 2, &["Inserisci scena vuota"]);
        assert_eq!(app.project.live_grid.scenes.len(), n + 1);
        assert!(matches!(pick(&mut app, 2, &["Elimina"]), Some(crate::liveloops::SceneAction::Delete(v)) if v == vec![2]));
    }

    #[test]
    fn menu_contestuale_cella_vuota_come_logic() {
        let (mut app, t) = ll_app();
        let n = rec(&mut app, |a, m| super::empty_cell_mb(a, m, 0, t));
        check("Cella vuota", diff_context("liveloops_cella_vuota", &n, &none()));
    }

    #[test]
    fn opzioni_di_registrazione_dal_menu_della_cella() {
        let (mut app, t) = ll_app();
        // Predefinite: Registrazioni, Automatico (misure), Riproduci cella (dump).
        let o = engine::CellOpts::default();
        assert_eq!((o.rec_mode, o.rec_len_mode, o.at_rec_end), (0, 0, 0));
        // Scelta di Lunghezza cella e Continua registrazione sulla cella vuota: la cella nasce con
        // le opzioni (le voci si scelgono in modo tastiera con un Mb registrato a mano).
        super::create_empty_audio_cell(&mut app, 0, t);
        let c = app.project.live_grid.scenes[0].cells.get_mut(&t).unwrap();
        c.opts.rec_len_mode = 2;
        c.opts.at_rec_end = 1;
        let n = rec(&mut app, |a, m| super::empty_cell_mb(a, m, 0, t));
        let reg = n.iter().find(|x| x.title == "Registrazione").unwrap().sub.as_ref().unwrap();
        let len = reg[1].sub.as_ref().unwrap();
        assert!(len[0].mark && !len[1].mark, "Lunghezza cella spuntata");
        let end = reg[2].sub.as_ref().unwrap();
        assert!(end[1].mark, "Continua registrazione spuntata");
        // Su una traccia di strumento la modalità Unisci c'è (manuale: solo strumenti software).
        app.new_track_below(engine::InstrumentKind::Synth);
        let s = app.selected_track.unwrap();
        let n = rec(&mut app, |a, m| super::empty_cell_mb(a, m, 0, s));
        let reg = n.iter().find(|x| x.title == "Registrazione").unwrap().sub.as_ref().unwrap();
        let modes: Vec<&str> = reg[0].sub.as_ref().unwrap().iter().map(|x| x.title.as_str()).collect();
        assert_eq!(modes, ["Sostituisci", "Unisci", "Registrazioni"]);
        assert_eq!(n[0].title, "Crea cella MIDI");
    }

    #[test]
    fn aggiungi_file_audio_riempie_la_cella() {
        let (mut app, t) = ll_app();
        let wav = std::path::Path::new("/home/claude/sonora/tono.wav");
        if !wav.exists() {
            return;
        }
        let name = app.project.track(t).unwrap().name.clone();
        assert!(super::add_audio_path(&mut app, 2, t, wav));
        let c = &app.project.live_grid.scenes[2].cells[&t];
        assert!(c.content.as_ref().is_some_and(|r| r.audio.is_some()));
        assert!(app.project.track(t).unwrap().regions.is_empty(), "la regione passa nella cella");
        assert_eq!(app.project.track(t).unwrap().name, name);
    }
}
