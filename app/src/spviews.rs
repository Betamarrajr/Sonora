//! Editor Session Player: viste Principale di Bass e Keyboard Player, Dettagli, LFO, Slide,
//! Inviluppo e Manuale, disegnate nello stile del riquadro della vista Principale del Drummer
//! (AX 3tracce_editor_SessionPlayer: riquadro 404,224 722 × 214, divisori a 865 e 331; manopole,
//! cursori e pulsanti come nel PNG). Le disposizioni interne di queste viste non sono nell'audit:
//! sono ricavate dal manuale (pp. 410–432) con gli stessi elementi grafici.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use engine::lang::tx;
use engine::model::{SessionPlayerKind as K, SessionPlayerParams};

use crate::app::SonoraApp;
use crate::sessionplayer::{col, geo};
use crate::spstyle::{is_synth, PATTERNS};

/// Schede dell'editor: 0 Principale, 1 Dettagli, 2 Manuale, 3 LFO, 4 Slide, 5 Inviluppo.
/// Gli stili Synth hanno LFO (tranne Pad semplice), Slide (Synth Bass) e Inviluppo (Pad modulato).
pub fn tabs_for(sp: &SessionPlayerParams) -> Vec<(u8, &'static str)> {
    let mut v = vec![(0u8, tx("Principale", "Main")), (1, tx("Dettagli", "Details"))];
    if is_synth(sp) && sp.style != "Simple Pad" {
        v.push((3, "LFO"));
    }
    if is_synth(sp) && sp.kind == K::BassPlayer {
        v.push((4, "Slide"));
    }
    if sp.style == "Modulated Pad" {
        v.push((5, tx("Inviluppo", "Envelope")));
    }
    v.push((2, tx("Manuale", "Manual")));
    v
}

/// Larghezze delle schede: con le tre schede di base sono quelle dell'AX (80, 71, 68 pt).
pub fn tab_rects(ui: &Ui, o: Pos2, tabs: &[(u8, &str)]) -> Vec<Rect> {
    let (tx0, ty, tw, th) = geo::TABS;
    if tabs.len() == 3 {
        return (0..3).map(|k| Rect::from_min_size(o + vec2(geo::TAB_X[k], ty), vec2(geo::TAB_X[k + 1] - geo::TAB_X[k], th))).collect();
    }
    let ws: Vec<f32> = tabs.iter().map(|(_, l)| ui.fonts_mut(|f| f.layout_no_wrap(l.to_string(), crate::newtrack::bold(13.0), Color32::WHITE).size().x) + 22.0).collect();
    let total: f32 = ws.iter().sum();
    let mut x = tx0 + tw / 2.0 - total / 2.0;
    ws.iter()
        .map(|w| {
            let r = Rect::from_min_size(o + vec2(x, ty), vec2(*w, th));
            x += w;
            r
        })
        .collect()
}

// ================================================================== elementi grafici

fn label(p: &egui::Painter, c: Pos2, t: &str) {
    p.text(c, Align2::CENTER_CENTER, t, FontId::proportional(13.0), col::LABEL);
}

/// Manopola con etichetta sopra (anello #1f1f1f, faccia #525252, arco oro dal minimo o dal centro
/// se bipolare). Trascinamento verticale; doppio clic = default; il valore compare al passaggio.
#[allow(clippy::too_many_arguments)]
pub fn knob(ui: &mut Ui, c: Pos2, r: f32, text: &str, v: &mut f32, bipolar: bool, def: f32, id: &str) -> bool {
    let p = ui.painter().clone();
    label(&p, c - vec2(0.0, r + 13.0), text);
    let a0 = std::f32::consts::PI * 0.75;
    let span = std::f32::consts::PI * 1.5;
    p.circle_filled(c, r, col::KNOB_RING);
    let arc = |from: f32, to: f32| -> Vec<Pos2> { (0..=40).map(|k| from + (to - from) * k as f32 / 40.0).map(|a| c + vec2(a.cos(), a.sin()) * (r - 2.5)).collect() };
    p.add(egui::Shape::line(arc(a0, a0 + span), Stroke::new(3.0, Color32::from_rgb(0x2c, 0x2c, 0x2c))));
    let u = if bipolar { (*v + 1.0) / 2.0 } else { *v };
    let av = a0 + span * u.clamp(0.0, 1.0);
    let from = if bipolar { a0 + span / 2.0 } else { a0 };
    p.add(egui::Shape::line(arc(from.min(av), from.max(av)), Stroke::new(3.0, col::GOLD)));
    let rf = r - r * 0.25;
    p.circle_filled(c, rf, col::KNOB_FACE);
    p.line_segment([c + vec2(av.cos(), av.sin()) * (rf * 0.55), c + vec2(av.cos(), av.sin()) * (rf - 2.0)], Stroke::new(1.5, Color32::from_rgb(0xe8, 0xc8, 0x40)));
    let resp = ui.interact(Rect::from_center_size(c, vec2(r * 2.0, r * 2.0)), Id::unique(("spk", id)), Sense::click_and_drag());
    let shown = if bipolar { (*v * 100.0).round() } else { (*v * 100.0).round() };
    let resp = resp.on_hover_text(format!("{text}: {shown}"));
    if resp.double_clicked() {
        *v = def;
        return true;
    }
    if resp.dragged() {
        let (lo, hi) = if bipolar { (-1.0, 1.0) } else { (0.0, 1.0) };
        *v = (*v - resp.drag_delta().y / 150.0 * (hi - lo)).clamp(lo, hi);
        return true;
    }
    false
}

/// Menu a comparsa con etichetta sopra; restituisce true se la scelta è cambiata.
pub fn menu(ui: &mut Ui, r: Rect, text: &str, v: &mut u8, opts: &[&str], id: &str) -> bool {
    if !text.is_empty() {
        ui.painter().text(pos2(r.left() + 1.0, r.top() - 11.0), Align2::LEFT_CENTER, text, FontId::proportional(12.5), col::LABEL);
    }
    let cur = opts.get(*v as usize).copied().unwrap_or("—");
    // Testo troppo lungo per il pulsante: si accorcia con i puntini, come i menu di macOS.
    let fit = |t: &str| ui.fonts_mut(|f| f.layout_no_wrap(t.to_string(), FontId::proportional(13.0), Color32::WHITE).size().x) <= r.width() - 32.0;
    let mut shown = cur.to_string();
    if !fit(&shown) {
        let chars: Vec<char> = cur.chars().collect();
        let mut n = chars.len();
        while n > 1 && !fit(&format!("{}…", chars[..n].iter().collect::<String>().trim_end())) {
            n -= 1;
        }
        shown = format!("{}…", chars[..n].iter().collect::<String>().trim_end());
    }
    let resp = crate::editorparity::chrome::popup_button(ui, r, &shown, id).on_hover_text(cur);
    let mut changed = false;
    egui::Popup::menu(&resp).show(|ui| {
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        for (k, o) in opts.iter().enumerate() {
            if crate::theme::sel_label(ui, *v as usize == k, *o).clicked() {
                *v = k as u8;
                changed = true;
                ui.close();
            }
        }
    });
    changed
}

/// Pulsante acceso/spento come «Croma» (#474747), testo oro quando acceso.
pub fn toggle_btn(ui: &mut Ui, r: Rect, text: &str, on: &mut bool, id: &str) -> bool {
    let resp = ui.interact(r, Id::unique(("sptg", id)), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(5), if *on { Color32::from_rgb(0x5a, 0x52, 0x2c) } else { col::BAR });
    p.text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.5), if *on { col::GOLD } else { Color32::from_gray(0xe0) });
    if resp.clicked() {
        *on = !*on;
        return true;
    }
    false
}

/// Interruttore (pillola 26 × 15, oro se acceso) con il testo a sinistra.
pub fn switch(ui: &mut Ui, r: Rect, text: &str, on: &mut bool, id: &str) -> bool {
    let resp = ui.interact(r, Id::unique(("spsw", id)), Sense::click());
    let p = ui.painter();
    p.text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(12.5), col::LABEL);
    let pill = Rect::from_min_size(pos2(r.right() - 26.0, r.center().y - 7.5), vec2(26.0, 15.0));
    p.rect_filled(pill, CornerRadius::same(8), if *on { col::GOLD } else { Color32::from_rgb(0x48, 0x48, 0x48) });
    let kx = if *on { pill.right() - 7.5 } else { pill.left() + 7.5 };
    p.circle_filled(pos2(kx, pill.center().y), 6.0, Color32::from_gray(0xf0));
    if resp.clicked() {
        *on = !*on;
        return true;
    }
    false
}

/// Valore da trascinare («Drag the … value»): etichetta a sinistra, campo scuro col numero oro.
#[allow(clippy::too_many_arguments)]
pub fn value(ui: &mut Ui, r: Rect, text: &str, v: &mut f32, lo: f32, hi: f32, scale: f32, def: f32, id: &str) -> bool {
    let p = ui.painter().clone();
    p.text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(12.5), col::LABEL);
    let f = Rect::from_min_max(pos2(r.right() - 52.0, r.top()), r.max);
    p.rect_filled(f, CornerRadius::same(4), Color32::from_rgb(0x1a, 0x1a, 0x1a));
    p.text(f.center(), Align2::CENTER_CENTER, format!("{}", (*v * scale).round() as i32), FontId::proportional(12.5), col::GOLD);
    let resp = ui.interact(f, Id::unique(("spv", id)), Sense::click_and_drag()).on_hover_text(text);
    if resp.double_clicked() {
        *v = def;
        return true;
    }
    if resp.dragged() {
        *v = (*v - resp.drag_delta().y * (hi - lo) / 200.0).clamp(lo, hi);
        return true;
    }
    false
}

/// Valore intero (u8) da trascinare.
pub fn value_u8(ui: &mut Ui, r: Rect, text: &str, v: &mut u8, lo: u8, hi: u8, id: &str) -> bool {
    let mut f = *v as f32;
    let ch = value(ui, r, text, &mut f, lo as f32, hi as f32, 1.0, *v as f32, id);
    let n = f.round().clamp(lo as f32, hi as f32) as u8;
    if ch && n != *v {
        *v = n;
        return true;
    }
    if ch {
        // Trascinamento parziale: conserva la frazione nello stato del widget.
        ui.ctx().data_mut(|d| d.insert_temp(Id::unique(("spv_frac", id)), f));
    }
    false
}

