//! Channel EQ: Editor disegnato sui PNG dell'audit (`screenshot/editor/ChannelEQ/`, finestra
//! 1028 × 535 pt, contenuto da y 90). Le coordinate di questo file sono quelle del PNG in punti;
//! `Cx` sposta l'origine di −90 in verticale.
//!
//! Misure (analisi.json + PNG): icone delle bande 44 × 27 a x = 54 + 118·n, y 97; grafico
//! 38…941 in x, logaritmico 20 Hz–20 kHz (1 kHz a x 549, 300,5 pt per decade); scala destra EQ
//! ±15 dB (Linear 30 dB) con 0 dB a y 257,5 e 8,2 pt/dB; scala sinistra dell'analizzatore 0…60
//! da y 135 a 381; tre campi per banda 78 × 20 (frequenza y 393, guadagno/pendenza 414, Q 435);
//! fader Gain 978,125 32 × 265 con il campo a 956,414; pulsanti Analyzer/POST, Q-Couple, HQ in
//! basso a sinistra; barra del nome 498…535.
//!
//! Comportamento (manuale Effects pp. 113–118): trascinando una banda nel grafico cambiano
//! frequenza e guadagno (⌘ = solo un asse; ⌥⌘ = Q e frequenza), le linee verticali della banda
//! selezionata cambiano il Q, quella orizzontale il guadagno, la rotella il Q; clic sul fondo
//! deseleziona. Campi: trascinamento verticale (Maiusc fine), ⌥-clic = default, doppio clic =
//! si scrive il valore. Scale: trascinamento verticale = EQ Scale Shift (destra) o Analyzer Top
//! (sinistra, con l'analizzatore acceso); clic destro = menu del modo della scala / Analyzer
//! Range. Clic destro su grafico, Analyzer e Q-Couple: menu del manuale.

use super::Cx;
use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, FontId, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui};
use engine::audiofx::{self, AudioFx, K_CHANNEL_EQ};
use engine::chaneq::{BandKind, ChannelEq};
use engine::logicpar::{self, LParam};
use std::sync::atomic::{AtomicBool, Ordering};

/// Misure dell'Editor di Logic (punti, senza barra del titolo e intestazione: 90 pt).
pub const W: f32 = 1028.0;
pub const H: f32 = 445.0;
/// Altezza dei parametri estesi (triangolo in basso a sinistra).
pub const EXT_H: f32 = 34.0;
const Y0: f32 = 90.0;

/// Parametri estesi aperti (la finestra si allunga di `EXT_H`).
pub static EXTENDED: AtomicBool = AtomicBool::new(false);

/// Altezza attuale del contenuto.
pub fn height() -> f32 {
    H + if EXTENDED.load(Ordering::Relaxed) { EXT_H } else { 0.0 }
}

// Geometria del grafico.
pub const GX0: f32 = 38.0;
pub const GX1: f32 = 941.0;
pub const GY0: f32 = 125.0;
pub const GY1: f32 = 390.0;
const ZERO_Y: f32 = 257.5;
const SCALE_TOP: f32 = 135.0;
const SCALE_BOT: f32 = 381.0;

/// Nomi delle bande come nella vista Controlli (prefissi dei parametri).
pub const BANDS: [&str; 8] = ["Low Cut", "Low Shelf", "Peak 1", "Peak 2", "Peak 3", "Peak 4", "High Shelf", "High Cut"];

/// Colori delle bande (manuale: rosso, arancio, giallo, verde, acqua, blu, viola, rosa).
pub const BAND_COLORS: [Color32; 8] = [
    Color32::from_rgb(0xe0, 0x4a, 0x4a),
    Color32::from_rgb(0xec, 0x8a, 0x2c),
    Color32::from_rgb(0xe6, 0xc8, 0x2e),
    Color32::from_rgb(0x5c, 0xc0, 0x4a),
    Color32::from_rgb(0x3c, 0xc8, 0xc8),
    Color32::from_rgb(0x3e, 0x7c, 0xe6),
    Color32::from_rgb(0x9a, 0x5c, 0xe0),
    Color32::from_rgb(0xe0, 0x5c, 0xb8),
];

// Colori campionati sui PNG.
const BG_TOP: Color32 = Color32::from_rgb(0x0b, 0x11, 0x19);
const BG_MID: Color32 = Color32::from_rgb(0x1a, 0x2c, 0x40);
const BG_BOT: Color32 = Color32::from_rgb(0x08, 0x12, 0x1d);
const GRID: Color32 = Color32::from_rgb(0x1f, 0x32, 0x46);
const GRID_MINOR: Color32 = Color32::from_rgb(0x19, 0x2b, 0x3e);
const ZERO: Color32 = Color32::from_rgb(0x76, 0x81, 0x8e);
const FILL: Color32 = Color32::from_rgba_premultiplied(88, 124, 157, 226);
const SCALE_R: Color32 = Color32::from_rgb(0x5a, 0x6f, 0x87);
const SCALE_L: Color32 = Color32::from_rgb(0x77, 0x8f, 0xa9);
const FREQ_LBL: Color32 = Color32::from_rgb(0xd2, 0xd6, 0xdb);
const FIELD: Color32 = Color32::from_rgb(0x7d, 0x97, 0xb2);
const FIELD_UNIT: Color32 = Color32::from_rgb(0x7a, 0x94, 0xae);
const FIELD_OFF: Color32 = Color32::from_rgb(0x42, 0x54, 0x67);
const ICON_ON: Color32 = Color32::from_rgb(0x8f, 0xac, 0xcc);
const ICON_OFF: Color32 = Color32::from_rgb(0x4f, 0x62, 0x77);
const BTN_ON: Color32 = Color32::from_rgb(0x1d, 0x32, 0x4a);
const BTN_OFF: Color32 = Color32::from_rgb(0x12, 0x1f, 0x2d);
const BTN_TXT_ON: Color32 = Color32::from_rgb(0xb2, 0xd7, 0xff);
const BTN_TXT_OFF: Color32 = Color32::from_rgb(0x7d, 0x97, 0xb2);
const ANALYZER: Color32 = Color32::from_rgba_premultiplied(60, 66, 74, 90);
const ANALYZER_LINE: Color32 = Color32::from_rgb(0xa8, 0xb4, 0xc2);

/// Parametro di Logic per nome.
pub fn lp(name: &str) -> &'static LParam {
    logicpar::CHANNEL_EQ.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("parametro {name}"))
}

/// Parametro della banda `k` (`what`: "On/Off", "Frequency", "Gain", "Slope", "Q-Factor").
pub fn band_param(k: usize, what: &str) -> &'static LParam {
    let what = if what == "Gain" && (k == 0 || k == 7) { "Slope" } else { what };
    lp(&format!("{} {}", BANDS[k], what))
}

/// x (PNG) di una frequenza.
pub fn freq_x(hz: f32) -> f32 {
    549.0 + 300.5 * (hz.max(1.0) / 1000.0).log10()
}

/// Frequenza a una x (PNG).
pub fn x_freq(x: f32) -> f32 {
    1000.0 * 10f32.powf((x - 549.0) / 300.5)
}

