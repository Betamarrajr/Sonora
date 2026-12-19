//! Step sequencer come in Logic Pro 12.3: barra (menu locali, Browser motivi, inspector locale,
//! MIDI In/Out, Mono, Registrazione dal vivo, Anteprima, zoom, ampiezza dello step), controlli del
//! motivo, intestazioni delle righe e sotto-righe, griglia degli step, popup di frequenza e
//! direzione, menu Modifica/Funzioni/Vista, inspector Motivo/Riga/Step, Browser motivi, dialogo
//! Rendi casuale, Apprendi, registrazione a step e dal vivo, scorciatoie.
//!
//! Geometria in punti dal dump AX `stepsequencer_motivo_libreria_1440x900_IT.json` (editor da
//! x 649, y 571 nella finestra 1440×900) e colori campionati dal PNG
//! `stepsequencer_motivo_libreria_1440x900.png`. Il modello è in `engine::stepseq`.

use crate::app::SonoraApp;
use crate::menumodel::Mb;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Id, Key, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use engine::stepseq::{em, Step, StepPattern, StepPlayMode, StepRate, StepRow};
use engine::tx;

// ------------------------------------------------------------------ colori (PNG)

const BAR: Color32 = Color32::from_rgb(0x47, 0x47, 0x47);
const LINE: Color32 = Color32::from_rgb(0x3f, 0x3f, 0x3f);
const HEAD: Color32 = Color32::from_rgb(0x3d, 0x3d, 0x3d);
const HEAD_SEL: Color32 = Color32::from_rgb(0x52, 0x52, 0x52);
const HEAD_SEP: Color32 = Color32::from_rgb(0x2f, 0x2f, 0x2f);
const GRID: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1c);
const GRID_SEP: Color32 = Color32::from_rgb(0x0f, 0x0f, 0x0f);
const GRID_HEAD: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
const CTL_ROW: Color32 = Color32::from_rgb(0x4e, 0x4e, 0x4e);
const CTL_ROW_EDGE: Color32 = Color32::from_rgb(0x32, 0x32, 0x32);
const CTL_PAT: Color32 = Color32::from_rgb(0x58, 0x58, 0x58);
const CTL_PAT_EDGE: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3a);
const CTL_OFF: Color32 = Color32::from_rgb(0x45, 0x45, 0x45);
const MODE_TXT: Color32 = Color32::from_rgb(0xc4, 0xc4, 0xc4);
const PILL: Color32 = Color32::from_rgb(0x2b, 0x2b, 0x2b);
const PILL_TXT: Color32 = Color32::from_rgb(0xa1, 0x8a, 0xff);
const LEN_BG: Color32 = Color32::from_rgb(0x45, 0x45, 0x45);
const LEN_EDGE: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
const THUMB: Color32 = Color32::from_rgb(0x74, 0x74, 0x74);
const OUT_ON: Color32 = Color32::from_rgb(0x27, 0x8b, 0x3c);
const LEARN_ADD: Color32 = Color32::from_rgb(0xd9, 0x3b, 0x30);
const LEARN_ASSIGN: Color32 = Color32::from_rgb(0xe0, 0x9a, 0x1c);
/// Viola della regione motivo (testo del nome della regione nel PNG: #a18aff).
pub const PATTERN_COLOR: Color32 = Color32::from_rgb(0x9b, 0x7c, 0xf4);

// ------------------------------------------------------------------ geometria (AX, punti)

/// Larghezza delle intestazioni (649…1016) e inizio della griglia (1026).
pub const HEAD_W: f32 = 367.0;
pub const GRID_X: f32 = 377.0;
/// Cella dello step (AX: pulsanti 24×49).
pub const CELL: f32 = 24.0;
/// Riga dei controlli del motivo: Logic 13 (AX stepsequencer_motivo_2560x1396: gruppo da 950,
/// controlli a 961 alti 24, prima riga a 990) = 40 pt, controlli a +11 alti 24.
pub const PAT_H: f32 = 40.0;
pub const PAT_CTL_Y: f32 = 11.0;
pub const PAT_CTL_H: f32 = 24.0;
/// Controlli di una riga (AX 13: riga a 990, controlli a 1013 alti 23; popup del nome a +2).
pub const ROW_CTL_Y: f32 = 23.0;
pub const ROW_CTL_H: f32 = 23.0;
pub const SCROLL_W: f32 = 16.0;

/// Altezza della riga dallo Zoom verticale (AX: 0,5802 → 49 pt). Estremi: ipotesi (30…63).
pub fn row_h(vz: f32) -> f32 {
    (30.0 + 32.75 * vz.clamp(0.0, 1.0)).round()
}

/// Rettangoli dei controlli di un'intestazione (x relative al bordo sinistro dell'editor, AX 13:
/// Muto/Assolo 55…99, Frequenza 103…163, Direzione 167…210, Ruota 213…258, Riduci/Aumenta
/// 260…305, Casuale 308…330; il pulsante Cancella non compare nell'AX della 13 e resta a 334).
#[derive(Clone, Copy, Debug)]
pub struct Ctl {
    pub ms: [Rect; 2],
    pub rate: Rect,
    pub dir: Rect,
    pub rot: [Rect; 2],
    pub inc: [Rect; 2],
    pub rnd: Rect,
    pub clr: Rect,
}

pub fn ctl_rects(x0: f32, y: f32, h: f32) -> Ctl {
    let r = |a: f32, b: f32| Rect::from_min_max(pos2(x0 + a, y), pos2(x0 + b, y + h));
    Ctl {
        ms: [r(55.0, 77.0), r(77.0, 98.0)],
        rate: r(103.0, 163.0),
        dir: r(167.0, 210.0),
        rot: [r(213.0, 235.0), r(235.0, 256.0)],
        inc: [r(260.0, 282.0), r(282.0, 303.0)],
        rnd: r(308.0, 330.0),
        clr: r(334.0, 356.0),
    }
}

/// Celle degli step: ogni 4 step c'è uno stacco di 4 pt (2 per lato), come nel PNG.
pub fn step_box(x0: f32, k: usize, n: usize, cell: f32, top: f32, h: f32) -> Rect {
    let mut l = x0 + k as f32 * cell;
    let mut r = l + cell;
    if k % 4 == 0 && k > 0 {
        l += 2.0;
    }
    if k % 4 == 3 && k + 1 < n {
        r -= 2.0;
    }
    Rect::from_min_max(pos2(l, top + 4.0), pos2(r, top + h - 5.0))
}

// ------------------------------------------------------------------ stato

/// Trascinamento in corso sulla griglia.
#[derive(Clone, Debug)]
pub struct Drag {
    pub row: usize,
    pub sub: bool,
    pub anchor: usize,
    pub last: usize,
    pub kind: DragKind,
    pub y0: f32,
    pub v0: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragKind {
    Paint(bool),
    Value,
    Ramp,
    Tie,
    Loop,
    Skip(bool),
}

pub struct SsState {
    pub sel_row: usize,
    /// Step selezionato (Maiusc-clic): (riga, step). È l'ancora della selezione multipla.
    pub sel_step: Option<(usize, usize)>,
    /// Logic 13: selezione multipla (Maiusc-clic su più step, anche di righe diverse; Maiusc+frecce
    /// la estendono). Contiene anche `sel_step`.
    pub sel_steps: Vec<(usize, usize)>,
    pub midi_in: bool,
    pub midi_out: bool,
    pub mono: bool,
    pub live_rec: bool,
    /// Anteprima: stato del ciclo da ripristinare (attivo, inizio, fine).
    pub preview: Option<(bool, u64, u64)>,
    pub autozoom: bool,
    pub vzoom: f32,
    /// Ampiezza dello step: true = massima (24 pt, a pagine), false = minima (tutto visibile).
    pub wide: bool,
    pub page: usize,
    pub inspector: bool,
    pub insp_tab: u8,
    /// Apprendi: 0 spento, 1 aggiungi (rosso), 2 assegna (ambra).
    pub learn: u8,
    /// Opzioni registrazione dal vivo: Velocity, Note Length, Quantizza, MPE.
    pub live_opts: [bool; 4],
    pub zoom_focus: bool,
    pub colors: bool,
    pub clip_step: Option<Step>,
    pub clip_row: Option<StepRow>,
    pub clip_page: Option<Vec<Vec<Step>>>,
    pub drag: Option<Drag>,
    pub header_drag: Option<(usize, f32)>,
    /// Valore mostrato sopra lo step durante la modifica.
    pub value_tip: Option<(usize, usize, u8, bool)>,
    /// Dialogo Rendi casuale: (riga o motivo, modalità, punto).
    pub rnd: Option<(Option<usize>, u8, Pos2)>,
    /// Modelli di motivo di default per traccia (Funzioni ▸ Archivia come modello…).
    pub templates: std::collections::HashMap<u64, StepPattern>,
    /// Note tenute nella registrazione a step.
    pub held: Vec<u8>,
    pub scroll: f32,
    pub search: String,
    pub browser_user: bool,
    pub browser_tpl: bool,
    pub folders: Vec<String>,
    pub rename: Option<(usize, String)>,
    /// Note in arrivo della registrazione dal vivo: (nota, tick d'inizio relativo, velocity).
    pub live_held: Vec<(u8, u64, u8)>,
}

impl Default for SsState {
    fn default() -> Self {
        SsState {
            sel_row: 0,
            sel_step: None,
            sel_steps: Vec::new(),
            midi_in: false,
            midi_out: true,
            mono: false,
            live_rec: false,
            preview: None,
            autozoom: false,
            vzoom: 0.5802,
            wide: false,
            page: 0,
            inspector: false,
            insp_tab: 0,
            learn: 0,
            live_opts: [true; 4],
            zoom_focus: false,
            colors: false,
            clip_step: None,
            clip_row: None,
            clip_page: None,
            drag: None,
            header_drag: None,
            value_tip: None,
            rnd: None,
            templates: Default::default(),
            held: Vec::new(),
            scroll: 0.0,
            search: String::new(),
            browser_user: false,
            browser_tpl: false,
            folders: Vec::new(),
            rename: None,
            live_held: Vec::new(),
        }
    }
}

// ------------------------------------------------------------------ nomi

/// Nome della modalità di modifica (comandi da tastiera di Logic in italiano).
pub fn mode_name(m: u8) -> &'static str {
    match m {
        em::ONOFF => tx("Attivo/Non attivo", "On/Off"),
        em::VEL => tx("Velocity/Valore", "Velocity / Value"),
        em::GATE => tx("Gate", "Gate"),
        em::TIE => tx("Legatura di valore", "Tie"),
        em::NOTE => tx("Nota", "Note"),
        em::OCT => tx("Ottava", "Octave"),
        em::LOOP => tx("Inizio/fine loop", "Loop Start/End"),
        em::REPEAT => tx("Ripetizione nota", "Note Repeat"),
        em::CHANCE => tx("Probabilità", "Chance"),
        em::OFFSET => tx("Scarto inizio", "Offset"),
        em::RATE => tx("Frequenza step", "Step Rate"),
        _ => tx("Salta", "Skip"),
    }
}

/// Nome nella intestazione della riga: «Velocity» sulle righe di nota, «Valore» su quelle di automazione.
pub fn row_mode_name(m: u8, auto: bool) -> &'static str {
    if m == em::VEL {
        if auto { tx("Valore", "Value") } else { tx("Velocity", "Velocity") }
    } else {
        mode_name(m)
    }
}

/// Nome della direzione (descrizione AX del popup: avanti, inverti, ping pong, mescola, pendolo, vagare, casuale).
/// Titolo della voce nel popup Direzione di Logic 13 (Avanti, Inverti, Ping pong, Pendolo, Vagare,
/// Mescola, Casuale).
pub fn dir_title(m: StepPlayMode) -> &'static str {
    match m {
        StepPlayMode::Forward => tx("Avanti", "Forward"),
        StepPlayMode::Backward => tx("Inverti", "Reverse"),
        StepPlayMode::PingPong => tx("Ping pong", "Ping Pong"),
        StepPlayMode::Shuffle => tx("Mescola", "Shuffle"),
        StepPlayMode::Pendulum => tx("Pendolo", "Pendulum"),
        StepPlayMode::Wander => tx("Vagare", "Wander"),
        StepPlayMode::Random => tx("Casuale", "Random"),
    }
}

pub fn dir_name(m: StepPlayMode) -> &'static str {
    match m {
        StepPlayMode::Forward => tx("avanti", "forward"),
        StepPlayMode::Backward => tx("inverti", "reverse"),
        StepPlayMode::PingPong => tx("ping pong", "ping pong"),
        StepPlayMode::Shuffle => tx("mescola", "shuffle"),
        StepPlayMode::Pendulum => tx("pendolo", "pendulum"),
        StepPlayMode::Wander => tx("vagare", "wander"),
        StepPlayMode::Random => tx("casuale", "random"),
    }
}

/// Scorciatoia della direzione della riga (⌃+, ⌃−, ⌃P, ⌃Y, ⌃U, ⌃\, ⌃J → Ctrl+Alt su Windows).
pub fn dir_key(m: StepPlayMode) -> Key {
    match m {
        StepPlayMode::Forward => Key::Plus,
        StepPlayMode::Backward => Key::Minus,
        StepPlayMode::PingPong => Key::P,
        // Logic 13 (popup con i titoli): Pendolo ⌃Y, Vagare ⌃U, Mescola ⌃\, Casuale ⌃J.
        StepPlayMode::Pendulum => Key::Y,
        StepPlayMode::Wander => Key::U,
        StepPlayMode::Shuffle => Key::Backslash,
        StepPlayMode::Random => Key::J,
    }
}

fn sc(key: Key, cmd: bool, shift: bool, opt: bool, ctl: bool) -> String {
    crate::editorparity::sc(key, cmd, shift, opt, ctl)
}

// ------------------------------------------------------------------ accesso al motivo

pub fn pattern(app: &SonoraApp) -> Option<StepPattern> {
    app.selected_region_ref().and_then(|r| r.pattern.as_deref().cloned())
}

/// Maiusc-clic su uno step: lo aggiunge alla selezione (o lo toglie se c'era già).
pub fn toggle_step_selection(app: &mut SonoraApp, ri: usize, s: usize) {
    if app.ss.sel_steps.is_empty() {
        if let Some(a) = app.ss.sel_step {
            app.ss.sel_steps.push(a);
        }
    }
    if let Some(k) = app.ss.sel_steps.iter().position(|x| *x == (ri, s)) {
        app.ss.sel_steps.remove(k);
        app.ss.sel_step = app.ss.sel_steps.last().copied();
    } else {
        app.ss.sel_steps.push((ri, s));
        app.ss.sel_step = Some((ri, s));
    }
}

/// Step selezionati (la selezione multipla, oppure lo step singolo).
pub fn selected_steps(app: &SonoraApp) -> Vec<(usize, usize)> {
    if app.ss.sel_steps.is_empty() { app.ss.sel_step.into_iter().collect() } else { app.ss.sel_steps.clone() }
}

/// Maiusc+freccia (Logic 13, «Estendi selezione a destra/sinistra», «Estendi la selezione in
/// alto/in basso»): aggiunge lo step vicino all'ultimo selezionato e lo rende l'ancora.
pub fn extend_selection(app: &mut SonoraApp, pat: &StepPattern, key: Key) {
    let ri = sel_row(app, pat);
    let (r, s) = app.ss.sel_step.unwrap_or((ri, 0));
    if app.ss.sel_steps.is_empty() {
        app.ss.sel_steps.push((r, s));
    }
    let n = pat.rows.get(r).map(|x| x.len(pat.step_count)).unwrap_or(1);
    let next = match key {
        Key::ArrowLeft if s > 0 => Some((r, s - 1)),
        Key::ArrowRight if s + 1 < n => Some((r, s + 1)),
        Key::ArrowUp if r > 0 => Some((r - 1, s)),
        Key::ArrowDown if r + 1 < pat.rows.len() => Some((r + 1, s)),
        _ => None,
    };
    if let Some(x) = next {
        if !app.ss.sel_steps.contains(&x) {
            app.ss.sel_steps.push(x);
        }
        app.ss.sel_step = Some(x);
        app.ss.sel_row = x.0;
    }
}

/// Rende casuali i valori della modalità attuale solo negli step selezionati (⌥⇧⌘R, Logic 13).
pub fn randomize_selected_steps(app: &mut SonoraApp) {
    let steps = selected_steps(app);
    let mono = app.ss.mono;
    with_pat(app, |p| {
        let md = p.mode();
        let mut tmp = p.clone();
        let mut rows: Vec<usize> = steps.iter().map(|x| x.0).collect();
        rows.sort_unstable();
        rows.dedup();
        for r in rows {
            randomize(&mut tmp, Some(r), md, mono);
        }
        for (r, s) in &steps {
            if let (Some(src), Some(dst)) = (tmp.rows.get(*r).and_then(|x| x.steps.get(*s)).cloned(), p.rows.get_mut(*r).and_then(|x| x.steps.get_mut(*s))) {
                *dst = src;
            }
        }
    });
}

/// Rende casuali le righe selezionate (righe degli step selezionati o la riga selezionata; ⇧⌘R).
pub fn randomize_selected_rows(app: &mut SonoraApp) {
    let mut rows: Vec<usize> = selected_steps(app).iter().map(|x| x.0).collect();
    if rows.is_empty() {
        rows.push(app.ss.sel_row);
    }
    rows.sort_unstable();
    rows.dedup();
    let mono = app.ss.mono;
    with_pat(app, |p| {
        let md = p.mode();
        let n = p.rows.len();
        for r in rows.iter().copied().filter(|r| *r < n) {
            randomize(p, Some(r), md, mono);
        }
    });
}

/// Rende casuali tutte le righe (⌥⌘R).
pub fn randomize_all_rows(app: &mut SonoraApp) {
    let mono = app.ss.mono;
    with_pat(app, |p| {
        let md = p.mode();
        randomize(p, None, md, mono);
    });
}

pub fn with_pat(app: &mut SonoraApp, f: impl FnOnce(&mut StepPattern)) {
    if let Some(p) = app.selected_region_mut().and_then(|r| r.pattern.as_deref_mut()) {
        f(p);
    }
}

fn sel_row(app: &SonoraApp, p: &StepPattern) -> usize {
    app.ss.sel_row.min(p.rows.len().saturating_sub(1))
}

// ------------------------------------------------------------------ colori delle righe

/// Colore dell'icona per tipo di elemento del kit: cassa #ff4dd9 e rullante #ff990a misurati sul
/// PNG; gli altri sono un'ipotesi.
pub fn kit_color(kit: u8) -> Color32 {
    match kit {
        1 => Color32::from_rgb(0xff, 0x4d, 0xd9),
        2 | 3 => Color32::from_rgb(0xff, 0x99, 0x0a),
        4 => Color32::from_rgb(0xff, 0xd2, 0x0a),
        5 | 6 => Color32::from_rgb(0xd6, 0xe6, 0x1e),
        7 | 8 => Color32::from_rgb(0x3c, 0xd2, 0xe6),
        9 | 10 => Color32::from_rgb(0x3f, 0x8c, 0xff),
        14 => Color32::from_rgb(0xb0, 0x6c, 0xff),
        _ => Color32::from_rgb(0x4c, 0xd2, 0x6e),
    }
}

/// Palette di Vista ▸ Mostra Colori righe (ipotesi: 16 colori).
pub const PALETTE: [[u8; 3]; 16] = [
    [0xff, 0x4d, 0xd9], [0xff, 0x99, 0x0a], [0xff, 0xd2, 0x0a], [0xd6, 0xe6, 0x1e], [0x4c, 0xd2, 0x6e], [0x3c, 0xd2, 0xe6], [0x3f, 0x8c, 0xff], [0x9b, 0x7c, 0xf4],
    [0xb0, 0x6c, 0xff], [0xff, 0x5a, 0x5a], [0xc8, 0x8c, 0x5a], [0x96, 0x96, 0x96], [0xff, 0x8c, 0xb4], [0x8c, 0xe6, 0xb4], [0x64, 0xb4, 0xff], [0xe6, 0xe6, 0xe6],
];

fn row_color(row: &StepRow, p: &StepPattern) -> Color32 {
    if p.step_color_region {
        return PATTERN_COLOR;
    }
    if let Some(c) = row.color {
        return Color32::from_rgb(c[0], c[1], c[2]);
    }
    if row.kit > 0 { kit_color(row.kit) } else { PATTERN_COLOR }
}

fn hsv(c: Color32) -> (f32, f32, f32) {
    let (r, g, b) = (c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if mx == 0.0 { 0.0 } else { d / mx }, mx)
}

fn from_hsv(h: f32, s: f32, v: f32) -> Color32 {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let f = |a: f32| ((a + m) * 255.0).round() as u8;
    Color32::from_rgb(f(r), f(g), f(b))
}

/// Step spento: stessa tinta, saturazione 0,625, luminosità 0,188 (PNG: cassa #30122a, rullante #302412).
pub fn step_off(c: Color32) -> Color32 {
    let (h, _, _) = hsv(c);
    from_hsv(h, 0.625, 0.188)
}

/// Step acceso: saturazione × 0,96, luminosità 0,79 (PNG: rullante #c97c10).
pub fn step_on(c: Color32) -> Color32 {
    let (h, s, _) = hsv(c);
    from_hsv(h, (s * 0.96).min(1.0), 0.79)
}

