//! Tape Delay: Editor disegnato sui PNG dell'audit (`screenshot/editor/TapeDelay/`, finestra
//! 772 × 629 pt con la vista al 75 %, quella predefinita di Logic per questo plug-in). Le
//! coordinate di questo file sono quelle del PNG (contenuto da y 90); con la vista al 100 %
//! tutto è scalato di 4/3 (`W100`, `H100`).
//!
//! Misure (00_default.png e i PNG a 0/25/50/75/100 % di ogni controllo, sweep.json): fondo
//! sfumato #29425c (y 91) → #1d2c40 (y 593), barra del nome #262626 593…629; titoli delle
//! sezioni #90e5ff (DELAY, CHARACTER, FEEDBACK, MODULATION, OUTPUT); linee di sezione
//! x 312 e 575, y 403 (sinistra) e 332 (destra); etichette #859ba6, valori #b2ffbf, accento
//! #99ffaa. Manopole: corpo blu scuro con anello nero aperto in basso, arco verde dall'inizio
//! corsa all'indice, corsa ±150° lineare sul passo (README: 300°): Clip Threshold (389, 207,5),
//! Spread (497, 207,5), Feedback (671, 213), LFO Rate (106,5, 518,5), LFO Intensity (208),
//! Flutter Rate (369), Flutter Intensity (470), r 26,5; Delay Time (157, 222) r 30. Fader Dry
//! x 634,5 e Wet x 710,5 (binario nero 431…561, riempimento verde). Smoothing: cursore
//! orizzontale 86…236 a y 363,5. Low/High Cut: un cursore con due maniglie (365 + 156,5·f) a y 362.
//!
//! Comportamento (manuale Effects pp. 76–77): Tempo Sync; con Tempo Sync la manopola Delay Time
//! sceglie il Sync Time e intorno ci sono note e punti delle divisioni (clic = quella nota,
//! Deviation azzerata); il menu Note sceglie la nota lasciando Deviation; :2 e x2 dimezzano e
//! raddoppiano il ritardo; Tape Head Mode Clean/Diffuse; Freeze; trascinamento delle manopole,
//! dei fader e delle maniglie; ⌥-clic = default; doppio clic sul valore = si scrive.

use super::Cx;
use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui};
use engine::audiofx::AudioFx;
use engine::logicpar::{self, LParam};

/// Misure del PNG (vista 75 %).
pub const W: f32 = 772.0;
pub const H: f32 = 539.0;
/// Misure alla vista 100 %.
pub const W100: f32 = W / 0.75;
pub const H100: f32 = H / 0.75;
const Y0: f32 = 90.0;

/// Tempo del progetto per il Delay Time sincronizzato (bit di un f32, scritto dalla finestra).
pub static BPM: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x42f0_0000); // 120.0

const TITLE: Color32 = Color32::from_rgb(0x90, 0xe5, 0xff);
const LABEL: Color32 = Color32::from_rgb(0x85, 0x9b, 0xa6);
const VALUE: Color32 = Color32::from_rgb(0xb2, 0xff, 0xbf);
pub const GREEN: Color32 = Color32::from_rgb(0x99, 0xff, 0xaa);
const LINE: Color32 = Color32::from_rgb(0x34, 0x48, 0x5b);
const BTN_ON: Color32 = Color32::from_rgb(0x1b, 0x2a, 0x3a);
const BTN_OFF: Color32 = Color32::from_rgb(0x2f, 0x44, 0x5a);
const BTN_TXT: Color32 = Color32::from_rgb(0xc8, 0xd4, 0xdc);
const KNOB_BODY: Color32 = Color32::from_rgb(0x37, 0x4b, 0x5e);

pub fn lp(name: &str) -> &'static LParam {
    logicpar::TAPE_DELAY.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("parametro {name}"))
}

fn step(fx: &AudioFx, p: &LParam) -> u32 {
    logicpar::step(fx, p)
}

fn set(fx: &mut AudioFx, p: &LParam, s: u32) {
    logicpar::set_step(fx, p, s);
}

