//! Live Loops: funzioni del manuale di Logic che completano la griglia (sessione 23).
//!
//! - Cartella di registrazioni della cella (angolo in alto a sinistra): scelta, Rinomina, Elimina,
//!   Appiattisci, Copia/Sposta registrazione in…, Estrai cella registrazione in….
//! - Converti in cella MIDI (celle Session Player e motivo).
//! - Estrai loop (celle audio, analisi in `engine::loopx`).
//! - Pausa/ripresa delle celle (Alt+clic nel divisore, su Interruzione griglia, sulla scena che suona)
//!   e Interruzione griglia che ferma e mette in coda, poi toglie dalla coda.
//! - Spostamento, copia (Alt) e scambio (Ctrl) delle celle trascinandole; celle trascinate
//!   nell'area Tracce e regioni trascinate sotto la griglia (nuova traccia).
//! - Copia in scena Live Loops secondo la selezione (selezione a cornice, regioni, ciclo,
//!   marcatori, marcatori di arrangiamento) e Copia ciclo in scena Live Loops.
//! - Scene aggiunte o tolte trascinando il bordo destro dell'ultima scena.
//! - Loop della cella avanti/indietro della sua lunghezza (editor della cella).

use crate::app::SonoraApp;
use eframe::egui;
use crate::liveloops::{self as ll, cell, cell_content, LivePlay};
use engine::lang::tx;
use engine::{CellType, LiveCell, LiveScene, Region};

// ------------------------------------------------------------------ registrazioni (riprese)

/// Destinazioni di Copia/Sposta registrazione in e di Estrai cella registrazione in.
pub const TAKE_DEST: [(&str, &str); 4] = [
    ("Nuova scena", "New Scene"),
    ("Cella vuota successiva a destra", "Next Empty Cell Right"),
    ("Nuova traccia", "New Track"),
    ("Cella vuota corrispondente successiva sotto", "Next Matching Empty Cell Below"),
];
pub const UNPACK_DEST: [(&str, &str); 4] = [
    ("Nuove scene", "New Scenes"),
    ("Celle vuote successive a destra", "Next Empty Cells Right"),
    ("Nuove tracce", "New Tracks"),
    ("Celle vuote corrispondenti successive sotto", "Next Matching Empty Cells Below"),
];

/// Elenco delle registrazioni della cella: le precedenti e, ultima, quella attiva.
pub fn take_list(app: &SonoraApp, scene: usize, track: u64) -> Vec<String> {
    let Some(c) = cell(&app.project, scene, track) else { return Vec::new() };
    let mut v: Vec<String> = c.takes.iter().map(|r| r.name.clone()).collect();
    if let Some(r) = c.content.as_deref() {
        v.push(r.name.clone());
    }
    v
}

/// Sceglie la registrazione `k` dell'elenco (`take_list`): diventa il contenuto della cella.
pub fn select_take(app: &mut SonoraApp, scene: usize, track: u64, k: usize) {
    let Some(c) = cell_mut(app, scene, track) else { return };
    if k >= c.takes.len() {
        return;
    }
    if let Some(cur) = c.content.as_deref_mut() {
        let id = cur.id;
        std::mem::swap(cur, &mut c.takes[k]);
        // L'id resta alla cella (editor e selezione restano sulla cella).
        c.takes[k].id = cur.id;
        cur.id = id;
    }
}

pub fn rename_take(app: &mut SonoraApp, scene: usize, track: u64, name: &str) {
    if let Some(r) = cell_mut(app, scene, track).and_then(|c| c.content.as_deref_mut()) {
        r.name = name.to_string();
    }
}

/// Elimina registrazione: al suo posto la più recente delle altre.
pub fn delete_take(app: &mut SonoraApp, scene: usize, track: u64) {
    let Some(c) = cell_mut(app, scene, track) else { return };
    if let Some(mut next) = c.takes.pop() {
        if let Some(cur) = c.content.as_deref() {
            next.id = cur.id;
        }
        c.content = Some(Box::new(next));
    }
}

/// Appiattisci: restano solo la registrazione attiva.
pub fn flatten_takes(app: &mut SonoraApp, scene: usize, track: u64) {
    if let Some(c) = cell_mut(app, scene, track) {
        c.takes.clear();
    }
}

fn cell_mut(app: &mut SonoraApp, scene: usize, track: u64) -> Option<&mut LiveCell> {
    app.project.live_grid.scenes.get_mut(scene).and_then(|s| s.cells.get_mut(&track))
}

fn is_empty(app: &SonoraApp, scene: usize, track: u64) -> bool {
    cell_content(&app.project, scene, track).is_none()
}

/// Traccia nuova sotto `track` con lo stesso channel strip (senza regioni).
pub fn new_track_like(app: &mut SonoraApp, track: u64) -> Option<u64> {
    let keep = (app.selected_track, app.track_sel.clone());
    app.selected_track = Some(track);
    app.duplicate_track();
    let new = app.selected_track.filter(|t| *t != track);
    app.selected_track = keep.0;
    app.track_sel = keep.1;
    new
}

/// Cella di destinazione per `dest` (0 nuova scena, 1 vuota a destra, 2 nuova traccia, 3 vuota
/// corrispondente sotto) a partire dalla cella (scene, track); `after` = celle già occupate in
/// questa operazione.
fn dest_cell(app: &mut SonoraApp, scene: usize, track: u64, dest: u8, after: &mut Vec<(usize, u64)>) -> Option<(usize, u64)> {
    match dest {
        0 => {
            let at = after.iter().filter(|x| x.1 == track).map(|x| x.0).max().unwrap_or(scene) + 1;
            ll::insert_empty_scene(app, at);
            Some((at, track))
        }
        1 => {
            let mut s = scene + 1;
            while !is_empty(app, s, track) || after.contains(&(s, track)) {
                s += 1;
            }
            ll::ensure_scene(app, s);
            Some((s, track))
        }
        2 => {
            let below = after.iter().filter(|x| x.0 == scene).map(|x| x.1).last().unwrap_or(track);
            new_track_like(app, below).map(|t| (scene, t))
        }
        _ => {
            let audio = app.project.track(track).is_some_and(|t| t.is_audio());
            let rows: Vec<u64> = ll::grid_tracks(app).into_iter().map(|x| x.0).collect();
            let from = rows.iter().position(|t| *t == track)?;
            rows[from + 1..].iter().copied().find(|t| app.project.track(*t).is_some_and(|x| x.is_audio() == audio) && is_empty(app, scene, *t) && !after.contains(&(scene, *t))).map(|t| (scene, t))
        }
    }
}

fn put_take(app: &mut SonoraApp, base: &LiveCell, mut r: Region, at: (usize, u64)) {
    r.id = app.project.alloc_id();
    let mut c = base.clone();
    c.takes.clear();
    c.playing = false;
    c.queued = false;
    c.content = Some(Box::new(r));
    ll::ensure_scene(app, at.0);
    app.project.live_grid.scenes[at.0].cells.insert(at.1, c);
}

/// Copia registrazione in / Sposta registrazione in (la registrazione attiva).
pub fn copy_take_to(app: &mut SonoraApp, scene: usize, track: u64, dest: u8, mv: bool) -> Option<(usize, u64)> {
    let base = cell(&app.project, scene, track)?.clone();
    let r = base.content.as_deref()?.clone();
    let mut used = Vec::new();
    let at = dest_cell(app, scene, track, dest, &mut used)?;
    put_take(app, &base, r, at);
    if mv {
        if base.takes.is_empty() {
            ll::delete_cell(app, scene, track);
        } else {
            delete_take(app, scene, track);
        }
    }
    Some(at)
}

/// Estrai cella registrazione in…: ogni registrazione non attiva va in una cella; la cella
/// d'origine tiene la registrazione attiva.
pub fn unpack_takes_to(app: &mut SonoraApp, scene: usize, track: u64, dest: u8) -> Vec<(usize, u64)> {
    let Some(base) = cell(&app.project, scene, track).cloned() else { return Vec::new() };
    let mut used: Vec<(usize, u64)> = Vec::new();
    for r in base.takes.iter().cloned() {
        let Some(at) = dest_cell(app, scene, track, dest, &mut used) else { break };
        // Una nuova scena inserita prima delle celle già messe le sposta: si ricalcola.
        if dest == 0 {
            for u in used.iter_mut() {
                if u.0 >= at.0 {
                    u.0 += 1;
                }
            }
        }
        put_take(app, &base, r, at);
        used.push(at);
    }
    if !used.is_empty() {
        flatten_takes(app, scene, track);
    }
    used
}

// ------------------------------------------------------------------ Converti

/// Converti ▸ Converti in cella MIDI: le note della cella Session Player o motivo diventano una
/// cella MIDI normale (il motivo e il musicista vengono tolti).
pub fn convert_to_midi(app: &mut SonoraApp, cells: &[(usize, u64)]) {
    for &(s, t) in cells {
        let Some(c) = cell_mut(app, s, t) else { continue };
        let Some(r) = c.content.as_deref_mut() else { continue };
        if r.audio.is_some() || (r.pattern.is_none() && r.session_player.is_none()) {
            continue;
        }
        r.pattern = None;
        r.session_player = None;
        c.cell_type = CellType::Midi;
    }
}

pub fn can_convert(app: &SonoraApp, cells: &[(usize, u64)]) -> bool {
    cells.iter().any(|&(s, t)| cell_content(&app.project, s, t).is_some_and(|r| r.audio.is_none() && (r.pattern.is_some() || r.session_player.is_some())))
}

// ------------------------------------------------------------------ Estrai loop

/// Voci di Estrai loop: 0 Imposta loop completo ottimale, 1/2/3 migliori loop da 2/4/8 misure,
/// 4 migliori loop di qualsiasi lunghezza.
pub const EXTRACT: [(&str, &str); 5] = [
    ("Imposta loop completo ottimale", "Set Optimal Full Loop"),
    ("Estrai i migliori loop da 2 misure", "Extract Best 2-Bar Loops"),
    ("Estrai i migliori loop da 4 misure", "Extract Best 4-Bar Loops"),
    ("Estrai i migliori loop da 8 misure", "Extract Best 8-Bar Loops"),
    ("Estrai i migliori loop di qualsiasi lunghezza", "Extract Best Loops of Any Size"),
];

/// Estrai loop è disponibile solo con una cella audio selezionata, Flex attivo, regione di almeno
/// 2 misure e non un loop (manuale: «Loop extraction is turned off if…»).
pub fn can_extract(app: &SonoraApp, cells: &[(usize, u64)]) -> bool {
    let [(s, t)] = cells else { return false };
    let Some(c) = cell(&app.project, *s, *t) else { return false };
    let Some(r) = c.content.as_deref() else { return false };
    let Some(clip) = r.audio.as_ref() else { return false };
    // I file loop non hanno un contrassegno proprio in Sonora: la condizione «Apple Loops o loop
    // senza tag» non si può verificare.
    let _ = clip;
    c.opts.flex && r.length >= 2 * app.project.ticks_per_bar()
}

