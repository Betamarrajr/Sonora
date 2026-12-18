//! Compressor: Editor disegnato 1:1 sui PNG dell'audit (`screenshot/editor/Compressor/`,
//! finestra 1028 × 796 pt, contenuto da y 90). Le coordinate di questo file sono quelle del
//! PNG in punti; `Cx` sposta l'origine di −90 in verticale.
//!
//! Tutti i controlli lavorano sui passi di Logic (`engine::logicpar::COMPRESSOR`): l'indice
//! delle manopole è lineare rispetto al passo interno (−150° … +150°, misurato), le scale
//! stampate stanno all'angolo del passo del loro valore. ⌥-clic = default, doppio clic =
//! si scrive il valore, trascinamento verticale (Maiusc = fine), automazione sugli stessi passi.

use super::Cx;
use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, FontId, Id, Painter, Pos2, Rect, Sense, Stroke, Ui};
use engine::audiofx::{self, AudioFx, K_COMPRESSOR};
use engine::logicpar::{self, LParam};

/// Misure dell'Editor di Logic (punti, senza la barra del titolo e l'intestazione: 90 pt).
pub const W: f32 = 1028.0;
pub const H: f32 = 706.0;
/// y del PNG da cui inizia il contenuto.
const Y0: f32 = 90.0;

// Indici dei parametri nel motore (COMP_PARAMS).
pub const P_MODE: u8 = 0;
pub const P_THR: u8 = 1;
pub const P_RATIO: u8 = 2;
pub const P_ATK: u8 = 3;
pub const P_REL: u8 = 4;
pub const P_KNEE: u8 = 5;
pub const P_MIX: u8 = 6;
pub const P_SC_FREQ: u8 = 7;
pub const P_AUTO_GAIN: u8 = 8;
pub const P_MAKEUP: u8 = 9;
pub const P_IN_GAIN: u8 = 10;
pub const P_AUTO_REL: u8 = 11;
pub const P_SC_MODE: u8 = 12;
pub const P_SC_Q: u8 = 13;
pub const P_SC_GAIN: u8 = 14;
pub const P_SC_STATE: u8 = 15;
pub const P_LIM_ON: u8 = 16;
pub const P_LIM_THR: u8 = 17;
pub const P_DIST: u8 = 18;
pub const P_OUT_GAIN: u8 = 19;
pub const P_PEAK_RMS: u8 = 20;
pub const P_SC_DET: u8 = 21;
pub const P_DISPLAY: u8 = 22;
pub const P_VIEW: u8 = 23;

/// Corsa delle manopole: ±150° da ore 12 (tacche misurate sul PNG: 300° come Tape Delay).
pub const KNOB_DEG: f32 = 150.0;

/// Tipi di circuito di Logic, nell'ordine dei pulsanti, e circuito del motore.
pub const CIRCUITS: [(&str, u8); 7] = [
    ("Platinum\nDigital", 0),
    ("Studio\nVCA", 4),
    ("Studio\nFET", 5),
    ("Classic\nVCA", 6),
    ("Vintage\nVCA", 3),
    ("Vintage\nFET", 1),
    ("Vintage\nOpto", 2),
];

/// Aspetto di un circuito (colori campionati sui PNG `circuito_*.png`).
#[derive(Clone, Copy)]
struct Skin {
    /// Fondo: alto, centro, basso, bordi (sfumatura).
    pan: [Color32; 4],
    lcd: [Color32; 3],
    lcd_ink: Color32,
    bezel: Color32,
    label: Color32,
    scale: Color32,
    knob: Color32,
    knob_ink: Color32,
    btn_on_txt: Color32,
}

const fn g(v: u8) -> Color32 {
    Color32::from_rgb(v, v, v)
}
const fn rgb(r: u8, gg: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, gg, b)
}

fn skin(mode: u8) -> Skin {
    match mode {
        // Studio VCA: pannello rosso, meter crema.
        4 => Skin { pan: [rgb(0xd4, 0x4e, 0x4e), rgb(0x92, 0x28, 0x31), rgb(0x5c, 0x12, 0x1b), rgb(0x7a, 0x1e, 0x25)], lcd: [rgb(0xe8, 0xda, 0x97), rgb(0xa0, 0x93, 0x51), rgb(0x90, 0x82, 0x3d)], lcd_ink: g(0x2a), bezel: rgb(0x79, 0x23, 0x28), label: rgb(0xf0, 0xd8, 0xcc), scale: rgb(0xe8, 0xc8, 0xc0), knob: rgb(0xb8, 0xb0, 0xa0), knob_ink: g(0x20), btn_on_txt: rgb(0xff, 0x40, 0x40) },
        // Studio FET: nero, meter arancio.
        5 => Skin { pan: [rgb(0x22, 0x22, 0x21), rgb(0x15, 0x15, 0x15), rgb(0x0e, 0x0e, 0x10), rgb(0x17, 0x17, 0x17)], lcd: [rgb(0xdc, 0xbe, 0x8d), rgb(0xb5, 0x86, 0x48), rgb(0xb2, 0x7c, 0x3c)], lcd_ink: g(0x20), bezel: g(0x19), label: g(0xc8), scale: g(0xa8), knob: g(0xe8), knob_ink: g(0x20), btn_on_txt: rgb(0xff, 0xa0, 0x20) },
        // Classic VCA: nero opaco, meter bianco con scala blu.
        6 => Skin { pan: [rgb(0x2a, 0x2a, 0x2a), rgb(0x15, 0x14, 0x15), rgb(0x0d, 0x0d, 0x0e), rgb(0x12, 0x12, 0x12)], lcd: [rgb(0xca, 0xca, 0xc4), rgb(0xad, 0xb0, 0xae), rgb(0x99, 0x99, 0x91)], lcd_ink: rgb(0x30, 0x60, 0xc0), bezel: g(0x19), label: g(0xd0), scale: g(0xa8), knob: g(0xc2), knob_ink: g(0x20), btn_on_txt: rgb(0xff, 0x90, 0x20) },
        // Vintage VCA: grigio chiaro, manopole blu, meter nero con scala bianca.
        3 => Skin { pan: [rgb(0xf2, 0xf2, 0xf1), rgb(0xd9, 0xd9, 0xd9), rgb(0x88, 0x88, 0x8b), rgb(0xc4, 0xc4, 0xc4)], lcd: [g(0x28), g(0x28), g(0x1c)], lcd_ink: g(0xe0), bezel: rgb(0x2b, 0x2a, 0x2a), label: g(0x40), scale: g(0x50), knob: rgb(0x20, 0x60, 0x9a), knob_ink: g(0xf0), btn_on_txt: rgb(0xe0, 0x20, 0x20) },
        // Vintage FET: alluminio spazzolato, meter arancio.
        1 => Skin { pan: [rgb(0xd1, 0xcf, 0xcb), rgb(0xd4, 0xd3, 0xd4), rgb(0x95, 0x96, 0x9b), rgb(0xc3, 0xc1, 0xc3)], lcd: [rgb(0xdb, 0xb9, 0x94), rgb(0xb2, 0x82, 0x56), rgb(0xb2, 0x72, 0x43)], lcd_ink: g(0x20), bezel: g(0x1f), label: g(0x40), scale: g(0x50), knob: g(0xe8), knob_ink: g(0x20), btn_on_txt: rgb(0xff, 0x90, 0x20) },
        // Vintage Opto: argento, manopole nere, meter crema.
        2 => Skin { pan: [rgb(0xe2, 0xe2, 0xe2), rgb(0xda, 0xda, 0xda), rgb(0xbe, 0xbe, 0xbe), rgb(0xbd, 0xbd, 0xbd)], lcd: [rgb(0xec, 0xde, 0xc1), rgb(0xcd, 0xb8, 0x8c), rgb(0xd5, 0xb8, 0x7b)], lcd_ink: g(0x20), bezel: rgb(0x6d, 0x77, 0x7a), label: g(0x40), scale: g(0x50), knob: g(0x2a), knob_ink: g(0xf0), btn_on_txt: rgb(0xff, 0x90, 0x20) },
        // Platinum Digital (PNG di default).
        _ => Skin { pan: [rgb(0x2e, 0x47, 0x60), rgb(0x2b, 0x40, 0x56), rgb(0x1e, 0x2d, 0x40), rgb(0x22, 0x34, 0x48)], lcd: [g(0xc0), g(0xae), g(0x7d)], lcd_ink: g(0x33), bezel: g(0x27), label: rgb(0xce, 0xd2, 0xd6), scale: rgb(0xc4, 0xcb, 0xd2), knob: g(0xc0), knob_ink: g(0x18), btn_on_txt: rgb(0x4e, 0xc8, 0xff) },
    }
}

