//! Mixer come in Logic: un channel strip per traccia, canali aux, VCA e Stereo Out.
//!
//! Ogni channel strip, dall'alto: EQ, MIDI FX, strumento/ingresso, Audio FX, mandate, uscita,
//! gruppo, VCA, modo di automazione, pan, fader con meter, pulsanti e nome.

use crate::app::SonoraApp;
use crate::theme;
use crate::widgets::{gain_to_db, knob};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use engine::lang::tx;
use engine::{AutoMode, BusSend, Instrument, Output};

// Misure da Audit_S4 (px dello screenshot) × 1,41 = pt di Sonora (SCALA.md).
/// Larghezza del channel strip largo (mixer largo): 67 px × 1,41.
pub const STRIP_W: f32 = 94.0;
// AX 20/11 (base_principale_mixer_1440x900_IT.json): strip stretta 67 pt con slot da 58 a +4;
// strip dell'Inspector 118 pt con slot da 69 a +23; colonna etichette 119 pt (237…356).
/// Strip dell'Inspector: le due occupano i 190 pt del pannello (135 px × 1,41) meno i margini.
pub const STRIP_W_INSPECTOR: f32 = 118.0;
/// Larghezza del channel strip stretto del mixer. Logic 13 (ax/misure/mixer_confronto_12.3_13.0.json,
/// area editor e finestra Mixer): 73 pt (12.3: 67).
pub const STRIP_W_NARROW: f32 = 73.0;
/// Altezza di slot e pulsanti: Logic 13 22 pt (12.3: 18), nel mixer e nell'Inspector.
pub const SLOT_H: f32 = 22.0;
/// Campi del valore e del picco e popup Gruppo: 20 pt (12.3: 18).
pub const FIELD_H: f32 = 20.0;
/// Slot di un plug-in nel mixer: 20 pt sotto la «barra di inserimento» di 1 pt (passo 21).
pub const FILLED_H: f32 = 20.0;
/// Slot vuoti degli effetti audio: 22 pt a passo 21 (1 pt di sovrapposizione) e lo slot sottile di
/// 11 pt in fondo.
pub const SLOT_STEP: f32 = 21.0;
pub const THIN_SLOT_H: f32 = 11.0;
/// Pan: manopola 36×36 (12.3: 37×37).
pub const PAN_KNOB: f32 = 36.0;
/// Distanza fra la cima del fader (slider di 180) e la riga M/S: 187 (12.3: 182), cioè 7 pt sotto
/// il fondo dello slider; R/I e Bnc stanno subito sopra M/S.
pub const FADER_MS_GAP: f32 = 7.0;

/// Larghezza della colonna etichette condivisa fra tutte le strip: 68 px × 1,41.
pub const LABEL_W: f32 = 119.0;

/// Stile con cui si disegna il channel strip corrente: stretto (mixer) o largo (Inspector),
/// piatto (nell'Inspector le strip non hanno un fondo proprio) e colore di fondo.
#[derive(Clone, Copy)]
struct StripStyle {
    narrow: bool,
    flat: bool,
    bg: Color32,
}

thread_local! {
    static STYLE: std::cell::Cell<StripStyle> = const { std::cell::Cell::new(StripStyle { narrow: false, flat: false, bg: theme::MIXER_STRIP }) };
}

/// Imposta lo stile delle strip disegnate da qui in poi.
pub fn set_style(narrow: bool, flat: bool) {
    STYLE.with(|c| c.set(StripStyle { narrow, flat, bg: if flat { theme::INSPECTOR } else { theme::MIXER_STRIP } }));
}
fn style() -> StripStyle {
    STYLE.with(|c| c.get())
}
pub fn narrow() -> bool {
    style().narrow
}
/// Larghezza totale della strip corrente.
pub fn strip_w() -> f32 {
    let st = style();
    if st.narrow { STRIP_W_NARROW } else if st.flat { STRIP_W_INSPECTOR } else { STRIP_W }
}
fn pad() -> f32 {
    let st = style();
    // Logic 13: pulsanti a x 3 nella strip del mixer (12.3: 4) e a x 22 nell'Inspector (12.3: 23).
    if st.narrow { 3.0 } else if st.flat { 22.0 } else { 8.0 }
}
/// Margine destro (Logic 13: 4 pt nella strip stretta, 24 nell'Inspector; 12.3: 5 e 26).
fn pad_r() -> f32 {
    let st = style();
    if st.narrow { 4.0 } else if st.flat { 24.0 } else { 8.0 }
}
/// Larghezza utile (slot, pulsanti) della strip corrente: 66 stretta, 72 Inspector (12.3: 58, 69).
pub fn inner_w() -> f32 {
    strip_w() - pad() - pad_r()
}
/// Corpo del testo degli slot.
fn fs() -> f32 {
    // Testo 7 px negli screenshot × 1,41 ≈ 10 pt (mai sotto 9,5).
    let st = style();
    // Inspector: 6 px × 1,41 ≈ 8,5 pt, così «Effetto audio» entra intero come in ui_02.
    if st.narrow { 10.0 } else if st.flat { 8.5 } else { 10.5 }
}
/// Schiarisce (d > 0) o scurisce (d < 0) un grigio.
fn shade(c: Color32, d: i16) -> Color32 {
    let f = |x: u8| (x as i16 + d).clamp(0, 255) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}
/// Slot vuoto: appena più scuro del fondo della strip (Logic: 0x51 su 0x59, 0x6b su 0x73).
fn empty_fill() -> Color32 {
    // Logic 13 (PNG base_mixer_2560x1396): slot vuoti #333333 sulla strip selezionata #404040,
    // #171717 sulle altre (#262626).
    shade(style().bg, -13)
}
/// Slot di un plug-in ignorato (bypass): grigio come i pulsanti della strip, senza il blu.
pub(crate) fn bypassed_fill() -> Color32 {
    btn_fill()
}
/// Testo dello slot dato lo stato di accensione: ignorato = grigio, acceso = bianco.
pub(crate) fn slot_text_color(on: Option<bool>) -> Color32 {
    if on == Some(false) { theme::MIXER_LABEL } else { Color32::WHITE }
}
/// Pulsante grigio della strip (Read, M, S, Bnc, Impostazione): Logic 0x66 su 0x59.
fn btn_fill() -> Color32 {
    // Logic 13: pulsanti (Read, M, S, Gruppo) #4f4f4f sulla strip #404040.
    shade(style().bg, 15)
}
// Altezza del fader, dato lo spazio usato sopra: sotto restano i pulsanti e il nome.
thread_local! {
    /// Mixer ▸ Vista ▸ Fader lunghi (manuale): i fader del mixer occupano tutta l'altezza; senza,
    /// restano lunghi 180 pt come in Logic (AX 13: cursore volume 20×180 con il mixer alto 669).
    static TALL: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}
pub fn set_tall_faders(on: bool) {
    TALL.with(|c| c.set(on));
}
/// Altezza del fader con Fader lunghi acceso o spento (`room` = spazio disponibile).
pub fn fader_len(room: f32, tall: bool) -> f32 {
    if tall { room.max(crate::faderlaw::SLIDER_H) } else { crate::faderlaw::SLIDER_H }
}

pub fn fader_h(height: f32, used: f32) -> f32 {
    // Sotto lo slider: 2 pt, riga M/S (18), 5 pt, nome (24) e il margine della strip (AX:
    // slider 656…836, M/S 838, nome 861…885).
    // Inspector: 2 + 18 + 10 + 24 = 54 (fader fino a 845, M/S 847, nome 875…899).
    // `used` arriva alla riga dB (18 pt sopra lo slider).
    // Logic 13: riga dB 20 + 4, poi sotto lo slider 7 + M/S 22 + 3 + nome 26 (mixer) o
    // 7 + 22 + 6 + 24 (Inspector).
    let below = 24.0 + if style().flat { 59.0 } else { 58.0 };
    // Mai sotto i 180 pt di Logic: con poco spazio il mixer scorre, scale e testi non si schiacciano.
    // Nel mixer (strip strette) senza Fader lunghi: 180 pt fissi.
    let tall = !style().narrow || TALL.with(|c| c.get());
    fader_len(height - 4.0 - used - below, tall)
}

/// Sezioni del channel strip, dall'alto verso il basso: l'ordine è quello della colonna
/// etichette di Logic (S4 §4). Ogni strip «marca» l'inizio di una sezione (`sec_mark`) e tutte
/// le strip la allineano alla stessa quota, così le etichette restano allineate anche se le
/// strip hanno altezze diverse (mandate, slot, ecc.).
pub const SEC_SETTING: usize = 0;
pub const SEC_GR: usize = 1;
pub const SEC_EQ: usize = 2;
pub const SEC_MIDI_FX: usize = 3;
pub const SEC_INPUT: usize = 4;
pub const SEC_AUDIO_FX: usize = 5;
pub const SEC_SENDS: usize = 6;
pub const SEC_OUTPUT: usize = 7;
pub const SEC_GROUP: usize = 8;
pub const SEC_VCA: usize = 9;
pub const SEC_AUTO: usize = 10;
pub const SEC_ICON: usize = 11;
pub const SEC_PAN: usize = 12;
pub const SEC_DB: usize = 13;
pub const SEC_COUNT: usize = 14;

/// Etichette della colonna condivisa (None = riga senza etichetta: icona).
const SEC_LABELS: [Option<(&'static str, &'static str)>; SEC_COUNT] = [
    Some(("Impostazione", "Setting")),
    Some(("Riduzione guadagno", "Gain Reduction")),
    Some(("EQ", "EQ")),
    Some(("Effetto MIDI", "MIDI FX")),
    Some(("Ingresso", "Input")),
    Some(("Effetto audio", "Audio FX")),
    Some(("Mandate", "Sends")),
    Some(("Uscita", "Output")),
    Some(("Gruppo", "Group")),
    Some(("VCA", "VCA")),
    Some(("Automazione", "Automation")),
    // Logic 13: anche la riga dell'icona ha l'etichetta.
    Some(("Icona traccia", "Track Icon")),
    Some(("Panning", "Pan")),
    Some(("dB", "dB")),
];

/// Colore del modo di automazione (come i pulsanti di Logic).
pub fn auto_color(m: AutoMode) -> Color32 {
    match m {
        AutoMode::Off => Color32::from_gray(70),
        AutoMode::Read => Color32::from_rgb(0x4c, 0xa8, 0x5a),
        AutoMode::Touch => Color32::from_rgb(0xd8, 0xb0, 0x3a),
        AutoMode::Latch => Color32::from_rgb(0x9a, 0x6a, 0xd8),
        AutoMode::Write => Color32::from_rgb(0xd8, 0x4a, 0x4a),
    }
}

/// Canale da mostrare: una traccia, Stereo Out, il Master, l'anteprima o il clic.
#[derive(Clone, Copy, PartialEq)]
pub enum Strip {
    Track(usize),
    /// Stereo Out (uscita stereo).
    Master,
    /// Canale Master (volume finale, Mute e Dim).
    Final,
    /// Canale dell'anteprima (browser, loop).
    Preview,
    /// Canale del clic del metronomo.
    Click,
    /// Striscia d'ingresso (coppia di ingressi dell'interfaccia).
    Input(usize),
}

pub fn show(app: &mut SonoraApp, ui: &mut Ui) {
    // Barra del mixer, Logic 13 (AX `base_principale_mixer_2560x1396_IT.json` e
    // `mixer_finestra_default_1024x644_IT.json`, PNG `base_mixer_2560x1396`): alta 40 pt, fondo
    // #262626 con una riga #191919 sull'ultimo pt; controlli a +7 alti 26 (pulsanti interni 24 a
    // +8). Da sinistra: «Lascia la cartella» +9 (37), Modifica/Opzioni/Vista +52 (gruppo 232:
    // 85/79/64), «Mandate sui fader:», interruttore +407 (33) e menu a comparsa +440 (150);
    // Singolo/Tracce/Tutto (183: 66/61/52) centrati nella barra ma mai prima di 6 pt dopo il menu
    // delle mandate (finestra 1024: +596); a destra i filtri dei tipi (482: Audio 55, Strum. 61,
    // Aux 43, Bus 43, Ingresso 72, Uscita 59, Master/VCA 92, MIDI 48) che finiscono a −80, o il
    // menu dei filtri 64×26 a −144 quando non c'è posto (finestra 1024), e strip strette/ampie
    // (65: 31/31) a −74.
    const BAR_H: f32 = 40.0;
    let bar_bottom;
    {
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_H), Sense::hover());
        bar_bottom = bar.bottom();
        if std::env::var("SONORA_DEBUG_LAYOUT").is_ok() {
            eprintln!("mixer bar {:?} max {:?} screen {:?}", bar, ui.max_rect(), ui.ctx().content_rect());
        }
        ui.painter().rect_filled(bar, 0.0, crate::editorparity::chrome::BAR);
        ui.painter().line_segment([pos2(bar.left(), bar.bottom() - 0.5), pos2(bar.right(), bar.bottom() - 0.5)], Stroke::new(1.0, Color32::from_rgb(0x19, 0x19, 0x19)));
        let (l, r, y) = (bar.left(), bar.right(), bar.top() + 7.0);
        // L'AX dà i gruppi alti 26 a +7, ma nel PNG le pillole disegnate sono alte 24 a +8.
        let at = |x: f32, w: f32| Rect::from_min_size(pos2(x, y + 1.0), vec2(w, 24.0));
        let inner = at;
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(l + 9.0, y), vec2(37.0, 26.0))), |ui| crate::folderui::display_level_button(app, ui));
        let menus = [(inner(l + 53.0, 85.0), tx("Modifica", "Edit")), (inner(l + 139.0, 79.0), tx("Opzioni", "Options")), (inner(l + 219.0, 64.0), tx("Vista", "View"))];
        crate::timeline::seg_group(ui, &[at(l + 52.0, 232.0)], &[false]);
        for k in 1..3 {
            let x = menus[k].0.left() - 0.5;
            ui.painter().line_segment([pos2(x, y + 6.0), pos2(x, y + 20.0)], Stroke::new(1.0, Color32::from_rgb(0x4a, 0x4a, 0x4a)));
        }
        for (k, (rect, label)) in menus.into_iter().enumerate() {
            let resp = crate::timeline::seg_menu_button(ui, rect, label, 10 + k);
            egui::Popup::menu(&resp).show(|ui| match k {
                0 => crate::mixmenus::edit_menu(app, ui),
                1 => crate::mixmenus::options_menu(app, ui),
                _ => crate::mixmenus::view_menu(app, ui),
            });
        }
        // «Mandate sui fader:» (PNG: #8c8c8c… testo grigio chiaro) a destra, 6 pt prima dell'interruttore.
        ui.painter().text(pos2(l + 401.0, y + 13.0), Align2::RIGHT_CENTER, tx("Mandate sui fader:", "Sends on Faders:"), FontId::proportional(13.0), Color32::from_gray(0x9d));
        // Interruttore e menu Mandate sui fader (manuale: «Click the Sends on Faders On/Off
        // button … Choose an effect return channel from the Sends on Faders pop-up menu»).
        let pw = at(l + 407.0, 33.0);
        let on = app.sof.is_some();
        crate::timeline::seg_group(ui, &[pw], &[false]);
        if on {
            ui.painter().rect_filled(pw, CornerRadius::same(7), SOF_COLOR);
        }
        crate::widgets::paint_glyph(ui.painter(), pw.center(), crate::widgets::Glyph::Power, if on { Color32::WHITE } else { Color32::from_gray(0xdf) });
        if ui.interact(pw, egui::Id::unique("sof_power"), Sense::click()).on_hover_text(tx("Mandate sui fader: attiva/disattiva", "Sends on Faders On/Off")).clicked() {
            sof_toggle(app);
        }
        let pm = at(l + 440.0, 150.0);
        crate::timeline::seg_group(ui, &[pm], &[false]);
        let label = match app.sof {
            Some(b) => bus_name(app, b),
            None => tx("Non attivo", "Off").to_string(),
        };
        let presp = crate::timeline::popup_button(ui, pm, &label, 9_100);
        egui::Popup::menu(&presp).show(|ui| {
            if crate::theme::sel_label(ui, app.sof.is_none(), tx("Non attivo", "Off")).clicked() {
                app.sof = None;
                ui.close();
            }
            ui.separator();
            for b in sof_buses(app) {
                if crate::theme::sel_label(ui, app.sof == Some(b), bus_item_label(app, b)).clicked() {
                    sof_set(app, Some(b));
                    ui.close();
                }
            }
        });
        // Singolo / Tracce / Tutto.
        let vx = ((l + r) * 0.5 - 91.5).round().max(pm.right() + 6.0);
        let views_fit = vx + 183.0 <= r - 74.0 - 6.0;
        if views_fit {
            let views = [(inner(vx + 1.0, 66.0), 0u8, tx("Singolo", "Single")), (inner(vx + 68.0, 61.0), 1, tx("Tracce", "Tracks")), (inner(vx + 130.0, 52.0), 2, tx("Tutto", "All"))];
            crate::timeline::seg_group(ui, &[at(vx, 183.0)], &[false]);
            crate::timeline::seg_group(ui, &views.iter().map(|v| v.0).collect::<Vec<_>>(), &views.iter().map(|v| app.mixer_view == v.1).collect::<Vec<_>>());
            for (rect, k, label) in views {
                let lit = app.mixer_view == k;
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.0), if lit { Color32::WHITE } else { Color32::from_gray(0xdf) });
                if ui.interact(rect, egui::Id::unique(("mix_view", k)), Sense::click()).clicked() {
                    app.mixer_view = k;
                }
            }
        }
        let left_end = if views_fit { vx + 183.0 } else { pm.right() };
        // Filtri dei tipi di channel strip: nella barra se c'è posto, altrimenti nel menu.
        let filters: [(usize, &str, f32); 8] = [(0, tx("Audio", "Audio"), 55.0), (1, tx("Strum.", "Inst."), 61.0), (2, "Aux", 43.0), (3, "Bus", 43.0), (4, tx("Ingresso", "Input"), 72.0), (5, tx("Uscita", "Output"), 59.0), (6, "Master/VCA", 92.0), (7, "MIDI", 48.0)];
        let fx0 = r - 80.0 - 482.0;
        if fx0 >= left_end + 12.0 {
            crate::timeline::seg_group(ui, &[at(fx0, 482.0)], &[false]);
            let mut x = fx0 + 1.0;
            for (k, label, w) in filters {
                let rect = inner(x, w);
                x += w + 1.0;
                let lit = app.mixer_filter[k];
                if lit {
                    ui.painter().rect_filled(rect, CornerRadius::same(7), theme::BLUE_ON);
                }
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.0), if lit { Color32::WHITE } else { Color32::from_gray(0xdf) });
                if ui.interact(rect, egui::Id::unique(("mix_filter", k)), Sense::click()).clicked() {
                    app.mixer_filter[k] = !lit;
                }
            }
        } else if r - 144.0 >= left_end + 12.0 {
            let mr = at(r - 144.0, 64.0);
            crate::timeline::seg_group(ui, &[mr], &[false]);
            crate::widgets::paint_glyph(ui.painter(), mr.center() - vec2(8.0, 0.0), crate::widgets::Glyph::SnapMenu, Color32::WHITE);
            crate::widgets::paint_glyph(ui.painter(), mr.center() + vec2(14.0, 0.0), crate::widgets::Glyph::ChevronDown, Color32::from_gray(0xc8));
            let fresp = ui.interact(mr, egui::Id::unique("mix_filters"), Sense::click());
            egui::Popup::menu(&fresp).show(|ui| {
                for (k, l) in [(0usize, tx("Audio", "Audio")), (1, tx("Strumento", "Instrument")), (2, tx("Aux", "Aux")), (3, tx("Bus", "Bus")), (4, tx("Ingresso", "Input")), (5, tx("Uscita", "Output")), (6, tx("Master/VCA", "Master/VCA")), (7, "MIDI")] {
                    if crate::theme::sel_label(ui, app.mixer_filter[k], l).clicked() {
                        app.mixer_filter[k] = !app.mixer_filter[k];
                    }
                }
            });
        }
        // Strip strette / ampie (PNG: icona chiara sul blu, #363636 spenta).
        if r - 74.0 >= left_end + 6.0 {
            let wr = [inner(r - 73.0, 31.0), inner(r - 41.0, 31.0)];
            crate::timeline::seg_group(ui, &[at(r - 74.0, 65.0)], &[false]);
            crate::timeline::seg_group(ui, &wr, &[!app.mixer_wide, app.mixer_wide]);
            for (k, rect) in wr.into_iter().enumerate() {
                let wide = k == 1;
                let n = if wide { 2 } else { 3 };
                let gr = Rect::from_center_size(rect.center(), vec2(14.0, 11.0));
                let w = gr.width() / n as f32;
                let lit = app.mixer_wide == wide;
                let c = if lit { Color32::from_rgb(0xad, 0xcd, 0xe6) } else { Color32::from_gray(0xdf) };
                for j in 0..n {
                    ui.painter().rect_stroke(Rect::from_min_size(pos2(gr.left() + j as f32 * w, gr.top()), vec2(w, gr.height())), 1.0, Stroke::new(1.2, c), egui::StrokeKind::Inside);
                }
                let tip = if wide { tx("Channel strip ampie", "Wide Channel Strips") } else { tx("Channel strip strette", "Narrow Channel Strips") };
                if ui.interact(rect, egui::Id::unique(("mix_wide", k)), Sense::click()).on_hover_text(tip).clicked() {
                    app.mixer_wide = wide;
                }
            }
        }
    }
    // Le strip cominciano sotto la barra (AX: 274): area fissa, indipendente dal resto.
    let area = Rect::from_min_max(pos2(ui.max_rect().left(), bar_bottom), ui.max_rect().max);
    ui.allocate_rect(area, Sense::hover());
    let mut area_ui = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)));
    let ui = &mut area_ui;
    let strips = visible_strips(app);
    set_tall_faders(app.mixer_vopt.tall);
    // Logic 13: righe di effetti audio = il massimo fra le strip visibili.
    set_afx_rows(strips.iter().filter_map(|s| if let Strip::Track(i) = s { app.project.tracks.get(*i).map(afx_count) } else { None }).max().unwrap_or(0));
    // I fader di tutti i canali partono alla stessa altezza (come in Logic).
    app.mixer_align = app.mixer_align_next;
    app.mixer_align_next = 0.0;
    // Stessa cosa per le sezioni: ogni strip allinea le proprie sezioni alla quota comune,
    // così la colonna etichette resta allineata.
    app.mixer_sec_align = app.mixer_sec_next;
    app.mixer_sec_next = [f32::NAN; SEC_COUNT];
    begin_align();
    // In Logic l'intera strip (fino al nome) sta nel pannello; sotto i 250 pt si scorre.
    // AX: strip 274…885 (611 pt) con la barra di scorrimento sotto (885…900).
    let h = (ui.available_height() - 15.0).max(250.0);
    set_style(!app.mixer_wide, false);
    // Quote fisse di Logic solo con i componenti di default: con componenti nascosti le sezioni
    // si compattano (Vista ▸ Componenti della channel strip).
    set_setting_top(Some(35.0));
    COMPACT.with(|c| c.set(!crate::mixmenus::default_components(app)));
    ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, theme::MIXER_PANEL);
    let legend = !app.mixer_legend_hidden;
    let sel_idx = app.selected_track.and_then(|t| app.project.tracks.iter().position(|x| x.id == t));
    let mut legend_top = None;
    let out = egui::ScrollArea::both().id_salt("mixer").auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            // Strip affiancate senza spazio: passo 67 pt (AX 356, 423, 490), divisorio nell'ultima colonna.
            ui.spacing_mut().item_spacing.x = 0.0;
            if legend {
                // Solo lo spazio: le etichette si disegnano dopo, fisse a sinistra.
                let (r, _) = ui.allocate_exact_size(vec2(LABEL_W, (h - 4.0).max(0.0)), Sense::hover());
                legend_top = Some(r.top() + 4.0);
            }
            for s in strips {
                let r = strip(app, ui, s, h);
                // Vista ▸ Scorri fino a: la prima channel strip del tipo scelto (manuale).
                if app.mixer_scroll_kind == Some(crate::mixmenus::strip_kind(app, s)) {
                    ui.scroll_to_rect(r, Some(egui::Align::Min));
                    app.mixer_scroll_kind = None;
                }
                // Vista ▸ Scorri automaticamente fino alla selezione.
                if app.mixer_autoscroll && matches!(s, Strip::Track(i) if Some(i) == sel_idx) && app.mixer_scroll_to != app.selected_track {
                    ui.scroll_to_rect(r, None);
                    app.mixer_scroll_to = app.selected_track;
                }
            }
        });
    });
    if end_align(app) {
        ui.ctx().request_discard("allineamento delle strisce del mixer");
    }
    // Colonna delle etichette fissa durante lo scorrimento orizzontale (come in Logic): segue solo
    // quello verticale.
    if std::env::var("SONORA_DEBUG_LAYOUT").is_ok() {
        eprintln!("mixer scroll inner {:?} legend_top {:?} strip_top {}", out.inner_rect, legend_top, app.mixer_strip_top);
    }
    if let Some(top) = legend_top {
        label_column(app, ui, out.inner_rect, top);
    }
    set_setting_top(None);
    set_style(false, false);
}

/// Tipo di canale per i filtri del mixer: 0 Audio, 1 Strumento, 2 Aux, 6 Master/VCA, 7 MIDI.
pub(crate) fn kind(t: &engine::Track) -> usize {
    if t.vca {
        6
    } else if t.ext_midi.is_some() {
        7
    } else if t.is_aux_channel() || t.stack.is_some() {
        2
    } else if t.is_audio() {
        0
    } else {
        1
    }
}

