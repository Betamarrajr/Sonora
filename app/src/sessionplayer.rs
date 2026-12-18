//! Session Player (Drummer, Bass Player, Keyboard Player): catalogo degli stili, preset ed
//! editor con le schede Principale, Dettagli e Manuale, come in Logic 12.3. Le note le genera
//! `spgen`. Le illustrazioni, i nomi dei kit e i nomi dei preset sono originali di Sonora.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use engine::lang::tx;
use engine::model::{BassType, DrummerType, KeyboardType, SessionPlayerKind as K, SessionPlayerParams};

use crate::app::SonoraApp;
use crate::theme;

pub use crate::spgen::generate_notes;

/// Giallo del Session Player.
pub const GOLD: Color32 = Color32::from_rgb(0xf2, 0xc2, 0x1e);
const GOLD_DIM: Color32 = Color32::from_rgb(0x8a, 0x70, 0x18);

// ================================================================== catalogo degli stili

pub struct Style {
    pub kind: K,
    /// Drummer: 0 acustico, 1 elettronico, 2 percussionista. Basso: 0 synth, 1 elettrico,
    /// 2 acustico. Tastiere: 0 synth, 1 piano.
    pub group: u8,
    pub en: &'static str,
    pub it: &'static str,
    /// Ritmo (BPM) che lo stile porta al progetto.
    pub bpm: f64,
}

const fn st(kind: K, group: u8, en: &'static str, it: &'static str, bpm: f64) -> Style {
    Style { kind, group, en, it, bpm }
}

pub const STYLES: &[Style] = &[
    st(K::Drummer, 0, "Pop Rock", "Pop rock", 110.0),
    st(K::Drummer, 0, "Retro Rock", "Retro Rock", 120.0),
    st(K::Drummer, 0, "Hard Rock", "Hard rock", 126.0),
    st(K::Drummer, 0, "Punk Rock", "Punk rock", 170.0),
    st(K::Drummer, 0, "Funk Rock", "Funk rock", 104.0),
    st(K::Drummer, 0, "Psychedelic Rock", "Rock psichedelico", 96.0),
    st(K::Drummer, 0, "Funky Songwriter", "Cantautore funk", 100.0),
    st(K::Drummer, 0, "Pop Songwriter", "Cantautore pop", 94.0),
    st(K::Drummer, 0, "Experimental Songwriter", "Cantautore sperimentale", 90.0),
    st(K::Drummer, 0, "Roots Songwriter", "Cantautore roots", 86.0),
    st(K::Drummer, 0, "60s Songwriter", "Cantautore anni '60", 118.0),
    st(K::Drummer, 0, "Roots Brush", "Roots spazzolato", 82.0),
    st(K::Drummer, 0, "Pop Brush", "Pop Brush", 92.0),
    st(K::Drummer, 0, "Indie Pop", "Indie pop", 116.0),
    st(K::Drummer, 0, "Indie Disco", "Indie disco", 118.0),
    st(K::Drummer, 0, "Indie Rock", "Indie rock", 128.0),
    st(K::Drummer, 0, "Garage Rock", "Garage rock", 136.0),
    st(K::Drummer, 0, "Modern R&B", "R&B moderno", 88.0),
    st(K::Drummer, 0, "Neo Soul", "Neo Soul", 82.0),
    st(K::Drummer, 0, "Modern Motown", "Motown moderna", 106.0),
    st(K::Drummer, 1, "Big Room EDM", "EDM big room", 128.0),
    st(K::Drummer, 1, "Tech House", "Tech house", 124.0),
    st(K::Drummer, 1, "Dubstep", "Dubstep", 140.0),
    st(K::Drummer, 1, "Electro Trap", "Electro trap", 140.0),
    st(K::Drummer, 1, "Modern House", "House moderna", 122.0),
    st(K::Drummer, 1, "Trap", "Trap", 142.0),
    st(K::Drummer, 1, "Modern Hip Hop", "Hip hop moderno", 92.0),
    st(K::Drummer, 1, "Boom Bap", "Boom bap", 90.0),
    st(K::Drummer, 1, "Modern 80s", "Anni '80 moderna", 112.0),
    st(K::Drummer, 1, "Synthpop", "Synthpop", 118.0),
    st(K::Drummer, 2, "Latin", "Latina", 100.0),
    st(K::Drummer, 2, "Pop", "Pop", 110.0),
    st(K::Drummer, 2, "Songwriter", "Cantautore", 94.0),
    st(K::BassPlayer, 0, "Pump Bass", "Basso intenso", 124.0),
    st(K::BassPlayer, 0, "808 Bass", "Basso 808", 140.0),
    st(K::BassPlayer, 0, "Sequenced Bass", "Basso sequenziato", 120.0),
    st(K::BassPlayer, 1, "Pop Rock", "Pop rock", 110.0),
    st(K::BassPlayer, 1, "Retro Rock", "Retro Rock", 120.0),
    st(K::BassPlayer, 1, "Pop Songwriter", "Cantautore pop", 94.0),
    st(K::BassPlayer, 1, "Indie Disco", "Indie disco", 118.0),
    st(K::BassPlayer, 1, "Disco Slap", "Disco slap", 116.0),
    st(K::BassPlayer, 1, "Modern R&B", "R&B moderno", 88.0),
    st(K::BassPlayer, 1, "Modern Motown", "Motown moderna", 106.0),
    st(K::BassPlayer, 2, "Roots Upright", "Roots contrabbasso", 100.0),
    st(K::KeyboardPlayer, 0, "Simple Pad", "Pad semplice", 90.0),
    st(K::KeyboardPlayer, 0, "Modulated Pad", "Pad modulato", 100.0),
    st(K::KeyboardPlayer, 0, "Rhythmic Chords", "Accordi ritmici", 112.0),
    st(K::KeyboardPlayer, 1, "Freely", "Liberamente", 80.0),
    st(K::KeyboardPlayer, 1, "Broken Chords", "Accordi spezzati", 90.0),
    st(K::KeyboardPlayer, 1, "Block Chords", "Accordi di blocco", 100.0),
    st(K::KeyboardPlayer, 1, "Arpeggiated", "Arpeggiato", 104.0),
];

pub fn style_of(kind: K, en: &str) -> Option<&'static Style> {
    STYLES.iter().find(|s| s.kind == kind && s.en == en)
}

pub fn style_label(kind: K, en: &str) -> String {
    style_of(kind, en).map(|s| tx(s.it, s.en).to_string()).unwrap_or_else(|| en.to_string())
}

pub fn default_style(kind: K) -> &'static str {
    match kind {
        K::Drummer => "Pop Rock",
        K::BassPlayer => "Pop Songwriter",
        K::KeyboardPlayer => "Freely",
    }
}

pub fn group_name(kind: K, g: u8) -> &'static str {
    match (kind, g) {
        (K::Drummer, 0) => tx("Drummer acustico", "Acoustic Drummer"),
        (K::Drummer, 1) => tx("Drummer elettronico", "Electronic Drummer"),
        (K::Drummer, _) => tx("Percussionista", "Percussionist"),
        (K::BassPlayer, 0) => "Synth",
        (K::BassPlayer, 1) => tx("Elettrico", "Electric"),
        (K::BassPlayer, _) => tx("Acustico", "Acoustic"),
        (K::KeyboardPlayer, 0) => "Synth",
        (K::KeyboardPlayer, _) => "Piano",
    }
}

/// Ordine dei gruppi nel menu (in italiano Logic mette prima il Drummer elettronico).
fn group_order(kind: K) -> Vec<u8> {
    match kind {
        K::Drummer if !engine::lang::english() => vec![1, 0, 2],
        K::Drummer => vec![0, 1, 2],
        K::BassPlayer => vec![0, 1, 2],
        K::KeyboardPlayer => vec![0, 1],
    }
}

/// Tipo di musicista che corrisponde al gruppo dello stile.
pub fn apply_group(sp: &mut SessionPlayerParams) {
    if let Some(s) = style_of(sp.kind, &sp.style) {
        match sp.kind {
            K::Drummer => sp.drummer_type = [DrummerType::Acoustic, DrummerType::Electronic, DrummerType::Percussion][s.group.min(2) as usize],
            K::BassPlayer => sp.bass_type = [BassType::Synth, BassType::Electric, BassType::Acoustic][s.group.min(2) as usize],
            K::KeyboardPlayer => sp.keyboard_type = [KeyboardType::Synth, KeyboardType::Piano][s.group.min(1) as usize],
        }
    }
}

/// Nome del tipo di musicista sopra lo stile ("Drummer acustico", "Bass Player"…).
pub fn player_name(sp: &SessionPlayerParams) -> &'static str {
    match sp.kind {
        K::Drummer => group_name(K::Drummer, style_of(K::Drummer, &sp.style).map(|s| s.group).unwrap_or(0)),
        K::BassPlayer => "Bass Player",
        K::KeyboardPlayer => "Keyboard Player",
    }
}

/// Nome dello strumento (kit o patch) che la traccia prende alla creazione: nomi di Sonora.
pub fn instrument_name(kind: K, style: &str) -> &'static str {
    let g = style_of(kind, style).map(|s| s.group).unwrap_or(0);
    match (kind, g) {
        (K::Drummer, 0) => tx("Kit Studio", "Studio Kit"),
        (K::Drummer, 1) => tx("Kit Elettronico", "Electro Kit"),
        (K::Drummer, _) => tx("Percussioni", "Percussion"),
        (K::BassPlayer, 0) => tx("Basso Synth", "Synth Bass"),
        (K::BassPlayer, 1) => tx("Basso Elettrico", "Electric Bass"),
        (K::BassPlayer, _) => tx("Contrabbasso", "Upright Bass"),
        (K::KeyboardPlayer, 0) => tx("Pad Morbido", "Soft Pad"),
        (K::KeyboardPlayer, _) => tx("Pianoforte a coda", "Grand Piano"),
    }
}

/// Menu degli stili raggruppati; restituisce true se lo stile è cambiato.
pub fn style_menu(ui: &mut Ui, kind: K, style: &mut String) -> bool {
    let mut changed = false;
    for g in group_order(kind) {
        ui.label(RichText::new(group_name(kind, g)).size(10.5).strong().color(theme::TEXT_DIM));
        for s in STYLES.iter().filter(|s| s.kind == kind && s.group == g) {
            if crate::theme::sel_label(ui, style.as_str() == s.en, format!("   {}", tx(s.it, s.en))).clicked() {
                *style = s.en.into();
                changed = true;
                ui.close();
            }
        }
    }
    changed
}

// ================================================================== preset

const PRESET_POOL: &[&str] = &[
    "Steady Hands", "Morning Light", "Back Porch", "City Lights", "Slow Burn", "Bright Side", "First Step", "Long Way Home",
    "Tide Pool", "Red Brick", "Northern Line", "Low Clouds", "Quiet Hour", "Golden Hour", "Side Street", "Rooftop",
    "Second Wind", "Sunday Best", "Small Talk", "Night Shift", "Window Seat", "Open Doors", "Last Call", "Paper Kites",
    "Harbor Walk", "Wild Fern", "Glass Canyon", "Silver Lining", "Lantern", "Driftwood", "Cold Coffee", "Neon Rain",
];

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// Preset di uno stile (nomi originali di Sonora): il primo è quello di default.
pub fn presets_for(kind: K, style: &str) -> Vec<&'static str> {
    let h = hash(&format!("{kind:?}{style}"));
    let n = PRESET_POOL.len() as u64;
    let mut v: Vec<&str> = Vec::new();
    let mut k = 0u64;
    while v.len() < 8 {
        let p = PRESET_POOL[((h >> (k % 40)).wrapping_add(k * 7) % n) as usize];
        if !v.contains(&p) {
            v.push(p);
        }
        k += 1;
    }
    v
}

