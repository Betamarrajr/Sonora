//! ChromaVerb: Editor disegnato sui PNG dell'audit (`screenshot/editor/ChromaVerb/`, finestra
//! 1028 × 796 pt, contenuto da y 90). Le coordinate di questo file sono quelle del PNG in punti;
//! `Cx` sposta l'origine di −90 in verticale.
//!
//! Misure (analisi.json + PNG 00_default/tutti_0/50/100): grafico scuro 90…539 (fondo #242a2f al
//! centro, sfumato verso #15181c ai bordi), pannello chiaro #dedede 540…759, barra del nome
//! #262626 760…796. Asse x logaritmico 20 Hz–20 kHz da x 70 a 960 (296,7 pt/decade), colonne
//! della griglia y 111…484. MAIN: Damping EQ con scala sinistra del rapporto (100 % a y 223,
//! 2,665 pt/% sotto, 0,61 pt/% sopra: 200 % a 162) e destra del tempo (Decay × rapporto);
//! curve grigie delle bande, curva arancio #ff6744 (somma degli scostamenti, vedi
//! `ChromaVerbParams::damping_ratio`), punti grigi r 5,5. DETAILS: Output EQ ±24 dB (0 a y 328,
//! 5,71 pt/dB), icone delle bande a y 155, OUTPUT EQ con pulsante di accensione.
//! Manopole: piccole r 34,5 (Attack 94,5/646,5, Size 214,5, Density 334,5, Distance 703,5),
//! grande r 42 (Decay 511/654); corsa ±150° lineare sul passo, anello grigio 2 pt, arco
//! arancio 4,5 pt da −150° all'indice, indice arancio chiaro dal centro. Fader: cappuccio 30 × 10
//! con linea arancio, binario grigio 2 pt e riempimento arancio 4 pt, 0 % a y 736, 100 % a 611.
//!
//! Comportamento (manuale Effects pp. 310–316): punti del Damping EQ: trascinamento orizzontale
//! = frequenza, verticale = rapporto, ⌥⌘ verticale = Q, ⌥-clic = default della banda. Output EQ:
//! stessi gesti (guadagno in verticale; tagli: Q), clic sull'icona = banda accesa/spenta, i campi
//! della banda scelta sotto il grafico. Manopole, fader e campi: trascinamento verticale
//! (Maiusc fine), ⌥-clic = default, doppio clic = si scrive il valore.

use super::Cx;
use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, FontId, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui};
use engine::audiofx::AudioFx;
use engine::effects::reverb::ChromaVerbParams;
use engine::logicpar::{self, LParam};
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering};

pub const W: f32 = 1028.0;
pub const H: f32 = 706.0;
const Y0: f32 = 90.0;

/// Istanza mono (traccia audio mono, come «Audio 1» nei PNG): Width e Mono Maker disattivi.
pub static MONO: AtomicBool = AtomicBool::new(false);

pub const ORANGE: Color32 = Color32::from_rgb(0xff, 0x67, 0x44);
const ORANGE_IDX: Color32 = Color32::from_rgb(0xfa, 0xad, 0x9c);
const PANEL: Color32 = Color32::from_gray(0xde);
const NAMEBAR: Color32 = Color32::from_gray(0x26);
const LABEL: Color32 = Color32::from_gray(0x26);
const RING: Color32 = Color32::from_gray(0x8a);
const SEP: Color32 = Color32::from_gray(0xbd);
const GRID_TXT: Color32 = Color32::from_rgb(0x4e, 0x52, 0x56);
const DOT: Color32 = Color32::from_rgb(0x79, 0x7c, 0x7f);
const BAND_CURVE: Color32 = Color32::from_rgb(0x62, 0x66, 0x69);
const TAB_ON: Color32 = Color32::from_rgb(0x12, 0x16, 0x18);
const TAB_OFF: Color32 = Color32::from_rgb(0x21, 0x24, 0x29);
const TAB_TXT: Color32 = Color32::from_rgb(0xa7, 0xa9, 0xaa);
/// Colori delle sei bande dell'Output EQ (icone del PNG DETAILS): taglio basso grigio, shelf
/// basso arancio, picco basso verde, picco alto azzurro, shelf alto viola, taglio alto magenta.
pub const BAND_COLORS: [Color32; 6] = [
    Color32::from_rgb(0x77, 0x7a, 0x7d),
    Color32::from_rgb(0xe5, 0x86, 0x00),
    Color32::from_rgb(0x00, 0xcc, 0x00),
    Color32::from_rgb(0x5c, 0xcb, 0xff),
    Color32::from_rgb(0xc2, 0x85, 0xff),
    Color32::from_rgb(0xe5, 0x00, 0x99),
];
const BAND_ICON_X: [f32; 6] = [93.5, 250.0, 427.0, 594.0, 760.0, 917.5];
const BANDS: [&str; 6] = ["Low Cut", "Low Shelf", "Low Peak", "High Peak", "High Shelf", "High Cut"];
const DAMP: [&str; 4] = ["Damping Low Shelf", "Damping Low Peak", "Damping High Peak", "Damping High Shelf"];

pub fn lp(name: &str) -> &'static LParam {
    logicpar::CHROMAVERB.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("parametro {name}"))
}

fn step(fx: &AudioFx, p: &LParam) -> u32 {
    logicpar::step(fx, p)
}

fn set(fx: &mut AudioFx, p: &LParam, s: u32) {
    logicpar::set_step(fx, p, s);
}

/// Parametri del motore (per curve e grafico).
pub fn params_of(fx: &AudioFx) -> ChromaVerbParams {
    let mut p = ChromaVerbParams::default();
    let g = |i: u8, d: f32| fx.get_param(i).unwrap_or(d);
    p.decay = g(6, p.decay);
    p.damp_low_freq = g(21, p.damp_low_freq);
    p.damp_low_ratio = g(22, p.damp_low_ratio);
    p.damp_low_q = g(23, p.damp_low_q);
    p.damp_high_freq = g(24, p.damp_high_freq);
    p.damp_high_ratio = g(25, p.damp_high_ratio);
    p.damp_high_q = g(26, p.damp_high_q);
    p.eq_on = g(27, 1.0) >= 0.5;
    p.eq1_freq = g(28, p.eq1_freq);
    p.eq2_freq = g(29, p.eq2_freq);
    p.eq2_gain = g(30, p.eq2_gain);
    p.eq3_freq = g(31, p.eq3_freq);
    p.eq3_gain = g(32, p.eq3_gain);
    p.eq3_q = g(33, p.eq3_q);
    p.eq4_freq = g(34, p.eq4_freq);
    p.eq4_gain = g(35, p.eq4_gain);
    p.eq4_q = g(36, p.eq4_q);
    p.eq5_freq = g(37, p.eq5_freq);
    p.eq5_gain = g(38, p.eq5_gain);
    p.eq6_freq = g(39, p.eq6_freq);
    for i in 0..19 {
        if let Some(v) = fx.get_param(40 + i as u8) {
            p.ext.set(i, v);
        }
    }
    p
}

// ── Geometria ──

