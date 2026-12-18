//! Kit di widget per i pannelli dei plug-in interni: manopola con scala, pulsanti
//! illuminati, interruttori, cursori a tacche, schede, campi valore, misuratori, tastiera.
//! Tutto è disegnato con il painter di egui (nessuna immagine, nessun font esterno).
//!
//! Convenzioni: i widget ricevono il rettangolo già in coordinate schermo; i valori
//! continui sono normalizzati 0–1. Doppio clic o Alt+clic riportano al valore di default.

/// Scala dei pannelli: 1 px degli screenshot dell'audit = 1,41 pt di Sonora (SCALA.md).
pub const UI_SCALE: f32 = 1.41;

pub mod arp;
pub mod chaneq;
pub mod chromaverb;
pub mod tapedelay;
pub mod comp;
pub mod controls;
pub mod theme;

use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, FontId, Id, Painter, Pos2, Rect, Response, Sense, Stroke, Ui};
use std::f32::consts::PI;

/// Sistema di coordinate di progetto: origine e scala del pannello.
#[derive(Clone, Copy)]
pub struct Cx {
    pub o: Pos2,
    pub s: f32,
}

impl Cx {
    pub fn r(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.p(x, y), vec2(w * self.s, h * self.s))
    }
    pub fn p(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.o.x + x * self.s, self.o.y + y * self.s)
    }
    pub fn font(&self, size: f32) -> FontId {
        FontId::proportional(size * self.s)
    }
    pub fn text(&self, p: &Painter, x: f32, y: f32, a: Align2, t: &str, size: f32, c: Color32) {
        p.text(self.p(x, y), a, t, self.font(size), c);
    }
}

/// Il gesto «torna al default»: doppio clic oppure Alt+clic.
pub fn wants_default(ui: &Ui, r: &Response) -> bool {
    r.double_clicked() || (r.clicked() && ui.input(|i| i.modifiers.alt))
}

/// Punti di un arco (angoli in radianti, 0 = destra, senso orario sullo schermo).
pub fn arc(c: Pos2, r: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let n = (((a1 - a0).abs() / 0.12).ceil() as usize).max(2);
    (0..=n).map(|i| {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        pos2(c.x + r * a.cos(), c.y + r * a.sin())
    }).collect()
}

/// Angoli di inizio e fine corsa di una manopola (270°, apertura in basso).
pub const KNOB_A0: f32 = 0.75 * PI;
pub const KNOB_A1: f32 = 2.25 * PI;

/// Aggiorna un valore normalizzato con il trascinamento verticale (Maiusc = fine).
pub fn drag_norm(ui: &Ui, r: &Response, v: &mut f32, def: f32) -> bool {
    if wants_default(ui, r) {
        let ch = (*v - def).abs() > 1e-6;
        *v = def;
        return ch;
    }
    if r.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let d = -r.drag_delta().y / if fine { 900.0 } else { 160.0 };
        if d != 0.0 {
            *v = (*v + d).clamp(0.0, 1.0);
            return true;
        }
    }
    false
}

/// Manopola con scala a tacche, arco illuminato e indicatore.
/// `bipolar`: l'arco parte dal centro (valori ±).
pub fn knob(ui: &mut Ui, id: Id, rect: Rect, v: &mut f32, def: f32, bipolar: bool) -> Response {
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    drag_norm(ui, &resp, v, def);
    let p = ui.painter_at(rect.expand(2.0));
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    // Anello della scala.
    p.circle_filled(c, r, theme::KNOB_RING);
    p.circle_stroke(c, r, Stroke::new(r * 0.04, theme::FIELD_EDGE));
    let n = 24;
    for i in 0..=n {
        let a = KNOB_A0 + (KNOB_A1 - KNOB_A0) * i as f32 / n as f32;
        let (s, co) = a.sin_cos();
        let long = i % 4 == 0;
        let r0 = r * if long { 0.74 } else { 0.80 };
        p.line_segment([pos2(c.x + r0 * co, c.y + r0 * s), pos2(c.x + r * 0.95 * co, c.y + r * 0.95 * s)], Stroke::new(r * 0.035, theme::INK_DIM));
    }
    // Arco acceso.
    let av = KNOB_A0 + (KNOB_A1 - KNOB_A0) * v.clamp(0.0, 1.0);
    let a_from = if bipolar { (KNOB_A0 + KNOB_A1) * 0.5 } else { KNOB_A0 };
    if (av - a_from).abs() > 0.01 {
        p.add(egui::Shape::line(arc(c, r * 0.86, a_from, av), Stroke::new(r * 0.17, theme::KNOB_ARC)));
    }
    // Corpo scuro e calotta metallica.
    p.circle_filled(c, r * 0.72, theme::KNOB_DARK);
    p.circle_filled(c, r * 0.58, theme::KNOB_CAP);
    p.circle_filled(c - vec2(0.0, r * 0.08), r * 0.46, theme::KNOB_CAP_HI);
    p.circle_filled(c + vec2(0.0, r * 0.05), r * 0.40, theme::KNOB_CAP);
    let (s, co) = av.sin_cos();
    p.line_segment([pos2(c.x + r * 0.30 * co, c.y + r * 0.30 * s), pos2(c.x + r * 0.70 * co, c.y + r * 0.70 * s)], Stroke::new(r * 0.09, Color32::WHITE));
    resp
}