/// Impostazioni di un preset: valori stabili ricavati dal nome.
pub fn apply_preset(sp: &mut SessionPlayerParams, name: &str) {
    let h = hash(&format!("{}{}", sp.style, name));
    let f = |k: u32| ((h >> (k * 5)) & 0x1f) as f32 / 31.0;
    if !sp.d.fill_lock {
        sp.fills = 0.15 + f(0) * 0.5;
    }
    if !sp.d.swing_lock {
        sp.swing = f(1) * 0.35;
    }
    sp.complexity = 0.3 + f(2) * 0.5;
    sp.loudness = 0.35 + f(3) * 0.5;
    sp.d.fill_complexity = 0.3 + f(4) * 0.5;
    sp.d.cym_pattern = 1 + (h % 8) as u8;
    sp.d.kick_pattern = 1 + ((h >> 8) % 8) as u8;
    sp.d.ghost = f(5) * 0.6;
    sp.d.feel = (f(6) - 0.5) * 0.4;
    sp.d.dynamics = 0.35 + f(7) * 0.4;
    sp.d.humanize = 0.2 + f(8) * 0.4;
    sp.d.phrasing = (h >> 20) as u8 % 3;
    sp.d.rh_movement = (h >> 24) as u8 % 3;
    sp.preset = name.into();
    // Preset di default dello stile: valori del dump AX (3tracce_editor_SessionPlayer: Complessità
    // 40,79, Intensità 86,84, Qtà stacchi 35,29, Complessità stacchi 57, Swing 0, motivi 2 e 5).
    if presets_for(sp.kind, &sp.style).first() == Some(&name) {
        let l = |v: f32| (v - 1.0) / 99.0;
        sp.complexity = l(40.79);
        sp.loudness = l(86.84);
        if !sp.d.fill_lock {
            sp.fills = 0.3529;
        }
        sp.d.fill_complexity = l(57.0);
        if !sp.d.swing_lock {
            sp.swing = 0.0;
        }
        sp.d.cym_pattern = 2;
        sp.d.kick_pattern = 5;
    }
}

// ================================================================== parti di disegno

fn paint_lock(p: &egui::Painter, c: Pos2, locked: bool) {
    let col = if locked { GOLD } else { theme::TEXT_DIM };
    p.rect_filled(Rect::from_center_size(c + vec2(0.0, 2.0), vec2(7.0, 5.0)), 1.0, col);
    let pts: Vec<Pos2> = (0..=8)
        .map(|k| {
            let a = std::f32::consts::PI * k as f32 / 8.0;
            c + vec2(-a.cos() * 2.5 + if locked { 0.0 } else { 1.5 }, -a.sin() * 3.2 - 0.5)
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.2, col)));
}

/// Illustrazioni originali (tratto giallo in un cerchio).
fn paint_player(p: &egui::Painter, c: Pos2, kind: K) {
    let r = 46.0;
    p.circle_filled(c, r, Color32::from_gray(38));
    let s = Stroke::new(1.4, GOLD);
    match kind {
        K::Drummer => {
            p.circle_stroke(c + vec2(0.0, 14.0), 18.0, s);
            p.circle_stroke(c + vec2(0.0, 14.0), 12.0, Stroke::new(0.8, GOLD_DIM));
            for dx in [-14.0f32, 14.0] {
                let rr = Rect::from_center_size(c + vec2(dx, -8.0), vec2(22.0, 10.0));
                p.rect_stroke(rr, 4.0, s, egui::StrokeKind::Middle);
            }
            p.line_segment([c + vec2(-38.0, -16.0), c + vec2(-22.0, -20.0)], s);
            p.line_segment([c + vec2(22.0, -24.0), c + vec2(40.0, -18.0)], s);
            p.line_segment([c + vec2(-30.0, -17.0), c + vec2(-30.0, 26.0)], Stroke::new(1.0, GOLD_DIM));
            p.line_segment([c + vec2(31.0, -21.0), c + vec2(31.0, 26.0)], Stroke::new(1.0, GOLD_DIM));
        }
        K::BassPlayer => {
            let body = [c + vec2(-24.0, 18.0), c + vec2(-6.0, 4.0), c + vec2(4.0, 14.0), c + vec2(-6.0, 30.0), c + vec2(-22.0, 32.0)];
            let mut v = body.to_vec();
            v.push(body[0]);
            p.add(egui::Shape::line(v, s));
            p.line_segment([c + vec2(-6.0, 12.0), c + vec2(30.0, -28.0)], Stroke::new(3.0, GOLD));
            p.rect_stroke(Rect::from_center_size(c + vec2(33.0, -32.0), vec2(9.0, 12.0)), 2.0, s, egui::StrokeKind::Middle);
            for k in 0..4 {
                let o = k as f32 * 1.6 - 2.4;
                p.line_segment([c + vec2(-14.0 + o, 22.0 + o), c + vec2(30.0 + o, -28.0 + o)], Stroke::new(0.5, GOLD_DIM));
            }
        }
        K::KeyboardPlayer => {
            let lid = [c + vec2(-30.0, -2.0), c + vec2(-24.0, -30.0), c + vec2(28.0, -6.0), c + vec2(30.0, -2.0)];
            p.add(egui::Shape::line(lid.to_vec(), s));
            p.rect_stroke(Rect::from_min_max(c + vec2(-32.0, -2.0), c + vec2(32.0, 10.0)), 2.0, s, egui::StrokeKind::Middle);
            for k in 0..12 {
                let x = -30.0 + k as f32 * 5.2;
                p.line_segment([c + vec2(x, 0.0), c + vec2(x, 9.0)], Stroke::new(0.6, GOLD_DIM));
            }
            for dx in [-26.0f32, 26.0] {
                p.line_segment([c + vec2(dx, 10.0), c + vec2(dx, 32.0)], s);
            }
        }
    }
}

// ================================================================== editor

/// Geometria dell'editor Session Player (AX 3tracce_editor_SessionPlayer_1440x900_IT.json, editor
/// da y 447 della finestra; misure relative all'angolo dell'editor).
pub mod geo {
    /// Titolo 0…37, barra 37…74, righello 74…97, striscia della regione 97…118, corsia 118…167,
    /// barra di scorrimento 167…184, pannello 184…fondo.
    pub const BAR_Y: f32 = 37.0;
    pub const RULER_Y: f32 = 74.0;
    pub const STRIP_Y: f32 = 97.0;
    pub const LANE_Y: f32 = 118.0;
    pub const SCROLL_Y: f32 = 167.0;
    pub const LOWER_Y: f32 = 184.0;
    /// Regione: 9 pt a sinistra (AX 246 − 237) e 9 a destra con lo zoom automatico.
    pub const LANE_L: f32 = 9.0;
    pub const LANE_R: f32 = 9.0;
    /// Schede Principale/Dettagli/Manuale (gruppo 655,195 219 × 22, pulsanti 665/744/815).
    pub const TABS: (f32, f32, f32, f32) = (655.0, 195.0, 219.0, 22.0);
    pub const TAB_X: [f32; 4] = [655.0, 735.0, 806.0, 874.0];
    /// Pulsante Session Player (91,243 122 × 160) e Rigenera (118,415 68 × 22).
    pub const PLAYER: (f32, f32, f32, f32) = (91.0, 243.0, 122.0, 160.0);
    pub const REGEN: (f32, f32, f32, f32) = (118.0, 415.0, 68.0, 22.0);
    /// Cursori Complessità (227, 75 di larghezza) e Intensità (323, 52): binario 275…425.
    pub const SLIDERS: [(f32, f32); 2] = [(227.0, 75.0), (323.0, 52.0)];
    pub const SLIDER_TOP: f32 = 275.0;
    pub const SLIDER_BOTTOM: f32 = 425.0;
    /// Riquadro (404,224 722 × 214), divisorio verticale a 865, orizzontale a 331.
    pub const PANEL: (f32, f32, f32, f32) = (404.0, 224.0, 722.0, 214.0);
    pub const PANEL_SPLIT_X: f32 = 865.0;
    pub const PANEL_SPLIT_Y: f32 = 331.0;
    /// Pezzi del kit: piatti a 429/477/525 y 262, cassa e rullante a 453/501 y 368 (32 × 32).
    pub const CYM: [(f32, f32); 3] = [(429.0, 262.0), (477.0, 262.0), (525.0, 262.0)];
    pub const KICK: [(f32, f32); 2] = [(453.0, 368.0), (501.0, 368.0)];
    /// Pulsanti dei motivi (573,260 267 × 36 e 573,365 267 × 53).
    pub const PAT1: (f32, f32, f32, f32) = (573.0, 260.0, 267.0, 36.0);
    pub const PAT2: (f32, f32, f32, f32) = (573.0, 365.0, 267.0, 53.0);
    /// Manopole: Qtà stacchi (933,298), Complessità stacchi (933,399), Swing (1048,333); Croma
    /// (1021,380 54 × 22).
    pub const FILL: (f32, f32) = (933.0, 298.0);
    pub const FILL_CX: (f32, f32) = (933.0, 399.0);
    pub const SWING: (f32, f32) = (1048.0, 333.0);
    pub const SWING_BTN: (f32, f32, f32, f32) = (1021.0, 380.0, 54.0, 22.0);
}

/// Colori misurati sul PNG 3tracce_editor_SessionPlayer_1440x900.
pub mod col {
    use eframe::egui::Color32;
    pub const BAR: Color32 = Color32::from_rgb(0x47, 0x47, 0x47);
    pub const RULER: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
    pub const RULER_CYCLE: Color32 = Color32::from_rgb(0x54, 0x54, 0x54);
    pub const STRIP: Color32 = Color32::from_rgb(0xff, 0xf2, 0xbf);
    pub const REGION: Color32 = Color32::from_rgb(0xc9, 0xa4, 0x10);
    pub const REGION_LINE: Color32 = Color32::from_rgb(0x7f, 0x79, 0x5f);
    pub const SCROLL: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
    pub const LOWER: Color32 = Color32::from_rgb(0x2e, 0x2e, 0x2e);
    pub const PANEL_L: Color32 = Color32::from_rgb(0x21, 0x21, 0x21);
    pub const PANEL_R: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
    pub const LINE: Color32 = Color32::from_rgb(0x2e, 0x2e, 0x2e);
    pub const GOLD: Color32 = Color32::from_rgb(0xff, 0xd4, 0x00);
    pub const GOLD_DIM: Color32 = Color32::from_rgb(0x83, 0x73, 0x22);
    pub const DOT_OFF: Color32 = Color32::from_rgb(0x38, 0x37, 0x37);
    pub const TRACK: Color32 = Color32::from_rgb(0x3d, 0x3d, 0x3d);
    pub const KNOB_RING: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x1f);
    pub const KNOB_FACE: Color32 = Color32::from_rgb(0x52, 0x52, 0x52);
    pub const LABEL: Color32 = Color32::from_rgb(0xb4, 0xb4, 0xb4);
    pub const ILLU: Color32 = Color32::from_rgb(0x27, 0x26, 0x21);
}

/// Stato dell'anteprima della regione (pulsante ▶ del righello): ciclo e assolo di prima.
#[derive(Clone, Default)]
pub struct SpPreview {
    pub loop_on: bool,
    pub loop_start: u64,
    pub loop_end: u64,
    pub solo_mode: bool,
    pub solo_lock: bool,
    pub solo_locked: Vec<u64>,
}

/// Valore 0…1 del modello ↔ 1…100 dei cursori di Logic (AX: [1..100]).
pub fn to_logic(v: f32) -> f32 {
    1.0 + v.clamp(0.0, 1.0) * 99.0
}

/// Y della maniglia di un cursore verticale per il valore 0…1 (binario 275…425).
pub fn slider_y(top: f32, v: f32) -> f32 {
    top + geo::SLIDER_BOTTOM - (to_logic(v) - 1.0) / 99.0 * (geo::SLIDER_BOTTOM - geo::SLIDER_TOP)
}

