//! Pannello dell'Arpeggiator (s4_156–s4_159): fascia superiore, NOTE ORDER e le schede
//! PATTERN / OPTIONS / KEYBOARD / CONTROLLER. I nomi restano in inglese anche in italiano,
//! come nella finestra di Logic. Ogni controllo agisce su `ArpeggiatorParams`.

use super::{theme as th, Cx, FieldStyle};
use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, Id, Painter, Rect, Sense, Stroke, Ui};
use engine::lang::tx;
use engine::mix::{ArpCtl, ArpCycle, ArpDest, ArpMode, ArpOctaveMode, ArpRate, ArpSnap, ArpStep, ArpeggiatorParams, CrescMode, LatchMode};

/// Larghezza e altezza di progetto (punti di Logic a Vista 100 %).
pub const W: f32 = 488.0;
pub const H: f32 = 380.0;
const EXT_H: f32 = 24.0;

const SCALES: [&str; 17] = [
    "Chromatic", "Major", "Major Pentatonic", "Major Blues", "Lydian", "Mixolydian", "Klezmer", "Minor Pentatonic", "Minor Blues",
    "Japanese", "Natural Minor", "Harmonic Minor", "Melodic Minor", "Dorian", "Phrygian", "Locrian", "South-East Asian",
];
const ROOTS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

fn latch_label(m: LatchMode) -> &'static str {
    match m {
        LatchMode::Reset => "Reset",
        LatchMode::Transpose => "Transpose",
        LatchMode::GatedTranspose => "Gated Transpose",
        LatchMode::Add => "Add",
        LatchMode::AddTemporarily => "Add Temporarily",
        LatchMode::Through => "Through",
    }
}

fn snap_label(m: ArpSnap) -> &'static str {
    match m {
        ArpSnap::LinkRate => "Link to Rate",
        ArpSnap::Off => "Off",
        ArpSnap::Q4 => "1/4",
        ArpSnap::Q8 => "1/8",
        ArpSnap::Q16 => "1/16",
        ArpSnap::Q32 => "1/32",
    }
}

/// Nome del controller MIDI mostrato nel campo (es. «64 Sustain»).
pub fn cc_label(cc: Option<u8>) -> String {
    let Some(n) = cc else { return "Off".into() };
    let name = match n {
        1 => " Modulation",
        2 => " Breath",
        4 => " Foot",
        7 => " Volume",
        10 => " Pan",
        11 => " Expression",
        64 => " Sustain",
        65 => " Portamento",
        66 => " Sostenuto",
        67 => " Soft",
        _ => "",
    };
    format!("{n}{name}")
}

/// Divisioni del Rate dalla più lenta alla più veloce (corsa Slow → Fast della manopola).
pub fn rates_slow_to_fast() -> Vec<ArpRate> {
    let mut v = ArpRate::ARP.to_vec();
    v.sort_by(|a, b| b.ticks().cmp(&a.ticks()));
    v
}

/// Posizione della manopola Cycle Length: 0 = By Grid, 1–32 = note, 33 = As Played.
pub fn cycle_index(c: ArpCycle) -> usize {
    match c {
        ArpCycle::ByGrid => 0,
        ArpCycle::Notes(n) => n.clamp(1, 32) as usize,
        ArpCycle::AsPlayed => 33,
    }
}

pub fn cycle_from_index(i: usize) -> ArpCycle {
    match i {
        0 => ArpCycle::ByGrid,
        33.. => ArpCycle::AsPlayed,
        n => ArpCycle::Notes(n as u8),
    }
}

/// Silent Capture (parametro esteso): da attivo ferma l'arpeggio e passa a Latch/Add;
/// da spento il modo del latch torna a Transpose.
pub fn set_silent_capture(p: &mut ArpeggiatorParams, on: bool) {
    p.silent_capture = on;
    if on {
        p.latch = true;
        p.latch_mode = LatchMode::Add;
    } else {
        p.latch_mode = LatchMode::Transpose;
    }
}

/// Keyboard Split: all'accensione, se le zone sono quelle iniziali (nessuna zona passante),
/// dispone Remote e Arpeggio affiancate sulla parte bassa della tastiera.
pub fn set_key_split(p: &mut ArpeggiatorParams, on: bool) {
    p.key_split = on;
    if on && p.remote_lo == 108 && p.arp_lo == 0 && p.arp_hi == 107 {
        (p.remote_lo, p.remote_hi) = (24, 47);
        (p.arp_lo, p.arp_hi) = (48, 83);
    }
}

/// Clic su un numero di passo della griglia: accende o spegne il passo.
pub fn toggle_step(p: &mut ArpeggiatorParams, i: usize) {
    let s = &mut p.steps[i];
    let on = s.on && !s.rest;
    s.on = !on;
    s.rest = false;
}

/// Trascinamento orizzontale della barra: lunghezza a scatti del 25 % (libera con Maiusc);
/// oltre il passo successivo crea la legatura e accende quel passo.
pub fn set_step_length(p: &mut ArpeggiatorParams, i: usize, frac: f32, free: bool) {
    if frac > 1.1 && i + 1 < 16 {
        p.steps[i].tie = true;
        p.steps[i].length = 100;
        let chord = p.steps[i].chord;
        let n = &mut p.steps[i + 1];
        n.on = true;
        n.rest = false;
        n.chord = chord;
        return;
    }
    let f = frac.clamp(0.05, 1.0);
    let f = if free { f } else { ((f * 4.0).round() / 4.0).max(0.25) };
    p.steps[i].tie = false;
    p.steps[i].length = (f * 100.0).round().clamp(1.0, 100.0) as u8;
}

/// Recall Default del menu Pattern: griglia da zero.
pub fn recall_default(p: &mut ArpeggiatorParams) {
    p.steps = [ArpStep::default(); 16];
    p.grid_len = 16;
}

/// Sposta o ridimensiona una zona della tastiera senza sovrapporla all'altra.
/// `which`: 0 = Remote, 1 = Arpeggio. Restituisce false se la modifica è rifiutata.
pub fn set_zone(p: &mut ArpeggiatorParams, which: u8, lo: u8, hi: u8) -> bool {
    if lo > hi || hi > 127 {
        return false;
    }
    let (olo, ohi) = if which == 0 { (p.arp_lo, p.arp_hi) } else { (p.remote_lo, p.remote_hi) };
    if lo <= ohi && olo <= hi {
        return false;
    }
    if which == 0 {
        (p.remote_lo, p.remote_hi) = (lo, hi);
    } else {
        (p.arp_lo, p.arp_hi) = (lo, hi);
    }
    true
}

fn menu<T: Copy + PartialEq>(resp: &egui::Response, cur: &mut T, all: &[T], label: impl Fn(T) -> String) {
    egui::Popup::menu(resp).show(|ui| {
        for &v in all {
            if crate::theme::sel_label(ui, *cur == v, label(v)).clicked() {
                *cur = v;
                ui.close();
            }
        }
    });
}