/// Esegue la voce `k` di Estrai loop sulla cella; ritorna le celle create (o la cella stessa).
pub fn extract_loops(app: &mut SonoraApp, scene: usize, track: u64, k: usize) -> Vec<(usize, u64)> {
    if !can_extract(app, &[(scene, track)]) {
        return Vec::new();
    }
    let Some(c) = cell(&app.project, scene, track).cloned() else { return Vec::new() };
    let Some(r) = c.content.as_deref().cloned() else { return Vec::new() };
    let Some(clip) = r.audio.clone() else { return Vec::new() };
    let Some(data) = app.pool.files.get(&clip.file).map(|l| l.data.clone()) else { return Vec::new() };
    let Some(ch) = data.channels.first() else { return Vec::new() };
    let a = (clip.offset as usize).min(ch.len());
    let b = ((clip.offset + clip.frames) as usize).min(ch.len());
    let mono: Vec<f32> = (a..b).map(|i| data.channels.iter().map(|c| c.get(i).copied().unwrap_or(0.0)).sum::<f32>() / data.channels.len() as f32).collect();
    // Lunghezza di misura e battito in campioni del file (la cella segue il tempo del progetto:
    // la regione dura r.length tick per `mono.len()` campioni).
    let tpb = app.project.ticks_per_bar();
    let per_tick = mono.len() as f64 / r.length.max(1) as f64;
    let bar = (tpb as f64 * per_tick).round() as usize;
    let beat = (engine::PPQ as f64 * per_tick).round() as usize;
    let to_ticks = |smp: usize| (smp as f64 / per_tick).round() as u64;
    let dn = c.opts.downbeats_only;
    if k == 0 {
        let Some(l) = engine::loopx::optimal_full_loop(&mono, bar, beat, dn) else { return Vec::new() };
        if let Some(cc) = cell_mut(app, scene, track) {
            cc.opts.loop_start = to_ticks(l.start);
            cc.opts.start = cc.opts.loop_start;
            cc.opts.loop_len = to_ticks(l.len);
            cc.opts.looped = true;
        }
        return vec![(scene, track)];
    }
    let bars = match k {
        1 => Some(2),
        2 => Some(4),
        3 => Some(8),
        _ => None,
    };
    let loops = engine::loopx::best_loops(&mono, bar, beat, bars, dn, 10);
    let mut out = Vec::new();
    let mut used = Vec::new();
    for l in loops {
        let Some(at) = dest_cell(app, scene, track, 1, &mut used) else { break };
        used.push(at);
        let mut nc = c.clone();
        nc.takes.clear();
        nc.opts.loop_start = to_ticks(l.start);
        nc.opts.start = nc.opts.loop_start;
        nc.opts.loop_len = to_ticks(l.len);
        nc.opts.cell_len = 0;
        nc.opts.looped = true;
        let mut nr = r.clone();
        nr.id = app.project.alloc_id();
        nc.content = Some(Box::new(nr));
        app.project.live_grid.scenes[at.0].cells.insert(at.1, nc);
        out.push(at);
    }
    out
}

// ------------------------------------------------------------------ pausa e Interruzione griglia

/// Alt+clic su Pausa (divisore): al prossimo punto di quantizzazione la cella si ferma e le
/// regioni della traccia tornano udibili; Alt+clic su Riprendi (o clic sulla cella in pausa)
/// la riprende da dove si era fermata.
pub fn pause_track(app: &mut SonoraApp, track: u64) {
    let Some(lp) = app.ll_play.get(&track).copied() else { return };
    ll::stop_track(app, track);
    app.ll_regions_pending.insert(track);
    app.ll.paused.insert(track, lp.scene);
}

pub fn resume_track(app: &mut SonoraApp, track: u64) {
    let Some(scene) = app.ll.paused.remove(&track) else { return };
    let from = app.ll_stop_pos.get(&(scene, track)).copied();
    app.ll_regions_pending.remove(&track);
    ll::trigger_cell(app, scene, track);
    if let (Some(off), Some(lp)) = (from, app.ll_play.get_mut(&track)) {
        if lp.scene == scene {
            lp.offset = off;
        }
    }
}

/// Alt+clic sul divisore di una riga: Pausa se la cella suona, Riprendi se è in pausa.
pub fn pause_or_resume(app: &mut SonoraApp, track: u64) {
    if app.ll.paused.contains_key(&track) && !app.ll_play.contains_key(&track) {
        resume_track(app, track);
    } else {
        pause_track(app, track);
    }
}

/// Alt+clic su Interruzione griglia: mette in pausa tutte le celle (o le riprende tutte).
pub fn pause_or_resume_all(app: &mut SonoraApp) {
    let paused: Vec<u64> = app.ll.paused.keys().copied().filter(|t| !app.ll_play.contains_key(t)).collect();
    if app.ll_play.is_empty() && !paused.is_empty() {
        for t in paused {
            resume_track(app, t);
        }
    } else {
        let ids: Vec<u64> = app.ll_play.keys().copied().collect();
        for t in ids {
            pause_track(app, t);
        }
    }
}

/// Alt+clic sul pulsante di una scena che suona: le celle della scena vanno in pausa.
pub fn pause_scene(app: &mut SonoraApp, scene: usize) -> bool {
    let ids: Vec<u64> = app.ll_play.iter().filter(|(_, lp)| lp.scene == scene).map(|(t, _)| *t).collect();
    for t in &ids {
        pause_track(app, *t);
    }
    !ids.is_empty()
}

/// Interruzione griglia (AX: «Click once to stop and queue all cells in the grid. Click again
/// to dequeue the cells»): primo clic ferma e mette in coda, il secondo toglie dalla coda.
pub fn grid_stop(app: &mut SonoraApp) {
    let queued: Vec<(usize, u64)> = app.ll.grid_queued.iter().copied().filter(|c| app.ll_queue.contains(c)).collect();
    if app.ll_play.is_empty() && !queued.is_empty() {
        app.ll_queue.retain(|c| !queued.contains(c));
        app.ll.grid_queued.clear();
        return;
    }
    let playing: Vec<(usize, u64)> = app.ll_play.iter().map(|(t, lp)| (lp.scene, *t)).collect();
    ll::stop_all(app);
    for c in &playing {
        if !app.ll_queue.contains(c) {
            app.ll_queue.retain(|x| x.1 != c.1);
            app.ll_queue.push(*c);
        }
    }
    app.ll.grid_queued = playing;
}

/// Trasduttore smart: avvio immediato alla posizione giusta rispetto al punto di quantizzazione
/// precedente; ritorna quel punto (`None` se il codice non ha una griglia regolare).
pub fn prev_quant_point(app: &SonoraApp, code: u8, pos: u64) -> Option<u64> {
    let p = &app.project;
    let grid = |g: u64| Some(pos / g.max(1) * g.max(1));
    match code {
        0 => Some(p.bar_at(pos).start),
        n @ 2..=6 => {
            let bars = [8u64, 6, 4, 3, 2][(n - 2) as usize];
            let mut b = p.bar_at(pos);
            while b.index % bars != 0 && b.start > 0 {
                b = p.bar_at(b.start - 1);
            }
            Some(b.start)
        }
        7 => grid(engine::PPQ * 2),
        8 => grid(engine::PPQ * 4 / 3),
        9 => grid(engine::PPQ),
        10 => grid(engine::PPQ * 2 / 3),
        11 => grid(engine::PPQ / 2),
        12 => grid(engine::PPQ / 3),
        13 => grid(engine::PPQ / 4),
        _ => None,
    }
}

// ------------------------------------------------------------------ trascinamento delle celle

/// Trascinamento di celle nella griglia: celle di partenza e cella afferrata.
#[derive(Clone, Debug)]
pub struct CellDrag {
    pub cells: Vec<(usize, u64)>,
    pub grab: (usize, u64),
}

/// Sposta (o copia, o scambia) le celle trascinate da `grab` a `to`, mantenendone la disposizione.
/// Solo su righe dello stesso tipo (audio con audio, strumento con strumento); il contenuto
/// esistente viene sostituito (o scambiato).
pub fn move_cells(app: &mut SonoraApp, cells: &[(usize, u64)], grab: (usize, u64), to: (usize, u64), copy: bool, swap: bool) -> Vec<(usize, u64)> {
    let rows: Vec<u64> = ll::grid_tracks(app).into_iter().map(|x| x.0).collect();
    let (Some(r0), Some(r1)) = (rows.iter().position(|t| *t == grab.1), rows.iter().position(|t| *t == to.1)) else { return Vec::new() };
    let ds = to.0 as i64 - grab.0 as i64;
    let dr = r1 as i64 - r0 as i64;
    if ds == 0 && dr == 0 {
        return Vec::new();
    }
    let mut plan = Vec::new();
    for &(s, t) in cells {
        let Some(src) = cell(&app.project, s, t).filter(|c| c.content.is_some()).cloned() else { continue };
        let (Some(r), true) = (rows.iter().position(|x| *x == t), s as i64 + ds >= 0) else { continue };
        let nr = r as i64 + dr;
        if nr < 0 || nr as usize >= rows.len() {
            continue;
        }
        let nt = rows[nr as usize];
        let audio = src.content.as_ref().is_some_and(|x| x.audio.is_some());
        if app.project.track(nt).is_some_and(|x| x.is_audio()) != audio {
            continue;
        }
        plan.push(((s, t), ((s as i64 + ds) as usize, nt), src));
    }
    let mut out = Vec::new();
    // Prima si tolgono le celle d'origine (spostamento), poi si scrivono le destinazioni.
    let mut displaced = Vec::new();
    for (from, dest, _) in &plan {
        ll::ensure_scene(app, dest.0);
        let old = app.project.live_grid.scenes[dest.0].cells.get(&dest.1).filter(|c| c.content.is_some()).cloned();
        if swap {
            if let Some(o) = old {
                displaced.push((*from, o));
            }
        }
        if !copy {
            if let Some(sc) = app.project.live_grid.scenes.get_mut(from.0) {
                sc.cells.remove(&from.1);
            }
        }
    }
    for (_, dest, mut src) in plan {
        if copy {
            if let Some(r) = src.content.as_deref_mut() {
                r.id = app.project.alloc_id();
            }
        }
        src.playing = false;
        src.queued = false;
        app.project.live_grid.scenes[dest.0].cells.insert(dest.1, src);
        out.push(dest);
    }
    for (from, o) in displaced {
        if !out.contains(&from) {
            app.project.live_grid.scenes[from.0].cells.insert(from.1, o);
        }
    }
    app.ll_multi = out.clone();
    if let Some(&(s, t)) = out.first() {
        ll::select_cell(app, s, t);
    }
    out
}