/// Mostra l'editor Session Player nell'area `full` (titolo, barra, righello, regione, pannello).
pub fn show(app: &mut SonoraApp, ui: &mut Ui, full: Rect) {
    use crate::editorparity::chrome as ch;
    let o = full.min;
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + vec2(x, y), vec2(w, h));
    let p = ui.painter().clone();
    p.rect_filled(full, 0.0, col::BAR);
    // Titolo «Session Player» centrato (AX: 522,486 634 × 25).
    p.text(pos2(full.center().x, o.y + 19.0), Align2::CENTER_CENTER, "Session Player", FontId::proportional(13.0), Color32::WHITE);
    p.line_segment([pos2(full.left(), o.y + geo::BAR_Y + 0.5), pos2(full.right(), o.y + geo::BAR_Y + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x3f, 0x3f, 0x3f)));
    if ui.rect_contains_pointer(full) && ui.input(|i| i.pointer.any_pressed()) {
        app.kfocus = "piano";
    }
    preview_tick(app);
    let sel = app.selected_region.and_then(|(t, r)| app.project.region(r).cloned().map(|g| (t, g)));
    let Some((track_id, region)) = sel.filter(|(_, g)| g.session_player.is_some()) else {
        // Manuale/osservazioni S4: «Seleziona una regione Session Player per usare l'editor».
        p.text(full.center(), Align2::CENTER_CENTER, tx("Seleziona una regione Session Player per usare l'editor", "Select a Session Player region to use the editor"), FontId::proportional(13.0), col::LABEL);
        if let Some((_, rid)) = app.selected_region {
            if app.project.region(rid).is_some_and(|r| r.audio.is_none()) {
                let b = Rect::from_center_size(full.center() + vec2(0.0, 28.0), vec2(220.0, 22.0));
                if ch::popup_button(ui, b, tx("Converti in regione Session Player", "Convert to Session Player Region"), "sp_conv").clicked() {
                    let sp = app.selected_region.and_then(|(t, _)| app.project.track(t)).and_then(|t| t.session_player().cloned()).unwrap_or_default();
                    generate_region(app, rid, &sp);
                }
            }
        }
        return;
    };
    let rid = region.id;
    let mut sp = region.session_player.clone().unwrap_or_default();
    let mut changed = false;
    let tpb = app.project.ticks_per_bar();

    // --- Barra (AX: y 45) --------------------------------------------------------------------
    let y = geo::BAR_Y + 8.0;
    let acc = at(8.0, y, 84.0, 23.0);
    crate::timeline::seg_group(ui, &[acc], &[false]);
    let aresp = crate::timeline::seg_menu_button(ui, acc, tx("Accordi", "Chords"), 70);
    egui::Popup::menu(&aresp).show(|ui| {
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        if chords_menu(app, ui, rid) {
            ui.close();
        }
    });
    p.text(o + vec2(102.0, y + 12.5), Align2::LEFT_CENTER, tx("Preset:", "Preset:"), FontId::proportional(13.0), Color32::from_gray(0xa6));
    let presets = presets_for(sp.kind, &sp.style);
    let cur = if sp.preset.is_empty() || sp.preset == "Backbeat" { presets[0].to_string() } else { sp.preset.clone() };
    let presp = ch::popup_button(ui, at(148.0, y, 296.0, 23.0), &cur, "sp_preset");
    egui::Popup::menu(&presp).show(|ui| {
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        changed |= preset_menu(app, ui, &mut sp, &presets, &cur);
    });
    // Strumenti «Clic sinistro» (Puntatore) e «Comando-clic» (Matita) a 557.
    let tr = [at(557.0, y, 44.0, 23.0), at(601.0, y, 43.0, 23.0)];
    let (mut lt, mut ct) = app.sp_tools;
    crate::timeline::seg_group(ui, &tr, &[false, false]);
    ui.scope_builder(egui::UiBuilder::new().max_rect(tr[0]), |ui| {
        crate::timeline::tool_picker(ui, &mut lt, &SP_TOOLS, tx("Strumento “Clic sinistro”", "Left-click Tool"));
    });
    ui.scope_builder(egui::UiBuilder::new().max_rect(tr[1]), |ui| {
        crate::timeline::tool_picker(ui, &mut ct, &SP_TOOLS, tx("Strumento “Comando-clic”", "Command-click Tool"));
    });
    app.sp_tools = (lt, ct);
    // Allinea (819 e menu 867 × 201), Zoom orizzontale automatico (1074), Zoom orizzontale (1138).
    p.text(o + vec2(819.0, y + 11.5), Align2::LEFT_CENTER, tx("Allinea:", "Snap:"), FontId::proportional(13.0), Color32::from_gray(0xd8));
    let sresp = ch::popup_button(ui, at(867.0, y - 1.0, 201.0, 23.0), &app.sp_snap.value.label(), "sp_snap");
    egui::Popup::menu(&sresp).show(|ui| ch::snap_items(ui, &mut app.sp_snap));
    if ch::toggle(ui, at(1074.0, y - 1.0, 37.0, 23.0), app.sp_auto_zoom, ch::SEG_ON, true, "sp_autozoom", tx("Zoom orizzontale automatico", "Horizontal Auto Zoom"), ch::ic_autozoom_h) {
        app.sp_auto_zoom = !app.sp_auto_zoom;
    }
    let zbox = at(1118.0, y - 1.0, 76.0, 23.0);
    p.rect_filled(zbox, CornerRadius::same(5), Color32::from_rgb(0x3c, 0x3c, 0x3c));
    crate::widgets::paint_glyph(&p, pos2(zbox.left() + 9.5, zbox.center().y), crate::widgets::Glyph::ArrowsH, Color32::from_gray(0xb0));
    let mut hz = app.sp_hzoom;
    if crate::timeline::zoom_slider(ui, at(1138.0, geo::BAR_Y + 6.0, 49.0, 25.0), &mut hz, "sp_hz").on_hover_text(tx("Zoom orizzontale", "Horizontal Zoom")).changed() {
        app.sp_hzoom = hz;
        app.sp_auto_zoom = false;
    }

    // --- Righello, striscia e corsia della regione ------------------------------------------
    let lane_w = full.width() - geo::LANE_L - geo::LANE_R;
    // Zoom automatico: la regione riempie la vista; altrimenti 40…400 pt per battuta.
    let ppb = if app.sp_auto_zoom { lane_w / (region.length.max(1) as f32 / tpb.max(1) as f32) } else { 40.0 * 10f32.powf(app.sp_hzoom) };
    let view_start = if app.sp_auto_zoom { region.start } else { region.start.saturating_sub(0) };
    let tx_of = |t: u64| o.x + geo::LANE_L + (t as f32 - view_start as f32) / tpb.max(1) as f32 * ppb;
    let ruler = at(0.0, geo::RULER_Y, full.width(), geo::STRIP_Y - geo::RULER_Y);
    let painter = ui.painter_at(Rect::from_min_max(pos2(full.left(), o.y + geo::RULER_Y), pos2(full.right(), o.y + geo::LOWER_Y)));
    painter.rect_filled(ruler, 0.0, col::RULER);
    painter.line_segment([ruler.left_top() + vec2(0.0, 0.5), ruler.right_top() + vec2(0.0, 0.5)], Stroke::new(1.0, Color32::from_rgb(0x2d, 0x2d, 0x2d)));
    if app.project.loop_enabled || app.project.loop_end > app.project.loop_start {
        let c = Rect::from_min_max(pos2(tx_of(app.project.loop_start), ruler.top() + 1.0), pos2(tx_of(app.project.loop_end), ruler.bottom() - 1.0));
        painter.rect_filled(c, 0.0, if app.project.loop_enabled { theme::CYCLE } else { col::RULER_CYCLE });
    }
    let bars = (full.width() / ppb.max(1.0)).ceil() as u64 + 1;
    let first_bar = view_start / tpb.max(1);
    for b in first_bar..first_bar + bars {
        let x = tx_of(b * tpb);
        painter.line_segment([pos2(x, ruler.top() + 1.0), pos2(x, ruler.bottom())], Stroke::new(1.0, Color32::from_gray(0x76)));
        painter.text(pos2(x + 2.0, ruler.top() + 11.5), Align2::LEFT_CENTER, (b + 1).to_string(), FontId::proportional(13.0), Color32::from_gray(0xd8));
    }
    painter.line_segment([ruler.left_bottom() - vec2(0.0, 0.5), ruler.right_bottom() - vec2(0.0, 0.5)], Stroke::new(1.0, Color32::BLACK));
    let strip = at(0.0, geo::STRIP_Y, full.width(), geo::LANE_Y - geo::STRIP_Y);
    let lane = at(0.0, geo::LANE_Y, full.width(), geo::SCROLL_Y - geo::LANE_Y);
    painter.rect_filled(strip, 0.0, Color32::from_rgb(0x2b, 0x2b, 0x2b));
    painter.rect_filled(lane, 0.0, Color32::from_rgb(0x2b, 0x2b, 0x2b));
    let (rx0, rx1) = (tx_of(region.start), tx_of(region.end()));
    let sr = Rect::from_min_max(pos2(rx0, strip.top()), pos2(rx1, strip.bottom()));
    painter.rect_filled(sr, 0.0, col::STRIP);
    let beat = tpb / app.project.sig_at(region.start).0.max(1) as u64;
    let mut t = region.start;
    while t < region.end() && beat > 0 {
        let x = tx_of(t);
        let h = if (t - region.start) % tpb == 0 { strip.height() } else { 5.0 };
        painter.line_segment([pos2(x, strip.bottom() - h), pos2(x, strip.bottom())], Stroke::new(1.0, Color32::from_rgb(0xc8, 0xbc, 0x90)));
        t += beat;
    }
    // Pulsante ▶ dell'anteprima (AX: 16,99 16 × 13) e nome della regione.
    let pb = Rect::from_min_size(pos2(rx0 + 7.0, strip.top() + 3.0), vec2(16.0, 13.0));
    painter.rect_stroke(pb, CornerRadius::same(2), Stroke::new(1.0, Color32::from_rgb(0x5a, 0x50, 0x2a)), StrokeKind::Inside);
    let on = app.sp_preview.is_some();
    painter.add(egui::Shape::convex_polygon(vec![pb.center() + vec2(-2.5, -3.5), pb.center() + vec2(3.5, 0.0), pb.center() + vec2(-2.5, 3.5)], if on { Color32::from_rgb(0x1a, 0x82, 0xfb) } else { Color32::from_rgb(0x5a, 0x50, 0x2a) }, Stroke::NONE));
    if ui.interact(pb, Id::unique("sp_play"), Sense::click()).on_hover_text(tx("Riproduci la regione (ciclo e assolo)", "Play Region (Cycle and Solo)")).clicked() {
        toggle_preview(app, rid);
    }
    painter.text(pos2(rx0 + 28.0, strip.center().y), Align2::LEFT_CENTER, &region.name, FontId::proportional(12.5), Color32::from_rgb(0x5a, 0x4a, 0x00));
    // Regione: fondo oro, linee in alto (#7f795f) e in basso (#fff2bf), colpi.
    let rr = Rect::from_min_max(pos2(rx0, lane.top()), pos2(rx1, lane.bottom()));
    painter.rect_filled(rr, 0.0, col::REGION);
    painter.line_segment([rr.left_top() + vec2(0.0, 0.5), rr.right_top() + vec2(0.0, 0.5)], Stroke::new(1.0, col::REGION_LINE));
    painter.line_segment([rr.left_bottom() - vec2(0.0, 1.5), rr.right_bottom() - vec2(0.0, 1.5)], Stroke::new(1.0, col::STRIP));
    paint_hits(&painter, &region, &sp, rr, |t| tx_of(region.start + t));
    // Accordi della regione (in basso nella regione) quando la regione li segue.
    if follows_region_chords(&region) {
        for (t, _, name) in &region.p.chords {
            painter.text(pos2(tx_of(region.start + t) + 3.0, rr.bottom() - 8.0), Align2::LEFT_CENTER, name, FontId::proportional(11.0), Color32::BLACK);
        }
    }
    // Strumenti nella corsia: Forbici divide, Gomma elimina, Puntatore seleziona.
    let lresp = ui.interact(rr, Id::unique("sp_lane"), Sense::click());
    if lresp.clicked() {
        let cmd = ui.input(|i| i.modifiers.command);
        let tool = if cmd { app.sp_tools.1 } else { app.sp_tools.0 };
        if let Some(pp) = lresp.interact_pointer_pos() {
            let tick = region.start + ((pp.x - rx0) / ppb * tpb as f32).max(0.0) as u64;
            sp_lane_tool(app, track_id, rid, tool, tick);
        }
    }
    // Barra di scorrimento (AX: 167…184, cursore #5b5b5b).
    let sb = at(0.0, geo::SCROLL_Y, full.width(), geo::LOWER_Y - geo::SCROLL_Y);
    painter.rect_filled(sb, 0.0, col::SCROLL);
    painter.line_segment([sb.left_top() + vec2(0.0, 0.5), sb.right_top() + vec2(0.0, 0.5)], Stroke::new(1.0, Color32::BLACK));
    let content = app.project.end_tick().max(region.end()).max(1) as f32;
    let frac = ((full.width() / ppb) * tpb as f32 / content).clamp(0.03, 1.0);
    let k0 = (view_start as f32 / content).clamp(0.0, 1.0 - frac);
    let knob = Rect::from_min_size(pos2(sb.left() + 2.0 + k0 * (sb.width() - 4.0), sb.top() + 1.5), vec2(frac * (sb.width() - 4.0), 14.0));
    painter.rect_filled(knob, CornerRadius::same(7), Color32::from_rgb(0x5b, 0x5b, 0x5b));

    // --- Pannello inferiore -------------------------------------------------------------------
    let lower = Rect::from_min_max(o + vec2(0.0, geo::LOWER_Y), full.max);
    p.rect_filled(lower, 0.0, col::LOWER);
    p.line_segment([lower.left_top() - vec2(0.0, 0.5), lower.right_top() - vec2(0.0, 0.5)], Stroke::new(1.0, Color32::from_rgb(0x1f, 0x1f, 0x1f)));
    // Schede (gruppo #404040, scelta #5c5c5c): Principale, Dettagli, [LFO, Slide, Inviluppo], Manuale.
    let tabs = crate::spviews::tabs_for(&sp);
    if !tabs.iter().any(|t| t.0 == app.sp_tab) {
        app.sp_tab = 0;
    }
    let trs = crate::spviews::tab_rects(ui, o, &tabs);
    let group = trs[0].union(*trs.last().unwrap());
    p.rect_filled(group, CornerRadius::same(6), Color32::from_rgb(0x40, 0x40, 0x40));
    let cur_i = tabs.iter().position(|t| t.0 == app.sp_tab).unwrap_or(0);
    for (i, ((k, l), r)) in tabs.iter().zip(trs.iter()).enumerate() {
        let sel = app.sp_tab == *k;
        if sel {
            p.rect_filled(r.shrink(2.0), CornerRadius::same(5), Color32::from_rgb(0x5c, 0x5c, 0x5c));
        } else if i > 0 && cur_i + 1 != i {
            p.line_segment([pos2(r.left() + 0.5, r.top() + 5.0), pos2(r.left() + 0.5, r.bottom() - 5.0)], Stroke::new(1.0, Color32::from_rgb(0x55, 0x55, 0x55)));
        }
        p.text(r.center(), Align2::CENTER_CENTER, *l, if sel { crate::newtrack::bold(13.0) } else { FontId::proportional(13.0) }, if sel { Color32::WHITE } else { Color32::from_gray(0xc8) });
        if ui.interact(*r, Id::unique(("sp_tab", *k)), Sense::click()).clicked() {
            app.sp_tab = *k;
        }
    }
    // Pulsante Session Player: tipo, stile e illustrazione (apre la finestra del musicista).
    let (px, py, pw, ph) = geo::PLAYER;
    let pr = at(px, py, pw, ph);
    let presp2 = ui.interact(pr, Id::unique("sp_player"), Sense::click()).on_hover_text(tx("Scegli musicista e stile", "Choose Player and Style"));
    p.text(pos2(pr.center().x, pr.top() + 8.0), Align2::CENTER_CENTER, player_name(&sp), FontId::proportional(13.0), col::LABEL);
    p.text(pos2(pr.center().x, pr.top() + 26.0), Align2::CENTER_CENTER, style_label(sp.kind, &sp.style), FontId::proportional(13.0), col::GOLD);
    let cc = pos2(pr.center().x, o.y + 342.0);
    p.circle_filled(cc, 61.0, col::ILLU);
    paint_player_big(&p, cc, sp.kind);
    egui::Popup::menu(&presp2).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        changed |= player_dialog(app, ui, track_id, &mut sp);
    });
    let (gx, gy, gw, gh) = geo::REGEN;
    let gr = at(gx, gy, gw, gh);
    let gresp = ui.interact(gr, Id::unique("sp_regen"), Sense::click());
    p.rect_filled(gr, CornerRadius::same(5), if gresp.is_pointer_button_down_on() { Color32::from_gray(0x5a) } else { col::BAR });
    p.text(gr.center(), Align2::CENTER_CENTER, tx("Rigenera", "Regenerate"), FontId::proportional(13.0), Color32::from_gray(0xe0));
    if gresp.clicked() {
        sp.seed = sp.seed.wrapping_add(1);
        changed = true;
    }
    // Cursori Complessità e Intensità.
    for (k, (sx, sw)) in geo::SLIDERS.iter().enumerate() {
        let v = if k == 0 { &mut sp.complexity } else { &mut sp.loudness };
        let cx = o.x + sx + sw / 2.0;
        p.text(pos2(cx, o.y + 251.0), Align2::CENTER_CENTER, if k == 0 { tx("Complessità", "Complexity") } else { tx("Intensità", "Intensity") }, FontId::proportional(13.0), col::LABEL);
        let top = o.y + geo::SLIDER_TOP;
        let bot = o.y + geo::SLIDER_BOTTOM;
        let hy = slider_y(o.y, *v);
        p.line_segment([pos2(cx, top), pos2(cx, hy)], Stroke::new(2.0, col::TRACK));
        p.line_segment([pos2(cx, hy), pos2(cx, bot)], Stroke::new(2.0, col::GOLD));
        let hr = Rect::from_center_size(pos2(cx, hy), vec2(28.0, 11.0));
        p.rect_filled(hr, CornerRadius::same(4), Color32::from_rgb(0x5b, 0x5b, 0x5b));
        p.line_segment([pos2(cx - 4.0, hy), pos2(cx + 4.0, hy)], Stroke::new(1.0, col::GOLD));
        let resp = ui.interact(Rect::from_min_max(pos2(cx - 16.0, top - 6.0), pos2(cx + 16.0, bot + 6.0)), Id::unique(("sp_vs", k)), Sense::click_and_drag());
        if let Some(pp) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
            *v = ((bot - pp.y) / (bot - top)).clamp(0.0, 1.0);
            changed = true;
        }
        if resp.double_clicked() {
            *v = 0.5;
            changed = true;
        }
    }
    // Riquadro: lato sinistro #212121, destro #262626.
    let (qx, qy, qw, qh) = geo::PANEL;
    let panel = at(qx, qy, qw, qh);
    p.rect_filled(panel, CornerRadius::same(10), col::PANEL_L);
    if app.sp_tab != 2 {
        p.rect_filled(Rect::from_min_max(pos2(o.x + geo::PANEL_SPLIT_X, panel.top()), panel.max), CornerRadius { nw: 0, sw: 0, ne: 10, se: 10 }, col::PANEL_R);
    }
    p.rect_stroke(panel, CornerRadius::same(10), Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x36)), StrokeKind::Inside);
    let left = Rect::from_min_max(panel.min + vec2(1.0, 1.0), pos2(o.x + geo::PANEL_SPLIT_X, panel.bottom() - 1.0));
    let right = Rect::from_min_max(pos2(o.x + geo::PANEL_SPLIT_X, panel.top()), panel.max);
    match app.sp_tab {
        0 => {
            if sp.kind == K::Drummer {
                changed |= drummer_main(app, ui, o, &mut sp, tpb, track_id);
            } else {
                changed |= crate::spviews::main_view(app, ui, o, &mut sp, tpb, track_id);
            }
            changed |= fills_and_swing_at(ui, o, &mut sp);
        }
        1 => changed |= crate::spviews::details_view(ui, o, &mut sp),
        3 => changed |= crate::spviews::lfo_view(ui, o, &mut sp),
        4 => changed |= crate::spviews::slides_view(ui, o, &mut sp),
        5 => changed |= crate::spviews::envelope_view(app, ui, o, &mut sp, tpb, track_id),
        _ => changed |= crate::spviews::manual_view(app, ui, o, &mut sp),
    }
    let _ = left;
    let _ = right;
    if app.kfocus == "piano" {
        ch::focus_frame(ui, full);
    }
    if changed {
        generate_region(app, rid, &sp);
    }
    save_preset_dialog(app, ui.ctx(), rid);
}

