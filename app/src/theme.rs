//! Tema scuro dell'applicazione (Logic Pro 13, «Liquid Glass»: sessione 24).
//!
//! Colori campionati dai PNG 1:1 dell'audit 13 (`base_finestra_principale_2560x1396.png`,
//! `regione_MIDI_selezionata_2560x1396.png`, menu locali): fondo della finestra e barra di controllo
//! #1e1e1e, pillole #141414, separatore nero di 2 pt, pannelli #262626, riquadri dell'inspector
//! #1c1c1c, area tracce #141414 (corsia selezionata #1b1b1b), ciclo #998000, menu #141414.
//! Commenti storici (12.3) qui sotto:
//!
//! I colori vengono dalle misure sull'immagine di riferimento
//! (`audit/Audit_S4/ui_01_finestra_principale.jpg`, 1456 × 819 punti, 1:1).
//! Sono campionati dai pixel del JPEG, quindi hanno un'affidabilità B (±6 per
//! canale): vanno ricontrollati da PNG prima di considerarli definitivi.

use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

/// Sfondo dell'area tracce vuota.
pub const BG: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
/// Pannelli (Libreria, Inspector, mixer).
pub const PANEL: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
/// Pannelli più scuri (barra dei menu, righello, barra di stato).
pub const PANEL_DARK: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x1e);
/// Corsia della traccia.
pub const LANE: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1b);
/// Corsia alternata.
pub const LANE_ALT: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
/// Corsia della traccia selezionata.
pub const LANE_SEL: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1b);
/// Linee della griglia.
pub const GRID: Color32 = Color32::from_rgb(0x25, 0x25, 0x25);
/// Linee delle battute.
pub const GRID_BAR: Color32 = Color32::from_rgb(0x35, 0x35, 0x35);
pub const TEXT: Color32 = Color32::from_rgb(0xe0, 0xe0, 0xe0);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x8c, 0x8c, 0x8c);
/// Blu di selezione di Logic.
pub const ACCENT: Color32 = Color32::from_rgb(0x06, 0x67, 0xb4);
pub const PLAYHEAD: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf2);
pub const CYCLE: Color32 = Color32::from_rgb(0x99, 0x80, 0x00);
pub const MUTE: Color32 = Color32::from_rgb(0x3d, 0x8b, 0xe0);
pub const SOLO: Color32 = Color32::from_rgb(0xe6, 0xc2, 0x3a);
/// Sfondo dell'LCD (barra di controllo).
pub const LCD_BG: Color32 = Color32::from_rgb(0x10, 0x10, 0x10);
pub const LCD_TEXT: Color32 = Color32::from_rgb(0xe6, 0xe8, 0xec);
pub const METER_GREEN: Color32 = Color32::from_rgb(0x67, 0xb1, 0x74);
/// Manopola del pan in modo Pan stereo (anello verde, come in Logic).
pub const PAN_STEREO: Color32 = Color32::from_rgb(0x5c, 0xc8, 0x6a);
/// Slider orizzontali della barra di controllo (Volume master): guida e maniglia.
pub const SLIDER_TRACK: Color32 = Color32::from_gray(40);
pub const SLIDER_KNOB: Color32 = Color32::from_gray(205);
pub const SLIDER_KNOB_HOVER: Color32 = Color32::from_gray(235);
pub const SLIDER_KNOB_EDGE: Color32 = Color32::from_gray(60);
pub const METER_YELLOW: Color32 = Color32::from_rgb(0xc8, 0xaa, 0x61);
pub const METER_RED: Color32 = Color32::from_rgb(0xc7, 0x2f, 0x25);