/// Corpo della finestra. `salt` distingue lo stato (scheda aperta) di finestre diverse.
/// Preset di fabbrica di Sonora (nomi inventati): direzione, rate, ottave, lunghezza nota.
pub const PRESETS: [(&str, ArpMode, ArpRate, u8, f32); 8] = [
    ("Bright Climb", ArpMode::Up, ArpRate::Q16, 2, 80.0),
    ("Falling Steps", ArpMode::Down, ArpRate::Q8, 1, 90.0),
    ("Pendulum Eights", ArpMode::UpDown, ArpRate::Q8, 2, 70.0),
    ("Fold Inward", ArpMode::OutsideIn, ArpRate::Q16, 1, 60.0),
    ("Scatter Sixteens", ArpMode::Random, ArpRate::Q16, 3, 50.0),
    ("Played Back", ArpMode::AsPlayed, ArpRate::Q8T, 1, 90.0),
    ("Triplet Run", ArpMode::Up, ArpRate::Q16T, 2, 75.0),
    ("Octave Spiral", ArpMode::UpDown, ArpRate::Q32, 4, 40.0),
];

/// Applica un preset di fabbrica (gli altri parametri tornano al default).
pub fn apply_preset(p: &mut ArpeggiatorParams, k: usize) {
    let (_, d, r, o, l) = PRESETS[k.min(PRESETS.len() - 1)];
    *p = ArpeggiatorParams { direction: d, rate: r, octaves: o, note_length: l, ..Default::default() };
}

/// Nomi delle direzioni come nel menu degli Smart Control (s4_155).
pub fn order_label(m: ArpMode) -> &'static str {
    match m {
        ArpMode::Up => "Up",
        ArpMode::Down => "Down",
        ArpMode::UpDown => "Up & Down",
        ArpMode::OutsideIn => "Outside-In",
        ArpMode::Random => "Random",
        ArpMode::AsPlayed => "As Played",
    }
}

/// Pulsante Arpeggiatore degli Smart Control (in alto a destra) e menu accanto (s4_155):
/// il pulsante inserisce o toglie l'Arpeggiator nello slot Effetto MIDI della traccia;
/// il menu (solo con l'Arpeggiator inserito) cambia Note Order, Rate, Octave Range,
/// apre la finestra o carica un preset.
pub fn smart_button(app: &mut crate::app::SonoraApp, ui: &mut Ui) {
    use engine::mix::MidiFx;
    let Some(tid) = app.selected_track else { return };
    let Some(t) = app.project.track_mut(tid) else { return };
    if t.is_audio() || t.is_aux_channel() {
        return;
    }
    let k = t.midi_fx.iter().position(|f| matches!(f, MidiFx::Arpeggiator(_)));
    let s = super::UI_SCALE;
    let (r, resp) = ui.allocate_exact_size(vec2(24.0 * s, 17.0 * s), Sense::click());
    let on = k.is_some();
    let pt = ui.painter();
    pt.rect_filled(r, 3.0, if on { Color32::from_rgb(0x2f, 0x7c, 0xd6) } else { Color32::from_gray(0x4a) });
    // Icona: tre gradini ascendenti.
    let ic = if on { Color32::WHITE } else { Color32::from_gray(0xc8) };
    for j in 0..3 {
        let x = r.left() + r.width() * (0.25 + 0.18 * j as f32);
        let h = r.height() * (0.25 + 0.17 * j as f32);
        pt.rect_filled(Rect::from_min_max(pos2(x, r.bottom() - 3.0 - h), pos2(x + r.width() * 0.12, r.bottom() - 3.0)), 1.0, ic);
    }
    let resp = resp.on_hover_text(tx("Arpeggiatore", "Arpeggiator"));
    if resp.clicked() {
        match k {
            Some(k) => {
                t.midi_fx.remove(k);
                if app.midi_fx_window.is_some_and(|w| w.0 == tid) {
                    app.midi_fx_window = None;
                }
            }
            None => t.midi_fx.insert(0, MidiFx::Arpeggiator(Default::default())),
        }
        return;
    }
    let Some(k) = k else { return };
    let mut open = false;
    let mr = ui.add(crate::theme::btnw(ui, egui::RichText::new("▾").size(11.0)).fill(Color32::from_gray(0x4a)).min_size(vec2(14.0 * s, 17.0 * s)));
    let Some(MidiFx::Arpeggiator(p)) = t.midi_fx.get_mut(k) else { return };
    egui::Popup::menu(&mr).show(|ui| {
        crate::theme::menu_btn(ui, "Note Order", |ui| {
            for m in ArpMode::ALL {
                if crate::theme::sel_label(ui, p.direction == m, order_label(m)).clicked() {
                    p.direction = m;
                    ui.close();
                }
            }
        });
        crate::theme::menu_btn(ui, "Rate", |ui| {
            for r in ArpRate::ARP {
                if crate::theme::sel_label(ui, p.rate == r, r.label()).clicked() {
                    p.rate = r;
                    ui.close();
                }
            }
        });
        crate::theme::menu_btn(ui, "Octave Range", |ui| {
            for o in 1..=4u8 {
                if crate::theme::sel_label(ui, p.octaves == o, o.to_string()).clicked() {
                    p.octaves = o;
                    ui.close();
                }
            }
        });
        ui.separator();
        if crate::theme::btn(ui, tx("Apri arpeggiatore…", "Open Arpeggiator…")).clicked() {
            open = true;
            ui.close();
        }
        ui.separator();
        for (j, pr) in PRESETS.iter().enumerate() {
            if crate::theme::btn(ui, pr.0).clicked() {
                apply_preset(p, j);
                ui.close();
            }
        }
    });
    if open {
        app.midi_fx_window = Some((tid, k));
    }
}

/// Scheda iniziale per le prove a schermo (`SONORA_OPEN_ARP=n`).
static DEBUG_TAB: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn debug_tab(n: usize) {
    DEBUG_TAB.store(n, std::sync::atomic::Ordering::Relaxed);
}