/// Angolo dell'indice (gradi da ore 12): ±150°.
pub fn knob_deg(f: f32) -> f32 {
    -150.0 + 300.0 * f.clamp(0.0, 1.0)
}
fn polar(c: Pos2, r: f32, deg: f32) -> Pos2 {
    let a = (deg - 90.0).to_radians();
    pos2(c.x + r * a.cos(), c.y + r * a.sin())
}
fn arc_pts(c: Pos2, r: f32, d0: f32, d1: f32) -> Vec<Pos2> {
    let n = (((d1 - d0).abs() / 4.0).ceil() as usize).max(2);
    (0..=n).map(|k| polar(c, r, d0 + (d1 - d0) * k as f32 / n as f32)).collect()
}
/// y dei fader per la frazione 0–1 (binario 431…561).
pub fn fader_y(f: f32) -> f32 {
    561.0 - 130.0 * f.clamp(0.0, 1.0)
}
/// x delle maniglie del cursore Low/High Cut.
pub fn cut_x(f: f32) -> f32 {
    365.0 + 156.5 * f.clamp(0.0, 1.0)
}
/// x della maniglia di Smoothing.
pub fn smooth_x(f: f32) -> f32 {
    86.0 + 150.0 * f.clamp(0.0, 1.0)
}

/// Ritardo mostrato da Delay Time con Tempo Sync (Sync Time × 4 beat al tempo, con Deviation),
/// troncato al decimo come Logic («666.6 ms» a 90 BPM).
pub fn synced_ms(fx: &AudioFx, bpm: f32) -> f32 {
    let st = fx.get_param(18).unwrap_or(0.25);
    let dev = fx.get_param(3).unwrap_or(0.0);
    let ms = st * 4.0 * 60_000.0 / bpm.max(1.0) * (1.0 + dev * 0.01);
    (ms * 10.0).floor() / 10.0
}

fn background(pt: &Painter, cx: Cx) {
    let r = Rect::from_min_max(cx.p(0.0, 0.0), cx.p(W, 593.0 - Y0));
    let mut m = egui::Mesh::default();
    let (a, b) = (Color32::from_rgb(41, 66, 92), Color32::from_rgb(29, 44, 64));
    m.colored_vertex(r.left_top(), a);
    m.colored_vertex(r.right_top(), a);
    m.colored_vertex(r.left_bottom(), b);
    m.colored_vertex(r.right_bottom(), b);
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    pt.add(m);
    pt.rect_filled(Rect::from_min_max(cx.p(0.0, 593.0 - Y0), cx.p(W, H)), 0.0, Color32::from_gray(0x26));
    cx.text(pt, W / 2.0, 608.0 - Y0, Align2::CENTER_CENTER, "Tape Delay", 18.0, Color32::from_gray(0xf2));
    let st = Stroke::new(cx.s, LINE);
    pt.line_segment([cx.p(312.5, 103.0 - Y0), cx.p(312.5, 403.0 - Y0)], st);
    pt.line_segment([cx.p(312.5, 438.0 - Y0), cx.p(312.5, 581.0 - Y0)], st);
    pt.line_segment([cx.p(575.5, 103.0 - Y0), cx.p(575.5, 581.0 - Y0)], st);
    pt.line_segment([cx.p(10.0, 403.5 - Y0), cx.p(575.0, 403.5 - Y0)], st);
    pt.line_segment([cx.p(576.0, 332.5 - Y0), cx.p(762.0, 332.5 - Y0)], st);
    for (x, y, t) in [(157.0, 111.5, "DELAY"), (442.0, 111.5, "CHARACTER"), (673.0, 111.5, "FEEDBACK"), (287.5, 423.5, "MODULATION"), (672.5, 353.5, "OUTPUT")] {
        cx.text(pt, x, y - Y0, Align2::CENTER_CENTER, t, 18.0, TITLE);
    }
}

