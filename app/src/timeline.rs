//! Area tracce: barra strumenti, righello (ciclo, punch, fine brano), tracce
//! globali (arrangiamento, marker, tempo), intestazioni, regioni, barra di
//! scorrimento e cursore di riproduzione.

use crate::app::{BottomTab, RenameTarget, SonoraApp, Tool};
use crate::theme;
use crate::snap::Step;
use crate::widgets::hscrollbar;
use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use engine::lang::tx;
use engine::{ChordMark, Marker, PPQ, Project, Region, SignatureChange, TempoChange, TransposePoint};

pub const HEADER_W: f32 = 185.0;
// AX base_principale_1440x900_IT.json: barra dei menu locali 87…124 (37 pt), righello 124…162
// (38 pt: area ciclo 20 + scala 18), intestazioni 237…562 (325 pt), traccia alta 65.
const TOOLBAR_H: f32 = 40.0;
const RULER_H: f32 = 41.0;
/// Righello secondario (tempo).
pub const SEC_RULER_H: f32 = 16.0;
const CYCLE_H: f32 = 20.0;
const GLOBAL_H: f32 = 22.0;
const TEMPO_H: f32 = 30.0;
const SCROLL_H: f32 = 12.0;
const EDGE: f32 = 6.0;

#[derive(Clone, PartialEq)]
pub enum DragState {
    None,
    Move {
        region: u64,
        orig_start: u64,
        accum: f32,
        others: Vec<(u64, u64)>,
    },
    /// `stretch`: con Alt su una regione audio si cambia la durata con il Flex Time (valore iniziale).
    Resize {
        region: u64,
        orig_len: u64,
        accum: f32,
        stretch: Option<f64>,
    },
    Cycle {
        anchor: u64,
    },
    Punch {
        anchor: u64,
    },
    SongEnd,
    Seek,
    Marquee {
        start: Pos2,
    },
    MarqueeDone {
        a: Pos2,
        b: Pos2,
    },
    Marker {
        id: u64,
        orig: u64,
        accum: f32,
    },
    Section {
        id: u64,
        orig: u64,
        accum: f32,
        content: Vec<(u64, u64)>,
        markers: Vec<(u64, u64)>,
    },
    /// Bordo destro di una sezione dell'arrangiamento (durata).
    SectionLen {
        id: u64,
        orig_len: u64,
        accum: f32,
    },
    /// Angolo in alto a destra di una regione: durata del loop.
    LoopDrag {
        region: u64,
        accum: f32,
        orig_end: u64,
    },
    /// Bordo sinistro in basso: inizio della regione (il contenuto resta al suo posto).
    TrimStart {
        region: u64,
        orig: Box<Region>,
        accum: f32,
    },
    /// Strumento Selezione: trascinamento dell'intervallo.
    Range {
        t0: f64,
        y0: f32,
    },
}

/// Conversione tra tick e coordinate orizzontali della timeline.
#[derive(Clone, Copy)]
pub struct View {
    pub left: f32,
    pub ppt: f32,
    pub scroll: f32,
}

thread_local! {
    /// Corrispondenza tick → x non lineare (punti ordinati), attiva solo mentre la Partitura
    /// disegna tracce globali e automazione con la spaziatura delle sue misure (`with_warp`).
    static WARP: std::cell::RefCell<Vec<(f64, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Esegue `f` con le `View` che usano la corrispondenza tick → x `pts` (Partitura, vista lineare).
pub fn with_warp<R>(pts: &[(f64, f32)], f: impl FnOnce() -> R) -> R {
    WARP.with(|w| *w.borrow_mut() = pts.to_vec());
    let r = f();
    WARP.with(|w| w.borrow_mut().clear());
    r
}

fn warp_interp(pts: &[(f64, f32)], v: f64, inv: bool) -> Option<f64> {
    if pts.len() < 2 {
        return None;
    }
    let key = |p: &(f64, f32)| if inv { p.1 as f64 } else { p.0 };
    let val = |p: &(f64, f32)| if inv { p.0 } else { p.1 as f64 };
    let k = pts.partition_point(|p| key(p) <= v).clamp(1, pts.len() - 1);
    let (a, b) = (&pts[k - 1], &pts[k]);
    let d = key(b) - key(a);
    let t = if d.abs() < 1e-9 { 0.0 } else { (v - key(a)) / d };
    Some(val(a) + (val(b) - val(a)) * t)
}

impl View {
    pub fn x(&self, tick: f64) -> f32 {
        if let Some(x) = WARP.with(|w| warp_interp(&w.borrow(), tick, false)) {
            return x as f32;
        }
        self.left + tick as f32 * self.ppt - self.scroll
    }
    pub fn tick(&self, x: f32) -> f64 {
        if let Some(t) = WARP.with(|w| warp_interp(&w.borrow(), x as f64, true)) {
            return t.max(0.0);
        }
        ((x - self.left + self.scroll) / self.ppt).max(0.0) as f64
    }
}

fn snap_floor(t: f64, grid: u64) -> u64 {
    let t = t.max(0.0) as u64;
    (t / grid.max(1)) * grid.max(1)
}

/// Allinea a un punto della griglia (Allinea dell'area tracce, già risolto in un passo).
pub(crate) fn snap_r(p: &Project, g: Step, t: f64) -> u64 {
    crate::snap::round(p, g, t)
}

/// Tick allineato con Allinea (per le corsie delle take).
pub fn snap_tick(app: &SonoraApp, view: View, t: f64) -> u64 {
    let g = app.tstep(view.ppt);
    crate::snap::round(&app.project, g, t)
}

fn snap_f(p: &Project, g: Step, t: f64) -> u64 {
    crate::snap::floor(p, g, t)
}

fn section_name(i: usize) -> &'static str {
    let it = ["Intro", "Strofa", "Ritornello", "Bridge", "Assolo", "Finale"];
    let en = ["Intro", "Verse", "Chorus", "Bridge", "Solo", "Outro"];
    tx(it[i % 6], en[i % 6])
}
const SECTION_COLORS: [[u8; 3]; 6] = [[120, 120, 200], [90, 160, 120], [200, 120, 90], [170, 110, 190], [200, 170, 80], [110, 150, 190]];

fn tool_cursor(tool: Tool) -> CursorIcon {
    match tool {
        Tool::Pointer => CursorIcon::Default,
        Tool::Pencil => CursorIcon::Crosshair,
        Tool::Eraser => CursorIcon::NotAllowed,
        Tool::Scissors => CursorIcon::VerticalText,
        Tool::Glue => CursorIcon::Copy,
        Tool::Mute => CursorIcon::PointingHand,
        Tool::Zoom => CursorIcon::ZoomIn,
        Tool::Velocity => CursorIcon::ResizeVertical,
        Tool::Text => CursorIcon::Text,
        Tool::Fade => CursorIcon::ResizeHorizontal,
        Tool::Marquee => CursorIcon::Crosshair,
        Tool::Solo => CursorIcon::PointingHand,
        Tool::AutoSelect => CursorIcon::Cell,
        Tool::AutoCurve => CursorIcon::ResizeVertical,
        Tool::Flex => CursorIcon::ResizeColumn,
        Tool::Gain => CursorIcon::ResizeVertical,
        Tool::Slip | Tool::Rotate => CursorIcon::ResizeHorizontal,
        Tool::Finger => CursorIcon::ResizeHorizontal,
        Tool::Quantize => CursorIcon::PointingHand,
        Tool::Brush => CursorIcon::Crosshair,
    }
}

/// Larghezza del contenuto in tick (per la barra di scorrimento).
/// Zoom orizzontale massimo (pixel per battito): abbastanza da arrivare ai singoli tick.
pub const MAX_PX_PER_BEAT: f32 = 4000.0;

fn content_ticks(app: &SonoraApp) -> u64 {
    let bar = app.project.ticks_per_bar();
    app.project.song_end.max(app.project.end_tick()).max(app.position() as u64) + bar * 8
}

/// Pulsante Zoom forma d'onda (manuale): un clic lo accende o lo spegne (pulsante blu, forme
/// d'onda delle regioni audio ingrandite in ampiezza); tenendolo premuto compare un cursore
/// verticale e trascinando in su o in giù si ingrandisce o si riduce l'ampiezza.
pub fn waveform_zoom_button(app: &mut SonoraApp, ui: &Ui, resp: &egui::Response) {
    let held = resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.press_start_time()).is_some_and(|t| ui.input(|i| i.time) - t >= 0.35);
    if (held || resp.drag_started()) && app.arr.waveform_zoom_hold.is_none() {
        let cur = if app.arr.waveform_zoom { app.arr.wave_zoom_amount() } else { 1.0 };
        app.arr.waveform_zoom_hold = Some(cur);
    }
    if let Some(start) = app.arr.waveform_zoom_hold {
        // Cursore verticale sotto il pulsante (1× in basso, 16× in alto).
        let track = Rect::from_min_size(pos2(resp.rect.center().x - 11.0, resp.rect.bottom() + 4.0), vec2(22.0, 120.0));
        let dy = ui.input(|i| i.pointer.press_origin().zip(i.pointer.latest_pos()).map(|(a, b)| a.y - b.y)).unwrap_or(0.0);
        let (lo, hi) = (0f32, crate::arrcmds::WAVE_ZOOM_MAX.ln());
        let f0 = (start.ln() - lo) / (hi - lo);
        let f = (f0 + dy / (track.height() - 16.0)).clamp(0.0, 1.0);
        let down = resp.is_pointer_button_down_on() || resp.dragged();
        if down {
            // Solo con il pulsante premuto: al rilascio resta l'ultimo valore (prima, senza più
            // l'origine della pressione, tornava all'ampiezza iniziale).
            let amt = (lo + f * (hi - lo)).exp();
            app.arr.waveform_zoom_amt = amt;
            app.arr.waveform_zoom = amt > 1.001;
        }
        let f = if down { f } else { (app.arr.wave_zoom_amount().ln() - lo) / (hi - lo) };
        let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::new("wz_slider")));
        p.rect_filled(track, CornerRadius::same(6), Color32::from_rgb(0x2a, 0x2a, 0x2a));
        p.rect_stroke(track, CornerRadius::same(6), Stroke::new(1.0, Color32::from_gray(0x55)), StrokeKind::Inside);
        let groove = Rect::from_center_size(track.center(), vec2(4.0, track.height() - 16.0));
        p.rect_filled(groove, CornerRadius::same(2), Color32::from_gray(0x50));
        let ky = groove.bottom() - f * groove.height();
        p.rect_filled(Rect::from_min_max(pos2(groove.left(), ky), groove.max), CornerRadius::same(2), theme::ACCENT);
        p.circle_filled(pos2(groove.center().x, ky), 6.0, Color32::from_gray(0xd8));
        if !resp.is_pointer_button_down_on() && !resp.dragged() {
            app.arr.waveform_zoom_hold = None;
        }
        ui.ctx().request_repaint();
        return;
    }
    if resp.clicked() {
        app.arr.waveform_zoom = !app.arr.waveform_zoom;
        if app.arr.waveform_zoom && app.arr.waveform_zoom_amt <= 1.001 {
            app.arr.waveform_zoom_amt = crate::arrcmds::WAVE_ZOOM_DEFAULT;
        }
    } else if resp.is_pointer_button_down_on() {
        ui.ctx().request_repaint();
    }
}

/// Zoom automatico orizzontale (manuale: «riempie lo spazio orizzontale disponibile»): le
/// regioni, dalla battuta 1 alla fine dell'ultima, riempiono la larghezza delle corsie, qualunque
/// sia la larghezza della finestra. Accendendolo si ricorda lo zoom di prima, spegnendolo lo si
/// ripristina; uno zoom manuale (cursore, tasti, Ctrl+rotella) lo spegne lasciando lo zoom scelto.
pub fn auto_zoom_h(app: &mut SonoraApp, lanes_w: f32) {
    let a = &mut app.arr;
    if a.auto_zoom != a.auto_zoom_was {
        if a.auto_zoom {
            a.zoom_saved_h = Some((app.px_per_beat, app.scroll_x));
            a.auto_set_h = None;
        } else if let Some((ppb, sx)) = a.zoom_saved_h.take() {
            app.px_per_beat = ppb;
            app.scroll_x = sx;
        }
        a.auto_zoom_was = a.auto_zoom;
    }
    if a.auto_zoom && a.auto_set_h.is_some_and(|v| (v - app.px_per_beat).abs() > 1e-3) {
        // Zoom cambiato a mano: lo zoom automatico si spegne e lo zoom resta quello scelto.
        a.auto_zoom = false;
        a.auto_zoom_was = false;
        a.zoom_saved_h = None;
        a.auto_set_h = None;
        return;
    }
    if !a.auto_zoom {
        return;
    }
    let end = app.project.end_tick();
    if end > 0 {
        // Battuta 1 a +9 pt dal bordo delle corsie, 20 pt liberi dopo l'ultima regione.
        let beats = end as f32 / PPQ as f32;
        app.px_per_beat = ((lanes_w - 9.0 - 20.0) / beats).clamp(4.0, MAX_PX_PER_BEAT);
        app.scroll_x = 0.0;
    }
    app.arr.auto_set_h = Some(app.px_per_beat);
}

/// Zoom automatico verticale: tutte le tracce visibili, senza spazio vuoto (manuale). Come per
/// l'orizzontale, spegnendolo torna l'altezza di prima e uno zoom manuale lo spegne.
pub fn auto_zoom_v(app: &mut SonoraApp, body_h: f32) {
    let a = &mut app.arr;
    if a.auto_zoom_v != a.auto_zoom_v_was {
        if a.auto_zoom_v {
            a.zoom_saved_v = Some(app.track_height);
            a.auto_set_v = None;
        } else if let Some(h) = a.zoom_saved_v.take() {
            app.track_height = h;
        }
        a.auto_zoom_v_was = a.auto_zoom_v;
    }
    if a.auto_zoom_v && a.auto_set_v.is_some_and(|v| (v - app.track_height).abs() > 1e-3) {
        a.auto_zoom_v = false;
        a.auto_zoom_v_was = false;
        a.zoom_saved_v = None;
        a.auto_set_v = None;
        return;
    }
    if !a.auto_zoom_v {
        return;
    }
    let n = app.project.tracks.iter().filter(|t| app.hide_view || !t.hidden).filter(|t| t.parent.is_none_or(|p| app.project.track(p).is_none_or(|pt| !pt.collapsed))).count().max(1);
    let extra = if app.show_automation { crate::automation::AUTO_ROW_H } else { 0.0 };
    app.track_height = (body_h / n as f32 - extra).clamp(28.0, 240.0);
    app.arr.auto_set_v = Some(app.track_height);
}