/// Slot dello strumento (verde, come in Logic).
pub const SLOT_INSTRUMENT: Color32 = Color32::from_rgb(0x3d, 0x9a, 0x52);
/// Slot di un effetto audio (blu, come in Logic).
pub const SLOT_FX: Color32 = Color32::from_rgb(0x2b, 0x6b, 0xb5);
/// Fondo del pannello del mixer e della colonna etichette (Logic: 0x57).
pub const MIXER_PANEL: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
/// Channel strip del mixer a riposo (Logic: 0x59) e selezionata (0x73).
pub const MIXER_STRIP: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
pub const MIXER_STRIP_SEL: Color32 = Color32::from_rgb(0x40, 0x40, 0x40);
/// Etichette della colonna sinistra del mixer.
pub const MIXER_LABEL: Color32 = Color32::from_rgb(0xa8, 0xa8, 0xa8);
/// Scritta grigio scuro degli slot vuoti e del pulsante Impostazione senza impostazione.
pub const SLOT_EMPTY_TEXT: Color32 = Color32::from_rgb(0x7d, 0x7d, 0x7d);
/// Campi dB della strip (valore e picco).
pub const DB_FIELD: Color32 = Color32::from_rgb(0x17, 0x17, 0x17);
/// Scritta «Read» del pulsante di automazione.
pub const AUTO_READ_TEXT: Color32 = Color32::from_rgb(0x6f, 0xe0, 0x7c);
/// Fader: guida, cappuccio (metà alta più chiara) e bordo.
pub const FADER_TRACK: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
/// Slot di un effetto con la finestra aperta (blu più chiaro, S4 B-063).
pub const SLOT_FX_OPEN: Color32 = Color32::from_rgb(0x4a, 0x8f, 0xe0);
/// Sfondo del mixer e degli editor (più scuro dei pannelli).
pub const MIXER_BG: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);

/// Barra di controllo: in Logic è chiara anche nel tema scuro.
pub const CONTROL_BAR: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x1e);
/// Pulsante della barra di controllo a riposo.
pub const CONTROL_BTN: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
/// Pulsante della barra di controllo sotto il puntatore.
pub const CONTROL_BTN_HOVER: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
/// Icone e testo scuri sulla barra chiara.
pub const CONTROL_FG: Color32 = Color32::from_rgb(0xf0, 0xf0, 0xf0);
/// Intestazione di traccia a riposo.
pub const TRACK_HDR: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
/// Intestazione della traccia selezionata.
pub const TRACK_HDR_SEL: Color32 = Color32::from_rgb(0x40, 0x40, 0x40);
/// Barra dei menu locali dell'area tracce.
/// Fascia in alto (barra dei menu di Sonora = barra del titolo di Logic nei PNG 1:1).
/// Logic 13 (base_finestra_principale_2560x1396.png): fondo #1e1e1e, riga 0 #5d5d5d.
pub const MENU_BAR_BG: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x1e);
pub const MENU_BAR_TOP: Color32 = Color32::from_rgb(0x5d, 0x5d, 0x5d);
pub const MENU_BAR_FG: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xe6);
/// Evidenziazione dei menu come in macOS: voce sotto il mouse (o titolo aperto) blu, testo bianco.
pub const MENU_HILITE: Color32 = Color32::from_rgb(0x0b, 0x64, 0xd8);

/// Stile di macOS per le voci dei menu: sotto il mouse, premute o con il sottomenu aperto
/// diventano blu con il testo bianco (vale per la barra dei menu e per i menu a comparsa).
pub fn mac_menu_visuals(v: &mut egui::Visuals) {
    for w in [&mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.weak_bg_fill = MENU_HILITE;
        w.bg_fill = MENU_HILITE;
        w.bg_stroke = Stroke::NONE;
        w.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    }
}
/// Menu a comparsa (Logic 13): fondo, bordo, separatori, testo attivo e disattivato.
pub const MENU_BG: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
pub const MENU_BORDER: Color32 = Color32::from_rgb(0x59, 0x59, 0x59);
pub const MENU_SEP: Color32 = Color32::from_rgb(0x35, 0x35, 0x35);
/// Controlli a pillola (menu locali, menu a comparsa della barra dell'area tracce).
pub const WIDGET_BG: Color32 = Color32::from_rgb(0x36, 0x36, 0x36);
/// Pulsante acceso blu di Logic 13 (Allinea, Segui testina, vista Tracce).
pub const BLUE_ON: Color32 = Color32::from_rgb(0x06, 0x67, 0xb4);
/// Separatore nero sotto la barra di controllo (2 pt) e fra i pannelli.
pub const SEPARATOR: Color32 = Color32::BLACK;
pub const MENU_LOCAL: Color32 = Color32::from_rgb(0x36, 0x36, 0x36);
/// Inspector (fondo delle righe).
pub const INSPECTOR: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1c);
/// Intestazione di una sezione dell'inspector (fascia più scura).
pub const INSPECTOR_HEAD: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
/// Testo delle intestazioni di sezione dell'inspector.
pub const INSPECTOR_HEAD_TEXT: Color32 = Color32::from_rgb(0xde, 0xde, 0xde);
/// Scheda dell'editor attiva.
pub const TAB_ACTIVE: Color32 = Color32::from_rgb(0x90, 0xbb, 0xee);
/// Sfondo degli editor (piano roll, partitura).
pub const EDITOR_BG: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
/// Riga del piano roll (tasti bianchi).
pub const PR_ROW: Color32 = Color32::from_rgb(0x2c, 0x2c, 0x2c);
/// Riga del piano roll (tasti neri).
pub const PR_ROW_ALT: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);