// ------------------------------------------------------------------ disegno di base

fn font(sz: f32) -> FontId {
    FontId::proportional(sz)
}

fn font_b(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Name("bold".into()))
}

/// Pulsante dei controlli (riga: #4e4e4e, bordo #323232; motivo: #585858, bordo #3a3a3a).
fn ctl_box(p: &egui::Painter, r: Rect, pat: bool, en: bool) {
    let (fill, edge) = if pat { (CTL_PAT, CTL_PAT_EDGE) } else { (CTL_ROW, CTL_ROW_EDGE) };
    let fill = if en { fill } else { CTL_OFF };
    p.rect(r, CornerRadius::same(4), fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    p.line_segment([pos2(r.left() + 3.0, r.bottom() + 0.5), pos2(r.right() - 3.0, r.bottom() + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x30, 0x30, 0x30)));
}

fn seg_div(p: &egui::Painter, x: f32, r: Rect) {
    p.line_segment([pos2(x + 0.5, r.top() + 1.0), pos2(x + 0.5, r.bottom() - 1.0)], Stroke::new(1.0, Color32::from_rgb(0x3e, 0x3e, 0x3e)));
}

/// Frecce su/giù dei pulsanti a comparsa.
fn updown(p: &egui::Painter, c: Pos2, col: Color32, s: f32) {
    let st = Stroke::new(1.2, col);
    for d in [-1.0f32, 1.0] {
        p.line_segment([pos2(c.x - 2.5 * s, c.y + 1.5 * d * s), pos2(c.x, c.y + 4.0 * d * s)], st);
        p.line_segment([pos2(c.x + 2.5 * s, c.y + 1.5 * d * s), pos2(c.x, c.y + 4.0 * d * s)], st);
    }
}

fn chevron(p: &egui::Painter, c: Pos2, col: Color32, up: bool, w: f32) {
    let d = if up { -1.0 } else { 1.0 };
    let st = Stroke::new(1.4, col);
    p.line_segment([pos2(c.x - w, c.y - d * w * 0.5), pos2(c.x, c.y + d * w * 0.5)], st);
    p.line_segment([pos2(c.x + w, c.y - d * w * 0.5), pos2(c.x, c.y + d * w * 0.5)], st);
}

/// Freccia della direzione (icone del popup: → ← ⇆ ↔ ⇄ ⤨ ⎍).
pub fn dir_icon(p: &egui::Painter, c: Pos2, m: StepPlayMode, col: Color32) {
    let st = Stroke::new(1.5, col);
    let arrow = |a: Pos2, b: Pos2| {
        p.line_segment([a, b], st);
        let d = (b - a).normalized();
        let n = vec2(-d.y, d.x);
        p.line_segment([b, b - d * 4.0 + n * 3.5], st);
        p.line_segment([b, b - d * 4.0 - n * 3.5], st);
    };
    match m {
        StepPlayMode::Forward => arrow(c + vec2(-7.0, 0.0), c + vec2(7.0, 0.0)),
        StepPlayMode::Backward => arrow(c + vec2(7.0, 0.0), c + vec2(-7.0, 0.0)),
        StepPlayMode::PingPong => {
            arrow(c + vec2(-7.0, -3.0), c + vec2(7.0, -3.0));
            arrow(c + vec2(7.0, 3.0), c + vec2(-7.0, 3.0));
        }
        StepPlayMode::Shuffle => {
            arrow(c + vec2(-7.0, 0.0), c + vec2(7.0, 0.0));
            p.line_segment([c + vec2(-7.0, 0.0), c + vec2(-4.0, 0.0)], st);
            arrow(c + vec2(4.0, 0.0), c + vec2(-7.0, 0.0));
        }
        StepPlayMode::Pendulum => {
            arrow(c + vec2(-6.0, -3.5), c + vec2(6.0, -3.5));
            p.add(Shape::line(vec![c + vec2(6.0, -3.5), c + vec2(8.0, -1.0), c + vec2(8.0, 1.0), c + vec2(6.0, 3.5)], st));
            arrow(c + vec2(6.0, 3.5), c + vec2(-6.0, 3.5));
        }
        StepPlayMode::Wander => {
            arrow(c + vec2(-7.0, 4.0), c + vec2(7.0, -4.0));
            arrow(c + vec2(-7.0, -4.0), c + vec2(7.0, 4.0));
        }
        StepPlayMode::Random => {
            p.add(Shape::line(vec![c + vec2(-8.0, 2.0), c + vec2(-4.0, 2.0), c + vec2(-4.0, -3.0), c + vec2(0.0, -3.0), c + vec2(0.0, 4.0), c + vec2(4.0, 4.0), c + vec2(4.0, -1.0), c + vec2(8.0, -1.0)], st));
        }
    }
}

/// Icone dei pulsanti Ruota (◂0 e 0▸).
fn rot_icon(p: &egui::Painter, c: Pos2, right: bool, col: Color32) {
    let s = if right { 1.0 } else { -1.0 };
    p.rect_stroke(Rect::from_center_size(c + vec2(-1.5 * s, 0.0), vec2(5.0, 8.0)), 1.5, Stroke::new(1.2, col), StrokeKind::Inside);
    let t = c + vec2(4.5 * s, 0.0);
    p.add(Shape::convex_polygon(vec![t + vec2(1.5 * s, 0.0), t + vec2(-1.5 * s, -2.5), t + vec2(-1.5 * s, 2.5)], col, Stroke::NONE));
}

/// Dado (Rendi casuale).
fn dice_icon(p: &egui::Painter, c: Pos2, col: Color32) {
    let r = Rect::from_center_size(c, vec2(12.0, 12.0));
    p.rect_stroke(r, 2.0, Stroke::new(1.3, col), StrokeKind::Inside);
    for (dx, dy) in [(-2.8, -2.8), (2.8, -2.8), (0.0, 0.0), (-2.8, 2.8), (2.8, 2.8)] {
        p.circle_filled(c + vec2(dx, dy), 1.1, col);
    }
}

/// Riquadro con la X (Cancella).
fn clear_icon(p: &egui::Painter, c: Pos2, col: Color32) {
    let r = Rect::from_center_size(c, vec2(12.0, 12.0));
    p.rect_stroke(r, 1.5, Stroke::new(1.2, col), StrokeKind::Inside);
    let st = Stroke::new(1.2, col);
    p.line_segment([c + vec2(-2.8, -2.8), c + vec2(2.8, 2.8)], st);
    p.line_segment([c + vec2(2.8, -2.8), c + vec2(-2.8, 2.8)], st);
}

/// Icona dell'elemento del kit (34×34): disegnata da zero.
pub fn kit_icon(p: &egui::Painter, c: Pos2, kit: u8, col: Color32, auto: bool) {
    let st = Stroke::new(1.6, col);
    if auto {
        p.add(Shape::line(vec![c + vec2(-11.0, 6.0), c + vec2(-5.0, 6.0), c + vec2(-1.0, -6.0), c + vec2(4.0, -6.0), c + vec2(8.0, 2.0), c + vec2(12.0, 2.0)], st));
        for q in [c + vec2(-5.0, 6.0), c + vec2(4.0, -6.0), c + vec2(8.0, 2.0)] {
            p.circle_filled(q, 2.0, col);
        }
        return;
    }
    match kit {
        1 => {
            // Cassa vista di fronte con il pedale.
            let st = Stroke::new(1.3, col);
            p.circle_stroke(c + vec2(0.0, -2.0), 11.0, st);
            p.line_segment([c + vec2(0.0, -2.0), c + vec2(0.0, 7.0)], st);
            p.rect_filled(Rect::from_center_size(c + vec2(0.0, 9.0), vec2(5.0, 6.0)), 1.0, col);
            p.line_segment([c + vec2(-9.0, 7.0), c + vec2(-12.0, 13.0)], st);
            p.line_segment([c + vec2(9.0, 7.0), c + vec2(12.0, 13.0)], st);
        }
        2 | 3 | 9 | 10 => {
            // Tamburo di lato (rullante, tom): corpo pieno con le tiranti.
            let (w, h) = if kit >= 9 { (22.0, 14.0) } else { (26.0, 16.0) };
            let body = Rect::from_center_size(c + vec2(0.0, 2.0), vec2(w, h));
            p.rect_filled(body, 2.0, col);
            p.add(Shape::ellipse_filled(pos2(c.x, body.top()), vec2(w / 2.0, 3.5), col));
            p.add(Shape::ellipse_stroke(pos2(c.x, body.top()), vec2(w / 2.0, 3.5), Stroke::new(1.0, Color32::from_rgb(0x40, 0x28, 0x08))));
            for k in 0..4 {
                let x = body.left() + w * (k as f32 + 0.5) / 4.0;
                p.line_segment([pos2(x, body.top() + 4.0), pos2(x, body.bottom() - 2.0)], Stroke::new(1.0, Color32::from_rgb(0x40, 0x28, 0x08)));
            }
            if kit == 3 {
                p.line_segment([c + vec2(-14.0, -12.0), c + vec2(6.0, -4.0)], st);
            }
        }
        4 => {
            for (dx, a) in [(-4.0f32, -0.35f32), (4.0, 0.35)] {
                let cc = c + vec2(dx, 0.0);
                let pts: Vec<Pos2> = (0..16)
                    .map(|i| {
                        let t = i as f32 / 16.0 * std::f32::consts::TAU;
                        let (x, y) = (5.0 * t.cos(), 10.0 * t.sin());
                        cc + vec2(x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos())
                    })
                    .collect();
                p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
            }
        }
        5 | 6 => {
            let gap = if kit == 6 { 4.0 } else { 2.0 };
            p.add(Shape::ellipse_filled(c + vec2(0.0, -gap - 2.0), vec2(13.0, 2.5), col));
            p.add(Shape::ellipse_filled(c + vec2(0.0, gap - 2.0), vec2(13.0, 2.5), col));
            p.line_segment([c + vec2(0.0, 0.0), c + vec2(0.0, 14.0)], st);
        }
        7 | 8 => {
            p.add(Shape::ellipse_filled(c + vec2(0.0, -6.0), vec2(14.0, 3.0), col));
            p.line_segment([c + vec2(0.0, -6.0), c + vec2(0.0, 14.0)], st);
            p.line_segment([c + vec2(-6.0, 14.0), c + vec2(6.0, 14.0)], st);
        }
        11 | 15 => {
            p.add(Shape::convex_polygon(vec![c + vec2(-8.0, -12.0), c + vec2(8.0, -12.0), c + vec2(6.0, 13.0), c + vec2(-6.0, 13.0)], col, Stroke::NONE));
            p.add(Shape::ellipse_filled(c + vec2(0.0, -12.0), vec2(8.0, 2.5), step_on(col)));
        }
        12 => {
            p.rect_filled(Rect::from_center_size(c, vec2(10.0, 24.0)), 5.0, col);
        }
        13 => {
            p.add(Shape::convex_polygon(vec![c + vec2(-5.0, -11.0), c + vec2(5.0, -11.0), c + vec2(10.0, 11.0), c + vec2(-10.0, 11.0)], col, Stroke::NONE));
        }
        14 => {
            p.add(Shape::convex_polygon(vec![c + vec2(3.0, -13.0), c + vec2(-7.0, 2.0), c + vec2(0.0, 2.0)], col, Stroke::NONE));
            p.add(Shape::convex_polygon(vec![c + vec2(0.0, -2.0), c + vec2(7.0, -2.0), c + vec2(-3.0, 13.0)], col, Stroke::NONE));
        }
        _ => {
            // Riga di nota: testa e gambo.
            p.add(Shape::ellipse_filled(c + vec2(-3.0, 7.0), vec2(6.0, 4.5), col));
            p.line_segment([c + vec2(2.6, 7.0), c + vec2(2.6, -11.0)], st);
            p.line_segment([c + vec2(2.6, -11.0), c + vec2(9.0, -6.0)], st);
        }
    }
}

// ------------------------------------------------------------------ cornice dell'editor

/// Riga del titolo «Step sequencer» (alta 37, centrata come nel PNG).
pub fn header(ui: &mut Ui, r: Rect) {
    let p = ui.painter();
    p.rect_filled(r, 0.0, BAR);
    p.text(pos2(r.center().x, r.top() + 19.0), Align2::CENTER_CENTER, tx("Step sequencer", "Step Sequencer"), font(13.0), Color32::WHITE);
}

/// Mostra lo step sequencer nell'area dell'editor (titolo, barra e corpo).
pub fn show(app: &mut SonoraApp, ui: &mut Ui, full: Rect, with_header: bool) {
    use crate::editorparity::chrome as ch;
    let mut top = full.top();
    if with_header {
        header(ui, Rect::from_min_max(full.min, pos2(full.right(), top + ch::HEADER_H)));
        top += ch::HEADER_H;
    }
    let bar = Rect::from_min_max(pos2(full.left(), top), pos2(full.right(), top + ch::BAR_H));
    toolbar(app, ui, bar);
    // Un clic nell'editor gli dà il fuoco (bordo azzurro, menu e tasti dello step sequencer).
    if ui.rect_contains_pointer(full) && ui.input(|i| i.pointer.any_pressed()) {
        app.kfocus = "piano";
    }
    let body = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
    poll_midi(app);
    preview_tick(app);
    self::body(app, ui, body);
}

// ------------------------------------------------------------------ barra

fn toolbar(app: &mut SonoraApp, ui: &mut Ui, bar: Rect) {
    use crate::editorparity::chrome as ch;
    ui.painter().rect_filled(bar, 0.0, BAR);
    // Linea fra titolo e barra (PNG: y 608 = barra + 1).
    ui.painter().line_segment([pos2(bar.left(), bar.top() + 1.5), pos2(bar.right(), bar.top() + 1.5)], Stroke::new(1.0, LINE));
    let (l, r, y) = (bar.left(), bar.right(), bar.top() + 9.0);
    let at = |x: f32, w: f32| Rect::from_min_size(pos2(x, y), vec2(w, 23.0));
    let menus = [(at(l + 8.0, 89.0), tx("Modifica", "Edit")), (at(l + 97.0, 87.0), tx("Funzioni", "Functions")), (at(l + 184.0, 67.0), tx("Vista", "View"))];
    ch::menus(app, ui, &menus, &mut |app, k, m| match k {
        0 => edit_mb(app, m),
        1 => functions_mb(app, m),
        _ => view_mb(app, m),
    });
    // Browser motivi · inspector locale (⌥⇧B, ⌥⇧I).
    let bi = [at(l + 258.0, 33.0), at(l + 291.0, 32.0)];
    ch::pair(ui, bi, [app.seq_browser, app.ss.inspector], [ch::SEG_ON, ch::SEG_ON]);
    ic_browser(ui.painter(), bi[0].center(), Color32::WHITE);
    ic_inspector(ui.painter(), bi[1].center(), Color32::WHITE);
    if ui.interact(bi[0], Id::unique("ss_browser"), Sense::click()).on_hover_text(tx("Mostra/nascondi browser motivi   Alt+Maiusc+B", "Show/Hide Pattern Browser")).clicked() {
        app.seq_browser = !app.seq_browser;
    }
    if ui.interact(bi[1], Id::unique("ss_insp"), Sense::click()).on_hover_text(tx("Mostra/nascondi inspector locale   Alt+Maiusc+I", "Show/Hide Local Inspector")).clicked() {
        app.ss.inspector = !app.ss.inspector;
    }
    // MIDI In (registrazione step, ⌥I) · MIDI Out (anteprima nota, ⌥O): Out acceso di default.
    let io = [at(l + 330.0, 33.0), at(l + 363.0, 32.0)];
    ch::pair(ui, io, [app.ss.midi_in, app.ss.midi_out], [ch::SEG_ON, OUT_ON]);
    ch::ic_midi(ui.painter(), io[0].center(), Color32::WHITE, false);
    ch::ic_midi(ui.painter(), io[1].center(), Color32::WHITE, true);
    if ui.interact(io[0], Id::unique("ss_midi_in"), Sense::click()).on_hover_text(tx("Ingresso MIDI (registrazione step)   Alt+I", "MIDI In (Step Recording)")).clicked() {
        app.ss.midi_in = !app.ss.midi_in;
    }
    if ui.interact(io[1], Id::unique("ss_midi_out"), Sense::click()).on_hover_text(tx("Uscita MIDI (anteprima nota)   Alt+O", "MIDI Out (Note Preview)")).clicked() {
        app.ss.midi_out = !app.ss.midi_out;
    }
    if ch::toggle(ui, at(l + 402.0, 37.0), app.ss.mono, ch::SEG_ON, true, "ss_mono", tx("Modalità mono", "Mono Mode"), ic_mono) {
        app.ss.mono = !app.ss.mono;
    }
    // Selettore della modalità di modifica: c'è posto solo con l'editor largo (nel PNG, largo
    // 791, Logic lo nasconde); larghezze: ipotesi.
    let sel_x = l + 448.0;
    if r - 306.0 - (sel_x + 262.0) >= 8.0 {
        edit_mode_selector(app, ui, Rect::from_min_size(pos2(sel_x, y), vec2(262.0, 23.0)));
    }
    if ch::toggle(ui, at(r - 306.0, 37.0), app.ss.live_rec, LEARN_ADD, true, "ss_live", tx("Registrazione dal vivo dei motivi", "Live Pattern Recording"), ic_live) {
        app.ss.live_rec = !app.ss.live_rec;
    }
    if ch::toggle(ui, at(r - 263.0, 37.0), app.ss.preview.is_some(), ch::SEG_ON, true, "ss_preview", tx("Anteprima   Alt+Spazio", "Preview"), ic_speaker) {
        toggle_preview(app);
    }
    if ch::toggle(ui, at(r - 221.0, 37.0), app.ss.autozoom, ch::SEG_ON, true, "ss_autozoom", tx("Zoom verticale automatico", "Vertical Auto Zoom"), ch::ic_autozoom_v) {
        app.ss.autozoom = !app.ss.autozoom;
    }
    // Zoom verticale (#3c3c3c, 1263…1339) e Ampiezza dello step (1366…1431).
    let zbox = Rect::from_min_max(pos2(r - 177.0, y), pos2(r - 101.0, y + 21.0));
    let p = ui.painter();
    p.rect_filled(zbox, CornerRadius::same(5), Color32::from_rgb(0x3c, 0x3c, 0x3c));
    crate::widgets::paint_glyph(p, pos2(r - 167.0, y + 10.5), crate::widgets::Glyph::ArrowsV, Color32::from_gray(0xb0));
    crate::widgets::paint_glyph(p, pos2(r - 84.0, y + 10.5), crate::widgets::Glyph::ArrowsH, Color32::from_gray(0xb0));
    let mut vz = app.ss.vzoom;
    if crate::timeline::zoom_slider(ui, Rect::from_min_size(pos2(r - 155.0, bar.top() + 7.0), vec2(49.0, 25.0)), &mut vz, "ss_vz").on_hover_text(tx("Zoom verticale", "Vertical Zoom")).changed() {
        app.ss.vzoom = vz;
        app.ss.autozoom = false;
    }
    let sw = [at(r - 75.0, 33.0), at(r - 42.0, 32.0)];
    let can = app.ss_can_page;
    let p = ui.painter();
    let all = sw[0].union(sw[1]);
    p.rect_filled(all, CornerRadius::same(5), if can { Color32::from_rgb(0x58, 0x58, 0x58) } else { Color32::from_rgb(0x50, 0x50, 0x50) });
    if can {
        let k = if app.ss.wide { 1 } else { 0 };
        let cr = if k == 0 { CornerRadius { nw: 5, sw: 5, ne: 0, se: 0 } } else { CornerRadius { nw: 0, sw: 0, ne: 5, se: 5 } };
        p.rect_filled(sw[k], cr, crate::editorparity::chrome::SEG_ON);
    }
    p.line_segment([pos2(sw[1].left() + 0.5, sw[1].top() + 4.0), pos2(sw[1].left() + 0.5, sw[1].bottom() - 4.0)], Stroke::new(1.0, Color32::from_rgb(0x46, 0x46, 0x46)));
    let ic = if can { Color32::WHITE } else { Color32::from_gray(0x80) };
    p.rect_stroke(Rect::from_center_size(sw[0].center(), vec2(9.0, 14.0)), 2.0, Stroke::new(1.2, ic), StrokeKind::Inside);
    p.rect_stroke(Rect::from_center_size(sw[1].center(), vec2(17.0, 12.0)), 2.0, Stroke::new(1.2, ic), StrokeKind::Inside);
    for (k, tip) in [(0usize, tx("Riduci ampiezza dello step", "Decrease Step Width")), (1, tx("Aumenta ampiezza dello step", "Increase Step Width"))] {
        let resp = ui.interact(sw[k], Id::unique(("ss_sw", k)), if can { Sense::click() } else { Sense::hover() }).on_hover_text(tip);
        if can && resp.clicked() {
            app.ss.wide = k == 1;
            app.ss.page = 0;
        }
    }
}

fn ic_browser(p: &egui::Painter, c: Pos2, col: Color32) {
    for k in 0..3 {
        let o = vec2(k as f32 * 1.8 - 1.8, -(k as f32) * 1.8 + 1.8);
        p.rect(Rect::from_center_size(c + o, vec2(11.0, 10.0)), 2.0, Color32::from_rgb(0x58, 0x58, 0x58), Stroke::new(1.1, col), StrokeKind::Inside);
    }
}

fn ic_inspector(p: &egui::Painter, c: Pos2, col: Color32) {
    for (dy, dx) in [(-3.5f32, 3.0f32), (3.5, -3.0)] {
        let r = Rect::from_center_size(c + vec2(0.0, dy), vec2(14.0, 6.0));
        p.rect_stroke(r, 3.0, Stroke::new(1.2, col), StrokeKind::Inside);
        p.circle_filled(c + vec2(dx, dy), 2.2, col);
    }
}

fn ic_mono(p: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.2, col);
    p.line_segment([c + vec2(-2.5, -8.0), c + vec2(2.5, -3.0)], st);
    p.line_segment([c + vec2(2.5, -8.0), c + vec2(-2.5, -3.0)], st);
    p.rect_stroke(Rect::from_center_size(c + vec2(0.0, 4.5), vec2(6.0, 6.0)), 1.0, st, StrokeKind::Inside);
}

