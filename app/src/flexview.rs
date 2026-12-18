//! Vista Flex nell'area tracce e nell'editor Traccia audio (Flex Time), come in Logic:
//! attacchi (transienti) e marcatori Flex sulle regioni delle tracce con Flex attivo; clic nella
//! metà superiore = un marcatore, nella metà inferiore = tre (il punto e gli attacchi vicini);
//! trascinamento = time stretch fino ai marcatori vicini (che saltano all'attacco precedente o
//! successivo se superati); Alt+trascinamento = sposta il marcatore senza stretch; doppio clic =
//! elimina; Gomma trascinata = elimina più marcatori; menu contestuali dei marcatori e della regione.

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, Ui};
use engine::lang::tx;
use engine::{AudioClip, FlexMarker, FlexNoteEdit, Region, PPQ};

use crate::app::{SonoraApp, Tool};
use crate::timeline::View;

/// Altezza dell'intestazione della regione (dove si trascina la regione).
const HEAD: f32 = 14.0;

/// La traccia ha il Flex attivo?
pub fn track_flex(app: &SonoraApp, track: u64) -> bool {
    matches!(app.project.track(track).map(|t| &t.instrument), Some(engine::Instrument::Audio(ap)) if ap.flex)
}

/// Vista Flex visibile per questa regione (Mostra Flex e Flex attivo sulla traccia).
pub fn active(app: &SonoraApp, track: u64, r: &Region) -> bool {
    app.show_flex && r.audio.is_some() && track_flex(app, track)
}

/// Conversioni tra campioni del file, posizioni riprodotte e x dello schermo.
#[derive(Clone)]
pub struct Geo {
    pub clip: AudioClip,
    pub rs: f64,
    pub sr: f64,
}

impl Geo {
    pub fn of(app: &SonoraApp, r: &Region) -> Option<Geo> {
        let clip = r.audio.clone()?;
        let sr = app.project.audio_file(clip.file)?.sample_rate.max(1) as f64;
        Some(Geo { clip, rs: app.project.tick_to_seconds(r.start as f64), sr })
    }
    /// Tick di una posizione riprodotta (campioni dall'inizio del file, dopo la mappa Flex).
    pub fn tick_of_play(&self, app: &SonoraApp, play: f64) -> f64 {
        app.project.seconds_to_tick(self.rs + (play - self.clip.to_play(self.clip.offset as f64)) / self.sr)
    }
    pub fn play_of_tick(&self, app: &SonoraApp, t: f64) -> f64 {
        self.clip.to_play(self.clip.offset as f64) + (app.project.tick_to_seconds(t) - self.rs) * self.sr
    }
    pub fn tick_of_src(&self, app: &SonoraApp, src: f64) -> f64 {
        self.tick_of_play(app, self.clip.to_play(src))
    }
}

/// Mappa del clip senza il marcatore `src` (posizione "neutra").
fn play_without(c: &AudioClip, src: u64, at: f64) -> f64 {
    let mut c = c.clone();
    c.flex_markers.retain(|m| m.src != src);
    c.to_play(at)
}

/// Attacchi del file nella porzione usata dalla regione (`None` mentre l'analisi è in corso).
fn transients(app: &mut SonoraApp, c: &AudioClip) -> Option<Vec<u64>> {
    let t = app.pool.request_transients(c.file)?.clone();
    Some(t.into_iter().map(|s| s as u64).filter(|&s| s > c.offset && s < c.offset + c.frames).collect())
}

/// Attacchi calcolati subito (per i comandi), anche se l'analisi in background non è pronta.
pub fn transients_now(app: &mut SonoraApp, c: &AudioClip) -> Vec<u64> {
    if let Some(t) = transients(app, c) {
        return t;
    }
    let Some(d) = app.pool.files.get(&c.file).map(|l| l.data.clone()) else { return Vec::new() };
    engine::flex::detect_transients(&d).into_iter().map(|s| s as u64).filter(|&s| s > c.offset && s < c.offset + c.frames).collect()
}

fn set_markers(app: &mut SonoraApp, rid: u64, mut v: Vec<FlexMarker>) {
    v.sort_by_key(|m| m.src);
    v.dedup_by_key(|m| m.src);
    if let Some(c) = app.region_mut(rid).and_then(|g| g.audio.as_mut()) {
        c.flex_markers = v;
    }
}

fn track_mode(app: &SonoraApp, r: &Region) -> Option<engine::flex::FlexMode> {
    match app.track_of_region(r.id).and_then(|t| app.project.track(t)).map(|t| &t.instrument) {
        Some(engine::Instrument::Audio(ap)) if ap.flex => Some(ap.flex_mode),
        _ => None,
    }
}

/// Note Flex Pitch del clip con il loro scostamento (centesimi) dal semitono più vicino.
fn pitch_bars(app: &mut SonoraApp, g: &Geo) -> Option<Vec<(engine::flex::PitchNote, f32)>> {
    let c = &g.clip;
    let an = app.pool.request_pitch(c.file)?;
    let notes = engine::flex::resegment(&an.0, &an.1, &c.pitch_cuts, &c.pitch_merges);
    Some(
        notes
            .into_iter()
            .filter(|n| (n.end as u64) > c.offset && (n.start as u64) < c.offset + c.frames)
            .map(|n| {
                let e = c.flex_notes.iter().find(|e| e.start == n.start as u64 && e.end == n.end as u64).map(|e| e.cents).unwrap_or(0.0);
                let s = n.pitch + (e + c.pitch_cents) / 100.0;
                let s = s + (engine::flex::scale_snap(s, c.pitch_scale) - s) * c.pitch_correction;
                let dev = (s - s.round()) * 100.0;
                (n, dev)
            })
            .collect(),
    )
}

