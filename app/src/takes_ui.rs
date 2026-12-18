//! Cartelle take nell'area tracce, come in Logic Pro: freccia di apertura, menu della cartella,
//! pulsante Composizione rapida con scorrimento (Quick Swipe Comping) e corsie delle take sotto la
//! traccia. Con Quick Swipe si compone trascinando sulle take (Maiusc = silenzio), si spostano i
//! bordi e le sezioni; senza Quick Swipe si spostano, accorciano e tagliano le regioni take.

use crate::app::{SonoraApp, Tool};
use crate::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use engine::lang::tx;
use engine::{Region, TakeItem, UnpackMode};

/// Altezza di una corsia take.
pub fn lane_h(app: &SonoraApp) -> f32 {
    (app.track_height * 0.75).clamp(22.0, 80.0)
}

/// Spazio delle corsie sotto la traccia (cartelle aperte).
pub fn lanes_height(app: &SonoraApp, ti: usize) -> f32 {
    let Some(t) = app.project.tracks.get(ti) else { return 0.0 };
    let n = t.regions.iter().filter(|r| r.take_open && r.is_take_folder()).map(|r| r.takes.len()).max().unwrap_or(0);
    n as f32 * lane_h(app)
}

/// Trascinamenti nelle corsie.
#[derive(Clone, Debug)]
enum LaneDrag {
    Swipe { rid: u64, take: usize, a: f64, shift: bool },
    Edge { rid: u64, seg: usize, start: bool, shift: bool },
    Section { rid: u64, seg: usize, from: f64 },
    Part { rid: u64, take: usize, part: usize, grab: f64, orig: u64 },
    Trim { rid: u64, take: usize, part: usize, start: bool, junction: bool },
}

/// Pulsanti nell'intestazione della cartella: freccia, Quick Swipe e menu. Restituisce true se il
/// puntatore è sopra uno di essi.
pub fn folder_header(app: &mut SonoraApp, ui: &mut Ui, r: &Region, rect: Rect, track: u64) -> bool {
    if !r.is_take_folder() || rect.width() < 30.0 {
        return false;
    }
    let p = ui.painter().clone();
    let y = rect.top() + 7.0;
    let arrow = Rect::from_center_size(pos2(rect.left() + 8.0, y), vec2(13.0, 13.0));
    let qs = Rect::from_center_size(pos2(rect.left() + 22.0, y), vec2(13.0, 13.0));
    let menu = Rect::from_min_max(pos2(rect.left() + 30.0, rect.top()), pos2((rect.left() + 30.0 + 110.0).min(rect.right() - 2.0), rect.top() + 14.0));
    let dark = Color32::from_rgb(0x15, 0x16, 0x18);
    // Freccia di apertura.
    let c = arrow.center();
    let pts = if r.take_open { vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)] } else { vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)] };
    p.add(egui::Shape::convex_polygon(pts, dark, Stroke::NONE));
    // Quick Swipe Comping (icona a "zig-zag").
    let qc = qs.center();
    let col = if r.quick_swipe { dark } else { dark.gamma_multiply(0.4) };
    p.rect_stroke(qs.shrink(1.0), CornerRadius::same(2), Stroke::new(1.0, col), StrokeKind::Inside);
    p.line_segment([qc + vec2(-4.0, 2.0), qc + vec2(-1.0, -2.0)], Stroke::new(1.2, col));
    p.line_segment([qc + vec2(-1.0, -2.0), qc + vec2(1.0, 2.0)], Stroke::new(1.2, col));
    p.line_segment([qc + vec2(1.0, 2.0), qc + vec2(4.0, -2.0)], Stroke::new(1.2, col));
    // Menu: numero/nome della take o del comp attivo con la freccina.
    p.rect_filled(menu.shrink(1.0), CornerRadius::same(3), Color32::from_black_alpha(40));
    p.with_clip_rect(menu).text(menu.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, format!("{} ⌄", r.folder_label()), FontId::proportional(10.0), dark);
    let rid = r.id;
    let ar = ui.interact(arrow, Id::unique(("tf_arrow", rid)), Sense::click()).on_hover_text(tx("Apri/chiudi la cartella take (Ctrl+Alt+F)", "Open/close the take folder (Control-F)"));
    if ar.clicked() {
        let open = !r.take_open;
        // Alt+clic: tutte le cartelle selezionate.
        let alt = ui.input(|i| i.modifiers.alt);
        let ids = if alt { app.selected_region_ids() } else { vec![rid] };
        for id in ids.into_iter().chain(std::iter::once(rid)) {
            if let Some(g) = app.region_mut(id) {
                if g.is_take_folder() {
                    g.take_open = open;
                }
            }
        }
    }
    let qr = ui.interact(qs, Id::unique(("tf_qs", rid)), Sense::click()).on_hover_text(tx("Composizione rapida con scorrimento", "Quick Swipe Comping"));
    if qr.clicked() {
        if let Some(g) = app.region_mut(rid) {
            g.quick_swipe = !g.quick_swipe;
        }
    }
    let mr = ui.interact(menu, Id::unique(("tf_menu", rid)), Sense::click()).on_hover_text(tx("Menu della cartella take", "Take Folder pop-up menu"));
    if mr.clicked() && !app.is_region_selected(rid) {
        app.select_region(track, rid);
    }
    egui::Popup::menu(&mr).show(|ui| take_menu(app, ui, rid, r));
    ar.hovered() || qr.hovered() || mr.hovered()
}