pub fn show(app: &mut SonoraApp, ui: &mut Ui) {
    crate::liveloops::link_follow(app);
    let full = ui.available_rect_before_wrap();
    let header_w = app.project.settings.header.width.clamp(140.0, 480.0);
    // Live Loops affiancato: la griglia sta tra le intestazioni e le corsie, come in Logic.
    let grid_w = crate::liveloops::side_width(app, full.right() - full.left() - header_w);
    let heads_right = full.left() + header_w;
    let lanes_left = heads_right + grid_w;
    if grid_w > 0.0 {
        crate::liveloops::ensure_scenes(app);
        app.ll_cell_rects.clear();
        if !app.ll_play.is_empty() || app.ll_rec.is_some() {
            ui.ctx().request_repaint();
        }
    }
    let lanes_w = (full.right() - lanes_left).max(10.0);
    let tpb = app.project.ticks_per_bar();
    auto_zoom_h(app, lanes_w);
    let ppt = app.px_per_beat / PPQ as f32;

    // Limiti dello scorrimento e "segui il cursore".
    let content_px = content_ticks(app) as f32 * ppt;
    let max_scroll = (content_px - lanes_w).max(0.0);
    let pos = app.position();
    let px = pos as f32 * ppt;
    let following = app.follow_playhead && app.playing() && !matches!(app.timeline_drag, DragState::Seek);
    if following && app.win.scroll_in_play {
        // Scroll in Play: il cursore resta al centro e lo sfondo scorre.
        app.scroll_x = (px - lanes_w * 0.5).max(0.0);
    } else if (following || app.reveal_playhead) && (px > app.scroll_x + lanes_w - 30.0 || px < app.scroll_x) {
        app.scroll_x = (px - lanes_w * 0.1).max(0.0);
    }
    app.reveal_playhead = false;
    app.scroll_x = app.scroll_x.clamp(0.0, max_scroll.max(app.scroll_x.min(content_px)));
    // Logic: la battuta 1 sta 9 pt dopo il bordo sinistro dell'area (corsie da 562, battuta 1 a 571).
    let view = View { left: lanes_left + 9.0, ppt, scroll: app.scroll_x };

    // --- Barra dei menu locali (geometria dell'AX, x dalla sinistra dell'area tracce) --------
    let toolbar = Rect::from_min_size(full.min, vec2(full.width(), TOOLBAR_H));
    ui.painter().rect_filled(toolbar, 0.0, theme::PANEL);
    {
        // Logic 13 (AX base_principale_2560x1396_IT.json, x dalla sinistra dell'area tracce 237):
        // pillole alte 24 a y +8; a sinistra Lascia la cartella, Modifica/Funzioni/Vista, Live
        // Loops/Tracce, Automazione/Flex, Segui testina; strumenti centrati nell'area; a destra
        // Allinea (pulsante blu + menu), Trascina, zoom forma d'onda, zoom automatici, cursori.
        let (l, r, y) = (toolbar.left(), toolbar.right(), toolbar.top() + 8.0);
        let at = |x: f32, w: f32| Rect::from_min_size(pos2(x, y), vec2(w, 24.0));
        let fits_left = |x: f32, w: f32| l + x + w <= r - 8.0;
        let tools_x = (l + ((r - l) - 87.0) / 2.0).round();
        let left_end = [(9.0, 37.0), (53.0, 235.0), (296.0, 63.0), (367.0, 63.0), (437.0, 37.0)].iter().filter(|(x, w)| fits_left(*x, *w)).map(|(x, w)| l + x + w).fold(l, f32::max);
        let tools_fit = tools_x >= left_end + 12.0;
        let left_end = if tools_fit { tools_x + 87.0 } else { left_end };
        let fits_right = |x_from_r: f32| r - x_from_r >= left_end + 12.0;
        // «Lascia la cartella» (37 a +9, fondo #2e2e2e quando non c'è una cartella).
        let back = at(l + 9.0, 37.0);
        ui.painter().rect_filled(back, CornerRadius::same(7), Color32::from_rgb(0x2e, 0x2e, 0x2e));
        ui.scope_builder(UiBuilder::new().max_rect(back), |ui| crate::folderui::display_level_button(app, ui));
        // Modifica · Funzioni · Vista: segmenti 85/84/64 a +53/+139/+224.
        let menus = [(at(l + 53.0, 85.0), tx("Modifica", "Edit")), (at(l + 139.0, 84.0), tx("Funzioni", "Functions")), (at(l + 224.0, 64.0), tx("Vista", "View"))];
        seg_group(ui, &menus.iter().map(|m| m.0).collect::<Vec<_>>(), &[false, false, false]);
        for (k, (rect, label)) in menus.into_iter().enumerate() {
            let resp = seg_menu_button(ui, rect, label, k);
            // Con la griglia Live Loops in primo piano i menu locali sono quelli della griglia
            // (locale_IT_liveloops_*.json).
            let ll = app.show_live_loops && app.ll.focus;
            egui::Popup::menu(&resp).show(|ui| match k {
                _ if ll => {
                    crate::theme::mac_menu_visuals(ui.visuals_mut());
                    let mut m = crate::menumodel::Mb::ui(ui);
                    match k {
                        0 => crate::llmenus::edit_mb(app, &mut m),
                        1 => crate::llmenus::functions_mb(app, &mut m),
                        _ => crate::llmenus::view_mb(app, &mut m),
                    }
                }
                0 => crate::arrmenus::edit_menu(app, ui),
                1 => crate::arrmenus::functions_menu(app, ui),
                _ => crate::arrmenus::view_menu(app, ui),
            });
        }
        // Griglia Live Loops / area Tracce (⌥L, ⌥N): segmenti 31 a +296/+328.
        let rr = [at(l + 296.0, 31.0), at(l + 328.0, 31.0)];
        let ll = app.show_live_loops;
        if fits_left(296.0, 63.0) {
            seg_group(ui, &rr, &[ll, !ll || !app.ll_full_width]);
            crate::widgets::paint_glyph(ui.painter(), rr[0].center(), crate::widgets::Glyph::LiveLoopsGrid, if ll { Color32::WHITE } else { Color32::from_gray(0xd8) });
            crate::widgets::paint_glyph(ui.painter(), rr[1].center(), crate::widgets::Glyph::TracksArea, Color32::WHITE);
            if ui.interact(rr[0], Id::new("tb_ll"), Sense::click()).on_hover_text(tx("Mostra/nascondi griglia Live Loops (Alt+L)", "Show/Hide Live Loops Grid (Option-L)")).clicked() {
                app.show_live_loops = !app.show_live_loops;
            }
            if ui.interact(rr[1], Id::new("tb_tracks"), Sense::click()).on_hover_text(tx("Mostra/nascondi area Tracce (Alt+N)", "Show/Hide Tracks Area (Option-N)")).clicked() && app.show_live_loops {
                app.ll_full_width = !app.ll_full_width;
            }
        }
        // Automazione (A) e Flex (Ctrl+F): segmenti 31 a +367/+399.
        let rr = [at(l + 367.0, 31.0), at(l + 399.0, 31.0)];
        if fits_left(367.0, 63.0) {
            seg_group(ui, &rr, &[app.show_automation, app.show_flex]);
            crate::widgets::paint_glyph(ui.painter(), rr[0].center(), crate::widgets::Glyph::AutoLane, Color32::WHITE);
            crate::widgets::paint_glyph(ui.painter(), rr[1].center(), crate::widgets::Glyph::FlexLocal, Color32::WHITE);
            if ui.interact(rr[0], Id::new("tb_auto"), Sense::click()).on_hover_text(tx("Mostra/nascondi automazione (A)", "Show/Hide Automation (A)")).clicked() {
                app.show_automation = !app.show_automation;
            }
            if ui.interact(rr[1], Id::new("tb_flex"), Sense::click()).on_hover_text(tx("Mostra/nascondi Flex (Ctrl+F)", "Show/Hide Flex (Command-F)")).clicked() {
                app.show_flex = !app.show_flex;
            }
        }
        // Segui testina di riproduzione (37 a +437).
        let fr = at(l + 437.0, 37.0);
        if fits_left(437.0, 37.0) {
            seg_group(ui, &[fr], &[app.follow_playhead]);
            crate::widgets::paint_glyph(ui.painter(), fr.center(), crate::widgets::Glyph::FollowPlayhead, Color32::WHITE);
            if ui.interact(fr, Id::new("tb_follow"), Sense::click()).on_hover_text(tx("Segui testina di riproduzione (`)", "Catch Playhead (`)")).clicked() {
                app.follow_playhead = !app.follow_playhead;
            }
        }
        // Strumenti «Clic sinistro» e «Comando-clic»: gruppo 87 centrato nell'area (AX 1355…1442).
        let tr = [at(tools_x + 1.0, 42.0), at(tools_x + 44.0, 42.0)];
        if tools_fit {
            seg_group(ui, &tr, &[false, false]);
            ui.scope_builder(UiBuilder::new().max_rect(tr[0]), |ui| {
                tool_picker(ui, &mut app.tool, &Tool::TIMELINE, tx("Strumento “Clic sinistro”", "Left-click Tool"));
            });
            ui.scope_builder(UiBuilder::new().max_rect(tr[1]), |ui| {
                if tool_picker(ui, &mut app.cmd_tool, &Tool::TIMELINE, tx("Strumento “Comando-clic”", "Command-click Tool")) {
                    app.editing.cmd_tool = app.cmd_tool.id().to_string();
                    crate::settings::set_editing(&app.editing);
                }
            });
        }
        // A destra (x dal bordo destro): con spazio sufficiente «Allinea:» e «Trascina:» stanno
        // nella barra; altrimenti si raccolgono nel menu «…» (come nella 12.3).
        {
            match snapdrag_layout(left_end, r) {
                SnapDragLayout::Wide => {
                    let pw = at(r - 745.0, 31.0);
                    let snap_r = at(r - 712.0, 167.0);
                    let drag_r = at(r - 477.0, 194.0);
                    let lc = Color32::from_gray(0xa6);
                    ui.painter().text(pos2(r - 749.0, pw.center().y), Align2::RIGHT_CENTER, tx("Allinea:", "Snap:"), FontId::proportional(13.0), lc);
                    ui.painter().text(pos2(r - 481.0, drag_r.center().y), Align2::RIGHT_CENTER, tx("Trascina:", "Drag:"), FontId::proportional(13.0), lc);
                    // Pulsante On/Off dell'allineamento: blu acceso, separato dal menu (Logic 13).
                    seg_group(ui, &[pw], &[app.snap.on]);
                    crate::widgets::paint_glyph(ui.painter(), pw.center(), crate::widgets::Glyph::Power, Color32::WHITE);
                    if ui.interact(pw, Id::new("tb_snap_power"), Sense::click()).on_hover_text(tx("Allinea alla griglia (Ctrl+G)", "Snap to Grid (Ctrl+G)")).clicked() {
                        app.snap.on = !app.snap.on;
                    }
                    seg_group(ui, &[snap_r], &[false]);
                    seg_group(ui, &[drag_r], &[false]);
                    let text = app.snap.text();
                    let sresp = popup_button(ui, snap_r, &text, 40);
                    egui::Popup::menu(&sresp).show(|ui| crate::snap::menu_items(ui, &mut app.snap, &crate::snap::SnapValue::TRACKS, true));
                    let dresp = popup_button(ui, drag_r, app.drag_mode.label(), 41);
                    egui::Popup::menu(&dresp).show(|ui| crate::snap::drag_items(ui, &mut app.drag_mode));
                }
                SnapDragLayout::More => {
                    let mr = at(r - 319.0, 41.0);
                    seg_group(ui, &[mr], &[false]);
                    crate::widgets::paint_glyph(ui.painter(), mr.center() - vec2(8.0, 1.0), crate::widgets::Glyph::SnapMenu, Color32::WHITE);
                    crate::widgets::paint_glyph(ui.painter(), mr.center() + vec2(10.0, 0.0), crate::widgets::Glyph::ChevronDown, Color32::from_gray(0xb0));
                    let mresp = ui.interact(mr, Id::new("tb_snapdrag"), Sense::click()).on_hover_text(tx("Allinea e Trascina", "Snap and Drag"));
                    egui::Popup::menu(&mresp).show(|ui| {
                        ui.add_enabled(false, egui::Label::new(tx("Allinea:", "Snap:")));
                        crate::snap::menu_items(ui, &mut app.snap, &crate::snap::SnapValue::TRACKS, true);
                        ui.separator();
                        ui.add_enabled(false, egui::Label::new(tx("Trascina:", "Drag:")));
                        crate::snap::drag_items(ui, &mut app.drag_mode);
                    });
                }
                SnapDragLayout::Hidden => {}
            }
            // Zoom forma d'onda (35 a −275).
            if fits_right(275.0) {
                let wr = at(r - 275.0, 35.0);
                seg_group(ui, &[wr], &[app.arr.waveform_zoom]);
                crate::widgets::paint_glyph(ui.painter(), wr.center(), crate::widgets::Glyph::WaveZoom, Color32::WHITE);
                let wresp = ui.interact(wr, Id::new("tb_wz"), Sense::click_and_drag()).on_hover_text(tx("Zoom forma d’onda", "Waveform Zoom"));
                waveform_zoom_button(app, ui, &wresp);
            }
            // Zoom verticale/orizzontale automatico (31 + 32 a −232).
            let zr = [at(r - 232.0, 31.0), at(r - 201.0, 32.0)];
            if fits_right(232.0) {
                seg_group(ui, &zr, &[app.arr.auto_zoom_v, app.arr.auto_zoom]);
                crate::widgets::paint_glyph(ui.painter(), zr[0].center(), crate::widgets::Glyph::AutoZoomV, Color32::WHITE);
                crate::widgets::paint_glyph(ui.painter(), zr[1].center(), crate::widgets::Glyph::AutoZoomH, Color32::WHITE);
                if ui.interact(zr[0], Id::new("tb_azv"), Sense::click()).on_hover_text(tx("Zoom verticale automatico", "Vertical Auto Zoom")).clicked() {
                    app.arr.auto_zoom_v = !app.arr.auto_zoom_v;
                }
                if ui.interact(zr[1], Id::new("tb_azh"), Sense::click()).on_hover_text(tx("Zoom orizzontale automatico", "Horizontal Auto Zoom")).clicked() {
                    app.arr.auto_zoom = !app.arr.auto_zoom;
                }
            }
            // Cursori di zoom nel riquadro scuro #1e1e1e (−161…−10), divisorio a −84.
            if fits_right(161.0) {
                let zbox = Rect::from_min_max(pos2(r - 161.0, y), pos2(r - 10.0, y + 24.0));
                ui.painter().rect_filled(zbox, CornerRadius::same(7), Color32::from_rgb(0x1e, 0x1e, 0x1e));
                ui.painter().line_segment([pos2(r - 84.0 + 0.5, y + 5.0), pos2(r - 84.0 + 0.5, y + 19.0)], Stroke::new(1.0, Color32::from_rgb(0x3a, 0x3a, 0x3a)));
                crate::widgets::paint_glyph(ui.painter(), pos2(r - 151.0, y + 12.0), crate::widgets::Glyph::ArrowsV, Color32::from_gray(0xe0));
                crate::widgets::paint_glyph(ui.painter(), pos2(r - 75.0, y + 12.0), crate::widgets::Glyph::ArrowsH, Color32::from_gray(0xe0));
                let vz = Rect::from_min_size(pos2(r - 141.0, y), vec2(50.0, 24.0));
                let hz = Rect::from_min_size(pos2(r - 66.0, y), vec2(51.0, 24.0));
                let mut fv = ((app.track_height - 36.0) / (120.0 - 36.0)).clamp(0.0, 1.0);
                if zoom_slider(ui, vz, &mut fv, "tb_vz").on_hover_text(tx("Zoom verticale", "Vertical Zoom")).changed() {
                    app.track_height = 36.0 + fv * (120.0 - 36.0);
                }
                let (lo, hi) = (4f32.ln(), MAX_PX_PER_BEAT.ln());
                let mut fh = ((app.px_per_beat.ln() - lo) / (hi - lo)).clamp(0.0, 1.0);
                if zoom_slider(ui, hz, &mut fh, "tb_hz").on_hover_text(tx("Zoom orizzontale (anche Ctrl+rotella)", "Horizontal Zoom (also Command-scroll)")).changed() {
                    app.px_per_beat = (lo + fh * (hi - lo)).exp();
                }
            }
        }
    }

    // --- Righello -----------------------------------------------------------
    let rh = RULER_H + if app.arr.secondary_ruler { SEC_RULER_H } else { 0.0 };
    let top = Rect::from_min_size(pos2(full.left(), toolbar.bottom()), vec2(full.width(), rh));
    let head_top = Rect::from_min_max(top.min, pos2(lanes_left, top.bottom()));
    // PNG base: fascia sopra le intestazioni #474747 (come la barra dei menu locali).
    ui.painter().rect_filled(head_top, 0.0, theme::PANEL);
    // PNG 1:1: la barra locale finisce a 123, la riga 124 è il divisorio (#3f3f3f sopra le
    // intestazioni, #2d2d2d sopra il righello), poi la zona del ciclo 125…142, linea 143, scala
    // 144…161 (prima il divisorio stava a 123 e la zona dei numeri era alta 1 pt di più).
    // Logic 13: riga 127 #191919 sopra le intestazioni, #0d0d0d sopra il righello.
    ui.painter().line_segment([pos2(head_top.left(), head_top.top() + 0.5), pos2(head_top.right(), head_top.top() + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x19, 0x19, 0x19)));
    // Sopra le intestazioni: nuove tracce, duplica, solo/nascondi e il pulsante delle tracce globali.
    // AX: «Aggiungi tracce» [+9, +8, 35×23], «Nuova traccia con impostazioni duplicate» [+52],
    // «Tracce globali» [+281]; pulsanti #585858 arrotondati.
    // Logic 13: pulsanti 35×25 #373737 raggio 7 a +9/+52, y +9 (AX 35×28 a y 134).
    ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(head_top.min + vec2(9.0, 9.0), vec2(head_top.width() - 9.0, 25.0))), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.spacing_mut().button_padding = vec2(0.0, 0.0);
            ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::from_gray(0x37);
            ui.visuals_mut().widgets.inactive.corner_radius = CornerRadius::same(7);
            ui.visuals_mut().widgets.hovered.corner_radius = CornerRadius::same(7);
            ui.visuals_mut().widgets.active.corner_radius = CornerRadius::same(7);
            let nt = app.keys.text(crate::keys::Action::NewTracks);
            if ui
                .add_sized(vec2(35.0, 25.0), egui::Button::new(egui::RichText::new("+").size(16.0)))
                .on_hover_text(engine::tf!(
                    "Nuove tracce ({nt}); Alt+Shift+clic: traccia vuota dello stesso tipo, Ctrl+Shift+clic: del tipo opposto",
                    "New Tracks ({nt}); Option-Shift-click: empty track of the same type, Shift-Command-click: opposite type"
                ))
                .clicked()
            {
                let m = ui.input(|i| i.modifiers);
                if m.shift && m.alt {
                    app.new_empty_track(false);
                } else if m.shift && m.command {
                    app.new_empty_track(true);
                } else {
                    app.open_new_tracks();
                }
            }
            let dt = app.keys.text(crate::keys::Action::DuplicateTrack);
            let db = ui.add_sized(vec2(35.0, 25.0), crate::theme::btnw(ui, "")).on_hover_text(engine::tf!("Nuova traccia con impostazioni duplicate ({dt})", "New Track With Duplicate Setting ({dt})"));
            {
                // Icona: due riquadri sovrapposti (disegnata, così non dipende dai font).
                let c = db.rect.center();
                let st = Stroke::new(1.2, theme::TEXT);
                ui.painter().rect_stroke(Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(7.0, 7.0)), 1.0, st, StrokeKind::Middle);
                ui.painter().rect_filled(Rect::from_center_size(c + vec2(1.5, -1.5), vec2(7.0, 7.0)), 1.0, Color32::from_gray(0x37));
                ui.painter().rect_stroke(Rect::from_center_size(c + vec2(1.5, -1.5), vec2(7.0, 7.0)), 1.0, st, StrokeKind::Middle);
            }
            if db.clicked() {
                let m = ui.input(|i| i.modifiers);
                let swap = app.dup_button_content;
                if m.shift {
                    app.duplicate_tracks(2);
                } else if m.alt != swap {
                    app.duplicate_tracks(1);
                } else {
                    app.duplicate_tracks(0);
                }
            }
            db.context_menu(|ui| {
                ui.label(egui::RichText::new(tx("Configura pulsante", "Configure Button")).size(10.5).color(theme::TEXT_DIM));
                if ui.radio(!app.dup_button_content, tx("Nuova traccia con impostazioni duplicate", "New Track With Duplicate Settings")).clicked() {
                    app.dup_button_content = false;
                    ui.close();
                }
                if ui.radio(app.dup_button_content, tx("Nuova traccia con impostazioni e contenuti duplicati", "New Track With Duplicate Settings and Content")).clicked() {
                    app.dup_button_content = true;
                    ui.close();
                }
            });
            // Clear/Recall Solo e Toggle Hide View compaiono quando servono, come in Logic.
            let any_solo = app.project.any_solo();
            if any_solo || !app.solo_recall.is_empty() {
                let r = ui
                    .add(egui::Button::new(egui::RichText::new("S").color(if any_solo { Color32::BLACK } else { theme::TEXT })).fill(if any_solo { theme::SOLO } else { Color32::from_gray(60) }))
                    .on_hover_text(tx("Cancella/richiama solo", "Clear/Recall Solo"));
                if r.clicked() {
                    app.clear_recall_solo();
                }
            }
            if app.hide_view || app.project.tracks.iter().any(|t| t.hidden) {
                let fill = if app.hide_view { Color32::from_rgb(0x56, 0xc8, 0x6a) } else { Color32::from_rgb(0xf0, 0x9a, 0x3a) };
                if ui.add(crate::theme::btnw(ui, egui::RichText::new("H").color(Color32::BLACK)).fill(fill)).on_hover_text(tx("Mostra/nascondi tracce nascoste (H)", "Toggle Hide View (H)")).clicked() {
                    app.hide_view = !app.hide_view;
                }
            }
            // Pulsante Tracce globali in alto a destra dell'area delle intestazioni (come in Logic).
            let used = ui.min_rect().width();
            ui.add_space((header_w - 44.0 - 9.0 - used - 8.0).max(4.0));
            let gb = crate::widgets::glyph_button(ui, if app.show_global { crate::widgets::Glyph::GlobalTracksUp } else { crate::widgets::Glyph::GlobalTracks }, app.show_global, vec2(35.0, 23.0)).on_hover_text(tx("Mostra/nascondi Tracce globali (G)", "Show/Hide Global Tracks (G)"));
            if gb.clicked() {
                app.show_global = !app.show_global;
            }
        });
    });
    let ruler = Rect::from_min_max(pos2(lanes_left, top.top()), pos2(top.right(), top.top() + RULER_H));
    ruler_ui(app, ui, ruler, view, tpb);
    if app.arr.secondary_ruler {
        time_ruler(app, ui, Rect::from_min_max(pos2(lanes_left, ruler.bottom()), top.max), view);
    }

    // --- Tracce globali -------------------------------------------------
    let mut y = top.bottom();
    // Righello selezione (Vista > Righello selezione): striscia sotto il righello per fare una
    // selezione a cornice su tutte le tracce.
    if app.arr.marquee_ruler {
        let strip = Rect::from_min_max(pos2(lanes_left, y), pos2(full.right(), y + 8.0));
        ui.painter().rect_filled(Rect::from_min_max(pos2(full.left(), y), strip.max), 0.0, Color32::from_gray(30));
        if let Some(m) = &app.marquee {
            let r = Rect::from_min_max(pos2(view.x(m.start as f64).max(strip.left()), strip.top() + 1.0), pos2(view.x(m.end as f64).min(strip.right()), strip.bottom() - 1.0));
            if r.width() > 0.0 {
                ui.painter().rect_filled(r, 1.0, Color32::from_rgba_unmultiplied(220, 220, 220, 160));
            }
        }
        let resp = ui.interact(strip, Id::unique("marquee_ruler"), Sense::click_and_drag()).on_hover_text(tx("Righello selezione: trascina per selezionare su tutte le tracce", "Marquee ruler: drag to select across all tracks"));
        let mr_id = Id::unique("marquee_ruler_start");
        if resp.drag_started() {
            if let Some(p) = resp.interact_pointer_pos() {
                let t = snap_tick(app, view, view.tick(p.x));
                ui.data_mut(|d| d.insert_temp(mr_id, t));
            }
        }
        if resp.dragged() {
            if let (Some(p), Some(a)) = (resp.interact_pointer_pos(), ui.data(|d| d.get_temp::<u64>(mr_id))) {
                let b = snap_tick(app, view, view.tick(p.x));
                let (s0, s1) = (a.min(b), a.max(b));
                if s1 > s0 {
                    let tracks = app.project.tracks.iter().map(|t| t.id).collect();
                    app.marquee = Some(crate::app::MarqueeSel { start: s0, end: s1, tracks });
                }
            }
        }
        resp.context_menu(|ui| {
            if crate::theme::btn(ui, tx("Imposta localizzatori sulla selezione e abilita ciclo", "Set Locators by Selection and Enable Cycle")).clicked() {
                if let Some(m) = &app.marquee {
                    app.project.loop_start = m.start;
                    app.project.loop_end = m.end;
                    app.project.loop_enabled = true;
                }
                ui.close();
            }
            if crate::theme::btn(ui, tx("Dividi regioni ai localizzatori o alla selezione", "Split Regions/Events at Locators or Marquee Selection")).clicked() {
                app.run_arrange(crate::keys::Action::SplitByLocators);
                ui.close();
            }
        });
        y += 8.0;
    }
    if app.show_global {
        y = global_rows(app, ui, full, lanes_left, y, view, tpb, 0);
    }

    // --- Tracce -----------------------------------------------------------
    let body = Rect::from_min_max(pos2(full.left(), y), pos2(full.right(), full.bottom() - SCROLL_H));
    // Zoom automatico verticale: tutte le tracce visibili senza spazio vuoto.
    auto_zoom_v(app, body.height());
    let mut row_rects: Vec<(u64, Rect)> = Vec::new();
    let mut lanes_clip = Rect::NOTHING;
    ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
        let mut sa = egui::ScrollArea::vertical().id_salt("tracks").auto_shrink([false, false]);
        // Strumento Zoom: lo scorrimento verticale che porta in cima la zona ingrandita.
        if let Some(v) = app.zoom_vscroll_set.take() {
            sa = sa.vertical_scroll_offset(v);
        }
        let out = sa.show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let n = app.project.tracks.len();
            // Righe posizionate a mano: i controlli interni (intestazione, corsia, automazione) usano
            // un'interfaccia figlia, così non spostano il cursore del layout e le righe non si
            // sovrappongono quando cambia l'altezza delle tracce.
            let left0 = ui.max_rect().left();
            let top0 = ui.cursor().top();
            let mut y = top0;
            for i in 0..n {
                if i >= app.project.tracks.len() || !app.track_visible(&app.project.tracks[i]) {
                    continue;
                }
                // Con l'automazione visibile l'intestazione ha una riga in più (modo e parametro).
                let th = app.track_height * app.project.tracks[i].zoom + if app.show_automation { crate::automation::AUTO_ROW_H } else { 0.0 };
                // Cartelle take aperte: le corsie delle take sotto la riga.
                let takes_h = crate::takes_ui::lanes_height(app, i);
                let rect = Rect::from_min_size(pos2(left0, y), vec2(body.width(), th));
                let takes_rect = Rect::from_min_size(pos2(lanes_left, y + th), vec2(body.right() - lanes_left, takes_h));
                y += th + takes_h;
                let id = app.project.tracks[i].id;
                if app.reveal_track == Some(id) {
                    ui.scroll_to_rect(rect, None);
                    app.reveal_track = None;
                }
                row_rects.push((id, rect));
                let head = Rect::from_min_max(rect.min, pos2(heads_right, rect.bottom()));
                let lane = Rect::from_min_max(pos2(lanes_left, rect.top()), rect.max);
                let mut row_ui = ui.new_child(UiBuilder::new().max_rect(rect));
                crate::trackhdr::header(app, &mut row_ui, i, head);
                if grid_w > 0.0 {
                    let cells = Rect::from_min_max(pos2(heads_right, rect.top()), pos2(lanes_left, rect.top() + app.track_height * app.project.tracks[i].zoom));
                    let color = theme::track_color(app.project.tracks[i].color);
                    crate::liveloops::row_cells(app, &mut row_ui, cells, id, color);
                }
                lane_ui(app, &mut row_ui, i, lane, view, tpb);
                // Traccia con le celle Live Loops attive: le sue regioni sono disattivate (grigie),
                // anche dopo lo stop della cella, finché non si usa Attivazione traccia.
                if app.ll_cells_active.contains(&id) {
                    row_ui.painter().rect_filled(lane, 0.0, Color32::from_rgba_unmultiplied(40, 40, 42, 170));
                }
                if takes_h > 0.0 {
                    let mut tui = ui.new_child(UiBuilder::new().max_rect(takes_rect));
                    crate::takes_ui::lanes(app, &mut tui, i, takes_rect, view);
                    ui.painter().rect_filled(Rect::from_min_max(pos2(left0, takes_rect.top()), pos2(lanes_left, takes_rect.bottom())), 0.0, theme::PANEL_DARK);
                }
                if app.show_automation && i < app.project.tracks.len() {
                    crate::automation::header_controls(app, &mut row_ui, i, head);
                    crate::automation::lane(app, &mut row_ui, i, lane, view);
                }
            }
            // Traccia ▸ Mostra traccia uscita: Stereo Out e Master in fondo all'elenco.
            if app.show_output_track {
                y = crate::outtrack::rows(app, ui, left0, y, body.width(), heads_right, lanes_left, view);
            }
            if y > top0 {
                ui.allocate_rect(Rect::from_min_max(pos2(left0, top0), pos2(left0 + body.width(), y)), Sense::hover());
            }
            // Spazio vuoto sotto le tracce.
            let rest = ui.available_rect_before_wrap();
            let h = (body.bottom() - rest.top()).max(40.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(body.width(), h), Sense::click());
            let lane = Rect::from_min_max(pos2(lanes_left, rect.top()), rect.max);
            ui.painter().rect_filled(lane, 0.0, theme::BG);
            // PNG: sotto le intestazioni il fondo è #575757 (come un'intestazione non selezionata)
            // e sotto le corsie non c'è griglia.
            ui.painter().rect_filled(Rect::from_min_max(rect.min, pos2(lanes_left, rect.bottom())), 0.0, theme::TRACK_HDR);
            // Clic destro: menu delle intestazioni o dell'area tracce, come in Logic.
            let on_headers = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| p.x < lanes_left);
            resp.context_menu(|ui| {
                if on_headers {
                    crate::trackmenu::empty_header_menu(app, ui);
                } else {
                    crate::trackmenu::lanes_menu(app, ui, None);
                }
            });
            if resp.double_clicked() {
                // Dentro una cartella il doppio clic sullo sfondo sale di livello, come in Logic.
                if !app.leave_folder() {
                    app.open_new_tracks();
                }
            }
            if resp.clicked() {
                app.clear_region_selection();
            }
        });
        lanes_clip = Rect::from_min_max(pos2(lanes_left, out.inner_rect.top()), out.inner_rect.max);
        app.zoom_vbody = (out.inner_rect.top(), out.inner_rect.height(), out.state.offset().y);
    });
    // Ombre del PNG 1:1: 3 righe sotto il righello (su intestazioni e corsie) e 3 colonne a destra
    // delle intestazioni; il colore sotto diventa ×0,67, ×0,80, ×0,93 (#737373 → #4d/#5c/#6b,
    // #353535 → #23/#2a/#31).
    paint_edge_shadows(ui.painter(), body, lanes_left);

    // Bordo tra intestazioni e corsie: trascina per cambiare la larghezza delle intestazioni.
    let edge = Rect::from_min_max(pos2(lanes_left - 3.0, body.top()), pos2(lanes_left + 2.0, body.bottom()));
    let er = ui.interact(edge, Id::unique("header_edge"), Sense::drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
    if er.dragged() {
        app.project.settings.header.width = (header_w + er.drag_delta().x).clamp(140.0, 480.0);
    }
    // Riordino delle tracce trascinando l'intestazione (Alt: copia con lo stesso channel strip).
    if let Some(hd) = app.header_drag.clone() {
        let p = ui.ctx().pointer_latest_pos();
        let target = p.and_then(|p| row_rects.iter().position(|(_, r)| p.y < r.center().y).map(|k| (k, row_rects[k].1.top())).or_else(|| row_rects.last().map(|(_, r)| (row_rects.len(), r.bottom()))));
        if let Some((_, y)) = target {
            ui.painter().line_segment([pos2(full.left(), y), pos2(lanes_left + 200.0, y)], Stroke::new(2.0, theme::ACCENT));
        }
        if ui.input(|i| !i.pointer.primary_down()) {
            app.header_drag = None;
            if let Some((k, _)) = target {
                let before = row_rects.get(k).map(|(t, _)| *t);
                app.move_track(hd.track, before, hd.copy);
            }
        }
    }

    // B-064: testo guida nello spazio libero sotto le tracce quando un browser è aperto.
    if app.show_browser {
        let bottom = row_rects.iter().map(|(_, r)| r.bottom()).fold(lanes_clip.top(), f32::max);
        if lanes_clip.bottom() - bottom > 40.0 {
            let msg = if app.browser.tab == 2 {
                tx("Trascina i loop qui per creare delle tracce strumento", "Drag loops here to create software instrument tracks")
            } else {
                tx("Trascina i file audio qui per creare delle tracce audio", "Drag audio files here to create audio tracks")
            };
            let c = pos2((lanes_left + lanes_clip.right()) / 2.0, (bottom + lanes_clip.bottom()) / 2.0);
            ui.painter().with_clip_rect(lanes_clip).text(c, Align2::CENTER_CENTER, msg, FontId::proportional(14.0), theme::TEXT_DIM);
        }
    }

    // File trascinati da Esplora risorse: traccia e posizione di destinazione.
    let (hovering, dropping) = ui.input(|i| (!i.raw.hovered_files.is_empty(), !i.raw.dropped_files.is_empty()));
    if hovering || dropping {
        app.drop_target = None;
        if let Some(p) = ui.ctx().pointer_latest_pos().filter(|p| p.x >= lanes_left && lanes_clip.contains(*p)) {
            let at = snap_f(&app.project, app.tstep(view.ppt), view.tick(p.x).max(0.0));
            let row = row_rects.iter().find(|(_, r)| r.y_range().contains(p.y));
            let track = row.map(|(t, _)| *t).filter(|t| app.project.track(*t).is_some_and(|t| t.is_audio()));
            app.drop_target = Some((track, at));
            if hovering {
                let x = view.x(at as f64);
                let yr = row.map(|(_, r)| r.y_range()).unwrap_or(lanes_clip.y_range());
                ui.painter().rect_filled(Rect::from_x_y_ranges(x..=(x + 120.0).min(full.right()), yr), 2.0, theme::ACCENT.gamma_multiply(0.25));
                ui.painter().line_segment([pos2(x, yr.min), pos2(x, yr.max)], Stroke::new(2.0, theme::ACCENT));
            }
        }
        if hovering {
            let msg = if app.drop_target.is_some_and(|t| t.0.is_some()) {
                tx("Rilascia per importare sulla traccia audio", "Drop to import onto the audio track")
            } else {
                tx("Rilascia per importare su una nuova traccia audio", "Drop to import onto a new audio track")
            };
            ui.painter().text(pos2(lanes_left + 12.0, lanes_clip.top() + 12.0), Align2::LEFT_TOP, msg, FontId::proportional(13.0), Color32::WHITE);
        }
    }

    // Trascinamento dal Browser: file o loop nell'area delle tracce.
    if let Some(drop) = egui::DragAndDrop::payload::<crate::browser::BrowserDrop>(ui.ctx()) {
        if let Some(p) = ui.ctx().pointer_latest_pos() {
            let name = drop.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let fg = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("browser_drag")));
            fg.text(p + vec2(14.0, 4.0), Align2::LEFT_TOP, name, FontId::proportional(12.0), Color32::WHITE);
            let inside = p.x >= lanes_left && lanes_clip.contains(p);
            let row = row_rects.iter().find(|(_, r)| r.y_range().contains(p.y)).copied();
            let at = snap_f(&app.project, app.tstep(view.ppt), view.tick(p.x).max(0.0));
            if inside {
                let x = view.x(at as f64);
                let yr = row.map(|(_, r)| r.y_range()).unwrap_or(lanes_clip.y_range());
                ui.painter().line_segment([pos2(x, yr.min), pos2(x, yr.max)], Stroke::new(2.0, theme::ACCENT));
            }
            if ui.input(|i| i.pointer.any_released()) {
                if let Some(d) = egui::DragAndDrop::take_payload::<crate::browser::BrowserDrop>(ui.ctx()) {
                    if inside {
                        if let Some(e) = d.entry.clone() {
                            // Loop della libreria: va sulla traccia del tipo giusto (o su una nuova).
                            let track = row.map(|(t, _)| t).filter(|t| app.project.track(*t).is_some_and(|x| x.frozen.is_none() && x.is_audio() == (e.kind == crate::looplib::LoopKind::Audio)));
                            let (pk, al) = (app.loopb.play_key, app.loopb.auto_level);
                            app.add_loop(&e, track, at, pk, al);
                        } else {
                            let track = row.map(|(t, _)| t).filter(|t| app.project.track(*t).is_some_and(|x| x.is_audio() && x.frozen.is_none()));
                            app.import_audio_files_ext(&[d.path.clone()], track, at, d.bpm);
                        }
                    }
                }
            }
        }
    }

    // Spostamento verticale di una singola regione tra le tracce.
    if let DragState::Move { region, others, .. } = &app.timeline_drag {
        if others.is_empty() {
            let region = *region;
            if let Some(p) = ui.ctx().pointer_interact_pos() {
                if let Some((target, _)) = row_rects.iter().find(|(_, r)| r.y_range().contains(p.y)) {
                    move_region_to_track(app, region, *target);
                }
            }
        }
    }

    // Selezione a riquadro.
    match app.timeline_drag.clone() {
        DragState::Marquee { start } => {
            if let Some(p) = ui.ctx().pointer_latest_pos() {
                let r = Rect::from_two_pos(start, p);
                ui.painter().rect_filled(r, 0.0, theme::ACCENT.gamma_multiply(0.12));
                ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
            }
        }
        DragState::MarqueeDone { a, b } => {
            let m = Rect::from_two_pos(a, b);
            let shift = ui.input(|i| i.modifiers.shift);
            if !shift {
                app.clear_region_selection();
            }
            for (tid, row) in &row_rects {
                if !row.intersects(m) {
                    continue;
                }
                let lane = Rect::from_min_max(pos2(lanes_left, row.top()), row.max);
                let ids: Vec<u64> = app.project.track(*tid).map(|t| t.regions.iter().filter(|r| region_rect(r, lane, view).intersects(m)).map(|r| r.id).collect()).unwrap_or_default();
                for rid in ids {
                    if !app.is_region_selected(rid) {
                        app.toggle_region_selection(*tid, rid);
                    }
                }
            }
            app.timeline_drag = DragState::None;
        }
        _ => {}
    }

    // Strumento Selezione: intervallo di tempo sulle tracce attraversate.
    if let DragState::Range { t0, y0 } = app.timeline_drag {
        if let Some(p) = ui.ctx().pointer_latest_pos() {
            let (a, b) = (snap_r(&app.project, app.tstep(view.ppt), t0), snap_r(&app.project, app.tstep(view.ppt), view.tick(p.x)));
            let (ya, yb) = (y0.min(p.y), y0.max(p.y));
            let tracks: Vec<u64> = row_rects.iter().filter(|(_, r)| r.bottom() > ya && r.top() < yb.max(ya + 1.0)).map(|(t, _)| *t).collect();
            if a != b && !tracks.is_empty() {
                app.marquee = Some(crate::app::MarqueeSel { start: a.min(b), end: a.max(b), tracks });
            }
        }
    }
    if let Some(m) = &app.marquee {
        let (x0, x1) = (view.x(m.start as f64), view.x(m.end as f64));
        for (t, row) in &row_rects {
            if m.tracks.contains(t) {
                let r = Rect::from_min_max(pos2(x0.max(lanes_left), row.top() + 1.0), pos2(x1, row.bottom() - 1.0)).intersect(lanes_clip);
                ui.painter().rect_filled(r, 0.0, Color32::from_white_alpha(46));
                ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_white_alpha(140)), StrokeKind::Inside);
            }
        }
    }

    // Live Loops: legenda sopra la griglia, fondo sotto l'ultima traccia, attivazioni scena in
    // basso (44 pt) e barra di scorrimento della griglia; bordo azzurro con il fuoco.
    if grid_w > 0.0 {
        let gtop = Rect::from_min_max(pos2(heads_right, top.top()), pos2(lanes_left, top.bottom()));
        crate::liveloops::side_top(app, ui, gtop);
        // AX: attivazioni da 841 a 885 e barra di scorrimento della griglia da 17 pt fino al fondo.
        let tb = full.bottom() - 15.0;
        let trig = Rect::from_min_max(pos2(heads_right, tb - crate::liveloops::TRIG_H), pos2(lanes_left, tb));
        let last = row_rects.last().map(|(_, r)| r.bottom()).unwrap_or(body.top()).max(body.top());
        let below = Rect::from_min_max(pos2(heads_right, last), pos2(lanes_left, trig.top()));
        crate::liveloops::below_rows(ui, below);
        app.ll.below = (below.height() > 0.0).then_some(below);
        app.ll.tl_geo = Some((Rect::from_min_max(pos2(lanes_left, body.top()), full.max), row_rects.clone(), view));
        crate::liveloops::scene_triggers(app, ui, trig);
        crate::llops::drag_frame(app, ui);
        let area = Rect::from_min_max(gtop.min, pos2(lanes_left, full.bottom()));
        if let Some(pp) = ui.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }) {
            // La barra dei menu locali non cambia il fuoco (i suoi menu seguono l'area attiva).
            if Rect::from_min_max(pos2(full.left(), toolbar.bottom()), full.max).contains(pp) {
                app.ll.focus = area.contains(pp);
            }
        }
        // Rotella sulla griglia: scorrimento orizzontale delle scene (Maiusc o rotella orizzontale).
        if ui.rect_contains_pointer(area) {
            let (d, shift) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers.shift));
            let dx = if shift { d.x + d.y } else { d.x };
            if dx != 0.0 {
                app.ll.sx = (app.ll.sx - dx).max(0.0);
            }
        }
        // Linea d'ombra fra intestazioni e griglia (PNG: colonna 563 scura su tutta l'altezza).
        ui.painter().vline(area.left() + 1.5, area.y_range(), Stroke::new(1.0, Color32::from_black_alpha(130)));
        if app.ll.focus {
            ui.painter().rect_stroke(area.expand(1.0), 0.0, Stroke::new(2.0, crate::editorparity::chrome::FOCUS), StrokeKind::Inside);
        }
    } else {
        app.ll.focus = false;
    }
    // Barra di scorrimento orizzontale.
    let sb = Rect::from_min_max(pos2(lanes_left, full.bottom() - SCROLL_H), full.max);
    ui.painter().rect_filled(Rect::from_min_max(pos2(full.left(), sb.top()), pos2(lanes_left, sb.bottom())), 0.0, theme::PANEL_DARK);
    hscrollbar(ui, sb, Id::unique("tl_hscroll"), &mut app.scroll_x, content_px, lanes_w);
    if grid_w > 0.0 {
        let gsb = Rect::from_min_max(pos2(heads_right, full.bottom() - 15.0), pos2(lanes_left, full.bottom()));
        crate::liveloops::grid_scrollbar(app, ui, gsb);
    }

    // Rotella: Ctrl = zoom; Shift (o sul righello/tracce globali/barra) = scorrimento orizzontale.
    if let Some(h) = ui.ctx().pointer_hover_pos() {
        let over_lanes = lanes_clip.contains(h);
        let over_top = Rect::from_min_max(pos2(lanes_left, top.top()), pos2(full.right(), y)).contains(h) || sb.contains(h);
        if over_lanes || over_top {
            let (zoom, scroll, shift) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta(), i.modifiers.shift));
            if (zoom - 1.0).abs() > 1e-4 {
                let tick = view.tick(h.x);
                app.px_per_beat = (app.px_per_beat * zoom).clamp(4.0, MAX_PX_PER_BEAT);
                let ppt = app.px_per_beat / PPQ as f32;
                app.scroll_x = (tick as f32 * ppt - (h.x - lanes_left)).max(0.0);
            } else {
                let mut dx = scroll.x;
                if dx == 0.0 && (shift || over_top) {
                    dx = scroll.y;
                }
                if dx != 0.0 {
                    app.scroll_x = (app.scroll_x - dx).max(0.0);
                    // Scorrere a mano durante la riproduzione disattiva il Catch, come in Logic.
                    if app.playing() {
                        app.follow_playhead = false;
                    }
                }
            }
        }
    }

    // Ombreggiatura del ciclo sulle tracce.
    if app.project.loop_enabled {
        let (a, b) = (view.x(app.project.loop_start as f64), view.x(app.project.loop_end as f64));
        let r = Rect::from_x_y_ranges(a.max(lanes_left)..=b.min(full.right()), lanes_clip.y_range());
        if r.width() > 0.0 {
            ui.painter().rect_filled(r, 0.0, theme::CYCLE.gamma_multiply(0.05));
        }
    }
    // Fine del brano.
    let ex = view.x(app.project.song_end as f64);
    if ex >= lanes_left && ex <= full.right() {
        ui.painter().line_segment([pos2(ex, ruler.top()), pos2(ex, lanes_clip.bottom().max(ruler.bottom()))], Stroke::new(1.0, Color32::from_rgb(200, 80, 80).gamma_multiply(0.6)));
    }
    // Guida di allineamento (bordo della regione trascinata allineato a un'altra regione).
    if let Some(t) = app.align_guide.take() {
        let gx = view.x(t as f64);
        if gx >= lanes_left && gx <= full.right() {
            ui.painter().line_segment([pos2(gx, ruler.bottom()), pos2(gx, lanes_clip.bottom())], Stroke::new(1.0, Color32::from_rgb(0xf5, 0xd0, 0x40)));
        }
    }
    // Cursore di riproduzione sopra a tutto.
    let x = view.x(pos);
    if x >= lanes_left && x <= full.right() {
        // Logic 13: linea bianca di 1 pt con i bordi #0d0d0d dalla scala in giù; maniglia grigia a
        // scudo 14×18 (#7a7a7a, bordo #8b8b8b) nella scala del righello (PNG 565…579 × 149…166).
        let p = ui.painter();
        let x = x.round() + 0.5;
        let top = ruler.top() + CYCLE_H + 2.0;
        let bot = lanes_clip.bottom().max(ruler.bottom());
        p.line_segment([pos2(x - 1.0, top), pos2(x - 1.0, bot)], Stroke::new(1.0, Color32::from_rgb(0x0d, 0x0d, 0x0d)));
        p.line_segment([pos2(x + 1.0, top), pos2(x + 1.0, bot)], Stroke::new(1.0, Color32::from_rgb(0x0d, 0x0d, 0x0d)));
        p.line_segment([pos2(x, top), pos2(x, bot)], Stroke::new(crate::prefs::playhead_width(1.0), theme::PLAYHEAD));
        let hy = top;
        let shield = vec![pos2(x - 7.0, hy + 3.0), pos2(x - 5.0, hy + 1.0), pos2(x + 5.0, hy + 1.0), pos2(x + 7.0, hy + 3.0), pos2(x + 7.0, hy + 12.0), pos2(x, hy + 18.0), pos2(x - 7.0, hy + 12.0)];
        p.add(egui::Shape::convex_polygon(shield, Color32::from_gray(0x7a), Stroke::new(1.0, Color32::from_gray(0x8b))));
        p.line_segment([pos2(x, hy + 2.0), pos2(x, hy + 17.0)], Stroke::new(1.0, Color32::WHITE));
    }
    // Marcatore di inizio del progetto: triangolo grigio nella zona del ciclo (PNG 563…570).
    {
        let mx = lanes_left + 1.0;
        let cy = ruler.top() + 1.0 + (CYCLE_H + 2.0) / 2.0;
        ui.painter().add(egui::Shape::convex_polygon(vec![pos2(mx, cy - 6.0), pos2(mx + 7.0, cy), pos2(mx, cy + 6.0)], Color32::from_gray(0x54), Stroke::NONE));
    }
}

