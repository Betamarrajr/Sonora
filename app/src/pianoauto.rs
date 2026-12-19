//! Area Automazione/MIDI del piano roll (pulsante a sinistra di MIDI In), come in Logic:
//! pulsante attivo/non attivo · Regione / Traccia · menu del parametro con le sezioni
//! Automazione, MIDI e Usati.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use engine::lang::tx;
use engine::{AutoParam, CtrlKind, PPQ, Region};

/// Parametro mostrato nell'area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AreaParam {
    Off,
    Velocity,
    Ctrl(CtrlKind, u8),
    Auto(AutoParam),
}

pub const HEIGHT: f32 = 110.0;

fn ctrl_label(k: CtrlKind, n: u8) -> String {
    match k {
        CtrlKind::Control => {
            let s = engine::cc_name(n);
            if s.is_empty() { format!("{n}") } else { format!("{n} = {s}") }
        }
        CtrlKind::PitchBend => "Pitch Bend".into(),
        CtrlKind::Aftertouch => "Aftertouch".into(),
        CtrlKind::PolyAftertouch => "Poly Aftertouch".into(),
        CtrlKind::Program => tx("Modifica di programma", "Program Change").into(),
    }
}

pub fn param_label(p: AreaParam) -> String {
    match p {
        AreaParam::Off => tx("Visualizzazione disattivata", "Display off").into(),
        AreaParam::Velocity => tx("Velocity nota", "Note Velocity").into(),
        AreaParam::Ctrl(k, n) => match (k, n) {
            (CtrlKind::Control, 7) => tx("Volume MIDI", "MIDI Volume").into(),
            (CtrlKind::Control, 10) => tx("Pan MIDI", "MIDI Pan").into(),
            (CtrlKind::Control, 1) => tx("Modulazione", "Modulation").into(),
            (CtrlKind::Control, 11) => tx("Espressione", "Expression").into(),
            (CtrlKind::Control, 64) => "Sustain".into(),
            _ => ctrl_label(k, n),
        },
        AreaParam::Auto(AutoParam::Volume) => "Volume".into(),
        AreaParam::Auto(AutoParam::Pan) => "Pan".into(),
        AreaParam::Auto(AutoParam::Mute) => tx("Muto", "Mute").into(),
        AreaParam::Auto(_) => tx("Parametro", "Parameter").into(),
    }
}

fn param_menu(app: &mut SonoraApp, ui: &mut Ui, region: &Region) {
    let cur = app.pr_auto_param;
    let pick = |app: &mut SonoraApp, ui: &mut Ui, p: AreaParam, label: String| {
        if crate::theme::sel_label(ui, cur == p, label).clicked() {
            app.pr_auto_param = p;
            ui.close();
        }
    };
    if ui.add(crate::theme::btnw(ui, tx("Visualizzazione disattivata", "Display off")).shortcut_text("Ctrl+Shift+Y")).clicked() {
        app.pr_auto_param = AreaParam::Off;
        ui.close();
    }
    if ui.add(crate::theme::btnw(ui, tx("Ciclo", "Cycle Through")).shortcut_text("Ctrl+Y")).clicked() {
        app.pr_auto_param = cycle(app.pr_auto_param, region);
        ui.close();
    }
    ui.separator();
    ui.label(RichText::new(tx("Automazione", "Automation")).size(10.5).color(theme::TEXT_DIM));
    pick(app, ui, AreaParam::Auto(AutoParam::Volume), "Volume".into());
    pick(app, ui, AreaParam::Auto(AutoParam::Pan), "Pan".into());
    pick(app, ui, AreaParam::Auto(AutoParam::Mute), tx("Muto", "Mute").into());
    ui.separator();
    ui.label(RichText::new("MIDI").size(10.5).color(theme::TEXT_DIM));
    for (n, _) in [(7u8, ""), (10, ""), (1, ""), (11, ""), (64, "")] {
        let p = AreaParam::Ctrl(CtrlKind::Control, n);
        pick(app, ui, p, param_label(p));
    }
    crate::theme::menu_btn(ui, tx("Controllo MIDI 0-63", "MIDI Control 0-63"), |ui| {
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for n in 0..64u8 {
                let p = AreaParam::Ctrl(CtrlKind::Control, n);
                pick(app, ui, p, ctrl_label(CtrlKind::Control, n));
            }
        });
    });
    crate::theme::menu_btn(ui, tx("Controllo MIDI 64-127", "MIDI Control 64-127"), |ui| {
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for n in 64..128u8 {
                let p = AreaParam::Ctrl(CtrlKind::Control, n);
                pick(app, ui, p, ctrl_label(CtrlKind::Control, n));
            }
        });
    });
    pick(app, ui, AreaParam::Velocity, tx("Velocity nota", "Note Velocity").into());
    pick(app, ui, AreaParam::Ctrl(CtrlKind::PitchBend, 0), "Pitch Bend".into());
    pick(app, ui, AreaParam::Ctrl(CtrlKind::Aftertouch, 0), "Aftertouch".into());
    pick(app, ui, AreaParam::Ctrl(CtrlKind::Program, 0), tx("Modifica di programma", "Program Change").into());
    // Usati: i parametri con eventi nella regione.
    let used = used(region);
    if !used.is_empty() {
        ui.separator();
        ui.label(RichText::new(tx("Usati", "Used")).size(10.5).color(theme::TEXT_DIM));
        for p in used {
            let l = match p {
                AreaParam::Velocity => tx("Can. 1: Velocity nota", "Ch. 1: Note Velocity").to_string(),
                AreaParam::Ctrl(CtrlKind::Control, n) => format!("{} 1: {}", tx("Can.", "Ch."), ctrl_label(CtrlKind::Control, n)),
                other => format!("{} 1: {}", tx("Can.", "Ch."), param_label(other)),
            };
            pick(app, ui, p, l);
        }
    }
}