pub fn track_color(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Mescola due colori (`t` = 0 → `a`, 1 → `b`).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Carattere dell'interfaccia: Inter (licenza SIL OFL, app/assets/Inter-OFL.txt), il più vicino per
/// metriche al carattere di sistema del Mac usato da Logic; i caratteri di egui restano come riserva
/// per i simboli. Famiglia "bold" per i testi in grassetto.
fn fonts(ctx: &egui::Context) {
    use egui::{FontData, FontDefinitions, FontFamily};
    let mut f = FontDefinitions::default();
    f.font_data.insert("inter".into(), std::sync::Arc::new(FontData::from_static(include_bytes!("../assets/Inter-Regular.ttf"))));
    f.font_data.insert("inter_sb".into(), std::sync::Arc::new(FontData::from_static(include_bytes!("../assets/Inter-SemiBold.ttf"))));
    let prop = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    f.families.entry(FontFamily::Proportional).or_default().insert(0, "inter".into());
    let mut bold = vec!["inter_sb".to_string()];
    bold.extend(prop);
    f.families.insert(FontFamily::Name("bold".into()), bold);
    ctx.set_fonts(f);
}

pub fn apply(ctx: &egui::Context) {
    fonts(ctx);
    let mut v = Visuals::dark();
    v.panel_fill = PANEL;
    // Menu e finestre a comparsa di Logic 13: fondo #141414, bordo #595959 di 1 pt, raggio 10
    // (PNG `area_tracce_menu_locale_*`).
    v.window_fill = MENU_BG;
    v.window_stroke = Stroke::new(1.0, MENU_BORDER);
    v.menu_corner_radius = CornerRadius::same(10);
    // Voci disattivate: #4e4e4e sul fondo #141414 (testo #e0e0e0 al 28 %).
    v.disabled_alpha = 0.28;
    v.extreme_bg_color = EDITOR_BG;
    v.faint_bg_color = LANE;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT.linear_multiply(0.6);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    let r = CornerRadius::same(4);
    v.widgets.noninteractive.corner_radius = r;
    v.widgets.inactive.corner_radius = r;
    v.widgets.hovered.corner_radius = r;
    v.widgets.active.corner_radius = r;
    // Controlli a pillola di Logic 13: #363636 (menu locali, Allinea, Trascina), più chiari sotto il mouse.
    v.widgets.inactive.weak_bg_fill = WIDGET_BG;
    v.widgets.inactive.bg_fill = WIDGET_BG;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x40, 0x40, 0x40);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0x40, 0x40, 0x40);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(0x4a, 0x4a, 0x4a);
    v.widgets.active.bg_fill = Color32::from_rgb(0x4a, 0x4a, 0x4a);
    v.widgets.noninteractive.weak_bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, MENU_SEP);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::from_rgb(0xee, 0xee, 0xee));
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::from_rgb(0xf6, 0xf6, 0xf6));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    // Tema sempre scuro, anche se Windows usa il tema chiaro.
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(6.0, 3.0);
        s.spacing.slider_width = 120.0;
    });
}

// --- Voci dei menu con il segno di spunta (macOS / Logic) ------------------------------------
// Nei menu di macOS la voce scelta non è evidenziata: un ✓ sta in una colonna a sinistra,
// riservata in tutte le voci, così i testi restano allineati (PNG dei menu dell'audit:
// `mixer_menu_locale_Vista_aperto`, `contestuale_liveloops_cella_vuota*`). Il segno è disegnato
// con il painter. Fuori dai menu le funzioni si comportano come i widget di egui.