/// Selettore dello strumento attivo (pulsanti in fila, icone disegnate).
pub fn tool_picker(ui: &mut Ui, tool: &mut Tool, tools: &[Tool], tip: &str) -> bool {
    // Menu a tendina con l'icona dello strumento attivo, come i due menu Strumenti di Logic.
    // Nella barra dei menu locali riempie il segmento (44×23 / 43×23 dell'AX), altrove 38×20.
    let sz = if ui.available_width() <= 60.0 { ui.available_size() } else { vec2(38.0, 20.0) };
    let (rect, resp) = ui.allocate_exact_size(sz, Sense::click());
    if sz.x < 40.0 {
        let bg = if resp.hovered() { Color32::from_gray(70) } else { Color32::from_gray(52) };
        ui.painter().rect_filled(rect, CornerRadius::same(3), bg);
    }
    // Pulsante premuto col menu aperto (PNG: #6d6b6b).
    if egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp)) {
        ui.painter().rect_filled(rect, CornerRadius::same(5), Color32::from_rgb(0x6d, 0x6b, 0x6b));
    }
    paint_tool_icon(ui.painter(), Rect::from_min_size(rect.min, vec2(rect.width() - 16.0, rect.height())), *tool, Color32::WHITE);
    crate::widgets::paint_glyph(ui.painter(), pos2(rect.right() - 11.0, rect.center().y), crate::widgets::Glyph::ChevronDown, Color32::from_gray(0xb0));
    let resp = resp.on_hover_text(engine::tf!("{}: {}", "{}: {}", tip, tool.label()));
    let mut changed = false;
    // Menu di macOS chiaro (PNG area_tracce_menu_strumenti_aperto: 285 pt di larghezza, voci
    // da 24 pt, fondo #c4c4c4 con il bordo chiaro, a 1 pt sotto il pulsante e allineato a sinistra).
    let (mw, mh) = tool_menu_size(tools.len());
    egui::Popup::menu(&resp)
        .anchor(resp.rect.translate(vec2(1.0, 0.0)))
        .align(egui::RectAlign::BOTTOM_START)
        .gap(1.0)
        .width(mw)
        .frame(egui::Frame::new().fill(TOOL_MENU_BG).stroke(Stroke::new(1.0, theme::MENU_BORDER)).corner_radius(10).inner_margin(egui::Margin { left: 0, right: 0, top: 6, bottom: 3 }))
        .show(|ui| {
        ui.set_min_size(vec2(mw, mh - 9.0));
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        for &t in tools {
            // Come il menu di Logic: segno di spunta, icona e nome dello strumento, testo scuro;
            // la voce sotto il mouse è blu con testo e icona bianchi.
            let (r, b) = ui.allocate_exact_size(vec2(mw, TOOL_MENU_ROW), Sense::click());
            let fg = if b.hovered() { Color32::WHITE } else { TOOL_MENU_FG };
            if b.hovered() {
                ui.painter().rect_filled(r.shrink2(vec2(5.0, 0.0)), 4.0, theme::MENU_HILITE);
            }
            if t == *tool {
                crate::widgets::paint_glyph(ui.painter(), r.left_center() + vec2(13.0, 0.0), crate::widgets::Glyph::Check, fg);
            }
            paint_tool_icon(ui.painter(), Rect::from_center_size(r.left_center() + vec2(33.0, 0.0), vec2(22.0, 22.0)), t, fg);
            ui.painter().text(r.left_center() + vec2(50.0, 0.0), Align2::LEFT_CENTER, t.label(), FontId::proportional(13.0), fg);
            if b.clicked() {
                *tool = t;
                changed = true;
                ui.close();
            }
        }
    });
    changed
}

/// Fondo, testo e altezza delle voci del menu Strumenti (PNG area_tracce_menu_strumenti_aperto).
/// Logic 13: menu scuro come gli altri (PNG area_tracce_menu_strumenti_aperto 13: #141414, testo #dbdbdb).
pub const TOOL_MENU_BG: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
pub const TOOL_MENU_FG: Color32 = Color32::from_rgb(0xdb, 0xdb, 0xdb);
pub const TOOL_MENU_ROW: f32 = 24.0;

/// Misure del menu Strumenti: 285 pt di larghezza, 6 + 24 × voci + 3 di altezza (17 voci = 417).
pub fn tool_menu_size(n: usize) -> (f32, f32) {
    (285.0, 9.0 + TOOL_MENU_ROW * n as f32)
}

/// Icona vettoriale di uno strumento (indipendente dai font disponibili).
pub fn paint_tool_icon(p: &egui::Painter, rect: Rect, t: Tool, col: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.4, col);
    match t {
        Tool::Pointer => {
            // Freccia del puntatore con la coda (PNG base_finestra_principale: 807…813 × 99…111).
            let t = c + vec2(-1.0, -6.5);
            p.add(egui::Shape::convex_polygon(vec![t, t + vec2(0.0, 9.5), t + vec2(2.3, 7.4), t + vec2(6.6, 6.8)], col, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(vec![t + vec2(1.8, 7.0), t + vec2(3.4, 6.6), t + vec2(5.4, 11.0), t + vec2(3.9, 11.7)], col, Stroke::NONE));
        }
        // Icone ridisegnate dal PNG area_tracce_menu_strumenti_aperto (riquadro di ~13 pt).
        Tool::Pencil => {
            p.line_segment([c + vec2(-4.8, 5.0), c + vec2(4.8, -5.0)], Stroke::new(1.6, col));
        }
        Tool::Eraser => {
            // Capsula inclinata a 45° con l'estremità in alto a sinistra piena.
            let d = vec2(0.7071, 0.7071);
            let n = vec2(-0.7071, 0.7071);
            let a = c - d * 4.2;
            let b = c + d * 4.2;
            let th = std::f32::consts::FRAC_PI_4;
            let half = std::f32::consts::FRAC_PI_2;
            let mut pts: Vec<Pos2> = Vec::new();
            for k in 0..=10 {
                let ang = th - half + k as f32 / 10.0 * std::f32::consts::PI;
                pts.push(b + vec2(ang.cos(), ang.sin()) * 2.9);
            }
            for k in 0..=10 {
                let ang = th + half + k as f32 / 10.0 * std::f32::consts::PI;
                pts.push(a + vec2(ang.cos(), ang.sin()) * 2.9);
            }
            p.add(egui::Shape::closed_line(pts, Stroke::new(1.3, col)));
            p.circle_filled(a, 2.9, col);
            p.line_segment([a + n * 2.9 + d * 1.4, a - n * 2.9 + d * 1.4], Stroke::new(1.3, col));
        }
        Tool::Text => {
            // Cursore a I con le grazie.
            p.line_segment([c + vec2(0.0, -6.0), c + vec2(0.0, 6.0)], Stroke::new(1.3, col));
            for y in [-6.3f32, 6.3] {
                p.line_segment([c + vec2(-2.6, y), c + vec2(2.6, y)], Stroke::new(1.2, col));
            }
        }
        Tool::Scissors => {
            // Anelli in alto, lame incrociate verso il basso.
            p.circle_stroke(c + vec2(-2.8, -4.0), 2.0, Stroke::new(1.2, col));
            p.circle_stroke(c + vec2(2.8, -4.0), 2.0, Stroke::new(1.2, col));
            p.line_segment([c + vec2(-1.8, -2.4), c + vec2(3.0, 6.0)], Stroke::new(1.5, col));
            p.line_segment([c + vec2(1.8, -2.4), c + vec2(-3.0, 6.0)], Stroke::new(1.5, col));
        }
        Tool::Glue => {
            // Etichetta: quadrato ruotato con l'occhiello in alto a sinistra.
            let q = c + vec2(1.0, 1.0);
            p.add(egui::Shape::closed_line(vec![q + vec2(0.0, -5.0), q + vec2(5.0, 0.0), q + vec2(0.0, 5.0), q + vec2(-5.0, 0.0)], Stroke::new(1.3, col)));
            p.circle_stroke(c + vec2(-4.6, -4.6), 1.4, Stroke::new(1.0, col));
            p.line_segment([c + vec2(-3.6, -3.6), c + vec2(-2.4, -2.4)], Stroke::new(1.0, col));
        }
        Tool::Mute => {
            p.text(c, Align2::CENTER_CENTER, "M", crate::newtrack::bold(13.0), col);
        }
        Tool::Zoom => {
            p.circle_stroke(c + vec2(-1.2, -1.2), 4.3, Stroke::new(1.4, col));
            p.line_segment([c + vec2(2.0, 2.0), c + vec2(5.6, 5.6)], Stroke::new(1.7, col));
        }
        Tool::Velocity => {
            for (i, h) in [4.0f32, 8.0, 12.0].iter().enumerate() {
                let x = c.x - 5.0 + i as f32 * 5.0;
                p.line_segment([pos2(x, c.y + 6.0), pos2(x, c.y + 6.0 - h)], Stroke::new(2.0, col));
            }
        }
        Tool::Fade => {
            // Linea in discesa con i due punti alle estremità.
            p.line_segment([c + vec2(-4.8, -4.8), c + vec2(4.8, 4.8)], Stroke::new(1.3, col));
            p.circle_filled(c + vec2(-4.8, -4.8), 1.3, col);
            p.circle_filled(c + vec2(4.8, 4.8), 1.3, col);
        }
        Tool::Marquee => {
            // Croce sottile 11×11 (PNG: 849…859 × 100…110).
            let c = c + vec2(2.0, 0.0);
            p.line_segment([c + vec2(0.0, -5.5), c + vec2(0.0, 5.5)], s);
            p.line_segment([c + vec2(-5.5, 0.0), c + vec2(5.5, 0.0)], s);
        }
        Tool::Solo => {
            p.text(c, Align2::CENTER_CENTER, "S", crate::newtrack::bold(13.0), col);
        }
        Tool::AutoSelect | Tool::AutoCurve => {
            // Puntatore (vuoto per Selezione, pieno per Curva) e linea d'automazione a due nodi.
            let filled = t == Tool::AutoCurve;
            let tip = c + vec2(-7.5, -6.0);
            let arrow = vec![tip, tip + vec2(0.0, 9.0), tip + vec2(2.2, 7.0), tip + vec2(5.6, 6.6)];
            p.add(egui::Shape::convex_polygon(arrow, if filled { col } else { Color32::TRANSPARENT }, Stroke::new(1.1, col)));
            let a = c + vec2(-1.5, 5.0);
            let b = c + vec2(4.0, 0.5);
            p.add(egui::Shape::line(vec![c + vec2(-3.5, 6.0), a, b, c + vec2(7.5, 0.5)], Stroke::new(1.2, col)));
            p.circle_filled(a, 1.6, col);
            p.circle_filled(b, 1.6, col);
        }
        Tool::Flex => {
            // |·]·| : tacca, punto, parentesi alta, punto, tacca.
            let st = Stroke::new(1.2, col);
            p.line_segment([c + vec2(-6.5, -2.2), c + vec2(-6.5, 2.2)], st);
            p.circle_filled(c + vec2(-3.6, 0.0), 0.9, col);
            p.line_segment([c + vec2(-1.2, -6.0), c + vec2(-1.2, 6.0)], st);
            p.line_segment([c + vec2(-3.2, -6.0), c + vec2(-1.2, -6.0)], st);
            p.line_segment([c + vec2(-3.2, 6.0), c + vec2(-1.2, 6.0)], st);
            p.circle_filled(c + vec2(1.8, 0.0), 0.9, col);
            p.line_segment([c + vec2(4.4, -2.2), c + vec2(4.4, 2.2)], st);
            p.line_segment([c + vec2(6.6, -2.2), c + vec2(6.6, 2.2)], st);
        }
        Tool::Gain => {
            // Forma d'onda che cresce e freccia verticale a due punte.
            for (i, h) in [2.0f32, 6.0, 9.0, 6.5, 4.0].iter().enumerate() {
                let x = c.x - 7.5 + i as f32 * 2.0;
                p.line_segment([pos2(x, c.y - h / 2.0), pos2(x, c.y + h / 2.0)], Stroke::new(1.1, col));
            }
            p.line_segment([c + vec2(5.5, -5.5), c + vec2(5.5, 5.5)], Stroke::new(1.2, col));
            p.add(egui::Shape::convex_polygon(vec![c + vec2(3.6, -4.0), c + vec2(5.5, -6.6), c + vec2(7.4, -4.0)], col, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(vec![c + vec2(3.6, 4.0), c + vec2(7.4, 4.0), c + vec2(5.5, 6.6)], col, Stroke::NONE));
        }
        Tool::Slip => {
            // Riquadro arrotondato con la freccia a due punte.
            p.rect_stroke(Rect::from_center_size(c, vec2(16.0, 11.0)), 2.5, Stroke::new(1.3, col), StrokeKind::Middle);
            p.line_segment([c + vec2(-4.0, 0.0), c + vec2(4.0, 0.0)], Stroke::new(1.4, col));
            p.add(egui::Shape::convex_polygon(vec![c + vec2(3.0, -2.6), c + vec2(5.8, 0.0), c + vec2(3.0, 2.6)], col, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-3.0, -2.6), c + vec2(-3.0, 2.6), c + vec2(-5.8, 0.0)], col, Stroke::NONE));
        }
        Tool::Finger => {
            // Dito che indica.
            p.rect_stroke(Rect::from_center_size(c + vec2(0.0, 2.5), vec2(8.0, 7.0)), 2.0, Stroke::new(1.0, col), StrokeKind::Middle);
            p.line_segment([c + vec2(-1.5, -1.0), c + vec2(-1.5, -7.0)], s);
            p.line_segment([c + vec2(1.0, -1.0), c + vec2(1.0, -7.0)], s);
        }
        Tool::Quantize => {
            for x in [-5.0f32, 0.0, 5.0] {
                p.line_segment([c + vec2(x, -6.0), c + vec2(x, 6.0)], Stroke::new(1.0, col.gamma_multiply(0.6)));
            }
            p.rect_filled(Rect::from_center_size(c + vec2(2.5, 0.0), vec2(5.0, 4.0)), 1.0, col);
        }
        Tool::Brush => {
            p.line_segment([c + vec2(5.0, -6.0), c + vec2(-1.0, 1.0)], Stroke::new(2.0, col));
            p.circle_filled(c + vec2(-3.0, 4.0), 3.0, col);
        }
        Tool::Rotate => {
            // Riquadro arrotondato con due triangoli verso l'esterno (senza linea).
            p.rect_stroke(Rect::from_center_size(c, vec2(16.0, 11.0)), 2.5, Stroke::new(1.3, col), StrokeKind::Middle);
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-1.6, -2.8), c + vec2(-1.6, 2.8), c + vec2(-4.6, 0.0)], col, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(vec![c + vec2(1.6, -2.8), c + vec2(4.6, 0.0), c + vec2(1.6, 2.8)], col, Stroke::NONE));
        }
    }
}

/// Righello secondario: tempo assoluto (minuti:secondi) sotto il righello delle misure.
pub fn time_ruler(app: &mut SonoraApp, ui: &mut Ui, r: Rect, view: View) {
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, theme::PANEL_DARK);
    p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, Color32::BLACK));
    // Righello secondario in tempo SMPTE (scarto del progetto e vista separata inclusi).
    let pj = &app.project;
    let off = engine::sync::view_secs(pj, 0.0) - pj.tick_to_seconds(0.0);
    let s0 = pj.tick_to_seconds(view.tick(r.left()).max(0.0)).max(0.0) + off;
    let s1 = pj.tick_to_seconds(view.tick(r.right()).max(0.0)) + off;
    let fps = engine::sync::rate(pj).fps();
    // Passo leggibile: almeno 70 px tra le etichette (fino al singolo fotogramma).
    let px_per_sec = r.width() / ((s1 - s0).max(1e-3) as f32);
    let frame = 1.0 / fps;
    let step = [frame, 2.0 * frame, 5.0 * frame, 10.0 * frame, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0].into_iter().find(|st| *st as f32 * px_per_sec >= 70.0).unwrap_or(600.0);
    let mut t = (s0 / step).floor() * step;
    while t <= s1 {
        let x = view.x(pj.seconds_to_tick((t - off).max(0.0)));
        p.line_segment([pos2(x, r.bottom() - 5.0), pos2(x, r.bottom())], Stroke::new(1.0, theme::TEXT_DIM));
        let label = engine::timecode::Timecode::from_secs(t, engine::sync::rate(pj)).format(engine::sync::rate(pj), false);
        p.text(pos2(x + 3.0, r.center().y), Align2::LEFT_CENTER, label, FontId::monospace(9.0), theme::TEXT_DIM);
        t += step;
    }
    let resp = ui.interact(r, Id::unique("time_ruler"), Sense::click());
    if resp.clicked() {
        if let Some(pp) = resp.interact_pointer_pos() {
            app.seek(view.tick(pp.x).max(0.0) as u64);
        }
    }
}

fn ruler_ui(app: &mut SonoraApp, ui: &mut Ui, ruler: Rect, view: View, tpb: u64) {
    // PNG base: righello #333333; zona del ciclo in alto (20 pt) con l'area del ciclo spenta
    // #545454, linea #1c1c1c a 19 pt; numeri di battuta in alto; tacche dei battiti (#707070) in
    // basso.
    // Logic 13 (PNG 2560x1396, righello 127…168): riga 127 #0d0d0d, zona del ciclo 128…147 a
    // righe diagonali (#141414/#1d1d1d, passo 9), ciclo #998000, linea 148 #0b0b0b, scala
    // 149…167 #141414 con le tacche #555555, riga 168 nera.
    let p = ui.painter_at(ruler);
    p.rect_filled(ruler, 0.0, theme::BG);
    let cycle_zone = Rect::from_min_max(pos2(ruler.left(), ruler.top() + 1.0), pos2(ruler.right(), ruler.top() + CYCLE_H + 2.0));
    {
        // Righe diagonali a 45° (dal basso a sinistra verso l'alto a destra), larghe 4 pt.
        let pz = p.with_clip_rect(cycle_zone);
        let hgt = cycle_zone.height();
        let mut x = cycle_zone.left() - hgt - ((cycle_zone.left() + view.scroll) % 9.0);
        while x < cycle_zone.right() {
            pz.line_segment([pos2(x, cycle_zone.bottom()), pos2(x + hgt, cycle_zone.top())], Stroke::new(4.0, Color32::from_rgb(0x1d, 0x1d, 0x1d)));
            x += 9.0;
        }
    }

    // Ciclo.
    let (a, b) = (view.x(app.project.loop_start as f64), view.x(app.project.loop_end as f64));
    let crect = Rect::from_x_y_ranges(a..=b, cycle_zone.top()..=(cycle_zone.bottom() - 1.0));
    let col = if app.project.loop_enabled { theme::CYCLE } else { Color32::from_gray(0x4a) };
    p.rect_filled(crect, CornerRadius::ZERO, col);
    p.line_segment([pos2(ruler.left(), cycle_zone.bottom() - 0.5), pos2(ruler.right(), cycle_zone.bottom() - 0.5)], Stroke::new(1.0, Color32::from_rgb(0x0b, 0x0b, 0x0b)));
    p.line_segment([pos2(ruler.left(), ruler.top() + 0.5), pos2(ruler.right(), ruler.top() + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x0d, 0x0d, 0x0d)));
    // Punch (fascia rossa in basso nel righello).
    if app.project.punch_enabled {
        let (a, b) = (view.x(app.project.punch_start as f64), view.x(app.project.punch_end as f64));
        p.rect_filled(Rect::from_x_y_ranges(a..=b, (ruler.bottom() - 5.0)..=ruler.bottom()), 0.0, Color32::from_rgb(220, 70, 70));
    }

    // Numeri di battuta (metrica variabile), con passo adattato allo zoom.
    let bars = app.project.bars_between(view.tick(ruler.left() - 40.0) as u64, view.tick(ruler.right()) as u64 + 1);
    let bar_px = bars.first().map(|b| b.len as f32 * view.ppt).unwrap_or(100.0);
    let step = [1u64, 2, 4, 8, 16, 32].into_iter().find(|s| bar_px * *s as f32 >= 60.0).unwrap_or(64);
    for bar in &bars {
        let x = view.x(bar.start as f64);
        if bar.index % step == 0 {
            // Linea della battuta: nera sul ciclo, #555555 altrove; numero a +4, centro a +9
            // (nero sul ciclo giallo, #d0d0d0 sulle righe).
            let on_cycle = app.project.loop_enabled && x >= a && x < b;
            p.line_segment([pos2(x.round() + 0.5, ruler.top() + 1.0), pos2(x.round() + 0.5, cycle_zone.bottom() - 1.0)], Stroke::new(1.0, if on_cycle { Color32::BLACK } else { Color32::from_gray(0x55) }));
            p.line_segment([pos2(x.round() + 0.5, cycle_zone.bottom()), pos2(x.round() + 0.5, ruler.bottom())], Stroke::new(1.0, Color32::from_gray(0x55)));
            p.text(pos2(x + 4.0, ruler.top() + 9.0), Align2::LEFT_CENTER, format!("{}", bar.index + 1), FontId::proportional(13.0), if on_cycle { Color32::BLACK } else { Color32::from_gray(0xd0) });
        } else {
            p.line_segment([pos2(x.round() + 0.5, ruler.bottom() - 9.0), pos2(x.round() + 0.5, ruler.bottom() - 1.0)], Stroke::new(1.0, Color32::from_gray(0x55)));
        }
        // Tacche: battiti alti 13 pt, sedicesimi alti 8 (con almeno 8 pt fra due tacche).
        let beat_px = bar.len as f32 * view.ppt / bar.beats.max(1) as f32;
        if beat_px >= 6.0 {
            let sub = if beat_px >= 32.0 { 4u64 } else { 1 };
            for k in 1..(bar.beats as u64 * sub) {
                let x = view.x((bar.start + k * bar.beat_len() / sub) as f64);
                let tall = k % sub == 0;
                p.line_segment([pos2(x.round() + 0.5, ruler.bottom() - if tall { 13.0 } else { 8.0 }), pos2(x.round() + 0.5, ruler.bottom() - 1.0)], Stroke::new(1.0, Color32::from_gray(0x55)));
            }
        }
    }
    // Indicatore di fine brano (trascinabile).
    let ex = view.x(app.project.song_end as f64);
    let end_handle = Rect::from_center_size(pos2(ex, ruler.bottom() - 7.0), vec2(12.0, 14.0));
    p.add(egui::Shape::convex_polygon(vec![pos2(ex, ruler.bottom() - 14.0), pos2(ex, ruler.bottom()), pos2(ex - 8.0, ruler.bottom() - 7.0)], Color32::from_rgb(200, 80, 80), Stroke::NONE));
    p.line_segment([ruler.left_bottom(), ruler.right_bottom()], Stroke::new(1.0, Color32::BLACK));

    // Interazione: zona alta = ciclo (Alt = punch), zona bassa = posizionamento.
    let resp = ui.interact(ruler, Id::unique("ruler"), Sense::click_and_drag());
    let g = app.tstep(view.ppt);
    let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
    if let Some(pp) = resp.interact_pointer_pos() {
        let tick = view.tick(pp.x);
        if resp.drag_started() {
            let press = ui.input(|i| i.pointer.press_origin()).unwrap_or(pp);
            app.timeline_drag = if end_handle.contains(press) {
                DragState::SongEnd
            } else if alt && cycle_zone.contains(press) {
                DragState::Punch { anchor: snap_r(&app.project, g, view.tick(press.x)) }
            } else if cycle_zone.contains(press) || shift {
                DragState::Cycle { anchor: snap_r(&app.project, g, view.tick(press.x)) }
            } else {
                DragState::Seek
            };
        }
        match app.timeline_drag {
            DragState::Cycle { anchor } if resp.dragged() => {
                let t = snap_r(&app.project, g, tick);
                let (s, e) = if t >= anchor { (anchor, t) } else { (t, anchor) };
                if e > s {
                    app.project.loop_start = s;
                    app.project.loop_end = e;
                    app.project.loop_enabled = true;
                }
            }
            DragState::Punch { anchor } if resp.dragged() => {
                let t = snap_r(&app.project, g, tick);
                let (s, e) = if t >= anchor { (anchor, t) } else { (t, anchor) };
                if e > s {
                    app.project.punch_start = s;
                    app.project.punch_end = e;
                    app.project.punch_enabled = true;
                }
            }
            DragState::SongEnd if resp.dragged() => {
                app.project.song_end = app.project.snap_bar_round(tick as u64).max(tpb);
            }
            DragState::Seek if resp.dragged() => {
                let from = app.position().max(0.0) as u64;
                app.seek(tick as u64);
                // Scrub: a trasporto fermo si sentono le note MIDI che il cursore attraversa.
                if !app.playing() {
                    app.scrub_midi(from, tick as u64);
                }
            }
            _ => {}
        }
        if resp.clicked() {
            if cycle_zone.contains(pp) {
                if alt {
                    app.project.punch_enabled = !app.project.punch_enabled;
                } else {
                    app.project.loop_enabled = !app.project.loop_enabled;
                }
            } else {
                app.seek(snap_floor(tick, PPQ / 4));
            }
        }
    }
    if resp.drag_stopped() {
        app.timeline_drag = DragState::None;
    }
    // Clic destro sull'area del ciclo: Copia ciclo in scena Live Loops (manuale 13 p. 695;
    // l'audit non ha il dump del menu completo dell'area ciclo, qui c'è solo questa voce).
    let flag = Id::unique("ruler_cycle_ctx");
    if resp.secondary_clicked() {
        let on = resp.interact_pointer_pos().is_some_and(|p| cycle_zone.contains(p));
        ui.data_mut(|d| d.insert_temp(flag, on));
    }
    let in_cycle = ui.data(|d| d.get_temp::<bool>(flag)).unwrap_or(false);
    if in_cycle && app.project.loop_end > app.project.loop_start {
        resp.context_menu(|ui| {
            crate::theme::mac_menu_visuals(ui.visuals_mut());
            if crate::theme::btn(ui, tx("Copia ciclo in scena Live Loops", "Copy Cycle to Live Loops Scene")).clicked() {
                crate::llops::copy_cycle_to_scene(app);
                ui.close();
            }
        });
    }
    resp.on_hover_text(tx(
        "Clic: sposta il cursore · Fascia alta: ciclo (Alt: punch) · Triangolo rosso: fine del brano · Rotella: scorri",
        "Click: move playhead · Upper strip: cycle area (Alt: autopunch) · Red triangle: project end · Scroll wheel: scroll",
    ));
}