/// Menu della cartella take (come in Logic).
pub fn take_menu(app: &mut SonoraApp, ui: &mut Ui, rid: u64, r: &Region) {
    let active = r.active_item();
    // Comp, poi take.
    for it in r.take_items() {
        if matches!(it, TakeItem::Take(0)) && !r.comps.is_empty() {
            ui.separator();
        }
        if crate::theme::sel_label(ui, active == it, r.item_name(it)).clicked() {
            if let Some(g) = app.region_mut(rid) {
                match it {
                    TakeItem::Take(i) => g.select_take(i),
                    TakeItem::Comp(i) => g.select_comp(i),
                }
            }
            ui.close();
        }
    }
    ui.separator();
    let audio = r.takes.iter().any(|t| t.is_audio());
    if audio && crate::theme::sel_label(ui, r.quick_swipe, tx("Composizione rapida con scorrimento", "Quick Swipe Comping")).clicked() {
        if let Some(g) = app.region_mut(rid) {
            g.quick_swipe = !g.quick_swipe;
        }
    }
    ui.separator();
    let is_comp = matches!(active, TakeItem::Comp(_));
    if audio && crate::theme::btn(ui, tx("Duplica comp", "Duplicate Comp")).clicked() {
        if let Some(g) = app.region_mut(rid) {
            g.duplicate_comp();
        }
        ui.close();
    }
    if audio && crate::theme::btn(ui, tx("Crea nuovo comp", "Create New Comp")).clicked() {
        if let Some(g) = app.region_mut(rid) {
            g.create_new_comp();
        }
        ui.close();
    }
    let rename = if is_comp { tx("Rinomina comp", "Rename Comp") } else { tx("Rinomina take", "Rename Take") };
    if crate::theme::btn(ui, rename).clicked() {
        app.take_rename = Some((rid, active, r.item_name(active)));
        ui.close();
    }
    let del = if is_comp { tx("Elimina comp", "Delete Comp") } else { tx("Elimina take", "Delete Take") };
    if crate::theme::btn(ui, del).clicked() {
        if let Some(g) = app.region_mut(rid) {
            match active {
                TakeItem::Take(i) => g.delete_take(i),
                TakeItem::Comp(i) => g.delete_comp(i),
            }
        }
        ui.close();
    }
    if ui.add_enabled(is_comp && r.comps.len() > 1, crate::theme::btnw(ui, tx("Elimina tutti gli altri comp", "Delete all other Comps"))).clicked() {
        if let Some(g) = app.region_mut(rid) {
            g.delete_other_comps();
        }
        ui.close();
    }
    ui.separator();
    let (exp, mov) = if is_comp {
        (tx("Esporta comp attivo in nuova traccia", "Export active Comp to New Track"), tx("Sposta comp attivo in nuova traccia", "Move active Comp to New Track"))
    } else {
        (tx("Esporta take attiva in nuova traccia", "Export active Take to New Track"), tx("Sposta take attiva in nuova traccia", "Move active Take to New Track"))
    };
    if crate::theme::btn(ui, exp).clicked() {
        app.project.export_active_to_track(rid, false);
        ui.close();
    }
    if crate::theme::btn(ui, mov).clicked() {
        app.project.export_active_to_track(rid, true);
        app.fix_selection_pub();
        ui.close();
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Appiattisci", "Flatten")).clicked() {
        app.flatten_takes(rid);
        ui.close();
    }
    if audio && crate::theme::btn(ui, tx("Appiattisci e unisci", "Flatten and Merge")).clicked() {
        app.flatten_and_merge(rid);
        ui.close();
    }
    ui.separator();
    for (mode, l) in [
        (UnpackMode::SameChannel, tx("Spacchetta in tracce con lo stesso canale", "Unpack to Tracks with Same Channel")),
        (UnpackMode::Independent, tx("Spacchetta in tracce indipendenti", "Unpack to Independent Tracks")),
        (UnpackMode::IndependentMuteInactive, tx("Spacchetta in tracce indipendenti (silenzia inattive)", "Unpack to Independent Tracks (mute inactive)")),
        (UnpackMode::Alternatives, tx("Spacchetta in alternative di traccia", "Unpack to Track Alternatives")),
    ] {
        if crate::theme::btn(ui, l).clicked() {
            let n = app.project.unpack_take_folder_mode(rid, mode).len();
            app.fix_selection_pub();
            app.status = engine::tf!("Cartella take spacchettata ({n})", "Take folder unpacked ({n})");
            ui.close();
        }
    }
}