pub fn body(ui: &mut Ui, p: &mut ArpeggiatorParams, salt: Id) {
    let s = (ui.available_width() / W).clamp(0.75, 3.0);
    let ext_id = salt.with("ext");
    let tab_id = salt.with("tab");
    let ext = ui.data(|d| d.get_temp::<bool>(ext_id)).unwrap_or(false);
    let mut tab = ui.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or_else(|| DEBUG_TAB.load(std::sync::atomic::Ordering::Relaxed)).min(3);
    let total = H + if ext { EXT_H } else { 0.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(W * s, total * s), Sense::hover());
    let cx = Cx { o: rect.min, s };
    let pt = ui.painter_at(rect);
    pt.rect_filled(rect, 0.0, th::FRAME);

    top_strip(ui, &pt, cx, p, salt);
    note_order(ui, &pt, cx, p, salt);

    super::tabs(ui, salt.with("tabs"), cx.r(8.0, 192.0, 472.0, 23.0), &["PATTERN", "OPTIONS", "KEYBOARD", "CONTROLLER"], &mut tab, cx.font(13.0));
    ui.data_mut(|d| d.insert_temp(tab_id, tab));
    match tab {
        0 => pattern_tab(ui, &pt, cx, p, salt),
        1 => options_tab(ui, &pt, cx, p, salt),
        2 => keyboard_tab(ui, &pt, cx, p, salt),
        _ => controller_tab(ui, &pt, cx, p, salt),
    }

    if super::name_bar(ui, salt.with("name"), cx.r(0.0, 361.0, W, 19.0), "Arpeggiator", ext, cx.font(11.0)) {
        ui.data_mut(|d| d.insert_temp(ext_id, !ext));
    }
    if ext {
        // Parametri estesi: Silent Capture.
        let r = cx.r(0.0, H, W, EXT_H);
        pt.rect_filled(r, 0.0, Color32::from_gray(0x2a));
        let mut on = p.silent_capture;
        let cr = cx.r(10.0, H + 3.0, 200.0, EXT_H - 6.0);
        if ui.put(cr, egui::Checkbox::new(&mut on, egui::RichText::new("Silent Capture").size(10.0 * s).color(Color32::from_gray(220)))).changed() {
            set_silent_capture(p, on);
        }
    }
}

fn top_strip(ui: &mut Ui, pt: &Painter, cx: Cx, p: &mut ArpeggiatorParams, salt: Id) {
    let s = cx.s;
    pt.rect_filled(cx.r(4.0, 4.0, 134.0, 55.0), 2.0 * s, th::SLATE);
    pt.rect_filled(cx.r(141.0, 4.0, 343.0, 55.0), 2.0 * s, th::SLATE);
    // Play: acceso (arancio) quando l'arpeggiatore è in esecuzione.
    let pr = cx.r(31.0, 14.0, 36.0, 36.0);
    let resp = ui.interact(pr, salt.with("play"), Sense::click()).on_hover_text("Play");
    if resp.clicked() {
        p.play = !p.play;
    }
    let c = pr.center();
    pt.circle_filled(c, 18.0 * s, th::AMBER_DARK);
    pt.circle_filled(c, 16.0 * s, if p.play { th::AMBER } else { th::KNOB_RING });
    pt.circle_filled(c - vec2(0.0, 1.5 * s), 13.0 * s, if p.play { th::AMBER_HI } else { th::PANEL_HI });
    let k = 5.5 * s;
    pt.add(egui::Shape::convex_polygon(vec![c + vec2(-k * 0.7, -k), c + vec2(k, 0.0), c + vec2(-k * 0.7, k)], if p.play { th::ICON_ON } else { th::ICON }, Stroke::NONE));
    // Cattura dell'esecuzione dal vivo: il trascinamento su una traccia non è disponibile,
    // quindi le due icone sono mostrate spente e non reagiscono.
    for (k, (x, y)) in [(86.0, 17.0), (93.0, 38.0)].into_iter().enumerate() {
        let r = cx.r(x, y, 26.0, 13.0);
        let col = th::SLATE_LINE;
        let body = if k == 0 { cx.r(x + 8.0, y, 18.0, 13.0) } else { cx.r(x, y, 18.0, 13.0) };
        pt.rect_stroke(body, 2.0 * s, Stroke::new(s, col), egui::StrokeKind::Inside);
        for j in 0..3 {
            let xx = body.min.x + body.width() * (0.25 + 0.25 * j as f32);
            pt.line_segment([pos2(xx - 1.5 * s, body.center().y), pos2(xx + 1.5 * s, body.center().y)], Stroke::new(s, col));
        }
        let (a, b) = if k == 0 { (pos2(r.min.x, r.center().y), pos2(r.min.x + 9.0 * s, r.center().y)) } else { (pos2(r.max.x - 9.0 * s, r.center().y), pos2(r.max.x, r.center().y)) };
        super::arrow(pt, a, b, s, col);
        ui.interact(r, salt.with(("cap", k)), Sense::hover()).on_hover_text(tx(
            "Cattura dell'esecuzione dal vivo: non disponibile in Sonora",
            "Capture live performance: not available in Sonora",
        ));
    }
    // Latch e Mode.
    if super::push_button(ui, salt.with("latch"), cx.r(162.0, 19.0, 32.0, 26.0), "Latch", p.latch, cx.font(7.5)).clicked() {
        p.latch = !p.latch;
    }
    cx.text(pt, 205.0, 32.0, Align2::LEFT_CENTER, "Mode", 7.5, th::INK);
    let r = super::field(ui, salt.with("lmode"), cx.r(227.0, 26.0, 76.0, 12.0), latch_label(p.latch_mode), FieldStyle::Slate, cx.font(7.5), Sense::click());
    menu(&r, &mut p.latch_mode, &LatchMode::ALL, |m| latch_label(m).to_string());
    // Delete Last e Clear: agiscono sulla memoria del latch nel motore.
    if super::push_button(ui, salt.with("dellast"), cx.r(385.0, 19.0, 32.0, 26.0), "Delete\nLast", false, cx.font(7.0)).clicked() {
        p.delete_last_n = p.delete_last_n.wrapping_add(1);
    }
    if super::push_button(ui, salt.with("clear"), cx.r(433.0, 19.0, 32.0, 26.0), "Clear", false, cx.font(7.5)).clicked() {
        p.clear_n = p.clear_n.wrapping_add(1);
    }
}

fn dir_icon(pt: &Painter, r: Rect, k: usize, on: bool, s: f32) {
    let c = r.center();
    let col = super::icon_color(on);
    let w = 2.4 * s;
    let v = |x: f32, y: f32| c + vec2(x * s, y * s);
    match k {
        0 => super::arrow(pt, v(0.0, 7.0), v(0.0, -7.0), w, col),
        1 => super::arrow(pt, v(0.0, -7.0), v(0.0, 7.0), w, col),
        2 => {
            super::arrow(pt, v(-4.5, 7.0), v(-4.5, -7.0), w, col);
            super::arrow(pt, v(4.5, -7.0), v(4.5, 7.0), w, col);
        }
        3 => {
            super::arrow(pt, v(0.0, -11.0), v(0.0, -1.0), w, col);
            super::arrow(pt, v(0.0, 11.0), v(0.0, 1.0), w, col);
        }
        4 => {
            for sg in [1.0f32, -1.0] {
                pt.add(egui::Shape::line(vec![v(-10.0, -5.0 * sg), v(-5.0, -5.0 * sg), v(2.0, 5.0 * sg), v(5.0, 5.0 * sg)], Stroke::new(w, col)));
                super::arrow(pt, v(4.0, 5.0 * sg), v(11.0, 5.0 * sg), w, col);
            }
        }
        _ => {
            // Mano aperta: palmo, quattro dita e pollice.
            pt.rect_filled(Rect::from_min_max(v(-5.0, -1.0), v(6.0, 10.0)), 2.5 * s, col);
            for (x, top) in [(-5.0, -7.0), (-2.2, -10.0), (0.6, -9.5), (3.4, -7.0)] {
                pt.rect_filled(Rect::from_min_max(v(x, top), v(x + 2.3, 2.0)), 1.1 * s, col);
            }
            pt.add(egui::Shape::convex_polygon(vec![v(-5.0, 4.0), v(-9.0, 0.0), v(-8.0, -1.5), v(-4.0, 1.0)], col, Stroke::NONE));
        }
    }
}