/// Base di un pulsante a icona: chiaro da spento, arancio da acceso. L'icona la disegna il chiamante.
pub fn lit_button(ui: &mut Ui, id: Id, rect: Rect, on: bool) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    let p = ui.painter();
    let cr = rect.height() * 0.06;
    p.rect_filled(rect, cr, theme::BEZEL);
    let inner = rect.shrink(rect.height() * 0.045);
    let down = resp.is_pointer_button_down_on();
    let (top, bot) = if on { (theme::AMBER_HI, theme::AMBER) } else if down { (theme::KEY_SHADE, theme::KEY_SHADE) } else { (theme::KEY_WHITE, theme::KEY_SHADE) };
    p.rect_filled(inner, cr, bot);
    p.rect_filled(Rect::from_min_max(inner.min, pos2(inner.max.x, inner.min.y + inner.height() * 0.82)), cr, top);
    resp
}

/// Colore dell'icona di un `lit_button`.
pub fn icon_color(on: bool) -> Color32 {
    if on { theme::ICON_ON } else { theme::ICON }
}

/// Pulsante grigio con cornice scura e testo (es. Latch): acceso diventa arancio.
pub fn push_button(ui: &mut Ui, id: Id, rect: Rect, label: &str, on: bool, font: FontId) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    let p = ui.painter();
    let cr = rect.height() * 0.1;
    p.rect_filled(rect, cr, theme::BEZEL);
    let inner = rect.shrink(rect.height() * 0.07);
    let down = resp.is_pointer_button_down_on();
    let fill = if on { theme::AMBER } else if down { theme::KEY_SHADE } else { theme::BTN_GRAY };
    p.rect_filled(inner, cr, fill);
    let lines: Vec<&str> = label.split('\n').collect();
    let lh = font.size * 0.95;
    let y0 = inner.center().y - lh * (lines.len() as f32 - 1.0) * 0.5;
    for (i, l) in lines.iter().enumerate() {
        p.text(pos2(inner.center().x, y0 + lh * i as f32), Align2::CENTER_CENTER, *l, font.clone(), if on { theme::ICON_ON } else { theme::INK });
    }
    resp
}

/// Freccia piena con asta (per le icone di direzione).
pub fn arrow(p: &Painter, from: Pos2, to: Pos2, w: f32, c: Color32) {
    let d = to - from;
    let len = d.length().max(0.001);
    let u = d / len;
    let n = vec2(-u.y, u.x);
    let head = (w * 2.6).min(len * 0.6);
    let neck = to - u * head;
    p.line_segment([from, neck], Stroke::new(w, c));
    p.add(egui::Shape::convex_polygon(vec![to, neck + n * head * 0.62, neck - n * head * 0.62], c, Stroke::NONE));
}