/// Pulsante «Altro» (cerchio con tre puntini) che apre un riquadro di impostazioni.
pub fn more_button(ui: &mut Ui, c: Pos2, id: &str) -> egui::Response {
    let r = Rect::from_center_size(c, vec2(20.0, 20.0));
    let resp = ui.interact(r, Id::unique(("spmore", id)), Sense::click()).on_hover_text(tx("Altro", "More"));
    let p = ui.painter();
    p.circle_stroke(c, 9.0, Stroke::new(1.2, Color32::from_gray(if resp.hovered() { 0xe0 } else { 0xa6 })));
    for dx in [-4.0f32, 0.0, 4.0] {
        p.circle_filled(c + vec2(dx, 0.0), 1.3, Color32::from_gray(0xd0));
    }
    resp
}

/// Cursore verticale come Complessità/Intensità (binario, maniglia 28 × 11, oro sotto).
pub fn vslider(ui: &mut Ui, cx: f32, top: f32, bot: f32, text: &str, v: &mut f32, id: &str) -> bool {
    let p = ui.painter().clone();
    label(&p, pos2(cx, top - 16.0), text);
    let hy = bot - v.clamp(0.0, 1.0) * (bot - top);
    p.line_segment([pos2(cx, top), pos2(cx, hy)], Stroke::new(2.0, col::TRACK));
    p.line_segment([pos2(cx, hy), pos2(cx, bot)], Stroke::new(2.0, col::GOLD));
    p.rect_filled(Rect::from_center_size(pos2(cx, hy), vec2(28.0, 11.0)), CornerRadius::same(4), Color32::from_rgb(0x5b, 0x5b, 0x5b));
    p.line_segment([pos2(cx - 4.0, hy), pos2(cx + 4.0, hy)], Stroke::new(1.0, col::GOLD));
    let resp = ui.interact(Rect::from_min_max(pos2(cx - 16.0, top - 6.0), pos2(cx + 16.0, bot + 6.0)), Id::unique(("spvs2", id)), Sense::click_and_drag());
    let resp = resp.on_hover_text(format!("{text}: {}", (*v * 100.0).round()));
    if let Some(pp) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
        *v = ((bot - pp.y) / (bot - top)).clamp(0.0, 1.0);
        return true;
    }
    false
}

const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

pub fn note_name(n: u8) -> String {
    format!("{}{}", NOTE_NAMES[n as usize % 12], n as i32 / 12 - 2)
}

/// Tastiera orizzontale fra le note `lo`…`hi` (per i cursori di estensione e delle mani).
fn paint_keys(p: &egui::Painter, r: Rect, lo: u8, hi: u8) {
    p.rect_filled(r, CornerRadius::same(3), Color32::from_gray(0xc8));
    let whites: Vec<u8> = (lo..=hi).filter(|n| !matches!(n % 12, 1 | 3 | 6 | 8 | 10)).collect();
    let w = r.width() / whites.len().max(1) as f32;
    for (i, _) in whites.iter().enumerate().skip(1) {
        let x = r.left() + i as f32 * w;
        p.line_segment([pos2(x, r.top()), pos2(x, r.bottom())], Stroke::new(1.0, Color32::from_gray(0x80)));
    }
    for (i, n) in whites.iter().enumerate() {
        if matches!(n % 12, 0 | 2 | 5 | 7 | 9) && *n < hi {
            let x = r.left() + (i as f32 + 1.0) * w;
            p.rect_filled(Rect::from_center_size(pos2(x, r.top() + r.height() * 0.3), vec2(w * 0.6, r.height() * 0.6)), 1.0, Color32::from_gray(0x24));
        }
    }
}

/// Cursore a due maniglie su una tastiera: si trascinano le maniglie o lo spazio fra loro
/// (sposta tutta l'estensione, manuale pp. 413 e 421).
#[allow(clippy::too_many_arguments)]
pub fn range_slider(ui: &mut Ui, r: Rect, lo_n: u8, hi_n: u8, a: &mut u8, b: &mut u8, labels: [&str; 2], id: &str) -> bool {
    let p = ui.painter().clone();
    paint_keys(&p, r, lo_n, hi_n);
    let x_of = |n: u8| r.left() + (n.clamp(lo_n, hi_n) - lo_n) as f32 / (hi_n - lo_n) as f32 * r.width();
    let n_of = |x: f32| (lo_n as f32 + ((x - r.left()) / r.width()).clamp(0.0, 1.0) * (hi_n - lo_n) as f32).round() as u8;
    let (xa, xb) = (x_of(*a), x_of(*b));
    // Con la seconda etichetta vuota il cursore ha una sola maniglia (Nota più bassa).
    let single = labels[1].is_empty();
    let xb = if single { r.right() } else { xb };
    p.rect_filled(Rect::from_min_max(pos2(xa, r.top()), pos2(xb, r.bottom())), 0.0, Color32::from_rgba_unmultiplied(0xff, 0xd4, 0x00, 60));
    let mut changed = false;
    for (k, x) in [(0usize, xa), (1, xb)] {
        if single && k == 1 {
            continue;
        }
        let h = Rect::from_center_size(pos2(x, r.bottom() + 6.0), vec2(14.0, 12.0));
        p.add(egui::Shape::convex_polygon(vec![pos2(x, r.bottom() - 2.0), pos2(x + 7.0, h.bottom()), pos2(x - 7.0, h.bottom())], col::GOLD, Stroke::NONE));
        p.line_segment([pos2(x, r.top()), pos2(x, r.bottom())], Stroke::new(1.5, col::GOLD));
        p.text(pos2(x, r.top() - 8.0), Align2::CENTER_CENTER, labels[k], FontId::proportional(11.0), col::GOLD);
        let resp = ui.interact(Rect::from_center_size(pos2(x, r.center().y + 4.0), vec2(14.0, r.height() + 16.0)), Id::unique((id, k)), Sense::drag());
        let resp = resp.on_hover_text(note_name(if k == 0 { *a } else { *b }));
        if let Some(pp) = resp.interact_pointer_pos().filter(|_| resp.dragged()) {
            let n = n_of(pp.x);
            if k == 0 && n != *a {
                *a = n.min(*b);
                changed = true;
            } else if k == 1 && n != *b {
                *b = n.max(*a);
                changed = true;
            }
        }
    }
    // Spazio fra le maniglie: sposta tutte e due.
    if !single && xb - xa > 16.0 {
        let mid = Rect::from_min_max(pos2(xa + 7.0, r.top()), pos2(xb - 7.0, r.bottom()));
        let resp = ui.interact(mid, Id::unique((id, 9)), Sense::drag());
        if resp.dragged() {
            let acc = ui.ctx().data_mut(|d| {
                let e = d.get_temp_mut_or_default::<f32>(Id::unique((id, "acc")));
                *e += resp.drag_delta().x;
                *e
            });
            let per = r.width() / (hi_n - lo_n) as f32;
            let steps = (acc / per).trunc() as i32;
            if steps != 0 {
                let na = *a as i32 + steps;
                let nb = *b as i32 + steps;
                if na >= lo_n as i32 && nb <= hi_n as i32 {
                    *a = na as u8;
                    *b = nb as u8;
                    changed = true;
                }
                ui.ctx().data_mut(|d| d.insert_temp(Id::unique((id, "acc")), acc - steps as f32 * per));
            }
        }
    }
    changed
}

/// Puntini di un motivo di Bass/Keyboard: chiari = accenti principali, scuri = probabili.
pub fn paint_pattern_dots(p: &egui::Painter, x0: f32, y: f32, pat: &[u8; 16]) {
    for k in 0..16usize {
        let x = x0 + (k % 4) as f32 * 12.0 + (k / 4) as f32 * 57.0;
        if k % 4 == 0 && k > 0 {
            p.line_segment([pos2(x - 10.0, y - 6.0), pos2(x - 10.0, y + 6.0)], Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44)));
        }
        match pat[k] {
            2 => p.circle_filled(pos2(x, y), 4.0, col::GOLD),
            1 => p.circle_filled(pos2(x, y), 4.0, col::GOLD_DIM),
            _ => p.circle_filled(pos2(x, y), 1.6, col::DOT_OFF),
        };
    }
}

/// Pulsante dei motivi di Bass/Keyboard (numero e puntini, «Segui:»); apre la finestra dei motivi.
fn pattern_button(app: &SonoraApp, ui: &mut Ui, r: Rect, sp: &mut SessionPlayerParams, tpb: u64, track_id: u64) -> bool {
    let p = ui.painter().clone();
    let resp = ui.interact(r, Id::unique("sp_pat_bk"), Sense::click()).on_hover_text(tx("Motivi", "Patterns"));
    if resp.hovered() {
        p.rect_filled(r, CornerRadius::same(6), Color32::from_white_alpha(6));
    }
    let cy = r.top() + 16.0;
    p.circle_filled(pos2(r.left() + 19.0, cy), 9.0, Color32::from_rgb(0x3a, 0x38, 0x2c));
    let manual = sp.d.manual.iter().any(|row| row.iter().any(|b| *b));
    p.text(pos2(r.left() + 19.0, cy), Align2::CENTER_CENTER, if manual { "M".to_string() } else { sp.d.kick_pattern.to_string() }, FontId::proportional(12.0), col::GOLD);
    paint_pattern_dots(&p, r.left() + 47.0, cy, &PATTERNS[(sp.d.kick_pattern.clamp(1, 8) - 1) as usize]);
    let lab = tx("Segui:", "Follow:");
    p.text(pos2(r.left() + 44.0, cy + 22.0), Align2::LEFT_CENTER, lab, FontId::proportional(12.5), col::LABEL);
    let fw = ui.fonts_mut(|f| f.layout_no_wrap(lab.to_string(), FontId::proportional(12.5), Color32::WHITE).size().x);
    p.text(pos2(r.left() + 48.0 + fw, cy + 22.0), Align2::LEFT_CENTER, crate::sessionplayer::follow_label(app, sp), FontId::proportional(12.5), col::GOLD);
    let mut changed = false;
    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        changed |= crate::sessionplayer::patterns_dialog(app, ui, sp, 1, tpb, track_id);
    });
    changed
}