/// Larghezza della colonna del segno di spunta.
pub const MENU_CHECK_W: f32 = 10.0;

/// Vero se `ui` sta dentro un menu (menu della barra, menu locale, contestuale o a comparsa).
pub fn in_menu(ui: &egui::Ui) -> bool {
    for s in ui.stack().iter() {
        match s.kind() {
            Some(egui::UiKind::Menu) => return true,
            Some(egui::UiKind::Popup | egui::UiKind::Window | egui::UiKind::Modal | egui::UiKind::Tooltip) => return false,
            _ => {}
        }
    }
    false
}

/// Disegna il segno ✓ centrato in `c`.
pub fn paint_check(p: &egui::Painter, c: egui::Pos2, col: Color32) {
    let pts = vec![c + egui::vec2(-3.9, 0.2), c + egui::vec2(-1.3, 3.0), c + egui::vec2(3.9, -4.2)];
    p.add(egui::Shape::line(pts, Stroke::new(1.7, col)));
}

/// Colonna del segno di spunta (vuota se `on` è falso).
pub fn check_atom<'a>(on: bool) -> egui::Atom<'a> {
    egui::Atom::paint(egui::vec2(MENU_CHECK_W, 10.0), move |ui, a| {
        if on {
            paint_check(ui.painter(), a.rect.center() + egui::vec2(0.0, 0.5), a.fallback_text_color);
        }
    })
}

/// Contenuto di una voce di menu: colonna della spunta più il testo.
/// Icone dei menu locali Modifica della 13 (PNG `screenshot/menu_aperti/*_Modifica.png`,
/// `area_tracce_menu_locale_Modifica_base.png`, `pianoroll_menu_locale_Modifica_aperto.png`):
/// Annulla ↶, Ripristina ↷, Taglia (forbici), Copia (due fogli), Incolla (appunti), Elimina
/// (cestino), Seleziona tutto (riquadro). Disegnate col painter nella colonna della spunta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuIcon {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
}

