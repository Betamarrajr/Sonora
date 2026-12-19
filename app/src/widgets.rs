//! Piccoli widget disegnati a mano: icone del trasporto, pulsanti M/S, meter.

use crate::theme;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

pub fn gain_to_db(g: f32) -> f32 {
    if g <= 1e-6 { -120.0 } else { 20.0 * g.log10() }
}

/// Barra di scorrimento orizzontale disegnata a mano. `content` e `view` in pixel.
/// Trascina il cursore per scorrere; clic sulla guida per saltare in quel punto.
pub fn hscrollbar(ui: &mut Ui, rect: Rect, id: egui::Id, scroll: &mut f32, content: f32, view: f32) {
    let p = ui.painter();
    p.rect_filled(rect, 0.0, theme::PANEL_DARK);
    let max = (content - view).max(0.0);
    let track = rect.shrink2(vec2(2.0, 2.0));
    let frac = if content > 0.0 { (view / content).clamp(0.05, 1.0) } else { 1.0 };
    let thumb_w = (track.width() * frac).max(30.0).min(track.width());
    let free = (track.width() - thumb_w).max(1.0);
    let x = track.left() + if max > 0.0 { (*scroll / max).clamp(0.0, 1.0) * free } else { 0.0 };
    let thumb = Rect::from_min_size(pos2(x, track.top()), vec2(thumb_w, track.height()));
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let active = resp.dragged() || resp.hovered();
    p.rect_filled(thumb, CornerRadius::same(4), if active { Color32::from_gray(120) } else { Color32::from_gray(85) });
    if resp.dragged() {
        *scroll = (*scroll + resp.drag_delta().x * max / free).clamp(0.0, max);
    } else if resp.clicked() {
        if let Some(pp) = resp.interact_pointer_pos() {
            let t = ((pp.x - track.left() - thumb_w / 2.0) / free).clamp(0.0, 1.0);
            *scroll = t * max;
        }
    }
}

/// Manopola rotativa: si trascina in verticale (Shift = fine), doppio clic = valore predefinito.
/// `bipolar`: l'arco parte dal centro (pan).
pub fn knob(ui: &mut Ui, value: &mut f32, min: f32, max: f32, default: f32, size: f32, color: Color32, bipolar: bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let k = if fine { 0.001 } else { 0.006 };
        let f = ((*value - min) / (max - min) - resp.drag_delta().y * k + resp.drag_delta().x * k * 0.5).clamp(0.0, 1.0);
        *value = min + f * (max - min);
        resp.mark_changed();
    }
    if resp.double_clicked() {
        *value = default;
        resp.mark_changed();
    }
    let p = ui.painter();
    let c = rect.center();
    let r = size * 0.5 - 1.5;
    p.circle_filled(c, r, Color32::from_rgb(0x2a, 0x2b, 0x30));
    p.circle_stroke(c, r, Stroke::new(1.0, Color32::from_gray(70)));
    let frac = ((*value - min) / (max - min)).clamp(0.0, 1.0);
    let a0 = std::f32::consts::PI * 0.75;
    let span = std::f32::consts::PI * 1.5;
    let ang = |f: f32| a0 + span * f;
    let from = if bipolar { 0.5 } else { 0.0 };
    let (fa, fb) = if frac < from { (frac, from) } else { (from, frac) };
    let steps = 16;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|k| {
            let a = ang(fa + (fb - fa) * k as f32 / steps as f32);
            c + vec2(a.cos(), a.sin()) * (r - 1.5)
        })
        .collect();
    if fb > fa {
        p.add(Shape::line(pts, Stroke::new(2.2, color)));
    }
    let a = ang(frac);
    p.line_segment([c + vec2(a.cos(), a.sin()) * (r * 0.25), c + vec2(a.cos(), a.sin()) * (r - 2.0)], Stroke::new(1.6, Color32::WHITE));
    resp
}