fn divider(p: &egui::Painter, o: Pos2) {
    p.line_segment([pos2(o.x + geo::PANEL.0 + 1.0, o.y + geo::PANEL_SPLIT_Y), pos2(o.x + geo::PANEL_SPLIT_X, o.y + geo::PANEL_SPLIT_Y)], Stroke::new(1.0, col::LINE));
}

fn vdivider(p: &egui::Painter, o: Pos2, x: f32) {
    p.line_segment([pos2(o.x + x, o.y + geo::PANEL.1 + 12.0), pos2(o.x + x, o.y + geo::PANEL.1 + geo::PANEL.3 - 12.0)], Stroke::new(1.0, col::LINE));
}

// ================================================================== vista Principale

/// Vista Principale di Bass e Keyboard Player (parte sinistra del riquadro).
pub fn main_view(app: &SonoraApp, ui: &mut Ui, o: Pos2, sp: &mut SessionPlayerParams, tpb: u64, track_id: u64) -> bool {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + vec2(x, y), vec2(w, h));
    let p = ui.painter().clone();
    let mut changed = false;
    match sp.kind {
        K::BassPlayer if is_synth(sp) => {
            // XY pad (manuale p. 421): x = note oltre la fondamentale, y = salti d'ottava.
            let pad = at(424.0, 240.0, 150.0, 186.0);
            changed |= xy_pad(ui, pad, &mut sp.d.x.xy);
            changed |= pattern_button(app, ui, at(600.0, 242.0, 250.0, 53.0), sp, tpb, track_id);
            p.line_segment([pos2(o.x + 590.0, o.y + geo::PANEL_SPLIT_Y), pos2(o.x + geo::PANEL_SPLIT_X, o.y + geo::PANEL_SPLIT_Y)], Stroke::new(1.0, col::LINE));
            label(&p, o + vec2(722.0, 350.0), tx("Estensione note", "Note Range"));
            let (mut a, mut b) = sp.d.x.range;
            let la = note_name(a);
            let lb = note_name(b);
            if range_slider(ui, at(610.0, 375.0, 230.0, 30.0), 16, 64, &mut a, &mut b, [&la, &lb], "sp_range") {
                sp.d.x.range = (a, b);
                changed = true;
            }
        }
        K::BassPlayer => {
            divider(&p, o);
            changed |= pattern_button(app, ui, at(573.0, 255.0, 267.0, 53.0), sp, tpb, track_id);
            // Nota più bassa (manuale p. 417; Si0 = basso a 5 corde).
            label(&p, o + vec2(492.0, 248.0), tx("Nota più bassa", "Lowest Note"));
            let mut lo = sp.d.lowest_note;
            let mut hi = 43u8;
            let nm = note_name(lo);
            if range_slider(ui, at(424.0, 272.0, 136.0, 26.0), 23, 43, &mut lo, &mut hi, [&nm, ""], "sp_lowest") {
                sp.d.lowest_note = lo.min(40);
                changed = true;
            }
            let w = 138.0;
            let mopts = melody_opts(sp);
            changed |= menu(ui, at(424.0, 368.0, w, 23.0), tx("Melodia", "Melody"), &mut sp.d.melody, &mopts, "sp_mel");
            changed |= menu(ui, at(424.0 + w + 6.0, 368.0, w, 23.0), tx("Ottave", "Octaves"), &mut sp.d.octaves, &[tx("Nessuna", "None"), tx("Alcune", "Some"), tx("Molte", "Many")], "sp_oct");
            changed |= menu(ui, at(424.0 + 2.0 * (w + 6.0), 368.0, w, 23.0), tx("Fraseggio", "Phrasing"), &mut sp.d.phrasing, &[tx("Breve", "Short"), tx("Medio", "Medium"), tx("Lungo", "Long")], "sp_phr");
        }
        _ => {
            divider(&p, o);
            // Mani (manuale p. 413): pulsanti Mano sinistra/destra e posizioni sulla tastiera.
            for (k, x) in [(0usize, 424.0f32), (1, 808.0)] {
                let r = at(x, 236.0, 32.0, 32.0);
                let on = if k == 0 { &mut sp.d.left_hand } else { &mut sp.d.right_hand };
                hand_icon(&p, r.center(), *on, k == 0);
                if ui.interact(r, Id::unique(("sp_hand", k)), Sense::click()).on_hover_text(if k == 0 { tx("Mano sinistra", "Left Hand") } else { tx("Mano destra", "Right Hand") }).clicked() {
                    *on = !*on;
                    changed = true;
                }
            }
            let (mut a, mut b) = (sp.d.x.lh_pos, sp.d.x.rh_pos);
            if range_slider(ui, at(466.0, 246.0, 334.0, 22.0), 24, 96, &mut a, &mut b, ["L", "R"], "sp_hands") {
                sp.d.x.lh_pos = a;
                sp.d.x.rh_pos = b.max(a + 5);
                changed = true;
            }
            let synth = is_synth(sp);
            let w = 102.0;
            let y = 296.0;
            let (lvo, lso) = (lh_voicing_opts(sp), lh_style_opts(sp));
            changed |= menu(ui, at(424.0, y, w, 22.0), tx("Voicing sinistra", "Left-Hand Voicing"), &mut sp.d.lh_voicing, &lvo, "sp_lhv");
            changed |= menu_map(ui, at(424.0 + w + 8.0, y, w, 22.0), tx("Stile", "Style"), &mut sp.d.lh_style, &lso, "sp_lhs");
            changed |= menu_map(ui, at(424.0 + 2.0 * (w + 8.0), y, w, 22.0), tx("Voicing destra", "Right-Hand Voicing"), &mut sp.d.rh_voicing, &rh_voicing_opts(synth), "sp_rhv");
            changed |= menu(ui, at(424.0 + 3.0 * (w + 8.0), y, w, 22.0), tx("Movimento", "Movement"), &mut sp.d.rh_movement, &[tx("Stretto", "Narrow"), tx("Medio", "Medium"), tx("Ampio", "Wide")], "sp_rhm");
            if sp.style == "Simple Pad" || sp.style == "Modulated Pad" {
                // Pad: Lega le note, Inizio nota, Lunghezza nota (manuale p. 426).
                changed |= menu(ui, at(424.0, 372.0, 130.0, 23.0), tx("Lega le note", "Tie Notes"), &mut sp.d.x.tie_notes, &[tx("Non attivo", "Off"), tx("Attivo", "On")], "sp_tie");
                changed |= knob(ui, o + vec2(640.0, 392.0), 24.0, tx("Inizio nota", "Note Start"), &mut sp.d.x.note_start, true, 0.0, "nstart");
                changed |= knob(ui, o + vec2(760.0, 392.0), 24.0, tx("Lunghezza nota", "Note Length"), &mut sp.d.x.note_length, false, 0.8, "nlen");
            } else {
                changed |= pattern_button(app, ui, at(573.0, 360.0, 267.0, 53.0), sp, tpb, track_id);
            }
        }
    }
    changed
}

fn hand_icon(p: &egui::Painter, c: Pos2, on: bool, left: bool) {
    let colr = if on { col::GOLD } else { Color32::from_gray(0x6e) };
    p.rect_filled(Rect::from_center_size(c + vec2(0.0, 5.0), vec2(14.0, 12.0)), 4.0, colr);
    for k in 0..4 {
        let x = -5.0 + k as f32 * 3.4;
        p.line_segment([c + vec2(x, 0.0), c + vec2(x, -9.0 + (k as f32 - 1.5).abs() * 1.5)], Stroke::new(2.6, colr));
    }
    let t = if left { 9.0 } else { -9.0 };
    p.line_segment([c + vec2(t * 0.6, 6.0), c + vec2(t, 0.0)], Stroke::new(2.6, colr));
}

/// XY pad dei Synth Bass con la «puck».
pub fn xy_pad(ui: &mut Ui, r: Rect, v: &mut (f32, f32)) -> bool {
    let p = ui.painter().clone();
    p.rect_filled(r, CornerRadius::same(6), Color32::from_rgb(0x1a, 0x1a, 0x1a));
    for k in 1..4 {
        let f = k as f32 / 4.0;
        p.line_segment([pos2(r.left() + f * r.width(), r.top()), pos2(r.left() + f * r.width(), r.bottom())], Stroke::new(1.0, Color32::from_gray(0x2a)));
        p.line_segment([pos2(r.left(), r.top() + f * r.height()), pos2(r.right(), r.top() + f * r.height())], Stroke::new(1.0, Color32::from_gray(0x2a)));
    }
    p.text(pos2(r.center().x, r.bottom() - 9.0), Align2::CENTER_CENTER, tx("Melodia ›", "Melody ›"), FontId::proportional(11.0), Color32::from_gray(0x80));
    p.text(pos2(r.left() + 6.0, r.top() + 10.0), Align2::LEFT_CENTER, tx("Ottave ˄", "Octaves ˄"), FontId::proportional(11.0), Color32::from_gray(0x80));
    let pos = pos2(r.left() + v.0 * r.width(), r.bottom() - v.1 * r.height());
    p.circle_filled(pos, 8.0, col::GOLD);
    p.circle_stroke(pos, 11.0, Stroke::new(1.0, col::GOLD_DIM));
    let resp = ui.interact(r, Id::unique("sp_xy"), Sense::click_and_drag()).on_hover_text(format!("{} {:.0} · {} {:.0}", tx("Melodia", "Melody"), v.0 * 100.0, tx("Ottave", "Octaves"), v.1 * 100.0));
    if let Some(pp) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
        *v = (((pp.x - r.left()) / r.width()).clamp(0.0, 1.0), ((r.bottom() - pp.y) / r.height()).clamp(0.0, 1.0));
        return true;
    }
    false
}

fn melody_opts(sp: &SessionPlayerParams) -> Vec<&'static str> {
    let mut v = vec![tx("Solo fondamentale", "Root Only"), tx("Fondamentale e quinta", "Root and Fifth"), tx("Note dell'accordo", "Chord Tones"), tx("Melodica", "Melodic")];
    if sp.style == "Retro Rock" {
        v[3] = tx("Groove rock", "Rock Groove");
    }
    v
}

pub fn lh_voicing_opts(sp: &SessionPlayerParams) -> Vec<&'static str> {
    let mut v = vec![tx("Solo fondamentale", "Root Only"), tx("Fondamentale e quinta", "Root & Fifth"), tx("Fondamentale e ottava", "Root & Octave"), tx("Fondamentale, quinta e ottava", "Root, Fifth & Octave")];
    if sp.style == "Rhythmic Chords" {
        v.push(tx("Spezzato", "Broken"));
    }
    v
}