/// Strumenti del menu dell'editor Session Player (ipotesi: nessun dump del menu).
pub const SP_TOOLS: [crate::app::Tool; 6] = [crate::app::Tool::Pointer, crate::app::Tool::Pencil, crate::app::Tool::Eraser, crate::app::Tool::Scissors, crate::app::Tool::Glue, crate::app::Tool::Mute];

/// Clic nella corsia della regione con lo strumento scelto.
pub fn sp_lane_tool(app: &mut SonoraApp, track: u64, rid: u64, tool: crate::app::Tool, tick: u64) {
    use crate::app::Tool;
    match tool {
        Tool::Scissors => {
            // Allinea «Battito»: il taglio cade sul battito precedente.
            let tpb = app.project.ticks_per_bar();
            let beat = (tpb / app.project.sig_at(tick).0.max(1) as u64).max(1);
            let at = if app.sp_snap.on { tick - tick % beat } else { tick };
            app.split_region(rid, at);
        }
        Tool::Eraser => {
            if let Some(t) = app.project.track_mut(track) {
                t.regions.retain(|g| g.id != rid);
            }
            app.clear_region_selection();
        }
        Tool::Mute => {
            if let Some(g) = app.region_mut(rid) {
                g.muted = !g.muted;
            }
        }
        Tool::Glue => app.glue_regions(rid),
        _ => app.select_region(track, rid),
    }
}

/// Colpi nella corsia: piatti come linea con le punte di freccia in alto, cassa e rullante come
/// triangoli in basso (PNG).
fn paint_hits(p: &egui::Painter, region: &engine::Region, sp: &SessionPlayerParams, rr: Rect, x: impl Fn(u64) -> f32) {
    let fg = col::STRIP;
    let y1 = rr.top() + 12.0;
    let y2 = rr.top() + 32.0;
    if sp.kind == K::Drummer {
        p.line_segment([pos2(rr.left() + 2.0, y1), pos2(rr.right() - 2.0, y1)], Stroke::new(1.0, fg));
        for n in &region.notes {
            let nx = x(n.start);
            let s = 2.5 + n.velocity as f32 / 127.0 * 4.5;
            if matches!(n.pitch, 42 | 44 | 46 | 49 | 51 | 52 | 53 | 55 | 57 | 59) {
                p.add(egui::Shape::convex_polygon(vec![pos2(nx - s * 1.4, y1 - s * 0.7), pos2(nx, y1), pos2(nx - s * 1.4, y1 + s * 0.7)], fg, Stroke::NONE));
            } else {
                p.add(egui::Shape::convex_polygon(vec![pos2(nx, y2 - s * 1.3), pos2(nx + s * 1.5, y2), pos2(nx, y2 + s * 1.3)], fg, Stroke::NONE));
            }
        }
    } else {
        for n in &region.notes {
            let y = rr.bottom() - 6.0 - (n.pitch as f32 - 24.0).clamp(0.0, 72.0) / 72.0 * (rr.height() - 12.0);
            p.line_segment([pos2(x(n.start), y), pos2(x(n.start + n.length), y)], Stroke::new(2.0, fg));
        }
    }
}

/// Illustrazione grande del musicista (cerchio di 61 pt, tratto oro; originale di Sonora).
fn paint_player_big(p: &egui::Painter, c: Pos2, kind: K) {
    let s = Stroke::new(1.6, col::GOLD);
    let d = Stroke::new(1.0, col::GOLD.gamma_multiply(0.5));
    match kind {
        K::Drummer => {
            // Cassa in basso, due tom, timpano, piatti e charleston.
            p.circle_stroke(c + vec2(0.0, 36.0), 34.0, s);
            p.circle_stroke(c + vec2(0.0, 36.0), 28.0, d);
            for dx in [-22.0f32, 22.0] {
                let r = Rect::from_center_size(c + vec2(dx, -14.0), vec2(36.0, 22.0));
                p.rect_stroke(r, 3.0, s, StrokeKind::Middle);
                p.line_segment([r.left_top() + vec2(0.0, 5.0), r.right_top() + vec2(0.0, 5.0)], d);
            }
            p.line_segment([c + vec2(-60.0, -40.0), c + vec2(-20.0, -46.0)], Stroke::new(2.4, col::GOLD));
            p.line_segment([c + vec2(-40.0, -43.0), c + vec2(-40.0, 30.0)], d);
            p.line_segment([c + vec2(34.0, -4.0), c + vec2(58.0, -4.0)], Stroke::new(2.4, col::GOLD));
            p.line_segment([c + vec2(46.0, -4.0), c + vec2(46.0, 40.0)], d);
            p.rect_stroke(Rect::from_min_max(c + vec2(30.0, 12.0), c + vec2(60.0, 32.0)), 3.0, s, StrokeKind::Middle);
        }
        _ => paint_player(p, c, kind),
    }
}

/// Riga di 16 puntini (gruppi di 4 separati da una barretta): pieni = colpi forti, oro scuro =
/// colpi deboli, piccoli grigi = vuoti. Passo 12, gruppo 57 (PNG).
fn paint_dots(p: &egui::Painter, x0: f32, y: f32, hits: &[(u64, u8)], bar: u64, row: u8) {
    for k in 0..16u64 {
        let x = x0 + (k % 4) as f32 * 12.0 + (k / 4) as f32 * 57.0;
        if k % 4 == 0 && k > 0 {
            p.line_segment([pos2(x - 10.0, y - 6.0), pos2(x - 10.0, y + 6.0)], Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44)));
        }
        let v = hits.iter().filter(|h| h.1 == row && h.0 * 16 / bar.max(1) == k).map(|h| h.0).count();
        let vel = hits.iter().any(|h| h.1 == row + 100 && h.0 * 16 / bar.max(1) == k);
        if v > 0 && vel {
            p.circle_filled(pos2(x, y), 4.0, col::GOLD);
        } else if v > 0 {
            p.circle_filled(pos2(x, y), 4.0, col::GOLD_DIM);
        } else {
            p.circle_filled(pos2(x, y), 1.6, col::DOT_OFF);
        }
    }
}