fn bar_rect(app: &SonoraApp, g: &Geo, view: View, body: Rect, n: &engine::flex::PitchNote, dev: f32) -> Rect {
    let x0 = view.x(g.tick_of_src(app, n.start as f64));
    let x1 = view.x(g.tick_of_src(app, (n.end as u64).min(g.clip.offset + g.clip.frames) as f64)).max(x0 + 2.0);
    let zero = body.center().y;
    let h = (dev / 50.0).clamp(-1.0, 1.0) * body.height() * 0.45;
    Rect::from_min_max(pos2(x0, zero.min(zero - h)), pos2(x1, zero.max(zero - h).max(zero.min(zero - h) + 2.0)))
}

/// Disegna attacchi e marcatori Flex sulla regione.
pub fn paint(app: &mut SonoraApp, painter: &egui::Painter, r: &Region, rect: Rect, view: View) {
    let Some(g) = Geo::of(app, r) else { return };
    if track_mode(app, r) == Some(engine::flex::FlexMode::Pitch) {
        // Flex Pitch nell'area tracce: linea dell'intonazione perfetta e barre di scostamento
        // (in su = crescente, in giù = calante, ±50 centesimi).
        let body = Rect::from_min_max(pos2(rect.left(), rect.top() + HEAD), rect.max);
        let p = painter.with_clip_rect(body.intersect(painter.clip_rect()));
        p.line_segment([pos2(body.left(), body.center().y), pos2(body.right(), body.center().y)], Stroke::new(1.0, Color32::from_white_alpha(120)));
        if let Some(bars) = pitch_bars(app, &g) {
            for (n, dev) in &bars {
                let br = bar_rect(app, &g, view, body, n, *dev);
                p.rect_filled(br, CornerRadius::same(1), Color32::from_rgba_unmultiplied(255, 220, 120, 200));
            }
        }
        return;
    }
    let body = Rect::from_min_max(pos2(rect.left(), rect.top() + HEAD), rect.max);
    let p = painter.with_clip_rect(body.intersect(painter.clip_rect()));
    if let Some(tr) = transients(app, &g.clip) {
        for s in tr {
            let x = view.x(g.tick_of_src(app, s as f64));
            p.line_segment([pos2(x, body.top() + body.height() * 0.55), pos2(x, body.bottom())], Stroke::new(1.0, Color32::from_white_alpha(90)));
        }
    }
    for m in &g.clip.flex_markers {
        let x = view.x(g.tick_of_play(app, m.dst));
        let col = if m.auto { Color32::from_rgb(0xc8, 0xa8, 0x60) } else { Color32::from_rgb(0xf0, 0xb0, 0x40) };
        p.line_segment([pos2(x, body.top()), pos2(x, body.bottom())], Stroke::new(1.5, col));
        p.rect_filled(Rect::from_center_size(pos2(x, body.top() + 4.0), vec2(7.0, 7.0)), CornerRadius::same(1), col);
    }
}

/// Stato del trascinamento di un marcatore: (regione, campione del marcatore, Alt = senza stretch).
type DragM = (u64, u64, bool);

