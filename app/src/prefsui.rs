//! Elementi grafici delle finestre di impostazioni nello stile di Logic (scala 1,41 rispetto agli
//! screenshot dell'audit): barra delle schede con icone, controllo segmentato, riquadro, righe di
//! modulo con etichetta allineata a destra, caselle, menu a comparsa, campi a frecce e tabelle.

use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, WidgetText};

pub const FONT: f32 = 13.0;
pub const SMALL: f32 = 11.0;
pub const ROW_H: f32 = 22.0;

/// Colori della finestra (chiaro come le Impostazioni di Logic con macOS chiaro, scuro altrimenti).
pub struct Pal {
    pub bg: Color32,
    pub panel: Color32,
    pub border: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub field: Color32,
    pub accent: Color32,
    pub sel: Color32,
    pub stripe: Color32,
}

pub fn pal(ui: &Ui) -> Pal {
    if ui.visuals().dark_mode {
        Pal { bg: Color32::from_gray(40), panel: Color32::from_gray(48), border: Color32::from_gray(62), text: Color32::from_gray(225), dim: Color32::from_gray(120), field: Color32::from_gray(70), accent: Color32::from_rgb(10, 132, 255), sel: Color32::from_gray(88), stripe: Color32::from_gray(54) }
    } else {
        Pal { bg: Color32::from_gray(236), panel: Color32::from_gray(228), border: Color32::from_gray(214), text: Color32::from_gray(30), dim: Color32::from_gray(160), field: Color32::WHITE, accent: Color32::from_rgb(0, 122, 255), sel: Color32::from_gray(218), stripe: Color32::from_gray(244) }
    }
}

/// Stile della finestra: pulsanti e menu bianchi arrotondati (chiaro) e testo a 13 pt.
pub fn apply_style(ui: &mut Ui) {
    let p = pal(ui);
    let s = ui.style_mut();
    s.override_font_id = Some(FontId::proportional(FONT));
    s.spacing.item_spacing = vec2(6.0, 5.0);
    s.spacing.interact_size.y = 20.0;
    s.spacing.button_padding = vec2(10.0, 2.0);
    let w = &mut s.visuals.widgets;
    for v in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        v.weak_bg_fill = p.field;
        v.bg_fill = p.field;
        v.corner_radius = CornerRadius::same(5);
        v.fg_stroke.color = p.text;
    }
    w.inactive.bg_stroke = Stroke::new(1.0, p.border.gamma_multiply(1.0));
    w.hovered.bg_stroke = Stroke::new(1.0, p.border);
    w.hovered.expansion = 0.0;
    w.active.expansion = 0.0;
    w.noninteractive.fg_stroke.color = p.text;
    s.visuals.window_fill = p.bg;
    s.visuals.panel_fill = p.bg;
    s.visuals.extreme_bg_color = p.field;
}

// ------------------------------------------------------------------ barra delle schede

