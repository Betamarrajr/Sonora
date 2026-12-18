//! Piano roll come in Logic Pro 12.3: menu locali (Modifica · Funzioni · Vista), menu
//! contestuale delle note e inspector locale (Quantizza tempo, Potenza, Swing, Quantizza scala,
//! Velocity). Le voci delle fasi successive sono presenti ma disattivate.

use eframe::egui::{self, Rect, RichText, Ui, UiBuilder};
use engine::lang::tx;
use engine::{Note, PPQ};

use crate::app::SonoraApp;
use crate::keys::Action as A;
use crate::theme;

fn act(ui: &mut Ui, app: &mut SonoraApp, en: bool, label: &str, a: A) {
    let sc = app.keys.text(a);
    if ui.add_enabled(en, crate::theme::btnw(ui, label).shortcut_text(sc)).clicked() {
        let ctx = ui.ctx().clone();
        app.run_action(&ctx, a);
        ui.close();
    }
}

fn item(ui: &mut Ui, en: bool, label: &str) -> bool {
    item_sc(ui, en, label, "")
}

fn item_sc(ui: &mut Ui, en: bool, label: &str, sc: &str) -> bool {
    let c = ui.add_enabled(en, crate::theme::btnw(ui, label).shortcut_text(sc)).clicked();
    if c {
        ui.close();
    }
    c
}

fn check(ui: &mut Ui, on: bool, label: &str, sc: &str) -> bool {
    let c = ui.add(crate::theme::selb(ui, on, label).shortcut_text(sc)).clicked();
    if c {
        ui.close();
    }
    c
}

fn later(ui: &mut Ui, label: &str) {
    ui.add_enabled(false, crate::theme::btnw(ui, label));
}

fn notes(app: &SonoraApp) -> Vec<Note> {
    app.selected_region_ref().map(|r| r.notes.clone()).unwrap_or_default()
}

/// Seleziona le note che soddisfano il filtro (indice, nota).
fn select_where(app: &mut SonoraApp, f: impl Fn(usize, &Note) -> bool) {
    let ns = notes(app);
    app.selected_notes = ns.iter().enumerate().filter(|(i, n)| f(*i, n)).map(|(i, _)| i).collect();
}

/// Applica una modifica alle note selezionate.
pub fn edit_sel(app: &mut SonoraApp, mut f: impl FnMut(&mut Note)) {
    let sel = app.selected_notes.clone();
    if let Some(r) = app.selected_region_mut() {
        for i in sel {
            if let Some(n) = r.notes.get_mut(i) {
                f(n);
            }
        }
    }
}

// ------------------------------------------------------------------ Modifica

pub fn edit_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = !app.selected_notes.is_empty();
    let clip = matches!(app.clipboard, Some(crate::app::Clipboard::Notes(_)));
    act(ui, app, app.can_undo(), tx("Annulla", "Undo"), A::Undo);
    act(ui, app, app.can_redo(), tx("Ripristina", "Redo"), A::Redo);
    act(ui, app, true, tx("Cronologia annullamenti…", "Undo History…"), A::UndoHistory);
    ui.separator();
    act(ui, app, has, tx("Taglia", "Cut"), A::Cut);
    act(ui, app, has, tx("Copia", "Copy"), A::Copy);
    act(ui, app, clip, tx("Incolla", "Paste"), A::Paste);
    act(ui, app, clip, tx("Incolla e sostituisci", "Paste Replace"), A::PasteReplace);
    act(ui, app, clip, tx("Incolla in posizione originale", "Paste at Original Position"), A::PasteOriginal);
    act(ui, app, has, tx("Elimina", "Delete"), A::Delete);
    ui.separator();
    crate::theme::menu_btn(ui, tx("Seleziona", "Select"), |ui| select_menu(app, ui));
    ui.separator();
    crate::theme::menu_btn(ui, tx("Ripeti", "Repeat"), |ui| {
        if item(ui, has, tx("Una volta", "Once")) {
            repeat_notes(app, 1);
        }
        if item(ui, has, tx("Multipli…", "Multiple…")) {
            repeat_notes(app, 4);
        }
    });
    crate::theme::menu_btn(ui, tx("Lunghezza", "Length"), |ui| {
        if item(ui, has, tx("Raddoppia", "Double")) {
            edit_sel(app, |n| n.length = (n.length * 2).max(1));
        }
        if item(ui, has, tx("Dimezza", "Halve")) {
            edit_sel(app, |n| n.length = (n.length / 2).max(1));
        }
        if item(ui, has, tx("Modifica…", "Change…")) {
            // Durata uguale a quella della prima nota selezionata, come una lunghezza fissa.
            let l = app.selected_notes.first().and_then(|&i| notes(app).get(i).map(|n| n.length)).unwrap_or(PPQ);
            edit_sel(app, |n| n.length = l);
        }
    });
    crate::theme::menu_btn(ui, tx("Suddividi", "Split"), |ui| {
        if item(ui, has, tx("Note alla testina di riproduzione", "Notes at Playhead")) {
            split_at_playhead(app);
        }
    });
    if item_sc(ui, has, tx("Unisci note", "Join Notes"), &app.keys.text(A::Join)) {
        join_notes(app);
    }
    crate::theme::menu_btn(ui, tx("Sposta", "Move"), |ui| {
        if item(ui, has, tx("Sulla testina di riproduzione", "To Playhead")) {
            let rs = app.selected_region_ref().map(|r| r.start).unwrap_or(0);
            let pos = (app.position().max(0.0) as u64).saturating_sub(rs);
            let first = app.selected_notes.iter().filter_map(|&i| notes(app).get(i).map(|n| n.start)).min().unwrap_or(0);
            let d = pos as i64 - first as i64;
            edit_sel(app, |n| n.start = (n.start as i64 + d).max(0) as u64);
        }
        nudge_items(app, ui);
    });
    crate::theme::menu_btn(ui, tx("Taglia", "Trim"), |ui| trim_items(app, ui));
    crate::theme::menu_btn(ui, tx("Trasponi", "Transpose"), |ui| transpose_items(app, ui));
    ui.separator();
    if crate::theme::btn(ui, tx("Copia eventi MIDI…", "Copy MIDI Events…")).clicked() {
        crate::copymidi::open(app);
        ui.close();
    }
    crate::theme::menu_btn(ui, tx("Elimina eventi MIDI", "Delete MIDI Events"), |ui| {
        let all = app.selected_region_ref().is_some();
        for (k, l) in [(0u8, tx("Duplicati", "Duplicates")), (1, tx("All’interno dei localizzatori", "Inside Locators")), (2, tx("Fuori dai localizzatori", "Outside Locators")), (3, tx("Fuori dai limiti della regione", "Outside Region Boundaries"))] {
            if item(ui, all, l) {
                if let Some((t, r)) = app.selected_region {
                    app.select_region(t, r);
                }
                crate::arrmenus::delete_midi_events(app, k);
                app.selected_notes.clear();
            }
        }
        if item(ui, has, tx("Deselezionati all’interno della selezione", "Unselected Within Selection")) {
            // Restano solo le note selezionate tra la prima e l'ultima selezionata.
            let ns = notes(app);
            let sel = app.selected_notes.clone();
            let a = sel.iter().filter_map(|&i| ns.get(i).map(|n| n.start)).min().unwrap_or(0);
            let b = sel.iter().filter_map(|&i| ns.get(i).map(|n| n.start)).max().unwrap_or(0);
            if let Some(r) = app.selected_region_mut() {
                let mut k = 0;
                r.notes.retain(|n| {
                    let keep = sel.contains(&k) || n.start < a || n.start > b;
                    k += 1;
                    keep
                });
            }
            app.selected_notes.clear();
        }
    });
}