/// Canali visibili secondo la vista (Singolo, Tracce, Tutto) e i filtri.
pub fn visible_strips(app: &SonoraApp) -> Vec<Strip> {
    let p = &app.project;
    let f = app.mixer_filter;
    let pass = |t: &engine::Track| !t.folder && f[kind(t)];
    let mut v: Vec<Strip> = Vec::new();
    match app.mixer_view {
        0 => {
            // Singolo: la traccia selezionata e i canali del suo percorso del segnale.
            if let Some(i) = app.selected_track.map(|t| p.channel_owner(t)).and_then(|t| p.tracks.iter().position(|x| x.id == t)) {
                v.push(Strip::Track(i));
                let mut k = 0;
                while k < v.len() {
                    if let Strip::Track(j) = v[k] {
                        let t = &p.tracks[j];
                        let mut next: Vec<usize> = t.sends.iter().filter_map(|s| p.tracks.iter().position(|x| x.aux_input == Some(s.bus))).collect();
                        if let Output::Bus(b) = t.output {
                            next.extend(p.tracks.iter().position(|x| x.aux_input == Some(b)));
                        }
                        next.extend(t.vca_assign.and_then(|a| p.tracks.iter().position(|x| x.id == a)));
                        for n in next {
                            if !v.contains(&Strip::Track(n)) {
                                v.push(Strip::Track(n));
                            }
                        }
                    }
                    k += 1;
                }
                // Le tracce MIDI esterne non hanno audio: solo il loro canale.
                if p.tracks[i].ext_midi.is_some() && p.tracks[i].ext_midi.as_ref().is_some_and(|x| x.audio_in.is_none()) {
                    return v;
                }
            }
            v.push(Strip::Master);
            v.push(Strip::Final);
            return hide_stereo_out(app, v);
        }
        1 => {
            // Vista ▸ Segui pila di tracce / Segui opzione Nascondi: le tracce chiuse in una pila o
            // nascoste nell'area tracce restano fuori dal mixer solo con l'opzione accesa.
            let vo = &app.mixer_vopt;
            let shown = |t: &engine::Track| (!vo.follow_stack || !p.track_hidden(t)) && (!vo.follow_hide || app.hide_view || !t.hidden);
            // Prima le tracce dell'area delle tracce, poi aux e VCA (come in Logic).
            for (i, t) in p.tracks.iter().enumerate() {
                // Le tracce che usano il channel strip di un'altra non hanno un canale proprio.
                if !t.channel_only && t.channel_of.is_none() && shown(t) && pass(t) {
                    v.push(Strip::Track(i));
                }
                // Vista ▸ Tracce cartella (manuale 13 p. 644: «A folder track in the Tracks area is
                // represented by a channel strip in the Mixer»): strip della cartella al suo posto.
                if t.folder && vo.folders && shown(t) {
                    v.push(Strip::Track(i));
                }
            }
            for (i, t) in p.tracks.iter().enumerate() {
                // Vista ▸ Channel strip flusso segnale: aux e uscite senza traccia (VCA a parte).
                if t.channel_only && pass(t) && (vo.signal_flow || t.vca) {
                    v.push(Strip::Track(i));
                }
            }
            if vo.sends_only {
                // Vista ▸ Canali con solo mandate: canali con mandate e canali con un bus in ingresso.
                v.retain(|s| match s {
                    Strip::Track(i) => !p.tracks[*i].sends.is_empty() || p.tracks[*i].aux_input.is_some(),
                    _ => true,
                });
            }
            if !vo.signal_flow {
                v.retain(|s| *s != Strip::Master);
                if f[6] {
                    v.push(Strip::Final);
                }
                return hide_stereo_out(app, v);
            }
        }
        _ => {
            // Tutto: tutti i canali, in ordine di tipo come in Logic (audio, anteprima,
            // strumenti, clic, aux, uscite, master e VCA, MIDI).
            let of = |k: usize| p.tracks.iter().enumerate().filter(move |(_, t)| t.channel_of.is_none() && !t.folder && kind(t) == k).map(|(i, _)| Strip::Track(i));
            if f[0] {
                v.extend(of(0));
                v.push(Strip::Preview);
            }
            if f[1] {
                v.extend(of(1));
                v.push(Strip::Click);
            }
            if f[2] {
                v.extend(of(2));
            }
            if f[4] {
                v.extend((0..crate::ctlsurf::input_pairs(app)).map(Strip::Input));
            }
            if f[5] {
                v.push(Strip::Master);
            }
            if f[6] {
                v.push(Strip::Final);
                v.extend(of(6));
            }
            if f[7] {
                v.extend(of(7));
            }
            return hide_stereo_out(app, v);
        }
    }
    if f[5] {
        v.push(Strip::Master);
    }
    if f[6] {
        v.push(Strip::Final);
    }
    hide_stereo_out(app, v)
}

/// Nei progetti surround il canale Stereo Out è nascosto se nessuna traccia vi esce.
fn hide_stereo_out(app: &SonoraApp, mut v: Vec<Strip>) -> Vec<Strip> {
    if !crate::surpan::show_stereo_out(app) {
        v.retain(|s| *s != Strip::Master);
    }
    v
}

// Allinea l'inizio di una sezione a quella delle altre strip e registra la quota per il
// fotogramma successivo (meccanismo della colonna etichette condivisa).
thread_local! {
    /// Vincoli di allineamento raccolti disegnando le strip: (sezione precedente nella stessa
    /// strip, sezione, distanza dal punto allineato della precedente, quota minima di Logic).
    /// L'indice SEC_COUNT indica la cima del fader.
    static ALIGN_CONS: std::cell::RefCell<Vec<(Option<usize>, usize, f32, Option<f32>)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Ultima sezione allineata della strip in corso e la sua quota (dalla cima del contenuto).
    static LAST_MARK: std::cell::Cell<(Option<usize>, f32)> = const { std::cell::Cell::new((None, 0.0)) };
    /// Scarto fra la cima usata da `align_fader` e la cima del contenuto della strip.
    static FADER_D: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

/// Inizio della raccolta dei vincoli di allineamento (mixer o strip dell'Inspector).
pub fn begin_align() {
    ALIGN_CONS.with(|c| c.borrow_mut().clear());
}

/// Fine della raccolta: calcola in un colpo solo le quote comuni delle sezioni e del fader (la
/// distanza fra una sezione e la precedente dipende solo dal contenuto, non dalle quote del
/// fotogramma prima), le scrive in `mixer_sec_next`/`mixer_align_next` e dice se sono cambiate
/// rispetto a quelle usate per disegnare (allora il fotogramma va ridisegnato: niente
/// sfarfallio né quote che «scivolano» per diversi fotogrammi).
pub fn end_align(app: &mut SonoraApp) -> bool {
    let cons = ALIGN_CONS.with(|c| std::mem::take(&mut *c.borrow_mut()));
    if cons.is_empty() {
        return false;
    }
    let mut pos = [f32::NAN; SEC_COUNT + 1];
    for _ in 0..=SEC_COUNT + 1 {
        let mut changed = false;
        for &(prev, s, gap, min) in &cons {
            let base = match prev {
                None => 0.0,
                Some(p) if pos[p].is_nan() => continue,
                Some(p) => pos[p],
            };
            let v = (base + gap).max(min.unwrap_or(f32::MIN));
            if pos[s].is_nan() || v > pos[s] + 0.01 {
                pos[s] = v;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut next = [f32::NAN; SEC_COUNT];
    next.copy_from_slice(&pos[..SEC_COUNT]);
    let fa = if pos[SEC_COUNT].is_nan() { 0.0 } else { pos[SEC_COUNT] - FADER_D.with(|c| c.get()) };
    let moved = (app.mixer_align - fa).abs() > 0.25
        || app.mixer_sec_align.iter().zip(next.iter()).any(|(a, b)| a.is_nan() != b.is_nan() || (a - b).abs() > 0.25);
    app.mixer_sec_next = next;
    app.mixer_align_next = fa;
    moved
}

pub(crate) fn sec_mark(app: &mut SonoraApp, ui: &mut Ui, sec: usize) {
    let used = ui.cursor().top() - app.mixer_strip_top;
    let (lp, lpos) = LAST_MARK.with(|c| c.get());
    ALIGN_CONS.with(|c| c.borrow_mut().push((lp, sec, used - lpos, logic_sec_offset(sec))));
    // Quota naturale della sezione (con la quota minima di Logic, se c'è): è quella che si
    // ricorda per il fotogramma successivo, così l'allineamento non resta «incollato» a valori
    // vecchi più grandi (es. dopo aver aperto una riga dell'Inspector o ridimensionato).
    let natural = match logic_sec_offset(sec) {
        Some(m) => used.max(m),
        None => used,
    };
    let a = app.mixer_sec_align[sec];
    let want = if a.is_nan() { natural } else { natural.max(a) };
    if want > used {
        ui.add_space(want - used);
    }
    let n = app.mixer_sec_next[sec];
    app.mixer_sec_next[sec] = if n.is_nan() { natural } else { n.max(natural) };
    LAST_MARK.with(|c| c.set((Some(sec), ui.cursor().top() - app.mixer_strip_top)));
}

thread_local! {
    /// Quota della riga Impostazione dalla cima del contenuto della strip (None: nessuna quota
    /// fissa). Mixer: 36 (AX: strip da 274, contenuto da 278, Impostazione a 314).
    static SETTING_TOP: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
}
pub fn set_setting_top(v: Option<f32>) {
    SETTING_TOP.with(|c| c.set(v));
}

thread_local! {
    /// Componenti nascosti nel mixer: solo la riga Impostazione resta alla quota di Logic, le
    /// altre sezioni si compattano.
    static COMPACT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Scarti delle sezioni dalla riga Impostazione, misurati nell'AX di Logic
/// (base_principale_mixer_1440x900_IT.json: mixer; base_principale_1440x900_IT.json: Inspector).
pub fn logic_rel_offsets(flat: bool) -> [Option<f32>; SEC_COUNT] {
    let mut v = [None; SEC_COUNT];
    let tab: &[(usize, f32)] = if flat {
        // Logic 13 (base_inspector_2560x1396_IT.json: Impostazione a 818).
        &[(SEC_SETTING, 0.0), (SEC_GR, 29.0), (SEC_EQ, 41.0), (SEC_INPUT, 83.0), (SEC_AUDIO_FX, 111.0), (SEC_SENDS, 162.0), (SEC_OUTPUT, 189.0), (SEC_GROUP, 216.0), (SEC_AUTO, 241.0), (SEC_PAN, 271.0), (SEC_DB, 314.0)]
    } else {
        // Logic 13 (base_principale_mixer_2560x1396_IT.json: Impostazione a 764; l'icona fra Read e
        // il pan è stimata dal PNG).
        &[(SEC_SETTING, 0.0), (SEC_GR, 29.0), (SEC_EQ, 41.0), (SEC_INPUT, 83.0), (SEC_AUDIO_FX, 111.0), (SEC_SENDS, 162.0), (SEC_OUTPUT, 189.0), (SEC_GROUP, 216.0), (SEC_AUTO, 241.0), (SEC_ICON, 268.0), (SEC_PAN, 310.0), (SEC_DB, 353.0)]
    };
    for &(s, o) in tab {
        v[s] = Some(o);
    }
    v
}

fn logic_sec_offset(sec: usize) -> Option<f32> {
    let base = SETTING_TOP.with(|c| c.get())?;
    let st = style();
    if !st.narrow && !st.flat {
        return None;
    }
    if !st.flat && sec != SEC_SETTING && COMPACT.with(|c| c.get()) {
        return None;
    }
    logic_rel_offsets(st.flat)[sec].map(|o| base + o)
}

/// Colonna delle etichette condivise: disegnata a sinistra delle strip, alla stessa quota
/// delle sezioni (Mixer ▸ Vista ▸ Nascondi legenda la toglie).
fn label_column(app: &mut SonoraApp, ui: &mut Ui, view: Rect, top: f32) {
    let col = Rect::from_min_max(view.min, pos2(view.left() + LABEL_W, view.bottom()));
    let p = ui.painter().with_clip_rect(col);
    // Fondo opaco: le strip scorrono sotto la colonna.
    p.rect_filled(col, 0.0, theme::MIXER_PANEL);
    let right = col.right() - 6.0;
    // Scala del fader (PNG base_mixer: 6, 3, 0 bianco, −3 … −40, ∞), tacca a destra del numero.
    if let Some((ftop, fh)) = last_fader_geom() {
        use crate::faderlaw as fl;
        // Etichette che si toccherebbero (−30/−40 a 5,5 pt) saltate: tacca sì, numero no.
        let ys: Vec<f32> = fl::FADER_LABELS.iter().map(|&v| fl::cap_center(fh, if v.is_finite() { fl::db_to_index_f(v) } else { 0.0 })).collect();
        let keep: Vec<bool> = fl::FADER_LABELS.iter().map(|&v| v == 0.0 || !v.is_finite()).collect();
        let vis = fl::visible_labels(&ys, &keep, fl::FADER_LABEL_GAP);
        for (k, v) in fl::FADER_LABELS.into_iter().enumerate() {
            let y = ftop + ys[k];
            let t = if v.is_finite() { format!("{}", v as i32) } else { "∞".to_string() };
            let c = if v == 0.0 { Color32::WHITE } else { Color32::from_gray(0xa0) };
            if vis[k] {
                p.text(pos2(right - 5.0, y), Align2::RIGHT_CENTER, t, FontId::proportional(8.0), c);
            }
            p.line_segment([pos2(right - 3.0, y.round() + 0.5), pos2(right + 4.0, y.round() + 0.5)], Stroke::new(1.0, if v == 0.0 { Color32::from_gray(0xd9) } else { Color32::from_gray(0x7b) }));
        }
    }
    for s in 0..SEC_COUNT {
        if app.mixer_sec_align[s].is_nan() {
            continue;
        }
        // Sezione vuota (stessa quota della successiva, es. Effetto MIDI senza strip MIDI): niente
        // etichetta, come in Logic.
        if s == SEC_MIDI_FX && !app.project.tracks.iter().any(|t| !t.is_audio() && !t.is_aux_channel()) {
            continue;
        }
        if s + 1 < SEC_COUNT && !app.mixer_sec_align[s + 1].is_nan() && (app.mixer_sec_align[s + 1] - app.mixer_sec_align[s]).abs() < 1.0 {
            continue;
        }
        if let Some((it, en)) = SEC_LABELS[s] {
            // Etichette da 11 pt (PNG base_mixer), allineate a 6 pt dal bordo destro della colonna.
            let f = FontId::proportional(11.0);
            let nxt = app.mixer_sec_align[SEC_MIDI_FX];
            if s == SEC_EQ && !nxt.is_nan() {
                p.text(pos2(right, top + (app.mixer_sec_align[s] + nxt) / 2.0), Align2::RIGHT_CENTER, tx(it, en), f, theme::MIXER_LABEL);
            } else {
                p.text(pos2(right, top + app.mixer_sec_align[s] + if s == SEC_GR { -2.0 } else { 1.0 }), Align2::RIGHT_TOP, tx(it, en), f, theme::MIXER_LABEL);
            }
        }
    }
}

/// Slot o pulsante della strip disegnato a mano: testo centrato, tagliato senza puntini se non
/// entra (come in Logic: «Impostazi», «Usct ster»).
fn slot_paint(ui: &mut Ui, text: &str, fill: Color32, fg: Color32, w: f32) -> egui::Response {
    slot_paint_h(ui, text, fill, fg, w, slot_h())
}

thread_local! {
    /// Altezza degli slot pieni in corso di disegno (20 nel mixer della 13, altrimenti SLOT_H).
    static SLOT_H_NOW: std::cell::Cell<f32> = const { std::cell::Cell::new(SLOT_H) };
    /// Righe di effetti audio del mixer: il massimo fra le strip visibili (Logic 13 riempie le
    /// strip con meno plug-in con slot vuoti fino a quel numero).
    static AFX_ROWS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
fn slot_h() -> f32 {
    SLOT_H_NOW.with(|c| c.get())
}
/// Numero di effetti audio di una traccia come slot del mixer.
pub fn afx_count(t: &engine::Track) -> usize {
    t.sfx.len() + t.inserts.len() + t.fx.comp_enabled as usize
}
pub fn set_afx_rows(n: usize) {
    AFX_ROWS.with(|c| c.set(n));
}
/// Slot degli effetti audio di una strip del mixer della 13 con `n` plug-in e `rows` righe comuni:
/// altezze degli slot vuoti (22 pieni, 11 il sottile in fondo). Senza plug-in in nessuna strip un
/// solo slot vuoto da 22.
pub fn afx_empty_slots(n: usize, rows: usize) -> Vec<f32> {
    if rows == 0 {
        return vec![SLOT_H];
    }
    let mut v = vec![SLOT_H; rows.saturating_sub(n)];
    v.push(THIN_SLOT_H);
    v
}

fn slot_paint_h(ui: &mut Ui, text: &str, fill: Color32, fg: Color32, w: f32, h: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let fill = if resp.hovered() { shade(fill, 12) } else { fill };
    // Logic 13: slot e pulsanti con gli angoli più arrotondati (raggio 5).
    ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
    if !text.is_empty() {
        // Inspector (ui_02): testo che non entra accorciato in fondo con «…» («Deluxe Cla…»);
        // nel mixer stretto Logic lo taglia («Impostazi»).
        let font = FontId::proportional(fs());
        let mut t = text.to_string();
        if !style().flat {
            // Mixer (Logic 13, PNG `ax/misure/png/mixer_area_editor_slot_2560x1396`): nomi
            // abbreviati senza «…» («Impostazio», «Ingrss1», «Usct stere»).
            // Margine di 5 pt per lato come nel PNG («Impostazio» 56 pt nello slot di 66).
            let fits = |t: &str| ui.painter().layout_no_wrap(t.to_string(), font.clone(), fg).size().x <= rect.width() - 10.0;
            t = logic_abbrev(text, fits);
        } else {
            let fits = |t: &str| ui.painter().layout_no_wrap(t.to_string(), font.clone(), fg).size().x <= rect.width() - 2.0;
            if !fits(&t) {
                let ch: Vec<char> = text.chars().collect();
                let mut k = ch.len();
                while k > 1 && !fits(&format!("{}…", ch[..k].iter().collect::<String>().trim_end())) {
                    k -= 1;
                }
                t = format!("{}…", ch[..k].iter().collect::<String>().trim_end());
            }
        }
        let g = ui.painter().layout_no_wrap(t, font, fg);
        let x = if g.size().x <= rect.width() - 2.0 { rect.center().x - g.size().x / 2.0 } else { rect.left() + 2.0 };
        let y = rect.center().y - g.size().y / 2.0;
        ui.painter().with_clip_rect(rect.shrink2(vec2(1.0, 0.0))).galley(pos2(x, y), g, fg);
    }
    resp
}

/// Abbreviazione dei nomi negli slot del mixer di Logic 13, ricavata dal PNG
/// `ax/misure/png/mixer_area_editor_slot_2560x1396` (regola di Sonora che riproduce i casi
/// visti): nomi brevi noti dei plug-in («Channel EQ» → «Chan EQ», «Multipressor» → «Multipr»,
/// «Limiter» → «Limit», solo se il nome intero non entra); poi, se il testo non entra ancora: 1) via le vocali minuscole, tranne la prima
/// lettera, da tutte le parole salvo l'ultima («Ingresso 1» → «Ingrss 1»); 2) via gli spazi davanti
/// alle cifre («Ingrss1»); 3) taglio a caratteri interi senza «…» («Usct stere», «Impostazio»).
pub(crate) fn logic_abbrev(text: &str, fits: impl Fn(&str) -> bool) -> String {
    let short = match text {
        "Channel EQ" => "Chan EQ",
        "Multipressor" => "Multipr",
        "Limiter" => "Limit",
        _ => text,
    };
    if fits(text) {
        return text.to_string();
    }
    if short != text {
        return short.to_string();
    }
    let words: Vec<&str> = text.split(' ').collect();
    let n = words.len();
    let step1: String = words
        .iter()
        .enumerate()
        .map(|(k, w)| {
            if k + 1 == n {
                w.to_string()
            } else {
                w.chars().enumerate().filter(|(i, c)| *i == 0 || !"aeiou".contains(*c)).map(|(_, c)| c).collect()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    if fits(&step1) {
        return step1;
    }
    let mut step2 = String::new();
    let ch: Vec<char> = step1.chars().collect();
    for (i, c) in ch.iter().enumerate() {
        if *c == ' ' && ch.get(i + 1).is_some_and(|d| d.is_ascii_digit()) {
            continue;
        }
        step2.push(*c);
    }
    if fits(&step2) {
        return step2;
    }
    let ch: Vec<char> = step2.chars().collect();
    let mut k = ch.len();
    while k > 1 && !fits(ch[..k].iter().collect::<String>().trim_end()) {
        k -= 1;
    }
    ch[..k].iter().collect::<String>().trim_end().to_string()
}

fn slot_button(ui: &mut Ui, text: &str, fill: Color32) -> egui::Response {
    slot_paint(ui, text, fill, Color32::WHITE, inner_w())
}

/// Slot pieno con le tre zone di Logic al passaggio del mouse (S4 §3): accensione a sinistra,
/// apri al centro, frecce (menu) a destra.
struct Zones {
    /// Clic sulla zona di accensione.
    power: bool,
    open: egui::Response,
    menu: egui::Response,
}

/// `on`: stato di accensione (None = lo slot non si può spegnere: niente zona a sinistra).
fn slot_zones(ui: &mut Ui, text: &str, fill: Color32, on: Option<bool>) -> Zones {
    let (rect, whole) = ui.allocate_exact_size(vec2(inner_w(), slot_h()), Sense::hover());
    let zw = 10.0;
    let left = Rect::from_min_max(rect.min, pos2(rect.left() + if on.is_some() { zw } else { 0.0 }, rect.bottom()));
    let right = Rect::from_min_max(pos2(rect.right() - zw, rect.top()), rect.max);
    let mid = Rect::from_min_max(pos2(left.right(), rect.top()), pos2(right.left(), rect.bottom()));
    let zp = ui.interact(left, whole.id.with("power"), Sense::click_and_drag());
    let open = ui.interact(mid, whole.id.with("open"), Sense::click());
    let menu = ui.interact(right, whole.id.with("menu"), Sense::click());
    let hov = ui.rect_contains_pointer(rect);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(2), fill);
    let fg = slot_text_color(on);
    let area = if hov { mid } else { rect };
    let g = p.layout_no_wrap(text.to_string(), FontId::proportional(fs()), fg);
    let x = if g.size().x <= area.width() - 2.0 { area.center().x - g.size().x / 2.0 } else { area.left() + 1.0 };
    p.with_clip_rect(area).galley(pos2(x, area.center().y - g.size().y / 2.0), g, fg);
    if hov {
        let hi = |r: &egui::Response| if r.hovered() { Color32::WHITE } else { Color32::from_white_alpha(170) };
        if on.is_some() {
            // Simbolo di accensione: cerchio aperto in alto con la stanghetta.
            let c = left.center();
            p.circle_stroke(c, 3.0, Stroke::new(1.0, hi(&zp)));
            p.line_segment([c - vec2(0.0, 4.5), c - vec2(0.0, 1.0)], Stroke::new(1.0, hi(&zp)));
        }
        // Frecce su/giù del menu.
        let c = right.center();
        let col = hi(&menu);
        p.line_segment([c + vec2(-2.5, -1.5), c + vec2(0.0, -4.0)], Stroke::new(1.0, col));
        p.line_segment([c + vec2(0.0, -4.0), c + vec2(2.5, -1.5)], Stroke::new(1.0, col));
        p.line_segment([c + vec2(-2.5, 1.5), c + vec2(0.0, 4.0)], Stroke::new(1.0, col));
        p.line_segment([c + vec2(0.0, 4.0), c + vec2(2.5, 1.5)], Stroke::new(1.0, col));
    }
    // Accensione: clic sul pulsante a sinistra; trascinando su/giù dal pulsante tutti gli slot
    // toccati passano allo stesso stato (manuale: «click a plug-in slot, then drag the pointer up
    // or down. All swiped plug-in slots switch to the same state»).
    let swipe_id = egui::Id::unique("mixer_bypass_swipe");
    let mut power = on.is_some() && zp.clicked();
    if let Some(cur) = on {
        if zp.drag_started() {
            ui.data_mut(|d| d.insert_temp(swipe_id, !cur));
            power = true;
        } else if let Some(target) = ui.data(|d| d.get_temp::<bool>(swipe_id)) {
            let down = ui.input(|i| i.pointer.primary_down());
            if down && hov && cur != target {
                power = true;
            }
        }
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        ui.data_mut(|d| d.remove_temp::<bool>(swipe_id));
    }
    Zones { power, open, menu }
}

/// Pulsante grigio della strip con testo colorato (Read, Bnc, Impostazione…).
fn gray_button(ui: &mut Ui, text: &str, fg: Color32) -> egui::Response {
    slot_paint(ui, text, btn_fill(), fg, inner_w())
}

/// Slot vuoto: appena accennato; nelle strip larghe porta scritta in grigio la sua etichetta
/// (Impostazione, EQ, Effetto MIDI, Effetto audio, Mandate, Gruppo…), come nell'Inspector di Logic.
fn empty_slot(ui: &mut Ui, label: &str) -> egui::Response {
    empty_slot_w(ui, label, inner_w())
}
fn empty_slot_w(ui: &mut Ui, label: &str, w: f32) -> egui::Response {
    slot_paint(ui, if narrow() { "" } else { label }, empty_fill(), theme::SLOT_EMPTY_TEXT, w)
}

/// Pulsante a lettera della strip (M, S, R, I, D): grigio, colorato quando è attivo.
pub(crate) fn strip_toggle(ui: &mut Ui, on: &mut bool, letter: &str, on_color: Color32, tooltip: &str) -> egui::Response {
    // Logic 13: M e S affiancati senza spazio (33 + 33 nel mixer, 36 + 36 nell'Inspector).
    let w = (inner_w() / 2.0).floor();
    let (rect, mut resp) = ui.allocate_exact_size(vec2(w, SLOT_H), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let bg = if *on { on_color } else if resp.hovered() { shade(btn_fill(), 12) } else { btn_fill() };
    ui.painter().rect_filled(rect, CornerRadius::same(2), bg);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, letter, FontId::proportional(fs() + 0.5), if *on { Color32::BLACK } else { Color32::WHITE });
    resp.on_hover_text(tooltip)
}

/// Riga vuota alta quanto una riga di pulsanti (tiene allineati M/S e nome fra le strip).
/// Riga di pulsanti larga metà strip, a destra, sul fondo del fader appena disegnato.
pub(crate) fn beside_fader(ui: &mut Ui, add: impl FnOnce(&mut Ui, f32)) {
    let w = (inner_w() / 2.0).floor();
    let right = ui.max_rect().right();
    // Logic 13: R/I e Bnc finiscono sulla riga M/S, 7 pt sotto il fondo dello slider.
    let bottom = ui.min_rect().bottom() + FADER_MS_GAP;
    let r = Rect::from_min_size(pos2(right - w, bottom - SLOT_H), vec2(w, SLOT_H));
    // Figlia senza allocazione: i pulsanti stanno sopra il fondo del fader e non spostano la riga
    // M/S che segue (prima Bnc e R/I abbassavano M/S e il nome di 2 pt rispetto alle altre strip).
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Min)));
    child.spacing_mut().item_spacing.x = 0.0;
    add(&mut child, w);
}

pub(crate) fn strip_toggle_w(ui: &mut Ui, on: &mut bool, letter: &str, on_color: Color32, tooltip: &str, w: f32) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(w, SLOT_H), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let bg = if *on { on_color } else if resp.hovered() { shade(btn_fill(), 12) } else { btn_fill() };
    ui.painter().rect_filled(rect.shrink2(vec2(0.5, 0.0)), CornerRadius::same(3), bg);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, letter, FontId::new(fs() + 0.5, egui::FontFamily::Name("bold".into())), if *on { Color32::BLACK } else if letter == "R" { theme::METER_RED } else { Color32::WHITE });
    resp.on_hover_text(tooltip)
}

pub(crate) fn blank_row(ui: &mut Ui) {
    ui.allocate_exact_size(vec2(1.0, SLOT_H), Sense::hover());
}

/// Riga di pulsanti a lettera centrata nella strip.
fn toggle_row(ui: &mut Ui, n: usize, add: impl FnOnce(&mut Ui)) {
    let w = (inner_w() / 2.0).floor();
    let tot = n as f32 * w;
    // Logic 13: M/S 7 pt sotto il fondo dello slider (mixer: slider 0…180, M +187; Inspector:
    // slider 1187…1367, M 1374). 12.3: 2 pt.
    ui.add_space(FADER_MS_GAP);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(((inner_w() - tot) / 2.0).max(0.0));
        add(ui);
    });
}

/// Misuratore della riduzione di guadagno (riga sottile sotto Impostazione).
fn gr_row(ui: &mut Ui, gr_db: f32) {
    // AX: misuratore della riduzione di guadagno 58×9 (Inspector 69×9).
    let (rect, _) = ui.allocate_exact_size(vec2(inner_w(), 9.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 1.0, empty_fill());
    let v = (gr_db / 20.0).clamp(0.0, 1.0);
    if v > 0.01 {
        p.rect_filled(Rect::from_min_max(pos2(rect.right() - v * rect.width(), rect.top()), rect.max), 1.0, theme::METER_YELLOW);
    }
}

/// Icona dei canali di uscita (Stereo Out, Master): riquadro colorato 28×22 con la forma d'onda,
/// come in Logic (PNG base_mixer_1440x900: #ff52da e #b078ff, forma d'onda grigio scuro).
fn out_icon(ui: &mut Ui, fill: Color32, wave: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(inner_w(), 22.0), Sense::hover());
    crate::icons::paint_tile(ui.painter(), rect.center() + vec2(0.0, 1.0), fill, wave);
}

/// Icona della traccia nella strip (riquadro 28×22 come nell'intestazione della traccia): il clic
/// apre la tavolozza delle icone.
fn track_icon(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    let (rect, resp) = ui.allocate_exact_size(vec2(inner_w(), 22.0), Sense::click());
    let t = &app.project.tracks[i];
    let icon = crate::icons::icon_of(t);
    if icon == 14 {
        let sel = app.selected_track == Some(t.id) || app.track_sel.contains(&t.id);
        crate::icons::paint_track(ui.painter(), Rect::from_center_size(rect.center() + vec2(0.0, 1.0), vec2(28.0, 22.0)), icon, theme::track_color(t.color), sel, false);
    } else {
        crate::icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(22.0, 22.0)), icon, theme::track_color(t.color));
    }
    egui::Popup::menu(&resp).show(|ui| {
        if let Some(n) = crate::icons::palette(ui, app.project.tracks[i].icon, Color32::from_gray(215)) {
            app.project.tracks[i].icon = n;
            ui.close();
        }
    });
}

