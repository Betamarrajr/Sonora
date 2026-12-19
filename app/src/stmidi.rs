//! Editor «Ritmo smart» delle regioni MIDI nell'area editor in basso (scheda Ritmo smart).
//! Manuale di Logic, «Work in the Smart Tempo Editor»: menu Modifica e Vista, pulsante Modalità
//! suggerimento (altrimenti Marcatori dei battiti), Aggancia, nome della regione, posizione,
//! ritmo rilevato con ×2 e ÷2, metro, metronomo, zoom, panoramica dell'intera regione e vista
//! principale con battere e battiti. In modalità Suggerimento il clic nel terzo superiore aggiunge
//! un suggerimento di battere e nel terzo inferiore uno di battito (D e T alla testina durante la
//! riproduzione); in modalità Marcatori i marcatori si trascinano. L'analisi e le modifiche si
//! salvano nella regione (`Region::smart_tempo`, engine/src/stmidi.rs).

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Id, Key, Rect, Sense, Stroke, Ui, pos2, vec2};
use engine::lang::tx;
use engine::stmidi::{self, MidiSmartTempo};
use engine::PPQ;

use crate::app::SonoraApp;
use crate::menumodel::Mb;

const OVERVIEW_H: f32 = 44.0;
const DOWNBEAT: Color32 = Color32::from_rgb(0xf5, 0xc2, 0x3c);
const BEAT: Color32 = Color32::from_rgb(0x9a, 0x86, 0x4c);
const HINT: Color32 = Color32::from_rgb(0x5e, 0xb8, 0xff);

/// Regione MIDI dell'editor e sua analisi (creata alla prima apertura, come in Logic).
fn region(app: &mut SonoraApp) -> Option<(u64, u64)> {
    let (t, r) = app.selected_region?;
    let reg = app.project.region_by_id(r)?;
    if reg.audio.is_some() {
        return None;
    }
    if reg.smart_tempo.is_none() {
        let bpb = app.project.bar_at(reg.start).beats;
        let st = stmidi::analyze(reg, bpb, &[]);
        if let Some(rr) = app.project.region_mut_by_id(r) {
            rr.smart_tempo = Some(st);
        }
    }
    Some((t, r))
}

fn st(app: &SonoraApp, r: u64) -> Option<MidiSmartTempo> {
    app.project.region_by_id(r).and_then(|x| x.smart_tempo.clone())
}

fn set_st(app: &mut SonoraApp, r: u64, s: MidiSmartTempo) {
    if let Some(rr) = app.project.region_mut_by_id(r) {
        rr.smart_tempo = Some(s);
    }
}

/// Nuova analisi con i suggerimenti attuali (Applica modifiche / Analizza tempo).
pub fn reanalyze(app: &mut SonoraApp, r: u64) {
    let Some(reg) = app.project.region_by_id(r) else { return };
    let hints = reg.smart_tempo.as_ref().map(|s| s.hints.clone()).unwrap_or_default();
    let bpb = reg.smart_tempo.as_ref().map(|s| s.bpb).unwrap_or_else(|| app.project.bar_at(reg.start).beats);
    let s = stmidi::analyze(reg, bpb, &hints);
    set_st(app, r, s);
}

/// Menu Modifica dell'editor (manuale, «Apply tempo actions»).
pub fn edit_mb(app: &mut SonoraApp, m: &mut Mb) {
    let r = app.selected_region.map(|x| x.1);
    let has = r.and_then(|r| st(app, r)).is_some_and(|s| s.markers.len() >= 2);
    if m.item(has, tx("Applica il tempo della regione al tempo del progetto", "Apply Region Tempo to Project Tempo"), "") {
        if let Some((t, r)) = app.selected_region {
            stmidi::apply_region_tempo(&mut app.project, t, r, true);
        }
    }
    if m.item(has, tx("Applica il tempo del progetto alla regione e al battere", "Apply Project Tempo to Region and Downbeat"), "") {
        if let Some(r) = r {
            stmidi::apply_project_tempo(&mut app.project, r);
        }
    }
    m.sep();
    if m.check(true, app.ed.st_auto_apply, tx("Applica modifiche automaticamente", "Apply Changes Automatically"), "") {
        app.ed.st_auto_apply = !app.ed.st_auto_apply;
    }
    m.sep();
    if m.item(r.is_some(), tx("Analizza tempo", "Analyze Tempo"), "") {
        if let Some(r) = r {
            reanalyze(app, r);
        }
    }
    let hints = r.and_then(|r| st(app, r)).is_some_and(|s| !s.hints.is_empty());
    if m.item(hints, tx("Cancella suggerimenti", "Clear Hints"), "") {
        if let Some(r) = r {
            if let Some(mut s) = st(app, r) {
                s.hints.clear();
                set_st(app, r, s);
                if app.ed.st_auto_apply {
                    reanalyze(app, r);
                }
            }
        }
    }
    if m.item(r.is_some(), tx("Rimuovi informazioni sul tempo", "Remove Tempo Information"), "") {
        if let Some(rr) = r.and_then(|r| app.project.region_mut_by_id(r)) {
            rr.smart_tempo = None;
        }
    }
}