/// Simboli disegnati a mano (i font di Windows non hanno tutti i glifi Unicode).
#[derive(Clone, Copy, PartialEq)]
pub enum Glyph {
    /// Tracce globali aperte: freccia verso l'alto (chiuse: `GlobalTracks`, freccia verso il basso).
    GlobalTracksUp,
    Power,
    ChevronDown,
    ChevronRight,
    Check,
    ArrowsH,
    ArrowsV,
    GlobalTracks,
    Articulation,
    TrackZoom,
    NoteRepeat,
    Split,
    SplitLocators,
    Join,
    Bounce,
    MoveToPlayhead,
    RepeatSection,
    CutSection,
    InsertSection,
    InsertSilence,
    SetLocators,
    Zoom,
    Colors,
    /// Curva di automazione (barra strumenti).
    Automation,
    /// Barra dei menu locali dell'area tracce (disegni originali, misure del PNG di Logic).
    LiveLoopsGrid,
    TracksArea,
    /// Automazione nella barra dei menu locali: spezzata con due nodi vuoti.
    AutoLane,
    /// Flex nella barra dei menu locali: due verticali unite da una X.
    FlexLocal,
    FollowPlayhead,
    SnapMenu,
    WaveZoom,
    AutoZoomV,
    AutoZoomH,
    /// Frecce su/giù dei menu a comparsa di macOS 26 (Logic 13: «Smart ⌃⌄», popover).
    UpDown,
}