/// Simbolo del formato del canale: un cerchio (mono) o due cerchi intrecciati (stereo).
fn format_glyph(p: &egui::Painter, c: egui::Pos2, stereo: bool, col: Color32) {
    if stereo {
        p.circle_stroke(c - vec2(2.0, 0.0), 3.0, Stroke::new(1.0, col));
        p.circle_stroke(c + vec2(2.0, 0.0), 3.0, Stroke::new(1.0, col));
    } else {
        p.circle_stroke(c, 3.0, Stroke::new(1.0, col));
    }
}

/// Un channel strip completo. Usato anche dall'inspector.
pub fn strip(app: &mut SonoraApp, ui: &mut Ui, s: Strip, height: f32) -> Rect {
    let selected = matches!(s, Strip::Track(i) if app.selected_track == Some(app.project.tracks[i].id));
    // Mixer: strip selezionata più chiara (Logic 0x73 contro 0x59); nell'Inspector le strip sono
    // piatte, sul fondo del pannello.
    let st = style();
    let fill = if st.flat { theme::INSPECTOR } else if selected { theme::MIXER_STRIP_SEL } else { theme::MIXER_STRIP };
    STYLE.with(|c| c.set(StripStyle { bg: fill, ..st }));
    let r = egui::Frame::new()
        .fill(fill)
        .inner_margin(egui::Margin { left: pad() as i8, right: pad_r() as i8, top: 4, bottom: 0 })
        .show(ui, |ui| {
            ui.set_width(inner_w());
            ui.set_min_height(height - 6.0);
            app.mixer_strip_top = ui.cursor().top();
            LAST_MARK.with(|c| c.set((None, 0.0)));
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.spacing_mut().interact_size.y = SLOT_H;
                let top = ui.cursor().top();
                match s {
                    Strip::Track(i) if app.project.tracks[i].folder => folder_strip(app, ui, i, height, top),
                    Strip::Track(i) if app.project.tracks[i].ext_midi.as_ref().is_some_and(|x| x.audio_in.is_none()) => midi_strip(app, ui, i, height, top),
                    Strip::Track(i) => track_strip(app, ui, i, height, top),
                    Strip::Master => master_strip(app, ui, height, top),
                    Strip::Final if crate::surpan::active(app) => crate::surpan::surround_master_strip(app, ui, height, top, strip_w(), SLOT_H),
                    Strip::Final => final_strip(app, ui, height, top),
                    Strip::Preview | Strip::Click => util_strip(app, ui, s, height, top),
                    Strip::Input(k) => crate::inputstrip::strip_ui(app, ui, k, height, top),
                }
            });
        })
        .response
        .rect;
    // Divisorio fra le strip del mixer (PNG: #464646 nell'ultima colonna).
    if !st.flat {
        ui.painter().line_segment([pos2(r.right() - 0.5, r.top()), pos2(r.right() - 0.5, r.bottom())], Stroke::new(1.0, Color32::from_rgb(0x46, 0x46, 0x46)));
    }
    // Barre delle superfici di controllo in cima al canale.
    let bar_id = match s {
        Strip::Track(i) => Some(app.project.tracks[i].id),
        Strip::Master => Some(crate::ctlsurf::MASTER),
        Strip::Input(k) => Some(crate::ctlsurf::INPUT_BASE + k as u64),
        _ => None,
    };
    if let Some(id) = bar_id {
        crate::ctlsurf::paint_bar(app, ui.painter(), id, r, true);
    }
    r
}

fn track_strip(app: &mut SonoraApp, ui: &mut Ui, i: usize, height: f32, top: f32) {
    let t = &app.project.tracks[i];
    let id = t.id;
    let vca = t.vca;
    let midi = !t.is_audio() && !t.is_aux_channel() && t.stack.is_none();
    let kn = PAN_KNOB; // Logic 13: manopola Pan 36×36
    // Vista ▸ Componenti della channel strip (solo nel mixer: le strip dell'Inspector li hanno tutti).
    let flat = style().flat;
    let on = |app: &SonoraApp, k: usize| flat || crate::mixmenus::comp_on(app, k);
    if !vca {
        // Ordine di Logic: Impostazione, Riduzione guadagno, EQ, Effetto MIDI, Ingresso,
        // Effetto audio, Mandate, Uscita.
        if on(app, crate::mixmenus::C_SETTING) {
            sec_mark(app, ui, SEC_SETTING);
            let slot = setting_slot(app, ui, i);
            // Campo «guadagno ingresso» sopra Impostazione (solo channel strip audio, come in Logic).
            if app.project.tracks[i].is_audio() && !app.project.tracks[i].channel_only {
                input_gain_field(app, ui, i, slot);
            }
        }
        if on(app, crate::mixmenus::C_GR) {
            sec_mark(app, ui, SEC_GR);
            let gr = app.project.tracks[i].sfx.iter().position(|f| matches!(f, engine::audiofx::AudioFx::Compressor { .. })).map(|si| engine::audiofx::fx_read(i, si, engine::audiofx::R_GR)).unwrap_or(0.0);
            gr_row(ui, gr);
        }
        if on(app, crate::mixmenus::C_EQ) {
            sec_mark(app, ui, SEC_EQ);
            eq_thumb(app, ui, i);
        }
        if on(app, crate::mixmenus::C_MIDI_FX) {
            sec_mark(app, ui, SEC_MIDI_FX);
            if midi {
                midi_fx_slots(app, ui, i);
            }
        }
        if on(app, crate::mixmenus::C_INPUT) {
            sec_mark(app, ui, SEC_INPUT);
            instrument_slot(app, ui, i);
        }
        if on(app, crate::mixmenus::C_AUDIO_FX) {
            sec_mark(app, ui, SEC_AUDIO_FX);
            audio_fx_slots(app, ui, i);
        }
        if on(app, crate::mixmenus::C_SENDS) {
            sec_mark(app, ui, SEC_SENDS);
            send_slots(app, ui, i);
        }
        if on(app, crate::mixmenus::C_OUTPUT) {
            sec_mark(app, ui, SEC_OUTPUT);
            output_slot(app, ui, i);
        }
    }
    if on(app, crate::mixmenus::C_GROUP) {
        sec_mark(app, ui, SEC_GROUP);
        group_slot(app, ui, i);
    }
    // Lo slot VCA è un componente nascosto di default (S4 §4): compare quando il progetto ha
    // almeno un VCA o con Vista ▸ Componenti ▸ VCA.
    if !vca && (app.project.tracks.iter().any(|t| t.vca) || !flat && crate::mixmenus::comp_on(app, crate::mixmenus::C_VCA)) {
        sec_mark(app, ui, SEC_VCA);
        vca_slot(app, ui, i);
    }
    if on(app, crate::mixmenus::C_AUTO) {
        sec_mark(app, ui, SEC_AUTO);
        auto_slot(app, ui, i);
    }
    // L'icona c'è solo nel mixer: le strip dell'Inspector non l'hanno.
    if !flat && crate::mixmenus::comp_on(app, crate::mixmenus::C_ICON) {
        sec_mark(app, ui, SEC_ICON);
        track_icon(app, ui, i);
    }
    // Pan (nei progetti surround: Surround Panner, Surround Balancer o 3D Object Panner).
    if on(app, crate::mixmenus::C_PAN) {
        sec_mark(app, ui, SEC_PAN);
    }
    if on(app, crate::mixmenus::C_PAN) && !vca && !crate::surpan::strip_pan(app, ui, i, inner_w()) {
        let stereo_src = matches!(app.project.tracks[i].instrument, Instrument::Plugin(_) | Instrument::Audio(_) | Instrument::Aux);
        if app.project.tracks[i].binaural.is_some() {
            // Panning binaurale: il piano con il puck sostituisce la manopola.
            let r = binaural_plane(ui, &mut app.project.tracks[i], kn);
            if r.double_clicked() {
                app.binaural_win = Some(id);
            }
            r.context_menu(|ui| pan_mode_menu(app, ui, i, stereo_src));
        } else if let Some(k) = app.sof.and_then(|b| app.project.tracks[i].sends.iter().position(|s| s.bus == b)) {
            // Mandate sui fader (manuale): con il Panning indipendente la manopola regola il pan
            // della mandata (tipo e posizione); senza, la mandata segue il pan del canale e la
            // manopola resta ferma.
            let indep = app.project.tracks[i].sends[k].indep;
            if indep {
                let s = &mut app.project.tracks[i].sends[k];
                let ring = (s.pan_stereo && stereo_src).then_some(theme::PAN_STEREO);
                let r = pan_knob_c(ui, &mut s.pan, kn, ring, true);
                let r = r.on_hover_text(engine::tf!("Pan della mandata: {} · doppio clic o Alt+clic: centro", "Send Pan: {} · double-click or Option-click: center", pan_label(s.pan)));
                r.context_menu(|ui| send_pan_mode_menu(app, ui, i, k, stereo_src));
                if app.project.tracks[i].sends[k].pan_stereo && stereo_src {
                    let mut w = app.project.tracks[i].sends[k].pan_spread * 100.0;
                    if ui.add(egui::DragValue::new(&mut w).range(0.0..=100.0).speed(0.5).suffix(" %")).on_hover_text(tx("Larghezza", "Spread")).changed() {
                        app.project.tracks[i].sends[k].pan_spread = (w / 100.0).clamp(0.0, 1.0);
                    }
                }
            } else {
                let mut v = app.project.tracks[i].pan;
                let _ = ui.add_enabled_ui(false, |ui| pan_knob_c(ui, &mut v, kn, None, true)).inner.on_disabled_hover_text(tx("La mandata segue il pan del canale (scegli Panning indipendente nel menu della mandata)", "The send follows the channel pan (choose Independent Pan in the send menu)"));
            }
        } else {
            let t = &mut app.project.tracks[i];
            // Pan stereo: anello verde come in Logic.
            let ring = (t.pan_stereo && stereo_src).then_some(theme::PAN_STEREO);
            let r = pan_knob(ui, &mut t.pan, kn, ring);
            let r = r.on_hover_text(engine::tf!("Pan: {} · doppio clic o Alt+clic: centro", "Pan: {} · double-click or Option-click: center", pan_label(t.pan)));
            if r.dragged() || r.clicked() {
                app.selected_track = Some(id);
            }
            r.context_menu(|ui| pan_mode_menu(app, ui, i, stereo_src));
            if app.project.tracks[i].pan_stereo && stereo_src {
                // Larghezza del Pan stereo (0–100 %).
                let mut w = app.project.tracks[i].pan_spread * 100.0;
                if ui.add(egui::DragValue::new(&mut w).range(0.0..=100.0).speed(0.5).suffix(" %")).on_hover_text(tx("Larghezza", "Spread")).changed() {
                    app.project.tracks[i].pan_spread = (w / 100.0).clamp(0.0, 1.0);
                }
            }
        }
    }
    let used = align_fader(app, ui, top);
    let meter = app.meters.get(i).copied().unwrap_or((0.0, 0.0));
    let fh = fader_h(height, used);
    let multi = crate::surpan::track_meter_chans(app, i);
    if let Instrument::Audio(p) = &app.project.tracks[i].instrument {
        set_mono_meter(!p.stereo);
    }
    // Mandate sui fader: il fader mostra e regola il livello della mandata scelta (colore delle
    // mandate); le strip senza quella mandata hanno il fader disattivato.
    match app.sof.filter(|_| !vca) {
        Some(b) => match app.project.tracks[i].sends.iter().position(|s| s.bus == b) {
            Some(k) => {
                SOF_TINT.with(|c| c.set(true));
                let mut lvl = app.project.tracks[i].sends[k].level_db;
                fader_ex(ui, &mut lvl, meter, fh, vca, multi.as_deref());
                app.project.tracks[i].sends[k].level_db = lvl.clamp(-60.0, 6.0);
            }
            None => {
                let mut v = app.project.tracks[i].volume_db;
                ui.add_enabled_ui(false, |ui| fader_ex(ui, &mut v, meter, fh, vca, multi.as_deref()));
            }
        },
        None => fader_ex(ui, &mut app.project.tracks[i].volume_db, meter, fh, vca, multi.as_deref()),
    }
    let t = &mut app.project.tracks[i];
    // R/I (solo canali audio) accanto al fondo del fader, a destra (AX: 390…418 × 818…836 nel
    // mixer, 59…92 × 827…845 nell'Inspector), come un pulsante diviso in due.
    if let Instrument::Audio(p) = &mut t.instrument {
        beside_fader(ui, |ui, w| {
            strip_toggle_w(ui, &mut p.armed, "R", theme::METER_RED, tx("Abilita registrazione", "Record Enable"), (w / 2.0).ceil());
            strip_toggle_w(ui, &mut p.monitor, "I", Color32::from_rgb(0xf0, 0x9a, 0x3a), tx("Monitoraggio ingresso", "Input Monitoring"), (w / 2.0).floor());
        });
    }
    toggle_row(ui, 2, |ui| {
        strip_toggle(ui, &mut t.mute, "M", theme::MUTE, tx("Muto", "Mute"));
        strip_toggle(ui, &mut t.solo, "S", theme::SOLO, tx("Assolo", "Solo"));
    });
    let col = if t.vca { Color32::from_rgb(0xc8, 0xc8, 0x70) } else { name_bar_color(theme::track_color(t.color)) };
    let name = t.name.clone();
    let resp = name_label(ui, &name, col);
    if resp.double_clicked() {
        app.rename = Some((crate::app::RenameTarget::Track(id), app.project.tracks[i].name.clone()));
    } else if resp.clicked() {
        app.click_track(id, ui.input(|i| i.modifiers.command || i.modifiers.shift));
    }
    let channel_only = app.project.tracks[i].channel_only;
    resp.context_menu(|ui| {
        if crate::theme::btn(ui, tx("Rinomina", "Rename")).clicked() {
            app.rename = Some((crate::app::RenameTarget::Track(id), app.project.tracks[i].name.clone()));
            ui.close();
        }
        if channel_only {
            if crate::theme::btn(ui, tx("Crea traccia", "Create Track")).clicked() {
                app.project.tracks[i].channel_only = false;
                ui.close();
            }
        }
        if crate::theme::btn(ui, tx("Elimina channel strip", "Delete Channel Strip")).clicked() {
            app.selected_track = Some(id);
            app.delete_selected_track();
            ui.close();
        }
    });
}

/// Etichetta del nome in fondo al channel strip.
pub(crate) fn name_label(ui: &mut Ui, name: &str, col: Color32) -> egui::Response {
    // Logic 13: campo del nome 72×26 3 pt sotto M/S (mixer) / 117×24 6 pt sotto (Inspector).
    // 12.3: 66×24 a 5 pt, 117×24 a 10 pt.
    ui.add_space(if style().flat { 4.0 } else { 1.0 });
    let (rect, resp) = ui.allocate_exact_size(vec2(inner_w(), if style().flat { 24.0 } else { 26.0 }), Sense::click());
    let st = style();
    if st.flat {
        // Inspector: nome in chiaro sul fondo del pannello, senza fascia colorata.
        let full = Rect::from_min_max(pos2(rect.left() - pad(), rect.top()), pos2(rect.right() + pad_r() - 1.0, rect.bottom()));
        ui.painter().with_clip_rect(full).text(full.center(), Align2::CENTER_CENTER, name, FontId::new(11.0, egui::FontFamily::Name("bold".into())), Color32::WHITE);
        return resp;
    }
    // Mixer: fascia del colore della traccia larga quanto la strip, testo bianco.
    let bar = Rect::from_min_max(pos2(rect.left() - pad(), rect.top()), pos2(rect.right() + pad_r() - 1.0, rect.bottom()));
    ui.painter().rect_filled(bar, 0.0, col);
    // Se non entra si accorcia al centro, come in Logic («Delu…assic»).
    let font = FontId::proportional(fs() + 0.5);
    let fits = |t: &str| ui.painter().layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x <= bar.width() - 2.0;
    let chars: Vec<char> = name.chars().collect();
    let mut shown = name.to_string();
    let mut keep = chars.len();
    while !fits(&shown) && keep > 2 {
        keep -= 1;
        shown = middle_ellipsis(&chars, keep);
    }
    let g = ui.painter().layout_no_wrap(shown, font.clone(), Color32::WHITE);
    let x = if g.size().x <= bar.width() - 2.0 { bar.center().x - g.size().x / 2.0 } else { bar.left() + 2.0 };
    ui.painter().with_clip_rect(bar).galley(pos2(x, bar.center().y - g.size().y / 2.0), g, Color32::WHITE);
    resp
}

/// Tiene `keep` caratteri di un nome, metà all'inizio e metà alla fine, con «…» in mezzo.
pub fn middle_ellipsis(chars: &[char], keep: usize) -> String {
    if keep >= chars.len() {
        return chars.iter().collect();
    }
    let a = keep.div_ceil(2);
    let b = keep - a;
    let head: String = chars[..a].iter().collect();
    let tail: String = chars[chars.len() - b..].iter().collect();
    format!("{head}…{tail}")
}

/// Manopola del panning come in Logic: disco grigio con bordo scuro e tacca; con il Pan stereo
/// l'anello è verde. Alt+clic riporta al centro.
fn pan_knob(ui: &mut Ui, v: &mut f32, size: f32, ring: Option<Color32>) -> egui::Response {
    pan_knob_c(ui, v, size, ring, false)
}

/// Manopola del pan; `sof` = colori di Mandate sui fader (arco e faccia verdi, come lo slot,
/// la manopola della mandata e il fader).
fn pan_knob_c(ui: &mut Ui, v: &mut f32, size: f32, ring: Option<Color32>, sof: bool) -> egui::Response {
    let mut r = knob(ui, v, -1.0, 1.0, 0.0, size, theme::ACCENT, true);
    if r.clicked() && ui.input(|i| i.modifiers.alt) {
        *v = 0.0;
        r.mark_changed();
    }
    paint_pan_knob_c(ui.painter(), r.rect.center(), size, *v, ring.is_some(), style().bg, sof);
    r
}

/// Valore intero del pan come in Logic: −64…+63 (`v` −1…+1).
pub fn pan_int(v: f32) -> i32 {
    ((v.clamp(-1.0, 1.0) * 64.0).round() as i32).clamp(-64, 63)
}

/// Angolo dell'indice in gradi da ore 12 (ax/misure/pan_mixer.json: −64 → −147°, +63 → +147°).
pub fn pan_angle_deg(v: i32) -> f32 {
    if v >= 63 { 147.0 } else { v as f32 / 64.0 * 147.0 }
}

/// Manopola del pan di Logic (pan_mixer.json, PNG base_mixer_pan_*): anello #4b4b4b aperto in
/// basso, faccia #9a9a9a, arco verde #53D769 da ore 12 (spazio di ~3,5°) fino all'indice, a 0
/// solo una tacchetta verde in alto; indice scuro; il numero con segno al centro se ≠ 0.
pub fn paint_pan_knob(p: &egui::Painter, c: egui::Pos2, size: f32, v: f32, stereo: bool, bg: Color32) {
    paint_pan_knob_c(p, c, size, v, stereo, bg, false);
}

