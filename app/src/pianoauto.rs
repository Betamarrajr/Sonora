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

/// Pulsante della barra del piano roll.
pub fn toggle(app: &mut SonoraApp, ui: &mut Ui) {
    if crate::theme::sel_label(ui, app.pr_auto_area, "╱").on_hover_text(tx("Mostra/nascondi l'area Automazione/MIDI", "Show/Hide Automation/MIDI area")).clicked() {
        app.pr_auto_area = !app.pr_auto_area;
        if app.pr_auto_area && app.pr_auto_param == AreaParam::Off {
            app.pr_auto_param = AreaParam::Velocity;
        }
    }
}

fn param_menu(app: &mut SonoraApp, ui: &mut Ui, region: &Region) {
    let cur = app.pr_auto_param;
    let mut pick = |app: &mut SonoraApp, ui: &mut Ui, p: AreaParam, label: String| {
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
pub fn show(app: &mut SonoraApp, ui: &mut Ui, rect: Rect, grid_left: f32, ppt: f32, scroll: f32, region: &Region) {
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, theme::PANEL_DARK);
    p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, theme::GRID_BAR));
    let head = Rect::from_min_max(rect.min, pos2(grid_left, rect.bottom()));
    let mut hu = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(4.0)).layout(egui::Layout::top_down(egui::Align::Min)));
    hu.horizontal(|ui| {
        if crate::theme::sel_label(ui, app.pr_auto_param != AreaParam::Off, "●").on_hover_text(tx("Attiva/disattiva", "On/Off")).clicked() {
            app.pr_auto_param = if app.pr_auto_param == AreaParam::Off { AreaParam::Velocity } else { AreaParam::Off };
        }
        if crate::theme::sel_label(ui, !app.pr_auto_track, tx("Regione", "Region")).clicked() {
            app.pr_auto_track = false;
        }
        if crate::theme::sel_label(ui, app.pr_auto_track, tx("Traccia", "Track")).clicked() {
            app.pr_auto_track = true;
        }
    });
    hu.menu_button(param_label(app.pr_auto_param), |ui| param_menu(app, ui, region));
    let lane = Rect::from_min_max(pos2(grid_left, rect.top() + 2.0), pos2(rect.right(), rect.bottom() - 2.0));
    let x_of = |t: u64| lane.left() + t as f32 * ppt - scroll;
    let mut x = 0u64;
    while x <= region.length {
        let px = x_of(x);
        if px >= lane.left() && px <= lane.right() {
            p.line_segment([pos2(px, lane.top()), pos2(px, lane.bottom())], Stroke::new(1.0, if x % (PPQ * 4) == 0 { Color32::from_gray(70) } else { Color32::from_gray(45) }));
        }
        x += PPQ;
    }
    let resp = ui.interact(lane, ui.scope_id().with("pr_auto_lane"), Sense::click_and_drag());
    let y_of = |v: f32| lane.bottom() - v.clamp(0.0, 1.0) * lane.height();
    match app.pr_auto_param {
        AreaParam::Off => {
            p.text(lane.center(), Align2::CENTER_CENTER, tx("Visualizzazione disattivata", "Display off"), FontId::proportional(11.0), theme::TEXT_DIM);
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
                let t = ((pt.x - lane.left() + scroll) / ppt).max(0.0) as u64;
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
                let t = ((((pt.x - lane.left() + scroll) / ppt).max(0.0) as u64) / g * g).min(region.length.saturating_sub(1));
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
                    let t = ((pt.x - lane.left() + scroll) / ppt).max(0.0) as u64;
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
    let _ = vec2(0.0, 0.0);
}