fn note_order(ui: &mut Ui, pt: &Painter, cx: Cx, p: &mut ArpeggiatorParams, salt: Id) {
    let s = cx.s;
    pt.rect_filled(cx.r(4.0, 63.0, 480.0, 25.0), 0.0, th::SLATE);
    cx.text(pt, 244.0, 75.5, Align2::CENTER_CENTER, "NOTE ORDER", 14.0, th::AMBER);
    pt.rect_filled(cx.r(4.0, 88.0, 480.0, 99.0), 0.0, th::PANEL);
    // Rate: manopola a scatti (Slow → Fast) e campo con menu.
    let rates = rates_slow_to_fast();
    let mut idx = rates.iter().position(|r| *r == p.rate).unwrap_or(0);
    let def = rates.iter().position(|r| *r == ArpRate::Q16).unwrap_or(0);
    cx.text(pt, 49.0, 96.0, Align2::CENTER_CENTER, "Rate", 7.5, th::INK);
    let fr = super::field(ui, salt.with("ratef"), cx.r(20.0, 102.0, 60.0, 11.0), rate_label(p.rate), FieldStyle::Light, cx.font(7.5), Sense::click());
    menu(&fr, &mut p.rate, &rates, |r| rate_label(r).to_string());
    if let Some(i) = rates.iter().position(|r| *r == p.rate) {
        idx = i;
    }
    super::knob_stepped(ui, salt.with("rate"), cx.r(23.0, 117.0, 54.0, 54.0), &mut idx, rates.len(), def);
    p.rate = rates[idx];
    super::led(pt, cx.p(76.0, 121.0), 3.0 * s, p.play);
    cx.text(pt, 30.0, 174.0, Align2::CENTER_CENTER, "Slow", 7.0, th::INK);
    cx.text(pt, 69.0, 174.0, Align2::CENTER_CENTER, "Fast", 7.0, th::INK);
    // Sei pulsanti di direzione, mutuamente esclusivi.
    pt.rect_filled(cx.r(100.0, 119.0, 273.0, 39.0), 2.0 * s, th::BEZEL);
    for (k, m) in ArpMode::ALL.into_iter().enumerate() {
        let r = cx.r(101.5 + 45.0 * k as f32, 120.5, 45.0, 36.0);
        let on = p.direction == m;
        let resp = super::lit_button(ui, salt.with(("dir", k)), r, on).on_hover_text(["Up", "Down", "Up/Down", "Outside-in", "Random", "As Played"][k]);
        if resp.clicked() {
            p.direction = m;
        }
        dir_icon(pt, r, k, on, s);
    }
    // Lucchetto di As Played: blocca l'ordine delle note corrente.
    if p.direction == ArpMode::AsPlayed {
        let r = cx.r(376.0, 131.0, 12.0, 14.0);
        if ui.interact(r, salt.with("lock"), Sense::click()).on_hover_text("Lock").clicked() {
            p.direction_lock = !p.direction_lock;
        }
        let col = if p.direction_lock { th::AMBER_DIM } else { th::INK_DIM };
        let c = r.center();
        pt.rect_filled(Rect::from_min_max(c + vec2(-4.5 * s, -0.5 * s), c + vec2(4.5 * s, 6.0 * s)), s, col);
        let shift = if p.direction_lock { 0.0 } else { 3.0 * s };
        pt.add(egui::Shape::line(super::arc(c + vec2(shift, -1.0 * s), 3.0 * s, std::f32::consts::PI, 2.0 * std::f32::consts::PI), Stroke::new(1.4 * s, col)));
    } else {
        p.direction_lock = false;
    }
    // Variation.
    cx.text(pt, 401.0, 103.0, Align2::CENTER_CENTER, "Variation", 7.5, th::INK);
    super::notch_slider(ui, salt.with("var"), cx.r(394.0, 112.0, 14.0, 56.0), &mut p.variation, 4, 1);
    // Oct Range / Inversions: il pulsante scambia il modo, il cursore ne regola il valore.
    let label = if p.octave_mode == ArpOctaveMode::Range { "Oct Range" } else { "Inversions" };
    if super::field(ui, salt.with("octmode"), cx.r(428.0, 97.0, 44.0, 12.0), label, FieldStyle::Light, cx.font(7.5), Sense::click()).clicked() {
        p.octave_mode = if p.octave_mode == ArpOctaveMode::Range { ArpOctaveMode::Inversions } else { ArpOctaveMode::Range };
    }
    let oct = if p.octave_mode == ArpOctaveMode::Range { &mut p.octaves } else { &mut p.inversions };
    super::notch_slider(ui, salt.with("oct"), cx.r(442.0, 112.0, 14.0, 56.0), oct, 4, 1);
    for k in 0..4 {
        let y = 160.0 - 13.5 * k as f32;
        cx.text(pt, 414.0, y, Align2::CENTER_CENTER, &(k + 1).to_string(), 7.0, th::INK);
        cx.text(pt, 462.0, y, Align2::CENTER_CENTER, &(k + 1).to_string(), 7.0, th::INK);
    }
}

/// Etichetta del Rate come nel campo di Logic (terzine «T», puntate «.»).
pub fn rate_label(r: ArpRate) -> &'static str {
    r.label()
}

/// Pulsante su display scuro (Live / Grid): quello attivo ha il contorno arancio.
fn display_button(ui: &mut Ui, pt: &Painter, id: Id, r: Rect, label: &str, on: bool, font: egui::FontId) -> bool {
    let resp = ui.interact(r, id, Sense::click());
    pt.rect_filled(r, 1.5, th::DISPLAY_FIELD);
    if on {
        pt.rect_stroke(r, 1.5, Stroke::new(1.2, th::AMBER), egui::StrokeKind::Inside);
    }
    pt.text(r.center(), Align2::CENTER_CENTER, label, font, if on { th::AMBER_HI } else { th::AMBER });
    resp.clicked()
}