/// Cursore verticale a tacche (posizioni 1..=n dal basso). Restituisce true se cambia.
pub fn notch_slider(ui: &mut Ui, id: Id, rect: Rect, v: &mut u8, n: u8, def: u8) -> bool {
    let resp = ui.interact(rect.expand2(vec2(rect.width() * 0.6, 0.0)), id, Sense::click_and_drag());
    let old = *v;
    let hr = rect.width() * 0.5;
    let y_of = |k: u8| rect.max.y - hr - (rect.height() - 2.0 * hr) * (k.saturating_sub(1)) as f32 / (n - 1).max(1) as f32;
    if wants_default(ui, &resp) {
        *v = def;
    } else if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((rect.max.y - hr - pos.y) / (rect.height() - 2.0 * hr)).clamp(0.0, 1.0);
            *v = 1 + (t * (n - 1) as f32).round() as u8;
        }
    }
    let p = ui.painter();
    p.rect_filled(rect, hr, theme::SLOT);
    p.rect_stroke(rect, hr, Stroke::new(rect.width() * 0.06, theme::FIELD_EDGE), egui::StrokeKind::Outside);
    let c = pos2(rect.center().x, y_of((*v).clamp(1, n)));
    p.circle_filled(c, hr * 0.92, theme::KNOB_CAP);
    p.circle_filled(c - vec2(0.0, hr * 0.15), hr * 0.62, theme::KNOB_CAP_HI);
    p.circle_stroke(c, hr * 0.92, Stroke::new(hr * 0.12, theme::INK_DIM));
    *v != old
}

/// Stile di un campo valore.
#[derive(Clone, Copy, PartialEq)]
pub enum FieldStyle {
    /// Su pannello chiaro: fondo grigio, testo scuro.
    Light,
    /// Su display scuro: fondo bruno, testo arancio.
    Dark,
    /// Su fascia grigio-azzurra.
    Slate,
}

/// Campo valore a pillola (apre menu o si trascina: lo decide il chiamante).
pub fn field(ui: &mut Ui, id: Id, rect: Rect, text: &str, style: FieldStyle, font: FontId, sense: Sense) -> Response {
    let resp = ui.interact(rect, id, sense);
    let p = ui.painter();
    let cr = rect.height() * 0.5;
    let (bg, edge, fg) = match style {
        FieldStyle::Light => (theme::FIELD, theme::FIELD_EDGE, theme::INK),
        FieldStyle::Dark => (theme::DISPLAY_FIELD, theme::DISPLAY_EDGE, theme::AMBER),
        FieldStyle::Slate => (theme::SLATE_LINE, theme::SLATE_DARK, theme::INK),
    };
    p.rect_filled(rect, cr, bg);
    p.rect_stroke(rect, cr, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    resp
}

/// Barra di schede: quella attiva è più scura con il testo arancio.
pub fn tabs(ui: &mut Ui, id: Id, rect: Rect, labels: &[&str], cur: &mut usize, font: FontId) -> bool {
    let w = rect.width() / labels.len() as f32;
    let mut changed = false;
    for (i, l) in labels.iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.min.x + w * i as f32, rect.min.y), vec2(w, rect.height()));
        let resp = ui.interact(r, id.with(i), Sense::click());
        if resp.clicked() && *cur != i {
            *cur = i;
            changed = true;
        }
        let on = *cur == i;
        let p = ui.painter();
        p.rect_filled(r, 2.0, if on { theme::SLATE_DARK } else { theme::SLATE });
        if i > 0 {
            p.line_segment([r.left_top(), r.left_bottom()], Stroke::new(1.0, theme::SLATE_LINE));
        }
        p.text(r.center(), Align2::CENTER_CENTER, *l, font.clone(), if on { theme::AMBER } else { theme::SLATE_TEXT });
    }
    changed
}

/// Simbolo di accensione (cerchio aperto con trattino).
pub fn power_glyph(p: &Painter, c: Pos2, r: f32, col: Color32) {
    p.add(egui::Shape::line(arc(c, r, -0.5 * PI + 0.6, 1.5 * PI - 0.6), Stroke::new(r * 0.28, col)));
    p.line_segment([pos2(c.x, c.y - r * 1.15), pos2(c.x, c.y - r * 0.1)], Stroke::new(r * 0.28, col));
}

/// Interruttore con simbolo di accensione su display scuro.
pub fn power_button(ui: &mut Ui, id: Id, rect: Rect, on: bool) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, rect.height() * 0.12, theme::DISPLAY_FIELD);
    if on {
        p.rect_stroke(rect, rect.height() * 0.12, Stroke::new(1.5, theme::AMBER), egui::StrokeKind::Inside);
    }
    power_glyph(p, rect.center() + vec2(0.0, rect.height() * 0.04), rect.height() * 0.24, theme::AMBER);
    resp
}

