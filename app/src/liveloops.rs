//! Live Loops: griglia di celle (scene in colonna, tracce in riga), a tutta larghezza o affiancata
//! all'area tracce come in Logic.
//!
//! Ogni cella contiene una propria regione (MIDI, audio, Motivo o Session Player) che suona in
//! loop sulla traccia. Avvio e arresto seguono l'Inizio quantizzazione della griglia; mentre una
//! cella suona, le regioni dell'area tracce di quella traccia tacciono (e appaiono in grigio).
//! Lo stato di esecuzione vive nell'app (non nel progetto), così non entra negli annullamenti.
//! Il contenuto della cella si modifica negli editor come una regione (`Project::cell_region`).

use std::collections::HashMap;

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use engine::lang::tx;
use engine::{CellOpts, CellType, LiveCell, LiveScene, PPQ, Project, Region};

/// Divisore Live Loops (AX: «Divisore Live Loops» 27 pt; in basso «Interruzione griglia»).
const STOP_W: f32 = 27.0;

/// Esecuzione di una traccia: cella che suona e cella in coda.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LivePlay {
    pub scene: usize,
    pub start: u64,
    /// Arresto quantizzato (o passaggio alla cella in coda).
    pub stop: Option<u64>,
    pub next: Option<(usize, u64)>,
    /// Posizione di partenza nel contenuto della cella (Riproduci da).
    pub offset: u64,
    /// Posizione di partenza della cella in coda.
    pub next_offset: u64,
}

pub type LiveState = HashMap<u64, LivePlay>;

/// Inizio quantizzazione: (codice salvato, nome IT, nome EN, separatore dopo la voce).
pub const QUANT: [(u8, &str, &str, bool); 15] = [
    (1, "Fine cella", "Cell End", true),
    (2, "8 misure", "8 Bars", false),
    (3, "6 misure", "6 Bars", false),
    (4, "4 misure", "4 Bars", false),
    (5, "3 misure", "3 Bars", false),
    (6, "2 misure", "2 Bars", false),
    (0, "1 misura", "1 Bar", true),
    (7, "Nota da 1/2", "1/2 Note", false),
    (8, "Terzina da 1/2 (1/3)", "1/2 Triplet (1/3)", false),
    (9, "Nota da 1/4", "1/4 Note", false),
    (10, "Terzina da 1/4 (1/6)", "1/4 Triplet (1/6)", false),
    (11, "Nota da 1/8", "1/8 Note", false),
    (12, "Terzina da 1/8 (1/12)", "1/8 Triplet (1/12)", false),
    (13, "Nota da 1/16", "1/16 Note", true),
    (14, "Non attivo", "Off", false),
];

pub fn quant_label(code: u8) -> &'static str {
    QUANT.iter().find(|q| q.0 == code).map(|q| if engine::lang::english() { q.2 } else { q.1 }).unwrap_or("1 Bar")
}

// ------------------------------------------------------------------ esecuzione

/// Prossimo confine di battuta.
fn next_bar(p: &Project, pos: u64) -> u64 {
    let b = p.bar_at(pos);
    if pos == b.start { pos } else { b.end() }
}

pub(crate) fn cell(p: &Project, scene: usize, track: u64) -> Option<&LiveCell> {
    p.live_grid.scenes.get(scene)?.cells.get(&track)
}

pub(crate) fn cell_content(p: &Project, scene: usize, track: u64) -> Option<&Region> {
    cell(p, scene, track)?.content.as_deref()
}

/// Fattore di Velocità (numeratore, denominatore) da applicare ai tick: ×2 dimezza le durate.
fn speed_ratio(c: &LiveCell) -> (u64, u64) {
    if c.content.as_ref().is_some_and(|r| r.audio.is_some()) {
        return (1, 1); // audio con Flex: Velocità non disponibile (manuale di Logic)
    }
    match c.opts.speed {
        1 => (1, 2),
        2 => (1, 4),
        -1 => (2, 1),
        -2 => (4, 1),
        _ => (1, 1),
    }
}

fn scaled(c: &LiveCell, t: u64) -> u64 {
    let (n, d) = speed_ratio(c);
    t * n / d
}

/// Cella con Velocità e Inverti applicati al contenuto MIDI (posizioni e durate in tick reali).
pub fn effective(c: &LiveCell) -> LiveCell {
    let mut e = c.clone();
    let audio = c.content.as_ref().is_some_and(|r| r.audio.is_some());
    if audio || (c.opts.speed == 0 && !c.opts.reverse) {
        e.opts.speed = 0;
        e.opts.reverse = false;
        return e;
    }
    let f = |t: u64| scaled(c, t);
    if let Some(r) = e.content.as_deref_mut() {
        let len = f(r.length).max(1);
        for n in r.notes.iter_mut() {
            n.start = f(n.start);
            n.length = f(n.length).max(1);
            if c.opts.reverse {
                n.start = len.saturating_sub(n.start + n.length);
            }
        }
        r.notes.sort_by_key(|n| (n.start, n.pitch));
        r.length = len;
    }
    let o = &mut e.opts;
    o.start = f(o.start);
    o.loop_start = f(o.loop_start);
    o.loop_len = f(o.loop_len);
    o.cell_len = f(o.cell_len);
    o.speed = 0;
    o.reverse = false;
    e
}

/// Durata della cella (Lunghezza cella, o la lunghezza del contenuto), con la Velocità.
pub fn cell_period(c: &LiveCell) -> u64 {
    let len = c.content.as_ref().map(|r| r.length).unwrap_or(PPQ * 4).max(1);
    scaled(c, if c.opts.cell_len > 0 { c.opts.cell_len } else { len }).max(1)
}

/// Inizio e lunghezza del loop nel contenuto della cella (con la Velocità).
pub fn loop_bounds(c: &LiveCell) -> (u64, u64) {
    let len = c.content.as_ref().map(|r| r.length).unwrap_or(PPQ * 4).max(1);
    let ls = c.opts.loop_start.min(len - 1);
    let ll = if c.opts.loop_len > 0 { c.opts.loop_len } else { len - ls }.max(1);
    (scaled(c, ls), scaled(c, ll).max(1))
}

/// Posizione nel contenuto dopo `elapsed` tick partendo da `first`, tenendo conto del loop.
pub fn content_pos(c: &LiveCell, first: u64, elapsed: u64) -> u64 {
    let (ls, ll) = loop_bounds(c);
    let x = first + elapsed;
    if c.opts.looped && x >= ls + ll { ls + (x - ls) % ll } else { x.min(cell_period(c)) }
}

/// Inizio quantizzazione effettivo: cella, poi scena, poi griglia (Globale = 255).
pub fn quant_code(p: &Project, scene: usize, track: u64) -> u8 {
    let cq = cell(p, scene, track).map(|c| c.opts.q_start).unwrap_or(255);
    let sq = p.live_grid.scenes.get(scene).map(|s| s.quantize).unwrap_or(255);
    if cq != 255 { cq } else if sq != 255 { sq } else { p.live_grid.quantize }
}

/// Punto d'inizio quantizzato secondo l'Inizio quantizzazione globale della griglia.
pub fn quant_at(app: &SonoraApp, track: u64, pos: u64) -> u64 {
    quant_pos(app, app.project.live_grid.quantize, track, pos)
}

/// Fine del prossimo giro del loop della cella che suona (Inizio quantizzazione "Fine cella").
fn next_cell_end(app: &SonoraApp, track: u64, pos: u64) -> Option<u64> {
    let lp = app.ll_play.get(&track)?;
    let c = cell(&app.project, lp.scene, track)?;
    if pos < lp.start {
        return Some(lp.start);
    }
    let (ls, ll) = loop_bounds(c);
    let first_end = lp.start + (ls + ll).saturating_sub(lp.offset).max(1);
    if !c.opts.looped {
        return Some(lp.start + cell_period(c).saturating_sub(lp.offset).max(1));
    }
    if pos <= first_end {
        return Some(first_end);
    }
    Some(first_end + (pos - first_end).div_ceil(ll) * ll)
}

/// Punto d'inizio quantizzato per un codice di Inizio quantizzazione.
pub fn quant_pos(app: &SonoraApp, code: u8, track: u64, pos: u64) -> u64 {
    let p = &app.project;
    let grid = |g: u64| pos.div_ceil(g.max(1)) * g.max(1);
    match code {
        14 => pos,
        1 => next_cell_end(app, track, pos).unwrap_or_else(|| next_bar(p, pos)),
        n @ 2..=6 => {
            let bars = [8u64, 6, 4, 3, 2][(n - 2) as usize];
            let b = p.bar_at(pos);
            let mut t = if pos == b.start { b } else { p.bar_at(b.end()) };
            while t.index % bars != 0 {
                t = p.bar_at(t.end());
            }
            t.start
        }
        7 => grid(PPQ * 2),
        8 => grid(PPQ * 4 / 3),
        9 => grid(PPQ),
        10 => grid(PPQ * 2 / 3),
        11 => grid(PPQ / 2),
        12 => grid(PPQ / 3),
        13 => grid(PPQ / 4),
        _ => next_bar(p, pos),
    }
}

/// Momento d'avvio e posizione di partenza nel contenuto (Riproduci da e Quantizza inizio loop).
pub fn plan_start(app: &SonoraApp, scene: usize, track: u64, pos: u64) -> (u64, u64) {
    let code = quant_code(&app.project, scene, track);
    let q = quant_pos(app, code, track, pos);
    let Some(c) = cell(&app.project, scene, track) else { return (q, 0) };
    let o = &c.opts;
    let (ls, _) = loop_bounds(c);
    let st = o.start.min(ls.max(o.start));
    let pickup = smart_pickup_late(app, code, pos, q);
    let (at, first) = match o.play_from {
        1 => (q, app.ll_stop_pos.get(&(scene, track)).copied().unwrap_or(st)),
        2 => match app.ll_play.get(&track).and_then(|lp| cell(&app.project, lp.scene, track).map(|pc| (lp, pc))) {
            Some((lp, pc)) if q >= lp.start => (q, content_pos(pc, lp.offset, q - lp.start).min(cell_period(c) - 1)),
            _ => (q, st),
        },
        3 => (q, content_pos(c, 0, q)),
        _ => {
            let lead = ls.saturating_sub(st);
            match o.q_loop_start {
                // Attivo: parte appena possibile perché l'inizio loop cada sul punto di quantizzazione.
                1 if lead > 0 => {
                    let l = lead.min(q.saturating_sub(pos));
                    (q - l, ls - l)
                }
                // Attivo, mantieni inizio: tutto il tratto Inizio → Inizio loop viene suonato.
                2 if lead > 0 => {
                    let qq = quant_pos(app, code, track, pos + lead);
                    (qq - lead, st)
                }
                _ => (q, st),
            }
        }
    };
    if pickup > 0 { (pos, content_pos(c, first, pickup)) } else { (at, first) }
}

/// Trasduttore smart (voce con spunta del menu Inizio quantizzazione della griglia): una cella
/// attivata poco dopo un punto di quantizzazione parte subito, alla posizione in cui sarebbe se
/// fosse partita a quel punto (manuale: «Smart Pickup ensures that cells start immediately at the
/// correct position, even when triggered slightly late»). «Poco dopo» = entro un quarto
/// dell'intervallo di quantizzazione (soglia di Sonora: il manuale non la indica). Ritorna il
/// ritardo in tick (0 = nessun recupero).
pub fn smart_pickup_late(app: &SonoraApp, code: u8, pos: u64, q: u64) -> u64 {
    if !app.project.live_grid.smart_pickup || q == pos {
        return 0;
    }
    let Some(prev) = crate::llops::prev_quant_point(app, code, pos) else { return 0 };
    let late = pos.saturating_sub(prev);
    if late > 0 && late * 4 <= q.saturating_sub(prev) { late } else { 0 }
}

/// Avvia (o mette in coda) la cella; su una cella che suona la ferma (o la riavvia).
pub fn trigger_cell(app: &mut SonoraApp, scene: usize, track: u64) {
    let Some(c) = cell(&app.project, scene, track).filter(|c| c.content.is_some()).cloned() else {
        // Cella vuota: ferma la traccia, come in Logic (se "Interrompi riproduzione cella" è attivo).
        let no_stop = app.project.live_grid.scenes.get(scene).is_some_and(|s| s.no_stop.contains(&track));
        if !no_stop {
            stop_track(app, track);
        }
        return;
    };
    let playing = app.playing();
    let pos = app.position().max(0.0) as u64;
    // A progetto fermo la testina parte da dov'è: se è su un punto di quantizzazione la cella
    // suona subito, altrimenti aspetta il punto successivo (manuale di Logic).
    let (q, offset) = plan_start(app, scene, track, pos);
    app.ll_cells_active.insert(track);
    app.ll_queue.retain(|x| x.1 != track);
    let retrigger = matches!(c.opts.trigger, 1 | 3);
    match app.ll_play.get_mut(&track) {
        Some(lp) if lp.scene == scene && lp.next.is_none() && lp.stop.is_none() => {
            if retrigger {
                lp.stop = Some(q);
                lp.next = Some((scene, q));
                lp.next_offset = offset;
            } else {
                lp.stop = Some(q);
            }
        }
        Some(lp) => {
            lp.stop = Some(q);
            lp.next = Some((scene, q));
            lp.next_offset = offset;
        }
        None => {
            app.ll_play.insert(track, LivePlay { scene, start: q, stop: None, next: None, offset, next_offset: 0 });
        }
    }
    if !playing {
        app.ll_starting = true;
        app.toggle_play();
    }
}

/// Attivazione traccia (colonna divisoria): celle attive o regioni dell'area Tracce attive.
/// Con una cella in riproduzione, passare alle regioni ferma la cella al punto di quantizzazione.
pub fn toggle_activation(app: &mut SonoraApp, track: u64) {
    if app.ll_cells_active.contains(&track) {
        if app.ll_play.contains_key(&track) {
            stop_track(app, track);
            app.ll_regions_pending.insert(track);
        } else {
            app.ll_cells_active.remove(&track);
        }
    } else {
        app.ll_cells_active.insert(track);
    }
}

/// Pulsante Attivazione traccia in cima alla colonna: tutte le tracce tranne quelle con celle in riproduzione.
pub fn toggle_activation_all(app: &mut SonoraApp) {
    let ids: Vec<u64> = app.project.tracks.iter().map(|t| t.id).filter(|t| !app.ll_play.contains_key(t)).collect();
    let any_cells = ids.iter().any(|t| app.ll_cells_active.contains(t));
    for t in ids {
        if any_cells {
            app.ll_cells_active.remove(&t);
        } else if app.project.live_grid.scenes.iter().any(|s| s.cells.get(&t).is_some_and(|c| c.content.is_some())) {
            app.ll_cells_active.insert(t);
        }
    }
}

pub fn stop_track(app: &mut SonoraApp, track: u64) {
    let pos = app.position().max(0.0) as u64;
    let code = app.ll_play.get(&track).map(|lp| quant_code(&app.project, lp.scene, track)).unwrap_or(app.project.live_grid.quantize);
    let q = quant_pos(app, code, track, pos);
    let playing = app.playing();
    if let Some(lp) = app.ll_play.get_mut(&track) {
        if playing {
            lp.stop = Some(q);
            lp.next = None;
        } else {
            app.ll_play.remove(&track);
        }
    }
}

/// Rimuove dalla coda la cella in attesa di partire (Dequeue Cell).
pub fn dequeue(app: &mut SonoraApp, scene: usize, track: u64) {
    app.ll_queue.retain(|x| *x != (scene, track));
    let pos = app.position().max(0.0) as u64;
    match app.ll_play.get_mut(&track) {
        Some(lp) if lp.next.is_some_and(|n| n.0 == scene) => {
            lp.next = None;
            lp.stop = None;
        }
        Some(lp) if lp.scene == scene && lp.start > pos => {
            app.ll_play.remove(&track);
        }
        _ => {}
    }
}

/// Avvia tutte le celle della scena; le tracce senza cella nella scena si fermano.
pub fn trigger_scene(app: &mut SonoraApp, scene: usize) {
    app.project.live_grid.active_scene = scene;
    app.ll_selected_scene = scene;
    // Modalità del pulsante scena: Riattiva (1, 3) fa ripartire le celle che già suonano.
    let retrig = app.project.live_grid.scenes.get(scene).is_some_and(|s| matches!(s.trigger, 1 | 3));
    let tracks: Vec<u64> = app.project.tracks.iter().map(|t| t.id).collect();
    for t in tracks {
        if cell_content(&app.project, scene, t).is_some() {
            if app.ll_play.get(&t).is_some_and(|lp| lp.scene == scene && lp.stop.is_none()) {
                if retrig {
                    let pos = app.position().max(0.0) as u64;
                    let (q, off) = plan_start(app, scene, t, pos);
                    if let Some(lp) = app.ll_play.get_mut(&t) {
                        lp.stop = Some(q);
                        lp.next = Some((scene, q));
                        lp.next_offset = off;
                    }
                }
                continue;
            }
            trigger_cell(app, scene, t);
        } else {
            stop_track(app, t);
        }
    }
}

pub fn stop_all(app: &mut SonoraApp) {
    let tracks: Vec<u64> = app.ll_play.keys().copied().collect();
    for t in tracks {
        stop_track(app, t);
    }
}

/// Avanza lo stato (passaggi alla cella in coda, arresti) secondo la posizione di riproduzione.
pub fn tick(app: &mut SonoraApp) {
    if app.ll_rec.is_some() && !app.recording() {
        // Registrazione fermata dal trasporto: si chiude come con il secondo clic sulla cella.
        app.ll.pass_len = None;
        finish_record(app);
    }
    // Lunghezza registrazione fissa: alla fine del tratto la registrazione si chiude da sola.
    if let Some((s, t, q)) = app.ll_rec {
        if let Some(len) = fixed_rec_length(app, s, t) {
            if app.position().max(0.0) as u64 >= q + len {
                finish_record(app);
            }
        }
    }
    let playing = app.playing();
    // Avvio della riproduzione del progetto: partono le celle in coda.
    if playing && !app.ll_was_playing && !app.ll_queue.is_empty() {
        let pos = app.position().max(0.0) as u64;
        for (s, t) in std::mem::take(&mut app.ll_queue) {
            if cell_content(&app.project, s, t).is_none() {
                continue;
            }
            let first = cell(&app.project, s, t).map(|c| match c.opts.play_from {
                1 => app.ll_stop_pos.get(&(s, t)).copied().unwrap_or(c.opts.start),
                3 => content_pos(c, 0, pos),
                _ => c.opts.start,
            }).unwrap_or(0);
            app.ll_cells_active.insert(t);
            app.ll_play.insert(t, LivePlay { scene: s, start: pos, stop: None, next: None, offset: first, next_offset: 0 });
        }
    }
    app.ll_was_playing = playing;
    if app.ll_play.is_empty() {
        return;
    }
    if !playing {
        // Al Stop (o con la barra spaziatrice) le celle si fermano subito; le regioni restano
        // inattive e le celle che suonavano vanno in coda (manuale di Logic).
        if !app.ll_starting {
            let pos = app.ll_last_pos;
            finish_performance_recording(app, pos);
            let ended: Vec<(u64, LivePlay)> = app.ll_play.drain().collect();
            for (t, lp) in ended {
                remember_stop(app, t, &lp, pos);
                if lp.start <= pos {
                    app.ll_queue.push((lp.scene, t));
                }
            }
        }
        return;
    }
    app.ll_last_pos = app.position().max(0.0) as u64;
    app.ll_starting = false;
    let pos = app.position().max(0.0) as u64;
    let mut ended: Vec<(u64, LivePlay, u64)> = Vec::new();
    app.ll_play.retain(|t, lp| {
        if let Some(s) = lp.stop {
            if pos >= s {
                ended.push((*t, *lp, s));
                match lp.next.take() {
                    Some((scene, start)) => {
                        *lp = LivePlay { scene, start, stop: None, next: None, offset: lp.next_offset, next_offset: 0 };
                    }
                    None => return false,
                }
            }
        }
        true
    });
    for (t, lp, end) in ended {
        remember_stop(app, t, &lp, end);
        if app.ll_perf_recording {
            write_performance(app, t, &lp, end);
        }
        if !app.ll_play.contains_key(&t) && app.ll_regions_pending.remove(&t) {
            app.ll_cells_active.remove(&t);
        }
    }
}

/// Memorizza la posizione d'interruzione della cella (per Riproduci da: Posizione di interruzione).
fn remember_stop(app: &mut SonoraApp, track: u64, lp: &LivePlay, end: u64) {
    if let Some(c) = cell(&app.project, lp.scene, track) {
        if end > lp.start {
            let p = content_pos(c, lp.offset, end - lp.start);
            app.ll_stop_pos.insert((lp.scene, track), p);
        }
    }
}

/// Coda (Alt+clic, Alt+Invio): la cella parte all'avvio della riproduzione o con Invio.
pub fn queue_cell(app: &mut SonoraApp, scene: usize, track: u64) {
    if let Some(k) = app.ll_queue.iter().position(|x| *x == (scene, track)) {
        app.ll_queue.remove(k);
    } else if cell_content(&app.project, scene, track).is_some() {
        app.ll_queue.retain(|x| x.1 != track);
        app.ll_queue.push((scene, track));
    }
}

pub fn queue_scene(app: &mut SonoraApp, scene: usize) {
    let tracks: Vec<u64> = app.project.tracks.iter().map(|t| t.id).collect();
    for t in tracks {
        if cell_content(&app.project, scene, t).is_some() {
            app.ll_queue.retain(|x| x.1 != t);
            app.ll_queue.push((scene, t));
        }
    }
}

/// Invio con celle in coda: partono al prossimo punto di quantizzazione.
pub fn start_queued(app: &mut SonoraApp) {
    for (s, t) in std::mem::take(&mut app.ll_queue) {
        trigger_cell(app, s, t);
    }
}

/// Registrazione della performance: il tratto suonato da una cella diventa una regione
/// nell'area Tracce (le celle Session Player come regioni MIDI).
fn write_performance(app: &mut SonoraApp, track: u64, lp: &LivePlay, end: u64) {
    let Some(c) = cell(&app.project, lp.scene, track).cloned() else { return };
    if c.opts.mute {
        return;
    }
    let from = lp.start.max(app.ll_perf_from);
    if end <= from {
        return;
    }
    let regs = segment_regions(&c, lp.start, lp.offset, Some(end), 0);
    // La performance sostituisce ciò che c'era nel tratto registrato.
    if let Some(t) = app.project.track_mut(track) {
        t.regions.retain(|x| x.end() <= from || x.start >= end);
    }
    for mut r in regs {
        if r.end() <= from {
            continue;
        }
        r.id = app.project.alloc_id();
        r.session_player = None;
        r.pattern = None;
        if r.looped && r.loop_len <= r.length {
            r.looped = false;
            r.length = r.loop_len.max(1);
            r.loop_len = 0;
        }
        if let Some(t) = app.project.track_mut(track) {
            t.regions.push(r);
            t.regions.sort_by_key(|x| x.start);
        }
    }
}