/// Controlli visibili per circuito (audit: Studio VCA/FET senza Knee; Classic VCA senza
/// Knee, Attack e Release).
pub fn has_knee(mode: u8) -> bool {
    !matches!(mode, 4 | 5 | 6)
}
pub fn has_times(mode: u8) -> bool {
    mode != 6
}

fn lp(i: u8) -> &'static LParam {
    logicpar::by_eng(K_COMPRESSOR, i).expect("parametro del Compressor")
}

fn step(fx: &AudioFx, i: u8) -> u32 {
    logicpar::step(fx, lp(i))
}

fn set(fx: &mut AudioFx, i: u8, s: u32) {
    logicpar::set_step(fx, lp(i), s);
}

/// Posizione 0–1 della manopola per un valore del motore (passo più vicino).
pub fn frac_of_value(i: u8, v: f32) -> f32 {
    let p = lp(i);
    p.frac(p.step_of(v))
}

/// Angolo dell'indice (radianti, 0 = ore 12, positivo in senso orario).
pub fn knob_angle(f: f32) -> f32 {
    (-KNOB_DEG + 2.0 * KNOB_DEG * f.clamp(0.0, 1.0)).to_radians()
}

fn polar(c: Pos2, r: f32, a: f32) -> Pos2 {
    pos2(c.x + r * a.sin(), c.y - r * a.cos())
}

fn font(cx: Cx, s: f32) -> FontId {
    cx.font(s)
}

/// Corpo metallico della manopola: ombra, bordo smussato e cono spazzolato.
fn knob_body(pt: &Painter, c: Pos2, r: f32, base: Color32, dim: f32) {
    let sh = |col: Color32, k: f32| -> Color32 {
        let f = |v: u8| ((v as f32 * k).clamp(0.0, 255.0) * dim + (1.0 - dim) * 0x40 as f32) as u8;
        Color32::from_rgb(f(col.r()), f(col.g()), f(col.b()))
    };
    pt.circle_filled(c + vec2(0.0, 2.5), r + 1.0, Color32::from_black_alpha(120));
    // Bordo: chiaro in alto, scuro in basso.
    let n = 48;
    let mut m = egui::Mesh::default();
    m.colored_vertex(c, sh(base, 0.8));
    for k in 0..=n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let p = polar(c, r, a);
        let t = (a.cos() + 1.0) * 0.5; // 1 in alto, 0 in basso
        m.colored_vertex(p, sh(base, 0.35 + 0.95 * t));
    }
    for k in 0..n {
        m.add_triangle(0, k + 1, k + 2);
    }
    pt.add(m);
    // Cono spazzolato: riflessi a ore 10:30 e 4:30.
    let rf = r * 0.88;
    let mut m = egui::Mesh::default();
    m.colored_vertex(c, sh(base, 0.95));
    for k in 0..=n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let l = 0.86 + 0.20 * (2.0 * (a + std::f32::consts::FRAC_PI_4)).cos();
        m.colored_vertex(polar(c, rf, a), sh(base, l));
    }
    for k in 0..n {
        m.add_triangle(0, k + 1, k + 2);
    }
    pt.add(m);
}

/// Manopola del Compressor legata a un parametro di Logic. `ticks`/`labels`: valori del
/// motore delle tacche e delle etichette (posizionati sull'angolo del loro passo).
#[allow(clippy::too_many_arguments)]
fn knob(ui: &mut Ui, pt: &Painter, cx: Cx, sk: &Skin, salt: Id, fx: &mut AudioFx, i: u8, c: (f32, f32), big: bool, ticks: &[f32], labels: &[(f32, &str)], unit: &str, enabled: bool) {
    let p = lp(i);
    let r = if big { 41.5 } else { 29.0 };
    let cc = cx.p(c.0, c.1 - Y0);
    let rr = r * cx.s;
    let dim = if enabled { 1.0 } else { 0.45 };
    let scale_col = if enabled { sk.scale } else { sk.scale.gamma_multiply(0.45) };
    let (t0, t1, lr) = if big { (44.5, 51.5, 65.0) } else { (33.0, 39.0, 54.0) };
    for v in ticks {
        let a = knob_angle(frac_of_value(i, *v));
        pt.line_segment([polar(cc, t0 * cx.s, a), polar(cc, t1 * cx.s, a)], Stroke::new(1.5 * cx.s, scale_col.gamma_multiply(0.85)));
    }
    for (v, t) in labels {
        let a = knob_angle(frac_of_value(i, *v));
        pt.text(polar(cc, lr * cx.s, a), Align2::CENTER_CENTER, *t, font(cx, 11.5), scale_col);
    }
    if !unit.is_empty() {
        pt.text(cc + vec2(0.0, (if big { 61.5 } else { 51.0 }) * cx.s), Align2::CENTER_CENTER, unit, font(cx, 11.5), scale_col);
    }
    knob_body(pt, cc, rr, sk.knob, dim);
    let cur = logicpar::step(fx, p);
    let a = knob_angle(p.frac(cur));
    pt.line_segment([polar(cc, rr * 0.60, a), polar(cc, rr * 0.92, a)], Stroke::new((if big { 2.8 } else { 2.2 }) * cx.s, if enabled { sk.knob_ink } else { sk.knob_ink.gamma_multiply(0.5) }));
    let rect = Rect::from_center_size(cc, vec2(2.0 * rr, 2.0 * rr));
    let id = salt.with(("knob", i));
    let resp = ui.interact(rect, id, if enabled { Sense::click_and_drag() } else { Sense::hover() });
    if !enabled {
        return;
    }
    let resp = resp.on_hover_text(format!("{}: {}", p.name, p.text(cur)));
    if let Some(s) = drag_steps(ui, &resp, id, p, cur) {
        logicpar::set_step(fx, p, s);
    }
    value_entry(ui, &resp, id, p, fx, rect);
}