/// Icone delle 10 schede, disegnate col painter (nessun glifo di sistema).
pub fn tab_icon(painter: &egui::Painter, c: egui::Pos2, i: usize, col: Color32) {
    let st = Stroke::new(1.5, col);
    match i {
        0 => {
            // Ingranaggio.
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                let d = vec2(a.cos(), a.sin());
                painter.line_segment([c + d * 6.0, c + d * 8.5], Stroke::new(2.2, col));
            }
            painter.circle_stroke(c, 6.0, st);
            painter.circle_stroke(c, 2.3, st);
        }
        1 => {
            // Forma d'onda.
            for (k, h) in [2.0, 5.0, 8.0, 4.0, 9.0, 6.0, 3.0, 7.0, 4.0, 2.0].iter().enumerate() {
                let x = c.x - 9.0 + k as f32 * 2.0;
                painter.line_segment([pos2(x, c.y - h), pos2(x, c.y + h)], Stroke::new(1.0, col));
            }
        }
        2 => {
            painter.circle_stroke(c, 8.0, st);
            painter.circle_filled(c, 3.8, col);
        }
        3 => {
            // Presa MIDI (DIN a 5 poli).
            painter.circle_stroke(c, 8.0, st);
            for a in [150.0f32, 180.0, 0.0, 30.0, 270.0] {
                let r = a.to_radians();
                let rr = if a == 270.0 { 4.5 } else { 4.5 };
                painter.circle_filled(c + vec2(r.cos(), -r.sin()) * rr, 1.2, col);
            }
            painter.line_segment([c + vec2(-1.5, 8.0), c + vec2(1.5, 8.0)], Stroke::new(2.0, col));
        }
        4 => {
            // Due crome legate.
            for x in [-5.0f32, 4.0] {
                painter.add(egui::Shape::ellipse_filled(c + vec2(x, 5.0), vec2(3.0, 2.2), col));
                painter.line_segment([c + vec2(x + 2.7, 5.0), c + vec2(x + 2.7, -7.0)], st);
            }
            painter.line_segment([c + vec2(-2.3, -7.0), c + vec2(6.7, -8.5)], Stroke::new(2.5, col));
            painter.add(egui::Shape::ellipse_filled(c + vec2(-9.0, 7.0), vec2(1.6, 1.2), col));
        }
        5 => {
            // Pellicola.
            let r = Rect::from_center_size(c, vec2(18.0, 14.0));
            painter.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment([pos2(r.left() + 4.0, r.top()), pos2(r.left() + 4.0, r.bottom())], Stroke::new(1.0, col));
            painter.line_segment([pos2(r.right() - 4.0, r.top()), pos2(r.right() - 4.0, r.bottom())], Stroke::new(1.0, col));
            painter.line_segment([pos2(r.left() + 4.0, c.y), pos2(r.right() - 4.0, c.y)], Stroke::new(1.0, col));
        }
        6 => {
            // Curva di automazione con due nodi.
            let pts = [c + vec2(-10.0, 6.0), c + vec2(-3.0, 6.0), c + vec2(3.0, -4.0), c + vec2(10.0, -4.0)];
            painter.add(egui::Shape::line(pts.to_vec(), st));
            painter.circle_stroke(pts[1], 2.2, st);
            painter.circle_stroke(pts[2], 2.2, st);
        }
        7 => {
            // Tre fader.
            for (k, y) in [(-6.0f32, -3.0f32), (0.0, 3.0), (6.0, -5.0)] {
                painter.line_segment([c + vec2(k, -8.0), c + vec2(k, 8.0)], Stroke::new(1.2, col));
                painter.line_segment([c + vec2(k - 2.5, y), c + vec2(k + 2.5, y)], Stroke::new(2.2, col));
            }
        }
        8 => {
            // Occhio.
            let n = 16;
            let mut top = Vec::new();
            let mut bot = Vec::new();
            for k in 0..=n {
                let t = k as f32 / n as f32;
                let x = -10.0 + 20.0 * t;
                let y = 6.5 * (std::f32::consts::PI * t).sin();
                top.push(c + vec2(x, -y));
                bot.push(c + vec2(x, y));
            }
            painter.add(egui::Shape::line(top, st));
            painter.add(egui::Shape::line(bot, st));
            painter.circle_filled(c, 3.3, col);
        }
        10 => {
            // Ritmo smart: «120» sopra «AUTO».
            painter.text(c + vec2(0.0, -3.0), Align2::CENTER_CENTER, "120", FontId::proportional(12.0), col);
            painter.text(c + vec2(0.0, 7.0), Align2::CENTER_CENTER, "AUTO", FontId::proportional(7.0), col);
        }
        11 => {
            // Sincronizzazione: riquadro con due frecce opposte.
            let r = Rect::from_center_size(c, vec2(16.0, 16.0));
            painter.rect_stroke(r, CornerRadius::same(3), st, StrokeKind::Inside);
            painter.line_segment([c + vec2(-4.5, -2.5), c + vec2(4.5, -2.5)], Stroke::new(1.2, col));
            painter.line_segment([c + vec2(2.0, -5.0), c + vec2(4.5, -2.5)], Stroke::new(1.2, col));
            painter.line_segment([c + vec2(-4.5, 2.5), c + vec2(4.5, 2.5)], Stroke::new(1.2, col));
            painter.line_segment([c + vec2(-2.0, 5.0), c + vec2(-4.5, 2.5)], Stroke::new(1.2, col));
        }
        12 => {
            // Metronomo: trapezio con l'asta.
            let pts = vec![c + vec2(-8.0, 8.0), c + vec2(-3.0, -8.0), c + vec2(3.0, -8.0), c + vec2(8.0, 8.0), c + vec2(-8.0, 8.0)];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([c + vec2(-5.5, 4.0), c + vec2(5.5, 4.0)], Stroke::new(1.0, col));
            painter.line_segment([c + vec2(0.0, 4.0), c + vec2(5.0, -6.0)], st);
        }
        13 => {
            // Accordatura: diapason in diagonale.
            painter.line_segment([c + vec2(-8.0, 8.0), c + vec2(-1.0, 1.0)], Stroke::new(2.0, col));
            painter.line_segment([c + vec2(-3.0, 3.0), c + vec2(5.0, -7.0)], st);
            painter.line_segment([c + vec2(-1.0, 5.0), c + vec2(8.0, -4.0)], st);
        }
        14 => {
            // Risorse: valigetta.
            let r = Rect::from_center_size(c + vec2(0.0, 2.0), vec2(18.0, 12.0));
            painter.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.rect_stroke(Rect::from_center_size(c + vec2(0.0, -5.5), vec2(7.0, 4.0)), CornerRadius::same(1), Stroke::new(1.2, col), StrokeKind::Inside);
            painter.line_segment([pos2(r.left(), r.center().y - 1.0), pos2(r.right(), r.center().y - 1.0)], Stroke::new(1.0, col));
        }
        _ => {
            // Persona in un cerchio.
            painter.circle_stroke(c, 8.5, st);
            painter.circle_filled(c + vec2(0.0, -2.5), 3.0, col);
            let mut sh = Vec::new();
            for k in 0..=10 {
                let a = std::f32::consts::PI * (1.15 + 0.7 * k as f32 / 10.0);
                sh.push(c + vec2(0.0, 7.5) + vec2(a.cos(), a.sin()) * 5.5);
            }
            painter.add(egui::Shape::line(sh, Stroke::new(2.2, col)));
        }
    }
}