fn ic_live(p: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.3, col);
    p.circle_stroke(c + vec2(3.0, 0.0), 6.5, st);
    p.text(c + vec2(3.0, 0.3), Align2::CENTER_CENTER, "R", font_b(8.5), col);
    p.line_segment([c + vec2(-9.0, -3.0), c + vec2(-5.5, 0.0)], st);
    p.line_segment([c + vec2(-9.0, 3.0), c + vec2(-5.5, 0.0)], st);
}

fn ic_speaker(p: &egui::Painter, c: Pos2, col: Color32) {
    p.add(Shape::convex_polygon(vec![c + vec2(-5.0, -2.5), c + vec2(-2.0, -2.5), c + vec2(2.5, -6.5), c + vec2(2.5, 6.5), c + vec2(-2.0, 2.5), c + vec2(-5.0, 2.5)], col, Stroke::NONE));
    p.circle_filled(c + vec2(5.5, 0.0), 1.2, col);
}

/// Selettore della modalità di modifica: Attivo/Non attivo a sinistra, modalità scelta a destra
/// con le frecce del menu (manuale p. 706).
fn edit_mode_selector(app: &mut SonoraApp, ui: &mut Ui, r: Rect) {
    let Some(pat) = pattern(app) else { return };
    let left = Rect::from_min_size(r.min, vec2(120.0, r.height()));
    let right = Rect::from_min_max(pos2(left.right(), r.top()), r.max);
    crate::editorparity::chrome::pair(ui, [left, right], [pat.onoff, !pat.onoff], [crate::editorparity::chrome::SEG_ON; 2]);
    let p = ui.painter();
    p.text(left.center(), Align2::CENTER_CENTER, mode_name(em::ONOFF), font(12.0), Color32::WHITE);
    p.text(pos2(right.left() + 10.0, right.center().y), Align2::LEFT_CENTER, mode_name(pat.edit_param.min(em::SKIP)), font(12.0), Color32::WHITE);
    updown(p, pos2(right.right() - 12.0, right.center().y), Color32::from_gray(0xd0), 1.0);
    if ui.interact(left, Id::unique("ss_em_onoff"), Sense::click()).clicked() {
        with_pat(app, |p| p.onoff = true);
    }
    let resp = ui.interact(right, Id::unique("ss_em_menu"), Sense::click()).on_hover_text(tx("Modalità di modifica", "Edit Mode"));
    egui::Popup::menu(&resp).show(|ui| {
        let mut m = Mb::ui(ui);
        for k in 0..=em::SKIP {
            if m.check(true, !pat.onoff && pat.edit_param == k, mode_name(k), &mode_key(k)) {
                with_pat(app, |p| p.set_mode(k));
            }
        }
    });
}

/// Scorciatoie globali delle modalità (⌃⌥S, ⌃⌥V, … → Ctrl+Alt su Windows).
fn mode_key(m: u8) -> String {
    let k = match m {
        em::ONOFF => Key::S,
        em::VEL => Key::V,
        em::GATE => Key::G,
        em::TIE => Key::T,
        em::NOTE => Key::N,
        em::OCT => Key::O,
        em::LOOP => Key::L,
        em::REPEAT => Key::R,
        em::CHANCE => Key::C,
        em::OFFSET => Key::F,
        em::RATE => Key::A,
        _ => Key::K,
    };
    sc(k, false, false, true, true)
}

// ------------------------------------------------------------------ corpo

fn body(app: &mut SonoraApp, ui: &mut Ui, body: Rect) {
    let Some(region) = app.selected_region_ref().cloned() else { return };
    let Some(pat) = region.pattern.as_deref().cloned() else { return };
    let p = ui.painter().clone();
    p.rect_filled(body, 0.0, GRID);
    // Pannelli a sinistra (Browser motivi, inspector): larghezze ipotetiche.
    let mut x0 = body.left();
    if app.seq_browser {
        let r = Rect::from_min_max(pos2(x0, body.top()), pos2(x0 + 230.0, body.bottom()));
        browser(app, ui, r);
        x0 = r.right();
    }
    if app.ss.inspector {
        let r = Rect::from_min_max(pos2(x0, body.top()), pos2(x0 + 232.0, body.bottom()));
        inspector(app, ui, r, &pat);
        x0 = r.right();
    }
    let Some(pat) = pattern(app) else { return };
    let right = body.right();
    let top = body.top();
    // Riga dei controlli del motivo (sinistra #474747, destra #333333).
    let pat_row = Rect::from_min_max(pos2(x0, top), pos2(x0 + HEAD_W, top + PAT_H));
    p.rect_filled(pat_row, 0.0, BAR);
    p.rect_filled(Rect::from_min_max(pos2(x0 + HEAD_W, top), pos2(right, top + PAT_H)), 0.0, GRID_HEAD);
    p.line_segment([pos2(x0, top + 0.5), pos2(x0 + HEAD_W, top + 0.5)], Stroke::new(1.0, LINE));
    pattern_controls(app, ui, &pat, x0, top + PAT_CTL_Y);
    // Griglia: celle e pagine.
    let rows_top = top + PAT_H;
    let avail_w = right - SCROLL_W - (x0 + GRID_X) - 2.0;
    let n = pat.step_count.max(1) as usize;
    let fits = n as f32 * CELL <= avail_w;
    app.ss_can_page = !fits;
    let (cell, per_page) = if fits || !app.ss.wide {
        ((avail_w / n as f32).min(CELL).max(4.0), n)
    } else {
        let pp = ((avail_w / CELL).floor() as usize / 4 * 4).max(4);
        (CELL, pp)
    };
    let pages = n.div_ceil(per_page);
    app.ss.page = app.ss.page.min(pages - 1);
    let first = app.ss.page * per_page;
    let visible = per_page.min(n - first);
    grid_header(app, ui, &pat, &region, x0, top, right, pages, per_page);
    // Righe.
    let rows_rect = Rect::from_min_max(pos2(x0, rows_top), pos2(right, body.bottom()));
    let h = if app.ss.autozoom {
        let lanes: usize = pat.rows.iter().map(|r| 1 + if r.open { r.subrows.len() } else { 0 }).sum();
        (rows_rect.height() / lanes.max(1) as f32).clamp(30.0, 63.0).floor()
    } else {
        row_h(app.ss.vzoom)
    };
    let sel = sel_row(app, &pat);
    // Altezze delle corsie (Zoom riga in evidenza: la riga selezionata alta il doppio).
    let mut lanes: Vec<(usize, Option<usize>, f32)> = Vec::new();
    for (ri, row) in pat.rows.iter().enumerate() {
        let hh = if app.ss.zoom_focus && ri == sel { h * 2.0 } else { h };
        lanes.push((ri, None, hh));
        if row.open {
            for si in 0..row.subrows.len() {
                lanes.push((ri, Some(si), h));
            }
        }
    }
    let total: f32 = lanes.iter().map(|l| l.2).sum();
    let max_scroll = (total - rows_rect.height()).max(0.0);
    if ui.rect_contains_pointer(rows_rect) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        app.ss.scroll -= dy;
    }
    app.ss.scroll = app.ss.scroll.clamp(0.0, max_scroll);
    let clip = ui.painter().with_clip_rect(rows_rect);
    let playing = playing_steps(app, &region, &pat);
    let mut y = rows_top - app.ss.scroll;
    for &(ri, sub, hh) in &lanes {
        let lane = Rect::from_min_max(pos2(x0, y), pos2(right - SCROLL_W, y + hh));
        y += hh;
        if lane.bottom() < rows_rect.top() || lane.top() > rows_rect.bottom() {
            continue;
        }
        let Some(row) = pat.rows.get(ri) else { continue };
        let mode = match sub {
            Some(si) => row.subrows[si],
            None => pat.mode(),
        };
        lane_ui(app, ui, &clip, rows_rect, lane, &pat, ri, sub, mode, x0, cell, first, visible, playing.get(ri).copied().flatten());
    }
    // Ombre del bordo fra intestazioni e griglia e sotto la riga del motivo (PNG).
    for (k, c) in [0x13u8, 0x16, 0x1a].iter().enumerate() {
        let x = x0 + HEAD_W + k as f32 + 0.5;
        clip.line_segment([pos2(x, rows_top), pos2(x, body.bottom())], Stroke::new(1.0, Color32::from_gray(*c)));
        let yy = rows_top + k as f32 + 0.5;
        p.line_segment([pos2(x0 + HEAD_W, yy), pos2(right, yy)], Stroke::new(1.0, Color32::from_gray(*c)));
    }
    for (k, c) in [0x29u8, 0x31, 0x39].iter().enumerate() {
        let yy = rows_top + k as f32 + 0.5;
        p.line_segment([pos2(x0, yy), pos2(x0 + HEAD_W, yy)], Stroke::new(1.0, Color32::from_gray(*c)));
    }
    // Barra di scorrimento (PNG: binario #383838, cursore #747474 largo 8).
    let track = Rect::from_min_max(pos2(right - SCROLL_W + 1.0, rows_top), pos2(right, body.bottom()));
    p.rect_filled(track, 0.0, Color32::from_rgb(0x38, 0x38, 0x38));
    p.line_segment([pos2(track.left() + 0.5, track.top()), pos2(track.left() + 0.5, track.bottom())], Stroke::new(1.0, Color32::from_rgb(0x2e, 0x2e, 0x2e)));
    if total > rows_rect.height() + 0.5 {
        let th = (rows_rect.height() * (rows_rect.height() - 3.0) / total).max(16.0);
        let ty = rows_top + 2.0 + (rows_rect.height() - 3.0 - th) * (app.ss.scroll / max_scroll.max(1.0));
        let thumb = Rect::from_min_size(pos2(track.left() + 4.0, ty), vec2(8.0, th));
        p.rect_filled(thumb, CornerRadius::same(4), THUMB);
        let resp = ui.interact(track, Id::unique("ss_scroll"), Sense::drag());
        if resp.dragged() {
            app.ss.scroll += resp.drag_delta().y * total / rows_rect.height();
        }
    }
    // Valore sopra lo step durante la modifica.
    if let (Some((r, s, m, _)), Some(pat)) = (app.ss.value_tip, pattern(app)) {
        let mut yy = rows_top - app.ss.scroll;
        for &(ri, sub, hh) in &lanes {
            if ri == r && (sub.is_none() || pat.rows[ri].subrows.get(sub.unwrap()) == Some(&m)) && s >= first && s < first + visible {
                let bx = step_box(x0 + GRID_X, s - first, visible, cell, yy, hh);
                let txt = value_text(&pat, r, s, m);
                let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("ss_tip")));
                let g = lp.layout_no_wrap(txt, font(11.0), Color32::WHITE);
                let tr = Rect::from_center_size(pos2(bx.center().x, bx.top() - 10.0), g.size() + vec2(8.0, 4.0));
                lp.rect(tr, 3.0, Color32::from_rgb(0x20, 0x20, 0x20), Stroke::new(1.0, Color32::from_gray(0x60)), StrokeKind::Inside);
                lp.galley(tr.min + vec2(4.0, 2.0), g, Color32::WHITE);
                break;
            }
            yy += hh;
        }
    }
    if let Some((r, m, at)) = app.ss.rnd {
        randomize_dialog(app, ui, r, m, at);
    }
    if app.ss.colors {
        colors_window(app, ui);
    }
    rename_window(app, ui);
}

/// Step che suona in ogni riga (testina nella regione).
fn playing_steps(app: &SonoraApp, region: &engine::Region, pat: &StepPattern) -> Vec<Option<usize>> {
    let rel = app.position() - region.start as f64;
    if !app.playing() || rel < 0.0 || rel >= region.length as f64 {
        return vec![None; pat.rows.len()];
    }
    let t = rel as u64;
    pat.rows
        .iter()
        .enumerate()
        .map(|(ri, row)| {
            let evs = pat.row_timeline(row, t + 1, region.id.wrapping_add(ri as u64 * 7919));
            evs.iter().rev().find(|e| e.start <= t).map(|e| e.slot)
        })
        .collect()
}

fn value_text(pat: &StepPattern, r: usize, s: usize, m: u8) -> String {
    let v = pat.value(&pat.rows[r], s, m);
    match m {
        em::GATE | em::CHANCE => format!("{v}%"),
        em::OFFSET => format!("{v:+}%"),
        em::NOTE => format!("{v:+}"),
        em::RATE => StepRate::from_index(v as usize).label(),
        em::TIE | em::SKIP | em::ONOFF => if v != 0 { tx("Attivo", "On").into() } else { tx("Non attivo", "Off").into() },
        _ => v.to_string(),
    }
}

// ------------------------------------------------------------------ controlli del motivo

fn pattern_controls(app: &mut SonoraApp, ui: &mut Ui, pat: &StepPattern, x0: f32, y: f32) {
    let p = ui.painter().clone();
    let c = ctl_rects(x0, y, PAT_CTL_H);
    // Aggiungi riga (+ ⌄) o pulsante Apprendi rosso/ambra.
    let add = Rect::from_min_max(pos2(x0 + 8.0, y), pos2(x0 + 54.0, y + PAT_CTL_H));
    if app.ss.learn > 0 {
        let col = if app.ss.learn == 1 { LEARN_ADD } else { LEARN_ASSIGN };
        p.rect(add, CornerRadius::same(4), col, Stroke::new(1.0, CTL_PAT_EDGE), StrokeKind::Inside);
        p.text(add.center(), Align2::CENTER_CENTER, tx("Apprendi", "Learn"), font(11.0), Color32::WHITE);
        if ui.interact(add, Id::unique("ss_learn"), Sense::click()).clicked() {
            app.ss.learn = 0;
        }
    } else {
        ctl_box(&p, add, true, true);
        let st = Stroke::new(1.5, Color32::from_gray(0xe9));
        let pc = pos2(add.left() + 14.0, add.center().y);
        p.line_segment([pc + vec2(-5.0, 0.0), pc + vec2(5.0, 0.0)], st);
        p.line_segment([pc + vec2(0.0, -5.0), pc + vec2(0.0, 5.0)], st);
        chevron(&p, pos2(add.left() + 32.0, add.center().y), Color32::from_gray(0xad), false, 3.0);
        let resp = ui.interact(add, Id::unique("ss_addrow"), Sense::click()).on_hover_text(tx("Nuove righe", "Add Row"));
        egui::Popup::menu(&resp).show(|ui| add_row_menu(app, ui, None));
    }
    let mode = pat.mode();
    common_controls(app, ui, &c, pat, None, mode, true);
}

/// Controlli comuni a motivo, riga e sotto-riga: frequenza, direzione, ruota, riduci/incrementa,
/// casuale, cancella. `row` None = tutto il motivo.
fn common_controls(app: &mut SonoraApp, ui: &mut Ui, c: &Ctl, pat: &StepPattern, row: Option<(usize, Option<usize>)>, mode: u8, big: bool) {
    let p = ui.painter().clone();
    let txt = Color32::WHITE;
    let dim = Color32::from_gray(0x91);
    let id = |s: &str| Id::unique(("ss_ctl", s.to_string(), row.map(|r| r.0), row.and_then(|r| r.1)));
    let is_sub = row.is_some_and(|r| r.1.is_some());
    if !is_sub {
        // Frequenza step.
        let rate = match row {
            Some((ri, _)) => pat.rows[ri].rate.unwrap_or(pat.step_rate),
            None => pat.step_rate,
        };
        ctl_box(&p, c.rate, big, true);
        p.text(pos2(c.rate.left() + if big { 12.0 } else { 9.0 }, c.rate.center().y), Align2::LEFT_CENTER, rate.label(), font(if big { 13.5 } else { 12.5 }), txt);
        updown(&p, pos2(c.rate.right() - 10.0, c.rate.center().y), if big { Color32::from_gray(0xd6) } else { dim }, if big { 1.0 } else { 0.8 });
        let resp = ui.interact(c.rate, id("rate"), Sense::click()).on_hover_text(if row.is_some() { tx("Frequenza step riga", "Row Step Rate") } else { tx("Frequenza step motivo", "Pattern Step Rate") });
        egui::Popup::menu(&resp).at_position(rate_popup_origin(c.rate, rate)).show(|ui| {
            if let Some(r) = rate_popup(ui, rate) {
                with_pat(app, |p| match row {
                    Some((ri, _)) => p.rows[ri].rate = Some(r),
                    None => p.step_rate = r,
                });
            }
        });
        // Direzione.
        let dir = match row {
            Some((ri, _)) => pat.rows[ri].dir.unwrap_or(pat.play_mode),
            None => pat.play_mode,
        };
        ctl_box(&p, c.dir, big, true);
        dir_icon(&p, pos2(c.dir.left() + 13.0, c.dir.center().y), dir, txt);
        updown(&p, pos2(c.dir.right() - 10.0, c.dir.center().y), if big { Color32::from_gray(0xd6) } else { dim }, if big { 1.0 } else { 0.8 });
        let resp = ui.interact(c.dir, id("dir"), Sense::click()).on_hover_text(if row.is_some() { tx("Modalità riproduzione riga", "Row Playback Mode") } else { tx("Modalità riproduzione motivi", "Pattern Playback Mode") });
        let k = StepPlayMode::ALL.iter().position(|m| *m == dir).unwrap_or(0);
        egui::Popup::menu(&resp).at_position(mac_popup_origin(c.dir, k, 0)).show(|ui| {
            if let Some(m) = dir_popup(ui, dir, row.is_some()) {
                with_pat(app, |p| match row {
                    Some((ri, _)) => p.rows[ri].dir = Some(m),
                    None => p.play_mode = m,
                });
            }
        });
    }
    // Ruota a sinistra/destra.
    ctl_box(&p, c.rot[0].union(c.rot[1]), big, true);
    seg_div(&p, c.rot[1].left(), c.rot[0].union(c.rot[1]));
    rot_icon(&p, c.rot[0].center(), false, txt);
    rot_icon(&p, c.rot[1].center(), true, txt);
    for (k, tip) in [(0, tx("Ruota step della riga a sinistra", "Rotate Row Left")), (1, tx("Ruota step della riga a destra", "Rotate Row Right"))] {
        if ui.interact(c.rot[k], id(&format!("rot{k}")), Sense::click()).on_hover_text(tip).clicked() {
            let by = if k == 0 { -1 } else { 1 };
            let sub_mode = row.and_then(|r| r.1).map(|_| mode);
            with_pat(app, |p| match row {
                Some((ri, _)) => p.rotate(ri, by, sub_mode),
                None => (0..p.rows.len()).for_each(|ri| p.rotate(ri, by, None)),
            });
        }
    }
    // Riduci/incrementa valori (clic o trascinamento verticale).
    ctl_box(&p, c.inc[0].union(c.inc[1]), big, true);
    seg_div(&p, c.inc[1].left(), c.inc[0].union(c.inc[1]));
    chevron(&p, c.inc[0].center(), txt, false, 4.0);
    chevron(&p, c.inc[1].center(), txt, true, 4.0);
    for (k, tip) in [(0, tx("Riduci valori degli step", "Decrement Values")), (1, tx("Aumenta valori degli step", "Increment Values"))] {
        let resp = ui.interact(c.inc[k], id(&format!("inc{k}")), Sense::click_and_drag()).on_hover_text(tip);
        let mut delta = 0;
        if resp.clicked() {
            delta = if k == 0 { -1 } else { 1 };
        } else if resp.dragged() {
            let acc = ui.data_mut(|d| {
                let a = d.get_temp_mut_or(Id::unique("ss_inc_acc"), 0.0f32);
                *a -= resp.drag_delta().y;
                let steps = (*a / 4.0).trunc();
                *a -= steps * 4.0;
                steps as i32
            });
            delta = acc;
        }
        if delta != 0 {
            with_pat(app, |p| match row {
                Some((ri, _)) => p.step_values(ri, mode, delta),
                None => (0..p.rows.len()).for_each(|ri| p.step_values(ri, mode, delta)),
            });
        }
    }
    // Rendi casuale (clic destro: dialogo).
    ctl_box(&p, c.rnd, big, true);
    dice_icon(&p, c.rnd.center(), txt);
    let resp = ui.interact(c.rnd, id("rnd"), Sense::click()).on_hover_text(if row.is_some() { tx("Rendi casuale la riga", "Randomize Row") } else { tx("Rendi casuali i motivi", "Randomize Pattern") });
    if resp.clicked() {
        let mono = app.ss.mono;
        with_pat(app, |p| randomize(p, row.map(|r| r.0), mode, mono));
    }
    if resp.secondary_clicked() {
        app.ss.rnd = Some((row.map(|r| r.0), mode, c.rnd.left_bottom()));
    }
    // Cancella (attivo se ci sono valori diversi dal default).
    let en = match row {
        Some((ri, _)) => pat.row_has_values(ri, mode),
        None => (0..pat.rows.len()).any(|ri| pat.row_has_values(ri, mode)),
    };
    ctl_box(&p, c.clr, big, en);
    clear_icon(&p, c.clr.center(), if en { txt } else { Color32::from_gray(0x90) });
    let resp = ui.interact(c.clr, id("clr"), if en { Sense::click() } else { Sense::hover() }).on_hover_text(tx("Cancella valori della modalità di modifica", "Clear Edit Mode Values"));
    if en && resp.clicked() {
        with_pat(app, |p| match row {
            Some((ri, _)) => p.clear_row_mode(ri, mode),
            None => (0..p.rows.len()).for_each(|ri| p.clear_row_mode(ri, mode)),
        });
    }
}