// ------------------------------------------------------------------ tracce globali

/// Interazioni comuni agli elementi con durata delle tracce globali: corpo e due bordi.
fn span_parts(ui: &mut Ui, id: Id, r: Rect, lane: Rect) -> (egui::Response, egui::Response, egui::Response) {
    let body = ui.interact(r.intersect(lane), id.with("body"), Sense::click_and_drag());
    let w = (r.width() * 0.25).clamp(2.0, 5.0);
    let left = ui.interact(Rect::from_min_max(r.min, pos2(r.left() + w, r.bottom())).intersect(lane), id.with("l"), Sense::drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
    let right = ui.interact(Rect::from_min_max(pos2(r.right() - w, r.top()), r.max).intersect(lane), id.with("r"), Sense::drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
    (body, left, right)
}

/// Aggiunge una sezione di 8 battute dopo l'ultima (pulsante + della traccia Arrangiamento).
pub fn add_arrangement_marker(app: &mut SonoraApp) {
    let n = app.project.sections.len();
    let id = app.project.add_section(section_name(n), SECTION_COLORS[n % SECTION_COLORS.len()]);
    app.selected_section = Some(id);
}

fn arrangement_row(app: &mut SonoraApp, ui: &mut Ui, lane: Rect, view: View, _tpb: u64) {
    let p = ui.painter_at(lane);
    let bg = ui.interact(lane, gid("arr_bg"), Sense::click());
    if bg.double_clicked() || (bg.clicked() && app.tool == Tool::Pencil) {
        add_arrangement_marker(app);
    }
    if bg.clicked() {
        app.selected_section = None;
    }
    app.project.sections.sort_by_key(|s| s.start);
    let sections = app.project.sections.clone();
    let alt = ui.input(|i| i.modifiers.alt);
    for s in &sections {
        let r = Rect::from_min_max(pos2(view.x(s.start as f64), lane.top() + 2.0), pos2(view.x((s.start + s.length) as f64), lane.bottom() - 2.0));
        if r.right() < lane.left() || r.left() > lane.right() {
            continue;
        }
        let c = theme::track_color(s.color);
        let sel = app.selected_section == Some(s.id);
        let dragging = matches!(&app.timeline_drag, DragState::Section { id, .. } if *id == s.id);
        p.rect_filled(r, CornerRadius::same(3), c.gamma_multiply(if dragging { 0.35 } else { 0.75 }));
        if sel {
            p.rect_stroke(r, CornerRadius::same(3), Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside);
        }
        p.with_clip_rect(r).text(r.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, &s.name, FontId::proportional(11.0), Color32::from_rgb(20, 20, 24));
        let (body, _left, right) = span_parts(ui, gid(("section", s.id)), r, lane);
        if body.drag_started() {
            app.selected_section = Some(s.id);
            app.timeline_drag = DragState::Section { id: s.id, orig: s.start, accum: 0.0, content: Vec::new(), markers: Vec::new() };
            app.section_copy = alt;
        }
        if body.dragged() {
            if let DragState::Section { accum, .. } = &mut app.timeline_drag {
                *accum += body.drag_delta().x;
            }
        }
        if body.drag_stopped() {
            if let DragState::Section { id, orig, accum, .. } = app.timeline_drag.clone() {
                // Punto di inserimento: in base al centro della sezione trascinata.
                let len = s.length as f64;
                let center = orig as f64 + (accum / view.ppt) as f64 + len / 2.0;
                let from = sections.iter().position(|x| x.id == id).unwrap_or(0);
                let k = sections.iter().filter(|x| x.id != id && (x.start as f64 + x.length as f64 / 2.0) < center).count();
                let moved_far = (accum / view.ppt).abs() as f64 > len / 4.0;
                if app.section_copy {
                    let to = sections.iter().filter(|x| (x.start as f64 + x.length as f64 / 2.0) < center).count();
                    app.project.rearrange_section(id, to, true);
                    app.status = tx("Sezione copiata con il suo contenuto", "Section copied with its content").into();
                } else if moved_far {
                    let to = if k <= from { k } else { k + 1 };
                    app.project.rearrange_section(id, to, false);
                }
            }
            app.timeline_drag = DragState::None;
        }
        if body.clicked() {
            app.selected_section = Some(s.id);
            app.clear_region_selection();
            app.seek(s.start);
        }
        if body.double_clicked() {
            app.rename = Some((RenameTarget::Section(s.id), s.name.clone()));
        }
        // Bordo destro: durata (a battute intere, senza sovrapporsi alla successiva).
        if right.drag_started() {
            app.timeline_drag = DragState::SectionLen { id: s.id, orig_len: s.length, accum: 0.0 };
        }
        if right.dragged() {
            if let DragState::SectionLen { id, orig_len, accum } = &mut app.timeline_drag {
                if *id == s.id {
                    *accum += right.drag_delta().x;
                    let end_raw = (s.start + *orig_len) as f64 + (*accum / view.ppt) as f64;
                    let min_end = app.project.bar_at(s.start).end();
                    let next = app.project.sections.iter().filter(|x| x.id != s.id && x.start > s.start).map(|x| x.start).min();
                    let mut end = app.project.snap_bar_round(end_raw.max(0.0) as u64).max(min_end);
                    if let Some(nx) = next {
                        end = end.min(nx);
                    }
                    if let Some(sec) = app.project.sections.iter_mut().find(|x| x.id == s.id) {
                        sec.length = end.saturating_sub(s.start).max(1);
                    }
                }
            }
        }
        if right.drag_stopped() {
            app.timeline_drag = DragState::None;
        }
        body.context_menu(|ui| {
            crate::theme::menu_btn(ui, tx("Nome", "Name"), |ui| {
                for k in 0..6 {
                    if crate::theme::btn(ui, section_name(k)).clicked() {
                        if let Some(x) = app.project.sections.iter_mut().find(|x| x.id == s.id) {
                            x.name = section_name(k).into();
                        }
                        ui.close();
                    }
                }
                if crate::theme::btn(ui, tx("Altro…", "Other…")).clicked() {
                    app.rename = Some((RenameTarget::Section(s.id), s.name.clone()));
                    ui.close();
                }
            });
            if crate::theme::btn(ui, tx("Duplica (con il contenuto)", "Duplicate (with content)")).clicked() {
                let to = sections.iter().position(|x| x.id == s.id).map(|p| p + 1).unwrap_or(sections.len());
                app.project.rearrange_section(s.id, to, true);
                ui.close();
            }
            if crate::theme::btn(ui, tx("Seleziona il contenuto", "Select Content")).clicked() {
                app.clear_region_selection();
                let end = s.start + s.length;
                let ids: Vec<(u64, u64)> = app.project.tracks.iter().flat_map(|t| t.regions.iter().filter(|g| g.start >= s.start && g.start < end).map(move |g| (t.id, g.id))).collect();
                for (t, r) in ids {
                    app.toggle_region_selection(t, r);
                }
                ui.close();
            }
            ui.separator();
            if app.project.section_has_content(s.id) && crate::theme::btn(ui, tx("Elimina il contenuto", "Delete Content")).clicked() {
                app.project.delete_section(s.id, true);
                ui.close();
            }
            if crate::theme::btn(ui, tx("Elimina sezione (le successive scorrono)", "Delete Marker (following ones move left)")).clicked() {
                app.project.delete_section(s.id, false);
                ui.close();
            }
        });
    }
    // Sezione trascinata: anteprima della nuova posizione.
    if let DragState::Section { id, orig, accum, .. } = app.timeline_drag.clone() {
        if let Some(s) = sections.iter().find(|x| x.id == id) {
            let x0 = view.x(orig as f64) + accum;
            let x1 = x0 + s.length as f32 * view.ppt;
            let r = Rect::from_min_max(pos2(x0, lane.top() + 2.0), pos2(x1, lane.bottom() - 2.0));
            p.rect_filled(r, CornerRadius::same(3), theme::track_color(s.color).gamma_multiply(0.9));
            p.rect_stroke(r, CornerRadius::same(3), Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside);
            let label = if app.section_copy { engine::tf!("{} (copia)", "{} (copy)", s.name) } else { s.name.clone() };
            p.with_clip_rect(r).text(r.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(11.0), Color32::from_rgb(20, 20, 24));
        }
    }
}

/// Nuovo marker al cursore, arrotondato alla semiminima (pulsante + della traccia Marker).
pub fn add_marker_at_playhead(app: &mut SonoraApp) {
    let tick = ((app.position().max(0.0) / PPQ as f64).round() as u64) * PPQ;
    let id = app.project.alloc_id();
    let n = app.project.markers.len() + 1;
    app.project.markers.push(Marker { id, tick, name: engine::tf!("Marker {n}", "Marker {n}"), length: 0, text: String::new(), color: None });
    app.project.normalize_markers();
}

fn marker_row(app: &mut SonoraApp, ui: &mut Ui, lane: Rect, view: View, _tpb: u64) {
    let p = ui.painter_at(lane);
    let bg = ui.interact(lane, gid("marker_bg"), Sense::click());
    let g = app.tstep(view.ppt);
    if bg.double_clicked() || (bg.clicked() && app.tool == Tool::Pencil) {
        if let Some(pp) = bg.interact_pointer_pos() {
            let id = app.project.alloc_id();
            let n = app.project.markers.len() + 1;
            let tick = snap_r(&app.project, g, view.tick(pp.x));
            app.project.markers.push(Marker { id, tick, name: engine::tf!("Marker {n}", "Marker {n}"), length: 0, text: String::new(), color: None });
            app.project.normalize_markers();
        }
    }
    bg.context_menu(|ui| {
        if crate::theme::btn(ui, tx("Crea marker dalle regioni selezionate", "Create Markers from Regions")).clicked() {
            let regs: Vec<(Region, [u8; 3])> = app.selected_region_ids().into_iter().filter_map(|r| Some((app.region_ref(r)?.clone(), app.project.track(app.track_of_region(r)?)?.color))).collect();
            for (r, _) in regs {
                let id = app.project.alloc_id();
                app.project.markers.retain(|m| m.tick != r.start);
                app.project.markers.push(Marker { id, tick: r.start, name: r.name.clone(), length: r.length, text: String::new(), color: None });
            }
            app.project.normalize_markers();
            ui.close();
        }
        if crate::theme::btn(ui, tx("Elimina tutti i marker", "Delete All Markers")).clicked() {
            app.project.markers.clear();
            ui.close();
        }
    });
    app.project.normalize_markers();
    let markers = app.project.markers.clone();
    let alt = ui.input(|i| i.modifiers.alt);
    for (i, m) in markers.iter().enumerate() {
        let end = app.project.marker_end(i);
        let r = Rect::from_min_max(pos2(view.x(m.tick as f64), lane.top() + 2.0), pos2(view.x(end as f64).max(view.x(m.tick as f64) + 6.0), lane.bottom() - 2.0));
        if r.right() < lane.left() || r.left() > lane.right() {
            continue;
        }
        let sel = app.selected_marker == Some(m.id);
        // Colore scelto nel menu del marker (nessuno = grigio predefinito).
        let fill = m.color.map(|c| Color32::from_rgb(c[0], c[1], c[2])).unwrap_or(Color32::from_rgb(70, 74, 86));
        p.rect_filled(r, CornerRadius::same(2), fill);
        p.rect_stroke(r, CornerRadius::same(2), Stroke::new(if sel { 1.5 } else { 1.0 }, if sel { Color32::WHITE } else { Color32::from_rgb(110, 114, 128) }), StrokeKind::Inside);
        // Marcatori di scena del filmato: icona dell'orologio davanti al nome.
        let scene = crate::movieaudio::is_scene(app, m.id);
        if scene {
            crate::movieaudio::clock(&p.with_clip_rect(r), r.left_center() + vec2(8.0, 0.0), 4.5, theme::TEXT);
        }
        p.with_clip_rect(r).text(r.left_center() + vec2(if scene { 15.0 } else { 5.0 }, 0.0), Align2::LEFT_CENTER, &m.name, FontId::proportional(11.0), theme::TEXT);
        let (body, left, right) = span_parts(ui, gid(("marker", m.id)), r, lane);
        let prev_end = if i > 0 { app.project.marker_end(i - 1) } else { 0 };
        let next_start = markers.get(i + 1).map(|n| n.tick);
        if body.drag_started() {
            app.selected_marker = Some(m.id);
            // Alt+trascina: copia (l'originale resta al suo posto).
            if alt {
                let id = app.project.alloc_id();
                app.project.markers.push(Marker { id, ..m.clone() });
            }
            app.timeline_drag = DragState::Marker { id: m.id, orig: m.tick, accum: 0.0 };
        }
        if body.dragged() {
            if let DragState::Marker { id, orig, accum } = &mut app.timeline_drag {
                if *id == m.id {
                    *accum += body.drag_delta().x;
                    let t = snap_r(&app.project, g, *orig as f64 + (*accum / view.ppt) as f64);
                    if let Some(mm) = app.project.markers.iter_mut().find(|x| x.id == m.id) {
                        mm.tick = t;
                    }
                }
            }
        }
        if body.drag_stopped() {
            app.timeline_drag = DragState::None;
            // I marker non si sovrappongono: uno nella stessa posizione viene sostituito.
            if let Some(t) = app.project.markers.iter().find(|x| x.id == m.id).map(|x| x.tick) {
                app.project.markers.retain(|x| x.id == m.id || x.tick != t);
            }
            app.project.normalize_markers();
        }
        if body.clicked() {
            app.selected_marker = Some(m.id);
            app.seek(m.tick);
        }
        if body.double_clicked() {
            app.rename = Some((RenameTarget::Marker(m.id), m.name.clone()));
        }
        // Bordo destro: durata (non oltre il marker successivo).
        if right.dragged() {
            if let Some(h) = ui.ctx().pointer_latest_pos() {
                let mut e = snap_r(&app.project, g, view.tick(h.x)).max(m.tick + 1);
                if let Some(nx) = next_start {
                    e = e.min(nx);
                }
                if let Some(mm) = app.project.markers.iter_mut().find(|x| x.id == m.id) {
                    mm.length = if Some(e) == next_start { 0 } else { e - m.tick };
                }
            }
        }
        // Bordo sinistro: sposta l'inizio tenendo ferma la fine.
        if left.dragged() {
            if let Some(h) = ui.ctx().pointer_latest_pos() {
                let s = snap_r(&app.project, g, view.tick(h.x)).max(prev_end).min(end.saturating_sub(1));
                if let Some(mm) = app.project.markers.iter_mut().find(|x| x.id == m.id) {
                    mm.length = end - s;
                    mm.tick = s;
                }
            }
        }
        body.context_menu(|ui| {
            // Colore del marker, come il menu Colore della lista in Logic.
            crate::theme::menu_btn(ui, tx("Colore", "Color"), |ui| {
                const PALETTE: [(&str, &str, [u8; 3]); 8] = [
                    ("Grigio", "Gray", [110, 114, 128]),
                    ("Rosso", "Red", [200, 70, 70]),
                    ("Arancio", "Orange", [220, 130, 50]),
                    ("Giallo", "Yellow", [214, 180, 60]),
                    ("Verde", "Green", [80, 170, 90]),
                    ("Verde acqua", "Teal", [60, 165, 165]),
                    ("Blu", "Blue", [70, 120, 210]),
                    ("Viola", "Purple", [150, 90, 200]),
                ];
                for (it, en, c) in PALETTE {
                    if crate::theme::btn(ui, tx(it, en)).clicked() {
                        if let Some(mm) = app.project.markers.iter_mut().find(|x| x.id == m.id) {
                            mm.color = Some(c);
                        }
                        ui.close();
                    }
                }
                if crate::theme::btn(ui, tx("Nessun colore", "No Color")).clicked() {
                    if let Some(mm) = app.project.markers.iter_mut().find(|x| x.id == m.id) {
                        mm.color = None;
                    }
                    ui.close();
                }
            });
            if crate::theme::btn(ui, tx("Rinomina…", "Rename…")).clicked() {
                app.rename = Some((RenameTarget::Marker(m.id), m.name.clone()));
                ui.close();
            }
            if crate::theme::btn(ui, tx("Imposta il ciclo sul marker", "Set Cycle to Marker")).clicked() {
                app.project.loop_start = m.tick;
                app.project.loop_end = end;
                app.project.loop_enabled = true;
                ui.close();
            }
            if crate::theme::btn(ui, tx("Elimina marcatore", "Delete Marker")).clicked() {
                app.project.markers.retain(|x| x.id != m.id);
                ui.close();
            }
        });
    }
}

/// Linea a gradini di punti (tempo o trasposizione), come nelle tracce Tempo e Trasposizione di Logic:
/// clic = nuovo punto (valore dalla posizione verticale), trascina un punto = valore o posizione
/// (un asse alla volta), trascina la linea = valore del tratto, doppio clic su un punto o Gomma = elimina.
#[allow(clippy::too_many_arguments)]
pub(crate) fn point_row(app: &mut SonoraApp, ui: &mut Ui, lane: Rect, view: View, key: &str, color: Color32, base: f64, pts: &[(u64, f64)], range: (f64, f64), step: f64, fmt: &dyn Fn(f64) -> String) -> Option<PointEdit> {
    let p = ui.painter_at(lane);
    let (lo, hi) = range;
    let y_of = |v: f64| lane.bottom() - 4.0 - ((v.clamp(lo, hi) - lo) / (hi - lo)) as f32 * (lane.height() - 8.0);
    let v_of = |y: f32| lo + ((lane.bottom() - 4.0 - y) / (lane.height() - 8.0)).clamp(0.0, 1.0) as f64 * (hi - lo);
    let shift = ui.input(|i| i.modifiers.shift);
    let quant = |v: f64| if shift { (v / (step / 10.0)).round() * step / 10.0 } else { (v / step).round() * step };
    let mut all: Vec<(u64, f64)> = vec![(0, base)];
    all.extend(pts.iter().copied());
    let stroke = Stroke::new(1.5, color);
    let mut out = None;
    // Tratti orizzontali (trascinabili) e salti verticali.
    for k in 0..all.len() {
        let (t, v) = all[k];
        let x0 = view.x(t as f64).max(lane.left());
        let x1 = all.get(k + 1).map(|n| view.x(n.0 as f64)).unwrap_or(lane.right()).min(lane.right());
        let y = y_of(v);
        if x1 > lane.left() && x0 < lane.right() {
            p.line_segment([pos2(x0, y), pos2(x1, y)], stroke);
            if x1 - x0 > 30.0 {
                p.text(pos2(x0 + 3.0, lane.top() + 1.0), Align2::LEFT_TOP, fmt(v), FontId::monospace(9.5), theme::TEXT_DIM);
            }
            let seg = Rect::from_min_max(pos2(x0 + 5.0, y - 3.0), pos2((x1 - 5.0).max(x0 + 6.0), y + 3.0));
            let r = ui.interact(seg, gid((key, "seg", k)), Sense::drag()).on_hover_cursor(CursorIcon::ResizeVertical);
            if r.dragged() {
                if let Some(h) = ui.ctx().pointer_latest_pos() {
                    out = Some(PointEdit::Value(k, quant(v_of(h.y))));
                }
            }
        }
        if let Some(n) = all.get(k + 1) {
            let xn = view.x(n.0 as f64);
            p.line_segment([pos2(xn, y), pos2(xn, y_of(n.1))], stroke);
        }
    }
    let bg = ui.interact(lane, gid((key, "bg")), Sense::click());
    if bg.clicked() && matches!(app.tool, Tool::Pointer | Tool::Pencil) {
        if let Some(pp) = bg.interact_pointer_pos() {
            let tick = snap_r(&app.project, app.tstep(view.ppt), view.tick(pp.x)).max(1);
            out = Some(PointEdit::Add(tick, quant(v_of(pp.y))));
        }
    }
    let drag_id = gid((key, "drag"));
    for k in 1..all.len() {
        let (t, v) = all[k];
        let pt = pos2(view.x(t as f64), y_of(v));
        if !lane.expand(4.0).contains(pt) {
            continue;
        }
        p.rect_filled(Rect::from_center_size(pt, vec2(7.0, 7.0)), 1.0, color);
        let r = ui.interact(Rect::from_center_size(pt, vec2(12.0, 12.0)), gid((key, "pt", k)), Sense::click_and_drag()).on_hover_text(fmt(v));
        if r.double_clicked() || (r.clicked() && app.tool == Tool::Eraser) {
            out = Some(PointEdit::Delete(k));
        }
        if r.drag_started() {
            ui.data_mut(|d| d.insert_temp(drag_id, (k, t, v, 0.0f32, 0.0f32, 0u8)));
        }
        if r.dragged() {
            let st: Option<(usize, u64, f64, f32, f32, u8)> = ui.data(|d| d.get_temp(drag_id));
            if let Some((dk, t0, v0, mut dx, mut dy, mut axis)) = st {
                if dk == k {
                    dx += r.drag_delta().x;
                    dy += r.drag_delta().y;
                    // Come in Logic: un punto si sposta solo in verticale o solo in orizzontale.
                    if axis == 0 && (dx.abs() > 4.0 || dy.abs() > 4.0) {
                        axis = if dx.abs() > dy.abs() { 1 } else { 2 };
                    }
                    ui.data_mut(|d| d.insert_temp(drag_id, (k, t0, v0, dx, dy, axis)));
                    match axis {
                        1 => out = Some(PointEdit::Move(k, snap_r(&app.project, app.tstep(view.ppt), t0 as f64 + (dx / view.ppt) as f64).max(1))),
                        2 => out = Some(PointEdit::Value(k, quant(v_of(y_of(v0) + dy)))),
                        _ => {}
                    }
                }
            }
        }
        if r.drag_stopped() {
            ui.data_mut(|d| d.remove::<(usize, u64, f64, f32, f32, u8)>(drag_id));
            out = Some(PointEdit::Done);
        }
        r.context_menu(|ui| {
            if crate::theme::btn(ui, tx("Elimina punto", "Delete Point")).clicked() {
                out = Some(PointEdit::Delete(k));
                ui.close();
            }
            if k + 1 < all.len() && crate::theme::btn(ui, tx("Crea curva verso il punto successivo", "Create Curve to Next Point")).clicked() {
                out = Some(PointEdit::Curve(k));
                ui.close();
            }
        });
    }
    out
}

/// Modifica richiesta su una riga a punti (indice 0 = valore iniziale del progetto).
#[derive(Clone, Copy, Debug)]
pub(crate) enum PointEdit {
    Add(u64, f64),
    Value(usize, f64),
    Move(usize, u64),
    Delete(usize),
    Curve(usize),
    Done,
}

fn tempo_row(app: &mut SonoraApp, ui: &mut Ui, lane: Rect, view: View, _tpb: u64) {
    let pts: Vec<(u64, f64)> = app.project.tempo_changes.iter().map(|c| (c.tick, c.bpm)).collect();
    let edit = point_row(app, ui, lane, view, "tempo", Color32::from_rgb(120, 200, 140), app.project.bpm, &pts, (40.0, 240.0), 1.0, &|v| format!("{v:.1}"));
    match edit {
        Some(PointEdit::Add(t, v)) => {
            app.project.tempo_changes.retain(|c| c.tick != t);
            app.project.tempo_changes.push(TempoChange { tick: t, bpm: v.clamp(5.0, 999.0) });
            app.project.normalize_tempo();
        }
        Some(PointEdit::Value(0, v)) => app.project.bpm = v.clamp(5.0, 999.0),
        Some(PointEdit::Value(k, v)) => {
            if let Some(c) = app.project.tempo_changes.get_mut(k - 1) {
                c.bpm = v.clamp(5.0, 999.0);
            }
        }
        Some(PointEdit::Move(k, t)) => {
            if let Some(c) = app.project.tempo_changes.get_mut(k - 1) {
                c.tick = t;
            }
        }
        Some(PointEdit::Delete(k)) if k >= 1 => {
            app.project.tempo_changes.remove(k - 1);
        }
        Some(PointEdit::Curve(k)) => {
            // Come in Logic la curva è fatta di tanti cambi di tempo alla risoluzione della griglia.
            let all: Vec<(u64, f64)> = std::iter::once((0, app.project.bpm)).chain(app.project.tempo_changes.iter().map(|c| (c.tick, c.bpm))).collect();
            if let (Some(&(t0, v0)), Some(&(t1, v1))) = (all.get(k), all.get(k + 1)) {
                let step = (PPQ / 4).max(1);
                let mut t = t0 + step;
                while t < t1 {
                    let f = (t - t0) as f64 / (t1 - t0) as f64;
                    app.project.tempo_changes.push(TempoChange { tick: t, bpm: ((v0 + (v1 - v0) * f) * 10.0).round() / 10.0 });
                    t += step;
                }
                app.project.normalize_tempo();
            }
        }
        Some(PointEdit::Done) => app.project.normalize_tempo(),
        _ => {}
    }
}

/// Nome dell'accordo sulla tonica della chiave in quel punto (come i nuovi accordi di Logic).
fn tonic_chord(app: &SonoraApp, tick: u64) -> String {
    let k = app.project.key_at(tick);
    format!("{}{}", engine::NOTE_NAMES[(k.root % 12) as usize], if k.minor { "m" } else { "" })
}

/// Nuovo accordo al cursore (pulsante + della traccia Accordi).
pub fn add_chord_at_playhead(app: &mut SonoraApp) {
    let t = snap_r(&app.project, app.tstep(app.px_per_beat / PPQ as f32), app.position().max(0.0));
    let name = tonic_chord(app, t);
    let id = app.project.add_chord(t, &name);
    app.selected_chord = Some(id);
}

/// Un accordo creato con Tab e lasciato uguale al precedente lo allunga (come in Logic).
fn merge_tab_chord(app: &mut SonoraApp, id: u64) {
    if app.chord_tab_new != Some(id) {
        return;
    }
    app.chord_tab_new = None;
    let Some(c) = app.project.chords.iter().find(|c| c.id == id).cloned() else { return };
    // "Se non inserisci un accordo diverso, l'accordo esistente viene esteso."
    let prev = app.project.chords.iter().filter(|p| p.id != id && p.tick < c.tick).max_by_key(|p| p.tick).map(|p| p.id);
    if let Some(prev) = app.project.chords.iter_mut().find(|p| Some(p.id) == prev && p.name == c.name) {
        prev.length = c.tick + c.length.max(1) - prev.tick;
        app.project.chords.retain(|x| x.id != id);
    }
}

pub fn open_chord_editor(app: &mut SonoraApp, id: u64) {
    app.chord_edit = Some(id);
    app.selected_chord = Some(id);
    app.chord_text = app.project.chords.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default();
}

/// Suona l'accordo sulla traccia MIDI selezionata (pulsante Anteprima).
fn preview_chord(app: &mut SonoraApp, spec: &engine::ChordSpec) {
    let track = app.selected_track.filter(|t| app.project.track(*t).is_some_and(|x| !x.is_audio() && x.stack.is_none())).or_else(|| app.project.tracks.iter().find(|t| !t.is_audio() && t.stack.is_none()).map(|t| t.id));
    let Some(track) = track else { return };
    for n in spec.notes(60) {
        app.note_on(track, n, 90);
        app.pending_note_offs.push((std::time::Instant::now() + std::time::Duration::from_millis(900), track, n));
    }
}

/// Finestra "Modifica accordo", come quella della traccia Accordi di Logic: nome scrivibile,
/// fondamentale, tipo, estensioni, basso, anteprima e ingresso MIDI. Tab passa all'accordo successivo.
pub fn chord_editor(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(id) = app.chord_edit else { return };
    let Some(cur) = app.project.chords.iter().find(|c| c.id == id).map(|c| c.name.clone()) else {
        app.chord_edit = None;
        return;
    };
    let mut spec = engine::parse_chord_spec(&cur).unwrap_or_default();
    let before = spec.clone();
    let mut open = true;
    let mut close = false;
    let mut delete = false;
    let mut next = false;
    let mut preview = false;
    let mut text = app.chord_text.clone();
    let mut midi = app.chord_midi;
    // Tab / Maiusc+Tab passano all'accordo successivo/precedente: li intercettiamo prima
    // che egui li usi per spostare il focus tra i controlli.
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab) || i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab)) {
        next = true;
    }
    egui::Window::new(tx("Modifica accordo", "Edit Chord")).open(&mut open).collapsible(false).resizable(false).default_width(420.0).show(ctx, |ui| {
        let r = ui.add(egui::TextEdit::singleline(&mut text).font(egui::TextStyle::Heading).desired_width(200.0));
        if r.changed() {
            if let Some(sp) = engine::parse_chord_spec(&text) {
                spec = sp;
            }
        }
        if !r.has_focus() && engine::parse_chord_spec(&text).is_none_or(|sp| sp != spec) {
            text = spec.name();
        }
        if r.lost_focus() && engine::parse_chord_spec(&text).is_none() {
            text = spec.name();
        }
        ui.label(RichText::new(tx("Fondamentale", "Root Note")).size(11.0).color(theme::TEXT_DIM));
        ui.horizontal_wrapped(|ui| {
            for (k, n) in engine::NOTE_NAMES.iter().enumerate() {
                crate::theme::sel_value(ui, &mut spec.root, k as u8, *n);
            }
        });
        ui.label(RichText::new(tx("Tipo", "Chord Type")).size(11.0).color(theme::TEXT_DIM));
        ui.horizontal_wrapped(|ui| {
            for (k, l) in [tx("maggiore", "major"), tx("minore", "minor"), tx("aumentato", "augmented"), tx("diminuito", "diminished"), "sus2", "sus4"].iter().enumerate() {
                crate::theme::sel_value(ui, &mut spec.kind, k, *l);
            }
        });
        ui.label(RichText::new(tx("Estensioni", "Chord Extensions")).size(11.0).color(theme::TEXT_DIM));
        ui.horizontal_wrapped(|ui| {
            for (k, (sym, _)) in engine::CHORD_EXTENSIONS.iter().enumerate() {
                let on = spec.ext.contains(&k);
                if crate::theme::sel_label(ui, on, *sym).clicked() {
                    if on {
                        spec.ext.retain(|e| *e != k);
                    } else {
                        spec.ext.push(k);
                    }
                }
            }
        });
        ui.label(RichText::new(tx("Basso", "Bass Note")).size(11.0).color(theme::TEXT_DIM));
        ui.horizontal_wrapped(|ui| {
            crate::theme::sel_value(ui, &mut spec.bass, None, tx("fondamentale", "root"));
            for (k, n) in engine::NOTE_NAMES.iter().enumerate() {
                crate::theme::sel_value(ui, &mut spec.bass, Some(k as u8), *n);
            }
        });
        ui.label(RichText::new(tx("Scala", "Scale")).size(11.0).color(theme::TEXT_DIM));
        let cur_scale = app.project.chords.iter().find(|c| c.id == id).map(|c| c.scale).unwrap_or(0);
        let mut sc = cur_scale;
        egui::ComboBox::from_id_salt("chord_scale").width(220.0).selected_text(engine::chords::scale_label(sc)).show_ui(ui, |ui| {
            for k in 0..engine::chords::CHORD_SCALES.len() as u8 {
                crate::theme::sel_value(ui, &mut sc, k, engine::chords::scale_label(k));
            }
        });
        if sc != cur_scale {
            if let Some(c) = app.project.chords.iter_mut().find(|c| c.id == id) {
                c.scale = sc;
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Anteprima", "Preview")).clicked() {
                preview = true;
            }
            ui.toggle_value(&mut midi, tx("Entrata MIDI", "MIDI Input")).on_hover_text(tx("Suona l'accordo sulla tastiera MIDI", "Play the chord on your MIDI keyboard"));
            ui.separator();
            if crate::theme::btn(ui, tx("Successivo (Tab)", "Next (Tab)")).clicked() {
                next = true;
            }
            if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
                delete = true;
            }
            if crate::theme::btn(ui, "OK").clicked() {
                close = true;
            }
        });
        if !r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            close = true;
        }
    });
    // Accordo suonato sulla tastiera MIDI (Ingresso MIDI).
    if let Some(sp) = app.chord_from_midi.take() {
        spec = sp;
    }
    if spec != before {
        let name = spec.name();
        if let Some(c) = app.project.chords.iter_mut().find(|c| c.id == id) {
            c.name = name.clone();
        }
        text = name;
    }
    app.chord_text = text;
    app.chord_midi = midi && open && !close;
    if preview {
        preview_chord(app, &spec);
    }
    if delete {
        app.project.chords.retain(|c| c.id != id);
        app.chord_edit = None;
        return;
    }
    if next {
        app.project.normalize_chords();
        let shift = ctx.input(|i| i.modifiers.shift);
        let (t, name) = app.project.chords.iter().find(|c| c.id == id).map(|c| (c.tick, c.name.clone())).unwrap_or((0, String::new()));
        merge_tab_chord(app, id);
        if shift {
            // Maiusc+Tab: accordo precedente.
            if let Some(n) = app.project.chords.iter().filter(|c| c.tick < t).max_by_key(|c| c.tick).map(|c| c.id) {
                open_chord_editor(app, n);
                return;
            }
        } else {
            // Tab: nuovo accordo al passo successivo di Allinea (con Smart o Allinea spento:
            // all'inizio della battuta successiva), come in Logic.
            let step = if app.snap.on && app.snap.value != crate::snap::SnapValue::Smart {
                app.snap.resolve(&app.project, 1.0, t as f64, crate::snap::Override::None)
            } else {
                crate::snap::Step::Bar
            };
            let nt = match step {
                crate::snap::Step::Bar | crate::snap::Step::Off => app.project.bar_at(t).end(),
                st => {
                    let f = crate::snap::floor(&app.project, st, t as f64);
                    f + crate::snap::len(&app.project, st, f)
                }
            };
            if let Some(n) = app.project.chords.iter().find(|c| c.tick == nt).map(|c| c.id) {
                open_chord_editor(app, n);
                return;
            }
            let n = app.project.add_chord(nt, &name);
            app.chord_tab_new = Some(n);
            open_chord_editor(app, n);
            return;
        }
    }
    if !open || close {
        merge_tab_chord(app, id);
    }
    if !open || close {
        app.chord_edit = None;
        app.chord_midi = false;
    }
}