/// Cella lasciata nell'area Tracce: una copia come regione alla posizione `at` sulla traccia
/// dello stesso tipo, o su una traccia nuova (stesso channel strip) se lasciata sotto le tracce.
/// Le regioni già presenti nel tratto vengono sostituite.
pub fn cell_to_tracks(app: &mut SonoraApp, scene: usize, track: u64, dest: Option<u64>, at: u64) -> Option<(u64, u64)> {
    let c = cell(&app.project, scene, track)?.clone();
    let audio = c.content.as_ref()?.audio.is_some();
    let dest = match dest {
        Some(t) if app.project.track(t).is_some_and(|x| x.is_audio() == audio) => t,
        Some(_) => {
            app.status = tx("Il tipo della cella non corrisponde a quello della traccia", "The cell type does not match the track type").into();
            return None;
        }
        None => {
            let t = new_track_like(app, track)?;
            // In fondo alle tracce, come la cella lasciata sotto l'ultima traccia.
            if let Some(i) = app.project.tracks.iter().position(|x| x.id == t) {
                let tr = app.project.tracks.remove(i);
                app.project.tracks.push(tr);
            }
            t
        }
    };
    let mut r = ll::cell_play_region(&c, c.opts.start)?;
    r.id = app.project.alloc_id();
    r.start = at;
    r.looped = false;
    r.loop_len = 0;
    let end = at + r.length;
    let tr = app.project.track_mut(dest)?;
    tr.regions.retain(|x| x.end() <= at || x.start >= end);
    tr.regions.push(r.clone());
    tr.regions.sort_by_key(|x| x.start);
    Some((dest, r.id))
}

/// Regione lasciata sotto le tracce della griglia: nuova traccia dello stesso tipo e stesso channel
/// strip della traccia d'origine, con la regione nella cella della scena indicata. Con più
/// regioni: una traccia per regione (Maiusc) o tutte in fila su una sola traccia.
pub fn regions_below_grid(app: &mut SonoraApp, scene: usize, regions: &[(u64, u64)], one_per_track: bool) -> Vec<(usize, u64)> {
    let mut out = Vec::new();
    let mut shared: Option<u64> = None;
    for (k, &(src_track, rid)) in regions.iter().enumerate() {
        let Some(r) = app.project.region_by_id(rid).cloned() else { continue };
        let t = match (one_per_track, shared) {
            (false, Some(t)) => t,
            _ => {
                let Some(t) = new_track_like(app, src_track) else { continue };
                if let Some(i) = app.project.tracks.iter().position(|x| x.id == t) {
                    let tr = app.project.tracks.remove(i);
                    app.project.tracks.push(tr);
                }
                shared = Some(t);
                t
            }
        };
        let s = if one_per_track { scene } else { scene + k };
        ll::ensure_scene(app, s);
        ll::drop_region_value(app, s, t, &r);
        out.push((s, t));
    }
    out
}

// ------------------------------------------------------------------ scene

/// Trascinando il bordo destro dell'ultima scena: aggiunge scene vuote o toglie quelle vuote in
/// fondo (le scene con celle restano).
pub fn set_scene_count(app: &mut SonoraApp, n: usize) {
    let n = n.max(1);
    ll::ensure_scene(app, n - 1);
    while app.project.live_grid.scenes.len() > n && app.project.live_grid.scenes.last().is_some_and(|s| s.cells.values().all(|c| c.content.is_none())) {
        let last = app.project.live_grid.scenes.len() - 1;
        ll::delete_scene(app, last);
    }
}

/// Prima scena vuota (o una nuova in fondo).
pub fn first_empty_scene(app: &mut SonoraApp) -> usize {
    if let Some(s) = app.project.live_grid.scenes.iter().position(|s| s.cells.values().all(|c| c.content.is_none())) {
        return s;
    }
    let n = app.project.live_grid.scenes.len();
    app.project.live_grid.scenes.push(LiveScene::new((n + 1).to_string()));
    n
}

/// Contenuto di una traccia fra `a` e `b` come contenuto di cella (regioni tagliate ai bordi;
/// più regioni MIDI vengono unite, per l'audio resta il pezzo più lungo).
pub fn slice_track(app: &mut SonoraApp, track: u64, a: u64, b: u64, only: Option<&[u64]>) -> Option<Region> {
    if b <= a {
        return None;
    }
    let ids: Vec<u64> = app.project.track(track)?.regions.iter().filter(|r| r.start < b && r.end() > a && only.is_none_or(|o| o.contains(&r.id))).map(|r| r.id).collect();
    if ids.is_empty() {
        return None;
    }
    let mut p = app.project.clone();
    p.split_by_locators(a, b, &ids);
    let pieces: Vec<Region> = p.track(track)?.regions.iter().filter(|r| r.start >= a && r.end() <= b && (ids.contains(&r.id) || !app.project.track(track).is_some_and(|t| t.regions.iter().any(|x| x.id == r.id)))).cloned().collect();
    // Gli id nuovi del clone potrebbero coincidere con id futuri del progetto: si riallocano.
    let out: Option<Region>;
    if pieces.iter().any(|r| r.audio.is_some()) {
        let best = pieces.into_iter().filter(|r| r.audio.is_some()).max_by_key(|r| r.length)?;
        let mut r = best;
        r.id = app.project.alloc_id();
        r.start = 0;
        out = Some(r);
    } else if pieces.len() == 1 && pieces[0].start == a {
        let mut r = pieces[0].clone();
        r.id = app.project.alloc_id();
        r.start = 0;
        r.length = b - a;
        out = Some(r);
    } else {
        let id = app.project.alloc_id();
        let name = pieces.first().map(|r| r.name.clone()).unwrap_or_default();
        let mut r = Region::new(id, name, 0, b - a, Vec::new());
        for pc in pieces {
            for n in pc.notes {
                let mut m = n.clone();
                m.start = pc.start + n.start - a;
                if m.start < b - a {
                    r.notes.push(m);
                }
            }
        }
        r.notes.sort_by_key(|n| (n.start, n.pitch));
        out = Some(r).filter(|_| true);
    }
    out.map(|mut r| {
        r.looped = false;
        r.loop_len = 0;
        r.loop_end = 0;
        r
    })
}

/// Riempie la scena con il tratto [a, b) delle tracce indicate.
fn range_to_scene(app: &mut SonoraApp, scene: usize, a: u64, b: u64, tracks: &[u64], only: Option<&[u64]>) -> usize {
    let mut n = 0;
    for &t in tracks {
        if let Some(r) = slice_track(app, t, a, b, only) {
            let ct = ll::cell_type_of(&r);
            ll::set_cell(app, scene, t, ct, Some(r));
            if let Some(c) = cell_mut(app, scene, t) {
                c.opts.cell_len = b - a;
            }
            n += 1;
        }
    }
    n
}

/// Cosa copierà «Copia in scena Live Loops» (il nome della voce cambia di conseguenza).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopySource {
    Marquee,
    Regions,
    Cycle,
    Markers,
    ArrangeMarkers,
    None,
}

pub fn copy_source(app: &SonoraApp) -> CopySource {
    if app.marquee.as_ref().is_some_and(|m| m.end > m.start) {
        CopySource::Marquee
    } else if !app.selected_region_ids().is_empty() {
        CopySource::Regions
    } else if app.project.loop_enabled && app.project.loop_end > app.project.loop_start {
        CopySource::Cycle
    } else if app.selected_section.is_some() || app.selected_marker.is_some() {
        CopySource::Markers
    } else if !app.project.sections.is_empty() {
        CopySource::ArrangeMarkers
    } else {
        CopySource::None
    }
}

/// Tratti [inizio, fine) di marcatori o sezioni di arrangiamento.
fn marker_ranges(app: &SonoraApp, only_selected: bool) -> Vec<(u64, u64, String)> {
    let mut v = Vec::new();
    let sel_sec = app.selected_section;
    for s in &app.project.sections {
        if !only_selected || sel_sec == Some(s.id) {
            v.push((s.start, s.start + s.length, s.name.clone()));
        }
    }
    // I marcatori di arrangiamento hanno la precedenza sui marcatori normali.
    if !v.is_empty() {
        return v;
    }
    let mut ms = app.project.markers.clone();
    ms.sort_by_key(|m| m.tick);
    for (k, m) in ms.iter().enumerate() {
        if only_selected && app.selected_marker != Some(m.id) {
            continue;
        }
        let end = if m.length > 0 { m.tick + m.length } else { ms.get(k + 1).map(|n| n.tick).unwrap_or_else(|| app.project.tracks.iter().flat_map(|t| t.regions.iter().map(|r| r.end())).max().unwrap_or(m.tick)) };
        v.push((m.tick, end, m.name.clone()));
    }
    v
}

/// Copia in scena Live Loops secondo la selezione (manuale «Copy regions to Live Loops based on
/// selection»). Ritorna le scene riempite.
pub fn copy_to_scene(app: &mut SonoraApp) -> Vec<usize> {
    let all: Vec<u64> = app.project.tracks.iter().map(|t| t.id).collect();
    let mut out = Vec::new();
    match copy_source(app) {
        CopySource::Marquee => {
            let m = app.marquee.clone().unwrap();
            let s = first_empty_scene(app);
            let tracks = if m.tracks.is_empty() { all } else { m.tracks.clone() };
            if range_to_scene(app, s, m.start, m.end, &tracks, None) > 0 {
                out.push(s);
            }
        }
        CopySource::Regions => {
            let sel = app.selected_region_ids();
            let s = first_empty_scene(app);
            for t in all {
                let mine: Vec<(u64, u64)> = app.project.track(t).map(|x| x.regions.iter().filter(|r| sel.contains(&r.id)).map(|r| (r.start, r.end())).collect()).unwrap_or_default();
                let (Some(a), Some(b)) = (mine.iter().map(|x| x.0).min(), mine.iter().map(|x| x.1).max()) else { continue };
                range_to_scene(app, s, a, b, &[t], Some(&sel));
            }
            out.push(s);
        }
        CopySource::Cycle => out.extend(copy_cycle_to_scene(app)),
        CopySource::Markers | CopySource::ArrangeMarkers => {
            let only = copy_source(app) == CopySource::Markers;
            for (a, b, name) in marker_ranges(app, only) {
                let n = app.project.live_grid.scenes.len();
                let s = first_empty_scene(app);
                if range_to_scene(app, s, a, b, &all, None) > 0 {
                    app.project.live_grid.scenes[s].name = name;
                    out.push(s);
                } else if s >= n {
                    app.project.live_grid.scenes.truncate(n);
                }
            }
        }
        CopySource::None => {
            ll::copy_regions_to_grid(app);
            return vec![app.project.live_grid.scenes.len().saturating_sub(1)];
        }
    }
    if !out.is_empty() {
        app.show_live_loops = true;
    }
    out
}