pub fn select_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = !app.selected_notes.is_empty();
    let ns = notes(app);
    let first = app.selected_notes.first().and_then(|&i| ns.get(i).copied());
    let sel_pitches: Vec<u8> = app.selected_notes.iter().filter_map(|&i| ns.get(i).map(|n| n.pitch)).collect();
    if item_sc(ui, true, tx("Tutto", "All"), &app.keys.text(A::SelectAll)) {
        select_where(app, |_, _| true);
    }
    if item(ui, has, tx("Tutti gli elementi successivi", "All Following")) {
        let s = first.map(|n| n.start).unwrap_or(0);
        select_where(app, |_, n| n.start >= s);
    }
    if item(ui, has, tx("Tutti gli elementi successivi dello stesso tono", "All Following of Same Pitch")) {
        let (s, p) = first.map(|n| (n.start, n.pitch)).unwrap_or((0, 0));
        select_where(app, |_, n| n.start >= s && n.pitch == p);
    }
    if item(ui, true, tx("Tutto all’interno dei localizzatori", "All Inside Locators")) {
        let rs = app.selected_region_ref().map(|r| r.start).unwrap_or(0);
        let (l, r) = (app.project.loop_start, app.project.loop_end);
        select_where(app, |_, n| rs + n.start >= l && rs + n.start < r);
    }
    ui.separator();
    if item(ui, true, tx("Note mute", "Muted Notes")) {
        select_where(app, |_, n| n.muted);
    }
    if item(ui, true, tx("Note sovrapposte", "Overlapped Notes")) {
        let all = ns.clone();
        select_where(app, |i, n| all.iter().enumerate().any(|(j, o)| j != i && o.pitch == n.pitch && o.start < n.start + n.length && n.start < o.start + o.length));
    }
    if item(ui, has, tx("Note dello stesso colore", "Same-Colored Notes")) {
        let v = first.map(|n| n.velocity / 16).unwrap_or(0);
        select_where(app, |_, n| n.velocity / 16 == v);
    }
    if item(ui, has, tx("Stesso nome di nota", "Same Note Name")) {
        let names: Vec<u8> = sel_pitches.iter().map(|p| p % 12).collect();
        select_where(app, |_, n| names.contains(&(n.pitch % 12)));
    }
    if item(ui, has, tx("Stesso tono di nota", "Same Note Pitch")) {
        select_where(app, |_, n| sel_pitches.contains(&n.pitch));
    }
    if item(ui, has, tx("Stesso canale MIDI", "Same MIDI Channel")) {
        // Le note di una regione usano tutte il canale della traccia.
        select_where(app, |_, _| true);
    }
    ui.separator();
    if item(ui, true, tx("Note più alte", "Highest Notes")) {
        let all = ns.clone();
        select_where(app, |_, n| {
            !all.iter().any(|o| o.pitch > n.pitch && o.start < n.start + n.length && n.start < o.start + o.length)
        });
    }
    if item(ui, true, tx("Note più basse", "Lowest Notes")) {
        let all = ns.clone();
        select_where(app, |_, n| {
            !all.iter().any(|o| o.pitch < n.pitch && o.start < n.start + n.length && n.start < o.start + o.length)
        });
    }
    ui.separator();
    if item(ui, true, tx("Inverti selezione", "Invert Selection")) {
        let sel = app.selected_notes.clone();
        select_where(app, |i, _| !sel.contains(&i));
    }
}

pub fn repeat_notes(app: &mut SonoraApp, times: u64) {
    let ns = notes(app);
    let sel = app.selected_notes.clone();
    let picked: Vec<Note> = sel.iter().filter_map(|&i| ns.get(i).copied()).collect();
    let Some(a) = picked.iter().map(|n| n.start).min() else { return };
    let b = picked.iter().map(|n| n.start + n.length).max().unwrap_or(a);
    let len = b - a;
    if let Some(r) = app.selected_region_mut() {
        for k in 1..=times {
            r.notes.extend(picked.iter().map(|n| Note { start: n.start + len * k, ..*n }));
        }
    }
}

pub fn split_at_playhead(app: &mut SonoraApp) {
    let rs = app.selected_region_ref().map(|r| r.start).unwrap_or(0);
    let at = (app.position().max(0.0) as u64).saturating_sub(rs);
    let sel = app.selected_notes.clone();
    if let Some(r) = app.selected_region_mut() {
        let mut add = Vec::new();
        for i in sel {
            if let Some(n) = r.notes.get_mut(i) {
                if at > n.start && at < n.start + n.length {
                    let end = n.start + n.length;
                    n.length = at - n.start;
                    add.push(Note { start: at, length: end - at, ..*n });
                }
            }
        }
        r.notes.extend(add);
    }
}

/// Unisci note: le note selezionate della stessa altezza diventano una nota sola.
pub fn join_notes(app: &mut SonoraApp) {
    let ns = notes(app);
    let sel = app.selected_notes.clone();
    let mut pitches: Vec<u8> = sel.iter().filter_map(|&i| ns.get(i).map(|n| n.pitch)).collect();
    pitches.sort_unstable();
    pitches.dedup();
    let mut keep: Vec<Note> = ns.iter().enumerate().filter(|(i, _)| !sel.contains(i)).map(|(_, n)| *n).collect();
    for p in pitches {
        let group: Vec<Note> = sel.iter().filter_map(|&i| ns.get(i).copied()).filter(|n| n.pitch == p).collect();
        let a = group.iter().map(|n| n.start).min().unwrap_or(0);
        let b = group.iter().map(|n| n.start + n.length).max().unwrap_or(a);
        if let Some(f) = group.iter().min_by_key(|n| n.start) {
            keep.push(Note { start: a, length: b - a, ..*f });
        }
    }
    if let Some(r) = app.selected_region_mut() {
        r.notes = keep;
    }
    app.selected_notes.clear();
}

fn nudge_items(app: &mut SonoraApp, ui: &mut Ui) {
    let has = !app.selected_notes.is_empty();
    let d = app.nudge_ticks() as i64;
    for (k, l) in [
        (0u8, tx("Sposta la posizione a destra di un valore di spostamento", "Nudge Position Right by Nudge Value")),
        (1, tx("Sposta la posizione a sinistra di un valore di spostamento", "Nudge Position Left by Nudge Value")),
        (2, tx("Allunga di un valore di spostamento", "Nudge Length Right by Nudge Value")),
        (3, tx("Accorcia di un valore di spostamento", "Nudge Length Left by Nudge Value")),
    ] {
        if item(ui, has, l) {
            edit_sel(app, |n| match k {
                0 => n.start = (n.start as i64 + d) as u64,
                1 => n.start = (n.start as i64 - d).max(0) as u64,
                2 => n.length = (n.length as i64 + d) as u64,
                _ => n.length = (n.length as i64 - d).max(1) as u64,
            });
        }
    }
    crate::theme::menu_btn(ui, tx("Imposta valore di spostamento su", "Set Nudge Value to"), |ui| crate::arrcmds::nudge_value_menu(app, ui));
}

/// Taglia fine nota: alle note successive o selezionate, con spazio o sovrapposizione.
pub fn trim_items(app: &mut SonoraApp, ui: &mut Ui) {
    let has = !app.selected_notes.is_empty();
    let items: [(u8, &str); 6] = [
        (0, tx("Taglia fine nota per rimuovere sovrapposizioni con note selezionate", "Trim Note End to Remove Overlaps with Selected Notes")),
        (1, tx("Taglia fine nota per rimuovere sovrapposizioni con note successive (spazio di 8 tick)", "Trim Note End to Remove Overlaps with Following Notes (8 Tick Gap)")),
        (2, tx("Taglia fine nota alle note selezionate (spazio di 8 tick)", "Trim Note End to Selected Notes (8 Tick Gap)")),
        (3, tx("Taglia fine nota alle note selezionate (sovrapposizione di 4 tick)", "Trim Note End to Selected Notes (4 Tick Overlap)")),
        (4, tx("Taglia fine nota alle note successive (spazio di 8 tick)", "Trim Note End to Following Notes (8 Tick Gap)")),
        (5, tx("Taglia fine nota alle note successive (sovrapposizione di 4 tick)", "Trim Note End to Following Notes (4 Tick Overlap)")),
    ];
    for (k, l) in items {
        if item(ui, has, l) {
            trim_ends(app, k);
        }
    }
}

pub fn trim_ends(app: &mut SonoraApp, k: u8) {
    let ns = notes(app);
    let sel = app.selected_notes.clone();
    // Note di riferimento: selezionate o tutte.
    let refs: Vec<u64> = if matches!(k, 0 | 2 | 3) { sel.iter().filter_map(|&i| ns.get(i).map(|n| n.start)).collect() } else { ns.iter().map(|n| n.start).collect() };
    let gap: i64 = match k {
        1 | 2 | 4 => -8,
        3 | 5 => 4,
        _ => 0,
    };
    let only_overlap = matches!(k, 0 | 1);
    if let Some(r) = app.selected_region_mut() {
        for &i in &sel {
            let Some(n) = r.notes.get(i).copied() else { continue };
            let Some(next) = refs.iter().copied().filter(|&s| s > n.start).min() else { continue };
            let end = n.start + n.length;
            if only_overlap && end <= next {
                continue;
            }
            let new_end = (next as i64 + gap).max(n.start as i64 + 1) as u64;
            r.notes[i].length = new_end - n.start;
        }
    }
}

fn transpose_items(app: &mut SonoraApp, ui: &mut Ui) {
    let has = !app.selected_notes.is_empty();
    for (d, l, sc) in [
        (1i32, tx("Trasponi di +1 semitono", "Transpose +1 Semitone"), "Alt+↑"),
        (-1, tx("Trasponi di −1 semitono", "Transpose −1 Semitone"), "Alt+↓"),
        (12, tx("Trasponi di +12 semitoni", "Transpose +12 Semitones"), "Alt+Shift+↑"),
        (-12, tx("Trasponi di −12 semitoni", "Transpose −12 Semitones"), "Alt+Shift+↓"),
    ] {
        if item_sc(ui, has, l, sc) {
            edit_sel(app, |n| n.pitch = (n.pitch as i32 + d).clamp(0, 127) as u8);
        }
    }
}

// ------------------------------------------------------------------ Funzioni