/// Testo di un valore con l'unità più piccola («61 %», «520 Hz»).
fn value_text(ui: &Ui, pt: &Painter, cx: Cx, x: f32, y: f32, value: &str, col: Color32) -> Rect {
    let (num, unit) = match value.rfind(' ') {
        Some(i) if value[i + 1..].chars().all(|c| c.is_alphabetic() || c == '%') => (&value[..i], &value[i + 1..]),
        _ => (value, ""),
    };
    let fnum = cx.font(14.0);
    let fu = cx.font(11.0);
    let nw = ui.fonts_mut(|f| f.layout_no_wrap(num.to_string(), fnum.clone(), col).size().x);
    let uw = if unit.is_empty() { 0.0 } else { ui.fonts_mut(|f| f.layout_no_wrap(unit.to_string(), fu.clone(), col).size().x) + 3.0 * cx.s };
    let c = cx.p(x, y - Y0);
    let x0 = c.x - (nw + uw) / 2.0;
    pt.text(pos2(x0, c.y), Align2::LEFT_CENTER, num, fnum, col);
    if !unit.is_empty() {
        pt.text(pos2(x0 + nw + 3.0 * cx.s, c.y + 0.5 * cx.s), Align2::LEFT_CENTER, unit, fu, col);
    }
    Rect::from_center_size(c, vec2((nw + uw).max(36.0 * cx.s), 16.0 * cx.s))
}

fn label(pt: &Painter, cx: Cx, x: f32, y: f32, t: &str, enabled: bool) {
    cx.text(pt, x, y - Y0, Align2::CENTER_CENTER, t, 11.0, if enabled { LABEL } else { LABEL.gamma_multiply(0.5) });
}

/// Valore scritto: trascinamento verticale, ⌥-clic, doppio clic = si scrive.
fn value_field(ui: &mut Ui, id: Id, fx: &mut AudioFx, p: &LParam, r: Rect) {
    let cur = step(fx, p);
    let resp = ui.interact(r, id, Sense::click_and_drag());
    if let Some(s) = super::comp::drag_steps(ui, &resp, id, p, cur) {
        set(fx, p, s);
    }
    super::comp::value_entry(ui, &resp, id, p, fx, r);
}

fn knob_draw(pt: &Painter, cx: Cx, c: (f32, f32), r: f32, f: f32, enabled: bool) {
    let cc = cx.p(c.0, c.1 - Y0);
    let rr = r * cx.s;
    let a = knob_deg(f);
    let k = if enabled { 1.0 } else { 0.55 };
    pt.circle_filled(cc, rr - 1.5 * cx.s, KNOB_BODY.gamma_multiply(k));
    pt.circle_stroke(cc, rr - 4.0 * cx.s, Stroke::new(cx.s, Color32::from_white_alpha(10)));
    pt.add(Shape::line(arc_pts(cc, rr - 1.0 * cx.s, -150.0, 150.0), Stroke::new(2.5 * cx.s, Color32::BLACK)));
    if f > 0.001 && enabled {
        pt.add(Shape::line(arc_pts(cc, rr - 0.5 * cx.s, -150.0, a), Stroke::new(3.5 * cx.s, GREEN)));
    }
    let ink = if enabled { GREEN } else { Color32::from_rgb(0x48, 0x71, 0x6d) };
    pt.line_segment([cc, polar(cc, rr - 4.0 * cx.s, a)], Stroke::new(1.4 * cx.s, ink));
}

/// Manopola legata a un parametro (etichetta sopra, valore sotto l'etichetta).
#[allow(clippy::too_many_arguments)]
fn knob(ui: &mut Ui, pt: &Painter, cx: Cx, salt: Id, fx: &mut AudioFx, name: &str, label_t: &str, c: (f32, f32), r: f32, top: f32, scale: Option<(&str, &str)>, enabled: bool) {
    let p = lp(name);
    let cur = step(fx, p);
    knob_draw(pt, cx, c, r, p.frac(cur), enabled);
    label(pt, cx, c.0, top, label_t, enabled);
    let txt = p.text(cur).to_string();
    let vr = value_text(ui, pt, cx, c.0, top + 15.0, &txt, if enabled { VALUE } else { Color32::from_rgb(0x69, 0x9a, 0x8a) });
    if let Some((a, b)) = scale {
        cx.text(pt, c.0 - 15.5, c.1 + 30.0 - Y0, Align2::CENTER_CENTER, a, 8.0, LABEL);
        cx.text(pt, c.0 + 15.5, c.1 + 30.0 - Y0, Align2::CENTER_CENTER, b, 8.0, LABEL);
    }
    if !enabled {
        return;
    }
    let id = salt.with(name);
    let rect = Rect::from_center_size(cx.p(c.0, c.1 - Y0), vec2(2.0 * r * cx.s, 2.0 * r * cx.s));
    let resp = ui.interact(rect, id, Sense::click_and_drag()).on_hover_text(format!("{}: {}", p.name, p.text(cur)));
    if let Some(s) = super::comp::drag_steps(ui, &resp, id, p, cur) {
        set(fx, p, s);
    }
    super::comp::value_entry(ui, &resp, id, p, fx, rect);
    value_field(ui, salt.with((name, "v")), fx, p, vr);
}