/// Copia ciclo in scena Live Loops (menu dell'area ciclo).
pub fn copy_cycle_to_scene(app: &mut SonoraApp) -> Option<usize> {
    let (a, b) = (app.project.loop_start, app.project.loop_end);
    if b <= a {
        return None;
    }
    let all: Vec<u64> = app.project.tracks.iter().map(|t| t.id).collect();
    let s = first_empty_scene(app);
    if range_to_scene(app, s, a, b, &all, None) == 0 {
        return None;
    }
    app.show_live_loops = true;
    Some(s)
}

// ------------------------------------------------------------------ editor della cella

/// Sposta avanti/indietro il loop della cella della sua lunghezza (⇧⌘. / ⇧⌘, nell'editor
/// della cella, manuale «Move the loop area»).
pub fn move_cell_loop(app: &mut SonoraApp, scene: usize, track: u64, forward: bool) -> bool {
    let Some(c) = cell_mut(app, scene, track) else { return false };
    let Some(len) = c.content.as_ref().map(|r| r.length.max(1)) else { return false };
    let ls = c.opts.loop_start.min(len - 1);
    let ll = if c.opts.loop_len > 0 { c.opts.loop_len } else { len - ls };
    let nls = if forward { ls + ll } else { ls.saturating_sub(ll) };
    if nls == ls || nls + ll > len.max(c.opts.cell_len) {
        return false;
    }
    let moved_start = c.opts.start == ls;
    c.opts.loop_start = nls;
    c.opts.loop_len = ll;
    if moved_start {
        c.opts.start = nls;
    }
    true
}

/// Cella mostrata dall'editor (regione selezionata che è il contenuto di una cella).
pub fn editor_cell(app: &SonoraApp) -> Option<(usize, u64)> {
    let (_, rid) = app.selected_region?;
    app.project.live_grid.scenes.iter().enumerate().find_map(|(s, sc)| sc.cells.iter().find(|(_, c)| c.content.as_ref().is_some_and(|r| r.id == rid)).map(|(t, _)| (s, *t)))
}

/// Posizioni della cella dal righello dell'editor: 0 inizio, 1 inizio loop, 2 fine loop.
pub fn set_cell_marker(app: &mut SonoraApp, scene: usize, track: u64, which: u8, at: u64) {
    let Some(c) = cell_mut(app, scene, track) else { return };
    let len = c.content.as_ref().map(|r| r.length.max(1)).unwrap_or(1);
    let ls = c.opts.loop_start;
    let le = ls + if c.opts.loop_len > 0 { c.opts.loop_len } else { len.saturating_sub(ls) };
    match which {
        0 => c.opts.start = at,
        1 if at < le => {
            c.opts.loop_start = at;
            c.opts.loop_len = le - at;
        }
        2 if at > ls => c.opts.loop_len = at - ls,
        _ => {}
    }
}

// ------------------------------------------------------------------ selezione

/// Seleziona ▸ Celle mute / Celle vuote.
pub fn select_muted(app: &mut SonoraApp) {
    let v: Vec<(usize, u64)> = app.project.live_grid.scenes.iter().enumerate().flat_map(|(s, sc)| sc.cells.iter().filter(|(_, c)| c.content.is_some() && c.opts.mute).map(move |(t, _)| (s, *t))).collect();
    app.ll_multi = v;
    app.ll_scene_focus = false;
}

pub fn select_empty(app: &mut SonoraApp) {
    let rows: Vec<u64> = ll::grid_tracks(app).into_iter().map(|x| x.0).collect();
    let n = app.project.live_grid.scenes.len();
    app.ll_multi = (0..n).flat_map(|s| rows.iter().map(move |t| (s, *t))).filter(|(s, t)| is_empty(app, *s, *t)).collect();
    app.ll_scene_focus = false;
}

/// Strumento Muto su una cella: attiva o disattiva il muto (una cella mutata smette di suonare).
pub fn mute_tool(app: &mut SonoraApp, scene: usize, track: u64) {
    let cells = ll::targets(app, scene, track);
    let on = !cell(&app.project, scene, track).is_some_and(|c| c.opts.mute);
    ll::each_cell(app, &cells, |c| c.opts.mute = on);
    if on {
        for (s, t) in cells {
            if app.ll_play.get(&t).is_some_and(|lp: &LivePlay| lp.scene == s) {
                ll::stop_track(app, t);
            }
        }
    }
}

// ------------------------------------------------------------------ interfaccia (sessione 26)

/// Menu a comparsa della cartella di registrazioni (clic sull'angolo in alto a sinistra di una
/// cella con registrazioni, manuale «Record and edit takes in cells»): le registrazioni (la
/// attiva spuntata), Rinomina registrazione, Elimina registrazione, Appiattisci, Copia
/// registrazione in ▸, Sposta registrazione in ▸, Estrai cella registrazione in ▸. Titoli tradotti
/// dal manuale: l'audit non ha un dump di questo menu.
pub fn take_mb(app: &mut SonoraApp, m: &mut crate::menumodel::Mb, scene: usize, track: u64) {
    let list = take_list(app, scene, track);
    let last = list.len().saturating_sub(1);
    for (k, name) in list.iter().enumerate() {
        if m.check(true, k == last, name, "") && k != last {
            select_take(app, scene, track, k);
        }
    }
    m.sep();
    if m.item(true, tx("Rinomina registrazione", "Rename Take"), "") {
        app.ll.take_rename = Some((scene, track, list.last().cloned().unwrap_or_default()));
    }
    if m.item(list.len() > 1, tx("Elimina registrazione", "Delete Take"), "") {
        delete_take(app, scene, track);
    }
    if m.item(list.len() > 1, tx("Appiattisci", "Flatten"), "") {
        flatten_takes(app, scene, track);
    }
    m.sep();
    for (mv, title) in [(false, tx("Copia registrazione in", "Copy Take to")), (true, tx("Sposta registrazione in", "Move Take to"))] {
        m.sub(true, title, |m| {
            for (k, (it, en)) in TAKE_DEST.iter().enumerate() {
                if m.item(true, tx(it, en), "") {
                    copy_take_to(app, scene, track, k as u8, mv);
                }
            }
        });
    }
    m.sub(list.len() > 1, tx("Estrai cella registrazione in", "Unpack Take Cell to"), |m| {
        for (k, (it, en)) in UNPACK_DEST.iter().enumerate() {
            if m.item(true, tx(it, en), "") {
                unpack_takes_to(app, scene, track, k as u8);
            }
        }
    });
}

/// Finestra Rinomina registrazione (campo di testo, OK/Annulla).
pub fn take_rename_dialog(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some((s, t, mut name)) = app.ll.take_rename.clone() else { return };
    let mut done: Option<bool> = None;
    egui::Modal::new(egui::Id::unique("ll_take_rename")).show(ctx, |ui| {
        ui.label(tx("Rinomina registrazione", "Rename Take"));
        let te = ui.text_edit_singleline(&mut name);
        te.request_focus();
        if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            done = Some(true);
        }
        ui.horizontal(|ui| {
            if ui.button(tx("Annulla", "Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                done = Some(false);
            }
            if ui.button("OK").clicked() {
                done = Some(true);
            }
        });
    });
    match done {
        Some(true) => {
            rename_take(app, s, t, &name);
            app.ll.take_rename = None;
        }
        Some(false) => app.ll.take_rename = None,
        None => app.ll.take_rename = Some((s, t, name)),
    }
}

/// Selezione a cornice delle celle (trascinamento partito da una cella vuota): le celle piene
/// racchiuse nel rettangolo; con Maiusc si aggiungono alla selezione.
pub fn marquee_cells(app: &mut SonoraApp, area: egui::Rect, add: bool) {
    let hit: Vec<(usize, u64)> = app.ll_cell_rects.iter().filter(|(r, s, t)| r.intersects(area) && cell_content(&app.project, *s, *t).is_some()).map(|(_, s, t)| (*s, *t)).collect();
    if !add {
        app.ll_multi.clear();
    }
    for c in hit {
        if !app.ll_multi.contains(&c) {
            app.ll_multi.push(c);
        }
    }
    app.ll_scene_focus = false;
    if let Some(&(s, t)) = app.ll_multi.first() {
        let keep = app.ll_multi.clone();
        ll::select_cell(app, s, t);
        app.ll_multi = keep;
    }
}

/// Fine del trascinamento di celle: su un'altra cella sposta (Alt copia, Ctrl scambia); sulle
/// corsie dell'area Tracce copia la cella afferrata come regione alla battuta sotto il puntatore
/// (sotto l'ultima traccia: nuova traccia).
pub fn drop_cells(app: &mut SonoraApp, d: &CellDrag, p: egui::Pos2, alt: bool, ctrl: bool) -> bool {
    if let Some(to) = ll::drop_target(app, Some(p)) {
        return !move_cells(app, &d.cells, d.grab, to, alt, ctrl).is_empty();
    }
    let Some((lanes, rows, view)) = app.ll.tl_geo.clone() else { return false };
    if !lanes.contains(p) {
        return false;
    }
    let tick = view.tick(p.x).max(0.0) as u64;
    let at = app.project.bar_at(tick).start;
    let dest = rows.iter().find(|(_, r)| r.y_range().contains(p.y)).map(|(t, _)| *t);
    let below = rows.last().is_none_or(|(_, r)| p.y > r.bottom());
    if dest.is_none() && !below {
        return false;
    }
    cell_to_tracks(app, d.grab.0, d.grab.1, dest, at).is_some()
}

/// Strumento Zoom sulla griglia Live Loops (manuale 13 p. 720): il riquadro trascinato riempie la
/// vista. In orizzontale cambia la larghezza delle celle (e lo scorrimento, perché il bordo
/// sinistro del riquadro vada al bordo della griglia), in verticale l'altezza delle righe, che
/// sono le tracce (stesso zoom dell'area tracce). Lo zoom di prima si ricorda per `zoom_back`.
pub fn zoom_rect(app: &mut SonoraApp, r: egui::Rect) {
    let Some(grid) = app.ll_cell_rects.iter().map(|(c, _, _)| *c).reduce(|a, b| a.union(b)) else { return };
    if r.width() >= 3.0 {
        let cw = ll::cell_w(app).max(1.0);
        if app.ll.zoom_prev.is_none() {
            app.ll.zoom_prev = Some((app.ll.side_w, app.ll.sx));
        }
        let new_cw = (cw * grid.width() / r.width()).clamp(ll::DEFAULT_CELL_W * 0.5, ll::DEFAULT_CELL_W * 8.0);
        let content_x = r.left() - grid.left() + app.ll.sx;
        app.ll.side_w = new_cw;
        app.ll.sx = (content_x * new_cw / cw).max(0.0);
    }
    if r.height() >= 3.0 {
        crate::timeline::zoom_tool_rect_v(app, r.top(), r.bottom());
    }
}