pub fn functions_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let has = !app.selected_notes.is_empty();
    if check(ui, app.pr_time_handles, tx("Maniglie tempo", "Time Handles"), "") {
        app.pr_time_handles = !app.pr_time_handles;
        app.pr_th = None;
    }
    ui.separator();
    if item_sc(ui, true, tx("Quantizza note", "Quantize Notes"), &app.keys.text(A::Quantize)) {
        quantize_time(app);
    }
    if item(ui, has, tx("Dequantizza", "Dequantize")) {
        dequantize(app);
    }
    if check(ui, app.pr_include_ctrl, tx("Includi eventi MIDI che non sono note", "Include Non-Note MIDI Events"), "") {
        app.pr_include_ctrl = !app.pr_include_ctrl;
    }
    ui.separator();
    if item(ui, has, tx("Silenzia note", "Mute Notes")) {
        let on = app.selected_notes.first().and_then(|&i| notes(app).get(i).map(|n| !n.muted)).unwrap_or(true);
        edit_sel(app, |n| n.muted = on);
    }
    if item(ui, app.selected_region_ref().is_some(), tx("Converti pedale sustain in lunghezza nota", "Convert Sustain Pedal to Note Length")) {
        if let Some(r) = app.selected_region_mut() {
            sustain_to_length(r);
        }
    }
    if item(ui, app.selected_region_ref().is_some(), tx("Imposta canale MIDI su numero voce", "Set MIDI Channel to Voice Number")) {
        set_channel_to_voice(app);
    }
    if item(ui, app.selected_region_ref().is_some(), tx("Inserisci impostazioni MIDI dello strumento come eventi", "Insert Instrument MIDI Settings as Events")) {
        if let Some(id) = app.selected_region.map(|r| r.1) {
            insert_instrument_settings(app, id);
        }
    }
    ui.separator();
    crate::theme::menu_btn(ui, tx("Trasformazione MIDI", "MIDI Transform"), |ui| {
        midi_transform_submenu(app, ui, has);
    });
    ui.separator();
    if item(ui, has, tx("Blocca posizione SMPTE", "Lock SMPTE Position")) {
        lock_smpte(app, true);
    }
    if item(ui, has, tx("Sblocca posizione SMPTE", "Unlock SMPTE Position")) {
        lock_smpte(app, false);
    }
}

/// Imposta canale MIDI su numero voce: ogni nota (selezionata, o tutte) prende come canale il numero
/// della voce/rigo in cui compare nello stile di rigo della traccia (1 = rigo superiore).
pub fn set_channel_to_voice(app: &mut SonoraApp) {
    let Some((tid, rid)) = app.selected_region else { return };
    let Some(t) = app.project.track(tid).cloned() else { return };
    let Some(r) = app.selected_region_ref().cloned() else { return };
    let refs: Vec<(u8, u64, u64, crate::notation::NoteRef)> = r.notes.iter().enumerate().map(|(i, n)| (n.pitch, r.start + n.start, n.length, crate::notation::NoteRef { track: tid, region: rid, index: i })).collect();
    let (staves, transpose) = crate::notation::staves_for(&app.project, &t, &refs);
    let sel = app.selected_notes.clone();
    if let Some(r) = app.selected_region_mut() {
        for (i, n) in r.notes.iter_mut().enumerate() {
            if !sel.is_empty() && !sel.contains(&i) {
                continue;
            }
            let p = (n.pitch as i16 + transpose as i16).clamp(0, 127) as u8;
            let voice = staves.iter().position(|s| p >= s.lo && p <= s.hi).unwrap_or(0);
            n.channel = (voice + 1) as u8;
        }
    }
    app.status = tx("Canale MIDI impostato sul numero di voce", "MIDI channel set to voice number").into();
}

/// Converti pedale sustain in lunghezza nota: le note tenute dal pedale (CC 64 ≥ 64) si allungano
/// fino al rilascio, e gli eventi del pedale vengono eliminati.
pub fn sustain_to_length(r: &mut engine::Region) {
    let mut ped: Vec<(u64, bool)> = r.ctrl.iter().filter(|e| e.kind == engine::CtrlKind::Control && e.num == 64).map(|e| (e.tick, e.value >= 64)).collect();
    ped.sort_by_key(|x| x.0);
    let down_at = |t: u64| ped.iter().rev().find(|x| x.0 <= t).is_some_and(|x| x.1);
    let release_after = |t: u64| ped.iter().find(|x| x.0 >= t && !x.1).map(|x| x.0);
    let notes = r.notes.clone();
    for (i, n) in r.notes.iter_mut().enumerate() {
        let end = n.start + n.length;
        if !down_at(end) {
            continue;
        }
        let rel = release_after(end).unwrap_or(r.length);
        // La nota non supera la stessa nota suonata di nuovo.
        let next = notes.iter().enumerate().filter(|(j, m)| *j != i && m.pitch == n.pitch && m.start > n.start).map(|(_, m)| m.start).min();
        let stop = next.map_or(rel, |x| x.min(rel));
        n.length = stop.saturating_sub(n.start).max(n.length);
    }
    r.ctrl.retain(|e| !(e.kind == engine::CtrlKind::Control && e.num == 64));
}

/// Inserisci impostazioni MIDI dello strumento come eventi: programma (con banco), volume e pan
/// della traccia all'inizio della regione.
pub fn insert_instrument_settings(app: &mut SonoraApp, region: u64) {
    let Some(tid) = app.track_of_region(region) else { return };
    let Some(t) = app.project.track(tid) else { return };
    let (prog, bank, vol, pan) = match &t.ext_midi {
        Some(e) => (e.program, e.bank, e.volume, e.pan),
        None => (None, None, Some((engine::db_to_gain(t.volume_db).clamp(0.0, 1.0) * 100.0).round() as u8), Some(((t.pan + 1.0) * 63.5).round().clamp(0.0, 127.0) as u8)),
    };
    let mut ev = Vec::new();
    let cc = |num: u8, v: u8| engine::CtrlEvent { tick: 0, kind: engine::CtrlKind::Control, num, value: v as i32, channel: 0 };
    if let Some(b) = bank {
        ev.push(cc(0, (b >> 7) as u8 & 127));
        ev.push(cc(32, b as u8 & 127));
    }
    if let Some(p) = prog {
        ev.push(engine::CtrlEvent { tick: 0, kind: engine::CtrlKind::Program, num: 0, value: p as i32, channel: 0 });
    }
    if let Some(v) = vol {
        ev.push(cc(7, v));
    }
    if let Some(v) = pan {
        ev.push(cc(10, v));
    }
    if let Some(r) = app.region_mut(region) {
        r.ctrl.retain(|e| !(e.tick == 0 && (e.kind == engine::CtrlKind::Program || (e.kind == engine::CtrlKind::Control && matches!(e.num, 0 | 32 | 7 | 10)))));
        r.ctrl.splice(0..0, ev);
    }
}

/// Quantizza tempo (inspector locale): griglia, potenza e swing sulle note selezionate (o tutte).
pub fn quantize_time(app: &mut SonoraApp) {
    let grid = app.pr_grid.ticks(app.project.ticks_per_bar()).max(1);
    let strength = app.pr_strength as f64 / 100.0;
    let swing = app.pr_swing;
    let include_ctrl = app.pr_include_ctrl;
    let sel = app.selected_notes.clone();
    if let Some(r) = app.selected_region_mut() {
        for (i, n) in r.notes.iter_mut().enumerate() {
            if !sel.is_empty() && !sel.contains(&i) {
                continue;
            }
            let base = n.orig.unwrap_or(n.start);
            let t = engine::regparams::grid_target(base, grid, swing, 0, None);
            n.quantize_to((base as f64 + (t as f64 - base as f64) * strength).round().max(0.0) as u64);
        }
        // Includi eventi MIDI che non sono note: anche i controller vengono quantizzati.
        if include_ctrl {
            for e in r.ctrl.iter_mut() {
                let t = engine::regparams::grid_target(e.tick, grid, swing, 0, None);
                e.tick = (e.tick as f64 + (t as f64 - e.tick as f64) * strength).round().max(0.0) as u64;
            }
        }
    }
    app.status = tx("Note quantizzate", "Notes quantized").into();
}

/// Dequantizza: le note tornano alla posizione che avevano prima della quantizzazione.
pub fn dequantize(app: &mut SonoraApp) {
    let sel = app.selected_notes.clone();
    if let Some(r) = app.selected_region_mut() {
        for (i, n) in r.notes.iter_mut().enumerate() {
            if !sel.is_empty() && !sel.contains(&i) {
                continue;
            }
            n.dequantize();
        }
    }
    app.status = tx("Note dequantizzate", "Notes dequantized").into();
}

/// Blocca/Sblocca posizione SMPTE delle note selezionate.
pub fn lock_smpte(app: &mut SonoraApp, on: bool) {
    edit_sel(app, |n| n.locked = on);
    app.status = if on { tx("Posizione SMPTE bloccata", "SMPTE position locked") } else { tx("Posizione SMPTE sbloccata", "SMPTE position unlocked") }.into();
}

/// Quantizza scala: le altezze vanno alla nota della scala più vicina.
pub fn quantize_scale(app: &mut SonoraApp) {
    let Some((root, minor)) = app.pr_scale else { return };
    const MAJ: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
    const MIN: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];
    let steps = if minor { MIN } else { MAJ };
    let sel = app.selected_notes.clone();
    if let Some(r) = app.selected_region_mut() {
        for (i, n) in r.notes.iter_mut().enumerate() {
            if !sel.is_empty() && !sel.contains(&i) {
                continue;
            }
            let rel = (n.pitch as i32 - root as i32).rem_euclid(12) as u8;
            if steps.contains(&rel) {
                continue;
            }
            // Verso il basso a parità di distanza.
            let down = (1..12).find(|d| steps.contains(&((rel as i32 - d).rem_euclid(12) as u8))).unwrap_or(1);
            let up = (1..12).find(|d| steps.contains(&((rel as i32 + d).rem_euclid(12) as u8))).unwrap_or(1);
            let d = if up < down { up } else { -down };
            n.pitch = (n.pitch as i32 + d).clamp(0, 127) as u8;
        }
    }
}