/// Mezza ampiezza in dB della scala destra per il modo (Linear 12/30/60, Warped = ±30).
pub fn scale_half(mode: u8) -> f32 {
    match mode {
        0 => 6.0,
        2 | 3 => 30.0,
        _ => 15.0,
    }
}

/// Spostamento in dB dello zero della scala con EQ Scale Shift (un decimo della scala per passo).
pub fn shift_db(eq: &ChannelEq) -> f32 {
    eq.scale_shift * scale_half(eq.scale_mode) / 5.0
}

/// y (PNG) di un valore in dB sulla scala destra dell'EQ.
pub fn db_y(eq: &ChannelEq, db: f32) -> f32 {
    let half = scale_half(eq.scale_mode);
    let d = db - shift_db(eq);
    let u = if eq.scale_mode == 3 {
        // Warped: scala non lineare (più risoluzione vicino allo 0).
        let k = 4.0f32;
        (d / k).asinh() / (half / k).asinh()
    } else {
        d / half
    };
    ZERO_Y - u * (ZERO_Y - SCALE_TOP)
}

/// Valore in dB a una y (inverso di `db_y`).
pub fn y_db(eq: &ChannelEq, y: f32) -> f32 {
    let half = scale_half(eq.scale_mode);
    let u = (ZERO_Y - y) / (ZERO_Y - SCALE_TOP);
    let d = if eq.scale_mode == 3 {
        let k = 4.0f32;
        k * (u * (half / k).asinh()).sinh()
    } else {
        u * half
    };
    d + shift_db(eq)
}

/// Gamma dell'analizzatore in dB (Analyzer Range).
pub fn an_range(eq: &ChannelEq) -> f32 {
    if eq.an_range == 1 { 120.0 } else { 60.0 }
}

/// y (PNG) di un livello dell'analizzatore (Analyzer Top in alto, Analyzer Range sotto).
pub fn an_y(eq: &ChannelEq, db: f32) -> f32 {
    SCALE_TOP + (eq.an_top_db - db) / an_range(eq) * (SCALE_BOT - SCALE_TOP)
}

/// y (PNG) del pomello del Master Gain: lineare sul passo, 0 dB a 257,5, ±24 dB a 134/381.
pub fn master_y(db: f32) -> f32 {
    ZERO_Y - db.clamp(-24.0, 24.0) / 24.0 * (ZERO_Y - 134.0)
}

/// Punto di controllo della banda nel grafico (PNG).
pub fn band_point(eq: &ChannelEq, k: usize) -> Pos2 {
    let b = &eq.bands[k];
    let g = if matches!(b.kind, BandKind::LowCut | BandKind::HighCut) { 0.0 } else { b.gain };
    pos2(freq_x(b.freq), db_y(eq, g).clamp(SCALE_TOP, SCALE_BOT))
}

/// Linee verticali della banda selezionata: frequenze ai bordi della campana (f·2^(±BW/2)).
pub fn q_edges(f: f32, q: f32) -> (f32, f32) {
    // Larghezza di banda in ottave dal Q: BW = 2/ln2 · asinh(1/(2Q)).
    let bw = 2.0 / std::f32::consts::LN_2 * (1.0 / (2.0 * q.max(0.05))).asinh();
    (f * 2f32.powf(-bw / 2.0), f * 2f32.powf(bw / 2.0))
}

/// Banda sotto il puntatore (PNG): la più vicina al punto di controllo; la banda selezionata
/// vince dentro la sua zona (manuale: nessun'altra banda si seleziona nell'area attiva di quella
/// selezionata).
pub fn pick_band(eq: &ChannelEq, p: Pos2, selected: Option<usize>) -> Option<usize> {
    if let Some(s) = selected {
        let b = &eq.bands[s];
        let (lo, hi) = q_edges(b.freq, b.q);
        if p.x >= freq_x(lo) - 4.0 && p.x <= freq_x(hi) + 4.0 {
            return Some(s);
        }
    }
    (0..8).min_by(|&a, &b| {
        let da = band_point(eq, a).distance(p);
        let db = band_point(eq, b).distance(p);
        da.partial_cmp(&db).unwrap()
    })
}

fn eq_of(fx: &AudioFx) -> ChannelEq {
    match fx {
        AudioFx::ChannelEq { eq, .. } | AudioFx::LinearPhaseEq { eq, .. } => eq.clone(),
        _ => ChannelEq::default(),
    }
}

fn step(fx: &AudioFx, p: &LParam) -> u32 {
    logicpar::step(fx, p)
}

fn set(fx: &mut AudioFx, p: &LParam, s: u32) {
    logicpar::set_step(fx, p, s);
}

/// Imposta un valore del motore sul passo di Logic più vicino.
fn set_val(fx: &mut AudioFx, p: &LParam, v: f32) {
    set(fx, p, p.step_of(v));
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    crate::theme::mix(a, b, t)
}

/// Fondo: sfumatura verticale come nei PNG (più scuro in alto e in basso, più chiaro al centro
/// del grafico) e righe dei punti della trama.
fn background(pt: &Painter, cx: Cx) {
    let r = Rect::from_min_max(cx.p(0.0, 0.0), cx.p(W, 498.0 - Y0));
    let mut m = egui::Mesh::default();
    // Medie del PNG per fasce: 90–120 #0f1822, 125–170 #132131, 170–250 #192b3f, 270–370
    // #172a3d, 390–420 #0d1927, 430–460 #09131f.
    let stops = [(90.0, BG_TOP), (110.0, Color32::from_rgb(0x0f, 0x18, 0x22)), (140.0, Color32::from_rgb(0x14, 0x23, 0x34)), (215.0, BG_MID), (320.0, Color32::from_rgb(0x17, 0x2a, 0x3d)), (395.0, Color32::from_rgb(0x0c, 0x19, 0x27)), (445.0, BG_BOT), (498.0, Color32::from_rgb(0x07, 0x10, 0x1a))];
    for (i, (y, c)) in stops.iter().enumerate() {
        let yy = cx.p(0.0, y - Y0).y;
        m.colored_vertex(pos2(r.left(), yy), *c);
        m.colored_vertex(pos2(r.right(), yy), *c);
        if i > 0 {
            let b = (i as u32 - 1) * 2;
            m.add_triangle(b, b + 1, b + 2);
            m.add_triangle(b + 1, b + 2, b + 3);
        }
    }
    pt.add(m);
    // Bordi laterali più scuri (vignettatura).
    for (x0, x1) in [(0.0, 30.0), (W - 30.0, W)] {
        let left = x0 == 0.0;
        let mut m = egui::Mesh::default();
        let (a, b) = (cx.p(x0, 0.0), cx.p(x1, 498.0 - Y0));
        let dark = Color32::from_black_alpha(70);
        let clear = Color32::TRANSPARENT;
        let (cl, cr) = if left { (dark, clear) } else { (clear, dark) };
        m.colored_vertex(pos2(a.x, a.y), cl);
        m.colored_vertex(pos2(b.x, a.y), cr);
        m.colored_vertex(pos2(a.x, b.y), cl);
        m.colored_vertex(pos2(b.x, b.y), cr);
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 2, 3);
        pt.add(m);
    }
}