/// Finestra per rinominare take e comp.
pub fn rename_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some((rid, it, mut name)) = app.take_rename.clone() else { return };
    let mut done = None;
    egui::Modal::new(Id::unique("take_rename")).show(ctx, |ui| {
        ui.label(match it {
            TakeItem::Take(_) => tx("Nome della take:", "Take name:"),
            TakeItem::Comp(_) => tx("Nome del comp:", "Comp name:"),
        });
        let r = ui.text_edit_singleline(&mut name);
        r.request_focus();
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                done = Some(false);
            }
            if crate::theme::btn(ui, "OK").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                done = Some(true);
            }
        });
    });
    match done {
        Some(true) => {
            if let Some(g) = app.region_mut(rid) {
                g.rename_item(it, name);
            }
            app.take_rename = None;
        }
        Some(false) => app.take_rename = None,
        None => app.take_rename = Some((rid, it, name)),
    }
}

/// Corsie delle cartelle aperte della traccia `ti` nell'area `area` (sotto la riga della traccia).
pub fn lanes(app: &mut SonoraApp, ui: &mut Ui, ti: usize, area: Rect, view: crate::timeline::View) {
    if area.height() <= 0.0 {
        return;
    }
    let Some(track) = app.project.tracks.get(ti).cloned() else { return };
    let lh = lane_h(app);
    let painter = ui.painter().with_clip_rect(area);
    painter.rect_filled(area, 0.0, theme::LANE_ALT.gamma_multiply(0.9));
    let base = theme::track_color(track.color);
    let tool = app.tool;
    let drag_id = Id::unique(("lane_drag", track.id));
    let mut drag: Option<LaneDrag> = ui.data(|d| d.get_temp(drag_id));
    let shift = ui.input(|i| i.modifiers.shift);
    let alt = ui.input(|i| i.modifiers.alt);
    let pointer = ui.ctx().pointer_latest_pos();
    for r in track.regions.iter().filter(|r| r.take_open && r.is_take_folder()) {
        let rid = r.id;
        let x0 = view.x(r.start as f64);
        let x1 = view.x(r.end() as f64);
        let rel_of = |x: f32| -> u64 { (view.tick(x) - r.start as f64).clamp(0.0, r.length as f64) as u64 };
        let comp = if r.comp.is_empty() { vec![engine::CompSegment { start: 0, end: r.length, take: r.active_take }] } else { r.comp.clone() };
        for (k, take) in r.takes.iter().enumerate() {
            let lane = Rect::from_min_max(pos2(x0, area.top() + k as f32 * lh), pos2(x1, area.top() + (k + 1) as f32 * lh));
            if lane.right() < area.left() || lane.left() > area.right() {
                continue;
            }
            let col = take.color.map(theme::track_color).unwrap_or(base);
            painter.line_segment([lane.left_bottom(), lane.right_bottom()], Stroke::new(1.0, Color32::from_black_alpha(80)));
            // Regioni take.
            for part in &take.parts {
                let pr = Rect::from_min_max(pos2(view.x((r.start + part.start) as f64), lane.top() + 1.0), pos2(view.x((r.start + part.end()) as f64), lane.bottom() - 1.0));
                painter.rect_filled(pr, CornerRadius::same(3), col.gamma_multiply(0.22));
                painter.rect_stroke(pr, CornerRadius::same(3), Stroke::new(1.0, col.gamma_multiply(0.6)), StrokeKind::Inside);
            }
            // Sezioni del comp scelte in questa take: più chiare.
            for s in comp.iter().filter(|s| s.take == k && s.end > s.start) {
                let sr = Rect::from_min_max(pos2(view.x((r.start + s.start) as f64), lane.top() + 1.0), pos2(view.x((r.start + s.end) as f64), lane.bottom() - 1.0));
                painter.rect_filled(sr, CornerRadius::same(2), col.gamma_multiply(0.75));
            }
            // Contenuto: forma d'onda o note.
            for part in &take.parts {
                let pr = Rect::from_min_max(pos2(view.x((r.start + part.start) as f64), lane.top() + 12.0), pos2(view.x((r.start + part.end()) as f64), lane.bottom() - 2.0));
                if let Some(c) = &part.audio {
                    crate::wave::paint_clip(&painter, &app.project, &app.pool, r.start + part.start, c, r.start + part.start, r.start + part.end(), pr, area, &|x| view.tick(x), Color32::from_white_alpha(150));
                } else if !part.notes.is_empty() && pr.height() > 6.0 {
                    let lo = part.notes.iter().map(|n| n.pitch).min().unwrap_or(60) as f32;
                    let hi = part.notes.iter().map(|n| n.pitch).max().unwrap_or(72) as f32;
                    let span = (hi - lo).max(12.0);
                    for n in &part.notes {
                        let xa = view.x((r.start + part.start + n.start) as f64);
                        let xb = view.x((r.start + part.start + n.start + n.length) as f64).max(xa + 1.5);
                        let y = pr.bottom() - (n.pitch as f32 - lo) / span * pr.height();
                        painter.line_segment([pos2(xa, y), pos2(xb, y)], Stroke::new(2.0, Color32::from_white_alpha(190)));
                    }
                }
            }
            painter.text(pos2(x0.max(area.left()) + 4.0, lane.top() + 2.0), Align2::LEFT_TOP, &take.name, FontId::proportional(10.0), theme::TEXT);
            // Interazione.
            let resp = ui.interact(lane.intersect(area), Id::unique(("take_lane", rid, k)), Sense::click_and_drag());
            resp.context_menu(|ui| lane_context(app, ui, rid));
            let header = |p: Pos2| p.y < lane.top() + 12.0;
            let qs = r.quick_swipe && take.is_audio();
            // Puntatore sui bordi di una sezione del comp di questa take.
            let near_edge = |p: Pos2| -> Option<(usize, bool)> {
                for (si, s) in comp.iter().enumerate().filter(|(_, s)| s.take == k) {
                    let (xa, xb) = (view.x((r.start + s.start) as f64), view.x((r.start + s.end) as f64));
                    if (p.x - xa).abs() < 5.0 {
                        return Some((si, true));
                    }
                    if (p.x - xb).abs() < 5.0 {
                        return Some((si, false));
                    }
                }
                None
            };
            let in_section = |p: Pos2| -> Option<usize> {
                let rel = rel_of(p.x);
                comp.iter().position(|s| s.take == k && rel >= s.start && rel < s.end)
            };
            if let Some(hp) = pointer.filter(|p| lane.contains(*p)) {
                if qs && tool == Tool::Pointer || tool == Tool::Pencil {
                    if near_edge(hp).is_some() {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    } else if in_section(hp).is_some() && !header(hp) {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    }
                } else if !qs && tool == Tool::Pointer {
                    if take.parts.iter().any(|q| (hp.x - view.x((r.start + q.start) as f64)).abs() < 5.0 || (hp.x - view.x((r.start + q.end()) as f64)).abs() < 5.0) {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    }
                }
            }
            if resp.clicked() {
                let Some(hp) = resp.interact_pointer_pos() else { continue };
                let rel = rel_of(hp.x);
                match tool {
                    Tool::Scissors => {
                        if alt {
                            // Alt: tagli uguali fino alla fine della regione take.
                            if let Some(pi) = take.part_at(rel) {
                                let part = &take.parts[pi];
                                let step = rel - part.start;
                                let mut at = rel;
                                while step > 0 && at < part.end() {
                                    app.project.cut_take_part(rid, k, at);
                                    at += step;
                                }
                            }
                        } else {
                            app.project.cut_take_part(rid, k, rel);
                        }
                    }
                    Tool::Eraser => {
                        if let Some(g) = app.region_mut(rid) {
                            g.delete_take(k);
                        }
                    }
                    Tool::Text => app.take_rename = Some((rid, TakeItem::Take(k), take.name.clone())),
                    _ if shift && header(hp) => {
                        if let Some(g) = app.region_mut(rid) {
                            g.comp_toggle_take(k);
                        }
                    }
                    _ if shift => {
                        // Maiusc+clic su una sezione scelta: la toglie dal comp.
                        if let Some(si) = in_section(hp) {
                            let s = comp[si];
                            if let Some(g) = app.region_mut(rid) {
                                g.comp_clear(s.start, s.end);
                            }
                        }
                    }
                    _ if !qs => {
                        // Senza Quick Swipe: Alt+clic sull'intestazione ascolta la take.
                        if alt || header(hp) {
                            if let Some(g) = app.region_mut(rid) {
                                g.select_take(k);
                            }
                        }
                    }
                    _ => {
                        if let Some(g) = app.region_mut(rid) {
                            if g.comp.is_empty() {
                                g.select_take(k);
                            } else {
                                // La sezione del comp che contiene il punto passa a questa take; in un
                                // buco si prende lo spazio tra le sezioni vicine.
                                let segs = g.comp.clone();
                                let (a, b) = match segs.iter().find(|s| rel >= s.start && rel < s.end) {
                                    Some(s) => (s.start, s.end),
                                    None => {
                                        let a = segs.iter().filter(|s| s.end <= rel).map(|s| s.end).max().unwrap_or(0);
                                        let b = segs.iter().filter(|s| s.start > rel).map(|s| s.start).min().unwrap_or(g.length);
                                        (a, b)
                                    }
                                };
                                g.comp_assign(a, b, k);
                            }
                        }
                    }
                }
                if !app.is_region_selected(rid) {
                    app.select_region(track.id, rid);
                }
            }
            if resp.drag_started() {
                if let Some(hp) = ui.input(|i| i.pointer.press_origin()) {
                    let rel = rel_of(hp.x);
                    drag = if qs && matches!(tool, Tool::Pointer | Tool::Pencil) {
                        if let Some((seg, start)) = near_edge(hp) {
                            Some(LaneDrag::Edge { rid, seg, start, shift })
                        } else if let Some(seg) = in_section(hp).filter(|_| !header(hp) && !shift) {
                            Some(LaneDrag::Section { rid, seg, from: view.tick(hp.x) })
                        } else {
                            Some(LaneDrag::Swipe { rid, take: k, a: view.tick(hp.x), shift })
                        }
                    } else if tool == Tool::Pointer {
                        let edge = take.parts.iter().enumerate().find_map(|(pi, q)| {
                            let (xa, xb) = (view.x((r.start + q.start) as f64), view.x((r.start + q.end()) as f64));
                            if (hp.x - xa).abs() < 5.0 {
                                Some((pi, true))
                            } else if (hp.x - xb).abs() < 5.0 {
                                Some((pi, false))
                            } else {
                                None
                            }
                        });
                        match edge {
                            // In alto: bordo condiviso con la regione vicina (junction).
                            Some((part, start)) => Some(LaneDrag::Trim { rid, take: k, part, start, junction: header(hp) }),
                            None => take.part_at(rel).map(|part| LaneDrag::Part { rid, take: k, part, grab: view.tick(hp.x), orig: take.parts[part].start }),
                        }
                    } else {
                        None
                    };
                    if !app.is_region_selected(rid) {
                        app.select_region(track.id, rid);
                    }
                }
            }
        }
        // Anteprima e rilascio dei trascinamenti di questa cartella.
        let Some(hp) = pointer else { continue };
        let released = ui.input(|i| i.pointer.any_released());
        match drag.clone() {
            Some(LaneDrag::Swipe { rid: d, take, a, shift: sh }) if d == rid => {
                let lane = Rect::from_min_max(pos2(x0, area.top() + take as f32 * lh), pos2(x1, area.top() + (take + 1) as f32 * lh));
                // Allinea ▸ Allinea composizione rapida con scorrimento.
                let snap_swipe = app.snap.on && app.snap.swipe;
                let g = app.tstep(view.ppt);
                let sn = |t: f64| if snap_swipe { crate::snap::round(&app.project, g, t) as f64 } else { t };
                let (a, b) = (sn(a), sn(view.tick(hp.x)));
                let (xa, xb) = (view.x(a.min(b)), view.x(a.max(b)));
                let col = if sh { theme::METER_RED } else { Color32::WHITE };
                painter.rect_stroke(Rect::from_x_y_ranges(xa..=xb, lane.shrink(1.0).y_range()), CornerRadius::same(2), Stroke::new(1.5, col), StrokeKind::Inside);
                if released {
                    let (sa, sb) = ((a.min(b) - r.start as f64).max(0.0) as u64, (a.max(b) - r.start as f64).max(0.0) as u64);
                    if let Some(g) = app.region_mut(rid) {
                        if sh { g.comp_clear(sa, sb) } else { g.comp_assign(sa, sb, take) }
                    }
                    drag = None;
                }
            }
            Some(LaneDrag::Edge { rid: d, seg, start, shift: sh }) if d == rid => {
                let mut x = hp.x.clamp(x0, x1);
                if app.snap.on && app.snap.swipe {
                    let t = crate::snap::round(&app.project, app.tstep(view.ppt), view.tick(x));
                    x = view.x(t as f64);
                }
                painter.line_segment([pos2(x, area.top()), pos2(x, area.top() + r.takes.len() as f32 * lh)], Stroke::new(1.5, Color32::WHITE));
                if released {
                    if let Some(g) = app.region_mut(rid) {
                        let mut segs = g.comp.clone();
                        segs.sort_by_key(|s| s.start);
                        g.comp_move_edge(seg.min(segs.len().saturating_sub(1)), start, rel_of(x), sh);
                    }
                    drag = None;
                }
            }
            Some(LaneDrag::Section { rid: d, seg, from }) if d == rid => {
                let delta = view.tick(hp.x) - from;
                if let Some(s) = comp.get(seg) {
                    let lane_y = area.top() + s.take as f32 * lh;
                    let sr = Rect::from_min_max(pos2(view.x(r.start as f64 + s.start as f64 + delta), lane_y + 1.0), pos2(view.x(r.start as f64 + s.end as f64 + delta), lane_y + lh - 1.0));
                    painter.rect_stroke(sr, CornerRadius::same(2), Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside);
                }
                if released {
                    if let Some(g) = app.region_mut(rid) {
                        g.comp_move_section(seg, delta as i64);
                    }
                    drag = None;
                }
            }
            Some(LaneDrag::Part { rid: d, take, part, grab, orig }) if d == rid => {
                let delta = view.tick(hp.x) - grab;
                let to = (((hp.y - area.top()) / lh).floor().max(0.0) as usize).min(r.takes.len());
                if let Some(q) = r.takes.get(take).and_then(|t| t.parts.get(part)) {
                    let ns = (orig as f64 + delta).max(0.0);
                    let y = area.top() + to as f32 * lh;
                    let pr = Rect::from_min_max(pos2(view.x(r.start as f64 + ns), y + 1.0), pos2(view.x(r.start as f64 + ns + q.length as f64), y + lh - 1.0));
                    painter.rect_stroke(pr, CornerRadius::same(3), Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside);
                    if released {
                        let snapped = crate::timeline::snap_tick(app, view, r.start as f64 + ns).saturating_sub(r.start);
                        app.project.move_take_part(rid, take, part, snapped, to);
                        drag = None;
                    }
                }
            }
            Some(LaneDrag::Trim { rid: d, take, part, start, junction }) if d == rid => {
                let x = hp.x.clamp(x0, x1);
                painter.line_segment([pos2(x, area.top() + take as f32 * lh), pos2(x, area.top() + (take + 1) as f32 * lh)], Stroke::new(1.5, Color32::WHITE));
                if released {
                    let t = crate::timeline::snap_tick(app, view, view.tick(x)).saturating_sub(r.start);
                    if start {
                        app.project.trim_take_part(rid, take, part, Some(t), None, junction);
                    } else {
                        app.project.trim_take_part(rid, take, part, None, Some(t), junction);
                    }
                    drag = None;
                }
            }
            _ => {}
        }
    }
    if !ui.input(|i| i.pointer.any_down()) && !ui.input(|i| i.pointer.any_released()) {
        drag = None;
    }
    ui.data_mut(|d| match drag {
        Some(x) => {
            d.insert_temp(drag_id, x);
        }
        None => d.remove::<LaneDrag>(drag_id),
    });
}

/// Menu contestuale delle regioni take (corsie).
pub fn lane_context(app: &mut SonoraApp, ui: &mut Ui, rid: u64) {
    if crate::theme::btn(ui, tx("Taglia ai bordi delle sezioni del comp", "Slice at Comp Section Borders")).clicked() {
        let p = app.project.clone();
        if let Some(g) = app.region_mut(rid) {
            g.slice_at_comp_borders(&p);
        }
        ui.close();
    }
    if crate::theme::btn(ui, tx("Accorcia alle sezioni attive del comp", "Trim to Active Comp Sections")).clicked() {
        let p = app.project.clone();
        if let Some(g) = app.region_mut(rid) {
            g.trim_to_active_comp_sections(&p);
        }
        ui.close();
    }
}