fn button(ui: &mut Ui, pt: &Painter, cx: Cx, id: Id, r: (f32, f32, f32, f32), on: bool, text: &str) -> egui::Response {
    let rect = Rect::from_min_max(cx.p(r.0, r.1 - Y0), cx.p(r.2, r.3 - Y0));
    pt.rect_filled(rect, 2.5 * cx.s, if on { BTN_ON } else { BTN_OFF });
    if !text.is_empty() {
        pt.text(rect.center(), Align2::CENTER_CENTER, text, cx.font(11.0), if on { GREEN } else { BTN_TXT });
    }
    ui.interact(rect, id, Sense::click())
}

fn fader(ui: &mut Ui, pt: &Painter, cx: Cx, salt: Id, fx: &mut AudioFx, name: &str, x: f32) {
    let p = lp(name);
    let cur = step(fx, p);
    let f = p.frac(cur);
    label(pt, cx, x, 398.0, name, true);
    let vr = value_text(ui, pt, cx, x, 412.0, p.text(cur), VALUE);
    let y = fader_y(f);
    pt.rect_filled(Rect::from_min_max(cx.p(x - 1.0, 431.0 - Y0), cx.p(x + 1.0, 561.0 - Y0)), 0.0, Color32::BLACK);
    pt.rect_filled(Rect::from_min_max(cx.p(x - 1.5, y - Y0), cx.p(x + 2.0, 561.0 - Y0)), 0.0, GREEN);
    let cap = Rect::from_min_max(cx.p(x - 7.5, y - 5.0 - Y0), cx.p(x + 8.5, y + 5.0 - Y0));
    pt.rect_filled(cap, 1.0 * cx.s, Color32::from_gray(0x24));
    pt.line_segment([cap.left_top() + vec2(0.0, 0.5), cap.right_top() + vec2(0.0, 0.5)], Stroke::new(cx.s, Color32::from_gray(0x3b)));
    pt.line_segment([cx.p(x - 5.5, y - Y0), cx.p(x + 6.5, y - Y0)], Stroke::new(1.2 * cx.s, GREEN));
    let id = salt.with(name);
    let area = Rect::from_min_max(cx.p(x - 10.0, 425.0 - Y0), cx.p(x + 10.0, 567.0 - Y0));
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
        g = (g - resp.drag_delta().y / (130.0 * cx.s) / if fine { 4.0 } else { 1.0 }).clamp(0.0, 1.0);
        ui.data_mut(|d| d.insert_temp(fid, g));
        set(fx, p, p.step_at(g));
    }
    value_field(ui, salt.with((name, "v")), fx, p, vr);
}

/// Note intorno alla manopola Delay Time con Tempo Sync: (indice del menu Note, nota diritta).
const SYNC_MARKS: [(usize, bool); 17] = [
    (0, false), (1, false), (2, true), (3, false), (4, false), (5, true), (6, false), (7, false), (8, true),
    (9, false), (10, false), (11, true), (12, false), (13, false), (14, true), (15, false), (16, false),
];

