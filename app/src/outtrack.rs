//! Tracce di uscita (Traccia ▸ Mostra traccia uscita): Stereo Out e Master in fondo all'elenco
//! delle tracce, con mute, slider del volume nell'intestazione e curva di automazione del volume
//! disegnabile nella corsia (manuale di Logic: «Show/Hide Output Track»; «drag the volume slider
//! on the header of the Output track»; automazione «on the output track»).

use crate::app::SonoraApp;
use crate::theme;
use crate::timeline::View;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};
use engine::lang::tx;
use engine::{AutoLane, AutoParam, AutoPoint};

/// Le due tracce di uscita.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Out {
    Stereo,
    Master,
}

/// Scala del volume (−60…+6 dB) come quella dei fader: più dettagliata vicino allo 0.
pub fn db_to_frac(db: f32) -> f32 {
    ((db.clamp(-60.0, 6.0) + 60.0) / 66.0).powf(2.0)
}
pub fn frac_to_db(f: f32) -> f32 {
    ((f.clamp(0.0, 1.0).sqrt() * 66.0 - 60.0) * 10.0).round() / 10.0
}

/// Aggiunge (o sostituisce allo stesso tick) un punto di automazione del volume.
pub fn add_point(lane: &mut Option<AutoLane>, tick: u64, db: f32) -> usize {
    let l = lane.get_or_insert_with(|| AutoLane { param: AutoParam::Volume, points: Vec::new() });
    l.points.retain(|p| p.tick != tick);
    l.points.push(AutoPoint::new(tick, db.clamp(-60.0, 6.0)));
    l.points.sort_by_key(|p| p.tick);
    l.points.iter().position(|p| p.tick == tick).unwrap_or(0)
}

/// Sposta un punto (tick e valore) mantenendo l'ordine; restituisce il nuovo indice.
pub fn move_point(lane: &mut Option<AutoLane>, k: usize, tick: u64, db: f32) -> usize {
    let Some(l) = lane.as_mut() else { return k };
    if k >= l.points.len() {
        return k;
    }
    l.points[k].tick = tick;
    l.points[k].value = db.clamp(-60.0, 6.0);
    let mut idx: Vec<usize> = (0..l.points.len()).collect();
    idx.sort_by_key(|&i| (l.points[i].tick, i != k));
    let pts: Vec<AutoPoint> = idx.iter().map(|&i| l.points[i]).collect();
    l.points = pts;
    idx.iter().position(|&i| i == k).unwrap_or(k)
}

/// Toglie un punto; senza punti l'automazione sparisce.
pub fn delete_point(lane: &mut Option<AutoLane>, k: usize) {
    if let Some(l) = lane.as_mut() {
        if k < l.points.len() {
            l.points.remove(k);
        }
        if l.points.is_empty() {
            *lane = None;
        }
    }
}

fn lane_of(app: &mut SonoraApp, o: Out) -> &mut Option<AutoLane> {
    match o {
        Out::Stereo => &mut app.project.master_automation,
        Out::Master => &mut app.project.final_automation,
    }
}

fn vol_of(app: &mut SonoraApp, o: Out) -> &mut f32 {
    match o {
        Out::Stereo => &mut app.project.master_volume_db,
        Out::Master => &mut app.project.final_db,
    }
}

/// Disegna le due righe a partire da `y`; restituisce la quota sotto l'ultima.
#[allow(clippy::too_many_arguments)]
pub fn rows(app: &mut SonoraApp, ui: &mut Ui, left: f32, y: f32, width: f32, heads_right: f32, lanes_left: f32, view: View) -> f32 {
    let mut y = y;
    for o in [Out::Stereo, Out::Master] {
        let h = app.track_height;
        let rect = Rect::from_min_size(pos2(left, y), vec2(width, h));
        let head = Rect::from_min_max(rect.min, pos2(heads_right, rect.bottom()));
        let lane = Rect::from_min_max(pos2(lanes_left, rect.top()), rect.max);
        let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        header(app, &mut row, o, head);
        lane_ui(app, &mut row, o, lane, view);
        y += h;
    }
    y
}