pub fn freq_x(hz: f32) -> f32 {
    70.0 + 296.7 * (hz.max(1.0) / 20.0).log10()
}
pub fn x_freq(x: f32) -> f32 {
    20.0 * 10f32.powf((x - 70.0) / 296.7)
}
/// y del rapporto del Damping EQ (100 % a 223; 2,665 pt/% sotto, 0,61 pt/% sopra).
pub fn ratio_y(r: f32) -> f32 {
    if r >= 1.0 { 223.0 - 61.0 * (r - 1.0) } else { 223.0 + 266.5 * (1.0 - r) }
}
pub fn y_ratio(y: f32) -> f32 {
    if y <= 223.0 { 1.0 + (223.0 - y) / 61.0 } else { 1.0 - (y - 223.0) / 266.5 }
}
/// y del guadagno dell'Output EQ (0 dB a 328, +24 a 191).
pub fn db_y(db: f32) -> f32 {
    328.0 - db * (137.0 / 24.0)
}
pub fn y_db(y: f32) -> f32 {
    (328.0 - y) * 24.0 / 137.0
}
/// Angolo dell'indice (gradi da ore 12, orario) per la frazione del passo: ±150°.
pub fn knob_deg(f: f32) -> f32 {
    -150.0 + 300.0 * f.clamp(0.0, 1.0)
}
fn polar(c: Pos2, r: f32, deg: f32) -> Pos2 {
    let a = (deg - 90.0).to_radians();
    pos2(c.x + r * a.cos(), c.y + r * a.sin())
}
/// y del cappuccio dei fader per la frazione 0–1.
pub fn fader_y(f: f32) -> f32 {
    736.0 - 125.0 * f.clamp(0.0, 1.0)
}
/// Frazione del fader di Width (0…150 %, lineare: 100 % al 66,7 %, come il PNG).
pub fn width_frac(w: f32) -> f32 {
    w.clamp(0.0, 150.0) / 150.0
}

fn arc_pts(c: Pos2, r: f32, d0: f32, d1: f32) -> Vec<Pos2> {
    let n = (((d1 - d0).abs() / 4.0).ceil() as usize).max(2);
    (0..=n).map(|k| polar(c, r, d0 + (d1 - d0) * k as f32 / n as f32)).collect()
}

// ── Disegno ──

fn background(pt: &Painter, cx: Cx) {
    let r = Rect::from_min_max(cx.p(0.0, 0.0), cx.p(W, 540.0 - Y0));
    // Profilo verticale al centro (PNG, x 200…900).
    let stops: [(f32, (u8, u8, u8)); 15] = [
        (90.0, (21, 24, 28)), (108.0, (24, 27, 31)), (124.0, (26, 30, 34)), (140.0, (28, 33, 37)), (156.0, (31, 36, 41)),
        (172.0, (33, 38, 44)), (188.0, (36, 42, 47)), (436.0, (36, 42, 47)), (444.0, (35, 41, 46)), (460.0, (33, 38, 43)),
        (476.0, (30, 35, 39)), (492.0, (28, 33, 36)), (508.0, (26, 30, 34)), (524.0, (23, 27, 30)), (540.0, (21, 24, 28)),
    ];
    let mut m = egui::Mesh::default();
    for (i, (y, c)) in stops.iter().enumerate() {
        let yy = cx.p(0.0, y - Y0).y;
        let c = Color32::from_rgb(c.0, c.1, c.2);
        m.colored_vertex(pos2(r.left(), yy), c);
        m.colored_vertex(pos2(r.right(), yy), c);
        if i > 0 {
            let b = (i as u32 - 1) * 2;
            m.add_triangle(b, b + 1, b + 2);
            m.add_triangle(b + 1, b + 2, b + 3);
        }
    }
    pt.add(m);
    // Vignettatura laterale: −15 livelli ai bordi, nulla da x 105 e fino a 930.
    for (x0, x1, left) in [(0.0, 105.0, true), (925.0, W, false)] {
        let mut m = egui::Mesh::default();
        let (a, b) = (cx.p(x0, 0.0), cx.p(x1, 540.0 - Y0));
        let dark = Color32::from_black_alpha(105);
        let (cl, cr) = if left { (dark, Color32::TRANSPARENT) } else { (Color32::TRANSPARENT, dark) };
        m.colored_vertex(pos2(a.x, a.y), cl);
        m.colored_vertex(pos2(b.x, a.y), cr);
        m.colored_vertex(pos2(a.x, b.y), cl);
        m.colored_vertex(pos2(b.x, b.y), cr);
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 2, 3);
        pt.add(m);
    }
    pt.rect_filled(Rect::from_min_max(cx.p(0.0, 540.0 - Y0), cx.p(W, 760.0 - Y0)), 0.0, PANEL);
    pt.rect_filled(Rect::from_min_max(cx.p(0.0, 760.0 - Y0), cx.p(W, H)), 0.0, NAMEBAR);
    cx.text(pt, W / 2.0, 775.0 - Y0, Align2::CENTER_CENTER, "ChromaVerb", 18.0, Color32::from_gray(0xf2));
}

/// Griglia delle frequenze (colonne 2…9 × 10^k, y 111…484) ed etichette sotto.
fn freq_grid(pt: &Painter, cx: Cx) {
    let col = Color32::from_white_alpha(12);
    let mut f = 20.0f32;
    let mut dec = 10.0f32;
    while f <= 20000.5 {
        let x = freq_x(f).round() + 0.5;
        pt.line_segment([cx.p(x, 111.0 - Y0), cx.p(x, 484.0 - Y0)], Stroke::new(cx.s, col));
        f += dec;
        if f >= dec * 10.0 - 0.5 {
            dec *= 10.0;
        }
    }
    for (hz, t) in [(20.0, "20"), (30.0, "30"), (40.0, "40"), (50.0, "50"), (60.0, "60"), (80.0, "80"), (100.0, "100"), (200.0, "200"), (300.0, "300"), (400.0, "400"), (600.0, "600"), (800.0, "800"), (1000.0, "1k"), (2000.0, "2k"), (3000.0, "3k"), (4000.0, "4k"), (6000.0, "6k"), (8000.0, "8k"), (10000.0, "10k"), (20000.0, "20k")] {
        cx.text(pt, freq_x(hz), 483.0 - Y0, Align2::CENTER_CENTER, t, 10.0, GRID_TXT);
    }
}

fn hline(pt: &Painter, cx: Cx, y: f32, x0: f32, x1: f32, c: Color32) {
    pt.line_segment([cx.p(x0, y + 0.5 - Y0), cx.p(x1, y + 0.5 - Y0)], Stroke::new(cx.s, c));
}