pub fn paint_glyph(p: &egui::Painter, c: Pos2, g: Glyph, col: Color32) {
    let s = Stroke::new(1.4, col);
    let l = |a: Vec2, b: Vec2| p.line_segment([c + a, c + b], s);
    match g {
        Glyph::LiveLoopsGrid => {
            // 4 × 3 punti da 2 pt (PNG base_finestra_principale: colonne 547…560 a passo ≈ 3,7,
            // righe 101, 105, 109).
            for r in 0..3 {
                for k in 0..4 {
                    let x = (c.x - 6.0 + k as f32 * 3.67).round();
                    let y = (c.y - 4.5 + r as f32 * 4.0).round();
                    p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(2.0, 2.0)), 0.0, col);
                }
            }
        }
        Glyph::TracksArea => {
            // Tre righe di barre da 2 pt (PNG: 579…592 × 101…110): 4+9, 8+5, 14.
            let bar = |x0: f32, x1: f32, y: f32| p.rect_filled(Rect::from_min_max(pos2((c.x + x0).round(), (c.y + y).round()), pos2((c.x + x1).round(), (c.y + y).round() + 2.0)), 0.0, col);
            bar(-6.5, -2.5, -4.5);
            bar(-1.5, 7.0, -4.5);
            bar(-6.5, 1.5, -0.5);
            bar(2.5, 7.0, -0.5);
            bar(-6.5, 7.0, 3.5);
        }
        Glyph::AutoLane => {
            // Linea, nodo, salita, nodo, linea (PNG: 617…634 × 101…111), nodi vuoti r ≈ 2.
            let n1 = c + vec2(-3.5, 4.0);
            let n2 = c + vec2(2.5, -3.0);
            let r = 1.7;
            p.line_segment([c + vec2(-9.0, 4.0), n1 - vec2(r, 0.0)], s);
            let d = (n2 - n1).normalized();
            p.line_segment([n1 + d * r, n2 - d * r], s);
            p.line_segment([n2 + vec2(r, 0.0), c + vec2(8.5, -3.0)], s);
            p.circle_stroke(n1, r, s);
            p.circle_stroke(n2, r, s);
        }
        Glyph::FlexLocal => {
            // Due verticali unite da una X con gli angoli arrotondati (PNG: 651…666 × 100…111).
            let st = Stroke::new(1.5, col);
            p.line_segment([c + vec2(-7.5, -4.5), c + vec2(-7.5, 4.5)], st);
            p.line_segment([c + vec2(7.5, -4.5), c + vec2(7.5, 4.5)], st);
            p.add(Shape::line(vec![c + vec2(-7.5, -4.5), c + vec2(-6.5, -5.7), c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0), c + vec2(6.5, 5.7), c + vec2(7.5, 4.5)], st));
            p.add(Shape::line(vec![c + vec2(7.5, -4.5), c + vec2(6.5, -5.7), c + vec2(5.0, -5.0), c + vec2(-5.0, 5.0), c + vec2(-6.5, 5.7), c + vec2(-7.5, 4.5)], st));
        }
        Glyph::FollowPlayhead => {
            l(vec2(0.0, -2.0), vec2(0.0, 7.0));
            p.add(Shape::convex_polygon(vec![c + vec2(-3.0, -7.0), c + vec2(3.0, -7.0), c + vec2(0.0, -2.0)], col, Stroke::NONE));
            l(vec2(-7.0, -1.0), vec2(-3.0, 2.0));
            l(vec2(-7.0, 5.0), vec2(-3.0, 2.0));
            l(vec2(7.0, -1.0), vec2(3.0, 2.0));
            l(vec2(7.0, 5.0), vec2(3.0, 2.0));
        }
        Glyph::SnapMenu => {
            // Cerchio di 13 pt con tre punti a passo 3 (PNG base: 1128…1140 × 98…111).
            p.circle_stroke(c, 5.2, s);
            for x in [-3.0, 0.0, 3.0] {
                p.circle_filled(c + vec2(x, 0.0), 1.0, col);
            }
        }
        Glyph::WaveZoom => {
            // Sei barre irregolari (PNG base: 1180…1193 × 98…111): (x, larghezza, altezza).
            for (x, w, h) in [(-6.0f32, 1.0f32, 3.6f32), (-3.75, 1.5, 8.5), (-1.25, 1.5, 14.0), (1.0, 1.0, 7.3), (3.2, 1.4, 11.0), (5.6, 1.7, 4.0)] {
                p.rect_filled(Rect::from_center_size(c + vec2(x, 0.0), vec2(w, h)), 0.0, col);
            }
        }
        Glyph::AutoZoomV => {
            // Barre di 9 pt sopra e sotto, frecce opposte con le punte verso le barre
            // (PNG base: 1222…1230 × 98…110).
            let s = Stroke::new(1.3, col);
            let l = |a: Vec2, b: Vec2| p.line_segment([c + a, c + b], s);
            l(vec2(-4.5, -5.65), vec2(4.5, -5.65));
            l(vec2(-4.5, 5.65), vec2(4.5, 5.65));
            l(vec2(0.0, -3.8), vec2(0.0, 3.8));
            l(vec2(-2.2, -1.6), vec2(0.0, -3.8));
            l(vec2(2.2, -1.6), vec2(0.0, -3.8));
            l(vec2(-2.2, 1.6), vec2(0.0, 3.8));
            l(vec2(2.2, 1.6), vec2(0.0, 3.8));
        }
        Glyph::AutoZoomH => {
            // Barre di 9 pt ai lati, doppia freccia corta con le punte verso le barre
            // (PNG base: 1252…1265 × 100…109).
            let s = Stroke::new(1.3, col);
            let l = |a: Vec2, b: Vec2| p.line_segment([c + a, c + b], s);
            l(vec2(-6.2, -4.5), vec2(-6.2, 4.5));
            l(vec2(6.2, -4.5), vec2(6.2, 4.5));
            l(vec2(-3.6, 0.0), vec2(3.6, 0.0));
            l(vec2(-1.6, -2.5), vec2(-3.6, 0.0));
            l(vec2(-1.6, 2.5), vec2(-3.6, 0.0));
            l(vec2(1.6, -2.5), vec2(3.6, 0.0));
            l(vec2(1.6, 2.5), vec2(3.6, 0.0));
        }
        Glyph::Power => {
            // Cerchio aperto in alto con la barra (apertura di 60° centrata in alto).
            let pts: Vec<Pos2> = (0..=20).map(|i| {
                let a = 120f32.to_radians() + i as f32 / 20.0 * 300f32.to_radians();
                c + vec2(a.cos() * 5.5, -a.sin() * 5.5)
            }).collect();
            p.add(Shape::line(pts, s));
            l(vec2(0.0, -7.0), vec2(0.0, -1.0));
        }
        Glyph::Automation => {
            let pts = [vec2(-8.0, 4.0), vec2(-3.0, 4.0), vec2(1.0, -4.0), vec2(5.0, -4.0), vec2(8.0, 1.0)];
            p.add(Shape::line(pts.iter().map(|v| c + *v).collect(), s));
            for v in &pts[1..4] {
                p.circle_filled(c + *v, 1.8, col);
            }
        }
        Glyph::UpDown => {
            l(vec2(-3.0, -2.0), vec2(0.0, -5.0));
            l(vec2(0.0, -5.0), vec2(3.0, -2.0));
            l(vec2(-3.0, 2.0), vec2(0.0, 5.0));
            l(vec2(0.0, 5.0), vec2(3.0, 2.0));
        }
        Glyph::ChevronDown => {
            l(vec2(-4.0, -2.0), vec2(0.0, 2.0));
            l(vec2(0.0, 2.0), vec2(4.0, -2.0));
        }
        Glyph::ChevronRight => {
            l(vec2(-2.0, -4.0), vec2(2.0, 0.0));
            l(vec2(2.0, 0.0), vec2(-2.0, 4.0));
        }
        Glyph::Check => {
            l(vec2(-4.0, 0.0), vec2(-1.0, 3.5));
            l(vec2(-1.0, 3.5), vec2(5.0, -4.0));
        }
        Glyph::ArrowsH => {
            // ↔ di 11 pt (PNG base: 1361…1371 × 101…108).
            l(vec2(-5.0, 0.0), vec2(5.0, 0.0));
            l(vec2(-5.0, 0.0), vec2(-2.0, -3.0));
            l(vec2(-5.0, 0.0), vec2(-2.0, 3.0));
            l(vec2(5.0, 0.0), vec2(2.0, -3.0));
            l(vec2(5.0, 0.0), vec2(2.0, 3.0));
        }
        Glyph::ArrowsV | Glyph::TrackZoom => {
            l(vec2(0.0, -6.0), vec2(0.0, 6.0));
            l(vec2(0.0, -6.0), vec2(-3.0, -3.0));
            l(vec2(0.0, -6.0), vec2(3.0, -3.0));
            l(vec2(0.0, 6.0), vec2(-3.0, 3.0));
            l(vec2(0.0, 6.0), vec2(3.0, 3.0));
            if g == Glyph::TrackZoom {
                l(vec2(-6.0, 0.0), vec2(6.0, 0.0));
            }
        }
        Glyph::GlobalTracks | Glyph::GlobalTracksUp => {
            // Finestra con la fascia in alto e la freccia: giù = chiuse, su = aperte (come in Logic).
            let r = Rect::from_center_size(c, vec2(13.0, 10.0));
            p.rect_stroke(r, 1.5, s, StrokeKind::Middle);
            l(vec2(-6.5, -2.5), vec2(6.5, -2.5));
            let (tip, base) = if g == Glyph::GlobalTracksUp { (-0.5, 3.5) } else { (3.5, -0.5) };
            l(vec2(0.0, -0.5), vec2(0.0, 3.5));
            l(vec2(-2.0, tip + (base - tip) * 0.5), vec2(0.0, tip));
            l(vec2(2.0, tip + (base - tip) * 0.5), vec2(0.0, tip));
        }
        Glyph::Articulation => {
            p.circle_filled(c + vec2(-2.0, 4.0), 2.5, col);
            l(vec2(0.5, 4.0), vec2(0.5, -6.0));
            l(vec2(0.5, -6.0), vec2(4.0, -3.0));
            l(vec2(-6.0, -7.0), vec2(-3.0, -7.0));
        }
        Glyph::NoteRepeat => {
            for x in [-4.0, 3.0] {
                p.circle_filled(c + vec2(x - 1.5, 4.0), 2.2, col);
                l(vec2(x + 0.5, 4.0), vec2(x + 0.5, -5.0));
            }
            l(vec2(-3.5, -5.0), vec2(3.5, -5.0));
        }
        Glyph::Split | Glyph::CutSection => {
            p.circle_stroke(c + vec2(-3.0, 4.0), 2.2, s);
            p.circle_stroke(c + vec2(3.0, 4.0), 2.2, s);
            l(vec2(-2.0, 2.0), vec2(4.0, -6.0));
            l(vec2(2.0, 2.0), vec2(-4.0, -6.0));
        }
        Glyph::SplitLocators => {
            l(vec2(-6.0, -6.0), vec2(-6.0, 6.0));
            l(vec2(6.0, -6.0), vec2(6.0, 6.0));
            p.circle_stroke(c + vec2(-2.0, 3.5), 1.8, s);
            p.circle_stroke(c + vec2(2.0, 3.5), 1.8, s);
            l(vec2(-1.0, 2.0), vec2(3.0, -5.0));
            l(vec2(1.0, 2.0), vec2(-3.0, -5.0));
        }
        Glyph::Join => {
            p.rect_stroke(Rect::from_center_size(c + vec2(-3.5, 0.0), vec2(6.0, 10.0)), 1.0, s, StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(c + vec2(3.5, 0.0), vec2(6.0, 10.0)), 1.0, s, StrokeKind::Middle);
        }
        Glyph::Bounce => {
            l(vec2(0.0, -6.0), vec2(0.0, 3.0));
            l(vec2(0.0, 3.0), vec2(-3.5, -0.5));
            l(vec2(0.0, 3.0), vec2(3.5, -0.5));
            l(vec2(-6.0, 6.0), vec2(6.0, 6.0));
        }
        Glyph::MoveToPlayhead => {
            l(vec2(0.0, -7.0), vec2(0.0, 7.0));
            p.add(Shape::convex_polygon(vec![c + vec2(-4.0, -7.0), c + vec2(4.0, -7.0), c + vec2(0.0, -3.0)], col, Stroke::NONE));
            p.rect_stroke(Rect::from_min_size(c + vec2(0.0, 1.0), vec2(6.0, 5.0)), 1.0, s, StrokeKind::Middle);
        }
        Glyph::RepeatSection => {
            p.rect_stroke(Rect::from_center_size(c + vec2(-3.0, 0.0), vec2(5.0, 8.0)), 1.0, s, StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(c + vec2(3.5, 0.0), vec2(5.0, 8.0)), 1.0, Stroke::new(1.0, col.gamma_multiply(0.6)), StrokeKind::Middle);
        }
        Glyph::InsertSection => {
            l(vec2(-6.0, -5.0), vec2(-6.0, 5.0));
            l(vec2(6.0, -5.0), vec2(6.0, 5.0));
            l(vec2(-3.0, 0.0), vec2(3.0, 0.0));
            l(vec2(0.0, -3.0), vec2(0.0, 3.0));
        }
        Glyph::InsertSilence => {
            l(vec2(-6.0, -5.0), vec2(-6.0, 5.0));
            l(vec2(6.0, -5.0), vec2(6.0, 5.0));
            l(vec2(-4.0, 0.0), vec2(4.0, 0.0));
        }
        Glyph::SetLocators => {
            l(vec2(-6.0, -5.0), vec2(-6.0, 5.0));
            l(vec2(6.0, -5.0), vec2(6.0, 5.0));
            l(vec2(-6.0, 0.0), vec2(-2.0, 0.0));
            l(vec2(6.0, 0.0), vec2(2.0, 0.0));
        }
        Glyph::Zoom => {
            p.circle_stroke(c + vec2(-1.5, -1.5), 4.5, s);
            l(vec2(1.8, 1.8), vec2(6.0, 6.0));
        }
        Glyph::Colors => {
            for (k, colr) in [Color32::from_rgb(230, 90, 90), Color32::from_rgb(90, 200, 110), Color32::from_rgb(90, 140, 240)].iter().enumerate() {
                let a = (k as f32 * 120.0 - 90.0).to_radians();
                p.circle_filled(c + vec2(a.cos() * 3.0, a.sin() * 3.0), 3.0, *colr);
            }
        }
    }
}

/// Pulsante quadrato con un simbolo disegnato.
pub fn glyph_button(ui: &mut Ui, g: Glyph, selected: bool, size: Vec2) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if selected { Color32::from_rgb(0x3a, 0x6e, 0xc8) } else if resp.hovered() { Color32::from_gray(70) } else { Color32::from_gray(55) };
    ui.painter().rect_filled(rect, CornerRadius::same(3), bg);
    paint_glyph(ui.painter(), rect.center(), g, if selected { Color32::WHITE } else { theme::TEXT });
    resp
}