/// Trascinamento verticale, ⌥-clic al default. Restituisce il nuovo passo.
pub fn drag_steps(ui: &Ui, resp: &egui::Response, id: Id, p: &LParam, cur: u32) -> Option<u32> {
    if resp.clicked() && ui.input(|i| i.modifiers.alt) {
        return (cur != p.def).then_some(p.def);
    }
    let fid = id.with("frac");
    if resp.drag_started() {
        ui.data_mut(|d| d.insert_temp(fid, p.frac(cur)));
    }
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let mut f = ui.data(|d| d.get_temp::<f32>(fid)).unwrap_or(p.frac(cur));
        f = (f - resp.drag_delta().y / if fine { 800.0 } else { 200.0 }).clamp(0.0, 1.0);
        ui.data_mut(|d| d.insert_temp(fid, f));
        let s = p.step_at(f);
        return (s != cur).then_some(s);
    }
    None
}

/// Doppio clic: campo per scrivere il valore (Invio conferma, Esc annulla).
pub(crate) fn value_entry(ui: &mut Ui, resp: &egui::Response, id: Id, p: &LParam, fx: &mut AudioFx, rect: Rect) {
    let eid = id.with("entry");
    let fresh = resp.double_clicked();
    if fresh {
        ui.data_mut(|d| d.insert_temp(eid, p.text(logicpar::step(fx, p)).to_string()));
    }
    let Some(mut s) = ui.data(|d| d.get_temp::<String>(eid)) else { return };
    let r = Rect::from_center_size(rect.center(), vec2(84.0, 20.0));
    ui.painter().rect_filled(r, 4.0, Color32::from_gray(0x20));
    let te = ui.put(r.shrink(2.0), egui::TextEdit::singleline(&mut s).id(eid.with("te")).font(super::controls::bold(12.0)).horizontal_align(egui::Align::Center).frame(egui::Frame::NONE).text_color(Color32::WHITE));
    te.request_focus();
    if fresh {
        select_all(ui, eid.with("te"), &s);
    }
    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        if let Some(st) = super::controls::step_from_text(p, &s) {
            logicpar::set_step(fx, p, st);
        }
        ui.data_mut(|d| d.remove::<String>(eid));
    } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) || te.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(eid));
    } else {
        ui.data_mut(|d| d.insert_temp(eid, s));
    }
}

/// Seleziona tutto il testo di un campo appena aperto (doppio clic: in Logic si scrive subito
/// il nuovo valore al posto del vecchio).
pub(crate) fn select_all(ui: &Ui, te_id: Id, s: &str) {
    let mut st = egui::text_edit::TextEditState::load(ui.ctx(), te_id).unwrap_or_default();
    st.cursor.set_char_range(Some(egui::text_selection::CCursorRange::select_all_str(s)));
    st.store(ui.ctx(), te_id);
}

/// Pulsante del Compressor: bordo nero di 2 pt; spento grigio chiaro con testo scuro, acceso
/// scuro con testo azzurro (Platinum). Coordinate del PNG (bordo esterno).
#[allow(clippy::too_many_arguments)]
fn button(ui: &mut Ui, pt: &Painter, cx: Cx, sk: &Skin, id: Id, x0: f32, y0: f32, x1: f32, y1: f32, label: &str, on: bool, size: f32) -> egui::Response {
    let outer = Rect::from_min_max(cx.p(x0, y0 - Y0), cx.p(x1, y1 - Y0));
    let resp = ui.interact(outer, id, Sense::click());
    pt.rect_filled(outer, 3.0 * cx.s, Color32::BLACK);
    let inner = outer.shrink(2.0 * cx.s);
    if on {
        pt.rect_filled(inner, 2.0 * cx.s, rgb(0x3a, 0x3e, 0x42));
    } else {
        let mut m = egui::Mesh::default();
        let (top, bot) = (g(0xa6), g(0x92));
        m.colored_vertex(inner.left_top(), top);
        m.colored_vertex(inner.right_top(), top);
        m.colored_vertex(inner.right_bottom(), bot);
        m.colored_vertex(inner.left_bottom(), bot);
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        pt.add(m);
        pt.line_segment([inner.left_top() + vec2(1.0, 0.5), inner.right_top() + vec2(-1.0, 0.5)], Stroke::new(1.0, g(0xee)));
    }
    let fg = if on { sk.btn_on_txt } else { g(0x42) };
    let lines: Vec<&str> = label.split('\n').collect();
    let lh = size * 1.3 * cx.s;
    let y = inner.center().y - lh * (lines.len() as f32 - 1.0) * 0.5;
    for (k, l) in lines.iter().enumerate() {
        pt.text(pos2(inner.center().x, y + lh * k as f32), Align2::CENTER_CENTER, *l, font(cx, size), fg);
    }
    resp
}

fn label(pt: &Painter, cx: Cx, sk: &Skin, x: f32, y: f32, t: &str) {
    cx.text(pt, x, y - Y0, Align2::CENTER_CENTER, t, 15.0, sk.label);
}

/// Etichette della scala dei misuratori laterali: equidistanti (36 pt) da +3 a −60.
pub const METER_MARKS: [f32; 11] = [3.0, 0.0, -3.0, -6.0, -9.0, -12.0, -18.0, -24.0, -30.0, -40.0, -60.0];
const METER_TOP: f32 = 227.0;
const METER_STEP: f32 = 36.0;

/// y (PNG) di un livello sulla scala del misuratore (interpolazione fra le tacche).
pub fn meter_y(db: f32) -> f32 {
    let m = &METER_MARKS;
    let db = db.clamp(m[10], m[0]);
    let k = m.windows(2).position(|w| db >= w[1]).unwrap_or(9);
    let f = (m[k] - db) / (m[k] - m[k + 1]);
    METER_TOP + (k as f32 + f) * METER_STEP
}