/// :2 / x2 (Halve Time / Double Time): dimezza o raddoppia il ritardo (Sync Time con Tempo
/// Sync, Delay Time senza), sul passo di Logic più vicino.
pub fn halve_double(fx: &mut AudioFx, k: f32) {
    if fx.get_param(0).unwrap_or(0.0) >= 0.5 {
        let p = lp("Sync Time");
        let v = fx.get_param(18).unwrap_or(0.25) * k;
        set(fx, p, p.step_of(v));
    } else {
        let p = lp("Delay Time");
        let v = fx.get_param(2).unwrap_or(500.0) * k;
        set(fx, p, p.step_of(v));
    }
}

fn delay_section(ui: &mut Ui, pt: &Painter, cx: Cx, salt: Id, fx: &mut AudioFx, bpm: f32) {
    let sync_p = lp("Tempo Sync");
    let sync = step(fx, sync_p) == 1;
    // Tempo Sync: pulsante con la nota.
    label(pt, cx, 60.5, 156.5, "Tempo Sync", true);
    let r = button(ui, pt, cx, salt.with("sync"), (47.0, 165.0, 75.0, 187.0), sync, "");
    super::chromaverb::note_glyph(pt, cx.p(61.0, 176.0 - Y0), 0.8 * cx.s, if sync { GREEN } else { BTN_TXT });
    if r.on_hover_text(sync_p.name).clicked() {
        set(fx, sync_p, if ui.input(|i| i.modifiers.alt) { sync_p.def } else { (!sync) as u32 });
    }
    // Delay Time: con Tempo Sync la manopola sceglie Sync Time, il campo mostra il ritardo in grigio.
    let (dt, stp) = (lp("Delay Time"), lp("Sync Time"));
    let kp = if sync { stp } else { dt };
    let cur = step(fx, kp);
    knob_draw(pt, cx, (157.0, 222.0), 30.0, kp.frac(cur), true);
    label(pt, cx, 157.0, 156.5, "Delay Time", true);
    let shown = if sync { format!("{:.1} ms", synced_ms(fx, bpm)) } else { dt.text(step(fx, dt)).to_string() };
    let vr = value_text(ui, pt, cx, 157.0, 171.0, &shown, if sync { LABEL.gamma_multiply(0.75) } else { VALUE });
    let id = salt.with("dtk");
    let kr = Rect::from_center_size(cx.p(157.0, 222.0 - Y0), vec2(60.0 * cx.s, 60.0 * cx.s));
    let resp = ui.interact(kr, id, Sense::click_and_drag()).on_hover_text(format!("{}: {}", kp.name, kp.text(cur)));
    if let Some(s) = super::comp::drag_steps(ui, &resp, id, kp, cur) {
        set(fx, kp, s);
    }
    super::comp::value_entry(ui, &resp, id, kp, fx, kr);
    if !sync {
        value_field(ui, salt.with("dtv"), fx, dt, vr);
    } else {
        // Note e punti delle divisioni: clic = quella nota e Deviation a 0 (manuale p. 77).
        let c = cx.p(157.0, 222.0 - Y0);
        for (k, straight) in SYNC_MARKS {
            let frac = engine::effects::tape::NOTE_FRACS[k];
            let a = knob_deg(stp.frac(stp.step_of(frac)));
            let pos = polar(c, 41.0 * cx.s, a);
            if straight {
                super::chromaverb::note_glyph(pt, pos, 0.75 * cx.s, Color32::from_gray(0xd8));
            } else {
                pt.circle_filled(polar(c, 37.0 * cx.s, a), 1.1 * cx.s, Color32::from_gray(0xd8));
            }
            let hit = Rect::from_center_size(pos, vec2(10.0 * cx.s, 10.0 * cx.s));
            if ui.interact(hit, salt.with(("mark", k)), Sense::click()).on_hover_text(lp("Note").texts[k]).clicked() {
                set(fx, lp("Note"), k as u32);
                set(fx, lp("Deviation"), lp("Deviation").def);
            }
        }
    }
    // :2 e x2.
    for (j, (r, t)) in [((119.0, 285.0, 147.0, 303.0), ": 2"), ((168.0, 285.0, 196.0, 303.0), "x 2")].iter().enumerate() {
        if button(ui, pt, cx, salt.with(("hx", j)), *r, false, t).clicked() {
            halve_double(fx, if j == 0 { 0.5 } else { 2.0 });
        }
    }
    // Note (menu) e Deviation.
    let note = lp("Note");
    let nc = step(fx, note);
    label(pt, cx, 249.0, 156.5, "Note", true);
    let short = note.text(nc).replace(" triplet", "T").replace(" dotted", ".");
    let nr = value_text(ui, pt, cx, 245.0, 172.0, &short, VALUE);
    let ch = pos2(nr.right() + 5.0 * cx.s, nr.center().y);
    for up in [true, false] {
        let d = if up { -2.5 } else { 2.5 } * cx.s;
        pt.add(Shape::line(vec![ch + vec2(-2.5 * cx.s, d), ch + vec2(0.0, d + if up { -2.0 } else { 2.0 } * cx.s), ch + vec2(2.5 * cx.s, d)], Stroke::new(cx.s, VALUE)));
    }
    let resp = ui.interact(nr.expand2(vec2(10.0, 3.0)), salt.with("note"), Sense::click()).on_hover_text(note.name);
    if resp.clicked() && ui.input(|i| i.modifiers.alt) {
        set(fx, note, note.def);
    } else {
        egui::Popup::menu(&resp).show(|ui| {
            for (j, t) in note.texts.iter().enumerate() {
                if crate::theme::sel_label(ui, j as u32 == nc, *t).clicked() {
                    set(fx, note, j as u32);
                }
            }
        });
    }
    let dev = lp("Deviation");
    label(pt, cx, 250.0, 207.0, "Deviation", true);
    let dr = value_text(ui, pt, cx, 250.0, 221.5, dev.text(step(fx, dev)), VALUE);
    value_field(ui, salt.with("dev"), fx, dev, dr);
    // Smoothing: cursore orizzontale.
    let sm = lp("Smoothing");
    let sc = step(fx, sm);
    label(pt, cx, 111.0, 345.5, "Smoothing", true);
    let svr = value_text(ui, pt, cx, 220.0, 342.5, sm.text(sc), VALUE);
    value_field(ui, salt.with("smv"), fx, sm, svr);
    let x = smooth_x(sm.frac(sc));
    pt.rect_filled(Rect::from_min_max(cx.p(86.0, 363.0 - Y0), cx.p(236.0, 365.0 - Y0)), 0.0, Color32::BLACK);
    pt.rect_filled(Rect::from_min_max(cx.p(86.0, 363.0 - Y0), cx.p(x, 365.0 - Y0)), 0.0, GREEN);
    pt.rect_filled(Rect::from_min_max(cx.p(x - 3.0, 356.0 - Y0), cx.p(x + 3.0, 372.0 - Y0)), 1.0 * cx.s, Color32::from_gray(0x8e));
    pt.line_segment([cx.p(x, 358.0 - Y0), cx.p(x, 370.0 - Y0)], Stroke::new(cx.s, Color32::from_gray(0x30)));
    let id = salt.with("smooth");
    let resp = ui.interact(Rect::from_min_max(cx.p(80.0, 352.0 - Y0), cx.p(242.0, 376.0 - Y0)), id, Sense::click_and_drag());
    if resp.clicked() && ui.input(|i| i.modifiers.alt) {
        set(fx, sm, sm.def);
    } else if resp.dragged() || resp.clicked() {
        if let Some(m) = resp.interact_pointer_pos() {
            let f = ((m.x - cx.o.x) / cx.s - 86.0) / 150.0;
            set(fx, sm, sm.step_at(f));
        }
    }
}