/// Abilita registrazione della performance + R: il trasporto parte e le celle suonate finiscono
/// nell'area Tracce. Allo stop i tratti ancora in corso vengono scritti fino alla testina.
pub fn start_performance_recording(app: &mut SonoraApp) {
    app.ll_perf_recording = true;
    app.ll_perf_from = app.position().max(0.0) as u64;
    if !app.playing() {
        app.ll_starting = true;
        app.toggle_play();
    }
    app.status = tx("Registrazione della performance Live Loops", "Recording Live Loops performance").into();
}

pub fn finish_performance_recording(app: &mut SonoraApp, pos: u64) {
    if !app.ll_perf_recording {
        return;
    }
    let playing: Vec<(u64, LivePlay)> = app.ll_play.iter().map(|(k, v)| (*k, *v)).collect();
    for (t, lp) in playing {
        if lp.start < pos {
            write_performance(app, t, &lp, lp.stop.map(|s| s.min(pos)).unwrap_or(pos));
        }
    }
    app.ll_perf_recording = false;
    app.status = tx("Performance Live Loops registrata nell'area Tracce", "Live Loops performance recorded to the Tracks area").into();
}

/// Impronta dello stato di esecuzione (per sapere quando reinviare il progetto al motore).
pub fn signature(app: &SonoraApp) -> Vec<(u64, LivePlay)> {
    let mut v: Vec<(u64, LivePlay)> = app.ll_play.iter().map(|(k, v)| (*k, *v)).collect();
    // Tracce con le celle attive ma ferme: anche loro cambiano ciò che suona.
    for t in app.ll_cells_active.iter().filter(|t| !app.ll_play.contains_key(t)) {
        v.push((*t, LivePlay { scene: usize::MAX, start: 0, stop: None, next: None, offset: 0, next_offset: 0 }));
    }
    v.sort_by_key(|e| e.0);
    v
}

/// Regione di un giro della cella: inizio, loop, lunghezza, trasposizione, velocity e quantizza.
pub fn cell_play_region(c: &LiveCell, offset: u64) -> Option<Region> {
    let e = effective(c);
    let c = &e;
    let content = c.content.as_deref()?;
    if c.opts.mute {
        return None;
    }
    let o = &c.opts;
    let len = content.length.max(1);
    let per = cell_period(c);
    let mut r = content.clone();
    r.length = per;
    if content.audio.is_some() {
        return Some(r);
    }
    let _ = len;
    let (ls, ll) = loop_bounds(c);
    let start = offset.min(ls + ll - 1);
    let mut notes = Vec::new();
    // Primo passaggio da Inizio alla fine del loop, poi le ripetizioni del loop fino alla fine della cella.
    for n in content.notes.iter().filter(|n| n.start >= start && n.start < ls + ll) {
        let mut m = n.clone();
        m.start = n.start - start;
        notes.push(m);
    }
    let mut base = ls + ll - start;
    while base < per {
        for n in content.notes.iter().filter(|n| n.start >= ls && n.start < ls + ll) {
            let at = base + n.start - ls;
            if at < per {
                let mut m = n.clone();
                m.start = at;
                notes.push(m);
            }
        }
        base += ll;
    }
    for n in notes.iter_mut() {
        n.pitch = (n.pitch as i32 + o.transpose).clamp(0, 127) as u8;
        n.velocity = (n.velocity as i32 + o.velocity).clamp(1, 127) as u8;
        if o.quantize > 0 {
            n.start = (n.start + o.quantize / 2) / o.quantize * o.quantize;
        }
        n.length = n.length.min(per.saturating_sub(n.start).max(1));
    }
    notes.retain(|n| n.start < per);
    r.notes = notes;
    Some(r)
}

/// Regioni suonate da una cella partita a `start` dalla posizione `first` del contenuto:
/// il primo passaggio (da `first` alla fine del loop) e poi il loop ripetuto fino a `stop`.
pub fn segment_regions(c: &LiveCell, start: u64, first: u64, stop: Option<u64>, forever: u64) -> Vec<Region> {
    let e = effective(c);
    let c = &e;
    let Some(content) = c.content.as_deref() else { return Vec::new() };
    let end = stop.unwrap_or(start + forever);
    if end <= start {
        return Vec::new();
    }
    let span = end - start;
    if content.audio.is_some() || !c.opts.looped {
        let Some(mut r) = cell_play_region(c, if content.audio.is_some() { c.opts.start } else { first }) else { return Vec::new() };
        r.start = start;
        r.loop_end = 0;
        if c.opts.looped {
            r.looped = true;
            r.loop_len = span.max(r.length);
            if stop.is_some() {
                r.loop_len = span;
            }
        } else {
            r.looped = false;
            r.loop_len = 0;
            r.length = r.length.saturating_sub(first.min(r.length.saturating_sub(1))).min(span).max(1);
        }
        return vec![r];
    }
    let (ls, ll) = loop_bounds(c);
    let first = if first >= ls + ll { ls + (first - ls) % ll } else { first };
    let mut out = Vec::new();
    let mut at = start;
    if first != ls {
        // Primo passaggio da Inizio (o dalla posizione di partenza) alla fine del loop.
        if let Some(mut r) = cell_play_region(c, first) {
            let intro = (ls + ll).saturating_sub(first).max(1);
            r.notes.retain(|n| n.start < intro);
            r.start = start;
            r.length = intro.min(span);
            r.looped = false;
            r.loop_len = 0;
            r.loop_end = 0;
            out.push(r);
            at = start + intro;
        }
    }
    if at < end {
        let mut lc = c.clone();
        lc.opts.cell_len = ls + ll;
        if let Some(mut r) = cell_play_region(&lc, ls) {
            r.notes.retain(|n| n.start < ll);
            r.id ^= 1 << 55;
            r.start = at;
            r.length = ll;
            r.looped = true;
            r.loop_len = (end - at).max(ll);
            if stop.is_some() {
                r.loop_len = end - at;
            }
            r.loop_end = 0;
            out.push(r);
        }
    }
    out
}

/// Progetto da suonare: le tracce con celle attive suonano le celle al posto delle regioni.
pub fn performance(app: &SonoraApp) -> Option<Project> {
    if app.ll_play.is_empty() && app.ll_cells_active.is_empty() {
        return None;
    }
    let mut p = app.project.clone();
    // Tracce con le celle attive: le regioni dell'area Tracce non suonano (restano inattive anche
    // dopo lo stop della cella, finché non si usa Attivazione traccia).
    for t in p.tracks.iter_mut().filter(|t| app.ll_cells_active.contains(&t.id) && !app.ll_play.contains_key(&t.id)) {
        t.regions.clear();
    }
    const FOREVER: u64 = engine::PPQ * 4 * 10_000;
    let mut last = 0u64;
    for (track, lp) in &app.ll_play {
        let mut regions = Vec::new();
        let mut seg = |scene: usize, start: u64, stop: Option<u64>, tag: u64, offset: u64| {
            let Some(c) = cell(&app.project, scene, *track) else { return };
            if c.opts.mute {
                return;
            }
            for mut r in segment_regions(c, start, offset, stop, FOREVER) {
                r.id ^= tag << 56;
                regions.push(r);
            }
        };
        seg(lp.scene, lp.start, lp.stop, 1, lp.offset);
        if let Some((scene, start)) = lp.next {
            seg(scene, start, None, 2, lp.next_offset);
        }
        last = last.max(lp.start + FOREVER);
        if let Some(t) = p.track_mut(*track) {
            t.regions = regions;
        }
    }
    p.song_end = p.song_end.max(last);
    Some(p)
}

// ------------------------------------------------------------------ registrazione nella cella

pub(crate) fn armed(app: &SonoraApp, track: u64) -> bool {
    app.project.track(track).is_some_and(|t| match &t.instrument {
        engine::Instrument::Audio(p) => p.armed,
        _ => t.rec_armed,
    })
}

/// Registra nella cella: il trasporto parte e la cella attende l'inizio quantizzato.
pub fn start_record(app: &mut SonoraApp, scene: usize, track: u64) {
    if app.recording() {
        return;
    }
    let playing = app.playing();
    let pos = app.position().max(0.0) as u64;
    // Passaggio successivo di Continua registrazione: parte esattamente alla fine del precedente.
    let q = if let Some(nq) = app.ll.next_q.take() { nq } else if playing { quant_at(app, track, pos) } else { app.project.bar_at(pos).start };
    // La Musical Typing registra sulla traccia selezionata.
    app.selected_track = Some(track);
    if !armed(app, track) {
        if let Some(t) = app.project.track_mut(track) {
            match &mut t.instrument {
                engine::Instrument::Audio(p) => p.armed = true,
                _ => t.rec_armed = true,
            }
        }
    }
    if !playing {
        app.seek(q);
    }
    app.ll_play.remove(&track);
    app.ll_rec = Some((scene, track, q));
    app.ll_cell_recording = true;
    app.start_recording();
    if !app.recording() {
        app.ll_rec = None;
        app.ll_cell_recording = false;
    }
}

/// Chiude la registrazione: le note registrate diventano il contenuto della cella, che riparte in
/// loop (Alla fine della registrazione: Riproduci).
pub fn finish_record(app: &mut SonoraApp) {
    let Some((scene, track, q)) = app.ll_rec.take() else { return };
    app.ll_cell_recording = false;
    if app.recording() {
        app.stop_recording();
    }
    let pos = app.position().max(0.0) as u64;
    let before = app.rec_before.clone();
    let new: Vec<Region> = app.project.track(track).map(|t| t.regions.iter().filter(|r| !before.contains(&r.id)).cloned().collect()).unwrap_or_default();
    if let Some(t) = app.project.track_mut(track) {
        t.regions.retain(|r| before.contains(&r.id));
    }
    let opts = rec_opts(app, scene, track);
    // Lunghezza registrazione: Automatico (misure o battiti, arrotondata per eccesso), Lunghezza
    // cella, oppure quella del primo passaggio quando la registrazione continua.
    let end = new.iter().map(|r| r.end()).max().unwrap_or(pos).max(pos);
    let len = rec_length(app, scene, track, q, end);
    let merge = opts.rec_mode == 1 && !app.project.track(track).is_some_and(|t| t.is_audio());
    let old = cell_content(&app.project, scene, track).cloned();
    let mut content = match old.clone().filter(|_| merge) {
        Some(c) => c,
        None => {
            let id = app.project.alloc_id();
            let name = app.project.track(track).map(|t| t.name.clone()).unwrap_or_default();
            Region::new(id, name, 0, len, Vec::new())
        }
    };
    let mut got = false;
    for r in &new {
        if r.audio.is_some() {
            let mut a = r.clone();
            a.id = content.id;
            a.start = 0;
            a.name = content.name.clone();
            content = a;
            got = true;
            continue;
        }
        for n in &r.notes {
            let abs = r.start + n.start;
            if abs + PPQ / 8 < q {
                continue;
            }
            let mut m = n.clone();
            m.start = abs.saturating_sub(q) % len;
            content.notes.push(m);
            got = true;
        }
    }
    if !got {
        app.status = tx("Registrazione nella cella annullata: nessun dato ricevuto", "Cell recording discarded: no data received").into();
        return;
    }
    content.notes.sort_by_key(|n| (n.start, n.pitch));
    content.length = content.length.max(len);
    let ct = cell_type_of(&content);
    let cid = content.id;
    let new_opts = app.project.live_grid.new_cell_opts(app.project.track(track).is_some_and(|t| t.is_audio()));
    if let Some(s) = app.project.live_grid.scenes.get_mut(scene) {
        let c = s.cells.entry(track).or_insert_with(|| LiveCell { cell_type: ct.clone(), region_id: None, queued: false, playing: false, recording: false, content: None, opts: new_opts, takes: Vec::new() });
        c.cell_type = ct;
        // Modalità Riprese: la registrazione precedente resta come ripresa della cella.
        if opts.rec_mode == 0 {
            if let Some(o) = old {
                c.takes.push(o);
            }
        }
        c.content = Some(Box::new(content));
        c.opts.loop_len = len;
        c.opts.cell_len = len;
    }
    app.ll_selected_cell = Some((scene, track));
    app.selected_region = Some((track, cid));
    if opts.at_rec_end == 1 && app.playing() {
        // Continua registrazione: un nuovo passaggio della stessa lunghezza parte subito.
        app.ll.pass_len = Some(len);
        app.ll.next_q = Some(q + len);
        start_record(app, scene, track);
        return;
    }
    app.ll.pass_len = None;
    if app.playing() {
        // Riproduci cella: la cella continua subito in loop, in fase con l'inizio della registrazione.
        let start = q + (pos.saturating_sub(q)) / len * len;
        app.ll_play.insert(track, LivePlay { scene, start, stop: None, next: None, offset: 0, next_offset: 0 });
        app.ll_cells_active.insert(track);
    }
    app.status = tx("Registrazione nella cella completata", "Cell recording finished").into();
}

/// Opzioni di registrazione della cella; per una cella che non esiste ancora i valori di default
/// del tipo di traccia (Inspector «Cella: Valori di default …»).
pub fn rec_opts(app: &SonoraApp, scene: usize, track: u64) -> CellOpts {
    cell(&app.project, scene, track).map(|c| c.opts.clone()).unwrap_or_else(|| app.project.live_grid.new_cell_opts(app.project.track(track).is_some_and(|t| t.is_audio())))
}

/// Lunghezza della registrazione nella cella (Registrazione ▸ Lunghezza registrazione).
pub fn rec_length(app: &SonoraApp, scene: usize, track: u64, q: u64, end: u64) -> u64 {
    let tpb = app.project.ticks_per_bar();
    if let Some(l) = app.ll.pass_len {
        return l;
    }
    let c = cell(&app.project, scene, track);
    let o = rec_opts(app, scene, track);
    match o.rec_len_mode {
        1 => end.saturating_sub(q).div_ceil(PPQ).max(1) * PPQ,
        2 => c.filter(|c| c.content.is_some()).map(cell_period).unwrap_or(if o.cell_len > 0 { o.cell_len } else { tpb * 4 }),
        _ => end.saturating_sub(q).div_ceil(tpb).max(1) * tpb,
    }
}

/// Lunghezza fissa nota in anticipo (Lunghezza cella o passaggi successivi): la registrazione si
/// chiude da sola alla fine.
fn fixed_rec_length(app: &SonoraApp, scene: usize, track: u64) -> Option<u64> {
    if app.ll.pass_len.is_some() {
        return app.ll.pass_len;
    }
    let mode = rec_opts(app, scene, track).rec_len_mode;
    (mode == 2).then(|| rec_length(app, scene, track, 0, 0))
}

// ------------------------------------------------------------------ contenuto delle celle

/// Celle nuove: 4 battute per MIDI e Session Player; il Motivo ha la sua lunghezza.
pub(crate) fn new_content(app: &mut SonoraApp, track: u64, ct: &CellType) -> Option<Region> {
    let tpb = app.project.ticks_per_bar();
    let id = app.project.alloc_id();
    let name = app.project.track(track).map(|t| t.name.clone()).unwrap_or_default();
    match ct {
        CellType::Audio => None,
        CellType::Midi => Some(Region::new(id, name, 0, tpb * 4, Vec::new())),
        CellType::Pattern => {
            let mut r = Region::new(id, name, 0, tpb * 2, Vec::new());
            let pat = crate::stepeditor::pattern_for_track(&app.project, track);
            r.notes = pat.to_notes(r.length, id);
            r.pattern = Some(Box::new(pat));
            Some(r)
        }
        CellType::Drummer | CellType::SessionPlayer => {
            let mut sp = app.project.track(track).and_then(|t| t.session_player().cloned()).unwrap_or_default();
            if *ct == CellType::Drummer {
                sp.kind = engine::model::SessionPlayerKind::Drummer;
                sp.pieces = crate::sessionplayer::default_pieces(&sp);
            }
            let mut r = Region::new(id, crate::sessionplayer::player_name(&sp).to_string(), 0, tpb * 4, Vec::new());
            r.notes = crate::sessionplayer::generate_notes(&sp, id, r.length, tpb, &[], 0);
            r.session_player = Some(sp);
            Some(r)
        }
    }
}

pub(crate) fn set_cell(app: &mut SonoraApp, scene: usize, track: u64, cell_type: CellType, content: Option<Region>) {
    let opts = app.project.live_grid.new_cell_opts(app.project.track(track).is_some_and(|t| t.is_audio()));
    if let Some(s) = app.project.live_grid.scenes.get_mut(scene) {
        s.cells.insert(track, LiveCell { cell_type, region_id: None, queued: false, playing: false, recording: false, content: content.map(Box::new), opts, takes: Vec::new() });
    }
}

pub(crate) fn cell_type_of(r: &Region) -> CellType {
    if r.audio.is_some() {
        CellType::Audio
    } else if r.pattern.is_some() {
        CellType::Pattern
    } else if r.session_player.as_ref().is_some_and(|sp| sp.kind == engine::model::SessionPlayerKind::Drummer) {
        CellType::Drummer
    } else if r.session_player.is_some() {
        CellType::SessionPlayer
    } else {
        CellType::Midi
    }
}

/// Copia di una regione dell'area tracce come contenuto di cella (inizio a 0, id nuovo).
pub(crate) fn region_as_cell(app: &mut SonoraApp, r: &Region) -> Region {
    let mut c = r.clone();
    c.id = app.project.alloc_id();
    c.start = 0;
    // Una regione in loop porta nella cella il suo ciclo, non le ripetizioni.
    c.looped = false;
    c.loop_len = 0;
    c.loop_end = 0;
    c
}

/// Copia le regioni dell'area tracce in una nuova scena: per ogni traccia la regione selezionata,
/// altrimenti quella sotto il cursore di riproduzione.
pub fn copy_regions_to_grid(app: &mut SonoraApp) {
    let sel = app.selected_region_ids();
    let pos = app.position().max(0.0) as u64;
    // Logic 13 (manuale p. 695): ciclo acceso e nessuna selezione → la sezione fra i localizzatori,
    // una cella per traccia nella prima scena vuota (le regioni MIDI tagliate ai localizzatori).
    if sel.is_empty() && app.project.loop_enabled && app.project.loop_end > app.project.loop_start {
        let (a, b) = (app.project.loop_start, app.project.loop_end);
        let picks: Vec<(u64, Region)> = app
            .project
            .tracks
            .iter()
            .filter_map(|t| {
                let r = t.regions.iter().find(|r| r.start < b && r.end() > a)?;
                let mut r = r.clone();
                if r.audio.is_none() {
                    let s0 = r.start.max(a);
                    let e0 = r.end().min(b);
                    let off = s0 - r.start;
                    r.notes = r.notes.iter().filter(|n| n.start >= off && n.start < off + (e0 - s0)).map(|n| engine::Note { start: n.start - off, ..n.clone() }).collect();
                    r.start = s0;
                    r.length = e0 - s0;
                }
                Some((t.id, r))
            })
            .collect();
        if picks.is_empty() {
            app.status = tx("Nessuna regione nel ciclo", "No regions inside the cycle").into();
            return;
        }
        let n = app.project.live_grid.scenes.len() + 1;
        app.project.live_grid.scenes.push(LiveScene::new(n.to_string()));
        for (t, r) in picks {
            let c = region_as_cell(app, &r);
            let ct = cell_type_of(&c);
            set_cell(app, n - 1, t, ct, Some(c));
        }
        app.show_live_loops = true;
        return;
    }
    let picks: Vec<(u64, Region)> = app
        .project
        .tracks
        .iter()
        .filter_map(|t| {
            let r = t.regions.iter().find(|r| sel.contains(&r.id)).or_else(|| if sel.is_empty() { t.regions.iter().find(|r| r.start <= pos && pos < r.end()) } else { None })?;
            Some((t.id, r.clone()))
        })
        .collect();
    if picks.is_empty() {
        app.status = tx("Nessuna regione da copiare (seleziona delle regioni o sposta il cursore su di esse)", "No regions to copy (select regions or move the playhead over them)").into();
        return;
    }
    let n = app.project.live_grid.scenes.len() + 1;
    app.project.live_grid.scenes.push(LiveScene::new(n.to_string()));
    let scene = n - 1;
    for (t, r) in picks {
        let c = region_as_cell(app, &r);
        let ct = cell_type_of(&c);
        set_cell(app, scene, t, ct, Some(c));
    }
    app.show_live_loops = true;
}

/// Regioni trascinate dall'area tracce su una cella: la cella prende una copia (la regione resta).
pub fn drop_target(app: &SonoraApp, p: Option<egui::Pos2>) -> Option<(usize, u64)> {
    let p = p?;
    if !app.show_live_loops {
        return None;
    }
    app.ll_cell_rects.iter().find(|(r, _, _)| r.contains(p)).map(|(_, s, t)| (*s, *t))
}

pub fn drop_region(app: &mut SonoraApp, scene: usize, track: u64, region: u64) {
    let Some(r) = app.project.region_by_id(region).cloned() else { return };
    drop_region_value(app, scene, track, &r);
}

/// Una regione (anche non più nel progetto) diventa il contenuto della cella.
pub fn drop_region_value(app: &mut SonoraApp, scene: usize, track: u64, r: &Region) {
    let r = r.clone();
    // Una cella audio solo su una traccia audio e viceversa.
    let audio_track = app.project.track(track).is_some_and(|t| t.is_audio());
    if (r.audio.is_some()) != audio_track {
        app.status = tx("Il tipo della regione non corrisponde a quello della traccia", "The region type does not match the track type").into();
        return;
    }
    let c = region_as_cell(app, &r);
    let ct = cell_type_of(&c);
    set_cell(app, scene, track, ct, Some(c));
    select_cell(app, scene, track);
}

/// Seleziona la cella: il suo contenuto va negli editor.
pub fn select_cell(app: &mut SonoraApp, scene: usize, track: u64) {
    app.ll_selected_cell = Some((scene, track));
    app.ll_selected_scene = scene;
    app.selected_track = Some(track);
    match cell_content(&app.project, scene, track).map(|r| r.id) {
        Some(id) => {
            if app.selected_region != Some((track, id)) {
                app.selected_notes.clear();
            }
            app.selected_region = Some((track, id));
            app.region_sel.clear();
        }
        None => {
            app.selected_region = None;
        }
    }
}

// ------------------------------------------------------------------ interfaccia

/// Come in Logic la griglia ha almeno 8 scene (colonne numerate).
/// Aggiunge scene finché esiste la scena `s` (celle oltre l'ultima scena).
pub fn ensure_scene(app: &mut SonoraApp, s: usize) {
    while app.project.live_grid.scenes.len() <= s {
        let n = app.project.live_grid.scenes.len() + 1;
        app.project.live_grid.scenes.push(LiveScene::new(n.to_string()));
    }
}