/// LED rotondo.
pub fn led(p: &Painter, c: Pos2, r: f32, on: bool) {
    p.circle_filled(c, r, theme::BEZEL);
    p.circle_filled(c, r * 0.68, if on { theme::AMBER_HI } else { theme::AMBER_DIM });
}

/// Il tasto MIDI `note` è nero?
pub fn is_black(note: u8) -> bool {
    matches!(note % 12, 1 | 3 | 6 | 8 | 10)
}

/// Tastiera da `lo` a `hi` (estremi su tasti bianchi). `color` dà il colore di ogni tasto
/// bianco. Restituisce, per ogni nota, il rettangolo del tasto.
pub fn keyboard(p: &Painter, rect: Rect, lo: u8, hi: u8, color: impl Fn(u8) -> Color32) -> Vec<(u8, Rect)> {
    let whites = (lo..=hi).filter(|n| !is_black(*n)).count().max(1);
    let ww = rect.width() / whites as f32;
    let mut out = Vec::with_capacity((hi - lo + 1) as usize);
    let mut x = rect.min.x;
    for n in lo..=hi {
        if is_black(n) {
            continue;
        }
        let r = Rect::from_min_size(pos2(x, rect.min.y), vec2(ww, rect.height()));
        p.rect_filled(r.shrink2(vec2(ww * 0.06, 0.0)), 0.0, color(n));
        out.push((n, r));
        x += ww;
    }
    let mut x = rect.min.x;
    for n in lo..=hi {
        if is_black(n) {
            let r = Rect::from_min_size(pos2(x - ww * 0.3, rect.min.y), vec2(ww * 0.6, rect.height() * 0.6));
            p.rect_filled(r, 0.0, theme::DISPLAY);
            out.push((n, r));
        } else {
            x += ww;
        }
    }
    out
}

/// Misuratore verticale a barra (0–1) con soglie di colore.
pub fn meter_v(p: &Painter, rect: Rect, v: f32) {
    p.rect_filled(rect, 1.0, theme::METER_BG);
    let v = v.clamp(0.0, 1.0);
    let seg = |a: f32, b: f32, c: Color32| {
        let top = v.min(b);
        if top > a {
            p.rect_filled(Rect::from_min_max(pos2(rect.min.x + 1.0, rect.max.y - rect.height() * top), pos2(rect.max.x - 1.0, rect.max.y - rect.height() * a)), 0.0, c);
        }
    };
    seg(0.0, 0.7, theme::METER_GREEN);
    seg(0.7, 0.9, theme::METER_YELLOW);
    seg(0.9, 1.0, theme::METER_RED);
}

/// Barra del nome del plug-in in fondo alla finestra, con la freccia dei parametri estesi.
/// Restituisce true al clic sulla freccia.
pub fn name_bar(ui: &mut Ui, id: Id, rect: Rect, name: &str, open: bool, font: FontId) -> bool {
    name_bar_col(ui, id, rect, name, open, font, theme::NAMEBAR, theme::NAME_TEXT)
}

/// Barra del nome con il colore di fondo del plug-in (Channel EQ: #262626 dal PNG).
#[allow(clippy::too_many_arguments)]
pub fn name_bar_col(ui: &mut Ui, id: Id, rect: Rect, name: &str, open: bool, font: FontId, bg: Color32, fg: Color32) -> bool {
    let p = ui.painter();
    p.rect_filled(rect, 0.0, bg);
    p.text(rect.center(), Align2::CENTER_CENTER, name, font, fg);
    let h = rect.height();
    let ar = Rect::from_min_size(rect.min, vec2(h * 1.3, h));
    let c = ar.center();
    let k = h * 0.16;
    let pts = if open { vec![c + vec2(-k, -k * 0.5), c + vec2(0.0, k * 0.6), c + vec2(k, -k * 0.5)] } else { vec![c + vec2(-k * 0.5, -k), c + vec2(k * 0.6, 0.0), c + vec2(-k * 0.5, k)] };
    p.add(egui::Shape::line(pts, Stroke::new(1.2, Color32::from_gray(150))));
    ui.interact(ar, id, Sense::click()).clicked()
}

