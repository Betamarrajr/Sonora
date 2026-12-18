use eframe::egui;
use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{Align2, Color32, FontId, Rect, RichText, Stroke, Ui, pos2, vec2};
use engine::{PPQ, tx, TempoOperation};

// ------------------------------------------------------------------ Smart Tempo Editor

pub fn smart_tempo_editor(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_smart_tempo {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Editor Ritmo smart", "Smart Tempo Editor"))
        .open(&mut open)
        .default_size([700.0, 420.0])
        .resizable(true)
        .show(ctx, |ui| {
            toolbar(app, ui);
            ui.separator();
            tempo_graph(app, ui);
        });
    app.show_smart_tempo = open;
}

fn toolbar(app: &mut SonoraApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(tx("Modalità", "Mode")).strong());
        for m in engine::SmartTempoMode::ALL {
            if crate::theme::sel_label(ui, app.project.smart_tempo_mode == m, m.label()).clicked() {
                app.project.smart_tempo_mode = m;
            }
        }
        ui.separator();
        ui.label(tx("Ritmo iniziale", "Initial Tempo"));
        let mut bpm = app.project.bpm;
        if ui.add(egui::DragValue::new(&mut bpm).range(5.0..=990.0).speed(0.1).max_decimals(2)).changed() {
            app.project.bpm = bpm;
        }
        ui.label("BPM");
        ui.separator();
        let (b, u) = app.project.sig_at(0);
        ui.label(format!("{b}/{u}"));
    });
}

fn tempo_graph(app: &mut SonoraApp, ui: &mut Ui) {
    let avail = ui.available_size();
    let h = avail.y.max(120.0);
    let w = avail.x.max(200.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), egui::Sense::click_and_drag());
    let p = ui.painter_at(rect);

    p.rect_filled(rect, 0.0, theme::LANE_ALT);

    let min_bpm = 40.0f64;
    let max_bpm = 240.0f64;
    let total_ticks = app.project.song_end.max(PPQ * 4 * 16) as f64;
    let ppt = w as f64 / total_ticks;

    let x_of = |t: f64| rect.left() + (t * ppt) as f32;
    let y_of = |bpm: f64| {
        let f = ((bpm - min_bpm) / (max_bpm - min_bpm)).clamp(0.0, 1.0);
        rect.bottom() - f as f32 * (h - 20.0) - 10.0
    };

    // Griglia BPM.
    for bpm_line in (min_bpm as u32..=max_bpm as u32).step_by(20) {
        let y = y_of(bpm_line as f64);
        p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(0.5, Color32::from_gray(50)));
        p.text(pos2(rect.left() + 4.0, y - 8.0), Align2::LEFT_TOP, bpm_line.to_string(), FontId::proportional(9.0), theme::TEXT_DIM);
    }

    // Griglia battute.
    let bar_len = app.project.ticks_per_bar() as f64;
    if bar_len > 0.0 {
        let mut t = 0.0;
        let mut bar = 1u64;
        while t < total_ticks {
            let x = x_of(t);
            if x > rect.left() + 20.0 {
                p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(0.5, Color32::from_gray(45)));
                if (bar - 1) % 4 == 0 {
                    p.text(pos2(x + 2.0, rect.top() + 2.0), Align2::LEFT_TOP, bar.to_string(), FontId::proportional(9.0), theme::TEXT_DIM);
                }
            }
            t += bar_len;
            bar += 1;
        }
    }

    // Curva del tempo.
    let mut pts: Vec<(f64, f64)> = vec![(0.0, app.project.bpm)];
    for c in &app.project.tempo_changes {
        pts.push((c.tick as f64, c.bpm));
    }
    pts.push((total_ticks, pts.last().map(|p| p.1).unwrap_or(app.project.bpm)));

    let color = Color32::from_rgb(120, 200, 140);
    for w in pts.windows(2) {
        let (t0, v0) = w[0];
        let (t1, v1) = w[1];
        p.line_segment([pos2(x_of(t0), y_of(v0)), pos2(x_of(t1), y_of(v0))], Stroke::new(2.0, color));
        if (v0 - v1).abs() > 0.01 {
            p.line_segment([pos2(x_of(t1), y_of(v0)), pos2(x_of(t1), y_of(v1))], Stroke::new(1.0, color.gamma_multiply(0.5)));
        }
    }

    // Punti: trascina in verticale per cambiare il ritmo, doppio clic sul vuoto per aggiungerne
    // uno, clic destro per eliminarlo.
    let tick_of = |x: f32| (((x - rect.left()) as f64) / ppt).max(0.0);
    let bpm_of = |y: f32| min_bpm + ((rect.bottom() - 10.0 - y) / (h - 20.0)).clamp(0.0, 1.0) as f64 * (max_bpm - min_bpm);
    let mut hit: Option<usize> = None;
    if let Some(pp) = resp.hover_pos().or(resp.interact_pointer_pos()) {
        hit = pts[..pts.len() - 1].iter().position(|(t, v)| pos2(x_of(*t), y_of(*v)).distance(pp) < 7.0);
    }
    if resp.drag_started() {
        app.st_drag = hit;
    }
    if let (Some(k), Some(pp)) = (app.st_drag, resp.interact_pointer_pos()) {
        if resp.dragged() {
            let bpm = (bpm_of(pp.y) * 100.0).round() / 100.0;
            if k == 0 {
                app.project.bpm = bpm;
            } else if let Some(c) = app.project.tempo_changes.get_mut(k - 1) {
                c.bpm = bpm;
            }
            app.project.refresh_audio_lengths();
        }
    }
    if resp.drag_stopped() {
        app.st_drag = None;
    }
    if resp.double_clicked() && hit.is_none() {
        if let Some(pp) = resp.interact_pointer_pos() {
            let tick = crate::timeline::snap_r(&app.project, app.tstep(ppt as f32), tick_of(pp.x));
            if tick > 0 {
                app.project.tempo_changes.retain(|c| c.tick != tick);
                app.project.tempo_changes.push(engine::TempoChange { tick, bpm: (bpm_of(pp.y) * 100.0).round() / 100.0 });
                app.project.tempo_changes.sort_by_key(|c| c.tick);
                app.project.refresh_audio_lengths();
            }
        }
    }
    if resp.secondary_clicked() {
        if let Some(k) = hit.filter(|k| *k > 0) {
            app.project.tempo_changes.remove(k - 1);
            app.project.refresh_audio_lengths();
        }
    }
    for (i, (t, v)) in pts[..pts.len() - 1].iter().enumerate() {
        let c = pos2(x_of(*t), y_of(*v));
        p.circle_filled(c, if hit == Some(i) { 5.5 } else { 4.0 }, color);
        if hit == Some(i) || app.st_drag == Some(i) {
            p.text(c + vec2(6.0, -12.0), Align2::LEFT_BOTTOM, format!("{v:.2}"), FontId::proportional(10.0), Color32::WHITE);
        }
    }

    // Beat map points.
    for bp in &app.project.beat_map {
        let x = x_of(bp.tick as f64);
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, Color32::from_rgb(200, 140, 80)));
        p.circle_filled(pos2(x, rect.bottom() - 6.0), 3.0, Color32::from_rgb(200, 140, 80));
    }

    // Playhead.
    let ph = x_of(app.position().max(0.0));
    if ph >= rect.left() && ph <= rect.right() {
        p.line_segment([pos2(ph, rect.top()), pos2(ph, rect.bottom())], Stroke::new(1.5, Color32::WHITE));
    }
}