pub fn ensure_scenes(app: &mut SonoraApp) {
    while app.project.live_grid.scenes.len() < 8 {
        let n = app.project.live_grid.scenes.len() + 1;
        app.project.live_grid.scenes.push(LiveScene::new(n.to_string()));
    }
}

/// Passo delle celle (AX liveloops_griglia: celle 65×62 ogni 68 pt; in altezza la riga della
/// traccia, 65 pt, con la cella da 62).
pub const DEFAULT_CELL_W: f32 = 68.0;
/// Larghezza visibile delle celle nella vista affiancata (AX: griglia da 562 a 974 = 412 pt,
/// più il divisore da 27 = 439).
pub const SIDE_VIS: f32 = 412.0;
/// Riga delle attivazioni scena (AX «Attivazione scena Live Loops»: 44 pt, pulsanti da 67).
pub const TRIG_H: f32 = 44.0;
/// Colori campionati dal PNG liveloops_griglia_cella_vuota_selezionata_1440x900.
pub const GRID_BG: Color32 = Color32::from_gray(46);
pub const CELL_EMPTY: Color32 = Color32::from_gray(57);
pub const CELL_SEL: Color32 = Color32::from_gray(203);
pub const DIV_ROW: Color32 = Color32::from_gray(87);
pub const DIV_BELOW: Color32 = Color32::from_gray(97);
pub const DIV_TRIG: Color32 = Color32::from_gray(71);
pub const TRIG_BG: Color32 = Color32::from_rgb(59, 61, 63);
pub const TRIG_SEL: Color32 = Color32::from_rgb(98, 100, 101);
pub const TRIG_LINE: Color32 = Color32::from_rgb(43, 46, 48);
pub const LEGEND_BG: Color32 = Color32::from_rgb(72, 71, 71);
pub const LEGEND_BTN: Color32 = Color32::from_rgb(89, 88, 88);
const ROW_H: f32 = 75.0;

/// Stato di vista della griglia (menu Vista) e appoggi per rinomina, appunti e registrazione.
pub struct LLView {
    /// Vista ▸ Tenta di mantenere le celle quadrate durante lo zoom.
    pub square: bool,
    /// Vista ▸ Mostra posizioni iniziali come scarto.
    pub start_offset: bool,
    /// Vista ▸ Mostra lunghezza come posizione.
    pub len_as_pos: bool,
    /// Vista ▸ Risoluzione posizione e lunghezza: 0 misure … 3 misure, battiti, divisioni e tick.
    pub res: u8,
    /// Zoom orizzontale della griglia (Ctrl+Alt+Maiusc+Z): celle più larghe che alte.
    pub hzoom: bool,
    pub row_h: f32,
    /// Larghezza delle celle nella vista affiancata all'area tracce.
    pub side_w: f32,
    pub sx: f32,
    /// Larghezza visibile delle celle nella vista affiancata (divisore escluso).
    pub side_vis: f32,
    /// Vista ▸ Link: 0 Non attivo, 1 Stesso livello, 2 Contenuto.
    pub link: u8,
    /// La griglia ha il fuoco della tastiera (bordo azzurro, menu locali della griglia).
    pub focus: bool,
    pub renaming: Option<(usize, u64)>,
    pub rename_buf: String,
    /// Appunti di più celle: (scarto scena, scarto riga, cella).
    pub clip: Vec<(i64, i64, LiveCell)>,
    pub pass_len: Option<u64>,
    pub next_q: Option<u64>,
    /// Anello della forma d'onda delle celle audio (per id della regione).
    pub rings: HashMap<u64, Vec<f32>>,
    /// Celle in pausa (Alt+clic su Pausa): traccia → scena.
    pub paused: HashMap<u64, usize>,
    /// Celle messe in coda dall'Interruzione griglia (il secondo clic le toglie dalla coda).
    pub grid_queued: Vec<(usize, u64)>,
    /// Zoom griglia: fattore di larghezza delle celle con lo zoom attivo (cursore), cursore aperto.
    pub zoom: f32,
    pub zoom_slider: bool,
    /// Trascinamento di celle in corso.
    pub drag: Option<crate::llops::CellDrag>,
    /// Geometria dell'area Tracce dell'ultimo fotogramma (celle trascinate nelle tracce).
    pub tl_geo: Option<(Rect, Vec<(u64, Rect)>, crate::timeline::View)>,
    /// Vista ▸ Link: ultima selezione vista (traccia, regione) e chi l'ha cambiata.
    pub link_seen: (Option<u64>, Option<u64>),
    /// Rinomina registrazione: cella e testo.
    pub take_rename: Option<(usize, u64, String)>,
    /// Bordo destro dell'ultima scena trascinato (scene all'inizio del trascinamento).
    pub edge_drag: Option<usize>,
    /// Selezione a cornice delle celle in corso: origine e Maiusc premuto all'inizio.
    pub marquee: Option<(egui::Pos2, bool)>,
    /// Area vuota sotto le righe della griglia (regioni lasciate qui: nuova traccia).
    pub below: Option<Rect>,
    /// Cursore dello Zoom griglia aperto: istante della pressione sul pulsante.
    pub zoom_press: Option<f64>,
    /// Strumento Zoom sulla griglia: origine del riquadro in corso e zoom di prima
    /// (larghezza delle celle, scorrimento orizzontale) per il clic che torna indietro.
    pub zoom_drag: Option<egui::Pos2>,
    pub zoom_prev: Option<(f32, f32)>,
    /// Finestra Esegui il bounce delle celle in posizione (impostazioni richiamate alla volta dopo).
    pub bounce: crate::llbounce::BounceOpts,
    pub bounce_open: Option<Vec<(usize, u64)>>,
}

impl Default for LLView {
    fn default() -> Self {
        LLView { square: true, start_offset: false, len_as_pos: false, res: 1, hzoom: true, row_h: ROW_H, side_w: DEFAULT_CELL_W, sx: 0.0, side_vis: SIDE_VIS, link: 0, focus: false, renaming: None, rename_buf: String::new(), clip: Vec::new(), pass_len: None, next_q: None, rings: HashMap::new(), paused: HashMap::new(), grid_queued: Vec::new(), zoom: 2.0, zoom_slider: false, drag: None, tl_geo: None, link_seen: (None, None), take_rename: None, edge_drag: None, marquee: None, below: None, zoom_press: None, zoom_drag: None, zoom_prev: None, bounce: Default::default(), bounce_open: None }
    }
}

/// Larghezza delle celle: nella vista affiancata quella della colonna; a tutta finestra quadrata
/// (altezza della riga) o allargata dallo zoom orizzontale.
pub fn cell_w(app: &SonoraApp) -> f32 {
    app.ll.side_w
}

/// Tracce mostrate nella griglia: (id, profondità nella pila, numero).
pub(crate) fn grid_tracks(app: &SonoraApp) -> Vec<(u64, usize, usize)> {
    let mut v = Vec::new();
    let mut n = 0;
    for t in &app.project.tracks {
        if t.channel_of.is_some() {
            continue;
        }
        n += 1;
        if t.hidden {
            continue;
        }
        // Sottotracce di una pila compatta: nascoste (la numerazione continua, come in Logic).
        let mut depth = 0;
        let mut p = t.parent;
        let mut shown = true;
        while let Some(pid) = p {
            depth += 1;
            match app.project.track(pid) {
                Some(pt) => {
                    if pt.collapsed {
                        shown = false;
                    }
                    p = pt.parent;
                }
                None => break,
            }
        }
        if shown {
            v.push((t.id, depth, n));
        }
    }
    v
}

/// Larghezza della griglia fra le intestazioni e le corsie: affiancata 412 + divisore 27 (AX);
/// con l'area Tracce nascosta tutta la larghezza disponibile `avail`.
pub fn side_width(app: &SonoraApp, avail: f32) -> f32 {
    if !app.show_live_loops {
        return 0.0;
    }
    if app.ll_full_width {
        return avail.max(STOP_W + 68.0);
    }
    app.ll.side_vis + STOP_W
}

/// Colonne della griglia: le scene (almeno 8) e due colonne vuote in più, come in Logic (AX:
/// area della griglia larga 679 pt con 8 scene = 10 colonne da 68 − 1).
pub fn columns(app: &SonoraApp) -> usize {
    app.project.live_grid.scenes.len().max(8) + 2
}

/// Larghezza del contenuto della griglia (per lo scorrimento orizzontale).
pub fn content_w(app: &SonoraApp) -> f32 {
    columns(app) as f32 * cell_w(app) - 1.0
}

/// Rettangolo della cella `s` nella riga `row` (AX: 65×62 a (+1,+1) nel passo 68×65; nel PNG
/// la cella riempie proprio questo rettangolo, con 3 pt di stacco).
pub fn cell_rect(row: Rect, s: usize, cw: f32, sx: f32) -> Rect {
    Rect::from_min_size(pos2(row.left() + 1.0 + s as f32 * cw - sx, row.top() + 1.0), vec2(cw - 3.0, (row.height() - 3.0).max(4.0)))
}

/// Riga di celle di una traccia, allineata alla riga della traccia: celle (sfondo #2e2e2e,
/// celle vuote #393939) e a destra il divisore con l'attivazione della traccia.
pub fn row_cells(app: &mut SonoraApp, ui: &mut Ui, rect: Rect, tid: u64, color: Color32) {
    let scene_count = app.project.live_grid.scenes.len();
    let cw = cell_w(app);
    let pos = app.position().max(0.0) as u64;
    let blink = (ui.input(|i| i.time) * 3.0) as i64 % 2 == 0;
    let grid = Rect::from_min_max(rect.min, pos2(rect.right() - STOP_W, rect.bottom()));
    ui.painter().rect_filled(grid, 0.0, GRID_BG);
    let clip = grid.intersect(ui.clip_rect());
    let mut cu = ui.new_child(egui::UiBuilder::new().max_rect(grid));
    cu.set_clip_rect(clip);
    for s in 0..columns(app) {
        let r = cell_rect(rect, s, cw, app.ll.sx);
        if r.right() < grid.left() || r.left() > grid.right() {
            continue;
        }
        if s >= scene_count {
            // Colonne oltre le scene esistenti: celle vuote; la scena nasce al primo uso.
            cu.painter().rect_filled(r, 5.0, CELL_EMPTY);
            let resp = cu.interact(r, cu.scope_id().with(("ll_extra", tid, s)), Sense::click_and_drag());
            let zm = app.tool == crate::app::Tool::Zoom || cu.input(|i| i.modifiers.ctrl && i.modifiers.alt);
            if zm && resp.drag_started() {
                app.ll.zoom_drag = resp.interact_pointer_pos();
            } else if zm && resp.clicked() {
                crate::llops::zoom_back(app);
            } else if resp.clicked() {
                app.ll.focus = true;
                app.ll_selected_cell = Some((s, tid));
                app.ll_multi = vec![(s, tid)];
            }
            let mut add = false;
            resp.context_menu(|ui| {
                if crate::theme::btn(ui, tx("Aggiungi scena", "Add Scene")).clicked() {
                    add = true;
                    ui.close();
                }
            });
            if add {
                ensure_scene(app, s);
            }
            continue;
        }
        if r.intersects(clip) {
            app.ll_cell_rects.push((r.intersect(clip), s, tid));
        }
        cell_ui(app, &mut cu, r, s, tid, color, pos, blink);
    }
    // Divisore: riga #575757 con bordo nero a sinistra e linea scura in basso; attivazione della
    // traccia (◀ celle, ▶ regioni) e indicatore della cella in riproduzione.
    let sr = Rect::from_min_max(pos2(grid.right(), rect.top()), rect.max);
    let resp = ui.interact(sr, ui.scope_id().with(("ll_act", tid)), Sense::click());
    let has_cells = app.project.live_grid.scenes.iter().any(|sc| sc.cells.get(&tid).is_some_and(|c| c.content.is_some()));
    paint_activation(ui, sr, has_cells.then(|| app.ll_cells_active.contains(&tid)), app.ll_play.contains_key(&tid), resp.hovered());
    let tip = if app.ll_cells_active.contains(&tid) { tx("Celle attive: clic per attivare le regioni dell'area Tracce", "Cells active: click to activate the Tracks area regions") } else { tx("Regioni attive: clic per attivare le celle", "Regions active: click to activate the cells") };
    // Alt sul divisore: Pausa (cella che suona) o Riprendi (cella in pausa), manuale «Activate
    // regions on an individual track».
    let alt = ui.input(|i| i.modifiers.alt);
    let paused = app.ll.paused.contains_key(&tid) && !app.ll_play.contains_key(&tid);
    if resp.hovered() && alt && (app.ll_play.contains_key(&tid) || paused) {
        ui.painter().rect_filled(sr.shrink2(vec2(1.0, 1.0)), 0.0, Color32::from_gray(96));
        paint_pause_resume(ui.painter(), sr.center(), paused);
    }
    if resp.on_hover_text(tip).clicked() {
        if alt && (app.ll_play.contains_key(&tid) || paused) {
            crate::llops::pause_or_resume(app, tid);
        } else {
            toggle_activation(app, tid);
        }
    }
}

/// Divisore di una riga (#575757, bordo nero a sinistra, linea scura in basso) con il pulsante
/// Attivazione traccia: ◁▷ con la freccia piena dalla parte attiva (◀ celle, ▶ regioni; manuale),
/// mostrato solo sulle tracce con celle (PNG: righe vuote senza frecce); `mode` None = nessuna
/// freccia, `mixed` = entrambe vuote (pulsante in alto con tracce in stati diversi).
fn paint_activation(ui: &Ui, r: Rect, mode: Option<bool>, playing: bool, hover: bool) {
    let p = ui.painter();
    p.rect_filled(r, 0.0, if hover { Color32::from_gray(96) } else { DIV_ROW });
    p.vline(r.left() + 0.5, r.y_range(), Stroke::new(1.0, Color32::BLACK));
    p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, Color32::from_gray(25)));
    if let Some(cells) = mode {
        paint_arrows(p, r.center(), Some(cells), Color32::from_gray(0xe5));
    }
    if playing {
        p.circle_stroke(r.center() + vec2(0.0, r.height() * 0.3), 3.5, Stroke::new(1.2, theme::METER_GREEN));
    }
}

/// Pausa (‖) o Riprendi (▶ con la barra) disegnati nel divisore.
fn paint_pause_resume(p: &egui::Painter, c: egui::Pos2, resume: bool) {
    let col = Color32::WHITE;
    if resume {
        p.rect_filled(Rect::from_min_size(c + vec2(-5.0, -5.0), vec2(2.0, 10.0)), 0.0, col);
        p.add(egui::Shape::convex_polygon(vec![c + vec2(-1.5, -5.0), c + vec2(5.0, 0.0), c + vec2(-1.5, 5.0)], col, Stroke::NONE));
    } else {
        for dx in [-3.5, 1.5] {
            p.rect_filled(Rect::from_min_size(c + vec2(dx, -5.0), vec2(2.5, 10.0)), 0.0, col);
        }
    }
}

/// ◁▷ (PNG legenda: due triangoli 5×8 a 1 pt dal centro); `solid` Some(true) = sinistra piena,
/// Some(false) = destra piena, None = entrambe vuote.
fn paint_arrows(p: &egui::Painter, c: egui::Pos2, solid: Option<bool>, col: Color32) {
    let l = vec![c + vec2(-1.0, -5.0), c + vec2(-7.0, 0.0), c + vec2(-1.0, 5.0)];
    let rr = vec![c + vec2(1.0, -5.0), c + vec2(7.0, 0.0), c + vec2(1.0, 5.0)];
    for (pts, full) in [(l, solid == Some(true)), (rr, solid == Some(false))] {
        if full {
            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
        } else {
            p.add(egui::Shape::closed_line(pts, Stroke::new(1.0, col)));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn cell_ui(app: &mut SonoraApp, ui: &mut Ui, rect: Rect, s: usize, tid: u64, color: Color32, pos: u64, blink: bool) {
    let resp = ui.interact(rect, ui.scope_id().with(("ll_cell", s, tid)), Sense::click_and_drag());
    let lp = app.ll_play.get(&tid).copied();
    let recording = app.ll_rec.is_some_and(|(rs, rt, _)| rs == s && rt == tid);
    let state = if recording {
        CellState::Recording
    } else {
        match lp {
            Some(l) if l.scene == s && l.start <= pos && l.stop.is_none_or(|x| pos < x) => CellState::Playing(l.start),
            Some(l) if l.scene == s && l.start > pos => CellState::Queued,
            Some(l) if l.next.is_some_and(|(n, _)| n == s) => CellState::Queued,
            _ if app.ll_queue.contains(&(s, tid)) => CellState::Queued,
            _ => CellState::Idle,
        }
    };
    let c = app.project.live_grid.scenes[s].cells.get(&tid).cloned();
    let hovered = resp.hovered();
    let rec_ok = armed(app, tid);
    let ring = c.as_ref().and_then(|c| c.content.as_deref().cloned()).and_then(|r| audio_ring(app, &r));
    let selected = app.ll_selected_cell == Some((s, tid)) || app.ll_multi.contains(&(s, tid));
    let empty = c.as_ref().is_none_or(|c| c.content.is_none());
    draw_cell(ui, rect, c.as_ref(), color, state, pos, blink, (hovered || selected) && rec_ok && empty, hovered, ring.as_deref());
    if selected {
        // PNG: bordo chiaro (#cbcbcb) di 1 pt, angoli arrotondati come la cella.
        ui.painter().rect_stroke(rect.shrink(1.0), 4.0, Stroke::new(1.0, CELL_SEL), egui::StrokeKind::Inside);
    }
    // Rinomina cella (Maiusc+N): campo di testo sul nome.
    if app.ll.renaming == Some((s, tid)) {
        let te = ui.put(Rect::from_min_size(rect.min + vec2(3.0, 2.0), vec2(rect.width() - 6.0, 16.0)), egui::TextEdit::singleline(&mut app.ll.rename_buf).font(FontId::proportional(9.5)));
        te.request_focus();
        if te.lost_focus() {
            let name = app.ll.rename_buf.clone();
            if let Some(r) = app.project.live_grid.scenes.get_mut(s).and_then(|x| x.cells.get_mut(&tid)).and_then(|c| c.content.as_deref_mut()) {
                if !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    r.name = name;
                }
            }
            app.ll.renaming = None;
        }
    }
    // Regione trascinata sopra la cella.
    if matches!(app.timeline_drag, crate::timeline::DragState::Move { .. }) && ui.ctx().pointer_latest_pos().is_some_and(|p| rect.contains(p)) {
        ui.painter().rect_stroke(rect.shrink(1.0), 4.0, Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Inside);
    }
    // AX: «pulsante principale» 30×30 al centro della cella 65×62.
    let rad = cell_icon_r(rect) + 3.0;
    let icon = Rect::from_center_size(rect.center(), vec2(rad * 2.0, rad * 2.0));
    let on_icon = resp.interact_pointer_pos().is_some_and(|p| icon.contains(p));
    let has = c.as_ref().is_some_and(|c| c.content.is_some());
    let momentary = c.as_ref().is_some_and(|c| c.opts.trigger >= 2);
    // Registrazione con «Continua registrazione» e lunghezza automatica: pulsante + al centro
    // (il clic fissa la lunghezza e avvia il passaggio successivo, manuale «Set the At Rec-End action»).
    if recording && app.ll.pass_len.is_none() {
        let o = rec_opts(app, s, tid);
        if o.at_rec_end == 1 && o.rec_len_mode < 2 {
            let c0 = rect.center();
            let t = cell_icon_r(rect) * 0.55;
            ui.painter().circle_filled(c0, t * 1.5, Color32::from_rgb(0xd8, 0x3a, 0x3a));
            ui.painter().hline(c0.x - t..=c0.x + t, c0.y, Stroke::new(2.2, Color32::WHITE));
            ui.painter().vline(c0.x, c0.y - t..=c0.y + t, Stroke::new(2.2, Color32::WHITE));
        }
    }
    let paused = app.ll.paused.get(&tid) == Some(&s) && !app.ll_play.contains_key(&tid);
    if paused && has {
        // Cella in pausa: pulsante Riprendi (▶ con la barra a sinistra).
        let c0 = rect.center();
        let t = cell_icon_r(rect) * 0.5;
        ui.painter().circle_filled(c0, t * 1.6, Color32::from_black_alpha(90));
        ui.painter().rect_filled(Rect::from_min_size(c0 + vec2(-t * 0.9, -t), vec2(t * 0.3, t * 2.0)), 0.0, Color32::WHITE);
        ui.painter().add(egui::Shape::convex_polygon(vec![c0 + vec2(-t * 0.3, -t), c0 + vec2(t, 0.0), c0 + vec2(-t * 0.3, t)], Color32::WHITE, Stroke::NONE));
    }
    // Cartella di registrazioni: numero delle registrazioni in basso a sinistra, menu a comparsa
    // cliccando l'angolo in alto a sinistra (manuale «Record and edit takes in cells»).
    let n_takes = c.as_ref().map(|c| c.takes.len()).unwrap_or(0);
    if has && n_takes > 0 {
        ui.painter().text(rect.left_bottom() + vec2(4.0, -3.0), Align2::LEFT_BOTTOM, (n_takes + 1).to_string(), FontId::proportional(9.5), Color32::WHITE);
        let corner = Rect::from_min_size(rect.min, vec2(16.0, 14.0));
        let cresp = ui.interact(corner, ui.scope_id().with(("ll_takes", s, tid)), Sense::click());
        let tri = vec![corner.left_top() + vec2(2.0, 2.0), corner.left_top() + vec2(10.0, 2.0), corner.left_top() + vec2(2.0, 10.0)];
        ui.painter().add(egui::Shape::convex_polygon(tri, Color32::from_white_alpha(if cresp.hovered() { 230 } else { 150 }), Stroke::NONE));
        egui::Popup::menu(&cresp).show(|ui| {
            crate::theme::mac_menu_visuals(ui.visuals_mut());
            let mut m = crate::menumodel::Mb::ui(ui);
            crate::llops::take_mb(app, &mut m, s, tid);
        });
    }
    // Simbolo di automazione in basso a destra se la regione della cella ha curve (manuale).
    if c.as_ref().and_then(|c| c.content.as_deref()).is_some_and(|r| r.automation.iter().any(|l| !l.points.is_empty())) {
        let b = rect.right_bottom() + vec2(-11.0, -6.0);
        ui.painter().add(egui::Shape::line(vec![b + vec2(-4.0, 2.0), b + vec2(-1.0, -3.0), b + vec2(2.0, 1.0), b + vec2(5.0, -4.0)], Stroke::new(1.2, Color32::WHITE)));
    }
    let mods = ui.input(|i| i.modifiers);
    // Strumento Zoom (o Ctrl+Alt tenuti, manuale 13 p. 720 «Zoom a section of the Live Loops
    // grid»): trascinare apre il riquadro da ingrandire; un clic su una cella vuota torna allo zoom
    // di prima.
    let zoom_tool = app.tool == crate::app::Tool::Zoom || (mods.ctrl && mods.alt);
    if zoom_tool {
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ZoomIn);
        }
        if resp.drag_started() {
            app.ll.zoom_drag = resp.interact_pointer_pos();
        } else if resp.clicked() && !has {
            crate::llops::zoom_back(app);
        }
        return;
    }
    // Strumento Muto: un clic muta o riattiva la cella (manuale «Mute a cell»).
    if resp.clicked() && has && app.tool == crate::app::Tool::Mute {
        crate::llops::mute_tool(app, s, tid);
        return;
    }
    // Trascinamento: da una cella piena sposta/copia/scambia le celle, da una cella vuota apre una
    // selezione a cornice (manuale «Select cells», «Move a cell», «Swap cells»).
    if resp.drag_started() && !(momentary && on_icon) {
        if has {
            let cells = targets(app, s, tid);
            app.ll.drag = Some(crate::llops::CellDrag { cells, grab: (s, tid) });
        } else if let Some(o) = resp.interact_pointer_pos() {
            app.ll.marquee = Some((o, mods.shift));
        }
    }
    if resp.clicked() && paused && has && !mods.alt {
        crate::llops::resume_track(app, tid);
        return;
    }
    // Pulsante Riprendi di una cella in coda: partono tutte le celle in coda (manuale).
    if resp.clicked() && on_icon && has && !mods.alt && !mods.shift && state == CellState::Queued && app.ll_queue.contains(&(s, tid)) && !app.playing() {
        start_queued(app);
        return;
    }
    if resp.clicked() && ui.input(|i| i.modifiers.shift) && !on_icon {
        // Maiusc+clic: selezione di più celle (anche di scene diverse), poi Invio per avviarle.
        if let Some(k) = app.ll_multi.iter().position(|x| *x == (s, tid)) {
            app.ll_multi.remove(k);
        } else {
            app.ll_multi.retain(|x| x.1 != tid);
            app.ll_multi.push((s, tid));
        }
        return;
    }
    if resp.clicked() && ui.input(|i| i.modifiers.alt) && has {
        // Alt+clic: mette la cella in coda (o la toglie).
        app.ll_scene_focus = false;
        queue_cell(app, s, tid);
        return;
    }
    if resp.clicked() || (momentary && resp.drag_started() && on_icon) {
        app.ll_scene_focus = false;
        if !ui.input(|i| i.modifiers.shift) {
            app.ll_multi = vec![(s, tid)];
        }
        if recording {
            finish_record(app);
        } else if !has && rec_ok && on_icon {
            start_record(app, s, tid);
        } else if has && on_icon {
            select_cell(app, s, tid);
            trigger_cell(app, s, tid);
        } else if !has {
            app.ll_selected_cell = Some((s, tid));
            trigger_cell(app, s, tid);
        } else {
            select_cell(app, s, tid);
        }
    }
    if momentary && resp.drag_stopped() {
        stop_track(app, tid);
    }
    if resp.double_clicked() && has {
        select_cell(app, s, tid);
        app.bottom = Some(crate::app::BottomTab::PianoRoll);
    }
    resp.context_menu(|ui| cell_context_menu(app, ui, s, tid));
}

