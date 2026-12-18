//! Trascina (Drag) dell'area tracce, come in Logic: Sovrapposizione, Nessuna sovrapposizione,
//! Dissolvenza incrociata, Ridistribuzione D e Ridistribuzione S. Le regole vengono applicate
//! quando si rilascia una regione spostata o ridimensionata e quando si eliminano regioni.

use engine::Region;

use crate::app::{DragMode, SonoraApp};

/// Accorcia (o allunga) una regione mantenendo coerente la parte audio.
pub fn set_region_len(app: &mut SonoraApp, id: u64, new_len: u64) {
    let new_len = new_len.max(1);
    let Some(r) = app.region_ref(id).cloned() else { return };
    if let Some(c) = &r.audio {
        if let Some(f) = app.project.audio_file(c.file).cloned() {
            let p = &app.project;
            let secs = p.tick_to_seconds((r.start + new_len) as f64) - p.tick_to_seconds(r.start as f64);
            let src_end = c.to_src(c.to_play(c.offset as f64) + secs * f.sample_rate as f64);
            let frames = ((src_end - c.offset as f64).round().max(1.0) as u64).min(f.frames.saturating_sub(c.offset).max(1));
            if let Some(g) = app.region_mut(id) {
                g.length = new_len;
                if let Some(gc) = g.audio.as_mut() {
                    gc.frames = frames;
                }
            }
            return;
        }
    }
    if let Some(g) = app.region_mut(id) {
        g.length = new_len;
    }
}

/// Regioni della traccia ordinate per inizio: (id, inizio, fine).
fn spans(app: &SonoraApp, track: u64) -> Vec<(u64, u64, u64)> {
    let mut v: Vec<(u64, u64, u64)> = app.project.track(track).map(|t| t.regions.iter().map(|r: &Region| (r.id, r.start, r.end())).collect()).unwrap_or_default();
    v.sort_by_key(|x| (x.1, x.0));
    v
}

fn set_start(app: &mut SonoraApp, id: u64, start: u64) {
    if let Some(g) = app.region_mut(id) {
        g.start = start;
    }
}

/// Dopo uno spostamento: `moved` = regioni spostate con la loro posizione di partenza.
pub fn after_move(app: &mut SonoraApp, moved: &[(u64, u64)]) {
    let mode = app.drag_mode;
    let ids: Vec<u64> = moved.iter().map(|m| m.0).collect();
    let mut tracks: Vec<u64> = ids.iter().filter_map(|&id| app.track_of_region(id)).collect();
    tracks.sort_unstable();
    tracks.dedup();
    match mode {
        DragMode::Overlap => {}
        DragMode::NoOverlap | DragMode::XFade => {
            for t in tracks {
                resolve_overlaps(app, t, mode == DragMode::XFade);
            }
        }
        DragMode::ShuffleL | DragMode::ShuffleR => {
            for &(id, orig) in moved {
                let Some(t) = app.track_of_region(id) else { continue };
                let Some(r) = app.region_ref(id).cloned() else { continue };
                let others: Vec<(u64, u64, u64)> = spans(app, t).into_iter().filter(|x| !ids.contains(&x.0)).collect();
                // Trascinata sopra un'altra regione: le due si scambiano di posto.
                if let Some(&(o, os, oe)) = others.iter().find(|x| r.start < x.2 && r.end() > x.1) {
                    if r.start >= orig {
                        // Verso destra: l'altra prende il posto di partenza, questa va dopo.
                        set_start(app, o, orig);
                        set_start(app, id, orig + (oe - os));
                    } else {
                        set_start(app, id, os);
                        set_start(app, o, os + r.length);
                    }
                    continue;
                }
                if mode == DragMode::ShuffleL {
                    // L'inizio si allinea alla fine della regione precedente.
                    let prev_end = others.iter().filter(|x| x.2 <= r.start).map(|x| x.2).max().unwrap_or(0);
                    set_start(app, id, prev_end);
                } else {
                    // La fine si allinea all'inizio della regione successiva.
                    if let Some(next) = others.iter().filter(|x| x.1 >= r.end()).map(|x| x.1).min() {
                        set_start(app, id, next.saturating_sub(r.length));
                    }
                }
            }
        }
    }
}