/// Manopola a scatti: `idx` in 0..n. Il valore continuo resta in memoria durante il trascinamento.
pub fn knob_stepped(ui: &mut Ui, id: Id, rect: Rect, idx: &mut usize, n: usize, def: usize) -> Response {
    let span = (n.max(2) - 1) as f32;
    let mid = id.with("f");
    let dragging = ui.ctx().is_being_dragged(id);
    let mut f = if dragging { ui.data(|d| d.get_temp::<f32>(mid)).unwrap_or(*idx as f32 / span) } else { *idx as f32 / span };
    let resp = knob(ui, id, rect, &mut f, def as f32 / span, false);
    let new = (f * span).round() as usize;
    if resp.dragged() {
        ui.data_mut(|d| d.insert_temp(mid, f));
    }
    if new != *idx && (resp.dragged() || wants_default(ui, &resp)) {
        *idx = new.min(n - 1);
    }
    resp
}

/// Prova a schermo: con `SONORA_OPEN_ARP=1` (o `=scheda`) inserisce un Arpeggiator nella prima
/// traccia con strumento e ne apre la finestra, una sola volta all'avvio.
pub fn debug_open(app: &mut crate::app::SonoraApp) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static DONE: AtomicBool = AtomicBool::new(false);
    // Prova a schermo del Channel EQ: SONORA_OPEN_EQ=1 lo aggiunge alla prima traccia e apre la finestra.
    if std::env::var("SONORA_OPEN_EQ").is_ok() {
        if DONE.swap(true, Ordering::Relaxed) {
            return;
        }
        let Some(t) = app.project.tracks.first_mut() else { return };
        let k = engine::audiofx::K_CHANNEL_EQ;
        let slot = t.sfx.iter().position(|f| f.kind() == k).unwrap_or_else(|| {
            t.sfx.push(engine::audiofx::AudioFx::default_of(k));
            t.sfx.len() - 1
        });
        let tid = t.id;
        crate::pluginwin::open(app, crate::pluginwin::PluginWin::Fx(tid, slot as u8));
        return;
    }
    // Prova a schermo di ChromaVerb / Tape Delay: SONORA_OPEN_FX=<tipo> (28 ChromaVerb, 23 Tape Delay).
    if let Some(k) = std::env::var("SONORA_OPEN_FX").ok().and_then(|v| v.parse::<u8>().ok()) {
        if DONE.swap(true, Ordering::Relaxed) {
            return;
        }
        // Prima traccia audio (come «Audio 1» nei PNG di Logic), altrimenti la prima.
        let i = app.project.tracks.iter().position(|t| matches!(t.instrument, engine::Instrument::Audio(_))).unwrap_or(0);
        let Some(t) = app.project.tracks.get_mut(i) else { return };
        let slot = t.sfx.iter().position(|f| f.kind() == k).unwrap_or_else(|| {
            t.sfx.push(engine::audiofx::AudioFx::default_of(k));
            t.sfx.len() - 1
        });
        let tid = t.id;
        crate::pluginwin::open(app, crate::pluginwin::PluginWin::Fx(tid, slot as u8));
        return;
    }
    if let Ok(_) = std::env::var("SONORA_OPEN_COMP") {
        if DONE.swap(true, Ordering::Relaxed) {
            return;
        }
        // Prova a schermo del Compressor: lo aggiunge alla prima traccia e apre la finestra.
        let Some(t) = app.project.tracks.first_mut() else { return };
        let k = engine::audiofx::K_COMPRESSOR;
        let slot = t.sfx.iter().position(|f| f.kind() == k).unwrap_or_else(|| {
            t.sfx.push(engine::audiofx::AudioFx::default_of(k));
            t.sfx.len() - 1
        });
        let tid = t.id;
        crate::pluginwin::open(app, crate::pluginwin::PluginWin::Fx(tid, slot as u8));
        return;
    }
    let Ok(v) = std::env::var("SONORA_OPEN_ARP") else { return };
    if DONE.swap(true, Ordering::Relaxed) {
        return;
    }
    let Some(t) = app.project.tracks.iter_mut().find(|t| !t.is_audio() && !t.is_aux_channel()) else { return };
    if !t.midi_fx.iter().any(|f| matches!(f, engine::mix::MidiFx::Arpeggiator(_))) {
        t.midi_fx.insert(0, engine::mix::MidiFx::Arpeggiator(Default::default()));
    }
    let k = t.midi_fx.iter().position(|f| matches!(f, engine::mix::MidiFx::Arpeggiator(_))).unwrap_or(0);
    app.midi_fx_window = Some((t.id, k));
    if let Ok(n) = v.parse::<usize>() {
        arp::debug_tab(n);
    }
}