// ------------------------------------------------------------------ Vista

pub fn view_menu(app: &mut SonoraApp, ui: &mut Ui) {
    if check(ui, app.pr_link, tx("Link", "Link"), "") {
        app.pr_link = !app.pr_link;
    }
    ui.separator();
    if check(ui, app.pr_one_track, tx("Una traccia", "One Track"), "") {
        app.pr_one_track = !app.pr_one_track;
    }
    let _ = check(ui, true, tx("Regioni selezionate", "Selected Regions"), "");
    ui.separator();
    if check(ui, app.pr_hide_inspector, tx("Nascondi inspector locale", "Hide Local Inspector"), "") {
        app.pr_hide_inspector = !app.pr_hide_inspector;
    }
    let drums = app.selected_region.and_then(|(t, _)| app.project.track(t)).is_some_and(|t| t.kind() == engine::InstrumentKind::Drums);
    let _ = ui.add_enabled(false, crate::theme::selb(ui, drums, tx("Nomi percussioni", "Drum Names")));
    if check(ui, app.pr_note_labels, tx("Etichette delle note", "Note Labels"), "") {
        app.pr_note_labels = !app.pr_note_labels;
    }
    ui.separator();
    later(ui, tx("Trasposizione regione", "Region Transpose"));
    crate::piano::note_color_menu(app, ui);
    let sc = app.keys.text(A::ScrollInPlay);
    if check(ui, app.win.scroll_in_play, tx("Riproduzione con scorrimento", "Scroll in Play"), &sc) {
        app.win.scroll_in_play = !app.win.scroll_in_play;
    }
    ui.separator();
    later(ui, tx("Righello secondario", "Secondary Ruler"));
    later(ui, tx("Mostra Tracce globali", "Show Global Tracks"));
    if item(ui, true, tx("Configura tracce globali…", "Configure Global Tracks…")) {
        app.global_config = true;
    }
    later(ui, tx("Pulsanti di protezione traccia globale", "Global Track Protect Buttons"));
}

// ------------------------------------------------------------------ menu contestuale nota

pub fn note_menu(app: &mut SonoraApp, ui: &mut Ui, art_names: &[(u8, String)]) {
    let has = !app.selected_notes.is_empty();
    if item(ui, app.selected_notes.len() == 1, tx("Definisci come nota di default", "Define as Default Note")) {
        if let Some(n) = app.selected_notes.first().and_then(|&i| notes(app).get(i).copied()) {
            app.pr_velocity = n.velocity;
            app.pr_default_len = Some(n.length);
        }
    }
    ui.separator();
    act(ui, app, has, tx("Taglia", "Cut"), A::Cut);
    act(ui, app, has, tx("Copia", "Copy"), A::Copy);
    let clip = matches!(app.clipboard, Some(crate::app::Clipboard::Notes(_)));
    act(ui, app, clip, tx("Incolla e sostituisci", "Paste Replace"), A::PasteReplace);
    act(ui, app, has, tx("Elimina", "Delete"), A::Delete);
    ui.separator();
    let ns = notes(app);
    let first = app.selected_notes.first().and_then(|&i| ns.get(i).copied());
    let sel_pitches: Vec<u8> = app.selected_notes.iter().filter_map(|&i| ns.get(i).map(|n| n.pitch)).collect();
    if item(ui, true, tx("Inverti selezione", "Invert Selection")) {
        let sel = app.selected_notes.clone();
        select_where(app, |i, _| !sel.contains(&i));
    }
    if item(ui, has, tx("Seleziona tutti gli elementi successivi", "Select All Following")) {
        let s = first.map(|n| n.start).unwrap_or(0);
        select_where(app, |_, n| n.start >= s);
    }
    if item(ui, has, tx("Tutti gli elementi successivi dello stesso tono", "All Following of Same Pitch")) {
        let (s, p) = first.map(|n| (n.start, n.pitch)).unwrap_or((0, 0));
        select_where(app, |_, n| n.start >= s && n.pitch == p);
    }
    if item(ui, has, tx("Seleziona le stesse sottoposizioni", "Select Same Subpositions")) {
        let beat_off: Vec<u64> = app.selected_notes.iter().filter_map(|&i| ns.get(i).map(|n| n.start % PPQ)).collect();
        select_where(app, |_, n| beat_off.contains(&(n.start % PPQ)));
    }
    act(ui, app, has && !art_names.is_empty(), tx("Seleziona la stessa articolazione", "Select Same Articulation"), A::SelectSameArticulation);
    if item(ui, has, tx("Stesso tono di nota", "Same Note Pitch")) {
        select_where(app, |_, n| sel_pitches.contains(&n.pitch));
    }
    if item(ui, has, tx("Stesso nome di nota", "Same Note Name")) {
        let names: Vec<u8> = sel_pitches.iter().map(|p| p % 12).collect();
        select_where(app, |_, n| names.contains(&(n.pitch % 12)));
    }
    if item(ui, has, tx("Note dello stesso colore", "Same-Colored Notes")) {
        let v = first.map(|n| n.velocity / 16).unwrap_or(0);
        select_where(app, |_, n| n.velocity / 16 == v);
    }
    ui.separator();
    ui.add_enabled_ui(has && !art_names.is_empty(), |ui| {
        crate::theme::menu_btn(ui, tx("Articolazione", "Articulation"), |ui| {
            if crate::theme::btn(ui, "–").clicked() {
                crate::piano::set_articulation(app, 0);
                ui.close();
            }
            for (id, name) in art_names {
                if crate::theme::btn(ui, name).clicked() {
                    crate::piano::set_articulation(app, *id);
                    ui.close();
                }
            }
        });
    });
    trim_items(app, ui);
    ui.separator();
    nudge_items(app, ui);
    ui.separator();
    transpose_items(app, ui);
    ui.separator();
    crate::piano::note_color_items(app, ui, !art_names.is_empty());
}

// ------------------------------------------------------------------ inspector locale