/// Voci del menu Stile della mano sinistra: (valore nel modello, nome); «Quarti costanti» solo per
/// gli Accordi ritmici.
pub fn lh_style_opts(sp: &SessionPlayerParams) -> Vec<(u8, &'static str)> {
    let mut v = vec![(0u8, tx("Solo sostenuto", "Sustain Only")), (1, tx("Semplice", "Simple")), (2, tx("Moderato", "Moderate")), (3, tx("Complesso", "Complex")), (4, tx("Segui mano destra", "Follow Right Hand"))];
    if sp.style == "Rhythmic Chords" {
        v.push((5, tx("Quarti costanti", "Steady 4ths")));
    }
    v.push((6, tx("Ottavi costanti", "Steady 8ths")));
    v
}

/// Menu con valori del modello non consecutivi.
pub fn menu_map(ui: &mut Ui, r: Rect, text: &str, v: &mut u8, opts: &[(u8, &str)], id: &str) -> bool {
    let mut idx = opts.iter().position(|(k, _)| *k == *v).unwrap_or(0) as u8;
    let names: Vec<&str> = opts.iter().map(|(_, n)| *n).collect();
    if menu(ui, r, text, &mut idx, &names, id) {
        *v = opts[idx as usize].0;
        return true;
    }
    false
}

/// Voci del menu Voicing della mano destra: (valore nel modello, nome) nell'ordine del manuale.
pub fn rh_voicing_opts(synth: bool) -> Vec<(u8, &'static str)> {
    let mut v = vec![
        (1u8, tx("2 voci", "2 Voice")),
        (2, tx("2 voci (intervallo fisso)", "2 Voice (Fixed Interval)")),
        (3, tx("2 voci (nota comune)", "2 Voice (Common Tone)")),
        (4, tx("3 voci (nota comune)", "3 Voice (Common Tone)")),
        (0, tx("Accordo completo", "Full Chord")),
        (5, tx("Accordo completo (rivolto fisso)", "Full Chord (Fixed Inversion)")),
        (6, tx("4+ voci", "4+ Voice")),
        (7, tx("4+ voci (rivolto fisso)", "4+ Voice (Fixed Inversion)")),
    ];
    if synth {
        v.extend([
            (8u8, tx("1 voce", "1 Voice")),
            (9, tx("3 voci larghe", "3 Voice Wide")),
            (10, tx("Sovrapposto", "Stacked")),
            (11, tx("Sovrapposto (rivolto fisso)", "Stacked (Fixed Inversion)")),
            (12, tx("Forma 1", "Shape 1")),
            (13, tx("Forma 2", "Shape 2")),
            (14, tx("Forma 3", "Shape 3")),
            (15, tx("Solo fondamentale", "Root Only")),
            (16, tx("Fondamentale e quinta", "Root & Fifth")),
            (17, tx("Fondamentale, quinta e ottava", "Root, Fifth & Octave")),
        ]);
    }
    v
}

// ================================================================== Dettagli