pub fn paint_pan_knob_c(p: &egui::Painter, c: egui::Pos2, size: f32, v: f32, stereo: bool, bg: Color32, sof: bool) {
    use std::f32::consts::PI;
    let ro = size * 0.5;
    let ring_w = (size * 0.11).max(2.0);
    let rm = ro - ring_w / 2.0;
    p.circle_filled(c, ro + 0.5, bg);
    let at = |deg: f32, r: f32| c + vec2((deg * PI / 180.0).sin() * r, -(deg * PI / 180.0).cos() * r);
    let arc = |d0: f32, d1: f32, col: Color32| {
        let n = (((d1 - d0).abs() / 4.0).ceil() as usize).max(2);
        let pts: Vec<egui::Pos2> = (0..=n).map(|k| at(d0 + (d1 - d0) * k as f32 / n as f32, rm)).collect();
        p.add(egui::Shape::line(pts, Stroke::new(ring_w, col)));
    };
    // Logic 13 (PNG base_mixer_pan_*_2560x1396): anello #0d0d0d, arco verde #00d543, faccia piatta
    // #7a7a7a, tacca chiara corta vicino al bordo.
    arc(-150.0, 150.0, Color32::from_rgb(0x0d, 0x0d, 0x0d));
    let green = if sof { Color32::from_rgb(0x8c, 0xe8, 0x6a) } else { Color32::from_rgb(0x00, 0xd5, 0x43) };
    let iv = pan_int(v);
    let ang = pan_angle_deg(iv);
    if iv == 0 {
        arc(-2.0, 2.0, green);
    } else if iv > 0 {
        arc(3.5, ang, green);
    } else {
        arc(ang, -3.5, green);
    }
    let rf = ro - ring_w - 1.0;
    p.circle_filled(c, rf, if sof { SOF_COLOR } else { Color32::from_gray(0x7a) });
    if stereo {
        p.circle_stroke(c, rf, Stroke::new(1.0, theme::PAN_STEREO));
    }
    p.line_segment([at(ang, rf * 0.62), at(ang, rf * 0.88)], Stroke::new(1.2, Color32::from_gray(0xbd)));
    if iv != 0 && size >= 30.0 {
        let t = if iv > 0 { format!("+{iv}") } else { format!("{iv}") };
        p.text(c, Align2::CENTER_CENTER, t, FontId::new((size * 0.32).max(8.0), egui::FontFamily::Name("bold".into())), Color32::WHITE);
    }
}

/// Colori dei canali speciali, come in Logic.
/// Logic 13: la fascia del nome è il colore della traccia più saturo e più scuro (icona #59a8ff →
/// fascia #1b70b0; #ff52da → #b2008c; #b078ff → #6d35b1): saturazione × 1,75, luminosità × 0,69.
pub fn name_bar_color(c: Color32) -> Color32 {
    let (r, g, b) = (c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    if mx <= 0.0 {
        return c;
    }
    let s = ((mx - mn) / mx * 1.75).min(1.0);
    let v = mx * 0.69;
    // Ricostruisce mantenendo la tinta: ogni canale scala fra il minimo e il massimo.
    let f = |x: f32| {
        let t = if mx > mn { (x - mn) / (mx - mn) } else { 1.0 };
        ((v * (1.0 - s) + v * s * t) * 255.0).round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(f(r), f(g), f(b))
}

/// Logic 13 (PNG base_mixer_2560x1396): fasce del nome #b2008c (Stereo Out) e #6d35b1 (Master).
const STEREO_OUT_COL: Color32 = Color32::from_rgb(0xb2, 0x00, 0x8c);
const MASTER_COL: Color32 = Color32::from_rgb(0x6d, 0x35, 0xb1);

/// Stereo Out: effetti audio, pulsante Bnc, fader e M.
fn master_strip(app: &mut SonoraApp, ui: &mut Ui, height: f32, top: f32) {
    let flat = style().flat;
    let on_c = |app: &SonoraApp, k: usize| flat || crate::mixmenus::comp_on(app, k);
    // Impostazione: azzera il channel strip Stereo Out.
    if on_c(app, crate::mixmenus::C_SETTING) {
    sec_mark(app, ui, SEC_SETTING);
    let r = gray_button(ui, tx("Impostazione", "Setting"), theme::SLOT_EMPTY_TEXT);
    egui::Popup::menu(&r).show(|ui| {
        if crate::theme::btn(ui, tx("Reimposta channel strip", "Reset Channel Strip")).clicked() {
            app.project.master_inserts.clear();
            app.project.master_fx = engine::FxSettings { eq_on: false, comp_enabled: false, reverb_send: 0.0, ..Default::default() };
            app.project.master_pan = 0.0;
            app.project.master_volume_db = 0.0;
            ui.close();
        }
    });
    }
    if on_c(app, crate::mixmenus::C_GR) {
    sec_mark(app, ui, SEC_GR);
    let gr = app.project.master_sfx.iter().position(|f| matches!(f, engine::audiofx::AudioFx::Compressor { .. })).map(|si| engine::audiofx::fx_read(engine::audiofx::TI_MASTER, si, engine::audiofx::R_GR)).unwrap_or(0.0);
    gr_row(ui, gr);
    }
    if on_c(app, crate::mixmenus::C_EQ) {
        sec_mark(app, ui, SEC_EQ);
        master_eq_thumb(app, ui);
    }
    // Riga Ingresso: simbolo del formato del canale (stereo), come in Logic.
    sec_mark(app, ui, SEC_INPUT);
    let (fr, fresp) = ui.allocate_exact_size(vec2(inner_w(), SLOT_H), Sense::hover());
    ui.painter().rect_filled(fr, CornerRadius::same(2), btn_fill());
    format_glyph(ui.painter(), fr.center(), true, Color32::WHITE);
    fresp.on_hover_text(tx("Formato del canale: stereo", "Channel format: stereo"));
    // Nei progetti surround gli slot degli effetti dell'uscita stereo sono nascosti.
    if !crate::surpan::active(app) {
        sec_mark(app, ui, SEC_AUDIO_FX);
        sfx_slot_rows(app, ui, None);
        let inserts: Vec<(u64, String, bool)> = app.project.master_inserts.iter().map(|p| (p.uid, p.name.clone(), p.bypass)).collect();
        for (uid, name, bypass) in inserts {
            insert_button(app, ui, uid, &name, bypass);
        }
        let resp = empty_slot(ui, tx("Effetto audio", "Audio FX"));
        // Stesso menu degli slot delle corsie (slotmenu.rs).
        let room = app.project.master_sfx.len() < engine::audiofx::MAX_FX_SLOTS;
        let mut pick = None;
        egui::Popup::menu(&resp).show(|ui| pick = crate::slotmenu::audio_fx_menu(app, ui, crate::ctlsurf::MASTER, room, false));
        let mut add: Option<u8> = None;
        let mut chosen: Option<Option<vst3host::PluginInfo>> = None;
        match pick {
            Some(crate::slotmenu::FxPick::Sonora(k, _)) => add = Some(k),
            Some(crate::slotmenu::FxPick::Ext(info)) => chosen = Some(Some(info)),
            Some(crate::slotmenu::FxPick::Manager) => app.show_plugin_manager = true,
            None => {}
        }
        if let Some(Some(info)) = chosen {
            let mut r = crate::plugins::plugin_ref_from(&info);
            r.uid = app.project.alloc_id();
            if app.prefs.open_plugin_on_insert {
                app.prefswin.pending_editors.push(r.uid);
            }
            app.project.master_inserts.push(r);
        }
        // Slot «Mastering» sotto gli effetti dello Stereo Out (ui_02_mixer): testo grigio anche
        // nel mixer stretto; il clic inserisce il Mastering Assistant e ne apre la finestra.
        let has_ma = app.project.master_sfx.iter().any(|f| matches!(f, engine::audiofx::AudioFx::MasteringAssistant { .. }));
        if !has_ma && crate::prefs::mastering_button() && slot_paint(ui, tx("Mastering", "Mastering"), empty_fill(), theme::SLOT_EMPTY_TEXT, inner_w()).on_hover_text(tx("Mastering Assistant", "Mastering Assistant")).clicked() {
            add = Some(engine::audiofx::K_MASTERING);
        }
        // Le Mandate delle altre strip iniziano sotto lo slot Mastering (stessa quota, come in Logic).
        sec_mark(app, ui, SEC_SENDS);
        if let Some(k) = add {
            app.project.master_sfx.push(engine::audiofx::AudioFx::default_of(k));
            // B-063: la finestra si apre subito («Apri finestra del plugin all'inserimento»).
            if app.prefs.open_plugin_on_insert {
                let slot = app.project.master_sfx.len() - 1;
                crate::pluginwin::open(app, crate::pluginwin::PluginWin::Fx(crate::ctlsurf::MASTER, slot as u8));
            }
        }
    }
    if on_c(app, crate::mixmenus::C_GROUP) {
        sec_mark(app, ui, SEC_GROUP);
        out_group_slot(app, ui, false);
    }
    // Modalità automazione (Read/Off), icona e bilanciamento.
    if on_c(app, crate::mixmenus::C_AUTO) {
        sec_mark(app, ui, SEC_AUTO);
        let on = app.project.master_auto_read;
        if gray_button(ui, if on { "Read" } else { "Off" }, if on { theme::AUTO_READ_TEXT } else { theme::TEXT }).on_hover_text(tx("Modalità automazione", "Automation mode")).clicked() {
            app.project.master_auto_read = !on;
        }
    }
    if !flat && crate::mixmenus::comp_on(app, crate::mixmenus::C_ICON) {
        sec_mark(app, ui, SEC_ICON);
        out_icon(ui, Color32::from_rgb(0xff, 0x52, 0xda), Color32::from_rgb(0x62, 0x56, 0x60));
    }
    if on_c(app, crate::mixmenus::C_PAN) {
        sec_mark(app, ui, SEC_PAN);
        let kn = PAN_KNOB; // Logic 13: manopola Pan 36×36
        let bal = app.project.master_pan;
        pan_knob(ui, &mut app.project.master_pan, kn, None).on_hover_text(engine::tf!("Bilanciamento: {} · doppio clic o Alt+clic: centro", "Balance: {} · double-click or Option-click: center", pan_label(bal)));
    }
    let used = align_fader(app, ui, top);
    let fh = fader_h(height, used);
    let meter = app.master_meter;
    fader(ui, &mut app.project.master_volume_db, meter, fh, false);
    // Bnc (Esegui il bounce ▸ Progetto o sezione…) a destra del fondo del fader, come R/I
    // (AX: 457…485 × 818…836).
    let mut bounce = false;
    beside_fader(ui, |ui, w| {
        bounce = slot_paint(ui, "Bnc", btn_fill(), Color32::WHITE, w).on_hover_text(tx("Esegui il bounce del progetto o della sezione", "Bounce Project or Section")).clicked();
    });
    if bounce {
        app.export_wav();
    }
    toggle_row(ui, 2, |ui| {
        strip_toggle(ui, &mut app.project.stereo_mute, "M", theme::MUTE, tx("Muto", "Mute"));
        ui.add_space(((inner_w() - 2.0) / 2.0).floor());
    });
    name_label(ui, tx("Stereo Out", "Stereo Out"), STEREO_OUT_COL);
}

/// Master: volume finale di tutte le uscite, con Mute e Dim (−20 dB).
fn final_strip(app: &mut SonoraApp, ui: &mut Ui, height: f32, top: f32) {
    // ui_02: anche il Master ha lo slot Gruppo e il pulsante della modalità automazione.
    let flat = style().flat;
    if flat || crate::mixmenus::comp_on(app, crate::mixmenus::C_GROUP) {
        sec_mark(app, ui, SEC_GROUP);
        out_group_slot(app, ui, true);
    }
    if flat || crate::mixmenus::comp_on(app, crate::mixmenus::C_AUTO) {
        sec_mark(app, ui, SEC_AUTO);
        let on = app.project.final_auto_read;
        // PNG base_mixer: nel Master «Read» è bianco (non verde come nelle altre strip).
        if gray_button(ui, if on { "Read" } else { "Off" }, Color32::WHITE).on_hover_text(tx("Modalità automazione", "Automation mode")).clicked() {
            app.project.final_auto_read = !on;
        }
    }
    if flat || crate::mixmenus::comp_on(app, crate::mixmenus::C_ICON) {
        sec_mark(app, ui, SEC_ICON);
        out_icon(ui, Color32::from_rgb(0xb0, 0x78, 0xff), Color32::from_rgb(0x5d, 0x59, 0x62));
    }
    let used = align_fader(app, ui, top);
    let fh = fader_h(height, used);
    // Il canale Master non ha misuratore (in Logic: un solo campo dB e il fader).
    fader(ui, &mut app.project.final_db, (0.0, 0.0), fh, true);
    // Nessuna riga sotto il fader: M/D subito sotto (AX: 838).
    toggle_row(ui, 2, |ui| {
        strip_toggle(ui, &mut app.project.final_mute, "M", theme::MUTE, tx("Muto", "Mute"));
        strip_toggle(ui, &mut app.project.final_dim, "D", Color32::from_rgb(0x6c, 0xa8, 0xe8), tx("Dim: abbassa tutte le uscite di 20 dB", "Dim: lowers all outputs by 20 dB"));
    });
    name_label(ui, tx("Master", "Master"), MASTER_COL);
}

/// Canali Preview (anteprima) e Click (metronomo) della vista Tutto.
fn util_strip(app: &mut SonoraApp, ui: &mut Ui, s: Strip, height: f32, top: f32) {
    sec_mark(app, ui, SEC_OUTPUT);
    slot_button(ui, tx("Uscita stereo", "Stereo Output"), btn_fill());
    let used = align_fader(app, ui, top);
    let fh = fader_h(height, used);
    if s == Strip::Preview {
        fader(ui, &mut app.project.preview_db, (0.0, 0.0), fh, false);
        blank_row(ui);
        blank_row(ui);
        name_label(ui, tx("Preview", "Preview"), Color32::from_rgb(0x6c, 0xa8, 0xe8));
    } else {
        let mut db = app.project.click.volume_db;
        fader(ui, &mut db, (0.0, 0.0), fh, false);
        if db != app.project.click.volume_db {
            app.project.click.volume_db = db;
        }
        blank_row(ui);
        toggle_row(ui, 1, |ui| {
            let mut on = !app.project.metronome;
            if strip_toggle(ui, &mut on, "M", theme::MUTE, tx("Muto", "Mute")).clicked() {
                crate::recwin::toggle_metronome(app);
            }
        });
        let r = name_label(ui, tx("Click", "Click"), Color32::from_rgb(0x5a, 0xb8, 0x6a));
        if r.double_clicked() {
            app.pm.settings = true;
            app.pm.settings_tab = crate::projmgmt::TAB_METRONOME;
        }
    }
}

/// Channel strip MIDI (traccia MIDI esterna): Rev, Chor, pan, volume MIDI 0–127 e M.
/// Strip di una traccia cartella (Mixer ▸ Vista ▸ Tracce cartella). Il motore di Sonora non ha un
/// bus della cartella: le regioni delle tracce contenute suonano nei canali delle loro tracce
/// (`engine::folders`), quindi la strip non ha fader, pan né plug-in. Ha quello che il motore
/// applica davvero alla cartella: Muto e Assolo (che `playback_view` estende a tutto il
/// contenuto), il nome con il colore e il doppio clic che entra nella cartella (manuale 13
/// p. 644: «Double-click the folder track in the Mixer»). L'audit non ha un PNG di questa strip:
/// l'aspetto è quello delle strip della 13.
fn folder_strip(app: &mut SonoraApp, ui: &mut Ui, i: usize, height: f32, top: f32) {
    let id = app.project.tracks[i].id;
    let used = align_fader(app, ui, top);
    let fh = fader_h(height, used);
    let (area, resp) = ui.allocate_exact_size(vec2(inner_w(), FIELD_H + 4.0 + fh), Sense::click());
    // Icona della cartella al centro dell'area vuota.
    let c = area.center();
    let col = Color32::from_gray(0x8a);
    let body = Rect::from_center_size(c + vec2(0.0, 2.0), vec2(26.0, 18.0));
    ui.painter().rect_stroke(body, CornerRadius::same(2), Stroke::new(1.5, col), egui::StrokeKind::Inside);
    ui.painter().line_segment([pos2(body.left() + 1.0, body.top() - 3.0), pos2(body.left() + 10.0, body.top() - 3.0)], Stroke::new(1.5, col));
    if resp.double_clicked() {
        if let Some(rid) = app.project.tracks[i].regions.iter().find(|r| r.folder.is_some()).map(|r| r.id) {
            app.enter_folder(rid);
            return;
        }
    } else if resp.clicked() {
        app.click_track(id, ui.input(|i| i.modifiers.command || i.modifiers.shift));
    }
    let t = &mut app.project.tracks[i];
    toggle_row(ui, 2, |ui| {
        strip_toggle(ui, &mut t.mute, "M", theme::MUTE, tx("Muto", "Mute"));
        strip_toggle(ui, &mut t.solo, "S", theme::SOLO, tx("Assolo", "Solo"));
    });
    let name = app.project.tracks[i].name.clone();
    let col = name_bar_color(theme::track_color(app.project.tracks[i].color));
    let r = name_label(ui, &name, col);
    if r.double_clicked() {
        if let Some(rid) = app.project.tracks[i].regions.iter().find(|r| r.folder.is_some()).map(|r| r.id) {
            app.enter_folder(rid);
        }
    } else if r.clicked() {
        app.click_track(id, ui.input(|i| i.modifiers.command || i.modifiers.shift));
    }
}

/// Campo numerico della strip MIDI (Programma, Banco): «--» senza valore; trascinare cambia il
/// valore, Alt+clic lo toglie (Logic: il campo spento non invia nulla).
fn midi_value_field(ui: &mut Ui, label: &str, v: &mut Option<u16>, max: u16) {
    let text = match v {
        Some(n) => format!("{label} {n}"),
        None => format!("{label} --"),
    };
    let resp = db_field(ui, &text, inner_w());
    if resp.clicked() && ui.input(|i| i.modifiers.alt) {
        *v = None;
    } else if resp.dragged() {
        let d = (-resp.drag_delta().y / 3.0).round() as i32;
        if d != 0 {
            let cur = v.unwrap_or(0) as i32;
            *v = Some((cur + d).clamp(0, max as i32) as u16);
        }
    } else if resp.clicked() && v.is_none() {
        *v = Some(0);
    }
}

fn midi_strip(app: &mut SonoraApp, ui: &mut Ui, i: usize, height: f32, top: f32) {
    let id = app.project.tracks[i].id;
    let mut x = app.project.tracks[i].ext_midi.clone().unwrap_or_default();
    sec_mark(app, ui, SEC_INPUT);
    let port = if x.port.is_empty() { tx("Nessuna", "None").to_string() } else { x.port.clone() };
    if slot_button(ui, &port, Color32::from_rgb(0x3a, 0x5a, 0x3a)).clicked() {
        app.selected_track = Some(id);
        app.show_inspector = true;
    }
    // Mixer ▸ Vista ▸ Componenti channel strip MIDI (manuale 13 p. 641: Nome strumento,
    // Programma, Banco, Assegna 1…5). Assegna 1 e 2 sono le manopole Rev (CC 91) e Chor (CC 93)
    // del modello di Sonora; Assegna 3…5 non hanno un controllo nel modello e nel menu sono
    // disattivati. Nell'Inspector (strip piatte) si vedono sempre tutti.
    let mc = if style().flat { [true; 8] } else { app.mixer_vopt.midi_comp };
    if mc[0] {
        let name = format!("{} · {}", app.project.tracks[i].name, x.channel.max(1));
        slot_paint(ui, &name, empty_fill(), Color32::from_gray(0xc8), inner_w());
    }
    if mc[1] {
        let mut v = x.program.map(u16::from);
        midi_value_field(ui, tx("Prg", "Prg"), &mut v, 127);
        x.program = v.map(|n| n as u8);
    }
    if mc[2] {
        midi_value_field(ui, tx("Banco", "Bank"), &mut x.bank, 16383);
    }
    for (k, (label, v)) in [("Rev", &mut x.reverb), ("Chor", &mut x.chorus)].into_iter().enumerate() {
        if !mc[3 + k] {
            continue;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let mut f = v.unwrap_or(0) as f32;
            if knob(ui, &mut f, 0.0, 127.0, 0.0, 22.0, Color32::from_rgb(0x9c, 0xd8, 0x9c), false).on_hover_text(format!("{label}: {}", f.round() as u8)).changed() {
                *v = Some(f.round() as u8);
            }
            ui.label(RichText::new(label).size(9.5).color(theme::TEXT_DIM));
        });
    }
    sec_mark(app, ui, SEC_PAN);
    let mut pan = x.pan.map(|p| (p as f32 - 64.0) / 63.0).unwrap_or(0.0);
    if pan_knob(ui, &mut pan, if narrow() { 20.0 } else { 24.0 }, None).changed() {
        x.pan = Some((pan * 63.0 + 64.0).round().clamp(0.0, 127.0) as u8);
    }
    let used = align_fader(app, ui, top);
    let fh = fader_h(height, used);
    db_field(ui, &format!("{}", x.volume.unwrap_or(100)), inner_w());
    let mut vol = x.volume.unwrap_or(100) as f32;
    let (rect, resp) = ui.allocate_exact_size(vec2(16.0, fh), Sense::click_and_drag());
    let track = Rect::from_center_size(rect.center(), vec2(3.0, fh - 22.0));
    ui.painter().rect_filled(track, CornerRadius::same(1), theme::FADER_TRACK);
    let y = track.bottom() - vol / 127.0 * track.height();
    let cap = Rect::from_center_size(pos2(rect.center().x, y), vec2(11.0, 20.0));
    ui.painter().rect_filled(cap, CornerRadius::same(2), Color32::from_rgb(0xb8, 0xd8, 0xb8));
    if resp.dragged() {
        vol = (vol - resp.drag_delta().y / track.height() * 127.0).clamp(0.0, 127.0);
        x.volume = Some(vol.round() as u8);
    }
    let _ = resp.on_hover_text(tx("Volume MIDI (CC 7, 0–127)", "MIDI Volume (CC 7, 0–127)"));
    let t = &mut app.project.tracks[i];
    blank_row(ui);
    toggle_row(ui, 1, |ui| {
        strip_toggle(ui, &mut t.mute, "M", theme::MUTE, tx("Muto", "Mute"));
    });
    if t.ext_midi.as_ref() != Some(&x) {
        t.ext_midi = Some(x);
    }
    let name = app.project.tracks[i].name.clone();
    let r = name_label(ui, &name, Color32::from_rgb(0xa8, 0xd8, 0x8c));
    if r.clicked() {
        app.click_track(id, ui.input(|i| i.modifiers.command || i.modifiers.shift));
    }
}

/// Anteprima della curva dell'EQ del canale (come il riquadro EQ in cima al channel strip).
fn eq_thumb(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    let fx = app.project.tracks[i].fx.clone();
    let id = app.project.tracks[i].id;
    let (rect, resp) = ui.allocate_exact_size(vec2(inner_w(), eq_h()), Sense::click());
    let p = ui.painter();
    if eq_active(&fx) {
        p.rect_filled(rect, CornerRadius::same(2), theme::LCD_BG);
        crate::chaneqwin::thumb_curve(p, rect, &fx);
    } else {
        // EQ non inserito: riquadro appena accennato, con la scritta «EQ» nelle strip larghe.
        p.rect_filled(rect, CornerRadius::same(2), empty_fill());
        if !narrow() {
            p.text(rect.center(), Align2::CENTER_CENTER, "EQ", FontId::proportional(fs()), theme::SLOT_EMPTY_TEXT);
        }
    }
    if resp.on_hover_text(tx("Channel EQ (clic per aprire)", "Channel EQ (click to open)")).clicked() {
        app.selected_track = Some(id);
        crate::pluginwin::open(app, crate::pluginwin::PluginWin::Eq(id));
    }
}

/// Miniatura EQ del canale Stereo Out: il clic attiva il Channel EQ e apre i suoi controlli.
fn master_eq_thumb(app: &mut SonoraApp, ui: &mut Ui) {
    let fx = app.project.master_fx.clone();
    let (rect, resp) = ui.allocate_exact_size(vec2(inner_w(), eq_h()), Sense::click());
    let p = ui.painter();
    if eq_active(&fx) {
        p.rect_filled(rect, CornerRadius::same(2), theme::LCD_BG);
        crate::chaneqwin::thumb_curve(p, rect, &fx);
    } else {
        p.rect_filled(rect, CornerRadius::same(2), empty_fill());
        if !narrow() {
            p.text(rect.center(), Align2::CENTER_CENTER, "EQ", FontId::proportional(fs()), theme::SLOT_EMPTY_TEXT);
        }
    }
    if resp.clicked() {
        app.project.master_fx.eq_on = true;
        crate::pluginwin::open(app, crate::pluginwin::PluginWin::Eq(crate::ctlsurf::MASTER));
    }
    egui::Popup::menu(&resp).show(|ui| {
        let f = &mut app.project.master_fx;
        crate::theme::check_box(ui, &mut f.eq_on, "Channel EQ");
        for (l, v) in [(tx("Bassi", "Low"), &mut f.eq_low_db), (tx("Medi", "Mid"), &mut f.eq_mid_db), (tx("Alti", "High"), &mut f.eq_high_db)] {
            ui.add(egui::Slider::new(v, -24.0..=24.0).text(l).suffix(" dB"));
        }
    });
}

/// Altezza della miniatura EQ: 17 px (mixer stretto, ui_02) e 22 px (Inspector) × 1,41.
fn eq_h() -> f32 {
    // AX: EQ 58×29 nel mixer, 69×31 nell'Inspector.
    if narrow() { 29.0 } else { 31.0 }
}

/// L'EQ del canale è in uso (acceso e con almeno una banda diversa da 0 dB): solo allora la
/// miniatura mostra la curva; altrimenti resta il riquadro vuoto, come in Logic.
fn eq_active(fx: &engine::FxSettings) -> bool {
    fx.eq_on && (fx.eq_low_db != 0.0 || fx.eq_mid_db != 0.0 || fx.eq_high_db != 0.0)
}

/// Campo scuro della riga dB (valore del fader, picco).
fn db_field(ui: &mut Ui, text: &str, w: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, FIELD_H), Sense::click_and_drag());
    ui.painter().rect_filled(rect, CornerRadius::same(1), theme::DB_FIELD);
    ui.painter().with_clip_rect(rect).text(pos2(rect.left() + 2.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(fs()), Color32::WHITE);
    resp
}