fn randomize(p: &mut StepPattern, row: Option<usize>, mode: u8, mono: bool) {
    let set = p.randomize_settings(mode);
    let mut rng = rand::thread_rng();
    match row {
        Some(r) => p.randomize_row(r, mode, &set, mono, &mut rng),
        None => (0..p.rows.len()).for_each(|r| p.randomize_row(r, mode, &set, mono, &mut rng)),
    }
}

/// Origine di un menu a comparsa di macOS sul pulsante (dump 13 dei popup della riga: menu 11 pt a
/// sinistra del pulsante, la voce scelta sopra il pulsante; voci da 22 pt, separatori da 11, 5 pt
/// di margine in alto: Risoluzione 1/16 a 1012 → menu a 876, Direzione Avanti a 1012 → 1008).
pub fn mac_popup_origin(button: Rect, items_before: usize, seps_before: usize) -> egui::Pos2 {
    pos2(button.left() - 11.0, button.top() + 1.0 - (5.0 + 22.0 * items_before as f32 + 11.0 * seps_before as f32))
}

/// Origine del popup Frequenza step con la frequenza `cur` spuntata.
pub fn rate_popup_origin(button: Rect, cur: StepRate) -> egui::Pos2 {
    let k = StepRate::ALL.iter().position(|r| r.index() == cur.index()).unwrap_or(0);
    let seps = StepRate::SEPS.iter().filter(|&&i| i <= k && i > 0).count();
    mac_popup_origin(button, k, seps)
}

/// Popup della frequenza step (popup_IT_stepsequencer_riga_risoluzione: 23 voci in 3 gruppi).
pub fn rate_popup(ui: &mut Ui, cur: StepRate) -> Option<StepRate> {
    let mut out = None;
    let mut m = Mb::ui(ui);
    for (i, r) in StepRate::ALL.iter().enumerate() {
        if StepRate::SEPS.contains(&i) {
            m.sep();
        }
        if m.check(true, r.index() == cur.index(), &r.menu_label(), "") {
            out = Some(*r);
        }
    }
    out
}

/// Popup della direzione (popup_IT_stepsequencer_riga_direzione): icone, ✓ e scorciatoie ⌃.
pub fn dir_popup(ui: &mut Ui, cur: StepPlayMode, row: bool) -> Option<StepPlayMode> {
    let mut out = None;
    // Logic 13 (PNG stepsequencer_popup_direzione_aperto ≈ 150 pt): ✓, icona, titolo, scorciatoia.
    let w = if row { 150.0 } else { 120.0 };
    ui.set_width(w);
    for m in StepPlayMode::ALL {
        let (r, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click());
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(r, 4.0, Color32::from_rgb(0x2a, 0x6e, 0xd6));
        }
        if *m == cur {
            crate::widgets::paint_glyph(p, pos2(r.left() + 10.0, r.center().y), crate::widgets::Glyph::Check, Color32::WHITE);
        }
        dir_icon(p, pos2(r.left() + 34.0, r.center().y), *m, Color32::WHITE);
        p.text(pos2(r.left() + 50.0, r.center().y), Align2::LEFT_CENTER, dir_title(*m), font(13.0), Color32::WHITE);
        if row {
            p.text(pos2(r.right() - 6.0, r.center().y), Align2::RIGHT_CENTER, sc(dir_key(*m), false, false, false, true), font(11.0), Color32::from_gray(0x9a));
        }
        if resp.clicked() {
            out = Some(*m);
            ui.close();
        }
    }
    out
}

// ------------------------------------------------------------------ intestazione della griglia

#[allow(clippy::too_many_arguments)]
fn grid_header(app: &mut SonoraApp, ui: &mut Ui, pat: &StepPattern, region: &engine::Region, x0: f32, top: f32, right: f32, pages: usize, per_page: usize) {
    let p = ui.painter().clone();
    // Nome della regione (pillola #2b2b2b, testo #a18aff).
    let g = p.layout_no_wrap(region.name.clone(), font(13.0), PILL_TXT);
    let max_w = (right - 130.0 - (x0 + 375.0)).max(40.0);
    let pill = Rect::from_min_size(pos2(x0 + 375.0, top + 9.0), vec2((g.size().x + 19.0).min(max_w), 20.0));
    p.rect(pill, CornerRadius::same(4), PILL, Stroke::new(1.0, Color32::from_rgb(0x29, 0x29, 0x29)), StrokeKind::Inside);
    p.with_clip_rect(pill.shrink(2.0)).galley(pos2(pill.left() + 9.0, pill.center().y - g.size().y / 2.0), g, PILL_TXT);
    // Lunghezza del motivo (114×23, a 8 dal bordo).
    let lr = Rect::from_min_max(pos2(right - 122.0, top + 8.0), pos2(right - 8.0, top + 30.0));
    p.rect(lr, CornerRadius::same(5), LEN_BG, Stroke::new(1.0, LEN_EDGE), StrokeKind::Inside);
    p.text(pos2(lr.left() + 11.0, lr.center().y), Align2::LEFT_CENTER, engine::tf!("{} step", "{} Steps", pat.step_count), font(13.5), Color32::WHITE);
    updown(&p, pos2(lr.right() - 12.0, lr.center().y), Color32::from_gray(0xd6), 1.0);
    let resp = ui.interact(lr, Id::unique("ss_len"), Sense::click()).on_hover_text(tx("Lunghezza motivo", "Pattern Length"));
    egui::Popup::menu(&resp).show(|ui| {
        if let Some(n) = length_popup(ui, pat.step_count) {
            with_pat(app, |p| p.set_length(n));
        }
    });
    // Pagine (motivo più lungo della vista): panoramiche cliccabili fra nome e lunghezza.
    if pages > 1 {
        let w = ((lr.left() - pill.right() - 16.0) / pages as f32).min(46.0);
        for k in 0..pages {
            let r = Rect::from_min_size(pos2(pill.right() + 8.0 + k as f32 * w, top + 10.0), vec2(w - 4.0, 18.0));
            let on = k == app.ss.page;
            p.rect(r, 3.0, if on { Color32::from_gray(0x5a) } else { Color32::from_gray(0x2b) }, Stroke::new(1.0, Color32::from_gray(0x22)), StrokeKind::Inside);
            // Miniatura: un puntino per ogni step acceso della pagina.
            for (ri, row) in pat.rows.iter().enumerate().take(12) {
                for s in k * per_page..((k + 1) * per_page).min(row.steps.len()) {
                    if row.steps[s].on {
                        let fx = (s - k * per_page) as f32 / per_page as f32;
                        p.rect_filled(Rect::from_min_size(pos2(r.left() + 2.0 + fx * (r.width() - 4.0), r.top() + 2.0 + ri as f32 * 1.2), vec2(1.5, 1.0)), 0.0, step_on(row_color(row, pat)));
                    }
                }
            }
            let resp = ui.interact(r, Id::unique(("ss_page", k)), Sense::click()).on_hover_text(engine::tf!("Pagina {}", "Page {}", k + 1));
            if resp.clicked() {
                app.ss.page = k;
            }
            let rng = k * per_page..((k + 1) * per_page).min(pat.step_count as usize);
            resp.context_menu(|ui| page_menu(app, ui, rng.clone()));
        }
    }
}

fn clear_range(p: &mut StepPattern, rng: &std::ops::Range<usize>) {
    for r in p.rows.iter_mut() {
        let n = r.steps.len();
        r.steps[rng.start.min(n)..rng.end.min(n)].iter_mut().for_each(|s| *s = Step::default());
    }
}

fn page_menu(app: &mut SonoraApp, ui: &mut Ui, rng: std::ops::Range<usize>) {
    let mut m = Mb::ui(ui);
    let copy = |app: &SonoraApp| pattern(app).map(|p| p.rows.iter().map(|r| r.steps[rng.start.min(r.steps.len())..rng.end.min(r.steps.len())].to_vec()).collect::<Vec<_>>());
    if m.item(true, tx("Taglia", "Cut"), "") {
        app.ss.clip_page = copy(app);
        with_pat(app, |p| clear_range(p, &rng));
    }
    if m.item(true, tx("Copia", "Copy"), "") {
        app.ss.clip_page = copy(app);
    }
    let clip = app.ss.clip_page.clone();
    if m.item(clip.is_some(), tx("Incolla", "Paste"), "") {
        if let Some(c) = clip {
            with_pat(app, |p| {
                for (r, steps) in p.rows.iter_mut().zip(c) {
                    for (k, s) in steps.into_iter().enumerate() {
                        if let Some(d) = r.steps.get_mut(rng.start + k) {
                            *d = s;
                        }
                    }
                }
            });
        }
    }
    if m.item(true, tx("Cancella", "Clear"), "") {
        with_pat(app, |p| clear_range(p, &rng));
    }
}

/// Lunghezze del motivo per metro (manuale p. 703: 4 Based, 3 Based, 5 Based, 7 Based). Valori: ipotesi.
pub const LENGTHS: [(&str, &str, &[u8]); 4] = [
    ("Base 4", "4 Based", &[4, 8, 12, 16, 24, 32, 48, 64]),
    ("Base 3", "3 Based", &[3, 6, 9, 12, 18, 24, 36, 48]),
    ("Base 5", "5 Based", &[5, 10, 15, 20, 30, 40, 60]),
    ("Base 7", "7 Based", &[7, 14, 21, 28, 42, 56]),
];

fn length_popup(ui: &mut Ui, cur: u8) -> Option<u8> {
    let mut out = None;
    let mut m = Mb::ui(ui);
    for (k, (it, en, ns)) in LENGTHS.iter().enumerate() {
        if k > 0 {
            m.sep();
        }
        m.item(false, if engine::lang::english() { en } else { it }, "");
        for &n in ns.iter() {
            if m.check(true, cur == n, &engine::tf!("{} step", "{} Steps", n), "") {
                out = Some(n);
            }
        }
    }
    out
}

// ------------------------------------------------------------------ righe