pub(crate) enum SceneAction {
    Move(usize, usize),
    Delete(Vec<usize>),
}

/// Scene selezionate (la scena cliccata, più la selezione multipla se la contiene).
fn selected_scenes(app: &SonoraApp, s: usize) -> Vec<usize> {
    let mut v: Vec<usize> = if app.ll_scene_multi.contains(&s) { app.ll_scene_multi.clone() } else { vec![s] };
    v.sort();
    v.dedup();
    v
}

/// Voci di Inizio quantizzazione con "Globale" (per scene e celle).
pub fn quant_choice(ui: &mut Ui, cur: u8, global: bool) -> Option<u8> {
    let mut out = None;
    if global {
        if crate::theme::sel_label(ui, cur == 255, tx("Globale", "Global")).clicked() {
            out = Some(255);
        }
        ui.separator();
    }
    for (code, it, en, sep) in QUANT {
        let l = if engine::lang::english() { en } else { it };
        if crate::theme::sel_label(ui, cur == code, l).clicked() {
            out = Some(code);
        }
        if sep {
            ui.separator();
        }
    }
    out
}

/// Aggiorna gli indici di scena nello stato d'esecuzione dopo uno spostamento o un inserimento.
pub(crate) fn remap_scenes(app: &mut SonoraApp, f: impl Fn(usize) -> Option<usize>) {
    app.ll_play.retain(|_, lp| match f(lp.scene) {
        Some(n) => {
            lp.scene = n;
            lp.next = lp.next.and_then(|(s, t)| f(s).map(|n| (n, t)));
            true
        }
        None => false,
    });
    app.ll_queue = app.ll_queue.iter().filter_map(|(s, t)| f(*s).map(|n| (n, *t))).collect();
    app.ll_stop_pos = app.ll_stop_pos.iter().filter_map(|((s, t), v)| f(*s).map(|n| ((n, *t), *v))).collect();
    app.ll_multi = app.ll_multi.iter().filter_map(|(s, t)| f(*s).map(|n| (n, *t))).collect();
    app.ll_selected_cell = app.ll_selected_cell.and_then(|(s, t)| f(s).map(|n| (n, t)));
    app.ll_scene_multi.clear();
}

/// Inserisci scena vuota: le scene seguenti si spostano a destra.
pub fn insert_empty_scene(app: &mut SonoraApp, at: usize) {
    let at = at.min(app.project.live_grid.scenes.len());
    app.project.live_grid.scenes.insert(at, LiveScene::new((at + 1).to_string()));
    remap_scenes(app, |s| Some(if s >= at { s + 1 } else { s }));
    app.ll_selected_scene = at;
}

/// Sposta una scena trascinandone il nome.
pub fn move_scene(app: &mut SonoraApp, from: usize, to: usize) {
    let n = app.project.live_grid.scenes.len();
    if from >= n {
        return;
    }
    let dest = if to > from { to - 1 } else { to }.min(n - 1);
    if dest == from {
        return;
    }
    let sc = app.project.live_grid.scenes.remove(from);
    app.project.live_grid.scenes.insert(dest, sc);
    remap_scenes(app, |s| {
        Some(if s == from {
            dest
        } else if from < dest && s > from && s <= dest {
            s - 1
        } else if dest < from && s >= dest && s < from {
            s + 1
        } else {
            s
        })
    });
    app.ll_selected_scene = dest;
}

pub fn delete_scenes(app: &mut SonoraApp, mut v: Vec<usize>) {
    v.sort();
    for s in v.into_iter().rev() {
        delete_scene(app, s);
    }
}

/// Copia qui le celle in riproduzione: sostituiscono le celle della scena sulle stesse tracce.
pub fn copy_playing_cells_here(app: &mut SonoraApp, scene: usize) {
    let playing: Vec<(u64, usize)> = app.ll_play.iter().map(|(t, lp)| (*t, lp.scene)).collect();
    for (t, from) in playing {
        if from == scene {
            continue;
        }
        let Some(mut c) = cell(&app.project, from, t).cloned() else { continue };
        if let Some(r) = c.content.as_mut() {
            r.id = app.project.alloc_id();
        }
        c.playing = false;
        c.queued = false;
        if let Some(s) = app.project.live_grid.scenes.get_mut(scene) {
            s.cells.insert(t, c);
        }
    }
}

/// Pulsanti delle scene (▲ e numero) e stop generale a destra.
fn tresp_hover(r: &egui::Response) -> bool {
    r.hovered()
}

/// Riga «Attivazione scena Live Loops» (AX: 44 pt, pulsanti da 67 ogni 68, sfondo #3b3d3f con
/// linee #2b2e30; la scena selezionata schiarisce la parte alta, 27 pt, a #626465) e, nel
/// divisore, «Interruzione griglia» (quadrato bianco).
pub fn scene_triggers(app: &mut SonoraApp, ui_outer: &mut Ui, rect: Rect) {
    let scene_count = app.project.live_grid.scenes.len();
    let cw = cell_w(app);
    let grid = Rect::from_min_max(rect.min, pos2(rect.right() - STOP_W, rect.bottom()));
    ui_outer.painter().rect_filled(grid, 0.0, TRIG_BG);
    ui_outer.painter().hline(grid.x_range(), grid.top() - 0.5, Stroke::new(1.0, TRIG_LINE));
    let mut child = ui_outer.new_child(egui::UiBuilder::new().max_rect(grid));
    child.set_clip_rect(grid.intersect(ui_outer.clip_rect()));
    let ui = &mut child;
    let mut action: Option<SceneAction> = None;
    let sx = app.ll.sx;
    for s in 0..scene_count {
        let r = Rect::from_min_size(pos2(grid.left() + s as f32 * cw - sx, grid.top()), vec2(cw - 1.0, grid.height()));
        if r.right() < grid.left() || r.left() > grid.right() {
            continue;
        }
        ui.painter().vline(r.right() + 0.5, r.y_range(), Stroke::new(1.0, TRIG_LINE));
        // Parte alta (27 pt): pulsante scena (avvio); parte bassa: numero/nome (selezione,
        // trascinamento, rinomina).
        let tr = Rect::from_min_max(r.min, pos2(r.right(), r.top() + 27.0));
        let nr = Rect::from_min_max(pos2(r.left(), tr.bottom()), r.max);
        let momentary = app.project.live_grid.scenes[s].trigger >= 2;
        let resp = ui.interact(tr, ui.scope_id().with(("ll_scene", s)), if momentary { Sense::click_and_drag() } else { Sense::click() });
        let nresp = ui.interact(nr, ui.scope_id().with(("ll_scene_name", s)), Sense::click_and_drag());
        let on = app.project.live_grid.active_scene == s && !app.ll_play.is_empty();
        let sel = app.ll_selected_scene == s || app.ll_scene_multi.contains(&s);
        let queued = !app.ll_queue.is_empty() && app.project.live_grid.scenes[s].cells.iter().filter(|(_, c)| c.content.is_some()).all(|(t, _)| app.ll_queue.contains(&(s, *t)));
        if on {
            ui.painter().rect_filled(tr, 0.0, theme::ACCENT.gamma_multiply(0.55));
        } else if sel || resp.hovered() {
            ui.painter().rect_filled(tr, 0.0, TRIG_SEL);
        }
        if sel && app.ll_scene_focus {
            ui.painter().rect_stroke(nr, 2.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
        }
        let col = if on { Color32::WHITE } else { Color32::from_gray(0xd0) };
        let blink = (ui.input(|i| i.time) * 2.0) as i64 % 2 == 0;
        // Pulsante scena: punta ^ (PNG: 11×5 pt a 14 pt dall'alto).
        let cc = pos2(tr.center().x, tr.top() + 14.0);
        let ccol = if queued && blink { theme::ACCENT } else if on || tresp_hover(&resp) { Color32::WHITE } else { Color32::from_gray(0xd8) };
        ui.painter().add(egui::Shape::line(vec![cc + vec2(-5.5, 2.5), cc + vec2(0.0, -2.5), cc + vec2(5.5, 2.5)], Stroke::new(1.6, ccol)));
        if app.ll_renaming == Some(s) {
            let mut name = app.project.live_grid.scenes[s].name.clone();
            let te = ui.put(nr.shrink2(vec2(2.0, 0.0)), egui::TextEdit::singleline(&mut name).font(FontId::proportional(11.0)));
            app.project.live_grid.scenes[s].name = name;
            te.request_focus();
            if te.lost_focus() {
                app.ll_renaming = None;
            }
        } else {
            // Numero della scena: 11 pt a 35 pt dall'alto (PNG).
            ui.painter().with_clip_rect(r).text(pos2(nr.center().x, r.top() + 35.0), Align2::CENTER_CENTER, &app.project.live_grid.scenes[s].name, FontId::proportional(11.0), col);
        }
        let alt = ui.input(|i| i.modifiers.alt);
        if resp.clicked() && !momentary {
            // Alt+clic sulla scena che suona: pausa delle sue celle (regioni udibili); su un'altra
            // scena la mette in coda (manuale).
            if alt {
                if !crate::llops::pause_scene(app, s) {
                    queue_scene(app, s);
                }
            } else {
                trigger_scene(app, s)
            }
        }
        if momentary && resp.drag_started() {
            trigger_scene(app, s);
        }
        if momentary && resp.drag_stopped() {
            let tracks: Vec<u64> = app.project.live_grid.scenes[s].cells.keys().copied().collect();
            for t in tracks {
                if app.ll_play.get(&t).is_some_and(|lp| lp.scene == s) {
                    stop_track(app, t);
                }
            }
        }
        if nresp.clicked() {
            app.ll_scene_focus = true;
            if ui.input(|i| i.modifiers.shift) {
                if !app.ll_scene_multi.contains(&app.ll_selected_scene) {
                    app.ll_scene_multi.push(app.ll_selected_scene);
                }
                if let Some(k) = app.ll_scene_multi.iter().position(|x| *x == s) {
                    app.ll_scene_multi.remove(k);
                } else {
                    app.ll_scene_multi.push(s);
                }
            } else {
                app.ll_scene_multi.clear();
            }
            app.ll_selected_scene = s;
        }
        if nresp.double_clicked() {
            app.ll_renaming = Some(s);
        }
        if nresp.dragged() {
            if let Some(p) = ui.ctx().pointer_latest_pos() {
                let x = (grid.left() - sx + ((p.x - grid.left() + sx) / cw).round().clamp(0.0, scene_count as f32) * cw).round();
                ui.painter().vline(x, rect.y_range(), Stroke::new(2.0, theme::ACCENT));
            }
        }
        if nresp.drag_stopped() {
            if let Some(p) = ui.ctx().pointer_latest_pos() {
                let to = ((p.x - grid.left() + sx) / cw).round().clamp(0.0, scene_count as f32) as usize;
                action = Some(SceneAction::Move(s, to));
            }
        }
        // Menu contestuale della scena (Logic 13: contestuale_IT_liveloops_scena.json).
        let mut menu = |ui: &mut Ui, app: &mut SonoraApp| {
            crate::theme::mac_menu_visuals(ui.visuals_mut());
            let mut m = crate::menumodel::Mb::ui(ui);
            if let Some(a) = scene_mb(app, &mut m, s) {
                action = Some(a);
            }
        };
        resp.context_menu(|ui| menu(ui, app));
        nresp.context_menu(|ui| menu(ui, app));
    }
    // Bordo destro dell'ultima scena: trascinandolo si aggiungono o tolgono scene vuote in fondo
    // (manuale «Add multiple empty scenes to the end of the grid»).
    let ex = grid.left() + scene_count as f32 * cw - sx;
    let er = Rect::from_center_size(pos2(ex, grid.center().y), vec2(8.0, grid.height()));
    if er.right() > grid.left() && er.left() < grid.right() {
        let eresp = ui.interact(er, ui.scope_id().with("ll_scene_edge"), Sense::drag());
        if eresp.hovered() || eresp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if eresp.drag_started() {
            app.ll.edge_drag = Some(scene_count);
        }
        if eresp.dragged() {
            if let Some(p) = ui.ctx().pointer_latest_pos() {
                let n = crate::llops::scenes_for_edge(grid.left(), sx, cw, p.x);
                if n != app.project.live_grid.scenes.len() {
                    crate::llops::set_scene_count(app, n);
                }
            }
        }
        if eresp.drag_stopped() {
            app.ll.edge_drag = None;
        }
    }
    match action {
        Some(SceneAction::Move(from, to)) => move_scene(app, from, to),
        Some(SceneAction::Delete(v)) => delete_scenes(app, v),
        None => {}
    }
    // Interruzione griglia (AX: 27×45 nel divisore; PNG: quadrato #e5e5e5 da 10 pt su #474747).
    let ui = ui_outer;
    let sr = Rect::from_min_max(pos2(grid.right(), rect.top()), rect.max);
    ui.painter().rect_filled(sr, 0.0, DIV_TRIG);
    ui.painter().vline(sr.left() + 0.5, sr.y_range(), Stroke::new(1.0, Color32::BLACK));
    let resp = ui.interact(sr, ui.scope_id().with("ll_stop_all"), Sense::click());
    let active = !app.ll_play.is_empty();
    ui.painter().rect_filled(Rect::from_center_size(sr.center() + vec2(0.0, 1.0), vec2(10.0, 10.0)), 0.0, if active || resp.hovered() { Color32::WHITE } else { Color32::from_gray(0xe5) });
    let alt = ui.input(|i| i.modifiers.alt);
    let any_paused = app.ll.paused.keys().any(|t| !app.ll_play.contains_key(t));
    if resp.hovered() && alt && (active || any_paused) {
        ui.painter().rect_filled(sr.shrink(2.0), 0.0, DIV_TRIG);
        paint_pause_resume(ui.painter(), sr.center(), !active && any_paused);
    }
    // AX: «Click once to stop and queue all cells in the grid. Click again to dequeue the cells»;
    // Alt+clic: Pausa/Riprendi di tutte le celle (manuale).
    if resp.on_hover_text(tx("Interruzione griglia: un clic ferma e mette in coda tutte le celle, un altro clic le toglie dalla coda (Alt+clic: pausa/ripresa)", "Grid Stop: click once to stop and queue all cells, click again to dequeue them (Option-click: pause/resume)")).clicked() {
        if alt {
            crate::llops::pause_or_resume_all(app);
        } else {
            crate::llops::grid_stop(app);
        }
    }
}

/// Menu contestuale della scena (Logic 13, trascritto dai PNG): Metti in coda la scena, Copia celle
/// in riproduzione qui, Duplica, Inserisci scena vuota, Rinomina, Elimina, Copia/Inserisci scena
/// alla testina, Inizio quantizzazione (Globale e i valori di griglia, senza «Fine cella»),
/// Modalità attivazione, Imposta tutte le attivazioni scena.
pub(crate) fn scene_mb(app: &mut SonoraApp, m: &mut crate::menumodel::Mb, s: usize) -> Option<SceneAction> {
    let mut action = None;
    if m.item(true, tx("Metti in coda la scena", "Queue Scene"), "") {
        queue_scene(app, s);
    }
    if m.item(true, tx("Copia celle in riproduzione qui", "Copy Playing Cells Here"), "") {
        copy_playing_cells_here(app, s);
    }
    if m.item(true, tx("Duplica", "Duplicate"), "") {
        let sel = selected_scenes(app, s);
        for sc in sel.iter().rev() {
            duplicate_scene(app, *sc);
        }
    }
    if m.item(true, tx("Inserisci scena vuota", "Insert Empty Scene"), "") {
        insert_empty_scene(app, s);
    }
    if m.item(true, tx("Rinomina", "Rename"), "") {
        app.ll_renaming = Some(s);
    }
    if m.item(true, tx("Elimina", "Delete"), "") {
        action = Some(SceneAction::Delete(selected_scenes(app, s)));
    }
    m.sep();
    if m.item(true, tx("Copia scena sulla testina di riproduzione", "Copy Scene at Playhead"), "") {
        app.ll_selected_scene = s;
        copy_scene_at_playhead(app);
    }
    if m.item(true, tx("Inserisci scena in corrispondenza della testina di riproduzione", "Insert Scene at Playhead"), "") {
        app.ll_selected_scene = s;
        insert_scene_at_playhead(app);
    }
    m.sep();
    let cur_q = app.project.live_grid.scenes.get(s).map(|x| x.quantize).unwrap_or(255);
    m.sub(true, tx("Inizio quantizzazione", "Quantize Start"), |m| {
        if let Some(v) = scene_quant_items(m, cur_q) {
            for sc in selected_scenes(app, s) {
                app.project.live_grid.scenes[sc].quantize = v;
            }
        }
    });
    let cur_t = app.project.live_grid.scenes.get(s).map(|x| x.trigger).unwrap_or(1);
    m.sub(true, tx("Modalità attivazione", "Trigger Mode"), |m| {
        for (k, l) in trigger_modes() {
            if m.check(true, cur_t == k, l, "") {
                for sc in selected_scenes(app, s) {
                    app.project.live_grid.scenes[sc].trigger = k;
                }
            }
        }
    });
    m.sub(true, tx("Imposta tutte le attivazioni scena", "Set All Scene Triggers"), |m| {
        m.sub(true, tx("Inizio quantizzazione", "Quantize Start"), |m| {
            if let Some(v) = scene_quant_items(m, 254) {
                for sc in app.project.live_grid.scenes.iter_mut() {
                    sc.quantize = v;
                }
            }
        });
        m.sub(true, tx("Modalità attivazione", "Trigger Mode"), |m| {
            for (k, l) in trigger_modes() {
                if m.item(true, l, "") {
                    for sc in app.project.live_grid.scenes.iter_mut() {
                        sc.trigger = k;
                    }
                }
            }
        });
    });
    action
}

/// Valori di Inizio quantizzazione di una scena: Globale e i valori di griglia (il dump della
/// scena non ha «Fine cella», che riguarda solo le celle, né Trasduttore smart, voce della griglia).
fn scene_quant_items(m: &mut crate::menumodel::Mb, cur: u8) -> Option<u8> {
    let mut out = None;
    if m.check(true, cur == 255, tx("Globale", "Global"), "") {
        out = Some(255);
    }
    for (code, it, en, _) in QUANT {
        if code == 1 {
            continue;
        }
        let l = if engine::lang::english() { en } else { it };
        if m.check(true, cur == code, l, "") {
            out = Some(code);
        }
    }
    out
}

/// Invio: avvia le celle selezionate (anche di scene diverse, selezionate con Maiusc).
pub fn trigger_selected(app: &mut SonoraApp) {
    let sel = app.ll_multi.clone();
    for (s, t) in sel {
        trigger_cell(app, s, t);
    }
}

/// Ctrl+Fine (Inserisci scena alla testina): la scena selezionata entra nell'area Tracce alla
/// testina, spostando avanti il materiale successivo; la testina va alla fine delle regioni inserite.
pub fn insert_scene_at_playhead(app: &mut SonoraApp) {
    place_scene_at_playhead(app, true);
}

/// Copia scena alla testina: come Inserisci, ma sovrascrive le regioni senza spostare il resto.
pub fn copy_scene_at_playhead(app: &mut SonoraApp) {
    place_scene_at_playhead(app, false);
}

fn place_scene_at_playhead(app: &mut SonoraApp, insert: bool) {
    let scene = app.ll_selected_scene;
    let Some(sc) = app.project.live_grid.scenes.get(scene).cloned() else { return };
    let at = app.project.bar_at(app.position().max(0.0) as u64).start;
    if insert {
        let len = sc.cells.values().filter_map(|c| cell_play_region(c, c.opts.start)).map(|r| r.length).max().unwrap_or(0);
        let all: Vec<u64> = app.project.tracks.iter().map(|t| t.id).collect();
        app.project.insert_silence(at, at + len, &all, true);
    }
    let mut end = at;
    for (t, c) in &sc.cells {
        let Some(mut r) = cell_play_region(c, c.opts.start) else { continue };
        r.id = app.project.alloc_id();
        r.start = at;
        end = end.max(at + r.length);
        if let Some(tr) = app.project.track_mut(*t) {
            tr.regions.retain(|x| x.end() <= at || x.start >= at + r.length);
            tr.regions.push(r);
            tr.regions.sort_by_key(|x| x.start);
        }
        app.ll_cells_active.remove(t);
    }
    app.seek(end);
}

/// Legenda Live Loops sopra la griglia, all'altezza del righello (AX «Legenda Live Loops»,
/// 38 pt, fondo #474747): Abilita registrazione esecuzioni (37×24 a +7,+8), «Inizio
/// quantizzazione:» e il menu (113×23, 190 pt dal bordo destro della griglia), l'indicatore
/// circolare spento, Zoom griglia (34×23 a −42) e, nel divisore, Attiva griglia (◁▷).
pub fn side_top(app: &mut SonoraApp, ui: &mut Ui, rect: Rect) {
    let p = ui.painter().clone();
    p.rect_filled(rect, 0.0, LEGEND_BG);
    let grid_r = rect.right() - STOP_W;
    let y = rect.top() + 8.0;
    let btn = |x: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
    // Abilita registrazione esecuzioni: icona a righe con la R (PNG).
    // AX 13: Abilita registrazione esecuzioni 37×26 a (+7,+8); menu Inizio quantizzazione 115×25 a
    // −192 dal divisore, +9 dall'alto.
    let pr = btn(rect.left() + 7.0, 37.0, 26.0);
    let resp = ui.interact(pr, ui.scope_id().with("ll_perf"), Sense::click());
    let on = app.ll_perf_enabled;
    p.rect_filled(pr, 5.0, if on { Color32::from_rgb(0xd8, 0x3a, 0x3a) } else if resp.hovered() { Color32::from_gray(100) } else { LEGEND_BTN });
    let ink = Color32::from_gray(0xee);
    let c = pr.center();
    for (k, w) in [(0.0, 11.0), (4.0, 7.0), (8.0, 7.0)] {
        p.hline(c.x - 7.5..=c.x - 7.5 + w, c.y - 4.5 + k, Stroke::new(1.6, ink));
    }
    p.text(pos2(c.x + 1.0, c.y + 1.0), Align2::LEFT_CENTER, "R", FontId::proportional(11.0), ink);
    if resp.on_hover_text(tx("Abilita registrazione esecuzioni", "Enable Performance Recording")).clicked() {
        app.ll_perf_enabled = !app.ll_perf_enabled;
    }
    // Inizio quantizzazione: etichetta e menu a comparsa.
    let qr = Rect::from_min_size(pos2(grid_r - 192.0, rect.top() + 9.0), vec2(115.0, 25.0));
    if qr.left() - 140.0 > pr.right() {
        p.text(pos2(qr.left() - 4.0, qr.center().y), Align2::RIGHT_CENTER, tx("Inizio quantizzazione:", "Quantize Start:"), FontId::proportional(13.0), Color32::from_gray(0xb4));
    }
    let qresp = ui.interact(qr, ui.scope_id().with("ll_quant"), Sense::click());
    p.rect_filled(qr, 5.0, if qresp.hovered() { Color32::from_gray(100) } else { LEGEND_BTN });
    let cur = app.project.live_grid.quantize;
    p.text(pos2(qr.left() + 10.0, qr.center().y), Align2::LEFT_CENTER, quant_label(cur), FontId::proportional(13.0), Color32::WHITE);
    // ⌃⌄ del menu a comparsa (disegnati: 7×3,5 pt).
    let uc = pos2(qr.right() - 12.0, qr.center().y);
    let gs = Stroke::new(1.2, Color32::from_gray(0xb0));
    p.add(egui::Shape::line(vec![uc + vec2(-3.5, -1.5), uc + vec2(0.0, -5.0), uc + vec2(3.5, -1.5)], gs));
    p.add(egui::Shape::line(vec![uc + vec2(-3.5, 1.5), uc + vec2(0.0, 5.0), uc + vec2(3.5, 1.5)], gs));
    egui::Popup::menu(&qresp).show(|ui| {
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        for (code, it, en, sep) in QUANT {
            let l = if engine::lang::english() { en } else { it };
            if ui.add(crate::theme::selb(ui, cur == code, l)).clicked() {
                app.project.live_grid.quantize = code;
                ui.close();
            }
            if sep {
                ui.separator();
            }
        }
        ui.separator();
        // Trasduttore smart: voce con spunta, indipendente dal valore scelto (manuale).
        if ui.add(crate::theme::selb(ui, app.project.live_grid.smart_pickup, tx("Trasduttore smart", "Smart Pickup"))).clicked() {
            app.project.live_grid.smart_pickup = !app.project.live_grid.smart_pickup;
            ui.close();
        }
    });
    // Indicatore circolare (spento a trasporto fermo, PNG #595858).
    p.circle_filled(pos2(grid_r - 62.0, rect.top() + 19.0), 10.0, Color32::from_gray(80));
    // Zoom griglia (AX 13: casella 37×25 a −44 dal divisore, +9 dall'alto): clic = zoom
    // orizzontale sì/no; tenendo premuto compare il cursore dello zoom (manuale «Zoom cells
    // horizontally»).
    let zr = Rect::from_min_size(pos2(grid_r - 44.0, rect.top() + 9.0), vec2(37.0, 25.0));
    let zresp = ui.interact(zr, ui.scope_id().with("ll_gzoom"), Sense::click_and_drag());
    let zon = app.ll.side_w > DEFAULT_CELL_W;
    p.rect_filled(zr, 5.0, if zon { theme::ACCENT } else if zresp.hovered() { Color32::from_gray(100) } else { LEGEND_BTN });
    let zc = zr.center();
    p.hline(zc.x - 6.0..=zc.x + 6.0, zc.y, Stroke::new(1.3, ink));
    for d in [-1.0f32, 1.0] {
        p.line_segment([zc + vec2(6.0 * d, 0.0), zc + vec2(3.0 * d, -3.0)], Stroke::new(1.3, ink));
        p.line_segment([zc + vec2(6.0 * d, 0.0), zc + vec2(3.0 * d, 3.0)], Stroke::new(1.3, ink));
    }
    let now = ui.input(|i| i.time);
    if zresp.is_pointer_button_down_on() {
        let t0 = *app.ll.zoom_press.get_or_insert(now);
        if now - t0 > ZOOM_HOLD || zresp.dragged() {
            app.ll.zoom_slider = true;
        }
        ui.ctx().request_repaint();
    }
    if app.ll.zoom_slider {
        // Cursore orizzontale sotto il pulsante: da 1× (celle quadrate) a 4×.
        let pr = Rect::from_min_size(pos2(zr.center().x - 70.0, zr.bottom() + 4.0), vec2(140.0, 26.0));
        let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, ui.scope_id().with("ll_zoom_slider")));
        lp.rect_filled(pr, 6.0, Color32::from_gray(0x2a));
        lp.rect_stroke(pr, 6.0, Stroke::new(1.0, Color32::from_gray(0x59)), egui::StrokeKind::Inside);
        let track = Rect::from_min_max(pos2(pr.left() + 12.0, pr.center().y - 2.0), pos2(pr.right() - 12.0, pr.center().y + 2.0));
        lp.rect_filled(track, 2.0, Color32::from_gray(0x55));
        if let Some(pp) = ui.ctx().pointer_latest_pos() {
            if zresp.dragged() || zresp.is_pointer_button_down_on() && now - app.ll.zoom_press.unwrap_or(now) > ZOOM_HOLD {
                set_grid_zoom(app, 1.0 + (pp.x - track.left()) / track.width() * (ZOOM_MAX - 1.0));
            }
        }
        let f = (app.ll.zoom - 1.0) / (ZOOM_MAX - 1.0);
        let kx = track.left() + track.width() * f.clamp(0.0, 1.0);
        lp.rect_filled(Rect::from_min_max(track.min, pos2(kx, track.bottom())), 2.0, theme::ACCENT);
        lp.circle_filled(pos2(kx, track.center().y), 7.0, Color32::from_gray(0xe6));
    }
    let shown = app.ll.zoom_slider;
    if !zresp.is_pointer_button_down_on() && app.ll.zoom_press.is_some() {
        app.ll.zoom_press = None;
        app.ll.zoom_slider = false;
    }
    if zresp.on_hover_text(tx("Zoom griglia", "Grid Zoom")).clicked() && !shown {
        toggle_grid_zoom(app);
    }
    // Attiva griglia (divisore): Attivazione traccia di tutte le tracce; trascinando si cambia
    // la larghezza della griglia (manuale «Change the size of the Live Loops grid»).
    let ar = Rect::from_min_max(pos2(grid_r, rect.top()), rect.max);
    let resp = ui.interact(ar, ui.scope_id().with("ll_act_all"), Sense::click_and_drag());
    let tracks: Vec<u64> = app.project.tracks.iter().map(|t| t.id).collect();
    let n_cells = tracks.iter().filter(|t| app.ll_cells_active.contains(t)).count();
    let mode = if n_cells == 0 { Some(false) } else if n_cells == tracks.len() { Some(true) } else { None };
    p.vline(ar.left() + 0.5, ar.y_range(), Stroke::new(1.0, Color32::from_gray(40)));
    paint_arrows(&p, ar.center() + vec2(1.0, 0.0), mode, Color32::from_gray(0xdc));
    if resp.dragged() && !app.ll_full_width {
        app.ll.side_vis = (app.ll.side_vis + resp.drag_delta().x).clamp(68.0, 2000.0);
    }
    if resp.on_hover_text(tx("Attivazione traccia: tutte le tracce (tranne quelle con celle in riproduzione)", "Track Activation: all tracks (except those with playing cells)")).clicked() {
        toggle_activation_all(app);
    }
}