fn used(region: &Region) -> Vec<AreaParam> {
    let mut v = Vec::new();
    let mut ks: Vec<(CtrlKind, u8)> = region.ctrl.iter().map(|e| (e.kind, if e.kind == CtrlKind::Control { e.num } else { 0 })).collect();
    ks.sort();
    ks.dedup();
    v.extend(ks.into_iter().map(|(k, n)| AreaParam::Ctrl(k, n)));
    if !region.notes.is_empty() {
        v.push(AreaParam::Velocity);
    }
    v
}

fn cycle(cur: AreaParam, region: &Region) -> AreaParam {
    let u = used(region);
    if u.is_empty() {
        return AreaParam::Velocity;
    }
    let i = u.iter().position(|p| *p == cur).map(|i| (i + 1) % u.len()).unwrap_or(0);
    u[i]
}

/// Disegna l'area sotto la griglia delle note.
/// Area Automazione/MIDI. L'audit (12.3 e 13) non ha un PNG di quest'area: misure e colori sono
/// quelli della 13 del resto del Piano roll (sessione 28): colonna di sinistra come l'inspector
/// locale (#262626, etichette #9d9d9d, divisori #404040), controlli a pillola #363636 raggio 7
/// alti 24/26, scelta blu #0667b4; corsia con i colori della griglia (nella regione #232323,
/// fuori #161616; linee #363636/#404040 nella regione, #232323/#2d2d2d fuori) e la stessa x della
/// griglia delle note (10 pt di margine dopo la tastiera); linea nera fra colonna e corsia.
pub fn show(app: &mut SonoraApp, ui: &mut Ui, rect: Rect, grid_left: f32, ppt: f32, scroll: f32, region: &Region) {
    use crate::editorparity::chrome as ch;
    use egui::CornerRadius;
    let p = ui.painter_at(rect);
    let head = Rect::from_min_max(rect.min, pos2(grid_left, rect.bottom()));
    let lane_bg = Rect::from_min_max(pos2(grid_left, rect.top()), rect.max);
    p.rect_filled(head, 0.0, ch::BAR);
    // Corsia: fuori dalla regione #161616, nella regione #232323 (tasti bianchi della griglia 13).
    let x_of = |t: u64| grid_left + 10.0 + t as f32 * ppt - scroll;
    p.rect_filled(lane_bg, 0.0, Color32::from_rgb(0x16, 0x16, 0x16));
    let (rx0, rx1) = (x_of(0).max(lane_bg.left()), x_of(region.length).min(lane_bg.right()));
    if rx1 > rx0 {
        p.rect_filled(Rect::from_min_max(pos2(rx0, lane_bg.top()), pos2(rx1, lane_bg.bottom())), 0.0, Color32::from_rgb(0x23, 0x23, 0x23));
    }
    // Linee verticali: battiti e misure della griglia (posizioni del progetto, come piano.rs).
    let tpb = app.project.ticks_per_bar().max(1);
    let t_left = ((lane_bg.left() - grid_left - 10.0 + scroll) / ppt).max(0.0) as u64;
    let t_right = ((lane_bg.right() - grid_left - 10.0 + scroll) / ppt).max(0.0) as u64 + tpb;
    for bar in app.project.bars_between(region.start + t_left.saturating_sub(tpb), region.start + t_right) {
        let mut t = 0u64;
        while t < bar.len {
            let rel = (bar.start + t) as i64 - region.start as i64;
            let x = (grid_left + 10.0 + rel as f32 * ppt - scroll).round() + 0.5;
            if x >= lane_bg.left() && x <= lane_bg.right() {
                let inside = x > rx0 && x < rx1;
                let c = match (t == 0, inside) {
                    (true, true) => Color32::from_rgb(0x40, 0x40, 0x40),
                    (true, false) => Color32::from_rgb(0x2d, 0x2d, 0x2d),
                    (false, true) => Color32::from_rgb(0x36, 0x36, 0x36),
                    (false, false) => Color32::from_rgb(0x23, 0x23, 0x23),
                };
                p.line_segment([pos2(x, lane_bg.top()), pos2(x, lane_bg.bottom())], Stroke::new(1.0, c));
            }
            t += PPQ;
        }
    }
    // Bordo superiore (divisore #404040) e linea nera fra colonna e corsia (come tastiera/griglia).
    p.line_segment([pos2(rect.left(), rect.top() + 0.5), pos2(rect.right(), rect.top() + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x40, 0x40, 0x40)));
    p.line_segment([pos2(grid_left - 0.5, rect.top() + 1.0), pos2(grid_left - 0.5, rect.bottom())], Stroke::new(1.0, Color32::BLACK));

    // Colonna di sinistra: interruttore, Regione | Traccia, menu del parametro.
    let lab = Color32::from_gray(0x9d);
    let font = FontId::proportional(13.0);
    let x0 = rect.left() + 8.0;
    let wmax = (head.width() - 16.0).max(60.0);
    // Interruttore (pillola 26×24, accesa blu come i pulsanti della barra).
    let on = app.pr_auto_param != AreaParam::Off;
    let pw_r = Rect::from_min_size(pos2(x0, rect.top() + 8.0), vec2(26.0, 24.0));
    p.rect_filled(pw_r, CornerRadius::same(7), if on { ch::SEG_ON } else { ch::PILL });
    // Simbolo di accensione disegnato: arco aperto in alto e trattino.
    {
        let c = pw_r.center();
        let pts: Vec<egui::Pos2> = (0..=20).map(|i| {
            // Apertura di 60° in alto (−90° con l'asse y verso il basso).
            let a = (-60.0f32 + 300.0 * i as f32 / 20.0).to_radians();
            pos2(c.x + 5.5 * a.cos(), c.y + 1.0 + 5.5 * a.sin())
        }).collect();
        let col = if on { Color32::WHITE } else { Color32::from_gray(0xd0) };
        p.add(egui::Shape::line(pts, Stroke::new(1.4, col)));
        p.line_segment([pos2(c.x, c.y - 6.0), pos2(c.x, c.y)], Stroke::new(1.4, col));
    }
    if ui.interact(pw_r, ui.scope_id().with("pr_auto_pw"), Sense::click()).on_hover_text(tx("Attiva/disattiva", "On/Off")).clicked() {
        app.pr_auto_param = if on { AreaParam::Off } else { AreaParam::Velocity };
    }
    // Regione | Traccia: gruppo a pillola come le schede (#363636), scelto blu.
    let seg_w = (wmax - 26.0 - 6.0).min(170.0);
    let seg = Rect::from_min_size(pos2(pw_r.right() + 6.0, pw_r.top()), vec2(seg_w, 24.0));
    p.rect_filled(seg, CornerRadius::same(7), ch::PILL);
    for (k, (name, track)) in [(tx("Regione", "Region"), false), (tx("Traccia", "Track"), true)].into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(seg.left() + 1.0 + k as f32 * (seg_w - 2.0) / 2.0, seg.top() + 1.0), vec2((seg_w - 2.0) / 2.0, 22.0));
        let sel = app.pr_auto_track == track;
        if sel {
            p.rect_filled(r, CornerRadius::same(6), ch::SEG_ON);
        }
        p.with_clip_rect(r).text(r.center(), Align2::CENTER_CENTER, name, font.clone(), if sel { Color32::WHITE } else { lab });
        if ui.interact(r, ui.scope_id().with(("pr_auto_seg", k)), Sense::click()).clicked() {
            app.pr_auto_track = track;
        }
    }
    // Menu del parametro: pillola alta 26 con le frecce ⌃⌄ disegnate, come i menu dell'inspector.
    let mr = Rect::from_min_size(pos2(x0, pw_r.bottom() + 8.0), vec2(wmax.min(26.0 + 6.0 + 170.0), 26.0));
    p.rect_filled(mr, CornerRadius::same(7), ch::PILL);
    p.with_clip_rect(mr.shrink2(vec2(22.0, 0.0)).translate(vec2(-12.0, 0.0))).text(pos2(mr.left() + 10.0, mr.center().y), Align2::LEFT_CENTER, param_label(app.pr_auto_param), font.clone(), Color32::WHITE);
    let ax = mr.right() - 11.0;
    for d in [-1.0f32, 1.0] {
        p.line_segment([pos2(ax - 3.0, mr.center().y + 1.5 * d), pos2(ax, mr.center().y + 4.5 * d)], Stroke::new(1.2, Color32::WHITE));
        p.line_segment([pos2(ax + 3.0, mr.center().y + 1.5 * d), pos2(ax, mr.center().y + 4.5 * d)], Stroke::new(1.2, Color32::WHITE));
    }
    let mresp = ui.interact(mr, ui.scope_id().with("pr_auto_menu"), Sense::click());
    egui::Popup::menu(&mresp).show(|ui| param_menu(app, ui, region));
    // Scala del valore (etichette #9d9d9d a destra della colonna).
    if matches!(app.pr_auto_param, AreaParam::Velocity | AreaParam::Ctrl(..)) {
        let small = FontId::proportional(11.0);
        p.text(pos2(head.right() - 6.0, rect.top() + 8.0), Align2::RIGHT_TOP, "127", small.clone(), lab);
        p.text(pos2(head.right() - 6.0, rect.bottom() - 4.0), Align2::RIGHT_BOTTOM, "0", small, lab);
    }
    let lane = Rect::from_min_max(pos2(grid_left, rect.top() + 6.0), pos2(rect.right(), rect.bottom() - 4.0));
    let resp = ui.interact(lane, ui.scope_id().with("pr_auto_lane"), Sense::click_and_drag());
    let y_of = |v: f32| lane.bottom() - v.clamp(0.0, 1.0) * lane.height();
    match app.pr_auto_param {
        AreaParam::Off => {
            p.text(lane.center(), Align2::CENTER_CENTER, tx("Visualizzazione disattivata", "Display off"), FontId::proportional(11.0), Color32::from_gray(0x9d));
        }
        AreaParam::Velocity => {
            // Velocity: linee orizzontali lunghe quanto la nota con un pallino a sinistra.
            for (i, n) in region.notes.iter().enumerate() {
                let y = y_of(n.velocity as f32 / 127.0);
                let (x0, x1) = (x_of(n.start), x_of(n.start + n.length));
                let col = if app.selected_notes.contains(&i) { Color32::WHITE } else { crate::piano::velocity_color(n.velocity) };
                p.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(2.0, col));
                p.circle_filled(pos2(x0, y), 3.5, col);
            }
            if let Some(pt) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
                let v = ((lane.bottom() - pt.y) / lane.height()).clamp(0.0, 1.0);
                let t = ((pt.x - lane.left() - 10.0 + scroll) / ppt).max(0.0) as u64;
                let sel = app.selected_notes.clone();
                if let Some(r) = app.selected_region_mut() {
                    // La nota più vicina al puntatore (o le note selezionate).
                    let idx: Vec<usize> = if !sel.is_empty() && resp.dragged() { sel } else { r.notes.iter().enumerate().filter(|(_, n)| t >= n.start && t <= n.start + n.length.max(PPQ / 8)).map(|(i, _)| i).take(1).collect() };
                    for i in idx {
                        if let Some(n) = r.notes.get_mut(i) {
                            n.velocity = ((v * 127.0).round() as u8).max(1);
                        }
                    }
                }
            }
        }
        AreaParam::Ctrl(k, num) => {
            let norm = |e: &engine::CtrlEvent| if k == CtrlKind::PitchBend { (e.value + 8192) as f32 / 16383.0 } else { e.value as f32 / 127.0 };
            let evs: Vec<&engine::CtrlEvent> = region.ctrl.iter().filter(|e| e.kind == k && (k != CtrlKind::Control || e.num == num)).collect();
            let mut prev: Option<egui::Pos2> = None;
            for e in &evs {
                let pt = pos2(x_of(e.tick), y_of(norm(e)));
                if let Some(a) = prev {
                    // Gradini come in Logic: il valore resta fino all'evento successivo.
                    p.line_segment([a, pos2(pt.x, a.y)], Stroke::new(1.5, theme::METER_GREEN));
                    p.line_segment([pos2(pt.x, a.y), pt], Stroke::new(1.5, theme::METER_GREEN));
                }
                p.circle_filled(pt, 3.0, theme::METER_GREEN);
                prev = Some(pt);
            }
            if let Some(a) = prev {
                p.line_segment([a, pos2(x_of(region.length), a.y)], Stroke::new(1.5, theme::METER_GREEN));
            }
            if let Some(pt) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
                let v = ((lane.bottom() - pt.y) / lane.height()).clamp(0.0, 1.0);
                let g = app.pr_grid.ticks(app.project.ticks_per_bar()).max(PPQ / 16);
                let t = ((((pt.x - lane.left() - 10.0 + scroll) / ppt).max(0.0) as u64) / g * g).min(region.length.saturating_sub(1));
                let erase = ui.input(|i| i.modifiers.shift);
                if let Some(r) = app.selected_region_mut() {
                    r.ctrl.retain(|e| !(e.kind == k && (k != CtrlKind::Control || e.num == num) && e.tick >= t && e.tick < t + g));
                    if !erase {
                        let value = if k == CtrlKind::PitchBend { (v * 16383.0) as i32 - 8192 } else { (v * 127.0).round() as i32 };
                        r.ctrl.push(engine::CtrlEvent { tick: t, kind: k, num, value, channel: 0 });
                        r.ctrl.sort_by_key(|e| e.tick);
                    }
                }
            }
        }
        AreaParam::Auto(param) => {
            // Automazione della regione o della traccia (posizioni assolute per la traccia).
            let track = app.selected_region.map(|(t, _)| t);
            let base = if app.pr_auto_track { region.start } else { 0 };
            let pts: Vec<(u64, f32)> = if app.pr_auto_track {
                track.and_then(|t| app.project.track(t)).and_then(|t| t.automation.iter().find(|l| l.param == param)).map(|l| l.points.iter().filter(|p| p.tick >= base && p.tick <= base + region.length).map(|p| (p.tick - base, p.value)).collect()).unwrap_or_default()
            } else {
                region.automation.iter().find(|l| l.param == param).map(|l| l.points.iter().map(|p| (p.tick, p.value)).collect()).unwrap_or_default()
            };
            let line: Vec<egui::Pos2> = pts.iter().map(|(t, v)| pos2(x_of(*t), y_of(*v))).collect();
            if line.len() > 1 {
                p.add(egui::Shape::line(line.clone(), Stroke::new(1.5, Color32::from_rgb(0xf2, 0xc2, 0x1e))));
            }
            for q in &line {
                p.circle_filled(*q, 3.0, Color32::from_rgb(0xf2, 0xc2, 0x1e));
            }
            if resp.clicked() {
                if let Some(pt) = resp.interact_pointer_pos() {
                    let v = ((lane.bottom() - pt.y) / lane.height()).clamp(0.0, 1.0);
                    let t = ((pt.x - lane.left() - 10.0 + scroll) / ppt).max(0.0) as u64;
                    let point = engine::AutoPoint { tick: t + base, value: v, curve: 0.0, step: false };
                    let lanes = if app.pr_auto_track {
                        track.and_then(|t| app.project.track_mut(t)).map(|t| &mut t.automation)
                    } else {
                        app.selected_region_mut().map(|r| &mut r.automation)
                    };
                    if let Some(lanes) = lanes {
                        match lanes.iter_mut().find(|l| l.param == param) {
                            Some(l) => {
                                l.points.push(point);
                                l.points.sort_by_key(|p| p.tick);
                            }
                            None => lanes.push(engine::AutoLane { param, points: vec![point] }),
                        }
                    }
                }
            }
        }
    }
}