/// Strumento Zoom: clic su una parte vuota della griglia = torna allo zoom di prima.
pub fn zoom_back(app: &mut SonoraApp) {
    if let Some((w, sx)) = app.ll.zoom_prev.take() {
        app.ll.side_w = w;
        app.ll.sx = sx;
    }
    crate::timeline::zoom_tool_back(app);
}

/// Trascinamento in corso nella griglia (celle o selezione a cornice): disegno e rilascio.
pub fn drag_frame(app: &mut SonoraApp, ui: &egui::Ui) {
    let (p, released, alt, ctrl, shift) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.any_released(), i.modifiers.alt, i.modifiers.ctrl || i.modifiers.command, i.modifiers.shift));
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("ll_drag")));
    if let Some(o) = app.ll.zoom_drag {
        let Some(p) = p else { return };
        let r = egui::Rect::from_two_pos(o, p);
        painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0, egui::Color32::WHITE), egui::StrokeKind::Inside);
        if released {
            app.ll.zoom_drag = None;
            zoom_rect(app, r);
        }
        return;
    }
    if let Some((o, add)) = app.ll.marquee {
        let Some(p) = p else { return };
        let r = egui::Rect::from_two_pos(o, p);
        painter.rect_filled(r, 0.0, crate::theme::ACCENT.gamma_multiply(0.15));
        painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0, crate::theme::ACCENT), egui::StrokeKind::Inside);
        if released {
            app.ll.marquee = None;
            marquee_cells(app, r, add || shift);
        }
        return;
    }
    let Some(d) = app.ll.drag.clone() else { return };
    let Some(p) = p else { return };
    let cw = ll::cell_w(app).max(20.0);
    let ghost = egui::Rect::from_center_size(p, egui::vec2(cw - 3.0, 40.0));
    painter.rect_filled(ghost, 5.0, egui::Color32::from_white_alpha(40));
    painter.rect_stroke(ghost, 5.0, egui::Stroke::new(1.0, egui::Color32::WHITE), egui::StrokeKind::Inside);
    if ctrl {
        // Scambio: frecce ⇄ accanto al puntatore (manuale).
        let c = p + egui::vec2(18.0, -12.0);
        for (dy, dir) in [(-3.0, 1.0f32), (3.0, -1.0)] {
            let a = c + egui::vec2(-6.0 * dir, dy);
            let b = c + egui::vec2(6.0 * dir, dy);
            painter.line_segment([a, b], egui::Stroke::new(1.3, egui::Color32::WHITE));
            painter.line_segment([b, b + egui::vec2(-3.0 * dir, -2.5)], egui::Stroke::new(1.3, egui::Color32::WHITE));
        }
    } else if alt {
        painter.text(p + egui::vec2(14.0, -14.0), egui::Align2::LEFT_CENTER, "+", egui::FontId::proportional(14.0), egui::Color32::WHITE);
    }
    if released {
        app.ll.drag = None;
        drop_cells(app, &d, p, alt, ctrl);
    }
}

/// Righello dell'editor della cella (Piano roll della cella MIDI): area del loop (fascia gialla in
/// alto), marcatore d'inizio e di fine; i marcatori si trascinano, un clic sulla fascia accende o
/// spegne il loop della cella, il clic destro apre Imposta posizione d'inizio / inizio loop / fine
/// loop qui e Sposta loop avanti/indietro della lunghezza del loop (manuale «Work in the Cell
/// Editor»). `x_of` e `tick_of` convertono i tick relativi all'inizio della cella. Vero se il
/// righello ha usato il clic.
pub fn cell_ruler(app: &mut SonoraApp, ui: &mut egui::Ui, ruler: egui::Rect, x_of: &dyn Fn(f64) -> f32, tick_of: &dyn Fn(f32) -> f64) -> bool {
    use egui::{pos2, vec2, Color32, Rect, Sense, Stroke};
    let Some((s, t)) = editor_cell(app) else { return false };
    let Some(c) = cell(&app.project, s, t).cloned() else { return false };
    let len = c.content.as_ref().map(|r| r.length.max(1)).unwrap_or(1);
    let (ls, lp) = ll::loop_bounds(&c);
    let le = ls + lp;
    let end = if c.opts.cell_len > 0 { c.opts.cell_len } else { len };
    let p = ui.painter_at(ruler);
    let band = Rect::from_min_max(pos2(x_of(ls as f64), ruler.top() + 1.0), pos2(x_of(le as f64), ruler.top() + 7.0));
    p.rect_filled(band, 1.0, if c.opts.looped { Color32::from_rgb(0x99, 0x80, 0x00) } else { Color32::from_gray(0x70) });
    let flag = |x: f32, col: Color32, right: bool| {
        let d = if right { -1.0 } else { 1.0 };
        p.vline(x, ruler.y_range(), Stroke::new(1.0, col));
        p.add(egui::Shape::convex_polygon(vec![pos2(x, ruler.bottom() - 10.0), pos2(x + 7.0 * d, ruler.bottom() - 5.0), pos2(x, ruler.bottom())], col, Stroke::NONE));
    };
    flag(x_of(c.opts.start as f64), Color32::from_rgb(0x5c, 0xd6, 0x5c), false);
    flag(x_of(end as f64), Color32::from_rgb(0xe0, 0x50, 0x50), true);
    let mut used = false;
    // Maniglie: inizio (0), inizio loop (1), fine loop (2), fine cella (3).
    let handles = [(0u8, x_of(c.opts.start as f64), false), (1, x_of(ls as f64), true), (2, x_of(le as f64), true), (3, x_of(end as f64), false)];
    for (k, x, top) in handles {
        let hr = if top { Rect::from_min_max(pos2(x - 4.0, ruler.top()), pos2(x + 4.0, ruler.top() + 8.0)) } else { Rect::from_min_max(pos2(x - 4.0, ruler.bottom() - 11.0), pos2(x + 4.0, ruler.bottom())) };
        let r = ui.interact(hr, ui.scope_id().with(("ll_cell_marker", k)), Sense::drag());
        if r.hovered() || r.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if r.dragged() {
            if let Some(pp) = r.interact_pointer_pos() {
                let at = (tick_of(pp.x).max(0.0) as u64 / (engine::PPQ / 4)) * (engine::PPQ / 4);
                if k == 3 {
                    if let Some(cm) = cell_mut(app, s, t) {
                        cm.opts.cell_len = at.max(engine::PPQ / 4);
                    }
                } else {
                    set_cell_marker(app, s, t, k, at);
                }
            }
            used = true;
        }
    }
    let br = ui.interact(Rect::from_min_max(pos2(ruler.left(), ruler.top()), pos2(ruler.right(), ruler.top() + 8.0)), ui.scope_id().with("ll_cell_band"), Sense::click());
    if br.clicked() && br.interact_pointer_pos().is_some_and(|q| band.expand2(vec2(0.0, 2.0)).contains(q)) {
        if let Some(cm) = cell_mut(app, s, t) {
            cm.opts.looped = !cm.opts.looped;
        }
        used = true;
    }
    let menu_at = egui::Id::unique("ll_cell_ruler_at");
    let rr = ui.interact(ruler, ui.scope_id().with("ll_cell_ruler_ctx"), Sense::click());
    if rr.secondary_clicked() {
        if let Some(q) = rr.interact_pointer_pos() {
            let at = (tick_of(q.x).max(0.0) as u64 / (engine::PPQ / 4)) * (engine::PPQ / 4);
            ui.data_mut(|d| d.insert_temp(menu_at, at));
        }
    }
    if rr.clicked() {
        // Clic sinistro nel righello: la testina, come nel righello normale.
        return used;
    }
    rr.context_menu(|ui| {
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        let at = ui.data(|d| d.get_temp::<u64>(menu_at)).unwrap_or(0);
        let mut m = crate::menumodel::Mb::ui(ui);
        cell_ruler_mb(app, &mut m, s, t, at);
    });
    used
}

/// Menu contestuale del righello dell'editor della cella (titoli tradotti dal manuale).
pub fn cell_ruler_mb(app: &mut SonoraApp, m: &mut crate::menumodel::Mb, s: usize, t: u64, at: u64) {
    if m.item(true, tx("Imposta posizione d’inizio qui", "Set Start Position Here"), "") {
        set_cell_marker(app, s, t, 0, at);
    }
    if m.item(true, tx("Imposta inizio loop qui", "Set Loop Start Here"), "") {
        set_cell_marker(app, s, t, 1, at);
    }
    if m.item(true, tx("Imposta fine loop qui", "Set Loop End Here"), "") {
        set_cell_marker(app, s, t, 2, at);
    }
    m.sep();
    let fwd = crate::keys::Binding::new(egui::Key::Period, true, true, false).text();
    let back = crate::keys::Binding::new(egui::Key::Comma, true, true, false).text();
    if m.item(true, tx("Sposta loop avanti della lunghezza del loop", "Move Loop Forward by Loop Length"), &fwd) {
        move_cell_loop(app, s, t, true);
    }
    if m.item(true, tx("Sposta loop indietro della lunghezza del loop", "Move Loop Backward by Loop Length"), &back) {
        move_cell_loop(app, s, t, false);
    }
}

/// Funzioni ▸ Normalizza guadagno cella… (⌃⌥G, manuale «Normalize the gain of audio cells»):
/// elaborazione 0 tutte le celle insieme, 1 insieme per traccia, 2 singolarmente; metodo picco
/// (dB) o loudness (LUFS). Il guadagno va nel clip della regione della cella.
pub fn normalize_cells(app: &mut SonoraApp, cells: &[(usize, u64)], process: u8, loudness: bool, target: f32) {
    let levels: Vec<((usize, u64), f32, f32)> = cells.iter().filter_map(|&(s, t)| cell_content(&app.project, s, t).and_then(|r| crate::arrcmds::region_levels(app, r)).map(|(pk, l)| ((s, t), pk, l))).collect();
    let key = |c: (usize, u64)| -> (usize, u64) {
        match process {
            0 => (0, 0),
            1 => (0, c.1),
            _ => c,
        }
    };
    for &(c, _, _) in &levels {
        let g: Vec<&((usize, u64), f32, f32)> = levels.iter().filter(|x| key(x.0) == key(c)).collect();
        let gain = if loudness {
            target - g.iter().map(|x| x.2).fold(f32::MIN, f32::max)
        } else {
            target - 20.0 * g.iter().map(|x| x.1).fold(0.0f32, f32::max).max(1e-6).log10()
        };
        if let Some(r) = cell_mut(app, c.0, c.1).and_then(|x| x.content.as_deref_mut()) {
            for cl in r.clips_mut() {
                cl.gain_db = gain;
            }
        }
    }
}