/// Vista ▸ Link dell'area Tracce (manuale «Set the Link mode»): Non attivo = l'area non segue
/// le altre finestre; Stesso livello = quando la selezione cambia in un'altra finestra (editor,
/// Mixer, Elenchi) l'area mostra la stessa traccia (scorre fino a renderla visibile); Contenuto =
/// in più la griglia Live Loops scorre fino alla cella il cui contenuto è selezionato.
/// Interpretazione di Sonora per una sola finestra principale: Logic collega finestre distinte.
pub fn link_follow(app: &mut SonoraApp) {
    let now = (app.selected_track, app.selected_region.map(|x| x.1));
    if now == app.ll.link_seen {
        return;
    }
    app.ll.link_seen = now;
    if app.ll.link == 0 {
        return;
    }
    if let Some(t) = now.0 {
        app.reveal_track = Some(t);
    }
    if app.ll.link == 2 {
        let Some(rid) = now.1 else { return };
        let Some(s) = app.project.live_grid.scenes.iter().position(|sc| sc.cells.values().any(|c| c.content.as_ref().is_some_and(|r| r.id == rid))) else { return };
        let cw = cell_w(app);
        let vis = app.ll.side_vis.max(cw);
        let x = s as f32 * cw;
        if x < app.ll.sx {
            app.ll.sx = x;
        } else if x + cw > app.ll.sx + vis {
            app.ll.sx = x + cw - vis;
        }
    }
}

/// Zoom griglia (pulsante ↔ e «Attiva/disattiva zoom orizzontale griglia»): celle larghe il
/// doppio dell'altezza o di nuovo quadrate.
pub fn toggle_grid_zoom(app: &mut SonoraApp) {
    if app.ll.side_w > DEFAULT_CELL_W {
        app.ll_cell_w = DEFAULT_CELL_W;
        app.ll.side_w = DEFAULT_CELL_W;
    } else {
        app.ll.hzoom = true;
        let f = app.ll.zoom.max(ZOOM_MIN_ON);
        app.ll_cell_w = DEFAULT_CELL_W * f;
        app.ll.side_w = DEFAULT_CELL_W * f;
    }
}

/// Tempo di pressione dopo cui compare il cursore dello Zoom griglia (s).
const ZOOM_HOLD: f64 = 0.35;
/// Fattore massimo dello Zoom griglia e minimo con lo zoom acceso.
pub const ZOOM_MAX: f32 = 4.0;
const ZOOM_MIN_ON: f32 = 1.25;

/// Cursore dello Zoom griglia: fattore di larghezza delle celle (lo zoom si accende); il valore
/// resta per il clic successivo sul pulsante.
pub fn set_grid_zoom(app: &mut SonoraApp, f: f32) {
    let f = f.clamp(ZOOM_MIN_ON, ZOOM_MAX);
    app.ll.zoom = f;
    app.ll.hzoom = true;
    app.ll_cell_w = DEFAULT_CELL_W * f;
    app.ll.side_w = DEFAULT_CELL_W * f;
}

/// Fondo della griglia sotto l'ultima traccia (#2e2e2e, divisore #616161) fino alle scene.
pub fn below_rows(ui: &mut Ui, rect: Rect) {
    if rect.height() <= 0.0 {
        return;
    }
    let grid = Rect::from_min_max(rect.min, pos2(rect.right() - STOP_W, rect.bottom()));
    ui.painter().rect_filled(grid, 0.0, GRID_BG);
    let d = Rect::from_min_max(pos2(grid.right(), rect.top()), rect.max);
    ui.painter().rect_filled(d, 0.0, DIV_BELOW);
    ui.painter().vline(d.left() + 0.5, d.y_range(), Stroke::new(1.0, Color32::BLACK));
}

/// Barra di scorrimento orizzontale della griglia (AX: sotto le scene, larga quanto la griglia).
pub fn grid_scrollbar(app: &mut SonoraApp, ui: &mut Ui, rect: Rect) {
    let vis = rect.width() - STOP_W;
    let total = content_w(app);
    app.ll.sx = app.ll.sx.clamp(0.0, (total - vis).max(0.0));
    // PNG: fondo #383838 con una riga #2e2e2e in alto, cursore #747474 alto 8 pt a +4.
    ui.painter().rect_filled(rect, 0.0, Color32::from_gray(56));
    ui.painter().hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, GRID_BG));
    if total <= vis {
        return;
    }
    let track = Rect::from_min_size(pos2(rect.left() + 3.0, rect.top() + 4.0), vec2(rect.width() - 6.0, 8.0));
    let w = (track.width() * vis / total).max(20.0);
    let x = track.left() + (track.width() - w) * app.ll.sx / (total - vis);
    let th = Rect::from_min_size(pos2(x, track.top()), vec2(w, track.height()));
    let resp = ui.interact(rect, ui.scope_id().with("ll_hscroll"), Sense::click_and_drag());
    if resp.dragged() {
        app.ll.sx = (app.ll.sx + resp.drag_delta().x * (total - vis) / (track.width() - w).max(1.0)).clamp(0.0, total - vis);
    }
    ui.painter().rect_filled(th, th.height() / 2.0, Color32::from_gray(116));
}

#[derive(Clone, Copy, PartialEq)]
enum CellState {
    Idle,
    Queued,
    Playing(u64),
    Recording,
}

/// Anello della forma d'onda di una cella audio: 72 valori 0…1 (picchi del tratto della regione).
fn audio_ring(app: &mut SonoraApp, r: &Region) -> Option<Vec<f32>> {
    let clip = r.audio.as_ref()?;
    if let Some(v) = app.ll.rings.get(&r.id) {
        return Some(v.clone());
    }
    let data = app.pool.files.get(&clip.file).map(|l| l.data.clone())?;
    let ch = data.channels.first()?;
    let a = (clip.offset as usize).min(ch.len());
    let b = ((clip.offset + clip.frames) as usize).min(ch.len()).max(a + 1);
    let n = 72;
    let step = ((b - a) / n).max(1);
    let mut v: Vec<f32> = (0..n).map(|k| ch[(a + k * step).min(ch.len() - 1)..(a + (k + 1) * step).min(ch.len())].iter().fold(0.0f32, |m, x| m.max(x.abs()))).collect();
    let peak = v.iter().cloned().fold(0.0, f32::max).max(1e-6);
    for x in v.iter_mut() {
        *x /= peak;
    }
    app.ll.rings.insert(r.id, v.clone());
    Some(v)
}

/// Colore della cella: quello della regione (Colora cella…) o della traccia.
fn cell_color(reg: &Region, track: Color32) -> Color32 {
    match reg.p.color {
        Some(c) => Color32::from_rgb(c[0], c[1], c[2]),
        None if reg.session_player.is_some() => crate::sessionplayer::GOLD,
        None if reg.pattern.is_some() => crate::stepeditor::PATTERN_COLOR,
        None => track,
    }
}

/// Raggio dell'icona della cella: 12 pt nella cella da 65×62 (pulsante da 30 pt dell'AX).
fn cell_icon_r(r: Rect) -> f32 {
    (r.width().min(r.height()) * 0.195).clamp(7.0, 26.0)
}

#[allow(clippy::too_many_arguments)]
fn draw_cell(ui: &Ui, rect: Rect, cell: Option<&LiveCell>, color: Color32, state: CellState, pos: u64, blink: bool, rec_hover: bool, hover: bool, ring: Option<&[f32]>) {
    let p = ui.painter();
    let r = rect;
    let rad = cell_icon_r(r);
    let icon_c = r.center();
    let content = cell.and_then(|c| c.content.as_deref());
    let white = Color32::WHITE;
    let progress = |p: &egui::Painter, f: f32, col: Color32| {
        let n = 48;
        let pts: Vec<_> = (0..=n)
            .map(|k| {
                let a = -std::f32::consts::FRAC_PI_2 + f * std::f32::consts::TAU * k as f32 / n as f32;
                icon_c + vec2(a.cos(), a.sin()) * (rad + 3.0)
            })
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(2.5, col)));
    };
    if state == CellState::Recording {
        // Cella in registrazione: rossa, anello che avanza (in attesa: ● lampeggiante).
        p.rect_filled(r, 5.0, Color32::from_rgb(0xd8, 0x3a, 0x3a));
        p.circle_stroke(icon_c, rad, Stroke::new(1.2, Color32::from_white_alpha(150)));
        p.circle_filled(icon_c, rad * 0.35, if blink { white } else { Color32::from_white_alpha(120) });
        return;
    }
    let Some(reg) = content else {
        // Cella vuota: riquadro #393939 con angoli da 5 pt (PNG); su una traccia abilitata alla
        // registrazione il pulsante Registra nella cella compare passandoci sopra.
        p.rect_filled(r, 5.0, if hover && !rec_hover { Color32::from_gray(64) } else { CELL_EMPTY });
        if rec_hover {
            p.circle_filled(icon_c, rad * 0.85, Color32::from_gray(26));
            p.circle_filled(icon_c, rad * 0.3, Color32::from_rgb(0xe0, 0x30, 0x30));
        } else if hover {
            p.add(egui::Shape::convex_polygon(vec![icon_c + vec2(-3.0, -5.0), icon_c + vec2(5.0, 0.0), icon_c + vec2(-3.0, 5.0)], Color32::from_gray(130), Stroke::NONE));
        }
        return;
    };
    let base = cell_color(reg, color);
    let playing = matches!(state, CellState::Playing(_));
    p.rect_filled(r, 5.0, if playing { base } else { base.gamma_multiply(0.93) });
    if cell.is_some_and(|c| c.opts.mute) {
        p.rect_filled(r, 5.0, Color32::from_black_alpha(120));
    }
    p.with_clip_rect(r.shrink(2.0)).text(r.left_top() + vec2(4.0, 3.0), Align2::LEFT_TOP, &reg.name, FontId::proportional(9.5), white);
    let looped = cell.is_none_or(|c| c.opts.looped);
    let ink = Color32::from_white_alpha(if playing { 235 } else { 190 });
    let len = cell.map(cell_period).unwrap_or(1).max(1) as f32;
    if !looped {
        // Cella non in loop (one-shot): forma lineare.
        let w = r.width() * 0.6;
        let x0 = icon_c.x - w / 2.0;
        p.hline(x0..=x0 + w, icon_c.y, Stroke::new(1.0, ink));
        if let Some(v) = ring {
            for (k, a) in v.iter().enumerate() {
                let x = x0 + w * k as f32 / v.len() as f32;
                p.vline(x, icon_c.y - a * rad * 0.6..=icon_c.y + a * rad * 0.6, Stroke::new(1.0, ink));
            }
        } else {
            for n in &reg.notes {
                let x = x0 + w * (n.start as f32 / len).min(1.0);
                p.circle_filled(pos2(x, icon_c.y - (n.pitch as f32 - 60.0).clamp(-24.0, 24.0) * 0.25), 1.3, ink);
            }
        }
    } else if let Some(v) = ring {
        // Audio: forma d'onda circolare.
        for (k, a) in v.iter().enumerate() {
            let ang = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * k as f32 / v.len() as f32;
            let d = vec2(ang.cos(), ang.sin());
            let h = 0.8 + a * rad * 0.35;
            p.line_segment([icon_c + d * (rad - h), icon_c + d * (rad + h)], Stroke::new(1.3, ink));
        }
    } else {
        // MIDI: anello sottile con un punto per nota (angolo = posizione, raggio = altezza).
        p.circle_stroke(icon_c, rad, Stroke::new(1.0, Color32::from_white_alpha(if playing { 160 } else { 120 })));
        let (lo, hi) = reg.notes.iter().fold((127u8, 0u8), |(a, b), n| (a.min(n.pitch), b.max(n.pitch)));
        let span = (hi.saturating_sub(lo)).max(1) as f32;
        for n in &reg.notes {
            let ang = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * (n.start as f32 / len).fract();
            let rr = rad - 4.0 + 8.0 * (n.pitch - lo) as f32 / span;
            p.circle_filled(icon_c + vec2(ang.cos(), ang.sin()) * rr, 1.6, ink);
        }
    }
    match state {
        CellState::Playing(start) => {
            let f = ((pos.saturating_sub(start)) as f32 % len) / len;
            progress(p, f, white);
            if hover {
                p.rect_filled(Rect::from_center_size(icon_c, vec2(rad * 0.55, rad * 0.55)), 1.0, white);
            }
        }
        CellState::Queued => {
            let t = rad * 0.5;
            p.add(egui::Shape::convex_polygon(vec![icon_c + vec2(-t * 0.6, -t), icon_c + vec2(t, 0.0), icon_c + vec2(-t * 0.6, t)], if blink { white } else { Color32::from_white_alpha(90) }, Stroke::NONE));
        }
        _ if hover => {
            let t = rad * 0.5;
            p.circle_filled(icon_c, rad * 0.75, Color32::from_black_alpha(70));
            p.add(egui::Shape::convex_polygon(vec![icon_c + vec2(-t * 0.6, -t), icon_c + vec2(t, 0.0), icon_c + vec2(-t * 0.6, t)], white, Stroke::NONE));
        }
        _ => {}
    }
}