/// Valore in dB come lo scrive Logic: una cifra decimale, virgola in italiano, senza «+».
pub fn db_text(db: f32) -> String {
    if db <= -95.0 {
        return "-∞".into();
    }
    let t = format!("{:.1}", if db.abs() < 0.05 { 0.0 } else { db });
    if tx("it", "en") == "it" { t.replace('.', ",") } else { t }
}

fn midi_fx_slots(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    let id = app.project.tracks[i].id;
    let names: Vec<&'static str> = app.project.tracks[i].midi_fx.iter().map(|f| f.name()).collect();
    for (k, n) in names.iter().enumerate() {
        let open = app.midi_fx_window == Some((id, k));
        let r = slot_button(ui, n, if open { theme::ACCENT.gamma_multiply(0.7) } else { theme::SLOT_INSTRUMENT });
        if r.clicked() {
            app.midi_fx_window = if open { None } else { Some((id, k)) };
        }
        r.context_menu(|ui| {
            if crate::theme::btn(ui, tx("Rimuovi", "Remove")).clicked() {
                app.project.tracks[i].midi_fx.remove(k);
                app.midi_fx_window = None;
                ui.close();
            }
        });
    }
    let r = empty_slot(ui, tx("Effetto MIDI", "MIDI FX"));
    egui::Popup::menu(&r).show(|ui| {
        // Campo Cerca in cima al menu (Logic 13).
        let qid = egui::Id::unique(("midi_fx_search", id));
        let q = crate::slotmenu::search_field(ui, qid);
        let list = crate::slotmenu::midi_fx_matches(&q);
        if list.is_empty() {
            ui.add_enabled(false, crate::theme::btnw(ui, tx("Nessun risultato", "No Results")));
        }
        for f in list {
            if crate::theme::btn(ui, f.name()).clicked() {
                app.project.tracks[i].midi_fx.push(f);
                app.midi_fx_window = Some((id, app.project.tracks[i].midi_fx.len() - 1));
                crate::slotmenu::reset_search(ui, qid);
                ui.close();
            }
        }
    });
}

fn instrument_slot(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    let t = &app.project.tracks[i];
    let id = t.id;
    let (_label, name, uid) = match &t.instrument {
        _ if t.ext_midi.is_some() => {
            let x = t.ext_midi.as_ref().unwrap();
            let port = if x.port.is_empty() { tx("Nessuna", "None").to_string() } else { x.port.clone() };
            match x.audio_in {
                Some((a, st)) => (tx("Ingresso", "Input"), format!("{} · {}", engine::AudioTrackParams { input: a, stereo: st, ..Default::default() }.input_label(), port), None),
                None => (tx("Uscita MIDI", "MIDI Out"), port, None),
            }
        }
        Instrument::Synth(_) => (tx("Strumento", "Instrument"), tx("Synth Sonora", "Sonora Synth").to_string(), None),
        Instrument::Drums(_) => (tx("Strumento", "Instrument"), tx("Drum machine", "Drum Machine").to_string(), None),
        Instrument::SessionPlayer(_) => (tx("Strumento", "Instrument"), "Session Player".to_string(), None),
        Instrument::Plugin(p) => (tx("Strumento", "Instrument"), p.name.clone(), Some(p.uid)),
        Instrument::Audio(a) => (tx("Ingresso", "Input"), a.input_label(), None),
        Instrument::Aux => {
            let n = if let Some(b) = t.aux_input {
                engine::bus_label(b)
            } else if let Some(po) = t.plugin_out {
                engine::tf!("Uscite {}-{}", "Outputs {}-{}", po.pair as u32 * 2 + 1, po.pair as u32 * 2 + 2)
            } else if t.stack == Some(engine::StackKind::Folder) {
                tx("Cartella", "Folder").into()
            } else {
                tx("Bus stack", "Stack Bus").into()
            };
            (tx("Ingresso", "Input"), n, None)
        }
    };
    let is_audio = t.is_audio();
    let is_aux = matches!(t.instrument, Instrument::Aux);
    let is_aux_ch = t.is_aux_channel();
    let ext = t.ext_midi.is_some();
    let byp = match &t.instrument {
        Instrument::Plugin(p) => Some(p.bypass),
        _ => None,
    };
    let open = uid.is_some_and(|u| app.plugin_editor_shown(u)) || (uid.is_none() && app.plugin_win == Some(crate::pluginwin::PluginWin::Inst(id)));
    let fill = if open {
        theme::ACCENT.gamma_multiply(0.7)
    } else if is_audio || matches!(t.instrument, Instrument::Aux) {
        shade(btn_fill(), 0x18)
    } else {
        theme::SLOT_INSTRUMENT
    };
    // Canali audio: il pulsantino del formato (mono/stereo) sta a sinistra dell'ingresso.
    let r = if is_audio {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            format_slot(app, ui, i);
            slot_paint(ui, &name, fill, Color32::WHITE, inner_w() - FORMAT_W - 2.0)
        })
        .inner
    } else if is_aux || ext {
        slot_button(ui, &name, fill)
    } else {
        // Slot strumento: accensione (bypass del plug-in), apri al centro, frecce = menu strumento.
        let z = slot_zones(ui, &name, fill, byp.map(|b| !b));
        if z.power {
            if let Some(p) = uid.and_then(|u| app.project.plugin_ref_mut(u)) {
                p.bypass = !p.bypass;
            }
        }
        egui::Popup::menu(&z.menu).show(|ui| crate::slotmenu::instrument_menu(app, ui, id));
        z.open.context_menu(|ui| crate::slotmenu::instrument_menu(app, ui, id));
        z.open
    };
    if r.clicked() {
        app.selected_track = Some(id);
        if let Some(u) = uid {
            app.toggle_plugin_editor(u);
        } else if app.project.tracks[i].ext_midi.is_some() {
            // Traccia MIDI esterna: la porta si sceglie nell'Inspector della traccia.
            app.show_inspector = true;
        } else if !is_audio && !matches!(app.project.tracks[i].instrument, Instrument::Aux) {
            crate::pluginwin::open(app, crate::pluginwin::PluginWin::Inst(id));
        }
    }
    // Ingresso di un aux: si sceglie il bus.
    if is_aux_ch && app.project.tracks[i].aux_input.is_some() {
        egui::Popup::menu(&r).show(|ui| {
            for b in 0..16u8 {
                if crate::theme::sel_label(ui, app.project.tracks[i].aux_input == Some(b), engine::bus_label(b)).clicked() {
                    app.project.tracks[i].aux_input = Some(b);
                    ui.close();
                }
            }
        });
    }
    // Strumenti multi-uscita: + aggiunge un aux per la coppia di uscite successiva (come in Logic).
    if let Some(u) = uid {
        let outs = app.plugins.output_buses(u);
        if outs > 0 {
            let used = app.project.tracks.iter().filter(|x| x.plugin_out.is_some_and(|po| po.track == id)).count();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if used < outs && ui.small_button("+").on_hover_text(tx("Aggiungi un canale aux per le uscite successive", "Add an aux channel for the next outputs")).clicked() {
                    app.add_output_aux(id, used as u8 + 1);
                }
                if used > 0 && ui.small_button("−").on_hover_text(tx("Togli l'ultimo canale aux delle uscite", "Remove the last output aux")).clicked() {
                    app.remove_output_aux(id);
                }
                ui.label(RichText::new(engine::tf!("{} usc.", "{} outs", (outs + 1) * 2)).size(9.0).color(theme::TEXT_DIM));
            });
        }
    }
}

fn insert_button(app: &mut SonoraApp, ui: &mut Ui, uid: u64, name: &str, bypass: bool) {
    // Plug-in ignorato: slot grigio con il nome in grigio, come in Logic (niente «off»).
    let fill = if bypass {
        bypassed_fill()
    } else if app.plugin_editor_shown(uid) {
        theme::ACCENT.gamma_multiply(0.7)
    } else {
        theme::SLOT_FX
    };
    let z = slot_zones(ui, name, fill, Some(!bypass));
    if z.power {
        if let Some(p) = app.project.plugin_ref_mut(uid) {
            p.bypass = !p.bypass;
        }
    } else if z.open.clicked() {
        app.toggle_plugin_editor(uid);
    }
    z.open.context_menu(|ui| insert_menu(app, ui, uid, bypass));
    egui::Popup::menu(&z.menu).show(|ui| insert_menu(app, ui, uid, bypass));
}

/// Menu di uno slot con un plug-in esterno.
fn insert_menu(app: &mut SonoraApp, ui: &mut Ui, uid: u64, bypass: bool) {
    if crate::theme::btn(ui, if bypass { tx("Riattiva", "Enable") } else { tx("Bypass", "Bypass") }).clicked() {
        if let Some(p) = app.project.plugin_ref_mut(uid) {
            p.bypass = !p.bypass;
        }
        ui.close();
    }
    if crate::theme::btn(ui, tx("Nessun plugin", "No Plug-in")).clicked() {
        app.remove_plugin(uid);
        app.project.master_inserts.retain(|p| p.uid != uid);
        ui.close();
    }
}

fn audio_fx_slots(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    // Logic 13 nel mixer (ax/misure/mixer_confronto_12.3_13.0.json): slot pieni 66×20 sotto una
    // barra di inserimento di 1 pt (passo 21), poi slot vuoti 66×22 a passo 21 fino al numero di
    // plug-in della strip che ne ha di più, e uno slot sottile 66×11 in fondo; senza plug-in in
    // nessuna strip un solo slot vuoto 66×22. Nell'Inspector uno slot vuoto dopo i plug-in.
    let mixer13 = narrow();
    let n = afx_count(&app.project.tracks[i]);
    let rows = AFX_ROWS.with(|c| c.get()).max(n);
    let empties = if mixer13 { afx_empty_slots(n, rows) } else { vec![SLOT_H] };
    ui.scope(|ui| {
        if mixer13 {
            ui.spacing_mut().item_spacing.y = 0.0;
            SLOT_H_NOW.with(|c| c.set(FILLED_H));
        }
        afx_filled_slots(app, ui, i, mixer13);
        SLOT_H_NOW.with(|c| c.set(SLOT_H));
        for (k, h) in empties.iter().enumerate() {
            if mixer13 && k > 0 {
                ui.add_space(SLOT_STEP - SLOT_H);
            }
            let resp = slot_paint_h(ui, if narrow() { "" } else { tx("Effetto audio", "Audio FX") }, empty_fill(), theme::SLOT_EMPTY_TEXT, inner_w(), *h);
            afx_slot_menu(app, ui, i, resp, k);
        }
    });
}

/// Slot pieni degli effetti audio (compressore del canale, effetti di Sonora, plug-in esterni).
fn afx_filled_slots(app: &mut SonoraApp, ui: &mut Ui, i: usize, bars: bool) {
    let id = app.project.tracks[i].id;
    if bars && afx_count(&app.project.tracks[i]) > 0 {
        ui.add_space(1.0);
        ui.spacing_mut().item_spacing.y = 1.0;
    }
    // Vecchio compressore del canale (impostazioni EQ/compressore di base) mostrato come slot.
    let comp = app.project.tracks[i].fx.comp_enabled;
    if comp {
        let r = slot_button(ui, tx("Compressore", "Compressor"), Color32::from_rgb(0x3f, 0x4f, 0x3a));
        if r.clicked() {
            app.selected_track = Some(id);
            app.show_inspector = true;
        }
        r.context_menu(|ui| {
            if crate::theme::btn(ui, tx("Rimuovi", "Remove")).clicked() {
                app.project.tracks[i].fx.comp_enabled = false;
                ui.close();
            }
        });
    }
    // Slot «Effetti di Sonora»: EQ, dinamica, misuratori, utility e delay (max 8).
    sfx_slot_rows(app, ui, Some(i));
    // Catena laterale: si sceglie nell'intestazione della finestra del plug-in, come in Logic.
    let inserts: Vec<(u64, String, bool)> = app.project.tracks[i].inserts.iter().map(|p| (p.uid, p.name.clone(), p.bypass)).collect();
    for (uid, name, bypass) in inserts {
        insert_button(app, ui, uid, &name, bypass);
    }
    if bars {
        ui.spacing_mut().item_spacing.y = 0.0;
        // Lo slot vuoto che segue comincia subito sotto l'ultimo plug-in (senza barra).
        if afx_count(&app.project.tracks[i]) > 0 {
            ui.add_space(-1.0);
        }
    }
}

/// Menu di uno slot vuoto degli effetti audio (slotmenu.rs); Alt+clic mostra anche i Legacy.
fn afx_slot_menu(app: &mut SonoraApp, ui: &mut Ui, i: usize, resp: egui::Response, k: usize) {
    let id = app.project.tracks[i].id;
    if resp.clicked() {
        app.selected_track = Some(id);
        let alt = ui.input(|i| i.modifiers.alt);
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(("fx_slot_legacy", id)), alt));
    }
    let legacy = ui.data(|d| d.get_temp::<bool>(egui::Id::unique(("fx_slot_legacy", id)))).unwrap_or(false);
    let room = app.project.tracks[i].sfx.len() < engine::audiofx::MAX_FX_SLOTS;
    let mut pick = None;
    let _ = k;
    egui::Popup::menu(&resp).show(|ui| pick = crate::slotmenu::audio_fx_menu(app, ui, id, room, legacy));
    let (mut add, mut dual): (Option<u8>, bool) = (None, false);
    match pick {
        Some(crate::slotmenu::FxPick::Sonora(k, d)) => {
            add = Some(k);
            dual = d;
        }
        Some(crate::slotmenu::FxPick::Ext(info)) => app.add_insert(id, &info),
        Some(crate::slotmenu::FxPick::Manager) => app.show_plugin_manager = true,
        None => {}
    }
    if let Some(k) = add {
        app.project.tracks[i].sfx.push(engine::audiofx::AudioFx::default_of(k));
        let slot = app.project.tracks[i].sfx.len() - 1;
        app.project.tracks[i].set_sfx_dual(slot, dual);
        // B-063: la finestra si apre subito («Apri finestra del plugin all'inserimento»).
        if app.prefs.open_plugin_on_insert {
            crate::pluginwin::open(app, crate::pluginwin::PluginWin::Fx(id, slot as u8));
        }
    }
}

/// Colore di uno slot in base alla categoria dell'effetto.
pub fn sfx_color(kind: u8) -> Color32 {
    let cat = engine::audiofx::AudioFx::category_of(kind) as usize;
    // 0 EQ, 1 dinamica, 2 misuratori, 3 utilità, 4 delay, 5 riverberi,
    // 6 modulazione, 7 intonazione, 8 distorsione, 9 specializzati, 10 filtro,
    // 11 imaging, 12 legacy, 13 amplificatori, 14 multi-effetti, 15 mastering.
    const COLORS: [Color32; 16] = [
        Color32::from_rgb(0x2e, 0x4a, 0x5f),
        Color32::from_rgb(0x4f, 0x3a, 0x2c),
        Color32::from_rgb(0x37, 0x4a, 0x36),
        Color32::from_rgb(0x44, 0x3c, 0x52),
        Color32::from_rgb(0x2b, 0x4a, 0x4a),
        Color32::from_rgb(0x3d, 0x4f, 0x63),
        Color32::from_rgb(0x53, 0x3d, 0x5f),
        Color32::from_rgb(0x5a, 0x4a, 0x35),
        Color32::from_rgb(0x5c, 0x30, 0x2b),
        Color32::from_rgb(0x2f, 0x4d, 0x52),
        Color32::from_rgb(0x40, 0x46, 0x2c),
        Color32::from_rgb(0x4a, 0x38, 0x2e),
        Color32::from_rgb(0x3a, 0x3a, 0x3a),
        Color32::from_rgb(0x5b, 0x39, 0x22),
        Color32::from_rgb(0x3b, 0x33, 0x55),
        Color32::from_rgb(0x2c, 0x4c, 0x4c),
    ];
    COLORS.get(cat).copied().unwrap_or(Color32::from_rgb(0x3d, 0x3d, 0x3d))
}

/// Righe degli slot «Effetti di Sonora»: una per effetto, il clic apre la finestra.
/// `i` = Some(indice traccia), None = canale Stereo Out (effetti master).
/// Voce di un effetto nel menu dello slot con il sottomenu dei formati (come in Logic):
/// `Some(false)` = Stereo, `Some(true)` = Dual mono.
pub(crate) fn format_item(ui: &mut Ui, label: &str) -> Option<bool> {
    let mut pick = None;
    crate::theme::menu_btn(ui, label, |ui| {
        if crate::theme::btn(ui, tx("Stereo", "Stereo")).clicked() {
            pick = Some(false);
        }
        if crate::theme::btn(ui, tx("Dual mono", "Dual Mono")).clicked() {
            pick = Some(true);
        }
    });
    pick
}

fn sfx_slot_rows(app: &mut SonoraApp, ui: &mut Ui, i: Option<usize>) {
    let (tid, sfx) = match i {
        Some(i) => (app.project.tracks[i].id, app.project.tracks[i].sfx.clone()),
        None => (crate::ctlsurf::MASTER, app.project.master_sfx.clone()),
    };
    for (slot, fx) in sfx.iter().enumerate() {
        // Slot grigio come in Logic; quello aperto è evidenziato.
        let open = app.plugin_win == Some(crate::pluginwin::PluginWin::Fx(tid, slot as u8));
        // Ignorato: slot grigio e nome in grigio, come in Logic (il nome resta quello del plug-in).
        let col = if !fx.enabled() { bypassed_fill() } else if open { theme::SLOT_FX_OPEN } else { theme::SLOT_FX };
        let mut label = fx.label();
        let dual = i.is_some_and(|i| app.project.tracks[i].sfx_is_dual(slot));
        if dual {
            label = format!("{label} (DM)");
        }
        let en = fx.enabled();
        let z = slot_zones(ui, &label, col, Some(en));
        let r = if dual { z.open.on_hover_text(tx("Dual mono: due istanze mono su L e R", "Dual Mono: two mono instances on L and R")) } else { z.open };
        // Zona di accensione: attiva/disattiva l'effetto (anche Alt+clic al centro).
        if z.power || (r.clicked() && ui.input(|i| i.modifiers.alt)) {
            match i {
                Some(i) => app.project.tracks[i].sfx[slot].set_enabled(!en),
                None => app.project.master_sfx[slot].set_enabled(!en),
            }
        } else if r.clicked() {
            if i.is_some() {
                app.selected_track = Some(tid);
            }
            crate::pluginwin::open(app, crate::pluginwin::PluginWin::Fx(tid, slot as u8));
        }
        r.context_menu(|ui| sfx_slot_menu(app, ui, i, tid, slot));
        egui::Popup::menu(&z.menu).show(|ui| sfx_slot_menu(app, ui, i, tid, slot));
    }
}

/// Menu di uno slot effetto pieno (zona delle frecce o clic destro).
fn sfx_slot_menu(app: &mut SonoraApp, ui: &mut Ui, i: Option<usize>, tid: u64, slot: usize) {
    if crate::theme::btn(ui, tx("Apri", "Open")).clicked() {
        crate::pluginwin::open(app, crate::pluginwin::PluginWin::Fx(tid, slot as u8));
        ui.close();
    }
    if let Some(i) = i {
        let d = app.project.tracks[i].sfx_is_dual(slot);
        crate::theme::menu_btn(ui, tx("Formato", "Format"), |ui| {
            if crate::theme::sel_label(ui, !d, tx("Stereo", "Stereo")).clicked() {
                app.project.tracks[i].set_sfx_dual(slot, false);
                ui.close();
            }
            if crate::theme::sel_label(ui, d, tx("Dual mono", "Dual Mono")).clicked() {
                app.project.tracks[i].set_sfx_dual(slot, true);
                ui.close();
            }
        });
    }
    if crate::theme::btn(ui, tx("Rimuovi", "Remove")).clicked() {
        match i {
            Some(i) => {
                app.project.tracks[i].remove_sfx(slot);
            }
            None => {
                app.project.master_sfx.remove(slot);
            }
        }
        if app.plugin_win == Some(crate::pluginwin::PluginWin::Fx(tid, slot as u8)) {
            app.plugin_win = None;
        }
        ui.close();
    }
}

/// Nome di un bus: quello del canale aux che lo riceve, come in Logic ("Bus 1 → Riverbero").
/// Colore della modalità Mandate sui fader (slot, manopola, cappuccio del fader e interruttore).
pub const SOF_COLOR: Color32 = Color32::from_rgb(0x3c, 0x9a, 0x4a);