/// Colpi della prima battuta: (posizione, riga) e (posizione, riga + 100) per gli accenti.
fn preview_rows(sp: &SessionPlayerParams, tpb: u64, row_of: impl Fn(u8) -> Option<u8>) -> Vec<(u64, u8)> {
    let mut v = Vec::new();
    for n in generate_notes(sp, 1, tpb, tpb, &[], 0) {
        if let Some(r) = row_of(n.pitch) {
            v.push((n.start, r));
            if n.velocity >= 90 {
                v.push((n.start, r + 100));
            }
        }
    }
    v
}

/// Icone dei pezzi del kit (charleston, piatto, tom, cassa, rullante), oro se attivi.
fn kit_icon(p: &egui::Painter, c: Pos2, kind: u8, on: bool) {
    let colr = if on { col::GOLD } else { Color32::from_gray(0x6e) };
    let s = Stroke::new(1.5, colr);
    match kind {
        0 => {
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-13.0, 1.0), c + vec2(-3.0, -3.0), c + vec2(3.0, -3.0), c + vec2(13.0, 1.0)], colr, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-13.0, 4.0), c + vec2(13.0, 4.0), c + vec2(10.0, 7.0), c + vec2(-10.0, 7.0)], colr, Stroke::NONE));
            p.line_segment([c + vec2(0.0, -9.0), c + vec2(0.0, -3.0)], s);
        }
        1 => {
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-13.0, 4.0), c + vec2(-4.0, -4.0), c + vec2(13.0, -6.0), c + vec2(6.0, 3.0)], colr, Stroke::NONE));
        }
        2 => {
            let r = Rect::from_center_size(c, vec2(14.0, 18.0));
            p.rect_stroke(r, 3.0, s, StrokeKind::Middle);
            for y in [-4.0f32, 0.0, 4.0] {
                p.line_segment([pos2(r.left(), c.y + y), pos2(r.right(), c.y + y)], Stroke::new(0.8, colr));
            }
            p.line_segment([r.left_bottom(), r.left_bottom() + vec2(-2.0, 4.0)], s);
            p.line_segment([r.right_bottom(), r.right_bottom() + vec2(2.0, 4.0)], s);
        }
        3 => {
            p.circle_stroke(c + vec2(0.0, -2.0), 10.0, s);
            p.circle_filled(c + vec2(0.0, -2.0), 3.0, colr);
            p.line_segment([c + vec2(0.0, 1.0), c + vec2(0.0, 12.0)], Stroke::new(2.0, colr));
            p.line_segment([c + vec2(-6.0, 12.0), c + vec2(6.0, 12.0)], s);
        }
        _ => {
            let r = Rect::from_center_size(c, vec2(24.0, 14.0));
            p.rect_stroke(r, 4.0, s, StrokeKind::Middle);
            p.line_segment([r.left_top() + vec2(0.0, 3.0), r.right_top() + vec2(0.0, 3.0)], s);
            for k in 0..5 {
                let x = r.left() + 3.0 + k as f32 * 4.5;
                p.line_segment([pos2(x, r.top() + 4.0), pos2(x, r.bottom())], Stroke::new(0.8, colr));
            }
        }
    }
}

/// Vista Principale del Drummer: pezzi del kit, pulsanti dei motivi con i puntini, «Segui».
fn drummer_main(app: &mut SonoraApp, ui: &mut Ui, o: Pos2, sp: &mut SessionPlayerParams, tpb: u64, track_id: u64) -> bool {
    let p = ui.painter().clone();
    let mut changed = false;
    p.line_segment([pos2(o.x + geo::PANEL.0 + 1.0, o.y + geo::PANEL_SPLIT_Y), pos2(o.x + geo::PANEL_SPLIT_X, o.y + geo::PANEL_SPLIT_Y)], Stroke::new(1.0, Color32::from_rgb(0x2e, 0x2e, 0x2e)));
    let tips = [tx("Charleston", "Hi-Hat"), tx("Piatti", "Cymbals"), "Tom"];
    for (k, (x, y)) in geo::CYM.iter().enumerate() {
        let r = Rect::from_min_size(o + vec2(*x, *y), vec2(32.0, 32.0));
        kit_icon(&p, r.center(), k as u8, sp.d.cymbals[k]);
        if ui.interact(r, Id::unique(("sp_cym", k)), Sense::click()).on_hover_text(tips[k]).clicked() {
            sp.d.cymbals[k] = !sp.d.cymbals[k];
            changed = true;
        }
    }
    let mut kick = sp.pieces.iter().any(|(n, b)| n == "Kick" && *b);
    let mut snare = sp.pieces.iter().any(|(n, b)| n == "Snare" && *b);
    for (k, (x, y)) in geo::KICK.iter().enumerate() {
        let r = Rect::from_min_size(o + vec2(*x, *y), vec2(32.0, 32.0));
        let v = if k == 0 { &mut kick } else { &mut snare };
        kit_icon(&p, r.center(), 3 + k as u8, *v);
        if ui.interact(r, Id::unique(("sp_kick", k)), Sense::click()).on_hover_text(if k == 0 { tx("Cassa", "Kick") } else { tx("Rullante", "Snare") }).clicked() {
            *v = !*v;
            set_piece(sp, if k == 0 { "Kick" } else { "Snare" }, *v);
            changed = true;
        }
    }
    // Pulsanti dei motivi: numero nel cerchio e puntini; un clic apre la finestra dei motivi.
    for which in 0..2u8 {
        let (x, y, w, h) = if which == 0 { geo::PAT1 } else { geo::PAT2 };
        let r = Rect::from_min_size(o + vec2(x, y), vec2(w, h));
        let resp = ui.interact(r, Id::unique(("sp_pat", which)), Sense::click()).on_hover_text(tx("Motivi", "Patterns"));
        if resp.hovered() {
            p.rect_filled(r, CornerRadius::same(6), Color32::from_white_alpha(6));
        }
        let n = if which == 0 { sp.d.cym_pattern } else { sp.d.kick_pattern };
        let cy = o.y + if which == 0 { 278.0 } else { 384.0 };
        p.circle_filled(pos2(o.x + 592.0, cy), 9.0, Color32::from_rgb(0x3a, 0x38, 0x2c));
        p.text(pos2(o.x + 592.0, cy), Align2::CENTER_CENTER, n.to_string(), FontId::proportional(12.0), col::GOLD);
        if which == 0 {
            let hits = preview_rows(sp, tpb, |pt| matches!(pt, 42 | 44 | 46 | 51 | 49 | 45 | 47 | 48 | 50).then_some(0));
            paint_dots(&p, o.x + 620.0, o.y + 278.0, &hits, tpb, 0);
        } else {
            let hits = preview_rows(sp, tpb, |pt| match pt {
                37..=40 => Some(0),
                35 | 36 => Some(1),
                _ => None,
            });
            paint_dots(&p, o.x + 620.0, o.y + 377.0, &hits, tpb, 0);
            paint_dots(&p, o.x + 620.0, o.y + 391.0, &hits, tpb, 1);
            let label = tx("Segui:", "Follow:");
            p.text(o + vec2(617.0, 408.0), Align2::LEFT_CENTER, label, FontId::proportional(12.5), col::LABEL);
            let fw = ui.fonts_mut(|f| f.layout_no_wrap(label.to_string(), FontId::proportional(12.5), Color32::WHITE).size().x);
            let what = follow_label(app, sp);
            p.text(o + vec2(617.0 + fw + 4.0, 408.0), Align2::LEFT_CENTER, what, FontId::proportional(12.5), col::GOLD);
        }
        egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            changed |= patterns_dialog(app, ui, sp, which, tpb, track_id);
        });
    }
    changed
}

/// Testo di «Segui:» (ritmo degli accordi, una traccia o niente).
pub(crate) fn follow_label(app: &SonoraApp, sp: &SessionPlayerParams) -> String {
    let track = sp.follow_track.and_then(|t| app.project.track(t)).map(|t| t.name.clone());
    match (sp.d.follow_chords_rhythm, track) {
        (true, Some(t)) => engine::tf!("ritmo accordi, {t}", "chord rhythm, {t}"),
        (true, None) => tx("ritmo accordi", "chord rhythm").into(),
        (false, Some(t)) => t,
        (false, None) => tx("Non attivo", "Off").into(),
    }
}

/// Finestra dei motivi (manuale p. 411): 8 motivi con i puntini; per cassa e rullante anche
/// «Segui ritmo di» con l'interruttore Accordi e il menu Traccia (manuale p. 433).
pub(crate) fn patterns_dialog(app: &SonoraApp, ui: &mut Ui, sp: &mut SessionPlayerParams, which: u8, tpb: u64, track_id: u64) -> bool {
    let mut changed = false;
    ui.set_min_width(300.0);
    ui.label(RichText::new(tx("Motivi", "Patterns")).strong());
    for n in 1..=8u8 {
        let mut t = sp.clone();
        if which == 0 {
            t.d.cym_pattern = n;
        } else {
            t.d.kick_pattern = n;
        }
        let cur = if which == 0 { sp.d.cym_pattern } else { sp.d.kick_pattern };
        let (r, resp) = ui.allocate_exact_size(vec2(290.0, 22.0), Sense::click());
        if cur == n {
            ui.painter().rect_filled(r, 4.0, Color32::from_white_alpha(18));
        }
        ui.painter().text(r.left_center() + vec2(12.0, 0.0), Align2::CENTER_CENTER, n.to_string(), FontId::proportional(12.0), col::GOLD);
        if sp.kind != K::Drummer {
            // Bass e Keyboard: accenti principali (chiari) e probabili (scuri) del motivo.
            crate::spviews::paint_pattern_dots(ui.painter(), r.left() + 34.0, r.center().y, &crate::spstyle::PATTERNS[n as usize - 1]);
        } else {
            let hits = if which == 0 {
                preview_rows(&t, tpb, |pt| matches!(pt, 42 | 44 | 46 | 51 | 49).then_some(0))
            } else {
                preview_rows(&t, tpb, |pt| matches!(pt, 35..=40).then_some(0))
            };
            paint_dots(ui.painter(), r.left() + 34.0, r.center().y, &hits, tpb, 0);
        }
        if resp.clicked() {
            if which == 0 {
                sp.d.cym_pattern = n;
            } else {
                sp.d.kick_pattern = n;
            }
            // Scegliere un motivo predefinito spegne il motivo manuale (manuale p. 430).
            sp.d.manual.clear();
            changed = true;
        }
    }
    // Interruttori della finestra dei motivi (manuale pp. 415, 422, 429).
    let sw = |ui: &mut Ui, text: &str, v: &mut bool, id: &str| -> bool {
        let (r, _) = ui.allocate_exact_size(vec2(290.0, 24.0), Sense::hover());
        crate::spviews::switch(ui, r, text, v, id)
    };
    if which == 1 && sp.kind == K::Drummer && (sp.style == "Pop Brush" || sp.style == "Roots Brush") {
        ui.separator();
        let l = if sp.style == "Roots Brush" { "Brush Sweep" } else { "Brush Taps" };
        changed |= sw(ui, l, &mut sp.d.x.brush, "brush");
    }
    if sp.kind == K::KeyboardPlayer && sp.style == "Block Chords" {
        ui.separator();
        changed |= sw(ui, tx("Ottavi costanti", "Steady 8ths"), &mut sp.d.x.steady_8ths, "steady8");
    }
    if sp.kind == K::BassPlayer && sp.style == "Sequenced Bass" {
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(tx("Aggiungi note", "Add Notes"));
            for (k, l) in [(0u8, tx("Non attivo", "Off")), (1, tx("Ottavi", "8ths")), (2, tx("Sedicesimi", "16ths"))] {
                if crate::theme::sel_label(ui, sp.d.x.add_notes == k, l).clicked() {
                    sp.d.x.add_notes = k;
                    changed = true;
                }
            }
        });
    }
    if which == 1 {
        ui.separator();
        ui.label(RichText::new(tx("Segui ritmo di", "Follow Rhythm Of")).strong());
        let percussion = style_of(sp.kind, &sp.style).is_some_and(|s| s.group == 2) && sp.kind == K::Drummer;
        // Nota del manuale: per i percussionisti non ci sono né Accordi né Traccia.
        ui.add_enabled_ui(!percussion, |ui| {
            if crate::theme::sel_label(ui, sp.d.follow_chords_rhythm, tx("Accordi", "Chords")).clicked() {
                sp.d.follow_chords_rhythm = !sp.d.follow_chords_rhythm;
                changed = true;
            }
            let cur = sp.follow_track.and_then(|t| app.project.track(t)).map(|t| t.name.clone()).unwrap_or_else(|| tx("Nessuna", "None").into());
            crate::theme::menu_btn(ui, engine::tf!("Traccia: {cur}", "Track: {cur}"), |ui| {
                if crate::theme::sel_label(ui, sp.follow_track.is_none(), tx("Nessuna", "None")).clicked() {
                    sp.follow_track = None;
                    changed = true;
                    ui.close();
                }
                for t in app.project.tracks.iter().filter(|t| t.id != track_id) {
                    if crate::theme::sel_label(ui, sp.follow_track == Some(t.id), &t.name).clicked() {
                        sp.follow_track = Some(t.id);
                        changed = true;
                        ui.close();
                    }
                }
            });
        });
    }
    changed
}