#[allow(clippy::too_many_arguments)]
fn lane_ui(app: &mut SonoraApp, ui: &mut Ui, clip: &egui::Painter, rows_rect: Rect, lane: Rect, pat: &StepPattern, ri: usize, sub: Option<usize>, mode: u8, x0: f32, cell: f32, first: usize, visible: usize, now: Option<usize>) {
    let row = &pat.rows[ri];
    let sel = sel_row(app, pat) == ri;
    let head = Rect::from_min_max(lane.min, pos2(x0 + HEAD_W, lane.bottom()));
    let grid = Rect::from_min_max(pos2(x0 + HEAD_W, lane.top()), lane.max);
    clip.rect_filled(head, 0.0, if sel && sub.is_none() { HEAD_SEL } else if sub.is_some() { Color32::from_rgb(0x36, 0x36, 0x36) } else { HEAD });
    clip.line_segment([pos2(head.left(), head.bottom() - 0.5), pos2(head.right(), head.bottom() - 0.5)], Stroke::new(1.0, HEAD_SEP));
    clip.rect_filled(grid, 0.0, GRID);
    clip.line_segment([pos2(grid.left(), grid.bottom() - 0.5), pos2(grid.right(), grid.bottom() - 0.5)], Stroke::new(1.0, GRID_SEP));
    let visible_head = head.intersect(rows_rect);
    if visible_head.height() > 4.0 {
        let mut cu = ui.new_child(egui::UiBuilder::new().max_rect(visible_head));
        cu.set_clip_rect(rows_rect);
        match sub {
            None => row_header(app, &mut cu, clip, head, pat, ri, mode),
            Some(si) => subrow_header(app, &mut cu, clip, head, pat, ri, si, mode),
        }
    }
    // Step.
    let n_row = row.len(pat.step_count);
    let (ls, le) = row.loop_range(pat.step_count);
    let base = row_color(row, pat);
    let (c_on, c_off) = (step_on(base), step_off(base));
    let gx = x0 + GRID_X;
    let show_vals = match pat.show_values {
        2 => true,
        1 => sel,
        _ => false,
    } && !em::is_toggle(mode)
        && mode != em::LOOP;
    for k in 0..visible {
        let s = first + k;
        let bx = step_box(gx, k, visible, cell, lane.top(), lane.height());
        if s >= row.steps.len() || s >= n_row {
            clip.rect(bx, 2.0, Color32::from_rgb(0x22, 0x22, 0x22), Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);
            continue;
        }
        let st = &row.steps[s];
        let in_loop = s >= ls && s < le;
        let off_col = if in_loop { c_off } else { c_off.gamma_multiply(0.55) };
        let on_col = if row.muted { Color32::from_gray(0x70) } else { c_on };
        clip.rect(bx, 2.0, off_col, Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);
        let inner = bx.shrink(1.0);
        let auto = row.auto.is_some();
        match mode {
            em::ONOFF | em::LOOP => {
                if st.on {
                    clip.rect_filled(inner, 1.5, if st.skip { on_col.gamma_multiply(0.4) } else { on_col });
                }
            }
            em::TIE => {
                if st.on {
                    clip.rect_filled(inner, 1.5, on_col.gamma_multiply(0.75));
                }
                if st.tie {
                    let y = inner.center().y;
                    clip.line_segment([pos2(inner.center().x, y), pos2(bx.right() + 4.0, y)], Stroke::new(3.0, Color32::WHITE));
                }
            }
            em::SKIP => {
                if st.on {
                    clip.rect_filled(inner, 1.5, on_col.gamma_multiply(0.75));
                }
                if st.skip {
                    clip.line_segment([inner.left_bottom(), inner.right_top()], Stroke::new(1.5, Color32::WHITE));
                }
            }
            _ => {
                let (lo, hi) = StepPattern::mode_range(mode, auto);
                let v = pat.value(row, s, mode);
                let f = (v - lo) as f32 / (hi - lo).max(1) as f32;
                let col = if st.on { on_col } else { on_col.gamma_multiply(0.3) };
                if matches!(mode, em::NOTE | em::OFFSET) {
                    let mid = inner.center().y;
                    let yv = inner.bottom() - f * inner.height();
                    clip.rect_filled(Rect::from_min_max(pos2(inner.left(), yv.min(mid)), pos2(inner.right(), yv.max(mid) + 1.0)), 1.0, col);
                } else {
                    let hgt = (inner.height() * f.clamp(0.0, 1.0)).max(2.0);
                    clip.rect_filled(Rect::from_min_max(pos2(inner.left(), inner.bottom() - hgt), inner.max), 1.5, col);
                }
            }
        }
        if show_vals && cell >= 18.0 {
            clip.text(pos2(bx.center().x, bx.top() + 7.0), Align2::CENTER_CENTER, value_text(pat, ri, s, mode), font(9.0), Color32::from_gray(0xe6));
        }
        if now == Some(s) {
            clip.rect_stroke(bx, 2.0, Stroke::new(1.0, Color32::from_gray(0xe0)), StrokeKind::Inside);
        }
        if (app.ss.sel_step == Some((ri, s)) || app.ss.sel_steps.contains(&(ri, s))) && sub.is_none() {
            clip.rect_stroke(bx.shrink(1.0), 1.5, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
        }
    }
    // Loop: cornice intorno alla riga.
    if mode == em::LOOP && le > first && ls < first + visible {
        let a = ls.max(first) - first;
        let b = le.min(first + visible) - first - 1;
        let fr = step_box(gx, a, visible, cell, lane.top(), lane.height()).union(step_box(gx, b, visible, cell, lane.top(), lane.height())).expand(1.5);
        clip.rect_stroke(fr, 3.0, Stroke::new(2.0, Color32::from_rgb(0xf2, 0xc0, 0x3a)), StrokeKind::Outside);
    }
    grid_input(app, ui, rows_rect, lane, pat, ri, sub, mode, gx, cell, first, visible);
}

#[allow(clippy::too_many_arguments)]
fn grid_input(app: &mut SonoraApp, ui: &mut Ui, rows_rect: Rect, lane: Rect, pat: &StepPattern, ri: usize, sub: Option<usize>, mode: u8, gx: f32, cell: f32, first: usize, visible: usize) {
    let area = Rect::from_min_max(pos2(gx, lane.top()), pos2(gx + cell * visible as f32, lane.bottom())).intersect(rows_rect);
    if area.height() < 2.0 {
        return;
    }
    let resp = ui.interact(area, Id::unique(("ss_grid", ri, sub)), Sense::click_and_drag());
    let row = &pat.rows[ri];
    let n_row = row.len(pat.step_count);
    let step_at = |x: f32| -> Option<usize> {
        let k = ((x - gx) / cell).floor();
        (k >= 0.0 && (k as usize) < visible).then(|| first + k as usize).filter(|&s| s < n_row)
    };
    // Menu contestuale dello step (Taglia, Copia, Incolla, Ripeti, Cancella).
    let ctx_step = resp.interact_pointer_pos().or(resp.hover_pos()).and_then(|p| step_at(p.x));
    resp.context_menu(|ui| {
        if let Some(s) = ctx_step {
            app.ss.sel_step = Some((ri, s));
            app.ss.sel_row = ri;
            step_menu(app, ui, ri, s);
        }
    });
    let m = ui.input(|i| i.modifiers);
    if resp.drag_started() || (resp.clicked() && app.ss.drag.is_none()) {
        // Il trascinamento parte dal punto in cui si è premuto (non da dove egui lo riconosce).
        let Some(pos) = ui.input(|i| i.pointer.press_origin()).filter(|p| area.contains(*p)).or(resp.interact_pointer_pos()) else { return };
        let Some(s) = step_at(pos.x) else { return };
        app.ss.sel_row = ri;
        if m.shift && !m.alt {
            // Maiusc-clic: aggiunge o toglie lo step dalla selezione (Logic 13: selezione multipla,
            // anche su righe diverse).
            toggle_step_selection(app, ri, s);
            return;
        }
        // Un clic senza Maiusc annulla la selezione multipla.
        app.ss.sel_steps.clear();
        let st = &row.steps[s];
        let kind = if m.alt && m.shift {
            DragKind::Ramp
        } else if m.command && m.alt && !matches!(mode, em::TIE | em::RATE | em::LOOP) {
            DragKind::Tie
        } else if mode == em::ONOFF || (m.command && !m.alt) {
            DragKind::Paint(!st.on)
        } else if mode == em::LOOP {
            DragKind::Loop
        } else if mode == em::SKIP {
            DragKind::Skip(!st.skip)
        } else if mode == em::TIE {
            // Bordo destro: lega allo step seguente; bordo sinistro: al precedente.
            let bx = step_box(gx, s - first, visible, cell, lane.top(), lane.height());
            let target = if pos.x >= bx.center().x { Some(s) } else { s.checked_sub(1) };
            if let Some(t) = target {
                with_pat(app, |p| {
                    if let Some(x) = p.rows[ri].steps.get_mut(t) {
                        x.tie = !x.tie;
                    }
                });
            }
            return;
        } else {
            DragKind::Value
        };
        let v0 = pat.value(row, s, mode);
        let mono = app.ss.mono;
        match kind {
            DragKind::Paint(on) => {
                with_pat(app, |p| p.set_on(ri, s, on, mono));
                if on {
                    audition(app, ri);
                }
            }
            DragKind::Skip(on) => with_pat(app, |p| p.rows[ri].steps[s].skip = on),
            DragKind::Loop => with_pat(app, |p| p.loop_click(ri, s)),
            _ => {}
        }
        app.ss.drag = Some(Drag { row: ri, sub: sub.is_some(), anchor: s, last: s, kind, y0: pos.y, v0 });
        if matches!(kind, DragKind::Value | DragKind::Ramp) {
            app.ss.value_tip = Some((ri, s, mode, sub.is_some()));
        }
    }
    if resp.dragged() {
        let Some(d) = app.ss.drag.clone() else { return };
        if d.row != ri || d.sub != sub.is_some() {
            return;
        }
        let Some(pos) = resp.interact_pointer_pos() else { return };
        let s = step_at(pos.x).unwrap_or(d.last);
        let mono = app.ss.mono;
        match d.kind {
            DragKind::Paint(on) => {
                if s != d.last {
                    let (a, b) = (d.last.min(s), d.last.max(s));
                    with_pat(app, |p| (a..=b).for_each(|k| p.set_on(ri, k, on, mono)));
                }
            }
            DragKind::Skip(on) => {
                let (a, b) = (d.last.min(s), d.last.max(s));
                with_pat(app, |p| (a..=b).for_each(|k| p.rows[ri].steps[k].skip = on));
            }
            DragKind::Tie => with_pat(app, |p| p.tie_range(ri, d.anchor, s)),
            DragKind::Loop => {
                // Trascinando in verticale si imposta lo stesso estremo nelle altre righe.
                let other = row_at_y(app, pos.y, rows_rect).unwrap_or(ri);
                with_pat(app, |p| p.loop_click(other, s));
            }
            DragKind::Value => {
                let (lo, hi) = StepPattern::mode_range(mode, row.auto.is_some());
                let span = (hi - lo).max(1) as f32;
                let px = (200.0 / span).clamp(2.0, 12.0);
                let v = d.v0 + ((d.y0 - pos.y) / px).round() as i32;
                with_pat(app, |p| p.set_value(ri, d.anchor, mode, v));
                app.ss.value_tip = Some((ri, d.anchor, mode, d.sub));
            }
            DragKind::Ramp => {
                // Il valore dell'ultimo step segue la posizione verticale nella corsia.
                let (lo, hi) = StepPattern::mode_range(mode, row.auto.is_some());
                let f = ((lane.bottom() - 5.0 - pos.y) / (lane.height() - 9.0)).clamp(0.0, 1.0);
                let v = lo + (f * (hi - lo) as f32).round() as i32;
                with_pat(app, |p| {
                    p.set_value(ri, s, mode, v);
                    p.ramp(ri, d.anchor, s, mode);
                });
                app.ss.value_tip = Some((ri, s, mode, d.sub));
            }
        }
        if let Some(dd) = app.ss.drag.as_mut() {
            dd.last = s;
        }
    }
    if resp.drag_stopped() || (resp.clicked() && app.ss.drag.as_ref().is_some_and(|d| d.row == ri)) {
        app.ss.drag = None;
        if app.pattern_values_only_when_editing() {
            app.ss.value_tip = None;
        } else {
            app.ss.value_tip = None;
        }
    }
}

fn row_at_y(app: &SonoraApp, y: f32, rows_rect: Rect) -> Option<usize> {
    let pat = pattern(app)?;
    let h = row_h(app.ss.vzoom);
    let mut yy = rows_rect.top() - app.ss.scroll;
    for (ri, row) in pat.rows.iter().enumerate() {
        let n = 1 + if row.open { row.subrows.len() } else { 0 };
        if y >= yy && y < yy + h * n as f32 {
            return Some(ri);
        }
        yy += h * n as f32;
    }
    None
}

/// Ascolto della riga (Uscita MIDI accesa).
fn audition(app: &mut SonoraApp, ri: usize) {
    if !app.ss.midi_out {
        return;
    }
    let Some(pat) = pattern(app) else { return };
    let Some(row) = pat.rows.get(ri) else { return };
    if row.auto.is_some() {
        return;
    }
    if let Some((t, _)) = app.selected_region {
        let pitch = (row.pitch as i32 + row.octave as i32 * 12).clamp(0, 127) as u8;
        app.note_on(t, pitch, 100);
        app.seq_audition = Some((t, pitch, std::time::Instant::now()));
    }
}

fn row_header(app: &mut SonoraApp, ui: &mut Ui, p: &egui::Painter, head: Rect, pat: &StepPattern, ri: usize, mode: u8) {
    let row = &pat.rows[ri];
    let (x0, y) = (head.left(), head.top());
    // Freccia delle sotto-righe.
    let tri = Rect::from_min_size(pos2(x0 + 3.0, y + 17.0), vec2(11.0, 14.0));
    if row.open {
        chevron(p, tri.center(), Color32::from_gray(0xfa), false, 3.5);
    } else {
        let st = Stroke::new(1.4, Color32::from_gray(0xfa));
        let c = tri.center();
        p.line_segment([c + vec2(-1.5, -3.5), c + vec2(2.0, 0.0)], st);
        p.line_segment([c + vec2(-1.5, 3.5), c + vec2(2.0, 0.0)], st);
    }
    // Icona (34×34 a +15,+7): clic = seleziona la riga e la fa suonare.
    let ic = Rect::from_min_size(pos2(x0 + 15.0, y + 7.0), vec2(34.0, 34.0));
    kit_icon(p, ic.center(), row.kit, if row.muted { Color32::from_gray(0x80) } else { row_color(row, pat) }, row.auto.is_some());
    // Intestazione: clic seleziona, trascinamento riordina, clic destro = menu della riga.
    let hresp = ui.interact(Rect::from_min_max(pos2(x0 + 15.0, head.top()), pos2(x0 + 55.0, head.bottom())).union(Rect::from_min_max(pos2(x0 + 55.0, y + 21.0), pos2(head.right(), y + ROW_CTL_Y))), Id::unique(("ss_head", ri)), Sense::click_and_drag());
    if hresp.clicked() || hresp.drag_started() {
        app.ss.sel_row = ri;
        if hresp.clicked() {
            audition(app, ri);
        }
    }
    if hresp.drag_started() {
        app.ss.header_drag = Some((ri, y));
    }
    if hresp.drag_stopped() {
        if let (Some((from, _)), Some(pos)) = (app.ss.header_drag.take(), hresp.interact_pointer_pos()) {
            let h = head.height();
            let to = ((pos.y - (y - from as f32 * h)) / h).floor().max(0.0) as usize;
            with_pat(app, |p| {
                let to = to.min(p.rows.len() - 1);
                if from != to && from < p.rows.len() {
                    let r = p.rows.remove(from);
                    p.rows.insert(to, r);
                }
            });
            app.ss.sel_row = to.min(pat.rows.len() - 1);
        }
    }
    hresp.context_menu(|ui| {
        app.ss.sel_row = ri;
        row_menu(app, ui, ri);
    });
    if ui.interact(tri, Id::unique(("ss_open", ri)), Sense::click()).on_hover_text(tx("Mostra/nascondi sotto-righe", "Show/Hide Subrows")).clicked() {
        with_pat(app, |p| toggle_subrows(p, ri));
    }
    // Assegnazione della riga (nome con le frecce su/giù).
    let name = row.display_name();
    let g = p.layout_no_wrap(name, font_b(13.0), Color32::WHITE);
    let nr = Rect::from_min_size(pos2(x0 + 55.0, y + 2.0), vec2(g.size().x + 26.0, 23.0));
    p.galley(pos2(nr.left() + 1.0, y + 13.0 - g.size().y / 2.0), g, Color32::WHITE);
    updown(p, pos2(nr.right() - 9.0, y + 13.0), Color32::from_gray(0xb8), 0.9);
    let resp = ui.interact(nr, Id::unique(("ss_assign", ri)), Sense::click()).on_hover_text(tx("Assegnazione riga", "Row Assignment"));
    egui::Popup::menu(&resp).show(|ui| add_row_menu(app, ui, Some(ri)));
    // Modalità della riga (disattivata: le righe seguono il selettore).
    p.text(pos2(x0 + 357.0, y + 13.0), Align2::RIGHT_CENTER, row_mode_name(mode, row.auto.is_some()), font(12.0), MODE_TXT);
    // Controlli.
    let c = ctl_rects(x0, y + ROW_CTL_Y, ROW_CTL_H);
    let ms = c.ms[0].union(c.ms[1]);
    ctl_box(p, ms, false, true);
    if row.muted {
        p.rect_filled(c.ms[0].shrink(1.0), CornerRadius { nw: 3, sw: 3, ne: 0, se: 0 }, Color32::from_rgb(0x27, 0x6e, 0xb8));
    }
    if row.solo {
        p.rect_filled(c.ms[1].shrink(1.0), CornerRadius { nw: 0, sw: 0, ne: 3, se: 3 }, Color32::from_rgb(0xd9, 0xa4, 0x1e));
    }
    seg_div(p, c.ms[1].left(), ms);
    p.text(c.ms[0].center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, "M", font_b(12.0), Color32::from_gray(0xfe));
    p.text(c.ms[1].center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, "S", font_b(12.0), Color32::from_gray(0xc5));
    if ui.interact(c.ms[0], Id::unique(("ss_mute", ri)), Sense::click()).on_hover_text(tx("Muto riga", "Mute Row")).clicked() {
        with_pat(app, |p| p.rows[ri].muted = !p.rows[ri].muted);
    }
    if ui.interact(c.ms[1], Id::unique(("ss_solo", ri)), Sense::click()).on_hover_text(tx("Assolo riga", "Solo Row")).clicked() {
        with_pat(app, |p| p.rows[ri].solo = !p.rows[ri].solo);
    }
    common_controls(app, ui, &c, pat, Some((ri, None)), mode, false);
}

fn subrow_header(app: &mut SonoraApp, ui: &mut Ui, p: &egui::Painter, head: Rect, pat: &StepPattern, ri: usize, si: usize, mode: u8) {
    let (x0, y) = (head.left(), head.top());
    // Sul bordo sinistro: Aggiungi/Elimina sotto-riga al passaggio del puntatore.
    let edge = Rect::from_min_size(pos2(x0 + 2.0, y + 6.0), vec2(40.0, head.height() - 12.0));
    if ui.rect_contains_pointer(edge.expand(6.0)) {
        let add = Rect::from_center_size(pos2(x0 + 14.0, y + head.height() / 2.0), vec2(16.0, 16.0));
        let del = Rect::from_center_size(pos2(x0 + 34.0, y + head.height() / 2.0), vec2(16.0, 16.0));
        for (r, plus) in [(add, true), (del, false)] {
            p.circle(r.center(), 7.0, Color32::from_gray(0x5a), Stroke::NONE);
            p.line_segment([r.center() + vec2(-3.5, 0.0), r.center() + vec2(3.5, 0.0)], Stroke::new(1.4, Color32::WHITE));
            if plus {
                p.line_segment([r.center() + vec2(0.0, -3.5), r.center() + vec2(0.0, 3.5)], Stroke::new(1.4, Color32::WHITE));
            }
        }
        if ui.interact(add, Id::unique(("ss_subadd", ri, si)), Sense::click()).on_hover_text(tx("Aggiungi sotto-riga", "Add Subrow")).clicked() {
            with_pat(app, |p| add_subrow(p, ri, si));
        }
        if ui.interact(del, Id::unique(("ss_subdel", ri, si)), Sense::click()).on_hover_text(tx("Elimina sotto-riga", "Delete Subrow")).clicked() {
            with_pat(app, |p| {
                if si < p.rows[ri].subrows.len() {
                    p.rows[ri].subrows.remove(si);
                }
                if p.rows[ri].subrows.is_empty() {
                    p.rows[ri].open = false;
                }
            });
        }
    }
    // Modalità della sotto-riga (in alto a destra): menu con le modalità non usate.
    let auto = pat.rows[ri].auto.is_some();
    let label = row_mode_name(mode, auto);
    let g = p.layout_no_wrap(label.to_string(), font(12.0), Color32::WHITE);
    let mr = Rect::from_min_max(pos2(x0 + 357.0 - g.size().x - 16.0, y + 4.0), pos2(x0 + 357.0, y + 22.0));
    p.galley(pos2(mr.left(), y + 13.0 - g.size().y / 2.0), g, Color32::WHITE);
    updown(p, pos2(mr.right() - 5.0, y + 13.0), Color32::from_gray(0xb8), 0.8);
    let resp = ui.interact(mr, Id::unique(("ss_submode", ri, si)), Sense::click()).on_hover_text(tx("Modalità di modifica", "Edit Mode"));
    let used: Vec<u8> = pat.rows[ri].subrows.clone();
    egui::Popup::menu(&resp).show(|ui| {
        let mut m = Mb::ui(ui);
        for k in em::for_row(auto) {
            let taken = used.contains(&k) && k != mode;
            if m.check(!taken, k == mode, row_mode_name(k, auto), "") {
                with_pat(app, |p| p.rows[ri].subrows[si] = k);
            }
        }
    });
    let c = ctl_rects(x0, y + ROW_CTL_Y, ROW_CTL_H);
    common_controls(app, ui, &c, pat, Some((ri, Some(si))), mode, false);
}

/// Sotto-righe di default alla prima apertura (ipotesi: Velocity e Ripetizione nota per il kit,
/// Nota e Ottava per le righe melodiche — come il manuale p. 700 —, Velocity e Gate per le altre).
pub fn toggle_subrows(p: &mut StepPattern, ri: usize) {
    let Some(r) = p.rows.get_mut(ri) else { return };
    r.open = !r.open;
    if r.open && r.subrows.is_empty() {
        r.subrows = if r.auto.is_some() {
            vec![em::VEL]
        } else if r.is_melodic() {
            vec![em::NOTE, em::OCT]
        } else if r.kit > 0 {
            vec![em::VEL, em::REPEAT]
        } else {
            vec![em::VEL, em::GATE]
        };
    }
}

/// Aggiungi sotto-riga: la prossima modalità libera per il tipo di riga (p. 707).
pub fn add_subrow(p: &mut StepPattern, ri: usize, after: usize) {
    let Some(r) = p.rows.get_mut(ri) else { return };
    let modes = em::for_row(r.auto.is_some());
    let cur = r.subrows.get(after).copied().unwrap_or(em::ONOFF);
    let start = modes.iter().position(|m| *m == cur).unwrap_or(0);
    let next = (1..=modes.len()).map(|k| modes[(start + k) % modes.len()]).find(|m| !r.subrows.contains(m));
    if let Some(m) = next {
        r.subrows.insert((after + 1).min(r.subrows.len()), m);
        r.open = true;
    }
}

// ------------------------------------------------------------------ menu delle righe e degli step

/// Menu Aggiungi riga (+) e Assegnazione riga: Note (o elementi del kit), Melodico, Automazione,
/// Apprendi (aggiungi/assegna). Voci: ipotesi tranne Apprendi (comandi da tastiera).
fn add_row_menu(app: &mut SonoraApp, ui: &mut Ui, assign: Option<usize>) {
    let Some(pat) = pattern(app) else { return };
    let kit = pat.rows.iter().any(|r| r.kit > 0);
    let mut picked: Option<StepRow> = None;
    let mut m = Mb::ui(ui);
    if kit {
        m.sub(true, tx("Elementi del kit", "Kit Pieces"), |m| {
            for (name, pitch, k) in engine::stepseq::KIT_ROWS {
                let cur = assign.and_then(|r| pat.rows.get(r)).is_some_and(|r| r.pitch == pitch);
                if m.check(true, cur, name, "") {
                    let mut r = StepRow::new(pitch, name.into(), pat.step_count);
                    r.kit = k;
                    picked = Some(r);
                }
            }
        });
    }
    m.sub(true, tx("Note", "Notes"), |m| {
        for oct in (-2..=8).rev() {
            m.sub(true, &format!("C{oct}–B{oct}"), |m| {
                for k in (0..12).rev() {
                    let pitch = (oct + 2) * 12 + k;
                    if !(0..=127).contains(&pitch) {
                        continue;
                    }
                    let pitch = pitch as u8;
                    let cur = assign.and_then(|r| pat.rows.get(r)).is_some_and(|r| r.pitch == pitch && r.auto.is_none());
                    if m.check(true, cur, &engine::stepseq::note_name(pitch), "") {
                        picked = Some(StepRow::new(pitch, engine::stepseq::note_name(pitch), pat.step_count));
                    }
                }
            });
        }
        m.sep();
        if m.item(true, tx("Melodico", "Melodic"), "") {
            let mut r = StepRow::new(60, engine::stepseq::note_name(60), pat.step_count);
            r.open = true;
            r.subrows = vec![em::NOTE, em::OCT];
            picked = Some(r);
        }
    });
    let tid = app.selected_region.map(|(t, _)| t);
    let mut params: Vec<(engine::AutoParam, String)> = vec![(engine::AutoParam::Volume, "Volume".into()), (engine::AutoParam::Pan, "Pan".into())];
    if let Some(t) = tid.and_then(|t| app.project.track(t)).cloned() {
        params.extend((0..engine::builtin_params(&t.instrument).len() as u8).map(|k| (engine::AutoParam::Builtin(k), crate::automation::param_name(app, &t, engine::AutoParam::Builtin(k)))));
        params.extend((0..engine::FX_PARAMS.len() as u8).map(|k| (engine::AutoParam::Fx(k), crate::automation::param_name(app, &t, engine::AutoParam::Fx(k)))));
    }
    m.sub(true, tx("Automazione", "Automation"), |m| {
        for (prm, name) in &params {
            if m.item(true, name, "") {
                let mut r = StepRow::new(0, name.clone(), pat.step_count);
                r.auto = Some(*prm);
                r.steps.iter_mut().for_each(|s| s.velocity = 64);
                picked = Some(r);
            }
        }
    });
    if assign.is_none() {
        m.sep();
        if m.item(true, tx("Apprendi (aggiungi)", "Learn (Add)"), &sc(Key::L, true, false, true, false)) {
            app.ss.learn = 1;
        }
        if m.item(true, tx("Apprendi (assegna)", "Learn (Assign)"), "") {
            app.ss.learn = 2;
        }
    }
    if let Some(mut r) = picked {
        match assign {
            Some(ri) => with_pat(app, |p| {
                if let Some(old) = p.rows.get_mut(ri) {
                    old.pitch = r.pitch;
                    old.name = r.name.clone();
                    old.kit = r.kit;
                    old.auto = r.auto;
                    old.label.clear();
                }
            }),
            None => {
                r.loop_end = pat.step_count;
                with_pat(app, |p| p.rows.push(r));
                app.ss.sel_row = pattern(app).map(|p| p.rows.len() - 1).unwrap_or(0);
            }
        }
    }
}

fn step_menu(app: &mut SonoraApp, ui: &mut Ui, ri: usize, s: usize) {
    let mut m = Mb::ui(ui);
    if m.item(true, tx("Taglia", "Cut"), "") {
        cut_step(app);
    }
    if m.item(true, tx("Copia", "Copy"), "") {
        copy_step(app);
    }
    if m.item(app.ss.clip_step.is_some(), tx("Incolla", "Paste"), "") {
        paste_step(app);
    }
    if m.item(true, tx("Ripeti", "Repeat"), "") {
        with_pat(app, |p| p.repeat_step(ri, s));
    }
    m.sep();
    if m.item(true, tx("Cancella step", "Clear Step"), "") {
        with_pat(app, |p| p.clear_step(ri, s));
    }
}

fn row_menu(app: &mut SonoraApp, ui: &mut Ui, ri: usize) {
    let mut m = Mb::ui(ui);
    if m.item(true, tx("Cancella riga", "Clear Row"), "") {
        with_pat(app, |p| p.clear_row(ri));
    }
    m.sep();
    if m.item(true, tx("Copia riga", "Copy Row"), "") {
        app.ss.clip_row = pattern(app).and_then(|p| p.rows.get(ri).cloned());
    }
    let clip = app.ss.clip_row.clone();
    if m.item(clip.is_some(), tx("Incolla riga", "Paste Row"), "") {
        with_pat(app, |p| p.paste_row(ri, clip.as_ref().unwrap()));
    }
    if m.item(true, tx("Duplica riga", "Duplicate Row"), "") {
        with_pat(app, |p| p.duplicate_row(ri));
    }
    if m.item(true, tx("Rinomina riga", "Rename Row"), "") {
        let name = pattern(app).map(|p| p.rows[ri].display_name()).unwrap_or_default();
        app.ss.rename = Some((ri, name));
    }
    m.sep();
    if m.item(true, tx("Elimina riga", "Delete Row"), "") {
        delete_row(app, ri);
    }
}

fn delete_row(app: &mut SonoraApp, ri: usize) {
    with_pat(app, |p| {
        if ri < p.rows.len() {
            p.rows.remove(ri);
        }
    });
    app.ss.sel_step = None;
    if let Some(p) = pattern(app) {
        app.ss.sel_row = app.ss.sel_row.min(p.rows.len().saturating_sub(1));
    }
}

fn cut_step(app: &mut SonoraApp) {
    copy_step(app);
    if let Some((r, s)) = app.ss.sel_step {
        with_pat(app, |p| p.clear_step(r, s));
    }
}

fn copy_step(app: &mut SonoraApp) {
    if let (Some((r, s)), Some(p)) = (app.ss.sel_step, pattern(app)) {
        app.ss.clip_step = p.rows.get(r).and_then(|x| x.steps.get(s)).cloned();
    }
}

fn paste_step(app: &mut SonoraApp) {
    if let (Some((r, s)), Some(src)) = (app.ss.sel_step, app.ss.clip_step.clone()) {
        with_pat(app, |p| p.paste_step(r, s, &src));
    }
}

// ------------------------------------------------------------------ menu locali (dump AX)

/// Modifica (locale_IT_stepsequencer_Modifica.json).
pub fn edit_mb(app: &mut SonoraApp, m: &mut Mb) {
    crate::menubar::undo_items_ex(app, m, true, true);
    m.sep();
    let pat = pattern(app);
    let step = app.ss.sel_step.is_some() && pat.is_some();
    if m.item(step, tx("Taglia", "Cut"), &sc(Key::X, true, false, false, false)) {
        cut_step(app);
    }
    if m.item(step, tx("Copia", "Copy"), &sc(Key::C, true, false, false, false)) {
        copy_step(app);
    }
    if m.item(step && app.ss.clip_step.is_some(), tx("Incolla", "Paste"), &sc(Key::V, true, false, false, false)) {
        paste_step(app);
    }
    if m.item(step, tx("Elimina", "Delete"), "") {
        if let Some((r, s)) = app.ss.sel_step {
            with_pat(app, |p| p.clear_step(r, s));
        }
    }
    if m.item(step, tx("Ripeti step", "Repeat Step"), &sc(Key::R, true, false, false, false)) {
        if let Some((r, s)) = app.ss.sel_step {
            with_pat(app, |p| p.repeat_step(r, s));
        }
    }
    m.sep();
    let has_row = pat.as_ref().is_some_and(|p| !p.rows.is_empty());
    let ri = pat.as_ref().map(|p| sel_row(app, p)).unwrap_or(0);
    let clip = app.ss.clip_row.clone();
    if m.item(has_row, tx("Copia riga", "Copy Row"), &sc(Key::C, false, false, false, true)) {
        app.ss.clip_row = pat.as_ref().and_then(|p| p.rows.get(ri).cloned());
    }
    if m.item(has_row && clip.is_some(), tx("Incolla riga", "Paste Row"), &sc(Key::V, false, false, false, true)) {
        with_pat(app, |p| p.paste_row(ri, clip.as_ref().unwrap()));
    }
    let cs = app.ss.clip_step.clone();
    if m.item(step && cs.is_some(), tx("Incolla step", "Paste Step"), &sc(Key::V, false, true, true, false)) {
        paste_step(app);
    }
    if m.item(has_row && clip.is_some(), tx("Incolla impostazioni riga", "Paste Row Settings"), &sc(Key::V, false, true, true, true)) {
        with_pat(app, |p| p.paste_row_settings(ri, clip.as_ref().unwrap()));
    }
    if m.item(clip.is_some() && pat.is_some(), tx("Incolla su nuova riga", "Paste to New Row"), &sc(Key::V, false, true, false, true)) {
        with_pat(app, |p| p.rows.insert((ri + 1).min(p.rows.len()), clip.clone().unwrap()));
    }
    // Logic 13 (locale_IT_stepsequencer_Modifica): la voce non mostra più ⌘D, che resta a «Duplica
    // riga con assegnazione successiva» (key_commands_IT.txt).
    if m.item(has_row, tx("Duplica riga", "Duplicate Row"), "") {
        with_pat(app, |p| p.duplicate_row(ri));
    }
    // Logic 13: ⌘⌫ non è mostrato nel menu ma resta fra i comandi da tastiera (key_commands_IT.txt).
    if m.item_hidden_sc(has_row, tx("Elimina riga", "Delete Row"), &sc(Key::Backspace, true, false, false, false)) {
        delete_row(app, ri);
    }
    let unused = pat.as_ref().is_some_and(|p| p.rows.iter().any(|r| !r.is_used()));
    if m.item(unused, tx("Elimina righe non usate", "Delete Unused Rows"), "") {
        with_pat(app, |p| p.delete_unused_rows());
        app.ss.sel_row = 0;
        app.ss.sel_step = None;
    }
}

/// Funzioni (locale_IT_stepsequencer_Funzioni.json).
pub fn functions_mb(app: &mut SonoraApp, m: &mut Mb) {
    let pat = pattern(app);
    let o = app.ss.live_opts;
    let mut toggle: Option<usize> = None;
    m.sub(true, tx("Opzioni registrazione dal vivo", "Live Record Options"), |m| {
        for (k, l) in [tx("Velocity", "Velocity"), "Note Length", tx("Quantizza", "Quantize"), "MPE"].iter().enumerate() {
            if m.check(true, o[k], l, "") {
                toggle = Some(k);
            }
        }
    });
    if let Some(k) = toggle {
        app.ss.live_opts[k] = !app.ss.live_opts[k];
    }
    m.sep();
    let tr = pat.as_ref().is_some_and(|p| p.can_transpose());
    for (label, d, key, shift) in [
        (tx("Trasponi di +1 semitono", "Transpose +1 Semitone"), 1, Key::ArrowUp, false),
        (tx("Trasponi di -1 semitono", "Transpose −1 Semitone"), -1, Key::ArrowDown, false),
        (tx("Trasponi di +1 ottava", "Transpose +1 Octave"), 12, Key::ArrowUp, true),
        (tx("Trasponi di -1 ottava", "Transpose −1 Octave"), -12, Key::ArrowDown, true),
    ] {
        if m.item(tr, label, &sc(key, false, shift, true, false)) {
            with_pat(app, |p| p.transpose(d));
        }
    }
    if m.item(tr, tx("Trasponi nella tonalità del progetto", "Transpose to Project Key"), "") {
        let key = app.project.key_at(0);
        with_pat(app, |p| {
            let d = ((key.root as i32 - p.scale_root as i32 + 18).rem_euclid(12)) - 6;
            p.transpose(d);
            p.scale_root = key.root % 12;
        });
    }
    m.sep();
    let step = app.ss.sel_step;
    // Logic 13 (locale_IT_stepsequencer_Funzioni_aperto): ⌃⌫, ⌃⌘⌫ e ⌃⇧⌘⌫ non sono più mostrati
    // ma restano fra i comandi da tastiera (key_commands_IT.txt).
    if m.item_hidden_sc(step.is_some(), tx("Cancella step", "Clear Step"), &sc(Key::Backspace, false, false, false, true)) {
        if let Some((r, s)) = step {
            with_pat(app, |p| p.clear_step(r, s));
        }
    }
    let has_row = pat.as_ref().is_some_and(|p| !p.rows.is_empty());
    let ri = pat.as_ref().map(|p| sel_row(app, p)).unwrap_or(0);
    if m.item_hidden_sc(has_row, tx("Cancella riga", "Clear Row"), &sc(Key::Backspace, true, false, false, true)) {
        with_pat(app, |p| p.clear_row(ri));
    }
    if m.item_hidden_sc(pat.is_some(), tx("Cancella motivo", "Clear Pattern"), &sc(Key::Backspace, true, true, false, true)) {
        with_pat(app, |p| p.clear_pattern());
    }
    m.sep();
    let mode = pat.as_ref().map(|p| p.mode()).unwrap_or(em::ONOFF);
    let mono = app.ss.mono;
    if m.item(has_row, tx("Rendi casuale modalità di modifica attuale per le righe selezionate…", "Randomize Current Edit Mode for Selected Rows…"), "") {
        randomize_selected_rows(app);
        let _ = (ri, mode, mono);
    }
    if m.item(pat.is_some(), tx("Rendi casuale modalità di modifica attuale del motivo…", "Randomize Current Edit Mode for Pattern…"), "") {
        with_pat(app, |p| randomize(p, None, mode, mono));
    }
    m.sep();
    let tid = app.selected_region.map(|(t, _)| t).unwrap_or(0);
    if m.item(pat.is_some(), tx("Archivia come modello di motivo di default", "Store as Default Pattern Template"), &sc(Key::D, true, false, true, true)) {
        if let Some(mut p) = pat.clone() {
            p.clear_pattern();
            app.ss.templates.insert(tid, p);
        }
    }
    if m.item(app.ss.templates.contains_key(&tid), tx("Ripristina modello motivo di default", "Revert to Default Pattern Template"), &sc(Key::D, false, true, true, true)) {
        app.ss.templates.remove(&tid);
    }
}

/// Vista (locale_IT_stepsequencer_Vista.json).
pub fn view_mb(app: &mut SonoraApp, m: &mut Mb) {
    let pat = pattern(app).unwrap_or_default();
    if m.check(true, app.ss.zoom_focus, tx("Zoom riga in evidenza", "Zoom Focused Row"), &sc(Key::Z, false, false, false, true)) {
        app.ss.zoom_focus = !app.ss.zoom_focus;
    }
    m.sep();
    if m.check(true, app.seq_browser, tx("Browser motivi", "Pattern Browser"), &sc(Key::B, false, true, true, false)) {
        app.seq_browser = !app.seq_browser;
    }
    let ins = if app.ss.inspector { tx("Nascondi inspector locale", "Hide Local Inspector") } else { tx("Mostra inspector locale", "Show Local Inspector") };
    if m.item(true, ins, &sc(Key::I, false, true, true, false)) {
        app.ss.inspector = !app.ss.inspector;
    }
    let mut sv: Option<u8> = None;
    m.sub(true, tx("Mostra valori modalità di modifica", "Display Edit Mode Values"), |m| {
        for (k, l) in [tx("Solo durante la modifica di valori", "Only When Editing Values"), tx("Sempre per le righe selezionate", "Always for Selected Row"), tx("Sempre per tutte le righe", "Always for All Rows")].iter().enumerate() {
            if m.check(true, pat.show_values == k as u8, l, "") {
                sv = Some(k as u8);
            }
        }
    });
    m.sep();
    let col_label = if app.ss.colors { tx("Nascondi Colori righe", "Hide Row Colors") } else { tx("Mostra Colori righe", "Show Row Colors") };
    // Logic 13: senza ⌥C (nei comandi da tastiera della 13 ⌥C è «Mostra/nascondi colori», globale).
    if m.item(true, col_label, "") {
        app.ss.colors = !app.ss.colors;
    }
    let custom = pat.rows.iter().any(|r| r.color.is_some());
    let mut reset_colors = false;
    if m.item(custom, tx("Ripristina colori riga di default", "Reset Row Colors to Default"), "") {
        reset_colors = true;
    }
    let mut by_region: Option<bool> = None;
    m.sub(true, tx("Imposta colore dello step", "Set Step Color"), |m| {
        if m.check(true, pat.step_color_region, tx("Per regione", "By Region"), "") {
            by_region = Some(true);
        }
        if m.check(true, !pat.step_color_region, tx("Per riga", "By Row"), "") {
            by_region = Some(false);
        }
    });
    m.sep();
    let mut sort: Option<(Option<u8>, Option<bool>)> = None;
    m.sub(true, tx("Ordina righe", "Sort Rows"), |m| {
        // «Per tipo e sottotraccia» + nome dello strumento (in Logic quello della batteria).
        let labels = [
            tx("Per tipo", "By Type").to_string(),
            tx("Per tipo e nota", "By Type and Note").to_string(),
            tx("Per tipo e nome", "By Type and Name").to_string(),
            engine::tf!("Per tipo e sottotraccia “{}”", "By Type and “{}” Subtrack", tx("Batteria elettronica", "Electronic Drums")),
            // Logic 13: voce nuova.
            tx("Per tipo e componente di percussioni GM", "By Type and GM Drum Component").to_string(),
        ];
        for (k, l) in labels.iter().enumerate() {
            if m.check(true, pat.sort == k as u8, l, "") {
                sort = Some((Some(k as u8), None));
            }
        }
        m.sep();
        if m.check(true, !pat.sort_desc, tx("Crescente", "Ascending"), "") {
            sort = Some((None, Some(false)));
        }
        if m.check(true, pat.sort_desc, tx("Decrescente", "Descending"), "") {
            sort = Some((None, Some(true)));
        }
    });
    if let Some(v) = sv {
        with_pat(app, |p| p.show_values = v);
    }
    if reset_colors {
        with_pat(app, |p| p.rows.iter_mut().for_each(|r| r.color = None));
    }
    if let Some(b) = by_region {
        with_pat(app, |p| p.step_color_region = b);
    }
    if let Some((k, d)) = sort {
        with_pat(app, |p| {
            if let Some(k) = k {
                p.sort = k;
            }
            if let Some(d) = d {
                p.sort_desc = d;
            }
            p.sort_rows();
        });
    }
}

// ------------------------------------------------------------------ dialoghi e pannelli

/// Dialogo Rendi casuale (clic destro sul dado): Probabilità per Attivo/Non attivo, Legatura e
/// Salta; Modo Scarto/Intervallo per le altre modalità. Si chiude cliccando fuori.
fn randomize_dialog(app: &mut SonoraApp, ui: &mut Ui, row: Option<usize>, mode: u8, at: Pos2) {
    let Some(pat) = pattern(app) else { return };
    let mut s = pat.randomize_settings(mode);
    let auto = row.and_then(|r| pat.rows.get(r)).is_some_and(|r| r.auto.is_some());
    let (lo0, hi0) = StepPattern::mode_range(mode, auto);
    if s.lo == i32::MIN {
        s.lo = lo0;
    }
    if s.hi == i32::MAX {
        s.hi = hi0;
    }
    let before = s;
    let resp = egui::Area::new(Id::unique("ss_rnd_dlg")).fixed_pos(at + vec2(0.0, 4.0)).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.label(egui::RichText::new(mode_name(mode)).strong());
            if em::is_toggle(mode) {
                ui.horizontal(|ui| {
                    ui.label(tx("Probabilità", "Probability"));
                    ui.add(egui::DragValue::new(&mut s.probability).range(0..=100).suffix(" %"));
                });
            } else {
                ui.horizontal(|ui| {
                    ui.label(tx("Modo", "Mode"));
                    egui::ComboBox::from_id_salt("ss_rnd_mode").selected_text(if s.range_mode { tx("Intervallo", "Range") } else { tx("Scarto", "Offset") }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.range_mode, false, tx("Scarto", "Offset"));
                        ui.selectable_value(&mut s.range_mode, true, tx("Intervallo", "Range"));
                    });
                });
                if s.range_mode {
                    ui.horizontal(|ui| {
                        ui.label(tx("Intervallo", "Range"));
                        ui.add(egui::DragValue::new(&mut s.lo).range(lo0..=hi0));
                        ui.add(egui::DragValue::new(&mut s.hi).range(lo0..=hi0));
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(tx("Scarto", "Offset"));
                        ui.add(egui::DragValue::new(&mut s.offset).range(0..=100).suffix(" %"));
                    });
                }
            }
        });
    });
    if s != before {
        with_pat(app, |p| p.set_randomize_settings(mode, s));
    }
    let clicked_out = ui.input(|i| i.pointer.any_pressed()) && !resp.response.rect.contains(ui.input(|i| i.pointer.interact_pos().unwrap_or_default()));
    if clicked_out && !ui.input(|i| i.pointer.secondary_pressed()) {
        app.ss.rnd = None;
    }
}