/// Interazione nella vista Flex. Restituisce `true` se l'evento è stato gestito qui (la
/// regione allora non si sposta).
#[allow(clippy::too_many_arguments)]
pub fn interact(app: &mut SonoraApp, ui: &mut Ui, resp: &egui::Response, r: &Region, rect: Rect, view: View, track_id: u64, tool: Tool) -> bool {
    let Some(g) = Geo::of(app, r) else { return false };
    if track_mode(app, r) == Some(engine::flex::FlexMode::Pitch) {
        return pitch_interact(app, ui, resp, r, rect, view, track_id, &g);
    }
    let rid = r.id;
    let body = Rect::from_min_max(pos2(rect.left(), rect.top() + HEAD), rect.max);
    let origin = ui.input(|i| i.pointer.press_origin());
    let in_body = |p: Option<Pos2>| p.is_some_and(|p| body.contains(p));
    let drag_id = Id::unique(("flex_drag", rid));
    let mx: Vec<(u64, f32)> = g.clip.flex_markers.iter().map(|m| (m.src, view.x(g.tick_of_play(app, m.dst)))).collect();
    let near = |x: f32| -> Option<u64> { mx.iter().map(|(s, mxx)| (*s, (mxx - x).abs())).filter(|(_, d)| *d < 5.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(s, _)| s) };

    // Menu contestuale: marcatore o regione (metà inferiore o superiore del corpo).
    if resp.secondary_clicked() && in_body(resp.interact_pointer_pos()) {
        let at = resp.interact_pointer_pos().unwrap();
        app.flex_menu = Some((rid, near(at.x)));
    }
    if app.flex_menu.is_some_and(|m| m.0 == rid) {
        let target = app.flex_menu.and_then(|m| m.1);
        resp.context_menu(|ui| match target {
            Some(src) => marker_menu(app, ui, rid, src),
            None => region_menu(app, ui, rid, track_id),
        });
        if !resp.context_menu_opened() && !resp.secondary_clicked() {
            app.flex_menu = None;
        }
        if resp.secondary_clicked() || resp.context_menu_opened() {
            return true;
        }
    }

    // Gomma trascinata sul corpo: elimina i marcatori attraversati.
    if tool == Tool::Eraser && in_body(origin.or(resp.hover_pos())) {
        if resp.dragged() || resp.clicked() {
            if let (Some(o), Some(c)) = (origin, resp.interact_pointer_pos()) {
                let (a, b) = (o.x.min(c.x) - 3.0, o.x.max(c.x) + 3.0);
                let keep: Vec<FlexMarker> = g.clip.flex_markers.iter().copied().filter(|m| {
                    let x = view.x(g.tick_of_play(app, m.dst));
                    x < a || x > b
                }).collect();
                if keep.len() != g.clip.flex_markers.len() {
                    set_markers(app, rid, keep);
                }
            }
        }
        return true;
    }
    if tool != Tool::Pointer || !in_body(origin.or(resp.hover_pos())) {
        return false;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
    }
    // Doppio clic su un marcatore: elimina.
    if resp.double_clicked() {
        if let Some(src) = resp.interact_pointer_pos().and_then(|p| near(p.x)) {
            let v = g.clip.flex_markers.iter().copied().filter(|m| m.src != src).collect();
            set_markers(app, rid, v);
        }
        return true;
    }
    let alt = ui.input(|i| i.modifiers.alt);
    let tr = transients(app, &g.clip).unwrap_or_default();
    let snap_src = |app: &SonoraApp, x: f32| -> u64 {
        let raw = g.clip.to_src(g.play_of_tick(app, view.tick(x)));
        // Agganciato all'attacco entro 8 px.
        tr.iter().copied().min_by(|a, b| (view.x(g.tick_of_src(app, *a as f64)) - x).abs().total_cmp(&(view.x(g.tick_of_src(app, *b as f64)) - x).abs())).filter(|t| (view.x(g.tick_of_src(app, *t as f64)) - x).abs() < 8.0).unwrap_or(raw.round().max(1.0) as u64)
    };
    let add_at = |v: &mut Vec<FlexMarker>, c: &AudioClip, s: u64| {
        if !v.iter().any(|m| m.src == s) {
            v.push(FlexMarker::new(s, c.to_play(s as f64)));
        }
    };
    if resp.clicked() || resp.drag_started() {
        let Some(p) = origin.or(resp.interact_pointer_pos()) else { return true };
        if !app.is_region_selected(rid) {
            app.select_region(track_id, rid);
        }
        let mut src = near(p.x);
        if src.is_none() {
            let s = snap_src(app, p.x);
            let mut v = g.clip.flex_markers.clone();
            add_at(&mut v, &g.clip, s);
            // Metà inferiore: anche gli attacchi precedente e successivo.
            if p.y >= body.center().y {
                if let Some(&a) = tr.iter().filter(|&&t| t < s).max() {
                    add_at(&mut v, &g.clip, a);
                }
                if let Some(&b) = tr.iter().filter(|&&t| t > s).min() {
                    add_at(&mut v, &g.clip, b);
                }
            }
            set_markers(app, rid, v);
            src = Some(s);
        }
        if resp.drag_started() {
            ui.data_mut(|d| d.insert_temp::<DragM>(drag_id, (rid, src.unwrap(), alt)));
        }
        return true;
    }
    if resp.dragged() {
        let Some((_, src, alt)) = ui.data(|d| d.get_temp::<DragM>(drag_id)) else { return true };
        let Some(cur) = resp.interact_pointer_pos() else { return true };
        let Some(c) = app.region_ref(rid).and_then(|x| x.audio.clone()) else { return true };
        let mut v = c.flex_markers.clone();
        v.sort_by_key(|m| m.src);
        let Some(k) = v.iter().position(|m| m.src == src) else { return true };
        let dst = g.play_of_tick(app, view.tick(cur.x));
        if alt {
            // Alt: il marcatore si sposta lasciando il tempo com'è.
            let mut wo = c.clone();
            wo.flex_markers.retain(|m| m.src != src);
            let ns = wo.to_src(dst).round().max(1.0) as u64;
            if !v.iter().any(|m| m.src == ns && m.src != src) {
                v[k] = FlexMarker::new(ns, wo.to_play(ns as f64));
                set_markers(app, rid, v);
                ui.data_mut(|d| d.insert_temp::<DragM>(drag_id, (rid, ns, true)));
            }
            return true;
        }
        let start_play = c.to_play(c.offset as f64);
        // Superato il marcatore precedente: questo salta all'attacco prima di lui.
        if k > 0 && dst <= v[k - 1].dst + 1.0 {
            let prev = v[k - 1].src;
            match tr.iter().copied().filter(|&t| t < prev).max() {
                Some(t) => {
                    let n = play_without(&c, prev, t as f64);
                    v[k - 1] = FlexMarker::new(t, n);
                }
                None => {
                    v.remove(k - 1);
                }
            }
            set_markers(app, rid, v);
            return true;
        }
        if k + 1 < v.len() && dst >= v[k + 1].dst - 1.0 {
            let next = v[k + 1].src;
            match tr.iter().copied().filter(|&t| t > next).min() {
                Some(t) => {
                    let n = play_without(&c, next, t as f64);
                    v[k + 1] = FlexMarker::new(t, n);
                }
                None => {
                    v.remove(k + 1);
                }
            }
            set_markers(app, rid, v);
            return true;
        }
        v[k].dst = dst.max(start_play + 1.0);
        v[k].auto = false;
        set_markers(app, rid, v);
        return true;
    }
    if resp.drag_stopped() {
        ui.data_mut(|d| d.remove::<DragM>(drag_id));
        return true;
    }
    true
}

