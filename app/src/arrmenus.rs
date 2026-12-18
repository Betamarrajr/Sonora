//! Menu locali dell'area tracce (Modifica · Funzioni · Vista) e menu contestuale delle regioni,
//! con la struttura e i nomi di Logic Pro 12.3. Le voci di Logic che riguardano funzioni delle
//! fasi successive (Live Loops, Session Player, Trasformazione MIDI…) sono presenti ma
//! disattivate.

use eframe::egui::{self, Ui};
use engine::lang::tx;
use engine::{Instrument, PPQ, Region, StackKind};

use crate::app::SonoraApp;
use crate::keys::Action as A;

fn act(ui: &mut Ui, app: &mut SonoraApp, label: &str, a: A) {
    act_en(ui, app, true, label, a);
}

fn act_en(ui: &mut Ui, app: &mut SonoraApp, en: bool, label: &str, a: A) {
    let sc = app.keys.text(a);
    if ui.add_enabled(en, crate::theme::btnw(ui, label).shortcut_text(sc)).clicked() {
        let ctx = ui.ctx().clone();
        app.run_action(&ctx, a);
        ui.close();
    }
}

/// Voce senza comando da tastiera: true se cliccata (chiude il menu).
fn item_sc(ui: &mut Ui, en: bool, label: &str, sc: &str) -> bool {
    let c = ui.add_enabled(en, crate::theme::btnw(ui, label).shortcut_text(sc)).clicked();
    if c {
        ui.close();
    }
    c
}

fn item(ui: &mut Ui, en: bool, label: &str) -> bool {
    let c = ui.add_enabled(en, crate::theme::btnw(ui, label)).clicked();
    if c {
        ui.close();
    }
    c
}

fn check(ui: &mut Ui, on: bool, label: &str, sc: String) -> bool {
    let c = ui.add(crate::theme::selb(ui, on, label).shortcut_text(sc)).clicked();
    if c {
        ui.close();
    }
    c
}

/// Voce di Logic per una funzione delle fasi successive.
fn later(ui: &mut Ui, label: &str) {
    ui.add_enabled(false, crate::theme::btnw(ui, label));
}

/// I tre menu locali in cima all'area tracce.
pub fn local_menus(app: &mut SonoraApp, ui: &mut Ui) {
    crate::theme::menu_btn(ui, format!("{} ⌄", tx("Modifica", "Edit")), |ui| edit_menu(app, ui));
    crate::theme::menu_btn(ui, format!("{} ⌄", tx("Funzioni", "Functions")), |ui| functions_menu(app, ui));
    crate::theme::menu_btn(ui, format!("{} ⌄", tx("Vista", "View")), |ui| view_menu(app, ui));
}

fn has_sel(app: &SonoraApp) -> bool {
    !app.selected_region_ids().is_empty()
}

pub fn sel_audio(app: &SonoraApp) -> bool {
    app.selected_region_ids().iter().any(|&r| app.region_ref(r).is_some_and(|g| g.audio.is_some()))
}

pub fn sel_midi(app: &SonoraApp) -> bool {
    app.selected_region_ids().iter().any(|&r| app.region_ref(r).is_some_and(|g| g.audio.is_none()))
}

// ------------------------------------------------------------------ Modifica

pub fn edit_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app);
    let clip = app.clipboard.is_some();
    act_en(ui, app, app.can_undo(), tx("Annulla", "Undo"), A::Undo);
    act_en(ui, app, app.can_redo(), tx("Ripristina", "Redo"), A::Redo);
    act(ui, app, tx("Cronologia annullamenti…", "Undo History…"), A::UndoHistory);
    if item(ui, true, tx("Elimina cronologia annullamenti", "Delete Undo History")) {
        app.undo.clear();
        app.redo.clear();
    }
    ui.separator();
    act(ui, app, tx("Taglia", "Cut"), A::Cut);
    act(ui, app, tx("Copia", "Copy"), A::Copy);
    act_en(ui, app, clip, tx("Incolla", "Paste"), A::Paste);
    act_en(ui, app, clip, tx("Incolla e sostituisci", "Paste Replace"), A::PasteReplace);
    act_en(ui, app, clip, tx("Incolla in posizione originale", "Paste at Original Position"), A::PasteOriginal);
    act(ui, app, tx("Elimina", "Delete"), A::Delete);
    act_en(ui, app, has, tx("Elimina e sposta", "Delete and Move"), A::DeleteAndMove);
    // Logic 13: il testo cambia con la selezione (selezione regione / ciclo).
    let cl = if has { tx("Copia selezione regione in scena Live Loops", "Copy Region Selection to Live Loops Scene") } else if app.project.loop_enabled { tx("Copia ciclo in scena Live Loops", "Copy Cycle to Live Loops Scene") } else { tx("Copia in scena Live Loops", "Copy to Live Loops Scene") };
    if crate::theme::btn(ui, cl).clicked() {
        crate::llops::copy_to_scene(app);
        ui.close();
    }
    ui.separator();
    crate::theme::menu_btn(ui, tx("Seleziona", "Select"), |ui| select_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Seleziona tracce", "Select Tracks"), |ui| select_tracks_menu(app, ui));
    ui.separator();
    let sc = app.keys.text(A::ShowFlex);
    if check(ui, app.show_flex, tx("Mostra Flex Pitch/Time", "Show Flex Pitch/Time"), sc) {
        app.show_flex = !app.show_flex;
    }
    ui.separator();
    crate::theme::menu_btn(ui, tx("Ripeti", "Repeat"), |ui| repeat_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Lunghezza", "Length"), |ui| length_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Suddividi", "Split"), |ui| split_menu(app, ui, None));
    crate::theme::menu_btn(ui, tx("Esegui bounce o unisci", "Bounce or Join"), |ui| bounce_join_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Sposta", "Move"), |ui| move_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Taglia", "Trim"), |ui| trim_menu(app, ui, sel_audio(app)));
    crate::theme::menu_btn(ui, tx("Converti", "Convert"), |ui| convert_menu(app, ui, sel_audio(app)));
    crate::theme::menu_btn(ui, tx("Allungamento tempo", "Time Stretch"), |ui| stretch_menu(app, ui));
    ui.separator();
    if crate::theme::btn(ui, tx("Copia eventi MIDI…", "Copy MIDI Events…")).clicked() {
        crate::copymidi::open(app);
        ui.close();
    }
    crate::theme::menu_btn(ui, tx("Elimina eventi MIDI", "Delete MIDI Events"), |ui| delete_midi_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Separa eventi MIDI", "Separate MIDI Events"), |ui| separate_midi_menu(app, ui));
    ui.separator();
    crate::theme::menu_btn(ui, tx("Taglia/Inserisci tempo", "Cut/Insert Time"), |ui| cut_insert_time_menu(app, ui));
    ui.separator();
    crate::theme::menu_btn(ui, tx("Ritmo", "Tempo"), |ui| tempo_menu(app, ui, false));
    ui.separator();
    later(ui, tx("Apri in editor campioni esterno", "Open in External Sample Editor"));
    if item(ui, sel_audio(app), tx("Apri editor “Ritmo smart”", "Open Smart Tempo Editor")) {
        app.bottom = Some(crate::app::BottomTab::PianoRoll);
    }
}

pub fn select_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app);
    act(ui, app, tx("Tutto", "All"), A::SelectAll);
    act(ui, app, tx("Tutti gli elementi successivi", "All Following"), A::SelectAllFollowing);
    act(ui, app, tx("Tutti gli elementi successivi della stessa traccia", "All Following of Same Track"), A::SelectAllFollowingSameTrack);
    act(ui, app, tx("Tutto all’interno dei localizzatori", "All Inside Locators"), A::SelectInsideLocators);
    ui.separator();
    act(ui, app, tx("Regioni mute", "Muted Regions"), A::SelectMuted);
    act(ui, app, tx("Regioni sovrapposte", "Overlapped Regions"), A::SelectOverlapped);
    act_en(ui, app, has, tx("Regioni dello stesso colore", "Same-Colored Regions"), A::SelectSameColored);
    ui.separator();
    act(ui, app, tx("Regioni vuote", "Empty Regions"), A::SelectEmptyRegions);
    if item(ui, true, tx("Regioni agganciate al timecode SMPTE", "SMPTE-Locked Regions")) {
        let ids: Vec<(u64, u64)> = app.project.tracks.iter().flat_map(|t| t.regions.iter().filter(|r| r.smpte_locked).map(move |r| (t.id, r.id))).collect();
        app.clear_region_selection();
        for (t, r) in ids {
            app.toggle_region_selection(t, r);
        }
    }
    act_en(ui, app, has, tx("Regioni simili", "Similar Regions"), A::SelectSimilar);
    act_en(ui, app, has, tx("Regioni uguali", "Equal Regions"), A::SelectEqual);
    ui.separator();
    act(ui, app, tx("Regione successiva", "Next Region"), A::NextRegion);
    act(ui, app, tx("Regione precedente", "Previous Region"), A::PrevRegion);
    ui.separator();
    act(ui, app, tx("Deseleziona tutto", "Deselect All"), A::DeselectAll);
    if item(ui, true, tx("Deseleziona tracce globali", "Deselect Global Tracks")) {
        app.selected_marker = None;
        app.selected_chords.clear();
        app.selected_chord = None;
    }
    if item(ui, true, tx("Deseleziona fuori dai localizzatori", "Deselect Outside Locators")) {
        deselect_outside_locators(app);
    }
    act(ui, app, tx("Inverti selezione", "Invert Selection"), A::InvertSelection);
}

/// Toglie dalla selezione le regioni che non stanno (anche in parte) tra i localizzatori.
pub fn deselect_outside_locators(app: &mut SonoraApp) {
    let (l, r) = (app.project.loop_start, app.project.loop_end);
    let keep: Vec<u64> = app.selected_region_ids().into_iter().filter(|&id| app.region_ref(id).is_some_and(|g| g.start < r && g.end() > l)).collect();
    app.clear_region_selection();
    if let Some(&first) = keep.first() {
        if let Some(t) = app.track_of_region(first) {
            app.select_region(t, first);
        }
        app.region_sel = keep;
    }
}

/// Modifica ▸ Seleziona tracce ▸ (k = indice della voce).
pub fn select_tracks_menu(app: &mut SonoraApp, ui: &mut Ui) {
    for (k, l) in [
        (0u8, tx("Tutto", "All")),
        (1, tx("Non usate", "Unused")),
        (2, tx("Muto", "Mute")),
        (3, tx("In assolo", "Soloed")),
        (4, tx("Congelate", "Frozen")),
        (5, tx("Stesso colore", "Same Color")),
        (6, tx("Strumento", "Instrument")),
        (7, "MIDI"),
        (8, tx("Audio", "Audio")),
        (9, "Aux"),
        (10, "Sub/VCA"),
        (11, tx("Pila somma", "Summing Stack")),
        (12, tx("Pila cartella", "Folder Stack")),
        (13, tx("Cartella", "Folder")),
    ] {
        if k == 1 || k == 6 || k == 11 {
            ui.separator();
        }
        if item(ui, true, l) {
            select_tracks(app, k);
        }
    }
}