/// Vista Dettagli: impostazioni del tipo/stile a sinistra, comuni (Sensazione, Dinamica,
/// Umanizza, Ritmo) a destra (manuale p. 412).
pub fn details_view(ui: &mut Ui, o: Pos2, sp: &mut SessionPlayerParams) -> bool {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + vec2(x, y), vec2(w, h));
    let p = ui.painter().clone();
    let mut changed = false;
    let synth = is_synth(sp);
    match sp.kind {
        K::Drummer => match sp.drummer_type {
            engine::model::DrummerType::Electronic => {
                let x = &mut sp.d.x;
                // Gamma di complessità dei pezzi e variazione della frase (manuale p. 429).
                let names = [tx("Cassa", "Kick"), tx("Rullante", "Snare"), tx("Charleston", "Hi-Hat"), tx("Percussioni", "Percussion")];
                for (k, n) in names.iter().enumerate() {
                    changed |= vslider(ui, o.x + 450.0 + k as f32 * 78.0, o.y + 268.0, o.y + 410.0, n, &mut x.el_pieces[k], &format!("el{k}"));
                }
                changed |= vslider(ui, o.x + 790.0, o.y + 268.0, o.y + 410.0, tx("Variaz. frase", "Phrase Var."), &mut x.phrase_var, "elpv");
            }
            dt => {
                changed |= knob(ui, o + vec2(470.0, 300.0), 28.0, tx("Note fantasma", "Ghost Notes"), &mut sp.d.ghost, false, 0.3, "ghost");
                let w = 130.0;
                changed |= menu(ui, at(560.0, 258.0, w, 23.0), tx("Percussioni", "Percussion"), &mut sp.d.percussion, &[tx("Non attivo", "Off"), "Shaker", tx("Tamburello", "Tambourine"), tx("Battimani", "Claps"), tx("Campanaccio", "Cowbell")], "sp_perc");
                if dt == engine::model::DrummerType::Acoustic {
                    changed |= menu(ui, at(710.0, 258.0, w, 23.0), tx("Rullante", "Snare"), &mut sp.d.snare, &[tx("Automatico", "Automatic"), tx("Centro", "Center"), "Rimshot", "Cross stick"], "sp_snare");
                    // I menu di charleston, piatti e tom ci sono solo col pezzo acceso (manuale p. 429).
                    let mut slot = 0;
                    if sp.d.cymbals[0] {
                        changed |= menu(ui, at(560.0 + slot as f32 * 150.0, 358.0, w, 23.0), tx("Charleston", "Hi-Hat"), &mut sp.d.hihat, &[tx("Chiuso", "Closed"), tx("Semichiuso", "Half-Closed"), tx("Aperto", "Open"), "Ride"], "sp_hh");
                        slot += 1;
                    }
                    if sp.d.cymbals[1] {
                        changed |= menu(ui, at(560.0 + slot as f32 * 150.0, 358.0, w, 23.0), tx("Piatti", "Cymbals"), &mut sp.d.x.cymbal_sound, &[tx("Automatico", "Automatic"), "Crash", "Ride", "Crash + Ride", "China"], "sp_cym");
                        slot += 1;
                    }
                    if sp.d.cymbals[2] && slot < 2 {
                        changed |= menu(ui, at(560.0 + slot as f32 * 150.0, 358.0, w, 23.0), "Tom", &mut sp.d.x.toms, &[tx("Automatico", "Automatic"), tx("Tom alti", "High Toms"), tx("Tom bassi", "Low Toms"), tx("Tutti i tom", "All Toms")], "sp_toms");
                    } else if sp.d.cymbals[2] {
                        changed |= menu(ui, at(424.0, 358.0, w - 10.0, 23.0), "Tom", &mut sp.d.x.toms, &[tx("Automatico", "Automatic"), tx("Tom alti", "High Toms"), tx("Tom bassi", "Low Toms"), tx("Tutti i tom", "All Toms")], "sp_toms");
                    }
                }
                // Altro: kit di batteria VST (nota di destinazione di ogni pezzo).
                let mr = more_button(ui, o + vec2(846.0, 240.0), "drumkit");
                egui::Popup::menu(&mr).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    changed |= drum_map_popup(ui, sp);
                });
            }
        },
        K::BassPlayer if synth => {
            let x = &mut sp.d.x;
            changed |= menu(ui, at(424.0, 258.0, 140.0, 23.0), tx("Lunghezza frase", "Phrase Length"), &mut x.phrase_len, &[tx("1/2 battuta", "1/2 Bar"), tx("1 battuta", "1 Bar"), tx("2 battute", "2 Bars"), tx("4 battute", "4 Bars"), tx("Accordi", "Chords")], "sp_phl");
            changed |= value(ui, at(424.0, 306.0, 140.0, 22.0), tx("Ritmo", "Rhythm"), &mut x.var_rhythm, 0.0, 1.0, 100.0, 0.2, "vr");
            changed |= value(ui, at(424.0, 336.0, 140.0, 22.0), tx("Ottava", "Octave"), &mut x.var_octave, 0.0, 1.0, 100.0, 0.2, "vo");
            changed |= value(ui, at(424.0, 366.0, 140.0, 22.0), tx("Melodia", "Melody"), &mut x.var_melody, 0.0, 1.0, 100.0, 0.2, "vm");
            vdivider(&p, o, 590.0);
            match sp.style.as_str() {
                "808 Bass" => {
                    changed |= knob(ui, o + vec2(660.0, 320.0), 28.0, tx("Ripetizioni", "Repeats"), &mut x.repeats, false, 0.0, "rep");
                    changed |= knob(ui, o + vec2(780.0, 320.0), 28.0, tx("Terzine", "Triplets"), &mut x.triplets, false, 0.0, "tri");
                }
                "Pump Bass" => {
                    changed |= knob(ui, o + vec2(660.0, 320.0), 28.0, tx("Quantità", "Amount"), &mut x.pump_amount, false, 0.6, "pumpa");
                    changed |= knob(ui, o + vec2(780.0, 320.0), 28.0, tx("Forma", "Shape"), &mut x.pump_shape, false, 0.5, "pumps");
                }
                _ => {
                    changed |= knob(ui, o + vec2(640.0, 300.0), 24.0, "Velocity", &mut x.acc_velocity, false, 0.5, "accv");
                    changed |= knob(ui, o + vec2(725.0, 300.0), 24.0, tx("Lungh. nota", "Note Length"), &mut x.acc_length, false, 0.3, "accl");
                    changed |= knob(ui, o + vec2(810.0, 300.0), 24.0, "MIDI CC", &mut x.acc_cc, false, 0.0, "accc");
                    changed |= menu(ui, at(610.0, 378.0, 200.0, 23.0), tx("Risposta agli accordi", "Chord Response"), &mut x.chord_response, &[tx("Tutte", "All"), tx("Sposta note basse", "Shift Bass Notes"), tx("Sposta prima nota dell'accordo", "Shift First Note in Chord"), tx("Sposta a inizio frase", "Shift on Phrase Start"), tx("Nessuna", "Shift None")], "sp_chresp");
                    let mr = more_button(ui, o + vec2(846.0, 240.0), "seqcc");
                    egui::Popup::menu(&mr).show(|ui| {
                        crate::theme::mac_menu_visuals(ui.visuals_mut());
                        changed |= cc_menu(ui, tx("Destinazione CC", "CC Target"), &mut x.acc_cc_target);
                    });
                }
            }
        }
        K::BassPlayer => {
            let x = &mut sp.d.x;
            changed |= knob(ui, o + vec2(460.0, 290.0), 26.0, tx("Note morte", "Dead Notes"), &mut sp.d.dead_notes, false, 0.2, "dead");
            changed |= knob(ui, o + vec2(550.0, 290.0), 26.0, "Slide", &mut sp.d.slides, false, 0.2, "slides");
            // Valori dello stile (manuale pp. 417–418).
            let mut rows: Vec<(&str, u8)> = vec![(tx("Scostamento muto", "Mute Offset"), 0)];
            let s = sp.style.as_str();
            if s == "Disco Slap" {
                rows.push((tx("Trilli", "Buzz Trills"), 1));
            }
            if matches!(s, "Modern R&B" | "Retro Rock" | "Pop Songwriter") {
                rows.push((tx("Bicordi", "Double Stops"), 2));
            }
            if s == "Modern R&B" {
                rows.push(("Laid Back", 3));
            }
            if matches!(s, "Retro Rock" | "Roots Upright") {
                rows.push(("Blue note", 4));
            }
            for (k, (n, id)) in rows.iter().enumerate() {
                let r = at(620.0, 250.0 + k as f32 * 28.0, 200.0, 22.0);
                changed |= match id {
                    0 => {
                        let mut v = sp.d.mute_offset as f32;
                        let c = value(ui, r, n, &mut v, 0.0, 10.0, 1.0, 0.0, "mo");
                        sp.d.mute_offset = v.round() as u8;
                        c
                    }
                    1 => value(ui, r, n, &mut x.buzz_trills, 0.0, 1.0, 100.0, 0.0, "buzz"),
                    2 => {
                        let mut v = sp.d.double_stops as f32 / 100.0;
                        let c = value(ui, r, n, &mut v, 0.0, 1.0, 100.0, 0.0, "ds");
                        sp.d.double_stops = (v * 100.0).round() as u8;
                        c
                    }
                    3 => value(ui, r, n, &mut x.laid_back, 0.0, 1.0, 100.0, 0.0, "lb"),
                    _ => value(ui, r, n, &mut x.blue_notes, 0.0, 1.0, 100.0, 0.0, "blue"),
                };
            }
            let w = 100.0;
            changed |= toggle_btn(ui, at(424.0, 376.0, w - 4.0, 22.0), tx("Colpi pickup", "Pickup Hits"), &mut sp.d.pickup_hits, "pick");
            changed |= toggle_btn(ui, at(526.0, 376.0, w + 10.0, 22.0), tx("Muto dinamico", "Dynamic Mute"), &mut sp.d.dynamic_mute, "dmute");
            changed |= toggle_btn(ui, at(642.0, 376.0, w + 42.0, 22.0), tx("Allinea fondamentale", "Align Root"), &mut sp.d.align_root, "aroot");
            if s == "Roots Upright" {
                changed |= toggle_btn(ui, at(790.0, 376.0, 56.0, 22.0), "Slap", &mut x.slaps, "slaps");
            }
            let mr = more_button(ui, o + vec2(846.0, 240.0), "slmode");
            egui::Popup::menu(&mr).show(|ui| {
                crate::theme::mac_menu_visuals(ui.visuals_mut());
                changed |= slide_mode_menu(ui, x, false);
            });
        }
        K::KeyboardPlayer => {
            let s = sp.style.clone();
            let x = &mut sp.d.x;
            let mut kx = 470.0;
            if s != "Simple Pad" {
                changed |= knob(ui, o + vec2(kx, 300.0), 26.0, tx("Abbellimenti", "Grace Notes"), &mut sp.d.grace_notes, false, 0.2, "grace");
                kx += 100.0;
            }
            if s == "Modulated Pad" || s == "Rhythmic Chords" {
                changed |= knob(ui, o + vec2(kx, 300.0), 26.0, "Strum", &mut x.strum, true, 0.0, "strum");
                kx += 100.0;
            }
            if s == "Modulated Pad" {
                changed |= knob(ui, o + vec2(kx, 300.0), 26.0, "Velocity", &mut x.k_velocity, false, 0.7, "kvel");
                changed |= value(ui, at(424.0, 380.0, 190.0, 22.0), tx("Variazione frase", "Phrase Variation"), &mut x.phrase_var, 0.0, 1.0, 100.0, 0.3, "kpv");
            }
            if s == "Rhythmic Chords" {
                changed |= knob(ui, o + vec2(kx, 300.0), 26.0, tx("Lunghezza nota", "Note Length"), &mut x.note_length, false, 0.8, "rclen");
                changed |= value(ui, at(424.0, 366.0, 150.0, 22.0), tx("Ritmo", "Rhythm"), &mut x.k_rhythm_var, 0.0, 1.0, 100.0, 0.2, "krv");
                changed |= value(ui, at(424.0, 396.0, 150.0, 22.0), tx("Stacchi", "Fills"), &mut x.k_fills_var, 0.0, 1.0, 100.0, 0.2, "kfv");
            }
            if s == "Block Chords" || s == "Rhythmic Chords" {
                changed |= menu(ui, at(700.0, 376.0, 140.0, 23.0), tx("Fraseggio", "Phrasing"), &mut x.k_phrasing, &[tx("Staccato", "Staccato"), tx("Lunghe e brevi", "Long and Short"), tx("Lunghe col pedale", "Long with Pedal")], "sp_kphr");
            }
            if s == "Arpeggiated" {
                changed |= menu(ui, at(620.0, 296.0, 180.0, 23.0), tx("Modo arpeggio", "Arpeggio Mode"), &mut x.arp_mode, &[tx("Su", "Up"), tx("Giù", "Down"), tx("Su e giù", "Up and Down"), tx("Su con accordi", "Up with Chords"), tx("Giù con accordi", "Down with Chords")], "sp_arp");
            }
        }
    }
    // Impostazioni comuni (parte destra del riquadro).
    changed |= knob(ui, o + vec2(910.0, 292.0), 24.0, tx("Sensazione", "Feel"), &mut sp.d.feel, true, 0.0, "feel");
    p.text(o + vec2(886.0, 324.0), Align2::CENTER_CENTER, tx("Dopo", "Pull"), FontId::proportional(10.5), Color32::from_gray(0x80));
    p.text(o + vec2(934.0, 324.0), Align2::CENTER_CENTER, tx("Prima", "Push"), FontId::proportional(10.5), Color32::from_gray(0x80));
    changed |= knob(ui, o + vec2(996.0, 292.0), 24.0, tx("Dinamica", "Dynamics"), &mut sp.d.dynamics, false, 0.5, "dyn");
    changed |= knob(ui, o + vec2(1082.0, 292.0), 24.0, tx("Umanizza", "Humanize"), &mut sp.d.humanize, false, 0.3, "hum");
    // Ritmo: l'ordine del menu è Automatico, Metà, Normale, Doppio (indici del modello 3, 1, 0, 2).
    const ORDER: [u8; 4] = [3, 1, 0, 2];
    let mut i = ORDER.iter().position(|v| *v == sp.d.tempo_mode).unwrap_or(2) as u8;
    if menu(ui, at(890.0, 380.0, 210.0, 23.0), tx("Ritmo", "Tempo"), &mut i, &[tx("Automatico", "Automatic"), tx("Metà", "Half"), tx("Normale", "Normal"), tx("Doppio", "Double")], "sp_tempo") {
        sp.d.tempo_mode = ORDER[i as usize];
        changed = true;
    }
    changed
}

fn drum_map_popup(ui: &mut Ui, sp: &mut SessionPlayerParams) -> bool {
    let mut changed = false;
    ui.label(egui::RichText::new(tx("Kit di batteria VST", "VST Drum Kit")).strong());
    egui::Grid::new("sp_drum_map_grid2").num_columns(2).spacing([10.0, 2.0]).show(ui, |ui| {
        for (gm, it, en) in engine::model::DRUM_PIECES.iter() {
            let mut to = sp.drum_target(*gm);
            ui.label(tx(it, en));
            if ui.add(egui::DragValue::new(&mut to).range(0..=127).speed(1.0)).changed() {
                sp.set_drum_target(*gm, to);
                changed = true;
            }
            ui.end_row();
        }
    });
    if crate::theme::btn(ui, tx("Ripristina General MIDI", "Reset to General MIDI")).clicked() {
        sp.drum_map.clear();
        changed = true;
    }
    changed
}

/// Menu del numero di controller (0…127, a gruppi di 16).
fn cc_menu(ui: &mut Ui, title: &str, v: &mut u8) -> bool {
    let mut changed = false;
    ui.menu_button(engine::tf!("{title}: CC {v}", "{title}: CC {v}"), |ui| {
        for g in 0..8u8 {
            ui.menu_button(format!("{}–{}", g * 16, g * 16 + 15), |ui| {
                for n in g * 16..g * 16 + 16 {
                    let name = engine::model::cc_name(n);
                    if crate::theme::sel_label(ui, *v == n, format!("{n} {name}")).clicked() {
                        *v = n;
                        changed = true;
                        ui.close();
                    }
                }
            });
        }
    });
    changed
}

fn slide_mode_menu(ui: &mut Ui, x: &mut engine::model::SpExtra, synth: bool) -> bool {
    let mut changed = false;
    let cur = x.slide_mode_for(synth);
    ui.label(egui::RichText::new(tx("Modo slide", "Slide Mode")).strong());
    for (k, n) in [(0u8, "Pitch Bend"), (1, "Studio Bass"), (2, tx("Sovrapposizione", "Overlap"))] {
        if crate::theme::sel_label(ui, cur == k, n).clicked() {
            x.slide_mode = k;
            changed = true;
        }
    }
    changed
}

// ================================================================== LFO, Slide, Inviluppo