/// Corpo bianco della manopola, anello grigio, arco arancio fino all'indice e indice.
fn knob_draw(pt: &Painter, cx: Cx, c: (f32, f32), r: f32, f: f32, enabled: bool) {
    let cc = cx.p(c.0, c.1 - Y0);
    let rr = r * cx.s;
    let a = knob_deg(f);
    let fade = |col: Color32| if enabled { col } else { crate::theme::mix(col, PANEL, 0.55) };
    // Ombra morbida sotto.
    pt.circle_filled(cc + vec2(0.0, 1.5 * cx.s), rr - 1.0 * cx.s, Color32::from_black_alpha(40));
    // Corpo: sfumatura 245 in alto → 235 in basso.
    let body = rr - 2.0 * cx.s;
    let mut m = egui::Mesh::default();
    m.colored_vertex(cc, fade(Color32::from_gray(240)));
    let n = 48;
    for k in 0..=n {
        let t = k as f32 / n as f32 * 360.0;
        let p = polar(cc, body, t);
        let lum = 240.0 + 5.0 * (t.to_radians().cos());
        m.colored_vertex(p, fade(Color32::from_gray(lum as u8)));
    }
    for k in 0..n {
        m.add_triangle(0, k + 1, k + 2);
    }
    pt.add(m);
    // Anello grigio sottile con apertura in basso.
    pt.add(Shape::line(arc_pts(cc, rr - 1.0 * cx.s, -150.0, 150.0), Stroke::new(2.0 * cx.s, fade(RING))));
    // Arco arancio spesso dall'inizio corsa all'indice.
    if f > 0.001 {
        pt.add(Shape::line(arc_pts(cc, rr + 0.75 * cx.s, -150.0, a), Stroke::new(4.5 * cx.s, fade(ORANGE))));
    }
    pt.line_segment([cc, polar(cc, body - 1.0 * cx.s, a)], Stroke::new(1.3 * cx.s, fade(ORANGE_IDX)));
}

/// Etichetta (nero, 15 pt) e valore (arancio: numero 18 pt, unità 14 pt) centrati in `x`.
fn title_value(ui: &Ui, pt: &Painter, cx: Cx, x: f32, label: &str, value: &str, enabled: bool) -> Rect {
    let lc = if enabled { LABEL } else { Color32::from_gray(0x96) };
    let vc = if enabled { ORANGE } else { crate::theme::mix(ORANGE, PANEL, 0.55) };
    if !label.is_empty() {
        cx.text(pt, x, 568.0 - Y0, Align2::CENTER_CENTER, label, 15.0, lc);
    }
    value_text(ui, pt, cx, x, 591.0, value, vc)
}

/// Testo di un valore con l'unità più piccola («1.10 s»); restituisce il rettangolo occupato.
fn value_text(ui: &Ui, pt: &Painter, cx: Cx, x: f32, y: f32, value: &str, col: Color32) -> Rect {
    let (num, unit) = match value.rfind(' ') {
        Some(i) if value[i + 1..].chars().all(|c| c.is_alphabetic() || c == '%') => (&value[..i], &value[i + 1..]),
        _ => (value, ""),
    };
    let fnum = cx.font(18.0);
    let fu = cx.font(14.0);
    let nw = ui.fonts_mut(|f| f.layout_no_wrap(num.to_string(), fnum.clone(), col).size().x);
    let uw = if unit.is_empty() { 0.0 } else { ui.fonts_mut(|f| f.layout_no_wrap(unit.to_string(), fu.clone(), col).size().x) + 4.0 * cx.s };
    let c = cx.p(x, y - Y0);
    let x0 = c.x - (nw + uw) / 2.0;
    pt.text(pos2(x0, c.y), Align2::LEFT_CENTER, num, fnum, col);
    if !unit.is_empty() {
        pt.text(pos2(x0 + nw + 4.0 * cx.s, c.y + 1.0 * cx.s), Align2::LEFT_CENTER, unit, fu, col);
    }
    Rect::from_center_size(c, vec2((nw + uw).max(40.0 * cx.s), 20.0 * cx.s))
}

/// Manopola legata a un parametro: trascinamento, ⌥-clic, doppio clic sul valore.
fn knob(ui: &mut Ui, pt: &Painter, cx: Cx, salt: Id, fx: &mut AudioFx, name: &str, label: &str, c: (f32, f32), r: f32) {
    let p = lp(name);
    let cur = step(fx, p);
    knob_draw(pt, cx, c, r, p.frac(cur), true);
    let vr = title_value(ui, pt, cx, c.0, label, p.text(cur), true);
    let id = salt.with(name);
    let rect = Rect::from_center_size(cx.p(c.0, c.1 - Y0), vec2(2.0 * r * cx.s, 2.0 * r * cx.s));
    let resp = ui.interact(rect, id, Sense::click_and_drag()).on_hover_text(format!("{}: {}", p.name, p.text(cur)));
    if let Some(s) = super::comp::drag_steps(ui, &resp, id, p, cur) {
        set(fx, p, s);
    }
    super::comp::value_entry(ui, &resp, id, p, fx, rect);
    value_field(ui, salt.with((name, "v")), fx, p, vr);
}

/// Valore scritto sopra un controllo: trascinamento verticale, ⌥-clic, doppio clic = si scrive.
fn value_field(ui: &mut Ui, id: Id, fx: &mut AudioFx, p: &LParam, r: Rect) {
    let cur = step(fx, p);
    let resp = ui.interact(r, id, Sense::click_and_drag());
    if let Some(s) = super::comp::drag_steps(ui, &resp, id, p, cur) {
        set(fx, p, s);
    }
    super::comp::value_entry(ui, &resp, id, p, fx, r);
}

/// Fader verticale (Dry, Wet, Mod Speed…): cappuccio 30 × 10, binario e riempimento.
fn fader(ui: &mut Ui, pt: &Painter, cx: Cx, salt: Id, fx: &mut AudioFx, name: &str, label: &str, x: f32, enabled: bool, sqrt: bool) {
    let p = lp(name);
    let cur = step(fx, p);
    let f = if sqrt { width_frac(p.value(cur)) } else { p.frac(cur) };
    let fade = |col: Color32| if enabled { col } else { crate::theme::mix(col, PANEL, 0.55) };
    let vr = title_value(ui, pt, cx, x, label, p.text(cur), enabled);
    let y = fader_y(f);
    // Binario grigio 2 pt (x, x+1) sopra il cappuccio, riempimento arancio 4 pt sotto.
    let tx = x - 0.5;
    pt.rect_filled(Rect::from_min_max(cx.p(tx - 1.0, 611.0 - Y0), cx.p(tx + 1.0, 736.0 - Y0)), 0.0, fade(Color32::from_gray(0x85)));
    pt.rect_filled(Rect::from_min_max(cx.p(tx - 2.0, y - Y0), cx.p(tx + 2.0, 736.0 - Y0)), 0.0, fade(ORANGE));
    let cap = Rect::from_min_max(cx.p(x - 15.0, y - 4.5 - Y0), cx.p(x + 15.0, y + 5.5 - Y0));
    pt.rect_filled(cap.translate(vec2(0.0, 1.0 * cx.s)), 1.0 * cx.s, fade(Color32::from_gray(200)));
    let mut m = egui::Mesh::default();
    m.colored_vertex(cap.left_top(), fade(Color32::from_gray(243)));
    m.colored_vertex(cap.right_top(), fade(Color32::from_gray(243)));
    m.colored_vertex(cap.left_bottom(), fade(Color32::from_gray(235)));
    m.colored_vertex(cap.right_bottom(), fade(Color32::from_gray(235)));
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    pt.add(m);
    pt.line_segment([cap.left_top() + vec2(0.0, 0.5), cap.right_top() + vec2(0.0, 0.5)], Stroke::new(cx.s, fade(Color32::WHITE)));
    pt.line_segment([cx.p(x - 11.0, y + 0.5 - Y0), cx.p(x + 11.0, y + 0.5 - Y0)], Stroke::new(1.2 * cx.s, fade(ORANGE)));
    if !enabled {
        return;
    }
    let id = salt.with(name);
    let area = Rect::from_min_max(cx.p(x - 16.0, 604.0 - Y0), cx.p(x + 16.0, 744.0 - Y0));
    let resp = ui.interact(area, id, Sense::click_and_drag()).on_hover_text(format!("{}: {}", p.name, p.text(cur)));
    if resp.clicked() && ui.input(|i| i.modifiers.alt) {
        set(fx, p, p.def);
    } else if resp.dragged() {
        let fid = id.with("f");
        if resp.drag_started() {
            ui.data_mut(|d| d.insert_temp(fid, f));
        }
        let fine = ui.input(|i| i.modifiers.shift);
        let mut g = ui.data(|d| d.get_temp::<f32>(fid)).unwrap_or(f);
        g = (g - resp.drag_delta().y / (125.0 * cx.s) / if fine { 4.0 } else { 1.0 }).clamp(0.0, 1.0);
        ui.data_mut(|d| d.insert_temp(fid, g));
        let s = if sqrt { p.step_of(g * g * 200.0) } else { p.step_at(g) };
        set(fx, p, s);
    }
    value_field(ui, salt.with((name, "v")), fx, p, vr);
}