/// Finestra del pulsante Session Player (manuale p. 407): menu Tipo, «Cambia patch» e stili.
fn player_dialog(app: &mut SonoraApp, ui: &mut Ui, track_id: u64, sp: &mut SessionPlayerParams) -> bool {
    let mut changed = false;
    ui.set_min_width(260.0);
    ui.horizontal(|ui| {
        ui.label(tx("Tipo:", "Type:"));
        for (k, l) in [(K::Drummer, "Drummer"), (K::BassPlayer, "Bass Player"), (K::KeyboardPlayer, "Keyboard Player")] {
            if crate::theme::sel_label(ui, sp.kind == k, l).clicked() && sp.kind != k {
                sp.kind = k;
                sp.style = default_style(k).into();
                sp.pieces = default_pieces(sp);
                apply_group(sp);
                apply_preset(sp, presets_for(k, &sp.style)[0]);
                changed = true;
            }
        }
    });
    if crate::theme::sel_label(ui, app.sp_change_patch, tx("Cambia patch", "Change Patch")).on_hover_text(tx("Cambiando stile o musicista si carica la patch dello stile su tutta la traccia", "Changing style or player loads the style's patch for the whole track")).clicked() {
        app.sp_change_patch = !app.sp_change_patch;
    }
    ui.separator();
    let mut style = sp.style.clone();
    if style_menu(ui, sp.kind, &mut style) {
        sp.style = style;
        apply_group(sp);
        if !app.sp_keep_settings {
            apply_preset(sp, presets_for(sp.kind, &sp.style)[0]);
        }
        changed = true;
    }
    if changed && app.sp_change_patch {
        apply_patch(app, track_id, sp);
    }
    changed
}

/// «Cambia patch»: la traccia prende lo strumento dello stile (nome e tipo di strumento).
pub fn apply_patch(app: &mut SonoraApp, track_id: u64, sp: &SessionPlayerParams) {
    if let Some(t) = app.project.track_mut(track_id) {
        t.name = instrument_name(sp.kind, &sp.style).into();
        t.no_transpose = sp.kind == K::Drummer;
        let want_drums = sp.kind == K::Drummer;
        let is_drums = matches!(t.instrument, engine::Instrument::Drums(_));
        if want_drums != is_drums && !matches!(t.instrument, engine::Instrument::Plugin(_)) {
            t.instrument = if want_drums { engine::Instrument::Drums(Default::default()) } else { engine::Instrument::Synth(Default::default()) };
        }
    }
}

/// Menu Preset (manuale p. 409): preset dello stile, preset dell'utente, Copia, Incolla, Salva…,
/// Elimina, Ripristina default, Mantieni le impostazioni quando cambi stile.
fn preset_menu(app: &mut SonoraApp, ui: &mut Ui, sp: &mut SessionPlayerParams, presets: &[&'static str], cur: &str) -> bool {
    let mut changed = false;
    let user: Vec<(usize, String)> = app.project.sp_presets.iter().enumerate().filter(|(_, p)| p.0 == sp.style).map(|(k, p)| (k, p.1.clone())).collect();
    for p in presets {
        if crate::theme::sel_label(ui, cur == *p, *p).clicked() {
            apply_preset(sp, p);
            changed = true;
            ui.close();
        }
    }
    if !user.is_empty() {
        ui.separator();
        for (k, name) in &user {
            if crate::theme::sel_label(ui, cur == name, name).clicked() {
                let mut np = app.project.sp_presets[*k].2.clone();
                np.seed = sp.seed;
                np.preset = name.clone();
                *sp = np;
                changed = true;
                ui.close();
            }
        }
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Copia", "Copy")).clicked() {
        app.sp_clipboard = Some(sp.clone());
        ui.close();
    }
    if ui.add_enabled(app.sp_clipboard.as_ref().is_some_and(|c| c.kind == sp.kind), crate::theme::btnw(ui, tx("Incolla", "Paste"))).clicked() {
        if let Some(c) = app.sp_clipboard.clone() {
            let seed = sp.seed;
            *sp = c;
            sp.seed = seed;
            changed = true;
        }
        ui.close();
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Salva…", "Save…")).clicked() {
        let n = app.project.sp_presets.iter().filter(|p| p.0 == sp.style).count() + 1;
        app.sp_save_name = Some(engine::tf!("Il mio preset {}", "My Preset {}", n));
        ui.close();
    }
    let is_user = user.iter().any(|(_, n)| n == cur);
    if ui.add_enabled(is_user, crate::theme::btnw(ui, tx("Elimina", "Delete"))).clicked() {
        delete_user_preset(app, sp, cur);
        changed = true;
        ui.close();
    }
    if crate::theme::btn(ui, tx("Ripristina default", "Recall Default")).clicked() {
        apply_preset(sp, presets[0]);
        changed = true;
        ui.close();
    }
    ui.separator();
    if crate::theme::sel_label(ui, app.sp_keep_settings, tx("Mantieni le impostazioni quando cambi stile", "Keep Settings when Changing Style")).clicked() {
        app.sp_keep_settings = !app.sp_keep_settings;
        ui.close();
    }
    changed
}

/// Salva un preset dell'utente con il nome dato (lo sostituisce se esiste).
pub fn save_user_preset(app: &mut SonoraApp, sp: &mut SessionPlayerParams, name: &str) {
    sp.preset = name.to_string();
    let style = sp.style.clone();
    app.project.sp_presets.retain(|p| !(p.0 == style && p.1 == name));
    app.project.sp_presets.push((style, name.to_string(), sp.clone()));
}

/// Elimina il preset dell'utente e torna al preset di default dello stile.
pub fn delete_user_preset(app: &mut SonoraApp, sp: &mut SessionPlayerParams, name: &str) {
    let style = sp.style.clone();
    app.project.sp_presets.retain(|p| !(p.0 == style && p.1 == name));
    apply_preset(sp, presets_for(sp.kind, &sp.style)[0]);
}

/// Finestra «Salva preset» (nome del preset dell'utente).
fn save_preset_dialog(app: &mut SonoraApp, ctx: &egui::Context, rid: u64) {
    let Some(mut name) = app.sp_save_name.take() else { return };
    let mut done = None;
    egui::Modal::new(Id::unique("sp_save_preset")).show(ctx, |ui| {
        ui.label(tx("Salva preset con nome:", "Save Preset As:"));
        let te = ui.add(egui::TextEdit::singleline(&mut name).desired_width(260.0));
        te.request_focus();
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                done = Some(false);
            }
            if crate::theme::btn(ui, tx("Salva", "Save")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                done = Some(true);
            }
        });
    });
    match done {
        Some(true) if !name.trim().is_empty() => {
            if let Some(mut sp) = app.project.region(rid).and_then(|r| r.session_player.clone()) {
                save_user_preset(app, &mut sp, name.trim());
                generate_region(app, rid, &sp);
            }
        }
        Some(_) => {}
        None => app.sp_save_name = Some(name),
    }
}

/// Menu Accordi della barra (manuale, capitolo Accordi): sorgente degli accordi e comandi sugli
/// accordi della regione. Restituisce true se il menu va chiuso.
pub fn chords_menu(app: &mut SonoraApp, ui: &mut Ui, rid: u64) -> bool {
    let Some(r) = app.project.region(rid).cloned() else { return true };
    let mut close = false;
    let region = follows_region_chords(&r) || (r.p.chords.is_empty() && !r.p.follow_global_chords && false);
    if crate::theme::sel_label(ui, !region, tx("Segui traccia Accordi globale", "Follow Global Chord Track")).clicked() {
        set_follow_global(app, rid, true);
        close = true;
    }
    if ui.add_enabled(!r.p.chords.is_empty(), crate::theme::selb(ui, region, tx("Segui accordi della regione", "Follow Region Chords"))).clicked() {
        set_follow_global(app, rid, false);
        close = true;
    }
    ui.separator();
    if ui.add_enabled(!r.p.chords.is_empty(), crate::theme::btnw(ui, tx("Copia tutti gli accordi della regione", "Copy All Region Chords"))).clicked() {
        app.sp_chord_clip = Some(r.p.chords.clone());
        close = true;
    }
    if ui.add_enabled(app.sp_chord_clip.is_some(), crate::theme::btnw(ui, tx("Incolla tutti gli accordi della regione", "Paste All Region Chords"))).clicked() {
        if let Some(c) = app.sp_chord_clip.clone() {
            set_region_chords(app, rid, c);
        }
        close = true;
    }
    if crate::theme::btn(ui, tx("Applica accordi dalla traccia globale", "Apply Chords from Global Track")).clicked() {
        apply_global_chords_to_region(app, rid);
        close = true;
    }
    if ui.add_enabled(!r.p.chords.is_empty(), crate::theme::btnw(ui, tx("Applica accordi della regione alla traccia Accordo", "Apply Region Chords to Chord Track"))).clicked() {
        app.region_chords_to_track(&[rid]);
        close = true;
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Analizza armatura", "Analyze Key Signature")).clicked() {
        app.analyze_region_key(rid);
        close = true;
    }
    if ui.add_enabled(!r.p.chords.is_empty(), crate::theme::btnw(ui, tx("Elimina accordi della regione", "Delete Region Chords"))).clicked() {
        set_region_chords(app, rid, Vec::new());
        close = true;
    }
    close
}

fn regenerate(app: &mut SonoraApp, rid: u64) {
    if let Some(sp) = app.project.region(rid).and_then(|r| r.session_player.clone()) {
        generate_region(app, rid, &sp);
    }
}

/// Segui traccia Accordi globale (true) o accordi della regione (false).
pub fn set_follow_global(app: &mut SonoraApp, rid: u64, global: bool) {
    if let Some(g) = app.region_mut(rid) {
        g.p.follow_global_chords = global;
    }
    regenerate(app, rid);
}

/// Sostituisce gli accordi della regione; la regione li segue.
pub fn set_region_chords(app: &mut SonoraApp, rid: u64, chords: Vec<(u64, u64, String)>) {
    if let Some(g) = app.region_mut(rid) {
        g.p.chords = chords;
        g.p.follow_global_chords = false;
    }
    regenerate(app, rid);
}

/// Applica accordi dalla traccia globale: gli accordi della traccia Accordi nella durata della
/// regione diventano accordi della regione (tick relativi), al posto di quelli esistenti.
pub fn apply_global_chords_to_region(app: &mut SonoraApp, rid: u64) {
    let Some(r) = app.project.region(rid).cloned() else { return };
    let mut v = Vec::new();
    for (i, c) in app.project.chords.iter().enumerate() {
        let end = app.project.chord_end(i);
        if end <= r.start || c.tick >= r.end() {
            continue;
        }
        let s = c.tick.max(r.start);
        let e = end.min(r.end());
        v.push((s - r.start, e - s, c.name.clone()));
    }
    set_region_chords(app, rid, v);
}

/// Pulsante ▶ del righello (manuale p. 409): la regione suona in ciclo e in assolo; un altro clic
/// (o lo stop) ripristina ciclo e assolo di prima.
pub fn toggle_preview(app: &mut SonoraApp, rid: u64) {
    if let Some(pv) = app.sp_preview.take() {
        if app.playing() {
            app.toggle_play();
        }
        restore_preview(app, pv);
        return;
    }
    let Some(r) = app.project.region(rid).cloned() else { return };
    app.sp_preview = Some(SpPreview {
        loop_on: app.project.loop_enabled,
        loop_start: app.project.loop_start,
        loop_end: app.project.loop_end,
        solo_mode: app.solo_mode,
        solo_lock: app.solo_lock,
        solo_locked: app.solo_locked.clone(),
    });
    app.project.loop_enabled = true;
    app.project.loop_start = r.start;
    app.project.loop_end = r.end();
    app.solo_mode = true;
    app.solo_lock = true;
    app.solo_locked = vec![rid];
    app.sent_solo = None;
    if !app.playing() {
        app.seek(r.start);
        app.toggle_play();
    }
}