/// Icona di una banda (disegnata da zero): forma del filtro.
fn band_icon(pt: &Painter, cx: Cx, k: usize, col: Color32) {
    let x = 54.0 + 118.0 * k as f32;
    let (cy, w) = (110.5, 44.0);
    let st = Stroke::new(1.3 * cx.s, col);
    let p = |dx: f32, dy: f32| cx.p(x + dx, cy + dy - Y0);
    let pts: Vec<Pos2> = match k {
        0 => vec![p(8.0, 7.0), p(17.0, -2.0), p(22.0, -6.0), p(w - 8.0, -6.0)],
        1 => vec![p(8.0, -6.0), p(18.0, -6.0), p(24.0, 0.0), p(w - 8.0, 0.0)],
        6 => vec![p(8.0, 0.0), p(20.0, 0.0), p(26.0, -6.0), p(w - 8.0, -6.0)],
        7 => vec![p(8.0, -6.0), p(w - 22.0, -6.0), p(w - 17.0, -2.0), p(w - 8.0, 7.0)],
        _ => vec![p(8.0, 0.0), p(15.0, 0.0), p(22.0, -6.0), p(29.0, 0.0), p(w - 8.0, 0.0)],
    };
    pt.add(Shape::line(pts, st));
    if (2..6).contains(&k) {
        pt.add(Shape::line(vec![p(15.0, 0.0), p(22.0, 6.0), p(29.0, 0.0)], st));
    }
    if k == 1 || k == 6 {
        let (a, b) = if k == 1 { (p(18.0, -6.0), p(24.0, 6.0)) } else { (p(20.0, 6.0), p(26.0, -6.0)) };
        let _ = (a, b);
        let pts = if k == 1 { vec![p(18.0, 6.0), p(24.0, 0.0)] } else { vec![p(20.0, 0.0), p(26.0, 6.0)] };
        pt.add(Shape::line(pts, st));
    }
}

/// Curva di risposta (PNG) per una banda o per tutta l'EQ.
fn curve_points(cx: Cx, eq: &ChannelEq, only: Option<usize>, master: bool) -> Vec<Pos2> {
    let n = 300;
    (0..=n)
        .map(|i| {
            let x = GX0 + (GX1 - GX0) * i as f32 / n as f32;
            let f = x_freq(x);
            let db = match only {
                Some(k) => engine::chaneq::band_analog_db(&eq.eff_band(&eq.bands[k]), f),
                None => eq.analog_db(f, master),
            };
            cx.p(x, db_y(eq, db).clamp(SCALE_TOP - 10.0, SCALE_BOT + 10.0).clamp(GY0, GY1) - Y0)
        })
        .collect()
}

/// Area fra la curva e lo zero (strisce verticali, così funziona sopra e sotto lo zero).
fn fill_curve(pt: &Painter, cx: Cx, eq: &ChannelEq, pts: &[Pos2], col: Color32) {
    let z = cx.p(0.0, db_y(eq, 0.0).clamp(GY0, GY1) - Y0).y;
    let mut m = egui::Mesh::default();
    for (i, p) in pts.iter().enumerate() {
        m.colored_vertex(*p, col);
        m.colored_vertex(pos2(p.x, z), col);
        if i > 0 {
            let b = (i as u32 - 1) * 2;
            m.add_triangle(b, b + 1, b + 2);
            m.add_triangle(b + 1, b + 2, b + 3);
        }
    }
    pt.add(m);
}

/// Campo trascinabile di un parametro (frequenza, guadagno/pendenza, Q).
#[allow(clippy::too_many_arguments)]
fn field(ui: &mut Ui, pt: &Painter, cx: Cx, id: Id, fx: &mut AudioFx, p: &'static LParam, center: (f32, f32), on: bool) {
    let cur = step(fx, p);
    let text = p.text(cur);
    let (num, unit) = match text.rfind(' ') {
        Some(i) => (&text[..i], &text[i + 1..]),
        None => (text, ""),
    };
    let fsz = 12.5;
    let usz = 9.0;
    let nw = ui.fonts_mut(|f| f.layout_no_wrap(num.to_string(), cx.font(fsz), Color32::WHITE).size().x);
    let uw = if unit.is_empty() { 0.0 } else { ui.fonts_mut(|f| f.layout_no_wrap(unit.to_string(), cx.font(usz), Color32::WHITE).size().x) + 2.0 * cx.s };
    let c = cx.p(center.0, center.1 - Y0);
    let x0 = c.x - (nw + uw) / 2.0;
    let (cn, cu) = if on { (FIELD, FIELD_UNIT) } else { (FIELD_OFF, FIELD_OFF) };
    pt.text(pos2(x0, c.y), Align2::LEFT_CENTER, num, cx.font(fsz), cn);
    if !unit.is_empty() {
        pt.text(pos2(x0 + nw + 2.0 * cx.s, c.y + 0.5 * cx.s), Align2::LEFT_CENTER, unit, cx.font(usz), cu);
    }
    let rect = Rect::from_center_size(c, vec2(78.0 * cx.s, 20.0 * cx.s));
    let resp = ui.interact(rect, id, Sense::click_and_drag()).on_hover_text(format!("{}: {}", p.name, text));
    if let Some(s) = super::comp::drag_steps(ui, &resp, id, p, cur) {
        set(fx, p, s);
    }
    super::comp::value_entry(ui, &resp, id, p, fx, rect);
}

/// Pulsante dell'Editor (Analyzer, Q-Couple, HQ).
fn button(ui: &mut Ui, pt: &Painter, cx: Cx, id: Id, x0: f32, x1: f32, label: &str, on: bool) -> egui::Response {
    let r = Rect::from_min_max(cx.p(x0, 463.0 - Y0), cx.p(x1, 490.0 - Y0));
    pt.rect_filled(r, 3.0 * cx.s, if on { BTN_ON } else { BTN_OFF });
    pt.text(pos2(r.left() + 10.0 * cx.s, r.center().y), Align2::LEFT_CENTER, label, cx.font(13.5), if on { BTN_TXT_ON } else { BTN_TXT_OFF });
    ui.interact(r, id, Sense::click())
}

/// Spunta di menu per un parametro a opzioni.
fn menu_options(ui: &mut Ui, fx: &mut AudioFx, p: &'static LParam) {
    let cur = step(fx, p);
    for (k, t) in p.texts.iter().enumerate() {
        if ui.add(crate::theme::selb(ui, cur == k as u32, *t)).clicked() {
            set(fx, p, k as u32);
            ui.close();
        }
    }
}

fn check_item(ui: &mut Ui, fx: &mut AudioFx, p: &'static LParam, label: &str) {
    let on = step(fx, p) == 1;
    if ui.add(crate::theme::selb(ui, on, label)).clicked() {
        set(fx, p, (!on) as u32);
        ui.close();
    }
}