/// Vista LFO (manuale pp. 419–420).
pub fn lfo_view(ui: &mut Ui, o: Pos2, sp: &mut SessionPlayerParams) -> bool {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + vec2(x, y), vec2(w, h));
    let p = ui.painter().clone();
    let pads = sp.style == "Modulated Pad";
    let x = &mut sp.d.x;
    let mut changed = false;
    // Forme d'onda.
    for k in 0..4u8 {
        let r = at(424.0 + k as f32 * 44.0, 238.0, 38.0, 24.0);
        let on = x.lfo_wave == k;
        p.rect_filled(r, CornerRadius::same(5), if on { Color32::from_rgb(0x5a, 0x52, 0x2c) } else { col::BAR });
        let c = if on { col::GOLD } else { Color32::from_gray(0xd0) };
        let pts: Vec<Pos2> = (0..=24).map(|i| {
            let u = i as f32 / 24.0;
            let v = crate::spstyle::lfo_value(k, u, 0.0, 0.0, false, [0.2, 0.8, 0.4, 0.9][(u * 3.99) as usize]);
            pos2(r.left() + 6.0 + u * (r.width() - 12.0), r.center().y - v * 7.0)
        }).collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.4, c)));
        let tip = [tx("Triangolo", "Triangle"), tx("Sinusoide", "Sine"), tx("Quadra", "Square"), tx("Casuale", "Random")][k as usize];
        if ui.interact(r, Id::unique(("sp_wave", k)), Sense::click()).on_hover_text(tip).clicked() {
            x.lfo_wave = k;
            changed = true;
        }
    }
    // Forma risultante (con fase, simmetria, curva, offset e quantità).
    let g = at(424.0, 274.0, 270.0, 140.0);
    p.rect_filled(g, CornerRadius::same(6), Color32::from_rgb(0x1a, 0x1a, 0x1a));
    p.line_segment([pos2(g.left(), g.center().y), pos2(g.right(), g.center().y)], Stroke::new(1.0, Color32::from_gray(0x33)));
    let pts: Vec<Pos2> = (0..=160).map(|i| {
        let u = i as f32 / 160.0 * 2.0;
        let rnd = [0.3, 0.9, 0.1, 0.6, 0.8][(u * 2.0) as usize % 5];
        let v = (x.lfo_amount * crate::spstyle::lfo_value(x.lfo_wave, u + x.lfo_phase, x.lfo_sym, x.lfo_curve, x.lfo_scurve, rnd) + x.lfo_offset).clamp(-1.0, 1.0);
        pos2(g.left() + 4.0 + i as f32 / 160.0 * (g.width() - 8.0), g.center().y - v * (g.height() / 2.0 - 6.0))
    }).collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.6, col::GOLD)));
    changed |= vslider(ui, o.x + 740.0, o.y + 262.0, o.y + 412.0, tx("Quantità", "Amount"), &mut x.lfo_amount, "lfoamt");
    // Parte destra: Frequenza, Sinc., Fase, Simmetria, Altro.
    changed |= knob(ui, o + vec2(930.0, 300.0), 28.0, tx("Frequenza", "Rate"), &mut x.lfo_rate, false, 0.5, "lforate");
    changed |= menu(ui, at(1000.0, 262.0, 108.0, 23.0), tx("Sinc.", "Sync"), &mut x.lfo_sync, &[tx("Regione", "Region"), tx("Accordo", "Chord"), tx("Battiti", "Beats"), tx("Libero", "Free"), tx("Casuale", "Random")], "sp_lfosync");
    changed |= value(ui, at(990.0, 300.0, 124.0, 22.0), tx("Fase", "Phase"), &mut x.lfo_phase, 0.0, 1.0, 360.0, 0.0, "lfoph");
    changed |= value(ui, at(990.0, 330.0, 124.0, 22.0), tx("Simmetria", "Symmetry"), &mut x.lfo_sym, -1.0, 1.0, 100.0, 0.0, "lfosym");
    p.text(o + vec2(930.0, 350.0), Align2::CENTER_CENTER, rate_text(x), FontId::proportional(11.5), col::GOLD);
    let mr = more_button(ui, o + vec2(1100.0, 400.0), "lfomore");
    egui::Popup::menu(&mr).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        ui.set_min_width(220.0);
        let row = |ui: &mut Ui| ui.allocate_exact_size(vec2(210.0, 24.0), Sense::hover()).0;
        let r = row(ui);
        changed |= value(ui, r, tx("Curva", "Curve"), &mut x.lfo_curve, -1.0, 1.0, 100.0, 0.0, "lfocur");
        let r = row(ui);
        changed |= switch(ui, r, tx("Curva a S", "S Curve"), &mut x.lfo_scurve, "lfos");
        let r = row(ui);
        changed |= value(ui, r, "Offset", &mut x.lfo_offset, -1.0, 1.0, 100.0, 0.0, "lfooff");
        if !pads {
            let r = row(ui);
            changed |= value(ui, r, tx("A velocity", "To Velocity"), &mut x.lfo_to_vel, -1.0, 1.0, 100.0, 0.0, "lfov");
            let r = row(ui);
            changed |= value(ui, r, tx("A lunghezza nota", "To Note Length"), &mut x.lfo_to_len, -1.0, 1.0, 100.0, 0.0, "lfol");
        }
        changed |= cc_menu(ui, tx("Destinazione CC", "CC Target"), &mut x.lfo_cc);
    });
    changed
}

fn rate_text(x: &engine::model::SpExtra) -> String {
    let cyc = 1 + (x.lfo_rate * 7.0).round() as u32;
    match x.lfo_sync {
        0 | 1 => format!("{cyc} ×"),
        2 => ["4/1", "2/1", "1/1", "1/2", "1/4", "1/8", "1/16", "1/32"][((x.lfo_rate * 7.0).round() as usize).min(7)].to_string(),
        3 => format!("{:.2} Hz", 0.05 * 200f32.powf(x.lfo_rate)),
        _ => tx("Casuale", "Random").to_string(),
    }
}

/// Vista Slide dei Synth Bass (manuale pp. 423–424).
pub fn slides_view(ui: &mut Ui, o: Pos2, sp: &mut SessionPlayerParams) -> bool {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + vec2(x, y), vec2(w, h));
    let p = ui.painter().clone();
    let x = &mut sp.d.x;
    let mut changed = false;
    // Curva dello slide: trascinamento verticale = Curva.
    let g = at(424.0, 244.0, 270.0, 170.0);
    p.rect_filled(g, CornerRadius::same(6), Color32::from_rgb(0x1a, 0x1a, 0x1a));
    let e = if x.sl_curve >= 0.0 { 1.0 + x.sl_curve * 3.0 } else { 1.0 / (1.0 - x.sl_curve * 3.0) };
    let pts: Vec<Pos2> = (0..=60).map(|i| {
        let u = i as f32 / 60.0;
        let f = if x.sl_scurve { if u < 0.5 { 0.5 * (2.0 * u).powf(e) } else { 1.0 - 0.5 * (2.0 * (1.0 - u)).powf(e) } } else { u.powf(e) };
        pos2(g.left() + 20.0 + u * (g.width() - 40.0), g.bottom() - 20.0 - f * (g.height() - 40.0))
    }).collect();
    p.add(egui::Shape::line(pts, Stroke::new(2.0, col::GOLD)));
    let resp = ui.interact(g, Id::unique("sp_slcurve"), Sense::drag()).on_hover_text(tx("Trascina in verticale per la curva", "Drag vertically to set the curve"));
    if resp.dragged() {
        x.sl_curve = (x.sl_curve + resp.drag_delta().y / 120.0).clamp(-1.0, 1.0);
        changed = true;
    }
    changed |= vslider(ui, o.x + 740.0, o.y + 262.0, o.y + 412.0, tx("Quantità", "Amount"), &mut x.sl_amount, "slamt");
    changed |= knob(ui, o + vec2(930.0, 290.0), 28.0, tx("Tempo slide", "Slide Time"), &mut x.sl_time, false, 0.3, "sltime");
    changed |= toggle_btn(ui, at(905.0, 330.0, 50.0, 22.0), "Auto", &mut x.sl_auto, "slauto");
    changed |= value(ui, at(1000.0, 250.0, 108.0, 22.0), "Legato", &mut x.sl_legato, 0.0, 1.0, 100.0, 0.5, "sllegato");
    changed |= menu(ui, at(1000.0, 296.0, 108.0, 23.0), tx("Inizio", "Start"), &mut x.sl_start, &[tx("Prima della nota", "Before Note"), tx("Sulla nota", "On Note"), tx("Fine nota prec.", "End of Previous")], "sp_slstart");
    changed |= value(ui, at(1000.0, 330.0, 108.0, 22.0), tx("Curva", "Curve"), &mut x.sl_curve, -1.0, 1.0, 100.0, 0.0, "slcurve");
    changed |= toggle_btn(ui, at(1000.0, 362.0, 108.0, 22.0), tx("Curva a S", "S Curve"), &mut x.sl_scurve, "slscurve");
    let mr = more_button(ui, o + vec2(1100.0, 410.0), "slmore");
    egui::Popup::menu(&mr).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        ui.set_min_width(220.0);
        changed |= slide_mode_menu(ui, x, true);
        ui.separator();
        ui.label(egui::RichText::new(tx("Modo MIDI Mono", "MIDI Mono Mode")).strong());
        for (k, n) in [(0u8, tx("Non attivo", "Off")), (1, tx("Attivo (canale base 1)", "On (Base Channel 1)")), (2, tx("Attivo (canale base 16)", "On (Base Channel 16)"))] {
            if crate::theme::sel_label(ui, x.mono_mode == k, n).clicked() {
                x.mono_mode = k;
                changed = true;
            }
        }
        let r = ui.allocate_exact_size(vec2(210.0, 24.0), Sense::hover()).0;
        changed |= value_u8(ui, r, tx("Estensione pitch bend", "Pitch Bend Range"), &mut x.pb_range, 0, 96, "pbr");
    });
    changed
}