fn marker_menu(app: &mut SonoraApp, ui: &mut Ui, rid: u64, src: u64) {
    let Some(c) = app.region_ref(rid).and_then(|r| r.audio.clone()) else { return };
    if crate::theme::btn(ui, tx("Elimina marcatore Flex", "Delete Flex Marker")).clicked() {
        let v = c.flex_markers.iter().copied().filter(|m| m.src != src).collect();
        set_markers(app, rid, v);
        app.flex_menu = None;
        ui.close();
    }
    if crate::theme::btn(ui, tx("Imposta su posizione neutra", "Set to Neutral Position")).clicked() {
        let n = play_without(&c, src, src as f64);
        let v = c.flex_markers.iter().map(|m| if m.src == src { FlexMarker::new(src, n) } else { *m }).collect();
        set_markers(app, rid, v);
        app.flex_menu = None;
        ui.close();
    }
}

fn region_menu(app: &mut SonoraApp, ui: &mut Ui, rid: u64, track_id: u64) {
    if !app.is_region_selected(rid) {
        app.select_region(track_id, rid);
    }
    if crate::theme::btn(ui, tx("Reimposta modifiche Flex manuali", "Reset Manual Flex Edits")).clicked() {
        for id in app.selected_region_ids() {
            if let Some(c) = app.region_mut(id).and_then(|g| g.audio.as_mut()) {
                c.flex_markers.retain(|m| m.auto);
            }
        }
        app.flex_menu = None;
        ui.close();
    }
    if crate::theme::btn(ui, tx("Reimposta tutte le modifiche Flex", "Reset All Flex Edits")).clicked() {
        for id in app.selected_region_ids() {
            if let Some(g) = app.region_mut(id) {
                if let Some(c) = g.audio.as_mut() {
                    c.flex_markers.clear();
                }
                g.quantize = 0;
            }
        }
        app.flex_menu = None;
        ui.close();
    }
    ui.separator();
    slice_items(app, ui, rid);
    ui.separator();
    if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
        app.delete_selection();
        app.flex_menu = None;
        ui.close();
    }
}

/// "Taglia ai marcatori di transiente" e "Taglia ai marcatori Flex" (anche senza la vista Flex).
pub fn slice_items(app: &mut SonoraApp, ui: &mut Ui, rid: u64) {
    if crate::theme::btn(ui, tx("Taglia ai marcatori di transiente", "Slice at Transient Markers")).clicked() {
        slice(app, rid, false);
        app.flex_menu = None;
        ui.close();
    }
    let has_markers = app.region_ref(rid).and_then(|r| r.audio.as_ref()).is_some_and(|c| !c.flex_markers.is_empty());
    if ui.add_enabled(has_markers, crate::theme::btnw(ui, tx("Taglia ai marcatori Flex", "Slice at Flex Markers"))).clicked() {
        slice(app, rid, true);
        app.flex_menu = None;
        ui.close();
    }
}

/// Divide la regione in corrispondenza degli attacchi o dei marcatori Flex.
pub fn slice(app: &mut SonoraApp, rid: u64, markers: bool) {
    let Some(r) = app.region_ref(rid).cloned() else { return };
    let Some(g) = Geo::of(app, &r) else { return };
    let mut ticks: Vec<u64> = if markers {
        g.clip.flex_markers.iter().map(|m| g.tick_of_play(app, m.dst).round() as u64).collect()
    } else {
        let tr = transients_now(app, &g.clip);
        tr.iter().map(|s| g.tick_of_src(app, *s as f64).round() as u64).collect()
    };
    ticks.retain(|&t| t > r.start + 1 && t + 1 < r.end());
    ticks.sort_unstable();
    ticks.dedup();
    // Dalla fine: la parte sinistra conserva l'id della regione.
    for t in ticks.into_iter().rev() {
        app.split_region(rid, t);
    }
}

/// Quantizzazione audio (Flex): marcatori automatici che portano gli attacchi sulla griglia
/// di quantizzazione (o del groove) della regione. Quantizza "off" li toglie.
pub fn requantize_audio(app: &mut SonoraApp, ids: &[u64]) {
    for &id in ids {
        let Some(r) = app.region_ref(id).cloned() else { continue };
        let Some(mut g) = Geo::of(app, &r) else { continue };
        g.clip.flex_markers.retain(|m| !m.auto);
        let groove = r.p.groove.and_then(|s| app.project.groove_grid(s, r.start));
        if r.quantize == 0 && groove.is_none() {
            set_markers(app, id, g.clip.flex_markers.clone());
            continue;
        }
        // Con Flex Pitch si quantizzano gli inizi delle note rilevate.
        let pitch_mode = app.track_of_region(id).and_then(|t| app.project.track(t)).is_some_and(|t| matches!(&t.instrument, engine::Instrument::Audio(ap) if ap.flex && ap.flex_mode == engine::flex::FlexMode::Pitch));
        let note_starts = if pitch_mode {
            app.pool.request_pitch(g.clip.file).map(|an| engine::flex::resegment(&an.0, &an.1, &g.clip.pitch_cuts, &g.clip.pitch_merges).into_iter().map(|n| n.start as u64).filter(|&s| s > g.clip.offset && s < g.clip.offset + g.clip.frames).collect::<Vec<u64>>())
        } else {
            None
        };
        let tr = note_starts.unwrap_or_else(|| transients_now(app, &g.clip));
        let strength = r.p.strength() as f64 / 100.0;
        let mut v = g.clip.flex_markers.clone();
        let near_manual = |s: u64| v.iter().any(|m| m.src.abs_diff(s) < (g.sr * 0.03) as u64);
        let mut auto: Vec<FlexMarker> = Vec::new();
        for s in tr {
            if near_manual(s) {
                continue;
            }
            let t = g.tick_of_src(app, s as f64);
            let rel = (t - r.start as f64).max(0.0).round() as u64;
            let tgt = match &groove {
                Some(gg) => gg.nearest(rel).0,
                None => engine::regparams::grid_target(rel, r.quantize, r.p.swing(), r.p.quantize2, None),
            };
            let dist = tgt.abs_diff(rel) as i64;
            if r.p.q_range > 0 && dist <= r.p.q_range as i64 || r.p.q_range < 0 && dist > (-r.p.q_range) as i64 {
                continue;
            }
            let nt = rel as f64 + (tgt as f64 - rel as f64) * strength;
            let dst = g.play_of_tick(app, r.start as f64 + nt);
            auto.push(FlexMarker { src: s, dst, auto: true });
        }
        // La mappa deve restare crescente: si scartano i marcatori che la invertirebbero.
        v.extend(auto);
        v.sort_by_key(|m| m.src);
        let mut out: Vec<FlexMarker> = Vec::new();
        for m in v {
            if out.last().is_none_or(|l| m.dst > l.dst + 1.0) || !m.auto {
                out.push(m);
            }
        }
        set_markers(app, id, out);
    }
}