/// Menu Vista dell'editor.
pub fn view_mb(app: &mut SonoraApp, m: &mut Mb) {
    if m.cmd_check(app, true, app.win.scroll_in_play, tx("Riproduzione con scorrimento", "Scroll in Play"), crate::keys::Action::ScrollInPlay) {
        app.win.scroll_in_play = !app.win.scroll_in_play;
    }
    if m.check(true, app.ed.st_curve, tx("Mostra sovrapposizione curva tempo", "Show Tempo Curve Overlay"), "") {
        app.ed.st_curve = !app.ed.st_curve;
    }
}

/// Barra locale: Modifica/Vista, Suggerimento, Aggancia, nome, posizione, ritmo ×2/÷2, metro,
/// metronomo, zoom.
pub fn toolbar(app: &mut SonoraApp, ui: &mut Ui, bar: Rect) {
    use crate::editorparity::chrome as ch;
    ui.painter().rect_filled(bar, 0.0, ch::BAR);
    let reg = region(app);
    let (l, r, y) = (bar.left(), bar.right(), bar.top() + 8.0);
    let at = |x: f32, w: f32| Rect::from_min_size(pos2(x, y), vec2(w, 23.0));
    let menus = [(at(l + 8.0, 89.0), tx("Modifica", "Edit")), (at(l + 97.0, 67.0), tx("Vista", "View"))];
    ch::menus(app, ui, &menus, &mut |app, k, m| match k {
        0 => edit_mb(app, m),
        _ => view_mb(app, m),
    });
    if ch::toggle(ui, at(l + 176.0, 37.0), app.ed.st_hint_mode, ch::SEG_ON, true, "st_hint", tx("Modalità suggerimento", "Hint Mode"), |p, c, col| {
        p.text(c, Align2::CENTER_CENTER, "D T", FontId::proportional(11.0), col);
    }) {
        app.ed.st_hint_mode = !app.ed.st_hint_mode;
    }
    if ch::toggle(ui, at(l + 218.0, 37.0), app.ed.st_catch, ch::SEG_ON, true, "st_catch", tx("Aggancia", "Catch"), |p, c, col| crate::widgets::paint_glyph(p, c, crate::widgets::Glyph::FollowPlayhead, col)) {
        app.ed.st_catch = !app.ed.st_catch;
    }
    let Some((_, rid)) = reg else { return };
    let Some(s) = st(app, rid) else { return };
    let name = app.project.region_by_id(rid).map(|r| r.name.clone()).unwrap_or_default();
    let p = ui.painter();
    let nr = at(l + 266.0, 160.0);
    p.rect_filled(nr, CornerRadius::same(4), Color32::from_rgb(0x2c, 0x2c, 0x2c));
    p.with_clip_rect(nr.shrink(4.0)).text(pos2(nr.left() + 8.0, nr.center().y), Align2::LEFT_CENTER, &name, FontId::proportional(12.0), Color32::WHITE);
    // Posizione della testina in misure e battiti.
    let pos = app.position().max(0.0) as u64;
    let bar_i = app.project.bar_at(pos);
    let beat = (pos - bar_i.start) / bar_i.beat_len().max(1) + 1;
    let pr = at(l + 434.0, 70.0);
    p.rect_filled(pr, CornerRadius::same(4), Color32::from_rgb(0x2c, 0x2c, 0x2c));
    p.text(pr.center(), Align2::CENTER_CENTER, format!("{} {}", bar_i.index + 1, beat), FontId::proportional(12.0), Color32::WHITE);
    // Ritmo rilevato (Variabile se non costante), ×2 e ÷2, metro.
    let start = app.project.region_by_id(rid).map(|r| r.start).unwrap_or(0);
    let bpm = app.project.bpm_at(start);
    let tr = at(l + 512.0, 92.0);
    p.rect_filled(tr, CornerRadius::same(4), Color32::from_rgb(0x2c, 0x2c, 0x2c));
    let tempo_txt = if s.constant() { format!("{:.2}", s.tempo(bpm)).replace('.', ",") } else { tx("Variabile", "Variable").to_string() };
    p.text(tr.center(), Align2::CENTER_CENTER, tempo_txt, FontId::proportional(12.0), Color32::WHITE);
    let x2 = at(l + 608.0, 30.0);
    let h2 = at(l + 640.0, 30.0);
    for (k, rr, lab) in [(0, x2, "×2"), (1, h2, "÷2")] {
        crate::timeline::seg_group(ui, &[rr], &[false]);
        ui.painter().text(rr.center(), Align2::CENTER_CENTER, lab, FontId::proportional(12.0), Color32::WHITE);
        if ui.interact(rr, Id::unique(("st_x2", k)), Sense::click()).on_hover_text(if k == 0 { tx("Raddoppia il ritmo", "Double Tempo") } else { tx("Dimezza il ritmo", "Half Tempo") }).clicked() {
            let mut s2 = s.clone();
            if k == 0 { s2.double() } else { s2.half() }
            set_st(app, rid, s2);
        }
    }
    let sr = at(l + 678.0, 52.0);
    crate::timeline::seg_group(ui, &[sr], &[false]);
    ui.painter().text(sr.center(), Align2::CENTER_CENTER, format!("{}/4", s.bpb), FontId::proportional(12.0), Color32::WHITE);
    let sresp = ui.interact(sr, Id::unique("st_sig"), Sense::click());
    egui::Popup::menu(&sresp).show(|ui| {
        for b in 2..=7u32 {
            if crate::theme::sel_label(ui, s.bpb == b, format!("{b}/4")).clicked() {
                let mut s2 = s.clone();
                s2.bpb = b;
                set_st(app, rid, s2);
                ui.close();
            }
        }
    });
    // Metronomo e zoom orizzontale a destra.
    if ch::toggle(ui, at(r - 140.0, 37.0), app.project.metronome, ch::SEG_ON, true, "st_metro", tx("Metronomo", "Metronome"), |p, c, col| {
        // Metronomo disegnato: piramide e asta inclinata.
        let st = Stroke::new(1.3, col);
        p.line_segment([c + vec2(-6.0, 7.0), c + vec2(6.0, 7.0)], st);
        p.line_segment([c + vec2(-6.0, 7.0), c + vec2(-2.5, -7.0)], st);
        p.line_segment([c + vec2(6.0, 7.0), c + vec2(2.5, -7.0)], st);
        p.line_segment([c + vec2(-2.5, -7.0), c + vec2(2.5, -7.0)], st);
        p.line_segment([c + vec2(0.0, 4.0), c + vec2(5.0, -5.0)], st);
    }) {
        crate::recwin::toggle_metronome(app);
    }
    let hz = Rect::from_min_size(pos2(r - 96.0, bar.top() + 6.0), vec2(82.0, 25.0));
    let (lo, hi) = (12f32.ln(), 400f32.ln());
    let mut f = ((app.ed.st_ppb.ln() - lo) / (hi - lo)).clamp(0.0, 1.0);
    if crate::timeline::zoom_slider(ui, hz, &mut f, "st_zoom").on_hover_text(tx("Zoom orizzontale", "Horizontal Zoom")).changed() {
        app.ed.st_ppb = (lo + f * (hi - lo)).exp();
    }
}