/// Celle su cui agisce un comando: la selezione se contiene la cella, altrimenti la sola cella.
pub(crate) fn targets(app: &SonoraApp, scene: usize, track: u64) -> Vec<(usize, u64)> {
    if app.ll_multi.contains(&(scene, track)) { app.ll_multi.clone() } else { vec![(scene, track)] }
}

/// Celle piene selezionate (per i comandi da tastiera e i menu).
pub(crate) fn selected_full(app: &SonoraApp) -> Vec<(usize, u64)> {
    let mut v: Vec<(usize, u64)> = app.ll_multi.iter().copied().filter(|(s, t)| cell_content(&app.project, *s, *t).is_some()).collect();
    if v.is_empty() {
        if let Some((s, t)) = app.ll_selected_cell.filter(|(s, t)| cell_content(&app.project, *s, *t).is_some()) {
            v.push((s, t));
        }
    }
    v
}

pub(crate) fn each_cell(app: &mut SonoraApp, cells: &[(usize, u64)], mut f: impl FnMut(&mut LiveCell)) {
    for (s, t) in cells {
        if let Some(c) = app.project.live_grid.scenes.get_mut(*s).and_then(|x| x.cells.get_mut(t)).filter(|c| c.content.is_some()) {
            f(c);
        }
    }
}

/// Voce di menu con tasto e segno di spunta.
fn mi(ui: &mut Ui, on: bool, label: &str, sc: &str) -> bool {
    let c = ui.add(crate::theme::selb(ui, on, label).shortcut_text(sc)).clicked();
    if c {
        ui.close();
    }
    c
}

/// Modalità attivazione nell'ordine del menu di Logic: (codice, nome).
fn trigger_modes() -> [(u8, &'static str); 3] {
    [(0, tx("Avvia/Interrompi", "Start/Stop")), (2, tx("Momentaneo", "Momentary")), (1, tx("Riattiva", "Retrigger"))]
}

fn trigger_labels() -> [&'static str; 3] {
    [tx("Avvia/Interrompi", "Start/Stop"), tx("Riattiva", "Retrigger"), tx("Momentaneo", "Momentary")]
}

fn play_from_labels() -> [&'static str; 4] {
    [tx("Inizio", "Start"), tx("Posizione di interruzione", "Stop Position"), tx("Posizione della cella in riproduzione", "Playing Cell Position"), tx("Posizione della testina", "Playhead Position")]
}

fn q_loop_labels() -> [&'static str; 3] {
    [tx("Non attivo", "Off"), tx("Attivo", "On"), tx("Attivo, mantieni inizio", "On, Preserve Start")]
}

fn speed_labels() -> [(i8, &'static str); 5] {
    [(2, "×4"), (1, "×2"), (0, tx("Normale", "Normal")), (-1, "÷2"), (-2, "÷4")]
}

fn rec_mode_labels() -> [&'static str; 3] {
    [tx("Registrazioni", "Takes"), tx("Unisci", "Merge"), tx("Sostituisci", "Replace")]
}

fn rec_len_labels() -> [&'static str; 3] {
    [tx("Automatico (misure)", "Automatic (Bars)"), tx("Automatico (battiti)", "Automatic (Beats)"), tx("Lunghezza cella", "Cell Length")]
}

fn rec_end_labels() -> [&'static str; 2] {
    [tx("Riproduci cella", "Play Cell"), tx("Continua registrazione", "Continue Recording")]
}

/// Valori di Quantizza delle celle MIDI (tick, nome).
fn cell_q_values() -> [(u64, &'static str); 7] {
    [(0, tx("Non attivo", "Off")), (PPQ, tx("Nota da 1/4", "1/4 Note")), (PPQ * 2 / 3, tx("Terzina da 1/4 (1/6)", "1/4 Triplet (1/6)")), (PPQ / 2, tx("Nota da 1/8", "1/8 Note")), (PPQ / 3, tx("Terzina da 1/8 (1/12)", "1/8 Triplet (1/12)")), (PPQ / 4, tx("Nota da 1/16", "1/16 Note")), (PPQ / 8, tx("Nota da 1/32", "1/32 Note"))]
}

fn key(app: &SonoraApp, a: crate::keys::Action) -> String {
    app.keys.text(a)
}

/// Menu contestuale di una cella (s4_136; cella vuota: Crea…, Registra nella cella, Incolla).
fn cell_context_menu(app: &mut SonoraApp, ui: &mut Ui, scene: usize, track: u64) {
    let has = cell_content(&app.project, scene, track).is_some();
    if !app.ll_multi.contains(&(scene, track)) {
        app.ll_multi = vec![(scene, track)];
        if has {
            select_cell(app, scene, track);
        } else {
            app.ll_selected_cell = Some((scene, track));
        }
    }
    if !has {
        // Cella vuota: menu di Logic 12.3 (contestuale_IT_liveloops_cella_vuota.json).
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        let mut m = crate::menumodel::Mb::ui(ui);
        crate::llmenus::empty_cell_mb(app, &mut m, scene, track);
        return;
    }
    crate::theme::mac_menu_visuals(ui.visuals_mut());
    let mut m = crate::menumodel::Mb::ui(ui);
    full_cell_mb(app, &mut m, scene, track);
}

/// Menu contestuale della cella piena di Logic 13 (contestuale_IT_liveloops_cella_piena.json,
/// trascritto dai PNG: cella motivo). Rispetto al 12.3 non c'è più «Registra nella cella» in cima;
/// Converti (in cella MIDI/motivo, Sostituisci con cella Session Player) ed Esporta ▸ Aggiungi al
/// browser… sono nuovi. Quantizza e Trasponi restano per le celle MIDI, Estrai loop per le audio.
pub fn full_cell_mb(app: &mut SonoraApp, m: &mut crate::menumodel::Mb, scene: usize, track: u64) {
    use crate::keys::Action as A;
    let cells = targets(app, scene, track);
    let content = cell_content(&app.project, scene, track).cloned();
    let audio = content.as_ref().is_some_and(|r| r.audio.is_some());
    let pattern = content.as_ref().is_some_and(|r| r.pattern.is_some());
    let sp = content.as_ref().is_some_and(|r| r.session_player.is_some());
    let midi = !audio && !pattern && !sp;
    if m.item(true, tx("Metti in coda riproduzione cella", "Queue Cell Playback"), &key(app, A::LiveLoops(0))) {
        for (s, t) in &cells {
            queue_cell(app, *s, *t);
        }
    }
    m.sep();
    m.sub(true, tx("Modifica", "Edit"), |m| {
        if m.item(true, tx("Taglia", "Cut"), &key(app, A::Cut)) {
            copy_cells(app, &cells);
            delete_cells(app, &cells);
        }
        if m.item(true, tx("Copia", "Copy"), &key(app, A::Copy)) {
            copy_cells(app, &cells);
        }
        if m.item(!app.ll.clip.is_empty(), tx("Incolla", "Paste"), &key(app, A::Paste)) {
            paste_cells(app, scene, track);
        }
        if m.item(true, tx("Elimina", "Delete"), "") {
            delete_cells(app, &cells);
        }
        m.sep();
        if m.item(true, tx("Ripeti", "Repeat"), &key(app, A::Duplicate)) {
            repeat_cells(app, &cells);
        }
    });
    m.sub(true, tx("Seleziona", "Select"), |m| {
        let items: [(u8, &str, String); 8] = [
            (0, tx("Tutte le celle", "All Cells"), key(app, A::SelectAll)),
            (1, tx("Tutte le celle successive", "All Following Cells"), key(app, A::SelectAllFollowing)),
            (2, tx("Tutte le celle successive della stessa traccia", "All Following Cells of Same Track"), key(app, A::SelectAllFollowingSameTrack)),
            (3, tx("Tutte le celle della stessa traccia", "All Cells of Same Track"), String::new()),
            (4, tx("Tutte le celle della stessa scena", "All Cells of Same Scene"), key(app, A::LiveLoops(17))),
            (5, tx("Celle dello stesso colore", "Same Colored Cells"), key(app, A::SelectSameColored)),
            (6, tx("Inverti selezione celle", "Invert Cell Selection"), key(app, A::InvertSelection)),
            (7, tx("Deseleziona tutto", "Deselect All"), key(app, A::DeselectAll)),
        ];
        for (k, l, sc) in items {
            if m.item(true, l, &sc) {
                select_cells(app, k, scene, track);
            }
        }
    });
    if midi {
        m.sub(true, tx("Quantizza", "Quantize"), |m| {
            let cur = cell(&app.project, scene, track).map(|c| c.opts.quantize).unwrap_or(0);
            for (v, l) in cell_q_values() {
                if m.check(true, cur == v, l, "") {
                    each_cell(app, &cells, |c| c.opts.quantize = v);
                }
            }
        });
        m.sub(true, tx("Trasponi", "Transpose"), |m| {
            let cur = cell(&app.project, scene, track).map(|c| c.opts.transpose).unwrap_or(0);
            for v in (-36..=36).rev() {
                let l = if v == 0 { "±0".to_string() } else { format!("{v:+}") };
                if m.check(true, cur == v, &l, "") {
                    each_cell(app, &cells, |c| c.opts.transpose = v);
                }
            }
        });
    }
    m.sub(true, tx("Riproduzione", "Playback"), |m| playback_mb(app, m, &cells, scene, track));
    // Celle motivo e Session Player: Registrazione spenta (dump 13).
    m.sub(!pattern && !sp, tx("Registrazione", "Recording"), |m| crate::llmenus::record_mb(app, m, &cells, !audio));
    m.sub(true, tx("Esegui bounce o unisci", "Bounce or Join"), |m| {
        if m.item(true, tx("Esegui il bounce delle celle in posizione…", "Bounce Cells in Place…"), &key(app, A::BounceInPlace)) {
            bounce_cells(app, &cells);
        }
        if midi && m.item(true, tx("Unisci regioni e riempi cella", "Join Regions and Fill Cell"), &key(app, A::Join)) {
            join_fill(app, &cells);
        }
    });
    if audio {
        // Estrai loop (manuale «Extract loops from audio cells»): analisi di `engine::loopx`.
        let can = crate::llops::can_extract(app, &cells);
        let dn = cell(&app.project, scene, track).is_some_and(|c| c.opts.downbeats_only);
        m.sub(true, tx("Estrai loop", "Extract Loops"), |m| {
            for (k, (it, en)) in crate::llops::EXTRACT.iter().enumerate() {
                if m.item(can, tx(it, en), "") {
                    let got = crate::llops::extract_loops(app, scene, track, k);
                    if got.is_empty() {
                        app.status = tx("Nessun loop trovato", "No loops found").into();
                    }
                }
            }
            m.sep();
            if m.check(true, dn, tx("Limita i punti del loop ai tempi forti", "Limit Loop Points to Downbeats"), "") {
                each_cell(app, &cells, |c| c.opts.downbeats_only = !dn);
            }
        });
    }
    m.sub(true, tx("Converti", "Convert"), |m| {
        let midi_sc = crate::keys::Binding::new(egui::Key::M, true, false, true).text();
        if !audio && !midi && m.item(crate::llops::can_convert(app, &cells), tx("Converti in cella MIDI", "Convert to MIDI Cell"), &midi_sc) {
            // Celle Session Player o motivo: le note restano, la cella diventa MIDI.
            crate::llops::convert_to_midi(app, &cells);
        }
        if midi && m.item(true, tx("Converti in cella motivo", "Convert to Pattern Cell"), "") {
            for rid in cells.iter().filter_map(|(s, t)| cell_content(&app.project, *s, *t).map(|r| r.id)).collect::<Vec<_>>() {
                crate::sessionplayer::convert_to_pattern(app, rid);
            }
        }
        if !audio && !sp && m.item(true, tx("Sostituisci con cella Session Player", "Replace with Session Player Cell"), "") {
            for rid in cells.iter().filter_map(|(s, t)| cell_content(&app.project, *s, *t).map(|r| r.id)).collect::<Vec<_>>() {
                let spp = app.project.track(track).and_then(|t| t.session_player().cloned()).unwrap_or_default();
                crate::sessionplayer::generate_region(app, rid, &spp);
            }
        }
    });
    m.sub(true, tx("Esporta", "Export"), |m| {
        if m.item(true, tx("Aggiungi al browser…", "Add to Browser…"), &key(app, A::AddToLoopLibrary)) {
            select_cell(app, scene, track);
            app.add_to_loop_library_dialog();
        }
        if m.item(true, tx("Esporta come file audio…", "Export as Audio File…"), "") {
            export_cell_audio(app, scene, track);
        }
    });
    m.sub(true, tx("Nome e colore", "Name and Color"), |m| {
        if m.item(true, tx("Rinomina cella", "Rename Cell"), &key(app, A::RenameRegion)) {
            start_rename(app, scene, track);
        }
        if m.item(true, tx("Assegna nome alla cella in base alla traccia", "Name Cell by Track"), &key(app, A::NameRegionsByTrack)) {
            name_by_track(app, &cells);
        }
        if m.item(true, tx("Colora cella in base alla traccia", "Color Cell by Track"), &key(app, A::ColorByTrack)) {
            color_by_track(app, &cells);
        }
        if m.item(true, tx("Mostra/nascondi colori", "Show/Hide Colors"), &key(app, A::AssignTrackColor)) {
            app.win_color = !app.win_color;
        }
    });
}

/// Riproduzione della cella (Muto ⌃M, Loop ⌃L, Inverti ⌃⇧R e i sottomenu).
fn playback_mb(app: &mut SonoraApp, m: &mut crate::menumodel::Mb, cells: &[(usize, u64)], scene: usize, track: u64) {
    use crate::keys::Action as A;
    let Some(o) = cell(&app.project, scene, track).map(|c| c.opts.clone()) else { return };
    let audio = cell_content(&app.project, scene, track).is_some_and(|r| r.audio.is_some());
    if m.check(true, o.mute, tx("Muto", "Mute"), &key(app, A::MuteRegion)) {
        each_cell(app, cells, |c| c.opts.mute = !o.mute);
        if !o.mute {
            for (s, t) in cells {
                if app.ll_play.get(t).is_some_and(|lp| lp.scene == *s) {
                    stop_track(app, *t);
                }
            }
        }
    }
    if m.check(true, o.looped, tx("Loop", "Loop"), &key(app, A::LoopRegion)) {
        each_cell(app, cells, |c| c.opts.looped = !o.looped);
    }
    // Velocità e Inverti non sono disponibili per l'audio con Flex (manuale di Logic).
    if m.check(!audio, o.reverse, tx("Inverti", "Reverse"), &key(app, A::ReverseToggle)) {
        each_cell(app, cells, |c| c.opts.reverse = !o.reverse);
    }
    m.sub(!audio, tx("Velocità", "Speed"), |m| {
        for (v, l) in speed_labels() {
            if m.check(true, o.speed == v, l, "") {
                each_cell(app, cells, |c| c.opts.speed = v);
            }
        }
    });
    m.sub(true, tx("Inizio quantizzazione", "Quantize Start"), |m| {
        if m.check(true, o.q_start == 255, tx("Globale", "Global"), "") {
            each_cell(app, cells, |c| c.opts.q_start = 255);
        }
        m.sep();
        for (code, it, en, sep) in QUANT {
            let l = if engine::lang::english() { en } else { it };
            if m.check(true, o.q_start == code, l, "") {
                each_cell(app, cells, |c| c.opts.q_start = code);
            }
            if sep {
                m.sep();
            }
        }
    });
    m.sub(true, tx("Quantizza fino all’inizio del loop", "Quantize Loop Start"), |m| {
        for (k, l) in q_loop_labels().iter().enumerate() {
            if m.check(true, o.q_loop_start == k as u8, l, "") {
                each_cell(app, cells, |c| c.opts.q_loop_start = k as u8);
            }
        }
    });
    m.sub(true, tx("Modalità attivazione", "Trigger Mode"), |m| {
        for (k, l) in trigger_modes() {
            if m.check(true, o.trigger == k, l, "") {
                each_cell(app, cells, |c| c.opts.trigger = k);
            }
        }
    });
    m.sub(true, tx("Riproduci da", "Play From"), |m| {
        for (k, l) in play_from_labels().iter().enumerate() {
            if m.check(true, o.play_from == k as u8, l, "") {
                each_cell(app, cells, |c| c.opts.play_from = k as u8);
            }
        }
    });
}

/// Selezione delle celle piene: 0 tutte, 1 successive, 2 successive della traccia, 3 della traccia,
/// 4 della scena, 5 stesso colore, 6 inverti, 7 nessuna. Riferimento: la cella indicata.
pub fn select_cells(app: &mut SonoraApp, kind: u8, scene: usize, track: u64) {
    let all: Vec<(usize, u64)> = app.project.live_grid.scenes.iter().enumerate().flat_map(|(s, sc)| sc.cells.iter().filter(|(_, c)| c.content.is_some()).map(move |(t, _)| (s, *t))).collect();
    let color_of = |app: &SonoraApp, s: usize, t: u64| {
        let tc = app.project.track(t).map(|x| x.color).unwrap_or([0; 3]);
        cell_content(&app.project, s, t).map(|r| r.p.color.unwrap_or(tc))
    };
    let refc = color_of(app, scene, track);
    let v: Vec<(usize, u64)> = match kind {
        0 => all,
        1 => all.into_iter().filter(|(s, _)| *s >= scene).collect(),
        2 => all.into_iter().filter(|(s, t)| *s >= scene && *t == track).collect(),
        3 => all.into_iter().filter(|(_, t)| *t == track).collect(),
        4 => all.into_iter().filter(|(s, _)| *s == scene).collect(),
        5 => all.into_iter().filter(|(s, t)| color_of(app, *s, *t) == refc).collect(),
        6 => all.into_iter().filter(|x| !app.ll_multi.contains(x)).collect(),
        _ => Vec::new(),
    };
    app.ll_multi = v;
    app.ll_scene_focus = false;
    match app.ll_multi.first().copied() {
        Some((s, t)) => select_cell(app, s, t),
        None => {
            app.ll_selected_cell = None;
            if app.selected_region.is_some_and(|(_, r)| app.project.cell_region(r).is_some()) {
                app.selected_region = None;
            }
        }
    }
}

pub fn start_rename(app: &mut SonoraApp, scene: usize, track: u64) {
    if let Some(r) = cell_content(&app.project, scene, track) {
        app.ll.rename_buf = r.name.clone();
        app.ll.renaming = Some((scene, track));
    }
}

pub fn name_by_track(app: &mut SonoraApp, cells: &[(usize, u64)]) {
    for (s, t) in cells {
        let n = app.project.track(*t).map(|x| x.name.clone()).unwrap_or_default();
        if let Some(r) = app.project.live_grid.scenes.get_mut(*s).and_then(|x| x.cells.get_mut(t)).and_then(|c| c.content.as_deref_mut()) {
            r.name = n;
        }
    }
}

pub fn color_by_track(app: &mut SonoraApp, cells: &[(usize, u64)]) {
    for (s, t) in cells {
        let col = app.project.track(*t).map(|x| x.color);
        if let Some(r) = app.project.live_grid.scenes.get_mut(*s).and_then(|x| x.cells.get_mut(t)).and_then(|c| c.content.as_deref_mut()) {
            r.p.color = col;
        }
    }
}

/// Indice della riga di una traccia nella griglia.
pub(crate) fn row_of(app: &SonoraApp, track: u64) -> Option<usize> {
    grid_tracks(app).iter().position(|x| x.0 == track)
}

pub(crate) fn copy_cells(app: &mut SonoraApp, cells: &[(usize, u64)]) {
    let rows: Vec<(usize, usize, u64)> = cells.iter().filter_map(|(s, t)| row_of(app, *t).map(|r| (*s, r, *t))).collect();
    let (s0, r0) = (rows.iter().map(|x| x.0).min().unwrap_or(0), rows.iter().map(|x| x.1).min().unwrap_or(0));
    app.ll.clip = rows.iter().filter_map(|(s, r, t)| cell(&app.project, *s, *t).filter(|c| c.content.is_some()).map(|c| (*s as i64 - s0 as i64, *r as i64 - r0 as i64, c.clone()))).collect();
    app.ll_clipboard = app.ll.clip.first().map(|x| x.2.clone());
}

/// Incolla: le celle copiate mantengono la disposizione a partire dalla cella indicata; solo su
/// tracce dello stesso tipo (audio con audio, strumento con strumento).
pub fn paste_cells(app: &mut SonoraApp, scene: usize, track: u64) {
    if app.ll.clip.is_empty() {
        if let Some(c) = app.ll_clipboard.clone() {
            app.ll.clip = vec![(0, 0, c)];
        }
    }
    let rows = grid_tracks(app);
    let Some(r0) = rows.iter().position(|x| x.0 == track) else { return };
    let mut sel = Vec::new();
    for (ds, dr, c) in app.ll.clip.clone() {
        let (s, r) = (scene as i64 + ds, r0 as i64 + dr);
        if s < 0 || r < 0 || r as usize >= rows.len() {
            continue;
        }
        let (s, t) = (s as usize, rows[r as usize].0);
        let audio_cell = c.content.as_ref().is_some_and(|x| x.audio.is_some());
        if app.project.track(t).is_some_and(|x| x.is_audio()) != audio_cell {
            continue;
        }
        while app.project.live_grid.scenes.len() <= s {
            let n = app.project.live_grid.scenes.len() + 1;
            app.project.live_grid.scenes.push(LiveScene::new(n.to_string()));
        }
        let mut c = c;
        if let Some(r) = c.content.as_deref_mut() {
            r.id = app.project.alloc_id();
        }
        app.project.live_grid.scenes[s].cells.insert(t, c);
        sel.push((s, t));
    }
    if let Some(&(s, t)) = sel.first() {
        select_cell(app, s, t);
    }
    app.ll_multi = sel;
}

pub(crate) fn delete_cells(app: &mut SonoraApp, cells: &[(usize, u64)]) {
    for (s, t) in cells {
        delete_cell(app, *s, *t);
    }
    app.ll_multi.retain(|x| !cells.contains(x));
}

/// Ripeti: copia le celle nella scena successiva (crea la scena se manca).
fn repeat_cells(app: &mut SonoraApp, cells: &[(usize, u64)]) {
    let mut sel = Vec::new();
    for (s, t) in cells {
        let Some(mut c) = cell(&app.project, *s, *t).filter(|c| c.content.is_some()).cloned() else { continue };
        let to = s + 1;
        while app.project.live_grid.scenes.len() <= to {
            let n = app.project.live_grid.scenes.len() + 1;
            app.project.live_grid.scenes.push(LiveScene::new(n.to_string()));
        }
        if let Some(r) = c.content.as_deref_mut() {
            r.id = app.project.alloc_id();
        }
        app.project.live_grid.scenes[to].cells.insert(*t, c);
        sel.push((to, *t));
    }
    if let Some(&(s, t)) = sel.first() {
        select_cell(app, s, t);
    }
    app.ll_multi = sel;
}

/// Unisci regioni e riempi cella: il contenuto suonato (loop ripetuto fino alla Lunghezza cella,
/// con trasposizione, velocity, quantizza, velocità e inverti) diventa il nuovo contenuto.
pub fn join_fill(app: &mut SonoraApp, cells: &[(usize, u64)]) {
    for (s, t) in cells {
        let Some(c) = cell(&app.project, *s, *t).cloned() else { continue };
        if c.content.as_ref().is_none_or(|r| r.audio.is_some()) {
            continue;
        }
        let mut cc = c.clone();
        cc.opts.mute = false;
        let Some(mut r) = cell_play_region(&cc, cc.opts.start) else { continue };
        r.start = 0;
        let len = r.length;
        if let Some(x) = app.project.live_grid.scenes.get_mut(*s).and_then(|x| x.cells.get_mut(t)) {
            r.id = x.content.as_ref().map(|o| o.id).unwrap_or(r.id);
            x.content = Some(Box::new(r));
            let o = &mut x.opts;
            (o.start, o.loop_start, o.loop_len, o.cell_len) = (0, 0, len, len);
            (o.transpose, o.velocity, o.quantize, o.speed, o.reverse) = (0, 0, 0, 0, false);
        }
    }
}

/// Rende il suono di una cella (una durata della cella) con lo strumento e gli effetti della traccia.
pub(crate) fn render_cell(app: &mut SonoraApp, scene: usize, track: u64) -> Option<engine::AudioData> {
    let mut c = cell(&app.project, scene, track)?.clone();
    c.opts.mute = false;
    let per = cell_period(&c);
    let mut r = cell_play_region(&c, c.opts.start)?;
    r.start = 0;
    let mut tmp = app.project.clone();
    for t in tmp.tracks.iter_mut() {
        t.regions.clear();
    }
    tmp.track_mut(track)?.regions = vec![r];
    let o = engine::render::RenderOpts { tracks: vec![track], start: 0, end: per, tail: false, bypass_fx: false, vol_pan: false, multi_out: false, with_sends: false, regions: Vec::new(), master: false };
    let saved = std::mem::replace(&mut app.project, tmp);
    let sr = app.audio.sample_rate;
    let data = app.render_opts_sr(&o, sr);
    app.project = saved;
    Some(data)
}

/// Esporta come file audio: il suono della cella in un file WAV scelto dall'utente.
fn export_cell_audio(app: &mut SonoraApp, scene: usize, track: u64) {
    let name = cell_content(&app.project, scene, track).map(|r| r.name.clone()).unwrap_or_default();
    let Some(path) = crate::ctlsurf::file_dialog().set_file_name(format!("{name}.wav")).add_filter("WAVE", &["wav"]).save_file() else { return };
    let Some(data) = render_cell(app, scene, track) else { return };
    app.status = match engine::audiofile::write_wav_f32(&path, &data) {
        Ok(()) => engine::tf!("Cella esportata: {}", "Cell exported: {}", path.display()),
        Err(e) => e,
    };
}

/// Estrai cella registrazione: le riprese della cella vanno nelle scene successive (esistenti o
/// nuove, inserite subito dopo), una per scena; nella cella resta la ripresa attiva.
pub fn unpack_takes(app: &mut SonoraApp, new_scenes: bool) {
    let Some((scene, track)) = app.ll_selected_cell else { return };
    let Some(takes) = cell(&app.project, scene, track).map(|c| c.takes.clone()).filter(|t| !t.is_empty()) else {
        app.status = tx("La cella non contiene riprese", "The cell has no takes").into();
        return;
    };
    let base = cell(&app.project, scene, track).cloned().unwrap();
    for (k, mut tk) in takes.into_iter().enumerate() {
        let s = scene + 1 + k;
        if new_scenes {
            insert_empty_scene(app, s);
        }
        while app.project.live_grid.scenes.len() <= s {
            let n = app.project.live_grid.scenes.len() + 1;
            app.project.live_grid.scenes.push(LiveScene::new(n.to_string()));
        }
        tk.id = app.project.alloc_id();
        let mut c = base.clone();
        c.takes.clear();
        c.content = Some(Box::new(tk));
        app.project.live_grid.scenes[s].cells.insert(track, c);
    }
    if let Some(c) = app.project.live_grid.scenes[scene].cells.get_mut(&track) {
        c.takes.clear();
    }
}

pub(crate) fn delete_cell(app: &mut SonoraApp, scene: usize, track: u64) {
    if app.ll_play.get(&track).is_some_and(|l| l.scene == scene) {
        stop_track(app, track);
    }
    if let Some(s) = app.project.live_grid.scenes.get_mut(scene) {
        s.cells.remove(&track);
    }
    if app.ll_selected_cell == Some((scene, track)) {
        app.selected_region = None;
    }
}

/// Funzioni ▸ Crea cella … sulla cella selezionata.
pub fn create_selected(app: &mut SonoraApp, ct: CellType) {
    let Some((scene, track)) = app.ll_selected_cell else {
        app.status = tx("Seleziona una cella vuota", "Select an empty cell").into();
        return;
    };
    if cell_content(&app.project, scene, track).is_some() {
        return;
    }
    let c = new_content(app, track, &ct);
    set_cell(app, scene, track, ct, c);
    select_cell(app, scene, track);
}

/// Sezione "Cella" dell'inspector (K.2).
/// Inspector «Cella: Valori di default audio/MIDI» (griglia attiva, nessuna cella selezionata,
/// manuale «Set recording defaults for cells by type»): lunghezza della cella, Registrazione,
/// Lunghezza registrazione, Alla fine della registrazione e, per il MIDI, Quantizza.
pub fn defaults_inspector(app: &mut SonoraApp, ui: &mut Ui, audio: bool) {
    let tpb = app.project.ticks_per_bar();
    let res = app.ll.res;
    let dim = |s: &str| RichText::new(s.to_string()).size(11.0).color(theme::TEXT_DIM);
    let d = if audio { &mut app.project.live_grid.audio_defaults } else { &mut app.project.live_grid.midi_defaults };
    egui::Grid::new("ll_defaults").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(dim(tx("Lunghezza cella:", "Cell Length:")));
        let mut cur = if d.cell_len == 0 { tpb * 4 } else { d.cell_len };
        if bbdt(ui, &mut cur, false, res, tpb, PPQ / 4) {
            d.cell_len = cur;
        }
        ui.end_row();
        let combo = |ui: &mut Ui, id: &str, v: &mut u8, labels: &[&str]| {
            egui::ComboBox::from_id_salt(id).selected_text(labels[*v as usize % labels.len()]).show_ui(ui, |ui| {
                for (k, l) in labels.iter().enumerate() {
                    crate::theme::sel_value(ui, v, k as u8, *l);
                }
            });
        };
        ui.label(dim(tx("Registrazione:", "Recording:")));
        combo(ui, "ll_d_rm", &mut d.rec_mode, &rec_mode_labels());
        if audio && d.rec_mode == 1 {
            // Unisci è solo per gli strumenti software (manuale).
            d.rec_mode = 0;
        }
        ui.end_row();
        ui.label(dim(tx("Lunghezza registrazione:", "Rec-Length:")));
        combo(ui, "ll_d_rl", &mut d.rec_len_mode, &rec_len_labels());
        ui.end_row();
        ui.label(dim(tx("Alla fine della registrazione:", "At Rec-End:")));
        combo(ui, "ll_d_ae", &mut d.at_rec_end, &rec_end_labels());
        ui.end_row();
        if !audio {
            ui.label(dim(tx("Quantizza:", "Quantize:")));
            let cur = cell_q_values().iter().find(|q| q.0 == d.quantize).map(|q| q.1).unwrap_or("");
            egui::ComboBox::from_id_salt("ll_d_q").selected_text(cur).show_ui(ui, |ui| {
                for (v, l) in cell_q_values() {
                    crate::theme::sel_value(ui, &mut d.quantize, v, l);
                }
            });
            ui.end_row();
        }
    });
}

pub fn inspector(app: &mut SonoraApp, ui: &mut Ui) {
    let Some((scene, track)) = app.ll_selected_cell else { return };
    let view = LLViewOpts { res: app.ll.res, start_offset: app.ll.start_offset, len_as_pos: app.ll.len_as_pos };
    let tpb = app.project.ticks_per_bar();
    let Some(c) = app.project.live_grid.scenes.get_mut(scene).and_then(|s| s.cells.get_mut(&track)) else { return };
    let name = c.content.as_ref().map(|r| r.name.clone()).unwrap_or_default();
    let len = c.content.as_ref().map(|r| r.length).unwrap_or(tpb * 4);
    let dim = |s: &str| RichText::new(s.to_string()).size(11.0).color(theme::TEXT_DIM);
    // Corpo della sezione «Cella:» dell'Inspector (intestazione disegnata da `inspector::top_sections`).
    let _ = &name;
    ui.scope(|ui| {
        egui::Grid::new("ll_cell_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label(dim(tx("Modalità attivazione:", "Trigger Mode:")));
            let labels = trigger_labels();
            egui::ComboBox::from_id_salt("ll_trig").selected_text(labels[c.opts.trigger as usize % 3]).show_ui(ui, |ui| {
                for (k, l) in labels.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut c.opts.trigger, k as u8, *l);
                }
            });
            ui.end_row();
            ui.label(dim(tx("Riproduci da:", "Play From:")));
            let pf = [tx("Inizio", "Start"), tx("Posizione di interruzione", "Stop Position"), tx("Posizione della cella in riproduzione", "Playing Cell Position"), tx("Posizione della testina", "Playhead Position")];
            egui::ComboBox::from_id_salt("ll_pf").selected_text(pf[c.opts.play_from as usize % 4]).show_ui(ui, |ui| {
                for (k, l) in pf.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut c.opts.play_from, k as u8, *l);
                }
            });
            ui.end_row();
            ui.label(dim(tx("Inizio quantizzazione:", "Quantize Start:")));
            let ql = if c.opts.q_start == 255 { tx("Globale", "Global") } else { quant_label(c.opts.q_start) };
            crate::theme::menu_btn(ui, ql, |ui| {
                if let Some(v) = quant_choice(ui, c.opts.q_start, true) {
                    c.opts.q_start = v;
                    ui.close();
                }
            });
            ui.end_row();
            ui.label(dim(tx("Q inizio loop:", "Q Loop Start:")));
            let qls = [tx("Non attivo", "Off"), tx("Attivo", "On"), tx("Attivo, mantieni inizio", "On, Preserve Start")];
            egui::ComboBox::from_id_salt("ll_qls").selected_text(qls[c.opts.q_loop_start as usize % 3]).show_ui(ui, |ui| {
                for (k, l) in qls.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut c.opts.q_loop_start, k as u8, *l);
                }
            });
            ui.end_row();
            // Posizioni e durate nella risoluzione scelta (Vista ▸ Risoluzione posizione e lunghezza);
            // le posizioni iniziali come scarto (da 0) o come posizione (da 1); le durate come
            // lunghezza o come posizione di fine (Vista ▸ Mostra lunghezza come posizione).
            let (res, offs, lpos) = (view.res, view.start_offset, view.len_as_pos);
            ui.label(dim(tx("Inizio:", "Start:")));
            bbdt(ui, &mut c.opts.start, !offs, res, tpb, 0);
            ui.end_row();
            ui.label(dim(tx("Inizio loop:", "Loop Start:")));
            bbdt(ui, &mut c.opts.loop_start, !offs, res, tpb, 0);
            ui.end_row();
            for (k, label, pos_label) in [(0, tx("Lunghezza loop:", "Loop Length:"), tx("Fine loop:", "Loop End:")), (1, tx("Lunghezza cella:", "Cell Length:"), tx("Fine cella:", "Cell End:"))] {
                ui.label(dim(if lpos { pos_label } else { label }));
                let base = if k == 0 { c.opts.loop_start } else { 0 };
                let v = if k == 0 { &mut c.opts.loop_len } else { &mut c.opts.cell_len };
                let mut cur = if *v == 0 { if k == 0 { len.saturating_sub(base) } else { len } } else { *v };
                if lpos {
                    // Fine come posizione: Inizio loop + Lunghezza loop (o la Lunghezza cella).
                    let mut end = base + cur;
                    if bbdt(ui, &mut end, true, res, tpb, base + PPQ / 4) {
                        *v = end.saturating_sub(base).max(PPQ / 4);
                    }
                } else if bbdt(ui, &mut cur, false, res, tpb, PPQ / 4) {
                    *v = cur;
                }
                ui.end_row();
            }
            ui.label(dim(tx("Muto:", "Mute:")));
            crate::theme::check_box(ui, &mut c.opts.mute, "");
            ui.end_row();
            ui.label(dim(tx("Loop:", "Loop:")));
            crate::theme::check_box(ui, &mut c.opts.looped, "");
            ui.end_row();
            if c.content.as_ref().is_none_or(|r| r.audio.is_none()) {
                ui.label(dim(tx("Scarto velocity:", "Velocity Offset:")));
                ui.add(egui::DragValue::new(&mut c.opts.velocity).range(-99..=99));
                ui.end_row();
                ui.label(dim(tx("Trasponi:", "Transpose:")));
                ui.add(egui::DragValue::new(&mut c.opts.transpose).range(-96..=96));
                ui.end_row();
                ui.label(dim(tx("Quantizza:", "Quantize:")));
                let qs: [(u64, &str); 6] = [(0, tx("Non attivo", "Off")), (PPQ, tx("Nota da 1/4", "1/4 Note")), (PPQ / 2, tx("Nota da 1/8", "1/8 Note")), (PPQ / 4, tx("Nota da 1/16", "1/16 Note")), (PPQ / 8, tx("Nota da 1/32", "1/32 Note")), (PPQ / 3, tx("Terzina da 1/8 (1/12)", "1/8 Triplet (1/12)"))];
                let cur = qs.iter().find(|q| q.0 == c.opts.quantize).map(|q| q.1).unwrap_or("");
                egui::ComboBox::from_id_salt("ll_q").selected_text(cur).show_ui(ui, |ui| {
                    for (v, l) in qs {
                        crate::theme::sel_value(ui, &mut c.opts.quantize, v, l);
                    }
                });
                ui.end_row();
            }
        });
        ui.add_space(4.0);
        ui.label(RichText::new(tx("Registrazione:", "Recording:")).size(11.0).strong());
        egui::Grid::new("ll_cell_rec").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            let combo = |ui: &mut Ui, id: &str, v: &mut u8, labels: &[&str]| {
                egui::ComboBox::from_id_salt(id).selected_text(labels[*v as usize % labels.len()]).show_ui(ui, |ui| {
                    for (k, l) in labels.iter().enumerate() {
                        crate::theme::sel_value(ui, v, k as u8, *l);
                    }
                });
            };
            ui.label(dim(tx("Registrazione:", "Recording:")));
            combo(ui, "ll_rm", &mut c.opts.rec_mode, &rec_mode_labels());
            ui.end_row();
            ui.label(dim(tx("Lunghezza registrazione:", "Rec-Length:")));
            combo(ui, "ll_rl", &mut c.opts.rec_len_mode, &rec_len_labels());
            ui.end_row();
            ui.label(dim(tx("Alla fine della registrazione:", "At Rec-End:")));
            combo(ui, "ll_ae", &mut c.opts.at_rec_end, &rec_end_labels());
            ui.end_row();
            if !c.takes.is_empty() {
                // Riprese: scegliendone una diventa il contenuto della cella.
                ui.label(dim(tx("Ripresa:", "Take:")));
                let n = c.takes.len();
                egui::ComboBox::from_id_salt("ll_take").selected_text(engine::tf!("Ripresa {}", "Take {}", n + 1)).show_ui(ui, |ui| {
                    for k in 0..n {
                        if crate::theme::sel_label(ui, false, engine::tf!("Ripresa {}", "Take {}", k + 1)).clicked() {
                            if let Some(cur) = c.content.take() {
                                let mut t = c.takes.remove(k);
                                t.id = cur.id;
                                c.takes.push(*cur);
                                c.content = Some(Box::new(t));
                            }
                        }
                    }
                });
                ui.end_row();
            }
        });
    });
}