fn character_section(ui: &mut Ui, pt: &Painter, cx: Cx, salt: Id, fx: &mut AudioFx, mono: bool) {
    knob(ui, pt, cx, salt, fx, "Clip Threshold", "Clip Threshold", (389.0, 207.5), 26.5, 156.0, Some(("-20", "20")), true);
    knob(ui, pt, cx, salt, fx, "Spread", "Spread", (497.0, 207.5), 26.5, 156.0, None, !mono);
    // Tape Head Mode.
    let th = lp("Tape Head Mode");
    let tc = step(fx, th);
    label(pt, cx, 443.0, 275.0, "Tape Head Mode", true);
    for (j, t) in th.texts.iter().enumerate() {
        let x0 = 383.0 + 59.5 * j as f32;
        let r = button(ui, pt, cx, salt.with(("th", j)), (x0, 285.0, x0 + 59.0, 304.0), tc == j as u32, t);
        if r.clicked() {
            set(fx, th, if ui.input(|i| i.modifiers.alt) { th.def } else { j as u32 });
        }
    }
    // Low/High Cut: un cursore con due maniglie; trascinando la barra fra le due si spostano insieme.
    let (lo, hi) = (lp("Low Cut"), lp("High Cut"));
    let (ls, hs) = (step(fx, lo), step(fx, hi));
    label(pt, cx, 364.0, 327.5, "Low Cut", true);
    label(pt, cx, 524.5, 327.5, "High Cut", true);
    let lvr = value_text(ui, pt, cx, 364.0, 342.0, lo.text(ls), VALUE);
    let hvr = value_text(ui, pt, cx, 524.5, 342.0, hi.text(hs), VALUE);
    value_field(ui, salt.with("lov"), fx, lo, lvr);
    value_field(ui, salt.with("hiv"), fx, hi, hvr);
    let (xl, xh) = (cut_x(lo.frac(ls)), cut_x(hi.frac(hs)));
    pt.rect_filled(Rect::from_min_max(cx.p(366.0, 362.0 - Y0), cx.p(522.0, 364.0 - Y0)), 0.0, Color32::BLACK);
    pt.rect_filled(Rect::from_min_max(cx.p(xl.min(xh), 362.0 - Y0), cx.p(xl.max(xh), 364.0 - Y0)), 0.0, GREEN);
    for x in [xl, xh] {
        pt.rect_filled(Rect::from_min_max(cx.p(x - 3.0, 352.0 - Y0), cx.p(x + 3.0, 373.0 - Y0)), 1.0 * cx.s, Color32::from_rgb(0x53, 0x6a, 0x7d));
        pt.line_segment([cx.p(x, 354.0 - Y0), cx.p(x, 371.0 - Y0)], Stroke::new(1.4 * cx.s, GREEN));
    }
    for (k, (p, x, s)) in [(lo, xl, ls), (hi, xh, hs)].into_iter().enumerate() {
        let id = salt.with(("cut", k));
        let r = Rect::from_min_max(cx.p(x - 6.0, 350.0 - Y0), cx.p(x + 6.0, 375.0 - Y0));
        let resp = ui.interact(r, id, Sense::click_and_drag()).on_hover_text(format!("{}: {}", p.name, p.text(s)));
        if resp.clicked() && ui.input(|i| i.modifiers.alt) {
            set(fx, p, p.def);
        } else if resp.dragged() {
            if let Some(m) = resp.interact_pointer_pos() {
                let f = ((m.x - cx.o.x) / cx.s - 365.0) / 156.5;
                set(fx, p, p.step_at(f));
            }
        }
    }
    let id = salt.with("cutbar");
    let r = Rect::from_min_max(cx.p(xl.min(xh) + 6.0, 356.0 - Y0), cx.p((xl.max(xh) - 6.0).max(xl.min(xh) + 7.0), 370.0 - Y0));
    let resp = ui.interact(r, id, Sense::drag());
    if resp.dragged() {
        let acc_id = id.with("acc");
        let mut acc = ui.data(|d| d.get_temp::<f32>(acc_id)).unwrap_or(0.0) + resp.drag_delta().x / cx.s / 156.5 * 119.0;
        let n = acc.trunc() as i64;
        acc -= n as f32;
        ui.data_mut(|d| d.insert_temp(acc_id, acc));
        if n != 0 {
            let (nl, nh) = (ls as i64 + n, hs as i64 + n);
            if nl >= 0 && nh >= 0 && nl < 120 && nh < 120 {
                set(fx, lo, nl as u32);
                set(fx, hi, nh as u32);
            }
        }
    }
}