thread_local! {
    /// Il prossimo fader è in modalità Mandate sui fader (cappuccio colorato).
    static SOF_TINT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Bus di ritorno effetti usati da almeno una mandata, in ordine (menu Mandate sui fader).
pub fn sof_buses(app: &SonoraApp) -> Vec<u8> {
    let mut v: Vec<u8> = app.project.tracks.iter().flat_map(|t| t.sends.iter().map(|s| s.bus)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

pub fn sof_set(app: &mut SonoraApp, b: Option<u8>) {
    app.sof = b;
    if b.is_some() {
        app.sof_last = b;
    }
}

/// Interruttore Mandate sui fader: riaccende l'ultima mandata scelta (o la prima).
pub fn sof_toggle(app: &mut SonoraApp) {
    if app.sof.is_some() {
        app.sof = None;
        return;
    }
    let buses = sof_buses(app);
    let b = app.sof_last.filter(|b| buses.contains(b)).or(buses.first().copied());
    sof_set(app, b);
}

/// Scorri tra le mandate: le mandate della traccia selezionata nell'ordine degli slot (dopo
/// l'ultima si torna alla prima); senza mandate sulla traccia, tutti i ritorni usati.
pub fn sof_cycle_sends(app: &mut SonoraApp) {
    let mut buses: Vec<u8> = app.selected_track.and_then(|id| app.project.track(id)).map(|t| t.sends.iter().map(|s| s.bus).collect()).unwrap_or_default();
    buses.dedup();
    if buses.is_empty() {
        sof_step(app, 1);
        return;
    }
    let k = app.sof.and_then(|b| buses.iter().position(|x| *x == b)).map(|k| (k + 1) % buses.len()).unwrap_or(0);
    sof_set(app, Some(buses[k]));
}

/// Mandata successiva/precedente (comandi da tastiera; dall'ultima si torna alla prima).
pub fn sof_step(app: &mut SonoraApp, dir: i32) {
    let buses = sof_buses(app);
    if buses.is_empty() {
        return;
    }
    let k = app.sof.and_then(|b| buses.iter().position(|x| *x == b)).map(|k| (k as i32 + dir).rem_euclid(buses.len() as i32) as usize).unwrap_or(if dir > 0 { 0 } else { buses.len() - 1 });
    sof_set(app, Some(buses[k]));
}

fn bus_name(app: &SonoraApp, b: u8) -> String {
    match app.project.aux_for_bus(b) {
        Some(a) => a.name.clone(),
        None => engine::bus_label(b),
    }
}

/// Etichetta di un bus nei menu: "Bus 1 → Aux 1" se un aux lo riceve.
fn bus_item_label(app: &SonoraApp, b: u8) -> String {
    match app.project.aux_for_bus(b) {
        Some(a) => format!("{} → {}", engine::bus_label(b), a.name),
        None => engine::bus_label(b),
    }
}

/// Bus ▸: Bus 1–32 e poi i gruppi da 32 (33–64…), come in Logic.
fn bus_submenu(app: &SonoraApp, ui: &mut Ui, current: Option<u8>) -> Option<u8> {
    let mut pick = None;
    crate::theme::menu_btn(ui, tx("Bus", "Bus"), |ui| {
        let n = engine::BUSES as u8;
        for b in 0..n.min(32) {
            if crate::theme::sel_label(ui, current == Some(b), bus_item_label(app, b)).clicked() {
                pick = Some(b);
                ui.close();
            }
        }
        let mut g = 32u8;
        while g < n {
            let end = (g as u32 + 32).min(n as u32);
            crate::theme::menu_btn(ui, format!("Bus {}–{}", g as u32 + 1, end), |ui| {
                for b in g..end as u8 {
                    if crate::theme::sel_label(ui, current == Some(b), bus_item_label(app, b)).clicked() {
                        pick = Some(b);
                        ui.close();
                    }
                }
            });
            g = end as u8;
        }
    });
    pick
}

/// Campo Cerca in cima ai menu Mandate e Uscita: con del testo, l'elenco dei bus che corrispondono.
fn bus_search(app: &SonoraApp, ui: &mut Ui, id: egui::Id) -> (bool, Option<u8>) {
    let mut q: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    ui.add(egui::TextEdit::singleline(&mut q).hint_text(tx("Cerca", "Search")).desired_width(160.0));
    ui.data_mut(|d| d.insert_temp(id, q.clone()));
    if q.trim().is_empty() {
        return (false, None);
    }
    let ql = q.to_lowercase();
    let mut pick = None;
    for b in 0..engine::BUSES as u8 {
        let l = bus_item_label(app, b);
        if l.to_lowercase().contains(&ql) && crate::theme::btn(ui, &l).clicked() {
            pick = Some(b);
            ui.close();
        }
    }
    (true, pick)
}

/// Diametro della manopolina del livello di mandata.
const SEND_KNOB: f32 = 12.0;

fn send_slots(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    let id = app.project.tracks[i].id;
    let n = app.project.tracks[i].sends.len();
    let mut remove = None;
    for k in 0..n {
        let s = app.project.tracks[i].sends[k].clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let fill = if !s.on {
                Color32::from_gray(55)
            } else if app.sof == Some(s.bus) {
                SOF_COLOR
            } else if s.pre {
                Color32::from_rgb(0x5a, 0x4a, 0x2a)
            } else {
                Color32::from_rgb(0x2a, 0x4a, 0x5a)
            };
            let r = slot_paint(ui, &bus_name(app, s.bus), fill, Color32::WHITE, inner_w() - SEND_KNOB - 2.0);
            let r = r.on_hover_text(engine::tf!("Mandata {} → Bus {} → {} · Alt+clic: attiva/disattiva", "Send {} → Bus {} → {} · Option-click: on/off", k + 1, s.bus as u32 + 1, bus_name(app, s.bus)));
            let mut lvl = s.level_db;
            let tip = if lvl <= -60.0 {
                tx("Mandata: −∞ dB", "Send: −∞ dB").to_string()
            } else {
                engine::tf!("Mandata: {:.1} dB", "Send: {:.1} dB", lvl)
            };
            let kcol = if app.sof == Some(s.bus) { SOF_COLOR } else { Color32::from_rgb(0x6c, 0xc8, 0xe8) };
            let kr = knob(ui, &mut lvl, -60.0, 6.0, 0.0, SEND_KNOB, kcol, false).on_hover_text(tip);
            if kr.changed() {
                app.project.tracks[i].sends[k].level_db = (lvl * 10.0).round() / 10.0;
            }
            // Alt+clic: mandata attiva/disattiva (come in Logic).
            if r.clicked() && ui.input(|i| i.modifiers.alt) {
                app.project.tracks[i].sends[k].on = !s.on;
                return;
            }
            egui::Popup::menu(&r).show(|ui| {
                let (searching, found) = bus_search(app, ui, egui::Id::unique(("send_search", id, k)));
                if let Some(b) = found {
                    app.project.ensure_aux(b);
                    app.project.tracks[i].sends[k].bus = b;
                }
                if searching {
                    return;
                }
                // Manuale: «choose Independent Pan from the Send pop-up menu»: la mandata prende un
                // suo pan (parte da quello del canale), regolabile in Mandate sui fader.
                if crate::theme::sel_label(ui, s.indep, tx("Panning indipendente", "Independent Pan")).clicked() {
                    let t = &mut app.project.tracks[i];
                    let (pan, st, spread) = (t.pan, t.pan_stereo, t.pan_spread);
                    let x = &mut t.sends[k];
                    x.indep = !x.indep;
                    if x.indep {
                        x.pan = pan;
                        x.pan_stereo = st;
                        x.pan_spread = spread;
                    }
                    ui.close();
                }
                // Manuale: «From the Send pop-up menu, choose Sends on Faders» e «Copy Fader to Send».
                if crate::theme::sel_label(ui, app.sof == Some(s.bus), tx("Mandate sui fader", "Sends on Faders")).clicked() {
                    let b = if app.sof == Some(s.bus) { None } else { Some(s.bus) };
                    sof_set(app, b);
                    ui.close();
                }
                if crate::theme::btn(ui, tx("Copia fader su mandata", "Copy Fader to Send")).clicked() {
                    app.project.tracks[i].sends[k].level_db = app.project.tracks[i].volume_db.clamp(-60.0, 6.0);
                    ui.close();
                }
                // «Copy Pan to Send is available only in Independent Pan mode.»
                if ui.add_enabled(s.indep, crate::theme::btnw(ui, tx("Copia pan su mandata", "Copy Pan to Send"))).clicked() {
                    let t = &mut app.project.tracks[i];
                    let (pan, st, spread) = (t.pan, t.pan_stereo, t.pan_spread);
                    let x = &mut t.sends[k];
                    x.pan = pan;
                    x.pan_stereo = st;
                    x.pan_spread = spread;
                    ui.close();
                }
                ui.separator();
                let post_pan = !s.pre && s.post_pan;
                let post_fader = !s.pre && !s.post_pan;
                if crate::theme::sel_label(ui, post_pan, tx("Post panning", "Post Pan")).clicked() {
                    let x = &mut app.project.tracks[i].sends[k];
                    x.pre = false;
                    x.post_pan = true;
                    ui.close();
                }
                if crate::theme::sel_label(ui, post_fader, tx("Post fader", "Post Fader")).clicked() {
                    let x = &mut app.project.tracks[i].sends[k];
                    x.pre = false;
                    x.post_pan = false;
                    ui.close();
                }
                if crate::theme::sel_label(ui, s.pre, tx("Pre fader", "Pre Fader")).clicked() {
                    let x = &mut app.project.tracks[i].sends[k];
                    x.pre = true;
                    x.post_pan = false;
                    ui.close();
                }
                ui.separator();
                if crate::theme::sel_label(ui, false, tx("Nessuna mandata", "No Send")).clicked() {
                    remove = Some(k);
                    ui.close();
                }
                if let Some(b) = bus_submenu(app, ui, Some(s.bus)) {
                    app.project.ensure_aux(b);
                    app.project.tracks[i].sends[k].bus = b;
                }
            });
        });
    }
    if let Some(k) = remove {
        app.project.tracks[i].sends.remove(k);
    }
    // Slot vuoto con accanto la manopolina spenta del livello (come in Logic).
    let r = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let r = empty_slot_w(ui, tx("Mandate", "Sends"), inner_w() - SEND_KNOB - 2.0);
            let (kr, _) = ui.allocate_exact_size(vec2(SEND_KNOB, SLOT_H), Sense::hover());
            ui.painter().circle_filled(kr.center(), SEND_KNOB / 2.0 - 0.5, empty_fill());
            r
        })
        .inner;
    if r.clicked() {
        app.selected_track = Some(id);
    }
    egui::Popup::menu(&r).show(|ui| {
        let (searching, mut pick) = bus_search(app, ui, egui::Id::unique(("send_search_new", id)));
        if !searching {
            ui.add_enabled(false, crate::theme::btnw(ui, tx("Panning indipendente", "Independent Pan")));
            ui.separator();
            let _ = crate::theme::sel_label(ui, true, tx("Nessuna mandata", "No Send"));
            pick = bus_submenu(app, ui, None);
        }
        if let Some(b) = pick {
            app.project.ensure_aux(b);
            if let Some(t) = app.project.track_mut(id) {
                // Mandata nuova: Post fader e −∞ dB, come in Logic (l'utente alza il livello).
                t.sends.push(BusSend { bus: b, level_db: -60.0, pre: false, post_pan: false, on: true, ..Default::default() });
            }
            ui.close();
        }
    });
}

fn output_slot(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    let t = &app.project.tracks[i];
    // Le secondarie di uno stack di somma escono nello stack.
    let in_stack = t.parent.and_then(|p| app.project.track(p)).filter(|p| p.stack == Some(engine::StackKind::Summing)).map(|p| p.name.clone());
    let label = match (&in_stack, t.output) {
        (Some(n), _) => n.clone(),
        (None, Output::Master) => tx("Uscita stereo", "Stereo Output").into(),
        (None, Output::Bus(b)) => bus_name(app, b),
        (None, Output::None) => tx("Nessuna uscita", "No Output").into(),
        (None, o) => o.label(),
    };
    let r = slot_button(ui, &label, shade(btn_fill(), 0x18));
    if in_stack.is_some() {
        return;
    }
    let cur = app.project.tracks[i].output;
    let self_bus = app.project.tracks[i].aux_input;
    let tid = app.project.tracks[i].id;
    egui::Popup::menu(&r).show(|ui| {
        let (searching, mut pick) = bus_search(app, ui, egui::Id::unique(("out_search", tid)));
        if !searching {
            if crate::theme::sel_label(ui, cur == Output::Master, tx("Uscita stereo", "Stereo Output")).clicked() {
                crate::surpan::set_output_sel(app, i, Output::Master);
                ui.close();
            }
            if crate::theme::sel_label(ui, cur == Output::None, tx("Nessuna uscita", "No Output")).clicked() {
                app.project.tracks[i].output = Output::None;
                ui.close();
            }
            crate::theme::menu_btn(ui, tx("Uscita", "Output"), |ui| {
                // Uscite fisiche: Sonora manda tutto all'uscita stereo scelta nelle impostazioni audio.
                if crate::theme::sel_label(ui, cur == Output::Master, tx("Uscita 1-2", "Output 1-2")).clicked() {
                    crate::surpan::set_output_sel(app, i, Output::Master);
                    ui.close();
                }
                for k in 1..4 {
                    ui.add_enabled(false, crate::theme::btnw(ui, engine::tf!("Uscita {}-{}", "Output {}-{}", k * 2 + 1, k * 2 + 2)));
                }
                crate::surpan::output_submenu_item(app, ui, i);
            });
            let current = if let Output::Bus(b) = cur { Some(b) } else { None };
            pick = bus_submenu(app, ui, current);
            ui.separator();
            crate::surpan::output_pan_items(app, ui, i);
            ui.add_enabled(false, crate::theme::btnw(ui, tx("Panning binaurale", "Binaural Pan")));
        }
        if let Some(b) = pick {
            // Un aux non può uscire nel proprio bus.
            if self_bus != Some(b) {
                app.project.ensure_aux(b);
                app.project.tracks[i].output = Output::Bus(b);
            }
            ui.close();
        }
    });
}

fn group_slot(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    let g = app.project.tracks[i].group;
    // Logic 13: popup Gruppo 64×20 (Inspector 70×20), 1 pt dentro i margini.
    let r = match g.and_then(|g| app.project.groups.iter().find(|x| x.id == g)) {
        Some(x) => slot_paint_h(ui, &x.name.clone(), Color32::from_rgb(0x4a, 0x3a, 0x5a), Color32::WHITE, inner_w() - 2.0, FIELD_H),
        None => slot_paint_h(ui, if narrow() { "" } else { tx("Gruppo", "Group") }, empty_fill(), theme::SLOT_EMPTY_TEXT, inner_w() - 2.0, FIELD_H),
    };
    egui::Popup::menu(&r).show(|ui| {
        // Ordine di Logic: Apri impostazioni Gruppo…, Nessun gruppo, gruppi, «Gruppo N: (nuovo)».
        if crate::theme::btn(ui, tx("Apri impostazioni Gruppo…", "Open Group Settings…")).clicked() {
            app.groups_win = true;
            app.group_settings = g.or_else(|| app.project.groups.first().map(|x| x.id));
            ui.close();
        }
        ui.separator();
        if crate::theme::sel_label(ui, g.is_none(), tx("Nessun gruppo", "No Group")).clicked() {
            app.project.tracks[i].group = None;
            ui.close();
        }
        let groups: Vec<(u8, String)> = app.project.groups.iter().map(|g| (g.id, g.name.clone())).collect();
        for (gid, name) in groups {
            if crate::theme::sel_label(ui, g == Some(gid), name).clicked() {
                app.project.tracks[i].group = Some(gid);
                ui.close();
            }
        }
        let next = (0..=255u8).find(|x| !app.project.groups.iter().any(|g| g.id == *x)).unwrap_or(0);
        if crate::theme::btn(ui, engine::tf!("Gruppo {}: (nuovo)", "Group {}: (new)", next as u32 + 1)).clicked() {
            let gid = app.new_group();
            app.project.tracks[i].group = Some(gid);
            app.group_settings = Some(gid);
            app.groups_win = true;
            ui.close();
        }
    });
}

/// Slot Gruppo dei canali Stereo Out (`master` = false) e Master (`master` = true).
fn out_group_slot(app: &mut SonoraApp, ui: &mut Ui, master: bool) {
    let g = if master { app.project.final_group } else { app.project.stereo_group };
    let r = match g.and_then(|g| app.project.groups.iter().find(|x| x.id == g)) {
        Some(x) => slot_button(ui, &x.name.clone(), Color32::from_rgb(0x4a, 0x3a, 0x5a)),
        None => empty_slot(ui, tx("Gruppo", "Group")),
    };
    let mut set: Option<Option<u8>> = None;
    egui::Popup::menu(&r).show(|ui| {
        if crate::theme::btn(ui, tx("Apri impostazioni Gruppo…", "Open Group Settings…")).clicked() {
            app.groups_win = true;
            app.group_settings = g.or_else(|| app.project.groups.first().map(|x| x.id));
            ui.close();
        }
        ui.separator();
        if crate::theme::sel_label(ui, g.is_none(), tx("Nessun gruppo", "No Group")).clicked() {
            set = Some(None);
            ui.close();
        }
        let groups: Vec<(u8, String)> = app.project.groups.iter().map(|g| (g.id, g.name.clone())).collect();
        for (gid, name) in groups {
            if crate::theme::sel_label(ui, g == Some(gid), name).clicked() {
                set = Some(Some(gid));
                ui.close();
            }
        }
        let next = (0..=255u8).find(|x| !app.project.groups.iter().any(|g| g.id == *x)).unwrap_or(0);
        if crate::theme::btn(ui, engine::tf!("Gruppo {}: (nuovo)", "Group {}: (new)", next as u32 + 1)).clicked() {
            let gid = app.new_group();
            set = Some(Some(gid));
            app.group_settings = Some(gid);
            app.groups_win = true;
            ui.close();
        }
    });
    if let Some(v) = set {
        if master {
            app.project.final_group = v;
        } else {
            app.project.stereo_group = v;
        }
    }
}

fn vca_slot(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    let v = app.project.tracks[i].vca_assign;
    let r = match v.and_then(|v| app.project.track(v)).map(|t| t.name.clone()) {
        Some(n) => slot_button(ui, &n, Color32::from_rgb(0x5a, 0x5a, 0x30)),
        None => empty_slot(ui, "VCA"),
    };
    egui::Popup::menu(&r).show(|ui| {
        if crate::theme::sel_label(ui, v.is_none(), tx("Nessun VCA", "No VCA")).clicked() {
            app.project.tracks[i].vca_assign = None;
            ui.close();
        }
        let vcas: Vec<(u64, String)> = app.project.tracks.iter().filter(|t| t.vca).map(|t| (t.id, t.name.clone())).collect();
        for (vid, name) in vcas {
            if crate::theme::sel_label(ui, v == Some(vid), name).clicked() {
                app.project.tracks[i].vca_assign = Some(vid);
                ui.close();
            }
        }
        ui.separator();
        if crate::theme::btn(ui, tx("Nuovo VCA", "New VCA")).clicked() {
            let vid = app.project.add_vca();
            // Il nuovo canale va in fondo: gli indici delle tracce esistenti non cambiano.
            app.project.tracks[i].vca_assign = Some(vid);
            ui.close();
        }
    });
}

/// Pulsante Format: selettore del formato d'ingresso (Mono, Stereo, Left, Right).
/// Larghezza del pulsantino del formato nella riga Ingresso.
const FORMAT_W: f32 = 12.0;

fn format_slot(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    if app.project.tracks[i].vca {
        return;
    }
    // Sulle tracce audio il formato è quello dell'ingresso registrato (mono, stereo o un lato).
    let fmt = match &app.project.tracks[i].instrument {
        _ if app.project.tracks[i].input_format == engine::InputFormat::Surround => engine::InputFormat::Surround,
        Instrument::Audio(p) if p.stereo => engine::InputFormat::Stereo,
        Instrument::Audio(_) if app.project.tracks[i].input_format == engine::InputFormat::Stereo => engine::InputFormat::Mono,
        _ => app.project.tracks[i].input_format,
    };
    let (rect, r) = ui.allocate_exact_size(vec2(FORMAT_W, SLOT_H), Sense::click());
    ui.painter().rect_filled(rect, CornerRadius::same(2), if r.hovered() { shade(btn_fill(), 12) } else { btn_fill() });
    format_glyph(ui.painter(), rect.center(), matches!(fmt, engine::InputFormat::Stereo | engine::InputFormat::Surround), Color32::WHITE);
    let r = r.on_hover_text(engine::tf!("Formato: {}", "Format: {}", fmt.label()));
    egui::Popup::menu(&r).show(|ui| {
        for f in crate::surpan::input_formats(crate::surpan::active(app) || fmt == engine::InputFormat::Surround) {
            if crate::theme::sel_label(ui, fmt == f, f.label()).clicked() {
                let t = &mut app.project.tracks[i];
                t.input_format = f;
                if let Instrument::Audio(p) = &mut t.instrument {
                    let pair = p.input & !1;
                    match f {
                        engine::InputFormat::Stereo => p.stereo = true,
                        engine::InputFormat::Mono => p.stereo = false,
                        engine::InputFormat::Left => {
                            p.stereo = false;
                            p.input = pair;
                        }
                        engine::InputFormat::Right => {
                            p.stereo = false;
                            p.input = pair + 1;
                        }
                        engine::InputFormat::Surround => p.stereo = true,
                    }
                }
                ui.close();
            }
        }
    });
}

/// Pulsante Setting: salva/carica le impostazioni del channel strip (.cst).
fn setting_slot(app: &mut SonoraApp, ui: &mut Ui, i: usize) -> Rect {
    let id = app.project.tracks[i].id;
    let r = gray_button(ui, tx("Impostazione", "Setting"), theme::SLOT_EMPTY_TEXT);
    let rect = r.rect;
    egui::Popup::menu(&r).show(|ui| {
        ui.set_min_width(220.0);
        setting_menu(app, ui, id);
    });
    rect
}

/// Campo «guadagno ingresso» del channel strip audio (AX: 50×18 nell'Inspector, 40×18 nel
/// mixer, 27 pt sopra Impostazione, allineato a sinistra allo slot; manopola 15 pt a destra).
/// Valore 18…54 (default 51) del canale d'ingresso della traccia; il motore lo applica come
/// guadagno digitale (51 = 0 dB). Trascinamento verticale sul campo o sulla manopola, doppio
/// clic sul campo per scrivere il valore, Alt+clic per il default.
fn input_gain_field(app: &mut SonoraApp, ui: &mut Ui, i: usize, slot: Rect) {
    let (ch, stereo) = match &app.project.tracks[i].instrument {
        Instrument::Audio(ap) => (ap.input as usize, ap.stereo),
        _ => return,
    };
    let field = Rect::from_min_size(pos2(slot.left(), slot.top() - 27.0), vec2((slot.width() - 19.0).round(), 18.0));
    let knob_c = pos2(slot.right() - 7.5, field.center().y);
    let knob = Rect::from_center_size(knob_c, vec2(15.0, 15.0));
    let v = app.audio_prefs.input_gain(ch);
    let id = ui.scope_id().with(("input_gain", app.project.tracks[i].id));
    let edit_id = id.with("edit");
    let editing = ui.data(|d| d.get_temp::<String>(edit_id));
    let fr = ui.interact(field, id.with("f"), Sense::click_and_drag());
    let kr = ui.interact(knob, id.with("k"), Sense::click_and_drag());
    let mut nv = v;
    for r in [&fr, &kr] {
        if r.dragged() {
            // 1 unità ogni 3 pt verso l'alto (Maiusc: 1 ogni 12 pt).
            let step = if ui.input(|i| i.modifiers.shift) { 12.0 } else { 3.0 };
            let acc: f32 = ui.data(|d| d.get_temp(id.with("acc")).unwrap_or(0.0)) - r.drag_delta().y / step;
            let whole = acc.trunc();
            ui.data_mut(|d| d.insert_temp(id.with("acc"), acc - whole));
            nv += whole as i32;
        }
        if r.drag_stopped() {
            crate::settings::set_audio_prefs(&app.audio_prefs);
        }
        if r.clicked() && ui.input(|i| i.modifiers.alt) {
            nv = crate::audio::INPUT_GAIN_DEFAULT;
            crate::settings::set_audio_prefs(&app.audio_prefs);
        }
    }
    if fr.double_clicked() {
        ui.data_mut(|d| d.insert_temp(edit_id, v.to_string()));
    }
    let p = ui.painter().clone();
    p.rect_filled(field, 0.0, Color32::from_rgb(0x36, 0x36, 0x36));
    p.rect_filled(field.shrink(1.0), 0.0, Color32::from_rgb(0x39, 0x39, 0x39));
    if let Some(mut text) = editing {
        let te = ui.put(field.shrink(1.0), egui::TextEdit::singleline(&mut text).align(egui::Align2::CENTER_TOP).frame(egui::Frame::NONE).font(FontId::proportional(11.0)).text_color(Color32::WHITE));
        te.request_focus();
        let done = te.lost_focus();
        if done {
            if let Ok(x) = text.trim().parse::<i32>() {
                nv = x;
            }
            ui.data_mut(|d| d.remove::<String>(edit_id));
            crate::settings::set_audio_prefs(&app.audio_prefs);
        } else {
            ui.data_mut(|d| d.insert_temp(edit_id, text));
        }
    } else {
        p.text(field.center(), Align2::CENTER_CENTER, v.to_string(), FontId::proportional(11.0), Color32::WHITE);
    }
    // Manopola: anello aperto in basso (da ore 7:30 a ore 4:30), arco blu fino al valore,
    // faccia grigia e tacca scura sul valore (PNG base_finestra_principale: #80bbff, #868686).
    let frac = (v - crate::audio::INPUT_GAIN_MIN) as f32 / (crate::audio::INPUT_GAIN_MAX - crate::audio::INPUT_GAIN_MIN) as f32;
    let a0 = -135f32.to_radians();
    let a1 = a0 + 270f32.to_radians() * frac.clamp(0.0, 1.0);
    let at = |a: f32, r: f32| pos2(knob_c.x + r * a.sin(), knob_c.y - r * a.cos());
    let arc = |a: f32, b: f32| -> Vec<egui::Pos2> { (0..=24).map(|k| at(a + (b - a) * k as f32 / 24.0, 6.5)).collect() };
    p.add(egui::Shape::line(arc(a0, 135f32.to_radians()), Stroke::new(2.0, Color32::from_gray(0x4b))));
    p.add(egui::Shape::line(arc(a0, a1), Stroke::new(2.0, Color32::from_rgb(0x80, 0xbb, 0xff))));
    p.circle_filled(knob_c, 4.6, Color32::from_gray(0x86));
    p.circle_filled(at(a1, 3.2), 1.2, Color32::from_gray(0x39));
    let nv = nv.clamp(crate::audio::INPUT_GAIN_MIN, crate::audio::INPUT_GAIN_MAX);
    if nv != v {
        app.audio_prefs.set_input_gain(ch, nv);
        if stereo {
            app.audio_prefs.set_input_gain(ch + 1, nv);
        }
    }
    let tip = tx("Guadagno d'ingresso: trascina per impostare il guadagno dell'ingresso (dB).", "Input Gain: drag to set the amount of input gain (dB).");
    fr.on_hover_text(tip);
}

/// Carica un'impostazione channel strip sulla traccia, con istanze nuove dei plug-in.
/// `part`: 0 tutto, 1 solo i plug-in, 2 solo le mandate.
fn apply_setting(app: &mut SonoraApp, id: u64, cst: &engine::ChannelStripSetting, part: u8) {
    let n_ins = cst.inserts.len();
    let uids: Vec<u64> = (0..=n_ins).map(|_| app.project.alloc_id()).collect();
    let Some(t) = app.project.track_mut(id) else { return };
    match part {
        1 => {
            t.inserts = cst.inserts.clone();
            t.sfx = cst.sfx.clone();
            t.sfx_dual = cst.sfx_dual.clone();
            t.midi_fx = cst.midi_fx.clone();
        }
        2 => t.sends = cst.sends.clone(),
        _ => {
            cst.apply_to(t);
            if let engine::Instrument::Plugin(p) = &mut t.instrument {
                p.uid = uids[n_ins];
            }
        }
    }
    if part != 2 {
        for (p, u) in t.inserts.iter_mut().zip(&uids) {
            p.uid = *u;
        }
    }
    // Le mandate incollate creano gli aux che mancano.
    let buses: Vec<u8> = app.project.track(id).map(|t| t.sends.iter().map(|s| s.bus).collect()).unwrap_or_default();
    for b in buses {
        app.project.ensure_aux(b);
    }
}

/// Carica l'impostazione salvata `k` (successiva/precedente o scelta dall'elenco).
fn load_setting(app: &mut SonoraApp, id: u64, k: usize) {
    let Some(cst) = app.project.channel_strip_presets.get(k).cloned() else { return };
    apply_setting(app, id, &cst, 0);
    app.cs_loaded.insert(id, k);
    app.status = engine::tf!("Impostazione «{}» caricata", "Setting \"{}\" loaded", cst.name);
}