fn restore_preview(app: &mut SonoraApp, pv: SpPreview) {
    app.project.loop_enabled = pv.loop_on;
    app.project.loop_start = pv.loop_start;
    app.project.loop_end = pv.loop_end;
    app.solo_mode = pv.solo_mode;
    app.solo_lock = pv.solo_lock;
    app.solo_locked = pv.solo_locked;
    app.sent_solo = None;
}

fn preview_tick(app: &mut SonoraApp) {
    if app.sp_preview.is_some() && !app.playing() {
        if let Some(pv) = app.sp_preview.take() {
            restore_preview(app, pv);
        }
    }
}

/// Manopola del Session Player (PNG): anello scuro, faccia #525252, arco oro dal minimo al valore
/// e tacca sulla faccia; trascinamento verticale, doppio clic = valore di default.
fn sp_knob(ui: &mut Ui, c: Pos2, r_ring: f32, v: &mut f32, id: &str) -> bool {
    let p = ui.painter();
    let a0 = std::f32::consts::PI * 0.75;
    let span = std::f32::consts::PI * 1.5;
    p.circle_filled(c, r_ring, col::KNOB_RING);
    let arc = |from: f32, to: f32| -> Vec<Pos2> { (0..=40).map(|k| from + (to - from) * k as f32 / 40.0).map(|a| c + vec2(a.cos(), a.sin()) * (r_ring - 2.5)).collect() };
    p.add(egui::Shape::line(arc(a0, a0 + span), Stroke::new(3.0, Color32::from_rgb(0x2c, 0x2c, 0x2c))));
    let av = a0 + span * v.clamp(0.0, 1.0);
    p.add(egui::Shape::line(arc(a0, av), Stroke::new(3.0, col::GOLD)));
    let rf = r_ring - 7.5;
    p.circle_filled(c, rf, col::KNOB_FACE);
    p.line_segment([c + vec2(av.cos(), av.sin()) * (rf - 9.0), c + vec2(av.cos(), av.sin()) * (rf - 2.0)], Stroke::new(1.5, Color32::from_rgb(0xe8, 0xc8, 0x40)));
    let resp = ui.interact(Rect::from_center_size(c, vec2(r_ring * 2.0, r_ring * 2.0)), Id::unique(("sp_knob", id)), Sense::click_and_drag());
    if resp.double_clicked() {
        *v = 0.5;
        return true;
    }
    if resp.dragged() {
        *v = (*v - resp.drag_delta().y / 150.0).clamp(0.0, 1.0);
        return true;
    }
    false
}

/// Qtà stacchi, Complessità stacchi, Swing con i lucchetti, Croma/Semicroma (PNG).
fn fills_and_swing_at(ui: &mut Ui, o: Pos2, sp: &mut SessionPlayerParams) -> bool {
    let p = ui.painter().clone();
    let mut changed = false;
    let lab = |p: &egui::Painter, x: f32, y: f32, t: &str| p.text(o + vec2(x, y), Align2::CENTER_CENTER, t, FontId::proportional(13.0), col::LABEL);
    lab(&p, geo::FILL.0, 251.0, tx("Qtà stacchi", "Fill Amount"));
    lab(&p, geo::FILL_CX.0, 352.0, tx("Comp...tacchi", "Fill Complexity"));
    lab(&p, geo::SWING.0 - 9.0, 287.0, "Swing");
    let locks = [(geo::FILL.0 + 43.0, 251.0, 0usize), (geo::SWING.0 + 20.0, 287.0, 1)];
    for (x, y, k) in locks {
        let c = o + vec2(x, y);
        let l = if k == 0 { &mut sp.d.fill_lock } else { &mut sp.d.swing_lock };
        paint_lock(&p, c, *l);
        if ui.interact(Rect::from_center_size(c, vec2(14.0, 14.0)), Id::unique(("sp_lock", k)), Sense::click()).on_hover_text(tx("Blocca: i preset e gli stili non cambiano questo valore", "Lock: presets and styles don't change this value")).clicked() {
            *l = !*l;
            changed = true;
        }
    }
    changed |= sp_knob(ui, o + vec2(geo::FILL.0, geo::FILL.1), 30.0, &mut sp.fills, "fill");
    changed |= sp_knob(ui, o + vec2(geo::FILL_CX.0, geo::FILL_CX.1), 30.0, &mut sp.d.fill_complexity, "fillcx");
    changed |= sp_knob(ui, o + vec2(geo::SWING.0, geo::SWING.1), 30.0, &mut sp.swing, "swing");
    let (bx, by, bw, bh) = geo::SWING_BTN;
    let br = Rect::from_min_size(o + vec2(bx, by), vec2(bw, bh));
    let resp = ui.interact(br, Id::unique("sp_swing16"), Sense::click()).on_hover_text(tx("Swing sui sedicesimi o sugli ottavi", "Swing on 16th or 8th notes"));
    p.rect_filled(br, CornerRadius::same(5), col::BAR);
    p.text(br.center(), Align2::CENTER_CENTER, if sp.d.swing_16 { tx("Semicroma", "16th") } else { tx("Croma", "8th") }, FontId::proportional(13.0), Color32::from_gray(0xe0));
    if resp.clicked() {
        sp.d.swing_16 = !sp.d.swing_16;
        changed = true;
    }
    changed
}

fn set_piece(sp: &mut SessionPlayerParams, name: &str, on: bool) {
    match sp.pieces.iter_mut().find(|(n, _)| n == name) {
        Some(p) => p.1 = on,
        None => sp.pieces.push((name.into(), on)),
    }
}

const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

// ================================================================== regioni

pub fn default_pieces(sp: &SessionPlayerParams) -> Vec<(String, bool)> {
    let names: &[&str] = match sp.kind {
        K::Drummer => &["Kick", "Snare", "HiHat", "Ride", "Tom1", "Tom2", "Crash", "Perc1", "Perc2"],
        K::BassPlayer => &["Root", "Fifth", "Octave", "Chromatic"],
        K::KeyboardPlayer => &["Chord", "Bass", "Melody", "Arpeggio"],
    };
    names.iter().enumerate().map(|(i, &n)| (n.to_string(), i < 3 || (sp.kind == K::Drummer && n == "Tom1"))).collect()
}

/// Converti ▸ Converti in regione MIDI: le note restano, gli accordi vanno dentro la regione.
pub fn convert_to_midi(app: &mut SonoraApp, rid: u64) {
    let Some(r) = app.project.region_by_id(rid).cloned() else { return };
    let chords: Vec<(u64, String)> = app.project.chords.iter().filter(|c| c.tick >= r.start && c.tick < r.end()).map(|c| (c.tick - r.start, c.name.clone())).collect();
    if let Some(g) = app.project.region_mut(rid) {
        g.session_player = None;
        g.chords = chords;
    }
    app.pr_editor_tab = 0;
}

/// Converti ▸ Converti in regione motivo: una riga per altezza, sedicesimi.
pub fn convert_to_pattern(app: &mut SonoraApp, rid: u64) {
    let Some(r) = app.project.region_by_id(rid).cloned() else { return };
    let step = engine::PPQ / 4;
    let steps = (r.length / step).clamp(1, 64) as u8;
    let mut pat = engine::StepPattern { step_count: steps, ..Default::default() };
    let mut pitches: Vec<u8> = r.notes.iter().map(|n| n.pitch).collect();
    pitches.sort_unstable();
    pitches.dedup();
    for p in pitches.iter().rev().take(16) {
        let mut row = engine::StepRow::new(*p, format!("{}{}", NOTE_NAMES[*p as usize % 12], *p as i32 / 12 - 1), steps);
        for n in r.notes.iter().filter(|n| n.pitch == *p) {
            let k = (n.start / step) as usize;
            if let Some(s) = row.steps.get_mut(k) {
                s.on = true;
                s.velocity = n.velocity;
            }
        }
        pat.rows.push(row);
    }
    if let Some(g) = app.project.region_mut(rid) {
        g.session_player = None;
        g.pattern = Some(Box::new(pat));
    }
    app.pr_editor_tab = 1;
}

/// Accordi del progetto (posizione assoluta, accordo) seguiti dal Session Player.
/// Accordi che una regione Session Player segue (manuale «Chords and Session Players»): quelli
/// della regione se ne ha e non è impostata su «Segui traccia Accordi globale», altrimenti la traccia
/// Accordi globale.
pub fn chords_for_region(app: &SonoraApp, region_id: u64) -> Vec<(u64, engine::model::ChordSpec)> {
    if let Some(r) = app.project.region_by_id(region_id) {
        if follows_region_chords(r) {
            let mut v: Vec<(u64, engine::model::ChordSpec)> = r.p.chords.iter().filter_map(|(t, _, name)| engine::model::parse_chord_spec(name).map(|cs| (r.start + *t, cs))).collect();
            v.sort_by_key(|c| c.0);
            return v;
        }
    }
    project_chords(app)
}

/// La regione segue i propri accordi (sorgente del pitch «Regione» e accordi presenti).
pub fn follows_region_chords(r: &engine::Region) -> bool {
    !r.p.follow_global_chords && !r.p.chords.is_empty()
}

fn project_chords(app: &SonoraApp) -> Vec<(u64, engine::model::ChordSpec)> {
    let mut v: Vec<(u64, engine::model::ChordSpec)> = app.project.chords.iter().filter_map(|cm| engine::model::parse_chord_spec(&cm.name).map(|cs| (cm.tick, cs))).collect();
    v.sort_by_key(|c| c.0);
    v
}

/// Impronta di ciò da cui dipende una regione Session Player (lunghezza, metro, accordi),
/// per rigenerarla quando cambia, come in Logic.
pub fn fingerprint(app: &SonoraApp, region_id: u64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Some(r) = app.project.region_by_id(region_id) {
        r.length.hash(&mut h);
        r.start.hash(&mut h);
        r.p.follow_global_chords.hash(&mut h);
        for c in &r.p.chords {
            c.hash(&mut h);
        }
        if r.session_player.as_ref().is_some_and(|sp| sp.follow_chords) {
            for c in &app.project.chords {
                c.tick.hash(&mut h);
                c.name.hash(&mut h);
            }
        }
    }
    app.project.ticks_per_bar().hash(&mut h);
    h.finish()
}

pub fn generate_region(app: &mut SonoraApp, region_id: u64, sp: &SessionPlayerParams) {
    let tpb = app.project.ticks_per_bar();
    let region_start = app.project.region_by_id(region_id).map(|r| r.start).unwrap_or(0);
    let region_len = app.project.region_by_id(region_id).map(|r| r.length).unwrap_or(tpb * 4);
    let chords = if sp.follow_chords { chords_for_region(app, region_id) } else { Vec::new() };
    let mut sp_effective = sp.clone();
    if let Some(drummer_sp) = sp.follow_track.and_then(|id| app.project.track(id)).and_then(|t| t.session_player_at(region_start)) {
        // Segui ritmo: il basso o le tastiere prendono il groove del Drummer.
        sp_effective.complexity = (sp.complexity + drummer_sp.complexity) * 0.5;
        sp_effective.swing = drummer_sp.swing;
        sp_effective.fills = drummer_sp.fills;
    }
    // Ritmo «Automatico» (manuale p. 412): metà o doppio quando il ritmo del progetto è molto
    // diverso da quello dello stile.
    let bpm = app.project.bpm_at(region_start);
    if sp.d.tempo_mode == 3 {
        sp_effective.d.tempo_mode = auto_tempo_mode(sp, bpm);
    }
    let mut notes = generate_notes(&sp_effective, region_id, region_len, tpb, &chords, region_start);
    let ctrl = crate::spstyle::generate_ctrl(&sp_effective, &mut notes, region_len, tpb, &chords, region_start, bpm);
    if let Some(r) = app.project.region_mut(region_id) {
        r.notes = notes;
        r.ctrl = ctrl;
        r.session_player = Some(sp.clone());
    }
    let fp = fingerprint(app, region_id);
    app.sp_fingerprints.insert(region_id, fp);
}

/// Ritmo effettivo dell'impostazione «Automatico»: 1 Metà se il progetto è molto più veloce dello
/// stile (oltre 1,5 volte), 2 Doppio se molto più lento (sotto 2/3), altrimenti 0 Normale.
pub fn auto_tempo_mode(sp: &SessionPlayerParams, bpm: f64) -> u8 {
    let style = style_of(sp.kind, &sp.style).map(|s| s.bpm).unwrap_or(110.0);
    if bpm > style * 1.5 {
        1
    } else if bpm < style / 1.5 {
        2
    } else {
        0
    }
}