fn colors_window(app: &mut SonoraApp, ui: &mut Ui) {
    let mut open = true;
    let mut pick: Option<[u8; 3]> = None;
    egui::Window::new(tx("Colori", "Colors")).open(&mut open).resizable(false).collapsible(false).show(ui.ctx(), |ui| {
        egui::Grid::new("ss_pal").spacing([3.0, 3.0]).show(ui, |ui| {
            for (k, c) in PALETTE.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
                ui.painter().rect_filled(r, 3.0, Color32::from_rgb(c[0], c[1], c[2]));
                if resp.clicked() {
                    pick = Some(*c);
                }
                if k % 8 == 7 {
                    ui.end_row();
                }
            }
        });
    });
    if let Some(c) = pick {
        let ri = app.ss.sel_row;
        with_pat(app, |p| {
            if let Some(r) = p.rows.get_mut(ri) {
                r.color = Some(c);
            }
        });
    }
    app.ss.colors = open;
}

fn rename_window(app: &mut SonoraApp, ui: &mut Ui) {
    let Some((ri, mut name)) = app.ss.rename.clone() else { return };
    let mut done = false;
    egui::Window::new(tx("Rinomina riga", "Rename Row")).collapsible(false).resizable(false).show(ui.ctx(), |ui| {
        let r = ui.text_edit_singleline(&mut name);
        r.request_focus();
        if r.lost_focus() || ui.input(|i| i.key_pressed(Key::Enter)) {
            done = true;
        }
    });
    if done {
        with_pat(app, |p| {
            if let Some(r) = p.rows.get_mut(ri) {
                r.label = if name.trim() == r.name { String::new() } else { name.trim().to_string() };
            }
        });
        app.ss.rename = None;
    } else {
        app.ss.rename = Some((ri, name));
    }
}