/// Menu Modalità Flex (intestazione traccia, Inspector, editor Traccia audio). Con Maiusc la
/// scelta vale per tutte le tracce audio, come in Logic. "Automatico" sceglie l'algoritmo
/// analizzando il materiale della traccia.
pub fn mode_menu(app: &mut SonoraApp, ui: &mut Ui, track: u64, width: f32) {
    let (cur, is_auto, is_on) = match app.project.track(track).map(|t| &t.instrument) {
        Some(engine::Instrument::Audio(ap)) => (ap.flex_mode, ap.flex_auto, ap.flex),
        _ => return,
    };
    let mut pick: Option<engine::flex::FlexMode> = None;
    let mut auto = false;
    let mut off = false;
    egui::ComboBox::from_id_salt(("flex_mode_menu", track)).width(width).truncate().selected_text(if !is_on { tx("Non attivo", "Off").to_string() } else if is_auto { engine::tf!("{} (automatico)", "{} (Automatic)", crate::wave::flex_mode_name(cur)) } else { crate::wave::flex_mode_name(cur).to_string() }).show_ui(ui, |ui| {
        if crate::theme::sel_label(ui, false, tx("Non attivo", "Off")).clicked() {
            off = true;
        }
        if crate::theme::sel_label(ui, false, tx("Flex Time - Automatico", "Flex Time - Automatic")).clicked() {
            auto = true;
        }
        for m in engine::flex::FlexMode::MENU {
            let label = if m == engine::flex::FlexMode::Pitch { crate::wave::flex_mode_name(m).to_string() } else { format!("Flex Time - {}", crate::wave::flex_mode_name(m)) };
            if crate::theme::sel_label(ui, cur == m, label).clicked() {
                pick = Some(m);
            }
        }
    });
    if off {
        if let Some(engine::Instrument::Audio(ap)) = app.project.track_mut(track).map(|t| &mut t.instrument) {
            ap.flex = false;
        }
        return;
    }
    if auto {
        pick = Some(automatic_mode(app, track));
    }
    if let Some(m) = pick {
        let all = ui.input(|i| i.modifiers.shift);
        for t in app.project.tracks.iter_mut() {
            if t.id != track && !all {
                continue;
            }
            if let engine::Instrument::Audio(ap) = &mut t.instrument {
                ap.flex_mode = m;
                ap.flex = true;
                ap.flex_auto = auto;
            }
        }
    }
}

/// Flex Time - Automatico: monofonico per il materiale monofonico (linee di basso, voci),
/// Slicing per il materiale percussivo non intonato, Polifonico per accordi e mix.
pub fn automatic_mode(app: &mut SonoraApp, track: u64) -> engine::flex::FlexMode {
    use engine::flex::FlexMode;
    let clip = app.project.track(track).and_then(|t| t.regions.iter().find_map(|r| r.audio.clone()));
    let Some(c) = clip else { return FlexMode::Polyphonic };
    let Some(d) = app.pool.files.get(&c.file).map(|l| l.data.clone()) else { return FlexMode::Polyphonic };
    // Al massimo 20 s dal punto usato dalla regione.
    let a = (c.offset as usize).min(d.frames());
    let b = (a + d.sample_rate as usize * 20).min((c.offset + c.frames) as usize).min(d.frames());
    let part = engine::AudioData { sample_rate: d.sample_rate, channels: d.channels.iter().map(|ch| ch[a..b].to_vec()).collect() };
    let m = engine::flex::mono(&part);
    let pt = engine::flex::detect_pitch(&m, part.sample_rate);
    let voiced = pt.f0.iter().filter(|f| **f > 0.0).count() as f32 / pt.f0.len().max(1) as f32;
    let secs = part.frames() as f32 / part.sample_rate.max(1) as f32;
    let onsets = engine::flex::detect_transients(&part).len() as f32 / secs.max(0.1);
    if voiced > 0.5 {
        FlexMode::Monophonic
    } else if voiced < 0.15 && onsets > 2.0 {
        FlexMode::Slicing
    } else {
        FlexMode::Polyphonic
    }
}

