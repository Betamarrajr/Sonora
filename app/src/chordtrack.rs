//! Traccia Accordi come in Logic Pro 12: selezione (anche multipla e dei gruppi), spostamento e
//! ridimensionamento (anche dal bordo sinistro con una nuova istanza), loop con il puntatore Loop,
//! gruppi, progressioni, ritmo degli accordi, trasposizione, analisi della tonalità, taglia/copia/
//! incolla, e accordi delle regioni (Chord ID su regioni MIDI e audio).

use crate::app::{Clipboard, SonoraApp};
use crate::theme;
use crate::timeline::View;
use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use engine::lang::tx;
use engine::{ChordMark, PPQ};

/// Regioni trascinate (con la posizione originale) per l'analisi degli accordi: impostato dal
/// trascinamento di una regione e raccolto dalla traccia Accordi (trascina e rilascia).
#[derive(Clone)]
pub struct RegionChordDrag {
    pub items: Vec<(u64, u64)>,
}

fn tonic_chord(app: &SonoraApp, tick: u64) -> String {
    let k = app.project.key_at(tick);
    format!("{}{}", engine::NOTE_NAMES[(k.root % 12) as usize], if k.minor { "m" } else { "" })
}

impl SonoraApp {
    /// Accordi selezionati (il principale è `selected_chord`).
    pub fn chord_selection(&self) -> Vec<u64> {
        let mut v = self.selected_chords.clone();
        if let Some(c) = self.selected_chord {
            if !v.contains(&c) {
                v.push(c);
            }
        }
        v.retain(|id| self.project.chords.iter().any(|c| c.id == *id));
        v
    }

    pub fn select_chords(&mut self, ids: Vec<u64>) {
        self.selected_chord = ids.first().copied();
        self.selected_chords = ids;
        self.selected_section = None;
        self.selected_marker = None;
    }

    /// Copia/taglia gli accordi selezionati negli appunti.
    pub fn copy_chords(&mut self, cut: bool) {
        let sel = self.chord_selection();
        let mut v: Vec<ChordMark> = self.project.chords.iter().filter(|c| sel.contains(&c.id)).cloned().collect();
        let Some(first) = v.iter().map(|c| c.tick).min() else { return };
        for c in &mut v {
            c.tick -= first;
        }
        self.clipboard = Some(Clipboard::Chords(v));
        if cut {
            self.delete_chords(&sel);
        }
    }

    /// Elimina accordi. In un gruppo l'accordo precedente si allunga a coprire lo spazio (se è il
    /// primo, una nuova istanza del successivo).
    pub fn delete_chords(&mut self, ids: &[u64]) {
        let gone: Vec<ChordMark> = self.project.chords.iter().filter(|c| ids.contains(&c.id)).cloned().collect();
        self.project.chords.retain(|c| !ids.contains(&c.id));
        for g in gone.iter().filter(|g| g.group != 0) {
            let end = g.tick + g.length;
            if let Some(prev) = self.project.chords.iter_mut().filter(|c| c.group == g.group && c.tick + c.length == g.tick).max_by_key(|c| c.tick) {
                prev.length = end - prev.tick;
            } else if let Some(next) = self.project.chords.iter_mut().find(|c| c.group == g.group && c.tick == end) {
                next.length += g.length;
                next.tick = g.tick;
            }
        }
        self.selected_chords.clear();
        self.selected_chord = None;
    }

    /// Incolla gli accordi degli appunti al cursore (sovrascrivendo quelli coperti).
    pub fn paste_chords(&mut self, chords: &[ChordMark]) {
        let at = self.project.snap_bar_floor(self.position().max(0.0) as u64);
        let mut new = Vec::new();
        let gmap: Vec<(u64, u64)> = {
            let mut gs: Vec<u64> = chords.iter().map(|c| c.group).filter(|g| *g != 0).collect();
            gs.sort_unstable();
            gs.dedup();
            gs.into_iter().map(|g| (g, self.project.alloc_id())).collect()
        };
        for c in chords {
            let id = self.project.alloc_id();
            let g = gmap.iter().find(|x| x.0 == c.group).map(|x| x.1).unwrap_or(0);
            self.project.chords.push(ChordMark { id, tick: at + c.tick, group: g, ..c.clone() });
            new.push(id);
        }
        for id in &new {
            self.project.place_chord(*id);
        }
        self.select_chords(new);
    }