thread_local! {
    static MENU_ICONS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Accende le icone per le voci disegnate finché la guardia è viva (menu locali Modifica).
pub struct MenuIconsOn(bool);
impl MenuIconsOn {
    pub fn new(on: bool) -> Self {
        MenuIconsOn(MENU_ICONS.with(|c| c.replace(on)))
    }
}
impl Drop for MenuIconsOn {
    fn drop(&mut self) {
        MENU_ICONS.with(|c| c.set(self.0));
    }
}

/// Icona della voce `label` (solo con le icone accese). «Annulla/Ripristina mixer» e
/// «… channel strip selezionate» non hanno l'icona nella 13.
pub fn menu_icon_for(label: &str) -> Option<MenuIcon> {
    if !MENU_ICONS.with(|c| c.get()) {
        return None;
    }
    let (it_u, en_u) = ("Annulla", "Undo");
    let (it_r, en_r) = ("Ripristina", "Redo");
    let plain = |l: &str| !l.contains("mixer") && !l.contains("Mixer") && !l.contains("selezionate") && !l.contains("Selected");
    let starts = |l: &str, a: &str| l == a || l.starts_with(&format!("{a} "));
    Some(match label {
        "Taglia" | "Cut" => MenuIcon::Cut,
        "Copia" | "Copy" => MenuIcon::Copy,
        "Incolla" | "Paste" => MenuIcon::Paste,
        "Elimina" | "Delete" => MenuIcon::Delete,
        "Seleziona tutto" | "Select All" => MenuIcon::SelectAll,
        "Impossibile annullare" | "Can’t Undo" => MenuIcon::Undo,
        "Impossibile ripristinare" | "Can’t Redo" => MenuIcon::Redo,
        l if (starts(l, it_u) || starts(l, en_u)) && plain(l) => MenuIcon::Undo,
        l if (starts(l, it_r) || starts(l, en_r)) && plain(l) => MenuIcon::Redo,
        _ => return None,
    })
}

/// Disegna l'icona `ic` centrata in `c` (circa 10×10 pt, la larghezza della colonna della spunta).
pub fn paint_menu_icon(p: &egui::Painter, c: egui::Pos2, ic: MenuIcon, col: Color32) {
    use egui::{vec2, Shape};
    let s = Stroke::new(1.1, col);
    // Coordinate in una griglia ±5, ridotte a ±4 per stare nella colonna.
    let k = 0.8;
    let q = |x: f32, y: f32| c + vec2(x * k, y * k);
    match ic {
        MenuIcon::Undo | MenuIcon::Redo => {
            // Inversione a U (PNG della 13): punta in alto a sinistra (Annulla) o a destra
            // (Ripristina), tratto orizzontale, curva verso il basso e ritorno.
            let m = if ic == MenuIcon::Undo { 1.0 } else { -1.0 };
            let mut pts = vec![q(-4.5 * m, -2.5), q(1.0 * m, -2.5)];
            for i in 1..=10 {
                let a = (-90.0f32 + 180.0 * i as f32 / 10.0).to_radians();
                pts.push(q((1.0 + 3.0 * a.cos()) * m, 0.5 + 3.0 * a.sin()));
            }
            pts.push(q(-2.0 * m, 3.5));
            p.add(Shape::line(pts, s));
            p.line_segment([q(-4.5 * m, -2.5), q(-2.2 * m, -4.8)], s);
            p.line_segment([q(-4.5 * m, -2.5), q(-2.2 * m, -0.2)], s);
        }
        MenuIcon::Cut => {
            // Forbici: anelli a sinistra, lame incrociate verso destra.
            p.circle_stroke(q(-3.6, -2.6), 1.8 * k, s);
            p.circle_stroke(q(-3.6, 2.6), 1.8 * k, s);
            p.line_segment([q(-2.2, -1.6), q(5.0, 2.8)], s);
            p.line_segment([q(-2.2, 1.6), q(5.0, -2.8)], s);
        }
        MenuIcon::Copy => {
            let back = egui::Rect::from_min_max(q(-4.5, -5.0), q(2.0, 2.5));
            let front = egui::Rect::from_min_max(q(-2.0, -2.5), q(4.5, 5.0));
            p.rect_stroke(back, 1.2, s, egui::StrokeKind::Middle);
            p.rect_filled(front, 1.2, Color32::from_rgb(0x1e, 0x1e, 0x1e));
            p.rect_stroke(front, 1.2, s, egui::StrokeKind::Middle);
        }
        MenuIcon::Paste => {
            let board = egui::Rect::from_min_max(q(-4.5, -4.0), q(4.5, 5.0));
            p.rect_stroke(board, 1.2, s, egui::StrokeKind::Middle);
            p.rect_filled(egui::Rect::from_min_max(q(-2.0, -5.5), q(2.0, -3.0)), 0.8, col);
            p.line_segment([q(-2.0, 0.0), q(2.5, 0.0)], Stroke::new(1.0, col));
            p.line_segment([q(-2.0, 2.5), q(2.5, 2.5)], Stroke::new(1.0, col));
        }
        MenuIcon::Delete => {
            // Cestino: coperchio, maniglia, corpo e due righe.
            p.line_segment([q(-4.8, -3.5), q(4.8, -3.5)], s);
            p.line_segment([q(-1.6, -5.2), q(1.6, -5.2)], s);
            p.add(Shape::line(vec![q(-3.6, -3.0), q(-2.9, 5.0), q(2.9, 5.0), q(3.6, -3.0)], s));
            p.line_segment([q(-1.0, -1.0), q(-1.0, 3.2)], Stroke::new(1.0, col));
            p.line_segment([q(1.0, -1.0), q(1.0, 3.2)], Stroke::new(1.0, col));
        }
        MenuIcon::SelectAll => {
            let r = egui::Rect::from_min_max(q(-5.0, -4.0), q(5.0, 4.0));
            p.rect_stroke(r, 1.2, s, egui::StrokeKind::Middle);
            p.rect_filled(egui::Rect::from_min_max(q(-2.5, -1.5), q(2.5, 1.5)), 0.5, col);
        }
    }
}

/// Colonna della spunta con l'icona della voce (se le icone sono accese) o il ✓.
pub fn menu_atoms_label<'a>(on: bool, label: &'a str) -> egui::Atoms<'a> {
    match menu_icon_for(label).filter(|_| !on) {
        Some(ic) => {
            let mut a = egui::IntoAtoms::into_atoms(label);
            a.push_left(egui::Atom::paint(egui::vec2(MENU_CHECK_W, 10.0), move |ui, at| {
                paint_menu_icon(ui.painter(), at.rect.center() + egui::vec2(0.0, 0.5), ic, at.fallback_text_color);
            }));
            a
        }
        None => menu_atoms(on, label),
    }
}