/// Parametri dell'algoritmo Flex nell'Inspector traccia.
pub fn track_params_ui(app: &mut SonoraApp, ui: &mut Ui, track: u64) {
    use engine::flex::{FlexMode, Formants};
    let Some(engine::Instrument::Audio(ap)) = app.project.track(track).map(|t| t.instrument.clone()) else { return };
    let mut p = ap.flex_params;
    let dim = |t: &str| egui::RichText::new(t).size(11.0).color(crate::theme::TEXT_DIM);
    ui.horizontal(|ui| {
        ui.label(dim(tx("Modalità Flex", "Flex Mode")));
        mode_menu(app, ui, track, 150.0);
    });
    egui::Grid::new(("flex_params", track)).num_columns(2).spacing([8.0, 3.0]).show(ui, |ui| {
        match ap.flex_mode {
            FlexMode::Slicing => {
                ui.label(dim(tx("Riempi spazi", "Fill Gaps")));
                crate::theme::check_box(ui, &mut p.fill_gaps, "");
                ui.end_row();
                ui.label(dim(tx("Decadimento", "Decay")));
                ui.add_enabled(p.fill_gaps, egui::DragValue::new(&mut p.decay).range(0.0..=1.0).speed(0.01).max_decimals(2));
                ui.end_row();
                ui.label(dim(tx("Lunghezza fetta", "Slice Length")));
                ui.add(egui::DragValue::new(&mut p.slice_length).range(1.0..=100.0).speed(0.5).max_decimals(0).suffix(" %"));
                ui.end_row();
            }
            FlexMode::Rhythmic => {
                ui.label(dim(tx("Lunghezza loop", "Loop Length")));
                ui.add(egui::DragValue::new(&mut p.loop_length).range(0.02..=1.0).speed(0.01).max_decimals(2));
                ui.end_row();
                ui.label(dim(tx("Decadimento", "Decay")));
                ui.add(egui::DragValue::new(&mut p.loop_decay).range(0.0..=1.0).speed(0.01).max_decimals(2));
                ui.end_row();
                ui.label(dim(tx("Spostamento loop", "Loop Offset")));
                ui.add(egui::DragValue::new(&mut p.loop_offset_ms).range(0.0..=100.0).speed(0.5).max_decimals(0).suffix(" ms"));
                ui.end_row();
            }
            FlexMode::Monophonic => {
                ui.label(dim(tx("Percussivo", "Percussive")));
                crate::theme::check_box(ui, &mut p.percussive, "");
                ui.end_row();
            }
            FlexMode::Polyphonic => {
                ui.label(dim(tx("Complesso", "Complex")));
                crate::theme::check_box(ui, &mut p.complex, "");
                ui.end_row();
            }
            FlexMode::Tempophone => {
                ui.label(dim(tx("Dimensione grani", "Grain Size")));
                ui.add(egui::DragValue::new(&mut p.grain_ms).range(5.0..=500.0).speed(0.5).max_decimals(0).suffix(" ms"));
                ui.end_row();
                ui.label(dim(tx("Dissolvenza incrociata", "Crossfade")));
                ui.add(egui::DragValue::new(&mut p.crossfade).range(0.0..=1.0).speed(0.01).max_decimals(2));
                ui.end_row();
            }
            FlexMode::Pitch => {
                ui.label(dim(tx("Formant Track", "Formant Track")));
                ui.add(egui::DragValue::new(&mut p.formant_track).range(0.0..=24.0).speed(0.1).max_decimals(1).suffix(" st"));
                ui.end_row();
                ui.label(dim(tx("Formant Shift", "Formant Shift")));
                ui.add(egui::DragValue::new(&mut p.formant_shift).range(-1200.0..=1200.0).speed(2.0).max_decimals(0).suffix(" ct"));
                ui.end_row();
                ui.label(dim(tx("Formanti", "Formants")));
                egui::ComboBox::from_id_salt(("formants", track)).selected_text(if p.formants == Formants::ProcessAlways { tx("Elabora sempre", "Process always") } else { tx("Mantieni formanti non vocali", "Keep Unvoiced Formants") }).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut p.formants, Formants::ProcessAlways, tx("Elabora sempre", "Process always"));
                    crate::theme::sel_value(ui, &mut p.formants, Formants::KeepUnvoiced, tx("Mantieni formanti non vocali", "Keep Unvoiced Formants"));
                });
                ui.end_row();
            }
            FlexMode::Speed => {}
        }
    });
    if p != ap.flex_params {
        if let Some(engine::Instrument::Audio(a)) = app.project.track_mut(track).map(|t| &mut t.instrument) {
            a.flex_params = p;
        }
    }
}

/// Pulsante Flex della traccia (intestazione): due triangoli che si fronteggiano.
pub fn paint_flex_glyph(p: &egui::Painter, c: Pos2, col: Color32) {
    p.add(egui::Shape::convex_polygon(vec![c + vec2(-5.0, -4.0), c + vec2(-1.0, 0.0), c + vec2(-5.0, 4.0)], col, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(vec![c + vec2(5.0, -4.0), c + vec2(1.0, 0.0), c + vec2(5.0, 4.0)], col, Stroke::NONE));
}

/// Interruttore Flex della traccia (Mostra Flex attivo).
pub fn track_flex_button(app: &mut SonoraApp, ui: &mut Ui, track: u64, size: f32) {
    let on = track_flex(app, track);
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size - 2.0), Sense::click());
    let bg = if on { Color32::from_rgb(0x4a, 0x9e, 0xff) } else if resp.hovered() { Color32::from_rgb(0x48, 0x4a, 0x50) } else { Color32::from_rgb(0x38, 0x39, 0x3e) };
    ui.painter().rect_filled(rect, CornerRadius::same(3), bg);
    paint_flex_glyph(ui.painter(), rect.center(), if on { Color32::BLACK } else { Color32::from_gray(200) });
    if resp.on_hover_text(tx("Flex della traccia attivo/disattivo", "Track Flex On/Off")).clicked() {
        if on {
            if let Some(engine::Instrument::Audio(ap)) = app.project.track_mut(track).map(|t| &mut t.instrument) {
                ap.flex = false;
            }
        } else {
            start_analysis(app, track);
        }
    }
}