pub fn local_inspector(app: &mut SonoraApp, ui: &mut Ui, rect: Rect) {
    use eframe::egui::{Align2, Color32, CornerRadius, FontId, Id, Sense, Stroke, StrokeKind, pos2, vec2};
    // Geometria dell'AX (x e y dall'angolo dell'inspector, editor in basso: 237,689): fondo
    // #575757, contenuto alto 327 che scorre, barra di scorrimento a destra (14 pt).
    const CONTENT_H: f32 = 327.0;
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, Color32::from_rgb(0x57, 0x57, 0x57));
    let sid = Id::new("pr_insp_scroll");
    let max_off = (CONTENT_H - rect.height()).max(0.0);
    let mut off: f32 = ui.data(|d| d.get_temp(sid)).unwrap_or(0.0f32).clamp(0.0, max_off);
    if ui.rect_contains_pointer(rect) {
        off = (off - ui.input(|i| i.smooth_scroll_delta().y)).clamp(0.0, max_off);
    }
    // Barra di scorrimento (PNG: corsia #606060, cursore #909090).
    let track = Rect::from_min_max(pos2(rect.right() - 14.0, rect.top()), pos2(rect.right() - 1.0, rect.bottom()));
    p.rect_filled(track, 0.0, Color32::from_rgb(0x60, 0x60, 0x60));
    if max_off > 0.0 {
        let h = (rect.height() * rect.height() / CONTENT_H).max(20.0);
        let ty = rect.top() + 2.0 + (rect.height() - h - 4.0) * off / max_off;
        let thumb = Rect::from_min_size(pos2(track.left() + 4.0, ty), vec2(8.0, h));
        p.rect_filled(thumb, CornerRadius::same(4), Color32::from_rgb(0x90, 0x90, 0x90));
        let tr = ui.interact(track, Id::new("pr_insp_sb"), Sense::drag());
        if tr.dragged() {
            off = (off + tr.drag_delta().y * CONTENT_H / rect.height()).clamp(0.0, max_off);
        }
    }
    ui.data_mut(|d| d.insert_temp(sid, off));
    let clip = Rect::from_min_max(rect.min, pos2(track.left(), rect.bottom()));
    // Bordo destro dei controlli: 20 pt dal bordo (più la barra se il contenuto scorre). AX:
    // editor in basso 203 (238 − 35), finestra 271 (290 − 19), batteria 167 (187 − 20).
    let rr = rect.width() - 20.0 - if max_off > 0.0 { 14.0 } else { 0.0 };
    let pw = rr - 60.0;
    // Primo menu della scala largo 91 (AX 92 in basso, 90 nella finestra), il secondo prende il resto.
    let p1 = 91.0f32.min(pw * 0.645).round();
    let o = rect.min - vec2(0.0, off);
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + vec2(x, y), vec2(w, h));
    let p = ui.painter_at(clip);
    let lab = Color32::from_gray(0xcf);
    let txt = |p: &egui::Painter, x: f32, cy: f32, s: &str, c: Color32, right: bool| {
        p.text(o + vec2(x, cy), if right { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, s, FontId::proportional(13.0), c);
    };
    let popup = |ui: &mut Ui, r: Rect, s: &str, en: bool, id: &str| -> egui::Response {
        let p = ui.painter_at(clip);
        p.rect_filled(r, CornerRadius::same(5), Color32::from_rgb(0x66, 0x66, 0x66));
        let c = if en { Color32::WHITE } else { Color32::from_gray(0xa0) };
        p.with_clip_rect(r.shrink2(vec2(8.0, 0.0)).intersect(clip)).text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, s, FontId::proportional(13.0), c);
        let x = r.right() - 11.0;
        for d in [-1.0f32, 1.0] {
            p.line_segment([pos2(x - 3.0, r.center().y + 1.5 * d), pos2(x, r.center().y + 4.5 * d)], Stroke::new(1.2, c));
            p.line_segment([pos2(x + 3.0, r.center().y + 1.5 * d), pos2(x, r.center().y + 4.5 * d)], Stroke::new(1.2, c));
        }
        ui.interact(r.intersect(clip), Id::new(id), if en { Sense::click() } else { Sense::hover() })
    };
    let qbtn = |ui: &mut Ui, r: Rect, en: bool, id: &str| -> bool {
        let p = ui.painter_at(clip);
        p.rect_filled(r, CornerRadius::same(5), Color32::from_rgb(0x66, 0x66, 0x66));
        p.text(r.center(), Align2::CENTER_CENTER, "Q", FontId::proportional(13.0), if en { Color32::WHITE } else { Color32::from_gray(0xa0) });
        en && ui.interact(r.intersect(clip), Id::new(id), Sense::click()).clicked()
    };
    // Cursore: corsia 4 pt #444444 bordo #404040, manopola tonda 21 pt #949494.
    let slider = |ui: &mut Ui, r: Rect, v: &mut f32, id: &str| -> bool {
        let p = ui.painter_at(clip);
        let cy = r.center().y;
        let tr = Rect::from_min_max(pos2(r.left() + 1.0, cy - 2.0), pos2(r.right() - 1.0, cy + 2.0));
        p.rect_filled(tr, CornerRadius::same(2), Color32::from_rgb(0x44, 0x44, 0x44));
        p.rect_stroke(tr, CornerRadius::same(2), Stroke::new(1.0, Color32::from_rgb(0x40, 0x40, 0x40)), StrokeKind::Inside);
        let x = r.left() + 10.5 + *v * (r.width() - 21.0);
        p.circle_filled(pos2(x, cy), 10.5, Color32::from_rgb(0x94, 0x94, 0x94));
        let resp = ui.interact(r.intersect(clip), Id::new(id), Sense::click_and_drag());
        if let Some(pp) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
            let nv = ((pp.x - r.left() - 10.5) / (r.width() - 21.0)).clamp(0.0, 1.0);
            if (nv - *v).abs() > 1e-4 {
                *v = nv;
                return true;
            }
        }
        false
    };
    let sep = |y: f32| p.line_segment([o + vec2(0.0, y + 0.5), o + vec2(track.left() - rect.left(), y + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x42, 0x42, 0x42)));

    // Quantizza tempo (classico).
    // Inspector stretto (tastiera della batteria): Logic accorcia il titolo («Quantizza tempo»).
    let qt = if rect.width() < 200.0 { tx("Quantizza tempo", "Time Quantize") } else { tx("Quantizza tempo (classico)", "Time Quantize (classic)") };
    txt(&p, 19.0, 18.0, qt, lab, false);
    let g = popup(ui, at(19.0, 30.0, pw, 23.0), &engine::tf!("Nota da {}", "{} Note", app.pr_grid.label()), true, "pr_li_grid");
    egui::Popup::menu(&g).show(|ui| {
        for gr in crate::app::Grid::ALL {
            if ui.add(crate::theme::selb(ui, app.pr_grid == gr, engine::tf!("Nota da {}", "{} Note", gr.label()))).clicked() {
                app.pr_grid = gr;
                ui.close();
            }
        }
    });
    if qbtn(ui, at(rr - 35.0, 30.0, 35.0, 23.0), true, "pr_li_q") {
        quantize_time(app);
    }
    txt(&p, 19.0, 67.5, tx("Potenza", "Strength"), lab, false);
    txt(&p, rr + 2.0, 67.5, &app.pr_strength.to_string(), Color32::WHITE, true);
    let mut f = app.pr_strength as f32 / 100.0;
    if slider(ui, at(19.0, 80.0, rr - 18.0, 22.0), &mut f, "pr_li_str") {
        app.pr_strength = (f * 100.0).round() as _;
    }
    txt(&p, 19.0, 116.5, tx("Swing", "Swing"), lab, false);
    txt(&p, rr + 2.0, 116.5, &app.pr_swing.to_string(), Color32::WHITE, true);
    let mut f = app.pr_swing as f32 / 100.0;
    if slider(ui, at(19.0, 129.0, rr - 18.0, 22.0), &mut f, "pr_li_sw") {
        app.pr_swing = (f * 100.0).round() as _;
    }
    sep(167.0);
    // Quantizza scala.
    txt(&p, 20.0, 186.0, tx("Quantizza scala", "Scale Quantize"), lab, false);
    const IT: [&str; 12] = ["Do", "Do#", "Re", "Mib", "Mi", "Fa", "Fa#", "Sol", "Lab", "La", "Sib", "Si"];
    const EN: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
    let names = if engine::lang::current() == engine::lang::Lang::Italian { IT } else { EN };
    let cur = app.pr_scale.map(|(r, _)| names[r as usize % 12].to_string()).unwrap_or_else(|| tx("Non attivo", "Off").to_string());
    let sr = popup(ui, at(19.0, 198.0, p1, 23.0), &cur, true, "pr_li_scale");
    egui::Popup::menu(&sr).show(|ui| {
        if ui.add(crate::theme::selb(ui, app.pr_scale.is_none(), tx("Non attivo", "Off"))).clicked() {
            app.pr_scale = None;
            ui.close();
        }
        for (k, n) in names.iter().enumerate() {
            if ui.add(crate::theme::selb(ui, app.pr_scale.is_some_and(|s| s.0 == k as u8), *n)).clicked() {
                app.pr_scale = Some((k as u8, app.pr_scale.map(|s| s.1).unwrap_or(false)));
                ui.close();
            }
        }
    });
    let minor = app.pr_scale.is_some_and(|s| s.1);
    let mr = popup(ui, at(25.0 + p1, 198.0, pw - p1 - 6.0, 23.0), if minor { tx("Minore (eolia)", "Minor (Aeolian)") } else { tx("Maggiore (ionia)", "Major (Ionian)") }, true, "pr_li_mode");
    egui::Popup::menu(&mr).show(|ui| {
        if ui.add(crate::theme::selb(ui, !minor, tx("Maggiore (ionia)", "Major (Ionian)"))).clicked() {
            app.pr_scale = app.pr_scale.map(|s| (s.0, false));
            ui.close();
        }
        if ui.add(crate::theme::selb(ui, minor, tx("Minore (eolia)", "Minor (Aeolian)"))).clicked() {
            app.pr_scale = app.pr_scale.map(|s| (s.0, true));
            ui.close();
        }
    });
    if qbtn(ui, at(rr - 35.0, 198.0, 35.0, 23.0), true, "pr_li_sq") {
        quantize_scale(app);
    }
    // «Allinea alla scala»: attivo solo con una scala scelta (AX: disattivato con «Non attivo»).
    {
        let en = app.pr_scale.is_some();
        let b = at(22.0, 229.0, 14.0, 14.0);
        let p = ui.painter_at(clip);
        p.rect_filled(b, CornerRadius::same(3), Color32::from_rgb(0x66, 0x66, 0x66));
        if app.pr_snap_scale && en {
            crate::widgets::paint_glyph(&p, b.center(), crate::widgets::Glyph::Check, Color32::WHITE);
        }
        p.text(o + vec2(43.0, 236.5), Align2::LEFT_CENTER, tx("Allinea alla scala", "Snap to Scale"), FontId::proportional(13.0), if en { lab } else { Color32::from_gray(0x8a) });
        if en && ui.interact(at(22.0, 228.0, rr - 22.0, 17.0).intersect(clip), Id::new("pr_li_snapscale"), Sense::click()).clicked() {
            app.pr_snap_scale = !app.pr_snap_scale;
        }
    }
    sep(256.0);
    txt(&p, 20.0, 275.0, tx("Velocity", "Velocity"), lab, false);
    txt(&p, rr + 2.0, 275.0, &app.pr_velocity.to_string(), Color32::WHITE, true);
    let mut f = (app.pr_velocity as f32 - 1.0) / 126.0;
    if slider(ui, at(19.0, 288.0, rr - 18.0, 22.0), &mut f, "pr_li_vel") {
        let v = (1.0 + f * 126.0).round() as u8;
        app.pr_velocity = v;
        // Con note selezionate il cursore cambia anche la loro velocity, come in Logic.
        edit_sel(app, |n| n.velocity = v);
    }
    let _ = RichText::new("");
    let _ = UiBuilder::new();
}

// ------------------------------------------------------------------ MIDI Transform (piano roll)