const STEP_X0: f32 = 87.0;
const STEP_W: f32 = 23.87;
const BAR_TOP: f32 = 228.0;
const BAR_H: f32 = 66.0;

fn display_bg(pt: &Painter, cx: Cx) {
    let r = cx.r(10.0, 219.0, 468.0, 131.0);
    pt.rect_filled(r, 2.0 * cx.s, th::DISPLAY);
    pt.rect_stroke(r, 2.0 * cx.s, Stroke::new(1.5 * cx.s, th::DISPLAY_EDGE), egui::StrokeKind::Inside);
}

fn pattern_tab(ui: &mut Ui, pt: &Painter, cx: Cx, p: &mut ArpeggiatorParams, salt: Id) {
    let s = cx.s;
    display_bg(pt, cx);
    // Live e Grid si escludono a vicenda.
    if display_button(ui, pt, salt.with("live"), cx.r(18.0, 229.0, 58.0, 16.0), "Live", !p.grid_on, cx.font(7.5)) {
        p.grid_on = false;
    }
    if display_button(ui, pt, salt.with("grid"), cx.r(18.0, 264.0, 58.0, 16.0), "Grid", p.grid_on, cx.font(7.5)) {
        p.grid_on = true;
    }
    if !p.grid_on {
        // Freccia (solo in Live): passa alla griglia.
        let r = cx.r(40.0, 247.0, 14.0, 15.0);
        let resp = ui.interact(r, salt.with("togrid"), Sense::click()).on_hover_text(tx("Passa alla griglia", "Switch to Grid"));
        let c = r.center();
        pt.add(egui::Shape::convex_polygon(
            vec![c + vec2(-3.0 * s, -6.0 * s), c + vec2(3.0 * s, -6.0 * s), c + vec2(3.0 * s, -1.0 * s), c + vec2(7.0 * s, -1.0 * s), c + vec2(0.0, 6.0 * s), c + vec2(-7.0 * s, -1.0 * s), c + vec2(-3.0 * s, -1.0 * s)],
            th::AMBER_DIM,
            Stroke::NONE,
        ));
        if resp.clicked() {
            p.grid_on = true;
        }
    }
    let glen = p.grid_len.clamp(1, 16) as usize;
    let xl = |i: usize| STEP_X0 + STEP_W * i as f32;
    if p.grid_on {
        // Barre velocity/lunghezza: verticale = velocity (anche di più passi), orizzontale = lunghezza/legatura.
        let area = cx.r(STEP_X0, BAR_TOP, STEP_W * 16.0, BAR_H);
        let resp = ui.interact(area, salt.with("bars"), Sense::click_and_drag());
        let mode_id = salt.with("barmode");
        if let Some(pos) = resp.interact_pointer_pos() {
            let step_at = |x: f32| (((x - area.min.x) / (STEP_W * s)).floor() as i32).clamp(0, 15) as usize;
            let vel_at = |y: f32| (((area.max.y - y) / area.height()).clamp(0.01, 1.0) * 100.0).round() as u8;
            if super::wants_default(ui, &resp) {
                p.steps[step_at(pos.x)] = ArpStep::default();
            } else if resp.drag_started() {
                let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                ui.data_mut(|d| d.insert_temp(mode_id, (step_at(origin.x), 0u8, origin.x, origin.y)));
            } else if resp.dragged() {
                let (st, mut mode, ox, oy) = ui.data(|d| d.get_temp::<(usize, u8, f32, f32)>(mode_id)).unwrap_or((step_at(pos.x), 1, pos.x, pos.y));
                if mode == 0 && (pos.x - ox).abs().max((pos.y - oy).abs()) > 3.0 {
                    mode = if (pos.x - ox).abs() > (pos.y - oy).abs() { 2 } else { 1 };
                    ui.data_mut(|d| d.insert_temp(mode_id, (st, mode, ox, oy)));
                }
                if mode == 1 {
                    let i = step_at(pos.x);
                    if p.steps[i].on && !p.steps[i].rest {
                        p.steps[i].velocity = vel_at(pos.y);
                    }
                } else if mode == 2 {
                    let left = area.min.x + STEP_W * s * st as f32;
                    let free = ui.input(|i| i.modifiers.shift);
                    set_step_length(p, st, (pos.x - left) / (STEP_W * s), free);
                }
            } else if resp.clicked() {
                let i = step_at(pos.x);
                if p.steps[i].on && !p.steps[i].rest {
                    p.steps[i].velocity = vel_at(pos.y);
                }
            }
        }
        for i in 0..16 {
            let st = p.steps[i];
            if !(st.on && !st.rest) {
                continue;
            }
            let h = BAR_H * (st.velocity.min(100) as f32 / 100.0);
            let w = if st.tie { STEP_W } else { (STEP_W - 4.0) * (st.length.min(100) as f32 / 100.0) };
            let col = if i < glen { th::SLATE_DARK } else { th::SLATE_DARK.gamma_multiply(0.45) };
            pt.rect_filled(cx.r(xl(i) + 2.0, BAR_TOP + BAR_H - h, w, h), 0.0, col);
        }
    }
    // Numeri dei passi: in griglia il clic accende o spegne il passo.
    for i in 0..16 {
        let st = p.steps[i];
        let on = st.on && !st.rest;
        let r = cx.r(xl(i), 296.0, STEP_W, 12.0);
        let col = if !p.grid_on {
            th::AMBER.gamma_multiply(0.75)
        } else if on && i < glen {
            th::AMBER_HI
        } else {
            th::AMBER_DARK
        };
        pt.text(r.center(), Align2::CENTER_CENTER, (i + 1).to_string(), cx.font(7.5), col);
        if p.grid_on {
            if ui.interact(r, salt.with(("step", i)), Sense::click()).clicked() {
                toggle_step(p, i);
            }
            // Accordo del passo: tre tacche impilate.
            let cr = cx.r(xl(i) + 6.0, 309.0, STEP_W - 12.0, 12.0);
            if ui.interact(cr, salt.with(("chord", i)), Sense::click()).on_hover_text("Chord").clicked() {
                p.steps[i].chord = !p.steps[i].chord;
            }
            let cc = if p.steps[i].chord { th::AMBER_HI } else { th::AMBER_DARK };
            for j in 0..3 {
                pt.rect_filled(Rect::from_center_size(cr.center() + vec2(0.0, (j as f32 - 1.0) * 3.2 * s), vec2(3.6 * s, 2.0 * s)), s, cc);
            }
        }
    }
    // Barra della lunghezza della griglia (Cycle length) con maniglia.
    let track = cx.r(STEP_X0, 327.0, STEP_W * 16.0, 3.0);
    pt.rect_filled(track, s, Color32::from_rgb(0x2a, 0x22, 0x1a));
    if p.grid_on {
        let hit = track.expand2(vec2(0.0, 5.0 * s));
        let resp = ui.interact(hit, salt.with("glen"), Sense::click_and_drag());
        if super::wants_default(ui, &resp) {
            p.grid_len = 16;
        } else if let Some(pos) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() {
                p.grid_len = (((pos.x - track.min.x) / (STEP_W * s)).round() as i32).clamp(1, 16) as u8;
            }
        }
        let glen = p.grid_len.clamp(1, 16) as f32;
        pt.rect_filled(cx.r(STEP_X0, 327.0, STEP_W * glen, 3.0), s, th::AMBER_DARK);
        pt.rect_filled(cx.r(STEP_X0 + STEP_W * glen - 7.0, 325.5, 7.0, 6.0), s, th::AMBER_DIM);
        // Menu Pattern: «Custom» quando la griglia è stata modificata.
        let custom = p.steps != [ArpStep::default(); 16] || p.grid_len != 16;
        let r = super::field(ui, salt.with("patmenu"), cx.r(18.0, 323.0, 58.0, 11.0), if custom { "Custom" } else { "Default" }, FieldStyle::Dark, cx.font(7.5), Sense::click());
        egui::Popup::menu(&r).show(|ui| {
            if crate::theme::btn(ui, "Recall Default").clicked() {
                recall_default(p);
                ui.close();
            }
        });
    }
}