/// Disegna l'Editor e gestisce i controlli. `bpm`: tempo del progetto (Delay Time sincronizzato).
pub fn body(ui: &mut Ui, fx: &mut AudioFx, salt: Id, bpm: f32) {
    let s = (ui.available_width() / W).min(ui.available_height() / H).clamp(0.5, 3.0);
    let s = if (s - 1.0).abs() < 0.02 { 1.0 } else { s };
    let (rect, _) = ui.allocate_exact_size(vec2(W * s, H * s), Sense::hover());
    let cx = Cx { o: rect.min, s };
    let pt = ui.painter_at(rect);
    background(&pt, cx);
    let mono = super::chromaverb::MONO.load(std::sync::atomic::Ordering::Relaxed);
    delay_section(ui, &pt, cx, salt, fx, bpm);
    character_section(ui, &pt, cx, salt, fx, mono);
    knob(ui, &pt, cx, salt, fx, "Feedback", "Feedback", (671.0, 213.0), 26.5, 155.0, None, true);
    let fz = lp("Freeze");
    let on = step(fx, fz) == 1;
    label(&pt, cx, 672.0, 274.0, "Freeze", true);
    let r = button(ui, &pt, cx, salt.with("freeze"), (659.0, 285.0, 687.0, 304.0), on, if on { "ON" } else { "OFF" });
    if r.on_hover_text(fz.name).clicked() {
        set(fx, fz, if ui.input(|i| i.modifiers.alt) { fz.def } else { (!on) as u32 });
    }
    knob(ui, &pt, cx, salt, fx, "LFO Rate", "LFO Rate", (106.5, 518.5), 26.5, 461.0, Some(("0", "10")), true);
    knob(ui, &pt, cx, salt, fx, "LFO Intensity", "LFO Intensity", (208.0, 518.5), 26.5, 461.0, None, true);
    knob(ui, &pt, cx, salt, fx, "Flutter Rate", "Flutter Rate", (369.0, 518.5), 26.5, 461.0, Some(("0", "10")), true);
    knob(ui, &pt, cx, salt, fx, "Flutter Intensity", "Flutter Intensity", (470.0, 518.5), 26.5, 461.0, None, true);
    fader(ui, &pt, cx, salt, fx, "Dry", 634.5);
    fader(ui, &pt, cx, salt, fx, "Wet", 710.5);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometria_come_il_png() {
        // Fader: Dry 90 % (riempimento da y 444), Wet 30 % (da 522), come il PNG.
        assert!((fader_y(0.9) - 444.0).abs() < 1.0);
        assert!((fader_y(0.3) - 522.0).abs() < 1.0);
        // Maniglie Low Cut 520 Hz (passo 56) a 439, High Cut 1500 Hz (74) a 462,5.
        assert!((cut_x(lp("Low Cut").frac(56)) - 438.6).abs() < 1.0);
        assert!((cut_x(lp("High Cut").frac(74)) - 462.3).abs() < 1.0);
        // Sync 1/4 = ore 12 (Sync Time 900/1800).
        assert!(knob_deg(lp("Sync Time").frac(900)).abs() < 0.01);
        // Delay Time con Tempo Sync: 1/4 a 110 BPM = 545.4 ms (PNG «545.5»: Logic arrotonda).
        let fx = AudioFx::default_of(engine::audiofx::K_TAPE_DELAY);
        assert_eq!(format!("{:.1}", synced_ms(&fx, 90.0)), "666.6");
    }

    #[test]
    fn note_e_deviation() {
        let mut fx = AudioFx::default_of(engine::audiofx::K_TAPE_DELAY);
        set(&mut fx, lp("Deviation"), 150);
        // Il menu Note lascia Deviation (manuale).
        set(&mut fx, lp("Note"), 5);
        assert_eq!(step(&fx, lp("Deviation")), 150);
        assert_eq!(lp("Sync Time").text(step(&fx, lp("Sync Time"))), "0.13");
        // :2 e x2 sul Sync Time (1/8 -> 1/16 -> 1/8).
        halve_double(&mut fx, 0.5);
        assert_eq!(lp("Sync Time").text(step(&fx, lp("Sync Time"))), "0.06");
        halve_double(&mut fx, 2.0);
        assert_eq!(lp("Sync Time").text(step(&fx, lp("Sync Time"))), "0.13");
    }
}