/// Panoramica (intera regione con il rettangolo della parte visibile) e vista principale.
pub fn editor(app: &mut SonoraApp, ui: &mut Ui) {
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, Color32::from_rgb(0x26, 0x26, 0x26));
    let Some((_, rid)) = region(app) else {
        ui.painter().text(full.center(), Align2::CENTER_CENTER, tx("Nessuna regione selezionata", "No Region Selected"), FontId::proportional(13.0), Color32::from_gray(0x90));
        return;
    };
    let Some(reg) = app.project.region_by_id(rid).cloned() else { return };
    let Some(mut s) = reg.smart_tempo.clone() else { return };
    let len = reg.length.max(1);
    let (lo_p, hi_p) = reg.notes.iter().fold((127u8, 0u8), |a, n| (a.0.min(n.pitch), a.1.max(n.pitch)));
    let prange = (hi_p.saturating_sub(lo_p) as f32).max(12.0);
    // --- panoramica
    let ov = Rect::from_min_size(full.min + vec2(8.0, 6.0), vec2(full.width() - 16.0, OVERVIEW_H));
    let main = Rect::from_min_max(pos2(full.left() + 8.0, ov.bottom() + 8.0), full.max - vec2(8.0, 8.0));
    // La vista principale mostra almeno l'intera regione (lo zoom ingrandisce da lì).
    let fit = main.width() / (len as f32 / PPQ as f32).max(0.25);
    let ppt = app.ed.st_ppb.max(fit) / PPQ as f32;
    let max_scroll = (len as f32 * ppt - main.width()).max(0.0);
    // Aggancia: la vista segue la testina (al centro con Riproduzione con scorrimento).
    let pos_rel = app.position() - reg.start as f64;
    if app.ed.st_catch && app.playing() && pos_rel >= 0.0 && pos_rel <= len as f64 {
        let px = pos_rel as f32 * ppt;
        if app.win.scroll_in_play {
            app.ed.st_scroll = (px - main.width() / 2.0).round();
        } else if px - app.ed.st_scroll > main.width() - 10.0 || px < app.ed.st_scroll {
            app.ed.st_scroll = px.round();
        }
    }
    app.ed.st_scroll = app.ed.st_scroll.clamp(0.0, max_scroll);
    let scroll = app.ed.st_scroll;
    let ox = |t: f64| ov.left() + (t / len as f64) as f32 * ov.width();
    let mx = |t: f64| main.left() + t as f32 * ppt - scroll;
    let p = ui.painter();
    p.rect_filled(ov, CornerRadius::same(3), Color32::from_rgb(0x1c, 0x1c, 0x1c));
    for n in &reg.notes {
        let y = ov.bottom() - 4.0 - (n.pitch.saturating_sub(lo_p) as f32 / prange) * (ov.height() - 8.0);
        p.line_segment([pos2(ox(n.start as f64), y), pos2(ox((n.start + n.length) as f64).max(ox(n.start as f64) + 1.0), y)], Stroke::new(2.0, Color32::from_rgb(0x6d, 0xb4, 0x40)));
    }
    for (k, m) in s.markers.iter().enumerate().filter(|(k, _)| s.is_downbeat(*k)) {
        let _ = k;
        p.line_segment([pos2(ox(*m as f64), ov.top() + 2.0), pos2(ox(*m as f64), ov.top() + 10.0)], Stroke::new(1.0, DOWNBEAT));
    }
    // Curva del tempo sovrapposta (Vista ▸ Mostra sovrapposizione curva tempo).
    if app.ed.st_curve && s.markers.len() >= 2 {
        let bpm = app.project.bpm_at(reg.start);
        let tempos: Vec<f64> = s.markers.windows(2).map(|w| bpm * PPQ as f64 / (w[1] - w[0]).max(1) as f64).collect();
        let (tmin, tmax) = tempos.iter().fold((f64::MAX, f64::MIN), |a, t| (a.0.min(*t), a.1.max(*t)));
        let span = (tmax - tmin).max(10.0);
        let pts: Vec<egui::Pos2> = s.markers.windows(2).zip(&tempos).flat_map(|(w, t)| {
            let y = ov.bottom() - 4.0 - ((t - tmin) / span) as f32 * (ov.height() - 8.0);
            [pos2(ox(w[0] as f64), y), pos2(ox(w[1] as f64), y)]
        }).collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.5, Color32::from_rgb(0xff, 0x8c, 0x3c))));
    }
    let vis = Rect::from_min_max(pos2(ox((scroll / ppt) as f64), ov.top()), pos2(ox(((scroll + main.width()) / ppt) as f64).min(ov.right()), ov.bottom()));
    p.rect_stroke(vis, CornerRadius::same(2), Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
    let oresp = ui.interact(ov, Id::unique("st_overview"), Sense::click_and_drag());
    if let Some(pp) = oresp.interact_pointer_pos() {
        let t = ((pp.x - ov.left()) / ov.width()).clamp(0.0, 1.0) as f64 * len as f64;
        if oresp.double_clicked() {
            app.seek(reg.start + t as u64);
            if !app.playing() {
                app.toggle_play();
            }
        } else if oresp.dragged() || oresp.clicked() {
            app.ed.st_scroll = (t as f32 * ppt - main.width() / 2.0).clamp(0.0, max_scroll);
        }
    }
    // --- vista principale
    let p = ui.painter_at(main);
    p.rect_filled(main, 0.0, Color32::from_rgb(0x2d, 0x2d, 0x2d));
    let third = main.height() / 3.0;
    p.line_segment([pos2(main.left(), main.top() + third), pos2(main.right(), main.top() + third)], Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x36)));
    p.line_segment([pos2(main.left(), main.bottom() - third), pos2(main.right(), main.bottom() - third)], Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x36)));
    for n in &reg.notes {
        let y = main.bottom() - third - 6.0 - (n.pitch.saturating_sub(lo_p) as f32 / prange) * (third - 12.0);
        let r = Rect::from_min_max(pos2(mx(n.start as f64), y - 2.5), pos2(mx((n.start + n.length) as f64).max(mx(n.start as f64) + 2.0), y + 2.5));
        p.rect_filled(r, CornerRadius::same(1), Color32::from_rgb(0x6d, 0xb4, 0x40));
    }
    let mut bar_no = 0;
    let mut marker_rects = Vec::new();
    for (k, m) in s.markers.iter().enumerate() {
        let x = mx(*m as f64).round() + 0.5;
        let down = s.is_downbeat(k);
        if down {
            bar_no += 1;
        }
        let (col, top) = if down { (DOWNBEAT, main.top()) } else { (BEAT, main.top() + third) };
        p.line_segment([pos2(x, top), pos2(x, main.bottom())], Stroke::new(if down { 1.5 } else { 1.0 }, col));
        if down {
            p.text(pos2(x + 3.0, main.top() + 2.0), Align2::LEFT_TOP, bar_no.to_string(), FontId::proportional(11.0), col);
        }
        marker_rects.push((k, Rect::from_min_max(pos2(x - 4.0, top), pos2(x + 4.0, main.bottom()))));
    }
    for (t, down) in &s.hints {
        let x = mx(*t as f64);
        let (y0, y1) = if *down { (main.top(), main.top() + third) } else { (main.bottom() - third, main.bottom()) };
        p.line_segment([pos2(x, y0), pos2(x, y1)], Stroke::new(2.0, HINT));
        p.text(pos2(x + 3.0, if *down { y0 + 14.0 } else { y1 - 14.0 }), Align2::LEFT_CENTER, if *down { "D" } else { "T" }, FontId::proportional(10.0), HINT);
    }
    if pos_rel >= 0.0 {
        let x = mx(pos_rel);
        p.line_segment([pos2(x, main.top()), pos2(x, main.bottom())], Stroke::new(1.0, Color32::WHITE));
    }
    let resp = ui.interact(main, Id::unique("st_main"), Sense::click_and_drag());
    let tick_at = |x: f32| (((x - main.left() + scroll) / ppt).max(0.0) as u64).min(len);
    let mut changed_hints = false;
    if app.ed.st_hint_mode {
        // Clic: terzo superiore = battere, terzo inferiore = battito; clic destro su un
        // suggerimento lo elimina; trascinamento lo sposta.
        if resp.clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                let rel = pp.y - main.top();
                if rel < third || rel > main.height() - third {
                    s.hints.push((tick_at(pp.x), rel < third));
                    changed_hints = true;
                }
            }
        }
        if resp.secondary_clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                if let Some(k) = s.hints.iter().position(|h| (mx(h.0 as f64) - pp.x).abs() < 5.0) {
                    s.hints.remove(k);
                    changed_hints = true;
                }
            }
        }
    } else {
        if resp.drag_started() {
            if let Some(pp) = resp.interact_pointer_pos() {
                app.ed.st_drag = marker_rects.iter().find(|(_, r)| r.contains(pp)).map(|(k, _)| *k);
            }
        }
        if let (Some(k), Some(pp)) = (app.ed.st_drag, resp.interact_pointer_pos()) {
            if resp.dragged() {
                s.move_marker(k, tick_at(pp.x));
                set_st(app, rid, s.clone());
            }
        }
        if resp.drag_stopped() {
            app.ed.st_drag = None;
        }
        if resp.hover_pos().is_some_and(|h| marker_rects.iter().any(|(_, r)| r.contains(h))) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
    }
    // D/T alla testina durante la riproduzione (manuale: «tapping the D and T keys»).
    if app.ed.st_hint_mode && app.playing() && pos_rel >= 0.0 && pos_rel <= len as f64 && !ui.ctx().text_edit_focused() {
        for (key, down) in [(Key::D, true), (Key::T, false)] {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                s.hints.push((pos_rel as u64, down));
                changed_hints = true;
            }
        }
    }
    // Rotella: scorrimento orizzontale; Alt+rotella: zoom.
    if resp.hovered() {
        let (dy, alt) = ui.input(|i| (i.smooth_scroll_delta.y + i.smooth_scroll_delta.x, i.modifiers.alt));
        if dy != 0.0 {
            if alt {
                app.ed.st_ppb = (app.ed.st_ppb * (1.0 + dy * 0.002)).clamp(12.0, 400.0);
            } else {
                app.ed.st_scroll = (app.ed.st_scroll - dy).clamp(0.0, max_scroll);
            }
        }
    }
    if changed_hints {
        s.hints.sort_by_key(|h| h.0);
        set_st(app, rid, s);
        if app.ed.st_auto_apply {
            reanalyze(app, rid);
        }
    }
}
