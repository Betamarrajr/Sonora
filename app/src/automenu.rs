//! Comandi del menu Mix sull'automazione di traccia (Crea automazione traccia ▸, Elimina
//! automazione ▸, Sposta automazione traccia con regioni, Seleziona automaticamente automazione
//! in modalità Read), come in Logic Pro 12.

use eframe::egui;
use engine::{AutoMode, AutoParam, AutoPoint, Project};

use crate::app::SonoraApp;

/// Valore della corsia (o del controllo, se la corsia è vuota) al tick indicato.
fn value_at(app: &SonoraApp, track: u64, p: AutoParam, tick: u64) -> Option<f32> {
    let t = app.project.track(track)?;
    t.lane(p).and_then(|l| l.value_at(tick as f64)).or_else(|| Some(crate::automation::current_value(app, t, p)))
}

/// Inserisce un punto (sostituisce quello allo stesso tick).
fn put(app: &mut SonoraApp, track: u64, p: AutoParam, tick: u64, v: f32) {
    if let Some(t) = app.project.track_mut(track) {
        let l = t.lane_mut(p);
        l.points.retain(|x| x.tick != tick);
        l.points.push(AutoPoint::new(tick, v));
        l.sort();
    }
}

/// Parametro mostrato nella corsia della traccia (Volume se nessuno).
pub fn visible(app: &SonoraApp, track: u64) -> AutoParam {
    app.project.track(track).and_then(|t| t.auto_show).unwrap_or(AutoParam::Volume)
}

/// Punti ai tick indicati con il valore attuale della curva, letto prima di scrivere.
fn points_at(app: &mut SonoraApp, track: u64, p: AutoParam, ticks: &[u64]) {
    let vals: Vec<(u64, Option<f32>)> = ticks.iter().map(|&k| (k, value_at(app, track, p, k))).collect();
    for (k, v) in vals {
        if let Some(v) = v {
            put(app, track, p, k, v);
        }
    }
}

/// Mix ▸ Crea automazione traccia ▸ (k = indice della voce, come nel menu di Logic).
pub fn create_track_automation(app: &mut SonoraApp, k: u8) {
    match k {
        // Ai bordi delle regioni selezionate, per il parametro visibile della loro traccia.
        0 | 1 => {
            let regs: Vec<(u64, u64, u64)> = app
                .selected_region_ids()
                .into_iter()
                .filter_map(|id| {
                    let t = app.track_of_region(id)?;
                    let r = app.region_ref(id)?;
                    Some((t, r.start, r.start + r.length))
                })
                .collect();
            if regs.is_empty() {
                app.status = engine::lang::tx("Seleziona una o più regioni", "Select one or more regions").into();
                return;
            }
            for (t, s, e) in regs {
                let p = visible(app, t);
                let ticks: Vec<u64> = if k == 0 { vec![s, e] } else { vec![s.saturating_sub(1), s, e.saturating_sub(1), e] };
                points_at(app, t, p, &ticks);
                if let Some(tr) = app.project.track_mut(t) {
                    tr.auto_show = Some(p);
                }
            }
            app.show_automation = true;
        }
        // Alla testina (1 punto) o ai localizzatori (2 punti), per volume, panning e mandate o
        // per il parametro visibile, sulle tracce selezionate.
        2..=5 => {
            let pos = app.position().max(0.0) as u64;
            let ticks: Vec<u64> = if k % 2 == 0 {
                vec![pos]
            } else if app.project.loop_end > app.project.loop_start {
                vec![app.project.loop_start, app.project.loop_end]
            } else {
                vec![pos, pos + app.project.ticks_per_bar()]
            };
            for t in app.selected_tracks() {
                let params: Vec<AutoParam> = if k <= 3 {
                    let mut v = vec![AutoParam::Volume, AutoParam::Pan];
                    if let Some(tr) = app.project.track(t) {
                        v.extend(tr.sends.iter().map(|s| AutoParam::Send(s.bus)));
                    }
                    v
                } else {
                    vec![visible(app, t)]
                };
                for p in params {
                    points_at(app, t, p, &ticks);
                }
            }
            app.show_automation = true;
        }
        // Dissolvenza in uscita sul volume dell'uscita principale: sull'area del ciclo, oppure
        // sulle ultime 4 misure del progetto.
        _ => {
            let (a, b) = if app.project.loop_enabled && app.project.loop_end > app.project.loop_start {
                (app.project.loop_start, app.project.loop_end)
            } else {
                let end = app.project.end_tick().max(app.project.ticks_per_bar() * 4);
                (end.saturating_sub(app.project.ticks_per_bar() * 4), end)
            };
            let from = app.project.master_volume_db;
            let lane = app.project.master_automation.get_or_insert_with(|| engine::AutoLane { param: AutoParam::Volume, points: Vec::new() });
            lane.points.retain(|p| p.tick < a || p.tick > b);
            lane.points.push(AutoPoint::new(a, from));
            lane.points.push(AutoPoint::new(b, -60.0));
            lane.sort();
            app.show_automation = true;
            app.status = engine::lang::tx("Dissolvenza in uscita creata sull’uscita principale", "Fade-out created on the main output").into();
        }
    }
}