/// Nessuna sovrapposizione: la regione a sinistra (precedente) viene accorciata. Con la
/// dissolvenza incrociata le regioni audio sovrapposte si incrociano sulla parte comune.
pub(crate) fn resolve_overlaps(app: &mut SonoraApp, track: u64, xfade: bool) {
    let v = spans(app, track);
    for i in 0..v.len() {
        for j in i + 1..v.len() {
            let (a, a_s, a_e) = v[i];
            let (b, b_s, _) = v[j];
            if b_s >= a_e || b_s < a_s {
                continue;
            }
            let audio = |id: u64| app.region_ref(id).is_some_and(|r| r.audio.is_some());
            if xfade && audio(a) && audio(b) {
                let p = &app.project;
                let ms = ((p.tick_to_seconds(a_e as f64) - p.tick_to_seconds(b_s as f64)) * 1000.0).max(0.0) as f32;
                if let Some(c) = app.region_mut(a).and_then(|g| g.audio.as_mut()) {
                    c.fade_out_ms = ms;
                }
                if let Some(c) = app.region_mut(b).and_then(|g| g.audio.as_mut()) {
                    c.fade_in_ms = ms;
                }
            } else if b_s > a_s {
                set_region_len(app, a, b_s - a_s);
            }
        }
    }
}

/// Dopo un ridimensionamento del bordo destro (Ridistribuzione S: le successive seguono) o
/// sinistro (Ridistribuzione D: le precedenti seguono).
pub fn after_resize(app: &mut SonoraApp, id: u64, old_start: u64, old_end: u64) {
    let Some(t) = app.track_of_region(id) else { return };
    let Some(r) = app.region_ref(id).cloned() else { return };
    match app.drag_mode {
        DragMode::NoOverlap | DragMode::XFade => resolve_overlaps(app, t, app.drag_mode == DragMode::XFade),
        DragMode::ShuffleL if r.end() != old_end => {
            let d = r.end() as i64 - old_end as i64;
            for (o, s, _) in spans(app, t) {
                if o != id && s >= old_end {
                    set_start(app, o, (s as i64 + d).max(0) as u64);
                }
            }
        }
        DragMode::ShuffleR if r.start != old_start => {
            let d = r.start as i64 - old_start as i64;
            let prev: Vec<(u64, u64, u64)> = spans(app, t).into_iter().filter(|x| x.0 != id && x.2 <= old_start).collect();
            // Se le precedenti andrebbero prima dell'inizio del progetto si fermano lì.
            let min_s = prev.iter().map(|x| x.1).min().unwrap_or(0) as i64;
            let d = d.max(-min_s);
            for (o, s, _) in prev {
                set_start(app, o, (s as i64 + d).max(0) as u64);
            }
        }
        _ => {}
    }
}

/// Prima di eliminare regioni: con la ridistribuzione le altre colmano lo spazio.
pub fn before_delete(app: &mut SonoraApp, ids: &[u64]) {
    if !matches!(app.drag_mode, DragMode::ShuffleL | DragMode::ShuffleR) {
        return;
    }
    let left = app.drag_mode == DragMode::ShuffleL;
    let mut del: Vec<(u64, u64, u64)> = ids.iter().filter_map(|&id| Some((app.track_of_region(id)?, app.region_ref(id)?.start, app.region_ref(id)?.length))).collect();
    // Dalla più lontana alla più vicina, così gli spostamenti non si sommano male.
    del.sort_by_key(|x| std::cmp::Reverse(x.1));
    if !left {
        del.reverse();
    }
    for (t, s, len) in del {
        for (o, os, _) in spans(app, t) {
            if ids.contains(&o) {
                continue;
            }
            if left && os >= s {
                set_start(app, o, os.saturating_sub(len));
            } else if !left && os < s {
                set_start(app, o, os + len);
            }
        }
    }
}