/// Rigenera le regioni Session Player la cui lunghezza o i cui accordi sono cambiati.
pub fn refresh(app: &mut SonoraApp) {
    // Come in Logic, una regione Session Player selezionata apre il suo editor; le altre il Piano roll.
    let sel = app.selected_region.map(|(_, r)| r);
    if sel != app.sp_last_sel {
        app.sp_last_sel = sel;
        let reg = sel.and_then(|r| app.project.region_by_id(r));
        let is_sp = reg.is_some_and(|r| r.session_player.is_some());
        let is_pattern = reg.is_some_and(|r| r.pattern.is_some());
        if is_sp {
            app.pr_editor_tab = 2;
        } else if is_pattern {
            app.pr_editor_tab = 1;
        } else if app.pr_editor_tab == 2 {
            app.pr_editor_tab = 0;
        }
    }
    let ids: Vec<u64> = app.project.tracks.iter().flat_map(|t| t.regions.iter()).filter(|r| r.session_player.is_some()).map(|r| r.id).collect();
    for id in ids {
        let fp = fingerprint(app, id);
        match app.sp_fingerprints.get(&id) {
            Some(old) if *old == fp => {}
            None => {
                // Regione caricata da un progetto: le note salvate restano com'erano.
                app.sp_fingerprints.insert(id, fp);
            }
            Some(_) => {
                if let Some(sp) = app.project.region_by_id(id).and_then(|r| r.session_player.clone()) {
                    generate_region(app, id, &sp);
                }
            }
        }
    }
}

/// Progressione di accordi di default (8 battute) per Bass e Keyboard Player, nella tonalità del
/// progetto, se la traccia Accordi è vuota (come l'opzione di Crea nuova traccia di Logic).
pub fn add_default_progression(app: &mut SonoraApp) {
    if !app.project.chords.is_empty() {
        return;
    }
    let key = app.project.key_at(0);
    let root = key.root % 12;
    // Gradi: I V vi IV (maggiore) o i VI III VII (minore), due battute ciascuno.
    let degrees: [(u8, &str); 4] = if key.minor { [(0, "m"), (8, ""), (3, ""), (10, "")] } else { [(0, ""), (7, ""), (9, "m"), (5, "")] };
    let tpb = app.project.ticks_per_bar();
    for (k, (d, q)) in degrees.iter().enumerate() {
        let id = app.project.alloc_id();
        let name = format!("{}{}", NOTE_NAMES[((root + d) % 12) as usize], q);
        app.project.chords.push(engine::model::ChordMark { id, tick: k as u64 * tpb * 2, name, length: tpb * 2, group: 0, scale: 0, loop_len: 0 });
    }
    app.show_global = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Progetto delle prove a schermo (PNG 3tracce_*): Audio 1, traccia di strumento e Drummer
    /// con la regione di 8 battute. `SP_OUT=percorso cargo test -p sonora scrivi_progetto_3tracce -- --ignored`.
    #[test]
    #[ignore]
    fn scrivi_progetto_3tracce() {
        let mut app = crate::menumodel::parity::base_app();
        app.new_track_below(engine::InstrumentKind::Synth);
        app.add_session_player_track(K::Drummer, None, false);
        let out = std::env::var("SP_OUT").unwrap();
        crate::projmgmt::write_project(std::path::Path::new(&out), &app.project).unwrap();
    }

    /// Progetti delle prove a schermo per Bass e Keyboard: `SP_OUT=… SP_STYLE="808 Bass"
    /// SP_KIND=bass|keys cargo test -p sonora scrivi_progetto_player -- --ignored`.
    #[test]
    #[ignore]
    fn scrivi_progetto_player() {
        let mut app = crate::menumodel::parity::base_app();
        app.new_track_below(engine::InstrumentKind::Synth);
        let kind = if std::env::var("SP_KIND").as_deref() == Ok("keys") { K::KeyboardPlayer } else { K::BassPlayer };
        let t = app.add_session_player_track(kind, None, false);
        if let Ok(style) = std::env::var("SP_STYLE") {
            let rid = app.project.track(t).unwrap().regions[0].id;
            let mut sp = app.project.region_by_id(rid).unwrap().session_player.clone().unwrap();
            sp.style = style;
            apply_group(&mut sp);
            let first = presets_for(sp.kind, &sp.style)[0];
            apply_preset(&mut sp, first);
            generate_region(&mut app, rid, &sp);
        }
        let out = std::env::var("SP_OUT").unwrap();
        crate::projmgmt::write_project(std::path::Path::new(&out), &app.project).unwrap();
    }

    /// Progetto per la prova a schermo dello strumento Ruota su audio: `SP_OUT=… SP_WAV=file.wav
    /// SP_FRAMES=n cargo test -p sonora scrivi_progetto_audio -- --ignored` (44,1 kHz stereo).
    #[test]
    #[ignore]
    fn scrivi_progetto_audio() {
        let mut app = crate::menumodel::parity::base_app();
        let t = app.project.tracks[0].id;
        let fid = app.project.alloc_id();
        let frames: u64 = std::env::var("SP_FRAMES").unwrap().parse().unwrap();
        let path = std::env::var("SP_WAV").unwrap();
        app.project.audio_files.push(engine::model::AudioFileRef { id: fid, path, name: "Demo".into(), sample_rate: 44100, channels: 2, frames });
        let clip = engine::AudioClip { file: fid, frames, ..Default::default() };
        let len = app.project.clip_len_ticks(0, &clip).unwrap();
        let mut r = engine::Region::new(app.project.alloc_id(), "Demo".to_string(), 0, len, Vec::new());
        r.audio = Some(clip);
        app.project.track_mut(t).unwrap().regions.push(r);
        let out = std::env::var("SP_OUT").unwrap();
        crate::projmgmt::write_project(std::path::Path::new(&out), &app.project).unwrap();
    }

    fn drummer() -> (SonoraApp, u64, u64) {
        let mut app = crate::menumodel::parity::base_app();
        let t = app.add_session_player_track(K::Drummer, None, false);
        let r = app.project.track(t).unwrap().regions[0].id;
        (app, t, r)
    }

    /// Geometria dell'AX: cursori 1…100 su binario 275…425 (Complessità 40,79 → maniglia a 365),
    /// schede, pulsante Session Player e riquadro; impostazioni iniziali della barra.
    #[test]
    fn geometria_e_default_come_ax() {
        let v = (40.79 - 1.0) / 99.0;
        assert!((slider_y(0.0, v) - 364.7).abs() < 0.5);
        assert!((to_logic(v) - 40.79).abs() < 0.01);
        assert_eq!(geo::TABS, (655.0, 195.0, 219.0, 22.0));
        assert_eq!(geo::PLAYER, (91.0, 243.0, 122.0, 160.0));
        assert_eq!(geo::PANEL, (404.0, 224.0, 722.0, 214.0));
        let (app, _, _) = drummer();
        assert_eq!(app.sp_tools, (crate::app::Tool::Pointer, crate::app::Tool::Pencil));
        assert!(app.sp_snap.value == crate::snap::SnapValue::Beat && app.sp_auto_zoom);
        let sp = app.project.tracks.last().unwrap().regions[0].session_player.clone().unwrap();
        assert!((to_logic(sp.complexity) - 40.79).abs() < 0.01 && (to_logic(sp.loudness) - 86.84).abs() < 0.01);
        assert_eq!((sp.d.cym_pattern, sp.d.kick_pattern, sp.swing), (2, 5, 0.0));
    }

    /// Preset dell'utente: Salva (con nome), Elimina (torna al default dello stile), Ripristina.
    #[test]
    fn preset_salva_ed_elimina() {
        let (mut app, _, r) = drummer();
        let mut sp = app.project.region(r).unwrap().session_player.clone().unwrap();
        sp.swing = 0.9;
        save_user_preset(&mut app, &mut sp, "Mio groove");
        assert_eq!(app.project.sp_presets.len(), 1);
        assert_eq!(sp.preset, "Mio groove");
        delete_user_preset(&mut app, &mut sp, "Mio groove");
        assert!(app.project.sp_presets.is_empty());
        assert_eq!(sp.preset, presets_for(K::Drummer, &sp.style)[0]);
    }

    /// Accordi: «Applica accordi dalla traccia globale» copia gli accordi nella regione (tick
    /// relativi), la regione li segue e il basso suona la loro fondamentale; «Segui traccia Accordi
    /// globale» torna alla traccia.
    #[test]
    fn accordi_della_regione() {
        let mut app = crate::menumodel::parity::base_app();
        let t = app.add_session_player_track(K::BassPlayer, None, false);
        let rid = app.project.track(t).unwrap().regions[0].id;
        let tpb = app.project.ticks_per_bar();
        app.project.chords.clear();
        app.project.chords.push(engine::model::ChordMark { id: 900, tick: 0, name: "F".into(), length: tpb * 8, group: 0, scale: 0, loop_len: 0 });
        apply_global_chords_to_region(&mut app, rid);
        let g = app.project.region(rid).unwrap();
        assert_eq!(g.p.chords, vec![(0, tpb * 8, "F".to_string())]);
        assert!(follows_region_chords(g));
        // Accordi della regione diversi da quelli della traccia: comanda la regione.
        set_region_chords(&mut app, rid, vec![(0, tpb * 8, "G".into())]);
        let pcs: Vec<u8> = app.project.region(rid).unwrap().notes.iter().map(|n| n.pitch % 12).collect();
        assert!(pcs.contains(&7), "fondamentale Sol: {pcs:?}");
        set_follow_global(&mut app, rid, true);
        let pcs: Vec<u8> = app.project.region(rid).unwrap().notes.iter().map(|n| n.pitch % 12).collect();
        assert!(pcs.contains(&5) && !follows_region_chords(app.project.region(rid).unwrap()), "fondamentale Fa: {pcs:?}");
    }

    /// Pulsante ▶ del righello: ciclo sulla regione e regione in assolo; al secondo clic tutto
    /// torna com'era.
    #[test]
    fn anteprima_della_regione() {
        let (mut app, _, r) = drummer();
        app.project.loop_enabled = false;
        app.project.loop_start = 0;
        app.project.loop_end = 7;
        toggle_preview(&mut app, r);
        let g = app.project.region(r).unwrap().clone();
        assert!(app.project.loop_enabled && app.project.loop_start == g.start && app.project.loop_end == g.end());
        assert!(app.solo_mode && app.solo_locked == vec![r]);
        toggle_preview(&mut app, r);
        assert!(!app.project.loop_enabled && app.project.loop_end == 7 && !app.solo_mode);
    }

    /// Motivo manuale più lungo di 16 step (si ripete) e pezzo del kit silenziato.
    #[test]
    fn motivo_manuale_lungo_e_silenziato() {
        let (app, _, r) = drummer();
        let tpb = app.project.ticks_per_bar();
        let mut sp = app.project.region(r).unwrap().session_player.clone().unwrap();
        sp.d.manual = vec![vec![false; 32]; 5];
        sp.d.manual[4][16] = true; // cassa sul primo step della seconda battuta
        sp.d.manual[3][0] = true; // rullante
        sp.d.manual_muted = vec![false, false, false, true, false];
        let notes = generate_notes(&sp, r, tpb * 4, tpb, &[], 0);
        let kicks: Vec<u64> = notes.iter().filter(|n| n.pitch == 36).map(|n| n.start).collect();
        // Il Drummer umanizza: pochi tick di scarto.
        assert_eq!(kicks.len(), 2);
        assert!(kicks[0].abs_diff(tpb) < 24 && kicks[1].abs_diff(tpb * 3) < 24, "{kicks:?}");
        assert!(!notes.iter().any(|n| matches!(n.pitch, 37..=40)), "rullante silenziato");
    }

    /// Finestra Session Player: «Cambia patch» porta la traccia sullo strumento dello stile.
    #[test]
    fn cambia_patch() {
        let (mut app, t, _) = drummer();
        let sp = SessionPlayerParams { kind: K::BassPlayer, style: default_style(K::BassPlayer).into(), ..Default::default() };
        apply_patch(&mut app, t, &sp);
        let tr = app.project.track(t).unwrap();
        assert_eq!(tr.name, instrument_name(K::BassPlayer, default_style(K::BassPlayer)));
        assert!(matches!(tr.instrument, engine::Instrument::Synth(_)));
        assert!(!tr.no_transpose);
    }

    /// Forbici nella corsia: taglio sul battito (Allinea «Battito»).
    #[test]
    fn forbici_nella_corsia() {
        let (mut app, t, r) = drummer();
        let tpb = app.project.ticks_per_bar();
        let beat = tpb / 4;
        sp_lane_tool(&mut app, t, r, crate::app::Tool::Scissors, beat * 5 + 7);
        let starts: Vec<u64> = app.project.track(t).unwrap().regions.iter().map(|g| g.start).collect();
        assert!(starts.contains(&(beat * 5)), "{starts:?}");
    }
}