struct LLViewOpts {
    res: u8,
    start_offset: bool,
    len_as_pos: bool,
}

/// Campi misure · battiti · divisioni (1/16) · tick secondo la risoluzione (0…3). `one` = posizione
/// (si conta da 1), altrimenti durata o scarto (da 0). Ritorna true se il valore cambia.
fn bbdt(ui: &mut Ui, v: &mut u64, one: bool, res: u8, tpb: u64, min: u64) -> bool {
    let beat = PPQ;
    let div = PPQ / 4;
    let o = one as i64;
    let mut f = [(*v / tpb) as i64 + o, ((*v % tpb) / beat) as i64 + o, ((*v % beat) / div) as i64 + o, (*v % div) as i64 + o];
    let maxs = [9999, (tpb / beat) as i64 - 1 + o, 3 + o, div as i64 - 1 + o];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for k in 0..=res.min(3) as usize {
            ui.add(egui::DragValue::new(&mut f[k]).range(o..=maxs[k]).speed(0.1));
        }
    });
    let nv = (f[0] - o) as u64 * tpb + (f[1] - o) as u64 * beat + (f[2] - o) as u64 * div + (f[3] - o) as u64;
    // Le parti nascoste dalla risoluzione restano nei campi non mostrati.
    let nv = nv.max(min);
    if nv != *v {
        *v = nv;
        true
    } else {
        false
    }
}

/// Elimina una scena dalla griglia.
pub fn delete_scene(app: &mut SonoraApp, scene: usize) {
    if scene < app.project.live_grid.scenes.len() {
        for l in app.ll_play.values_mut() {
            if l.next.is_some_and(|(n, _)| n == scene) {
                l.next = None;
                l.stop = None;
            }
        }
        remap_scenes(app, |x| if x == scene { None } else if x > scene { Some(x - 1) } else { Some(x) });
        app.project.live_grid.scenes.remove(scene);
        if app.ll_selected_scene >= app.project.live_grid.scenes.len() && app.ll_selected_scene > 0 {
            app.ll_selected_scene -= 1;
        }
        app.ll_selected_cell = None;
    }
}

fn duplicate_scene(app: &mut SonoraApp, scene: usize) {
    let Some(mut s) = app.project.live_grid.scenes.get(scene).cloned() else { return };
    for c in s.cells.values_mut() {
        if let Some(r) = c.content.as_mut() {
            r.id = app.project.alloc_id();
        }
    }
    s.name = engine::tf!("{} copia", "{} copy", s.name);
    app.project.live_grid.scenes.insert(scene + 1, s);
    remap_scenes(app, |x| Some(if x > scene { x + 1 } else { x }));
}