/// Riconosce gli accordi, battuta per battuta, nelle regioni selezionate (escluse le batterie).
pub fn detect_chords(app: &mut SonoraApp) {
    let ids = app.selected_region_ids();
    if ids.is_empty() {
        app.status = tx("Seleziona prima una o più regioni con le note degli accordi", "First select one or more regions containing the chord notes").into();
        return;
    }
    let mut notes: Vec<(u64, u64, u8)> = Vec::new(); // inizio, fine, altezza (assoluti)
    for t in &app.project.tracks {
        if matches!(t.instrument, engine::Instrument::Drums(_)) {
            continue;
        }
        for r in t.regions.iter().filter(|r| ids.contains(&r.id)) {
            for n in &r.notes {
                if n.start < r.length {
                    let pn = r.playback_note(n);
                    let a = r.start + pn.start;
                    notes.push((a, (a + pn.length).min(r.end()), pn.pitch));
                }
            }
        }
    }
    let (Some(from), Some(to)) = (notes.iter().map(|n| n.0).min(), notes.iter().map(|n| n.1).max()) else {
        return;
    };
    let from = app.project.snap_bar_floor(from);
    app.project.chords.retain(|c| c.tick < from || c.tick >= to);
    let mut last = String::new();
    let mut found = 0;
    for bar in app.project.bars_between(from, to) {
        let (a, b) = (bar.start, bar.end());
        let w: Vec<(u8, u64)> = notes.iter().filter(|n| n.0 < b && n.1 > a).map(|n| (n.2, n.1.min(b) - n.0.max(a))).collect();
        if let Some(name) = engine::detect_chord(&w) {
            if name != last {
                let id = app.project.alloc_id();
                app.project.chords.push(ChordMark::new(id, a, &name, b - a));
                last = name;
                found += 1;
            } else if let Some(c) = app.project.chords.last_mut() {
                // Stesso accordo nella battuta successiva: si allunga.
                c.length = b - c.tick;
            }
        } else {
            last.clear();
        }
    }
    app.project.chords.sort_by_key(|c| c.tick);
    app.status = engine::tf!("Riconosciuti {found} accordi", "Detected {found} chords");
}

fn transpose_row(app: &mut SonoraApp, ui: &mut Ui, lane: Rect, view: View) {
    let pts: Vec<(u64, f64)> = app.project.transpose_points.iter().map(|t| (t.tick, t.semitones as f64)).collect();
    let edit = point_row(app, ui, lane, view, "transp", Color32::from_rgb(200, 150, 240), 0.0, &pts, (-24.0, 24.0), 1.0, &|v| format!("{:+}", v.round() as i32));
    let st = |v: f64| v.round().clamp(-24.0, 24.0) as i8;
    match edit {
        Some(PointEdit::Add(t, v)) => {
            app.project.transpose_points.retain(|x| x.tick != t);
            app.project.transpose_points.push(TransposePoint { tick: t, semitones: st(v) });
        }
        Some(PointEdit::Value(k, v)) if k >= 1 => {
            if let Some(x) = app.project.transpose_points.get_mut(k - 1) {
                x.semitones = st(v);
            }
        }
        Some(PointEdit::Move(k, t)) => {
            if let Some(x) = app.project.transpose_points.get_mut(k - 1) {
                x.tick = t;
            }
        }
        Some(PointEdit::Delete(k)) if k >= 1 => {
            app.project.transpose_points.remove(k - 1);
        }
        _ => {}
    }
    app.project.transpose_points.sort_by_key(|t| t.tick);
}

/// Finestra del tempo in chiave o dell'armatura (nuovo cambio o modifica di uno esistente).
#[derive(Clone, Copy, Debug)]
pub struct SigDialog {
    pub key: bool,
    /// Indice del cambio modificato (None = nuovo; Some(0) = valore iniziale del progetto).
    pub index: Option<usize>,
    pub tick: u64,
    pub beats: u32,
    pub unit: u32,
    pub root: u8,
    pub minor: bool,
}

pub fn new_signature_dialog(app: &mut SonoraApp, key: bool, tick: u64) {
    let tick = app.project.snap_bar_round(tick);
    let b = app.project.bar_at(tick);
    let k = app.project.key_at(tick);
    app.sig_dialog = Some(SigDialog { key, index: None, tick, beats: b.beats, unit: b.unit, root: k.root, minor: k.minor });
}

/// Traccia Tempo in chiave: in alto i tempi in chiave, in basso le armature di chiave (come in Logic).
fn signature_row(app: &mut SonoraApp, ui: &mut Ui, lane: Rect, view: View) {
    let p = ui.painter_at(lane);
    let split = lane.height() >= 26.0;
    let time_lane = if split { Rect::from_min_max(lane.min, pos2(lane.right(), lane.center().y)) } else { lane };
    let key_lane = if split { Rect::from_min_max(pos2(lane.left(), lane.center().y), lane.max) } else { lane };
    if split {
        p.line_segment([pos2(lane.left(), lane.center().y), pos2(lane.right(), lane.center().y)], Stroke::new(1.0, theme::GRID));
    }
    let bg = ui.interact(lane, gid("sig_bg"), Sense::click());
    if bg.double_clicked() || (bg.clicked() && app.tool == Tool::Pencil) {
        if let Some(pp) = bg.interact_pointer_pos() {
            let key = split && pp.y > lane.center().y;
            new_signature_dialog(app, key, view.tick(pp.x).max(0.0) as u64);
        }
    }
    // Tempi in chiave.
    let mut times: Vec<(u64, u32, u32)> = vec![(0, app.project.beats_per_bar, app.project.beat_unit)];
    times.extend(app.project.signature_changes.iter().map(|c| (c.tick, c.beats, c.unit)));
    for (i, &(t, b, u)) in times.iter().enumerate() {
        let x = view.x(t as f64);
        let r = Rect::from_min_max(pos2(x, time_lane.top() + 1.0), pos2(x + 30.0, time_lane.bottom() - 1.0));
        if r.right() < lane.left() || r.left() > lane.right() {
            continue;
        }
        p.rect_filled(r, CornerRadius::same(2), Color32::from_rgb(90, 90, 70));
        p.text(r.center(), Align2::CENTER_CENTER, format!("{b}/{u}"), FontId::monospace(10.5), Color32::WHITE);
        let resp = ui.interact(r.intersect(lane), gid(("sig", i)), Sense::click_and_drag());
        if resp.double_clicked() {
            app.sig_dialog = Some(SigDialog { key: false, index: Some(i), tick: t, beats: b, unit: u, root: 0, minor: false });
        }
        if i > 0 && resp.dragged() {
            if let Some(h) = ui.ctx().pointer_latest_pos() {
                let nt = app.project.snap_bar_round(view.tick(h.x).max(1.0) as u64).max(1);
                if let Some(c) = app.project.signature_changes.get_mut(i - 1) {
                    c.tick = nt;
                }
            }
        }
        if resp.drag_stopped() {
            app.project.normalize_signatures();
        }
        if i > 0 {
            resp.context_menu(|ui| {
                if crate::theme::btn(ui, tx("Elimina metro", "Delete Time Signature")).clicked() {
                    app.project.signature_changes.remove(i - 1);
                    app.project.normalize_signatures();
                    ui.close();
                }
            });
        }
    }
    // Armature di chiave.
    let mut keys: Vec<engine::KeyChange> = vec![app.project.key_at(0)];
    keys[0].tick = 0;
    keys.extend(app.project.key_changes.iter().filter(|k| k.tick > 0).copied());
    for (i, k) in keys.iter().enumerate() {
        let x = view.x(k.tick as f64);
        let label = k.name();
        let w = 10.0 + label.len() as f32 * 6.0;
        let r = Rect::from_min_max(pos2(x + if split { 0.0 } else { 34.0 }, key_lane.top() + 1.0), pos2(x + w + if split { 0.0 } else { 34.0 }, key_lane.bottom() - 1.0));
        if r.right() < lane.left() || r.left() > lane.right() {
            continue;
        }
        p.rect_filled(r, CornerRadius::same(2), Color32::from_rgb(70, 90, 80));
        p.with_clip_rect(r).text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(10.0), Color32::WHITE);
        let resp = ui.interact(r.intersect(lane), gid(("keysig", i)), Sense::click_and_drag());
        if resp.double_clicked() {
            app.sig_dialog = Some(SigDialog { key: true, index: Some(i), tick: k.tick, beats: 4, unit: 4, root: k.root, minor: k.minor });
        }
        if i > 0 && resp.dragged() {
            if let Some(h) = ui.ctx().pointer_latest_pos() {
                let nt = app.project.snap_bar_round(view.tick(h.x).max(1.0) as u64).max(1);
                let old = k.tick;
                if let Some(c) = app.project.key_changes.iter_mut().find(|c| c.tick == old) {
                    c.tick = nt;
                }
            }
        }
        if i > 0 {
            let old = k.tick;
            resp.context_menu(|ui| {
                if crate::theme::btn(ui, tx("Elimina armatura", "Delete Key Signature")).clicked() {
                    app.project.key_changes.retain(|c| c.tick != old);
                    ui.close();
                }
            });
        }
    }
    app.project.key_changes.sort_by_key(|k| k.tick);
}

/// Traccia Volume del progetto: curva dell'automazione master.
fn volume_row(app: &mut SonoraApp, ui: &mut Ui, lane: Rect, view: View) {
    use engine::AutoParam;
    let pts: Vec<(u64, f64)> = app.project.master_automation.as_ref().map(|l| l.points.iter().map(|p| (p.tick, p.value as f64)).collect()).unwrap_or_default();
    let base = app.project.master_volume_db as f64;
    let edit = point_row(app, ui, lane, view, "vol", Color32::from_rgb(100, 160, 220), base, &pts, (-60.0, 6.0), 0.1, &|v| format!("{v:.1} dB"));
    match edit {
        Some(PointEdit::Add(t, v)) => {
            let lane = app.project.master_automation.get_or_insert_with(|| engine::AutoLane { param: AutoParam::Volume, points: Vec::new() });
            lane.points.retain(|p| p.tick != t);
            lane.points.push(engine::AutoPoint { tick: t, value: v.clamp(-96.0, 12.0) as f32, curve: 0.0, step: false });
            lane.points.sort_by_key(|p| p.tick);
        }
        Some(PointEdit::Value(0, v)) => app.project.master_volume_db = v.clamp(-96.0, 12.0) as f32,
        Some(PointEdit::Value(k, v)) => {
            if let Some(l) = &mut app.project.master_automation {
                if let Some(p) = l.points.get_mut(k - 1) {
                    p.value = v.clamp(-96.0, 12.0) as f32;
                }
            }
        }
        Some(PointEdit::Move(k, t)) => {
            if let Some(l) = &mut app.project.master_automation {
                if let Some(p) = l.points.get_mut(k - 1) {
                    p.tick = t;
                }
            }
        }
        Some(PointEdit::Delete(k)) if k >= 1 => {
            if let Some(l) = &mut app.project.master_automation {
                l.points.remove(k - 1);
                if l.points.is_empty() {
                    app.project.master_automation = None;
                }
            }
        }
        Some(PointEdit::Done) => {
            if let Some(l) = &mut app.project.master_automation {
                l.points.sort_by_key(|p| p.tick);
            }
        }
        _ => {}
    }
}

/// Finestre "Tempo in chiave" e "Armatura di chiave".
pub fn signature_dialog(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut d) = app.sig_dialog else { return };
    let mut open = true;
    let mut ok = false;
    let mut cancel = false;
    let title = if d.key { tx("Armatura di chiave", "Key Signature") } else { tx("Metro", "Time Signature") };
    egui::Window::new(title).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.label(RichText::new(engine::tf!("Dalla misura {}", "From bar {}", app.project.bar_at(d.tick).index + 1)).color(theme::TEXT_DIM));
        if d.key {
            ui.horizontal_wrapped(|ui| {
                for (k, n) in engine::NOTE_NAMES.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut d.root, k as u8, *n);
                }
            });
            ui.horizontal(|ui| {
                crate::theme::sel_value(ui, &mut d.minor, false, tx("Maggiore", "Major"));
                crate::theme::sel_value(ui, &mut d.minor, true, tx("Minore", "Minor"));
            });
        } else {
            ui.horizontal(|ui| {
                ui.label(tx("Movimenti", "Beats"));
                ui.add(egui::DragValue::new(&mut d.beats).range(1..=32));
                ui.label(tx("Valore", "Note Value"));
                egui::ComboBox::from_id_salt("sig_unit").selected_text(format!("1/{}", d.unit)).show_ui(ui, |ui| {
                    for u in [2u32, 4, 8, 16] {
                        crate::theme::sel_value(ui, &mut d.unit, u, format!("1/{u}"));
                    }
                });
            });
        }
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, "OK").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                ok = true;
            }
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                cancel = true;
            }
        });
    });
    if cancel {
        open = false;
    }
    if ok {
        if d.key && d.index.is_some() {
            // Come l'opzione "Trasponi accordi sulla traccia Accordi" di Logic: cambiando la tonica
            // di un'armatura esistente gli accordi del suo tratto si spostano dello stesso intervallo.
            let old = app.project.key_at(d.tick);
            let delta = (d.root as i32 - old.root as i32).rem_euclid(12) as u8;
            let end = app.project.key_changes.iter().map(|k| k.tick).filter(|&t| t > d.tick).min().unwrap_or(u64::MAX);
            if delta != 0 {
                for c in app.project.chords.iter_mut().filter(|c| c.tick >= d.tick && c.tick < end) {
                    if let Some(mut sp) = engine::parse_chord_spec(&c.name) {
                        sp.root = (sp.root + delta) % 12;
                        sp.bass = sp.bass.map(|b| (b + delta) % 12);
                        c.name = sp.name();
                    }
                }
            }
        }
        if d.key {
            match d.index {
                Some(0) | None if d.tick == 0 || d.index == Some(0) => {
                    app.project.key_changes.retain(|k| k.tick != 0);
                    app.project.key_changes.push(engine::KeyChange { tick: 0, root: d.root, minor: d.minor });
                }
                _ => {
                    app.project.key_changes.retain(|k| k.tick != d.tick);
                    app.project.key_changes.push(engine::KeyChange { tick: d.tick, root: d.root, minor: d.minor });
                }
            }
            app.project.key_changes.sort_by_key(|k| k.tick);
        } else {
            match d.index {
                Some(0) => {
                    app.project.beats_per_bar = d.beats;
                    app.project.beat_unit = d.unit;
                }
                Some(i) => {
                    if let Some(c) = app.project.signature_changes.get_mut(i - 1) {
                        c.beats = d.beats;
                        c.unit = d.unit;
                    }
                }
                None if d.tick == 0 => {
                    app.project.beats_per_bar = d.beats;
                    app.project.beat_unit = d.unit;
                }
                None => {
                    app.project.signature_changes.retain(|c| c.tick != d.tick);
                    app.project.signature_changes.push(SignatureChange { tick: d.tick, beats: d.beats, unit: d.unit, sym: 0 });
                }
            }
            app.project.normalize_signatures();
        }
        app.sig_dialog = None;
    } else {
        app.sig_dialog = if open { Some(d) } else { None };
    }
}

// ------------------------------------------------------------------ tracce

/// Sfondo delle corsie: griglia (Vista ▸ Griglia) e linee dei marcatori (Vista ▸ Linee dei marcatori).
/// Sfondo della corsia (Vista ▸ Tracce ▸ Sfondo: scuro, chiaro o grigio personalizzato).
fn lane_background(app: &SonoraApp, selected: bool, i: usize) -> Color32 {
    let base = match app.prefs.background {
        1 => Some(0xc8u8),
        2 => Some((app.prefs.background_gray.clamp(0.0, 1.0) * 255.0) as u8),
        _ => None,
    };
    // PNG 1:1 (base e 3 tracce): corsia della traccia selezionata #353535, le altre #2e2e2e come
    // il fondo vuoto (nessuna alternanza), con la riga di separazione in fondo #353535.
    let _ = i;
    match base {
        None if selected => LANE_SEL_LOGIC,
        None => theme::BG,
        Some(g) => {
            let g = if selected { g.saturating_add(14) } else if i % 2 == 0 { g } else { g.saturating_sub(5) };
            Color32::from_gray(g)
        }
    }
}

/// Ombra in cima all'area delle tracce e a sinistra delle corsie (PNG 1:1).
pub(crate) const EDGE_SHADOW: [u8; 3] = [255, 0, 0];

fn paint_edge_shadows(p: &egui::Painter, body: Rect, lanes_left: f32) {
    let p = p.with_clip_rect(body);
    for (k, a) in EDGE_SHADOW.iter().enumerate() {
        let y = body.top() + k as f32 + 0.5;
        p.line_segment([pos2(body.left(), y), pos2(body.right(), y)], Stroke::new(1.0, Color32::from_black_alpha(*a)));
        let x = lanes_left + k as f32 + 0.5;
        p.line_segment([pos2(x, body.top() + k as f32 + 1.0), pos2(x, body.bottom())], Stroke::new(1.0, Color32::from_black_alpha(*a)));
    }
}

/// Corsia della traccia selezionata (PNG 1:1).
const LANE_SEL_LOGIC: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1b);
/// Riga di separazione in fondo a ogni traccia (Logic 13: #202020).
const LANE_ROW_LINE: Color32 = Color32::from_rgb(0x20, 0x20, 0x20);

/// Colori delle linee della griglia (orizzontali, verticali di misura, verticali di battito).
fn grid_colors(app: &SonoraApp) -> (Color32, Color32, Color32) {
    let p = &app.prefs;
    if p.grid_auto {
        // PNG: linee di misura +20 sul fondo (#2e → #42, #35 → #49), cioè bianco ≈ 10 %.
        // Logic 13: misura +0x21 e battito +0x11 sul fondo #141414 (+0x20/+0x10 su #1b1b1b).
        return (LANE_ROW_LINE, Color32::from_white_alpha(36), Color32::from_white_alpha(18));
    }
    let c = |v: f32, black: bool| {
        let a = (v.clamp(0.0, 1.0) * 255.0) as u8;
        if black { Color32::from_black_alpha(a) } else { Color32::from_white_alpha(a) }
    };
    (c(p.grid_h, p.grid_h_black), c(p.grid_v, p.grid_v_black), c(p.grid_v * 0.6, p.grid_v_black))
}

fn lane_grid(app: &SonoraApp, p: &egui::Painter, rect: Rect, view: View) {
    if !app.arr.no_grid {
        let (_, bar, beat) = grid_colors(app);
        draw_grid_colored(p, rect, view, &app.project, bar, beat);
    }
    if app.arr.marker_lines {
        let p = p.with_clip_rect(rect);
        for m in &app.project.markers {
            let x = view.x(m.tick as f64);
            p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xe0, 0xc0, 0x60, 110)));
        }
    }
}

pub(crate) fn draw_grid(p: &egui::Painter, rect: Rect, view: View, project: &Project) {
    draw_grid_colored(p, rect, view, project, theme::GRID_BAR.gamma_multiply(0.6), theme::GRID.gamma_multiply(0.6));
}

fn draw_grid_colored(p: &egui::Painter, rect: Rect, view: View, project: &Project, bar_col: Color32, beat_col: Color32) {
    let p = p.with_clip_rect(rect);
    let bars = project.bars_between(view.tick(rect.left()) as u64, view.tick(rect.right()) as u64 + 1);
    let bar_px = bars.first().map(|b| b.len as f32 * view.ppt).unwrap_or(100.0);
    let step = if bar_px < 12.0 { 4 } else { 1 };
    for bar in bars {
        if bar.index % step != 0 {
            continue;
        }
        let x = view.x(bar.start as f64);
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, bar_col));
        if bar_px > 80.0 {
            for beat in 1..bar.beats as u64 {
                let x = view.x((bar.start + beat * bar.beat_len()) as f64);
                p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, beat_col));
            }
        }
    }
}

fn region_rect(r: &Region, lane: Rect, view: View) -> Rect {
    Rect::from_min_max(pos2(view.x(r.start as f64), lane.top() + 2.0), pos2(view.x((r.start + r.length) as f64), lane.bottom() - 2.0))
}

/// Strumento Zoom (manuale): l'area trascinata fra `x0` e `x1` riempie la larghezza della vista;
/// lo zoom precedente si ricorda per il clic sullo sfondo.
pub(crate) fn zoom_tool_rect(app: &mut SonoraApp, view: View, x0: f32, x1: f32, width: f32) {
    let (a, b) = (x0.min(x1), x0.max(x1));
    if b - a < 3.0 {
        return;
    }
    let (ta, tb) = (view.tick(a) as f32, view.tick(b) as f32);
    if app.zoom_tool_prev.is_none() {
        app.zoom_tool_prev = Some((app.px_per_beat, app.scroll_x));
    }
    let width = width.max(1.0);
    app.px_per_beat = (width / ((tb - ta) / PPQ as f32).max(1e-3)).clamp(4.0, MAX_PX_PER_BEAT);
    app.scroll_x = (ta * app.px_per_beat / PPQ as f32).max(0.0);
}

/// Strumento Zoom in verticale: le tracce comprese fra `y0` e `y1` (coordinate dello schermo)
/// riempiono l'altezza dell'area tracce; l'altezza e lo scorrimento di prima si ricordano.
pub(crate) fn zoom_tool_rect_v(app: &mut SonoraApp, y0: f32, y1: f32) {
    let (a, b) = (y0.min(y1), y0.max(y1));
    let (top, h, off) = app.zoom_vbody;
    if b - a < 3.0 || h <= 0.0 {
        return;
    }
    if app.zoom_tool_prev_v.is_none() {
        app.zoom_tool_prev_v = Some((app.track_height, off));
    }
    let old = app.track_height.max(1.0);
    let new = (old * h / (b - a)).clamp(28.0, 240.0);
    app.track_height = new;
    // Scorrimento: il bordo alto della zona va in cima alla vista.
    app.zoom_vscroll_set = Some(((a - top + off) * new / old).max(0.0));
    // Lo zoom automatico verticale si spegne, come quando si cambia l'altezza a mano.
    app.arr.auto_zoom_v = false;
}

/// Strumento Zoom: clic sullo sfondo = torna allo zoom di prima dell'ingrandimento.
pub(crate) fn zoom_tool_back(app: &mut SonoraApp) {
    if let Some((ppb, sx)) = app.zoom_tool_prev.take() {
        app.px_per_beat = ppb;
        app.scroll_x = sx;
    }
    if let Some((th, vs)) = app.zoom_tool_prev_v.take() {
        app.track_height = th;
        app.zoom_vscroll_set = Some(vs);
    }
}

fn zoom_at(app: &mut SonoraApp, view: View, x: f32, factor: f32) {
    let tick = view.tick(x);
    app.px_per_beat = (app.px_per_beat * factor).clamp(4.0, MAX_PX_PER_BEAT);
    let ppt = app.px_per_beat / PPQ as f32;
    app.scroll_x = (tick as f32 * ppt - (x - view.left)).max(0.0);
}