/// Stato del trascinamento nel grafico.
#[derive(Clone, Copy, PartialEq)]
enum Grab {
    /// Frequenza e guadagno (zona della banda o punto di controllo).
    Move,
    /// Solo Q (linee verticali della banda selezionata).
    Q,
    /// Solo guadagno (linea orizzontale).
    Gain,
    /// Guadagno e Q (incrocio delle linee).
    GainQ,
}

/// Disegna l'Editor e gestisce i controlli.
pub fn body(ui: &mut Ui, fx: &mut AudioFx, ti: usize, si: usize, salt: Id) {
    let hh = height();
    let s = (ui.available_width() / W).min(ui.available_height() / hh).clamp(0.5, 3.0);
    let s = if (s - 1.0).abs() < 0.02 { 1.0 } else { s };
    let (rect, _) = ui.allocate_exact_size(vec2(W * s, hh * s), Sense::hover());
    let cx = Cx { o: rect.min, s };
    let pt = ui.painter_at(rect);
    background(&pt, cx);
    let eq = eq_of(fx);
    let sel_id = salt.with("sel");
    let mut sel: Option<usize> = ui.data(|d| d.get_temp(sel_id)).unwrap_or(None);

    // Icone delle bande: clic = accesa/spenta (⌥-clic = default).
    for k in 0..8 {
        let p = band_param(k, "On/Off");
        let on = step(fx, p) == 1;
        let r = cx.r(54.0 + 118.0 * k as f32, 97.0 - Y0, 44.0, 27.0);
        let resp = ui.interact(r, salt.with(("ic", k)), Sense::click()).on_hover_text(p.name);
        let col = if on { if resp.hovered() || sel == Some(k) { lerp(ICON_ON, BAND_COLORS[k], 0.7) } else { ICON_ON } } else { ICON_OFF };
        band_icon(&pt, cx, k, col);
        if resp.clicked() {
            set(fx, p, if ui.input(|i| i.modifiers.alt) { p.def } else { (!on) as u32 });
        }
    }

    // Griglia: verticali alle frequenze delle etichette e ai valori intermedi, orizzontali ogni 5 dB.
    let g = Rect::from_min_max(cx.p(GX0, GY0 - Y0), cx.p(GX1, GY1 - Y0));
    let gp = pt.with_clip_rect(g);
    // Trama a punti del fondo del grafico (PNG: un punto più chiaro ogni 6 pt).
    let dot = Color32::from_white_alpha(7);
    let mut y = GY0 + 2.0;
    while y < GY1 {
        let mut x = GX0 + 5.0;
        while x < GX1 {
            gp.rect_filled(Rect::from_min_size(cx.p(x, y - Y0), vec2(cx.s, cx.s)), 0.0, dot);
            x += 6.0;
        }
        y += 6.0;
    }
    for dec in [10.0f32, 100.0, 1000.0, 10000.0] {
        for m in 1..10 {
            let f = dec * m as f32;
            if !(20.0..=20000.0).contains(&f) {
                continue;
            }
            let x = cx.p(freq_x(f), 0.0).x.round() + 0.5;
            gp.line_segment([pos2(x, g.top()), pos2(x, g.bottom())], Stroke::new(1.0, if m == 1 { GRID } else { GRID_MINOR }));
        }
    }
    let half = scale_half(eq.scale_mode);
    let step_db = if half <= 6.0 { 2.0 } else if half <= 15.0 { 5.0 } else { 10.0 };
    let sh = shift_db(&eq);
    let mut d = ((sh - half) / step_db).ceil() * step_db;
    while d <= sh + half + 0.01 {
        // Riga di pixel come nel PNG (0 dB sulla riga 257).
        let y = cx.p(0.0, db_y(&eq, d) - Y0).y.floor() + 0.5;
        gp.line_segment([pos2(g.left(), y), pos2(g.right(), y)], Stroke::new(1.0, if d.abs() < 0.01 { ZERO } else { GRID_MINOR }));
        // Tacche della scala destra (PNG: trattino a x 980).
        pt.line_segment([pos2(cx.p(978.0, 0.0).x, y), pos2(cx.p(982.0, 0.0).x, y)], Stroke::new(1.0, SCALE_R));
        // Scala destra (EQ): valori assoluti come in Logic (15, 10, 5, 0, 5, 10, 15).
        let lbl = format!("{}", d.abs().round() as i32);
        pt.text(pos2(cx.p(961.0, 0.0).x, y), Align2::CENTER_CENTER, lbl, cx.font(10.5), SCALE_R);
        d += step_db;
    }
    // Scala sinistra (analizzatore): 13 righe da Analyzer Top in giù.
    let rng = an_range(&eq);
    for k in 0..=12 {
        let v = eq.an_top_db - rng * k as f32 / 12.0;
        let y = cx.p(0.0, SCALE_TOP + (SCALE_BOT - SCALE_TOP) * k as f32 / 12.0 - Y0).y;
        let lbl = format!("{}", (-v).round() as i32);
        pt.text(pos2(cx.p(21.0, 0.0).x, y), Align2::CENTER_CENTER, lbl, cx.font(10.5), if eq.analyzer { SCALE_L } else { SCALE_L.gamma_multiply(0.6) });
    }
    for (x, c) in [(21.0, SCALE_L), (961.0, SCALE_R)] {
        pt.text(cx.p(x, 116.0 - Y0), Align2::CENTER_CENTER, "+", cx.font(13.0), c);
        pt.text(cx.p(x, 388.0 - Y0), Align2::CENTER_CENTER, "−", cx.font(13.0), c);
    }
    // Etichette delle frequenze sotto lo zero.
    let zy = db_y(&eq, 0.0).clamp(GY0 + 8.0, GY1 - 8.0);
    for (f, t) in [(20.0, "20"), (30.0, "30"), (40.0, "40"), (50.0, "50"), (60.0, "60"), (80.0, "80"), (100.0, "100"), (200.0, "200"), (300.0, "300"), (400.0, "400"), (500.0, "500"), (800.0, "800"), (1000.0, "1k"), (2000.0, "2k"), (3000.0, "3k"), (4000.0, "4k"), (6000.0, "6k"), (8000.0, "8k"), (10000.0, "10k"), (20000.0, "20k")] {
        let x = freq_x(f).clamp(GX0 + 7.0, GX1 - 9.0);
        pt.text(cx.p(x, zy + 12.5 - Y0), Align2::CENTER_CENTER, t, cx.font(10.5), FREQ_LBL);
    }

    // Analizzatore (Analyzer On): curva riempita dal fondo.
    if eq.analyzer {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        let a = audiofx::fx_eq_analyzer(ti, si);
        if a.iter().any(|v| *v != 0.0) {
            let n = a.len();
            let pts: Vec<Pos2> = a.iter().enumerate().map(|(k, v)| {
                let f = 20.0 * 1000f32.powf((k as f32 + 0.5) / n as f32);
                cx.p(freq_x(f), an_y(&eq, *v).clamp(GY0, GY1) - Y0)
            }).collect();
            let mut m = egui::Mesh::default();
            for (i, p) in pts.iter().enumerate() {
                m.colored_vertex(*p, ANALYZER);
                m.colored_vertex(pos2(p.x, g.bottom()), ANALYZER);
                if i > 0 {
                    let b = (i as u32 - 1) * 2;
                    m.add_triangle(b, b + 1, b + 2);
                    m.add_triangle(b + 1, b + 2, b + 3);
                }
            }
            gp.add(m);
            gp.add(Shape::line(pts, Stroke::new(1.0, ANALYZER_LINE.gamma_multiply(0.7))));
        }
    }

    // Curva dell'EQ: riempimento azzurro verso lo zero; banda sotto il puntatore o selezionata
    // nel suo colore.
    let resp_g = ui.interact(g, salt.with("graph"), Sense::click_and_drag());
    let hover_pos = resp_g.hover_pos().map(|p| pos2((p.x - cx.o.x) / cx.s, (p.y - cx.o.y) / cx.s + Y0));
    let hover_band = hover_pos.and_then(|p| pick_band(&eq, p, sel));
    let pts = curve_points(cx, &eq, None, eq.vis_master);
    fill_curve(&gp, cx, &eq, &pts, FILL);
    if let Some(k) = sel.or(hover_band) {
        if eq.bands[k].on {
            let bp = curve_points(cx, &eq, Some(k), false);
            fill_curve(&gp, cx, &eq, &bp, BAND_COLORS[k].gamma_multiply(0.35));
            gp.add(Shape::line(bp, Stroke::new(1.0, BAND_COLORS[k])));
        }
    }
    // Bordo della curva: nel PNG nessuna linea più chiara (resta il bordo del riempimento).
    // Banda selezionata: linee del Q, linea del guadagno, punto di controllo.
    if let Some(k) = sel {
        let b = &eq.bands[k];
        let c = BAND_COLORS[k];
        let bp = band_point(&eq, k);
        let (lo, hi) = q_edges(b.freq, eq.eff_band(b).q);
        for f in [lo, hi] {
            let x = cx.p(freq_x(f), 0.0).x;
            gp.line_segment([pos2(x, g.top()), pos2(x, g.bottom())], Stroke::new(1.0, c.gamma_multiply(0.7)));
        }
        let y = cx.p(0.0, bp.y - Y0).y;
        gp.line_segment([pos2(cx.p(freq_x(lo), 0.0).x, y), pos2(cx.p(freq_x(hi), 0.0).x, y)], Stroke::new(1.0, c.gamma_multiply(0.7)));
        gp.circle_filled(cx.p(bp.x, bp.y - Y0), 4.5 * cx.s, c);
    } else if let Some(k) = hover_band {
        let bp = band_point(&eq, k);
        gp.circle_stroke(cx.p(bp.x, bp.y - Y0), 4.5 * cx.s, Stroke::new(1.2, BAND_COLORS[k]));
    }

    // Interazione con il grafico.
    graph_input(ui, cx, salt, fx, &eq, &resp_g, hover_pos, &mut sel);
    resp_g.context_menu(|ui| {
        menu_options(ui, fx, lp("EQ dB Scale Mode"));
        ui.separator();
        check_item(ui, fx, lp("Visualize Master Gain"), "Visualize Master Gain");
    });

    // Scale: trascinamento verticale = EQ Scale Shift (destra) / Analyzer Top (sinistra con
    // l'analizzatore acceso, altrimenti anche la sinistra sposta la scala dell'EQ).
    for (k, x0) in [(0usize, 8.0f32), (1, 948.0)] {
        let r = Rect::from_min_max(cx.p(x0, SCALE_TOP - 12.0 - Y0), cx.p(x0 + 26.0, SCALE_BOT + 12.0 - Y0));
        let id = salt.with(("scale", k));
        let resp = ui.interact(r, id, Sense::click_and_drag());
        let p = if k == 0 && eq.analyzer { lp("Analyzer Top") } else { lp("EQ Scale Shift") };
        let cur = step(fx, p);
        // Analyzer Top: trascinando verso il basso la scala scende (passo successivo).
        let dir = if p.name == "Analyzer Top" { -1.0 } else { 1.0 };
        if resp.clicked() && ui.input(|i| i.modifiers.alt) {
            set(fx, p, p.def);
        }
        let fid = id.with("acc");
        if resp.drag_started() {
            ui.data_mut(|d| d.insert_temp(fid, 0.0f32));
        }
        if resp.dragged() {
            let mut acc = ui.data(|d| d.get_temp::<f32>(fid)).unwrap_or(0.0) - dir * resp.drag_delta().y / cx.s;
            let n = (acc / 12.0).trunc();
            if n != 0.0 {
                acc -= n * 12.0;
                set(fx, p, (cur as i32 + n as i32).clamp(0, p.steps() as i32 - 1) as u32);
            }
            ui.data_mut(|d| d.insert_temp(fid, acc));
        }
        resp.context_menu(|ui| {
            if k == 0 {
                menu_options(ui, fx, lp("Analyzer Range"));
            } else {
                menu_options(ui, fx, lp("EQ dB Scale Mode"));
            }
        });
    }

    // Campi delle bande.
    for k in 0..8 {
        let on = step(fx, band_param(k, "On/Off")) == 1;
        let x = 76.0 + 118.0 * k as f32;
        field(ui, &pt, cx, salt.with(("f", k)), fx, band_param(k, "Frequency"), (x, 405.0), on);
        field(ui, &pt, cx, salt.with(("g", k)), fx, band_param(k, "Gain"), (x, 426.0), on);
        field(ui, &pt, cx, salt.with(("q", k)), fx, band_param(k, "Q-Factor"), (x, 447.0), on);
    }

    // Fader del Master Gain e campo.
    let mg = lp("Master  Gain");
    let cur = step(fx, mg);
    let mdb = mg.value(cur);
    let lx = cx.p(994.0, 0.0).x;
    pt.line_segment([pos2(lx, cx.p(0.0, 134.0 - Y0).y), pos2(lx, cx.p(0.0, 381.0 - Y0).y)], Stroke::new(1.0 * cx.s, Color32::from_rgb(0x27, 0x32, 0x3f)));
    let ky = cx.p(0.0, master_y(mdb) - Y0).y;
    let zy0 = cx.p(0.0, ZERO_Y - Y0).y;
    if (ky - zy0).abs() > 1.0 {
        pt.line_segment([pos2(lx, ky), pos2(lx, zy0)], Stroke::new(1.5 * cx.s, Color32::from_rgb(0x72, 0xa1, 0xd4)));
    }
    for t in [134.0, ZERO_Y, 381.0] {
        let y = cx.p(0.0, t - Y0).y;
        pt.line_segment([pos2(lx - 14.0 * cx.s, y), pos2(lx - 10.0 * cx.s, y)], Stroke::new(1.0, SCALE_R));
        pt.line_segment([pos2(lx + 10.0 * cx.s, y), pos2(lx + 14.0 * cx.s, y)], Stroke::new(1.0, SCALE_R));
    }
    let kc = pos2(lx, ky);
    pt.circle_filled(kc, 8.5 * cx.s, Color32::from_rgb(0x04, 0x07, 0x0a));
    pt.circle_filled(kc, 6.5 * cx.s, Color32::from_rgb(0x1d, 0x2c, 0x40));
    pt.circle_stroke(kc, 7.0 * cx.s, Stroke::new(1.2 * cx.s, Color32::from_rgb(0x72, 0xa1, 0xd4)));
    pt.circle_filled(kc, 1.2 * cx.s, Color32::from_rgb(0x72, 0xa1, 0xd4));
    let fr = cx.r(978.0, 125.0 - Y0, 32.0, 265.0);
    let fid = salt.with("master");
    let fresp = ui.interact(fr, fid, Sense::click_and_drag()).on_hover_text(format!("{}: {}", mg.name, mg.text(cur)));
    if fresp.clicked() && ui.input(|i| i.modifiers.alt) {
        set(fx, mg, mg.def);
    } else if fresp.dragged() {
        if let Some(p) = fresp.interact_pointer_pos() {
            let fine = ui.input(|i| i.modifiers.shift);
            let db = if fine {
                mdb - fresp.drag_delta().y / cx.s * 0.025
            } else {
                (ZERO_Y - ((p.y - cx.o.y) / cx.s + Y0)) / (ZERO_Y - 134.0) * 24.0
            };
            set_val(fx, mg, db);
        }
    }
    pt.text(cx.p(993.0, 402.0 - Y0), Align2::CENTER_CENTER, "Gain", cx.font(12.5), Color32::from_rgb(0x64, 0x7b, 0x92));
    field(ui, &pt, cx, salt.with("mgf"), fx, mg, (990.0, 426.0), true);

    // Pulsanti Analyzer (con POST/PRE), Q-Couple, HQ.
    let an = lp("Analyzer On/Off");
    let an_on = step(fx, an) == 1;
    let r = button(ui, &pt, cx, salt.with("an"), 37.0, 137.0, "Analyzer", an_on);
    let pos = lp("Analyzer Position");
    let post = step(fx, pos) == 1;
    let pr = Rect::from_min_max(cx.p(104.0, 465.0 - Y0), cx.p(137.0, 478.0 - Y0));
    pt.text(pr.center(), Align2::CENTER_CENTER, if post { "POST" } else { "PRE" }, cx.font(8.0), if an_on { BTN_TXT_ON } else { BTN_TXT_OFF });
    let presp = ui.interact(pr, salt.with("anpos"), Sense::click());
    if presp.clicked() {
        set(fx, pos, if ui.input(|i| i.modifiers.alt) { pos.def } else { (!post) as u32 });
    } else if r.clicked() {
        set(fx, an, if ui.input(|i| i.modifiers.alt) { an.def } else { (!an_on) as u32 });
    }
    r.context_menu(|ui| {
        menu_options(ui, fx, lp("Analyzer Mode"));
        ui.separator();
        menu_options(ui, fx, lp("Analyzer Resolution"));
    });
    let qc = lp("Gain-Q Coupling");
    let qc_on = step(fx, qc) == 1;
    let r = button(ui, &pt, cx, salt.with("qc"), 143.0, 219.0, "Q-Couple", qc_on);
    if r.clicked() {
        set(fx, qc, if ui.input(|i| i.modifiers.alt) { qc.def } else { (!qc_on) as u32 });
    }
    r.context_menu(|ui| menu_options(ui, fx, lp("Gain-Q Couple Mode")));
    let hq = lp("Oversampling");
    let hq_on = step(fx, hq) == 1;
    if button(ui, &pt, cx, salt.with("hq"), 226.0, 262.0, "HQ", hq_on).clicked() {
        set(fx, hq, if ui.input(|i| i.modifiers.alt) { hq.def } else { (!hq_on) as u32 });
    }

    // Barra del nome con il triangolo dei parametri estesi.
    let open = EXTENDED.load(Ordering::Relaxed);
    let nb = Rect::from_min_max(cx.p(0.0, 498.0 - Y0), cx.p(W, 535.0 - Y0));
    if super::name_bar_col(ui, salt.with("ext"), nb, "Channel EQ", open, cx.font(20.0), Color32::from_gray(0x26), Color32::WHITE) {
        EXTENDED.store(!open, Ordering::Relaxed);
    }
    if open {
        let er = Rect::from_min_max(cx.p(0.0, 535.0 - Y0), cx.p(W, 535.0 + EXT_H - Y0));
        pt.rect_filled(er, 0.0, Color32::from_rgb(0x1c, 0x1c, 0x1c));
        let dp = lp("Analyzer Decay");
        pt.text(cx.p(150.0, 552.0 - Y0), Align2::RIGHT_CENTER, "Analyzer Decay:", cx.font(12.5), Color32::from_gray(0xc8));
        let cur = step(fx, dp);
        let tr = Rect::from_min_max(cx.p(160.0, 549.0 - Y0), cx.p(400.0, 555.0 - Y0));
        pt.rect_filled(tr, 3.0 * cx.s, Color32::from_gray(0x3a));
        let kx = tr.left() + tr.width() * dp.frac(cur);
        pt.circle_filled(pos2(kx, tr.center().y), 7.0 * cx.s, Color32::from_gray(0xa0));
        let id = salt.with("decay");
        let resp = ui.interact(tr.expand(8.0 * cx.s), id, Sense::click_and_drag());
        if resp.clicked() && ui.input(|i| i.modifiers.alt) {
            set(fx, dp, dp.def);
        } else if let (true, Some(p)) = (resp.dragged() || resp.clicked(), resp.interact_pointer_pos()) {
            set(fx, dp, dp.step_at((p.x - tr.left()) / tr.width()));
        }
        field(ui, &pt, cx, salt.with("decayf"), fx, dp, (460.0, 552.0), true);
    }
    ui.data_mut(|d| d.insert_temp(sel_id, sel));
    let _: Option<FontId> = None;
}