/// Analisi dei transienti all'attivazione del Flex (finestra "Analizzo i transienti…").
#[derive(Clone)]
pub struct FlexAnalysis {
    pub track: u64,
    pub files: Vec<u64>,
}

/// Attivare il Flex su una traccia: prima si analizzano i transienti dei suoi file audio.
pub fn start_analysis(app: &mut SonoraApp, track: u64) {
    let mut files: Vec<u64> = app.project.track(track).map(|t| t.regions.iter().filter_map(|r| r.audio.as_ref().map(|c| c.file)).collect()).unwrap_or_default();
    files.sort_unstable();
    files.dedup();
    app.flex_analysis = Some(FlexAnalysis { track, files });
}

/// Finestra di avanzamento dell'analisi; a fine analisi, come in Logic: Flex attivo, modalità
/// scelta automaticamente e modalità di congelamento "Solo sorgente".
pub fn analysis_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(a) = app.flex_analysis.clone() else { return };
    let total = a.files.len();
    let done = a.files.iter().filter(|&&f| app.pool.request_transients(f).is_some() || !app.pool.files.contains_key(&f)).count();
    let cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape) || (i.modifiers.command && i.key_pressed(egui::Key::Period)));
    if cancel {
        app.flex_analysis = None;
        return;
    }
    if done >= total {
        app.flex_analysis = None;
        let mode = automatic_mode(app, a.track);
        if let Some(t) = app.project.track_mut(a.track) {
            if let engine::Instrument::Audio(ap) = &mut t.instrument {
                ap.flex = true;
                ap.flex_mode = mode;
                ap.flex_auto = true;
            }
            t.params.freeze_mode = engine::FreezeMode::SourceOnly;
        }
        app.show_flex = true;
        return;
    }
    egui::Modal::new(egui::Id::unique("flex_analysis")).show(ctx, |ui| {
        ui.set_width(360.0);
        ui.label(egui::RichText::new(tx("Analizzo i transienti…", "Analyzing transients…")).strong());
        ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32));
        ui.label(egui::RichText::new(tx("Per annullare, premi Ctrl+. o Esc", "To cancel, press Ctrl-. or Esc")).size(11.0).color(crate::theme::TEXT_DIM));
    });
    ctx.request_repaint_after(std::time::Duration::from_millis(50));
}

/// Smart Tempo della regione audio: con "On" la regione segue il tempo del progetto usando il
/// tempo del file come riferimento; con "Allinea battute" / "Allinea battute e battiti" i
/// battiti rilevati (stimati dal tempo del file e affinati sugli attacchi vicini) vengono
/// conformati alla griglia del progetto a ogni battuta o a ogni battito con marcatori Flex
/// automatici. Restituisce false se l'analisi del tempo non è ancora pronta.
pub fn apply_smart_tempo(app: &mut SonoraApp, rid: u64) -> bool {
    use engine::SmartTempo as St;
    let Some(r) = app.region_ref(rid).cloned() else { return true };
    let Some(c) = r.audio.clone() else { return true };
    if c.smart_tempo == St::Off {
        // Il tempo del file viene ignorato: restano solo i marcatori della quantizzazione.
        if let Some(cc) = app.region_mut(rid).and_then(|g| g.audio.as_mut()) {
            cc.flex_markers.retain(|m| !m.auto);
        }
        requantize_audio(app, &[rid]);
        return true;
    }
    let Some(est) = app.pool.request_tempo(c.file) else { return false };
    let Some(est) = est else {
        app.status = tx("Ritmo smart: ritmo del file non rilevato", "Smart Tempo: file tempo not detected").into();
        return true;
    };
    // Il tempo del file è il riferimento per seguire il progetto.
    if let Some(g) = app.region_mut(rid) {
        for cc in g.clips_mut() {
            cc.follow_tempo = Some(est.bpm);
        }
    }
    app.project.refresh_audio_lengths();
    let Some(r) = app.region_ref(rid).cloned() else { return true };
    let Some(g) = Geo::of(app, &r) else { return true };
    let mut v: Vec<FlexMarker> = g.clip.flex_markers.iter().copied().filter(|m| !m.auto).collect();
    if matches!(g.clip.smart_tempo, St::AlignBars | St::AlignBarsBeats) {
        let period = g.sr * 60.0 / est.bpm.max(1.0);
        let tr = transients_now(app, &g.clip);
        let end = (g.clip.offset + g.clip.frames) as f64;
        let mut b = est.first_beat as f64;
        while b < g.clip.offset as f64 {
            b += period;
        }
        // Primo battito: sulla battuta (o sul battito) più vicina del progetto.
        let t0 = g.tick_of_src(app, b);
        let beats_per_bar = app.project.sig_at(t0.max(0.0) as u64).0.max(1) as u64;
        let first = if g.clip.smart_tempo == St::AlignBars { app.project.snap_bar_round(t0.max(0.0) as u64) } else { ((t0 / PPQ as f64).round().max(0.0) as u64) * PPQ };
        let mut k = 0u64;
        while b < end - 1.0 {
            // Battito affinato sull'attacco più vicino (entro un ottavo del periodo).
            let refined = tr.iter().copied().map(|t| t as f64).filter(|t| (t - b).abs() < period / 8.0).min_by(|x, y| (x - b).abs().total_cmp(&(y - b).abs())).unwrap_or(b);
            let keep = g.clip.smart_tempo == St::AlignBarsBeats || k % beats_per_bar == 0;
            let src = refined.round() as u64;
            if keep && src > g.clip.offset && !v.iter().any(|m| m.src.abs_diff(src) < (g.sr * 0.02) as u64) {
                let tick = first as f64 + (k * PPQ) as f64;
                v.push(FlexMarker { src, dst: g.play_of_tick(app, tick), auto: true });
            }
            b = refined + period;
            k += 1;
        }
    }
    v.sort_by_key(|m| m.src);
    let mut out: Vec<FlexMarker> = Vec::new();
    for m in v {
        if out.last().is_none_or(|l| m.dst > l.dst + 1.0) {
            out.push(m);
        }
    }
    set_markers(app, rid, out);
    true
}