/// Barra delle schede con icone (al centro). Restituisce l'indice cliccato.
pub fn icon_tabs(ui: &mut Ui, labels: &[&str], icons: &[usize], sel: usize) -> Option<usize> {
    let p = pal(ui);
    let font = FontId::proportional(SMALL);
    let widths: Vec<f32> = labels.iter().map(|l| ui.fonts_mut(|f| f.layout_no_wrap(l.to_string(), font.clone(), p.text).size().x).max(30.0) + 12.0).collect();
    let total: f32 = widths.iter().sum();
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
    let mut x = row.center().x - total / 2.0;
    let mut out = None;
    for (i, l) in labels.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, row.top()), vec2(widths[i], 44.0));
        x += widths[i];
        let resp = ui.interact(r, ui.scope_id().with(("ptab", i)), Sense::click());
        if i == sel {
            ui.painter().rect_filled(r.shrink2(vec2(1.0, 0.0)), CornerRadius::same(6), p.sel);
        }
        let col = if i == sel { p.accent } else { p.text.gamma_multiply(0.85) };
        tab_icon(ui.painter(), pos2(r.center().x, r.top() + 15.0), icons.get(i).copied().unwrap_or(i), col);
        ui.painter().text(pos2(r.center().x, r.bottom() - 9.0), Align2::CENTER_CENTER, *l, font.clone(), if i == sel { p.accent } else { p.text });
        if resp.clicked() {
            out = Some(i);
        }
    }
    out
}

// ------------------------------------------------------------------ controllo segmentato e riquadro