fn lane_ui(app: &mut SonoraApp, ui: &mut Ui, i: usize, lane: Rect, view: View, tpb: u64) {
    let track_id = app.project.tracks[i].id;
    let selected = app.selected_track == Some(track_id);
    let bg = lane_background(app, selected, i);
    let painter = ui.painter_at(lane);
    painter.rect_filled(lane, 0.0, bg);
    if !app.prefs.grid_foreground {
        lane_grid(app, &painter, lane, view);
    }
    // Riga di separazione: l'ultima riga della corsia (PNG: 226 #353535 con la traccia a 162…226).
    painter.line_segment([lane.left_bottom() - vec2(0.0, 0.5), lane.right_bottom() - vec2(0.0, 0.5)], Stroke::new(1.0, grid_colors(app).0));
    let (alt, shift, ctrl) = ui.input(|i| (i.modifiers.alt, i.modifiers.shift, i.modifiers.command));
    // Ctrl+clic usa lo strumento Comando-clic (Matita come in Logic, configurabile); con il tasto
    // destro assegnato a un terzo strumento, quello.
    let right_tool = app.editing.right_button == 2 && ui.input(|i| i.pointer.secondary_down());
    let tool = if right_tool {
        Tool::from_id(&app.editing.right_tool).unwrap_or(Tool::Pointer)
    } else if ctrl && !shift {
        app.cmd_tool
    } else {
        app.tool
    };

    // Sfondo: selezione traccia, creazione regioni, riquadro, zoom.
    let bg_resp = ui.interact(lane, Id::unique(("lane", track_id)), Sense::click_and_drag());
    if app.editing.right_button == 0 {
        let key = Id::unique(("lane_ctx_tick", track_id));
        if bg_resp.secondary_clicked() {
            if let Some(p) = bg_resp.interact_pointer_pos() {
                // Crea regione MIDI parte dal punto cliccato agganciato alla griglia.
                let t = snap_f(&app.project, app.tstep(view.ppt), view.tick(p.x));
                ui.data_mut(|d| d.insert_temp(key, t));
            }
        }
        let at: u64 = ui.data(|d| d.get_temp(key)).unwrap_or(0);
        bg_resp.context_menu(|ui| crate::trackmenu::lanes_menu(app, ui, Some((track_id, at))));
    }
    if bg_resp.hovered() {
        ui.ctx().set_cursor_icon(tool_cursor(tool));
        // Forbici sopra le ripetizioni di un loop: anteprima del punto di taglio.
        if tool == Tool::Scissors {
            if let Some(h) = bg_resp.hover_pos() {
                let at = snap_r(&app.project, app.tstep(view.ppt), view.tick(h.x));
                if app.looped_region_at(track_id, at).is_some() {
                    let x = view.x(at as f64);
                    ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("scissors_loop"))).line_segment([pos2(x, lane.top() + 2.0), pos2(x, lane.bottom() - 2.0)], Stroke::new(1.0, Color32::WHITE));
                }
            }
        }
    }
    if bg_resp.clicked() {
        app.selected_track = Some(track_id);
        if let Some(p) = bg_resp.interact_pointer_pos() {
            match tool {
                Tool::Pencil => {
                    let start = app.project.snap_bar_floor(view.tick(p.x) as u64);
                    let len = app.project.bar_at(start).len;
                    app.create_region(track_id, start, len);
                }
                // Manuale: un clic sullo sfondo con lo strumento Zoom torna allo zoom normale.
                Tool::Zoom => zoom_tool_back(app),
                Tool::Scissors => {
                    // Forbici sulle ripetizioni di un loop.
                    let at = snap_r(&app.project, app.tstep(view.ppt), view.tick(p.x));
                    if let Some(rid) = app.looped_region_at(track_id, at) {
                        if app.split_with_loops(rid, at).is_some() {
                            app.status = tx("Regione divisa", "Region split").into();
                        }
                    }
                }
                _ => {
                    app.marquee = None;
                    if !shift {
                        app.clear_region_selection();
                    }
                }
            }
        }
    }
    if bg_resp.double_clicked() && tool == Tool::Pointer {
        if let Some(p) = bg_resp.interact_pointer_pos() {
            let start = app.project.snap_bar_floor(view.tick(p.x) as u64);
            let len = app.project.bar_at(start).len;
            app.create_region(track_id, start, len);
        }
    }
    if bg_resp.drag_started() && tool == Tool::Pointer {
        if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
            app.timeline_drag = DragState::Marquee { start: p };
        }
    }
    // Strumento Zoom: trascinando su una zona la si ingrandisce fino a riempire la vista.
    if tool == Tool::Zoom {
        // L'origine si ricorda durante il trascinamento: al rilascio egui non la dà più.
        let key = Id::new("zoom_tool_origin");
        if let Some(o) = ui.input(|i| i.pointer.press_origin()).filter(|_| bg_resp.drag_started() || bg_resp.dragged()) {
            ui.data_mut(|d| d.insert_temp(key, o));
        }
        let origin: Option<Pos2> = ui.data(|d| d.get_temp(key));
        if let (Some(a), Some(b)) = (origin, ui.ctx().pointer_latest_pos()) {
            if bg_resp.dragged() {
                let r = Rect::from_two_pos(a, b);
                ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("zoom_tool_rect"))).rect_stroke(r, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
            }
            if bg_resp.drag_stopped() {
                ui.data_mut(|d| d.remove::<Pos2>(key));
                zoom_tool_rect(app, view, a.x, b.x, lane.width());
                zoom_tool_rect_v(app, a.y, b.y);
            }
        }
    }
    if bg_resp.drag_stopped() {
        if let DragState::Marquee { start } = app.timeline_drag {
            let end = ui.ctx().pointer_latest_pos().unwrap_or(start);
            app.timeline_drag = DragState::MarqueeDone { a: start, b: end };
        }
    }

    paint_recording(app, &painter, track_id, lane, view);
    let track = &app.project.tracks[i];
    let color = theme::track_color(track.color);
    let g = app.tstep(view.ppt);
    let grid = crate::snap::len(&app.project, g, 0);
    let regions: Vec<(Region, u64)> = track.regions.iter().map(|r| (r.clone(), app.project.region_play_end(track, r))).collect();
    for (mut r, play_end) in regions {
        let rid = r.id;
        // Colore della regione (se scelto) e note dell'originale per un alias.
        // Vista ▸ Tracce ▸ Colore regione «Come il colore della traccia»: si ignora quello della regione.
        let color = if app.prefs.region_color == 1 { color } else { r.p.color.map(theme::track_color).unwrap_or(color) };
        if let Some(src) = r.p.alias_of {
            r.notes = app.project.region_by_id(src).map(|o| o.notes.clone()).unwrap_or_default();
        }
        let rect = region_rect(&r, lane, view);
        // Ripetizioni del loop: stesso aspetto della regione, con le tacche a ogni ripetizione.
        if r.looped && play_end > r.end() {
            let mut s = r.end();
            while s < play_end {
                let e = (s + r.length).min(play_end);
                let gr = Rect::from_min_max(pos2(view.x(s as f64), lane.top() + 2.0), pos2(view.x(e as f64), lane.bottom() - 2.0));
                if gr.left() > lane.right() {
                    break;
                }
                if gr.right() >= lane.left() {
                    paint_loop_rep(&painter, app, &r, s, e, gr, lane, view, color, app.is_region_selected(rid), e >= play_end);
                }
                s = e;
            }
            // Fine dell'ultima ripetizione: qui si allunga o si accorcia il loop (angolo in alto a destra).
            let ex = view.x(play_end as f64);
            let h = (lane.height() - 4.0) * 0.4;
            let handle = Rect::from_min_max(pos2(ex - EDGE, lane.top() + 2.0), pos2(ex, lane.top() + 2.0 + h.max(8.0)));
            if handle.right() >= lane.left() && handle.left() <= lane.right() && matches!(tool, Tool::Pointer | Tool::Pencil) {
                let hr = ui.interact(handle, Id::unique(("loop_end", rid)), Sense::click_and_drag());
                if hr.hovered() || hr.dragged() {
                    ui.ctx().set_cursor_icon(CursorIcon::Alias);
                    if let Some(hp) = ui.ctx().pointer_latest_pos() {
                        let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("loop_cursor")));
                        loop_glyph(&lp, hp + vec2(16.0, -12.0), 8.0, Color32::WHITE, true);
                    }
                }
                if hr.drag_started() {
                    if !app.is_region_selected(rid) {
                        app.select_region(track_id, rid);
                    }
                    app.timeline_drag = DragState::LoopDrag { region: rid, accum: 0.0, orig_end: play_end };
                }
                if hr.dragged() {
                    if let DragState::LoopDrag { region, accum, orig_end } = &mut app.timeline_drag {
                        if *region == rid {
                            *accum += hr.drag_delta().x;
                            let t = snap_r(&app.project, g, *orig_end as f64 + (*accum / view.ppt) as f64);
                            set_loop_end(app, rid, t);
                        }
                    }
                }
                if hr.drag_stopped() {
                    app.timeline_drag = DragState::None;
                }
            }
        }
        if rect.right() < lane.left() || rect.left() > lane.right() {
            continue;
        }
        let is_sel = app.is_region_selected(rid);
        let looping = r.looped && play_end > r.end();
        paint_region(&painter, &r, rect, color, is_sel, looping);
        // Con il Flex della traccia attivo la regione audio diventa più scura, come in Logic.
        if r.audio.is_some() && crate::flexview::track_flex(app, track_id) {
            painter.rect_filled(rect.shrink(1.0), CornerRadius::same(3), Color32::from_rgba_unmultiplied(0, 0, 0, 60));
        }
        if !app.arr.hide_chords {
            crate::chordtrack::paint_region_chords(&painter, &r, rect, view);
        }
        // Vista ▸ Mostra data di creazione / di ultima modifica.
        if app.arr.show_created || app.arr.show_modified {
            if let Some(d) = crate::arrmenus::date_label(app, rid) {
                painter.with_clip_rect(rect).text(rect.left_bottom() + vec2(4.0, -2.0), Align2::LEFT_BOTTOM, d, FontId::proportional(9.0), Color32::from_rgb(0x15, 0x16, 0x18));
            }
        }
        if r.audio.is_some() && rect.height() > 20.0 {
            let area = Rect::from_min_max(pos2(rect.left(), rect.top() + 16.0), pos2(rect.right(), rect.bottom() - 2.0));
            // Zoom forma d'onda: ampiezza ingrandita attorno alla linea dello zero, tagliata al riquadro.
            crate::wave::paint_wave_zoom(&painter, &app.project, &app.pool, &r, area, lane, |x| view.tick(x), Color32::from_white_alpha(if r.muted { 70 } else { 170 }), app.arr.wave_zoom_amount());
        }
        if looping {
            paint_loop_frame(&painter, &r, rect, play_end, view, color, is_sel);
        }

        let resp = ui.interact(rect.intersect(lane), Id::unique(("region", rid)), Sense::click_and_drag());
        // Trascinamento verso la traccia Accordi (Chord ID): si ricorda la posizione originale.
        if resp.drag_started() {
            let items: Vec<(u64, u64)> = if app.is_region_selected(rid) {
                app.selected_region_ids().into_iter().filter_map(|i| app.region_ref(i).map(|g| (i, g.start))).collect()
            } else {
                vec![(rid, r.start)]
            };
            egui::DragAndDrop::set_payload(ui.ctx(), crate::chordtrack::RegionChordDrag { items });
        }
        // Cartella take: freccia, Quick Swipe e menu nell'angolo in alto a sinistra.
        if crate::takes_ui::folder_header(app, ui, &r, rect, track_id) || crate::loopbrowser::family_button(app, ui, &r, rect) {
            continue;
        }
        // Vista Flex: attacchi e marcatori; nel corpo della regione il puntatore lavora sui marcatori.
        if crate::flexview::active(app, track_id, &r) {
            crate::flexview::paint(app, &painter, &r, rect, view);
            let t = if alt && tool == Tool::Pointer { Tool::Pointer } else { tool };
            if crate::flexview::interact(app, ui, &resp, &r, rect, view, track_id, t) {
                continue;
            }
        }
        // Zone del puntatore come in Logic: in alto a destra il loop, in basso a destra la durata,
        // in basso a sinistra l'inizio.
        let edge = Rect::from_min_max(pos2(rect.right() - EDGE, rect.top()), rect.max);
        let left_edge = Rect::from_min_max(rect.min, pos2(rect.left() + EDGE, rect.bottom()));
        let tall = rect.height() > 24.0;
        let upper = |p: Pos2| tall && p.y < rect.center().y;
        // Il puntatore Loop compare solo nell'angolo in alto a destra; con il loop già creato la
        // sua durata si cambia dalla fine dell'ultima ripetizione (vedi sotto), qui solo la durata.
        let has_reps = r.looped && play_end > r.end();
        let loop_corner = |p: Pos2| tall && p.y < rect.top() + rect.height() * 0.4;
        let zone = |p: Pos2| -> u8 {
            if edge.contains(p) {
                if loop_corner(p) && !has_reps { 1 } else { 2 }
            } else if left_edge.contains(p) && !upper(p) && !r.is_take_folder() {
                3
            } else {
                0
            }
        };
        // Zone del puntatore facoltative (Impostazioni → Modifica): dissolvenze negli angoli in alto
        // (Alt = loop) e selezione nella metà inferiore.
        let fade_zones = app.editing.fade_zones;
        let marquee_zones = app.editing.marquee_zones;
        let zone_tool = |p: Pos2| -> Option<Tool> {
            if tool != Tool::Pointer {
                return None;
            }
            let corner = p.x < rect.left() + EDGE * 1.5 || p.x > rect.right() - EDGE * 1.5;
            if fade_zones && r.audio.is_some() && upper(p) && corner && !alt {
                Some(Tool::Fade)
            } else if marquee_zones && tall && !upper(p) && zone(p) == 0 {
                Some(Tool::Marquee)
            } else {
                None
            }
        };
        let zone_src = if resp.is_pointer_button_down_on() || resp.dragged() { ui.input(|i| i.pointer.press_origin()) } else { resp.hover_pos() };
        let tool = zone_src.and_then(zone_tool).unwrap_or(tool);
        let hover_zone = if tool == Tool::Pointer || tool == Tool::Pencil { resp.hover_pos().map(zone).unwrap_or(0) } else { 0 };
        let pointer_like = matches!(tool, Tool::Pointer | Tool::Pencil);
        if tool == Tool::Marquee && resp.drag_started() {
            if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                app.timeline_drag = DragState::Range { t0: view.tick(p.x), y0: p.y };
            }
        }
        if tool == Tool::Marquee && resp.drag_stopped() {
            app.timeline_drag = DragState::None;
        }
        let dragging_here = matches!(app.timeline_drag, DragState::Resize { region, .. } | DragState::TrimStart { region, .. } if region == rid);
        if pointer_like && (matches!(hover_zone, 2 | 3) || dragging_here) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        } else if pointer_like && (hover_zone == 1 || matches!(app.timeline_drag, DragState::LoopDrag { region, .. } if region == rid)) {
            // Puntatore Loop, come in Logic: il simbolo accanto al cursore indica che trascinando si crea il loop.
            ui.ctx().set_cursor_icon(CursorIcon::Alias);
            if let Some(h) = ui.ctx().pointer_latest_pos() {
                let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("loop_cursor")));
                loop_glyph(&lp, h + vec2(16.0, -12.0), 8.0, Color32::WHITE, true);
            }
        } else if resp.hovered() {
            ui.ctx().set_cursor_icon(if pointer_like { CursorIcon::Grab } else { tool_cursor(tool) });
        }
        // Anteprima del taglio con le forbici.
        if tool == Tool::Scissors {
            if let Some(h) = resp.hover_pos() {
                let x = view.x(snap_r(&app.project, g, view.tick(h.x)) as f64);
                painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, Color32::WHITE));
            }
        }

        if pointer_like {
            if resp.drag_started() {
                if !app.is_region_selected(rid) {
                    app.select_region(track_id, rid);
                }
                let press = ui.input(|i| i.pointer.press_origin()).map(zone).unwrap_or(0);
                app.timeline_drag = match press {
                    1 => DragState::LoopDrag { region: rid, accum: 0.0, orig_end: play_end },
                    2 => DragState::Resize { region: rid, orig_len: r.length, accum: 0.0, stretch: r.audio.as_ref().filter(|_| alt).map(|c| c.stretch) },
                    3 => DragState::TrimStart { region: rid, orig: Box::new(r.clone()), accum: 0.0 },
                    _ => {
                        if alt {
                            // Alt+trascina: copia (gli originali restano al loro posto).
                            for id in app.selected_region_ids() {
                                if let (Some(t), Some(rg)) = (app.track_of_region(id), app.region_ref(id).cloned()) {
                                    let nid = app.project.alloc_id();
                                    if let Some(tr) = app.project.track_mut(t) {
                                        tr.regions.push(Region { id: nid, ..rg });
                                    }
                                }
                            }
                        }
                        let others: Vec<(u64, u64)> = app.selected_region_ids().into_iter().filter(|&o| o != rid).filter_map(|o| app.region_ref(o).map(|g| (o, g.start))).collect();
                        app.drag_origin_track = Some(track_id);
                        DragState::Move { region: rid, orig_start: r.start, accum: 0.0, others }
                    }
                };
            }
            if resp.dragged() {
                let dx = resp.drag_delta().x;
                let flex_off = if app.snap.flex_downbeat { flex_anchor(app, &r) } else { 0 };
                match &mut app.timeline_drag {
                    DragState::Move { region, orig_start, accum, others } if *region == rid => {
                        *accum += dx;
                        let t = (*orig_start as f64 + (*accum / view.ppt) as f64).max(0.0);
                        // Allinea regioni audio con Flex al tempo forte: si allinea il primo
                        // marcatore Flex invece dell'inizio della regione.
                        let off = flex_off;
                        let new_start = crate::snap::moved(&app.project, g, app.snap.relative, *orig_start + off, t + off as f64).saturating_sub(off);
                        let delta = new_start as i64 - *orig_start as i64;
                        // Il gruppo non può andare prima dell'inizio del brano.
                        let min_other = others.iter().map(|o| o.1).min().unwrap_or(u64::MAX).min(*orig_start) as i64;
                        let delta = delta.max(-min_other);
                        let (orig, others) = (*orig_start, others.clone());
                        if let Some(g) = app.region_mut(rid) {
                            g.start = (orig as i64 + delta) as u64;
                        }
                        for (o, s) in &others {
                            if let Some(g) = app.region_mut(*o) {
                                g.start = (*s as i64 + delta) as u64;
                            }
                        }
                        if app.snap.guides {
                            let moving: Vec<u64> = std::iter::once(rid).chain(others.iter().map(|o| o.0)).collect();
                            let (ns, ne) = ((orig as i64 + delta) as u64, (orig as i64 + delta) as u64 + r.length);
                            app.align_guide = app
                                .project
                                .tracks
                                .iter()
                                .flat_map(|t| t.regions.iter())
                                .filter(|x| !moving.contains(&x.id))
                                .flat_map(|x| [x.start, x.end()])
                                .find(|&b| b == ns || b == ne);
                        }
                    }
                    DragState::Resize { region, orig_len, accum, stretch } if *region == rid => {
                        *accum += dx;
                        let t = (*orig_len as f64 + (*accum / view.ppt) as f64).max(grid as f64);
                        let end = snap_r(&app.project, g, r.start as f64 + t);
                        let new_len = end.saturating_sub(r.start).max(grid.min(PPQ));
                        let (orig_len, s0) = (*orig_len, *stretch);
                        if let (Some(s0), Some(_)) = (s0, &r.audio) {
                            // Alt+trascina il bordo: Flex Time (la durata cambia, l'altezza no).
                            let p = &app.project;
                            let ratio =
                                (p.tick_to_seconds((r.start + new_len) as f64) - p.tick_to_seconds(r.start as f64)) / (p.tick_to_seconds((r.start + orig_len) as f64) - p.tick_to_seconds(r.start as f64)).max(1e-6);
                            let ns = (s0 * ratio).clamp(0.25, 4.0);
                            if let Some(g) = app.region_mut(rid) {
                                for c in g.clips_mut() {
                                    c.set_stretch(ns);
                                    c.follow_tempo = None;
                                }
                            }
                            app.status = engine::tf!("Flex Time: {:.1} %", "Flex Time: {:.1} %", ns * 100.0);
                        } else if let Some(c) = &r.audio {
                            // Regione audio: si accorcia o si allunga fino alla fine del file.
                            if let Some(f) = app.project.audio_file(c.file).cloned() {
                                let secs = app.project.tick_to_seconds((r.start + new_len) as f64) - app.project.tick_to_seconds(r.start as f64);
                                let src_end = c.to_src(c.to_play(c.offset as f64) + secs * f.sample_rate as f64);
                                let frames = ((src_end - c.offset as f64).round().max(1.0) as u64).min(f.frames.saturating_sub(c.offset).max(1));
                                let mut c2 = c.clone();
                                c2.frames = frames;
                                let len = app.project.audio_len_ticks(r.start, c2.play_frames(), f.sample_rate);
                                if let Some(g) = app.region_mut(rid) {
                                    g.length = len;
                                    if let Some(gc) = g.audio.as_mut() {
                                        gc.frames = frames;
                                    }
                                }
                            }
                        } else if let Some(g) = app.region_mut(rid) {
                            g.length = new_len;
                        }
                    }
                    DragState::LoopDrag { region, accum, orig_end } if *region == rid => {
                        *accum += dx;
                        let t = snap_r(&app.project, g, *orig_end as f64 + (*accum / view.ppt) as f64);
                        set_loop_end(app, rid, t);
                    }
                    DragState::TrimStart { region, orig, accum } if *region == rid => {
                        *accum += dx;
                        let orig = (**orig).clone();
                        let raw = (orig.start as f64 + (*accum / view.ppt) as f64).max(0.0);
                        let min_len = grid.min(PPQ);
                        let ns = snap_r(&app.project, g, raw).min(orig.end().saturating_sub(min_len));
                        trim_region_start(app, &orig, ns);
                    }
                    _ => {}
                }
            }
            if resp.drag_stopped() {
                match std::mem::replace(&mut app.timeline_drag, DragState::None) {
                    DragState::Move { region, orig_start, others, .. } => {
                        let moved: Vec<(u64, u64)> = std::iter::once((region, orig_start)).chain(others).collect();
                        // Regione lasciata su una cella Live Loops: la cella ne prende una copia e la
                        // regione torna al suo posto, come in Logic.
                        if let Some((scene, track)) = crate::liveloops::drop_target(app, ui.ctx().pointer_latest_pos()) {
                            for (id, st) in &moved {
                                if let Some(g) = app.region_mut(*id) {
                                    g.start = *st;
                                }
                            }
                            crate::liveloops::drop_region(app, scene, track, region);
                        } else if let Some(scene) = crate::llops::below_grid_scene(app, ui.ctx().pointer_latest_pos()) {
                            // Regioni lasciate sotto le righe della griglia: nuova traccia (con
                            // Maiusc una traccia per regione, manuale).
                            for (id, st) in &moved {
                                if let Some(g) = app.region_mut(*id) {
                                    g.start = *st;
                                }
                            }
                            let regs: Vec<(u64, u64)> = moved.iter().filter_map(|(id, _)| app.track_of_region(*id).map(|t| (t, *id))).collect();
                            let shift = ui.input(|i| i.modifiers.shift);
                            crate::llops::regions_below_grid(app, scene, &regs, shift);
                        } else if !crate::folderui::drop_into_folder(app, region, &moved.iter().map(|m| m.0).collect::<Vec<_>>()) {
                            crate::dragmode::after_move(app, &moved);
                        }
                    }
                    DragState::Resize { region, orig_len, .. } => crate::dragmode::after_resize(app, region, r.start, r.start + orig_len),
                    DragState::TrimStart { region, orig, .. } => crate::dragmode::after_resize(app, region, orig.start, orig.end()),
                    _ => {}
                }
            }
            if resp.clicked() {
                if shift {
                    app.toggle_region_selection(track_id, rid);
                } else {
                    app.select_region(track_id, rid);
                }
            }
            if resp.double_clicked() {
                app.select_region(track_id, rid);
                if r.folder.is_some() {
                    app.enter_folder(rid);
                } else if r.is_take_folder() {
                    // Doppio clic su una cartella take: la apre o la chiude, come in Logic.
                    if let Some(g) = app.region_mut(rid) {
                        g.take_open = !g.take_open;
                    }
                } else if r.audio.is_none() && app.prefs.dblclick_midi != 0 {
                    // Impostazioni ▸ Generali ▸ Modifica ▸ Il doppio clic su una regione MIDI apre.
                    let ctx = ui.ctx().clone();
                    let a = if app.prefs.dblclick_midi == 1 { crate::keys::Action::OpenScoreEditor } else { crate::keys::Action::OpenEventList };
                    app.run_action(&ctx, a);
                } else {
                    app.bottom = Some(BottomTab::PianoRoll);
                    app.pr_scroll_x = 0.0;
                }
            }
        } else if tool == Tool::Fade {
            fade_tool(app, ui, &resp, rect, &r, view, track_id);
        } else if tool == Tool::Solo {
            // Strumento Solo: tenendo premuto, la traccia suona in solo dal punto cliccato.
            if resp.is_pointer_button_down_on() && app.solo_tool.is_none() {
                if let Some(p) = resp.interact_pointer_pos() {
                    // Come in Logic: suona soltanto la regione premuta, dal punto cliccato.
                    app.solo_tool = Some(rid);
                    app.audio.send(engine::Command::SoloRegions(vec![rid]));
                    app.seek(view.tick(p.x) as u64);
                    if !app.playing() {
                        app.toggle_play();
                    }
                }
            }
        } else if matches!(tool, Tool::Gain | Tool::Slip | Tool::Rotate | Tool::Flex) {
            region_extra_tool(app, ui, &resp, rect, &r, view, tool, track_id);
        } else if tool == Tool::Scissors {
            // Forbici come in Logic: si tiene premuto, ci si sposta avanti e indietro (secondo
            // Allinea; Ctrl+Alt/Ctrl+Alt+Shift per passi più fini), il fumetto mostra il punto di
            // taglio e al rilascio si dividono tutte le regioni selezionate. Alt: parti uguali.
            let held = resp.is_pointer_button_down_on() || resp.dragged();
            let release = resp.clicked() || resp.drag_stopped();
            if let Some(p) = resp.interact_pointer_pos().or(resp.hover_pos()) {
                let at = snap_r(&app.project, g, view.tick(p.x)).clamp(r.start, r.end());
                if held {
                    let x = view.x(at as f64);
                    ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("scissors_line"))).line_segment([pos2(x, lane.top()), pos2(x, lane.bottom())], Stroke::new(1.5, Color32::WHITE));
                    crate::piano::help_tag(ui, p, &[(tx("Dividi", "Split"), app.project.format_position(at))]);
                }
                if release {
                    scissors_cut(app, track_id, rid, at, alt);
                }
            }
        } else if resp.clicked() {
            let p = resp.interact_pointer_pos().unwrap_or(rect.center());
            click_tool(app, tool, &r, p, view, alt);
        }
        // Tasto destro (Impostazioni → Modifica): menu Strumenti o terzo strumento.
        match app.editing.right_button {
            1 => {
                if resp.secondary_clicked() {
                    let p = resp.interact_pointer_pos().unwrap_or(rect.center());
                    app.tool_menu = Some((p, false));
                }
            }
            2 => {
                if resp.secondary_clicked() {
                    let p = resp.interact_pointer_pos().unwrap_or(rect.center());
                    let rt = Tool::from_id(&app.editing.right_tool).unwrap_or(Tool::Pointer);
                    match rt {
                        Tool::Pointer | Tool::Pencil => app.select_region(track_id, rid),
                        t => click_tool(app, t, &r, p, view, alt),
                    }
                }
            }
            _ => {}
        }
        if app.editing.right_button == 0 {
            // Clic destro su un'area di dissolvenza: menu della dissolvenza, come in Logic.
            if resp.secondary_clicked() {
                app.arr.fade_menu = resp.interact_pointer_pos().and_then(|p| fade_area_at(app, &r, view, p.x)).map(|is_in| (rid, is_in));
            }
            resp.context_menu(|ui| {
                if let Some((_, is_in)) = app.arr.fade_menu.filter(|f| f.0 == rid) {
                    crate::arrcmds::fade_menu(app, ui, rid, is_in);
                    return;
                }
                crate::arrmenus::region_menu(app, ui, track_id, rid, &r);
            });
        }
    }

    let track = &app.project.tracks[i];
    // Traccia principale di uno stack: riepilogo delle regioni delle secondarie.
    if track.stack.is_some() {
        let members: Vec<(Color32, Vec<Region>)> = app.project.tracks.iter().filter(|t| t.parent == Some(track_id)).map(|t| (theme::track_color(t.color), t.regions.clone())).collect();
        let n = members.len().max(1) as f32;
        let inner = lane.shrink2(vec2(0.0, 3.0));
        for (k, (c, regs)) in members.iter().enumerate() {
            let y0 = inner.top() + inner.height() * k as f32 / n;
            let y1 = inner.top() + inner.height() * (k + 1) as f32 / n;
            for r in regs {
                let rr = Rect::from_min_max(pos2(view.x(r.start as f64), y0), pos2(view.x(r.end() as f64), y1 - 1.0));
                if rr.right() >= lane.left() && rr.left() <= lane.right() {
                    painter.rect_filled(rr, CornerRadius::same(2), c.gamma_multiply(if r.muted { 0.2 } else { 0.55 }));
                }
            }
        }
    }
    // Strumento Selezione: un livello sopra le regioni raccoglie il trascinamento.
    if tool == Tool::Marquee && track.frozen.is_none() {
        let mr = ui.interact(lane, Id::unique(("marquee", track_id)), Sense::click_and_drag());
        if mr.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
        if mr.drag_started() {
            if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                app.timeline_drag = DragState::Range { t0: view.tick(p.x), y0: p.y };
            }
        }
        if mr.drag_stopped() {
            app.timeline_drag = DragState::None;
        }
        if mr.clicked() {
            app.marquee = None;
            if let Some(p) = mr.interact_pointer_pos() {
                app.selected_track = Some(track_id);
                app.seek(snap_r(&app.project, g, view.tick(p.x)));
            }
        }
    }
    // Vista ▸ Tracce ▸ Linee della griglia in primo piano: sopra le regioni.
    if app.prefs.grid_foreground {
        lane_grid(app, &painter, lane, view);
    }
    let track = &app.project.tracks[i];
    // Traccia congelata: le regioni non si modificano (come in Logic).
    if track.frozen.is_some() {
        painter.rect_filled(lane, 0.0, Color32::from_rgba_unmultiplied(0x6c, 0xc8, 0xe8, 28));
        painter.text(lane.right_top() + vec2(-8.0, 4.0), Align2::RIGHT_TOP, tx("Congelata", "Frozen"), FontId::proportional(10.5), Color32::from_rgb(0x9c, 0xe0, 0xf4));
        let block = ui.interact(lane, Id::unique(("frozen_lane", track_id)), Sense::click_and_drag());
        if block.clicked() {
            app.selected_track = Some(track_id);
            app.status = tx("Traccia congelata: scongelala (pulsante F) per modificarne le regioni", "Frozen track: unfreeze it (F button) to edit its regions").into();
        }
    }
}