/// Misuratore laterale: campo di picco (clic: azzera), barra, scala.
#[allow(clippy::too_many_arguments)]
fn side_meter(ui: &mut Ui, pt: &Painter, cx: Cx, sk: &Skin, id: Id, dx: f32, ti: usize, si: usize, wl: usize, wr: usize) {
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    let (l, r) = (audiofx::fx_read(ti, si, wl), audiofx::fx_read(ti, si, wr));
    let f = Rect::from_min_max(cx.p(38.0 + dx, 189.0 - Y0), cx.p(96.0 + dx, 213.0 - Y0));
    let resp = ui.interact(f, id, Sense::click());
    let hold_id = id.with("hold");
    // Registro mai scritto (effetto non ancora elaborato) = 0.0 esatto: nessun segnale.
    let lv = if l == 0.0 && r == 0.0 { -200.0 } else { l.max(r) };
    let mut hold = ui.data(|d| d.get_temp::<f32>(hold_id)).unwrap_or(-200.0).max(lv);
    if resp.clicked() {
        hold = -200.0;
    }
    ui.data_mut(|d| d.insert_temp(hold_id, hold));
    // Campo di picco: fondo più scuro del pannello con il bordo basso chiaro (Platinum: #203042).
    pt.rect_filled(f, 0.0, lerp(sk.pan[3], Color32::WHITE, 0.12));
    pt.rect_filled(Rect::from_min_max(f.min, f.max - vec2(0.0, 1.0 * cx.s)), 0.0, lerp(sk.pan[3], Color32::BLACK, 0.06));
    let txt = if hold < -100.0 { "-∞ dB".to_string() } else { format!("{:.1} dB", (hold * 10.0).round() / 10.0) };
    pt.text(f.center(), Align2::CENTER_CENTER, txt, super::controls::bold(13.0 * cx.s), if hold > 0.0 { rgb(0xff, 0x50, 0x40) } else { g(0xd2) });
    // Barra (9 pt) da +3 a −60.
    let bar = Rect::from_min_max(cx.p(62.0 + dx, 226.0 - Y0), cx.p(71.0 + dx, 591.0 - Y0));
    pt.rect_filled(bar, 0.0, rgb(0x19, 0x19, 0x16));
    if lv > -60.0 {
        for (lo, hi, c) in [(-60.0, -12.0, rgb(0x3c, 0xc8, 0x50)), (-12.0, 0.0, rgb(0xe8, 0xd0, 0x40)), (0.0, 3.0, rgb(0xf0, 0x40, 0x30))] {
            let top = lv.min(hi);
            if top > lo {
                pt.rect_filled(Rect::from_min_max(cx.p(63.0 + dx, meter_y(top) - Y0), cx.p(70.0 + dx, meter_y(lo) - Y0)), 0.0, c);
            }
        }
    }
    for (k, t) in METER_MARKS.iter().enumerate() {
        let y = METER_TOP + k as f32 * METER_STEP - Y0;
        let lab = if *t > 0.0 { format!("+{}", *t as i32) } else { format!("{}", *t as i32) };
        cx.text(pt, 59.0 + dx, y, Align2::RIGHT_CENTER, &lab, 10.5, sk.scale);
        pt.line_segment([cx.p(73.0 + dx, y), cx.p(79.0 + dx, y)], Stroke::new(1.0 * cx.s, sk.scale.gamma_multiply(0.7)));
    }
}

/// Tacche del VU (gradi dal centro dell'arco): misurate sul PNG.
const VU: [(f32, f32); 6] = [(-50.0, -27.4), (-30.0, -17.6), (-20.0, -8.7), (-10.0, -0.2), (-5.0, 12.6), (0.0, 27.0)];
const VU_C: (f32, f32) = (445.0, 708.5);
const VU_R: f32 = 381.0;
/// Perno dell'ago (sotto il display) e lunghezza.
const NEEDLE_P: (f32, f32) = (445.0, 521.0);

/// Angolo (gradi) sull'arco del VU per una riduzione espressa come −dB.
pub fn vu_deg(db: f32) -> f32 {
    let db = db.clamp(-50.0, 0.0);
    let k = VU.windows(2).position(|w| db <= w[1].0).unwrap_or(4);
    let (a, b) = (VU[k], VU[k + 1]);
    a.1 + (b.1 - a.1) * (db - a.0) / (b.0 - a.0)
}

/// Display centrale: VU della riduzione di guadagno (Meter) o curva + storico (Graph).
#[allow(clippy::too_many_arguments)]
fn display(ui: &mut Ui, pt: &Painter, cx: Cx, sk: &Skin, salt: Id, fx: &mut AudioFx, ti: usize, si: usize) {
    let outer = Rect::from_min_max(cx.p(150.0, 189.0 - Y0), cx.p(740.0, 419.0 - Y0));
    pt.rect_filled(outer, 2.0 * cx.s, rgb(0x12, 0x12, 0x12));
    pt.rect_filled(outer.shrink(1.0 * cx.s), 1.0 * cx.s, sk.bezel);
    pt.line_segment([outer.left_top() + vec2(2.0, 1.5) * cx.s, outer.right_top() + vec2(-2.0, 1.5) * cx.s], Stroke::new(1.0 * cx.s, g(0x49)));
    let lcd = Rect::from_min_max(cx.p(170.0, 209.0 - Y0), cx.p(720.0, 400.0 - Y0));
    let mut m = egui::Mesh::default();
    let ys = [lcd.top(), lcd.top() + lcd.height() * 0.45, lcd.bottom()];
    for (k, y) in ys.iter().enumerate() {
        m.colored_vertex(pos2(lcd.left(), *y), sk.lcd[k]);
        m.colored_vertex(pos2(lcd.right(), *y), sk.lcd[k]);
    }
    for k in 0..2u32 {
        m.add_triangle(2 * k, 2 * k + 1, 2 * k + 3);
        m.add_triangle(2 * k, 2 * k + 3, 2 * k + 2);
    }
    pt.add(m);
    pt.line_segment([lcd.left_top(), lcd.right_top()], Stroke::new(1.0 * cx.s, g(0x09)));
    // Meter | Graph (Display Select).
    let graph = step(fx, P_DISPLAY) == 1;
    let tabs = Rect::from_min_max(cx.p(325.0, 219.0 - Y0), cx.p(567.0, 247.0 - Y0));
    pt.rect_filled(tabs, 3.0 * cx.s, g(0x33));
    for (k, t) in ["Meter", "Graph"].iter().enumerate() {
        let r = Rect::from_min_max(cx.p(326.0 + k as f32 * 121.0, 220.0 - Y0), cx.p(446.0 + k as f32 * 120.0, 246.0 - Y0));
        let on = graph == (k == 1);
        pt.rect_filled(r, 2.0 * cx.s, if on { g(0x45) } else { g(0xbf) });
        pt.text(r.center(), Align2::CENTER_CENTER, *t, font(cx, 19.0), if on { g(0xd8) } else { g(0x33) });
        let resp = ui.interact(r, salt.with(("disp", k)), Sense::click());
        if resp.clicked() {
            set(fx, P_DISPLAY, if ui.input(|i| i.modifiers.alt) { lp(P_DISPLAY).def } else { k as u32 });
        }
    }
    let ink = sk.lcd_ink;
    let gr = audiofx::fx_read(ti, si, audiofx::R_GR).max(0.0);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    if graph {
        graph_view(ui, pt, cx, fx, salt, gr, ink);
        return;
    }
    let c = cx.p(VU_C.0, VU_C.1 - Y0);
    let r = VU_R * cx.s;
    let a = |db: f32| vu_deg(db).to_radians();
    pt.add(egui::Shape::line(
        (0..=60).map(|k| polar(c, r, a(-50.0) + (a(0.0) - a(-50.0)) * k as f32 / 60.0)).collect(),
        Stroke::new(2.4 * cx.s, ink),
    ));
    // Tacche: lunghe a −50, −10, −5, 0; medie a −30, −20; corte ogni dB fra −10 e 0.
    let mut ticks: Vec<(f32, f32)> = vec![(-50.0, 23.0), (-30.0, 12.0), (-20.0, 12.0), (-10.0, 23.0), (-5.0, 23.0), (0.0, 23.0)];
    ticks.extend([-9.0, -8.0, -7.0, -6.0, -4.0, -3.0, -2.0, -1.0].iter().map(|d| (*d, 9.0)));
    for (db, len) in ticks {
        pt.line_segment([polar(c, r, a(db)), polar(c, r + len * cx.s, a(db))], Stroke::new(2.0 * cx.s, ink));
    }
    for (db, x, y) in [(-50.0, 233.0, 331.0), (-30.0, 304.0, 301.0), (-20.0, 373.0, 287.0), (-10.0, 440.0, 281.0), (-5.0, 541.0, 291.0), (0.0, 648.0, 333.0)] {
        cx.text(pt, x, y - Y0, Align2::CENTER_CENTER, &format!("{}", db as i32), 19.0, ink);
    }
    // Ago: dal perno attraverso il punto dell'arco del valore (−GR).
    let piv = cx.p(NEEDLE_P.0, NEEDLE_P.1 - Y0);
    let tip_on_arc = polar(c, r, a(-gr));
    let dir = (tip_on_arc - piv).normalized();
    let len = 274.0 * cx.s;
    pt.with_clip_rect(lcd).line_segment([piv, piv + dir * len], Stroke::new(2.0 * cx.s, g(0x10)));
}