fn header(app: &mut SonoraApp, ui: &mut Ui, o: Out, head: Rect) {
    let p = ui.painter();
    p.rect_filled(head, 0.0, theme::TRACK_HDR);
    p.line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, Color32::BLACK));
    let (name, col) = match o {
        Out::Stereo => (tx("Stereo Out", "Stereo Out"), Color32::from_rgb(0xd0, 0x5c, 0xb8)),
        Out::Master => (tx("Master", "Master"), Color32::from_rgb(0x8a, 0x5c, 0xd8)),
    };
    let h = head.height();
    let ic = Rect::from_min_size(head.min + vec2(28.0, (h - 30.0).max(0.0) / 2.0), vec2(30.0, 30.0_f32.min(h - 4.0)));
    p.rect_filled(ic, CornerRadius::same(5), Color32::from_gray(0x2a));
    p.rect_filled(ic.shrink(9.0), CornerRadius::same(2), col);
    let x0 = ic.right() + 8.0;
    p.text(pos2(x0, head.top() + h * 0.27), Align2::LEFT_CENTER, name, FontId::proportional(13.0), theme::TEXT);
    // Seconda riga: Mute e slider del volume, come le intestazioni delle tracce.
    let row_y = head.top() + h * 0.5 + 1.0;
    let b = (h * 0.3).clamp(12.0, 18.0);
    let mr = Rect::from_min_size(pos2(x0, row_y), vec2(b + 2.0, b));
    let resp = ui.interact(mr, egui::Id::unique(("out_mute", o as u8)), Sense::click());
    let muted = match o {
        Out::Stereo => &mut app.project.stereo_mute,
        Out::Master => &mut app.project.final_mute,
    };
    if resp.clicked() {
        *muted = !*muted;
    }
    let on = *muted;
    let p = ui.painter();
    p.rect_filled(mr, CornerRadius::same(3), if on { theme::MUTE } else { Color32::from_gray(0x82) });
    p.text(mr.center(), Align2::CENTER_CENTER, "M", FontId::proportional(10.0), if on { Color32::BLACK } else { Color32::from_gray(0xe8) });
    let sr = Rect::from_min_max(pos2(mr.right() + 8.0, row_y), pos2(head.right() - 10.0, row_y + b));
    if sr.width() > 30.0 {
        let resp = ui.interact(sr, egui::Id::unique(("out_vol", o as u8)), Sense::click_and_drag());
        let v = vol_of(app, o);
        if resp.dragged() || resp.clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                *v = if ui.input(|i| i.modifiers.alt) { 0.0 } else { frac_to_db((pp.x - sr.left() - 5.0) / (sr.width() - 10.0)) };
            }
        }
        let db = *v;
        let p = ui.painter();
        let track = Rect::from_center_size(sr.center(), vec2(sr.width(), 8.0));
        p.rect_filled(track, 4.0, theme::SLIDER_TRACK);
        let c = pos2(sr.left() + 5.0 + (sr.width() - 10.0) * db_to_frac(db), sr.center().y);
        p.circle_filled(c, 5.0, if resp.hovered() || resp.dragged() { theme::SLIDER_KNOB_HOVER } else { theme::SLIDER_KNOB });
        p.circle_stroke(c, 5.0, Stroke::new(1.0, theme::SLIDER_KNOB_EDGE));
        resp.on_hover_text(engine::tf!("Volume: {:.1} dB (Alt+clic: 0 dB)", "Volume: {:.1} dB (Option-click: 0 dB)", db));
    }
}

