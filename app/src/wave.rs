//! Forme d'onda delle regioni audio ed editor della traccia audio (con le take per il comp).

use crate::app::SonoraApp;
use crate::audiopool::{AudioPool, PEAK_BUCKET};
use crate::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Id, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use engine::flex::FlexMode;
use engine::lang::tx;
use engine::{AudioClip, Project, Region};

/// Parti da disegnare: (clip, punto in cui suona il primo fotogramma, tick iniziale e finale).
fn parts(r: &Region) -> Vec<(AudioClip, u64, u64, u64)> {
    r.audio_parts().into_iter().map(|p| (p.clip, r.start + p.anchor, r.start + p.a, r.start + p.b)).collect()
}

/// Disegna la forma d'onda di `r` nel rettangolo `area`; `tick_at(x)` converte una x dello schermo in tick.
#[allow(clippy::too_many_arguments)]
pub fn paint_wave(p: &egui::Painter, project: &Project, pool: &AudioPool, r: &Region, area: Rect, clip_to: Rect, tick_at: impl Fn(f32) -> f64, color: Color32) {
    paint_wave_zoom(p, project, pool, r, area, clip_to, tick_at, color, 1.0);
}

/// Come `paint_wave`, con l'ampiezza ingrandita di `amp` (Zoom forma d'onda): la forma d'onda
/// cresce attorno alla linea dello zero ed è tagliata al riquadro; le dissolvenze restano uguali.
#[allow(clippy::too_many_arguments)]
pub fn paint_wave_zoom(p: &egui::Painter, project: &Project, pool: &AudioPool, r: &Region, area: Rect, clip_to: Rect, tick_at: impl Fn(f32) -> f64, color: Color32, amp: f32) {
    let za = Rect::from_center_size(area.center(), vec2(area.width(), area.height() * amp.max(1.0)));
    let zp = p.with_clip_rect(area.intersect(clip_to));
    for (c, anchor, a, b) in parts(r) {
        paint_clip(&zp, project, pool, anchor, &c, a, b, za, clip_to, &tick_at, color);
    }
    // Dissolvenze: linee diagonali come nelle regioni di Logic.
    if r.is_take_folder() {
        return;
    }
    let Some(c) = r.audio.as_ref() else { return };
    let Some(f) = project.audio_file(c.file) else {
        return;
    };
    let sr = f.sample_rate.max(1) as f64;
    let rs = project.tick_to_seconds(r.start as f64);
    let x_of = |secs: f64| -> f32 {
        let target = project.seconds_to_tick(rs + secs);
        let (mut a, mut b) = (area.left(), area.right());
        for _ in 0..24 {
            let m = (a + b) * 0.5;
            if tick_at(m) < target { a = m } else { b = m }
        }
        a
    };
    let len_s = (c.play_frames() as f64 / sr).min(project.tick_to_seconds(r.end() as f64) - rs);
    let painter = p.with_clip_rect(area.intersect(clip_to));
    let fade = Stroke::new(1.2, Color32::from_white_alpha(200));
    // Curve delle dissolvenze con la loro forma (e le dissolvenze incrociate tratteggiate in grigio).
    let curve_pts = |x0: f32, x1: f32, ty: engine::FadeType, curve: f32, rising: bool| -> Vec<egui::Pos2> {
        (0..=24)
            .map(|k| {
                let u = k as f64 / 24.0;
                let g = ty.gain(u, curve, rising);
                pos2(x0 + (x1 - x0) * u as f32, area.bottom() - (area.height() * g))
            })
            .collect()
    };
    let shade = Color32::from_black_alpha(60);
    if c.fade_in_ms > 0.0 {
        let x1 = x_of((c.fade_in_ms as f64 / 1000.0).min(len_s));
        let pts = curve_pts(area.left(), x1, engine::FadeType::Out, c.fade_in_curve, true);
        let mut poly = pts.clone();
        poly.push(pos2(area.left(), area.top()));
        painter.add(egui::Shape::convex_polygon(poly, shade, Stroke::NONE));
        painter.add(egui::Shape::line(pts, if c.fade_in_speed { Stroke::new(1.2, Color32::from_rgb(0xf2, 0xc4, 0x1a)) } else { fade }));
    }
    if c.fade_out_ms > 0.0 {
        let x0 = x_of((len_s - c.fade_out_ms as f64 / 1000.0).max(0.0));
        let cross = c.fade_out_type.is_cross();
        // Dissolvenza incrociata: centrata sulla fine della regione.
        let (xa, xb) = if cross {
            let half = (area.right() - x0) / 2.0;
            (area.right() - half, area.right() + half)
        } else {
            (x0, area.right())
        };
        let pts = curve_pts(xa, xb, if cross { c.fade_out_type } else { engine::FadeType::Out }, c.fade_out_curve, false);
        if !cross {
            let mut poly = pts.clone();
            poly.push(pos2(area.right(), area.top()));
            painter.add(egui::Shape::convex_polygon(poly, shade, Stroke::NONE));
        }
        painter.add(egui::Shape::line(pts, if c.fade_out_speed { Stroke::new(1.2, Color32::from_rgb(0xf2, 0xc4, 0x1a)) } else { fade }));
    }
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_clip(p: &egui::Painter, project: &Project, pool: &AudioPool, region_start: u64, c: &AudioClip, a: u64, b: u64, area: Rect, clip_to: Rect, tick_at: &impl Fn(f32) -> f64, color: Color32) {
    let Some(f) = project.audio_file(c.file) else {
        return;
    };
    let Some(l) = pool.files.get(&c.file) else {
        let msg = if pool.errors.contains_key(&c.file) { tx("File audio mancante", "Audio file missing") } else { tx("Caricamento…", "Loading…") };
        p.with_clip_rect(area).text(area.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, msg, FontId::proportional(10.5), Color32::from_white_alpha(150));
        return;
    };
    let peaks = &l.peaks;
    let sr = f.sample_rate.max(1) as f64;
    let rs = project.tick_to_seconds(region_start as f64);
    let end_frame = c.offset + c.frames;
    let gain = engine::db_to_gain(c.gain_db).min(4.0);
    let mid = area.center().y;
    let half = area.height() * 0.5;
    let vis = area.intersect(clip_to);
    if vis.width() <= 0.0 {
        return;
    }
    // Con il Flex Time un secondo di regione corrisponde a 1/stretch secondi di file.
    let p0 = c.to_play(c.offset as f64);
    let frame_at = |x: f32| -> f64 { c.to_src(p0 + (project.tick_to_seconds(tick_at(x)) - rs) * sr) };
    let painter = p.with_clip_rect(vis);
    let mut x = vis.left().floor();
    let mut f0 = frame_at(x);
    while x < vis.right() {
        let f1 = frame_at(x + 1.0);
        let t = tick_at(x + 0.5);
        if f0 >= end_frame as f64 || t >= b as f64 {
            break;
        }
        if f1 > c.offset as f64 && t >= a as f64 {
            let i0 = (f0.max(c.offset as f64) as usize) / PEAK_BUCKET;
            let i1 = ((f1.min(end_frame as f64) as usize) / PEAK_BUCKET).max(i0 + 1).min(peaks.len());
            if i0 < i1 {
                let (mut lo, mut hi) = (0f32, 0f32);
                for &(l, h) in &peaks[i0..i1] {
                    lo = lo.min(l);
                    hi = hi.max(h);
                }
                let y0 = mid - (hi * gain).clamp(-1.0, 1.0) * half;
                let y1 = (mid - (lo * gain).clamp(-1.0, 1.0) * half).max(y0 + 1.0);
                painter.line_segment([pos2(x + 0.5, y0), pos2(x + 0.5, y1)], Stroke::new(1.0, color));
            }
        }
        x += 1.0;
        f0 = f1;
    }
}

/// Applica una modifica al clip della regione e, nelle cartelle take, a tutte le take.
fn edit_clips(app: &mut SonoraApp, f: impl Fn(&mut AudioClip)) {
    if let Some(r) = app.selected_region_mut() {
        for c in r.clips_mut() {
            f(c);
        }
    }
}

/// Editor Traccia audio (vedi `ate.rs`).
pub fn editor(app: &mut SonoraApp, ui: &mut Ui) {
    crate::ate::editor(app, ui);
}

pub fn flex_mode_name(m: FlexMode) -> &'static str {
    match m {
        FlexMode::Monophonic => tx("Monofonico", "Monophonic"),
        FlexMode::Polyphonic => tx("Polifonico", "Polyphonic"),
        FlexMode::Slicing => tx("Suddivisione", "Slicing"),
        FlexMode::Rhythmic => tx("Ritmico", "Rhythmic"),
        FlexMode::Speed => tx("Velocità (effetto)", "Speed (FX)"),
        FlexMode::Tempophone => tx("Tempophone (effetto)", "Tempophone (FX)"),
        FlexMode::Pitch => tx("Flex Pitch", "Flex Pitch"),
    }
}