/// Menu Impostazione del channel strip (Logic: s4_027).
pub(crate) fn setting_menu(app: &mut SonoraApp, ui: &mut Ui, id: u64) {
    let n = app.project.channel_strip_presets.len();
    let cur = app.cs_loaded.get(&id).copied().filter(|k| *k < n);
    let Some(t) = app.project.track(id).cloned() else { return };
    let fx_count = t.inserts.iter().filter(|p| !p.is_instrument).count() + t.sfx.len();
    let bypassed = t.inserts.iter().filter(|p| !p.is_instrument && p.bypass).count() + t.sfx.iter().filter(|f| !f.enabled()).count();
    let item = |ui: &mut Ui, on: bool, l: &str, k: &str| ui.add_enabled(on, crate::theme::btnw(ui, l).shortcut_text(k)).clicked();
    if item(ui, n > 0, tx("Impostazione channel strip successiva", "Next Channel Strip Setting"), "⇧↓") {
        load_setting(app, id, cur.map_or(0, |k| (k + 1) % n));
        ui.close();
    }
    if item(ui, n > 0, tx("Impostazione channel strip precedente", "Previous Channel Strip Setting"), "⇧↑") {
        load_setting(app, id, cur.map_or(n.saturating_sub(1), |k| (k + n - 1) % n));
        ui.close();
    }
    ui.separator();
    if item(ui, true, tx("Copia impostazione channel strip", "Copy Channel Strip Setting"), "Alt+Ctrl+C") {
        app.plugins.store_states(&mut app.project);
        if let Some(t) = app.project.track(id) {
            app.cs_clip = Some(engine::ChannelStripSetting::from_track(&t.name, t));
        }
        ui.close();
    }
    let clip = app.cs_clip.clone();
    for (l, en, k, part) in [
        ("Incolla impostazione channel strip", "Paste Channel Strip Setting", "Alt+Ctrl+V", 0u8),
        ("Incolla solo i plugin", "Paste Plug-ins Only", "", 1),
        ("Incolla solo le mandate", "Paste Sends Only", "", 2),
    ] {
        if item(ui, clip.is_some(), tx(l, en), k) {
            if let Some(c) = &clip {
                apply_setting(app, id, c, part);
            }
            ui.close();
        }
    }
    ui.separator();
    if item(ui, fx_count > 0, tx("Ignora tutti i plugin di effetti", "Bypass All Effect Plug-ins"), "") {
        if let Some(t) = app.project.track_mut(id) {
            t.inserts.iter_mut().filter(|p| !p.is_instrument).for_each(|p| p.bypass = true);
            t.sfx.iter_mut().for_each(|f| f.set_enabled(false));
        }
        ui.close();
    }
    if item(ui, bypassed > 0, tx("Rimuovi plugin ignorati", "Remove Bypassed Plug-ins"), "") {
        if let Some(t) = app.project.track_mut(id) {
            t.inserts.retain(|p| p.is_instrument || !p.bypass);
            t.retain_sfx(|f| f.enabled());
        }
        ui.close();
    }
    // Gli slot di Sonora non lasciano buchi: non ci sono slot vuoti da togliere.
    item(ui, false, tx("Rimuovi slot di inserimento vuoti", "Remove Empty Insert Slots"), "");
    if item(ui, fx_count > 0, tx("Rimuovi tutti i plugin di effetti", "Remove All Effect Plug-ins"), "") {
        if let Some(t) = app.project.track_mut(id) {
            t.inserts.retain(|p| p.is_instrument);
            t.sfx.clear();
            t.sfx_dual.clear();
        }
        ui.close();
    }
    if item(ui, !t.sends.is_empty(), tx("Rimuovi tutte le mandate", "Remove All Sends"), "") {
        if let Some(t) = app.project.track_mut(id) {
            t.sends.clear();
        }
        ui.close();
    }
    if item(ui, true, tx("Reimposta channel strip", "Reset Channel Strip"), "") {
        if let Some(t) = app.project.track_mut(id) {
            t.inserts.retain(|p| p.is_instrument);
            t.sfx.clear();
            t.sfx_dual.clear();
            t.sends.clear();
            t.midi_fx.clear();
            t.fx = engine::FxSettings::default();
            t.input_format = engine::InputFormat::default();
        }
        app.cs_loaded.remove(&id);
        app.status = tx("Channel strip reimpostato", "Channel strip reset").into();
        ui.close();
    }
    ui.separator();
    if item(ui, true, tx("Salva impostazione channel strip come…", "Save Channel Strip Setting as…"), "") {
        // Lo stato attuale dei plug-in entra nell'impostazione (nome = nome della traccia).
        app.plugins.store_states(&mut app.project);
        if let Some(t) = app.project.track(id) {
            let cst = engine::ChannelStripSetting::from_track(&t.name, t);
            let name = cst.name.clone();
            let k = match app.project.channel_strip_presets.iter().position(|p| p.name == name) {
                Some(k) => {
                    app.project.channel_strip_presets[k] = cst;
                    k
                }
                None => {
                    app.project.channel_strip_presets.push(cst);
                    app.project.channel_strip_presets.len() - 1
                }
            };
            app.cs_loaded.insert(id, k);
            app.status = engine::tf!("Impostazione «{}» salvata", "Setting \"{}\" saved", name);
        }
        ui.close();
    }
    // Le esecuzioni (patch per la Libreria) non esistono ancora in Sonora.
    item(ui, false, tx("Salva come esecuzione…", "Save as Performance…"), "");
    ui.separator();
    if item(ui, cur.is_some(), tx("Elimina impostazione channel strip", "Delete Channel Strip Setting"), "") {
        if let Some(k) = cur {
            app.project.channel_strip_presets.remove(k);
            app.cs_loaded.retain(|_, v| *v != k);
            app.cs_loaded.values_mut().filter(|v| **v > k).for_each(|v| *v -= 1);
        }
        ui.close();
    }
    if n > 0 {
        ui.separator();
        for k in 0..n {
            let name = app.project.channel_strip_presets[k].name.clone();
            if crate::theme::sel_label(ui, cur == Some(k), name).clicked() {
                load_setting(app, id, k);
                ui.close();
            }
        }
    }
}

/// Clic destro sul pan in Mandate sui fader con il Panning indipendente: tipo di pan della
/// mandata (Pan stereo o Bilanciamento/Pan); il Panning binaurale resta del canale.
fn send_pan_mode_menu(app: &mut SonoraApp, ui: &mut Ui, i: usize, k: usize, stereo_src: bool) {
    let st = app.project.tracks[i].sends[k].pan_stereo && stereo_src;
    if ui.add_enabled(stereo_src, crate::theme::selb(ui, st, tx("Pan stereo", "Stereo Pan"))).clicked() {
        app.project.tracks[i].sends[k].pan_stereo = true;
        ui.close();
    }
    let label = if stereo_src { tx("Bilanciamento", "Balance") } else { tx("Pan", "Pan") };
    if ui.add(crate::theme::selb(ui, !st, label)).clicked() {
        app.project.tracks[i].sends[k].pan_stereo = false;
        ui.close();
    }
    let _ = ui.add_enabled(false, crate::theme::selb(ui, false, tx("Panning binaurale", "Binaural Pan")));
}

/// Clic destro sul pan: Pan stereo · Bilanciamento · Panning binaurale (B-068).
fn pan_mode_menu(app: &mut SonoraApp, ui: &mut Ui, i: usize, stereo_src: bool) {
    let bin = app.project.tracks[i].binaural.is_some();
    let st = app.project.tracks[i].pan_stereo && stereo_src && !bin;
    if ui.add_enabled(stereo_src, crate::theme::selb(ui, st, tx("Pan stereo", "Stereo Pan"))).clicked() {
        app.project.tracks[i].pan_stereo = true;
        app.project.tracks[i].binaural = None;
        ui.close();
    }
    if ui.add(crate::theme::selb(ui, !st && !bin, tx("Bilanciamento", "Balance"))).clicked() {
        app.project.tracks[i].pan_stereo = false;
        app.project.tracks[i].binaural = None;
        ui.close();
    }
    if ui.add(crate::theme::selb(ui, bin, tx("Panning binaurale", "Binaural Pan"))).clicked() {
        let t = &mut app.project.tracks[i];
        if t.binaural.is_none() {
            // Parte dalla posizione del pan attuale.
            t.binaural = Some(engine::binpan::BinPan { angle: t.pan * 90.0, ..Default::default() });
        }
        ui.close();
    }
}

/// Piano del Binaural Panner: il puck indica angolo (direzione) e distanza (raggio). Trascina per
/// spostarlo, Alt+clic lo riporta al centro davanti.
pub(crate) fn binaural_plane(ui: &mut Ui, t: &mut engine::Track, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
    let mut b = t.binaural.unwrap_or_default();
    let c = rect.center();
    let rad = size / 2.0 - 2.0;
    if resp.clicked() && ui.input(|i| i.modifiers.alt) {
        b.angle = 0.0;
        b.distance = engine::binpan::BinPan::default().distance;
    } else if resp.dragged() {
        if let Some(p) = resp.interact_pointer_pos() {
            let v = p - c;
            b.distance = (v.length() / rad).clamp(0.0, 1.0);
            b.angle = v.x.atan2(-v.y).to_degrees();
        }
    }
    t.binaural = Some(b);
    let p = ui.painter();
    p.circle_filled(c, rad, theme::SLIDER_TRACK);
    p.circle_stroke(c, rad, Stroke::new(1.0, theme::PAN_STEREO));
    let a = b.angle.to_radians();
    let puck = c + vec2(a.sin(), -a.cos()) * b.distance * rad;
    p.circle_filled(puck, (size / 9.0).max(2.5), theme::SLIDER_KNOB);
    let (_, el, d) = engine::binpan::derive(&b, b.angle);
    resp.on_hover_text(engine::tf!(
        "Panning binaurale · angolo {:+.0}° · elevazione {:+.0}° · distanza {:.2} m · doppio clic: finestra · Alt+clic: centro",
        "Binaural Pan · angle {:+.0}° · elevation {:+.0}° · distance {:.2} m · double-click: window · Option-click: center",
        b.angle, el, d
    ))
}

/// Puck del piano: (angolo °, raggio). Il primo è il puck di direzione; un canale stereo con
/// Spread diverso da 0 ha anche i puck di panning sinistro e destro.
pub(crate) fn bin_pucks(b: &engine::binpan::BinPan, stereo: bool) -> Vec<(f32, f32)> {
    let mut v = vec![(b.angle, b.distance)];
    if stereo && b.spread.abs() > 1e-3 {
        v.push((b.angle - b.spread / 2.0, b.distance));
        v.push((b.angle + b.spread / 2.0, b.distance));
    }
    v
}

/// Trascinamento di un puck (0 = direzione, 1 = sinistro, 2 = destro) alla posizione `v`,
/// normalizzata sul raggio del piano (x a destra, y in basso). Il puck di direzione porta con sé
/// i due di panning; quelli di panning allargano o stringono lo Spread e, sul secondo asse,
/// cambiano il raggio.
pub(crate) fn bin_drag(b: &mut engine::binpan::BinPan, which: usize, v: egui::Vec2) {
    let ang = v.x.atan2(-v.y).to_degrees();
    b.distance = v.length().clamp(0.0, 1.0);
    if which == 0 {
        b.angle = ang;
    } else {
        let diff = (ang - b.angle + 180.0).rem_euclid(360.0) - 180.0;
        let half = if which == 1 { -diff } else { diff };
        b.spread = (half * 2.0).clamp(0.0, 180.0);
    }
}

/// Trascinamento dell'immagine del modo (solo Planare): in orizzontale la direzione
/// dell'inclinazione, in verticale la quantità; con Alt in verticale l'offset verticale.
pub(crate) fn bin_mode_drag(b: &mut engine::binpan::BinPan, d: egui::Vec2, alt: bool) {
    if b.spherical {
        return;
    }
    if alt {
        b.vertical_offset = (b.vertical_offset - d.y / 60.0).clamp(-1.0, 1.0);
    } else {
        b.tilt_direction = (b.tilt_direction + d.x * 1.5 + 180.0).rem_euclid(360.0) - 180.0;
        b.tilt_amount = (b.tilt_amount - d.y * 0.75).clamp(0.0, 90.0);
    }
}

/// Piano grande della finestra: puck di direzione e, sullo stereo, puck sinistro e destro.
fn binaural_plane_big(ui: &mut Ui, b: &mut engine::binpan::BinPan, stereo: bool, size: f32) {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
    let c = rect.center();
    let rad = size / 2.0 - 8.0;
    let at = |a: f32, d: f32| c + vec2(a.to_radians().sin(), -a.to_radians().cos()) * d * rad;
    let grab = egui::Id::unique("bin_grab");
    if resp.clicked() && ui.input(|i| i.modifiers.alt) {
        // Alt+clic: puck di direzione al centro davanti.
        b.angle = 0.0;
        b.distance = engine::binpan::BinPan::default().distance;
    } else if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.drag_started()) {
        if resp.drag_started() {
            // Si prende il puck più vicino al puntatore.
            let pk = bin_pucks(b, stereo);
            let near = (0..pk.len()).min_by(|x, y| at(pk[*x].0, pk[*x].1).distance(p).total_cmp(&at(pk[*y].0, pk[*y].1).distance(p))).unwrap_or(0);
            ui.data_mut(|d| d.insert_temp(grab, near));
        }
        let which = ui.data(|d| d.get_temp::<usize>(grab)).unwrap_or(0);
        bin_drag(b, which, (p - c) / rad);
    }
    let p = ui.painter();
    p.circle_filled(c, rad, theme::SLIDER_TRACK);
    p.circle_stroke(c, rad, Stroke::new(1.0, theme::PAN_STEREO));
    p.circle_stroke(c, rad / 2.0, Stroke::new(0.5, theme::TEXT_DIM));
    p.line_segment([c - vec2(rad, 0.0), c + vec2(rad, 0.0)], Stroke::new(0.5, theme::TEXT_DIM));
    p.line_segment([c - vec2(0.0, rad), c + vec2(0.0, rad)], Stroke::new(0.5, theme::TEXT_DIM));
    let pk = bin_pucks(b, stereo);
    for (k, (a, d)) in pk.iter().enumerate().rev() {
        let q = at(*a, *d);
        if k == 0 {
            p.circle_filled(q, 6.0, theme::SLIDER_KNOB);
            p.circle_stroke(q, 6.0, Stroke::new(1.0, theme::SLIDER_KNOB_EDGE));
        } else {
            p.line_segment([at(pk[0].0, pk[0].1), q], Stroke::new(1.0, theme::ACCENT));
            p.circle_filled(q, 5.0, theme::ACCENT);
            p.text(q, Align2::CENTER_CENTER, if k == 1 { "L" } else { "R" }, FontId::proportional(8.0), Color32::BLACK);
        }
    }
    resp.on_hover_text(tx(
        "Trascina il puck di direzione o i puck L e R · Alt+clic: centro davanti",
        "Drag the direction puck or the L and R pucks · Option-click: center front",
    ));
}

/// Immagine del modo: il piano (o la sfera) visto di tre quarti, con la posizione risultante
/// delle sorgenti e il punto verde della posizione d'ascolto. In Planare si trascina per
/// regolare l'inclinazione (Alt: offset verticale).
fn binaural_mode_image(ui: &mut Ui, b: &mut engine::binpan::BinPan, stereo: bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(150.0, 96.0), Sense::drag());
    if resp.dragged() {
        bin_mode_drag(b, resp.drag_delta(), ui.input(|i| i.modifiers.alt));
    }
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(3), theme::SLIDER_TRACK);
    let c = rect.center();
    let s = 34.0;
    // Proiezione: x a destra, y davanti (sale un poco sullo schermo), z in alto.
    let proj = |x: f32, y: f32, z: f32| c + vec2(x * s, -z.clamp(-1.3, 1.3) * s - y * s * 0.32);
    let line = Stroke::new(1.0, theme::PAN_STEREO);
    if b.spherical {
        p.circle_stroke(c, s, line);
        let eq: Vec<egui::Pos2> = (0..=36).map(|k| (k as f32 * 10.0).to_radians()).map(|f| proj(f.sin(), f.cos(), 0.0)).collect();
        p.add(egui::Shape::line(eq, Stroke::new(0.5, theme::TEXT_DIM)));
    } else {
        // Bordo del piano circolare, con offset verticale e inclinazione (come `binpan::derive`).
        let size = b.size.clamp(0.1, 20.0);
        let edge = engine::binpan::BinPan { distance: 1.0, ..*b };
        let pts: Vec<egui::Pos2> = (0..=36)
            .map(|k| {
                let a = k as f32 * 10.0 - 180.0;
                let (az, el, d) = engine::binpan::derive(&edge, a);
                let (az, el, d) = (az.to_radians(), el.to_radians(), d / size);
                proj(d * el.cos() * az.sin(), d * el.cos() * az.cos(), d * el.sin())
            })
            .collect();
        p.add(egui::Shape::line(pts, line));
    }
    // Posizione d'ascolto.
    p.circle_filled(c, 3.5, theme::METER_GREEN);
    // Posizione risultante delle sorgenti.
    let size = b.size.clamp(0.1, 20.0);
    for (k, (a, _)) in bin_pucks(b, stereo).iter().enumerate() {
        let (az, el, d) = engine::binpan::derive(b, *a);
        let (az, el, d) = (az.to_radians(), el.to_radians(), d / size);
        let q = proj(d * el.cos() * az.sin(), d * el.cos() * az.cos(), d * el.sin());
        p.circle_filled(q, if k == 0 { 3.5 } else { 2.5 }, if k == 0 { theme::SLIDER_KNOB } else { theme::ACCENT });
    }
    if !b.spherical {
        resp.on_hover_text(tx(
            "Trascina: direzione e quantità dell'inclinazione · Alt+trascina: offset verticale",
            "Drag: tilt direction and amount · Option-drag: vertical offset",
        ));
    }
}

/// Finestra Binaural Panner (doppio clic sul piano), come nel manuale: piano con i puck, campi
/// informativi Angolo/Elevazione/Distanza, Spread (solo stereo), modo Planare/Sferico con
/// l'immagine del modo, Offset verticale e inclinazione (Planare), Size, Doppler e
/// Compensazione campo diffuso (parametri estesi).
pub fn binaural_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(id) = app.binaural_win else { return };
    let Some(k) = app.project.tracks.iter().position(|t| t.id == id && t.binaural.is_some()) else {
        app.binaural_win = None;
        return;
    };
    let stereo = matches!(app.project.tracks[k].instrument, Instrument::Plugin(_) | Instrument::Audio(_) | Instrument::Aux);
    let mut open = true;
    let title = format!("{} — {}", app.project.tracks[k].name, tx("Binaural Panner", "Binaural Panner"));
    egui::Window::new(title).id(egui::Id::unique("binaural_win")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.horizontal_top(|ui| {
            let mut b = app.project.tracks[k].binaural.unwrap_or_default();
            ui.vertical(|ui| {
                binaural_plane_big(ui, &mut b, stereo, 190.0);
                ui.horizontal(|ui| {
                    crate::theme::sel_value(ui, &mut b.spherical, false, tx("Planare", "Planar"));
                    crate::theme::sel_value(ui, &mut b.spherical, true, tx("Sferico", "Spherical"));
                });
                binaural_mode_image(ui, &mut b, stereo);
            });
            ui.vertical(|ui| {
                // Campi informativi: seguono i puck.
                let (az, el, d) = engine::binpan::derive(&b, b.angle);
                egui::Grid::new("bin_info").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                    ui.label(tx("Angolo", "Angle"));
                    ui.label(format!("{az:+.1}°"));
                    ui.end_row();
                    ui.label(tx("Elevazione", "Elevation"));
                    ui.label(format!("{el:+.1}°"));
                    ui.end_row();
                    ui.label(tx("Distanza", "Distance"));
                    ui.label(format!("{d:.2} m"));
                    ui.end_row();
                    ui.label(tx("Spread", "Spread"));
                    ui.add_enabled(stereo, egui::DragValue::new(&mut b.spread).range(0.0..=180.0).speed(0.5).suffix("°"));
                    ui.end_row();
                });
                ui.separator();
                // Presenti solo in Planare.
                if !b.spherical {
                    egui::Grid::new("bin_planar").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                        ui.label(tx("Offset verticale", "Vertical Offset"));
                        ui.add(egui::DragValue::new(&mut b.vertical_offset).range(-1.0..=1.0).speed(0.01).max_decimals(2));
                        ui.end_row();
                        ui.label(tx("Quantità inclinazione", "Tilt Amount"));
                        ui.add(egui::DragValue::new(&mut b.tilt_amount).range(0.0..=90.0).speed(0.5).suffix("°"));
                        ui.end_row();
                        ui.label(tx("Direzione inclinazione", "Tilt Direction"));
                        ui.add(egui::DragValue::new(&mut b.tilt_direction).range(-180.0..=180.0).speed(0.5).suffix("°"));
                        ui.end_row();
                    });
                }
                ui.horizontal(|ui| {
                    ui.label(tx("Dimensione", "Size"));
                    let r = ui.add(egui::Slider::new(&mut b.size, 0.1..=20.0).logarithmic(true).suffix(" m").max_decimals(2));
                    // Alt+clic: valore di default (1,50 m).
                    if r.clicked() && ui.input(|i| i.modifiers.alt) {
                        b.size = engine::binpan::SIZE_DEFAULT;
                    }
                });
                ui.toggle_value(&mut b.doppler, "Doppler");
                egui::CollapsingHeader::new(tx("Parametri estesi", "Extended Parameters")).id_salt("bin_ext").show(ui, |ui| {
                    crate::theme::check_box(ui, &mut b.diffuse_field, tx("Compensazione campo diffuso", "Diffuse-Field Compensation"));
                });
            });
            app.project.tracks[k].binaural = Some(b);
        });
    });
    if !open {
        app.binaural_win = None;
    }
}

fn auto_slot(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    let m = app.project.tracks[i].auto_mode;
    // Read: pulsante grigio con la scritta verde (come in Logic); gli altri modi restano pieni.
    let r = match m {
        AutoMode::Read => gray_button(ui, m.label(), theme::AUTO_READ_TEXT),
        AutoMode::Off => gray_button(ui, m.label(), theme::TEXT),
        _ => slot_paint(ui, m.label(), auto_color(m), Color32::BLACK, inner_w()),
    };
    egui::Popup::menu(&r).show(|ui| {
        for mode in AutoMode::ALL {
            if crate::theme::sel_label(ui, m == mode, mode.label()).clicked() {
                app.project.tracks[i].auto_mode = mode;
                ui.close();
            }
        }
    });
}

/// Allinea l'inizio del fader a quello degli altri canali; restituisce lo spazio usato sopra.
pub(crate) fn align_fader(app: &mut SonoraApp, ui: &mut Ui, top: f32) -> f32 {
    let used = ui.cursor().top() - top;
    let d = top - app.mixer_strip_top;
    FADER_D.with(|c| c.set(d));
    let (lp, lpos) = LAST_MARK.with(|c| c.get());
    ALIGN_CONS.with(|c| c.borrow_mut().push((lp, SEC_COUNT, used + d - lpos, None)));
    app.mixer_align_next = app.mixer_align_next.max(used);
    if app.mixer_align > used {
        ui.add_space(app.mixer_align - used);
    }
    LAST_MARK.with(|c| c.set((Some(SEC_COUNT), ui.cursor().top() - app.mixer_strip_top)));
    sec_mark(app, ui, SEC_DB);
    ui.cursor().top() - top
}

pub fn pan_label(p: f32) -> String {
    let v = (p * 64.0).round() as i32;
    match v {
        0 => "C".into(),
        v if v < 0 => format!("L{}", -v),
        v => format!("R{v}"),
    }
}

/// Fader verticale in dB con meter affiancato. Per un VCA il meter non c'è.
pub fn fader(ui: &mut Ui, db: &mut f32, meter: (f32, f32), height: f32, no_meter: bool) {
    fader_ex(ui, db, meter, height, no_meter, None);
}

/// Come `fader`, con un misuratore multicanale (canali surround) al posto di quello stereo.
pub fn fader_ex(ui: &mut Ui, db: &mut f32, meter: (f32, f32), height: f32, no_meter: bool, multi: Option<&[(engine::surround::Spk, f32)]>) {
    let _h = height.clamp(44.0, 600.0);
    let mpeak = multi.map(|m| m.iter().fold(0f32, |a, c| a.max(c.1))).unwrap_or(0.0);
    // Balistica (Impostazioni ▸ Vista ▸ Mixer): ritorno in dB/s e tenuta del picco.
    let mid = ui.scope_id().with("fader_meter_ballistics");
    let (now, dt) = ui.input(|i| (i.time, i.stable_dt));
    let lr = |v: f32| gain_to_db(v.max(1e-6)).max(-60.0);
    let st: [(f32, f32, f64); 2] = ui.ctx().data(|d| d.get_temp(mid)).unwrap_or([(-60.0, -60.0, 0.0); 2]);
    let st = [crate::prefs::meter_step(st[0], lr(meter.0), now, dt), crate::prefs::meter_step(st[1], lr(meter.1), now, dt)];
    ui.ctx().data_mut(|d| d.insert_temp(mid, st));
    let meter = if no_meter { meter } else { (engine::db_to_gain(st[0].0), engine::db_to_gain(st[1].0)) };
    let peak = gain_to_db(engine::db_to_gain(st[0].1.max(st[1].1)).max(mpeak));
    // Riga dB: campo del valore (trascinabile) e campo del picco; senza misuratore un solo campo.
    // Lo slider comincia subito sotto (AX: 647 + 18 = 665), M/S 2 pt sotto lo slider.
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        // Logic 13: due campi 31×20 (Inspector 34×20) a 1 pt dai bordi, 2 pt fra i due.
        let w = if no_meter { inner_w() - 2.0 } else { ((inner_w() - 4.0) / 2.0).floor() };
        ui.add_space(1.0);
        let r = db_field(ui, &db_text(*db), w);
        if r.dragged() {
            *db = ((*db - r.drag_delta().y * 0.1).clamp(-60.0, 6.0) * 10.0).round() / 10.0;
        }
        if r.double_clicked() || (r.clicked() && ui.input(|i| i.modifiers.alt)) {
            *db = 0.0;
        }
        r.on_hover_text(tx("Volume in dB: trascina in verticale · Alt+clic o doppio clic: 0 dB", "Volume in dB: drag vertically · Option-click or double-click: 0 dB"));
        if !no_meter {
            let pk = if peak < -59.0 { String::new() } else { db_text(peak) };
            let (rect, _) = ui.allocate_exact_size(vec2(w, FIELD_H), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(1), theme::DB_FIELD);
            ui.painter().with_clip_rect(rect).text(pos2(rect.left() + 2.0, rect.center().y), Align2::LEFT_CENTER, pk, FontId::proportional(fs()), if peak > -0.1 { theme::METER_RED } else { Color32::WHITE });
        }
    });
    // Logic 13: lo slider comincia 4 pt sotto i campi (12.3: 1).
    ui.add_space(3.0);
    fader_block(ui, db, meter, height, no_meter, multi);
    ui.spacing_mut().item_spacing.y = 2.0;
}