/// Pulsante chiaro del pannello (nota, Freeze): bordo bianco in alto, ombra sotto.
fn light_button(ui: &mut Ui, pt: &Painter, cx: Cx, id: Id, r: (f32, f32, f32, f32), on: bool) -> (Rect, egui::Response) {
    let rect = Rect::from_min_max(cx.p(r.0, r.1 - Y0), cx.p(r.2, r.3 - Y0));
    pt.rect_filled(rect.translate(vec2(0.0, 1.0 * cx.s)), 4.0 * cx.s, Color32::from_gray(200));
    if on {
        pt.rect_filled(rect, 4.0 * cx.s, ORANGE);
    } else {
        let mut m = egui::Mesh::default();
        m.colored_vertex(rect.left_top(), Color32::from_gray(243));
        m.colored_vertex(rect.right_top(), Color32::from_gray(243));
        m.colored_vertex(rect.left_bottom(), Color32::from_gray(234));
        m.colored_vertex(rect.right_bottom(), Color32::from_gray(234));
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 2, 3);
        pt.add(m);
        pt.line_segment([rect.left_top() + vec2(3.0, 0.5), rect.right_top() + vec2(-3.0, 0.5)], Stroke::new(cx.s, Color32::WHITE));
    }
    (rect, ui.interact(rect, id, Sense::click()))
}

/// Nota da croma disegnata (testa ovale, gambo, cediglia).
pub(crate) fn note_glyph(pt: &Painter, c: Pos2, s: f32, col: Color32) {
    let head = c + vec2(-2.5 * s, 5.0 * s);
    pt.add(Shape::ellipse_filled(head, vec2(4.2 * s, 3.2 * s), col));
    let top = pos2(head.x + 3.6 * s, c.y - 8.0 * s);
    pt.line_segment([pos2(top.x, head.y), top], Stroke::new(1.4 * s, col));
    pt.add(Shape::line(vec![top, top + vec2(2.5 * s, 3.0 * s), top + vec2(4.5 * s, 6.5 * s)], Stroke::new(1.4 * s, col)));
}

fn sync_button(ui: &mut Ui, pt: &Painter, cx: Cx, salt: Id, fx: &mut AudioFx, name: &str, r: (f32, f32, f32, f32)) {
    let p = lp(name);
    let on = step(fx, p) == 1;
    let (rect, resp) = light_button(ui, pt, cx, salt.with(name), r, on);
    note_glyph(pt, rect.center(), cx.s, if on { Color32::WHITE } else { Color32::from_gray(0x8e) });
    if resp.on_hover_text(p.name).clicked() {
        set(fx, p, if ui.input(|i| i.modifiers.alt) { p.def } else { (!on) as u32 });
    }
}

fn sep(pt: &Painter, cx: Cx, x: f32) {
    pt.line_segment([cx.p(x + 0.5, 551.0 - Y0), cx.p(x + 0.5, 750.0 - Y0)], Stroke::new(cx.s, SEP));
}

// ── Damping EQ (MAIN) ──

fn damping_graph(ui: &mut Ui, pt: &Painter, cx: Cx, salt: Id, fx: &mut AudioFx) {
    let cp = params_of(fx);
    freq_grid(pt, cx);
    // Righe del rapporto e scale.
    let row = Color32::from_white_alpha(12);
    for (r, t) in [(2.0, "200%"), (1.0, "100%"), (0.8, "80%"), (0.6, "60%"), (0.4, "40%"), (0.2, "20%")] {
        let y = ratio_y(r);
        if r != 1.0 {
            hline(pt, cx, y.round() - 0.5, 21.0, 1001.0, if r == 2.0 { Color32::from_white_alpha(8) } else { row });
        }
        cx.text(pt, 46.0, y - Y0, Align2::RIGHT_CENTER, t, 9.5, GRID_TXT);
        let d = cp.decay_s(120.0) * r;
        cx.text(pt, 981.0, y - Y0, Align2::LEFT_CENTER, &format!("{d:.1} s"), 9.5, GRID_TXT);
    }
    hline(pt, cx, 222.5, 0.0, W, Color32::from_white_alpha(18));
    hline(pt, cx, 222.5, 70.0, 960.0, Color32::from_rgb(0x7d, 0x81, 0x84));
    let g = Rect::from_min_max(cx.p(70.0, 150.0 - Y0), cx.p(960.0, 470.0 - Y0));
    let gp = pt.with_clip_rect(g);
    let xs: Vec<f32> = (0..=445).map(|k| 70.0 + k as f32 * 2.0).collect();
    for k in 0..4 {
        let pts: Vec<Pos2> = xs.iter().map(|&x| cx.p(x, ratio_y(cp.damping_band_ratio(k, x_freq(x))) - Y0)).collect();
        gp.add(Shape::line(pts, Stroke::new(cx.s, BAND_CURVE)));
    }
    let pts: Vec<Pos2> = xs.iter().map(|&x| cx.p(x, ratio_y(cp.damping_ratio(x_freq(x))) - Y0)).collect();
    gp.add(Shape::line(pts, Stroke::new(2.5 * cx.s, ORANGE)));
    // Punti delle bande: trascinamento (frequenza/rapporto, ⌥⌘ = Q), ⌥-clic = default.
    for (k, b) in DAMP.iter().enumerate() {
        let (pf, pr, pq) = (lp(&format!("{b} Freq")), lp(&format!("{b} Ratio")), lp(&format!("{b} Q")));
        let (sf, sr, sq) = (step(fx, pf), step(fx, pr), step(fx, pq));
        let c = cx.p(freq_x(pf.value(sf)), ratio_y(pr.value(sr)) - Y0);
        pt.circle_filled(c, 5.5 * cx.s, DOT);
        let id = salt.with(("damp", k));
        let resp = ui
            .interact(Rect::from_center_size(c, vec2(14.0 * cx.s, 14.0 * cx.s)), id, Sense::click_and_drag())
            .on_hover_text(format!("{}\n{}  {}  Q {}", b, pf.text(sf), pr.text(sr), pq.text(sq)));
        let m = ui.input(|i| i.modifiers);
        if resp.clicked() && m.alt {
            set(fx, pf, pf.def);
            set(fx, pr, pr.def);
            set(fx, pq, pq.def);
        } else if resp.dragged() {
            let d = resp.drag_delta() / cx.s;
            let acc = id.with("acc");
            let mut a: Vec2D = ui.data(|dd| dd.get_temp(acc)).unwrap_or_default();
            if resp.drag_started() {
                a = Vec2D { x: freq_x(pf.value(sf)), y: ratio_y(pr.value(sr)), q: pq.frac(sq) };
            }
            if m.alt && m.command {
                a.q = (a.q - d.y / 200.0).clamp(0.0, 1.0);
                set(fx, pq, pq.step_at(a.q));
            } else {
                a.x = (a.x + d.x).clamp(70.0, 960.0);
                a.y = (a.y + d.y).clamp(ratio_y(2.0), ratio_y(0.1));
                set(fx, pf, pf.step_of(x_freq(a.x)));
                set(fx, pr, pr.step_of(y_ratio(a.y)));
            }
            ui.data_mut(|dd| dd.insert_temp(acc, a));
        }
    }
    // Pulsante del visualizzatore (in basso a destra).
    let p = lp("Visualizer");
    let on = step(fx, p) == 1;
    let r = Rect::from_min_max(cx.p(939.0, 503.0 - Y0), cx.p(975.0, 531.0 - Y0));
    pt.rect_filled(r, 4.0 * cx.s, Color32::from_rgb(14, 17, 19));
    let col = if on { ORANGE } else { Color32::from_gray(0x60) };
    for ring in 0..3 {
        let rr = (3.0 + 3.2 * ring as f32) * cx.s;
        let n = 4 + ring * 4;
        for j in 0..n {
            let a = j as f32 / n as f32 * 360.0 + ring as f32 * 20.0;
            pt.circle_filled(polar(r.center(), rr, a), 0.9 * cx.s, col);
        }
    }
    let resp = ui.interact(r, salt.with("vis"), Sense::click()).on_hover_text(p.name);
    if resp.clicked() {
        set(fx, p, if ui.input(|i| i.modifiers.alt) { p.def } else { (!on) as u32 });
    }
}