/// Menu contestuale della traccia.
/// Regione in registrazione (audio): rettangolo rosso che cresce con il cursore.
fn paint_recording(app: &SonoraApp, painter: &egui::Painter, track: u64, lane: Rect, view: View) {
    let Some(ar) = &app.audio_rec else { return };
    if !ar.tracks().contains(&track) || !app.playing() {
        return;
    }
    let pos = app.position();
    let (a, b) = if app.project.loop_enabled { (app.project.loop_start as f64, app.project.loop_end as f64) } else { (ar.start_tick, pos.max(ar.start_tick)) };
    let r = Rect::from_min_max(pos2(view.x(a), lane.top() + 2.0), pos2(view.x(b), lane.bottom() - 2.0));
    painter.rect_filled(r, CornerRadius::same(4), theme::METER_RED.gamma_multiply(0.35));
    painter.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, theme::METER_RED), StrokeKind::Inside);
    painter.with_clip_rect(r).text(r.left_top() + vec2(4.0, 2.0), Align2::LEFT_TOP, engine::tf!("Registrazione {:.1} s", "Recording {:.1} s", ar.seconds()), FontId::proportional(10.5), Color32::WHITE);
}

fn move_region_to_track(app: &mut SonoraApp, rid: u64, target: u64) {
    let Some(src_idx) = app.project.tracks.iter().position(|t| t.regions.iter().any(|r| r.id == rid)) else {
        return;
    };
    if app.project.tracks[src_idx].id == target {
        return;
    }
    let Some(dst_idx) = app.project.tracks.iter().position(|t| t.id == target) else {
        return;
    };
    // Le regioni audio vanno solo su tracce audio e le regioni MIDI solo su tracce MIDI.
    let is_audio = app.project.tracks[src_idx].regions.iter().any(|r| r.id == rid && r.audio.is_some());
    let dst = &app.project.tracks[dst_idx];
    if (!dst.folder && is_audio != dst.is_audio()) || dst.stack.is_some() || dst.frozen.is_some() {
        return;
    }
    let pos = app.project.tracks[src_idx].regions.iter().position(|r| r.id == rid).unwrap();
    let r = app.project.tracks[src_idx].regions.remove(pos);
    app.project.tracks[dst_idx].regions.push(r);
    app.selected_region = Some((target, rid));
    app.selected_track = Some(target);
}

/// Simbolo del loop: freccia circolare.
fn loop_glyph(p: &egui::Painter, c: Pos2, r: f32, col: Color32, bg: bool) {
    if bg {
        p.circle_filled(c, r + 4.0, Color32::from_black_alpha(170));
    }
    let n = 18;
    let a0 = 0.35f32;
    let a1 = std::f32::consts::TAU - 0.35;
    let pts: Vec<Pos2> = (0..=n)
        .map(|k| {
            let a = a0 + (a1 - a0) * k as f32 / n as f32;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    let end = *pts.last().unwrap();
    p.add(egui::Shape::line(pts, Stroke::new(1.6, col)));
    // Punta della freccia (verso il basso, alla fine dell'arco).
    let tip = end + vec2(0.0, 3.5);
    p.add(egui::Shape::convex_polygon(vec![tip, end + vec2(-3.5, -1.5), end + vec2(3.0, -2.5)], col, Stroke::NONE));
}

/// Una ripetizione del loop come in Logic: stesso colore più chiaro, con il contenuto (note o
/// forma d'onda) ripetuto e una tacca a ogni inizio di ripetizione.
fn paint_loop_rep(p: &egui::Painter, app: &SonoraApp, r: &Region, s: u64, e: u64, gr: Rect, lane: Rect, view: View, color: Color32, selected: bool, last: bool) {
    // Come in Logic: stesso riquadro della regione (stesso colore, nessun bordo interno); solo il
    // contenuto ripetuto è più trasparente. Le tacche e il contorno unico si disegnano dopo.
    let color = if r.muted { Color32::from_gray(110) } else { color };
    let rr = if last { 4 } else { 0 };
    // Vista ▸ Tracce ▸ Loop ombreggiati: senza, le ripetizioni hanno il colore pieno della regione.
    let body = if !crate::prefs::shaded_loops() { color.gamma_multiply(if selected { 1.0 } else { 0.85 }) } else if selected { color.gamma_multiply(0.75) } else { color.gamma_multiply(0.45) };
    p.rect_filled(gr, CornerRadius { nw: 0, sw: 0, ne: rr, se: rr }, body);
    let head = Rect::from_min_max(gr.min, pos2(gr.right(), gr.top() + 14.0));
    p.rect_filled(head, CornerRadius { nw: 0, sw: 0, ne: rr, se: 0 }, color.gamma_multiply(if selected { 1.0 } else { 0.8 }));
    let len = e.saturating_sub(s);
    let painter = p.with_clip_rect(gr.intersect(lane));
    if !r.notes.is_empty() && gr.height() > 24.0 {
        let lo = r.notes.iter().map(|n| n.pitch).min().unwrap() as f32;
        let hi = r.notes.iter().map(|n| n.pitch).max().unwrap() as f32;
        let span = (hi - lo).max(12.0);
        let area = Rect::from_min_max(pos2(gr.left(), head.bottom() + 3.0), pos2(gr.right(), gr.bottom() - 3.0));
        for n in &r.notes {
            if n.start >= len || n.start >= r.length {
                continue;
            }
            let x0 = view.x((s + n.start) as f64);
            let x1 = view.x((s + (n.start + n.length).min(len).min(r.length)) as f64).max(x0 + 1.5);
            let y = area.bottom() - (n.pitch as f32 - lo) / span * area.height();
            painter.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(2.0, Color32::from_rgba_unmultiplied(255, 255, 255, if r.muted { 50 } else { 105 })));
        }
    } else if r.audio.is_some() && gr.height() > 20.0 {
        let mut rep = r.clone();
        rep.start = s;
        let area = Rect::from_min_max(pos2(view.x(s as f64), gr.top() + 16.0), pos2(view.x((s + r.length) as f64), gr.bottom() - 2.0));
        crate::wave::paint_wave_zoom(&painter, &app.project, &app.pool, &rep, area, gr.intersect(lane), |x| view.tick(x), Color32::from_white_alpha(if r.muted { 40 } else { 95 }), app.arr.wave_zoom_amount());
    }
}

/// Unisce la regione e le sue ripetizioni in un unico riquadro: cancella i bordi interni, disegna
/// le tacche (in alto e in basso) a ogni ripetizione e il contorno complessivo.
fn paint_loop_frame(p: &egui::Painter, r: &Region, rect: Rect, play_end: u64, view: View, color: Color32, selected: bool) {
    // Regioni motivo in viola, come in Logic.
    let color = if r.muted { Color32::from_gray(110) } else if r.pattern.is_some() { crate::stepeditor::PATTERN_COLOR } else { color };
    let body = if selected { color.gamma_multiply(0.75) } else { color.gamma_multiply(0.45) };
    let headc = color.gamma_multiply(if selected { 1.0 } else { 0.8 });
    let _ = (body, headc);
    let mut b = r.end();
    while b < play_end && r.length > 0 {
        let x = view.x(b as f64);
        let notch = Color32::from_black_alpha(190);
        p.add(egui::Shape::convex_polygon(vec![pos2(x - 3.0, rect.top()), pos2(x + 3.0, rect.top()), pos2(x, rect.top() + 4.0)], notch, Stroke::NONE));
        p.add(egui::Shape::convex_polygon(vec![pos2(x - 3.0, rect.bottom()), pos2(x, rect.bottom() - 4.0), pos2(x + 3.0, rect.bottom())], notch, Stroke::NONE));
        b += r.length;
    }
    let all = Rect::from_min_max(rect.min, pos2(view.x(play_end as f64), rect.bottom()));
    let stroke = if selected { Stroke::new(1.5, Color32::WHITE) } else { Stroke::new(1.0, Color32::from_black_alpha(160)) };
    p.rect_stroke(all, CornerRadius::same(4), stroke, StrokeKind::Inside);
}

/// Imposta la fine del loop di una regione (tick assoluto): oltre la fine della regione il loop
/// è attivo con quella durata, altrimenti si spegne.
fn set_loop_end(app: &mut SonoraApp, rid: u64, t: u64) {
    if let Some(gr) = app.region_mut(rid) {
        let end = gr.end();
        gr.looped = t > end;
        gr.loop_len = if t > end { t - gr.start } else { 0 };
    }
}

pub(crate) fn paint_region(p: &egui::Painter, r: &Region, rect: Rect, color: Color32, selected: bool, open_right: bool) {
    // `open_right`: la regione continua con le ripetizioni del loop (nessun bordo a destra).
    let rr = if open_right { 0 } else { 4 };
    let radius = CornerRadius { nw: 4, sw: 4, ne: rr, se: rr };
    let color = if r.muted { Color32::from_gray(110) } else { color };
    // Come in Logic: corpo nel colore della traccia, intestazione chiara (colore + bianco).
    let body = if selected { color } else { theme::mix(color, Color32::BLACK, 0.08) };
    p.rect_filled(rect, radius, body);
    let head = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 14.0));
    p.rect_filled(head, CornerRadius { nw: 4, ne: rr, sw: 0, se: 0 }, theme::mix(color, Color32::WHITE, if selected { 0.78 } else { 0.70 }));
    let mut name = r.name.clone();
    if r.muted {
        name = engine::tf!("[muto] {name}", "[muted] {name}");
    }
    if r.transpose != 0 {
        name = format!("{name}  {:+}", r.transpose);
    }
    // Nelle cartelle take a sinistra ci sono la freccia, Quick Swipe e il menu; nelle cartelle l'icona.
    let tx0 = if r.is_take_folder() { 146.0 } else if r.folder.is_some() { 18.0 } else { 4.0 };
    let tr = p.with_clip_rect(head.shrink(1.0)).text(head.left_center() + vec2(tx0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(10.5), Color32::from_rgb(0x15, 0x16, 0x18));
    let _ = tr;
    // Anteprima delle note.
    if !r.notes.is_empty() && rect.width() > 4.0 && rect.height() > 24.0 {
        let lo = r.notes.iter().map(|n| n.pitch).min().unwrap() as f32;
        let hi = r.notes.iter().map(|n| n.pitch).max().unwrap() as f32;
        let span = (hi - lo).max(12.0);
        let area = Rect::from_min_max(pos2(rect.left(), head.bottom() + 3.0), pos2(rect.right(), rect.bottom() - 3.0));
        let sx = rect.width() / r.length.max(1) as f32;
        let painter = p.with_clip_rect(area.expand(1.0));
        for n in &r.notes {
            if n.start >= r.length {
                continue;
            }
            let x0 = area.left() + n.start as f32 * sx;
            let x1 = (area.left() + (n.start + n.length).min(r.length) as f32 * sx).max(x0 + 1.5);
            let y = area.bottom() - (n.pitch as f32 - lo) / span * area.height();
            painter.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(2.0, Color32::from_rgba_unmultiplied(255, 255, 255, if r.muted { 90 } else { 190 })));
        }
    }
    // Accordi incorporati (regioni convertite da Session Player): riga in basso nella regione.
    if !r.chords.is_empty() && rect.height() > 30.0 {
        let painter = p.with_clip_rect(rect.shrink(1.0));
        let sx = rect.width() / r.length.max(1) as f32;
        for (t, name) in r.chords.iter().filter(|c| c.0 < r.length) {
            painter.text(pos2(rect.left() + *t as f32 * sx + 3.0, rect.bottom() - 3.0), Align2::LEFT_BOTTOM, name, FontId::proportional(9.5), Color32::from_rgb(0x15, 0x16, 0x18));
        }
    }
    // Automazione di regione: curva gialla del primo parametro, come in Logic.
    if let Some(l) = r.automation.iter().find(|l| !l.points.is_empty()) {
        if rect.height() > 24.0 {
            let (lo, hi, _) = engine::mix::param_range(l.param, None, None);
            let area = Rect::from_min_max(pos2(rect.left(), rect.top() + 16.0), pos2(rect.right(), rect.bottom() - 2.0));
            let sx = rect.width() / r.length.max(1) as f32;
            let y = |v: f32| area.bottom() - ((v - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0) * area.height();
            let pts: Vec<Pos2> = l.points.iter().filter(|q| q.tick < r.length).map(|q| pos2(area.left() + q.tick as f32 * sx, y(q.value))).collect();
            let painter = p.with_clip_rect(area);
            let col = Color32::from_rgb(0xf2, 0xc9, 0x3a);
            if let (Some(first), Some(last)) = (pts.first(), pts.last()) {
                let mut line = vec![pos2(area.left(), first.y)];
                line.extend(pts.iter().copied());
                line.push(pos2(area.right(), last.y));
                painter.add(egui::Shape::line(line, Stroke::new(1.5, col)));
                for q in &pts {
                    painter.circle_filled(*q, 2.5, col);
                }
            }
        }
    }
    crate::folderui::paint_folder(p, r, rect, 14.0);
    if !open_right {
        let stroke = if selected { Stroke::new(1.5, Color32::WHITE) } else { Stroke::new(1.0, Color32::from_black_alpha(160)) };
        p.rect_stroke(rect, radius, stroke, StrokeKind::Inside);
    }
}

/// Sposta l'inizio di una regione lasciando il contenuto al suo posto (bordo sinistro).
/// Distanza (tick) tra l'inizio della regione e il suo primo marcatore Flex (0 senza Flex).
fn flex_anchor(app: &SonoraApp, r: &Region) -> u64 {
    let Some(c) = r.audio.as_ref() else { return 0 };
    let Some(m) = c.flex_markers.iter().min_by_key(|m| m.src) else { return 0 };
    let Some(g) = crate::flexview::Geo::of(app, r) else { return 0 };
    (g.tick_of_play(app, m.dst) - r.start as f64).max(0.0) as u64
}

/// Porta la fine della regione al tick indicato (audio: entro il materiale del file).
pub(crate) fn trim_region_end(app: &mut SonoraApp, orig: &Region, ne: u64) {
    if ne <= orig.start {
        return;
    }
    if let Some(c) = &orig.audio {
        let Some(f) = app.project.audio_file(c.file).cloned() else { return };
        let p = &app.project;
        let secs = p.tick_to_seconds(ne as f64) - p.tick_to_seconds(orig.start as f64);
        let src_end = c.to_src(c.to_play(c.offset as f64) + secs * f.sample_rate as f64).round();
        let src_end = src_end.clamp(c.offset as f64 + 1.0, f.frames.max(c.offset + 1) as f64) as u64;
        let mut c2 = c.clone();
        c2.frames = src_end - c.offset;
        let len = app.project.audio_len_ticks(orig.start, c2.play_frames(), f.sample_rate);
        if let Some(gr) = app.region_mut(orig.id) {
            gr.length = len;
            gr.audio = Some(c2);
        }
    } else if let Some(gr) = app.region_mut(orig.id) {
        gr.length = ne - orig.start;
    }
}

pub(crate) fn trim_region_start(app: &mut SonoraApp, orig: &Region, ns: u64) {
    let delta = ns as i64 - orig.start as i64;
    if let Some(c) = &orig.audio {
        let Some(f) = app.project.audio_file(c.file).cloned() else { return };
        let p = &app.project;
        let secs = p.tick_to_seconds(ns as f64) - p.tick_to_seconds(orig.start as f64);
        let src = c.to_src(c.to_play(c.offset as f64) + secs * f.sample_rate as f64).round();
        let end = (c.offset + c.frames) as f64;
        let new_off = src.clamp(0.0, end - 1.0) as u64;
        let mut c2 = c.clone();
        c2.offset = new_off;
        c2.frames = (end as u64).saturating_sub(new_off).max(1);
        // Fino all'inizio del file: la regione non può andare più indietro.
        let ns = if src < 0.0 { p.seconds_to_tick(p.tick_to_seconds(orig.start as f64) - c.to_play(c.offset as f64) / f.sample_rate as f64).max(0.0).round() as u64 } else { ns };
        let len = app.project.audio_len_ticks(ns, c2.play_frames(), f.sample_rate);
        if let Some(gr) = app.region_mut(orig.id) {
            gr.start = ns;
            gr.length = len;
            gr.audio = Some(c2);
        }
        return;
    }
    let _ = delta;
    // MIDI: le note che restano prima del nuovo inizio vengono nascoste (non eliminate), come in Logic.
    let mut g = orig.clone();
    g.trim_start(ns);
    if let Some(gr) = app.region_mut(orig.id) {
        gr.start = g.start;
        gr.length = g.length;
        gr.notes = g.notes;
        gr.pre_notes = g.pre_notes;
    }
}

/// Strumenti Gain, Slip, Rotate e Flex sulle regioni dell'area delle tracce (User Guide 59–60, 325).
#[allow(clippy::too_many_arguments)]
fn region_extra_tool(app: &mut SonoraApp, ui: &mut Ui, resp: &egui::Response, rect: Rect, r: &Region, view: View, tool: Tool, track_id: u64) {
    let painter = ui.painter_at(rect);
    let id = Id::unique(("extra_tool", r.id));
    match tool {
        Tool::Gain => {
            let Some(clip) = &r.audio else { return };
            // Linea gialla e valore in dB, come in Logic.
            if resp.hovered() || resp.dragged() {
                let y = rect.center().y - (clip.gain_db / 24.0).clamp(-1.0, 1.0) * rect.height() * 0.45;
                painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.5, theme::SOLO));
                painter.text(pos2(rect.left() + 6.0, y - 2.0), Align2::LEFT_BOTTOM, format!("{:+.1} dB", clip.gain_db), FontId::proportional(11.0), theme::SOLO);
            }
            if resp.clicked() && ui.input(|i| i.modifiers.alt) {
                let ids = if app.is_region_selected(r.id) { app.selected_region_ids() } else { vec![r.id] };
                for rid in ids {
                    if let Some(c) = app.region_mut(rid).and_then(|g| g.audio.as_mut()) {
                        c.gain_db = 0.0;
                    }
                }
                return;
            }
            if resp.drag_started() {
                // Con una selezione Marquee il guadagno vale solo per la parte selezionata.
                let inside = app.marquee.as_ref().is_some_and(|m| m.tracks.contains(&track_id) && m.start < r.end() && m.end > r.start);
                let ids = if inside {
                    app.marquee_split()
                } else if app.is_region_selected(r.id) {
                    app.selected_region_ids()
                } else {
                    vec![r.id]
                };
                let orig: Vec<(u64, f32)> = ids.iter().filter_map(|i| app.region_ref(*i).and_then(|g| g.audio.as_ref().map(|c| (*i, c.gain_db)))).collect();
                ui.data_mut(|d| d.insert_temp(id, orig));
            }
            if resp.dragged() {
                let dy = resp.drag_delta().y;
                let acc = ui.data_mut(|d| {
                    let a: &mut f32 = d.get_temp_mut_or_default(id.with("acc"));
                    *a -= dy * 0.1;
                    *a
                });
                let orig: Vec<(u64, f32)> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
                for (rid, g0) in orig {
                    if let Some(c) = app.region_mut(rid).and_then(|g| g.audio.as_mut()) {
                        c.gain_db = ((g0 + acc) * 10.0).round() / 10.0;
                        c.gain_db = c.gain_db.clamp(-60.0, 30.0);
                    }
                }
            }
            if resp.drag_stopped() {
                ui.data_mut(|d| {
                    d.remove::<f32>(id.with("acc"));
                    d.remove::<Vec<(u64, f32)>>(id);
                });
            }
        }
        Tool::Slip | Tool::Rotate => {
            if resp.drag_started() {
                ui.data_mut(|d| d.insert_temp(id, (0.0f32, 0i64)));
            }
            if resp.dragged() {
                let (mut acc, done): (f32, i64) = ui.data(|d| d.get_temp(id)).unwrap_or((0.0, 0));
                acc += resp.drag_delta().x;
                let g = crate::snap::len(&app.project, app.tstep(view.ppt), 0).max(1) as i64;
                let want = ((acc / view.ppt) as i64 / g) * g;
                let step = want - done;
                if step != 0 {
                    let ok = if tool == Tool::Slip { slip_region(app, r.id, step) } else { rotate_region(app, r.id, step, track_id) };
                    if ok {
                        ui.data_mut(|d| d.insert_temp(id, (acc, want)));
                    } else {
                        ui.data_mut(|d| d.insert_temp(id, (acc, done)));
                        app.status = tx("Il contenuto della regione non basta per lo slip", "Not enough source content to slip the region").into();
                    }
                } else {
                    ui.data_mut(|d| d.insert_temp(id, (acc, done)));
                }
            }
        }
        Tool::Flex => {
            let Some(clip) = r.audio.clone() else { return };
            let Some(f) = app.project.audio_file(clip.file).cloned() else { return };
            let sr = f.sample_rate as f64;
            let rs = app.project.tick_to_seconds(r.start as f64);
            let play_of_x = |app: &SonoraApp, x: f32| clip.to_play(clip.offset as f64) + (app.project.tick_to_seconds(view.tick(x)) - rs) * sr;
            if resp.drag_started() {
                let Some(press) = ui.input(|i| i.pointer.press_origin()) else { return };
                let mut src = clip.to_src(play_of_x(app, press.x));
                // Agganciato all'attacco più vicino entro 8 px.
                if let Some(tr) = app.pool.request_transients(clip.file).cloned() {
                    if let Some(&t) = tr.iter().min_by_key(|t| ((clip.to_src(play_of_x(app, press.x)) - **t as f64).abs()) as u64) {
                        let px = (t as f64 - src).abs() / sr;
                        let px = (app.project.seconds_to_tick(rs + px) - r.start as f64) as f32 * view.ppt;
                        if px.abs() < 8.0 {
                            src = t as f64;
                        }
                    }
                }
                let mut markers = clip.flex_markers.clone();
                let src_u = src.round().max(1.0) as u64;
                // Come in Logic: il punto (o l'attacco sotto il puntatore) più gli attacchi
                // precedente e successivo, così lo stiramento resta tra questi.
                let tr = crate::flexview::transients_now(app, &clip);
                let prev = tr.iter().copied().filter(|&t| t < src_u).max();
                let next = tr.iter().copied().filter(|&t| t > src_u).min();
                for k in [prev, next].into_iter().flatten() {
                    if !markers.iter().any(|m| m.src == k) {
                        markers.push(engine::FlexMarker::new(k, clip.to_play(k as f64)));
                    }
                }
                if !markers.iter().any(|m| m.src == src_u) {
                    markers.push(engine::FlexMarker::new(src_u, clip.to_play(src as f64)));
                }
                markers.sort_by_key(|m| m.src);
                if let Some(c) = app.region_mut(r.id).and_then(|g| g.audio.as_mut()) {
                    c.flex_markers = markers;
                }
                ui.data_mut(|d| d.insert_temp(id, src_u));
            }
            if resp.dragged() {
                let Some(src_u): Option<u64> = ui.data(|d| d.get_temp(id)) else { return };
                let Some(cur) = resp.interact_pointer_pos() else { return };
                let Some(c) = app.region_ref(r.id).and_then(|g| g.audio.clone()) else { return };
                let k = c.flex_markers.iter().position(|m| m.src == src_u);
                if let Some(k) = k {
                    let lo = if k > 0 { c.flex_markers[k - 1].dst + 1.0 } else { c.to_play(c.offset as f64) + 1.0 };
                    let hi = c.flex_markers.get(k + 1).map(|m| m.dst - 1.0).unwrap_or(f64::MAX);
                    let dst = play_of_x(app, cur.x).clamp(lo, hi);
                    if let Some(cm) = app.region_mut(r.id).and_then(|g| g.audio.as_mut()) {
                        cm.flex_markers[k].dst = dst;
                    }
                }
            }
            if resp.drag_stopped() {
                ui.data_mut(|d| d.remove::<u64>(id));
            }
            // Marcatori Flex visibili.
            for m in &clip.flex_markers {
                let secs = rs + (m.dst - clip.to_play(clip.offset as f64)) / sr;
                let x = view.x(app.project.seconds_to_tick(secs));
                if x >= rect.left() && x <= rect.right() {
                    painter.line_segment([pos2(x, rect.top() + 14.0), pos2(x, rect.bottom())], Stroke::new(1.0, Color32::from_rgb(0xf0, 0xb0, 0x40)));
                }
            }
        }
        _ => {}
    }
}

/// Slip: sposta il contenuto dentro la regione di `delta` tick (i bordi restano fermi).
pub fn slip_region(app: &mut SonoraApp, rid: u64, delta: i64) -> bool {
    // Manuale: una regione Session Player diventa prima una regione MIDI.
    if app.region_ref(rid).is_some_and(|r| r.session_player.is_some()) {
        crate::sessionplayer::convert_to_midi(app, rid);
    }
    let Some(r) = app.region_ref(rid).cloned() else { return false };
    if let Some(clip) = &r.audio {
        // Audio: lo slip richiede materiale oltre i bordi della regione.
        let Some(f) = app.project.audio_file(clip.file).cloned() else { return false };
        let secs = app.project.tick_to_seconds((r.start as i64 + delta.abs()).max(0) as f64) - app.project.tick_to_seconds(r.start as f64);
        let frames = (secs * f.sample_rate as f64 / clip.stretch.max(1e-6)).round() as i64;
        let new_off = if delta > 0 { clip.offset as i64 - frames } else { clip.offset as i64 + frames };
        if new_off < 0 || new_off as u64 + clip.frames > f.frames {
            return false;
        }
        if let Some(c) = app.region_mut(rid).and_then(|g| g.audio.as_mut()) {
            c.offset = new_off as u64;
            c.flex_markers.clear();
        }
        return true;
    }
    // MIDI: le note si spostano; quelle prima dell'inizio restano nascoste (come il bordo sinistro).
    if let Some(g) = app.region_mut(rid) {
        let all: Vec<(i64, engine::Note)> = g.notes.iter().map(|n| (n.start as i64 + delta, *n)).chain(g.pre_notes.iter().map(|n| (-(n.start as i64) + delta, *n))).collect();
        g.notes = all.iter().filter(|(a, _)| *a >= 0).map(|(a, n)| engine::Note { start: *a as u64, ..*n }).collect();
        g.pre_notes = all.iter().filter(|(a, _)| *a < 0).map(|(a, n)| engine::Note { start: (-a) as u64, ..*n }).collect();
        g.notes.sort_by_key(|n| (n.start, n.pitch));
    }
    true
}

/// Rotate: come lo slip, ma il contenuto che esce da un lato rientra dall'altro.
pub fn rotate_region(app: &mut SonoraApp, rid: u64, delta: i64, track: u64) -> bool {
    if app.region_ref(rid).is_some_and(|r| r.session_player.is_some()) {
        crate::sessionplayer::convert_to_midi(app, rid);
    }
    let Some(r) = app.region_ref(rid).cloned() else { return false };
    let len = r.length as i64;
    if len <= 0 {
        return false;
    }
    if r.audio.is_some() || r.folder.as_ref().is_some_and(|f| f.rotated.is_some()) {
        // Audio (manuale p. 59): cartella a una traccia con due regioni; le rotazioni seguenti
        // spostano il punto di giunzione. La cartella tiene l'id della regione.
        let _ = track;
        return app.project.rotate_audio_region(rid, delta);
    }
    if let Some(g) = app.region_mut(rid) {
        for n in g.notes.iter_mut() {
            n.start = (n.start as i64 + delta).rem_euclid(len) as u64;
        }
        g.notes.sort_by_key(|n| (n.start, n.pitch));
    }
    true
}

/// Strumenti che agiscono con un clic su una regione (Testo, Gomma, Forbici, Unisci, Mute, Zoom).
/// Taglio con le forbici: tutte le regioni selezionate (o solo quella cliccata) alla stessa
/// posizione; con Alt la regione viene divisa in parti uguali alla prima.
fn scissors_cut(app: &mut SonoraApp, track: u64, rid: u64, at: u64, alt: bool) {
    let ids = if app.is_region_selected(rid) { app.selected_region_ids() } else { vec![rid] };
    let mut cut = 0;
    for id in ids {
        let Some(r) = app.region_ref(id).cloned() else { continue };
        let play_end = app.track_of_region(id).and_then(|t| app.project.track(t)).map(|t| app.project.region_play_end(t, &r)).unwrap_or(r.end());
        if at <= r.start || at >= play_end {
            continue;
        }
        let r = if r.looped {
            // Le ripetizioni del loop diventano regioni vere prima del taglio (il suono non cambia).
            if alt && id == rid {
                app.project.loops_to_regions(id);
                match app.region_ref(id).cloned() {
                    Some(r) => r,
                    None => continue,
                }
            } else {
                if app.split_with_loops(id, at).is_some() {
                    cut += 1;
                }
                continue;
            }
        } else {
            r
        };
        if alt && id == rid {
            let len = at - r.start;
            let mut cur = id;
            let mut pos = at;
            while pos < r.end() {
                match app.project.split_region(cur, pos) {
                    Some(next) => {
                        cur = next;
                        cut += 1;
                    }
                    None => break,
                }
                pos += len;
            }
        } else if app.project.split_region(id, at).is_some() {
            cut += 1;
        }
    }
    if cut > 0 {
        app.status = tx("Regione divisa", "Region split").into();
        let _ = track;
    }
}

fn click_tool(app: &mut SonoraApp, tool: Tool, r: &Region, p: Pos2, view: View, alt: bool) {
    let rid = r.id;
    let g = app.tstep(view.ppt);
    match tool {
        Tool::Text => app.rename = Some((crate::app::RenameTarget::Region(rid), r.name.clone())),
        Tool::Eraser => {
            let ids = if app.is_region_selected(rid) { app.selected_region_ids() } else { vec![rid] };
            for t in &mut app.project.tracks {
                t.regions.retain(|g| !ids.contains(&g.id));
            }
            app.clear_region_selection();
        }
        Tool::Scissors => {
            let at = snap_r(&app.project, g, view.tick(p.x));
            app.split_region(rid, at)
        }
        Tool::Glue => app.glue_regions(rid),
        Tool::Mute => {
            let ids = if app.is_region_selected(rid) { app.selected_region_ids() } else { vec![rid] };
            let to = !r.muted;
            for id in ids {
                if let Some(g) = app.region_mut(id) {
                    g.muted = to;
                }
            }
        }
        Tool::Zoom => zoom_at(app, view, p.x, if alt { 1.0 / 1.6 } else { 1.6 }),
        _ => {}
    }
}