/// Controllo segmentato centrato in `r` (le sottoschede). Restituisce l'indice cliccato.
pub fn segmented_at(ui: &mut Ui, r: Rect, items: &[&str], sel: usize, salt: &str) -> Option<usize> {
    let p = pal(ui);
    let font = FontId::proportional(12.5);
    let widths: Vec<f32> = items.iter().map(|l| ui.fonts_mut(|f| f.layout_no_wrap(l.to_string(), font.clone(), p.text).size().x) + 22.0).collect();
    let total: f32 = widths.iter().sum::<f32>() + 4.0;
    let bar = Rect::from_center_size(r.center(), vec2(total, 21.0));
    let painter = ui.painter();
    painter.rect_filled(bar, CornerRadius::same(6), if ui.visuals().dark_mode { Color32::from_gray(58) } else { Color32::from_gray(226) });
    painter.rect_stroke(bar, CornerRadius::same(6), Stroke::new(1.0, p.border), StrokeKind::Inside);
    let mut x = bar.left() + 2.0;
    let mut out = None;
    for (i, l) in items.iter().enumerate() {
        let c = Rect::from_min_size(pos2(x, bar.top() + 2.0), vec2(widths[i], 17.0));
        x += widths[i];
        if i == sel {
            ui.painter().rect_filled(c.expand(0.5), CornerRadius::same(5), if ui.visuals().dark_mode { Color32::from_gray(100) } else { Color32::WHITE });
            ui.painter().rect_stroke(c.expand(0.5), CornerRadius::same(5), Stroke::new(0.8, p.border), StrokeKind::Outside);
        } else if i + 1 != sel && i + 1 < items.len() {
            ui.painter().line_segment([pos2(c.right(), c.top() + 4.0), pos2(c.right(), c.bottom() - 4.0)], Stroke::new(1.0, p.border));
        }
        ui.painter().text(c.center(), Align2::CENTER_CENTER, *l, font.clone(), p.text);
        if ui.interact(c, ui.scope_id().with((salt, i)), Sense::click()).clicked() {
            out = Some(i);
        }
    }
    out
}

/// Sottoschede + riquadro: il controllo segmentato sta a cavallo del bordo superiore del riquadro.
pub fn tabbed_panel<R>(ui: &mut Ui, items: &[&str], sel: &mut u8, salt: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (seg, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    ui.add_space(-11.0 - ui.spacing().item_spacing.y);
    let r = panel(ui, 22.0, add);
    if let Some(i) = segmented_at(ui, seg, items, *sel as usize, salt) {
        *sel = i as u8;
    }
    r
}

/// Riquadro più scuro e arrotondato in cui stanno i controlli.
pub fn panel<R>(ui: &mut Ui, top: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(egui::Margin { left: 18, right: 18, top: top as i8, bottom: 14 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

// ------------------------------------------------------------------ righe del modulo

/// Etichetta allineata a destra in una colonna larga `w`.
pub fn label_col(ui: &mut Ui, w: f32, s: &str, enabled: bool) {
    let p = pal(ui);
    let (r, _) = ui.allocate_exact_size(vec2(w, ROW_H - 2.0), Sense::hover());
    if !s.is_empty() {
        ui.painter().text(pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, s, FontId::proportional(FONT), if enabled { p.text } else { p.dim });
    }
}

/// Riga del modulo: «Etichetta:» a destra nella colonna, poi i controlli.
pub fn row<R>(ui: &mut Ui, w: f32, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.set_min_height(ROW_H - 2.0);
        label_col(ui, w, label, true);
        add(ui)
    })
    .inner
}

/// Come `row` ma con etichetta grigia (controlli disattivati).
pub fn row_dim<R>(ui: &mut Ui, w: f32, label: &str, enabled: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.set_min_height(ROW_H - 2.0);
        label_col(ui, w, label, enabled);
        ui.add_enabled_ui(enabled, add).inner
    })
    .inner
}