/// Apre la finestra Normalizza guadagno sulle celle audio selezionate.
pub fn open_normalize_cells(app: &mut SonoraApp) {
    let cells = audio_cells(app);
    if cells.is_empty() {
        app.status = tx("Seleziona celle audio", "Select audio cells").into();
        return;
    }
    app.arr.normalize = Some(crate::arrcmds::NormDialog { process: 2, loudness: false, target: 0.0, cells });
}

/// Celle audio selezionate per Normalizza guadagno cella.
pub fn audio_cells(app: &SonoraApp) -> Vec<(usize, u64)> {
    ll::selected_full(app).into_iter().filter(|&(s, t)| cell_content(&app.project, s, t).is_some_and(|r| r.audio.is_some())).collect()
}

/// Scena sotto il puntatore nell'area vuota sotto le righe della griglia.
pub fn below_grid_scene(app: &SonoraApp, p: Option<egui::Pos2>) -> Option<usize> {
    let p = p?;
    let r = app.ll.below.filter(|r| r.contains(p) && app.show_live_loops)?;
    let cw = ll::cell_w(app).max(1.0);
    Some(((p.x - r.left() + app.ll.sx) / cw).floor().max(0.0) as usize)
}

/// Numero di scene per il bordo destro trascinato fino a `x` (scene larghe `cw`).
pub fn scenes_for_edge(grid_left: f32, sx: f32, cw: f32, x: f32) -> usize {
    (((x - grid_left + sx) / cw.max(1.0)).round().max(1.0)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{InstrumentKind, PPQ};

    fn app2() -> (SonoraApp, u64, u64, u64) {
        let mut app = crate::menumodel::parity::base_app();
        app.project.tracks.clear();
        let a = app.project.add_track(InstrumentKind::Audio);
        let m = app.project.add_track(InstrumentKind::Synth);
        let m2 = app.project.add_track(InstrumentKind::Synth);
        ll::ensure_scenes(&mut app);
        (app, a, m, m2)
    }

    fn midi(app: &mut SonoraApp, name: &str, len: u64) -> Region {
        let id = app.project.alloc_id();
        let mut r = Region::new(id, name.to_string(), 0, len, Vec::new());
        r.notes.push(engine::Note { pitch: 60, velocity: 100, start: 0, length: PPQ, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
        r
    }

    fn put(app: &mut SonoraApp, s: usize, t: u64, r: Region) {
        ll::set_cell(app, s, t, CellType::Midi, Some(r));
    }

    #[test]
    fn cartella_di_registrazioni_della_cella() {
        let (mut app, _a, m, m2) = app2();
        let r = midi(&mut app, "C", PPQ * 4);
        put(&mut app, 0, m, r);
        for k in 0..2 {
            let x = midi(&mut app, &format!("T{k}"), PPQ * 4);
            cell_mut(&mut app, 0, m).unwrap().takes.push(x);
        }
        assert_eq!(take_list(&app, 0, m), vec!["T0", "T1", "C"]);
        let id = cell_content(&app.project, 0, m).unwrap().id;
        select_take(&mut app, 0, m, 0);
        assert_eq!(cell_content(&app.project, 0, m).unwrap().name, "T0");
        assert_eq!(cell_content(&app.project, 0, m).unwrap().id, id, "l'id resta alla cella");
        rename_take(&mut app, 0, m, "Voce");
        assert_eq!(take_list(&app, 0, m)[2], "Voce");
        // Copia in: cella vuota a destra, nuova scena, nuova traccia, cella corrispondente sotto.
        assert_eq!(copy_take_to(&mut app, 0, m, 1, false), Some((1, m)));
        assert_eq!(copy_take_to(&mut app, 0, m, 3, false), Some((0, m2)));
        let n = app.project.tracks.len();
        let (_, nt) = copy_take_to(&mut app, 0, m, 2, false).unwrap();
        assert_eq!(app.project.tracks.len(), n + 1);
        assert_eq!(app.project.tracks.iter().position(|t| t.id == nt), Some(2), "sotto la traccia d'origine");
        let scenes = app.project.live_grid.scenes.len();
        assert_eq!(copy_take_to(&mut app, 0, m, 0, false), Some((1, m)));
        assert_eq!(app.project.live_grid.scenes.len(), scenes + 1);
        // Sposta: la registrazione lascia la cartella.
        let before = take_list(&app, 0, m).len();
        copy_take_to(&mut app, 0, m, 1, true);
        assert_eq!(take_list(&app, 0, m).len(), before - 1);
        delete_take(&mut app, 0, m);
        assert_eq!(take_list(&app, 0, m).len(), before - 2);
        flatten_takes(&mut app, 0, m);
        assert_eq!(take_list(&app, 0, m).len(), 1);
    }

    #[test]
    fn estrai_cella_registrazione_nelle_quattro_destinazioni() {
        for dest in 0..4u8 {
            let (mut app, _a, m, m2) = app2();
            let r = midi(&mut app, "C", PPQ * 4);
            put(&mut app, 0, m, r);
            for k in 0..2 {
                let x = midi(&mut app, &format!("T{k}"), PPQ * 4);
                cell_mut(&mut app, 0, m).unwrap().takes.push(x);
            }
            let got = unpack_takes_to(&mut app, 0, m, dest);
            if dest == 3 {
                // Una sola traccia strumento sotto: una registrazione estratta.
                assert_eq!(got, vec![(0, m2)]);
            } else {
                assert_eq!(got.len(), 2, "destinazione {dest}");
            }
            for (s, t) in &got {
                assert!(cell_content(&app.project, *s, *t).is_some());
            }
            assert!(cell(&app.project, 0, m).unwrap().takes.is_empty());
        }
    }

    #[test]
    fn converti_in_cella_midi() {
        let (mut app, _a, m, _) = app2();
        app.ll_selected_cell = Some((0, m));
        ll::create_selected(&mut app, CellType::Pattern);
        assert!(can_convert(&app, &[(0, m)]));
        let notes = cell_content(&app.project, 0, m).unwrap().notes.len();
        convert_to_midi(&mut app, &[(0, m)]);
        let r = cell_content(&app.project, 0, m).unwrap();
        assert!(r.pattern.is_none() && r.notes.len() == notes);
        assert_eq!(cell(&app.project, 0, m).unwrap().cell_type, CellType::Midi);
        assert!(!can_convert(&app, &[(0, m)]));
    }

    #[test]
    fn sposta_copia_e_scambia_celle() {
        let (mut app, a, m, m2) = app2();
        let r = midi(&mut app, "A", PPQ * 4);
        put(&mut app, 0, m, r);
        let r = midi(&mut app, "B", PPQ * 4);
        put(&mut app, 2, m2, r);
        // Sposta.
        assert_eq!(move_cells(&mut app, &[(0, m)], (0, m), (1, m), false, false), vec![(1, m)]);
        assert!(cell_content(&app.project, 0, m).is_none());
        // Copia (Alt).
        move_cells(&mut app, &[(1, m)], (1, m), (3, m), true, false);
        assert!(cell_content(&app.project, 1, m).is_some() && cell_content(&app.project, 3, m).is_some());
        assert_ne!(cell_content(&app.project, 1, m).unwrap().id, cell_content(&app.project, 3, m).unwrap().id);
        // Scambia (Ctrl).
        move_cells(&mut app, &[(1, m)], (1, m), (2, m2), false, true);
        assert_eq!(cell_content(&app.project, 2, m2).unwrap().name, "A");
        assert_eq!(cell_content(&app.project, 1, m).unwrap().name, "B");
        // Tipo diverso (audio): non si sposta.
        assert!(move_cells(&mut app, &[(1, m)], (1, m), (1, a), false, false).is_empty());
    }

    #[test]
    fn cella_nell_area_tracce_e_regioni_sotto_la_griglia() {
        let (mut app, a, m, _) = app2();
        let r = midi(&mut app, "A", PPQ * 4);
        put(&mut app, 0, m, r);
        let (t, rid) = cell_to_tracks(&mut app, 0, m, Some(m), PPQ * 8).unwrap();
        assert_eq!(t, m);
        assert_eq!(app.project.region_by_id(rid).unwrap().start, PPQ * 8);
        assert!(cell_content(&app.project, 0, m).is_some(), "la cella resta");
        assert!(cell_to_tracks(&mut app, 0, m, Some(a), 0).is_none(), "tipo diverso");
        let n = app.project.tracks.len();
        let (nt, _) = cell_to_tracks(&mut app, 0, m, None, 0).unwrap();
        assert_eq!(app.project.tracks.len(), n + 1);
        assert_eq!(app.project.tracks.last().unwrap().id, nt);
        // Due regioni sotto la griglia: con Maiusc una traccia ciascuna, altrimenti in fila.
        let n = app.project.tracks.len();
        let rs: Vec<(u64, u64)> = vec![(m, rid), (m, rid)];
        let got = regions_below_grid(&mut app, 1, &rs, true);
        assert_eq!(app.project.tracks.len(), n + 2);
        assert_eq!(got.iter().map(|x| x.0).collect::<Vec<_>>(), vec![1, 1]);
        let got = regions_below_grid(&mut app, 1, &rs, false);
        assert_eq!(app.project.tracks.len(), n + 3);
        assert_eq!(got, vec![(1, got[0].1), (2, got[0].1)]);
    }

    #[test]
    fn copia_in_scena_secondo_la_selezione() {
        let (mut app, _a, m, m2) = app2();
        let tpb = app.project.ticks_per_bar();
        for (t, at) in [(m, 0), (m2, tpb * 2)] {
            let id = app.project.alloc_id();
            let mut r = Region::new(id, "R".to_string(), at, tpb * 4, Vec::new());
            for k in 0..8 {
                r.notes.push(engine::Note { pitch: 60, velocity: 90, start: k * PPQ * 2, length: PPQ, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
            }
            app.project.track_mut(t).unwrap().regions.push(r);
        }
        // Ciclo: misure 3–4 di ogni traccia nella prima scena vuota.
        app.project.loop_enabled = true;
        app.project.loop_start = tpb * 2;
        app.project.loop_end = tpb * 4;
        assert_eq!(copy_source(&app), CopySource::Cycle);
        assert_eq!(copy_to_scene(&mut app), vec![0]);
        let c = cell_content(&app.project, 0, m).unwrap();
        assert_eq!(c.length, tpb * 2);
        assert_eq!(c.notes.len(), 4);
        assert!(cell_content(&app.project, 0, m2).is_some());
        // Marcatori di arrangiamento (ciclo spento, niente selezione): una scena ciascuno.
        app.project.loop_enabled = false;
        app.project.add_section("Strofa", [1, 2, 3]);
        app.project.add_section("Ritornello", [1, 2, 3]);
        let secs: Vec<(u64, u64)> = app.project.sections.iter().map(|s| (s.start, s.length)).collect();
        assert_eq!(copy_source(&app), CopySource::ArrangeMarkers);
        let got = copy_to_scene(&mut app);
        assert_eq!(got.len(), secs.iter().filter(|(s, _)| *s < tpb * 6).count(), "{secs:?}");
        assert_eq!(app.project.live_grid.scenes[got[0]].name, "Strofa");
        // Selezione a cornice: solo la traccia indicata.
        app.marquee = Some(crate::app::MarqueeSel { start: 0, end: tpb, tracks: vec![m] });
        let got = copy_to_scene(&mut app);
        assert_eq!(got.len(), 1);
        assert!(cell_content(&app.project, got[0], m).is_some() && cell_content(&app.project, got[0], m2).is_none());
    }

    #[test]
    fn pausa_ripresa_e_interruzione_griglia() {
        let (mut app, _a, m, m2) = app2();
        for t in [m, m2] {
            let r = midi(&mut app, "A", PPQ * 4);
            put(&mut app, 0, t, r);
        }
        // A trasporto fermo trigger_cell avvia il trasporto: si lavora sullo stato.
        app.ll_play.insert(m, LivePlay { scene: 0, start: 0, stop: None, next: None, offset: 0, next_offset: 0 });
        app.ll_play.insert(m2, LivePlay { scene: 0, start: 0, stop: None, next: None, offset: 0, next_offset: 0 });
        app.ll_cells_active.extend([m, m2]);
        pause_or_resume(&mut app, m);
        assert!(app.ll.paused.contains_key(&m) && app.ll_regions_pending.contains(&m));
        // Interruzione griglia: ferma e mette in coda, il secondo clic toglie dalla coda.
        app.ll_play.clear();
        app.ll_play.insert(m2, LivePlay { scene: 0, start: 0, stop: None, next: None, offset: 0, next_offset: 0 });
        grid_stop(&mut app);
        assert!(app.ll_queue.contains(&(0, m2)));
        app.ll_play.clear();
        grid_stop(&mut app);
        assert!(!app.ll_queue.contains(&(0, m2)));
        // Riprendi dalla posizione d'interruzione.
        app.ll_stop_pos.insert((0, m), PPQ * 3);
        resume_track(&mut app, m);
        assert_eq!(app.ll_play.get(&m).map(|l| l.offset), Some(PPQ * 3));
        assert!(!app.ll.paused.contains_key(&m));
    }

    #[test]
    fn loop_della_cella_avanti_e_indietro_e_marcatori() {
        let (mut app, _a, m, _) = app2();
        let r = midi(&mut app, "A", PPQ * 16);
        put(&mut app, 0, m, r);
        cell_mut(&mut app, 0, m).unwrap().opts.loop_len = PPQ * 4;
        assert!(move_cell_loop(&mut app, 0, m, true));
        let o = cell(&app.project, 0, m).unwrap().opts.clone();
        assert_eq!((o.loop_start, o.loop_len, o.start), (PPQ * 4, PPQ * 4, PPQ * 4));
        assert!(move_cell_loop(&mut app, 0, m, false));
        assert!(!move_cell_loop(&mut app, 0, m, false), "non prima dell'inizio");
        set_cell_marker(&mut app, 0, m, 1, PPQ);
        set_cell_marker(&mut app, 0, m, 2, PPQ * 3);
        set_cell_marker(&mut app, 0, m, 0, PPQ * 2);
        let o = cell(&app.project, 0, m).unwrap().opts.clone();
        assert_eq!((o.loop_start, o.loop_len, o.start), (PPQ, PPQ * 2, PPQ * 2));
    }

    #[test]
    fn scene_dal_bordo_e_selezioni() {
        let (mut app, _a, m, _) = app2();
        set_scene_count(&mut app, 12);
        assert_eq!(app.project.live_grid.scenes.len(), 12);
        let r = midi(&mut app, "A", PPQ * 4);
        put(&mut app, 9, m, r);
        set_scene_count(&mut app, 3);
        assert_eq!(app.project.live_grid.scenes.len(), 10, "le scene con celle restano");
        cell_mut(&mut app, 9, m).unwrap().opts.mute = true;
        select_muted(&mut app);
        assert_eq!(app.ll_multi, vec![(9, m)]);
        select_empty(&mut app);
        assert!(!app.ll_multi.contains(&(9, m)) && app.ll_multi.contains(&(0, m)));
        app.ll_multi = vec![(9, m)];
        mute_tool(&mut app, 9, m);
        assert!(!cell(&app.project, 9, m).unwrap().opts.mute);
    }

    // ---------------------------------------------------------------- sessione 26

    #[test]
    fn trasduttore_smart_parte_subito_se_in_leggero_ritardo() {
        let (mut app, _a, m, _) = app2();
        let r = midi(&mut app, "A", PPQ * 16);
        put(&mut app, 0, m, r);
        let tpb = app.project.ticks_per_bar();
        app.project.live_grid.quantize = 0; // 1 misura
        let pos = tpb + PPQ / 2;
        // Spento: la cella aspetta la misura successiva e parte dall'inizio.
        assert_eq!(ll::plan_start(&app, 0, m, pos), (tpb * 2, 0));
        // Acceso: parte subito, avanti di mezzo battito come se fosse partita alla misura 2.
        app.project.live_grid.smart_pickup = true;
        assert_eq!(ll::plan_start(&app, 0, m, pos), (pos, PPQ / 2));
        // Troppo in ritardo (oltre un quarto dell'intervallo): misura successiva.
        assert_eq!(ll::plan_start(&app, 0, m, tpb + PPQ * 2), (tpb * 2, 0));
        // I progetti vecchi con «Trasduttore smart» come valore (15) diventano la spunta.
        app.project.live_grid.smart_pickup = false;
        app.project.live_grid.quantize = 15;
        ll::migrate(&mut app);
        assert!(app.project.live_grid.smart_pickup && app.project.live_grid.quantize == 0);
    }

    #[test]
    fn cursore_dello_zoom_griglia() {
        let (mut app, ..) = app2();
        let base = ll::DEFAULT_CELL_W;
        ll::set_grid_zoom(&mut app, 3.0);
        assert_eq!(app.ll.side_w, base * 3.0);
        ll::toggle_grid_zoom(&mut app);
        assert_eq!(app.ll.side_w, base, "clic: zoom spento");
        ll::toggle_grid_zoom(&mut app);
        assert_eq!(app.ll.side_w, base * 3.0, "clic: torna il fattore scelto con il cursore");
        ll::set_grid_zoom(&mut app, 99.0);
        assert_eq!(app.ll.side_w, base * ll::ZOOM_MAX);
    }

    #[test]
    fn vista_link_segue_la_selezione() {
        let (mut app, a, m, _) = app2();
        let r = midi(&mut app, "A", PPQ * 4);
        put(&mut app, 7, m, r);
        ll::link_follow(&mut app);
        app.reveal_track = None;
        // Non attivo: nessun effetto.
        app.selected_track = Some(a);
        ll::link_follow(&mut app);
        assert_eq!(app.reveal_track, None);
        // Stesso livello: l'area tracce mostra la traccia selezionata altrove.
        app.ll.link = 1;
        app.selected_track = Some(m);
        ll::link_follow(&mut app);
        assert_eq!(app.reveal_track, Some(m));
        // Contenuto: la griglia scorre fino alla cella selezionata (scena 8).
        app.ll.link = 2;
        app.ll.sx = 0.0;
        let rid = cell_content(&app.project, 7, m).unwrap().id;
        app.selected_region = Some((m, rid));
        ll::link_follow(&mut app);
        assert!(app.ll.sx > 0.0 && app.ll.sx + app.ll.side_vis >= 8.0 * ll::cell_w(&app));
    }

    #[test]
    fn menu_della_cartella_di_registrazioni() {
        let (mut app, _a, m, _) = app2();
        let r = midi(&mut app, "C", PPQ * 4);
        put(&mut app, 0, m, r);
        for k in 0..2 {
            let x = midi(&mut app, &format!("T{k}"), PPQ * 4);
            cell_mut(&mut app, 0, m).unwrap().takes.push(x);
        }
        let mut rec = crate::menumodel::Mb::rec();
        take_mb(&mut app, &mut rec, 0, m);
        let titles: Vec<String> = rec.rec.iter().filter(|n| !n.sep).map(|n| n.title.clone()).collect();
        assert_eq!(titles, ["T0", "T1", "C", "Rinomina registrazione", "Elimina registrazione", "Appiattisci", "Copia registrazione in", "Sposta registrazione in", "Estrai cella registrazione in"]);
        assert!(rec.rec[2].mark, "registrazione attiva spuntata");
        let pick = |app: &mut SonoraApp, path: &[&str]| {
            let mut mb = crate::menumodel::Mb::pick(path);
            take_mb(app, &mut mb, 0, m);
            assert!(mb.hit, "{path:?}");
        };
        pick(&mut app, &["T0"]);
        assert_eq!(cell_content(&app.project, 0, m).unwrap().name, "T0");
        pick(&mut app, &["Copia registrazione in", "Cella vuota successiva a destra"]);
        assert!(cell_content(&app.project, 1, m).is_some());
        pick(&mut app, &["Rinomina registrazione"]);
        assert_eq!(app.ll.take_rename.as_ref().map(|x| x.2.clone()), Some("T0".to_string()));
        pick(&mut app, &["Appiattisci"]);
        assert_eq!(take_list(&app, 0, m), vec!["T0"]);
    }

    /// Sessione 28: strumento Zoom sulla griglia (manuale 13 p. 720). Il riquadro di due scene su
    /// quattro raddoppia la larghezza delle celle e porta il suo bordo sinistro al bordo della
    /// griglia; il clic su una cella vuota torna allo zoom di prima.
    #[test]
    fn strumento_zoom_sulla_griglia() {
        use eframe::egui::{pos2, vec2, Rect};
        let (mut app, _a, m, _m2) = app2();
        app.show_live_loops = true;
        let cw = crate::liveloops::cell_w(&app);
        for s in 0..4 {
            app.ll_cell_rects.push((Rect::from_min_size(pos2(cw * s as f32, 0.0), vec2(cw, 62.0)), s, m));
        }
        let (w0, sx0) = (app.ll.side_w, app.ll.sx);
        zoom_rect(&mut app, Rect::from_min_max(pos2(cw, 10.0), pos2(cw * 3.0, 11.0)));
        assert!((app.ll.side_w - w0 * 2.0).abs() < 0.01, "{}", app.ll.side_w);
        assert!((app.ll.sx - cw * 2.0).abs() < 0.01, "{}", app.ll.sx);
        zoom_back(&mut app);
        assert_eq!((app.ll.side_w, app.ll.sx), (w0, sx0));
    }

    #[test]
    fn trascinamento_e_selezione_a_cornice_delle_celle() {
        use eframe::egui::{pos2, vec2, Rect};
        let (mut app, _a, m, m2) = app2();
        app.show_live_loops = true;
        let r = midi(&mut app, "A", PPQ * 4);
        put(&mut app, 0, m, r);
        let r = midi(&mut app, "B", PPQ * 4);
        put(&mut app, 1, m2, r);
        // Rettangoli delle celle come nel fotogramma: scena s a x = 68·s, riga m a y 0, m2 a y 65.
        for (row, t) in [(0.0, m), (65.0, m2)] {
            for s in 0..4 {
                app.ll_cell_rects.push((Rect::from_min_size(pos2(68.0 * s as f32, row), vec2(65.0, 62.0)), s, t));
            }
        }
        // Selezione a cornice dalla cella vuota (2, m) fino a (0, m2): prende A e B.
        marquee_cells(&mut app, Rect::from_two_pos(pos2(150.0, 10.0), pos2(10.0, 100.0)), false);
        assert_eq!(app.ll_multi.len(), 2);
        // Trascinamento di A sulla cella (3, m): spostata; con Alt copiata.
        let d = CellDrag { cells: vec![(0, m)], grab: (0, m) };
        assert!(drop_cells(&mut app, &d, pos2(68.0 * 3.0 + 10.0, 10.0), false, false));
        assert!(cell_content(&app.project, 0, m).is_none() && cell_content(&app.project, 3, m).is_some());
        let d = CellDrag { cells: vec![(3, m)], grab: (3, m) };
        assert!(drop_cells(&mut app, &d, pos2(68.0 * 2.0 + 10.0, 10.0), true, false));
        assert!(cell_content(&app.project, 3, m).is_some() && cell_content(&app.project, 2, m).is_some());
        // Sulle corsie dell'area tracce: regione alla battuta sotto il puntatore.
        let view = crate::timeline::View { left: 500.0, ppt: 0.05, scroll: 0.0 };
        let lanes = Rect::from_min_max(pos2(500.0, 0.0), pos2(1500.0, 400.0));
        app.ll.tl_geo = Some((lanes, vec![(m, Rect::from_min_max(pos2(500.0, 0.0), pos2(1500.0, 65.0)))], view));
        let tpb = app.project.ticks_per_bar();
        let x = view.x((tpb * 2 + PPQ) as f64);
        assert!(drop_cells(&mut app, &CellDrag { cells: vec![(2, m)], grab: (2, m) }, pos2(x, 20.0), false, false));
        assert!(app.project.track(m).unwrap().regions.iter().any(|r| r.start == tpb * 2));
        // Sotto l'ultima traccia: nuova traccia.
        let n = app.project.tracks.len();
        assert!(drop_cells(&mut app, &CellDrag { cells: vec![(2, m)], grab: (2, m) }, pos2(x, 300.0), false, false));
        assert_eq!(app.project.tracks.len(), n + 1);
        // Bordo dell'ultima scena: 12 scene trascinandolo a 12 colonne.
        assert_eq!(scenes_for_edge(0.0, 0.0, 68.0, 68.0 * 12.0 + 20.0), 12);
    }

    #[test]
    fn righello_dell_editor_della_cella() {
        let (mut app, _a, m, _) = app2();
        let r = midi(&mut app, "A", PPQ * 16);
        put(&mut app, 0, m, r);
        let pick = |app: &mut SonoraApp, item: &str, at: u64| {
            let mut mb = crate::menumodel::Mb::pick(&[item]);
            cell_ruler_mb(app, &mut mb, 0, m, at);
            assert!(mb.hit, "{item}");
        };
        pick(&mut app, "Imposta inizio loop qui", PPQ * 4);
        pick(&mut app, "Imposta fine loop qui", PPQ * 8);
        pick(&mut app, "Imposta posizione d’inizio qui", PPQ * 2);
        let o = cell(&app.project, 0, m).unwrap().opts.clone();
        assert_eq!((o.start, o.loop_start, o.loop_len), (PPQ * 2, PPQ * 4, PPQ * 4));
        pick(&mut app, "Sposta loop avanti della lunghezza del loop", 0);
        assert_eq!(cell(&app.project, 0, m).unwrap().opts.loop_start, PPQ * 8);
    }

    #[test]
    fn valori_di_default_delle_celle_per_tipo() {
        let (mut app, a, m, _) = app2();
        let tpb = app.project.ticks_per_bar();
        app.project.live_grid.midi_defaults.cell_len = tpb * 2;
        app.project.live_grid.midi_defaults.quantize = PPQ / 4;
        app.project.live_grid.audio_defaults.rec_len_mode = 2;
        let r = midi(&mut app, "A", PPQ * 4);
        put(&mut app, 0, m, r);
        let o = cell(&app.project, 0, m).unwrap().opts.clone();
        assert_eq!((o.cell_len, o.quantize), (tpb * 2, PPQ / 4));
        // Cella audio non ancora creata: la registrazione usa i default audio (Lunghezza cella).
        assert_eq!(ll::rec_opts(&app, 3, a).rec_len_mode, 2);
        assert_eq!(ll::rec_opts(&app, 3, m).rec_len_mode, 0);
    }

    #[test]
    fn normalizza_guadagno_cella() {
        let wav = std::path::Path::new("/home/claude/sonora/tono.wav");
        if !wav.exists() {
            return;
        }
        let (mut app, a, _m, _) = app2();
        assert!(crate::llmenus::add_audio_path(&mut app, 0, a, wav));
        app.ll_multi = vec![(0, a)];
        app.ll_selected_cell = Some((0, a));
        app.ll.focus = true;
        app.kfocus = "live_loops";
        assert_eq!(audio_cells(&app), vec![(0, a)]);
        open_normalize_cells(&mut app);
        assert!(app.arr.normalize.as_ref().is_some_and(|d| d.cells == vec![(0, a)]));
        normalize_cells(&mut app, &[(0, a)], 2, false, -6.0);
        let r = cell_content(&app.project, 0, a).unwrap();
        let (pk, _) = crate::arrcmds::region_levels(&app, r).unwrap();
        let g = r.audio.as_ref().unwrap().gain_db;
        assert!((20.0 * pk.log10() + g - -6.0).abs() < 0.01, "picco normalizzato a -6 dB ({g})");
    }

    #[test]
    fn importa_griglia_live_loops_con_le_celle() {
        let (mut src, _a, m, _) = app2();
        let r = midi(&mut src, "A", PPQ * 4);
        put(&mut src, 2, m, r);
        let dir = std::env::temp_dir().join("sonora_ll_import");
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("griglia.sonora");
        std::fs::write(&f, src.project.to_json()).unwrap();
        let (mut app, ..) = app2();
        let n = app.project.tracks.len();
        assert!(app.import_live_loops_grid_from(&f));
        assert_eq!(app.project.tracks.len(), n + 3);
        let nt = app.project.tracks[n + 1].id;
        assert_eq!(cell_content(&app.project, 2, nt).map(|r| r.name.clone()), Some("A".into()));
        assert!(app.project.tracks[n + 1].regions.is_empty(), "senza le regioni dell'area tracce");
    }

    /// Progetto delle prove a schermo della sessione 26 (`SONORA_FIXTURE_LL26=percorso`): Audio 1 e
    /// due strumenti; cella MIDI con 3 registrazioni (scena 1), cella con automazione (scena 2),
    /// 10 scene.
    #[test]
    fn fixture_ll26() {
        let Ok(path) = std::env::var("SONORA_FIXTURE_LL26") else { return };
        let (mut app, _a, m, m2) = app2();
        let r = midi(&mut app, "Basso", PPQ * 8);
        put(&mut app, 0, m, r);
        for k in 0..2 {
            let x = midi(&mut app, &format!("Basso {}", k + 1), PPQ * 8);
            cell_mut(&mut app, 0, m).unwrap().takes.push(x);
        }
        let mut r = midi(&mut app, "Pad", PPQ * 16);
        r.automation.push(engine::AutoLane { param: engine::AutoParam::Volume, points: vec![engine::AutoPoint::new(0, 0.5), engine::AutoPoint::new(PPQ * 8, 0.8)] });
        put(&mut app, 1, m2, r);
        let r = midi(&mut app, "Arpa", PPQ * 4);
        put(&mut app, 2, m, r);
        set_scene_count(&mut app, 10);
        std::fs::write(path, app.project.to_json()).unwrap();
    }

    /// Registrazione della performance (manuale «Record a Live Loops performance»): il tratto
    /// suonato dalle celle diventa regioni nell'area tracce fino alla testina.
    #[test]
    fn registrazione_della_performance_nell_area_tracce() {
        let (mut app, _a, m, _) = app2();
        let r = midi(&mut app, "A", PPQ * 4);
        put(&mut app, 0, m, r);
        let tpb = app.project.ticks_per_bar();
        app.ll_perf_recording = true;
        app.ll_perf_from = 0;
        app.ll_play.insert(m, LivePlay { scene: 0, start: 0, stop: None, next: None, offset: 0, next_offset: 0 });
        ll::finish_performance_recording(&mut app, tpb * 2);
        let regs = &app.project.track(m).unwrap().regions;
        assert!(!regs.is_empty() && !app.ll_perf_recording);
        assert_eq!(regs.iter().map(|r| r.start).min(), Some(0));
        // La cella in loop diventa una regione in loop fino alla testina.
        assert_eq!(regs.iter().map(|r| r.start + if r.looped { r.loop_len.max(r.length) } else { r.length }).max(), Some(tpb * 2));
    }

    /// Alt+Invio di nuovo: le celle in coda escono dalla coda (manuale «Queue cells and scenes»).
    #[test]
    fn togli_dalla_coda() {
        let (mut app, _a, m, m2) = app2();
        for t in [m, m2] {
            let r = midi(&mut app, "A", PPQ * 4);
            put(&mut app, 0, t, r);
        }
        ll::queue_scene(&mut app, 0);
        assert_eq!(app.ll_queue.len(), 2);
        for (s, t) in app.ll_queue.clone() {
            ll::dequeue(&mut app, s, t);
        }
        assert!(app.ll_queue.is_empty());
    }
}