/// Manopola continua con etichetta e campo valore sopra. Restituisce il valore reale.
#[allow(clippy::too_many_arguments)]
fn opt_knob(ui: &mut Ui, pt: &Painter, cx: Cx, id: Id, x: f32, label: Option<&str>, v: &mut f32, min: f32, max: f32, def: f32, bipolar: bool) {
    let text = format!("{:.0} %", *v);
    if let Some(l) = label {
        cx.text(pt, x, 243.0, Align2::CENTER_CENTER, l, 7.5, th::INK);
    }
    let mut n = ((*v - min) / (max - min)).clamp(0.0, 1.0);
    let dn = (def - min) / (max - min);
    let fr = super::field(ui, id.with("f"), cx.r(x - 19.0, 253.0, 38.0, 11.0), &text, FieldStyle::Light, cx.font(7.5), Sense::click_and_drag());
    let a = super::drag_norm(ui, &fr, &mut n, dn);
    let old = n;
    super::knob(ui, id, cx.r(x - 21.0, 268.0, 42.0, 42.0), &mut n, dn, bipolar);
    if a || n != old {
        *v = min + n * (max - min);
    }
}

fn options_tab(ui: &mut Ui, pt: &Painter, cx: Cx, p: &mut ArpeggiatorParams, salt: Id) {
    let s = cx.s;
    let line = Stroke::new(s, th::INK_DIM);
    // Note Length (1–150 %) e Random.
    opt_knob(ui, pt, cx, salt.with("nl"), 47.0, Some("Note Length"), &mut p.note_length, 1.0, 150.0, 90.0, false);
    opt_knob(ui, pt, cx, salt.with("nlr"), 114.0, Some("Random"), &mut p.random_len, 0.0, 100.0, 0.0, false);
    pt.line_segment([cx.p(70.0, 289.0), cx.p(91.0, 289.0)], line);
    // Velocity (0 % = tutte alla velocity di base, 100 % = come suonate) e Crescendo/Random.
    opt_knob(ui, pt, cx, salt.with("vel"), 200.0, Some("Velocity"), &mut p.velocity, 0.0, 100.0, 100.0, false);
    let cres = p.cresc_mode == CrescMode::Crescendo;
    if super::field(ui, salt.with("cmode"), cx.r(245.0, 237.0, 44.0, 12.0), if cres { "Crescendo" } else { "Random" }, FieldStyle::Light, cx.font(7.5), Sense::click()).clicked() {
        p.cresc_mode = if cres { CrescMode::Random } else { CrescMode::Crescendo };
        p.crescendo = 0.0;
    }
    let (lo, bip) = if p.cresc_mode == CrescMode::Crescendo { (-100.0, true) } else { (0.0, false) };
    p.crescendo = p.crescendo.clamp(lo, 100.0);
    opt_knob(ui, pt, cx, salt.with("cres"), 267.0, None, &mut p.crescendo, lo, 100.0, 0.0, bip);
    pt.line_segment([cx.p(223.0, 289.0), cx.p(244.0, 289.0)], line);
    // Velocity di base: campo da trascinare in verticale (1–127).
    pt.line_segment([cx.p(187.0, 306.0), cx.p(181.0, 314.0)], line);
    pt.line_segment([cx.p(213.0, 306.0), cx.p(219.0, 314.0)], line);
    let fr = super::field(ui, salt.with("vbase"), cx.r(158.0, 315.0, 38.0, 11.0), &p.velocity_base.to_string(), FieldStyle::Light, cx.font(7.5), Sense::click_and_drag());
    if super::wants_default(ui, &fr) {
        p.velocity_base = 80;
    } else if fr.dragged() {
        let acc_id = salt.with("vbacc");
        let acc = ui.data(|d| d.get_temp::<f32>(acc_id)).unwrap_or(0.0) - fr.drag_delta().y * 0.5;
        let step = acc.trunc();
        ui.data_mut(|d| d.insert_temp(acc_id, acc - step));
        p.velocity_base = (p.velocity_base as f32 + step).clamp(1.0, 127.0) as u8;
    }
    cx.text(pt, 221.0, 320.5, Align2::CENTER_CENTER, "As Played", 7.5, th::INK);
    // Swing.
    // Swing: scala di Logic (50 % = dritto). Il motore usa 0–100 = ritardo 0–½ passo,
    // cioè 50–75 % nella scala di Logic.
    let mut sw = 50.0 + p.swing / 4.0;
    opt_knob(ui, pt, cx, salt.with("swing"), 353.0, Some("Swing"), &mut sw, 50.0, 75.0, 50.0, false);
    p.swing = ((sw - 50.0) * 4.0).clamp(0.0, 100.0);
    // Cycle Length: By Grid · 1–32 · As Played.
    cx.text(pt, 438.0, 243.0, Align2::CENTER_CENTER, "Cycle Length", 7.5, th::INK);
    let mut ci = cycle_index(p.cycle);
    let text = match p.cycle {
        ArpCycle::ByGrid => "By Grid".to_string(),
        ArpCycle::Notes(n) => n.to_string(),
        ArpCycle::AsPlayed => "As Played".to_string(),
    };
    let fr = super::field(ui, salt.with("cycf"), cx.r(417.0, 253.0, 42.0, 11.0), &text, FieldStyle::Light, cx.font(7.5), Sense::click());
    egui::Popup::menu(&fr).show(|ui| {
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for i in 0..34 {
                let c = cycle_from_index(i);
                let l = match c {
                    ArpCycle::ByGrid => "By Grid".to_string(),
                    ArpCycle::Notes(n) => n.to_string(),
                    ArpCycle::AsPlayed => "As Played".to_string(),
                };
                if crate::theme::sel_label(ui, p.cycle == c, l).clicked() {
                    ci = i;
                    ui.close();
                }
            }
        });
    });
    super::knob_stepped(ui, salt.with("cyc"), cx.r(417.0, 268.0, 42.0, 42.0), &mut ci, 34, 33);
    p.cycle = cycle_from_index(ci);
    pt.line_segment([cx.p(425.0, 306.0), cx.p(421.0, 314.0)], line);
    pt.line_segment([cx.p(451.0, 306.0), cx.p(455.0, 314.0)], line);
    cx.text(pt, 421.0, 320.5, Align2::CENTER_CENTER, "Grid", 7.5, th::INK);
    cx.text(pt, 457.0, 320.5, Align2::CENTER_CENTER, "As Played", 7.5, th::INK);
}