/// Il punto `x` cade nella dissolvenza in entrata (true) o in uscita (false) di una regione audio?
fn fade_area_at(app: &SonoraApp, r: &Region, view: View, x: f32) -> Option<bool> {
    let c = r.audio.as_ref()?;
    let pr = &app.project;
    let at = |ms: f32, from_end: bool| -> f32 {
        let s = if from_end { pr.tick_to_seconds(r.end() as f64) - ms as f64 / 1000.0 } else { pr.tick_to_seconds(r.start as f64) + ms as f64 / 1000.0 };
        view.x(pr.seconds_to_tick(s))
    };
    if c.fade_in_ms > 0.0 && x <= at(c.fade_in_ms, false).max(view.x(r.start as f64) + 4.0) {
        return Some(true);
    }
    if c.fade_out_ms > 0.0 && x >= at(c.fade_out_ms, true).min(view.x(r.end() as f64) - 4.0) {
        return Some(false);
    }
    None
}

/// Strumento Dissolvenza come in Logic: trascinando sull'inizio o sulla fine si crea la
/// dissolvenza; trascinando sulla giunzione con la regione successiva si crea una dissolvenza
/// incrociata; trascinando in verticale dentro una dissolvenza se ne cambia la curva; Alt+clic
/// (o doppio clic) la toglie.
pub(crate) fn fade_tool(app: &mut SonoraApp, ui: &mut Ui, resp: &egui::Response, rect: Rect, r: &Region, view: View, track_id: u64) {
    let Some(clip) = r.audio.clone() else { return };
    let rid = r.id;
    let pr = &app.project;
    let secs_px = |ms: f32, from_end: bool| -> f32 {
        let s = if from_end { pr.tick_to_seconds(r.end() as f64) - ms as f64 / 1000.0 } else { pr.tick_to_seconds(r.start as f64) + ms as f64 / 1000.0 };
        view.x(pr.seconds_to_tick(s))
    };
    let fin_x = secs_px(clip.fade_in_ms, false);
    let fout_x = secs_px(clip.fade_out_ms, true);
    let mode_id = Id::unique(("fade_mode", rid));
    let alt = ui.input(|i| i.modifiers.alt);
    let in_fade = |x: f32| (clip.fade_in_ms > 0.0 && x <= fin_x) || (clip.fade_out_ms > 0.0 && x >= fout_x);
    if (resp.clicked() && alt) || resp.double_clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            if in_fade(p.x) || resp.double_clicked() {
                if let Some(c) = app.region_mut(rid).and_then(|g| g.audio.as_mut()) {
                    if p.x <= fin_x || resp.double_clicked() {
                        c.fade_in_ms = 0.0;
                    }
                    if p.x >= fout_x || resp.double_clicked() {
                        c.fade_out_ms = 0.0;
                        c.fade_out_type = engine::FadeType::Out;
                    }
                }
            }
        }
        return;
    }
    if resp.drag_started() {
        if let Some(o) = ui.input(|i| i.pointer.press_origin()) {
            // 0 = entrata, 1 = uscita, 2 = curva in entrata, 3 = curva in uscita.
            let m: u8 = if clip.fade_in_ms > 0.0 && o.x <= fin_x && o.x > rect.left() + 3.0 {
                2
            } else if clip.fade_out_ms > 0.0 && o.x >= fout_x && o.x < rect.right() - 3.0 {
                3
            } else if o.x < rect.center().x {
                0
            } else {
                1
            };
            ui.data_mut(|d| d.insert_temp(mode_id, m));
        }
    }
    if !resp.dragged() {
        if resp.drag_stopped() {
            // Ultima dissolvenza modificata (Applica di nuovo l'ultima dissolvenza).
            if let Some(c) = app.region_ref(rid).and_then(|g| g.audio.clone()) {
                app.arr.last_fade = Some(crate::arrcmds::FadeSpec { fade_in_ms: c.fade_in_ms, fade_out_ms: c.fade_out_ms, in_curve: c.fade_in_curve, out_curve: c.fade_out_curve, out_type: c.fade_out_type, in_speed: c.fade_in_speed, out_speed: c.fade_out_speed });
            }
        }
        return;
    }
    let (Some(o), Some(p)) = (ui.input(|i| i.pointer.press_origin()), resp.interact_pointer_pos()) else { return };
    let mode: u8 = ui.data(|d| d.get_temp(mode_id)).unwrap_or(0);
    if mode >= 2 {
        let dy = resp.drag_delta().y / 80.0;
        if let Some(c) = app.region_mut(rid).and_then(|g| g.audio.as_mut()) {
            if mode == 2 {
                c.fade_in_curve = (c.fade_in_curve - dy).clamp(-1.0, 1.0);
            } else {
                c.fade_out_curve = (c.fade_out_curve - dy).clamp(-1.0, 1.0);
            }
        }
        return;
    }
    let (t0, t1) = (view.tick(o.x.min(p.x)), view.tick(o.x.max(p.x)));
    // Dissolvenza incrociata: il trascinamento attraversa la fine della regione e l'inizio della
    // successiva (anche se non sono a contatto).
    let next = app.project.track(track_id).and_then(|t| t.regions.iter().filter(|n| n.id != rid && n.audio.is_some() && n.start >= r.start && n.start + 1 >= r.end().min(n.start)).filter(|n| n.start > r.start).min_by_key(|n| n.start).cloned());
    if mode == 1 {
        if let Some(n) = next.clone().filter(|n| t0 < r.end() as f64 && t1 > n.start as f64) {
            let len = (app.project.tick_to_seconds(t1) - app.project.tick_to_seconds(t0)) * 1000.0;
            // La regione precedente arriva fino alla giunzione con la successiva.
            if let Some(g) = app.region_mut(rid) {
                if g.end() < n.start {
                    g.length = n.start - g.start;
                }
                if let Some(c) = g.audio.as_mut() {
                    c.fade_out_ms = len.max(1.0) as f32;
                    c.fade_out_type = engine::FadeType::X;
                }
            }
            return;
        }
    }
    let pr = &app.project;
    let tick = view.tick(p.x).clamp(r.start as f64, r.end() as f64);
    let ms = if mode == 0 { (pr.tick_to_seconds(tick) - pr.tick_to_seconds(r.start as f64)) * 1000.0 } else { (pr.tick_to_seconds(r.end() as f64) - pr.tick_to_seconds(tick)) * 1000.0 };
    if let Some(c) = app.region_mut(rid).and_then(|g| g.audio.as_mut()) {
        if mode == 0 {
            c.fade_in_ms = ms.max(0.0) as f32;
        } else {
            c.fade_out_ms = ms.max(0.0) as f32;
            if c.fade_out_type.is_cross() && next.is_none() {
                c.fade_out_type = engine::FadeType::Out;
            }
        }
    }
}

/// Disposizione di Allinea/Trascina nella barra dell'area tracce.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SnapDragLayout {
    /// «Allinea:» e «Trascina:» con i due menu a comparsa (finiscono 283 pt prima del bordo destro).
    Wide,
    /// Pulsante «…» (41×23 a −319, come l'AX a 1440 con l'Inspector) con le due liste.
    More,
    /// Non c'è spazio nemmeno per il pulsante.
    Hidden,
}

/// Sceglie la disposizione dato il bordo destro degli elementi di sinistra e il bordo destro
/// della barra.
pub(crate) fn snapdrag_layout(left_end: f32, right: f32) -> SnapDragLayout {
    // Etichetta «Allinea:» (~52 pt) + 8 + menu 140 + 8 + «Trascina:» (~62) + 8 + menu 187.
    if right - 800.0 >= left_end + 12.0 {
        SnapDragLayout::Wide
    } else if right - 319.0 >= left_end + 12.0 {
        SnapDragLayout::More
    } else {
        SnapDragLayout::Hidden
    }
}

/// Fondo di un gruppo segmentato della barra dei menu locali (PNG: #585858, bordo #414141,
/// raggio 5; segmento acceso blu #276eb8; divisori #424242).
pub(crate) fn seg_group(ui: &Ui, rects: &[Rect], on: &[bool]) {
    if rects.is_empty() {
        return;
    }
    // Logic 13: pillola #363636 raggio 7 senza bordo, segmento acceso blu #0667b4 (raggio 7),
    // divisori #4a4a4a fra i segmenti spenti.
    let all = rects.iter().skip(1).fold(rects[0], |a, r| a.union(*r));
    let p = ui.painter();
    p.rect_filled(all, CornerRadius::same(7), theme::WIDGET_BG);
    for (k, r) in rects.iter().enumerate() {
        let lit = on.get(k).copied().unwrap_or(false);
        if lit {
            p.rect_filled(*r, CornerRadius::same(7), theme::BLUE_ON);
        }
        let prev_lit = k > 0 && on.get(k - 1).copied().unwrap_or(false);
        if k > 0 && !lit && !prev_lit {
            p.line_segment([pos2(r.left() + 0.5, r.top() + 5.0), pos2(r.left() + 0.5, r.bottom() - 5.0)], Stroke::new(1.0, Color32::from_rgb(0x4a, 0x4a, 0x4a)));
        }
    }
}

/// Pulsante di un menu locale segmentato: testo bianco 13 pt a 10 pt dal bordo, chevron a destra.
pub(crate) fn seg_menu_button(ui: &mut Ui, rect: Rect, label: &str, k: usize) -> egui::Response {
    let resp = ui.interact(rect, Id::new(("seg_menu", label, k)), Sense::click());
    let p = ui.painter();
    if resp.is_pointer_button_down_on() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp)) {
        p.rect_filled(rect, CornerRadius::same(7), Color32::from_gray(0x4a));
    }
    p.text(pos2(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(13.0), theme::TEXT);
    crate::widgets::paint_glyph(p, pos2(rect.right() - 11.0, rect.center().y), crate::widgets::Glyph::ChevronDown, Color32::from_gray(0xc8));
    resp
}

/// Menu a comparsa di Logic 13 («Smart», «Nessuna sovrapposizione»): testo a +12 e frecce su/giù
/// a −14 dal bordo destro.
pub(crate) fn popup_button(ui: &mut Ui, rect: Rect, label: &str, k: usize) -> egui::Response {
    let resp = ui.interact(rect, Id::new(("seg_popup", k)), Sense::click());
    let p = ui.painter();
    if resp.is_pointer_button_down_on() {
        p.rect_filled(rect, CornerRadius::same(7), Color32::from_gray(0x4a));
    }
    p.with_clip_rect(rect.shrink2(vec2(8.0, 0.0))).text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(13.0), Color32::WHITE);
    crate::widgets::paint_glyph(p, pos2(rect.right() - 14.0, rect.center().y), crate::widgets::Glyph::UpDown, Color32::from_gray(0xd0));
    resp
}

/// Cursore di zoom della barra: guida sottile e pallino chiaro (PNG: guida #2f2f2f, pallino #939293).
pub(crate) fn zoom_slider(ui: &mut Ui, rect: Rect, f: &mut f32, id: &str) -> egui::Response {
    let mut resp = ui.interact(rect, Id::new(id), Sense::click_and_drag());
    if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
        let nf = ((p.x - rect.left() - 7.0) / (rect.width() - 14.0)).clamp(0.0, 1.0);
        if (nf - *f).abs() > 1e-4 {
            *f = nf;
            resp.mark_changed();
        }
    }
    // Logic 13: guida #333333 alta 4, parte sinistra blu #0666b3, maniglia chiara #dddddd 18×13.
    let p = ui.painter();
    let cy = rect.center().y;
    let x = rect.left() + 7.0 + *f * (rect.width() - 14.0);
    p.rect_filled(Rect::from_min_max(pos2(rect.left() + 1.0, cy - 2.0), pos2(rect.right() - 1.0, cy + 2.0)), CornerRadius::same(2), Color32::from_rgb(0x33, 0x33, 0x33));
    p.rect_filled(Rect::from_min_max(pos2(rect.left() + 1.0, cy - 2.0), pos2(x, cy + 2.0)), CornerRadius::same(2), Color32::from_rgb(0x06, 0x66, 0xb3));
    p.rect_filled(Rect::from_center_size(pos2(x, cy), vec2(18.0, 13.0)), CornerRadius::same(6), Color32::from_rgb(0xdd, 0xdd, 0xdd));
    resp
}

#[cfg(test)]
mod snapdrag_tests {
    use super::*;

    #[test]
    fn allinea_trascina_come_logic() {
        // Logic 13 a 2560 con l'Inspector: strumenti centrati 1355…1442, Allinea/Trascina in barra.
        assert_eq!(snapdrag_layout(1442.0, 2560.0), SnapDragLayout::Wide);
        // Finestra 1440 con l'Inspector: strumenti 795…882, i due menu nel menu «…».
        assert_eq!(snapdrag_layout(882.0, 1440.0), SnapDragLayout::More);
        // Finestra molto stretta: niente sovrapposizioni.
        assert_eq!(snapdrag_layout(237.0 + 644.0, 237.0 + 900.0), SnapDragLayout::Hidden);
    }
}

/// Tracce globali sotto il righello (area tracce e, con `gsalt` 1, Piano roll: manuale «global
/// tracks can be displayed in the Tracks area and in the time-based editors … below the ruler»).
/// Restituisce la y sotto l'ultima traccia.
#[allow(clippy::too_many_arguments)]
pub fn global_rows(app: &mut SonoraApp, ui: &mut Ui, full: Rect, lanes_left: f32, mut y: f32, view: View, tpb: u64, gsalt: u64) -> f32 {
    GSALT.with(|c| c.set(gsalt));
    let gh = |i: usize, d: f32| if app.global_heights[i] > 0.0 { app.global_heights[i] } else { d };
    let rows: [(&str, f32); 7] = [
        (tx("Arrangiamento", "Arrangement"), gh(0, GLOBAL_H)),
        (tx("Marcatore", "Marker"), gh(1, GLOBAL_H)),
        (tx("Accordo", "Chord"), gh(2, GLOBAL_H)),
        (tx("Trasposizione", "Transposition"), gh(3, TEMPO_H)),
        (tx("Ritmo", "Tempo"), gh(4, TEMPO_H)),
        (tx("Metro e armatura", "Signature"), gh(5, GLOBAL_H)),
        (tx("Volume", "Volume"), gh(6, TEMPO_H)),
    ];
    const ORDER: [usize; 7] = [0, 1, 4, 5, 2, 3, 6];
    // Traccia globale singola: se ne vede una sola, scelta dal nome nell'intestazione.
    let single = if app.global_rows[app.global_single_row] { Some(app.global_single_row) } else { ORDER.iter().copied().find(|&i| app.global_rows[i]) };
    // Traccia Filmato (Fase 18): dopo Arrangiamento e Marcatore, come in Logic.
    // Traccia Filmato e Mappatura battiti solo nell'area tracce.
    let mut movie_done = app.global_single || gsalt != 0;
    for i in ORDER {
        let (label, h) = &rows[i];
        let h = *h;
        if !movie_done && i > 1 {
            movie_done = true;
            y = crate::movie::track_row(app, ui, full.left(), lanes_left, full.right(), y, view);
        }
        if !app.global_rows[i] || (app.global_single && single != Some(i)) {
            continue;
        }
        let head = Rect::from_min_max(pos2(full.left(), y), pos2(lanes_left, y + h));
        let lane = Rect::from_min_max(pos2(lanes_left, y), pos2(full.right(), y + h));
        ui.painter().rect_filled(head, 0.0, theme::PANEL);
        ui.painter().text(head.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, if app.global_single { format!("{label} ⌄") } else { label.to_string() }, FontId::proportional(11.0), theme::TEXT_DIM);
        if app.global_single {
            let lr = Rect::from_min_size(head.min, vec2(head.width() - 30.0, h));
            let resp = ui.interact(lr, gid(("global_single_pick", i)), Sense::click());
            egui::Popup::menu(&resp).show(|ui| {
                for k in ORDER {
                    if app.global_rows[k] && crate::theme::sel_label(ui, k == i, rows[k].0).clicked() {
                        app.global_single_row = k;
                        ui.close();
                    }
                }
            });
        }
        // Traccia Marcatori: menu dell'intestazione con i set di marcatori (Fase 18).
        if i == 1 && !app.global_single {
            let lr = Rect::from_min_size(head.min, vec2(head.width() - 30.0, h));
            let resp = ui.interact(lr, gid("marker_head_menu"), Sense::click());
            egui::Popup::menu(&resp).show(|ui| {
                crate::theme::menu_btn(ui, tx("Set di marcatori", "Marker Sets"), |ui| crate::movieaudio::marker_set_items(app, ui));
            });
        }
        // Pulsante "+" nell'intestazione, come in Logic (Arrangiamento, Marker, Accordi, Tempo in chiave).
        if matches!(i, 0 | 1 | 2 | 5) {
            let b = Rect::from_center_size(pos2(head.right() - 14.0, head.center().y), vec2(16.0, 14.0));
            let tip = match i {
                0 => tx("Aggiungi marker di arrangiamento", "Add Arrangement Marker"),
                1 => tx("Aggiungi marker al cursore", "Add Marker"),
                2 => tx("Aggiungi accordo al cursore", "Add Chord"),
                _ => tx("Aggiungi metro o armatura", "Add Signature"),
            };
            let r = ui.interact(b, gid(("global_plus", i)), Sense::click()).on_hover_text(tip);
            ui.painter().rect_filled(b, CornerRadius::same(3), if r.hovered() { Color32::from_gray(80) } else { Color32::from_gray(55) });
            ui.painter().text(b.center(), Align2::CENTER_CENTER, "+", FontId::proportional(12.0), theme::TEXT);
            if r.clicked() {
                match i {
                    0 => add_arrangement_marker(app),
                    1 => add_marker_at_playhead(app),
                    2 => add_chord_at_playhead(app),
                    _ => {}
                }
            }
            if i == 5 {
                egui::Popup::menu(&r).show(|ui| {
                    let pos = app.position().max(0.0) as u64;
                    if crate::theme::btn(ui, tx("Crea cambio di metro", "Create Time Signature Change")).clicked() {
                        new_signature_dialog(app, false, pos);
                    }
                    if crate::theme::btn(ui, tx("Crea cambio di armatura di chiave", "Create Key Signature Change")).clicked() {
                        new_signature_dialog(app, true, pos);
                    }
                });
            }
        }
        ui.painter().rect_filled(lane, 0.0, theme::LANE_ALT);
        ui.painter().line_segment([head.left_bottom(), lane.right_bottom()], Stroke::new(1.0, Color32::BLACK));
        // Bordo inferiore dell'intestazione: trascina per cambiare l'altezza della riga.
        let grip = Rect::from_min_max(pos2(head.left(), head.bottom() - 3.0), pos2(head.right(), head.bottom() + 2.0));
        let gr = ui.interact(grip, gid(("global_h", i)), Sense::drag()).on_hover_cursor(CursorIcon::ResizeVertical);
        if gr.dragged() {
            app.global_heights[i] = (h + gr.drag_delta().y).clamp(14.0, 120.0);
        }
        match i {
            0 => arrangement_row(app, ui, lane, view, tpb),
            1 => marker_row(app, ui, lane, view, tpb),
            2 => crate::chordtrack::chord_row(app, ui, lane, view),
            3 => transpose_row(app, ui, lane, view),
            4 => tempo_row(app, ui, lane, view, tpb),
            5 => signature_row(app, ui, lane, view),
            _ => volume_row(app, ui, lane, view),
        }
        y += h;
    }
    if !movie_done {
        y = crate::movie::track_row(app, ui, full.left(), lanes_left, full.right(), y, view);
    }
    // Beat mapping track (sotto le altre tracce globali).
    if app.show_beat_map && gsalt == 0 {
        let bm_h = GLOBAL_H;
        let head = Rect::from_min_max(pos2(full.left(), y), pos2(lanes_left, y + bm_h));
        let lane = Rect::from_min_max(pos2(lanes_left, y), pos2(full.right(), y + bm_h));
        ui.painter().rect_filled(head, 0.0, theme::PANEL);
        ui.painter().text(head.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, tx("Mappatura battiti", "Beat Mapping"), FontId::proportional(11.0), theme::TEXT_DIM);
        ui.painter().line_segment([head.left_bottom(), lane.right_bottom()], Stroke::new(1.0, Color32::BLACK));
        crate::smarttempo::beat_map_row(app, ui, lane, view);
        y += bm_h;
    }
    GSALT.with(|c| c.set(0));
    y
}

thread_local! {
    /// Sale degli id delle tracce globali: 0 area tracce, 1 Piano roll (le due viste possono
    /// essere aperte insieme).
    static GSALT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Id di un elemento delle tracce globali (distinto per vista).
pub fn gid(x: impl std::hash::Hash + std::fmt::Debug) -> Id {
    Id::new(x).with(GSALT.with(|c| c.get()))
}

#[cfg(test)]
mod zoom_tests {
    use engine::{PPQ, Region};

    fn app_with_region(bars: u64) -> crate::app::SonoraApp {
        let mut app = crate::menumodel::parity::base_app();
        let len = app.project.ticks_per_bar() * bars;
        app.project.tracks[0].regions.push(Region::new(9001, "R", 0, len, Vec::new()));
        app
    }

    /// Bug 28/11: lo zoom automatico orizzontale fa riempire alle regioni la larghezza delle
    /// corsie (prima usava la fine del progetto, 64 misure, e restava al minimo).
    #[test]
    fn zoom_automatico_orizzontale_riempie_la_larghezza() {
        let mut app = app_with_region(4);
        app.px_per_beat = 30.0;
        app.arr.auto_zoom = true;
        for w in [800.0f32, 1400.0] {
            super::auto_zoom_h(&mut app, w);
            let right = 9.0 + 16.0 * app.px_per_beat;
            assert!((right - (w - 20.0)).abs() < 0.5, "fine delle regioni a {right} su {w}");
        }
        // Spegnendolo torna lo zoom di prima.
        app.arr.auto_zoom = false;
        super::auto_zoom_h(&mut app, 1400.0);
        assert_eq!(app.px_per_beat, 30.0);
        let _ = PPQ;
    }

    /// Uno zoom manuale con lo zoom automatico acceso lo spegne e resta quello scelto.
    #[test]
    fn zoom_manuale_spegne_lo_zoom_automatico() {
        let mut app = app_with_region(4);
        app.arr.auto_zoom = true;
        super::auto_zoom_h(&mut app, 1000.0);
        app.px_per_beat = 77.0;
        super::auto_zoom_h(&mut app, 1000.0);
        assert!(!app.arr.auto_zoom);
        assert_eq!(app.px_per_beat, 77.0);
        // Verticale: accende, riempie l'altezza, spegnendolo torna l'altezza di prima.
        app.track_height = 60.0;
        app.arr.auto_zoom_v = true;
        super::auto_zoom_v(&mut app, 600.0);
        assert!((app.track_height - 600.0 / app.project.tracks.len() as f32).abs() < 0.01 || app.track_height == 240.0);
        app.arr.auto_zoom_v = false;
        super::auto_zoom_v(&mut app, 600.0);
        assert_eq!(app.track_height, 60.0);
    }

    /// Zoom forma d'onda: spento = 1×, acceso con un clic = ampiezza predefinita, regolabile.
    #[test]
    fn zoom_forma_d_onda_ingrandisce_l_ampiezza() {
        let mut a = crate::arrcmds::ArrState::default();
        assert_eq!(a.wave_zoom_amount(), 1.0);
        a.waveform_zoom = true;
        assert_eq!(a.wave_zoom_amount(), crate::arrcmds::WAVE_ZOOM_DEFAULT);
        a.waveform_zoom_amt = 5.0;
        assert_eq!(a.wave_zoom_amount(), 5.0);
    }
}

#[cfg(test)]
mod tool_tests {
    use super::*;

    /// Menu Strumenti dell'area tracce come il dump AX e il PNG: 17 voci nell'ordine di Logic,
    /// nessuna scorciatoia nel menu del pulsante, 285 × 417 pt.
    #[test]
    fn menu_strumenti_come_logic() {
        let dump: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("/home/claude/audit26/audit/ax/menu/locale_IT_area_tracce_strumento_clic_sinistro.json").unwrap_or_else(|_| "[]".into())).unwrap();
        if let Some(items) = dump.get(0).and_then(|m| m.get("items")).and_then(|v| v.as_array()) {
            let logic: Vec<String> = items.iter().map(|i| i["title"].as_str().unwrap_or("").replace(['"', '“', '”'], "\"")).collect();
            let son: Vec<String> = Tool::TIMELINE.iter().map(|t| t.label().replace(['"', '“', '”'], "\"")).collect();
            assert_eq!(logic, son);
            assert!(items.iter().all(|i| i["key"].is_null()), "nessuna scorciatoia nel menu del pulsante");
        }
        assert_eq!(tool_menu_size(Tool::TIMELINE.len()), (285.0, 417.0));
    }

    /// Strumento Zoom: il trascinamento ingrandisce la zona fino a riempire la vista, il clic
    /// sullo sfondo torna allo zoom di prima.
    #[test]
    fn strumento_zoom_come_il_manuale() {
        let mut app = crate::menumodel::parity::base_app();
        app.px_per_beat = 40.0;
        app.scroll_x = 0.0;
        let view = View { left: 0.0, ppt: 40.0 / PPQ as f32, scroll: 0.0 };
        // Da 1 a 2 battute (160 px a 40 px per battito) su una vista larga 800.
        zoom_tool_rect(&mut app, view, 160.0, 320.0, 800.0);
        assert!((app.px_per_beat - 200.0).abs() < 0.5, "{}", app.px_per_beat);
        assert!((app.scroll_x - 800.0).abs() < 1.0, "{}", app.scroll_x);
        zoom_tool_back(&mut app);
        assert_eq!((app.px_per_beat, app.scroll_x), (40.0, 0.0));
        // In verticale: 50 pt di tracce su un'area alta 400 → tracce 8 volte più alte (max 240),
        // la zona trascinata va in cima; il clic sullo sfondo ripristina altezza e scorrimento.
        app.track_height = 28.0;
        app.zoom_vbody = (100.0, 400.0, 30.0);
        app.arr.auto_zoom_v = true;
        zoom_tool_rect_v(&mut app, 150.0, 200.0);
        assert!((app.track_height - 224.0).abs() < 0.01, "{}", app.track_height);
        assert!((app.zoom_vscroll_set.unwrap() - 80.0 * 8.0).abs() < 0.5);
        assert!(!app.arr.auto_zoom_v);
        zoom_tool_back(&mut app);
        assert_eq!(app.track_height, 28.0);
        assert_eq!(app.zoom_vscroll_set, Some(30.0));
    }

    /// Slip e Ruota su una regione Session Player la convertono prima in regione MIDI; il Muto
    /// applica lo stato della regione cliccata a tutte le selezionate.
    #[test]
    fn slip_ruota_e_muto() {
        let mut app = crate::menumodel::parity::base_app();
        let t = app.add_session_player_track(engine::model::SessionPlayerKind::Drummer, None, false);
        let rid = app.project.track(t).unwrap().regions[0].id;
        assert!(slip_region(&mut app, rid, PPQ as i64));
        assert!(app.project.region_by_id(rid).unwrap().session_player.is_none());
        let first = app.project.region_by_id(rid).unwrap().notes.first().map(|n| n.start);
        assert!(first.is_some());
        assert!(rotate_region(&mut app, rid, PPQ as i64, t));
    }

    /// Ruota su una regione audio: cartella a una traccia con due regioni (stesso id della
    /// regione); una seconda rotazione sposta la giunzione e le regioni restano due.
    #[test]
    fn ruota_audio_crea_la_cartella() {
        let mut app = crate::menumodel::parity::base_app();
        let t = app.project.tracks[0].id;
        let fid = app.project.alloc_id();
        app.project.audio_files.push(engine::model::AudioFileRef { id: fid, path: "v.wav".into(), name: "v".into(), sample_rate: 48000, channels: 1, frames: 48000 * 8 });
        let mut r = engine::Region::new(app.project.alloc_id(), "Voce".to_string(), 0, PPQ * 8, Vec::new());
        r.audio = Some(engine::AudioClip { file: fid, frames: 48000 * 8, ..Default::default() });
        let rid = r.id;
        app.project.track_mut(t).unwrap().regions.push(r);
        assert!(rotate_region(&mut app, rid, PPQ as i64, t));
        let f = app.project.region_by_id(rid).unwrap().clone();
        let fc = f.folder.as_ref().expect("cartella");
        assert_eq!(fc.lanes.len(), 1);
        assert_eq!(fc.lanes[0].track, t);
        let lens: Vec<(u64, u64)> = fc.lanes[0].regions.iter().map(|r| (r.start, r.length)).collect();
        assert_eq!(lens, vec![(0, PPQ), (PPQ, PPQ * 7)]);
        assert_eq!(app.project.track(t).unwrap().regions.iter().filter(|r| r.start < PPQ * 8).count(), 1);
        assert!(rotate_region(&mut app, rid, PPQ as i64 * 2, t));
        let f = app.project.region_by_id(rid).unwrap().clone();
        let lens: Vec<(u64, u64)> = f.folder.as_ref().unwrap().lanes[0].regions.iter().map(|r| (r.start, r.length)).collect();
        assert_eq!(lens, vec![(0, PPQ * 3), (PPQ * 3, PPQ * 5)]);
    }
}