// ------------------------------------------------------------------ Operazioni sul ritmo

pub fn tempo_operations(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_tempo_ops {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Operazioni sul ritmo", "Tempo Operations"))
        .open(&mut open)
        .resizable(false)
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tx("Intervallo", "Range")).strong());
                ui.label(format!(
                    "{} → {}",
                    app.project.format_position(app.project.loop_start),
                    app.project.format_position(app.project.loop_end)
                ));
            });
            ui.label(RichText::new(tx("(Usa i localizzatori per definire l'intervallo)", "(Set locators to define the range)")).size(10.0).color(theme::TEXT_DIM));
            ui.separator();

            for (k, label) in [
                (0u8, tx("Ritmo costante", "Constant Tempo")),
                (1, tx("Accelerando lineare", "Linear Accelerando")),
                (2, tx("Rallentando lineare", "Linear Ritardando")),
                (3, tx("Scala ritmo", "Scale Tempo")),
            ] {
                if crate::theme::sel_label(ui, app.tempo_op_mode == k, label).clicked() {
                    app.tempo_op_mode = k;
                }
            }
            ui.separator();

            match app.tempo_op_mode {
                0 => {
                    ui.horizontal(|ui| {
                        ui.label("BPM:");
                        ui.add(egui::DragValue::new(&mut app.tempo_op_bpm).range(5.0..=990.0).speed(0.1));
                    });
                }
                1 | 2 => {
                    ui.horizontal(|ui| {
                        ui.label(tx("Da", "From"));
                        ui.add(egui::DragValue::new(&mut app.tempo_op_bpm).range(5.0..=990.0).speed(0.1));
                        ui.label(tx("a", "to"));
                        ui.add(egui::DragValue::new(&mut app.tempo_op_bpm_to).range(5.0..=990.0).speed(0.1));
                        ui.label("BPM");
                    });
                }
                _ => {
                    ui.horizontal(|ui| {
                        ui.label(tx("Fattore", "Factor"));
                        ui.add(egui::DragValue::new(&mut app.tempo_op_scale).range(0.1..=10.0).speed(0.01).max_decimals(2));
                        ui.label("×");
                    });
                }
            }

            ui.add_space(8.0);
            if crate::theme::btn(ui, RichText::new(tx("Applica", "Apply")).strong()).clicked() {
                let from = app.project.loop_start;
                let to = app.project.loop_end;
                let op = match app.tempo_op_mode {
                    0 => TempoOperation::Constant(app.tempo_op_bpm),
                    1 => TempoOperation::LinearAccel { from: app.tempo_op_bpm, to: app.tempo_op_bpm_to },
                    2 => TempoOperation::LinearDecel { from: app.tempo_op_bpm, to: app.tempo_op_bpm_to },
                    _ => TempoOperation::Scale(app.tempo_op_scale),
                };
                app.project.apply_tempo_operation(from, to, op);
                app.status = tx("Operazione sul ritmo applicata", "Tempo operation applied").into();
            }
        });
    app.show_tempo_ops = open;
}