/// Sezione: linea di separazione (se `line`) e titolo in grassetto.
pub fn section(ui: &mut Ui, title: &str, line: bool) {
    let p = pal(ui);
    if line {
        ui.add_space(6.0);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, p.border));
        ui.add_space(6.0);
    }
    if !title.is_empty() {
        ui.label(egui::RichText::new(title).strong().size(FONT).color(p.text));
        ui.add_space(4.0);
    }
}

/// Testo esplicativo piccolo.
pub fn note(ui: &mut Ui, s: &str) {
    let p = pal(ui);
    ui.label(egui::RichText::new(s).size(SMALL).color(p.text.gamma_multiply(0.8)));
}

// ------------------------------------------------------------------ casella, menu, campo a frecce

/// Casella di controllo di macOS: quadratino arrotondato, blu con segno bianco quando attiva.
pub fn check(ui: &mut Ui, v: &mut bool, text: impl Into<WidgetText>) -> Response {
    let p = pal(ui);
    let text: WidgetText = text.into();
    let galley = text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, FontId::proportional(FONT));
    let size = vec2(14.0 + if galley.size().x > 0.0 { 6.0 + galley.size().x } else { 0.0 }, ROW_H - 2.0);
    let (r, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *v = !*v;
        resp.mark_changed();
    }
    let en = ui.is_enabled();
    let fade = |c: Color32| if en { c } else { c.gamma_multiply(0.45) };
    let b = Rect::from_min_size(pos2(r.left(), r.center().y - 7.0), vec2(14.0, 14.0));
    if *v {
        ui.painter().rect_filled(b, CornerRadius::same(4), fade(p.accent));
        let pts = vec![b.left_top() + vec2(3.3, 7.2), b.left_top() + vec2(6.0, 10.0), b.left_top() + vec2(10.8, 3.8)];
        ui.painter().add(egui::Shape::line(pts, Stroke::new(2.0, fade(Color32::WHITE))));
    } else {
        ui.painter().rect_filled(b, CornerRadius::same(4), fade(p.field));
        ui.painter().rect_stroke(b, CornerRadius::same(4), Stroke::new(1.0, fade(Color32::from_gray(if ui.visuals().dark_mode { 110 } else { 182 }))), StrokeKind::Inside);
    }
    ui.painter().galley(pos2(b.right() + 6.0, r.center().y - galley.size().y / 2.0), galley, fade(p.text));
    resp
}

/// Pulsante d'opzione (cerchio blu).
pub fn radio(ui: &mut Ui, on: bool, text: &str) -> Response {
    let p = pal(ui);
    let galley = WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, FontId::proportional(FONT));
    let (r, resp) = ui.allocate_exact_size(vec2(20.0 + galley.size().x, ROW_H - 2.0), Sense::click());
    let c = pos2(r.left() + 7.0, r.center().y);
    if on {
        ui.painter().circle_filled(c, 7.0, p.accent);
        ui.painter().circle_filled(c, 2.6, Color32::WHITE);
    } else {
        ui.painter().circle_filled(c, 7.0, p.field);
        ui.painter().circle_stroke(c, 6.5, Stroke::new(1.0, Color32::from_gray(182)));
    }
    ui.painter().galley(pos2(r.left() + 20.0, r.center().y - galley.size().y / 2.0), galley, p.text);
    resp
}

/// Icona dei menu a comparsa di macOS: capsula blu con le due frecce.
fn popup_icon(ui: &Ui, rect: Rect, _v: &egui::style::WidgetVisuals, _open: bool) {
    let c = rect.center();
    let b = Rect::from_center_size(c, vec2(15.0, 15.0));
    let en = ui.is_enabled();
    let blue = if en { Color32::from_rgb(0, 122, 255) } else { Color32::from_gray(200) };
    ui.painter().rect_filled(b, CornerRadius::same(4), blue);
    let w = Color32::WHITE;
    ui.painter().add(egui::Shape::line(vec![c + vec2(-3.0, -1.2), c + vec2(0.0, -4.2), c + vec2(3.0, -1.2)], Stroke::new(1.4, w)));
    ui.painter().add(egui::Shape::line(vec![c + vec2(-3.0, 1.2), c + vec2(0.0, 4.2), c + vec2(3.0, 1.2)], Stroke::new(1.4, w)));
}