/// Vista Inviluppo del Pad modulato (manuale pp. 427–428).
pub fn envelope_view(app: &SonoraApp, ui: &mut Ui, o: Pos2, sp: &mut SessionPlayerParams, tpb: u64, track_id: u64) -> bool {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + vec2(x, y), vec2(w, h));
    let p = ui.painter().clone();
    let mut changed = false;
    {
        let x = &mut sp.d.x;
        let g = at(424.0, 238.0, 420.0, 120.0);
        p.rect_filled(g, CornerRadius::same(6), Color32::from_rgb(0x1a, 0x1a, 0x1a));
        // Ampiezze: attacco, mantenimento e decadimento sulla larghezza (scala 0…1 → 1/3 ciascuno).
        let wseg = (g.width() - 20.0) / 3.0;
        let x0 = g.left() + 10.0;
        let (xa, xh, xd) = (x0 + x.env_attack * wseg, x0 + x.env_attack * wseg + x.env_hold * wseg, x0 + (x.env_attack + x.env_hold + x.env_decay) * wseg);
        let (yb, yt) = (g.bottom() - 10.0, g.top() + 12.0);
        let inv = |y: f32| if x.env_invert { yb + yt - y } else { y };
        let shape = |u: f32, c: f32| u.powf(if c >= 0.0 { 1.0 + c * 3.0 } else { 1.0 / (1.0 - c * 3.0) });
        let mut pts = Vec::new();
        for i in 0..=20 {
            let u = i as f32 / 20.0;
            pts.push(pos2(x0 + u * (xa - x0), inv(yb - shape(u, x.env_acurve) * (yb - yt))));
        }
        pts.push(pos2(xh, inv(yt)));
        for i in 1..=20 {
            let u = i as f32 / 20.0;
            pts.push(pos2(xh + u * (xd - xh), inv(yb - (1.0 - shape(u, x.env_dcurve)) * (yb - yt))));
        }
        p.add(egui::Shape::line(pts, Stroke::new(2.0, col::GOLD)));
        // Nodi gialli (attacco, mantenimento, decadimento) e nodi vuoti delle curve.
        let nodes = [(pos2(xa, inv(yt)), 0usize), (pos2(xh, inv(yt)), 1), (pos2(xd, inv(yb)), 2)];
        for (c, k) in nodes {
            p.circle_filled(c, 5.0, col::GOLD);
            let resp = ui.interact(Rect::from_center_size(c, vec2(14.0, 14.0)), Id::unique(("sp_envn", k)), Sense::drag());
            if resp.dragged() {
                let dv = resp.drag_delta().x / wseg;
                let v = match k {
                    0 => &mut x.env_attack,
                    1 => &mut x.env_hold,
                    _ => &mut x.env_decay,
                };
                *v = (*v + dv).clamp(0.0, 1.0);
                changed = true;
            }
        }
        for (k, (xa_, xb_)) in [(x0, xa), (xh, xd)].into_iter().enumerate() {
            let mx = (xa_ + xb_) / 2.0;
            let c = pos2(mx, (yb + yt) / 2.0);
            p.circle_stroke(c, 4.0, Stroke::new(1.2, col::GOLD));
            let resp = ui.interact(Rect::from_center_size(c, vec2(12.0, 12.0)), Id::unique(("sp_envc", k)), Sense::drag());
            if resp.dragged() {
                let v = if k == 0 { &mut x.env_acurve } else { &mut x.env_dcurve };
                *v = (*v + resp.drag_delta().y / 80.0).clamp(-1.0, 1.0);
                changed = true;
            }
        }
        changed |= value(ui, at(880.0, 244.0, 122.0, 22.0), tx("Attacco", "Attack"), &mut x.env_attack, 0.0, 1.0, 100.0, 0.2, "ea");
        changed |= value(ui, at(880.0, 272.0, 122.0, 22.0), tx("Mantenim.", "Hold"), &mut x.env_hold, 0.0, 1.0, 100.0, 0.3, "eh");
        changed |= value(ui, at(880.0, 300.0, 122.0, 22.0), tx("Decadim.", "Decay"), &mut x.env_decay, 0.0, 1.0, 100.0, 0.4, "ed");
        changed |= value(ui, at(1012.0, 244.0, 100.0, 22.0), tx("Sposta", "Shift"), &mut x.env_shift, -1.0, 1.0, 100.0, 0.0, "es");
        changed |= menu(ui, at(1012.0, 290.0, 104.0, 23.0), tx("Allinea", "Align"), &mut x.env_align, &[tx("Inizio sullo step", "Start on Step"), tx("Picco sullo step", "Peak on Step")], "sp_envalign");
        changed |= switch(ui, at(880.0, 336.0, 122.0, 22.0), tx("Inverti", "Invert"), &mut x.env_invert, "envinv");
        let mr = more_button(ui, o + vec2(1100.0, 410.0), "envmore");
        egui::Popup::menu(&mr).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            crate::theme::mac_menu_visuals(ui.visuals_mut());
            ui.set_min_width(220.0);
            ui.label(egui::RichText::new(tx("Lunghezza", "Length")).strong());
            for (k, n) in [(0u8, tx("Relativa", "Relative")), (1, tx("Assoluta scalata", "Absolute Scaled")), (2, tx("Assoluta tagliata", "Absolute Clipped")), (3, tx("Assoluta / AD fisso", "Absolute / Fixed AD"))] {
                if crate::theme::sel_label(ui, x.env_len_mode == k, n).clicked() {
                    x.env_len_mode = k;
                    changed = true;
                }
            }
            ui.separator();
            changed |= cc_menu(ui, tx("Destinazione CC", "CC Target"), &mut x.env_cc);
            let r = ui.allocate_exact_size(vec2(210.0, 24.0), Sense::hover()).0;
            changed |= value(ui, r, "Offset", &mut x.env_offset, -1.0, 1.0, 100.0, 0.0, "eoff");
        });
    }
    // Il pulsante dei motivi del Pad modulato sta nella vista Inviluppo (manuale p. 427).
    changed |= pattern_button(app, ui, at(424.0, 368.0, 267.0, 53.0), sp, tpb, track_id);
    changed
}

// ================================================================== Manuale

/// Righe della scheda Manuale: Drummer = 5 pezzi del kit, Bass/Keyboard = una riga.
pub fn manual_rows(sp: &SessionPlayerParams) -> Vec<&'static str> {
    match sp.kind {
        K::Drummer => vec!["Crash", "Ride", tx("Charleston", "Hi-Hat"), tx("Rullante", "Snare"), tx("Cassa", "Kick")],
        _ => vec![tx("Ritmo", "Rhythm")],
    }
}

/// Porta le righe del motivo manuale alla lunghezza scelta.
pub fn fit_manual(sp: &mut SessionPlayerParams) {
    let rows = manual_rows(sp).len();
    let len = sp.d.manual_len.clamp(1, 64) as usize;
    if sp.d.manual.len() != rows && sp.d.manual.iter().all(|r| r.iter().all(|b| !*b)) {
        sp.d.manual = vec![vec![false; len]; rows];
    }
    sp.d.manual.resize(rows, vec![false; len]);
    for r in sp.d.manual.iter_mut() {
        r.resize(len, false);
    }
    sp.d.manual_muted.resize(rows, false);
    let pages = len.div_ceil(16).max(1) as u8;
    if sp.d.manual_page >= pages {
        sp.d.manual_page = pages - 1;
    }
}

/// Azioni del menu Azione della scheda Manuale (manuale p. 431).
pub enum ManualAction {
    CopyPage,
    PastePage,
    CopyPattern,
    PastePattern,
    Reset,
}

pub fn manual_action(app: &mut SonoraApp, sp: &mut SessionPlayerParams, a: ManualAction) -> bool {
    fit_manual(sp);
    let page = sp.d.manual_page as usize;
    match a {
        ManualAction::CopyPage => {
            app.sp_page_clip = Some(sp.d.manual.iter().map(|r| r.iter().skip(page * 16).take(16).copied().collect()).collect());
            false
        }
        ManualAction::PastePage => {
            let Some(clip) = app.sp_page_clip.clone() else { return false };
            for (r, c) in sp.d.manual.iter_mut().zip(clip.iter()) {
                for (k, b) in c.iter().enumerate() {
                    if let Some(s) = r.get_mut(page * 16 + k) {
                        *s = *b;
                    }
                }
            }
            true
        }
        ManualAction::CopyPattern => {
            app.sp_pattern_clip = Some((sp.d.manual.clone(), sp.d.manual_len));
            false
        }
        ManualAction::PastePattern => {
            let Some((m, len)) = app.sp_pattern_clip.clone() else { return false };
            sp.d.manual_len = len;
            if m.len() == sp.d.manual.len() {
                sp.d.manual = m;
            } else {
                // Da un altro tipo di musicista: si incolla la prima riga nel ritmo.
                let row = m.iter().find(|r| r.iter().any(|b| *b)).cloned().unwrap_or_default();
                for r in sp.d.manual.iter_mut() {
                    *r = row.clone();
                }
            }
            fit_manual(sp);
            true
        }
        ManualAction::Reset => {
            sp.d.manual.clear();
            sp.d.manual_len = 16;
            sp.d.manual_page = 0;
            sp.d.manual_muted.clear();
            fit_manual(sp);
            sp.d.manual.clear();
            true
        }
    }
}