/// Interazione con le barre Flex Pitch nell'area tracce: trascinamento verso o oltre la linea
/// dello zero, doppio clic = intonazione originale, menu Intonazione perfetta/originale.
#[allow(clippy::too_many_arguments)]
fn pitch_interact(app: &mut SonoraApp, ui: &mut Ui, resp: &egui::Response, r: &Region, rect: Rect, view: View, track_id: u64, g: &Geo) -> bool {
    let body = Rect::from_min_max(pos2(rect.left(), rect.top() + HEAD), rect.max);
    let origin = ui.input(|i| i.pointer.press_origin());
    if !origin.or(resp.hover_pos()).is_some_and(|p| body.contains(p)) || app.tool_is_not_pointer() {
        return false;
    }
    let Some(bars) = pitch_bars(app, g) else { return false };
    let rects: Vec<(usize, Rect)> = bars.iter().enumerate().map(|(i, (n, d))| (i, bar_rect(app, g, view, body, n, *d).expand2(vec2(0.0, 4.0)))).collect();
    let hit = |p: Pos2| rects.iter().find(|(_, r)| p.x >= r.left() && p.x <= r.right()).map(|(i, _)| *i);
    let key = Id::unique(("pitch_bar_drag", r.id));
    let rid = r.id;
    let edit = |app: &mut SonoraApp, i: usize, f: &dyn Fn(&mut FlexNoteEdit)| {
        let n = &bars[i].0;
        if let Some(gg) = app.region_mut(rid) {
            for c in gg.clips_mut() {
                let mut e = c.flex_notes.iter().find(|e| e.start == n.start as u64 && e.end == n.end as u64).cloned().unwrap_or(FlexNoteEdit::new(n.start as u64, n.end as u64));
                f(&mut e);
                c.flex_notes.retain(|x| !(x.start == e.start && x.end == e.end));
                if !e.is_neutral() {
                    c.flex_notes.push(e);
                }
            }
        }
    };
    if resp.secondary_clicked() {
        app.flex_menu = Some((rid, resp.interact_pointer_pos().and_then(hit).map(|i| i as u64)));
    }
    if app.flex_menu.is_some_and(|m| m.0 == rid) {
        let target = app.flex_menu.and_then(|m| m.1).map(|i| i as usize);
        resp.context_menu(|ui| {
            let (perfect, original) = match target {
                Some(_) => (tx("Imposta su intonazione perfetta", "Set to Perfect Pitch"), tx("Imposta su intonazione originale", "Set to Original Pitch")),
                None => (tx("Imposta tutto su intonazione perfetta", "Set All to Perfect Pitch"), tx("Imposta tutto su intonazione originale", "Set All to Original Pitch")),
            };
            let which: Vec<usize> = target.map(|i| vec![i]).unwrap_or_else(|| (0..bars.len()).collect());
            if crate::theme::btn(ui, perfect).clicked() {
                for i in &which {
                    let dev = bars[*i].1;
                    edit(app, *i, &|e| {
                        e.cents -= dev;
                        e.drift = 1.0;
                        e.drift_end = None;
                    });
                }
                app.flex_menu = None;
                ui.close();
            }
            if crate::theme::btn(ui, original).clicked() {
                for i in &which {
                    edit(app, *i, &|e| *e = FlexNoteEdit::new(e.start, e.end));
                }
                app.flex_menu = None;
                ui.close();
            }
        });
        return true;
    }
    if resp.double_clicked() {
        if let Some(i) = resp.interact_pointer_pos().and_then(hit) {
            edit(app, i, &|e| *e = FlexNoteEdit::new(e.start, e.end));
        }
        return true;
    }
    if resp.drag_started() {
        if let Some(i) = origin.and_then(hit) {
            if !app.is_region_selected(rid) {
                app.select_region(track_id, rid);
            }
            ui.data_mut(|d| d.insert_temp(key, i));
        }
        return true;
    }
    if resp.dragged() {
        if let Some(i) = ui.data(|d| d.get_temp::<usize>(key)) {
            // Un pixel = un centesimo circa (±50 ct sulla metà dell'altezza); oltre la linea si
            // passa al semitono successivo.
            let ct = -resp.drag_delta().y * 50.0 / (body.height() * 0.45).max(1.0);
            edit(app, i, &|e| e.cents += ct);
        }
        return true;
    }
    if resp.drag_stopped() {
        ui.data_mut(|d| d.remove::<usize>(key));
        return true;
    }
    rects.iter().any(|_| true) && resp.hovered() && hit(resp.hover_pos().unwrap_or_default()).is_some()
}