/// Menu a comparsa largo `w` con le voci `opts`.
pub fn popup<T: PartialEq + Copy>(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, w: f32, v: &mut T, opts: &[(T, &str)]) -> bool {
    let cur = opts.iter().find(|o| o.0 == *v).map(|o| o.1).unwrap_or("");
    let before = *v;
    egui::ComboBox::from_id_salt(id).width(w).height(400.0).icon(popup_icon).selected_text(cur).show_ui(ui, |ui| {
        for (k, l) in opts {
            crate::theme::sel_value(ui, v, *k, *l);
        }
    });
    *v != before
}

/// Menu a comparsa con contenuto libero.
pub fn popup_with(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, w: f32, text: &str, add: impl FnOnce(&mut Ui)) {
    egui::ComboBox::from_id_salt(id).width(w).height(400.0).icon(popup_icon).selected_text(text).show_ui(ui, add);
}

fn chevron(ui: &Ui, c: egui::Pos2, up: bool, col: Color32) {
    let s = if up { -1.0 } else { 1.0 };
    ui.painter().add(egui::Shape::line(vec![c + vec2(-3.5, -1.8 * s), c + vec2(0.0, 1.8 * s), c + vec2(3.5, -1.8 * s)], Stroke::new(1.2, col)));
}

/// Campo numerico a frecce di Logic (⌄ valore ⌃): clic sulle frecce = un passo, trascinamento sul
/// valore = come un DragValue.
pub fn stepper<T: egui::emath::Numeric>(ui: &mut Ui, v: &mut T, lo: f64, hi: f64, step: f64, dec: usize, w: f32) -> Response {
    let p = pal(ui);
    let (r, mut resp) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
    let en = ui.is_enabled();
    let fade = |c: Color32| if en { c } else { c.gamma_multiply(0.45) };
    ui.painter().rect_filled(r, CornerRadius::same(5), fade(p.field));
    ui.painter().rect_stroke(r, CornerRadius::same(5), Stroke::new(1.0, p.border), StrokeKind::Inside);
    let left = Rect::from_min_size(r.min, vec2(18.0, r.height()));
    let right = Rect::from_min_size(pos2(r.right() - 18.0, r.top()), vec2(18.0, r.height()));
    chevron(ui, left.center(), false, fade(p.text));
    chevron(ui, right.center(), true, fade(p.text));
    let cur = v.to_f64();
    let mut nv = cur;
    if ui.interact(left, resp.id.with("dn"), Sense::click()).clicked() {
        nv = (cur - step).max(lo);
    }
    if ui.interact(right, resp.id.with("up"), Sense::click()).clicked() {
        nv = (cur + step).min(hi);
    }
    let mid = Rect::from_min_max(pos2(left.right(), r.top()), pos2(right.left(), r.bottom()));
    let mut x = cur;
    let dv = ui
        .scope_builder(egui::UiBuilder::new().max_rect(mid), |ui| {
            let wv = &mut ui.visuals_mut().widgets;
            for s in [&mut wv.inactive, &mut wv.hovered, &mut wv.active] {
                s.weak_bg_fill = Color32::TRANSPARENT;
                s.bg_fill = Color32::TRANSPARENT;
                s.bg_stroke = Stroke::NONE;
            }
            ui.add_sized(mid.size(), egui::DragValue::new(&mut x).range(lo..=hi).speed(step.max(1e-6) * 0.5).fixed_decimals(dec).custom_formatter(move |n, _| {
                let s = format!("{:.*}", dec, n);
                if !engine::lang::english() { s.replace('.', ",") } else { s }
            }))
        })
        .inner;
    if dv.changed() {
        nv = x;
    }
    if (nv - cur).abs() > 1e-12 {
        *v = T::from_f64(nv);
        resp.mark_changed();
    }
    resp
}