/// Vista Manuale: Lunghezza, panoramica delle pagine, righe di step con il pulsante del pezzo,
/// menu Azione.
pub fn manual_view(app: &mut SonoraApp, ui: &mut Ui, o: Pos2, sp: &mut SessionPlayerParams) -> bool {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + vec2(x, y), vec2(w, h));
    let p = ui.painter().clone();
    let mut changed = false;
    let was_empty = sp.d.manual.iter().all(|r| r.iter().all(|b| !*b));
    fit_manual(sp);
    let len = sp.d.manual_len.clamp(1, 64) as usize;
    let pages = len.div_ceil(16).max(1);
    // Lunghezza: battute o step.
    p.text(o + vec2(424.0, 250.0), Align2::LEFT_CENTER, tx("Lunghezza:", "Length:"), FontId::proportional(13.0), col::LABEL);
    let nb = len / 16;
    let ltxt = if len == 16 { tx("1 battuta", "1 Bar").to_string() } else if len % 16 == 0 { engine::tf!("{nb} battute", "{nb} Bars") } else { engine::tf!("{len} step", "{len} Steps") };
    let lresp = crate::editorparity::chrome::popup_button(ui, at(500.0, 239.0, 120.0, 23.0), &ltxt, "sp_mlen");
    egui::Popup::menu(&lresp).show(|ui| {
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        for b in 1..=4u16 {
            let l = if b == 1 { tx("1 battuta", "1 Bar").to_string() } else { engine::tf!("{b} battute", "{b} Bars") };
            if crate::theme::sel_label(ui, len as u16 == b * 16, l).clicked() {
                sp.d.manual_len = b * 16;
                changed = true;
                ui.close();
            }
        }
        ui.separator();
        ui.menu_button(tx("Step", "Steps"), |ui| {
            for s in 1..=32u16 {
                if crate::theme::sel_label(ui, len as u16 == s, s.to_string()).clicked() {
                    sp.d.manual_len = s;
                    changed = true;
                    ui.close();
                }
            }
        });
    });
    if changed {
        fit_manual(sp);
    }
    // Menu Azione (in alto a destra).
    let ar = more_button(ui, o + vec2(1106.0, 250.0), "sp_maction");
    let mut action = None;
    egui::Popup::menu(&ar).show(|ui| {
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        if ui.button(tx("Copia pagina", "Copy Page")).clicked() {
            action = Some(ManualAction::CopyPage);
            ui.close();
        }
        if ui.add_enabled(app.sp_page_clip.is_some(), egui::Button::new(tx("Incolla pagina", "Paste Page"))).clicked() {
            action = Some(ManualAction::PastePage);
            ui.close();
        }
        ui.separator();
        if ui.button(tx("Copia motivo", "Copy Pattern")).clicked() {
            action = Some(ManualAction::CopyPattern);
            ui.close();
        }
        if ui.add_enabled(app.sp_pattern_clip.is_some(), egui::Button::new(tx("Incolla motivo", "Paste Pattern"))).clicked() {
            action = Some(ManualAction::PastePattern);
            ui.close();
        }
        ui.separator();
        if ui.button(tx("Reimposta", "Reset")).clicked() {
            action = Some(ManualAction::Reset);
            ui.close();
        }
    });
    if let Some(a) = action {
        changed |= manual_action(app, sp, a);
        fit_manual(sp);
    }
    // Panoramica delle pagine (sopra la prima riga) quando il motivo supera i 16 step.
    let rows = manual_rows(sp);
    let n = rows.len();
    let row_h = if n > 1 { 30.0 } else { 40.0 };
    let top = if n > 1 { 268.0 } else { 312.0 };
    if pages > 1 {
        for pg in 0..pages {
            let r = at(660.0 + pg as f32 * 96.0, 241.0, 88.0, 20.0);
            let sel = pg == sp.d.manual_page as usize;
            p.rect_filled(r, CornerRadius::same(4), if sel { Color32::from_rgb(0x5a, 0x52, 0x2c) } else { Color32::from_rgb(0x30, 0x30, 0x30) });
            for (ri, row) in sp.d.manual.iter().enumerate() {
                for k in 0..16 {
                    let s = pg * 16 + k;
                    if s < len && row[s] {
                        p.rect_filled(Rect::from_min_size(pos2(r.left() + 4.0 + k as f32 * 5.0, r.top() + 3.0 + ri as f32 * 14.0 / n as f32), vec2(4.0, (14.0 / n as f32 - 1.0).max(1.0))), 0.0, col::GOLD);
                    }
                }
            }
            if ui.interact(r, Id::unique(("sp_mpage", pg)), Sense::click()).on_hover_text({
                let n = pg + 1;
                engine::tf!("Pagina {n}", "Page {n}")
            }).clicked() {
                // La pagina mostrata è salvata nella regione (serve a Copia/Incolla pagina).
                sp.d.manual_page = pg as u8;
                changed = true;
            }
        }
    }
    let page = sp.d.manual_page as usize;
    let cell_w = 36.0;
    let x0 = 490.0;
    for (ri, name) in rows.iter().enumerate() {
        let y = top + ri as f32 * row_h;
        // Pulsante del pezzo: acceso o silenziato (oscurato).
        let br = at(420.0, y, 62.0, row_h - 6.0);
        let muted = sp.d.manual_muted[ri];
        p.rect_filled(br, CornerRadius::same(5), col::BAR);
        p.text(br.center(), Align2::CENTER_CENTER, *name, FontId::proportional(11.5), if muted { Color32::from_gray(0x70) } else { col::GOLD });
        if ui.interact(br, Id::unique(("sp_mrow", ri)), Sense::click()).on_hover_text(tx("Attiva/disattiva il pezzo", "Mute/Unmute Kit Piece")).clicked() && sp.kind == K::Drummer {
            sp.d.manual_muted[ri] = !muted;
            changed = true;
        }
        for k in 0..16usize {
            let s = page * 16 + k;
            let r = at(x0 + k as f32 * cell_w + (k / 4) as f32 * 4.0, y, cell_w - 4.0, row_h - 6.0);
            if s >= len {
                p.rect_filled(r, CornerRadius::same(4), Color32::from_rgb(0x1c, 0x1c, 0x1c));
                continue;
            }
            let on = sp.d.manual[ri][s];
            let bg = if on {
                if muted { col::GOLD_DIM } else { col::GOLD }
            } else if k % 4 == 0 {
                Color32::from_rgb(0x40, 0x40, 0x40)
            } else {
                Color32::from_rgb(0x34, 0x34, 0x34)
            };
            p.rect_filled(r, CornerRadius::same(4), bg);
            if ui.interact(r, Id::unique(("sp_mstep", ri, s)), Sense::click()).clicked() {
                sp.d.manual[ri][s] = !on;
                changed = true;
            }
        }
    }
    if was_empty && !changed {
        p.text(o + vec2(765.0, 428.0), Align2::CENTER_CENTER, tx("Fai clic su uno step per attivare il motivo manuale", "Click a step to activate the manual pattern"), FontId::proportional(11.5), Color32::from_gray(0x80));
    }
    let _ = &mut changed;
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_sp(kind: K, style: &str) -> (SonoraApp, SessionPlayerParams) {
        let app = crate::menumodel::parity::base_app();
        let mut sp = SessionPlayerParams { kind, style: style.into(), ..Default::default() };
        sp.pieces = crate::sessionplayer::default_pieces(&sp);
        crate::sessionplayer::apply_group(&mut sp);
        (app, sp)
    }

    /// Schede: LFO per gli stili Synth tranne Pad semplice, Slide per i Synth Bass, Inviluppo per
    /// il Pad modulato; con tre schede le larghezze sono quelle dell'AX.
    #[test]
    fn schede_per_stile() {
        let ids = |k: K, s: &str| tabs_for(&app_sp(k, s).1).iter().map(|t| t.0).collect::<Vec<_>>();
        assert_eq!(ids(K::Drummer, "Pop Rock"), vec![0, 1, 2]);
        assert_eq!(ids(K::BassPlayer, "Pop Rock"), vec![0, 1, 2]);
        assert_eq!(ids(K::BassPlayer, "808 Bass"), vec![0, 1, 3, 4, 2]);
        assert_eq!(ids(K::KeyboardPlayer, "Modulated Pad"), vec![0, 1, 3, 5, 2]);
        assert_eq!(ids(K::KeyboardPlayer, "Simple Pad"), vec![0, 1, 2]);
        assert_eq!(ids(K::KeyboardPlayer, "Rhythmic Chords"), vec![0, 1, 3, 2]);
    }

    /// Manuale: Lunghezza oltre 16 step = pagine; Copia/Incolla pagina, Copia/Incolla motivo fra
    /// regioni, Reimposta (manuale pp. 430–431).
    #[test]
    fn manuale_lunghezza_pagine_e_azioni() {
        let (mut app, mut sp) = app_sp(K::Drummer, "Pop Rock");
        sp.d.manual_len = 32;
        fit_manual(&mut sp);
        assert_eq!(sp.d.manual.len(), 5);
        assert!(sp.d.manual.iter().all(|r| r.len() == 32));
        sp.d.manual[4][0] = true;
        sp.d.manual[3][4] = true;
        manual_action(&mut app, &mut sp, ManualAction::CopyPage);
        sp.d.manual_page = 1;
        assert!(manual_action(&mut app, &mut sp, ManualAction::PastePage));
        assert!(sp.d.manual[4][16] && sp.d.manual[3][20]);
        manual_action(&mut app, &mut sp, ManualAction::CopyPattern);
        let (_, mut other) = app_sp(K::Drummer, "Hard Rock");
        assert!(manual_action(&mut app, &mut other, ManualAction::PastePattern));
        assert_eq!(other.d.manual_len, 32);
        assert!(other.d.manual[4][16]);
        // Nel motore il motivo di 32 step si ripete ogni 2 battute.
        let tpb = engine::PPQ * 4;
        let notes = crate::spgen::generate_notes(&other, 1, tpb * 4, tpb, &[], 0);
        let kicks: Vec<u64> = notes.iter().filter(|n| n.pitch == 36).map(|n| (n.start + tpb / 32) / (tpb / 16)).collect();
        assert!(kicks.len() >= 3, "{kicks:?}");
        assert!(manual_action(&mut app, &mut other, ManualAction::Reset));
        assert!(other.d.manual.iter().all(|r| r.iter().all(|b| !*b)));
        assert_eq!(other.d.manual_len, 16);
        // Lunghezza in step più corta di una battuta: il motivo riparte prima.
        sp.d.manual = vec![];
        sp.d.manual_len = 6;
        fit_manual(&mut sp);
        sp.d.manual[4][0] = true;
        let notes = crate::spgen::generate_notes(&sp, 1, tpb, tpb, &[], 0);
        let k: Vec<u64> = notes.iter().filter(|n| n.pitch == 36).map(|n| (n.start + tpb / 32) / (tpb / 16)).collect();
        assert!(k.contains(&6) && k.contains(&12), "{k:?}");
    }

    /// Bass e Keyboard: un motivo incollato dal Drummer va nella riga del ritmo.
    #[test]
    fn manuale_incolla_da_drummer_a_basso() {
        let (mut app, mut d) = app_sp(K::Drummer, "Pop Rock");
        fit_manual(&mut d);
        d.d.manual[4][3] = true;
        manual_action(&mut app, &mut d, ManualAction::CopyPattern);
        let (_, mut b) = app_sp(K::BassPlayer, "Pop Rock");
        fit_manual(&mut b);
        manual_action(&mut app, &mut b, ManualAction::PastePattern);
        assert_eq!(b.d.manual.len(), 1);
        assert!(b.d.manual[0][3]);
    }

    /// Voicing della mano destra: le voci Synth compaiono solo per gli stili Synth.
    #[test]
    fn voicing_mano_destra_synth() {
        assert_eq!(rh_voicing_opts(false).len(), 8);
        assert_eq!(rh_voicing_opts(true).len(), 18);
        let (_, sp) = app_sp(K::KeyboardPlayer, "Rhythmic Chords");
        assert_eq!(lh_voicing_opts(&sp).len(), 5);
        assert_eq!(lh_style_opts(&sp).len(), 7);
    }
}