/// `btnw` per una voce di testo: con le icone accese mostra l'icona della 13.
pub fn btnw_label<'a>(ui: &egui::Ui, label: &'a str) -> egui::Button<'a> {
    if in_menu(ui) { egui::Button::new(menu_atoms_label(false, label)) } else { egui::Button::new(label) }
}

pub fn menu_atoms<'a>(on: bool, atoms: impl egui::IntoAtoms<'a>) -> egui::Atoms<'a> {
    let mut a = atoms.into_atoms();
    a.push_left(check_atom(on));
    a
}

/// Voce di menu (attiva o no) con il segno di spunta a sinistra.
pub fn menu_check<'a>(ui: &mut egui::Ui, en: bool, on: bool, atoms: impl egui::IntoAtoms<'a>) -> egui::Response {
    if in_menu(ui) {
        ui.add_enabled(en, egui::Button::new(menu_atoms(on, atoms)))
    } else {
        ui.add_enabled(en, egui::Button::selectable(on, atoms))
    }
}

/// `ui.button`: nei menu lascia la colonna della spunta vuota, per allineare i testi.
pub fn btn<'a>(ui: &mut egui::Ui, atoms: impl egui::IntoAtoms<'a>) -> egui::Response {
    if in_menu(ui) { ui.add(egui::Button::new(menu_atoms(false, atoms))) } else { ui.button(atoms) }
}

/// `ui.selectable_label`: nei menu la voce scelta ha il ✓ invece dell'evidenziazione.
pub fn sel_label<'a>(ui: &mut egui::Ui, on: bool, atoms: impl egui::IntoAtoms<'a>) -> egui::Response {
    if in_menu(ui) { ui.add(egui::Button::new(menu_atoms(on, atoms))) } else { ui.selectable_label(on, atoms) }
}

/// `ui.selectable_value` con il ✓ nei menu.
pub fn sel_value<'a, V: PartialEq>(ui: &mut egui::Ui, cur: &mut V, val: V, atoms: impl egui::IntoAtoms<'a>) -> egui::Response {
    if !in_menu(ui) {
        return ui.selectable_value(cur, val, atoms);
    }
    let mut r = ui.add(egui::Button::new(menu_atoms(*cur == val, atoms)));
    if r.clicked() && *cur != val {
        *cur = val;
        r.mark_changed();
    }
    r
}

/// `ui.checkbox`: nei menu diventa una voce con il ✓ (come le voci di macOS), altrove resta
/// una casella.
pub fn check_box<'a>(ui: &mut egui::Ui, v: &'a mut bool, atoms: impl egui::IntoAtoms<'a>) -> egui::Response {
    if !in_menu(ui) {
        return ui.checkbox(v, atoms);
    }
    let mut r = ui.add(egui::Button::new(menu_atoms(*v, atoms)));
    if r.clicked() {
        *v = !*v;
        r.mark_changed();
    }
    r
}

/// `ui.menu_button`: dentro un menu il sottomenu ha la colonna della spunta vuota.
pub fn menu_btn<'a, R>(ui: &mut egui::Ui, atoms: impl egui::IntoAtoms<'a>, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<Option<R>> {
    if in_menu(ui) { ui.menu_button(menu_atoms(false, atoms), add) } else { ui.menu_button(atoms, add) }
}

/// `egui::Button::selectable` per `ui.add(...)`: nei menu la voce ha il ✓ a sinistra.
pub fn selb<'a>(ui: &egui::Ui, on: bool, atoms: impl egui::IntoAtoms<'a>) -> egui::Button<'a> {
    if in_menu(ui) { egui::Button::new(menu_atoms(on, atoms)) } else { egui::Button::selectable(on, atoms) }
}

/// `egui::Button::new` per `ui.add(...)`: nei menu lascia vuota la colonna della spunta.
pub fn btnw<'a>(ui: &egui::Ui, atoms: impl egui::IntoAtoms<'a>) -> egui::Button<'a> {
    if in_menu(ui) { egui::Button::new(menu_atoms(false, atoms)) } else { egui::Button::new(atoms) }
}