/// Inspector dello step sequencer (Motivo · Riga · Step, manuale pp. 723–729). Etichette italiane e
/// impaginazione: ipotesi (non c'è un PNG dell'inspector).
fn inspector(app: &mut SonoraApp, ui: &mut Ui, r: Rect, pat: &StepPattern) {
    ui.painter().rect_filled(r, 0.0, Color32::from_rgb(0x2e, 0x2e, 0x2e));
    ui.painter().line_segment([pos2(r.right() - 0.5, r.top()), pos2(r.right() - 0.5, r.bottom())], Stroke::new(1.0, Color32::from_gray(0x1a)));
    let mut cu = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(8.0)));
    let ui = &mut cu;
    ui.horizontal(|ui| {
        for (k, l) in [tx("Motivo", "Pattern"), tx("Riga", "Row"), tx("Step", "Step")].iter().enumerate() {
            if ui.selectable_label(app.ss.insp_tab == k as u8, *l).clicked() {
                app.ss.insp_tab = k as u8;
            }
        }
    });
    ui.separator();
    let mut p = pat.clone();
    egui::ScrollArea::vertical().id_salt("ss_insp_scroll").show(ui, |ui| {
        egui::Grid::new("ss_insp").num_columns(2).spacing([6.0, 5.0]).show(ui, |ui| match app.ss.insp_tab {
            0 => {
                ui.label(tx("Lunghezza motivo", "Pattern Length"));
                let mut n = p.step_count;
                ui.add(egui::DragValue::new(&mut n).range(1..=64));
                if n != p.step_count {
                    p.set_length(n);
                }
                ui.end_row();
                let (mut ls, mut le) = p.rows.first().map(|r| r.loop_range(p.step_count)).map(|(a, b)| (a as u8 + 1, b as u8)).unwrap_or((1, p.step_count));
                let (a, b) = (ls, le);
                ui.label(tx("Inizio loop", "Loop Start"));
                ui.add(egui::DragValue::new(&mut ls).range(1..=p.step_count));
                ui.end_row();
                ui.label(tx("Fine loop", "Loop End"));
                ui.add(egui::DragValue::new(&mut le).range(1..=p.step_count));
                ui.end_row();
                if (ls, le) != (a, b) {
                    p.set_pattern_loop(ls - 1, le.max(ls));
                }
                ui.label(tx("Frequenza step", "Step Rate"));
                rate_combo(ui, "ss_i_prate", &mut p.step_rate);
                ui.end_row();
                ui.label(tx("Modalità riproduzione", "Playback Mode"));
                dir_buttons(ui, &mut p.play_mode);
                ui.end_row();
                ui.label(tx("Legato", "Legato"));
                ui.checkbox(&mut p.legato, "");
                ui.end_row();
                ui.label(tx("Swing", "Swing"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut p.swing).range(0..=100).suffix(" %"));
                    ui.selectable_value(&mut p.swing16, false, "8");
                    ui.selectable_value(&mut p.swing16, true, "16");
                });
                ui.end_row();
                ui.label(tx("Tonalità motivo", "Pattern Key"));
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("ss_i_key").selected_text(crate::stepeditor::ROOTS[p.scale_root as usize % 12]).show_ui(ui, |ui| {
                        for (k, l) in crate::stepeditor::ROOTS.iter().enumerate() {
                            if ui.selectable_label(p.scale_root == k as u8, *l).clicked() {
                                let d = ((k as i32 - p.scale_root as i32 + 18).rem_euclid(12)) - 6;
                                if !p.no_transpose {
                                    p.transpose(d);
                                }
                                p.scale_root = k as u8;
                            }
                        }
                        ui.separator();
                        ui.checkbox(&mut p.no_transpose, tx("Nessuna trasposizione", "No Transpose"));
                    });
                });
                ui.end_row();
                ui.label(tx("Canale MIDI", "MIDI Channel"));
                let mut ch = p.channel;
                ui.add(egui::DragValue::new(&mut ch).range(0..=16).custom_formatter(|v, _| if v == 0.0 { tx("Traccia", "Track").into() } else { format!("{v}") }));
                if ch != p.channel {
                    p.channel = ch;
                    p.rows.iter_mut().for_each(|r| r.channel = ch);
                }
                ui.end_row();
                ui.label(tx("Modalità automazione", "Automation Mode"));
                let mut slide = p.rows.iter().filter(|r| r.auto.is_some()).any(|r| r.auto_slide);
                let was = slide;
                egui::ComboBox::from_id_salt("ss_i_pam").selected_text(if slide { "Slide" } else { "Latch" }).show_ui(ui, |ui| {
                    ui.selectable_value(&mut slide, false, "Latch");
                    ui.selectable_value(&mut slide, true, "Slide");
                });
                if slide != was {
                    p.rows.iter_mut().for_each(|r| r.auto_slide = slide);
                }
                ui.end_row();
            }
            1 => {
                let ri = app.ss.sel_row.min(p.rows.len().saturating_sub(1));
                if let Some(row) = p.rows.get_mut(ri) {
                    ui.label(tx("Assegnazione riga", "Row Assignment"));
                    ui.label(row.name.clone());
                    ui.end_row();
                    ui.label(tx("Nome riga", "Row Name"));
                    ui.text_edit_singleline(&mut row.label);
                    ui.end_row();
                    let n = row.len(pat.step_count) as u8;
                    let (a, b) = row.loop_range(pat.step_count);
                    let (mut ls, mut le) = (a as u8 + 1, b as u8);
                    ui.label(tx("Inizio loop", "Loop Start"));
                    ui.add(egui::DragValue::new(&mut ls).range(1..=n));
                    ui.end_row();
                    ui.label(tx("Fine loop", "Loop End"));
                    ui.add(egui::DragValue::new(&mut le).range(1..=n));
                    ui.end_row();
                    if (ls, le) != (a as u8 + 1, b as u8) {
                        row.loop_start = ls - 1;
                        row.loop_end = le.max(ls);
                    }
                    ui.label(tx("Frequenza step", "Step Rate"));
                    let mut rate = row.rate.unwrap_or(pat.step_rate);
                    let r0 = rate;
                    rate_combo(ui, "ss_i_rrate", &mut rate);
                    if rate != r0 {
                        row.rate = Some(rate);
                    }
                    ui.end_row();
                    ui.label(tx("Modalità riproduzione", "Playback Mode"));
                    let mut d = row.dir.unwrap_or(pat.play_mode);
                    let d0 = d;
                    dir_buttons(ui, &mut d);
                    if d != d0 {
                        row.dir = Some(d);
                    }
                    ui.end_row();
                    ui.label(tx("Canale MIDI", "MIDI Channel"));
                    ui.add(egui::DragValue::new(&mut row.channel).range(0..=16));
                    ui.end_row();
                    if row.auto.is_some() {
                        ui.label(tx("Modalità automazione", "Automation Mode"));
                        egui::ComboBox::from_id_salt("ss_i_ram").selected_text(if row.auto_slide { "Slide" } else { "Latch" }).show_ui(ui, |ui| {
                            ui.selectable_value(&mut row.auto_slide, false, "Latch");
                            ui.selectable_value(&mut row.auto_slide, true, "Slide");
                        });
                        ui.end_row();
                    }
                }
            }
            _ => {
                let Some((ri, s)) = app.ss.sel_step else {
                    ui.label(tx("Maiusc-clic su uno step", "Shift-click a step"));
                    ui.end_row();
                    return;
                };
                let base = p.rows.get(ri).map(StepPattern::base_octave).unwrap_or(3);
                let auto = p.rows.get(ri).is_some_and(|r| r.auto.is_some());
                let prate = p.rows.get(ri).and_then(|r| r.rate).unwrap_or(p.step_rate);
                let Some(st) = p.rows.get_mut(ri).and_then(|r| r.steps.get_mut(s)) else { return };
                ui.label(tx("Attivo/Non attivo", "On/Off"));
                ui.checkbox(&mut st.on, "");
                ui.end_row();
                ui.label(tx("Probabilità", "Chance"));
                let c0 = st.chance;
                ui.add(egui::DragValue::new(&mut st.chance).range(1..=100).suffix(" %"));
                if st.chance != c0 {
                    st.chance_seed = rand::random::<u32>().max(1);
                }
                ui.end_row();
                ui.label(tx("Condizione", "Condition"));
                let conds = [tx("Sempre", "Always"), tx("Ricorrenza", "Recurrence"), tx("Primo loop", "First Loop"), tx("Ultimo loop", "Last Loop")];
                egui::ComboBox::from_id_salt("ss_i_cond").selected_text(conds[st.condition.min(3) as usize]).show_ui(ui, |ui| {
                    for (k, l) in conds.iter().enumerate() {
                        ui.selectable_value(&mut st.condition, k as u8, *l);
                    }
                });
                ui.end_row();
                ui.add_enabled(st.condition == 1, egui::Label::new(tx("Iterazione ricorrenza", "Recurrence Iteration")));
                ui.add_enabled(st.condition == 1, egui::DragValue::new(&mut st.rec_iter).range(1..=st.rec_cycles.max(1)));
                ui.end_row();
                ui.add_enabled(st.condition == 1, egui::Label::new(tx("Cicli ricorrenza", "Recurrence Cycles")));
                ui.add_enabled(st.condition == 1, egui::DragValue::new(&mut st.rec_cycles).range(1..=16));
                ui.end_row();
                ui.label(tx("Frequenza step", "Step Rate"));
                let mut rate = st.rate.unwrap_or(prate);
                let r0 = rate;
                rate_combo(ui, "ss_i_srate", &mut rate);
                if rate != r0 {
                    st.rate = Some(rate);
                }
                ui.end_row();
                ui.label(tx("Salta", "Skip"));
                ui.checkbox(&mut st.skip, "");
                ui.end_row();
                if !auto {
                    ui.label(tx("Nota", "Note"));
                    ui.add(egui::DragValue::new(&mut st.transpose).range(-12..=12));
                    ui.end_row();
                    ui.label(tx("Ottava", "Octave"));
                    let mut o = base + st.octave as i32;
                    ui.add(egui::DragValue::new(&mut o).range(-2..=8));
                    st.octave = (o - base) as i8;
                    ui.end_row();
                }
                ui.label(if auto { tx("Valore", "Value") } else { tx("Velocity", "Velocity") });
                ui.add(egui::DragValue::new(&mut st.velocity).range(if auto { 0..=127 } else { 1..=127 }));
                ui.end_row();
                if !auto {
                    ui.label(tx("Gate", "Gate"));
                    ui.add(egui::DragValue::new(&mut st.gate_pct).range(1..=100).suffix(" %"));
                    ui.end_row();
                }
                ui.label(tx("Legatura di valore", "Tie"));
                ui.checkbox(&mut st.tie, "");
                ui.end_row();
                ui.label(tx("Scarto", "Offset"));
                ui.add(egui::DragValue::new(&mut st.offset).range(-50..=50).suffix(" %"));
                ui.end_row();
                if !auto {
                    ui.label(tx("Canale MIDI", "MIDI Channel"));
                    ui.add(egui::DragValue::new(&mut st.channel).range(0..=16));
                    ui.end_row();
                    ui.label(tx("Articolazione", "Articulation"));
                    ui.add(egui::DragValue::new(&mut st.articulation).range(0..=255));
                    ui.end_row();
                    ui.label(tx("Ripetizione", "Repeat"));
                    let mut r = st.note_repeat.max(1);
                    ui.add(egui::DragValue::new(&mut r).range(1..=16));
                    st.note_repeat = if r <= 1 && st.note_repeat == 0 { 0 } else { r };
                    ui.end_row();
                    ui.label(tx("Rampa velocity", "Velocity Ramp"));
                    ui.add(egui::DragValue::new(&mut st.vel_ramp).range(-100..=100).suffix(" %"));
                    ui.end_row();
                    ui.label(tx("Curva velocity", "Velocity Curve"));
                    ui.add(egui::DragValue::new(&mut st.vel_curve).range(-100..=100).suffix(" %"));
                    ui.end_row();
                    ui.label(tx("Distribuzione", "Distribution"));
                    ui.add(egui::DragValue::new(&mut st.distribution).range(-100..=100).suffix(" %"));
                    ui.end_row();
                }
            }
        });
    });
    if p != *pat {
        with_pat(app, |x| *x = p);
    }
}

fn rate_combo(ui: &mut Ui, id: &str, r: &mut StepRate) {
    egui::ComboBox::from_id_salt(id).selected_text(r.label()).show_ui(ui, |ui| {
        for (i, x) in StepRate::ALL.iter().enumerate() {
            if StepRate::SEPS.contains(&i) {
                ui.separator();
            }
            ui.selectable_value(r, *x, x.label());
        }
    });
}

/// Sette pulsanti della modalità di riproduzione (da sinistra: Avanti … Casuale).
fn dir_buttons(ui: &mut Ui, d: &mut StepPlayMode) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        for m in StepPlayMode::ALL {
            let (r, resp) = ui.allocate_exact_size(vec2(22.0, 18.0), Sense::click());
            let on = *d == *m;
            ui.painter().rect_filled(r, 3.0, if on { crate::editorparity::chrome::SEG_ON } else { Color32::from_gray(0x4e) });
            dir_icon(ui.painter(), r.center(), *m, Color32::WHITE);
            if resp.on_hover_text(dir_name(*m)).clicked() {
                *d = *m;
            }
        }
    });
}

/// Motivi predefiniti del Browser motivi (nomi inventati per Sonora): (categoria, nome, righe).
pub fn builtin_patterns() -> Vec<(&'static str, &'static str, Vec<(u8, &'static str)>)> {
    vec![
        (tx("Batteria", "Drums"), tx("Rock essenziale", "Basic Rock"), vec![(36, "x...x...x...x..."), (38, "....x.......x..."), (42, "x.x.x.x.x.x.x.x.")]),
        (tx("Batteria", "Drums"), tx("Cassa in quattro", "Four to the Floor"), vec![(36, "x...x...x...x..."), (39, "....x.......x..."), (46, "..x...x...x...x.")]),
        (tx("Batteria", "Drums"), tx("Spezzato", "Broken Beat"), vec![(36, "x.....x...x....."), (38, "....x.......x..x"), (42, "xxxxxxxxxxxxxxxx")]),
        (tx("Batteria", "Drums"), tx("Mezzo tempo", "Half Time"), vec![(36, "x.......x.x....."), (38, "........x......."), (42, "x.x.x.x.x.x.x.x.")]),
        (tx("Basso", "Bass"), tx("Basso in ottave", "Octave Bass"), vec![(36, "x.x.x.x.x.x.x.x."), (48, ".x.x.x.x.x.x.x.x")]),
        (tx("Tastiere", "Keys"), tx("Arpeggio in salita", "Rising Arpeggio"), vec![(60, "x...x...x...x..."), (64, ".x...x...x...x.."), (67, "..x...x...x...x."), (72, "...x...x...x...x")]),
    ]
}

fn pattern_from(rows: &[(u8, &str)]) -> StepPattern {
    let mut pat = StepPattern::default();
    for (pitch, steps) in rows {
        let mut r = StepRow::new(*pitch, engine::stepseq::note_name(*pitch), 16);
        for (k, c) in steps.chars().enumerate().take(16) {
            r.steps[k].on = c == 'x';
        }
        pat.rows.push(r);
    }
    pat
}

/// Applica un motivo del browser: sulle righe del kit accende gli step della riga con la stessa nota.
pub fn apply_browser_pattern(cur: &StepPattern, src: &StepPattern, template: bool) -> StepPattern {
    let mut out = if cur.rows.iter().any(|r| r.kit > 0) {
        let mut p = cur.clone();
        p.clear_pattern();
        for r in &src.rows {
            if let Some(k) = p.row_for_pitch(r.pitch) {
                p.rows[k].steps = r.steps.clone();
            }
        }
        p
    } else {
        src.clone()
    };
    if template {
        out.rows.iter_mut().flat_map(|r| r.steps.iter_mut()).for_each(|s| s.on = false);
    }
    out
}

/// Browser motivi (⌥⇧B): Motivi/Modelli, predefiniti e utente, ricerca, menu Azione.
fn browser(app: &mut SonoraApp, ui: &mut Ui, r: Rect) {
    ui.painter().rect_filled(r, 0.0, Color32::from_rgb(0x2a, 0x2a, 0x2a));
    ui.painter().line_segment([pos2(r.right() - 0.5, r.top()), pos2(r.right() - 0.5, r.bottom())], Stroke::new(1.0, Color32::from_gray(0x1a)));
    let mut cu = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(8.0)));
    let ui = &mut cu;
    ui.horizontal(|ui| {
        if ui.selectable_label(!app.ss.browser_user, tx("Predefiniti", "Built-in")).clicked() {
            app.ss.browser_user = false;
        }
        if ui.selectable_label(app.ss.browser_user, tx("Utente", "User")).clicked() {
            app.ss.browser_user = true;
        }
        ui.separator();
        if ui.selectable_label(!app.ss.browser_tpl, tx("Motivo", "Pattern")).clicked() {
            app.ss.browser_tpl = false;
        }
        if ui.selectable_label(app.ss.browser_tpl, tx("Modello", "Template")).clicked() {
            app.ss.browser_tpl = true;
        }
    });
    ui.add(egui::TextEdit::singleline(&mut app.ss.search).hint_text(tx("Cerca", "Search")));
    let q = app.ss.search.to_lowercase();
    let mut load: Option<(StepPattern, bool)> = None;
    egui::ScrollArea::vertical().id_salt("ss_browser_list").max_height(r.height() - 90.0).show(ui, |ui| {
        if !app.ss.browser_user {
            let mut cat = "";
            for (c, name, rows) in builtin_patterns() {
                if !q.is_empty() && !name.to_lowercase().contains(&q) {
                    continue;
                }
                if c != cat {
                    ui.label(egui::RichText::new(c).color(Color32::from_gray(0x9c)).size(11.0));
                    cat = c;
                }
                if ui.selectable_label(false, name).clicked() {
                    load = Some((pattern_from(&rows), app.ss.browser_tpl));
                }
            }
        } else {
            for f in app.ss.folders.clone() {
                ui.label(egui::RichText::new(format!("▸ {f}")).color(Color32::from_gray(0xb0)));
            }
            for (name, template, p) in app.project.saved_patterns.clone() {
                if template != app.ss.browser_tpl || (!q.is_empty() && !name.to_lowercase().contains(&q)) {
                    continue;
                }
                if ui.selectable_label(false, &name).clicked() {
                    load = Some((p, template));
                }
            }
        }
    });
    // Menu Azione.
    let resp = ui.button(tx("Azione ▾", "Action ▾"));
    egui::Popup::menu(&resp).show(|ui| {
        let mut m = Mb::ui(ui);
        let pat = pattern(app);
        if m.item(pat.is_some(), tx("Salva motivo", "Save Pattern"), &sc(Key::P, true, true, false, false)) {
            save_pattern_as(app, false);
        }
        if m.item(pat.is_some(), tx("Salva modello", "Save Template"), &sc(Key::T, true, true, false, false)) {
            save_pattern_as(app, true);
        }
        m.sep();
        if m.item(app.ss.browser_user, tx("Nuova cartella", "New Folder"), "") {
            app.ss.folders.push(tx("cartella senza titolo", "untitled folder").to_string());
        }
        if m.item(app.ss.browser_user && !app.ss.folders.is_empty(), tx("Elimina cartella", "Delete Folder"), "") {
            app.ss.folders.pop();
        }
        m.sep();
        if m.item(pat.is_some(), tx("Usa tonalità del progetto", "Use Project Key"), "") {
            let key = app.project.key_at(0);
            with_pat(app, |p| {
                let d = ((key.root as i32 - p.scale_root as i32 + 18).rem_euclid(12)) - 6;
                p.transpose(d);
                p.scale_root = key.root % 12;
            });
        }
    });
    if let Some((src, tpl)) = load {
        if let Some(cur) = pattern(app) {
            let new = apply_browser_pattern(&cur, &src, tpl);
            with_pat(app, |p| *p = new);
        }
    }
}

pub fn save_pattern_as(app: &mut SonoraApp, template: bool) {
    let Some(mut p) = pattern(app) else { return };
    if template {
        p.rows.iter_mut().flat_map(|r| r.steps.iter_mut()).for_each(|s| s.on = false);
    }
    let n = app.project.saved_patterns.iter().filter(|x| x.1 == template).count() + 1;
    let name = if template { engine::tf!("Modello {}", "Template {}", n) } else { engine::tf!("Motivo {}", "Pattern {}", n) };
    app.project.saved_patterns.push((name, template, p));
}

// ------------------------------------------------------------------ anteprima, MIDI, tasti

/// Anteprima (⌥Spazio): suona la regione motivo in ciclo a progetto fermo; di nuovo = stop.
pub fn toggle_preview(app: &mut SonoraApp) {
    if let Some((on, a, b)) = app.ss.preview.take() {
        if app.playing() {
            app.toggle_play();
        }
        app.project.loop_enabled = on;
        app.project.loop_start = a;
        app.project.loop_end = b;
        return;
    }
    let Some(r) = app.selected_region_ref().cloned() else { return };
    if app.playing() {
        return;
    }
    app.ss.preview = Some((app.project.loop_enabled, app.project.loop_start, app.project.loop_end));
    app.project.loop_enabled = true;
    app.project.loop_start = r.start;
    app.project.loop_end = r.start + r.length;
    app.seek(r.start);
    app.toggle_play();
}

fn preview_tick(app: &mut SonoraApp) {
    if app.ss.preview.is_some() && !app.playing() {
        if let Some((on, a, b)) = app.ss.preview.take() {
            app.project.loop_enabled = on;
            app.project.loop_start = a;
            app.project.loop_end = b;
        }
    }
}

/// Messaggi MIDI in arrivo per Apprendi, registrazione a step (MIDI In) e dal vivo.
pub fn poll_midi(app: &mut SonoraApp) {
    let listen = app.ss.learn > 0 || app.ss.midi_in || app.ss.live_rec;
    app.midi.ss_listen.store(listen, std::sync::atomic::Ordering::Relaxed);
    let msgs: Vec<(u8, u8, u8)> = app.midi.ss_tap.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default();
    if !listen {
        return;
    }
    for (status, d1, d2) in msgs {
        let on = status & 0xF0 == 0x90 && d2 > 0;
        let off = status & 0xF0 == 0x80 || (status & 0xF0 == 0x90 && d2 == 0);
        if on {
            midi_note_on(app, d1, d2);
        } else if off {
            midi_note_off(app, d1);
        }
    }
}

fn pitch_name(app: &SonoraApp, pitch: u8) -> (String, u8) {
    if let Some(p) = pattern(app) {
        if p.rows.iter().any(|r| r.kit > 0) {
            if let Some((n, _, k)) = engine::stepseq::KIT_ROWS.iter().find(|x| x.1 == pitch) {
                return (n.to_string(), *k);
            }
        }
    }
    (engine::stepseq::note_name(pitch), 0)
}

pub fn midi_note_on(app: &mut SonoraApp, pitch: u8, vel: u8) {
    let (name, kit) = pitch_name(app, pitch);
    match app.ss.learn {
        1 => {
            let mut idx = 0;
            with_pat(app, |p| {
                idx = p.learn_add(pitch, name.clone());
                p.rows[idx].kit = p.rows[idx].kit.max(kit);
            });
            app.ss.sel_row = idx;
            return;
        }
        2 => {
            let r = app.ss.sel_row;
            with_pat(app, |p| {
                if p.learn_assign(r, pitch, name.clone()) {
                    p.rows[r].kit = kit;
                }
            });
            return;
        }
        _ => {}
    }
    if app.ss.live_rec && app.playing() {
        let Some(reg) = app.selected_region_ref().cloned() else { return };
        let rel = (app.position() - reg.start as f64).max(0.0) as u64;
        app.ss.live_held.push((pitch, rel, vel));
        if !app.ss.live_opts[1] {
            let (v, q, mono) = (app.ss.live_opts[0].then_some(vel), app.ss.live_opts[2], app.ss.mono);
            with_pat(app, |p| {
                let r = p.learn_add(pitch, name.clone());
                p.rows[r].kit = p.rows[r].kit.max(kit);
                p.live_record(r, rel, v, q, None, mono);
            });
        }
        return;
    }
    if app.ss.midi_in {
        // Registrazione a step: lo step selezionato si accende nella riga della nota (creata se manca).
        let col = app.ss.sel_step.map(|x| x.1).unwrap_or(0);
        let mono = app.ss.mono;
        let mut row = 0;
        with_pat(app, |p| {
            row = p.learn_add(pitch, name.clone());
            p.rows[row].kit = p.rows[row].kit.max(kit);
            p.set_on(row, col, true, mono);
            p.rows[row].steps[col].velocity = vel.max(1);
        });
        app.ss.sel_row = row;
        app.ss.sel_step = Some((row, col));
        app.ss.held.push(pitch);
    }
}

pub fn midi_note_off(app: &mut SonoraApp, pitch: u8) {
    if let Some(k) = app.ss.live_held.iter().position(|x| x.0 == pitch) {
        let (_, start, vel) = app.ss.live_held.remove(k);
        if app.ss.live_opts[1] {
            let rel_end = app.selected_region_ref().map(|r| (app.position() - r.start as f64).max(0.0) as u64).unwrap_or(start);
            let (name, kit) = pitch_name(app, pitch);
            let (v, q, mono) = (app.ss.live_opts[0].then_some(vel), app.ss.live_opts[2], app.ss.mono);
            with_pat(app, |p| {
                let r = p.learn_add(pitch, name.clone());
                p.rows[r].kit = p.rows[r].kit.max(kit);
                p.live_record(r, start, v, q, Some(rel_end.saturating_sub(start).max(1)), mono);
            });
        }
        return;
    }
    if app.ss.midi_in && app.ss.held.contains(&pitch) {
        app.ss.held.retain(|p| *p != pitch);
        if app.ss.held.is_empty() {
            // Rilasciata l'ultima nota: si passa allo step seguente.
            if let (Some((r, s)), Some(p)) = (app.ss.sel_step, pattern(app)) {
                let n = p.rows.get(r).map(|x| x.len(p.step_count)).unwrap_or(1);
                app.ss.sel_step = Some((r, (s + 1) % n));
            }
        }
    }
}

