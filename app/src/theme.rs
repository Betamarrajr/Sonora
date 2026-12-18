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

/// Sfondo di uno slot plug-in del mixer (come in Logic).
pub const SLOT: Color32 = Color32::from_rgb(0x39, 0x37, 0x3c);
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
pub const FADER_CAP: Color32 = Color32::from_rgb(0xa4, 0xa4, 0xa6);
pub const FADER_CAP_TOP: Color32 = Color32::from_rgb(0xcc, 0xcc, 0xce);
pub const FADER_CAP_EDGE: Color32 = Color32::from_rgb(0x44, 0x44, 0x46);
/// Manopola del panning: anello, disco e tacca.
pub const KNOB_RING: Color32 = Color32::from_rgb(0x46, 0x46, 0x48);
pub const KNOB_FACE: Color32 = Color32::from_rgb(0x8e, 0x8e, 0x90);
pub const KNOB_MARK: Color32 = Color32::from_rgb(0xf0, 0xf0, 0xf0);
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
pub const MENU_TEXT: Color32 = Color32::from_rgb(0xdb, 0xdb, 0xdb);
pub const MENU_TEXT_DIS: Color32 = Color32::from_rgb(0x4e, 0x4e, 0x4e);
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
/// Tasto bianco della tastiera del piano roll.
pub const KEY_WHITE: Color32 = Color32::from_rgb(0xdc, 0xdc, 0xde);
/// Tasto nero della tastiera del piano roll.
pub const KEY_BLACK: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1e);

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