    /// Chord ID: riconosce gli accordi di una regione (MIDI dalle note, audio dal cromagramma),
    /// battuta per battuta, e li salva nella regione.
    pub fn analyze_region_chords(&mut self, rid: u64) -> usize {
        let Some(r) = self.region_ref(rid).cloned() else { return 0 };
        let mut found: Vec<(u64, u64, String)> = Vec::new();
        for bar in self.project.bars_between(r.start, r.end()) {
            let (a, b) = (bar.start.max(r.start), bar.end().min(r.end()));
            if b <= a {
                continue;
            }
            let name = if let Some(c) = &r.audio {
                let Some(l) = self.pool.files.get(&c.file) else { continue };
                let sr = l.data.sample_rate as f64;
                let rs = self.project.tick_to_seconds(r.start as f64);
                let fa = c.offset as f64 + (self.project.tick_to_seconds(a as f64) - rs) * sr / c.stretch.max(1e-6);
                let fb = c.offset as f64 + (self.project.tick_to_seconds(b as f64) - rs) * sr / c.stretch.max(1e-6);
                let ch = engine::chords::chroma(&l.data, fa.max(0.0) as usize, (fb as u64).min(c.offset + c.frames) as usize);
                engine::chords::chord_from_chroma(&ch)
            } else {
                let src = r.p.alias_of.and_then(|s| self.project.region_by_id(s)).map(|o| o.notes.clone()).unwrap_or_else(|| r.notes.clone());
                let w: Vec<(u8, u64)> = r
                    .playback_notes_from(&src, None)
                    .iter()
                    .filter_map(|n| {
                        let s = r.start + n.start;
                        let e = s + n.length;
                        (s < b && e > a && n.start < r.length).then(|| (n.pitch, e.min(b) - s.max(a)))
                    })
                    .collect();
                engine::detect_chord(&w)
            };
            match (name, found.last_mut()) {
                (Some(n), Some(last)) if last.2 == n && last.0 + last.1 == a - r.start => last.1 += b - a,
                (Some(n), _) => found.push((a - r.start, b - a, n)),
                _ => {}
            }
        }
        let n = found.len();
        if let Some(g) = self.region_mut(rid) {
            g.p.chords = found;
        }
        n
    }

    /// Applica gli accordi delle regioni alla traccia Accordi (un gruppo per regione).
    pub fn region_chords_to_track(&mut self, ids: &[u64]) {
        for &rid in ids {
            let Some(r) = self.region_ref(rid).cloned() else { continue };
            if r.p.chords.is_empty() && self.analyze_region_chords(rid) == 0 {
                continue;
            }
            let r = self.region_ref(rid).cloned().unwrap_or(r);
            let (a, b) = (r.start, r.end());
            self.project.chords.retain(|c| c.tick + c.length <= a || c.tick >= b);
            let gid = self.project.alloc_id();
            for (rel, len, name) in &r.p.chords {
                let id = self.project.alloc_id();
                let mut c = ChordMark::new(id, a + rel, name, *len);
                c.group = gid;
                self.project.chords.push(c);
            }
        }
        self.project.chords.sort_by_key(|c| c.tick);
        self.show_global = true;
        self.global_rows[2] = true;
    }

    /// Applica gli accordi della traccia Accordi alla regione.
    pub fn track_chords_to_region(&mut self, rid: u64) {
        let Some(r) = self.region_ref(rid).cloned() else { return };
        let v: Vec<(u64, u64, String)> = self.project.chords_expanded().into_iter().filter(|c| c.0 < r.end() && c.0 + c.1 > r.start).map(|c| (c.0.max(r.start) - r.start, (c.0 + c.1).min(r.end()) - c.0.max(r.start), c.2)).collect();
        if let Some(g) = self.region_mut(rid) {
            g.p.chords = v;
        }
    }
}