/// Le celle create con le versioni precedenti puntavano a una regione dell'area tracce:
/// ne prendono una copia come contenuto proprio.
pub fn migrate(app: &mut SonoraApp) {
    // Opzioni dei file precedenti: Unisci → Modalità Unisci, lunghezza fissa → Lunghezza cella,
    // Riattiva momentaneo → Momentaneo (Logic ha tre modalità di attivazione).
    // Trasduttore smart salvato come valore di quantizzazione (15) dalle versioni precedenti: ora è
    // una spunta a parte.
    if app.project.live_grid.quantize == 15 {
        app.project.live_grid.quantize = 0;
        app.project.live_grid.smart_pickup = true;
    }
    for sc in app.project.live_grid.scenes.iter_mut() {
        sc.trigger = sc.trigger.min(2);
        if sc.quantize == 15 {
            sc.quantize = 255;
        }
        for c in sc.cells.values_mut() {
            let o = &mut c.opts;
            if o.q_start == 15 {
                o.q_start = 255;
            }
            if o.rec_merge {
                o.rec_mode = 1;
                o.rec_merge = false;
            }
            if o.rec_len > 0 {
                o.rec_len_mode = 2;
                if o.cell_len == 0 {
                    o.cell_len = o.rec_len as u64 * PPQ * 4;
                }
                o.rec_len = 0;
            }
            o.trigger = o.trigger.min(2);
        }
    }
    let mut fix: Vec<(usize, u64, u64)> = Vec::new();
    for (s, sc) in app.project.live_grid.scenes.iter().enumerate() {
        for (t, c) in &sc.cells {
            if c.content.is_none() {
                if let Some(rid) = c.region_id {
                    fix.push((s, *t, rid));
                }
            }
        }
    }
    for (s, t, rid) in fix {
        if let Some(r) = app.project.region_by_id(rid).cloned() {
            let c = region_as_cell(app, &r);
            if let Some(cell) = app.project.live_grid.scenes[s].cells.get_mut(&t) {
                cell.content = Some(Box::new(c));
                cell.region_id = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Geometria dell'AX (liveloops_griglia_1440x900_IT): griglia affiancata 412 + divisore 27,
    /// celle 65×62 ogni 68 (scena 8 a x 1039), area da 679 pt con 8 scene, cella al centro del
    /// pulsante principale 30×30.
    #[test]
    fn geometria_griglia_come_logic() {
        let mut app = crate::menumodel::parity::base_app();
        app.show_live_loops = true;
        ensure_scenes(&mut app);
        assert_eq!(side_width(&app, 900.0), 439.0);
        assert_eq!(content_w(&app), 679.0);
        let row = Rect::from_min_size(pos2(562.0, 162.0), vec2(439.0, 65.0));
        let c1 = cell_rect(row, 0, cell_w(&app), 0.0);
        assert_eq!((c1.min.x, c1.min.y, c1.width(), c1.height()), (563.0, 163.0, 65.0, 62.0));
        assert_eq!(cell_rect(row, 7, cell_w(&app), 0.0).min.x, 1039.0);
        assert!((cell_icon_r(c1) + 3.0 - 15.0).abs() < 0.5);
        app.ll_full_width = true;
        assert_eq!(side_width(&app, 878.0), 878.0);
        // Zoom griglia: celle larghe il doppio e ritorno.
        toggle_grid_zoom(&mut app);
        assert_eq!(cell_w(&app), 136.0);
        toggle_grid_zoom(&mut app);
        assert_eq!(cell_w(&app), 68.0);
    }

    #[test]
    fn prossima_battuta() {
        let p = Project::default();
        let bar = p.ticks_per_bar();
        assert_eq!(next_bar(&p, 0), 0);
        assert_eq!(next_bar(&p, 1), bar);
        assert_eq!(next_bar(&p, bar), bar);
    }

    /// Lunghezza cella più lunga del loop: il loop si ripete fino alla fine della cella.
    #[test]
    fn giro_della_cella() {
        let bar = Project::default().ticks_per_bar();
        let mut r = Region::new(1, "c", 0, bar, Vec::new());
        r.notes.push(engine::Note { pitch: 60, velocity: 100, start: 0, length: PPQ, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
        let mut c = LiveCell { cell_type: CellType::Midi, region_id: None, queued: false, playing: false, recording: false, content: Some(Box::new(r)), opts: Default::default(), takes: Vec::new() };
        c.opts.cell_len = bar * 4;
        c.opts.transpose = 2;
        let g = cell_play_region(&c, c.opts.start).unwrap();
        assert_eq!(g.length, bar * 4);
        assert_eq!(g.notes.len(), 4);
        assert!(g.notes.iter().all(|n| n.pitch == 62));
        c.opts.mute = true;
        assert!(cell_play_region(&c, 0).is_none());
    }

    /// Riproduzione ▸ Velocità e Inverti: durate dimezzate con ×2, note specchiate con Inverti.
    #[test]
    fn velocita_e_inverti() {
        let bar = Project::default().ticks_per_bar();
        let mut r = Region::new(1, "c", 0, bar, Vec::new());
        r.notes.push(engine::Note { pitch: 60, velocity: 100, start: 0, length: PPQ, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
        let mut c = LiveCell { cell_type: CellType::Midi, region_id: None, queued: false, playing: false, recording: false, content: Some(Box::new(r)), opts: Default::default(), takes: Vec::new() };
        c.opts.speed = 1;
        assert_eq!(cell_period(&c), bar / 2);
        let g = cell_play_region(&c, 0).unwrap();
        assert_eq!(g.length, bar / 2);
        assert_eq!(g.notes[0].length, PPQ / 2);
        c.opts.speed = -1;
        assert_eq!(cell_period(&c), bar * 2);
        c.opts.speed = 0;
        c.opts.reverse = true;
        let g = cell_play_region(&c, 0).unwrap();
        assert_eq!(g.notes[0].start, bar - PPQ);
        // L'audio (Flex) ignora Velocità.
        let mut a = c.clone();
        a.content.as_mut().unwrap().audio = Some(Default::default());
        a.opts.speed = 2;
        assert_eq!(cell_period(&a), bar);
    }

    #[test]
    fn modalita_attivazione_e_comandi() {
        assert_eq!(trigger_modes().map(|x| x.0), [0, 2, 1]);
        assert_eq!(CMDS.len(), 22);
        assert_eq!(LiveScene::new("x").trigger, 1);
        // Ogni comando del catalogo collegato esiste.
        for r in crate::kcatalog::rows() {
            if let Some(crate::keys::Action::LiveLoops(n)) = r.action {
                assert!((n as usize) < CMDS.len());
            }
        }
    }

    /// Inizio prima dell'Inizio loop: un primo passaggio da Inizio, poi solo il loop ripetuto.
    #[test]
    fn primo_passaggio_e_loop() {
        let bar = Project::default().ticks_per_bar();
        let mut r = Region::new(1, "c", 0, bar * 2, Vec::new());
        for b in 0..2 {
            r.notes.push(engine::Note { pitch: 60 + b as u8, velocity: 100, start: b * bar, length: PPQ, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
        }
        let mut c = LiveCell { cell_type: CellType::Midi, region_id: None, queued: false, playing: false, recording: false, content: Some(Box::new(r)), opts: Default::default(), takes: Vec::new() };
        c.opts.loop_start = bar;
        let regs = segment_regions(&c, 0, 0, Some(bar * 5), 0);
        assert_eq!(regs.len(), 2);
        assert_eq!(regs[0].notes.len(), 2);
        assert_eq!(regs[1].start, bar * 2);
        assert_eq!(regs[1].length, bar);
        assert!(regs[1].looped && regs[1].loop_len == bar * 3);
        assert!(regs[1].notes.iter().all(|n| n.pitch == 61));
        // Posizione nel contenuto dopo 3 battute: di nuovo all'inizio del loop.
        assert_eq!(content_pos(&c, 0, bar * 3), bar);
        // Partenza da metà (Posizione di interruzione): niente Inizio, il loop continua.
        let regs = segment_regions(&c, 0, bar + PPQ, None, bar * 8);
        assert_eq!(regs[0].length, bar - PPQ);
    }
}

/// Tasti della griglia: Invio avvia le celle selezionate, Ctrl+Fine inserisce la scena alla testina,
/// E apre l'editor della cella.
pub fn keys(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_live_loops || ctx.egui_wants_keyboard_input() {
        return;
    }
    // Editor della cella: ⇧⌘. / ⇧⌘, spostano il loop della cella della sua lunghezza.
    if let Some((s, t)) = crate::llops::editor_cell(app) {
        let (f, b) = ctx.input_mut(|i| (i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Period), i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Comma)));
        if f || b {
            crate::llops::move_cell_loop(app, s, t, f);
        }
    }
    // Griglia attiva: ↑/↓ (Maiusc estende), Backspace elimina, Ctrl+Alt+Invio attiva la scena in
    // evidenza, Ctrl+Maiusc+Invio riattiva (⌃⌘↩ di Logic).
    if grid_focus(app) && app.ll.renaming.is_none() {
        let (up, down, shift, plain, bs, focus_scene, re) = ctx.input(|i| {
            let m = i.modifiers;
            (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown), m.shift, !m.alt && !m.command, i.key_pressed(egui::Key::Backspace) && m.is_none(), m.command && m.alt && !m.shift && i.key_pressed(egui::Key::Enter), m.command && m.shift && !m.alt && i.key_pressed(egui::Key::Enter))
        });
        if plain && (up || down) {
            run_cmd(app, if shift { if up { 9 } else { 10 } } else if up { 8 } else { 7 });
        }
        if bs {
            let cells = selected_full(app);
            delete_cells(app, &cells);
        }
        if focus_scene {
            run_cmd(app, 2);
        }
        if re {
            run_cmd(app, 3);
            return;
        }
        if focus_scene {
            return;
        }
    }
    let (enter, alt_enter, ins, e) = ctx.input(|i| {
        (
            !i.modifiers.alt && !i.modifiers.command && i.key_pressed(egui::Key::Enter),
            i.modifiers.alt && i.key_pressed(egui::Key::Enter),
            i.modifiers.command && i.key_pressed(egui::Key::End),
            !i.modifiers.any() && i.key_pressed(egui::Key::E),
        )
    });
    // Invio (Attiva Live Loops): avvia le celle in coda, altrimenti avvia/ferma le celle
    // selezionate; con una scena selezionata e nessuna cella la avvia.
    if enter {
        if !app.ll_queue.is_empty() {
            start_queued(app);
        } else if app.ll_scene_focus {
            let s = app.ll_selected_scene;
            trigger_scene(app, s);
        } else if !app.ll_multi.is_empty() {
            trigger_selected(app);
        }
    }
    // Alt+Invio: mette in coda le celle (o la scena) selezionate; di nuovo, svuota la coda.
    if alt_enter {
        if !app.ll_queue.is_empty() {
            // Di nuovo: toglie dalla coda tutte le celle (manuale «Queue cells and scenes»).
            for (s, t) in app.ll_queue.clone() {
                dequeue(app, s, t);
            }
        } else if app.ll_scene_focus {
            let s = app.ll_selected_scene;
            queue_scene(app, s);
        } else {
            for (s, t) in app.ll_multi.clone() {
                queue_cell(app, s, t);
            }
        }
    }
    if ins {
        insert_scene_at_playhead(app);
    }
    if e && app.ll_selected_cell.is_some() {
        app.bottom = if app.bottom.is_some() { None } else { Some(crate::app::BottomTab::PianoRoll) };
    }
    // Scene: frecce sinistra/destra (Maiusc estende la selezione), Canc elimina.
    let n = app.project.live_grid.scenes.len();
    if n == 0 {
        return;
    }
    let (left, right, shift, alt, del, esc) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight), i.modifiers.shift, i.modifiers.alt, i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace), i.key_pressed(egui::Key::Escape)));
    if esc {
        app.ll_scene_focus = false;
    }
    if (left || right) && (app.ll_scene_focus || (alt && app.ll_full_width)) {
        let cur = app.ll_selected_scene.min(n - 1);
        let to = if left { cur.saturating_sub(1) } else { (cur + 1).min(n - 1) };
        if shift {
            if !app.ll_scene_multi.contains(&cur) {
                app.ll_scene_multi.push(cur);
            }
            if !app.ll_scene_multi.contains(&to) {
                app.ll_scene_multi.push(to);
            }
        } else if !app.ll_scene_multi.contains(&to) {
            app.ll_scene_multi.clear();
        }
        app.ll_selected_scene = to;
        app.ll_scene_focus = true;
    }
    if del && app.ll_scene_focus {
        let s = app.ll_selected_scene;
        let v = selected_scenes(app, s);
        delete_scenes(app, v);
        app.ll_scene_multi.clear();
    }
}

// ------------------------------------------------------------------ menu Vista e comandi da tastiera

/// Voci Live Loops del menu Vista dell'area Tracce (manuale: «Change Live Loops view settings»).
pub fn view_items(app: &mut SonoraApp, ui: &mut Ui) {
    let kc = |a: u8| app.keys.text(crate::keys::Action::LiveLoops(a));
    let _ = kc;
    if mi(ui, app.ll.square, tx("Tenta di mantenere le celle quadrate durante lo zoom", "Try to Keep Cells Square While Zooming"), "") {
        app.ll.square = !app.ll.square;
        if app.ll.square {
            app.ll.hzoom = false;
        }
    }
    if mi(ui, app.ll.start_offset, tx("Mostra posizioni iniziali come scarto", "Show Start Positions as Offset"), "") {
        app.ll.start_offset = !app.ll.start_offset;
    }
    if mi(ui, app.ll.len_as_pos, tx("Mostra lunghezza come posizione", "Show Length as Position"), "") {
        app.ll.len_as_pos = !app.ll.len_as_pos;
    }
    crate::theme::menu_btn(ui, tx("Risoluzione posizione e lunghezza", "Position and Length Resolution"), |ui| {
        for (k, l) in [tx("Solo misure", "Bars Only"), tx("Misure e battiti", "Bars and Beats"), tx("Misure, battiti e divisioni", "Bars, Beats, and Division"), tx("Misure, battiti, divisioni e tick", "Bars, Beats, Division, and Ticks")].iter().enumerate() {
            if mi(ui, app.ll.res == k as u8, l, "") {
                app.ll.res = k as u8;
            }
        }
    });
}

/// Comandi della griglia Live Loops del catalogo (gruppo «Griglia Live Loops» e collegati).
pub const CMDS: [(&str, &str); 22] = [
    ("Metti in coda riproduzione cella/scena", "Queue Cell/Scene Playback"),
    ("Attiva celle o scena", "Trigger Cells or Scene"),
    ("Attiva scena in evidenza", "Trigger Focused Scene"),
    ("Attiva di nuovo le celle selezionate o la scena in evidenza", "Retrigger Selected Cells or Focused Scene"),
    ("Inserisci scena vuota", "Insert Empty Scene"),
    ("Copia celle in riproduzione qui", "Copy Playing Cells Here"),
    ("Seleziona celle in riproduzione", "Select Playing Cells"),
    ("Seleziona cella inferiore successiva o traccia successiva", "Select Next Lower Cell, or Next Track"),
    ("Seleziona cella superiore successiva o traccia precedente", "Select Next Upper Cell, or Previous Track"),
    ("Estendi cella o selezione della traccia verso l’alto", "Extend Cell, or Track Selection Up"),
    ("Estendi cella o selezione della traccia verso il basso", "Extend Cell, or Track Selection Down"),
    ("Seleziona scena precedente", "Select Previous Scene"),
    ("Seleziona scena successiva", "Select Next Scene"),
    ("Attiva/ disattiva “Abilita registrazione esecuzioni”", "Enable Performance Recording On/Off"),
    ("Estrai cella registrazione in scene esistenti", "Unpack Take Cell to Existing Scenes"),
    ("Estrai cella registrazione in nuove scene", "Unpack Take Cell to New Scenes"),
    ("Attiva/disattiva zoom orizzontale griglia", "Toggle Grid Horizontal Zoom"),
    ("Seleziona tutte le celle della stessa scena", "Select All Cells of Same Scene"),
    ("Registra nella cella", "Record Into Cell"),
    ("Mostra solo la griglia Live Loops", "Show Live Loops Grid only"),
    ("Mostra entrambe le viste, Live Loops e Tracce", "Show Both, Live Loops Grid and Tracks View"),
    ("Copia in scena Live Loops", "Copy to Live Loops Scene"),
];

pub fn cmd_label(n: u8) -> &'static str {
    CMDS.get(n as usize).map(|c| tx(c.0, c.1)).unwrap_or("Live Loops")
}

/// La griglia ha il fuoco: celle selezionate (e nessuna regione dell'area Tracce selezionata).
pub fn grid_focus(app: &SonoraApp) -> bool {
    app.show_live_loops && !app.ll_scene_focus && !app.ll_multi.is_empty() && app.selected_region.is_none_or(|(_, r)| app.project.cell_region(r).is_some())
}

/// Cella di riferimento della selezione (la prima selezionata).
fn anchor(app: &SonoraApp) -> Option<(usize, u64)> {
    app.ll_selected_cell.filter(|c| app.ll_multi.contains(c)).or_else(|| app.ll_multi.first().copied())
}

/// Comandi globali che, con la griglia attiva, agiscono sulle celle (come in Logic).
pub fn grid_action(app: &mut SonoraApp, a: crate::keys::Action) -> bool {
    use crate::keys::Action as A;
    if !grid_focus(app) {
        return false;
    }
    match a {
        A::SelectMuted => {
            crate::llops::select_muted(app);
            return true;
        }
        A::SelectEmptyRegions => {
            crate::llops::select_empty(app);
            return true;
        }
        _ => {}
    }
    let Some((s, t)) = anchor(app) else { return false };
    let cells = selected_full(app);
    match a {
        A::Cut => {
            copy_cells(app, &cells);
            delete_cells(app, &cells);
        }
        A::Copy => copy_cells(app, &cells),
        A::Paste => paste_cells(app, s, t),
        A::Delete => delete_cells(app, &cells),
        A::Duplicate => repeat_cells(app, &cells),
        A::SelectAll => select_cells(app, 0, s, t),
        A::SelectAllFollowing => select_cells(app, 1, s, t),
        A::SelectAllFollowingSameTrack => select_cells(app, 2, s, t),
        A::SelectSameColored => select_cells(app, 5, s, t),
        A::InvertSelection => select_cells(app, 6, s, t),
        A::DeselectAll => select_cells(app, 7, s, t),
        A::MuteRegion => {
            let m = cell(&app.project, s, t).is_some_and(|c| c.opts.mute);
            each_cell(app, &cells, |c| c.opts.mute = !m);
            if !m {
                for (cs, ct) in &cells {
                    if app.ll_play.get(ct).is_some_and(|lp| lp.scene == *cs) {
                        stop_track(app, *ct);
                    }
                }
            }
        }
        A::LoopRegion => {
            let l = cell(&app.project, s, t).is_some_and(|c| c.opts.looped);
            each_cell(app, &cells, |c| c.opts.looped = !l);
        }
        A::ReverseToggle => {
            let r = cell(&app.project, s, t).is_some_and(|c| c.opts.reverse);
            let midi: Vec<(usize, u64)> = cells.iter().copied().filter(|(cs, ct)| cell_content(&app.project, *cs, *ct).is_some_and(|x| x.audio.is_none())).collect();
            each_cell(app, &midi, |c| c.opts.reverse = !r);
        }
        A::BounceInPlace => bounce_cells(app, &cells),
        A::Join => join_fill(app, &cells),
        A::RenameRegion => start_rename(app, s, t),
        A::NameRegionsByTrack => name_by_track(app, &cells),
        A::ColorByTrack => color_by_track(app, &cells),
        A::AddToLoopLibrary => {
            select_cell(app, s, t);
            app.add_to_loop_library_dialog();
        }
        A::NormalizeRegionGain => crate::llops::open_normalize_cells(app),
        _ => return false,
    }
    true
}

/// Sposta la selezione di una riga (↑/↓), con Maiusc la estende.
fn move_cell_sel(app: &mut SonoraApp, down: bool, extend: bool) {
    let rows = grid_tracks(app);
    let Some((s, t)) = anchor(app).or(app.ll_selected_cell) else { return };
    let Some(r) = rows.iter().position(|x| x.0 == t) else { return };
    let nr = if down { (r + 1).min(rows.len().saturating_sub(1)) } else { r.saturating_sub(1) };
    let nt = rows[nr].0;
    if extend {
        if !app.ll_multi.contains(&(s, nt)) {
            app.ll_multi.push((s, nt));
        }
    } else {
        app.ll_multi = vec![(s, nt)];
    }
    app.ll_selected_cell = Some((s, nt));
    app.selected_track = Some(nt);
    if cell_content(&app.project, s, nt).is_some() {
        let multi = app.ll_multi.clone();
        select_cell(app, s, nt);
        app.ll_multi = multi;
    } else if app.selected_region.is_some_and(|(_, r)| app.project.cell_region(r).is_some()) {
        app.selected_region = None;
    }
}

fn scene_step(app: &mut SonoraApp, right: bool) {
    let n = app.project.live_grid.scenes.len();
    if n == 0 {
        return;
    }
    let cur = app.ll_selected_scene.min(n - 1);
    app.ll_selected_scene = if right { (cur + 1).min(n - 1) } else { cur.saturating_sub(1) };
    app.ll_scene_multi.clear();
    app.ll_scene_focus = true;
}

/// Esegue un comando della griglia (Action::LiveLoops).
pub fn run_cmd(app: &mut SonoraApp, n: u8) {
    match n {
        0 => {
            if app.ll_scene_focus {
                let s = app.ll_selected_scene;
                queue_scene(app, s);
            } else {
                for (s, t) in app.ll_multi.clone() {
                    queue_cell(app, s, t);
                }
            }
        }
        1 => {
            if !app.ll_queue.is_empty() {
                start_queued(app);
            } else if !app.ll_scene_focus && !app.ll_multi.is_empty() {
                trigger_selected(app);
            } else {
                let s = app.ll_selected_scene;
                trigger_scene(app, s);
            }
        }
        2 => {
            let s = app.ll_selected_scene;
            trigger_scene(app, s);
        }
        3 => {
            // Riattiva: le celle (o la scena) ripartono dall'inizio al prossimo punto di quantizzazione.
            let cells: Vec<(usize, u64)> = if !app.ll_scene_focus && !app.ll_multi.is_empty() {
                app.ll_multi.clone()
            } else {
                let s = app.ll_selected_scene;
                app.project.live_grid.scenes.get(s).map(|sc| sc.cells.iter().filter(|(_, c)| c.content.is_some()).map(|(t, _)| (s, *t)).collect()).unwrap_or_default()
            };
            for (s, t) in cells {
                retrigger(app, s, t);
            }
        }
        4 => {
            let at = if app.ll_scene_focus { app.ll_selected_scene } else { anchor(app).map(|x| x.0).unwrap_or(app.ll_selected_scene) };
            insert_empty_scene(app, at);
            app.ll_selected_scene = at;
        }
        5 => {
            let s = if app.ll_scene_focus { app.ll_selected_scene } else { anchor(app).map(|x| x.0).unwrap_or(app.ll_selected_scene) };
            copy_playing_cells_here(app, s);
        }
        6 => {
            let pos = app.position().max(0.0) as u64;
            app.ll_multi = app.ll_play.iter().filter(|(_, lp)| lp.start <= pos).map(|(t, lp)| (lp.scene, *t)).collect();
            app.ll_scene_focus = false;
        }
        7 | 8 => move_cell_sel(app, n == 7, false),
        9 | 10 => move_cell_sel(app, n == 10, true),
        11 | 12 => scene_step(app, n == 12),
        13 => app.ll_perf_enabled = !app.ll_perf_enabled,
        14 | 15 => unpack_takes(app, n == 15),
        16 => {
            app.ll.hzoom = !app.ll.hzoom;
            if app.ll.hzoom && app.ll_cell_w <= app.ll.row_h {
                app.ll_cell_w = app.ll.row_h * 2.0;
            }
        }
        17 => {
            let (s, t) = anchor(app).unwrap_or((app.ll_selected_scene, 0));
            select_cells(app, 4, s, t);
        }
        18 => record_into_cell(app),
        19 => {
            app.show_live_loops = true;
            app.ll_full_width = true;
        }
        20 => {
            app.show_live_loops = true;
            app.ll_full_width = false;
        }
        21 => {
            crate::llops::copy_to_scene(app);
        }
        _ => {}
    }
}

/// Riattiva la cella dall'inizio (o la avvia) al prossimo punto di quantizzazione.
fn retrigger(app: &mut SonoraApp, scene: usize, track: u64) {
    let pos = app.position().max(0.0) as u64;
    if cell_content(&app.project, scene, track).is_none() {
        return;
    }
    let (q, off) = plan_start(app, scene, track, pos);
    let playing = app.playing();
    match app.ll_play.get_mut(&track) {
        Some(lp) if playing => {
            lp.stop = Some(q);
            lp.next = Some((scene, q));
            lp.next_offset = off;
        }
        _ => trigger_cell(app, scene, track),
    }
}

/// Registra nella cella (Alt+R): avvia la registrazione sulla cella selezionata; durante la
/// registrazione la chiude (fissando la lunghezza alla misura o al battito).
pub fn record_into_cell(app: &mut SonoraApp) {
    if app.ll_rec.is_some() {
        finish_record(app);
        return;
    }
    if let Some((s, t)) = app.ll_selected_cell.or_else(|| app.ll_multi.first().copied()) {
        start_record(app, s, t);
    } else {
        app.status = tx("Seleziona una cella", "Select a cell").into();
    }
}

/// Tasti che con la griglia attiva appartengono alla griglia (Invio, frecce): i comandi globali
/// con questi tasti non scattano.
pub fn grid_owns(app: &SonoraApp, a: crate::keys::Action) -> bool {
    if matches!(a, crate::keys::Action::LiveLoops(_)) {
        return false;
    }
    app.keys.map.get(&a).and_then(|b| b.as_ref()).is_some_and(|b| matches!(b.key.as_str(), "Enter" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "Delete" | "Backspace"))
}

/// Esegui il bounce delle celle in posizione…: apre la finestra delle impostazioni (`llbounce`).
pub fn bounce_cells(app: &mut SonoraApp, cells: &[(usize, u64)]) {
    crate::llbounce::open(app, cells);
}