/// Vista Graph: curva di trasferimento −40…0 dB e storico della riduzione.
fn graph_view(ui: &mut Ui, pt: &Painter, cx: Cx, fx: &AudioFx, salt: Id, gr: f32, ink: Color32) {
    let sq = Rect::from_min_max(cx.p(210.0, 256.0 - Y0), cx.p(339.0, 381.0 - Y0));
    pt.rect_filled(sq, 0.0, g(0x7c));
    let x_of = |db: f32| sq.left() + sq.width() * (db + 40.0) / 40.0;
    let y_of = |db: f32| sq.bottom() - sq.height() * ((db + 40.0) / 40.0).clamp(0.0, 1.0);
    for d in [-30.0, -20.0, -10.0] {
        pt.line_segment([pos2(x_of(d), sq.top()), pos2(x_of(d), sq.bottom())], Stroke::new(1.0, g(0x6a)));
        pt.line_segment([pos2(sq.left(), y_of(d)), pos2(sq.right(), y_of(d))], Stroke::new(1.0, g(0x6a)));
    }
    let v = |i: u8| fx.get_param(i).unwrap_or(0.0);
    let (thr, ratio, knee) = (v(P_THR), v(P_RATIO), v(P_KNEE) * audiofx::COMP_KNEE_DB);
    let pts: Vec<Pos2> = (0..=80).map(|k| {
        let x = -40.0 + k as f32 * 0.5;
        pos2(x_of(x), y_of(audiofx_curve(x, thr, ratio, knee)))
    }).collect();
    // Area sotto la curva più scura.
    for w in pts.windows(2) {
        let mut m = egui::Mesh::default();
        let col = g(0x5c);
        m.colored_vertex(w[0], col);
        m.colored_vertex(w[1], col);
        m.colored_vertex(pos2(w[1].x, sq.bottom()), col);
        m.colored_vertex(pos2(w[0].x, sq.bottom()), col);
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        pt.add(m);
    }
    pt.add(egui::Shape::line(pts, Stroke::new(1.4 * cx.s, g(0x2a))));
    cx.text(pt, 205.0, 256.0 - Y0, Align2::RIGHT_CENTER, "dB", 11.0, ink);
    for (k, d) in [-10, -20, -30, -40].iter().enumerate() {
        cx.text(pt, 205.0, 286.0 + 31.0 * k as f32 - Y0, Align2::RIGHT_CENTER, &d.to_string(), 11.0, ink);
    }
    for (d, x) in [(-30, 240.0), (-20, 274.0), (-10, 306.0), (0, 339.0)] {
        cx.text(pt, x, 389.0 - Y0, Align2::CENTER_CENTER, &d.to_string(), 11.0, ink);
    }
    // Storico della riduzione (ultimi ~5 s) e barra della riduzione attuale.
    let hist = Rect::from_min_max(cx.p(351.0, 256.0 - Y0), cx.p(662.0, 381.0 - Y0));
    pt.rect_filled(hist, 0.0, g(0x95));
    let gy = |db: f32| hist.top() + hist.height() * (db / 40.0).clamp(0.0, 1.0);
    for d in [10.0, 20.0, 30.0] {
        pt.line_segment([pos2(hist.left(), gy(d)), pos2(hist.right(), gy(d))], Stroke::new(1.0, g(0x80)));
    }
    let hid = salt.with("gr_hist");
    let mut h: Vec<f32> = ui.data(|d| d.get_temp::<Vec<f32>>(hid)).unwrap_or_default();
    h.push(gr);
    let n = hist.width() as usize;
    if h.len() > n {
        h.drain(..h.len() - n);
    }
    let line: Vec<Pos2> = h.iter().enumerate().map(|(k, v)| pos2(hist.right() - (h.len() - 1 - k) as f32, gy(*v))).collect();
    if line.len() > 1 && h.iter().any(|v| *v > 0.05) {
        pt.add(egui::Shape::line(line, Stroke::new(1.2, g(0x30))));
    }
    ui.data_mut(|d| d.insert_temp(hid, h));
    let bar = Rect::from_min_max(cx.p(667.0, 256.0 - Y0), cx.p(681.0, 381.0 - Y0));
    pt.rect_filled(bar, 0.0, g(0x88));
    if gr > 0.05 {
        pt.rect_filled(Rect::from_min_max(bar.left_top(), pos2(bar.right(), gy(gr))), 0.0, g(0x40));
    }
    cx.text(pt, 685.0, 256.0 - Y0, Align2::LEFT_CENTER, "dB", 11.0, ink);
    for (k, d) in [-10, -20, -30, -40].iter().enumerate() {
        cx.text(pt, 685.0, 286.0 + 31.0 * k as f32 - Y0, Align2::LEFT_CENTER, &d.to_string(), 11.0, ink);
    }
}

/// Curva statica del compressore (gomito morbido quadratico), per il grafico.
pub fn audiofx_curve(x: f32, thr: f32, ratio: f32, knee: f32) -> f32 {
    let over = x - thr;
    if knee > 0.0 && over.abs() <= knee * 0.5 {
        x + (1.0 / ratio - 1.0) * (over + knee * 0.5).powi(2) / (2.0 * knee)
    } else if over > 0.0 {
        thr + over / ratio
    } else {
        x
    }
}