const KB_LO: u8 = 21;
const KB_HI: u8 = 108;

fn keyboard_tab(ui: &mut Ui, pt: &Painter, cx: Cx, p: &mut ArpeggiatorParams, salt: Id) {
    let s = cx.s;
    display_bg(pt, cx);
    let lab = th::AMBER_DIM;
    cx.text(pt, 21.0, 234.5, Align2::LEFT_CENTER, "Input Snap", 7.5, lab);
    let r = super::field(ui, salt.with("snap"), cx.r(61.0, 229.0, 60.0, 11.0), snap_label(p.input_snap), FieldStyle::Dark, cx.font(7.5), Sense::click());
    menu(&r, &mut p.input_snap, &ArpSnap::ALL, |m| snap_label(m).to_string());
    cx.text(pt, 131.0, 234.5, Align2::LEFT_CENTER, "Root", 7.5, lab);
    let r = super::field(ui, salt.with("root"), cx.r(150.0, 229.0, 42.0, 11.0), ROOTS[(p.scale_root % 12) as usize], FieldStyle::Dark, cx.font(7.5), Sense::click());
    menu(&r, &mut p.scale_root, &(0..12u8).collect::<Vec<_>>(), |i| ROOTS[i as usize].to_string());
    cx.text(pt, 203.0, 234.5, Align2::LEFT_CENTER, "Scale", 7.5, lab);
    let r = super::field(ui, salt.with("scale"), cx.r(224.0, 229.0, 82.0, 11.0), SCALES[(p.scale as usize).min(16)], FieldStyle::Dark, cx.font(7.5), Sense::click());
    menu(&r, &mut p.scale, &(0..17u8).collect::<Vec<_>>(), |i| SCALES[i as usize].to_string());
    cx.text(pt, 437.0, 234.5, Align2::RIGHT_CENTER, "Keyboard Split", 7.5, lab);
    if super::power_button(ui, salt.with("split"), cx.r(442.0, 224.0, 23.0, 21.0), p.key_split).clicked() {
        set_key_split(p, !p.key_split);
    }
    // Tastiera: senza split tutti i tasti arpeggiano; con lo split i colori indicano le zone.
    let kr = cx.r(28.0, 270.0, 432.0, 49.0);
    let pc = p.clone();
    let keys = super::keyboard(pt, kr, KB_LO, KB_HI, |n| {
        if !pc.key_split || (n >= pc.arp_lo && n <= pc.arp_hi && !(n >= pc.remote_lo && n <= pc.remote_hi)) {
            th::AMBER
        } else if n >= pc.remote_lo && n <= pc.remote_hi {
            th::ZONE_REMOTE
        } else {
            th::ZONE_THROUGH
        }
    });
    for (n, r) in &keys {
        if n % 12 == 0 && *n < KB_HI {
            pt.text(pos2(r.center().x, kr.max.y + 5.0 * s), Align2::CENTER_CENTER, format!("C{}", *n as i32 / 12 - 2), cx.font(6.8), lab);
        }
    }
    if !p.key_split {
        return;
    }
    // Barre delle zone sopra la tastiera: maniglie per ridimensionare, nome per spostare.
    let whites: Vec<(u8, Rect)> = keys.iter().filter(|(n, _)| !super::is_black(*n)).cloned().collect();
    let x_of = |n: u8, right: bool| {
        let n = n.clamp(KB_LO, KB_HI);
        let k = whites.iter().rev().find(|(w, _)| *w <= n).map(|(_, r)| *r).unwrap_or(whites[0].1);
        if right { k.max.x } else { k.min.x }
    };
    let note_at = |x: f32| whites.iter().find(|(_, r)| x < r.max.x).map(|(n, _)| *n).unwrap_or(KB_HI);
    for which in 0..2u8 {
        let (lo, hi, name, col) = if which == 0 { (p.remote_lo, p.remote_hi, "Remote", th::ZONE_REMOTE) } else { (p.arp_lo, p.arp_hi, "Arpeggio", th::AMBER) };
        if lo > KB_HI || hi < KB_LO {
            continue;
        }
        let bar = Rect::from_min_max(pos2(x_of(lo, false), cx.p(0.0, 255.0).y), pos2(x_of(hi, true), cx.p(0.0, 266.0).y));
        pt.rect_filled(bar, s, col.gamma_multiply(0.28));
        pt.text(bar.center(), Align2::CENTER_CENTER, name, cx.font(7.0), col);
        let hw = 7.0 * s;
        for (k, hx) in [(0u8, bar.min.x), (1u8, bar.max.x - hw)] {
            let hr = Rect::from_min_size(pos2(hx, bar.min.y), vec2(hw, bar.height()));
            for j in 0..3 {
                let x = hr.min.x + hw * (0.3 + 0.2 * j as f32);
                pt.line_segment([pos2(x, hr.min.y + 2.0 * s), pos2(x, hr.max.y - 2.0 * s)], Stroke::new(s * 0.7, col));
            }
            let resp = ui.interact(hr, salt.with(("zh", which, k)), Sense::drag());
            if resp.dragged() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let n = note_at(pos.x);
                    if k == 0 {
                        set_zone(p, which, n.min(hi), hi);
                    } else {
                        // L'estremo destro comprende gli eventuali tasti neri prima del bianco successivo.
                        let top = if n < KB_HI && super::is_black(n + 1) { n + 1 } else { n };
                        set_zone(p, which, lo, top.max(lo));
                    }
                }
            }
        }
        let mid = Rect::from_min_max(pos2(bar.min.x + hw, bar.min.y), pos2(bar.max.x - hw, bar.max.y));
        let resp = ui.interact(mid, salt.with(("zm", which)), Sense::drag());
        let acc_id = salt.with(("zacc", which));
        if resp.dragged() {
            let ww = kr.width() / whites.len() as f32;
            let acc = ui.data(|d| d.get_temp::<f32>(acc_id)).unwrap_or(0.0) + resp.drag_delta().x / ww * 12.0 / 7.0;
            let st = acc.trunc();
            ui.data_mut(|d| d.insert_temp(acc_id, acc - st));
            let d = st as i16;
            let (nlo, nhi) = (lo as i16 + d, hi as i16 + d);
            if d != 0 && nlo >= 0 && nhi <= 127 {
                set_zone(p, which, nlo as u8, nhi as u8);
            }
        }
    }
}