pub fn select_tracks(app: &mut SonoraApp, k: u8) {
    let color = app.selected_track.and_then(|t| app.project.track(t)).map(|t| t.color);
    let ids: Vec<u64> = app
        .project
        .tracks
        .iter()
        .filter(|t| !t.channel_only || matches!(k, 9 | 10))
        .filter(|t| match k {
            0 => true,
            1 => t.regions.is_empty(),
            2 => t.mute,
            3 => t.solo,
            4 => t.frozen.is_some(),
            5 => Some(t.color) == color,
            6 => matches!(t.instrument, Instrument::Synth(_) | Instrument::Drums(_) | Instrument::Plugin(_) | Instrument::SessionPlayer(_)) && t.ext_midi.is_none(),
            7 => t.ext_midi.is_some(),
            8 => matches!(t.instrument, Instrument::Audio(_)),
            9 => matches!(t.instrument, Instrument::Aux) && !t.vca,
            10 => t.vca,
            11 => t.stack == Some(StackKind::Summing),
            12 => t.stack == Some(StackKind::Folder),
            _ => t.folder,
        })
        .map(|t| t.id)
        .collect();
    if ids.is_empty() {
        app.status = tx("Nessuna traccia corrisponde", "No matching tracks").into();
        return;
    }
    app.selected_track = ids.first().copied();
    app.track_sel = ids;
}

fn repeat_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app);
    act_en(ui, app, has, tx("Una volta", "Once"), A::Duplicate);
    act_en(ui, app, has, tx("Multipli…", "Multiple…"), A::RepeatMultiple);
}

fn length_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app);
    act_en(ui, app, has, tx("Raddoppia", "Double"), A::LengthDouble);
    act_en(ui, app, has, tx("Dimezza", "Halve"), A::LengthHalve);
    act_en(ui, app, has, tx("Modifica…", "Change…"), A::LengthChange);
}

/// Suddividi ▸ (con una regione audio Flex anche le voci di suddivisione ai marcatori).
fn split_menu(app: &mut SonoraApp, ui: &mut Ui, flex_region: Option<u64>) {
    act(ui, app, tx("Regioni alla testina di riproduzione", "Regions at Playhead"), A::SplitAtPlayhead);
    act(ui, app, tx("Regioni in corrispondenza dei localizzatori", "Regions at Locators"), A::SplitByLocators);
    if let Some(rid) = flex_region {
        ui.separator();
        crate::flexview::slice_items(app, ui, rid);
    }
}

fn bounce_join_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app);
    act_en(ui, app, has, tx("Esegui bounce delle regioni in posizione…", "Bounce Regions in Place…"), A::BounceInPlace);
    act_en(ui, app, has, tx("Unisci", "Join"), A::Join);
    act_en(ui, app, has, tx("Unisci per tracce", "Join per Tracks"), A::JoinPerTrack);
}

fn move_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app);
    act_en(ui, app, has, tx("Sulla testina di riproduzione", "To Playhead"), A::MoveToPlayhead);
    act_en(ui, app, has, tx("Sulla posizione di registrazione", "To Recorded Position"), A::MoveToRecordedPosition);
    if item(ui, has, tx("Sul battito", "To Beat")) {
        move_to_beat(app, false);
    }
    if item(ui, has && sel_audio(app), tx("Primo transiente al battito più vicino", "First Transient to Nearest Beat")) {
        move_to_beat(app, true);
    }
    act_en(ui, app, has, tx("Sulla traccia in evidenza", "To Focused Track"), A::MoveToSelectedTrack);
    ui.separator();
    act_en(ui, app, has, tx("Ridistribuzione a sinistra", "Shuffle Left"), A::ShuffleLeft);
    act_en(ui, app, has, tx("Ridistribuzione a destra", "Shuffle Right"), A::ShuffleRight);
    ui.separator();
    act_en(ui, app, has, tx("Sposta a sinistra", "Nudge Left"), A::NudgeLeft);
    act_en(ui, app, has, tx("Sposta a destra", "Nudge Right"), A::NudgeRight);
    act_en(ui, app, has, tx("Scivolamento a sinistra", "Slip Left"), A::SlipLeft);
    act_en(ui, app, has, tx("Scivolamento a destra", "Slip Right"), A::SlipRight);
    act_en(ui, app, has, tx("Ruota a sinistra", "Rotate Left"), A::RotateLeft);
    act_en(ui, app, has, tx("Ruota a destra", "Rotate Right"), A::RotateRight);
    crate::theme::menu_btn(ui, tx("Imposta valore di spostamento su", "Set Nudge Value to"), |ui| crate::arrcmds::nudge_value_menu(app, ui));
}

/// Sposta ▸ Sul battito: l'inizio delle regioni va al battito più vicino; con `transient`, il
/// primo attacco della regione audio va al battito più vicino.
pub fn move_to_beat(app: &mut SonoraApp, transient: bool) {
    for id in app.selected_region_ids() {
        let Some(r) = app.region_ref(id).cloned() else { continue };
        let anchor = if transient {
            let Some(c) = r.audio.clone() else { continue };
            let Some(g) = crate::flexview::Geo::of(app, &r) else { continue };
            let tr = crate::flexview::transients_now(app, &c);
            match tr.first() {
                Some(&t) => g.tick_of_src(app, t as f64).max(0.0) as u64,
                None => r.start,
            }
        } else {
            r.start
        };
        let beat = ((anchor as f64 / PPQ as f64).round() as u64) * PPQ;
        let d = beat as i64 - anchor as i64;
        if let Some(g) = app.region_mut(id) {
            g.start = (g.start as i64 + d).max(0) as u64;
        }
    }
}

fn trim_menu(app: &mut SonoraApp, ui: &mut Ui, audio: bool) {
    let has = has_sel(app);
    act_en(ui, app, has, tx("Risolvi sovrapposizioni", "Remove Overlaps"), A::RemoveOverlaps);
    act(ui, app, tx("Riempi tra i localizzatori", "Fill within Locators"), A::FillWithinLocators);
    act(ui, app, tx("Ritaglia fuori dai localizzatori", "Crop Outside Locators"), A::CropOutsideLocators);
    ui.separator();
    if item(ui, has, tx("Inizio regione alla regione precedente", "Region Start to Previous Region")) {
        trim_to(app, Edge::StartPrevRegion);
    }
    if item(ui, has && audio, tx("Inizio regione al transiente precedente", "Region Start to Previous Transient")) {
        trim_to(app, Edge::StartPrevTransient);
    }
    if item(ui, has && audio, tx("Inizio regione al transiente successivo", "Region Start to Next Transient")) {
        trim_to(app, Edge::StartNextTransient);
    }
    ui.separator();
    act_en(ui, app, has, tx("Fine regione alla regione successiva", "Region End to Next Region"), A::TrimEndToNext);
    if item(ui, has && audio, tx("Fine regione al transiente precedente", "Region End to Previous Transient")) {
        trim_to(app, Edge::EndPrevTransient);
    }
    if item(ui, has && audio, tx("Fine regione al transiente successivo", "Region End to Next Transient")) {
        trim_to(app, Edge::EndNextTransient);
    }
    ui.separator();
    if item(ui, has, tx("Imposta inizio regione sulla misura", "Set Region Start to Bar")) {
        for id in app.selected_region_ids() {
            let Some(r) = app.region_ref(id).cloned() else { continue };
            let bar = app.project.snap_bar_floor(r.start);
            crate::timeline::trim_region_start(app, &r, bar);
        }
    }
    act_en(ui, app, has, tx("Imposta dimensioni ottimali della regione", "Set Optimal Region Sizes"), A::OptimalLengths);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Edge {
    StartPrevRegion,
    StartPrevTransient,
    StartNextTransient,
    EndPrevTransient,
    EndNextTransient,
}

/// Attacchi di tutto il file (in campioni), anche fuori dai bordi della regione.
fn file_transients(app: &mut SonoraApp, file: u64) -> Vec<u64> {
    if let Some(t) = app.pool.request_transients(file) {
        return t.iter().map(|s| *s as u64).collect();
    }
    let Some(d) = app.pool.files.get(&file).map(|l| l.data.clone()) else { return Vec::new() };
    engine::flex::detect_transients(&d).into_iter().map(|s| s as u64).collect()
}

pub fn trim_to(app: &mut SonoraApp, e: Edge) {
    for id in app.selected_region_ids() {
        let Some(r) = app.region_ref(id).cloned() else { continue };
        let Some(track) = app.track_of_region(id) else { continue };
        match e {
            Edge::StartPrevRegion => {
                let prev_end = app.project.track(track).and_then(|t| t.regions.iter().filter(|o| o.id != id && o.end() <= r.start).map(|o| o.end()).max()).unwrap_or(0);
                crate::timeline::trim_region_start(app, &r, prev_end);
            }
            _ => {
                let Some(c) = r.audio.clone() else { continue };
                let Some(g) = crate::flexview::Geo::of(app, &r) else { continue };
                let tr = file_transients(app, c.file);
                let ticks: Vec<u64> = tr.iter().map(|&s| g.tick_of_src(app, s as f64).max(0.0).round() as u64).collect();
                let target = match e {
                    Edge::StartPrevTransient => ticks.iter().copied().filter(|&t| t < r.start).max(),
                    Edge::StartNextTransient => ticks.iter().copied().filter(|&t| t > r.start && t < r.end()).min(),
                    Edge::EndPrevTransient => ticks.iter().copied().filter(|&t| t < r.end() && t > r.start).max(),
                    _ => ticks.iter().copied().filter(|&t| t > r.end()).min(),
                };
                let Some(t) = target else { continue };
                match e {
                    Edge::StartPrevTransient | Edge::StartNextTransient => crate::timeline::trim_region_start(app, &r, t),
                    _ => {
                        // La fine non va oltre il materiale del file.
                        let max_end = g.tick_of_src(app, (c.offset + c.frames) as f64).max(0.0) as u64;
                        let avail = app.project.audio_file(c.file).map(|f| g.tick_of_src(app, f.frames as f64).max(0.0) as u64).unwrap_or(max_end);
                        let end = t.min(avail.max(max_end));
                        crate::timeline::trim_region_end(app, &r, end);
                    }
                }
            }
        }
    }
}

fn convert_menu(app: &mut SonoraApp, ui: &mut Ui, audio: bool) {
    let has = has_sel(app);
    act_en(ui, app, has, tx("Loop in regioni", "Loops to Regions"), A::LoopsToRegions);
    if item(ui, has && sel_midi(app), tx("Da loop MIDI ad alias", "MIDI Loops to Aliases")) {
        loops_to_aliases(app);
    }
    act_en(ui, app, has, tx("Ripetizioni in loop", "Repetitions to Loops"), A::RepetitionsToLoops);
    ui.separator();
    if item(ui, has && !audio, tx("Su regione MIDI", "To MIDI Region")) {
        // Da Session Player: le note restano e gli accordi vanno dentro la regione (come in Logic).
        for rid in app.selected_region_ids() {
            crate::sessionplayer::convert_to_midi(app, rid);
        }
    }
    if item(ui, has && !audio, tx("Su regione motivo", "To Pattern Region")) {
        for rid in app.selected_region_ids() {
            crate::sessionplayer::convert_to_pattern(app, rid);
        }
    }
    if item(ui, has && !audio, tx("Alla regione Session Player", "To Session Player Region")) {
        let ids = app.selected_region_ids();
        for rid in ids {
            let sp = app.track_of_region(rid).and_then(|t| app.project.track(t)).and_then(|t| t.session_player().cloned()).unwrap_or_default();
            crate::sessionplayer::generate_region(app, rid, &sp);
        }
    }
    later(ui, tx("Separa per componente", "Separate by Component"));
    ui.separator();
    if item(ui, has && audio, tx("Regioni audio in nuove regioni", "Audio Regions to New Regions")) {
        audio_to_new_regions(app);
    }
    if item(ui, has && audio, tx("Regioni audio in nuovi file audio", "Audio Regions to New Audio Files")) {
        app.open_bounce_dialog(crate::bounce::BounceKind::RegionsInPlace);
    }
}

/// Converti ▸ Da loop MIDI ad alias: ogni ripetizione del loop diventa un alias della regione.
pub fn loops_to_aliases(app: &mut SonoraApp) {
    for id in app.selected_region_ids() {
        let Some(track) = app.track_of_region(id) else { continue };
        let Some(r) = app.region_ref(id).cloned() else { continue };
        if r.audio.is_some() || !r.looped || r.length == 0 {
            continue;
        }
        let Some(t) = app.project.track(track).cloned() else { continue };
        let end = app.project.region_play_end(&t, &r);
        let mut s = r.end();
        let mut new = Vec::new();
        while s < end {
            let nid = app.project.alloc_id();
            let mut a = Region { id: nid, start: s, length: r.length.min(end - s), looped: false, ..r.clone() };
            a.p.alias_of = Some(r.p.alias_of.unwrap_or(r.id));
            a.notes.clear();
            new.push(a);
            s += r.length;
        }
        if let Some(t) = app.project.track_mut(track) {
            if let Some(g) = t.regions.iter_mut().find(|g| g.id == id) {
                g.looped = false;
            }
            t.regions.extend(new);
            t.regions.sort_by_key(|g| g.start);
        }
    }
}

/// Converti ▸ Regioni audio in nuove regioni: ogni regione audio selezionata diventa una regione
/// indipendente del file (una copia della voce nel pannello Audio progetto).
pub fn audio_to_new_regions(app: &mut SonoraApp) {
    for id in app.selected_region_ids() {
        if let Some(g) = app.region_mut(id) {
            if g.audio.is_some() {
                g.p.alias_of = None;
                if !g.name.ends_with(".1") {
                    g.name = format!("{}.1", g.name);
                }
            }
        }
    }
}

fn stretch_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app);
    act_en(ui, app, has, tx("Allunga temporalmente lunghezza della regione fino ai localizzatori", "Time Stretch Region Length to Locators"), A::TimeStretchToLocators);
    act_en(ui, app, has, tx("Allunga temporalmente lunghezza della regione fino alla misura più vicina", "Time Stretch Region Length to Nearest Bar"), A::TimeStretchToBar);
    crate::theme::menu_btn(ui, tx("Algoritmo di allungamento temporale", "Time Stretching Algorithm"), |ui| {
        // Gli algoritmi sono le modalità Flex Time.
        let Some(t) = app.selected_track else { return };
        crate::flexview::mode_menu(app, ui, t, 220.0);
    });
}