/// Corsia: con l'automazione visibile (A) la curva del volume; clic aggiunge un punto,
/// trascinare sposta, doppio clic sul punto lo elimina.
fn lane_ui(app: &mut SonoraApp, ui: &mut Ui, o: Out, lane: Rect, view: View) {
    let p = ui.painter_at(lane);
    p.rect_filled(lane, 0.0, theme::BG);
    p.line_segment([lane.left_bottom(), lane.right_bottom()], Stroke::new(1.0, Color32::BLACK));
    if !app.show_automation {
        return;
    }
    let col = Color32::from_rgb(0xe8, 0xc8, 0x50);
    let y_of = |db: f32| lane.bottom() - 3.0 - db_to_frac(db) * (lane.height() - 6.0);
    let db_of = |y: f32| frac_to_db((lane.bottom() - 3.0 - y) / (lane.height() - 6.0));
    let base = *vol_of(app, o);
    let pts: Vec<(u64, f32)> = lane_of(app, o).as_ref().map(|l| l.points.iter().map(|p| (p.tick, p.value)).collect()).unwrap_or_default();
    // Curva: valore del fader se non ci sono punti, altrimenti segmenti lineari.
    let line: Vec<egui::Pos2> = if pts.is_empty() {
        vec![pos2(lane.left(), y_of(base)), pos2(lane.right(), y_of(base))]
    } else {
        let mut v = vec![pos2(lane.left(), y_of(pts[0].1))];
        v.extend(pts.iter().map(|&(t, d)| pos2(view.x(t as f64), y_of(d))));
        v.push(pos2(lane.right(), y_of(pts[pts.len() - 1].1)));
        v
    };
    p.add(egui::Shape::line(line, Stroke::new(1.5, col)));
    let id = egui::Id::unique(("out_auto", o as u8));
    let mut drag: Option<usize> = ui.data(|d| d.get_temp(id));
    for &(t, d) in &pts {
        p.circle_filled(pos2(view.x(t as f64), y_of(d)), 3.5, col);
    }
    let resp = ui.interact(lane, id, Sense::click_and_drag());
    let hit = |pp: egui::Pos2| pts.iter().position(|&(t, d)| (pos2(view.x(t as f64), y_of(d)) - pp).length() < 6.0);
    if let Some(pp) = resp.interact_pointer_pos() {
        let tick = view.tick(pp.x).max(0.0) as u64;
        if resp.double_clicked() {
            if let Some(k) = hit(pp) {
                delete_point(lane_of(app, o), k);
            }
        } else if resp.drag_started() {
            drag = Some(match hit(pp) {
                Some(k) => k,
                None => add_point(lane_of(app, o), tick, db_of(pp.y)),
            });
        } else if resp.dragged() {
            if let Some(k) = drag {
                drag = Some(move_point(lane_of(app, o), k, tick, db_of(pp.y)));
            }
        } else if resp.clicked() && hit(pp).is_none() {
            add_point(lane_of(app, o), tick, db_of(pp.y));
        }
    }
    if resp.drag_stopped() {
        drag = None;
    }
    ui.data_mut(|d| match drag {
        Some(k) => {
            d.insert_temp(id, k);
        }
        None => d.remove::<usize>(id),
    });
    resp.on_hover_text(tx("Automazione volume: clic aggiunge un punto, trascina per spostarlo, doppio clic lo elimina", "Volume automation: click adds a point, drag moves it, double-click deletes it"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punti_della_traccia_di_uscita() {
        let mut l: Option<AutoLane> = None;
        assert_eq!(add_point(&mut l, 960, -6.0), 0);
        assert_eq!(add_point(&mut l, 0, 0.0), 0);
        assert_eq!(l.as_ref().unwrap().points.len(), 2);
        // Spostato oltre il secondo: l'ordine si mantiene e l'indice segue il punto.
        assert_eq!(move_point(&mut l, 0, 1920, -12.0), 1);
        assert_eq!(l.as_ref().unwrap().points[1].tick, 1920);
        assert_eq!(l.as_ref().unwrap().value_at(1920.0), Some(-12.0));
        delete_point(&mut l, 0);
        delete_point(&mut l, 0);
        assert!(l.is_none());
        assert_eq!(frac_to_db(db_to_frac(-6.0)), -6.0);
    }
}