/// Comandi da tastiera dello step sequencer (ref/key_commands_IT.txt, sezione Step sequencer), con
/// ⌘ → Ctrl, ⌥ → Alt, ⌃ → Ctrl+Alt. Le combinazioni che su Windows coincidono vanno alla prima
/// voce dell'elenco qui sotto.
pub fn keys(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(pat) = pattern(app) else { return };
    let ri = sel_row(app, &pat);
    let ev: Vec<(Key, egui::Modifiers)> = ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Key { key, pressed: true, modifiers, .. } = e { Some((*key, *modifiers)) } else { None }).collect());
    for (key, m) in ev {
        let k = |cmd: bool, shift: bool, opt: bool, ctl: bool| m.ctrl == (cmd || ctl) && m.alt == (opt || ctl) && m.shift == shift;
        let mut used = true;
        let modes = [(Key::S, em::ONOFF), (Key::V, em::VEL), (Key::G, em::GATE), (Key::T, em::TIE), (Key::N, em::NOTE), (Key::O, em::OCT), (Key::L, em::LOOP), (Key::R, em::REPEAT), (Key::F, em::OFFSET), (Key::A, em::RATE), (Key::K, em::SKIP)];
        let dirs: Vec<(Key, StepPlayMode)> = StepPlayMode::ALL.iter().map(|m| (dir_key(*m), *m)).collect();
        if let (true, Some((_, md))) = (k(false, false, true, true), modes.iter().find(|x| x.0 == key)) {
            with_pat(app, |p| p.set_mode(*md));
        } else if let (true, Some((_, d))) = (k(false, false, false, true), dirs.iter().find(|x| x.0 == key)) {
            with_pat(app, |p| {
                if let Some(r) = p.rows.get_mut(ri) {
                    r.dir = Some(*d);
                }
            });
        } else if key == Key::Quote && k(false, false, false, false) {
            if let Some((r, s)) = app.ss.sel_step {
                let mono = app.ss.mono;
                with_pat(app, |p| {
                    let on = !p.rows[r].steps[s].on;
                    p.set_on(r, s, on, mono);
                });
            }
        } else if matches!(key, Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown) && k(false, true, false, false) {
            extend_selection(app, &pat, key);
        } else if matches!(key, Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown) && k(false, false, false, false) {
            app.ss.sel_steps.clear();
            let (r, s) = app.ss.sel_step.unwrap_or((ri, 0));
            let n = pat.rows.get(r).map(|x| x.len(pat.step_count)).unwrap_or(1);
            let (r, s) = match key {
                Key::ArrowLeft => (r, (s + n - 1) % n),
                Key::ArrowRight => (r, (s + 1) % n),
                Key::ArrowUp => (r.saturating_sub(1), s),
                _ => ((r + 1).min(pat.rows.len().saturating_sub(1)), s),
            };
            app.ss.sel_step = Some((r, s));
            app.ss.sel_row = r;
        } else if matches!(key, Key::ArrowLeft | Key::ArrowRight) && k(true, false, true, false) {
            let by = if key == Key::ArrowLeft { -1 } else { 1 };
            with_pat(app, |p| p.rotate(ri, by, None));
        } else if matches!(key, Key::ArrowLeft | Key::ArrowRight) && k(false, true, true, false) {
            let by = if key == Key::ArrowLeft { -1 } else { 1 };
            let md = pat.mode();
            with_pat(app, |p| p.rotate(ri, by, Some(md)));
        } else if matches!(key, Key::ArrowUp | Key::ArrowDown) && k(false, false, false, true) {
            let d: i32 = if key == Key::ArrowUp { 1 } else { -1 };
            with_pat(app, |p| {
                let cur = p.rows[ri].rate.unwrap_or(p.step_rate).index() as i32;
                p.rows[ri].rate = Some(StepRate::from_index((cur - d).clamp(0, StepRate::ALL.len() as i32 - 1) as usize));
            });
        } else if matches!(key, Key::Plus | Key::Minus | Key::Equals) && k(false, true, false, true) {
            let d: i32 = if key == Key::Minus { -1 } else { 1 };
            with_pat(app, |p| p.step_rate = StepRate::from_index((p.step_rate.index() as i32 - d).clamp(0, StepRate::ALL.len() as i32 - 1) as usize));
        } else if key == Key::M && k(false, true, false, true) {
            with_pat(app, |p| p.rows[ri].muted = !p.rows[ri].muted);
        } else if key == Key::S && k(false, true, false, true) {
            with_pat(app, |p| p.rows[ri].solo = !p.rows[ri].solo);
        } else if key == Key::Backspace && k(true, false, false, false) {
            delete_row(app, ri);
        } else if key == Key::R && k(true, true, true, false) {
            // Logic 13: ⌥⇧⌘R step selezionati, ⇧⌘R righe selezionate, ⌥⌘R tutte le righe.
            randomize_selected_steps(app);
        } else if key == Key::R && k(true, true, false, false) {
            randomize_selected_rows(app);
        } else if key == Key::R && k(true, false, true, false) {
            randomize_all_rows(app);
        } else if key == Key::I && k(false, false, true, false) {
            app.ss.midi_in = !app.ss.midi_in;
        } else if key == Key::O && k(false, false, true, false) {
            app.ss.midi_out = !app.ss.midi_out;
        } else if key == Key::Space && k(false, false, true, false) {
            toggle_preview(app);
        } else if key == Key::Enter && k(false, true, false, false) {
            app.ss.rename = Some((ri, pat.rows.get(ri).map(|r| r.display_name()).unwrap_or_default()));
        } else if key == Key::P && k(true, true, false, false) {
            save_pattern_as(app, false);
        } else if key == Key::T && k(true, true, false, false) {
            save_pattern_as(app, true);
        } else if key == Key::Quote && k(false, false, true, false) {
            app.ss.page += 1;
        } else if key == Key::L && k(true, false, true, false) {
            app.ss.learn = if app.ss.learn == 1 { 0 } else { 1 };
        } else {
            used = false;
        }
        if used {
            ctx.input_mut(|i| {
                i.events.retain(|e| !matches!(e, egui::Event::Key { key: kk, pressed: true, .. } if *kk == key));
            });
        }
    }
}

impl SonoraApp {
    /// Vista ▸ Mostra valori: «solo durante la modifica».
    fn pattern_values_only_when_editing(&self) -> bool {
        pattern(self).is_some_and(|p| p.show_values == 0)
    }
}

// ------------------------------------------------------------------ test

#[cfg(test)]
mod tests {
    use super::*;
    
    use crate::menumodel::parity::{diff_local, none};
    use crate::menumodel::Node;

    /// Progetto come il PNG: traccia batteria con una regione motivo del kit, riga Snare 2
    /// selezionata con lo step 9 acceso e selezionato.
    pub fn ss_app() -> SonoraApp {
        let mut app = crate::menumodel::parity::base_app();
        app.new_track_below(engine::InstrumentKind::Drums);
        let before = app.project.clone();
        crate::stepeditor::create_pattern_region(&mut app);
        app.undo.push(before);
        app.bottom = Some(crate::app::BottomTab::PianoRoll);
        app.pr_editor_tab = 1;
        app.kfocus = "piano";
        with_pat(&mut app, |p| p.rows[3].steps[8].on = true);
        app.ss.sel_row = 3;
        app.ss.sel_step = Some((3, 8));
        app
    }

    fn rec(app: &mut SonoraApp, f: fn(&mut SonoraApp, &mut Mb)) -> Vec<Node> {
        let mut m = Mb::rec();
        f(app, &mut m);
        m.rec
    }

    fn check(name: &str, d: Vec<String>) {
        for l in &d {
            eprintln!("{name}: {l}");
        }
        assert!(d.is_empty(), "{name}: {} differenze", d.len());
    }

    #[test]
    fn menu_locali_step_sequencer_come_logic() {
        let mut app = ss_app();
        let p = pattern(&app).unwrap();
        assert_eq!(p.rows.len(), 23, "kit come il PNG");
        assert_eq!(p.rows[3].name, "Snare 2");
        // Sessione 27: letture della 13 a menu aperto (18/12). La cronologia del progetto dell'audit
        // ha passi da annullare e ripristinare (Annulla/Ripristina attivi).
        let mut exm = none();
        exm.en.extend([" > Annulla …", " > Ripristina …", " > Elimina cronologia annullamenti"]);
        check("Modifica", diff_local("stepsequencer_Modifica_aperto", &rec(&mut app, edit_mb), &exm));
        // Nessuno step selezionato: Logic disattiva Cancella riga/motivo, Sonora agisce sulla riga
        // scelta. I tasti ⌃⌫, ⌃⌘⌫, ⌃⇧⌘⌫ (e ⌘⌫ di Elimina riga) non sono più mostrati ma restano
        // fra i comandi da tastiera (key_commands_IT.txt): `item_hidden_sc`.
        let mut exf = none();
        exf.en.extend([" > Cancella step", " > Cancella riga", " > Cancella motivo"]);
        check("Funzioni", diff_local("stepsequencer_Funzioni_aperto", &rec(&mut app, functions_mb), &exf));
        // Nome dello strumento di Logic sostituito (niente nomi Apple): vedi parity::rename.
        let ex = none();
        check("Vista", diff_local("stepsequencer_Vista_aperto", &rec(&mut app, view_mb), &ex));
        // I tasti nascosti funzionano: ⌘⌫ elimina la riga scelta, ⌃⌘⌫ la cancella.
        let ctx = egui::Context::default();
        let n = pattern(&app).unwrap().rows.len();
        let mut m = Mb::key(sc(Key::Backspace, true, false, false, false), ctx.clone());
        edit_mb(&mut app, &mut m);
        assert!(m.hit);
        assert_eq!(pattern(&app).unwrap().rows.len(), n - 1);
        let mut m = Mb::key(sc(Key::Backspace, true, false, false, true), ctx);
        functions_mb(&mut app, &mut m);
        assert!(m.hit);
    }

    /// Popup Frequenza step e Direzione della riga: voci, separatori, spunte e scorciatoie del dump.
    #[test]
    fn popup_della_riga_come_logic() {
        // Dump della 13 (sessione 25): etichette estese («1/16», «Terzina da 1/1», «1/1 puntata»).
        let s = std::fs::read_to_string(format!("{}/popup_IT_stepsequencer_riga_risoluzione.json", crate::menumodel::parity::AUDIT13)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        let logic: Vec<String> = v[0]["items"].as_array().unwrap().iter().map(|it| if it["sep"].as_bool() == Some(true) { "---".into() } else { format!("{}{}", it["title"].as_str().unwrap(), if it.get("mark").is_some() { "✓" } else { "" }) }).collect();
        let mut son = Vec::new();
        for (i, r) in StepRate::ALL.iter().enumerate() {
            if StepRate::SEPS.contains(&i) {
                son.push("---".to_string());
            }
            son.push(format!("{}{}", r.menu_label(), if *r == StepPattern::default().step_rate { "✓" } else { "" }));
        }
        assert_eq!(logic, son);
        // Logic 13 (sessione 26): pulsante 60×23 e posizione del menu (11 pt a sinistra, voce
        // spuntata sopra il pulsante) dal dump.
        let b = Rect::from_min_size(pos2(v[0]["pos"][0].as_f64().unwrap() as f32, v[0]["pos"][1].as_f64().unwrap() as f32), vec2(60.0, 23.0));
        assert_eq!(v[0]["size"][1].as_f64().unwrap() as f32, ROW_CTL_H);
        let o = rate_popup_origin(b, StepPattern::default().step_rate);
        assert_eq!((o.x, o.y), (v[0]["menu_pos"][0].as_f64().unwrap() as f32, v[0]["menu_pos"][1].as_f64().unwrap() as f32));
        let dv: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{}/popup_IT_stepsequencer_riga_direzione.json", crate::menumodel::parity::AUDIT13)).unwrap()).unwrap();
        let db = Rect::from_min_size(pos2(dv[0]["pos"][0].as_f64().unwrap() as f32, dv[0]["pos"][1].as_f64().unwrap() as f32), vec2(43.0, 23.0));
        let o = mac_popup_origin(db, 0, 0);
        assert_eq!((o.x, o.y), (dv[0]["menu_pos"][0].as_f64().unwrap() as f32, dv[0]["menu_pos"][1].as_f64().unwrap() as f32));
        // Logic 13: le voci hanno il titolo (Avanti … Casuale). Il dump è della tastiera U.S.:
        // ⌃] e ⌃[ sono ⌃+ e ⌃− del preset italiano, ⌃\ di Mescola è lo stesso tasto.
        let s = std::fs::read_to_string(format!("{}/popup_IT_stepsequencer_riga_direzione.json", crate::menumodel::parity::AUDIT13)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        let items = v[0]["items"].as_array().unwrap();
        assert_eq!(items.len(), StepPlayMode::ALL.len());
        for (it, m) in items.iter().zip(StepPlayMode::ALL) {
            assert_eq!(it["title"].as_str().unwrap(), dir_title(*m));
            assert_eq!(it.get("mark").is_some(), *m == StepPlayMode::Forward);
            let k = it["key"].as_str().unwrap();
            let want = match k {
                "]" => Key::Plus,
                "[" => Key::Minus,
                "\\" => Key::Backslash,
                k => Key::from_name(k).unwrap(),
            };
            assert_eq!(dir_key(*m), want, "{k}");
        }
    }

    /// Geometria del dump AX: celle degli step 24×49 da x 1026, stacchi di 4 pt ogni 4 step
    /// (bordi neri del PNG), controlli della riga e colori degli step.
    #[test]
    fn geometria_e_colori_come_il_png() {
        let x0 = 649.0;
        let gx = x0 + GRID_X;
        assert_eq!(gx, 1026.0);
        assert_eq!(row_h(0.5802), 49.0);
        let lefts: Vec<f32> = (0..16).map(|k| step_box(gx, k, 16, CELL, 682.0, 49.0).left()).collect();
        let rights: Vec<f32> = (0..16).map(|k| step_box(gx, k, 16, CELL, 682.0, 49.0).right() - 1.0).collect();
        // Bordi neri misurati: 1026,1049 | 1050,1073 | 1074,1097 | 1098,1119 | 1124,1145 …
        assert_eq!(&lefts[..6], &[1026.0, 1050.0, 1074.0, 1098.0, 1124.0, 1146.0]);
        assert_eq!(&rights[..5], &[1049.0, 1073.0, 1097.0, 1119.0, 1145.0]);
        assert_eq!(rights[15], 1409.0);
        let b = step_box(gx, 0, 16, CELL, 682.0, 49.0);
        assert_eq!((b.top(), b.bottom() - 1.0), (686.0, 725.0));
        // Controlli della riga dall'AX della 13 (editor a x 237, riga a 990: controlli a 1013 alti 23).
        let c = ctl_rects(237.0, 990.0 + ROW_CTL_Y, ROW_CTL_H);
        assert_eq!((c.ms[0].left(), c.ms[1].left(), c.ms[1].right()), (292.0, 314.0, 335.0));
        assert_eq!((c.rate.left(), c.rate.width(), c.rate.top(), c.rate.height()), (340.0, 60.0, 1013.0, 23.0));
        assert_eq!((c.dir.left(), c.dir.width()), (404.0, 43.0));
        assert_eq!((c.rot[0].left(), c.rot[1].left(), c.rot[1].right()), (450.0, 472.0, 493.0));
        assert_eq!((c.inc[0].left(), c.inc[1].left(), c.inc[1].right(), c.rnd.left()), (497.0, 519.0, 540.0, 545.0));
        assert_eq!((PAT_H, PAT_CTL_Y, PAT_CTL_H), (40.0, 11.0, 24.0));
        // Colori degli step dal colore dell'icona.
        let near = |a: Color32, b: Color32| (a.r() as i32 - b.r() as i32).abs() <= 1 && (a.g() as i32 - b.g() as i32).abs() <= 1 && (a.b() as i32 - b.b() as i32).abs() <= 1;
        assert!(near(step_off(kit_color(1)), Color32::from_rgb(0x30, 0x12, 0x2a)));
        assert!(near(step_off(kit_color(2)), Color32::from_rgb(0x30, 0x24, 0x12)));
        let on = step_on(kit_color(2));
        assert!((on.r() as i32 - 0xc9).abs() <= 3 && (on.g() as i32 - 0x7c).abs() <= 6 && (on.b() as i32 - 0x10).abs() <= 6, "{on:?}");
    }

    #[test]
    fn modifica_degli_step_e_menu() {
        let mut app = ss_app();
        // Copia/incolla step e riga dal menu Modifica.
        let mut m = Mb::rec();
        edit_mb(&mut app, &mut m);
        copy_step(&mut app);
        app.ss.sel_step = Some((0, 0));
        paste_step(&mut app);
        assert!(pattern(&app).unwrap().rows[0].steps[0].on);
        app.ss.clip_row = pattern(&app).unwrap().rows.get(3).cloned();
        app.ss.sel_row = 1;
        with_pat(&mut app, |p| p.paste_row(1, &p.rows[3].clone()));
        assert!(pattern(&app).unwrap().rows[1].steps[8].on);
        // Sotto-righe: default del kit e aggiunta della modalità libera seguente.
        with_pat(&mut app, |p| toggle_subrows(p, 0));
        assert_eq!(pattern(&app).unwrap().rows[0].subrows, vec![em::VEL, em::REPEAT]);
        with_pat(&mut app, |p| add_subrow(p, 0, 1));
        assert_eq!(pattern(&app).unwrap().rows[0].subrows, vec![em::VEL, em::REPEAT, em::CHANCE]);
        // Ordina per tipo e nome (Vista ▸ Ordina righe).
        with_pat(&mut app, |p| {
            p.sort = 2;
            p.sort_rows();
        });
        let names: Vec<String> = pattern(&app).unwrap().rows.iter().map(|r| r.display_name()).collect();
        let mut sorted = names.clone();
        sorted.sort_by_key(|n| n.to_lowercase());
        assert_eq!(names, sorted);
        // Funzioni ▸ Archivia come modello: il motivo nuovo della traccia lo usa.
        with_pat(&mut app, |p| p.rows.truncate(4));
        let tid = app.selected_region.unwrap().0;
        let p = pattern(&app).map(|mut p| {
            p.clear_pattern();
            p
        });
        app.ss.templates.insert(tid, p.unwrap());
        crate::stepeditor::create_pattern_region(&mut app);
        assert_eq!(pattern(&app).unwrap().rows.len(), 4);
    }

    /// Apprendi (aggiungi/assegna) e registrazione a step con MIDI In.
    #[test]
    fn apprendi_e_registrazione_a_step() {
        let mut app = ss_app();
        with_pat(&mut app, |p| p.rows.truncate(2));
        app.ss.learn = 1;
        midi_note_on(&mut app, 70, 100);
        assert_eq!(pattern(&app).unwrap().rows.len(), 3);
        assert_eq!(pattern(&app).unwrap().rows[2].name, "Shaker");
        app.ss.learn = 2;
        app.ss.sel_row = 2;
        midi_note_on(&mut app, 46, 100);
        assert_eq!(pattern(&app).unwrap().rows[2].name, "Hi-Hat Open");
        app.ss.learn = 0;
        app.ss.midi_in = true;
        app.ss.sel_step = Some((0, 4));
        midi_note_on(&mut app, 36, 90);
        midi_note_on(&mut app, 46, 80);
        midi_note_off(&mut app, 36);
        assert_eq!(app.ss.sel_step.unwrap().1, 4, "accordo: si avanza solo al rilascio dell'ultima nota");
        midi_note_off(&mut app, 46);
        assert_eq!(app.ss.sel_step.unwrap().1, 5);
        let p = pattern(&app).unwrap();
        assert!(p.rows[0].steps[4].on && p.rows[0].steps[4].velocity == 90);
        assert!(p.rows[2].steps[4].on);
    }

    /// Progetto per la prova a schermo (come il PNG): `SS_OUT=percorso cargo test -- --ignored scrivi_progetto`.
    #[test]
    #[ignore]
    fn scrivi_progetto_di_prova() {
        let mut app = ss_app();
        app.new_track_below(engine::InstrumentKind::Synth);
        let out = std::env::var("SS_OUT").unwrap();
        // La regione motivo resta l'ultima traccia, come nel PNG (traccia 4).
        let t = app.project.tracks.iter().position(|t| t.regions.iter().any(|r| r.pattern.is_some())).unwrap();
        let tr = app.project.tracks.remove(t);
        app.project.tracks.push(tr);
        if let Some(r) = app.project.tracks.last_mut().and_then(|t| t.regions.first_mut()) {
            r.name = "Zero Kelvin".into();
        }
        crate::projmgmt::write_project(std::path::Path::new(&out), &app.project).unwrap();
    }

    /// Comandi da tastiera con il fuoco sullo step sequencer (⌃⌥V = Velocity, ⌃⇧M = Silenzia riga, ⌥O).
    #[test]
    fn comandi_da_tastiera() {
        let mut app = ss_app();
        let ctx = egui::Context::default();
        let press = |app: &mut SonoraApp, key: Key, m: egui::Modifiers| {
            let mut raw = egui::RawInput::default();
            raw.events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m });
            let mut out = ctx.run_ui(raw, |ui| crate::editorparity::local_menu_keys(app, ui.ctx()));
            out.textures_delta.clear();
        };
        assert_eq!(app.menu_focus(), crate::menubar::Focus::StepSeq);
        let ca = egui::Modifiers { ctrl: true, alt: true, command: true, ..Default::default() };
        press(&mut app, Key::V, ca);
        assert_eq!(pattern(&app).unwrap().mode(), em::VEL);
        press(&mut app, Key::M, egui::Modifiers { shift: true, ..ca });
        assert!(pattern(&app).unwrap().rows[3].muted);
        let out = app.ss.midi_out;
        press(&mut app, Key::O, egui::Modifiers { alt: true, ..Default::default() });
        assert_ne!(app.ss.midi_out, out);
        press(&mut app, Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(app.ss.sel_step, Some((3, 9)));
        press(&mut app, Key::Quote, egui::Modifiers::NONE);
        assert!(pattern(&app).unwrap().rows[3].steps[9].on);
    }
}