fn delete_midi_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app) && sel_midi(app);
    let sc = app.keys.text(A::Quantize);
    let _ = sc;
    for (k, l) in [
        (0u8, tx("Duplicati", "Duplicates")),
        (1, tx("All’interno dei localizzatori", "Inside Locators")),
        (2, tx("Fuori dai localizzatori", "Outside Locators")),
        (3, tx("Fuori dai limiti della regione", "Outside Region Boundaries")),
    ] {
        if item(ui, has, l) {
            delete_midi_events(app, k);
        }
    }
    later(ui, tx("Deselezionati all’interno della selezione", "Unselected Within Selection"));
}

/// Elimina eventi MIDI ▸ (k = indice della voce) nelle regioni MIDI selezionate.
pub fn delete_midi_events(app: &mut SonoraApp, k: u8) {
    let (l, r) = (app.project.loop_start, app.project.loop_end);
    let mut n = 0usize;
    for id in app.selected_region_ids() {
        let Some(g) = app.region_mut(id) else { continue };
        if g.audio.is_some() {
            continue;
        }
        let before = g.notes.len();
        let start = g.start;
        let len = g.length;
        match k {
            0 => {
                // Duplicati: stessa altezza e stesso inizio (resta la prima).
                let mut seen: Vec<(u64, u8)> = Vec::new();
                g.notes.retain(|nt| {
                    let key = (nt.start, nt.pitch);
                    if seen.contains(&key) {
                        false
                    } else {
                        seen.push(key);
                        true
                    }
                });
            }
            1 => g.notes.retain(|nt| !(start + nt.start >= l && start + nt.start < r)),
            2 => g.notes.retain(|nt| start + nt.start >= l && start + nt.start < r),
            _ => g.notes.retain(|nt| nt.start < len),
        }
        n += before - g.notes.len();
    }
    app.status = engine::tf!("Eventi eliminati: {n}", "Events deleted: {n}");
}

fn separate_midi_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app) && sel_midi(app);
    act_en(ui, app, has, tx("Separa per tono di nota", "Separate by Note Pitch"), A::SeparateByPitch);
    act_en(ui, app, has, tx("Separa per canale MIDI", "Separate by MIDI Channel"), A::SeparateByChannel);
    if item(ui, has, tx("Separa per articolazione", "Separate by Articulation")) {
        separate_by_articulation(app);
    }
}

/// Separa eventi MIDI ▸ per articolazione: una regione per ogni articolazione usata.
pub fn separate_by_articulation(app: &mut SonoraApp) {
    for id in app.selected_region_ids() {
        let Some(track) = app.track_of_region(id) else { continue };
        let Some(r) = app.region_ref(id).cloned() else { continue };
        if r.audio.is_some() {
            continue;
        }
        let mut arts: Vec<u8> = r.notes.iter().map(|n| n.art).collect();
        arts.sort_unstable();
        arts.dedup();
        if arts.len() < 2 {
            continue;
        }
        let mut new = Vec::new();
        for a in arts {
            let nid = app.project.alloc_id();
            let notes = r.notes.iter().copied().filter(|n| n.art == a).collect();
            new.push(Region { id: nid, notes, name: format!("{} ({a})", r.name), ..r.clone() });
        }
        if let Some(t) = app.project.track_mut(track) {
            t.regions.retain(|g| g.id != id);
            t.regions.extend(new);
            t.regions.sort_by_key(|g| g.start);
        }
    }
    app.fix_selection_pub();
}

fn cut_insert_time_menu(app: &mut SonoraApp, ui: &mut Ui) {
    act(ui, app, tx("Taglia sezione tra i localizzatori", "Cut Section Between Locators"), A::CutSection);
    act(ui, app, tx("Copia sezione tra i localizzatori", "Copy Section Between Locators"), A::CopySection);
    let ok = app.arr.section_clip.is_some();
    act_en(ui, app, ok, tx("Inserisci sezione in corrispondenza della testina di riproduzione", "Insert Section at Playhead"), A::InsertSection);
    act(ui, app, tx("Inserisci silenzio in corrispondenza dei localizzatori", "Insert Silence at Locators"), A::InsertSilence);
    act(ui, app, tx("Ripeti sezione tra i localizzatori", "Repeat Section Between Locators"), A::RepeatSection);
    ui.separator();
    let has_scene = !app.project.live_grid.scenes.is_empty();
    if item(ui, has_scene, tx("Copia scena sulla testina di riproduzione", "Copy Scene at Playhead")) {
        crate::liveloops::copy_scene_at_playhead(app);
    }
    if item_sc(ui, has_scene, tx("Inserisci scena in corrispondenza della testina di riproduzione", "Insert Scene at Playhead"), "Ctrl+Fine") {
        crate::liveloops::insert_scene_at_playhead(app);
    }
}

/// Modifica ▸ Ritmo ▸ (e menu contestuale ▸ Ritmo; `region` aggiunge "Il file audio è un loop").
fn tempo_menu(app: &mut SonoraApp, ui: &mut Ui, region: bool) {
    let audio_ids: Vec<u64> = app.selected_region_ids().into_iter().filter(|&r| app.region_ref(r).is_some_and(|g| g.audio.is_some())).collect();
    let audio = !audio_ids.is_empty();
    if region {
        let is_loop = audio_ids.first().and_then(|&r| app.region_ref(r)).and_then(|g| g.audio.as_ref()).is_some_and(|c| c.follow_tempo.is_some() && c.smart_tempo != engine::SmartTempo::Off);
        if check(ui, is_loop, tx("Il file audio è un loop", "Audio File Is a Loop"), String::new()) {
            for &id in &audio_ids {
                if let Some(c) = app.region_mut(id).and_then(|g| g.audio.as_mut()) {
                    c.smart_tempo = if is_loop { engine::SmartTempo::Off } else { engine::SmartTempo::On };
                }
                app.smart_tempo_pending.push(id);
            }
        }
        ui.separator();
    }
    if item(ui, audio, tx("Applica ritmo della regione a quello del progetto…", "Apply Region Tempo to Project Tempo…")) {
        region_tempo_to_project(app, audio_ids[0]);
    }
    if item(ui, audio, tx("Applica ritmo del progetto alla regione e al tempo forte", "Apply Project Tempo to Region and Downbeat")) {
        for &id in &audio_ids {
            if let Some(c) = app.region_mut(id).and_then(|g| g.audio.as_mut()) {
                c.smart_tempo = engine::SmartTempo::AlignBars;
            }
            app.smart_tempo_pending.push(id);
        }
    }
    ui.separator();
    later(ui, tx("Scrivi ritmo del progetto su file audio", "Write Project Tempo to Audio File"));
    if item(ui, audio, tx("Rimuovi informazioni sul ritmo", "Remove Tempo Information")) {
        for &id in &audio_ids {
            if let Some(g) = app.region_mut(id) {
                for c in g.clips_mut() {
                    c.follow_tempo = None;
                    c.smart_tempo = engine::SmartTempo::Off;
                    c.flex_markers.retain(|m| !m.auto);
                }
            }
        }
        app.project.refresh_audio_lengths();
    }
    ui.separator();
    later(ui, tx("Crea set multitraccia di “Ritmo smart”", "Create Smart Tempo Multitrack Set"));
    if !region {
        ui.separator();
        if item(ui, has_sel(app), tx("Regola ritmo usando la lunghezza della regione e i localizzatori", "Adjust Tempo using Region Length and Locators")) {
            adjust_tempo_to_locators(app);
        }
        ui.separator();
        if item(ui, true, tx("Mostra traccia mappatura battiti", "Show Beat Mapping Track")) {
            app.show_beat_map = !app.show_beat_map;
            if app.show_beat_map { app.show_global = true; }
        }
        if item(ui, true, tx("Mostra “Elenco ritmo”", "Show Tempo List")) {
            app.win.list_editors = true;
            app.win.list_tab = 2;
        }
        if item(ui, true, tx("Operazioni sul ritmo…", "Tempo Operations…")) {
            app.show_tempo_ops = true;
            app.tempo_ops = None;
        }
        if item(ui, true, tx("Apri editor “Ritmo smart”", "Open Smart Tempo Editor")) {
            app.show_smart_tempo = true;
        }
        if item(ui, true, tx("Interprete ritmo…", "Tempo Interpreter…")) {
            app.tempo_interp = Some(Default::default());
        }
    }
}