// ------------------------------------------------------------------ Beat Mapping Track

pub fn beat_map_row(app: &mut SonoraApp, ui: &mut Ui, lane: Rect, view: crate::timeline::View) {
    let p = ui.painter_at(lane);
    p.rect_filled(lane, 0.0, theme::LANE_ALT);
    let color = Color32::from_rgb(200, 140, 80);

    // Doppio clic: punto di mappatura sulla posizione musicale cliccata (agganciata alla griglia).
    let bg = ui.interact(lane, ui.id().with("beat_map_bg"), egui::Sense::click());
    if bg.double_clicked() {
        if let Some(pos) = bg.interact_pointer_pos() {
            let tick = crate::timeline::snap_r(&app.project, app.tstep(view.ppt), view.tick(pos.x).max(0.0));
            if tick > 0 && !app.project.beat_map.iter().any(|b| b.tick == tick) {
                let seconds = app.project.tick_to_seconds(tick as f64);
                app.project.beat_map.push(engine::BeatMapPoint { tick, seconds });
                app.project.beat_map.sort_by_key(|b| b.tick);
            }
        }
    }
    if app.project.beat_map.is_empty() {
        p.text(lane.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, tx("Doppio clic per aggiungere un punto, poi trascinalo sull'evento da allineare", "Double-click to add a point, then drag it onto the event to align"), FontId::proportional(9.5), theme::TEXT_DIM);
    }

    let mut delete = None;
    let mut moved: Option<(usize, f64)> = None;
    let points: Vec<(usize, engine::BeatMapPoint)> = app.project.beat_map.iter().cloned().enumerate().collect();
    for (k, bp) in points {
        let x = view.x(bp.tick as f64);
        let r = Rect::from_center_size(pos2(x, lane.center().y), vec2(10.0, lane.height()));
        let resp = ui.interact(r, ui.id().with(("bm_pt", bp.tick)), egui::Sense::click_and_drag());
        let label = app.project.format_position(bp.tick);
        if resp.dragged() {
            // Trascinando si mostra dove cadrà la posizione musicale del punto.
            if let Some(pp) = resp.interact_pointer_pos() {
                let gx = pp.x.clamp(lane.left(), lane.right());
                p.line_segment([pos2(gx, lane.top()), pos2(gx, lane.bottom())], Stroke::new(1.0, Color32::WHITE));
                p.line_segment([pos2(x, lane.center().y), pos2(gx, lane.center().y)], Stroke::new(1.0, color.gamma_multiply(0.6)));
            }
        }
        if resp.drag_stopped() {
            if let Some(pp) = resp.interact_pointer_pos() {
                let target = view.tick(pp.x).max(1.0);
                moved = Some((k, app.project.tick_to_seconds(target)));
            }
        }
        if x >= lane.left() - 10.0 && x <= lane.right() + 10.0 {
            p.line_segment([pos2(x, lane.top()), pos2(x, lane.bottom())], Stroke::new(1.5, color));
            p.circle_filled(pos2(x, lane.center().y), 3.5, color);
            p.text(pos2(x + 4.0, lane.top() + 2.0), Align2::LEFT_TOP, label, FontId::proportional(9.0), color);
        }
        resp.on_hover_text(tx("Trascina sull'evento da allineare a questa posizione", "Drag onto the event to align with this position")).context_menu(|ui| {
            if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
                delete = Some(k);
                ui.close();
            }
        });
    }
    if let Some((k, secs)) = moved {
        if let Some(b) = app.project.beat_map.get_mut(k) {
            b.seconds = secs;
        }
        app.project.apply_beat_map();
        app.project.refresh_audio_lengths();
    }
    if let Some(k) = delete {
        app.project.beat_map.remove(k);
    }
}