/// Gestione del puntatore nel grafico (manuale Effects p. 113).
#[allow(clippy::too_many_arguments)]
fn graph_input(ui: &mut Ui, cx: Cx, salt: Id, fx: &mut AudioFx, eq: &ChannelEq, resp: &egui::Response, hover: Option<Pos2>, sel: &mut Option<usize>) {
    let gid = salt.with("grab");
    let to_png = |p: Pos2| pos2((p.x - cx.o.x) / cx.s, (p.y - cx.o.y) / cx.s + Y0);
    let mods = ui.input(|i| i.modifiers);
    // Rotella sulla banda selezionata: Q.
    if let (Some(k), true) = (*sel, resp.hovered()) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.5 {
            let p = band_param(k, "Q-Factor");
            let cur = step(fx, p) as i32;
            set(fx, p, (cur + dy.signum() as i32).clamp(0, p.steps() as i32 - 1) as u32);
        }
    }
    if resp.drag_started() || (resp.clicked() && !mods.alt) {
        let Some(p) = resp.interact_pointer_pos().map(to_png) else { return };
        let near = pick_band(eq, p, *sel);
        let bp = near.map(|k| band_point(eq, k));
        // Clic sul fondo lontano da ogni banda: deseleziona.
        let inside = near.is_some_and(|k| {
            let b = &eq.bands[k];
            let (lo, hi) = q_edges(b.freq, eq.eff_band(b).q);
            (p.x >= freq_x(lo) - 6.0 && p.x <= freq_x(hi) + 6.0) || bp.is_some_and(|c| c.distance(p) < 10.0)
        });
        if !inside {
            *sel = None;
            ui.data_mut(|d| d.remove::<(usize, u8, f32, f32)>(gid));
            return;
        }
        let k = near.unwrap();
        let mut grab = Grab::Move;
        if *sel == Some(k) {
            let b = &eq.bands[k];
            let (lo, hi) = q_edges(b.freq, eq.eff_band(b).q);
            let on_v = (p.x - freq_x(lo)).abs() < 4.0 || (p.x - freq_x(hi)).abs() < 4.0;
            let on_h = (p.y - bp.unwrap().y).abs() < 4.0 && (p.x - bp.unwrap().x).abs() > 6.0;
            grab = match (on_v, on_h) {
                (true, true) => Grab::GainQ,
                (true, false) => Grab::Q,
                (false, true) => Grab::Gain,
                _ => Grab::Move,
            };
        }
        *sel = Some(k);
        if resp.drag_started() {
            ui.data_mut(|d| d.insert_temp(gid, (k, grab as u8, p.x, p.y)));
            // Trascinare una banda spenta la accende.
            let on = band_param(k, "On/Off");
            if step(fx, on) == 0 {
                set(fx, on, 1);
            }
        }
    }
    if resp.clicked() && mods.alt {
        // ⌥-clic su una banda: frequenza, guadagno e Q tornano al default.
        if let Some(k) = resp.interact_pointer_pos().map(to_png).and_then(|p| pick_band(eq, p, *sel)) {
            for w in ["Frequency", "Gain", "Q-Factor"] {
                let p = band_param(k, w);
                set(fx, p, p.def);
            }
        }
    }
    if resp.dragged() {
        let Some((k, g, x0, y0)) = ui.data(|d| d.get_temp::<(usize, u8, f32, f32)>(gid)) else { return };
        let Some(p) = resp.interact_pointer_pos().map(to_png) else { return };
        let grab = [Grab::Move, Grab::Q, Grab::Gain, Grab::GainQ][g as usize];
        let cut = k == 0 || k == 7;
        let (mut dx, mut dy) = (p.x - x0, p.y - y0);
        // ⌘ (Ctrl): solo l'asse con lo spostamento maggiore.
        if mods.command {
            if dx.abs() > dy.abs() { dy = 0.0 } else { dx = 0.0 }
        }
        let d = resp.drag_delta() / cx.s;
        let b = &eq.bands[k];
        let qp = band_param(k, "Q-Factor");
        let q_by = |fx: &mut AudioFx, dy: f32| {
            let cur = step(fx, qp) as f32;
            let n = (-dy / 3.0).round();
            if n != 0.0 {
                set(fx, qp, (cur + n).clamp(0.0, qp.steps() as f32 - 1.0) as u32);
            }
        };
        let alt_cmd = mods.alt && mods.command;
        match grab {
            Grab::Q => {
                // Allontanandosi dal centro la campana si allarga (Q più basso).
                let side = if p.x >= freq_x(b.freq) { 1.0 } else { -1.0 };
                q_by(fx, side * d.x * 0.5);
            }
            Grab::Gain | Grab::GainQ => {
                if !cut {
                    set_val(fx, band_param(k, "Gain"), y_db(eq, p.y).clamp(-24.0, 24.0));
                }
                if grab == Grab::GainQ {
                    q_by(fx, -d.x * 0.5);
                }
            }
            Grab::Move => {
                if dx != 0.0 || !mods.command {
                    set_val(fx, band_param(k, "Frequency"), x_freq(if mods.command && dx == 0.0 { freq_x(b.freq) } else { p.x }).clamp(20.0, 20000.0));
                }
                if alt_cmd {
                    // ⌥⌘: Q (verticale) e frequenza.
                    q_by(fx, d.y);
                } else if cut {
                    // Bande 1 e 8: in verticale la pendenza.
                    let sp = band_param(k, "Slope");
                    let acc_id = gid.with("slope");
                    let mut acc = ui.data(|dd| dd.get_temp::<f32>(acc_id)).unwrap_or(0.0) - d.y;
                    if acc.abs() >= 15.0 {
                        let cur = step(fx, sp) as i32;
                        set(fx, sp, (cur + acc.signum() as i32).clamp(0, 5) as u32);
                        acc = 0.0;
                    }
                    ui.data_mut(|dd| dd.insert_temp(acc_id, acc));
                } else if dy != 0.0 || !mods.command {
                    set_val(fx, band_param(k, "Gain"), y_db(eq, p.y).clamp(-24.0, 24.0));
                }
            }
        }
    }
    if resp.drag_stopped() {
        ui.data_mut(|d| d.remove::<(usize, u8, f32, f32)>(gid));
    }
    let _ = (hover, K_CHANNEL_EQ);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometria_come_il_png() {
        // Etichette e linee: 20 Hz / 1 kHz / 20 kHz (PNG: 38, 549, 941).
        assert!((freq_x(20.0) - 38.4).abs() < 0.6);
        assert!((freq_x(1000.0) - 549.0).abs() < 0.01);
        assert!((freq_x(20000.0) - 940.0).abs() < 1.5);
        assert!((x_freq(freq_x(250.0)) - 250.0).abs() < 0.01);
        // Scala destra Linear 30 dB: ±15 a 135/380, 0 a 257,5 (8,2 pt/dB).
        let eq = ChannelEq::default();
        assert!((db_y(&eq, 15.0) - 135.0).abs() < 0.01);
        assert!((db_y(&eq, -15.0) - 380.0).abs() < 0.01);
        assert!((db_y(&eq, 10.0) - 175.8).abs() < 0.1);
        assert!((y_db(&eq, db_y(&eq, 7.3)) - 7.3).abs() < 1e-3);
        // Scala sinistra: 0 a 135, 60 a 381 con Analyzer Top 0 dB e gamma 60.
        assert!((an_y(&eq, 0.0) - 135.0).abs() < 0.01);
        assert!((an_y(&eq, -60.0) - 381.0).abs() < 0.01);
        // Fader: 0 dB a 257,5, +24 a 134 (PNG 10_master_gain_+24: pomello 127…141).
        assert!((master_y(24.0) - 134.0).abs() < 0.01);
        assert!((master_y(0.0) - 257.5).abs() < 0.01);
    }

    #[test]
    fn scale_e_spostamento() {
        let mut eq = ChannelEq::default();
        eq.scale_mode = 0;
        assert!((db_y(&eq, 6.0) - 135.0).abs() < 0.01, "Linear 12 dB");
        eq.scale_mode = 2;
        assert!((db_y(&eq, 30.0) - 135.0).abs() < 0.01, "Linear 60 dB");
        eq.scale_mode = 3;
        assert!((db_y(&eq, 30.0) - 135.0).abs() < 0.01);
        // Warped: più risoluzione vicino allo zero.
        assert!(ZERO_Y - db_y(&eq, 3.0) > (ZERO_Y - 135.0) * 3.0 / 30.0 * 1.5);
        assert!((y_db(&eq, db_y(&eq, -11.0)) + 11.0).abs() < 1e-3);
        eq.scale_mode = 1;
        eq.scale_shift = 5.0;
        assert!((db_y(&eq, 15.0) - ZERO_Y).abs() < 0.01, "+5 sposta lo zero della scala di 15 dB");
        eq.an_top_db = 20.0;
        eq.an_range = 1;
        assert!((an_y(&eq, -100.0) - 381.0).abs() < 0.01);
    }

    #[test]
    fn scelta_della_banda() {
        let eq = ChannelEq::default();
        for k in 0..8 {
            let p = band_point(&eq, k);
            assert_eq!(pick_band(&eq, p, None), Some(k), "banda {k}");
        }
        // Dentro l'area della banda selezionata vince quella selezionata.
        let p3 = band_point(&eq, 3);
        let near2 = band_point(&eq, 2) + vec2(2.0, 0.0);
        assert_eq!(pick_band(&eq, near2, Some(3)), Some(3));
        assert_eq!(pick_band(&eq, p3, None), Some(3));
        // Linee del Q: simmetriche in ottave, più larghe con Q basso.
        let (lo, hi) = q_edges(1000.0, 1.41);
        assert!(((hi / 1000.0) * (lo / 1000.0) - 1.0).abs() < 1e-3);
        assert!(((hi / lo).log2() - 1.0).abs() < 0.02, "Q 1,41 = un'ottava");
    }

    /// Interazioni simulate: trascinamento di una banda nel grafico, ⌥-clic, icone, campi.
    #[test]
    fn trascinamento_nel_grafico_e_tasti() {
        let ctx = egui::Context::default();
        let mut fx = AudioFx::default_of(K_CHANNEL_EQ);
        let frame = |ctx: &egui::Context, fx: &mut AudioFx, events: Vec<egui::Event>, mods: egui::Modifiers| {
            let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(W, H))), ..Default::default() };
            raw.events = std::iter::once(egui::Event::ModifiersChanged(mods)).chain(events).collect();
            let mut out = ctx.run_ui(raw, |ui| body(ui, fx, 120, 0, Id::unique("t")));
            out.textures_delta.clear();
        };
        let none = egui::Modifiers::default();
        let ev_move = |p: Pos2| egui::Event::PointerMoved(p);
        let press = |p: Pos2, down: bool, m: egui::Modifiers| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: down, modifiers: m };
        // Peak 2 (250 Hz, 0 dB): punto di controllo nel grafico.
        let eq = eq_of(&fx);
        let bp = band_point(&eq, 3);
        let start = pos2(bp.x, bp.y - Y0);
        let target = pos2(freq_x(500.0), db_y(&eq, 6.0) - Y0);
        frame(&ctx, &mut fx, vec![ev_move(start)], none);
        frame(&ctx, &mut fx, vec![press(start, true, none)], none);
        for i in 1..=10 {
            let t = i as f32 / 10.0;
            frame(&ctx, &mut fx, vec![ev_move(start + (target - start) * t)], none);
        }
        frame(&ctx, &mut fx, vec![press(target, false, none)], none);
        let eq = eq_of(&fx);
        assert!((eq.bands[3].freq - 500.0).abs() < 10.0, "frequenza {}", eq.bands[3].freq);
        assert!((eq.bands[3].gain - 6.0).abs() < 0.3, "guadagno {}", eq.bands[3].gain);
        // I valori stanno sui passi di Logic.
        assert_eq!(band_param(3, "Gain").value(band_param(3, "Gain").step_of(eq.bands[3].gain)), eq.bands[3].gain);
        // ⌥-clic sulla banda: torna al default (250 Hz, 0 dB).
        let bp = band_point(&eq, 3);
        let p = pos2(bp.x, bp.y - Y0);
        let alt = egui::Modifiers { alt: true, ..Default::default() };
        frame(&ctx, &mut fx, vec![ev_move(p)], alt);
        frame(&ctx, &mut fx, vec![press(p, true, alt)], alt);
        frame(&ctx, &mut fx, vec![press(p, false, alt)], alt);
        let eq = eq_of(&fx);
        assert_eq!((eq.bands[3].freq, eq.bands[3].gain), (250.0, 0.0));
        // Clic sull'icona del Low Cut: si accende; ⌥-clic: torna al default (spento).
        let ic = pos2(54.0 + 22.0, 110.0 - Y0);
        for m in [none, alt] {
            frame(&ctx, &mut fx, vec![ev_move(ic)], m);
            frame(&ctx, &mut fx, vec![press(ic, true, m)], m);
            frame(&ctx, &mut fx, vec![press(ic, false, m)], m);
        }
        assert!(!eq_of(&fx).bands[0].on);
        frame(&ctx, &mut fx, vec![ev_move(ic)], none);
        frame(&ctx, &mut fx, vec![press(ic, true, none)], none);
        frame(&ctx, &mut fx, vec![press(ic, false, none)], none);
        assert!(eq_of(&fx).bands[0].on);
        // Campo del guadagno di Peak 1: trascinamento verticale verso l'alto = più guadagno.
        let fp = pos2(76.0 + 118.0 * 2.0, 426.0 - Y0);
        frame(&ctx, &mut fx, vec![ev_move(fp)], none);
        frame(&ctx, &mut fx, vec![press(fp, true, none)], none);
        for i in 1..=5 {
            frame(&ctx, &mut fx, vec![ev_move(fp - vec2(0.0, 8.0 * i as f32))], none);
        }
        frame(&ctx, &mut fx, vec![press(fp - vec2(0.0, 40.0), false, none)], none);
        assert!(eq_of(&fx).bands[2].gain > 1.0, "guadagno {}", eq_of(&fx).bands[2].gain);
        // Pulsanti: Analyzer, Q-Couple, HQ.
        for (x, name) in [(70.0, "Analyzer On/Off"), (180.0, "Gain-Q Coupling"), (244.0, "Oversampling")] {
            let before = step(&fx, lp(name));
            let p = pos2(x, 476.0 - Y0);
            frame(&ctx, &mut fx, vec![ev_move(p)], none);
            frame(&ctx, &mut fx, vec![press(p, true, none)], none);
            frame(&ctx, &mut fx, vec![press(p, false, none)], none);
            assert_ne!(step(&fx, lp(name)), before, "{name}");
        }
        // Scala destra: trascinando verso l'alto EQ Scale Shift sale.
        let sp = pos2(961.0, 250.0 - Y0);
        frame(&ctx, &mut fx, vec![ev_move(sp)], none);
        frame(&ctx, &mut fx, vec![press(sp, true, none)], none);
        for i in 1..=6 {
            frame(&ctx, &mut fx, vec![ev_move(sp - vec2(0.0, 6.0 * i as f32))], none);
        }
        frame(&ctx, &mut fx, vec![press(sp - vec2(0.0, 36.0), false, none)], none);
        assert!(eq_of(&fx).scale_shift >= 2.0, "shift {}", eq_of(&fx).scale_shift);
        let _ = Painter::clone;
    }
}