/// Il ritmo rilevato del file della regione diventa il ritmo del progetto.
pub fn region_tempo_to_project(app: &mut SonoraApp, rid: u64) {
    let Some(file) = app.region_ref(rid).and_then(|g| g.audio.as_ref()).map(|c| c.file) else { return };
    match app.pool.request_tempo(file) {
        Some(Some(est)) => {
            let bpm = est.bpm;
            let q = engine::tf!("Impostare il ritmo del progetto a {:.2} BPM, il ritmo della regione?", "Set the project tempo to {:.2} BPM, the region tempo?", bpm);
            crate::msgbox::ok_cancel(app, &q, move |a| {
                a.project.bpm = bpm;
                a.project.refresh_audio_lengths();
            });
        }
        Some(None) => app.status = tx("Ritmo della regione non rilevato", "Region tempo not detected").into(),
        None => app.status = tx("Analisi del ritmo in corso: riprova tra un istante", "Tempo analysis in progress: try again in a moment").into(),
    }
}

/// Regola ritmo usando la lunghezza della regione e i localizzatori: il ritmo diventa quello che
/// fa durare la regione quanto l'area tra i localizzatori.
pub fn adjust_tempo_to_locators(app: &mut SonoraApp) {
    let Some(rid) = app.selected_region_ids().first().copied() else { return };
    let Some(r) = app.region_ref(rid).cloned() else { return };
    let beats = app.project.loop_end.saturating_sub(app.project.loop_start) as f64 / PPQ as f64;
    if beats <= 0.0 {
        return;
    }
    let secs = app.project.tick_to_seconds(r.end() as f64) - app.project.tick_to_seconds(r.start as f64);
    if secs <= 0.0 {
        return;
    }
    let bpm = (beats * 60.0 / secs).clamp(5.0, 990.0);
    app.project.bpm = bpm;
    app.project.refresh_audio_lengths();
    app.status = engine::tf!("Ritmo regolato a {bpm:.3} BPM", "Tempo adjusted to {bpm:.3} BPM");
}

// ------------------------------------------------------------------ Funzioni

pub fn functions_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app);
    let audio = sel_audio(app);
    if app.show_live_loops {
        // Vista Live Loops: le voci Crea agiscono sulla cella vuota selezionata (K.2).
        let empty = app.ll_selected_cell.is_some_and(|(s, t)| app.project.live_grid.scenes.get(s).is_none_or(|sc| sc.cells.get(&t).is_none_or(|c| c.content.is_none())));
        if item(ui, empty, tx("Crea cella MIDI", "Create MIDI Cell")) {
            crate::liveloops::create_selected(app, engine::CellType::Midi);
        }
        if item(ui, empty, tx("Crea cella motivo", "Create Pattern Cell")) {
            crate::liveloops::create_selected(app, engine::CellType::Pattern);
        }
        if item(ui, empty, tx("Crea cella Session Player", "Create Session Player Cell")) {
            crate::liveloops::create_selected(app, engine::CellType::SessionPlayer);
        }
        ui.separator();
    }
    if item(ui, app.selected_track.is_some(), tx("Crea regione MIDI", "Create MIDI Region")) {
        app.new_region_at_playhead();
    }
    if crate::theme::btn(ui, tx("Crea regione motivo", "Create Pattern Region")).clicked() {
        crate::stepeditor::create_pattern_region(app);
        ui.close();
    }
    {
        let is_sp = app.selected_region.and_then(|(t, _)| app.project.track(t))
            .is_some_and(|t| t.session_player().is_some());
        if item(ui, is_sp, tx("Crea regione Session Player", "Create Session Player Region")) {
            if let Some((track, _)) = app.selected_region {
                let at = app.position().max(0.0) as u64;
                let len = app.project.bar_at(at).len * 8;
                app.create_region(track, at, len);
            }
        }
    }
    ui.separator();
    name_color_items(app, ui);
    ui.separator();
    act(ui, app, tx("Elaborazione sulla selezione…", "Selection-Based Processing…"), A::SelectionProcessing);
    act_en(ui, app, app.sbp.is_some(), tx("Applica di nuovo elaborazione sulla selezione", "Apply Selection-Based Processing Again"), A::SelectionProcessingAgain);
    act_en(ui, app, audio, tx("Rimuovi silenzio dalla regione audio…", "Remove Silence from Audio Region…"), A::RemoveSilence);
    act_en(ui, app, audio, tx("Normalizza guadagno regione…", "Normalize Region Gain…"), A::NormalizeRegionGain);
    if item(ui, audio && app.arr.normalize_last.is_some(), tx("Applica di nuovo “Normalizza guadagno regione”", "Apply Normalize Region Gain Again")) {
        crate::arrcmds::normalize_again(app);
    }
    act_en(ui, app, audio, tx("Applica dissolvenza incrociata di default", "Apply Default Crossfade"), A::ApplyDefaultCrossfade);
    act_en(ui, app, audio && app.arr.last_fade.is_some(), tx("Applica di nuovo ultima dissolvenza modificata", "Apply Last Edited Fade Again"), A::ApplyLastFade);
    for (k, l) in [(0u8, tx("Rimuovi dissolvenze", "Remove Fades")), (1, tx("Rimuovi dissolvenza in entrata", "Remove Fade In")), (2, tx("Rimuovi dissolvenza incrociata", "Remove Crossfade")), (3, tx("Rimuovi dissolvenza in uscita", "Remove Fade Out"))] {
        if item(ui, audio, l) {
            remove_fades(app, k);
        }
    }
    if item(ui, audio, tx("Mostra file audio in Esplora file", "Show Audio File in File Explorer")) {
        show_audio_file(app);
    }
    ui.separator();
    crate::theme::menu_btn(ui, tx("Parametri regione MIDI", "MIDI Region Parameters"), |ui| midi_params_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Trasformazione MIDI", "MIDI Transform"), |ui| midi_transform_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Alias regione", "Region Alias"), |ui| alias_menu(app, ui));
    if item(ui, has_sel(app) && sel_midi(app), tx("Inserisci impostazioni MIDI dello strumento come eventi", "Insert Instrument MIDI Settings as Events")) {
        for id in app.selected_region_ids() {
            crate::pianomenus::insert_instrument_settings(app, id);
        }
    }
    ui.separator();
    let has_r = !app.selected_region_ids().is_empty();
    for (on, l) in [(true, tx("Blocca posizione SMPTE", "Lock SMPTE Position")), (false, tx("Sblocca posizione SMPTE", "Unlock SMPTE Position"))] {
        if item(ui, has_r, l) {
            for id in app.selected_region_ids() {
                if let Some(r) = app.region_mut(id) {
                    r.smpte_locked = on;
                }
            }
        }
    }
    ui.separator();
    crate::theme::menu_btn(ui, tx("Cartella", "Folder"), |ui| folder_menu(app, ui));
    let _ = has;
}

fn name_color_items(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app);
    act_en(ui, app, has, tx("Rinomina regioni/celle/scene", "Rename Regions/Cells/Scenes"), A::RenameRegion);
    act_en(ui, app, has, tx("Assegna nomi alle regioni/celle in base al nome della traccia", "Name Regions/Cells by Track Name"), A::NameRegionsByTrack);
    act_en(ui, app, has, tx("Assegna nome alla traccia in base al nome della regione/cella", "Name Track by Region/Cell Name"), A::NameTracksByRegion);
    act_en(ui, app, has, tx("Colora regioni/celle in base al colore della traccia", "Color Regions/Cells by Track Color"), A::ColorByTrack);
    act_en(ui, app, has, tx("Colora traccia in base al colore della regione/cella", "Color Track by Region/Cell Color"), A::ColorTracksByRegion);
}

/// Rimuovi dissolvenze (k: 0 tutte, 1 in entrata, 2 incrociate, 3 in uscita).
pub fn remove_fades(app: &mut SonoraApp, k: u8) {
    for id in app.selected_region_ids() {
        if let Some(c) = app.region_mut(id).and_then(|g| g.audio.as_mut()) {
            let xf = c.fade_out_type != engine::FadeType::Out;
            if k == 0 || k == 1 {
                c.fade_in_ms = 0.0;
            }
            if k == 0 || k == 3 || (k == 2 && xf) {
                c.fade_out_ms = 0.0;
                c.fade_out_type = engine::FadeType::Out;
            }
        }
    }
}

pub fn show_audio_file(app: &mut SonoraApp) {
    let Some(file) = app.selected_region_ids().iter().find_map(|&r| app.region_ref(r).and_then(|g| g.audio.as_ref()).map(|c| c.file)) else { return };
    let Some(f) = app.project.audio_file(file).cloned() else { return };
    let p = crate::audiopool::resolve(&f.path, app.path.as_deref());
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
    }
    #[cfg(not(windows))]
    {
        app.status = p.display().to_string();
    }
}

fn midi_params_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app) && sel_midi(app);
    act_en(ui, app, has, tx("Applica quantizzazione in modo permanente", "Apply Quantization Permanently"), A::ApplyQuantization);
    act_en(ui, app, has, tx("Applica tutti i parametri in modo permanente", "Apply All Parameters Permanently"), A::ApplyParamsPermanently);
    if item(ui, has, tx("Applica tutto tranne il canale", "Apply All except Channel")) {
        // Il canale della regione resta un parametro: si applica il resto come con ▴N.
        let ctx = ui.ctx().clone();
        app.run_action(&ctx, A::ApplyParamsPermanently);
    }
    act_en(ui, app, has, tx("Applica tutto tranne il canale e il ritardo", "Apply All except Channel and Delay"), A::ApplyParamsExceptDelay);
}