/// Cursore con tacche + campo a frecce + unità (come i cursori delle Impostazioni di Logic).
#[allow(clippy::too_many_arguments)]
pub fn slider_step<T: egui::emath::Numeric>(ui: &mut Ui, v: &mut T, lo: f64, hi: f64, step: f64, dec: usize, track: f32, unit: &str, log: bool) -> bool {
    let p = pal(ui);
    let mut x = v.to_f64();
    let before = x;
    ui.spacing_mut().slider_width = track;
    let r = ui.add(egui::Slider::new(&mut x, lo..=hi).show_value(false).logarithmic(log).step_by(step));
    // Tacche sotto la guida.
    let rail = r.rect.shrink2(vec2(8.0, 0.0));
    for k in 0..=10 {
        let tx = rail.left() + rail.width() * k as f32 / 10.0;
        ui.painter().line_segment([pos2(tx, rail.center().y - 3.5), pos2(tx, rail.center().y + 3.5)], Stroke::new(1.0, p.dim));
    }
    let mut y = x;
    stepper(ui, &mut y, lo, hi, step, dec, 74.0);
    if !unit.is_empty() {
        ui.label(unit);
    }
    let nx = if (y - x).abs() > 1e-12 { y } else { x };
    if (nx - before).abs() > 1e-12 {
        *v = T::from_f64(nx);
        true
    } else {
        false
    }
}

/// Tabella con intestazioni, righe alterne e almeno `min_rows` righe vuote. `cell` disegna la riga
/// `i` ricevendo i rettangoli delle colonne.
pub fn table(ui: &mut Ui, id: &str, heads: &[(&str, f32)], n: usize, min_rows: usize, mut cell: impl FnMut(&mut Ui, usize, &[Rect])) {
    let p = pal(ui);
    let w = ui.available_width();
    let rh = 19.0;
    let rows = n.max(min_rows);
    let (r, _) = ui.allocate_exact_size(vec2(w, rh * (rows as f32 + 1.0) + 2.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(2), p.field);
    ui.painter().rect_stroke(r, CornerRadius::same(2), Stroke::new(1.0, p.border), StrokeKind::Inside);
    // Larghezze: l'ultima colonna con larghezza 0 prende il resto.
    let fixed: f32 = heads.iter().map(|h| h.1).sum();
    let mut cols = Vec::new();
    let mut x = r.left() + 1.0;
    for (i, h) in heads.iter().enumerate() {
        let cw = if h.1 > 0.0 { h.1 } else { (w - fixed - 2.0).max(40.0) };
        cols.push((x, cw));
        let hr = Rect::from_min_size(pos2(x, r.top() + 1.0), vec2(cw, rh));
        ui.painter().text(pos2(hr.left() + 8.0, hr.center().y), Align2::LEFT_CENTER, h.0, FontId::proportional(SMALL), p.text);
        if i > 0 {
            ui.painter().line_segment([pos2(x, hr.top() + 4.0), pos2(x, hr.bottom() - 4.0)], Stroke::new(1.0, p.border));
        }
        x += cw;
    }
    ui.painter().line_segment([pos2(r.left(), r.top() + rh + 1.0), pos2(r.right(), r.top() + rh + 1.0)], Stroke::new(1.0, p.border));
    for i in 0..rows {
        let y = r.top() + 1.0 + rh * (i as f32 + 1.0);
        let rr = Rect::from_min_size(pos2(r.left() + 1.0, y), vec2(w - 2.0, rh));
        if i % 2 == 1 {
            ui.painter().rect_filled(rr, CornerRadius::ZERO, p.stripe);
        }
        if i < n {
            let rects: Vec<Rect> = cols.iter().map(|(cx, cw)| Rect::from_min_size(pos2(*cx, y), vec2(*cw, rh))).collect();
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rr).id_salt((id, i)));
            cell(&mut child, i, &rects);
        }
    }
}