/// Editor del file audio (modifiche distruttive su una copia del file, annullabili).
pub(crate) fn file_editor(app: &mut SonoraApp, ui: &mut Ui, clip: &AudioClip, full: Rect) {
    let toolbar = Rect::from_min_size(full.min, vec2(full.width(), 24.0));
    let area = Rect::from_min_max(pos2(full.left(), toolbar.bottom() + 4.0), full.max);
    let p = ui.painter().with_clip_rect(full);
    p.rect_filled(area, CornerRadius::same(4), theme::LANE);
    let Some(l) = app.pool.files.get(&clip.file) else {
        p.text(area.center(), Align2::CENTER_CENTER, tx("Caricamento…", "Loading…"), FontId::proportional(13.0), theme::TEXT_DIM);
        return;
    };
    let frames = l.data.frames().max(1);
    let peaks = l.peaks.clone();
    let sr = l.data.sample_rate.max(1);
    let x_of = |fr: usize| area.left() + fr as f32 / frames as f32 * area.width();
    let fr_of = |x: f32| (((x - area.left()) / area.width()).clamp(0.0, 1.0) * frames as f32) as usize;
    // Forma d'onda dell'intero file.
    let mid = area.center().y;
    let half = area.height() * 0.45;
    let mut x = area.left();
    while x < area.right() {
        let (a, b) = (fr_of(x) / PEAK_BUCKET, (fr_of(x + 1.0) / PEAK_BUCKET).max(fr_of(x) / PEAK_BUCKET + 1).min(peaks.len()));
        if a < b {
            let (mut lo, mut hi) = (0f32, 0f32);
            for &(l, h) in &peaks[a..b] {
                lo = lo.min(l);
                hi = hi.max(h);
            }
            p.line_segment([pos2(x + 0.5, mid - hi * half), pos2(x + 0.5, (mid - lo * half).max(mid - hi * half + 1.0))], Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.85)));
        }
        x += 1.0;
    }
    // Parte usata dalla regione.
    let used = Rect::from_x_y_ranges(x_of(clip.offset as usize)..=x_of((clip.offset + clip.frames) as usize), area.y_range());
    p.rect_stroke(used, CornerRadius::same(2), Stroke::new(1.0, Color32::from_white_alpha(90)), StrokeKind::Inside);
    // Selezione.
    let resp = ui.interact(area, Id::unique("file_editor_sel"), Sense::click_and_drag());
    if resp.drag_started() {
        if let Some(h) = ui.input(|i| i.pointer.press_origin()) {
            app.file_sel = Some((clip.file, fr_of(h.x), fr_of(h.x)));
        }
    }
    if resp.dragged() {
        if let (Some(h), Some((_, _, b))) = (resp.interact_pointer_pos(), app.file_sel.as_mut()) {
            *b = fr_of(h.x);
        }
    }
    if resp.clicked() {
        app.file_sel = None;
    }
    let sel = app.file_sel.filter(|s| s.0 == clip.file).map(|(_, a, b)| (a.min(b), a.max(b))).filter(|(a, b)| b > a);
    if let Some((a, b)) = sel {
        let r = Rect::from_x_y_ranges(x_of(a)..=x_of(b), area.y_range());
        p.rect_filled(r, 0.0, Color32::from_white_alpha(40));
    }
    // Righello nelle unità di Vista (campioni, min:sec:ms, SMPTE, misure/battiti).
    let ruler = Rect::from_min_max(pos2(area.left(), area.top()), pos2(area.right(), area.top() + 14.0));
    {
        let rp = ui.painter().with_clip_rect(ruler);
        rp.rect_filled(ruler, 0.0, theme::PANEL_DARK);
        let n = 8;
        for k in 0..=n {
            let fr = frames * k / n;
            let x = x_of(fr);
            rp.line_segment([pos2(x, ruler.bottom() - 4.0), pos2(x, ruler.bottom())], Stroke::new(1.0, theme::TEXT_DIM));
            let secs = fr as f64 / sr as f64;
            let label = match app.file_units {
                1 => format!("{}:{:06.3}", (secs / 60.0) as u64, secs % 60.0),
                2 => {
                    let r = engine::sync::rate(&app.project);
                    engine::timecode::Timecode::from_secs(secs, r).format(r, false)
                }
                3 => app.project.format_position(app.project.seconds_to_tick(secs) as u64),
                _ => format!("{fr}"),
            };
            rp.text(pos2(x + 2.0, ruler.center().y), Align2::LEFT_CENTER, label, FontId::monospace(8.5), theme::TEXT_DIM);
        }
    }
    // Scala dell'ampiezza: percentuale o valore del campione (Vista).
    for (v, y) in [(1.0f32, mid - half), (0.0, mid), (-1.0, mid + half)] {
        let label = if app.file_amp_values { format!("{v:+.1}") } else { format!("{:+.0}%", v * 100.0) };
        p.text(pos2(area.left() + 3.0, y), Align2::LEFT_CENTER, label, FontId::monospace(8.5), theme::TEXT_DIM);
    }
    // Modalità di modifica dei transienti: marcatori dei transienti rilevati.
    if app.file_transients {
        if let Some(tr) = app.pool.request_transients(clip.file).cloned() {
            for t in tr {
                let x = x_of(t);
                p.line_segment([pos2(x, area.top() + 14.0), pos2(x, area.bottom())], Stroke::new(1.0, Color32::from_rgb(0x6c, 0xa8, 0xe8)));
            }
        }
    }
    // Barra: nome del file e selezione (le operazioni sono nei menu File audio e Funzioni).
    let mut op: Option<FileOp> = app.file_op.take();
    ui.scope_builder(egui::UiBuilder::new().max_rect(toolbar), |ui| {
        ui.horizontal(|ui| {
            let fname = app.project.audio_file(clip.file).map(|f| f.name.clone()).unwrap_or_default();
            ui.label(RichText::new(fname).strong().size(11.5));
            ui.separator();
            let what = match sel {
                Some((a, b)) => engine::tf!("Selezione {:.3} s", "Selection {:.3} s", (b - a) as f64 / sr as f64),
                None => tx("Tutto il file (trascina per selezionare)", "Whole file (drag to select)").to_string(),
            };
            ui.label(RichText::new(what).size(11.0).color(theme::TEXT_DIM));
            let _ = &mut op;
        });
    });
    if let Some(op) = op {
        let range = sel.unwrap_or((0, frames));
        match app.edit_audio_file(clip.file, op, range) {
            Ok(()) => app.status = tx("File audio modificato (Annulla per tornare indietro)", "Audio file edited (Undo to revert)").into(),
            Err(e) => app.status = e,
        }
    }
}