/// Trasformazione MIDI ▸: applica i preset alle note delle regioni MIDI selezionate.
fn midi_transform_menu(app: &mut SonoraApp, ui: &mut Ui) {
    use crate::midixform::{self as mx, Defaults as D};
    if crate::theme::btn(ui, tx("Apri finestra Trasformazione MIDI…", "Open MIDI Transform Window…")).clicked() {
        app.win.transform = Some(Default::default());
        ui.close();
    }
    ui.separator();
    let has = has_sel(app) && sel_midi(app);
    macro_rules! xf {
        ($label:expr, $body:expr) => {
            if item(ui, has, $label) {
                let ids = app.selected_region_ids();
                for &rid in &ids {
                    if let Some(r) = app.region_mut(rid) {
                        if r.audio.is_none() {
                            let all: Vec<usize> = (0..r.notes.len()).collect();
                            $body(&mut r.notes, &all);
                        }
                    }
                }
            }
        };
    }
    xf!(tx("Velocity fissa", "Fixed Velocity"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::fixed_velocity(n, s, D::VELOCITY));
    xf!(tx("Tono casuale", "Random Pitch"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::random_pitch(n, s, D::PITCH_LO, D::PITCH_HI));
    xf!(tx("Velocity casuale", "Random Velocity"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::random_velocity(n, s, D::VEL_LO, D::VEL_HI));
    xf!(tx("Tono, velocity, lunghezza casuali", "Random Pitch, Velocity, Length"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::random_all(n, s, D::PITCH_LO, D::PITCH_HI, D::VEL_LO, D::VEL_HI, D::NOTE_LEN_MIN, D::NOTE_LEN));
    xf!(tx("Crescendo", "Crescendo"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::crescendo(n, s, D::CRESC_START, D::CRESC_END));
    xf!(tx("Scala pitch bend 14 bit", "Scale 14 Bit Pitch Bend"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::scale_14bit_pitch_bend(n, s, 1.0));
    xf!(tx("Velocità doppia", "Double Speed"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::double_speed(n, s));
    xf!(tx("Velocità al 50%", "Half Speed"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::half_speed(n, s));
    xf!(tx("Umanizza", "Humanize"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::humanize(n, s, D::HUMANIZE_POS, D::HUMANIZE_VEL, D::HUMANIZE_LEN));
    xf!(tx("Inverti posizione", "Reverse Position"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::reverse_position(n, s));
    xf!(tx("Inverti tono", "Reverse Pitch"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::reverse_pitch(n, s));
    xf!(tx("Trasposizione", "Transposition"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::transposition(n, s, D::TRANSPOSE));
    xf!(tx("Velocity esponenziale", "Exponential Velocity"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::exponential_velocity(n, s, D::EXP_CURVE));
    xf!(tx("Limitatore velocity", "Velocity Limiter"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::velocity_limiter(n, s, D::VEL_LO, D::VEL_HI));
    xf!(tx("Lunghezza nota fissa", "Fixed Note Length"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::fixed_note_length(n, s, D::NOTE_LEN));
    xf!(tx("Lunghezza massima nota", "Maximum Note Length"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::maximum_note_length(n, s, D::NOTE_LEN_MAX));
    xf!(tx("Lunghezza minima nota", "Minimum Note Length"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::minimum_note_length(n, s, D::NOTE_LEN_MIN));
    xf!(tx("Quantizza lunghezza note", "Quantize Note Length"),
        |n: &mut Vec<engine::Note>, s: &Vec<usize>| mx::quantize_note_length(n, s, D::GRID));
}

fn alias_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app);
    act_en(ui, app, has, tx("Crea alias", "Make Alias"), A::MakeAlias);
    act_en(ui, app, has, tx("Riassegna alias", "Re-Assign Alias"), A::ReassignAlias);
    act_en(ui, app, has, tx("Converti alias in copia", "Convert Alias to a Real Copy"), A::AliasToCopy);
    act_en(ui, app, has, tx("Seleziona regione originale", "Select Original Region"), A::SelectOriginal);
    act_en(ui, app, has, tx("Seleziona alias della regione", "Select All Aliases of Region"), A::SelectAliases);
    act(ui, app, tx("Seleziona alias senza originale", "Select Orphan Aliases"), A::SelectOrphanAliases);
    act(ui, app, tx("Elimina alias senza originale", "Delete Orphan Aliases"), A::DeleteOrphanAliases);
}

fn folder_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = has_sel(app);
    act_en(ui, app, has, tx("Crea cartella", "Pack Folder"), A::PackFolder);
    if item(ui, has, tx("Comprimi cartella di registrazioni", "Pack Take Folder")) {
        let sel = app.selected_region_ids();
        if let Some(f) = app.project.pack_take_folder(&sel) {
            if let Some(t) = app.track_of_region(f) {
                app.select_region(t, f);
            }
        }
    }
    act(ui, app, tx("Estrai cartella in nuove tracce", "Unpack Folder to New Tracks"), A::UnpackFolderNew);
    act(ui, app, tx("Estrai cartella in tracce esistenti", "Unpack Folder to Existing Tracks"), A::UnpackFolderExisting);
}

// ------------------------------------------------------------------ Vista

pub fn view_menu(app: &mut SonoraApp, ui: &mut Ui) {
    later(ui, tx("Link", "Link"));
    act(ui, app, tx("Zoom traccia in evidenza", "Zoom Focused Track"), A::ZoomFocusedTrack);
    act(ui, app, tx("Reimposta zoom traccia individuale", "Reset Individual Track Zoom"), A::TrackZoomReset);
    // Con la sola griglia Live Loops il menu è quello di s4 (§18): niente banchi né Mostra griglia.
    let grid = app.show_live_loops && app.ll_full_width;
    if !grid {
        crate::ctlsurf::bars_menu_item(app, ui);
    }
    ui.separator();
    ui.label(egui::RichText::new("Live Loops").size(10.5).color(crate::theme::TEXT_DIM));
    if !grid {
        let sc = app.keys.text(A::ToggleLiveLoops);
        if check(ui, app.show_live_loops, tx("Mostra griglia Live Loops", "Show Live Loops Grid"), sc) {
            app.show_live_loops = !app.show_live_loops;
        }
    }
    crate::liveloops::view_items(app, ui);
    ui.separator();
    ui.label(egui::RichText::new(tx("Tracce", "Tracks")).size(10.5).color(crate::theme::TEXT_DIM));
    if check(ui, app.arr.secondary_ruler, tx("Righello secondario", "Secondary Ruler"), String::new()) {
        app.arr.secondary_ruler = !app.arr.secondary_ruler;
    }
    let sc = app.keys.text(A::MarqueeRuler);
    if check(ui, app.arr.marquee_ruler, tx("Righello selezione a cornice", "Marquee Ruler"), sc) {
        app.arr.marquee_ruler = !app.arr.marquee_ruler;
    }
    if check(ui, !app.arr.no_grid, tx("Griglia", "Grid Lines"), String::new()) {
        app.arr.no_grid = !app.arr.no_grid;
    }
    if check(ui, app.arr.marker_lines, tx("Linee dei marcatori", "Marker Lines"), String::new()) {
        app.arr.marker_lines = !app.arr.marker_lines;
    }
    let sc = app.keys.text(A::ScrollInPlay);
    if check(ui, app.win.scroll_in_play, tx("Riproduzione con scorrimento", "Scroll in Play"), sc) {
        app.win.scroll_in_play = !app.win.scroll_in_play;
    }
    ui.separator();
    ui.label(egui::RichText::new(tx("Regioni", "Regions")).size(10.5).color(crate::theme::TEXT_DIM));
    if check(ui, !app.arr.hide_chords, tx("Accordi", "Chords"), String::new()) {
        app.arr.hide_chords = !app.arr.hide_chords;
    }
    if check(ui, app.arr.show_created, tx("Mostra data di creazione", "Show Creation Date"), String::new()) {
        app.arr.show_created = !app.arr.show_created;
    }
    if check(ui, app.arr.show_modified, tx("Mostra data di ultima modifica", "Show Last Modified Date"), String::new()) {
        app.arr.show_modified = !app.arr.show_modified;
    }
}

// ------------------------------------------------------------------ menu contestuale regione

/// Menu contestuale di una regione, come in Logic 12.3 (§2.4 e §4.2 della verifica).
pub fn region_menu(app: &mut SonoraApp, ui: &mut Ui, track: u64, rid: u64, r: &Region) {
    if !app.is_region_selected(rid) {
        app.select_region(track, rid);
    }
    let audio = r.audio.is_some();
    act(ui, app, tx("Silenzia regioni/celle", "Mute Regions/Cells"), A::MuteRegion);
    act(ui, app, tx("Loop", "Loop"), A::LoopRegion);
    act(ui, app, tx("Esegui bounce delle regioni/celle in posizione…", "Bounce Regions/Cells in Place…"), A::BounceInPlace);
    if r.is_take_folder() {
        crate::theme::menu_btn(ui, tx("Cartella di registrazioni", "Take Folder"), |ui| {
            crate::takes_ui::take_menu(app, ui, rid, r);
        });
    }
    ui.separator();
    crate::theme::menu_btn(ui, tx("Modifica", "Edit"), |ui| region_edit_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Seleziona", "Select"), |ui| {
        act(ui, app, tx("Tutto", "All"), A::SelectAll);
        act(ui, app, tx("Tutti gli elementi successivi", "All Following"), A::SelectAllFollowing);
        act(ui, app, tx("Tutti gli elementi successivi della stessa traccia", "All Following of Same Track"), A::SelectAllFollowingSameTrack);
        act(ui, app, tx("Regioni uguali", "Equal Regions"), A::SelectEqual);
        act(ui, app, tx("Regioni dello stesso colore", "Same-Colored Regions"), A::SelectSameColored);
        act(ui, app, tx("Inverti selezione", "Invert Selection"), A::InvertSelection);
        ui.separator();
        if item(ui, true, tx("Deseleziona fuori dai localizzatori", "Deselect Outside Locators")) {
            deselect_outside_locators(app);
        }
        act(ui, app, tx("Deseleziona tutto", "Deselect All"), A::DeselectAll);
    });
    crate::theme::menu_btn(ui, tx("Riproduzione", "Playback"), |ui| {
        act(ui, app, tx("Muto", "Mute"), A::MuteRegion);
        act(ui, app, tx("Loop", "Loop"), A::LoopRegion);
        act(ui, app, tx("Inverti", "Reverse"), A::ReverseToggle);
        ui.separator();
        act(ui, app, tx("Imposta localizzatori sulla selezione e abilita ciclo", "Set Locators by Selection and Enable Cycle"), A::LocatorsExact);
        act(ui, app, tx("Imposta localizzatori arrotondati sulla selezione e abilita ciclo", "Set Rounded Locators by Selection and Enable Cycle"), A::LocatorsByRegions);
        if check(ui, app.topts.auto_locators, tx("Attiva/disattiva Imposta localizzatori automaticamente", "Toggle Auto Set Locators"), String::new()) {
            app.topts.auto_locators = !app.topts.auto_locators;
        }
    });
    crate::theme::menu_btn(ui, tx("Quantizza", "Quantize"), |ui| quantize_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Cartella", "Folder"), |ui| folder_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Nome e colore", "Name and Color"), |ui| {
        act(ui, app, tx("Rinomina regioni", "Rename Regions"), A::RenameRegion);
        act(ui, app, tx("Assegna nomi alle regioni in base alle tracce", "Name Regions by Tracks"), A::NameRegionsByTrack);
        act(ui, app, tx("Colora regioni in base alle tracce", "Color Regions by Tracks"), A::ColorByTrack);
        let sc = app.keys.text(A::AssignTrackColor);
        if check(ui, app.win_color, tx("Mostra/nascondi colori", "Show/Hide Colors"), sc) {
            app.win_color = !app.win_color;
        }
    });
    ui.separator();
    crate::theme::menu_btn(ui, tx("Sposta", "Move"), |ui| move_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Taglia", "Trim"), |ui| trim_menu(app, ui, audio));
    crate::theme::menu_btn(ui, tx("Suddividi", "Split"), |ui| split_menu(app, ui, audio.then_some(rid)));
    crate::theme::menu_btn(ui, tx("Esegui bounce o unisci", "Bounce or Join"), |ui| bounce_join_menu(app, ui));
    crate::theme::menu_btn(ui, tx("Converti", "Convert"), |ui| convert_menu(app, ui, audio));
    ui.separator();
    if !audio {
        crate::theme::menu_btn(ui, tx("Accordi", "Chords"), |ui| crate::chordtrack::region_chords_items(app, ui, rid));
    }
    crate::theme::menu_btn(ui, tx("Elaborazione", "Processing"), |ui| {
        act(ui, app, tx("Elaborazione sulla selezione…", "Selection-Based Processing…"), A::SelectionProcessing);
        act_en(ui, app, app.sbp.is_some(), tx("Applica di nuovo elaborazione sulla selezione", "Apply Selection-Based Processing Again"), A::SelectionProcessingAgain);
        ui.separator();
        act_en(ui, app, audio, tx("Normalizza guadagno regione…", "Normalize Region Gain…"), A::NormalizeRegionGain);
        if item(ui, audio, tx("Separatore stem...", "Stem Splitter...")) {
            crate::stemwin::open(app, rid);
        }
        if item(ui, audio && app.arr.normalize_last.is_some(), tx("Applica di nuovo “Normalizza guadagno regione”", "Apply Normalize Region Gain Again")) {
            crate::arrcmds::normalize_again(app);
        }
    });
    crate::theme::menu_btn(ui, tx("Automazione", "Automation"), |ui| {
        if item(ui, true, tx("Crea 1 punto di automazione traccia ai bordi della regione", "Create 1 Track Automation Point at Region Borders")) {
            crate::automenu::create_track_automation(app, 0);
        }
        if item(ui, true, tx("Crea 2 punti di automazione traccia ai bordi della regione", "Create 2 Track Automation Points at Region Borders")) {
            crate::automenu::create_track_automation(app, 1);
        }
        ui.separator();
        let has = !app.selected_region_ids().is_empty();
        if item(ui, has, tx("Sposta dati della regione attuale sulla traccia", "Move Current Region Data to Track")) {
            move_region_automation(app, true, true);
        }
        if item(ui, has, tx("Sposta dati della traccia attuale sulla regione", "Move Current Track Data to Region")) {
            move_region_automation(app, true, false);
        }
        if item(ui, has, tx("Sposta tutti i dati delle regioni nella traccia", "Move All Region Data to Track")) {
            move_region_automation(app, false, true);
        }
        if item(ui, has, tx("Sposta tutti i dati della traccia nella regione", "Move All Track Data to Region")) {
            move_region_automation(app, false, false);
        }
        if item(ui, has, tx("Elimina tutte le automazioni della regione", "Delete All Region Automation")) {
            for id in app.selected_region_ids() {
                if let Some(r) = app.region_mut(id) {
                    r.automation.clear();
                }
            }
        }
    });
    if !audio {
        crate::theme::menu_btn(ui, tx("Trasformazione MIDI", "MIDI Transform"), |ui| midi_transform_menu(app, ui));
    }
    crate::theme::menu_btn(ui, tx("Ritmo", "Tempo"), |ui| tempo_menu(app, ui, true));
    crate::theme::menu_btn(ui, tx("Esporta", "Export"), |ui| {
        let n = app.selected_region_ids().len();
        act(ui, app, tx("Aggiungi alla libreria loop…", "Add to Loop Library…"), A::AddToLoopLibrary);
        act_en(ui, app, audio, &engine::tf!("{n} regione come file audio…", "{n} Region as Audio File…"), A::ExportRegions);
        act_en(ui, app, !audio, tx("Selezione come file MIDI…", "Selection as MIDI File…"), A::ExportMidi);
        let outside = if audio { count_external_files(app) } else { 0 };
        if item(ui, outside > 0, &engine::tf!("Sposta {outside} file", "Move {outside} Files")) {
            app.consolidate_project();
        }
    });
}

/// File audio delle regioni selezionate che stanno fuori dalla cartella del progetto.
fn count_external_files(app: &SonoraApp) -> usize {
    let Some(dir) = app.path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf()) else { return 0 };
    let mut files: Vec<u64> = app.selected_region_ids().iter().filter_map(|&r| app.region_ref(r).and_then(|g| g.audio.as_ref()).map(|c| c.file)).collect();
    files.sort_unstable();
    files.dedup();
    files
        .into_iter()
        .filter(|&f| app.project.audio_file(f).is_some_and(|a| {
            let p = crate::audiopool::resolve(&a.path, app.path.as_deref());
            !p.starts_with(&dir)
        }))
        .count()
}

/// Menu contestuale ▸ Modifica.
fn region_edit_menu(app: &mut SonoraApp, ui: &mut Ui) {
    act(ui, app, tx("Taglia", "Cut"), A::Cut);
    act(ui, app, tx("Copia", "Copy"), A::Copy);
    act(ui, app, tx("Elimina", "Delete"), A::Delete);
    ui.separator();
    act(ui, app, tx("Ripeti regioni/celle/eventi", "Repeat Regions/Cells/Events"), A::Duplicate);
    act(ui, app, tx("Ripeti regioni/eventi più volte…", "Repeat Regions/Events Multiple…"), A::RepeatMultiple);
    if crate::theme::btn(ui, tx("Copia eventi MIDI…", "Copy MIDI Events…")).clicked() {
        crate::copymidi::open(app);
        ui.close();
    }
    if crate::theme::btn(ui, tx("Copia selezione regione in scena Live Loops", "Copy Region Selection to Live Loops Scene")).clicked() {
        crate::llops::copy_to_scene(app);
        ui.close();
    }
    act(ui, app, tx("Copia sulla traccia in evidenza", "Copy to Focused Track"), A::MoveToSelectedTrack);
    ui.separator();
    let midi = sel_midi(app);
    act_en(ui, app, midi, tx("Applica tutti i parametri in modo permanente", "Apply All Parameters Permanently"), A::ApplyParamsPermanently);
    act_en(ui, app, midi, tx("Applica tutto tranne il canale e il ritardo", "Apply All except Channel and Delay"), A::ApplyParamsExceptDelay);
    crate::theme::menu_btn(ui, tx("Blocco SMPTE", "SMPTE Lock"), |ui| {
        let has_r = !app.selected_region_ids().is_empty();
        for (on, l) in [(true, tx("Blocca posizione SMPTE", "Lock SMPTE Position")), (false, tx("Sblocca posizione SMPTE", "Unlock SMPTE Position"))] {
            if item(ui, has_r, l) {
                for id in app.selected_region_ids() {
                    if let Some(r) = app.region_mut(id) {
                        r.smpte_locked = on;
                    }
                }
            }
        }
    });
}

/// Menu contestuale ▸ Quantizza: valori di quantizzazione delle regioni selezionate.
fn quantize_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let groups = crate::reginsp::quant_values();
    let cur = app.selected_region_ids().first().and_then(|&r| app.region_ref(r)).map(|g| (g.quantize, g.p.quantize2, g.p.q_swing));
    let mut pick: Option<crate::reginsp::QuantValue> = None;
    let is = |v: &crate::reginsp::QuantValue| cur.is_some_and(|c| c.0 == v.grid && c.1 == v.grid2 && (v.label.contains("Swing") == c.2.is_some()));
    if ui.add(crate::theme::selb(ui, cur.is_some_and(|c| c.0 == 0), tx("Non attivo", "Off"))).clicked() {
        pick = Some(groups[0][0]);
        ui.close();
    }
    ui.separator();
    for v in &groups[1] {
        if ui.add(crate::theme::selb(ui, is(v), engine::tf!("Nota da {}", "{} Note", v.label))).clicked() {
            pick = Some(*v);
            ui.close();
        }
    }
    ui.separator();
    let sub = |ui: &mut Ui, title: &str, gs: &[usize], pick: &mut Option<crate::reginsp::QuantValue>| {
        crate::theme::menu_btn(ui, title, |ui| {
            for &g in gs {
                for v in &groups[g] {
                    if ui.add(crate::theme::selb(ui, is(v), v.label)).clicked() {
                        *pick = Some(*v);
                        ui.close();
                    }
                }
            }
        });
    };
    sub(ui, tx("Terzine", "Triplets"), &[2], &mut pick);
    sub(ui, tx("Preset swing", "Swing Presets"), &[3, 4], &mut pick);
    sub(ui, tx("Gruppi irregolari e misti", "n-Tuplets and Mixed"), &[5, 6], &mut pick);
    ui.separator();
    act(ui, app, tx("Applica quantizzazione in modo permanente", "Apply Quantization Permanently"), A::ApplyQuantization);
    if let Some(v) = pick {
        let ids = app.selected_region_ids();
        let mut audio = Vec::new();
        for &id in &ids {
            if let Some(g) = app.region_mut(id) {
                g.quantize = v.grid;
                g.p.quantize2 = v.grid2;
                g.p.groove = None;
                g.p.q_swing = if v.label.contains("Swing") { Some(v.swing) } else { None };
                if g.audio.is_some() {
                    audio.push(id);
                }
            }
        }
        if !audio.is_empty() {
            crate::flexview::requantize_audio(app, &audio);
        }
    }
}

// ------------------------------------------------------------------ date delle regioni

/// Date di creazione e ultima modifica delle regioni (Vista ▸ Mostra data di…): si aggiornano
/// confrontando le regioni con quelle del fotogramma precedente.
pub fn stamp_region_dates(app: &mut SonoraApp, before: &engine::Project) {
    if app.project == *before {
        return;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let old: std::collections::HashMap<u64, &Region> = before.tracks.iter().flat_map(|t| t.regions.iter()).map(|r| (r.id, r)).collect();
    let mut changes: Vec<(u64, bool)> = Vec::new();
    for t in &app.project.tracks {
        for r in &t.regions {
            match old.get(&r.id) {
                None => changes.push((r.id, true)),
                Some(o) if *o != r => changes.push((r.id, false)),
                _ => {}
            }
        }
    }
    for (id, new) in changes {
        let e = app.project.region_dates.entry(id).or_insert((now, now));
        if new && e.0 == 0 {
            e.0 = now;
        }
        e.1 = now;
    }
}

/// Testo della data per l'etichetta della regione.
pub fn date_label(app: &SonoraApp, rid: u64) -> Option<String> {
    let (c, m) = app.project.region_dates.get(&rid).copied()?;
    let fmt = |s: u64| {
        if s == 0 {
            return "—".to_string();
        }
        let days = s / 86400;
        let (y, mo, d) = civil_from_days(days as i64);
        let hm = s % 86400;
        format!("{d:02}/{mo:02}/{y} {:02}:{:02}", hm / 3600, hm % 3600 / 60)
    };
    let mut parts = Vec::new();
    if app.arr.show_created {
        parts.push(fmt(c));
    }
    if app.arr.show_modified {
        parts.push(fmt(m));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Giorni dal 1970-01-01 → (anno, mese, giorno), calendario gregoriano (UTC).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Automazione ▸ Sposta dati: tra l'automazione della regione (tick relativi alla regione) e quella
/// della traccia nel tratto della regione. `current` = solo il parametro visibile della traccia.
pub fn move_region_automation(app: &mut SonoraApp, current: bool, to_track: bool) {
    use engine::{AutoLane, AutoPoint};
    for id in app.selected_region_ids() {
        let Some(tid) = app.track_of_region(id) else { continue };
        let vis = crate::automenu::visible(app, tid);
        let Some(r) = app.region_ref(id).cloned() else { continue };
        let (s, e) = (r.start, r.start + r.length);
        let Some(t) = app.project.track_mut(tid) else { continue };
        let lane_of = |v: &mut Vec<AutoLane>, p| -> usize {
            match v.iter().position(|l| l.param == p) {
                Some(i) => i,
                None => {
                    v.push(AutoLane { param: p, points: Vec::new() });
                    v.len() - 1
                }
            }
        };
        let Some(reg) = t.regions.iter_mut().find(|x| x.id == id) else { continue };
        if to_track {
            let lanes: Vec<AutoLane> = reg.automation.iter().filter(|l| !current || l.param == vis).cloned().collect();
            reg.automation.retain(|l| current && l.param != vis);
            for l in lanes {
                let k = lane_of(&mut t.automation, l.param);
                let tl = &mut t.automation[k];
                tl.points.retain(|p| p.tick < s || p.tick > e);
                tl.points.extend(l.points.iter().filter(|p| p.tick <= r.length).map(|p| AutoPoint { tick: s + p.tick, ..*p }));
                tl.points.sort_by_key(|p| p.tick);
            }
        } else {
            let params: Vec<engine::AutoParam> = t.automation.iter().filter(|l| (!current || l.param == vis) && l.points.iter().any(|p| p.tick >= s && p.tick <= e)).map(|l| l.param).collect();
            for p in params {
                let Some(tl) = t.automation.iter_mut().find(|l| l.param == p) else { continue };
                let pts: Vec<AutoPoint> = tl.points.iter().filter(|q| q.tick >= s && q.tick <= e).map(|q| AutoPoint { tick: q.tick - s, ..*q }).collect();
                tl.points.retain(|q| q.tick < s || q.tick > e);
                let reg = t.regions.iter_mut().find(|x| x.id == id).unwrap();
                let k = lane_of(&mut reg.automation, p);
                reg.automation[k].points = pts;
            }
        }
    }
    app.status = tx("Dati di automazione spostati", "Automation data moved").into();
}

// ------------------------------------------------------------------ voci per la barra dei menu (Mb)

use crate::menumodel::Mb;

/// Modifica ▸ Seleziona tracce ▸ (indice, etichetta), ordine di Logic.
pub const SELECT_TRACKS: [(u8, fn() -> &'static str); 14] = [
    (0, || tx("Tutto", "All")),
    (1, || tx("Non usate", "Unused")),
    (2, || tx("Muto", "Mute")),
    (3, || tx("In assolo", "Soloed")),
    (4, || tx("Congelate", "Frozen")),
    (5, || tx("Stesso colore", "Same Color")),
    (6, || tx("Strumento", "Instrument")),
    (7, || "MIDI"),
    (8, || tx("Audio", "Audio")),
    (9, || "Aux"),
    (10, || "Sub/VCA"),
    (11, || tx("Pila somma", "Summing Stack")),
    (12, || tx("Pila cartella", "Folder Stack")),
    (13, || tx("Cartella", "Folder")),
];

/// Tracce dell'area tracce che corrispondono alla voce `k` di Seleziona tracce.
pub fn tracks_matching(app: &SonoraApp, k: u8) -> Vec<u64> {
    let color = app.selected_track.and_then(|t| app.project.track(t)).map(|t| t.color);
    app.project
        .tracks
        .iter()
        .filter(|t| !t.channel_only)
        .filter(|t| match k {
            0 => true,
            1 => t.regions.is_empty(),
            2 => t.mute,
            3 => t.solo,
            4 => t.frozen.is_some(),
            5 => Some(t.color) == color,
            6 => matches!(t.instrument, Instrument::Synth(_) | Instrument::Drums(_) | Instrument::Plugin(_) | Instrument::SessionPlayer(_)) && t.ext_midi.is_none(),
            7 => t.ext_midi.is_some(),
            8 => matches!(t.instrument, Instrument::Audio(_)),
            9 => matches!(t.instrument, Instrument::Aux) && !t.vca,
            10 => t.vca,
            11 => t.stack == Some(StackKind::Summing),
            12 => t.stack == Some(StackKind::Folder),
            _ => t.folder,
        })
        .map(|t| t.id)
        .collect()
}

/// Ci sono regioni sovrapposte nel progetto (Seleziona ▸ Regioni sovrapposte).
pub fn any_overlap(app: &SonoraApp) -> bool {
    app.project.tracks.iter().any(|t| t.regions.iter().enumerate().any(|(i, a)| t.regions.iter().skip(i + 1).any(|b| a.start < b.end() && b.start < a.end())))
}

/// Fra le regioni selezionate ce ne sono di sovrapposte sulla stessa traccia.
pub fn selected_overlap(app: &SonoraApp) -> bool {
    let sel = app.selected_region_ids();
    let rs: Vec<(Option<u64>, u64, u64)> = sel.iter().filter_map(|&id| app.region_ref(id).map(|r| (app.track_of_region(id), r.start, r.end()))).collect();
    rs.iter().enumerate().any(|(i, a)| rs.iter().skip(i + 1).any(|b| a.0 == b.0 && a.1 < b.2 && b.1 < a.2))
}

pub fn select_smpte_locked(app: &mut SonoraApp) {
    let ids: Vec<(u64, u64)> = app.project.tracks.iter().flat_map(|t| t.regions.iter().filter(|r| r.smpte_locked).map(move |r| (t.id, r.id))).collect();
    app.clear_region_selection();
    for (t, r) in ids {
        app.toggle_region_selection(t, r);
    }
}

/// Modifica ▸ Taglia (Trim) ▸.
pub fn trim_items(app: &mut SonoraApp, m: &mut Mb) {
    let has = has_sel(app);
    let audio = sel_audio(app);
    m.run(app, has, tx("Risolvi sovrapposizioni", "Remove Overlaps"), A::RemoveOverlaps);
    m.run(app, true, tx("Riempi tra i localizzatori", "Fill within Locators"), A::FillWithinLocators);
    m.run(app, true, tx("Ritaglia fuori dai localizzatori", "Crop Outside Locators"), A::CropOutsideLocators);
    m.sep();
    for (e, en, l) in [
        (Edge::StartPrevRegion, has, tx("Inizio regione alla regione precedente", "Region Start to Previous Region")),
        (Edge::StartPrevTransient, has && audio, tx("Inizio regione al transiente precedente", "Region Start to Previous Transient")),
        (Edge::StartNextTransient, has && audio, tx("Inizio regione al transiente successivo", "Region Start to Next Transient")),
    ] {
        if m.item(en, l, "") {
            trim_to(app, e);
        }
    }
    m.sep();
    m.run(app, has, tx("Fine regione alla regione successiva", "Region End to Next Region"), A::TrimEndToNext);
    for (e, l) in [(Edge::EndPrevTransient, tx("Fine regione al transiente precedente", "Region End to Previous Transient")), (Edge::EndNextTransient, tx("Fine regione al transiente successivo", "Region End to Next Transient"))] {
        if m.item(has && audio, l, "") {
            trim_to(app, e);
        }
    }
    m.sep();
    if m.item(has, tx("Imposta inizio regione sulla misura", "Set Region Start to Bar"), "") {
        for id in app.selected_region_ids() {
            let Some(r) = app.region_ref(id).cloned() else { continue };
            let bar = app.project.snap_bar_floor(r.start);
            crate::timeline::trim_region_start(app, &r, bar);
        }
    }
    m.run(app, has, tx("Imposta dimensioni ottimali della regione", "Set Optimal Region Sizes"), A::OptimalLengths);
}

/// Modifica ▸ Converti ▸ (ordine di Logic).
/// Regioni del Session Player fra quelle selezionate.
pub fn sel_session_player(app: &SonoraApp) -> bool {
    app.selected_region_ids().iter().any(|&r| app.region_ref(r).is_some_and(|g| g.session_player.is_some()))
}

pub fn convert_items(app: &mut SonoraApp, m: &mut Mb, ll: bool) {
    let ids = app.selected_region_ids();
    let regs: Vec<Region> = ids.iter().filter_map(|&r| app.region_ref(r).cloned()).collect();
    let looped = regs.iter().any(|r| r.looped);
    let midi_loop = regs.iter().any(|r| r.looped && r.audio.is_none());
    let sp = |r: &Region| r.session_player.is_some();
    let sp_sel = regs.iter().any(|r| r.audio.is_none() && (sp(r) || r.pattern.is_some()));
    let midi_plain = regs.iter().any(|r| r.audio.is_none() && !sp(r) && r.pattern.is_none());
    let midi_any = regs.iter().any(|r| r.audio.is_none() && r.pattern.is_none());
    let audio = regs.iter().any(|r| r.audio.is_some());
    m.run(app, looped, tx("Loop in regioni", "Loops to Regions"), A::LoopsToRegions);
    if m.item(midi_loop, tx("Da loop MIDI ad alias", "MIDI Loops to Aliases"), "") {
        loops_to_aliases(app);
    }
    m.run(app, regs.len() > 1, tx("Ripetizioni in loop", "Repetitions to Loops"), A::RepetitionsToLoops);
    m.sep();
    let loc0 = crate::menubar::ll_local();
    // Logic 13: anche la barra dei menu con il fuoco su Live Loops parla di celle.
    let loc = loc0 || ll;
    // Menu locale della griglia Live Loops: voci riferite alle celle (⌃⌥⌘M su «Su cella MIDI»).
    let midi_sc = if loc0 { crate::keys::Binding::new(eframe::egui::Key::M, true, false, true).text() } else { String::new() };
    if m.item(sp_sel, if loc { tx("Su cella MIDI", "To MIDI Cell") } else { tx("Su regione MIDI", "To MIDI Region") }, &midi_sc) {
        for rid in app.selected_region_ids() {
            crate::sessionplayer::convert_to_midi(app, rid);
        }
    }
    if m.item(midi_plain || ll, if loc { tx("Alla cella Session Player", "To Session Player Cell") } else { tx("Alla regione Session Player", "To Session Player Region") }, "") {
        for rid in app.selected_region_ids() {
            let spp = app.track_of_region(rid).and_then(|t| app.project.track(t)).and_then(|t| t.session_player().cloned()).unwrap_or_default();
            crate::sessionplayer::generate_region(app, rid, &spp);
        }
    }
    // Con la griglia Live Loops davanti la voce non c'è (dump liveloops_cella_vuota_selezionata).
    if loc {
        if m.item(midi_any, tx("In cella motivo", "To Pattern Cell"), "") {
            for rid in app.selected_region_ids() {
                crate::sessionplayer::convert_to_pattern(app, rid);
            }
        }
    } else if !ll && midi_any && m.item(true, tx("In regione motivo", "To Pattern Region"), "") {
        for rid in app.selected_region_ids() {
            crate::sessionplayer::convert_to_pattern(app, rid);
        }
    }
    // Separa per componente (Drummer/Session Player): non ancora in Sonora.
    m.item(false, tx("Separa per componente", "Separate by Component"), "");
    m.sep();
    if m.cmd(app, audio, tx("Regioni audio in nuove regioni", "Audio Regions to New Regions"), A::AudioToNewRegions) {
        audio_to_new_regions(app);
    }
    if m.cmd(app, audio, tx("Regioni audio in nuovi file audio", "Audio Regions to New Audio Files"), A::AudioToNewFiles) {
        app.open_bounce_dialog(crate::bounce::BounceKind::RegionsInPlace);
    }
}

/// Modifica ▸ Allungamento tempo ▸.
pub fn stretch_items(app: &mut SonoraApp, m: &mut Mb, ll: bool) {
    let has = has_sel(app) && !ll;
    m.run(app, has, tx("Allunga temporalmente lunghezza della regione fino ai localizzatori", "Time Stretch Region Length to Locators"), A::TimeStretchToLocators);
    let off_bar = app.selected_region_ids().iter().filter_map(|&r| app.region_ref(r)).any(|r| r.length % app.project.bar_at(r.start).len.max(1) != 0);
    m.run(app, has && off_bar, tx("Allunga temporalmente lunghezza della regione fino alla misura più vicina", "Time Stretch Region Length to Nearest Bar"), A::TimeStretchToBar);
    m.sub(true, tx("Algoritmo di allungamento temporale", "Time Stretching Algorithm"), |m| {
        let cur = app.arr.stretch_algo;
        for (i, (it, en, _)) in crate::arrcmds::STRETCH_ALGOS.iter().enumerate().take(3) {
            if m.check(true, cur == i as u8, tx(it, en), "") {
                app.arr.stretch_algo = i as u8;
            }
        }
        m.sep();
        m.sub(true, tx("Algoritmi obsoleti", "Legacy Algorithms"), |m| {
            for (i, (it, en, _)) in crate::arrcmds::STRETCH_ALGOS.iter().enumerate().skip(3) {
                if m.check(true, cur == i as u8, tx(it, en), "") {
                    app.arr.stretch_algo = i as u8;
                }
            }
        });
    });
}

/// Modifica ▸ Elimina eventi MIDI ▸.
pub fn delete_midi_items(app: &mut SonoraApp, m: &mut Mb, en: bool) {
    let any = en && (sel_midi(app) || has_sel(app));
    let plain = any && !sel_session_player(app);
    for (k, l, a) in [
        (0u8, tx("Duplicati", "Duplicates"), Some(A::DeleteDuplicateEvents)),
        (1, tx("All’interno dei localizzatori", "Inside Locators"), None),
        (2, tx("Fuori dai localizzatori", "Outside Locators"), None),
        (3, tx("Fuori dai llimiti della regione", "Outside Region Boundaries"), None),
    ] {
        // Duplicati: sempre attiva nei dump (anche senza regione MIDI).
        let e = if k == 0 { true } else { plain };
        let hit = match a {
            Some(a) => m.cmd(app, e, l, a),
            None => m.item(e, l, ""),
        };
        if hit {
            delete_midi_events(app, k);
        }
    }
    // Deselezionati all’interno della selezione: serve una selezione di eventi (Piano roll).
    m.item(false, tx("Deselezionati all’interno della selezione", "Unselected Within Selection"), "");
}

/// Modifica ▸ Separa eventi MIDI ▸.
pub fn separate_midi_items(app: &mut SonoraApp, m: &mut Mb, en: bool) {
    let midi = en && sel_midi(app);
    let regs: Vec<Region> = app.selected_region_ids().iter().filter_map(|&r| app.region_ref(r).cloned()).collect();
    let pitches = regs.iter().any(|r| r.notes.len() > 0) || midi;
    let sp = sel_session_player(app);
    // Con una regione Session Player la prima voce è «Separa per componente» (non ancora in Sonora).
    if sp {
        m.item(false, tx("Separa per componente", "Separate by Component"), "");
    } else {
        m.run(app, midi && pitches, tx("Separa per tono di nota", "Separate by Note Pitch"), A::SeparateByPitch);
    }
    m.run(app, midi && !sp, tx("Separa per canale MIDI", "Separate by MIDI Channel"), A::SeparateByChannel);
    let arts = regs.iter().any(|r| r.notes.iter().any(|n| n.art != 0));
    if m.item(midi && arts, tx("Separa per articolazione", "Separate by Articulation"), "") {
        separate_by_articulation(app);
    }
}

/// Modifica ▸ Taglia/Inserisci tempo ▸.
pub fn cut_insert_time_items(app: &mut SonoraApp, m: &mut Mb) {
    m.run(app, true, tx("Taglia sezione tra i localizzatori", "Cut Section Between Locators"), A::CutSection);
    m.run(app, true, tx("Copia sezione tra i localizzatori", "Copy Section Between Locators"), A::CopySection);
    let ok = app.arr.section_clip.is_some();
    m.run(app, ok, tx("Inserisci sezione in corrispondenza della testina di riproduzione", "Insert Section at Playhead"), A::InsertSection);
    m.run(app, true, tx("Inserisci silenzio in corrispondenza dei localizzatori", "Insert Silence at Locators"), A::InsertSilence);
    m.run(app, true, tx("Ripeti sezione tra i localizzaotri", "Repeat Section Between Locators"), A::RepeatSection);
    let scene = app.ll_scene_focus && !app.project.live_grid.scenes.is_empty();
    if m.item(scene, tx("Copia scena sulla testina di riproduzione", "Copy Scene at Playhead"), "") {
        crate::liveloops::copy_scene_at_playhead(app);
    }
    if m.cmd(app, scene, tx("Inserisci scena in corrispondenza della testina di riproduzione", "Insert Scene at Playhead"), A::InsertSceneAtPlayhead) {
        crate::liveloops::insert_scene_at_playhead(app);
    }
}

/// Modifica ▸ Ritmo ▸ (menu principale).
pub fn tempo_items(app: &mut SonoraApp, m: &mut Mb, ll: bool) {
    let audio_ids: Vec<u64> = app.selected_region_ids().into_iter().filter(|&r| app.region_ref(r).is_some_and(|g| g.audio.is_some())).collect();
    let audio = !audio_ids.is_empty();
    let has = has_sel(app) && !ll;
    if m.item(has, tx("Applica ritmo della regione a quello del progetto…", "Apply Region Tempo to Project Tempo…"), "") {
        match audio_ids.first() {
            Some(&r) => region_tempo_to_project(app, r),
            None => adjust_tempo_to_locators(app),
        }
    }
    if m.item(has, tx("Applica ritmo del progetto alla regione e al tempo forte", "Apply Project Tempo to Region and Downbeat"), "") {
        for &id in &audio_ids {
            if let Some(c) = app.region_mut(id).and_then(|g| g.audio.as_mut()) {
                c.smart_tempo = engine::SmartTempo::AlignBars;
            }
            app.smart_tempo_pending.push(id);
        }
    }
    m.sep();
    m.item(false, tx("Scrivi ritmo del progetto su file audio", "Write Project Tempo to Audio File"), "");
    if m.item(audio, tx("Rimuovi informazioni sul ritmo", "Remove Tempo Information"), "") {
        for &id in &audio_ids {
            if let Some(g) = app.region_mut(id) {
                for c in g.clips_mut() {
                    c.follow_tempo = None;
                    c.smart_tempo = engine::SmartTempo::Off;
                    c.flex_markers.retain(|mk| !mk.auto);
                }
            }
        }
        app.project.refresh_audio_lengths();
    }
    m.sep();
    // Logic 13 (dump con una regione selezionata: regione_MIDI, 3tracce): «Mostra Editor “Ritmo
    // smart”» compare solo con una regione selezionata.
    if has {
        m.run(app, true, tx("Mostra Editor “Ritmo smart”", "Show Smart Tempo Editor"), A::OpenSmartTempo);
    }
    m.item(false, tx("Crea set multitraccia di “Ritmo smart”", "Create Smart Tempo Multitrack Set"), "");
    m.sep();
    if m.item(has, tx("Regola ritmo usando la lunghezza della regione e i localizzatori", "Adjust Tempo using Region Length and Locators"), "") {
        adjust_tempo_to_locators(app);
    }
    m.sep();
    // Logic 13: disattivata con il fuoco su Live Loops (dump liveloops_cella_vuota_selezionata).
    if m.item(!ll && !crate::menubar::ll_local(), tx("Mostra traccia di mappatura dei battiti", "Show Beat Mapping Track"), "") {
        app.show_beat_map = !app.show_beat_map;
        if app.show_beat_map {
            app.show_global = true;
        }
    }
    if m.cmd(app, true, tx("Mostra “Elenco ritmo”", "Show Tempo List"), A::OpenTempoList) {
        app.win.list_editors = true;
        app.win.list_tab = 2;
    }
    if m.item(true, tx("Operazioni sul ritmo…", "Tempo Operations…"), "") {
        app.show_tempo_ops = true;
        app.tempo_ops = None;
    }
    if m.item(true, tx("Interprete ritmo…", "Tempo Interpreter…"), "") {
        app.tempo_interp = Some(Default::default());
    }
}

/// Navigazione ▸ Altro ▸ Importa segnalibro da file audio: i marcatori salvati nel file (cue)
/// diventano marcatori del progetto alla posizione della regione.
pub fn import_markers_from_audio(app: &mut SonoraApp) {
    for id in app.selected_region_ids() {
        let Some(r) = app.region_ref(id).cloned() else { continue };
        let Some(c) = r.audio.clone() else { continue };
        let Some(f) = app.project.audio_file(c.file).cloned() else { continue };
        let path = crate::audiopool::resolve(&f.path, app.path.as_deref());
        let sr = f.sample_rate.max(1) as f64;
        for (frame, name) in engine::audiofile::read_cue_markers(&path) {
            if frame < c.offset || frame > c.offset + c.frames {
                continue;
            }
            let secs = app.project.tick_to_seconds(r.start as f64) + (frame - c.offset) as f64 / sr;
            let tick = app.project.seconds_to_tick(secs).max(0.0) as u64;
            app.project.add_marker_named(tick, &name);
        }
    }
}

/// Navigazione ▸ Altro ▸ Esporta marcatore in file audio: il marcatore selezionato diventa un
/// segnalibro (cue) nel file della regione audio selezionata.
pub fn export_markers_to_audio(app: &mut SonoraApp) {
    let Some(mk) = app.selected_marker.and_then(|i| app.project.markers.iter().find(|m| m.id == i).cloned()) else { return };
    for id in app.selected_region_ids() {
        let Some(r) = app.region_ref(id).cloned() else { continue };
        let Some(c) = r.audio.clone() else { continue };
        let Some(f) = app.project.audio_file(c.file).cloned() else { continue };
        let path = crate::audiopool::resolve(&f.path, app.path.as_deref());
        let secs = app.project.tick_to_seconds(mk.tick as f64) - app.project.tick_to_seconds(r.start as f64);
        if secs < 0.0 {
            continue;
        }
        let frame = c.offset + (secs * f.sample_rate as f64) as u64;
        let mut list = engine::audiofile::read_cue_markers(&path);
        list.push((frame, mk.name.clone()));
        let _ = engine::audiofile::write_cue_markers(&path, &list);
    }
}

/// Il file della regione audio selezionata contiene segnalibri.
pub fn audio_has_markers(app: &SonoraApp) -> bool {
    app.selected_region_ids().iter().filter_map(|&id| app.region_ref(id).and_then(|r| r.audio.as_ref()).map(|c| c.file)).any(|fid| {
        app.project.audio_file(fid).is_some_and(|f| !engine::audiofile::read_cue_markers(&crate::audiopool::resolve(&f.path, app.path.as_deref())).is_empty())
    })
}

/// Navigazione ▸ Altro ▸ Rimuovi marcatore dal file audio.
pub fn remove_markers_from_audio(app: &mut SonoraApp) {
    for id in app.selected_region_ids() {
        let Some(c) = app.region_ref(id).and_then(|r| r.audio.clone()) else { continue };
        let Some(f) = app.project.audio_file(c.file).cloned() else { continue };
        let _ = engine::audiofile::write_cue_markers(&crate::audiopool::resolve(&f.path, app.path.as_deref()), &[]);
    }
}