/// Mix ▸ Elimina automazione ▸ (k = indice della voce).
pub fn delete_automation(app: &mut SonoraApp, k: u8) {
    let sel = app.selected_tracks();
    match k {
        0 => {
            for t in sel {
                let p = visible(app, t);
                if let Some(tr) = app.project.track_mut(t) {
                    tr.automation.retain(|l| l.param != p);
                }
            }
        }
        1 => {
            for t in sel {
                if let Some(tr) = app.project.track_mut(t) {
                    tr.automation.clear();
                }
            }
        }
        // Non collegata: parametri di plug-in tolti o mandate che non esistono più.
        2 => {
            for t in sel {
                let Some(tr) = app.project.track(t) else { continue };
                let uids: Vec<u64> = crate::automation::track_plugins(tr).into_iter().map(|(u, _)| u).collect();
                let buses: Vec<u8> = tr.sends.iter().map(|s| s.bus).collect();
                if let Some(tr) = app.project.track_mut(t) {
                    tr.automation.retain(|l| match l.param {
                        AutoParam::Plugin { uid, .. } => uids.contains(&uid),
                        AutoParam::Send(b) => buses.contains(&b),
                        _ => true,
                    });
                }
            }
        }
        // Ridondanti: punti allineati che non cambiano la curva.
        3 => {
            for t in sel {
                if let Some(tr) = app.project.track_mut(t) {
                    for l in &mut tr.automation {
                        l.thin(1e-4);
                    }
                }
            }
        }
        _ => {
            crate::msgbox::yes_no(app, engine::lang::tx("Eliminare tutte le automazioni di tutte le tracce?", "Delete all automation on all tracks?"), |a, yes| {
                if yes {
                    for tr in &mut a.project.tracks {
                        tr.automation.clear();
                    }
                    a.project.master_automation = None;
                }
            });
        }
    }
}

/// Posizioni delle regioni: (id, traccia, inizio, lunghezza).
pub type RegionPos = Vec<(u64, u64, u64, u64)>;

fn positions(p: &Project) -> RegionPos {
    p.tracks.iter().flat_map(|t| t.regions.iter().map(move |r| (r.id, t.id, r.start, r.length))).collect()
}

/// A ogni frame: l'automazione segue le regioni spostate (se l'opzione è attiva) e, in modalità
/// Read, la corsia mostra il parametro appena toccato (se l'opzione è attiva).
pub fn follow(app: &mut SonoraApp, ctx: &egui::Context, before: &Project) {
    let down = ctx.input(|i| i.pointer.any_down());
    if app.editing.auto_select_read && app.show_automation && down {
        for k in 0..app.project.tracks.len() {
            let t = &app.project.tracks[k];
            if t.auto_mode != AutoMode::Read {
                continue;
            }
            let Some(old) = before.tracks.iter().find(|x| x.id == t.id) else { continue };
            if let Some(p) = crate::automation::changed_params(old, t).into_iter().next() {
                app.project.tracks[k].auto_show = Some(p);
            }
        }
    }
    if !app.project.settings.move_automation_with_regions {
        app.move_auto_snap = None;
        return;
    }
    if down {
        if app.move_auto_snap.is_none() {
            app.move_auto_snap = Some(positions(before));
        }
        return;
    }
    let old = app.move_auto_snap.take().unwrap_or_else(|| positions(before));
    let now = positions(&app.project);
    let moves: Vec<((u64, u64, u64), (u64, u64))> = now
        .iter()
        .filter_map(|&(id, t, s, len)| {
            let &(_, ot, os, olen) = old.iter().find(|o| o.0 == id)?;
            (olen == len && (ot != t || os != s)).then_some(((ot, os, len), (t, s)))
        })
        .collect();
    if moves.is_empty() {
        return;
    }
    // Prima si estraggono tutti i punti, poi si scrivono: più regioni si possono scambiare.
    let mut lifted: Vec<(u64, AutoParam, Vec<AutoPoint>)> = Vec::new();
    for &((ot, os, len), (t, s)) in &moves {
        let Some(tr) = app.project.track_mut(ot) else { continue };
        for l in &mut tr.automation {
            let inside: Vec<AutoPoint> = l.points.iter().copied().filter(|p| p.tick >= os && p.tick < os + len).collect();
            if inside.is_empty() {
                continue;
            }
            l.points.retain(|p| p.tick < os || p.tick >= os + len);
            let moved = inside.into_iter().map(|mut p| {
                p.tick = p.tick - os + s;
                p
            });
            lifted.push((t, l.param, moved.collect()));
        }
    }
    for &(_, (t, s)) in &moves {
        let len = moves.iter().find(|m| m.1 == (t, s)).map(|m| m.0 .2).unwrap_or(0);
        if let Some(tr) = app.project.track_mut(t) {
            for l in &mut tr.automation {
                if lifted.iter().any(|x| x.0 == t && x.1 == l.param) {
                    l.points.retain(|p| p.tick < s || p.tick >= s + len);
                }
            }
        }
    }
    for (t, p, pts) in lifted {
        if let Some(tr) = app.project.track_mut(t) {
            let l = tr.lane_mut(p);
            l.points.extend(pts);
            l.sort();
        }
    }
}