#[derive(Clone, Copy, Default)]
struct Vec2D {
    x: f32,
    y: f32,
    q: f32,
}

// ── Output EQ (DETAILS) ──

fn band_names(k: usize) -> (&'static LParam, &'static LParam, Option<&'static LParam>, &'static LParam) {
    let b = BANDS[k];
    let on = lp(&format!("{b} On/Off"));
    let f = lp(&format!("{b} Freq"));
    let g = if k == 0 || k == 5 { None } else { Some(lp(&format!("{b} Gain"))) };
    let q = lp(&format!("{b} Q"));
    (on, f, g, q)
}

/// Icona della banda (disegnata da zero, forme del PNG DETAILS).
fn band_icon(pt: &Painter, cx: Cx, k: usize, col: Color32) {
    let c = cx.p(BAND_ICON_X[k], 155.0 - Y0);
    let s = cx.s;
    let st = Stroke::new(1.3 * s, col);
    let p = |x: f32, y: f32| c + vec2(x * s, y * s);
    match k {
        0 => {
            pt.add(Shape::line(vec![p(-9.5, 6.5), p(-1.0, -5.5), p(9.5, -5.5)], st));
        }
        5 => {
            pt.add(Shape::line(vec![p(-9.5, -5.5), p(1.0, -5.5), p(9.5, 6.5)], st));
        }
        1 => {
            pt.add(Shape::line(vec![p(-12.0, -6.0), p(-1.0, -6.0), p(5.0, 0.0), p(-1.0, 6.0), p(-12.0, 6.0)], st));
            pt.line_segment([p(5.0, 0.0), p(12.0, 0.0)], st);
        }
        4 => {
            pt.add(Shape::line(vec![p(12.0, -6.0), p(1.0, -6.0), p(-5.0, 0.0), p(1.0, 6.0), p(12.0, 6.0)], st));
            pt.line_segment([p(-5.0, 0.0), p(-12.0, 0.0)], st);
        }
        _ => {
            pt.add(Shape::closed_line(vec![p(-8.0, 0.0), p(0.0, -8.0), p(8.0, 0.0), p(0.0, 8.0)], st));
            pt.line_segment([p(-15.0, 0.0), p(-8.0, 0.0)], st);
            pt.line_segment([p(8.0, 0.0), p(15.0, 0.0)], st);
        }
    };
}

/// Risposta dell'Output EQ disegnata da Logic: quella digitale a 48 kHz (PNG DETAILS: il High
/// Cut a 10,4 kHz 12 dB/ott scende a −13 dB a 15,8 kHz; il prototipo analogico darebbe −8 dB).
pub fn output_db48(cp: &ChromaVerbParams, hz: f32) -> f32 {
    cp.output_bands().iter().filter(|b| b.on).map(|b| engine::chaneq::band_coeffs(b, 48000.0).iter().map(|c| c.mag_db(hz.min(23900.0), 48000.0)).sum::<f32>()).sum()
}

/// Punto di controllo della banda nel grafico (tagli: sul −3 dB alla frequenza).
fn band_point(fx: &AudioFx, cp: &ChromaVerbParams, k: usize) -> Pos2 {
    let (_, f, g, _) = band_names(k);
    let hz = f.value(step(fx, f));
    let db = match g {
        Some(g) => g.value(step(fx, g)),
        None => engine::chaneq::band_analog_db(&cp.output_bands()[k], hz),
    };
    pos2(freq_x(hz), db_y(db))
}