/// Fondo del pannello: sfumatura con il centro più chiaro (campionata sul PNG).
fn background(pt: &Painter, rect: Rect, sk: &Skin) {
    let [top, mid, bot, side] = sk.pan;
    let xs = [0.0, 0.5, 1.0];
    let ys = [0.0, 0.5, 1.0];
    let mut m = egui::Mesh::default();
    for y in ys {
        for x in xs {
            let base = if y == 0.0 { top } else if y == 0.5 { mid } else { bot };
            let c = if x == 0.5 { base } else { lerp(base, side, if y == 1.0 { 0.25 } else { 0.6 }) };
            m.colored_vertex(pos2(rect.left() + rect.width() * x, rect.top() + rect.height() * y), c);
        }
    }
    for r in 0..2u32 {
        for c in 0..2u32 {
            let i = r * 3 + c;
            m.add_triangle(i, i + 1, i + 4);
            m.add_triangle(i, i + 4, i + 3);
        }
    }
    pt.add(m);
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Pannello completo. `ti`/`si`: indici per le letture dal vivo.
pub fn body(ui: &mut Ui, fx: &mut AudioFx, ti: usize, si: usize, salt: Id) {
    let s = (ui.available_width() / W).min(ui.available_height() / H).clamp(0.5, 3.0);
    let s = if (s - 1.0).abs() < 0.02 { 1.0 } else { s };
    let (rect, _) = ui.allocate_exact_size(vec2(W * s, H * s), Sense::hover());
    let cx = Cx { o: rect.min, s };
    let pt = ui.painter_at(rect);
    let mode = fx.get_param(P_MODE).unwrap_or(0.0).round() as u8;
    let sk = skin(mode);
    let body_r = Rect::from_min_max(rect.min, cx.p(W, 758.0 - Y0));
    background(&pt, body_r, &sk);
    // Divisori verticali delle sezioni.
    for x in [130.0, 758.0] {
        pt.line_segment([cx.p(x + 0.5, 187.0 - Y0), cx.p(x + 0.5, 740.0 - Y0)], Stroke::new(1.0 * cx.s, lerp(sk.pan[1], Color32::WHITE, 0.10)));
    }

    // Tipi di circuito: cornice 151…741 × 110…164, pulsanti di 82 pt ogni 84.
    pt.rect_filled(Rect::from_min_max(cx.p(151.0, 110.0 - Y0), cx.p(741.0, 164.0 - Y0)), 4.0 * cx.s, Color32::BLACK);
    let ct = lp(P_MODE);
    let cur_ct = logicpar::step(fx, ct);
    for (k, (name, _)) in CIRCUITS.iter().enumerate() {
        let x = 151.0 + 84.0 * k as f32;
        let r = button(ui, &pt, cx, &sk, salt.with(("circ", k)), x, 110.0, x + 86.0, 164.0, name, cur_ct == k as u32, 13.0);
        if r.clicked() {
            logicpar::set_step(fx, ct, if ui.input(|i| i.modifiers.alt) { ct.def } else { k as u32 });
        }
    }
    // Side Chain | Output (View Select).
    let view_sc = step(fx, P_VIEW) == 0;
    pt.rect_filled(Rect::from_min_max(cx.p(806.0, 117.0 - Y0), cx.p(976.0, 154.0 - Y0)), 4.0 * cx.s, Color32::BLACK);
    for (k, (t, x)) in [("Side Chain", 806.0), ("Output", 890.0)].iter().enumerate() {
        let r = button(ui, &pt, cx, &sk, salt.with(("view", k)), *x, 117.0, x + 86.0, 154.0, t, view_sc == (k == 0), 13.0);
        if r.clicked() {
            set(fx, P_VIEW, if ui.input(|i| i.modifiers.alt) { lp(P_VIEW).def } else { k as u32 });
        }
    }

    side_meter(ui, &pt, cx, &sk, salt.with("min"), 0.0, ti, si, audiofx::R_COMP_IN_L, audiofx::R_COMP_IN_R);
    if !view_sc {
        side_meter(ui, &pt, cx, &sk, salt.with("mout"), 884.0, ti, si, audiofx::R_COMP_OUT_L, audiofx::R_COMP_OUT_R);
    }
    display(ui, &pt, cx, &sk, salt, fx, ti, si);

    // Prima fila: Threshold, Ratio, Make Up (manopole grandi), Auto Gain.
    label(&pt, cx, &sk, 245.0, 442.0, "THRESHOLD");
    let thr_ticks: Vec<f32> = (0..=10).map(|k| -50.0 + 5.0 * k as f32).collect();
    knob(ui, &pt, cx, &sk, salt, fx, P_THR, (245.5, 526.0), true, &thr_ticks, &[(-50.0, "-50"), (-40.0, "-40"), (-30.0, "-30"), (-20.0, "-20"), (-10.0, "-10"), (0.0, "0")], "dB", true);
    label(&pt, cx, &sk, 405.0, 442.0, "RATIO");
    let rl = [(1.0, "1"), (1.4, "1.4"), (2.0, "2"), (3.0, "3"), (5.0, "5"), (8.0, "8"), (12.0, "12"), (20.0, "20"), (30.0, "30")];
    knob(ui, &pt, cx, &sk, salt, fx, P_RATIO, (405.0, 526.0), true, &rl.map(|x| x.0), &rl, ":1", true);
    label(&pt, cx, &sk, 563.0, 442.0, "MAKE UP");
    let ml = [(-20.0, "-20"), (-15.0, "-15"), (-10.0, "-10"), (-5.0, "-5"), (0.0, "0"), (5.0, "5"), (10.0, "10"), (15.0, "15"), (20.0, "20"), (30.0, "30"), (40.0, "40"), (50.0, "50")];
    knob(ui, &pt, cx, &sk, salt, fx, P_MAKEUP, (563.0, 526.0), true, &ml.map(|x| x.0), &ml, "dB", true);
    label(&pt, cx, &sk, 686.0, 445.0, "AUTO GAIN");
    let ag = lp(P_AUTO_GAIN);
    let ag_cur = logicpar::step(fx, ag);
    for (k, t) in ["OFF", "0 dB", "-12 dB"].iter().enumerate() {
        let y = 466.0 + 50.0 * k as f32;
        let r = button(ui, &pt, cx, &sk, salt.with(("ag", k)), 660.0, y, 712.0, y + 37.0, t, ag_cur == k as u32, 13.0);
        if r.clicked() {
            logicpar::set_step(fx, ag, if ui.input(|i| i.modifiers.alt) { ag.def } else { k as u32 });
        }
    }
    // Seconda fila: Input Gain, Knee, Attack, Release, AUTO.
    label(&pt, cx, &sk, 67.0, 610.0, "INPUT GAIN");
    let gain_ticks: Vec<f32> = (0..=6).map(|k| -30.0 + 10.0 * k as f32).collect();
    let gain_labels = [(-30.0, "-30"), (0.0, "0"), (30.0, "30")];
    knob(ui, &pt, cx, &sk, salt, fx, P_IN_GAIN, (66.5, 683.5), false, &gain_ticks, &gain_labels, "dB", true);
    if has_knee(mode) {
        label(&pt, cx, &sk, 244.0, 610.0, "KNEE");
        let kt: Vec<f32> = (0..=10).map(|k| k as f32 / 10.0).collect();
        knob(ui, &pt, cx, &sk, salt, fx, P_KNEE, (243.5, 683.5), false, &kt, &[(0.0, "0"), (0.2, "0.2"), (0.4, "0.4"), (0.6, "0.6"), (0.8, "0.8"), (1.0, "1.0")], "", true);
    }
    if has_times(mode) {
        label(&pt, cx, &sk, 405.0, 610.0, "ATTACK");
        let al = [(0.0, "0"), (5.0, "5"), (10.0, "10"), (15.0, "15"), (20.0, "20"), (50.0, "50"), (80.0, "80"), (120.0, "120"), (160.0, "160"), (200.0, "200")];
        knob(ui, &pt, cx, &sk, salt, fx, P_ATK, (404.5, 683.5), false, &al.map(|x| x.0), &al, "ms", true);
        label(&pt, cx, &sk, 565.0, 610.0, "RELEASE");
        let rl = [(5.0, "5"), (10.0, "10"), (20.0, "20"), (50.0, "50"), (100.0, "100"), (200.0, "200"), (500.0, "500"), (1000.0, "1k"), (2000.0, "2k"), (5000.0, "5k")];
        knob(ui, &pt, cx, &sk, salt, fx, P_REL, (564.5, 683.5), false, &rl.map(|x| x.0), &rl, "ms", true);
        let ar = step(fx, P_AUTO_REL) == 1;
        let r = button(ui, &pt, cx, &sk, salt.with("autorel"), 660.0, 670.0, 712.0, 707.0, "AUTO", ar, 13.0);
        if r.clicked() {
            set(fx, P_AUTO_REL, if ui.input(|i| i.modifiers.alt) { lp(P_AUTO_REL).def } else { (!ar) as u32 });
        }
    }

    // Barra del nome.
    pt.rect_filled(Rect::from_min_max(cx.p(0.0, 758.0 - Y0), cx.p(W, 796.0 - Y0)), 0.0, g(0x26));
    cx.text(&pt, 514.0, 776.0 - Y0, Align2::CENTER_CENTER, "Compressor", 19.0, g(0xf2));

    if view_sc {
        sidechain(ui, &pt, cx, &sk, salt, fx);
    } else {
        output(ui, &pt, cx, &sk, salt, fx);
    }
}

/// Sezione Output: Limiter, Distortion, Mix, Output Gain.
fn output(ui: &mut Ui, pt: &Painter, cx: Cx, sk: &Skin, salt: Id, fx: &mut AudioFx) {
    label(pt, cx, sk, 834.0, 198.0, "LIMITER");
    let lim = step(fx, P_LIM_ON) == 1;
    let led = cx.p(876.0, 198.0 - Y0);
    pt.circle_filled(led, 7.0 * cx.s, rgb(0x0b, 0x10, 0x15));
    pt.circle_filled(led, 5.5 * cx.s, if lim { rgb(0xff, 0x30, 0x28) } else { rgb(0x50, 0x18, 0x18) });
    pt.circle_filled(led + vec2(0.0, 1.5 * cx.s), 3.0 * cx.s, if lim { rgb(0xff, 0x70, 0x60) } else { rgb(0x2f, 0x00, 0x00) });
    let r = button(ui, pt, cx, sk, salt.with("limon"), 808.0, 221.0, 860.0, 258.0, "ON", lim, 13.0);
    if r.clicked() {
        set(fx, P_LIM_ON, if ui.input(|i| i.modifiers.alt) { lp(P_LIM_ON).def } else { (!lim) as u32 });
    }
    label(pt, cx, sk, 834.0, 275.0, "THRESHOLD");
    let lt: Vec<f32> = (0..=10).map(|k| -10.0 + k as f32).collect();
    knob(ui, pt, cx, sk, salt, fx, P_LIM_THR, (834.5, 339.0), false, &lt, &[(-10.0, "-10"), (-8.0, "-8"), (-6.0, "-6"), (-4.0, "-4"), (-2.0, "-2"), (0.0, "0")], "dB", true);
    // Distortion: quattro scatti Off · Soft · Hard · Clip (−65° … +65°).
    label(pt, cx, sk, 834.0, 463.0, "DISTORTION");
    stepped(ui, pt, cx, sk, salt, fx, P_DIST, (834.5, 533.0), &[(-65.0, "Off", 786.0, 507.0), (-21.7, "Soft", 816.0, 482.0), (21.7, "Hard", 856.0, 482.0), (65.0, "Clip", 886.0, 506.0)], true);
    label(pt, cx, sk, 835.0, 610.0, "MIX");
    let mt: Vec<f32> = (0..=8).map(|k| k as f32 / 8.0).collect();
    knob(ui, pt, cx, sk, salt, fx, P_MIX, (834.5, 683.5), false, &mt, &[(0.5, "1:1")], "", true);
    cx.text(pt, 798.0, 729.0 - Y0, Align2::CENTER_CENTER, "Input", 11.5, sk.scale);
    cx.text(pt, 876.0, 729.0 - Y0, Align2::CENTER_CENTER, "Output", 11.5, sk.scale);
    label(pt, cx, sk, 950.0, 610.0, "OUTPUT GAIN");
    let gain_ticks: Vec<f32> = (0..=6).map(|k| -30.0 + 10.0 * k as f32).collect();
    knob(ui, pt, cx, sk, salt, fx, P_OUT_GAIN, (949.5, 683.5), false, &gain_ticks, &[(-30.0, "-30"), (0.0, "0"), (30.0, "30")], "dB", true);
}

/// Manopola a scatti (Distortion, Mode): posizioni con angolo ed etichetta (x, y del PNG).
#[allow(clippy::too_many_arguments)]
fn stepped(ui: &mut Ui, pt: &Painter, cx: Cx, sk: &Skin, salt: Id, fx: &mut AudioFx, i: u8, c: (f32, f32), pos: &[(f32, &str, f32, f32)], enabled: bool) {
    let p = lp(i);
    let cc = cx.p(c.0, c.1 - Y0);
    let rr = 29.0 * cx.s;
    for (deg, t, x, y) in pos {
        let a = deg.to_radians();
        pt.line_segment([polar(cc, 33.0 * cx.s, a), polar(cc, 39.0 * cx.s, a)], Stroke::new(1.6 * cx.s, sk.scale));
        cx.text(pt, *x, y - Y0, Align2::CENTER_CENTER, t, 11.5, sk.scale);
    }
    knob_body(pt, cc, rr, sk.knob, 1.0);
    let cur = logicpar::step(fx, p) as usize;
    let a = pos[cur.min(pos.len() - 1)].0.to_radians();
    pt.line_segment([polar(cc, rr * 0.60, a), polar(cc, rr * 0.92, a)], Stroke::new(2.2 * cx.s, sk.knob_ink));
    let rect = Rect::from_center_size(cc, vec2(2.0 * rr, 2.0 * rr));
    let id = salt.with(("step", i));
    let resp = ui.interact(rect, id, if enabled { Sense::click_and_drag() } else { Sense::hover() });
    if !enabled {
        return;
    }
    let resp = resp.on_hover_text(format!("{}: {}", p.name, p.text(cur as u32)));
    if let Some(s) = drag_steps(ui, &resp, id, p, cur as u32) {
        logicpar::set_step(fx, p, s);
    } else if resp.clicked() {
        // Clic: scatto successivo (come girare la manopola di uno scatto).
        logicpar::set_step(fx, p, (cur as u32 + 1) % p.steps());
    }
}

/// Sezione Side Chain (PNG `PlatinumDigital_Graph_SideChain.png`).
fn sidechain(ui: &mut Ui, pt: &Painter, cx: Cx, sk: &Skin, salt: Id, fx: &mut AudioFx) {
    label(pt, cx, sk, 890.0, 198.0, "DETECTION");
    let det = step(fx, P_SC_DET);
    let pr = step(fx, P_PEAK_RMS);
    let alt = ui.input(|i| i.modifiers.alt);
    for (k, (t, x, y, i, on)) in [("MAX", 834.0, 221.0, P_SC_DET, det == 0), ("SUM", 896.0, 221.0, P_SC_DET, det == 1), ("PEAK", 834.0, 273.0, P_PEAK_RMS, pr == 0), ("RMS", 896.0, 273.0, P_PEAK_RMS, pr == 1)].iter().enumerate() {
        if button(ui, pt, cx, sk, salt.with(("det", k)), *x, *y, x + 50.0, y + 35.0, t, *on, 12.0).clicked() {
            set(fx, *i, if alt { lp(*i).def } else { (k % 2) as u32 });
        }
    }
    label(pt, cx, sk, 890.0, 357.0, "FILTER");
    let st = step(fx, P_SC_STATE);
    for (k, (t, x)) in [("OFF", 806.0), ("LISTEN", 866.0), ("ON", 926.0)].iter().enumerate() {
        if button(ui, pt, cx, sk, salt.with(("filt", k)), *x, 380.0, x + 50.0, 415.0, t, st == k as u32, 12.0).clicked() {
            set(fx, P_SC_STATE, if alt { lp(P_SC_STATE).def } else { k as u32 });
        }
    }
    label(pt, cx, sk, 834.0, 460.0, "FREQUENCY");
    knob(ui, pt, cx, sk, salt, fx, P_SC_FREQ, (834.5, 533.0), false, &[32.703, 130.81, 523.25, 2093.0, 7902.1], &[(32.703, "32"), (130.81, "130"), (523.25, "520"), (2093.0, "2k"), (7902.1, "8k")], "Hz", true);
    label(pt, cx, sk, 950.0, 463.0, "MODE");
    stepped(ui, pt, cx, sk, salt, fx, P_SC_MODE, (950.0, 533.0), &[(-60.0, "LP", 902.0, 507.0), (-30.0, "BP", 920.0, 489.0), (0.0, "HP", 950.0, 481.0), (30.0, "ParEQ", 990.0, 489.0), (60.0, "HS", 998.0, 507.0)], true);
    label(pt, cx, sk, 835.0, 610.0, "Q");
    let qt: Vec<f32> = [0.5, 0.63, 0.79, 1.0, 1.3, 1.6, 2.0, 2.5, 3.2, 4.0, 5.0].to_vec();
    knob(ui, pt, cx, sk, salt, fx, P_SC_Q, (834.5, 683.5), false, &qt, &[(0.5, "0.5"), (5.0, "5")], "", true);
    // Gain: grigio finché il filtro è spento o il modo non ha guadagno (Par EQ, Hi Shelf).
    let gain_on = st != 0 && step(fx, P_SC_MODE) >= 3;
    label(pt, cx, sk, 950.0, 610.0, "GAIN");
    let gt: Vec<f32> = (0..=8).map(|k| -24.0 + 6.0 * k as f32).collect();
    knob(ui, pt, cx, sk, salt, fx, P_SC_GAIN, (949.5, 683.5), false, &gt, &[(-24.0, "-24"), (-12.0, "-12"), (0.0, "0"), (12.0, "12"), (24.0, "24")], "dB", gain_on);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manopole_lineari_rispetto_al_passo() {
        // Default: Threshold 60/100, Ratio 18/85, Make Up 40/110 (Compressor.json).
        let fx = AudioFx::default_of(K_COMPRESSOR);
        assert_eq!(step(&fx, P_THR), 60);
        assert_eq!(step(&fx, P_RATIO), 18);
        assert_eq!(step(&fx, P_MAKEUP), 40);
        // 0 % in basso a sinistra, 50 % a ore 12, 100 % in basso a destra (±150°).
        assert!((knob_angle(0.0).to_degrees() + 150.0).abs() < 1e-3);
        assert!(knob_angle(0.5).abs() < 1e-6);
        assert!((knob_angle(1.0).to_degrees() - 150.0).abs() < 1e-3);
        // Etichetta «2» di Ratio a ore 9 come nel PNG (passo 17 di 85).
        assert!((knob_angle(frac_of_value(P_RATIO, 2.0)).to_degrees() + 90.0).abs() < 0.5);
    }

    #[test]
    fn circuiti_attivi_corrispondono_al_motore() {
        let mut fx = AudioFx::default_of(K_COMPRESSOR);
        let ct = lp(P_MODE);
        for (k, (_, m)) in CIRCUITS.iter().enumerate() {
            logicpar::set_step(&mut fx, ct, k as u32);
            assert_eq!(fx.get_param(P_MODE).unwrap() as u8, *m);
            assert_eq!(ct.text(k as u32), CIRCUITS[k].0.replace('\n', " "));
        }
        assert!(!has_knee(4) && !has_knee(5) && !has_knee(6) && has_knee(0) && has_knee(3));
        assert!(!has_times(6) && has_times(4));
    }

    #[test]
    fn scale_dei_misuratori_e_del_vu() {
        assert_eq!(meter_y(3.0), 227.0);
        assert_eq!(meter_y(-60.0), 227.0 + 360.0);
        assert_eq!(meter_y(-12.0), 227.0 + 5.0 * 36.0);
        assert_eq!(vu_deg(0.0), 27.0);
        assert!((vu_deg(-10.0) + 0.2).abs() < 1e-4);
        assert!((vu_deg(-7.5) - 6.2).abs() < 0.05);
    }

    #[test]
    fn curva_di_trasferimento() {
        assert_eq!(audiofx_curve(-40.0, -20.0, 4.0, 0.0), -40.0);
        assert!((audiofx_curve(0.0, -20.0, 4.0, 0.0) + 15.0).abs() < 1e-4);
    }
}