thread_local! {
    /// Il prossimo meter è mono (traccia audio mono): largo 7 pt invece di 12.
    static MONO_METER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Quota (schermo) della cima dello slider dell'ultimo fader disegnato e sua altezza, per la
    /// scala del fader nella colonna etichette del mixer.
    static FADER_GEOM: std::cell::Cell<Option<(f32, f32)>> = const { std::cell::Cell::new(None) };
}
pub fn set_mono_meter(m: bool) {
    MONO_METER.with(|c| c.set(m));
}
pub fn last_fader_geom() -> Option<(f32, f32)> {
    FADER_GEOM.with(|c| c.get())
}

/// Fader, scala e meter con la geometria di Logic (PNG base_mixer_strisce_fader_meter e
/// base_inspector_strip_audio1_fader_meter, AX base_principale_mixer_1440x900_IT.json), riferita
/// allo slider 20×`h` (`sl` = suo bordo sinistro): tacche maggiori sl−3…sl+8, minori sl+4…sl+8,
/// guida 2 pt a sl+9, cappuccio visibile 18×34 centrato sulla guida, meter a sl+38 (7 pt mono,
/// 12 stereo) con la scala a destra fino a sl+35; legge del fader in `faderlaw`.
fn fader_block(ui: &mut Ui, db: &mut f32, meter: (f32, f32), height: f32, no_meter: bool, multi: Option<&[(engine::surround::Spk, f32)]>) {
    use crate::faderlaw as fl;
    let h = height.clamp(80.0, 600.0);
    let mono = MONO_METER.with(|c| c.replace(false));
    let st = style();
    let (rect, _) = ui.allocate_exact_size(vec2(inner_w(), h), Sense::hover());
    // Logic 13: slider a x 9 nella strip del mixer e a x 31 nell'Inspector (6 e 9 pt dentro i
    // margini; 12.3: 7 e 30).
    let off = if no_meter { inner_w() / 2.0 - fl::SLIDER_W / 2.0 } else if st.narrow { 6.0 } else { 9.0 };
    let sl = (rect.left() + off).round();
    let top = rect.top();
    FADER_GEOM.with(|c| c.set(Some((top, h))));
    let slider = Rect::from_min_size(pos2(sl, top), vec2(fl::SLIDER_W, h));
    let resp = ui.interact(slider.expand2(vec2(2.0, 0.0)), ui.scope_id().with(("fader", top as i32, sl as i32)), Sense::click_and_drag());
    let p = ui.painter();
    let bg = st.bg;
    let dark = shade(bg, -0x28);
    let tick = shade(bg, 0x1d);
    let y_at = |idx: f32| top + fl::cap_center(h, idx);
    // Scala del fader: tacche maggiori (0 dB più chiara) e minori.
    for v in fl::FADER_LABELS {
        let y = y_at(if v.is_finite() { fl::db_to_index_f(v) } else { 0.0 }).floor() + 0.5;
        p.line_segment([pos2(sl - 3.0, y), pos2(sl + 8.0, y)], Stroke::new(1.0, if v == 0.0 { Color32::from_gray(0xb9) } else { tick }));
    }
    for idx in fl::fader_minor_ticks() {
        let y = y_at(idx).floor() + 0.5;
        p.line_segment([pos2(sl + 4.0, y), pos2(sl + 8.0, y)], Stroke::new(1.0, tick));
    }
    // Guida.
    p.rect_filled(Rect::from_min_max(pos2(sl + 9.0, top + 20.0), pos2(sl + 11.0, top + h - 24.0)), 0.0, dark);
    // Trascinamento: indice frazionario che segue il puntatore (Shift: fine), passi dell'indice.
    let did = resp.id.with("idx");
    if resp.drag_started() {
        ui.data_mut(|d| d.insert_temp(did, fl::db_to_index_f(*db)));
    }
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let mut f: f32 = ui.data(|d| d.get_temp(did)).unwrap_or_else(|| fl::db_to_index_f(*db));
        f = (f - resp.drag_delta().y * fl::MAX_INDEX as f32 / fl::travel(h) * if fine { 0.25 } else { 1.0 }).clamp(0.0, fl::MAX_INDEX as f32);
        ui.data_mut(|d| d.insert_temp(did, f));
        let v = fl::index_to_db(f.round() as i32);
        *db = if v.is_finite() { v } else { -144.0 };
    }
    if resp.clicked() && ui.input(|i| i.modifiers.alt) {
        *db = 0.0;
    }
    // Cappuccio: 18×34 visibile, metallico con la riga scura al centro.
    let cy = y_at(fl::db_to_index_f(*db));
    let cap = Rect::from_center_size(pos2(sl + 10.0, cy), vec2(18.0, 34.0));
    let p = ui.painter();
    p.rect_filled(cap.translate(vec2(0.0, 1.0)), CornerRadius::same(2), Color32::from_black_alpha(90));
    // Mandate sui fader: cappuccio nel colore delle mandate (manuale: «the volume slider change»).
    let sof = SOF_TINT.with(|c| c.replace(false));
    let tint = |c: Color32| if sof { Color32::from_rgb((c.r() as f32 * 0.45) as u8, (c.g() as f32 * 0.85) as u8, (c.b() as f32 * 0.5) as u8) } else { c };
    p.rect_filled(cap, CornerRadius::same(2), tint(Color32::from_rgb(0xc4, 0xc7, 0xc8)));
    p.rect_filled(Rect::from_min_max(cap.min + vec2(0.0, 5.0), pos2(cap.right(), cy - 1.0)), 0.0, tint(Color32::from_rgb(0xa6, 0xa9, 0xa9)));
    p.rect_filled(Rect::from_min_max(pos2(cap.left(), cy + 1.0), cap.max - vec2(0.0, 4.0)), 0.0, tint(Color32::from_rgb(0xd1, 0xd5, 0xd6)));
    p.rect_filled(Rect::from_min_max(pos2(cap.left(), cy - 1.0), pos2(cap.right(), cy + 1.0)), 0.0, Color32::from_rgb(0x8f, 0x91, 0x92));
    p.rect_stroke(cap, CornerRadius::same(2), Stroke::new(1.0, Color32::from_rgb(0x67, 0x68, 0x69)), egui::StrokeKind::Inside);
    let _ = resp.on_hover_text(engine::tf!("Volume: {} dB · Alt+clic: 0 dB", "Volume: {} dB · Option-click: 0 dB", crate::faderlaw::db_text(*db)));
    if no_meter {
        return;
    }
    // Meter: da +19 a +158 della cima dello slider; scala del meter (0, 3, 6 … 60) a sinistra.
    let mtop = top + fl::cap_center(h, fl::MAX_INDEX as f32);
    let k = fl::travel(h) / 134.0;
    let m_y = |dbv: f32| mtop + fl::meter_offset(dbv) * k;
    let lab = Color32::from_gray(0x9f);
    let mys: Vec<f32> = fl::METER_TICKS.iter().map(|(v, _)| m_y(*v)).collect();
    let n = mys.len();
    let mvis = fl::visible_labels(&mys, &(0..n).map(|i| i == 0 || i == n - 1).collect::<Vec<_>>(), fl::METER_LABEL_GAP);
    for (i, (v, _)) in fl::METER_TICKS.into_iter().enumerate() {
        let y = m_y(v).floor() + 0.5;
        p.line_segment([pos2(sl + 35.0, y), pos2(sl + 37.0, y)], Stroke::new(1.0, tick));
        if mvis[i] {
            p.text(pos2(sl + 35.0, y), Align2::RIGHT_CENTER, format!("{}", -v as i32), FontId::proportional(7.0), lab);
        }
    }
    if let Some(m) = multi {
        let r = Rect::from_min_max(pos2(sl + 38.0, top + 19.0), pos2(rect.right(), top + h - 22.0));
        let mut cu = ui.new_child(egui::UiBuilder::new().max_rect(r));
        crate::surpan::multi_meter(&mut cu, r.size(), m);
        return;
    }
    let mw = if mono { 7.0 } else { 12.0 };
    let mr = Rect::from_min_max(pos2(sl + 38.0, top + 19.0), pos2(sl + 38.0 + mw, top + h - 22.0));
    p.rect_filled(mr, CornerRadius::same(2), dark);
    let bars: Vec<f32> = if mono { vec![meter.0.max(meter.1)] } else { vec![meter.0, meter.1] };
    let bw = if mono { mw - 2.0 } else { (mw - 3.0) / 2.0 };
    for (k2, lv) in bars.into_iter().enumerate() {
        let d = gain_to_db(lv.max(1e-6));
        if d < -60.0 {
            continue;
        }
        let x = mr.left() + 1.0 + k2 as f32 * (bw + 1.0);
        let y = m_y(d);
        let col = if d > -0.1 { theme::METER_RED } else if d > -9.0 { theme::METER_YELLOW } else { theme::METER_GREEN };
        p.rect_filled(Rect::from_min_max(pos2(x, y), pos2(x + bw, mr.bottom() - 1.0)), 0.0, col);
    }
}

#[cfg(test)]
mod tests {
    /// Sessione 28: abbreviazioni degli slot come il PNG del mixer della 13 (larghezza simulata in
    /// caratteri: 10 per gli slot da 66, 7 per l'ingresso da 44).
    #[test]
    fn testi_degli_slot_accorciati_come_logic() {
        let fit = |n: usize| move |t: &str| t.chars().count() <= n;
        assert_eq!(super::logic_abbrev("Impostazione", fit(10)), "Impostazio");
        assert_eq!(super::logic_abbrev("Ingresso 1", fit(7)), "Ingrss1");
        assert_eq!(super::logic_abbrev("Uscita stereo", fit(10)), "Usct stere");
        assert_eq!(super::logic_abbrev("Channel EQ", fit(9)), "Chan EQ");
        assert_eq!(super::logic_abbrev("Channel EQ", fit(12)), "Channel EQ");
        assert_eq!(super::logic_abbrev("Stereo Out", fit(10)), "Stereo Out");
    }

    /// Ogni tipo di effetto deve avere una categoria con un colore valido:
    /// in passato l'array dei colori era più corto delle categorie e
    /// selezionare un riverbero, un effetto di modulazione o di intonazione
    /// faceva andare in panic il disegno degli slot.
    #[test]
    fn ogni_effetto_ha_un_colore_di_slot() {
        for k in 0..engine::audiofx::KINDS {
            let c = super::sfx_color(k);
            assert!(c.a() > 0, "tipo {k}: colore trasparente");
        }
    }

    /// Finestra Binaural Panner: il puck di direzione dà angolo e raggio e porta con sé i puck
    /// L e R; i puck L e R cambiano lo Spread (e il raggio); il mono ha un solo puck.
    #[test]
    fn binaural_puck() {
        use eframe::egui::vec2;
        use engine::binpan::{BinPan, derive};
        let mut b = BinPan::default();
        assert_eq!(super::bin_pucks(&b, false).len(), 1);
        assert_eq!(super::bin_pucks(&b, true).len(), 3);
        assert_eq!(super::bin_pucks(&BinPan { spread: 0.0, ..b }, true).len(), 1);
        // Direzione a destra, a 0,8 del raggio.
        super::bin_drag(&mut b, 0, vec2(0.8, 0.0));
        assert!((b.angle - 90.0).abs() < 1e-3 && (b.distance - 0.8).abs() < 1e-4 && b.spread == 60.0);
        let pk = super::bin_pucks(&b, true);
        assert!((pk[1].0 - 60.0).abs() < 1e-3 && (pk[2].0 - 120.0).abs() < 1e-3);
        // Puck destro a 45° oltre la direzione: Spread 90°; puck sinistro sulla direzione: 0°.
        let a = 135f32.to_radians();
        super::bin_drag(&mut b, 2, vec2(a.sin(), -a.cos()) * 0.5);
        assert!((b.spread - 90.0).abs() < 1e-2 && (b.distance - 0.5).abs() < 1e-4 && (b.angle - 90.0).abs() < 1e-3);
        super::bin_drag(&mut b, 1, vec2(0.5, 0.0));
        assert!(b.spread.abs() < 1e-2);
        // I campi informativi seguono i puck.
        let (az, _, d) = derive(&b, b.angle);
        assert!((az - 90.0).abs() < 1e-3 && (d - 0.5 * b.size).abs() < 1e-3);
    }

    /// Immagine del modo: in Planare il trascinamento regola inclinazione e (con Alt) offset
    /// verticale, che cambiano l'elevazione; in Sferico non fa nulla.
    #[test]
    fn binaural_immagine_del_modo() {
        use eframe::egui::vec2;
        use engine::binpan::{BinPan, derive};
        let mut b = BinPan { distance: 1.0, ..Default::default() };
        let el0 = derive(&b, 0.0).1;
        super::bin_mode_drag(&mut b, vec2(0.0, -40.0), false);
        assert!((b.tilt_amount - 30.0).abs() < 1e-3);
        assert!(derive(&b, 0.0).1 > el0 + 25.0);
        super::bin_mode_drag(&mut b, vec2(60.0, 0.0), false);
        assert!((b.tilt_direction - 90.0).abs() < 1e-3);
        super::bin_mode_drag(&mut b, vec2(0.0, -30.0), true);
        assert!((b.vertical_offset - 0.5).abs() < 1e-3);
        let mut s = BinPan { spherical: true, ..Default::default() };
        super::bin_mode_drag(&mut s, vec2(50.0, 50.0), false);
        assert_eq!(s, BinPan { spherical: true, ..Default::default() });
    }

    /// Sottomenu dei formati (Stereo / Dual mono): la voce di un effetto apre il sottomenu e la
    /// scelta torna al chiamante (slot del mixer e Inspector usano la stessa funzione).
    #[test]
    fn sottomenu_dei_formati() {
        use eframe::egui;
        // Un fotogramma con gli eventi dati; restituisce la scelta di `format_item`.
        fn frame(ctx: &egui::Context, events: Vec<egui::Event>) -> Option<bool> {
            let mut pick = None;
            let inp = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 400.0))), events, ..Default::default() };
            let mut out = ctx.run_ui(inp, |ui| {
                if let Some(d) = super::format_item(ui, "Gain") {
                    pick = Some(d);
                }
            });
            out.textures_delta.clear();
            pick
        }
        fn click(ctx: &egui::Context, pos: egui::Pos2) -> Option<bool> {
            let mut pick = frame(ctx, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                pick = pick.or(frame(ctx, vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]));
            }
            pick.or(frame(ctx, Vec::new()))
        }
        // Per ogni quota sotto la voce dell'effetto: apre il sottomenu e fa clic lì.
        let mut got = Vec::new();
        for y in (30..110).step_by(5) {
            let ctx = egui::Context::default();
            frame(&ctx, Vec::new());
            assert_eq!(click(&ctx, egui::pos2(24.0, 16.0)), None, "aprire il sottomenu non sceglie un formato");
            if let Some(d) = click(&ctx, egui::pos2(24.0, y as f32)) {
                got.push(d);
            }
        }
        got.dedup();
        assert_eq!(got, vec![false, true], "prima Stereo, poi Dual mono");
        assert!(got.contains(&false) && got.contains(&true), "formati scelti: {got:?}");
    }
}

/// Modifica (mixer davanti) ▸ Seleziona channel strip…: (indice, etichetta, scorciatoia mostrata).
/// Le scorciatoie valgono solo con il mixer davanti (vedi `menubar::mixer_keys`).
pub const SELECT_STRIPS: [(u8, fn() -> &'static str, &str); 9] = [
    (0, || tx("Seleziona channel strip audio", "Select Audio Channel Strips"), "Shift+A"),
    (1, || tx("Seleziona channel strip strumento", "Select Instrument Channel Strips"), "Shift+S"),
    (2, || tx("Seleziona channel strip pila somma", "Select Summing Stack Channel Strips"), ""),
    (3, || tx("Seleziona channel strip ausiliarie", "Select Aux Channel Strips"), "Shift+F"),
    (4, || tx("Seleziona channel strip uscita", "Select Output Channel Strips"), "Shift+O"),
    (5, || tx("Seleziona channel strip MIDI", "Select MIDI Channel Strips"), "Shift+E"),
    (9, || tx("Seleziona channel strip dello stesso colore", "Select Channel Strips with Same Color"), "Shift+C"),
    (10, || tx("Seleziona channel strip mute", "Select Muted Channel Strips"), "Shift+M"),
    (11, || tx("Seleziona channel strip con lo stesso tipo di panning", "Select Channel Strips with Same Pan Type"), ""),
];

/// Strip che corrispondono alla voce `k` di SELECT_STRIPS.
pub fn strips_matching(app: &SonoraApp, k: u8) -> Vec<u64> {
    use engine::Instrument as I;
    let cur = app.selected_track.and_then(|t| app.project.track(t));
    let color = cur.map(|t| t.color);
    let stereo = cur.map(|t| t.input_format);
    app.project
        .tracks
        .iter()
        .filter(|t| match k {
            0 => matches!(t.instrument, I::Audio(_)),
            1 => matches!(t.instrument, I::Synth(_) | I::Drums(_) | I::Plugin(_) | I::SessionPlayer(_)) && t.ext_midi.is_none(),
            2 => t.stack == Some(engine::StackKind::Summing),
            3 => matches!(t.instrument, I::Aux) && !t.vca,
            4 => t.channel_only && !matches!(t.instrument, I::Aux),
            5 => t.ext_midi.is_some(),
            9 => Some(t.color) == color,
            10 => t.mute,
            _ => Some(t.input_format) == stereo,
        })
        .map(|t| t.id)
        .collect()
}

/// Stato della voce (dump «finestra_mixer_davanti»: attive tutte tranne audio, già selezionate, e
/// stesso colore senza altre strip di quel colore).
pub fn select_strips_enabled(app: &SonoraApp, k: u8) -> bool {
    let sel = app.selected_tracks();
    match k {
        0 => strips_matching(app, 0) != sel,
        // Logic 13 (locale_IT_mixer_Modifica_aperto): disattivata senza strip di strumento.
        1 => !strips_matching(app, 1).is_empty(),
        9 => strips_matching(app, 9).len() > 1,
        _ => true,
    }
}

pub fn select_strips(app: &mut SonoraApp, k: u8) {
    let ids = strips_matching(app, k);
    if ids.is_empty() {
        return;
    }
    app.selected_track = ids.first().copied();
    app.track_sel = ids;
}

#[cfg(test)]
mod bypass_tests {
    use super::*;

    #[test]
    fn slot_ignorato_grigio_senza_off() {
        // Plug-in ignorato: slot grigio (non blu) e nome grigio; acceso: nome bianco.
        assert_ne!(bypassed_fill(), theme::SLOT_FX);
        assert_eq!(slot_text_color(Some(false)), theme::MIXER_LABEL);
        assert_eq!(slot_text_color(Some(true)), Color32::WHITE);
    }
}

#[cfg(test)]
mod geom13_tests {
    use super::*;

    fn el(strip: &str, cond: &str, name: &str) -> (f32, f32, f32, f32) {
        let d: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("/home/claude/audit13/ax/misure/mixer_confronto_12.3_13.0.json").unwrap()).unwrap();
        let e = &d["dati"][strip][cond]["el"][name];
        let f = |k: &str| e[k].as_f64().unwrap_or_else(|| panic!("{strip} {cond} {name} {k}")) as f32;
        (f("x"), f("y"), f("w"), f("h"))
    }

    /// Sessione 27: geometria della strip del mixer della 13 (area editor e finestra Mixer, dati
    /// AX `ax/misure/mixer_confronto_12.3_13.0.json`), x dal bordo sinistro della strip.
    #[test]
    fn strip_del_mixer_come_logic_13() {
        set_style(true, false);
        for cond in ["13_area_1212", "13_area_1812", "13_finestra_1812"] {
            let d: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("/home/claude/audit13/ax/misure/mixer_confronto_12.3_13.0.json").unwrap()).unwrap();
            assert_eq!(d["dati"]["audio_mono"][cond]["size"][0].as_f64().unwrap() as f32, STRIP_W_NARROW, "{cond}");
            // Pulsanti larghi quanto l'area utile, alti 22, a x 3.
            let (x, _, w, h) = el("audio_mono", cond, "Read, automazione abilitata");
            assert_eq!((x, w, h), (pad(), inner_w(), SLOT_H), "{cond}: Read");
            let (x, _, w, h) = el("audio_mono", cond, "Uscita stereo");
            assert_eq!((x, w, h), (pad(), inner_w(), SLOT_H), "{cond}: Uscita");
            // M e S affiancati, 33×22.
            let (xm, _, wm, hm) = el("audio_mono", cond, "muto");
            let (xs, _, ws, _) = el("audio_mono", cond, "assolo");
            assert_eq!((xm, wm, hm), (pad(), (inner_w() / 2.0).floor(), SLOT_H), "{cond}: muto");
            assert_eq!((xs, ws), (pad() + (inner_w() / 2.0).floor(), (inner_w() / 2.0).floor()), "{cond}: assolo");
            // Campi del valore e del picco 31×20 a 1 pt dai bordi.
            let (xv, yv, wv, hv) = el("audio_mono", cond, "livello cursore volume");
            assert_eq!((xv, wv, hv), (pad() + 1.0, ((inner_w() - 4.0) / 2.0).floor(), FIELD_H), "{cond}: campo dB");
            assert_eq!(yv + hv + 4.0, 0.0, "{cond}: 4 pt fra i campi e lo slider");
            // Gruppo 64×20.
            let (xg, _, wg, hg) = el("audio_mono", cond, "gruppo");
            assert_eq!((xg, wg, hg), (pad() + 1.0, inner_w() - 2.0, FIELD_H), "{cond}: gruppo");
            // Pan 36×36 centrato; slider a x 9; M/S 7 pt sotto il fondo dello slider (180).
            let (xp, _, wp, _) = el("audio_mono", cond, "panning");
            assert_eq!(wp, PAN_KNOB);
            assert!((xp + wp / 2.0 - (pad() + inner_w() / 2.0)).abs() <= 1.0, "{cond}: pan centrato");
            let (xf, _, _, _) = el("audio_mono", cond, "cursore volume");
            assert_eq!(xf, pad() + 6.0, "{cond}: slider");
            let (_, ym, _, _) = el("audio_mono", cond, "muto");
            assert_eq!(ym, crate::faderlaw::SLIDER_H + FADER_MS_GAP, "{cond}: M/S");
            // Nome 72×26 3 pt sotto M/S (nella condizione senza la riga della pila).
            let (_, yn, wn, hn) = el("audio_mono", cond, "nome");
            assert_eq!((wn, hn), (STRIP_W_NARROW - 1.0, 26.0), "{cond}: nome");
            if cond == "13_area_1212" {
                assert_eq!(yn, ym + SLOT_H + 3.0, "{cond}: nome sotto M/S");
            }
        }
        // Slot degli effetti audio: senza plug-in un solo slot 22; con un plug-in in una strip e
        // tre in un'altra: 2 vuoti + il sottile, e solo il sottile (passo 21).
        assert_eq!(afx_empty_slots(0, 0), vec![SLOT_H]);
        assert_eq!(el("audio_mono", "13_area_1212", "plugin audio").3, SLOT_H);
        assert_eq!(afx_empty_slots(1, 3), vec![SLOT_H, SLOT_H, THIN_SLOT_H]);
        assert_eq!(afx_empty_slots(3, 3), vec![THIN_SLOT_H]);
        let ys: Vec<f32> = ["plugin audio##", "plugin audio#", "plugin audio"].iter().map(|n| el("audio_mono", "13_area_1812", n).1).collect();
        assert_eq!((ys[1] - ys[0], ys[2] - ys[1]), (SLOT_STEP, SLOT_STEP));
        assert_eq!(el("audio_mono", "13_area_1812", "plugin audio").3, THIN_SLOT_H);
        let (_, yq, _, hq) = el("audio_mono", "13_area_1812", "slot plug-in: Channel EQ");
        assert_eq!(hq, FILLED_H);
        assert_eq!(el("audio_mono", "13_area_1812", "barra di inserimento").1, yq - 1.0);
        assert_eq!(yq + hq, ys[0], "il primo slot vuoto segue subito il plug-in");
        let a = el("stereo_out", "13_area_1812", "slot plug-in: Multipr").1;
        let b = el("stereo_out", "13_area_1812", "slot plug-in: Channel EQ").1;
        assert_eq!(b - a, FILLED_H + 1.0);
        // Inspector della 13 (AX base_inspector: Read 72×22 a x 22, M 36×22).
        set_style(false, true);
        assert_eq!((pad(), inner_w(), (inner_w() / 2.0).floor()), (22.0, 72.0, 36.0));
        assert_eq!(((inner_w() - 4.0) / 2.0).floor(), 34.0);
        set_style(false, false);
    }

    /// Vista ▸ Fader lunghi: senza, il fader del mixer resta di 180 pt (AX 13 con il mixer alto
    /// 669); con, occupa lo spazio disponibile. Nell'Inspector resta come prima.
    #[test]
    fn fader_lunghi() {
        set_style(true, false);
        set_tall_faders(false);
        assert_eq!(fader_h(900.0, 300.0), crate::faderlaw::SLIDER_H);
        set_tall_faders(true);
        assert!(fader_h(900.0, 300.0) > 400.0);
        assert_eq!(fader_h(400.0, 300.0), crate::faderlaw::SLIDER_H);
        set_style(false, true);
        set_tall_faders(false);
        assert!(fader_h(900.0, 300.0) > 400.0);
        set_tall_faders(true);
        set_style(false, false);
    }
}