/// Operazioni dell'editor del file audio.
#[derive(Clone, Copy, Debug)]
pub enum FileOp {
    Normalize,
    FadeIn,
    FadeOut,
    Silence,
    Reverse,
    Invert,
    Gain(f32),
    /// Taglia: resta solo la selezione.
    Trim,
    /// Rimuovi DC offset.
    RemoveDc,
}

/// Applica un'operazione ai campioni [a, b).
pub fn apply_file_op(data: &mut engine::AudioData, op: FileOp, a: usize, b: usize) {
    let n = data.frames();
    let (a, b) = (a.min(n), b.min(n));
    if b <= a {
        return;
    }
    let len = (b - a) as f32;
    let peak = engine::flex::peak(data, a, b);
    if let FileOp::Trim = op {
        for ch in &mut data.channels {
            *ch = ch[a..b].to_vec();
        }
        return;
    }
    for ch in &mut data.channels {
        let s = &mut ch[a..b];
        match op {
            FileOp::Normalize => {
                if peak > 1e-9 {
                    let g = 1.0 / peak;
                    s.iter_mut().for_each(|v| *v *= g);
                }
            }
            FileOp::FadeIn => s.iter_mut().enumerate().for_each(|(i, v)| *v *= i as f32 / len),
            FileOp::FadeOut => s.iter_mut().enumerate().for_each(|(i, v)| *v *= 1.0 - i as f32 / len),
            FileOp::Silence => s.iter_mut().for_each(|v| *v = 0.0),
            FileOp::Reverse => s.reverse(),
            FileOp::Invert => s.iter_mut().for_each(|v| *v = -*v),
            FileOp::Gain(db) => {
                let g = engine::db_to_gain(db);
                s.iter_mut().for_each(|v| *v *= g);
            }
            FileOp::RemoveDc => {
                let m = s.iter().sum::<f32>() / len.max(1.0);
                s.iter_mut().for_each(|v| *v -= m);
            }
            FileOp::Trim => {}
        }
    }
}