fn output_graph(ui: &mut Ui, pt: &Painter, cx: Cx, salt: Id, fx: &mut AudioFx) {
    let cp = params_of(fx);
    freq_grid(pt, cx);
    let row = Color32::from_white_alpha(12);
    for k in 0..=12 {
        let db = 24.0 - 4.0 * k as f32;
        let y = db_y(db);
        let t = if db > 0.0 { format!("+{:>2}", db as i32).replace("+ ", "+ ") } else if db < 0.0 { format!("-{:>2}", -db as i32) } else { "0".into() };
        let t = t.replace("+ 4", "+ 4").replace("+ 8", "+ 8");
        if db != 0.0 {
            hline(pt, cx, y.round() - 0.5, 21.0, 1001.0, row);
        }
        cx.text(pt, 45.0, y - Y0, Align2::RIGHT_CENTER, &t, 9.5, GRID_TXT);
        cx.text(pt, 981.0, y - Y0, Align2::LEFT_CENTER, &t, 9.5, GRID_TXT);
    }
    cx.text(pt, 36.0, 177.0 - Y0, Align2::CENTER_CENTER, "+", 9.5, GRID_TXT);
    cx.text(pt, 36.0, 480.0 - Y0, Align2::CENTER_CENTER, "–", 9.5, GRID_TXT);
    cx.text(pt, 990.0, 177.0 - Y0, Align2::CENTER_CENTER, "+", 9.5, GRID_TXT);
    cx.text(pt, 990.0, 480.0 - Y0, Align2::CENTER_CENTER, "–", 9.5, GRID_TXT);
    hline(pt, cx, 327.5, 70.0, 960.0, Color32::from_rgb(0x5e, 0x67, 0x64));
    hline(pt, cx, 328.5, 70.0, 960.0, Color32::from_rgb(0x4d, 0x52, 0x55));
    // Curva e riempimento fra la curva e lo 0 dB.
    let g = Rect::from_min_max(cx.p(70.0, 150.0 - Y0), cx.p(960.0, 470.0 - Y0));
    let gp = pt.with_clip_rect(g);
    let on = cp.eq_on;
    let pts: Vec<Pos2> = (0..=445).map(|k| {
        let x = 70.0 + 2.0 * k as f32;
        cx.p(x, db_y(output_db48(&cp, x_freq(x)).clamp(-30.0, 30.0)) - Y0)
    }).collect();
    let fill = if on { Color32::from_rgba_unmultiplied(124, 124, 190, 150) } else { Color32::from_rgba_unmultiplied(110, 110, 120, 60) };
    let zy = cx.p(0.0, 328.0 - Y0).y;
    let mut m = egui::Mesh::default();
    for (i, p) in pts.iter().enumerate() {
        m.colored_vertex(*p, fill);
        m.colored_vertex(pos2(p.x, zy), fill);
        if i > 0 {
            let b = (i as u32 - 1) * 2;
            m.add_triangle(b, b + 1, b + 2);
            m.add_triangle(b + 1, b + 2, b + 3);
        }
    }
    gp.add(m);
    gp.add(Shape::line(pts, Stroke::new(1.3 * cx.s, if on { Color32::from_rgb(0xd8, 0xd6, 0xf0) } else { Color32::from_gray(0x80) })));
    let sel_id = salt.with("sel");
    let mut sel: Option<usize> = ui.data(|d| d.get_temp(sel_id)).unwrap_or(None);
    // Icone: clic = banda accesa/spenta.
    for k in 0..6 {
        let (pon, ..) = band_names(k);
        let b_on = step(fx, pon) == 1;
        let r = Rect::from_center_size(cx.p(BAND_ICON_X[k], 155.0 - Y0), vec2(36.0 * cx.s, 22.0 * cx.s));
        let resp = ui.interact(r, salt.with(("ic", k)), Sense::click()).on_hover_text(pon.name);
        band_icon(pt, cx, k, if b_on { BAND_COLORS[k] } else { Color32::from_rgb(0x77, 0x7a, 0x7d) });
        if resp.clicked() {
            set(fx, pon, if ui.input(|i| i.modifiers.alt) { pon.def } else { (!b_on) as u32 });
        }
    }
    // Punti delle bande accese.
    for k in 0..6 {
        let (pon, pf, pg, pq) = band_names(k);
        if step(fx, pon) == 0 {
            continue;
        }
        let bp = band_point(fx, &cp, k);
        let c = cx.p(bp.x, bp.y - Y0);
        let col = BAND_COLORS[k];
        pt.circle_filled(c, 5.5 * cx.s, if sel == Some(k) { col } else { crate::theme::mix(Color32::from_rgb(36, 42, 47), col, 0.32) });
        let id = salt.with(("band", k));
        let resp = ui.interact(Rect::from_center_size(c, vec2(14.0 * cx.s, 14.0 * cx.s)), id, Sense::click_and_drag()).on_hover_text(BANDS[k]);
        let m = ui.input(|i| i.modifiers);
        if resp.clicked() || resp.drag_started() {
            sel = Some(k);
        }
        if resp.clicked() && m.alt {
            for p in [Some(pf), pg, Some(pq)].into_iter().flatten() {
                set(fx, p, p.def);
            }
        } else if resp.dragged() {
            let d = resp.drag_delta() / cx.s;
            let acc = id.with("acc");
            let mut a: Vec2D = ui.data(|dd| dd.get_temp(acc)).unwrap_or_default();
            if resp.drag_started() {
                a = Vec2D { x: bp.x, y: bp.y, q: pq.frac(step(fx, pq)) };
            }
            if (m.alt && m.command) || pg.is_none() {
                // Q in verticale (tagli: sempre; le altre bande con ⌥⌘).
                a.q = (a.q - d.y / 200.0).clamp(0.0, 1.0);
                set(fx, pq, pq.step_at(a.q));
            }
            if !(m.alt && m.command) {
                a.x = (a.x + d.x).clamp(70.0, 960.0);
                set(fx, pf, pf.step_of(x_freq(a.x)));
                if let Some(pg) = pg {
                    a.y = (a.y + d.y).clamp(db_y(24.0), db_y(-24.0));
                    set(fx, pg, pg.step_of(y_db(a.y)));
                }
            }
            ui.data_mut(|dd| dd.insert_temp(acc, a));
        }
    }
    // Campi della banda scelta (Frequency, Gain/Order, Q) sotto il grafico.
    if let Some(k) = sel {
        let (_, pf, pg, pq) = band_names(k);
        let order = if k == 0 { Some(lp("Low Cut Order")) } else if k == 5 { Some(lp("High Cut Order")) } else { None };
        let mid = pg.or(order).unwrap();
        for (j, p) in [pf, mid, pq].into_iter().enumerate() {
            let x = 400.0 + 115.0 * j as f32;
            let cur = step(fx, p);
            let r = Rect::from_center_size(cx.p(x, 516.0 - Y0), vec2(100.0 * cx.s, 20.0 * cx.s));
            pt.rect_filled(r, 4.0 * cx.s, Color32::from_rgb(14, 17, 19));
            pt.text(r.center(), Align2::CENTER_CENTER, p.text(cur), cx.font(12.5), BAND_COLORS[k]);
            let id = salt.with(("fld", j));
            let resp = ui.interact(r, id, Sense::click_and_drag()).on_hover_text(p.name);
            if let Some(s) = super::comp::drag_steps(ui, &resp, id, p, cur) {
                set(fx, p, s);
            }
            if p.kind != logicpar::LKind::Radio {
                super::comp::value_entry(ui, &resp, id, p, fx, r);
            } else if resp.clicked() && !ui.input(|i| i.modifiers.alt) {
                set(fx, p, (cur + 1) % p.steps());
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(sel_id, sel));
}

// ── Corpo ──

/// Disegna l'Editor e gestisce i controlli.
pub fn body(ui: &mut Ui, fx: &mut AudioFx, salt: Id) {
    let s = (ui.available_width() / W).min(ui.available_height() / H).clamp(0.5, 3.0);
    let s = if (s - 1.0).abs() < 0.02 { 1.0 } else { s };
    let (rect, _) = ui.allocate_exact_size(vec2(W * s, H * s), Sense::hover());
    let cx = Cx { o: rect.min, s };
    let pt = ui.painter_at(rect);
    background(&pt, cx);
    let tab_id = salt.with("details");
    let mut details: bool = ui.data(|d| d.get_temp(tab_id)).unwrap_or(false);
    let mono = MONO.load(Ordering::Relaxed);

    // Riquadro della stanza (menu dei 14 algoritmi), solo nella vista MAIN.
    let details_now = details;
    let room = lp("Room Type");
    let rcur = step(fx, room);
    let rr = Rect::from_min_max(cx.p(414.0, 97.0 - Y0), cx.p(614.0, 135.0 - Y0));
    if !details_now {
    pt.rect_filled(rr, 4.0 * cx.s, Color32::from_rgb(0x2b, 0x22, 0x23));
    pt.text(rr.center(), Align2::CENTER_CENTER, room.text(rcur), cx.font(18.0), ORANGE);
    let resp = ui.interact(rr, salt.with("room"), Sense::click()).on_hover_text(room.name);
    if resp.clicked() && ui.input(|i| i.modifiers.alt) {
        set(fx, room, room.def);
    } else {
        egui::Popup::menu(&resp).show(|ui| {
            for (j, t) in room.texts.iter().enumerate() {
                if crate::theme::sel_label(ui, j as u32 == rcur, *t).clicked() {
                    set(fx, room, j as u32);
                }
            }
        });
    }
    }
    // Schede MAIN / DETAILS.
    for (j, t) in ["MAIN", "DETAILS"].iter().enumerate() {
        let on = details == (j == 1);
        let r = Rect::from_min_max(cx.p(773.0 + 100.0 * j as f32, 102.0 - Y0), cx.p(873.0 + 100.0 * j as f32, 130.0 - Y0));
        let cr = if j == 0 { egui::CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 } } else { egui::CornerRadius { nw: 0, sw: 0, ne: 4, se: 4 } };
        pt.rect_filled(r, cr, if on { TAB_ON } else { TAB_OFF });
        pt.text(r.center(), Align2::CENTER_CENTER, *t, cx.font(13.5), if on { ORANGE } else { TAB_TXT });
        if ui.interact(r, salt.with(("tab", j)), Sense::click()).clicked() {
            details = j == 1;
        }
    }
    ui.data_mut(|d| d.insert_temp(tab_id, details));

    if !details {
        cx.text(&pt, 54.0, 116.0 - Y0, Align2::LEFT_CENTER, "DAMPING EQ", 13.5, Color32::from_rgb(0x76, 0x78, 0x7a));
        damping_graph(ui, &pt, cx, salt, fx);
        // Pannello MAIN.
        knob(ui, &pt, cx, salt, fx, "Attack", "Attack", (94.5, 646.5), 34.5);
        knob(ui, &pt, cx, salt, fx, "Size", "Size", (214.5, 646.5), 34.5);
        knob(ui, &pt, cx, salt, fx, "Density", "Density", (334.5, 646.5), 34.5);
        knob(ui, &pt, cx, salt, fx, "Decay Time", "Decay", (511.0, 654.0), 42.0);
        knob(ui, &pt, cx, salt, fx, "Distance", "Distance", (703.5, 646.5), 34.5);
        cx.text(&pt, 489.5, 706.5 - Y0, Align2::CENTER_CENTER, "0.3", 11.0, LABEL);
        cx.text(&pt, 534.5, 706.5 - Y0, Align2::CENTER_CENTER, "100", 11.0, LABEL);
        sync_button(ui, &pt, cx, salt, fx, "Predelay Sync", (44.0, 702.0, 80.0, 730.0));
        sync_button(ui, &pt, cx, salt, fx, "DecayTime Sync", (436.0, 563.0, 472.0, 591.0));
        // Predelay: solo testo.
        let pd = lp("Predelay");
        cx.text(&pt, 122.0, 708.0 - Y0, Align2::CENTER_CENTER, "Predelay", 15.0, LABEL);
        let vr = value_text(ui, &pt, cx, 122.0, 730.0, pd.text(step(fx, pd)), ORANGE);
        value_field(ui, salt.with("pd"), fx, pd, vr.expand2(vec2(10.0, 2.0)));
        // Freeze.
        let fz = lp("Freeze");
        let on = step(fx, fz) == 1;
        let (r, resp) = light_button(ui, &pt, cx, salt.with("freeze"), (482.0, 720.0, 540.0, 748.0), on);
        pt.text(r.center(), Align2::CENTER_CENTER, "Freeze", cx.font(14.0), if on { Color32::WHITE } else { Color32::from_gray(0x79) });
        if resp.on_hover_text(fz.name).clicked() {
            set(fx, fz, if ui.input(|i| i.modifiers.alt) { fz.def } else { (!on) as u32 });
        }
        for x in [408.0, 615.0, 791.0] {
            sep(&pt, cx, x);
        }
        fader(ui, &pt, cx, salt, fx, "Dry", "Dry", 859.5, true, false);
        fader(ui, &pt, cx, salt, fx, "Wet", "Wet", 959.5, true, false);
    } else {
        // OUTPUT EQ: accensione.
        let eq = lp("EQ On/Off");
        let on = step(fx, eq) == 1;
        let pc = cx.p(465.0, 115.5 - Y0);
        super::power_glyph(&pt, pc, 7.0 * cx.s, if on { ORANGE } else { Color32::from_gray(0x76) });
        cx.text(&pt, 481.0, 116.0 - Y0, Align2::LEFT_CENTER, "OUTPUT EQ", 13.5, TAB_TXT);
        let r = Rect::from_min_max(cx.p(452.0, 102.0 - Y0), cx.p(570.0, 130.0 - Y0));
        if ui.interact(r, salt.with("eqon"), Sense::click()).on_hover_text(eq.name).clicked() {
            set(fx, eq, if ui.input(|i| i.modifiers.alt) { eq.def } else { (!on) as u32 });
        }
        output_graph(ui, &pt, cx, salt, fx);
        // Pannello DETAILS.
        let q = lp("Quality");
        let qc = step(fx, q);
        cx.text(&pt, 76.5, 568.0 - Y0, Align2::CENTER_CENTER, "Quality", 15.0, LABEL);
        let vr = value_text(ui, &pt, cx, 70.0, 591.0, q.text(qc), ORANGE);
        let ch = pos2(vr.right() + 8.0 * cx.s, vr.center().y);
        for (dy, up) in [(-3.0, true), (3.0, false)] {
            let c = ch + vec2(0.0, dy * cx.s);
            let h = if up { -2.0 } else { 2.0 } * cx.s;
            pt.add(Shape::line(vec![c + vec2(-3.0 * cx.s, -h / 2.0), c + vec2(0.0, h / 2.0), c + vec2(3.0 * cx.s, -h / 2.0)], Stroke::new(1.2 * cx.s, ORANGE)));
        }
        let resp = ui.interact(vr.expand2(vec2(14.0, 4.0)), salt.with("quality"), Sense::click()).on_hover_text(q.name);
        if resp.clicked() && ui.input(|i| i.modifiers.alt) {
            set(fx, q, q.def);
        } else {
            egui::Popup::menu(&resp).show(|ui| {
                for (j, t) in q.texts.iter().enumerate() {
                    if crate::theme::sel_label(ui, j as u32 == qc, *t).clicked() {
                        set(fx, q, j as u32);
                    }
                }
            });
        }
        fader(ui, &pt, cx, salt, fx, "Modulation Speed", "Mod Speed", 203.5, true, false);
        fader(ui, &pt, cx, salt, fx, "Modulation Depth", "Mod Depth", 308.5, true, false);
        // Mod Source: tre pulsanti (seno, casuale, rumore).
        let ms = lp("Modulation Source");
        let mc = step(fx, ms);
        cx.text(&pt, 424.5, 568.0 - Y0, Align2::CENTER_CENTER, "Mod Source", 15.0, LABEL);
        let all = Rect::from_min_max(cx.p(366.0, 583.0 - Y0), cx.p(483.0, 611.0 - Y0));
        pt.rect_filled(all.translate(vec2(0.0, 1.0 * cx.s)), 4.0 * cx.s, Color32::from_gray(200));
        pt.rect_filled(all, 4.0 * cx.s, Color32::from_gray(239));
        for j in 0..3u32 {
            let r = Rect::from_min_max(cx.p(366.0 + 39.0 * j as f32, 583.0 - Y0), cx.p(405.0 + 39.0 * j as f32, 611.0 - Y0));
            let on = mc == j;
            if on {
                let cr = match j { 0 => egui::CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 }, 2 => egui::CornerRadius { nw: 0, sw: 0, ne: 4, se: 4 }, _ => egui::CornerRadius::ZERO };
                pt.rect_filled(r, cr, ORANGE);
            } else if j > 0 && mc + 1 != j {
                pt.line_segment([r.left_top() + vec2(0.0, 3.0), r.left_bottom() - vec2(0.0, 3.0)], Stroke::new(cx.s, Color32::from_gray(0xd1)));
            }
            let col = if on { Color32::WHITE } else { Color32::from_gray(0x80) };
            let c = r.center();
            let pts: Vec<Pos2> = match j {
                0 => (0..=24).map(|i| { let t = i as f32 / 24.0; c + vec2((t - 0.5) * 22.0 * cx.s, -(t * 2.0 * PI).sin() * 5.0 * cx.s) }).collect(),
                1 => [(-11.0, 4.0), (-7.0, 4.0), (-7.0, -5.0), (-1.0, -5.0), (-1.0, 4.0), (3.0, 4.0), (3.0, -2.0), (7.0, -2.0), (7.0, 4.0), (11.0, 4.0)].iter().map(|(x, y)| c + vec2(x * cx.s, y * cx.s)).collect(),
                _ => (0..=30).map(|i| { let t = i as f32 / 30.0; let n = ((i * 7919) % 13) as f32 / 13.0 - 0.5; c + vec2((t - 0.5) * 24.0 * cx.s, n * 6.0 * cx.s * (1.0 - (2.0 * t - 1.0).abs() * 0.5)) }).collect(),
            };
            pt.add(Shape::line(pts, Stroke::new(if j == 2 { 0.9 } else { 1.3 } * cx.s, col)));
            if ui.interact(r, salt.with(("src", j)), Sense::click()).on_hover_text(ms.texts[j as usize]).clicked() {
                set(fx, ms, if ui.input(|i| i.modifiers.alt) { ms.def } else { j });
            }
        }
        fader(ui, &pt, cx, salt, fx, "Modulation Smoothing", "Smoothing", 542.5, true, false);
        fader(ui, &pt, cx, salt, fx, "Early/Late Mix", "Early/Late", 685.5, true, false);
        for (x, y, t) in [(659.0, 608.5, "0"), (710.0, 608.5, "100"), (659.0, 738.5, "100"), (710.0, 738.5, "0")] {
            cx.text(&pt, x, y - Y0, Align2::CENTER_CENTER, t, 10.5, LABEL);
        }
        fader(ui, &pt, cx, salt, fx, "Width", "Width", 827.5, !mono, false);
        // Mono Maker: accensione accanto al titolo, frequenza nel fader.
        let mm = lp("Mono Maker");
        let mon = step(fx, mm) == 1;
        let lc = if mono { Color32::from_gray(0x96) } else { LABEL };
        cx.text(&pt, 957.0, 568.0 - Y0, Align2::CENTER_CENTER, "Mono Maker", 15.0, lc);
        let pc = cx.p(901.0, 568.0 - Y0);
        super::power_glyph(&pt, pc + vec2(0.0, 1.0 * cx.s), 5.5 * cx.s, if mono { Color32::from_gray(0x96) } else if mon { ORANGE } else { Color32::from_gray(0x60) });
        if !mono && ui.interact(Rect::from_center_size(pc, vec2(16.0 * cx.s, 18.0 * cx.s)), salt.with("mm"), Sense::click()).on_hover_text(mm.name).clicked() {
            set(fx, mm, if ui.input(|i| i.modifiers.alt) { mm.def } else { (!mon) as u32 });
        }
        fader(ui, &pt, cx, salt, fx, "Mono Maker Freq", "", 959.5, !mono, false);
        for x in [135.0, 609.0, 760.0] {
            sep(&pt, cx, x);
        }
    }
    let _ = FontId::default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometria_come_il_png() {
        // Scale del grafico (PNG 00_default_MAIN/DETAILS).
        assert!((freq_x(200.0) - 366.7).abs() < 0.5);
        assert!((freq_x(1000.0) - 574.1).abs() < 0.5);
        assert!((freq_x(20000.0) - 960.1).abs() < 0.5);
        assert_eq!(ratio_y(1.0), 223.0);
        assert!((ratio_y(0.2) - 436.2).abs() < 0.5);
        assert!((ratio_y(2.0) - 162.0).abs() < 0.5);
        assert!((db_y(24.0) - 191.0).abs() < 0.5);
        assert!((db_y(-24.0) - 465.0).abs() < 0.5);
        // Manopole ±150°: Decay 1.10 s (passo 80/200) a −30°, come il PNG (−30,7°).
        let d = lp("Decay Time");
        assert!((knob_deg(d.frac(d.def)) + 30.0).abs() < 0.01);
        // Fader: Dry 100 % a 611, Wet 50 % a 673,5 (PNG 674,5), Mod Speed 0.50 Hz a 692,5 (PNG 693).
        assert_eq!(fader_y(1.0), 611.0);
        let ms = lp("Modulation Speed");
        assert!((fader_y(ms.frac(ms.def)) - 693.0).abs() < 1.0);
        // Width 100 % al 66,7 % della corsa (PNG: linea del cappuccio a y 653).
        assert!((fader_y(width_frac(100.0)) - 653.0).abs() < 1.0);
        let w = lp("Width");
        assert!((fader_y(w.frac(w.def)) - 653.0).abs() < 1.0);
        // Curva arancio del Damping EQ al default: 0.71 a 530 Hz, 0.69 a 1960 Hz, 0.87 a 20 kHz (PNG).
        let cp = ChromaVerbParams::default();
        for (hz, r) in [(632.0, 0.709), (2188.0, 0.687), (19224.0, 0.868), (98.0, 0.994)] {
            assert!((cp.damping_ratio(hz) - r).abs() < 0.02, "{hz} Hz: {} invece di {r}", cp.damping_ratio(hz));
        }
    }

    #[test]
    fn trascinamenti_e_tasti() {
        let ctx = egui::Context::default();
        let mut fx = AudioFx::default_of(engine::audiofx::K_CHROMAVERB);
        // Parametri del motore -> curva: rapporto del punto Low Peak.
        let p = params_of(&fx);
        assert!((p.ext.damp_lp_ratio - 0.75).abs() < 1e-4);
        let _ = ctx;
        // Room Type: il menu di Logic scrive la stanza giusta.
        set(&mut fx, lp("Room Type"), 13);
        assert_eq!(fx.get_param(0), Some(13.0));
        // Width: 0…150 %, andata e ritorno dalla frazione del fader.
        let w = lp("Width");
        for v in [0.0f32, 50.0, 100.0, 150.0] {
            assert_eq!(w.value(w.step_at(width_frac(v))), v);
        }
    }
}