fn controller_tab(ui: &mut Ui, pt: &Painter, cx: Cx, p: &mut ArpeggiatorParams, salt: Id) {
    let s = cx.s;
    cx.text(pt, 84.0, 262.5, Align2::RIGHT_CENTER, "MIDI Controller", 7.5, th::INK);
    cx.text(pt, 84.0, 296.5, Align2::RIGHT_CENTER, "Destination", 7.5, th::INK);
    let tri = |x: f32| {
        let c = cx.p(x, 280.0);
        pt.add(egui::Shape::convex_polygon(vec![c + vec2(-3.0 * s, -2.0 * s), c + vec2(3.0 * s, -2.0 * s), c + vec2(0.0, 2.5 * s)], th::INK_DIM, Stroke::NONE));
    };
    tri(66.0);
    for k in 0..4 {
        let x = 91.0 + 92.4 * k as f32;
        let c: &mut ArpCtl = &mut p.ctl[k];
        let r = super::field(ui, salt.with(("ccf", k)), cx.r(x, 257.0, 73.0, 11.0), &cc_label(c.cc), FieldStyle::Light, cx.font(7.5), Sense::click());
        egui::Popup::menu(&r).show(|ui| {
            if crate::theme::sel_label(ui, c.cc.is_none(), "Off").clicked() {
                c.cc = None;
                ui.close();
            }
            for g in 0..4u8 {
                crate::theme::menu_btn(ui, format!("{}–{}", g * 32, g * 32 + 31), |ui| {
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for n in g * 32..g * 32 + 32 {
                            if crate::theme::sel_label(ui, c.cc == Some(n), cc_label(Some(n))).clicked() {
                                c.cc = Some(n);
                                ui.close();
                            }
                        }
                    });
                });
            }
        });
        tri(x + 36.5);
        let r = super::field(ui, salt.with(("dstf", k)), cx.r(x, 291.0, 73.0, 11.0), c.dest.label(), FieldStyle::Light, cx.font(7.5), Sense::click());
        menu(&r, &mut c.dest, &ArpDest::ALL, |d| d.label().to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_va_da_lento_a_veloce_e_il_default_e_un_sedicesimo() {
        let r = rates_slow_to_fast();
        assert_eq!(r.len(), ArpRate::ARP.len());
        assert_eq!((r[0], r[r.len() - 1]), (ArpRate::Q4D, ArpRate::Q128T));
        assert!(r.windows(2).all(|w| w[0].ticks() >= w[1].ticks()));
        assert_eq!(ArpeggiatorParams::default().rate, ArpRate::Q16);
    }

    #[test]
    fn preset_degli_smart_control() {
        let mut p = ArpeggiatorParams::default();
        p.swing = 40.0;
        apply_preset(&mut p, 2);
        assert_eq!((p.direction, p.rate, p.octaves), (ArpMode::UpDown, ArpRate::Q8, 2));
        assert_eq!(p.swing, 0.0);
        assert_eq!(order_label(ArpMode::OutsideIn), "Outside-In");
    }

    #[test]
    fn default_come_nell_audit() {
        // s4_156–159: Mode Transpose, Note Length 90 %, Velocity 100 %, base 80, Random,
        // Cycle Length As Played, Link to Rate, C, Chromatic, 64 Sustain → Latch.
        let p = ArpeggiatorParams::default();
        assert_eq!(p.latch_mode, LatchMode::Transpose);
        assert!(!p.latch && p.play && !p.grid_on);
        assert_eq!((p.note_length, p.random_len, p.velocity, p.velocity_base), (90.0, 0.0, 100.0, 80));
        assert_eq!(p.cresc_mode, CrescMode::Random);
        assert_eq!(p.cycle, ArpCycle::AsPlayed);
        assert_eq!((p.input_snap, p.scale_root, p.scale, p.key_split), (ArpSnap::LinkRate, 0, 0, false));
        assert_eq!(cc_label(p.ctl[0].cc), "64 Sustain");
        assert_eq!(p.ctl[0].dest.label(), "Latch");
        assert!(p.ctl[1..].iter().all(|c| cc_label(c.cc) == "Off" && c.dest.label() == "None"));
        assert_eq!((p.variation, p.octaves, p.direction), (1, 1, ArpMode::Up));
    }

    #[test]
    fn cycle_length_copre_griglia_note_e_come_suonato() {
        assert_eq!(cycle_from_index(0), ArpCycle::ByGrid);
        assert_eq!(cycle_from_index(33), ArpCycle::AsPlayed);
        for i in 0..34 {
            assert_eq!(cycle_index(cycle_from_index(i)), i);
        }
    }

    #[test]
    fn passi_della_griglia() {
        let mut p = ArpeggiatorParams::default();
        toggle_step(&mut p, 2);
        assert!(!p.steps[2].on);
        toggle_step(&mut p, 2);
        assert!(p.steps[2].on && !p.steps[2].rest);
        // Lunghezza a scatti del 25 %, libera con Maiusc.
        set_step_length(&mut p, 0, 0.62, false);
        assert_eq!(p.steps[0].length, 50);
        set_step_length(&mut p, 0, 0.62, true);
        assert_eq!(p.steps[0].length, 62);
        // Oltre il passo successivo: legatura, e il passo spento a destra si accende.
        p.steps[1].on = false;
        set_step_length(&mut p, 0, 1.4, false);
        assert!(p.steps[0].tie && p.steps[1].on);
        set_step_length(&mut p, 0, 1.0, false);
        assert!(!p.steps[0].tie);
        p.grid_len = 7;
        recall_default(&mut p);
        assert_eq!((p.steps, p.grid_len), ([ArpStep::default(); 16], 16));
    }

    #[test]
    fn silent_capture_e_zone() {
        let mut p = ArpeggiatorParams::default();
        set_silent_capture(&mut p, true);
        assert!(p.silent_capture && p.latch && p.latch_mode == LatchMode::Add);
        set_silent_capture(&mut p, false);
        assert_eq!(p.latch_mode, LatchMode::Transpose);
        set_key_split(&mut p, true);
        assert!(p.key_split && p.remote_hi < p.arp_lo && p.arp_hi < 127);
        // Le zone non si possono sovrapporre.
        assert!(!set_zone(&mut p, 0, 24, 60));
        assert!(set_zone(&mut p, 0, 24, 40));
        assert!(set_zone(&mut p, 1, 41, 90));
    }
}