fn midi_transform_submenu(app: &mut SonoraApp, ui: &mut Ui, has: bool) {
    use crate::midixform::{self as mx, Defaults as D};
    if crate::theme::btn(ui, tx("Apri finestra Trasformazione MIDI…", "Open MIDI Transform Window…")).clicked() {
        app.win.transform = Some(Default::default());
        ui.close();
    }
    ui.separator();
    macro_rules! xf {
        ($label:expr, $body:expr) => {
            if item(ui, has, $label) {
                let sel = app.selected_notes.clone();
                if let Some(r) = app.selected_region_mut() {
                    let idx = if sel.is_empty() { (0..r.notes.len()).collect() } else { sel };
                    $body(&mut r.notes, &idx);
                }
            }
        };
    }
    xf!(tx("Velocity fissa", "Fixed Velocity"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::fixed_velocity(n, s, D::VELOCITY));
    xf!(tx("Tono casuale", "Random Pitch"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::random_pitch(n, s, D::PITCH_LO, D::PITCH_HI));
    xf!(tx("Velocity casuale", "Random Velocity"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::random_velocity(n, s, D::VEL_LO, D::VEL_HI));
    xf!(tx("Tono, velocity, lunghezza casuali", "Random Pitch, Velocity, Length"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::random_all(n, s, D::PITCH_LO, D::PITCH_HI, D::VEL_LO, D::VEL_HI, D::NOTE_LEN_MIN, D::NOTE_LEN));
    xf!(tx("Crescendo", "Crescendo"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::crescendo(n, s, D::CRESC_START, D::CRESC_END));
    ui.separator();
    xf!(tx("Velocità doppia", "Double Speed"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::double_speed(n, s));
    xf!(tx("Velocità al 50%", "Half Speed"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::half_speed(n, s));
    xf!(tx("Umanizza", "Humanize"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::humanize(n, s, D::HUMANIZE_POS, D::HUMANIZE_VEL, D::HUMANIZE_LEN));
    ui.separator();
    xf!(tx("Inverti posizione", "Reverse Position"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::reverse_position(n, s));
    xf!(tx("Inverti tono", "Reverse Pitch"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::reverse_pitch(n, s));
    xf!(tx("Trasposizione", "Transposition"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::transposition(n, s, D::TRANSPOSE));
    ui.separator();
    xf!(tx("Velocity esponenziale", "Exponential Velocity"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::exponential_velocity(n, s, D::EXP_CURVE));
    xf!(tx("Limitatore velocity", "Velocity Limiter"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::velocity_limiter(n, s, D::VEL_LO, D::VEL_HI));
    ui.separator();
    xf!(tx("Lunghezza nota fissa", "Fixed Note Length"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::fixed_note_length(n, s, D::NOTE_LEN));
    xf!(tx("Lunghezza massima nota", "Maximum Note Length"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::maximum_note_length(n, s, D::NOTE_LEN_MAX));
    xf!(tx("Lunghezza minima nota", "Minimum Note Length"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::minimum_note_length(n, s, D::NOTE_LEN_MIN));
    xf!(tx("Quantizza lunghezza note", "Quantize Note Length"),
        |n: &mut Vec<Note>, s: &Vec<usize>| mx::quantize_note_length(n, s, D::GRID));
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{CtrlEvent, CtrlKind, PPQ};

    /// Pedale giù a 0, su alla battuta 2: la nota corta dura fino al rilascio; i CC 64 spariscono.
    /// Maniglie tempo: trascinando la destra al doppio le note raddoppiano; oltre il perno, con
    /// Maiusc l'ordine si inverte.
    #[test]
    fn maniglie_tempo() {
        let mut ns = vec![Note::new(60, 0, PPQ, 100), Note::new(62, PPQ, PPQ, 100)];
        let orig = vec![(0, 0, PPQ), (1, PPQ, PPQ)];
        crate::piano::stretch_notes(&mut ns, &orig, (0, PPQ * 2), true, PPQ * 4, false);
        assert_eq!((ns[1].start, ns[1].length), (PPQ * 2, PPQ * 2));
        // Maniglia sinistra (perno a destra, battito 2) portata a 4: le note si invertono.
        let mut ns = vec![Note::new(60, 0, PPQ, 100), Note::new(62, PPQ, PPQ, 100)];
        crate::piano::stretch_notes(&mut ns, &orig, (0, PPQ * 2), false, PPQ * 4, true);
        assert_eq!(ns[0].start, PPQ * 3);
        assert_eq!(ns[1].start, PPQ * 2);
    }

    #[test]
    fn pedale_in_lunghezza() {
        let mut r = engine::Region::new(1, "r", 0, PPQ * 16, vec![Note::new(60, 0, PPQ / 2, 100), Note::new(60, PPQ * 2, PPQ / 2, 100)]);
        r.ctrl.push(CtrlEvent { tick: 0, kind: CtrlKind::Control, num: 64, value: 127, channel: 0 });
        r.ctrl.push(CtrlEvent { tick: PPQ * 4, kind: CtrlKind::Control, num: 64, value: 0, channel: 0 });
        sustain_to_length(&mut r);
        assert_eq!(r.notes[0].length, PPQ * 2, "si ferma alla stessa nota successiva");
        assert_eq!(r.notes[1].length, PPQ * 2, "fino al rilascio del pedale");
        assert!(r.ctrl.is_empty());
    }
}

// ------------------------------------------------------------------ barra dei menu (Mb)

use crate::menumodel::Mb;

/// Unisci note: almeno due note selezionate della stessa altezza.
pub fn joinable(app: &SonoraApp) -> bool {
    let ns = notes(app);
    let p: Vec<u8> = app.selected_notes.iter().filter_map(|&i| ns.get(i).map(|n| n.pitch)).collect();
    p.iter().enumerate().any(|(i, a)| p.iter().skip(i + 1).any(|b| a == b))
}

/// Modifica ▸ Seleziona ▸ con il fuoco sul Piano roll (voci di Logic).
pub fn select_items(app: &mut SonoraApp, m: &mut Mb) {
    let has = !app.selected_notes.is_empty();
    let ns = notes(app);
    let first = app.selected_notes.first().and_then(|&i| ns.get(i).copied());
    let sel_pitches: Vec<u8> = app.selected_notes.iter().filter_map(|&i| ns.get(i).map(|n| n.pitch)).collect();
    if m.cmd(app, true, tx("Tutto", "All"), A::SelectAll) {
        select_where(app, |_, _| true);
    }
    if m.cmd(app, true, tx("Tutti gli elementi successivi", "All Following"), A::SelectAllFollowing) {
        let s = first.map(|n| n.start).unwrap_or(0);
        select_where(app, |_, n| n.start >= s);
    }
    if m.cmd(app, true, tx("Tutti gli elementi successivi dello stesso tono", "All Following of Same Pitch"), A::SelectAllFollowingSameTrack) {
        let (s, p) = first.map(|n| (n.start, n.pitch)).unwrap_or((0, 0));
        select_where(app, |_, n| n.start >= s && (first.is_none() || n.pitch == p));
    }
    if m.cmd(app, true, tx("Tutto all’interno dei localizzatori", "All Inside Locators"), A::SelectInsideLocators) {
        let rs = app.selected_region_ref().map(|r| r.start).unwrap_or(0);
        let (l, r) = (app.project.loop_start, app.project.loop_end);
        select_where(app, |_, n| rs + n.start >= l && rs + n.start < r);
    }
    m.sep();
    if m.cmd(app, true, tx("Note mute", "Muted Notes"), A::SelectMuted) {
        select_where(app, |_, n| n.muted);
    }
    let all = ns.clone();
    let overl = |i: usize, n: &Note| all.iter().enumerate().any(|(j, o)| j != i && o.pitch == n.pitch && o.start < n.start + n.length && n.start < o.start + o.length);
    let any_ov = ns.iter().enumerate().any(|(i, n)| overl(i, n));
    if m.cmd(app, any_ov, tx("Note sovrapposte", "Overlapped Notes"), A::SelectOverlapped) {
        let all2 = ns.clone();
        select_where(app, |i, n| all2.iter().enumerate().any(|(j, o)| j != i && o.pitch == n.pitch && o.start < n.start + n.length && n.start < o.start + o.length));
    }
    if m.cmd(app, true, tx("Note dello stesso colore", "Same-Colored Notes"), A::SelectSameColored) {
        let v = first.map(|n| n.velocity / 16).unwrap_or(0);
        select_where(app, |_, n| n.velocity / 16 == v);
    }
    m.sep();
    if m.cmd(app, has, tx("Stesso nome di nota", "Same Note Name"), A::SelectSimilar) {
        let names: Vec<u8> = sel_pitches.iter().map(|p| p % 12).collect();
        select_where(app, |_, n| names.contains(&(n.pitch % 12)));
    }
    if m.cmd(app, has, tx("Stesso tono di nota", "Same Note Pitch"), A::SelectEqual) {
        select_where(app, |_, n| sel_pitches.contains(&n.pitch));
    }
    if m.cmd(app, has, tx("Stesso canale MIDI", "Same MIDI Channel"), A::SelectSameChannel) {
        // Le note di una regione usano tutte il canale della traccia.
        select_where(app, |_, _| true);
    }
    if m.cmd(app, has, tx("Stessa sottoposizione", "Same Subposition"), A::SelectSameSubposition) {
        let tpb = PPQ;
        let subs: Vec<u64> = app.selected_notes.iter().filter_map(|&i| ns.get(i).map(|n| n.start % tpb)).collect();
        select_where(app, |_, n| subs.contains(&(n.start % tpb)));
    }
    if m.item(has, tx("Stessa articolazione", "Same Articulation"), "") {
        let arts: Vec<u8> = app.selected_notes.iter().filter_map(|&i| ns.get(i).map(|n| n.art)).collect();
        select_where(app, |_, n| arts.contains(&n.art));
    }
    if m.cmd(app, true, tx("Note più alte", "Highest Notes"), A::SelectHighest) {
        let all = ns.clone();
        select_where(app, |_, n| !all.iter().any(|o| o.pitch > n.pitch && o.start < n.start + n.length && n.start < o.start + o.length));
    }
    if m.cmd(app, true, tx("Note più basse", "Lowest Notes"), A::SelectLowest) {
        let all = ns.clone();
        select_where(app, |_, n| !all.iter().any(|o| o.pitch < n.pitch && o.start < n.start + n.length && n.start < o.start + o.length));
    }
    m.sep();
    if m.cmd(app, true, tx("Evento successivo", "Next Event"), A::NextRegion) {
        step_note(app, 1);
    }
    if m.cmd(app, true, tx("Evento precedente", "Previous Event"), A::PrevRegion) {
        step_note(app, -1);
    }
    m.sep();
    if m.cmd(app, true, tx("Deseleziona tutto", "Deselect All"), A::DeselectAll) {
        app.selected_notes.clear();
    }
    let g = app.selected_marker.is_some() || !app.selected_chords.is_empty();
    if m.item(g, tx("Deseleziona tracce globali", "Deselect Global Tracks"), "") {
        app.selected_marker = None;
        app.selected_chords.clear();
        app.selected_chord = None;
    }
    if m.item(true, tx("Deseleziona fuori dai localizzatori", "Deselect Outside Locators"), "") {
        let rs = app.selected_region_ref().map(|r| r.start).unwrap_or(0);
        let (l, r) = (app.project.loop_start, app.project.loop_end);
        let sel = app.selected_notes.clone();
        select_where(app, |i, n| sel.contains(&i) && rs + n.start >= l && rs + n.start < r);
    }
    if m.cmd(app, true, tx("Inverti selezione", "Invert Selection"), A::InvertSelection) {
        let sel = app.selected_notes.clone();
        select_where(app, |i, _| !sel.contains(&i));
    }
}

/// Evento successivo/precedente: seleziona la nota dopo (o prima) dell'ultima selezionata.
fn step_note(app: &mut SonoraApp, dir: i32) {
    let ns = notes(app);
    if ns.is_empty() {
        return;
    }
    let mut order: Vec<usize> = (0..ns.len()).collect();
    order.sort_by_key(|&i| (ns[i].start, ns[i].pitch));
    let cur = app.selected_notes.last().and_then(|c| order.iter().position(|i| i == c));
    let next = match cur {
        Some(p) => (p as i32 + dir).clamp(0, order.len() as i32 - 1) as usize,
        None => if dir > 0 { 0 } else { order.len() - 1 },
    };
    app.selected_notes = vec![order[next]];
}

pub fn length_items(app: &mut SonoraApp, m: &mut Mb, reg: bool) {
    let has = !app.selected_notes.is_empty();
    let sel_or_all = |app: &mut SonoraApp| {
        if app.selected_notes.is_empty() {
            select_where(app, |_, _| true);
        }
    };
    let _ = has;
    if m.item(reg, tx("Raddoppia", "Double"), "") {
        sel_or_all(app);
        edit_sel(app, |n| n.length = (n.length * 2).max(1));
    }
    if m.item(reg, tx("Dimezza", "Halve"), "") {
        sel_or_all(app);
        edit_sel(app, |n| n.length = (n.length / 2).max(1));
    }
    if m.item(reg, tx("Modifica…", "Change…"), "") {
        sel_or_all(app);
        app.arr.length = Some(1.0);
    }
}

pub fn split_items(app: &mut SonoraApp, m: &mut Mb, reg: bool) {
    if m.cmd(app, reg, tx("Note alla testina di riproduzione", "Notes at Playhead"), A::SplitAtPlayhead) {
        split_at_playhead(app);
    }
    if m.item(reg, tx("Note alla posizione arrotondata della testina", "Notes at Rounded Playhead Position"), "") {
        let grid = app.snap_grid().max(1);
        let pos = app.position().max(0.0) as u64;
        let r = (pos + grid / 2) / grid * grid;
        let rs = app.selected_region_ref().map(|r| r.start).unwrap_or(0);
        split_notes_at(app, r.saturating_sub(rs));
    }
    if m.cmd(app, reg, tx("Note in corrispondenza dei localizzatori", "Notes at Locators"), A::SplitByLocators) {
        let rs = app.selected_region_ref().map(|r| r.start).unwrap_or(0);
        let (l, r) = (app.project.loop_start, app.project.loop_end);
        split_notes_at(app, l.saturating_sub(rs));
        split_notes_at(app, r.saturating_sub(rs));
    }
}

/// Divide le note selezionate (tutte se nessuna) che attraversano `at` (tick nella regione).
pub fn split_notes_at(app: &mut SonoraApp, at: u64) {
    let sel = if app.selected_notes.is_empty() { (0..notes(app).len()).collect() } else { app.selected_notes.clone() };
    if let Some(r) = app.selected_region_mut() {
        let mut add = Vec::new();
        for i in sel {
            if let Some(n) = r.notes.get_mut(i) {
                if at > n.start && at < n.start + n.length {
                    let end = n.start + n.length;
                    n.length = at - n.start;
                    add.push(Note { start: at, length: end - at, ..*n });
                }
            }
        }
        r.notes.extend(add);
    }
}

pub fn move_items(app: &mut SonoraApp, m: &mut Mb) {
    let has = !app.selected_notes.is_empty();
    if m.cmd(app, true, tx("Sulla testina di riproduzione", "To Playhead"), A::MoveToPlayhead) && has {
        let rs = app.selected_region_ref().map(|r| r.start).unwrap_or(0);
        let pos = (app.position().max(0.0) as u64).saturating_sub(rs);
        let first = app.selected_notes.iter().filter_map(|&i| notes(app).get(i).map(|n| n.start)).min().unwrap_or(0);
        let d = pos as i64 - first as i64;
        edit_sel(app, |n| n.start = (n.start as i64 + d).max(0) as u64);
    }
    m.sep();
    let d = app.nudge_ticks() as i64;
    for (k, l, a) in [
        (0u8, tx("Sposta a sinistra", "Nudge Left"), A::NudgeLeft),
        (1, tx("Sposta a destra", "Nudge Right"), A::NudgeRight),
        (2, tx("Scivolamento a sinistra", "Slip Left"), A::SlipLeft),
        (3, tx("Scivolamento a destra", "Slip Right"), A::SlipRight),
        (4, tx("Ruota a sinistra", "Rotate Left"), A::RotateLeft),
        (5, tx("Ruota a destra", "Rotate Right"), A::RotateRight),
    ] {
        if m.cmd(app, true, l, a) {
            match k {
                0 => edit_sel(app, |n| n.start = (n.start as i64 - d).max(0) as u64),
                1 => edit_sel(app, |n| n.start = (n.start as i64 + d) as u64),
                // Scivolamento e rotazione agiscono sul contenuto delle regioni: come nell'area tracce.
                _ => app.run_action(&m.ctx(), a),
            }
        }
    }
    m.sub(true, tx("Imposta valore di spostamento su", "Set Nudge Value to"), |m| crate::arrcmds::nudge_value_items(app, m));
}

pub fn trim_items_mb(app: &mut SonoraApp, m: &mut Mb) {
    let has = !app.selected_notes.is_empty();
    for (k, l) in [
        (0u8, tx("Taglia fine nota per rimuovere sovrapposizioni con note selezionate", "Trim Note End to Remove Overlaps with Selected Notes")),
        (1, tx("Taglia fine nota per rimuovere sovrapposizioni con note successive (spazio di 8 tick)", "Trim Note End to Remove Overlaps with Following Notes (8 Tick Gap)")),
        (2, tx("Taglia fine nota alle note selezionate (spazio di 8 tick)", "Trim Note End to Selected Notes (8 Tick Gap)")),
        (3, tx("Taglia fine nota alle note selezionate (sovrapposizione di 4 tick)", "Trim Note End to Selected Notes (4 Tick Overlap)")),
        (4, tx("Taglia fine nota alle note successive (spazio di 8 tick)", "Trim Note End to Following Notes (8 Tick Gap)")),
        (5, tx("Taglia fine nota alle note successive (sovrapposizione di 4 tick)", "Trim Note End to Following Notes (4 Tick Overlap)")),
    ] {
        if m.item(has, l, "") {
            trim_ends(app, k);
        }
    }
}

pub fn transpose_items_mb(app: &mut SonoraApp, m: &mut Mb) {
    for (d, l, a) in [
        (1i32, tx("+1 semitono", "+1 Semitone"), A::TransposeUp),
        (-1, tx("-1 semitono", "-1 Semitone"), A::TransposeDown),
        (12, tx("+12 semitoni", "+12 Semitones"), A::TransposeOctUp),
        (-12, tx("-12 semitoni", "-12 Semitones"), A::TransposeOctDown),
    ] {
        if m.cmd(app, true, l, a) {
            if app.selected_notes.is_empty() {
                select_where(app, |_, _| true);
            }
            edit_sel(app, |n| n.pitch = (n.pitch as i32 + d).clamp(0, 127) as u8);
        }
    }
}

pub fn delete_midi_items(app: &mut SonoraApp, m: &mut Mb) {
    let all = app.selected_region_ref().is_some();
    let has = !app.selected_notes.is_empty();
    for (k, l) in [(0u8, tx("Duplicati", "Duplicates")), (1, tx("All’interno dei localizzatori", "Inside Locators")), (2, tx("Fuori dai localizzatori", "Outside Locators")), (3, tx("Fuori dai llimiti della regione", "Outside Region Boundaries"))] {
        let hit = if k == 0 { m.cmd(app, all, l, A::DeleteDuplicateEvents) } else { m.item(all, l, "") };
        if hit {
            if let Some((t, r)) = app.selected_region {
                app.select_region(t, r);
            }
            crate::arrmenus::delete_midi_events(app, k);
            app.selected_notes.clear();
        }
    }
    if m.item(has, tx("Deselezionati all’interno della selezione", "Unselected Within Selection"), "") {
        let ns = notes(app);
        let sel = app.selected_notes.clone();
        let a = sel.iter().filter_map(|&i| ns.get(i).map(|n| n.start)).min().unwrap_or(0);
        let b = sel.iter().filter_map(|&i| ns.get(i).map(|n| n.start)).max().unwrap_or(0);
        if let Some(r) = app.selected_region_mut() {
            let mut k = 0;
            r.notes.retain(|n| {
                let keep = sel.contains(&k) || n.start < a || n.start > b;
                k += 1;
                keep
            });
        }
        app.selected_notes.clear();
    }
}

/// Comandi da tastiera di Seleziona nel Piano roll (Note più alte/basse, stesso canale, stessa sottoposizione).
pub fn select_cmd(app: &mut SonoraApp, a: A) {
    let ns = notes(app);
    let all = ns.clone();
    match a {
        A::SelectHighest => select_where(app, |_, n| !all.iter().any(|o| o.pitch > n.pitch && o.start < n.start + n.length && n.start < o.start + o.length)),
        A::SelectLowest => select_where(app, |_, n| !all.iter().any(|o| o.pitch < n.pitch && o.start < n.start + n.length && n.start < o.start + o.length)),
        A::SelectSameChannel => {
            if !app.selected_notes.is_empty() {
                select_where(app, |_, _| true);
            }
        }
        _ => {
            let subs: Vec<u64> = app.selected_notes.iter().filter_map(|&i| ns.get(i).map(|n| n.start % PPQ)).collect();
            if !subs.is_empty() {
                select_where(app, |_, n| subs.contains(&(n.start % PPQ)));
            }
        }
    }
}

// ------------------------------------------------------------------ menu locali (Mb, audit 20/11)

use crate::editorparity::sc;
use eframe::egui::Key;

/// Funzioni del Piano roll (locale_IT_pianoroll_Funzioni.json).
pub fn functions_mb(app: &mut SonoraApp, m: &mut Mb) {
    let has = !app.selected_notes.is_empty();
    let reg = app.selected_region_ref().is_some();
    if m.check(true, app.pr_time_handles, tx("Maniglie tempo", "Time Handles"), &sc(Key::T, false, false, false, true)) {
        app.pr_time_handles = !app.pr_time_handles;
        app.pr_th = None;
    }
    m.sep();
    if m.cmd(app, reg, tx("Quantizza note", "Quantize Notes"), A::Quantize) {
        quantize_time(app);
    }
    if m.cmd(app, reg, tx("Dequantizza", "Dequantize"), A::Dequantize) {
        dequantize(app);
    }
    if m.check(true, app.pr_include_ctrl, tx("Includi eventi MIDI che non sono note", "Include Non-Note MIDI Events"), "") {
        app.pr_include_ctrl = !app.pr_include_ctrl;
    }
    m.sep();
    // Spunta = le note selezionate sono mute (il dump senza selezione la mostra spuntata e disattivata).
    let muted = !has || app.selected_notes.iter().all(|&i| notes(app).get(i).is_some_and(|n| n.muted));
    if m.check(has, muted, tx("Silenzia note", "Mute Notes"), &sc(Key::M, false, false, false, true)) {
        let on = !muted;
        edit_sel(app, |n| n.muted = on);
    }
    if m.item(reg, tx("Converti pedale sustain in lunghezza nota", "Convert Sustain Pedal to Note Length"), "") {
        if let Some(r) = app.selected_region_mut() {
            sustain_to_length(r);
        }
    }
    if m.item(reg, tx("Imposta canale MIDI su numero voce", "Set MIDI Channel to Voice Number"), "") {
        set_channel_to_voice(app);
    }
    if m.item(reg, tx("Inserisci impostazioni MIDI dello strumento come eventi", "Insert Instrument MIDI Settings as Events"), "") {
        if let Some(id) = app.selected_region.map(|r| r.1) {
            insert_instrument_settings(app, id);
        }
    }
    m.sep();
    m.sub(true, tx("Trasformazione MIDI", "MIDI Transform"), |m| midi_transform_mb(app, m, reg));
    m.sep();
    if m.item(has, tx("Blocca posizione SMPTE", "Lock SMPTE Position"), &sc(Key::PageDown, true, false, false, false)) {
        lock_smpte(app, true);
    }
    if m.item(has, tx("Sblocca posizione SMPTE", "Unlock SMPTE Position"), &sc(Key::PageUp, true, false, false, false)) {
        lock_smpte(app, false);
    }
}

/// Trasformazione MIDI ▸ preset: come in Logic apre la finestra Trasformazione MIDI con il preset
/// scelto (manuale: «Choose Functions > MIDI Transform, then choose a preset»).
pub fn midi_transform_mb(app: &mut SonoraApp, m: &mut Mb, en: bool) {
    for (k, name) in crate::midixform::preset_names().iter().enumerate() {
        if m.item(en, name, "") {
            app.win.transform = Some(crate::midixform::TransformWin { set: crate::midixform::preset(k), preset: k });
        }
    }
}

/// Vista del Piano roll (locale_IT_pianoroll_Vista.json).
pub fn view_mb(app: &mut SonoraApp, m: &mut Mb) {
    if m.check(true, app.pr_link, tx("Link", "Link"), "") {
        app.pr_link = !app.pr_link;
    }
    m.sep();
    if m.check(true, app.pr_one_track, tx("Una traccia", "One Track"), "") {
        app.pr_one_track = true;
    }
    if m.check(true, !app.pr_one_track, tx("Regioni selezionate", "Selected Regions"), "") {
        app.pr_one_track = false;
    }
    m.sep();
    let ins = if app.pr_hide_inspector { tx("Mostra inspector locale", "Show Local Inspector") } else { tx("Nascondi inspector locale", "Hide Local Inspector") };
    if m.item(true, ins, &sc(Key::I, false, true, true, false)) {
        app.pr_hide_inspector = !app.pr_hide_inspector;
    }
    let drums = app.selected_region.is_some_and(|(t, _)| crate::piano::has_drum_names(app, t));
    if m.check(drums, drums && !app.ed.pr_collapse, tx("Nomi percussioni", "Drum Names"), "") {
        app.ed.pr_collapse = !app.ed.pr_collapse;
    }
    if m.check(true, app.pr_note_labels, tx("Etichette delle note", "Note Labels"), "") {
        app.pr_note_labels = !app.pr_note_labels;
    }
    m.sep();
    if m.check(true, app.ed.pr_region_transpose, tx("Trasposizione regione", "Region Transpose"), "") {
        app.ed.pr_region_transpose = !app.ed.pr_region_transpose;
    }
    let has_arts = app.selected_region.and_then(|(t, _)| app.project.track(t)).is_some_and(|t| t.articulation.as_ref().is_some_and(|s| !s.articulations.is_empty()));
    m.sub(true, tx("Imposta colore della nota", "Set Note Color"), |m| {
        for (k, l) in [(0u8, tx("Per colore regione", "By Region Color")), (1, tx("Per velocity", "By Velocity")), (2, tx("Per canale MIDI", "By MIDI Channel"))] {
            if m.check(true, app.pr_note_color == k, l, "") {
                app.pr_note_color = k;
            }
        }
        // Solo con un set di articolazioni sulla traccia (in Logic compare con le articolazioni).
        if has_arts && m.check(true, app.pr_note_color == 3, tx("Per articolazione", "By Articulation"), "") {
            app.pr_note_color = 3;
        }
    });
    if m.cmd_check(app, true, app.win.scroll_in_play, tx("Riproduzione con scorrimento", "Scroll in Play"), A::ScrollInPlay) {
        app.win.scroll_in_play = !app.win.scroll_in_play;
    }
    m.sep();
    if m.check(true, app.ed.pr_sec_ruler, tx("Righello secondario", "Secondary Ruler"), &sc(Key::R, true, false, true, true)) {
        app.ed.pr_sec_ruler = !app.ed.pr_sec_ruler;
    }
    if m.check(true, app.ed.pr_globals, tx("Mostra Tracce globali", "Show Global Tracks"), &sc(Key::G, false, false, false, false)) {
        app.ed.pr_globals = !app.ed.pr_globals;
    }
    if m.cmd(app, true, tx("Configura tracce globali…", "Configure Global Tracks…"), A::ConfigureGlobalTracks) {
        app.global_config = true;
    }
    let _ = m.check(app.ed.pr_globals, false, tx("Pulsanti di protezione traccia globale", "Global Track Protect Buttons"), "");
}

pub fn step_note_pub(app: &mut SonoraApp, dir: i32) {
    step_note(app, dir);
}