/// Riga della traccia Accordi.
pub fn chord_row(app: &mut SonoraApp, ui: &mut Ui, lane: Rect, view: View) {
    let p = ui.painter_at(lane);
    let g = app.tstep(view.ppt);
    let snap = |app: &SonoraApp, t: f64| crate::timeline::snap_tick(app, view, t);
    let bg = ui.interact(lane, crate::timeline::gid("chord_bg"), Sense::click());
    // Trascina e rilascia di una regione dalla traccia Accordi: analizza gli accordi e li aggiunge.
    let drop = ui.interact(lane, crate::timeline::gid("chord_drop"), Sense::hover());
    if let Some(drag) = egui::DragAndDrop::payload::<RegionChordDrag>(ui.ctx()) {
        if drop.contains_pointer() {
            p.rect_stroke(lane, 3.0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Inside);
            if ui.input(|i| i.pointer.any_released()) {
                let items = drag.items.clone();
                let _ = egui::DragAndDrop::take_payload::<RegionChordDrag>(ui.ctx());
                // Il trascinamento era diretto alla traccia Accordi: le regioni tornano a posto.
                for (id, start) in &items {
                    if let Some(g) = app.region_mut(*id) {
                        g.start = *start;
                    }
                }
                let ids: Vec<u64> = items.iter().map(|x| x.0).collect();
                let mut n = 0;
                for &id in &ids {
                    n += app.analyze_region_chords(id);
                }
                app.region_chords_to_track(&ids);
                app.status = engine::tf!("Accordi analizzati: {n}", "Analyzed chords: {n}");
            }
        }
    }
    if bg.double_clicked() || (bg.clicked() && app.tool == crate::app::Tool::Pencil) {
        if let Some(pp) = bg.interact_pointer_pos() {
            let tick = snap(app, view.tick(pp.x));
            let name = tonic_chord(app, tick);
            let id = app.project.add_chord(tick, &name);
            app.select_chords(vec![id]);
        }
    } else if bg.clicked() {
        app.select_chords(Vec::new());
    }
    let menu_tick = bg.interact_pointer_pos().map(|pp| snap(app, view.tick(pp.x)));
    bg.context_menu(|ui| {
        if crate::theme::btn(ui, tx("Crea accordo", "Create Chord")).clicked() {
            let t = menu_tick.unwrap_or(app.position().max(0.0) as u64);
            let name = tonic_chord(app, t);
            let id = app.project.add_chord(t, &name);
            app.select_chords(vec![id]);
            ui.close();
        }
        let clip = matches!(app.clipboard, Some(Clipboard::Chords(_)));
        if ui.add_enabled(clip, crate::theme::btnw(ui, tx("Incolla", "Paste"))).clicked() {
            if let Some(Clipboard::Chords(v)) = app.clipboard.clone() {
                app.paste_chords(&v);
            }
            ui.close();
        }
        progressions_menu(app, ui, menu_tick.unwrap_or(0));
        ui.separator();
        if crate::theme::btn(ui, tx("Analizza accordi delle regioni selezionate", "Analyze Chords of Selected Regions")).clicked() {
            let ids = app.selected_region_ids();
            app.region_chords_to_track(&ids);
            ui.close();
        }
        if crate::theme::btn(ui, tx("Seleziona tutti gli accordi nel ciclo", "Select All Chords In Cycle Range")).clicked() {
            select_in_cycle(app);
            ui.close();
        }
        if crate::theme::btn(ui, tx("Elimina tutti gli accordi", "Delete All Chords")).clicked() {
            app.project.chords.clear();
            app.project.chord_loops.clear();
            ui.close();
        }
    });
    app.project.normalize_chords();
    let sel = app.chord_selection();
    // Ripetizioni dei loop (più scure, con le tacche).
    for (t, len, name, rep) in app.project.chords_expanded() {
        if !rep {
            continue;
        }
        let r = Rect::from_min_max(pos2(view.x(t as f64), lane.top() + 2.0), pos2(view.x((t + len) as f64).max(view.x(t as f64) + 3.0), lane.bottom() - 2.0));
        if r.right() < lane.left() || r.left() > lane.right() {
            continue;
        }
        p.rect_filled(r, CornerRadius::same(3), Color32::from_rgb(44, 62, 82));
        p.line_segment([r.left_top(), r.left_top() + vec2(0.0, 4.0)], Stroke::new(1.0, Color32::from_gray(160)));
        p.line_segment([r.left_bottom(), r.left_bottom() - vec2(0.0, 4.0)], Stroke::new(1.0, Color32::from_gray(160)));
        p.with_clip_rect(r).text(r.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, &name, FontId::proportional(11.0), Color32::from_gray(170));
    }
    // Contorno dei gruppi.
    let mut groups: Vec<u64> = app.project.chords.iter().map(|c| c.group).filter(|g| *g != 0).collect();
    groups.sort_unstable();
    groups.dedup();
    for gid in &groups {
        if let Some((a, b)) = app.project.chord_group_span(*gid) {
            let r = Rect::from_min_max(pos2(view.x(a as f64), lane.top() + 1.0), pos2(view.x(b as f64), lane.bottom() - 1.0));
            let gsel = app.project.chords.iter().any(|c| c.group == *gid && sel.contains(&c.id));
            p.rect_stroke(r, CornerRadius::same(4), Stroke::new(if gsel { 1.6 } else { 1.0 }, if gsel { Color32::WHITE } else { Color32::from_rgb(120, 160, 200) }), StrokeKind::Inside);
        }
    }
    let chords = app.project.chords.clone();
    let drag_id = crate::timeline::gid("chord_drag");
    for c in chords.iter() {
        let r = Rect::from_min_max(pos2(view.x(c.tick as f64), lane.top() + 2.0), pos2(view.x((c.tick + c.length) as f64).max(view.x(c.tick as f64) + 6.0), lane.bottom() - 2.0));
        if r.right() < lane.left() || r.left() > lane.right() {
            continue;
        }
        let is_sel = sel.contains(&c.id);
        p.rect_filled(r.shrink2(vec2(if c.group != 0 { 1.0 } else { 0.0 }, 0.0)), CornerRadius::same(3), Color32::from_rgb(64, 92, 120));
        if is_sel {
            p.rect_stroke(r, CornerRadius::same(3), Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside);
        }
        p.with_clip_rect(r).text(r.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, &c.name, FontId::proportional(11.5), Color32::WHITE);
        // Puntatore Loop nell'angolo in alto a destra dell'accordo (o del gruppo).
        let unit_end = if c.group != 0 { app.project.chord_group_span(c.group).map(|s| s.1).unwrap_or(c.tick + c.length) } else { c.tick + c.length };
        if c.tick + c.length == unit_end {
            let lr = Rect::from_min_max(pos2(r.right() - 6.0, r.top()), pos2(r.right(), r.top() + r.height() * 0.4));
            let lresp = ui.interact(lr, crate::timeline::gid(("chord_loop", c.id)), Sense::drag()).on_hover_cursor(CursorIcon::Alias).on_hover_text(tx("Trascina per mettere in loop", "Drag to loop"));
            if lresp.dragged() {
                if let Some(h) = ui.ctx().pointer_latest_pos() {
                    let e = snap(app, view.tick(h.x)).max(unit_end);
                    let start = if c.group != 0 { app.project.chord_group_span(c.group).map(|s| s.0).unwrap_or(c.tick) } else { c.tick };
                    let len = e - start;
                    if c.group != 0 {
                        app.project.chord_loops.retain(|l| l.0 != c.group);
                        if e > unit_end {
                            app.project.chord_loops.push((c.group, len));
                        }
                    } else if let Some(m) = app.project.chords.iter_mut().find(|x| x.id == c.id) {
                        m.loop_len = if e > unit_end { len } else { 0 };
                    }
                }
            }
        }
        let w = (r.width() * 0.25).clamp(2.0, 5.0);
        let body = ui.interact(r.intersect(lane), crate::timeline::gid(("chord", c.id, "body")), Sense::click_and_drag());
        let left = ui.interact(Rect::from_min_max(pos2(r.left(), r.center().y), pos2(r.left() + w, r.bottom())).intersect(lane), crate::timeline::gid(("chord", c.id, "l")), Sense::drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
        let right = ui.interact(Rect::from_min_max(pos2(r.right() - w, r.center().y), r.max).intersect(lane), crate::timeline::gid(("chord", c.id, "r")), Sense::drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
        let shift = ui.input(|i| i.modifiers.shift);
        if body.clicked() {
            if shift {
                let mut v = sel.clone();
                if let Some(i) = v.iter().position(|x| *x == c.id) {
                    v.remove(i);
                } else {
                    v.push(c.id);
                }
                app.select_chords(v);
            } else if c.group != 0 && !(sel.len() == 1 && sel[0] == c.id) {
                // Clic su un gruppo: si seleziona tutto il gruppo.
                let v = app.project.chords.iter().filter(|x| x.group == c.group).map(|x| x.id).collect();
                app.select_chords(v);
            } else {
                app.select_chords(vec![c.id]);
            }
        }
        if body.double_clicked() {
            // Doppio clic: l'accordo singolo (anche dentro un gruppo) e la finestra Modifica accordo.
            app.select_chords(vec![c.id]);
            crate::timeline::open_chord_editor(app, c.id);
        }
        if body.drag_started() {
            if !sel.contains(&c.id) {
                let v = if c.group != 0 { app.project.chords.iter().filter(|x| x.group == c.group).map(|x| x.id).collect() } else { vec![c.id] };
                app.select_chords(v);
            }
            let orig: Vec<(u64, u64)> = app.chord_selection().iter().filter_map(|id| app.project.chords.iter().find(|x| x.id == *id).map(|x| (x.id, x.tick))).collect();
            ui.data_mut(|d| d.insert_temp(drag_id, (orig, 0.0f32)));
        }
        if body.dragged() {
            if let Some((orig, mut acc)) = ui.data(|d| d.get_temp::<(Vec<(u64, u64)>, f32)>(drag_id)) {
                acc += body.drag_delta().x;
                if let Some(&(_, t0)) = orig.iter().min_by_key(|o| o.1) {
                    let nt = snap(app, t0 as f64 + (acc / view.ppt) as f64);
                    let d = nt as i64 - t0 as i64;
                    for (id, t) in &orig {
                        if let Some(m) = app.project.chords.iter_mut().find(|x| x.id == *id) {
                            m.tick = (*t as i64 + d).max(0) as u64;
                        }
                    }
                }
                ui.data_mut(|dd| dd.insert_temp(drag_id, (orig, acc)));
            }
        }
        if body.drag_stopped() {
            // Le parti coperte degli altri accordi vengono sovrascritte (o divise).
            for id in app.chord_selection() {
                app.project.place_chord(id);
            }
        }
        if right.dragged() {
            if let Some(h) = ui.ctx().pointer_latest_pos() {
                let e = snap(app, view.tick(h.x)).max(c.tick + 1);
                let old_end = c.tick + c.length;
                if let Some(cc) = app.project.chords.iter_mut().find(|x| x.id == c.id) {
                    cc.length = e - c.tick;
                }
                // Dentro un gruppo il bordo è una giunzione: l'accordo successivo si adatta.
                if c.group != 0 {
                    if let Some(n) = app.project.chords.iter_mut().find(|x| x.group == c.group && x.tick == old_end) {
                        let ne = n.tick + n.length;
                        if e < ne {
                            n.tick = e;
                            n.length = ne - e;
                        }
                    }
                }
            }
        }
        if left.drag_started() {
            ui.data_mut(|d| d.insert_temp(drag_id.with("left"), (c.tick, c.length)));
        }
        if left.dragged() {
            if let (Some(h), Some((t0, l0))) = (ui.ctx().pointer_latest_pos(), ui.data(|d| d.get_temp::<(u64, u64)>(drag_id.with("left")))) {
                let end = t0 + l0;
                let s = snap(app, view.tick(h.x)).min(end - 1);
                if let Some(cc) = app.project.chords.iter_mut().find(|x| x.id == c.id) {
                    if s >= t0 {
                        cc.tick = s;
                        cc.length = end - s;
                    } else {
                        cc.tick = t0;
                        cc.length = l0;
                    }
                }
            }
        }
        if left.drag_stopped() {
            // Allungando dal bordo sinistro l'inizio resta dov'è: a sinistra nasce una nuova
            // istanza dello stesso accordo (come in Logic).
            if let (Some(h), Some((t0, _))) = (ui.ctx().pointer_latest_pos(), ui.data(|d| d.get_temp::<(u64, u64)>(drag_id.with("left")))) {
                let s = snap(app, view.tick(h.x));
                if s < t0 {
                    let id = app.project.alloc_id();
                    app.project.chords.push(ChordMark { id, tick: s, length: t0 - s, ..c.clone() });
                    app.project.place_chord(id);
                }
            }
        }
        if right.drag_stopped() {
            app.project.place_chord(c.id);
        }
        body.context_menu(|ui| {
            if !sel.contains(&c.id) {
                app.select_chords(vec![c.id]);
            }
            chord_menu(app, ui, c);
        });
    }
    // Tab: nuovo accordo all'inizio della battuta successiva (quando la riga ha il fuoco).
    let _ = g;
}

fn select_in_cycle(app: &mut SonoraApp) {
    let (a, b) = (app.project.loop_start, app.project.loop_end);
    let v = app.project.chords.iter().filter(|c| c.tick >= a && c.tick < b).map(|c| c.id).collect();
    app.select_chords(v);
}

fn progressions_menu(app: &mut SonoraApp, ui: &mut Ui, at: u64) {
    crate::theme::menu_btn(ui, tx("Progressioni di accordi", "Chord Progressions"), |ui| {
        for p in engine::chords::PROGRESSIONS {
            if crate::theme::btn(ui, p).clicked() {
                let g = app.project.apply_progression(at, p);
                let v = app.project.chords.iter().filter(|c| c.group == g).map(|c| c.id).collect();
                app.select_chords(v);
                ui.close();
            }
        }
    });
}

fn chord_menu(app: &mut SonoraApp, ui: &mut Ui, c: &ChordMark) {
    let sel = app.chord_selection();
    if crate::theme::btn(ui, tx("Modifica accordo…", "Edit Chord…")).clicked() {
        crate::timeline::open_chord_editor(app, c.id);
        ui.close();
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Taglia", "Cut")).clicked() {
        app.copy_chords(true);
        ui.close();
    }
    if crate::theme::btn(ui, tx("Copia", "Copy")).clicked() {
        app.copy_chords(false);
        ui.close();
    }
    let clip = matches!(app.clipboard, Some(Clipboard::Chords(_)));
    if ui.add_enabled(clip, crate::theme::btnw(ui, tx("Incolla", "Paste"))).clicked() {
        if let Some(Clipboard::Chords(v)) = app.clipboard.clone() {
            app.paste_chords(&v);
        }
        ui.close();
    }
    if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
        app.delete_chords(&sel);
        ui.close();
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Trasponi accordi +1 semitono", "Transpose Chords +1 Semitone")).clicked() {
        app.project.transpose_chords(&sel, 1);
        ui.close();
    }
    if crate::theme::btn(ui, tx("Trasponi accordi -1 semitono", "Transpose Chords -1 Semitone")).clicked() {
        app.project.transpose_chords(&sel, -1);
        ui.close();
    }
    ui.separator();
    if ui.add_enabled(sel.len() > 1, crate::theme::btnw(ui, tx("Raggruppa accordi", "Group Chords"))).clicked() {
        app.project.group_chords(&sel);
        ui.close();
    }
    if ui.add_enabled(c.group != 0, crate::theme::btnw(ui, tx("Separa accordi", "Ungroup Chords"))).clicked() {
        app.project.ungroup_chords(c.group);
        ui.close();
    }
    let looped = if c.group != 0 { app.project.chord_loops.iter().any(|l| l.0 == c.group) } else { c.loop_len > 0 };
    if crate::theme::btn(ui, if looped { tx("Togli loop", "Loop Off") } else { tx("Loop", "Loop") }).clicked() {
        app.project.toggle_chord_loop(c.id);
        ui.close();
    }
    if ui.add_enabled(c.group != 0, crate::theme::btnw(ui, tx("Dimezza il ritmo degli accordi", "Halve Chord Rhythm"))).clicked() {
        app.project.scale_chord_rhythm(c.group, 2.0);
        ui.close();
    }
    if ui.add_enabled(c.group != 0, crate::theme::btnw(ui, tx("Raddoppia il ritmo degli accordi", "Double Chord Rhythm"))).clicked() {
        app.project.scale_chord_rhythm(c.group, 0.5);
        ui.close();
    }
    let at = if c.group != 0 { app.project.chord_group_span(c.group).map(|s| s.0).unwrap_or(c.tick) } else { c.tick };
    progressions_menu(app, ui, at);
    ui.separator();
    if crate::theme::btn(ui, tx("Analizza armatura di chiave", "Analyze Key Signature")).clicked() {
        if let Some(k) = app.project.analyze_chord_key(&sel) {
            app.status = engine::tf!("Tonalità: {}", "Key: {}", k.name());
            app.show_global = true;
            app.global_rows[5] = true;
        }
        ui.close();
    }
    if crate::theme::btn(ui, tx("Seleziona tutti gli accordi nel ciclo", "Select All Chords In Cycle Range")).clicked() {
        select_in_cycle(app);
        ui.close();
    }
}

/// Accordi della regione disegnati in basso nella regione (dopo il Chord ID).
pub fn paint_region_chords(p: &egui::Painter, r: &engine::Region, rect: Rect, view: View) {
    if r.p.chords.is_empty() || rect.height() < 30.0 {
        return;
    }
    let y0 = rect.bottom() - 13.0;
    for (rel, len, name) in &r.p.chords {
        let a = view.x((r.start + rel) as f64).max(rect.left());
        let b = view.x((r.start + rel + len) as f64).min(rect.right());
        if b <= a + 2.0 {
            continue;
        }
        let cr = Rect::from_min_max(pos2(a + 1.0, y0), pos2(b - 1.0, rect.bottom() - 2.0));
        p.rect_filled(cr, 2.0, Color32::from_black_alpha(110));
        p.with_clip_rect(cr).text(cr.left_center() + vec2(3.0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(9.5), theme::TEXT);
    }
    let _ = PPQ;
}

/// Menu contestuale della regione ▸ Accordi (voci di Logic 12.3).
pub fn region_chords_items(app: &mut SonoraApp, ui: &mut Ui, rid: u64) {
    let ids = app.selected_region_ids();
    let ids = if ids.contains(&rid) { ids } else { vec![rid] };
    if crate::theme::btn(ui, tx("Applica accordi della regione alla traccia Accordo", "Apply Region Chords to Chord Track")).clicked() {
        app.region_chords_to_track(&ids);
        ui.close();
    }
    if crate::theme::btn(ui, tx("Analizza accordi", "Analyze Chords")).clicked() {
        let mut n = 0;
        for &i in &ids {
            n += app.analyze_region_chords(i);
        }
        app.status = engine::tf!("Riconosciuti {n} accordi", "Detected {n} chords");
        ui.close();
    }
    if crate::theme::btn(ui, tx("Analizza armatura", "Analyze Key Signature")).clicked() {
        app.analyze_region_key(rid);
        ui.close();
    }
    ui.separator();
    let has = app.region_ref(rid).is_some_and(|r| !r.p.chords.is_empty());
    for (k, l) in [(0u8, tx("Taglia accordi della regione", "Cut Region Chords")), (1, tx("Copia accordi della regione", "Copy Region Chords")), (2, tx("Elimina accordi della regione", "Delete Region Chords"))] {
        if ui.add_enabled(has, crate::theme::btnw(ui, l)).clicked() {
            let Some(r) = app.region_ref(rid).cloned() else { return };
            if k < 2 {
                let v: Vec<ChordMark> = r.p.chords.iter().map(|(t, len, name)| ChordMark::new(0, *t, name, *len)).collect();
                app.clipboard = Some(Clipboard::Chords(v));
            }
            if k != 1 {
                if let Some(g) = app.region_mut(rid) {
                    g.p.chords.clear();
                }
            }
            ui.close();
        }
    }
}

impl SonoraApp {
    /// Analizza armatura: tonalità più probabile delle note della regione (profili di
    /// Krumhansl), scritta come cambio di armatura all'inizio della regione.
    pub fn analyze_region_key(&mut self, rid: u64) {
        let Some(r) = self.region_ref(rid).cloned() else { return };
        let mut w = [0f64; 12];
        for n in &r.notes {
            w[(n.pitch % 12) as usize] += n.length as f64;
        }
        let total: f64 = w.iter().sum();
        if total <= 0.0 {
            self.status = tx("Nessuna nota da analizzare", "No notes to analyze").into();
            return;
        }
        const MAJ: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
        const MIN: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];
        let corr = |prof: &[f64; 12], root: usize| -> f64 {
            let mx = w.iter().sum::<f64>() / 12.0;
            let my = prof.iter().sum::<f64>() / 12.0;
            let (mut num, mut dx, mut dy) = (0.0, 0.0, 0.0);
            for i in 0..12 {
                let x = w[(i + root) % 12] - mx;
                let y = prof[i] - my;
                num += x * y;
                dx += x * x;
                dy += y * y;
            }
            num / (dx * dy).sqrt().max(1e-9)
        };
        let mut best = (0usize, false, f64::MIN);
        for root in 0..12 {
            for (minor, prof) in [(false, &MAJ), (true, &MIN)] {
                let c = corr(prof, root);
                if c > best.2 {
                    best = (root, minor, c);
                }
            }
        }
        let tick = self.project.snap_bar_floor(r.start);
        self.project.key_changes.retain(|k| k.tick != tick);
        self.project.key_changes.push(engine::KeyChange { tick, root: best.0 as u8, minor: best.1 });
        self.project.key_changes.sort_by_key(|k| k.tick);
        self.show_global = true;
        self.global_rows[5] = true;
        self.status = engine::tf!("Armatura: {}", "Key: {}", crate::transport::short_key(best.0 as u8, best.1));
    }
}
