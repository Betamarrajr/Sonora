//! Editor piano roll della regione selezionata.

use crate::app::{BottomTab, SonoraApp, Tool};
use crate::theme;
use crate::widgets::hscrollbar;
use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use engine::lang::tx;
use engine::{InstrumentKind, Note, PPQ};

const EDGE: f32 = 5.0;

#[derive(Clone, PartialEq)]
pub enum DragState {
    None,
    Move {
        press: Pos2,
        orig: Vec<(usize, u64, u8)>,
    },
    Resize {
        press: Pos2,
        orig: Vec<(usize, u64)>,
    },
    /// Bordo sinistro: inizio della nota (la fine resta ferma).
    ResizeStart {
        press: Pos2,
        orig: Vec<(usize, u64, u64)>,
    },
    Marquee {
        press: Pos2,
    },
    /// Maniglie tempo: `right` = maniglia destra; `stretch` = parte alta (allunga le note),
    /// parte bassa = sposta solo il bordo.
    TimeHandle {
        right: bool,
        stretch: bool,
        range: (u64, u64),
        orig: Vec<(usize, u64, u64)>,
    },
    Velocity {
        press: Pos2,
        orig: Vec<(usize, u8)>,
    },
}

pub fn note_name(p: u8) -> String {
    // Convenzione di Logic: il Do centrale (60) è C3 (o C4, Impostazioni ▸ Vista ▸ Mostra il Do centrale come).
    crate::prefs::note_name(p as i32)
}

/// La traccia mostra i nomi dei pezzi sulla tastiera (Drummer, batteria, strumento mappato).
pub fn has_drum_names(app: &SonoraApp, track: u64) -> bool {
    app.project.track(track).is_some_and(|t| t.kind() == InstrumentKind::Drums) || crate::envui::mapped_note_name(app, track, 60).is_some()
}

fn is_black(p: u8) -> bool {
    matches!(p % 12, 1 | 3 | 6 | 8 | 10)
}

/// Scheda di un editor, come in Logic: quella attiva è azzurra con testo scuro,
/// le altre sono etichette sul fondo della barra.
pub fn tab(ui: &mut Ui, label: &str, on: bool) -> egui::Response {
    let mut b = egui::Button::new(RichText::new(label).size(11.5).color(if on {
        Color32::from_rgb(0x14, 0x2a, 0x3d)
    } else {
        theme::TEXT
    }));
    b = if on {
        b.fill(theme::TAB_ACTIVE).stroke(Stroke::new(1.0, Color32::from_rgb(0x23, 0x6f, 0xbd)))
    } else {
        b.fill(Color32::TRANSPARENT).stroke(Stroke::NONE)
    };
    ui.add(b)
}

pub fn tabs(app: &mut SonoraApp, ui: &mut Ui, current: BottomTab) {
    let audio = app.selected_region_ref().is_some_and(|r| r.audio.is_some()) || (app.selected_region_ref().is_none() && crate::ate::editor_track(app).is_some());
    let editor = if audio { tx("Traccia audio", "Audio Track") } else { tx("Piano roll", "Piano Roll") };
    for (tb, label) in [(BottomTab::Smart, tx("Smart Control", "Smart Controls")), (BottomTab::PianoRoll, editor), (BottomTab::Mixer, tx("Mixer", "Mixer"))] {
        let on = app.bottom == Some(tb);
        if tab(ui, label, on).clicked() {
            app.bottom = Some(tb);
        }
    }
    if current == BottomTab::Smart {
        ui.separator();
        return;
    }
    let piano_tab = current == BottomTab::PianoRoll;
    let detached = if piano_tab { app.detached_piano } else { app.detached_mixer };
    if ui
        .small_button(if detached { tx("Riaggancia", "Attach") } else { tx("Finestra", "Window") })
        .on_hover_text(tx("Apri l'editor in una finestra separata (utile con due monitor)", "Open the editor in a separate window (useful with two displays)"))
        .clicked()
    {
        if piano_tab {
            app.detached_piano = !app.detached_piano;
        } else {
            app.detached_mixer = !app.detached_mixer;
        }
    }
    ui.separator();
}

pub fn show(app: &mut SonoraApp, ui: &mut Ui) {
    // Regione audio selezionata, oppure traccia audio selezionata senza regioni MIDI scelte.
    let audio_track = app.selected_region_ref().is_none() && crate::ate::editor_track(app).is_some();
    if app.selected_region_ref().is_some_and(|r| r.audio.is_some()) || audio_track {
        crate::wave::editor(app, ui);
        return;
    }
    use crate::editorparity::chrome as ch;
    // Editor nell'area in basso della finestra principale o nella finestra Piano roll separata
    // (geometria dell'AX: barra 37, legenda/righello 44, inspector 238 o 290, tastiera 38).
    let in_window = ui.ctx().viewport_id() != egui::ViewportId::ROOT;
    // In basso il pannello parte 1 pt sotto il divisorio: l'editor di Logic comincia sul
    // divisorio (y 571), quindi si disegna anche quella riga.
    let full = if in_window { ui.max_rect() } else { ui.max_rect().with_min_y(ui.max_rect().top() - 1.0) };
    ui.set_clip_rect(full.intersect(ui.ctx().content_rect()));
    ui.painter().rect_filled(full, 0.0, ch::BAR);
    if app.pr_editor_tab == 2 {
        // Editor Session Player: titolo senza schede come nel PNG 3tracce_editor_SessionPlayer.
        crate::sessionplayer::show(app, ui, full);
        return;
    }
    // Regione motivo: Step sequencer (titolo senza schede, barra e griglia propri).
    if app.pr_editor_tab == 1 && app.selected_region_ref().is_some_and(|r| r.pattern.is_some()) {
        crate::stepseq::show(app, ui, full, !in_window);
        if app.kfocus == "piano" && !in_window {
            ch::focus_frame(ui, full);
        }
        return;
    }
    let mut top = full.top();
    if !in_window {
        ch::header(app, ui, Rect::from_min_max(full.min, pos2(full.right(), top + ch::HEADER_H)));
        top += ch::HEADER_H;
    }
    let bar = Rect::from_min_max(pos2(full.left(), top), pos2(full.right(), top + ch::BAR_H));
    top += ch::BAR_H;
    let below = Rect::from_min_max(pos2(full.left(), top), full.max);
    let focused = app.kfocus == "piano" && !in_window;
    if app.pr_editor_tab == 4 {
        crate::stmidi::toolbar(app, ui, bar);
        ui.scope_builder(UiBuilder::new().max_rect(below), |ui| crate::stmidi::editor(app, ui));
        if focused {
            ch::focus_frame(ui, full);
        }
        return;
    }
    if app.pr_editor_tab == 3 {
        crate::score::toolbar_pub(app, ui, bar);
        ui.scope_builder(UiBuilder::new().max_rect(below), |ui| crate::score::score_editor(app, ui));
        if focused {
            ch::focus_frame(ui, full);
        }
        return;
    }
    toolbar(app, ui, bar);
    if app.pr_editor_tab == 1 {
        ui.scope_builder(UiBuilder::new().max_rect(below), |ui| crate::stepeditor::show(app, ui));
        return;
    }
    let insp_w0 = if app.pr_hide_inspector { 0.0 } else if in_window { ch::PR_INSP_W_WIN } else { ch::PR_INSP_W };
    // Senza regione selezionata ma con una traccia MIDI: Logic mostra comunque tastiera e griglia
    // («Nessuna regione selezionata», righe scure, due misure dall'inizio; PNG
    // pianoroll_finestra_default_regione_vuota).
    let sel = app.selected_region.zip(app.selected_region_ref().cloned());
    let midi_track = app.selected_track.filter(|t| app.project.track(*t).is_some_and(|tr| !tr.is_audio()));
    let (track_id, region, no_region) = match (sel, midi_track) {
        (Some(((t, _), r)), _) => (t, r, false),
        (None, Some(t)) => (t, engine::Region::new(u64::MAX, "", 0, app.project.ticks_per_bar() * 2, Vec::new()), true),
        _ => {
            if focused {
                ch::focus_frame(ui, full);
            }
            return;
        }
    };
    let is_drums = has_drum_names(app, track_id) && !app.ed.pr_collapse;
    // Con i nomi della batteria la tastiera è larga 142 (22 + 120) e l'inspector si restringe:
    // il bordo della griglia resta fermo (PNG: finestra 1024, inspector 187, griglia da 329).
    // L'inspector non scende sotto i 187 pt del PNG con la batteria: sotto quella larghezza i
    // controlli (Nota da 1/16 + Q, Non attivo + Maggiore) si schiacciavano. Nell'area editor
    // della finestra principale (inspector da 238) la griglia parte quindi più a destra.
    let (insp_w, keys_w) = pr_columns(insp_w0, is_drums);
    let color = app.project.track(track_id).map(|t| theme::track_color(t.color)).unwrap_or(theme::ACCENT);
    let out_ch = app.project.track(track_id).map(|t| t.params.out_channel()).unwrap_or(0);
    let new_art = app.pr_art;
    // Le note nuove prendono la velocity del cursore dell'inspector locale (80 come in Logic).
    let new_vel = app.pr_velocity;
    let has_arts = app.project.track(track_id).is_some_and(|t| t.articulation.as_ref().is_some_and(|s| !s.articulations.is_empty()));
    let art_names: Vec<(u8, String)> = app.project.track(track_id).and_then(|t| t.articulation.as_ref()).map(|s| s.articulations.iter().map(|a| (a.id, a.name.clone())).collect()).unwrap_or_default();
    let tpb = app.project.ticks_per_bar();
    let grid = app.pr_grid.ticks(tpb);
    let kh = crate::editorparity::pr_row_h(app.ed.pr_vzoom).round();
    app.pr_key_height = kh;

    // Legenda (nome della regione o «Una nota selezionata») e righello con la striscia della regione.
    let legend = Rect::from_min_max(pos2(full.left(), top), pos2(full.left() + insp_w + keys_w, top + ch::LEGEND_H));
    let grid_left = legend.right();
    let grid_right = full.right() - ch::SCROLL;
    // Zoom orizzontale automatico: la regione riempie la vista con 10 pt a sinistra e 9 a destra.
    pr_auto_zoom(app, region.length, grid_right - grid_left);
    let ppt = app.pr_px_per_beat / PPQ as f32;
    // Segui testina: a pagine (la vista salta quando la testina esce a destra) oppure, con
    // Riproduzione con scorrimento, testina ferma al centro e sfondo che scorre. Lo scorrimento
    // è arrotondato al pixel (niente tremolio delle linee).
    if app.ed.pr_follow && app.playing() && !app.ed.pr_auto_zoom {
        let px = 10.0 + (app.position() - region.start as f64) as f32 * ppt;
        let view_w = grid_right - grid_left;
        if app.win.scroll_in_play {
            app.pr_scroll_x = (px - view_w * 0.5).max(0.0).round();
        } else if px - app.pr_scroll_x > view_w - 20.0 || px < app.pr_scroll_x {
            app.pr_scroll_x = (px - 10.0).max(0.0).round();
        }
    }
    let x_of = |rel: f64, scroll: f32| grid_left + 10.0 + rel as f32 * ppt - scroll;
    let scroll_x = app.pr_scroll_x;
    {
        let p = ui.painter();
        p.rect_filled(legend, 0.0, ch::BAR);
        p.line_segment([pos2(full.left(), legend.top() + 0.5), pos2(full.right(), legend.top() + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x18, 0x18, 0x18)));
        let icon = Rect::from_min_size(pos2(legend.left() + 11.0, legend.top() + 9.0), vec2(26.0, 26.0));
        if let Some(t) = app.project.track(track_id) {
            crate::icons::paint_track(ui.painter(), icon, crate::icons::icon_of(t), color, false, false);
        }
        let n_sel = app.selected_notes.len();
        let tname = app.project.track(track_id).map(|t| t.name.clone()).unwrap_or_default();
        let (l1, l2) = if no_region {
            (tname.clone(), tx("Nessuna regione selezionata", "No Region Selected").to_string())
        } else if n_sel == 1 {
            (tx("Una nota selezionata", "One Note Selected").to_string(), engine::tf!("in {}", "in {}", region.name))
        } else if n_sel > 1 {
            (engine::tf!("{} note selezionate", "{} Notes Selected", n_sel), engine::tf!("in {}", "in {}", region.name))
        } else {
            (region.name.clone(), engine::tf!("sulla traccia {}", "on track {}", tname))
        };
        let p = ui.painter();
        p.text(pos2(legend.left() + 55.0, legend.top() + 16.0), Align2::LEFT_CENTER, l1, FontId::proportional(13.0), Color32::WHITE);
        p.text(pos2(legend.left() + 55.0, legend.top() + 31.0), Align2::LEFT_CENTER, l2, FontId::proportional(11.0), Color32::from_gray(0xb5));
    }
    // Pulsante «Mostra/nascondi tracce globali» (35×23 a destra della legenda).
    {
        // Logic 13: 33×25 a −43 dal bordo destro della legenda (sopra la tastiera).
        let gr = Rect::from_min_size(pos2(legend.right() - 43.0, legend.top() + 10.0), vec2(33.0, 25.0));
        if insp_w0 > 0.0 && ch::toggle(ui, gr, app.ed.pr_globals, ch::SEG_ON, true, "pr_globals", tx("Mostra/nascondi tracce globali (G)", "Show/Hide Global Tracks (G)"), |p, c, col| crate::widgets::paint_glyph(p, c, crate::widgets::Glyph::GlobalTracks, col)) {
            app.ed.pr_globals = !app.ed.pr_globals;
        }
    }
    let ruler = Rect::from_min_max(pos2(grid_left, top), pos2(full.right(), top + ch::RULER_TOP_H));
    let strip = Rect::from_min_max(pos2(grid_left, ruler.bottom()), pos2(full.right(), top + ch::LEGEND_H));
    // Vista del tempo assoluto (tick del progetto) per il ciclo e i numeri di battuta.
    let rview = crate::timeline::View { left: grid_left + 10.0 - region.start as f32 * ppt, ppt, scroll: scroll_x };
    // Logic 13 (PNG pianoroll_regione_vuota_focus_editor_2560x1396, righello 950…995): riga 950
    // #161616, zona del ciclo 951…973 (righe diagonali #1d1d1d su #141414, ciclo #998000 con i
    // numeri neri), scala 974…995 #141414 con le tacche #555555 (misura 22, battito 14,
    // sedicesimo 8) e la striscia della regione #bfffca.
    let cycle_zone = Rect::from_min_max(pos2(ruler.left(), ruler.top() + 1.0), ruler.max);
    // Nell'editor di una cella Live Loops il righello mostra il loop della cella, non il ciclo.
    let cell_ed = crate::llops::editor_cell(app).is_some();
    {
        let p = ui.painter_at(Rect::from_min_max(ruler.min, strip.max));
        p.rect_filled(Rect::from_min_max(ruler.min, strip.max), 0.0, theme::BG);
        let cyc = if cell_ed { (0.0, 0.0) } else { crate::cycleruler::paint(&p, cycle_zone, rview, &app.project) };
        p.line_segment([pos2(ruler.left(), ruler.top() + 0.5), pos2(ruler.right(), ruler.top() + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x16, 0x16, 0x16)));
        crate::cycleruler::bar_numbers(&p, cycle_zone, rview, &app.project, cyc);
        // Striscia della regione: colore della traccia schiarito (verde → #bfffca), triangolo di
        // riproduzione e nome.
        let (x0, x1) = (x_of(0.0, scroll_x), x_of(region.length as f64, scroll_x));
        let rr = Rect::from_min_max(pos2(x0, strip.top()), pos2(x1, strip.bottom()));
        // Tacche della scala (fuori dalla regione, come nel PNG).
        let from = region.start.saturating_sub(tpb);
        let vis_end = (region.start as f64 + ((strip.right() - grid_left - 10.0 + scroll_x) / ppt) as f64).max(0.0) as u64 + tpb;
        for bar in app.project.bars_between(from, vis_end) {
            let beat = bar.beat_len().max(1);
            let beat_px = beat as f32 * ppt;
            let sub = if beat_px >= 32.0 { 4u64 } else { 1 };
            let n = bar.beats as u64 * sub;
            for k in 0..n {
                let t = bar.start + k * beat / sub;
                let x = x_of(t as f64 - region.start as f64, scroll_x).round() + 0.5;
                if x > strip.right() {
                    break;
                }
                let h = if k == 0 { strip.height() } else if k % sub == 0 { 14.0 } else { 8.0 };
                if k > 0 && beat_px / (sub as f32) < 6.0 && k % sub != 0 {
                    continue;
                }
                p.line_segment([pos2(x, strip.bottom() - h), pos2(x, strip.bottom())], Stroke::new(1.0, Color32::from_gray(0x55)));
            }
        }
        let light = {
            let h = egui::ecolor::HsvaGamma::from(color);
            Color32::from(egui::ecolor::HsvaGamma { h: h.h, s: 0.25, v: 1.0, a: 1.0 })
        };
        let dark = {
            let h = egui::ecolor::HsvaGamma::from(color);
            Color32::from(egui::ecolor::HsvaGamma { h: h.h, s: 0.95, v: 0.42, a: 1.0 })
        };
        if !no_region {
            p.rect_filled(rr, 0.0, light);
            let pb = Rect::from_min_size(pos2(x0 + 6.0, strip.top() + 5.0), vec2(14.0, 12.0));
            p.rect_stroke(pb, 2.0, Stroke::new(1.0, dark), StrokeKind::Inside);
            p.add(egui::Shape::convex_polygon(vec![pb.center() + vec2(-2.0, -3.0), pb.center() + vec2(3.0, 0.0), pb.center() + vec2(-2.0, 3.0)], dark, Stroke::NONE));
            p.with_clip_rect(rr).text(pos2(x0 + 27.0, strip.center().y), Align2::LEFT_CENTER, &region.name, FontId::proportional(11.0), dark);
        }
        // Testina sul righello.
        let rel_pos = app.position() - region.start as f64;
        let x = x_of(rel_pos, scroll_x);
        if x >= ruler.left() && x <= ruler.right() {
            p.line_segment([pos2(x, ruler.top()), pos2(x, strip.bottom())], Stroke::new(crate::prefs::playhead_width(1.0), Color32::from_gray(0xe0)));
        }
    }
    // Interazione: la scala (striscia della regione) posiziona la testina; la zona del ciclo
    // modifica il ciclo come nell'area tracce (Sessione 27, cycleruler.rs).
    {
        let resp = ui.interact(strip, Id::unique("pr_ruler"), Sense::click_and_drag());
        if let Some(pp) = resp.interact_pointer_pos() {
            if ui.input(|i| i.modifiers.shift) && resp.clicked() {
                let g = app.pstep(ppt);
                crate::cycleruler::click(&mut app.project, rview.tick(pp.x), true, false, g);
            } else if resp.clicked() || resp.dragged() {
                let rel = ((pp.x - grid_left - 10.0 + scroll_x) / ppt) as f64;
                app.seek((region.start as f64 + rel).max(0.0) as u64);
            }
        }
        // Editor della cella Live Loops: area del loop e marcatori della cella al posto del ciclo.
        let xo = |t: f64| x_of(t, scroll_x);
        let to = |x: f32| ((x - grid_left - 10.0 + scroll_x) / ppt) as f64;
        crate::llops::cell_ruler(app, ui, ruler, &xo, &to);
        if !cell_ed {
            let g = app.pstep(ppt);
            crate::cycleruler::interact(app, ui, cycle_zone, rview, g, Id::unique("pr_cycle"));
        }
    }
    top += ch::LEGEND_H;
    // Righello secondario (Vista ▸ Righello secondario, ⌃⌥⌘R): tempo SMPTE sotto il righello,
    // come nell'area tracce.
    let gview = crate::timeline::View { left: grid_left + 10.0 - region.start as f32 * ppt, ppt, scroll: scroll_x };
    if app.ed.pr_sec_ruler {
        let r = Rect::from_min_max(pos2(grid_left, top), pos2(full.right(), top + crate::timeline::SEC_RULER_H));
        ui.painter().rect_filled(Rect::from_min_max(pos2(full.left(), top), pos2(grid_left, r.bottom())), 0.0, ch::BAR);
        crate::timeline::time_ruler(app, ui, r, gview);
        top = r.bottom();
    }
    // Tracce globali sotto il righello (pulsante della legenda o G con il Piano roll in primo piano).
    if app.ed.pr_globals {
        let fr = Rect::from_min_max(pos2(full.left(), top), full.max);
        top = crate::timeline::global_rows(app, ui, fr, grid_left, top, gview, tpb, 1);
    }
    let mut area = Rect::from_min_max(pos2(full.left(), top), full.max);
    // Area Automazione/MIDI in basso.
    let auto_rect = if app.pr_auto_area && area.height() > crate::pianoauto::HEIGHT + 120.0 {
        let r = Rect::from_min_max(pos2(area.left(), area.bottom() - crate::pianoauto::HEIGHT), area.max);
        area.max.y -= crate::pianoauto::HEIGHT;
        Some(r)
    } else {
        None
    };
    // Inspector locale a sinistra (Vista ▸ Nascondi inspector locale).
    if insp_w > 0.0 {
        let insp = Rect::from_min_size(area.min, vec2(insp_w, area.height()));
        crate::pianomenus::local_inspector(app, ui, insp);
        area.min.x += insp_w;
    }
    let sb = Rect::from_min_max(pos2(grid_left, area.bottom() - ch::SCROLL), pos2(grid_right, area.bottom()));
    let body = Rect::from_min_max(pos2(area.left(), area.top()), pos2(full.right(), sb.top()));
    {
        // Logic 13: si scorre fino alla fine del progetto (AX: contenuto largo 25281 pt, barra di
        // scorrimento 153 su 1976), non solo fino a 4 misure dopo la regione.
        let content = (region.length + tpb * 4).max(app.project.song_end.saturating_sub(region.start)) as f32 * ppt + 10.0;
        let view_w = (grid_right - grid_left).max(10.0);
        app.pr_scroll_x = app.pr_scroll_x.clamp(0.0, (content - view_w).max(0.0));
        let p = ui.painter();
        p.rect_filled(Rect::from_min_max(pos2(area.left(), sb.top()), pos2(full.right(), sb.bottom())), 0.0, Color32::from_rgb(0x38, 0x38, 0x38));
        p.line_segment([pos2(area.left(), sb.top() + 0.5), pos2(full.right(), sb.top() + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x2e, 0x2e, 0x2e)));
        let before = app.pr_scroll_x;
        hscrollbar(ui, sb, Id::unique("pr_hscroll"), &mut app.pr_scroll_x, content, view_w);
        // Rotella sul righello o sulla barra: scorrimento orizzontale.
        if let Some(h) = ui.ctx().pointer_hover_pos() {
            if ruler.contains(h) || sb.contains(h) {
                let d = ui.input(|i| i.smooth_scroll_delta());
                let dx = if d.x != 0.0 { d.x } else { d.y };
                if dx != 0.0 {
                    app.pr_scroll_x = (app.pr_scroll_x - dx).clamp(0.0, (content - view_w).max(0.0));
                }
            }
        }
        if app.pr_scroll_x != before {
            app.ed.pr_auto_zoom = false;
            app.ed.pr_auto_was = false;
            app.ed.pr_zoom_saved = None;
        }
    }
    let total_h = 128.0 * kh;

    // Vista verticale all'apertura (audit): editor in basso con regione vuota = barra verticale
    // al 54,44 % della corsa (AX 13 `pianoroll_regione_vuota_2560x1396`: valore 0,5444, barra
    // verticale alta 417 = area visibile delle note senza la barra orizzontale; fondo del tasto C3
    // a 199 pt dalla cima dei tasti). La 12.3 aveva 0,5054 con un'area di 198: la stessa formula
    // dà il C3 di entrambe le versioni a ±1 pt. Finestra separata = C3 centrato (riga mezza riga
    // sopra il centro); con note la vista si centra sulle note; Drummer sulla zona del kit.
    let centered_id = Id::unique(("pr_centered", in_window));
    let last: Option<(u64, u32)> = ui.data(|d| d.get_temp(centered_id));
    let mut sa = egui::ScrollArea::vertical().id_salt(("pr_scroll", in_window)).auto_shrink([false, false]);
    if last != Some((region.id, kh as u32)) {
        let view_h = body.height();
        let y = if region.notes.is_empty() && !is_drums && !in_window {
            pr_open_scroll(total_h, view_h)
        } else {
            let mid = if region.notes.is_empty() { if is_drums { 42.0 } else { 60.0 } } else { region.notes.iter().map(|n| n.pitch as f32).sum::<f32>() / region.notes.len() as f32 };
            // PNG finestra: il fondo della riga sta 6,5 pt sopra il centro dell'area note.
            (128.0 - mid.round()) * kh - view_h * 0.5 + 6.5
        };
        sa = sa.vertical_scroll_offset(y.clamp(0.0, (total_h - view_h).max(0.0)).round());
        ui.data_mut(|d| d.insert_temp(centered_id, (region.id, kh as u32)));
    }

    // Barra verticale come in Logic: corsia #383838 di 16 pt a destra, senza sfumature ai bordi.
    ui.painter().rect_filled(Rect::from_min_max(pos2(grid_right, body.top()), pos2(full.right(), body.bottom())), 0.0, Color32::from_rgb(0x38, 0x38, 0x38));
    ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
        ui.spacing_mut().scroll.fade.strength = 0.0;
        ui.spacing_mut().scroll.floating = false;
        ui.spacing_mut().scroll.bar_width = 8.0;
        ui.spacing_mut().scroll.bar_inner_margin = 4.0;
        ui.spacing_mut().scroll.bar_outer_margin = 4.0;
        sa.show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(grid_right - body.left(), total_h), Sense::hover());
            let keys = Rect::from_min_max(rect.min, pos2(grid_left, rect.bottom()));
            let gridr = Rect::from_min_max(pos2(grid_left, rect.top()), rect.max);
            let y_of = |pitch: u8| rect.top() + (127 - pitch) as f32 * kh;
            let pitch_at = |y: f32| (127 - ((y - rect.top()) / kh).floor().clamp(0.0, 127.0) as i32) as u8;
            let tick_at = |x: f32| ((x - grid_left - 10.0 + scroll_x) / ppt).max(0.0) as f64;

            let clip = ui.clip_rect();
            // Posizione del puntatore per il riquadro della barra (Logic 13: «F2   8 1 4 1»).
            if let Some(h) = ui.ctx().pointer_hover_pos().filter(|h| gridr.contains(*h) && clip.contains(*h)) {
                let t = region.start + tick_at(h.x) as u64;
                ui.data_mut(|d| d.insert_temp(Id::unique("pr_pointer"), (pitch_at(h.y), t)));
            }
            let first = pitch_at(clip.bottom()).saturating_sub(1);
            let last = (pitch_at(clip.top()) as u16 + 1).min(127) as u8;

            // Righe (PNG, nella regione: bianchi #2d2d2d, neri #232323, linea Mi/Fa #333333, linea
            // sotto il Do #4b4b4b; fuori dalla regione #262626/#1d1d1d, #2b2b2b/#3f3f3f).
            let gp = ui.painter_at(gridr);
            let (rx0, mut rx1) = (x_of(0.0, scroll_x).round(), x_of(region.length as f64, scroll_x).round());
            if no_region {
                rx1 = rx0;
            }
            let light_bg = crate::prefs::pr_rows();
            let dflt_bg = light_bg == crate::prefs::pr_rows_default();
            for pitch in first..=last {
                let y = y_of(pitch);
                let row = Rect::from_min_max(pos2(gridr.left(), y), pos2(gridr.right(), y + kh));
                // Anche sulle tracce di batteria le righe seguono i tasti bianchi/neri (PNG
                // pianoroll_finestra_default_regione_vuota: Tambourine, F#, è #1d1d1d; la riga
                // vuota del G è #262626), non la presenza del nome.
                let black = is_black(pitch);
                let (inside, outside) = if !dflt_bg {
                    let c = if black { light_bg.1 } else { light_bg.0 };
                    (c, c.gamma_multiply(0.85))
                } else if black {
                    // Logic 13: tasti neri #0e0e0e nella regione, #090909 fuori.
                    (Color32::from_rgb(0x0e, 0x0e, 0x0e), Color32::from_rgb(0x09, 0x09, 0x09))
                } else {
                    // Logic 13: tasti bianchi #232323 nella regione, #161616 fuori.
                    (Color32::from_rgb(0x23, 0x23, 0x23), Color32::from_rgb(0x16, 0x16, 0x16))
                };
                gp.rect_filled(row, 0.0, outside);
                gp.rect_filled(Rect::from_min_max(pos2(rx0.max(row.left()), row.top()), pos2(rx1.min(row.right()), row.bottom())), 0.0, inside);
                // Linea fra due tasti bianchi vicini (Mi/Fa e Si/Do), sull'ultima riga di pixel.
                // Logic 13: sotto il Do #393939/#242424 (Do3, il Do centrale, #4f4f4f/#323232),
                // Mi/Fa #303030/#1f1f1f.
                let line = match pitch % 12 {
                    0 if pitch == 60 => Some((Color32::from_rgb(0x4f, 0x4f, 0x4f), Color32::from_rgb(0x32, 0x32, 0x32))),
                    0 => Some((Color32::from_rgb(0x39, 0x39, 0x39), Color32::from_rgb(0x24, 0x24, 0x24))),
                    5 => Some((Color32::from_rgb(0x30, 0x30, 0x30), Color32::from_rgb(0x1f, 0x1f, 0x1f))),
                    _ => None,
                };
                // Batteria (stesso PNG): fuori dalla regione Si/Do #313131, Mi/Fa #2b2b2b.
                let line = line.map(|(li, lo)| if is_drums && pitch % 12 == 0 { (li, Color32::from_rgb(0x31, 0x31, 0x31)) } else { (li, lo) });
                if let Some((li, lo)) = line {
                    let yb = y + kh - 0.5;
                    gp.line_segment([pos2(row.left(), yb), pos2(row.right(), yb)], Stroke::new(1.0, lo));
                    gp.line_segment([pos2(rx0.max(row.left()), yb), pos2(rx1.min(row.right()), yb)], Stroke::new(1.0, li));
                }
            }
            // Linee verticali (PNG: 1/16 #303030, battito #373737, misura #3e3e3e).
            let step = if grid as f32 * ppt >= 6.0 { grid } else { PPQ };
            // Logic 13: la griglia continua fino al bordo destro della vista (non solo 4 misure dopo
            // la regione).
            let vis_end = region.start + tick_at(gridr.right()) as u64 + tpb;
            for bar in app.project.bars_between(region.start.saturating_sub(tpb), (region.start + region.length + tpb * 4).max(vis_end)) {
                let mut t = 0u64;
                while t < bar.len {
                    let x = x_of((bar.start + t) as f64 - region.start as f64, scroll_x).round() + 0.5;
                    if x > gridr.right() {
                        break;
                    }
                    // Logic 13: nella regione tutte le linee #363636 (misura #404040), fuori
                    // #232323 (misura #2d2d2d).
                    let (ci, co) = if t == 0 { (Color32::from_rgb(0x40, 0x40, 0x40), Color32::from_rgb(0x2d, 0x2d, 0x2d)) } else { (Color32::from_rgb(0x36, 0x36, 0x36), Color32::from_rgb(0x23, 0x23, 0x23)) };
                    let inside = x > rx0 && x < rx1;
                    gp.line_segment([pos2(x, clip.top()), pos2(x, clip.bottom())], Stroke::new(1.0, if inside { ci } else { co }));
                    t += step;
                }
            }
            // Bordi della regione: nero + colore della traccia (1 pt) a sinistra, a destra e in fondo.
            for (x, outer) in if no_region { vec![] } else { vec![(rx0, -1.0f32), (rx1, 1.0)] } {
                let xi = if outer < 0.0 { x - 0.5 } else { x - 0.5 };
                gp.line_segment([pos2(xi, clip.top()), pos2(xi, clip.bottom())], Stroke::new(1.0, color));
                gp.line_segment([pos2(xi + outer, clip.top()), pos2(xi + outer, clip.bottom())], Stroke::new(1.0, Color32::BLACK));
            }
            // Fondo della cornice della regione sul bordo inferiore della vista.
            if !no_region {
                let yb = (body.bottom() - 0.5).min(clip.bottom() - 0.5);
                gp.line_segment([pos2(rx0 - 0.5, yb), pos2(rx1 - 0.5, yb)], Stroke::new(1.0, color));
            }
            // Logic 13: niente ombra sotto il righello; linea nera fra tastiera e griglia.
            gp.line_segment([pos2(gridr.left() + 0.5, clip.top()), pos2(gridr.left() + 0.5, clip.bottom())], Stroke::new(1.0, Color32::BLACK));
            for k in 0..0 {
                let a = [70u8, 45, 18][k];
                let y = clip.top() + k as f32 + 0.5;
                gp.line_segment([pos2(gridr.left(), y), pos2(gridr.right(), y)], Stroke::new(1.0, Color32::from_black_alpha(a)));
                let x = gridr.left() + k as f32 + 0.5;
                gp.line_segment([pos2(x, clip.top()), pos2(x, clip.bottom())], Stroke::new(1.0, Color32::from_black_alpha(a)));
            }

            // Tastiera (PNG: bianchi #d9d9db con divisori #3e3e3e, neri #232323 larghi 18 e alti una
            // riga meno 2 pt; etichetta solo sui Do; tasto delle note selezionate #6797cf).
            // Batteria (PNG pianoroll_finestra_default_regione_vuota): tastiera stretta di 22 pt
            // (neri 10 pt) e colonna dei nomi di 120 pt (righe dei tasti bianchi #212121, neri #1d1d1d,
            // testo grigio a +25); altrimenti tastiera di 38 pt (neri 18 pt).
            let kb_w = if is_drums { 22.0 } else { ch::KEYS_W };
            let blk_w = if is_drums { 10.0 } else { 18.0 };
            let kb = Rect::from_min_max(keys.min, pos2(keys.left() + kb_w, keys.bottom()));
            let kp = ui.painter_at(keys);
            kp.rect_filled(kb, 0.0, Color32::from_rgb(0xd9, 0xd9, 0xdb));
            let held_pitch = app.audition.map(|(_, p)| p);
            let sel_pitches: Vec<u8> = app.selected_notes.iter().filter_map(|&i| region.notes.get(i).map(|n| n.pitch)).collect();
            let key_blue = Color32::from_rgb(0x67, 0x97, 0xcf);
            let lit = |p: u8| held_pitch == Some(p) || sel_pitches.contains(&p);
            {
                const WHITE: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
                let sep = Color32::from_rgb(0x3e, 0x3e, 0x3e);
                for oct in (first / 12)..=(last / 12) {
                    let base = oct as u16 * 12;
                    let bottom = y_of(base.min(127) as u8) + kh;
                    let wh = kh * 12.0 / 7.0;
                    for (k, off) in WHITE.iter().enumerate() {
                        let pitch = base + *off as u16;
                        if pitch > 127 {
                            break;
                        }
                        let (y1, y0) = ((bottom - k as f32 * wh).ceil(), (bottom - (k as f32 + 1.0) * wh).ceil());
                        let r = Rect::from_min_max(pos2(kb.left(), y0), pos2(kb.right(), y1));
                        if lit(pitch as u8) {
                            kp.rect_filled(r, 0.0, key_blue);
                        }
                        kp.line_segment([pos2(r.left(), y0 + 0.5), pos2(r.right(), y0 + 0.5)], Stroke::new(1.0, sep));
                        if *off == 0 {
                            for dx in [4.0, 3.6] {
                                kp.text(pos2(r.right() - dx, y1 - 8.5), Align2::RIGHT_CENTER, note_name(pitch as u8), FontId::proportional(9.5), Color32::from_rgb(0x30, 0x30, 0x30));
                            }
                        }
                    }
                    for off in [1u16, 3, 6, 8, 10] {
                        let pitch = base + off;
                        if pitch > 127 {
                            break;
                        }
                        let y = y_of(pitch as u8);
                        let r = Rect::from_min_max(pos2(kb.left(), y + 1.0), pos2(kb.left() + blk_w, y + kh - 1.0));
                        kp.rect_filled(r, 0.0, if lit(pitch as u8) { key_blue } else { Color32::from_rgb(0x23, 0x23, 0x23) });
                    }
                }
            }
            // Bordo destro dei tasti un po' più scuro (PNG: ultimi 7 pt da #d8 a #c0).
            for k in 0..7 {
                let x = kb.right() - 7.0 + k as f32 + 0.5;
                kp.line_segment([pos2(x, clip.top()), pos2(x, clip.bottom())], Stroke::new(1.0, Color32::from_black_alpha([2u8, 4, 7, 9, 12, 16, 28][k])));
            }
            if is_drums {
                for pitch in first..=last {
                    let y = y_of(pitch);
                    let name = crate::envui::mapped_note_name(app, track_id, pitch).or_else(|| crate::editorparity::drum_map_name(pitch).map(|s| s.to_string()));
                    let r = Rect::from_min_max(pos2(kb.right(), y), pos2(keys.right(), y + kh));
                    // Colonna dei nomi (PNG): tasto bianco #212121, nero #1d1d1d, con la linea
                    // #2d2d2d sull'ultima riga di pixel del Do e del Fa.
                    kp.rect_filled(r, 0.0, if lit(pitch) { key_blue.gamma_multiply(0.5) } else if is_black(pitch) { Color32::from_rgb(0x1d, 0x1d, 0x1d) } else { Color32::from_rgb(0x21, 0x21, 0x21) });
                    if pitch % 12 == 0 || pitch % 12 == 5 {
                        let yb = y + kh - 0.5;
                        kp.line_segment([pos2(r.left(), yb), pos2(r.right(), yb)], Stroke::new(1.0, Color32::from_rgb(0x2d, 0x2d, 0x2d)));
                    }
                    if let Some(l) = name {
                        kp.with_clip_rect(r).text(pos2(kb.right() + 3.0, y + kh * 0.5), Align2::LEFT_CENTER, l, FontId::proportional((kh - 5.0).clamp(7.0, 11.0)), Color32::from_gray(0x79));
                    }
                }
            }

            // Tastiera: clic = ascolto (Uscita MIDI accesa) e selezione di tutte le note di quel
            // tono; trascinando si seleziona l'intervallo di toni (aiuto AX della tastiera).
            let kresp = ui.interact(keys, Id::unique("pr_keys"), Sense::click_and_drag());
            if kresp.is_pointer_button_down_on() {
                if let Some(p) = kresp.interact_pointer_pos() {
                    let pitch = if is_drums { pitch_at(p.y) } else { key_at(p, keys, kh, &y_of, &pitch_at) };
                    if app.ed.midi_out && app.audition.map(|(_, p)| p) != Some(pitch) {
                        if let Some((t, p)) = app.audition.take() {
                            app.note_off(t, p);
                        }
                        start_audition(app, track_id, pitch, 100);
                    }
                    let p0 = ui.input(|i| i.pointer.press_origin()).filter(|o| keys.contains(*o)).map(|o| if is_drums { pitch_at(o.y) } else { key_at(o, keys, kh, &y_of, &pitch_at) }).unwrap_or(pitch);
                    let (lo, hi) = (p0.min(pitch), p0.max(pitch));
                    let shift = ui.input(|i| i.modifiers.shift);
                    let hits: Vec<usize> = region.notes.iter().enumerate().filter(|(_, n)| n.pitch >= lo && n.pitch <= hi).map(|(i, _)| i).collect();
                    if shift {
                        for i in hits {
                            if !app.selected_notes.contains(&i) {
                                app.selected_notes.push(i);
                            }
                        }
                    } else {
                        app.selected_notes = hits;
                    }
                }
            }

            // Note (PNG): contorno nero 1 pt alto una riga + 1; non selezionata = colore pieno con la
            // prima riga più chiara e barra della velocity chiara; selezionata = bordo interno 2 pt
            // del colore, riempimento chiaro, barra del colore. Barra: 2 pt al centro, da 2 pt dopo
            // il bordo interno, lunga (larghezza interna × velocity / 127).
            let note_rect = |n: &Note| {
                let x0 = x_of(n.start as f64, scroll_x).round();
                let x1 = x_of((n.start + n.length) as f64, scroll_x).round().max(x0 + 4.0);
                let y = y_of(n.pitch).ceil();
                // Misurato: contorno da una riga di pixel sopra la riga del tono fino alla sua linea.
                Rect::from_min_max(pos2(x0, y), pos2(x1 + 1.0, y + kh + 1.0))
            };
            let np = ui.painter_at(gridr);

            // Multi-region: note fantasma dalle altre regioni selezionate.
            let active_rid = app.selected_region.map(|(_, r)| r);
            let active_track = app.selected_region.map(|(t, _)| t);
            for &rid in &app.region_sel {
                if Some(rid) == active_rid {
                    continue;
                }
                // Vista ▸ Una traccia: solo regioni della stessa traccia.
                if app.pr_one_track && app.track_of_region(rid) != active_track {
                    continue;
                }
                if let Some(other) = app.project.region_by_id(rid) {
                    if other.audio.is_some() {
                        continue;
                    }
                    let offset = other.start as i64 - region.start as i64;
                    let ghost_color = color.gamma_multiply(0.25);
                    for n in &other.notes {
                        if n.pitch < first || n.pitch > last {
                            continue;
                        }
                        let ghost = Note { start: (n.start as i64 + offset).max(0) as u64, ..*n };
                        let r = note_rect(&ghost);
                        np.rect_filled(r, 0.0, ghost_color);
                    }
                }
            }

            for (i, n) in region.notes.iter().enumerate() {
                if n.pitch < first || n.pitch > last {
                    continue;
                }
                let r = note_rect(n);
                let sel = app.selected_notes.contains(&i);
                let (base, sel_fill) = match app.pr_note_color {
                    1 => (crate::editorparity::vel_base(n.velocity), crate::editorparity::vel_selected(n.velocity)),
                    k => {
                        let c = match k {
                            2 => channel_color(out_ch),
                            3 if has_arts => art_color(n.art),
                            _ => color,
                        };
                        let h = egui::ecolor::HsvaGamma::from(c);
                        (c, Color32::from(egui::ecolor::HsvaGamma { h: h.h, s: 0.25, v: 1.0, a: 1.0 }))
                    }
                };
                // Note mute: grigie (strumento Muto, Funzioni ▸ Silenzia note).
                let (base, sel_fill) = if n.muted { (Color32::from_gray(0x6e), Color32::from_gray(0xc8)) } else { (base, sel_fill) };
                np.rect_filled(r, 0.0, Color32::BLACK);
                let inner = r.shrink(1.0);
                let bar_w = ((inner.width() - 4.0).max(0.0) * n.velocity as f32 / 127.0).round();
                // PNG: la barra comincia 2 pt dopo il bordo interno di 2 pt (inner + 4).
                let bar = Rect::from_min_size(pos2(inner.left() + 4.0, inner.top() + (6.0 * kh / 16.0).round()), vec2(bar_w, 2.0));
                if sel {
                    np.rect_filled(inner, 0.0, base);
                    np.rect_filled(Rect::from_min_max(inner.min + vec2(2.0, 2.0), inner.max - vec2(2.0, 2.0)), 0.0, sel_fill);
                    np.line_segment([pos2(inner.left() + 2.0, inner.top() + 0.5), pos2(inner.right() - 2.0, inner.top() + 0.5)], Stroke::new(1.0, crate::editorparity::vel_light_row(crate::editorparity::vel_light_row(base))));
                    if inner.width() > 6.0 && kh >= 8.0 {
                        np.rect_filled(bar, 0.0, base);
                    }
                } else {
                    np.rect_filled(inner, 0.0, base);
                    np.line_segment([pos2(inner.left(), inner.top() + 0.5), pos2(inner.right(), inner.top() + 0.5)], Stroke::new(1.0, crate::editorparity::vel_light_row(base)));
                    if inner.width() > 6.0 && kh >= 8.0 {
                        let lc = if app.pr_note_color == 1 && !n.muted { crate::editorparity::vel_bar_light(n.velocity) } else { crate::editorparity::vel_light_row(crate::editorparity::vel_light_row(base)).gamma_multiply(1.0) };
                        np.rect_filled(bar, 0.0, lc);
                    }
                }
                // Vista ▸ Etichette delle note.
                if app.pr_note_labels && r.width() > 18.0 && kh >= 9.0 {
                    np.with_clip_rect(inner).text(inner.left_center() + vec2(3.0, 0.0), Align2::LEFT_CENTER, pitch_name(n.pitch), FontId::proportional((kh - 4.0).min(10.0)), Color32::from_black_alpha(220));
                }
                if n.start >= region.length {
                    np.rect_filled(r, 0.0, Color32::from_black_alpha(120));
                }
            }
            if let Some(rel) = Some(app.position() - region.start as f64) {
                let x = x_of(rel, scroll_x);
                if x >= gridr.left() && x <= gridr.right() {
                    np.line_segment([pos2(x, clip.top()), pos2(x, clip.bottom())], Stroke::new(crate::prefs::playhead_width(1.0), Color32::from_gray(0xe0)));
                }
            }

            // Interazione sulla griglia.
            let resp = ui.interact(gridr, Id::unique("pr_grid"), Sense::click_and_drag());
            // Zona della nota: 0 = corpo, 1 = bordo destro (durata), 2 = bordo sinistro (inizio).
            let hit = |p: Pos2| -> Option<(usize, u8)> {
                region.notes.iter().enumerate().rev().find_map(|(i, n)| {
                    let r = note_rect(n);
                    let e = EDGE.min(r.width() * 0.3);
                    r.contains(p).then(|| {
                        (
                            i,
                            if p.x >= r.right() - e {
                                1
                            } else if p.x <= r.left() + e && r.width() > 3.0 * e {
                                2
                            } else {
                                0
                            },
                        )
                    })
                })
            };
            // Ctrl+clic usa lo strumento Matita (strumento Comando-clic di Logic).
            let ctrl = ui.input(|i| i.modifiers.command);
            let cmd_tool = Tool::from_id(&app.editing.cmd_tool_piano).unwrap_or(Tool::Pencil);
            let tool = if ctrl { cmd_tool } else { app.pr_tool };
            let pointer_like = matches!(tool, Tool::Pointer | Tool::Pencil);
            if let Some(h) = resp.hover_pos() {
                match (hit(h), tool) {
                    (Some((_, 1 | 2)), t) if matches!(t, Tool::Pointer | Tool::Pencil) => ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal),
                    (Some(_), Tool::Pointer | Tool::Pencil) => ui.ctx().set_cursor_icon(CursorIcon::Grab),
                    (_, Tool::Pencil) => ui.ctx().set_cursor_icon(CursorIcon::Crosshair),
                    (Some(_), Tool::Eraser) => ui.ctx().set_cursor_icon(CursorIcon::NotAllowed),
                    (Some(_), Tool::Scissors) => ui.ctx().set_cursor_icon(CursorIcon::VerticalText),
                    (Some(_), Tool::Glue) => ui.ctx().set_cursor_icon(CursorIcon::Copy),
                    (Some(_), Tool::Velocity) => ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical),
                    (Some(_), Tool::Finger) => ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal),
                    (_, Tool::Brush) => ui.ctx().set_cursor_icon(CursorIcon::Crosshair),
                    (_, Tool::Zoom) => ui.ctx().set_cursor_icon(CursorIcon::ZoomIn),
                    _ => {}
                }
            }
            let shift = ui.input(|i| i.modifiers.shift);

            if resp.drag_started() && tool == Tool::Velocity {
                if let Some(press) = ui.input(|i| i.pointer.press_origin()) {
                    if let Some((i, _)) = hit(press) {
                        if !app.selected_notes.contains(&i) {
                            app.selected_notes = vec![i];
                        }
                        let orig = app.selected_notes.iter().map(|&j| (j, region.notes[j].velocity)).collect();
                        app.piano_drag = DragState::Velocity { press, orig };
                    }
                }
            }
            // Maniglie tempo (Funzioni ▸ Maniglie tempo): rettangolo blu sulla selezione e una
            // maniglia a ogni bordo.
            let th_range = if app.pr_time_handles && !app.selected_notes.is_empty() {
                app.pr_th.or_else(|| {
                    let a = app.selected_notes.iter().filter_map(|&i| region.notes.get(i)).map(|n| n.start).min()?;
                    let b = app.selected_notes.iter().filter_map(|&i| region.notes.get(i)).map(|n| n.start + n.length).max()?;
                    Some((a, b))
                })
            } else {
                None
            };
            let mut th_hit: Option<(bool, bool)> = None;
            if let Some((a, b)) = th_range {
                let lo = app.selected_notes.iter().filter_map(|&i| region.notes.get(i)).map(|n| n.pitch).min().unwrap_or(60);
                let hi = app.selected_notes.iter().filter_map(|&i| region.notes.get(i)).map(|n| n.pitch).max().unwrap_or(60);
                let (xa, xb) = (x_of(a as f64, scroll_x), x_of(b as f64, scroll_x));
                let box_r = Rect::from_min_max(pos2(xa.min(xb), y_of(hi)), pos2(xa.max(xb), y_of(lo) + kh));
                np.rect_filled(box_r, 0.0, Color32::from_rgba_unmultiplied(0x4a, 0x90, 0xe2, 40));
                np.rect_stroke(box_r, 0.0, Stroke::new(1.0, Color32::from_rgb(0x4a, 0x90, 0xe2)), StrokeKind::Inside);
                for (right, x) in [(false, xa), (true, xb)] {
                    let hr = Rect::from_min_max(pos2(x - 4.0, box_r.top()), pos2(x + 4.0, box_r.bottom()));
                    np.rect_filled(Rect::from_min_max(pos2(x - 3.0, hr.top()), pos2(x + 3.0, hr.center().y)), 1.0, Color32::from_rgb(0x4a, 0x90, 0xe2));
                    np.rect_filled(Rect::from_min_max(pos2(x - 3.0, hr.center().y), pos2(x + 3.0, hr.bottom())), 1.0, Color32::from_rgb(0x2a, 0x60, 0xa0));
                    if let Some(press) = ui.input(|i| i.pointer.press_origin()) {
                        if hr.expand(2.0).contains(press) {
                            th_hit = Some((right, press.y < hr.center().y));
                        }
                    }
                }
            }
            if resp.drag_started() && pointer_like && th_hit.is_some() {
                let (right, stretch) = th_hit.unwrap();
                let range = th_range.unwrap();
                app.pr_th = Some(range);
                app.piano_drag = DragState::TimeHandle { right, stretch, range, orig: app.selected_notes.iter().filter_map(|&j| region.notes.get(j).map(|n| (j, n.start, n.length))).collect() };
            } else if resp.drag_started() && pointer_like {
                if let Some(press) = ui.input(|i| i.pointer.press_origin()) {
                    match hit(press) {
                        Some((i, edge)) => {
                            if !app.selected_notes.contains(&i) {
                                if !shift {
                                    app.selected_notes.clear();
                                }
                                app.selected_notes.push(i);
                            }
                            let sel = app.selected_notes.clone();
                            app.piano_drag = match edge {
                                1 => DragState::Resize { press, orig: sel.iter().map(|&j| (j, region.notes[j].length)).collect() },
                                2 => DragState::ResizeStart { press, orig: sel.iter().map(|&j| (j, region.notes[j].start, region.notes[j].length)).collect() },
                                _ => {
                                    let n = region.notes[i];
                                    start_audition(app, track_id, n.pitch, n.velocity);
                                    if ui.input(|i| i.modifiers.alt) {
                                        // Alt+trascina: copia le note (le originali restano ferme).
                                        if let Some(r) = app.selected_region_mut() {
                                            let copies: Vec<Note> = sel.iter().filter_map(|&j| r.notes.get(j).copied()).collect();
                                            r.notes.extend(copies);
                                        }
                                    }
                                    // La nota cliccata per prima: è lei che si aggancia alla griglia.
                                    let order = std::iter::once(i).chain(sel.iter().copied().filter(|&j| j != i));
                                    DragState::Move { press, orig: order.map(|j| (j, region.notes[j].start, region.notes[j].pitch)).collect() }
                                }
                            };
                        }
                        None => app.piano_drag = DragState::Marquee { press },
                    }
                }
            }
            if resp.dragged() {
                if let Some(cur) = resp.interact_pointer_pos() {
                    match app.piano_drag.clone() {
                        DragState::Move { press, orig } => {
                            let dt = ((cur.x - press.x) / ppt) as f64;
                            let dp = ((press.y - cur.y) / kh).round() as i32;
                            let mut lead_pitch = None;
                            // Allinea del piano roll sulla posizione assoluta della nota cliccata;
                            // le altre note selezionate si spostano della stessa quantità.
                            let step = app.pstep(ppt);
                            let rs = region.start;
                            let delta = orig.first().map(|&(_, s0, _)| {
                                let a = rs + s0;
                                crate::snap::moved(&app.project, step, app.pr_snap.relative, a, a as f64 + dt) as i64 - a as i64
                            });
                            let min_s = orig.iter().map(|o| o.1).min().unwrap_or(0) as i64;
                            let delta = delta.unwrap_or(0).max(-min_s);
                            if let Some(r) = app.selected_region_mut() {
                                for (k, &(j, s, p)) in orig.iter().enumerate() {
                                    if let Some(n) = r.notes.get_mut(j) {
                                        n.start = (s as i64 + delta).max(0) as u64;
                                        n.pitch = (p as i32 + dp).clamp(0, 127) as u8;
                                        if k == 0 {
                                            lead_pitch = Some((n.pitch, n.velocity));
                                        }
                                    }
                                }
                            }
                            if let Some((p, v)) = lead_pitch {
                                if app.audition.map(|(_, a)| a) != Some(p) {
                                    start_audition(app, track_id, p, v);
                                }
                            }
                            // Fumetto come in Logic: posizione e tono, con lo scarto dal tono di partenza.
                            if let Some(&(j, _, p0)) = orig.first() {
                                if let Some(n) = app.selected_region_ref().and_then(|r| r.notes.get(j)).copied() {
                                    let pos = app.project.format_position(region.start + n.start);
                                    let d = n.pitch as i32 - p0 as i32;
                                    let dtxt = if d == 0 { String::new() } else { format!("  {d:+}") };
                                    help_tag(ui, cur, &[(tx("Posizione", "Position"), pos), (tx("Tono", "Pitch"), format!("{}{dtxt}", pitch_name(n.pitch)))]);
                                }
                            }
                        }
                        DragState::Resize { press, orig } => {
                            let dt = ((cur.x - press.x) / ppt) as f64;
                            let step = app.pstep(ppt);
                            let rs = region.start;
                            let starts: Vec<u64> = orig.iter().map(|&(j, _)| region.notes.get(j).map(|n| n.start).unwrap_or(0)).collect();
                            let ends: Vec<u64> = orig.iter().zip(&starts).map(|(&(_, l), &st)| crate::snap::round(&app.project, step, (rs + st + l) as f64 + dt)).collect();
                            if let Some(r) = app.selected_region_mut() {
                                for ((&(j, _), &st), &e) in orig.iter().zip(&starts).zip(&ends) {
                                    if let Some(n) = r.notes.get_mut(j) {
                                        n.length = e.saturating_sub(rs + st).max(1);
                                    }
                                }
                            }
                        }
                        DragState::ResizeStart { press, orig } => {
                            let dt = ((cur.x - press.x) / ppt) as f64;
                            let step = app.pstep(ppt);
                            let rs = region.start;
                            let new_starts: Vec<u64> = orig.iter().map(|&(_, s, _)| crate::snap::round(&app.project, step, ((rs + s) as f64 + dt).max(rs as f64)).saturating_sub(rs)).collect();
                            if let Some(r) = app.selected_region_mut() {
                                for (&(j, s, l), &ns) in orig.iter().zip(&new_starts) {
                                    if let Some(n) = r.notes.get_mut(j) {
                                        let end = s + l;
                                        let ns = ns.min(end.saturating_sub(1));
                                        n.start = ns;
                                        n.length = end - ns;
                                    }
                                }
                            }
                        }
                        DragState::Velocity { press, orig } => {
                            let dv = ((press.y - cur.y) / 2.0).round() as i32;
                            if let Some(r) = app.selected_region_mut() {
                                for &(j, v) in &orig {
                                    if let Some(n) = r.notes.get_mut(j) {
                                        n.velocity = (v as i32 + dv).clamp(1, 127) as u8;
                                    }
                                }
                            }
                            if let Some(&(j, _)) = orig.first() {
                                let v = app.selected_region_ref().and_then(|r| r.notes.get(j)).map(|n| n.velocity).unwrap_or(0);
                                ui.painter().text(cur + vec2(12.0, -12.0), Align2::LEFT_BOTTOM, engine::tf!("Velocity {v}", "Velocity {v}"), FontId::proportional(12.0), Color32::WHITE);
                            }
                        }
                        DragState::TimeHandle { right, stretch, range, orig } => {
                            let step = app.pstep(ppt);
                            let t = crate::snap::round(&app.project, step, region.start as f64 + tick_at(cur.x)).saturating_sub(region.start);
                            if stretch {
                                let reverse = ui.input(|i| i.modifiers.shift);
                                if let Some(r) = app.selected_region_mut() {
                                    stretch_notes(&mut r.notes, &orig, range, right, t, reverse);
                                }
                            } else {
                                app.pr_th = Some(if right { (range.0, t) } else { (t, range.1) });
                            }
                        }
                        DragState::Marquee { press } => {
                            let m = Rect::from_two_pos(press, cur);
                            ui.painter().rect_filled(m, 0.0, theme::ACCENT.gamma_multiply(0.15));
                            ui.painter().rect_stroke(m, 0.0, Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
                        }
                        DragState::None => {}
                    }
                }
            }
            if resp.drag_stopped() {
                if let DragState::TimeHandle { right, stretch: true, range, .. } = app.piano_drag.clone() {
                    // Dopo l'allungamento il bordo trascinato resta dove è stato lasciato.
                    if let Some(cur) = resp.interact_pointer_pos().or(ui.ctx().pointer_latest_pos()) {
                        let step = app.pstep(ppt);
                        let t = crate::snap::round(&app.project, step, region.start as f64 + tick_at(cur.x)).saturating_sub(region.start);
                        let (a, b) = if right { (range.0, t) } else { (t, range.1) };
                        app.pr_th = Some((a.min(b), a.max(b)));
                    }
                }
                if let DragState::Marquee { press } = app.piano_drag.clone() {
                    if let Some(cur) = resp.interact_pointer_pos().or(ui.ctx().pointer_latest_pos()) {
                        let m = Rect::from_two_pos(press, cur);
                        // Con le Maniglie tempo i bordi sono quelli del rettangolo, agganciati alla griglia.
                        if app.pr_time_handles {
                            let step = app.pstep(ppt);
                            let a = crate::snap::round(&app.project, step, region.start as f64 + tick_at(m.left())).saturating_sub(region.start);
                            let b = crate::snap::round(&app.project, step, region.start as f64 + tick_at(m.right())).saturating_sub(region.start);
                            app.pr_th = if b > a { Some((a, b)) } else { None };
                        }
                        if !shift {
                            app.selected_notes.clear();
                        }
                        for (i, n) in region.notes.iter().enumerate() {
                            if m.intersects(note_rect(n)) && !app.selected_notes.contains(&i) {
                                app.selected_notes.push(i);
                            }
                        }
                    }
                }
                app.piano_drag = DragState::None;
            }

            // Clic tenuto su una nota: fumetto con tono e velocity (come in Logic).
            if resp.is_pointer_button_down_on() && !resp.dragged() && pointer_like {
                if let Some(p) = resp.interact_pointer_pos() {
                    if let Some((i, _)) = hit(p) {
                        let n = region.notes[i];
                        let mut rows = vec![(tx("Tono", "Pitch"), pitch_name(n.pitch)), (tx("Velocity", "Velocity"), n.velocity.to_string())];
                        if let Some((_, a)) = art_names.iter().find(|(id, _)| *id == n.art && n.art > 0) {
                            rows.push((tx("Articolazione", "Articulation"), a.clone()));
                        }
                        help_tag(ui, p, &rows);
                    }
                }
            }
            if resp.clicked() && !pointer_like && !matches!(tool, Tool::Velocity | Tool::Zoom | Tool::Brush | Tool::Finger) {
                if let (Some(p), Some((i, _))) = (resp.interact_pointer_pos(), resp.interact_pointer_pos().and_then(|p| hit(p))) {
                    let grouped = if app.selected_notes.contains(&i) { app.selected_notes.clone() } else { vec![i] };
                    match tool {
                        Tool::Eraser => {
                            if let Some(r) = app.selected_region_mut() {
                                let mut k = 0;
                                r.notes.retain(|_| {
                                    let keep = !grouped.contains(&k);
                                    k += 1;
                                    keep
                                });
                            }
                            app.selected_notes.clear();
                        }
                        Tool::Scissors => {
                            let at = crate::snap::round(&app.project, app.pstep(ppt), region.start as f64 + tick_at(p.x)).saturating_sub(region.start);
                            if let Some(r) = app.selected_region_mut() {
                                let n = r.notes[i];
                                if at > n.start && at < n.start + n.length {
                                    r.notes[i].length = at - n.start;
                                    r.notes.push(Note { start: at, length: n.start + n.length - at, ..n });
                                }
                            }
                            app.selected_notes.clear();
                        }
                        Tool::Glue => {
                            let pitch = region.notes[i].pitch;
                            let same: Vec<usize> = grouped.iter().copied().filter(|&j| region.notes[j].pitch == pitch).collect();
                            if same.len() >= 2 {
                                let start = same.iter().map(|&j| region.notes[j].start).min().unwrap();
                                let end = same.iter().map(|&j| region.notes[j].start + region.notes[j].length).max().unwrap();
                                let vel = region.notes[i].velocity;
                                if let Some(r) = app.selected_region_mut() {
                                    let mut k = 0;
                                    r.notes.retain(|_| {
                                        let keep = !same.contains(&k);
                                        k += 1;
                                        keep
                                    });
                                    r.notes.push(Note { pitch, start, length: end - start, velocity: vel, art: new_art, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
                                }
                                app.selected_notes.clear();
                            } else {
                                app.status = tx("Seleziona almeno due note della stessa altezza da unire", "Select at least two notes of the same pitch to join").into();
                            }
                        }
                        Tool::Mute => {
                            if let Some(r) = app.selected_region_mut() {
                                let on = !r.notes[i].muted;
                                for &j in &grouped {
                                    if let Some(n) = r.notes.get_mut(j) {
                                        n.muted = on;
                                    }
                                }
                            }
                        }
                        Tool::Quantize => {
                            app.selected_notes = grouped.clone();
                            crate::pianomenus::quantize_time(app);
                        }
                        _ => {}
                    }
                }
            }
            // Strumento Zoom: clic per ingrandire, Alt+clic per rimpicciolire.
            if resp.clicked() && tool == Tool::Zoom {
                if let Some(p) = resp.interact_pointer_pos() {
                    let t = tick_at(p.x);
                    let f = if ui.input(|i| i.modifiers.alt) { 1.0 / 1.6 } else { 1.6 };
                    app.pr_px_per_beat = (app.pr_px_per_beat * f).clamp(20.0, crate::timeline::MAX_PX_PER_BEAT);
                    let nppt = app.pr_px_per_beat / PPQ as f32;
                    app.pr_scroll_x = (t as f32 * nppt - (p.x - grid_left)).max(0.0);
                }
            }
            // Strumento Dito: trascinando una nota se ne cambia la durata da qualsiasi punto.
            if resp.drag_started() && tool == Tool::Finger {
                if let Some(press) = ui.input(|i| i.pointer.press_origin()) {
                    if let Some((i, _)) = hit(press) {
                        if !app.selected_notes.contains(&i) {
                            app.selected_notes = vec![i];
                        }
                        let sel = app.selected_notes.clone();
                        app.piano_drag = DragState::Resize { press, orig: sel.iter().map(|&j| (j, region.notes[j].length)).collect() };
                    }
                }
            }
            // Strumento Pennello: dipinge note sulla griglia mentre si trascina (o con un clic).
            if tool == Tool::Brush && (resp.clicked() || resp.dragged() || resp.drag_started()) {
                if let Some(p) = resp.interact_pointer_pos() {
                    let start = crate::snap::floor(&app.project, app.pstep(ppt), region.start as f64 + tick_at(p.x)).saturating_sub(region.start);
                    let pitch = pitch_at(p.y);
                    let len = grid.max(1);
                    if start < region.length {
                        let exists = app.selected_region_ref().is_some_and(|r| r.notes.iter().any(|n| n.pitch == pitch && n.start <= start && start < n.start + n.length.max(1)));
                        if !exists {
                            if let Some(r) = app.selected_region_mut() {
                                r.notes.push(Note { pitch, start, length: len, velocity: new_vel, art: new_art, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
                            }
                            start_audition(app, track_id, pitch, new_vel);
                        }
                    }
                }
            }
            if resp.clicked() && matches!(tool, Tool::AutoSelect | Tool::AutoCurve) {
                app.status = tx("L'automazione MIDI nel piano roll arriva con la Fase 10", "MIDI automation in the Piano Roll comes with Phase 10").into();
            }
            if resp.clicked() && (pointer_like || tool == Tool::Velocity) {
                if let Some(p) = resp.interact_pointer_pos() {
                    match hit(p) {
                        Some((i, _)) => {
                            if shift {
                                if let Some(k) = app.selected_notes.iter().position(|&j| j == i) {
                                    app.selected_notes.remove(k);
                                } else {
                                    app.selected_notes.push(i);
                                }
                            } else {
                                app.selected_notes = vec![i];
                            }
                            let n = region.notes[i];
                            start_audition(app, track_id, n.pitch, n.velocity);
                        }
                        None if tool == Tool::Velocity => app.selected_notes.clear(),
                        None => {
                            if tool == Tool::Pointer {
                                // Come in Logic: il puntatore sul vuoto deseleziona (Ctrl+clic o la Matita creano).
                                if !shift {
                                    app.selected_notes.clear();
                                }
                            } else {
                                let start = crate::snap::floor(&app.project, app.pstep(ppt), region.start as f64 + tick_at(p.x)).saturating_sub(region.start);
                                let pitch = pitch_at(p.y);
                                let len = app.pr_default_len.unwrap_or(if is_drums { grid.min(PPQ / 4) } else { grid });
                                if start < region.length {
                                    if let Some(r) = app.selected_region_mut() {
                                        r.notes.push(Note { pitch, start, length: len, velocity: new_vel, art: new_art, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
                                        let idx = r.notes.len() - 1;
                                        app.selected_notes = vec![idx];
                                    }
                                    start_audition(app, track_id, pitch, new_vel);
                                }
                            }
                        }
                    }
                }
            }
            // Clic destro: menu contestuale, come in Logic.
            if resp.secondary_clicked() {
                if let Some((i, _)) = resp.interact_pointer_pos().and_then(|p| hit(p)) {
                    if !app.selected_notes.contains(&i) {
                        app.selected_notes = vec![i];
                    }
                }
            }
            resp.context_menu(|ui| crate::pianomenus::note_menu(app, ui, &art_names));

            // Scorrimento orizzontale e zoom.
            if resp.hovered() || kresp.hovered() {
                let (zoom, scroll, select_all) = ui.input_mut(|i| (i.zoom_delta(), i.smooth_scroll_delta(), i.consume_key(egui::Modifiers::COMMAND, egui::Key::A)));
                if (zoom - 1.0).abs() > 1e-4 {
                    if let Some(h) = resp.hover_pos() {
                        let t = tick_at(h.x);
                        app.pr_px_per_beat = (app.pr_px_per_beat * zoom).clamp(20.0, crate::timeline::MAX_PX_PER_BEAT);
                        let nppt = app.pr_px_per_beat / PPQ as f32;
                        app.pr_scroll_x = (t as f32 * nppt - (h.x - grid_left)).max(0.0);
                    }
                }
                let shift = ui.input(|i| i.modifiers.shift);
                let dx = if scroll.x != 0.0 {
                    scroll.x
                } else if shift {
                    scroll.y
                } else {
                    0.0
                };
                if dx != 0.0 {
                    app.pr_scroll_x = (app.pr_scroll_x - dx).max(0.0);
                }
                if select_all {
                    app.selected_notes = (0..region.notes.len()).collect();
                }
            }
        });
    });

    if let Some(r) = auto_rect {
        crate::pianoauto::show(app, ui, r, grid_left, ppt, app.pr_scroll_x, &region);
    }
    if focused {
        ch::focus_frame(ui, full);
    }
    // Fine dell'ascolto quando il pulsante viene rilasciato.
    if app.audition.is_some() && !ui.input(|i| i.pointer.any_down()) && app.audition_at.elapsed().as_millis() > 180 {
        if let Some((t, p)) = app.audition.take() {
            app.note_off(t, p);
        }
    }
}

/// Assegna l'articolazione alle note selezionate (senza selezione: alle note nuove).
pub(crate) fn set_articulation(app: &mut SonoraApp, art: u8) {
    let sel = app.selected_notes.clone();
    if sel.is_empty() {
        app.pr_art = art;
        return;
    }
    app.pr_art = art;
    if let Some(r) = app.selected_region_mut() {
        for &i in &sel {
            if let Some(n) = r.notes.get_mut(i) {
                n.art = art;
            }
        }
    }
}

pub(crate) fn note_color_items(app: &mut SonoraApp, ui: &mut Ui, has_arts: bool) {
    for (k, l) in [(0u8, tx("Colori regioni", "Region Colors")), (1, tx("Colori velocity", "Velocity Colors")), (2, tx("Colori canali MIDI", "MIDI Channel Colors")), (3, tx("Colori articolazioni", "Articulation Colors"))] {
        let en = k != 3 || has_arts;
        if ui.add_enabled(en, crate::theme::selb(ui, app.pr_note_color == k, l)).clicked() {
            app.pr_note_color = k;
            ui.close();
        }
    }
}

/// Colore per canale MIDI (16 tinte distinte).
fn channel_color(ch: u8) -> Color32 {
    let h = (ch % 16) as f32 / 16.0;
    egui::ecolor::HsvaGamma { h: h, s: 0.6, v: 0.85, a: 1.0 }.into()
}

/// Colore per articolazione (0 = grigio).
fn art_color(art: u8) -> Color32 {
    if art == 0 {
        return Color32::from_gray(150);
    }
    let h = ((art as f32 - 1.0) * 0.38).fract();
    egui::ecolor::HsvaGamma { h: h, s: 0.65, v: 0.9, a: 1.0 }.into()
}

fn start_audition(app: &mut SonoraApp, track: u64, pitch: u8, velocity: u8) {
    // Uscita MIDI (anteprima nota) spenta: niente ascolto.
    if !app.ed.midi_out {
        return;
    }
    if let Some((t, p)) = app.audition.take() {
        app.note_off(t, p);
    }
    app.note_on(track, pitch, velocity);
    app.audition = Some((track, pitch));
    app.audition_at = std::time::Instant::now();
}

/// Colore della nota secondo la velocity, misurato sul piano roll di Logic (R-001):
/// viola → blu-petrolio → verde acqua → verde → verde-giallo → ocra → arancio-rosso.
/// I campioni sono da JPEG, affidabilità B (±3 di velocity nella stima).
/// Colore della velocity (tabella misurata in Logic, editorparity::VELOCITY_COLORS).
pub fn velocity_color(v: u8) -> Color32 {
    crate::editorparity::vel_base(v)
}

/// Scorrimento verticale all'apertura di una regione vuota nell'editor della finestra principale
/// (vedi sopra: frazione 0,5444 della corsa, dati dell'AX di Logic 13).
pub fn pr_open_scroll(total_h: f32, view_h: f32) -> f32 {
    0.5444 * (total_h - view_h).max(0.0)
}

/// Nome della nota come nel piano roll di Logic (diesis, Do centrale = C3).
pub fn pitch_name(p: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", N[(p % 12) as usize], p as i32 / 12 - crate::prefs::oct_base())
}

/// Fumetto informativo (help tag) sotto il puntatore: etichette a destra allineate, valori a sinistra.
pub fn help_tag(ui: &egui::Ui, at: Pos2, rows: &[(&str, String)]) {
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("help_tag")));
    let font = FontId::proportional(12.0);
    let lw = rows.iter().map(|(l, _)| ui.fonts_mut(|f| f.layout_no_wrap(format!("{l}:"), font.clone(), Color32::WHITE).size().x)).fold(0.0f32, f32::max);
    let vw = rows.iter().map(|(_, v)| ui.fonts_mut(|f| f.layout_no_wrap(v.clone(), font.clone(), Color32::WHITE).size().x)).fold(0.0f32, f32::max);
    let h = rows.len() as f32 * 16.0 + 8.0;
    let rect = Rect::from_min_size(at + vec2(-(lw + vw + 22.0) * 0.5, 18.0), vec2(lw + vw + 22.0, h));
    p.rect_filled(rect, CornerRadius::same(6), Color32::from_rgba_unmultiplied(28, 28, 30, 235));
    p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, Color32::from_gray(90)), egui::StrokeKind::Inside);
    for (k, (l, v)) in rows.iter().enumerate() {
        let y = rect.top() + 4.0 + k as f32 * 16.0 + 8.0;
        p.text(pos2(rect.left() + 8.0 + lw, y), Align2::RIGHT_CENTER, format!("{l}:"), font.clone(), Color32::from_gray(150));
        p.text(pos2(rect.left() + 14.0 + lw, y), Align2::LEFT_CENTER, v, font.clone(), Color32::WHITE);
    }
}

/// Tasto premuto sulla tastiera disegnata: sulla parte dei tasti neri vale la riga, a destra
/// (solo tasti bianchi) il tasto bianco che occupa quel punto.
fn key_at(p: Pos2, keys: Rect, kh: f32, y_of: &dyn Fn(u8) -> f32, pitch_at: &dyn Fn(f32) -> u8) -> u8 {
    let row = pitch_at(p.y);
    if p.x < keys.left() + keys.width() * 0.6 && is_black(row) {
        return row;
    }
    let base = row / 12 * 12;
    let bottom = y_of(base) + kh;
    let wh = kh * 12.0 / 7.0;
    let k = ((bottom - p.y) / wh).floor().clamp(0.0, 6.0) as usize;
    (base as u16 + [0u16, 2, 4, 5, 7, 9, 11][k]).min(127) as u8
}

/// Maniglie tempo: le note selezionate si allungano o comprimono rispetto alla maniglia opposta
/// (perno). Oltre il perno le posizioni si specchiano: senza Maiusc l'inizio di ogni nota resta
/// il suo punto di partenza (gli accordi restano insieme), con Maiusc le note si invertono.
pub fn stretch_notes(notes: &mut [Note], orig: &[(usize, u64, u64)], range: (u64, u64), right: bool, to: u64, reverse: bool) {
    let (a, b) = range;
    let (pivot, from) = if right { (a, b) } else { (b, a) };
    let span = from as f64 - pivot as f64;
    if span.abs() < 1.0 {
        return;
    }
    let f = (to as f64 - pivot as f64) / span;
    for &(j, st, len) in orig {
        let Some(n) = notes.get_mut(j) else { continue };
        let nl = ((len as f64) * f.abs()).round().max(1.0) as u64;
        let s = pivot as f64 + (st as f64 - pivot as f64) * f;
        let s = if f < 0.0 && reverse { s - nl as f64 } else { s };
        n.start = s.round().max(0.0) as u64;
        n.length = nl;
    }
}

/// Barra dei menu locali del Piano roll, Logic 13 (AX `pianoroll_regione_vuota_2560x1396_IT.json`,
/// barra 237…2560 × 910…950, x dal bordo sinistro): menu +10/+96/+181 (85/84/64 × 24 a +8),
/// pulsanti 37×26 a +7: Modalità contratta +252, Automazione +295, Ingresso/Uscita MIDI +338/+374,
/// Segui +417, Link +460; strumenti 87 centrati nella barra; da destra: posizione del puntatore
/// −626 (122), Allinea −448 (33) + menu −415 (205), Zoom orizzontale automatico −204, cursori di
/// zoom −141/−66 nel riquadro #1e1e1e.
/// 12.3: menu +8, pulsanti 37×23 a +258…+456, strumenti +557, «Allinea:» −492.
pub const PR_BAR_X: [f32; 6] = [252.0, 295.0, 338.0, 374.0, 417.0, 460.0];

/// Testo della posizione del puntatore nella barra («F2   8 1 4 1»: nota e posizione con il tick
/// contato da 1, come nell'AX della 13).
pub fn pointer_text(p: &engine::Project, pitch: u8, tick: u64) -> String {
    let pos = p.format_position(tick);
    let mut f: Vec<String> = pos.split_whitespace().map(|x| x.to_string()).collect();
    if let Some(t) = f.last_mut().and_then(|x| x.parse::<u64>().ok()) {
        *f.last_mut().unwrap() = (t + 1).to_string();
    }
    format!("{}   {}", note_name(pitch), f.join(" "))
}

fn toolbar(app: &mut SonoraApp, ui: &mut Ui, bar: Rect) {
    use crate::editorparity::chrome as ch;
    let p = ui.painter();
    p.rect_filled(bar, 0.0, ch::BAR);
    let (l, r, y) = (bar.left(), bar.right(), bar.top() + 7.0);
    let at = |x: f32, w: f32| Rect::from_min_size(pos2(x, y), vec2(w, 26.0));
    let mt = |x: f32, w: f32| Rect::from_min_size(pos2(x, y + 1.0), vec2(w, 24.0));
    let menus = [(mt(l + 10.0, 85.0), tx("Modifica", "Edit")), (mt(l + 96.0, 84.0), tx("Funzioni", "Functions")), (mt(l + 181.0, 64.0), tx("Vista", "View"))];
    ch::menus(app, ui, &menus, &mut |app, k, m| match k {
        0 => crate::menubar::edit_piano(app, m),
        1 => crate::pianomenus::functions_mb(app, m),
        _ => crate::pianomenus::view_mb(app, m),
    });
    let bx = PR_BAR_X;
    let drums = app.selected_region.is_some_and(|(t, _)| has_drum_names(app, t));
    if ch::toggle(ui, at(l + bx[0], 37.0), app.ed.pr_collapse && drums, ch::SEG_ON, drums, "pr_collapse", tx("Modalità contratta", "Collapse Mode"), ch::ic_collapse) {
        app.ed.pr_collapse = !app.ed.pr_collapse;
    }
    if ch::toggle(ui, at(l + bx[1], 37.0), app.pr_auto_area, ch::SEG_ON, true, "pr_auto", tx("Mostra/nascondi automazione (A)", "Show/Hide Automation (A)"), ch::ic_auto) {
        app.pr_auto_area = !app.pr_auto_area;
        if app.pr_auto_area && app.pr_auto_param == crate::pianoauto::AreaParam::Off {
            app.pr_auto_param = crate::pianoauto::AreaParam::Velocity;
        }
    }
    let io = [at(l + bx[2], 36.0), at(l + bx[3], 37.0)];
    ch::pair(ui, io, [app.step_input, app.ed.midi_out], [ch::SEG_ON, ch::OUT_ON]);
    ch::ic_midi(ui.painter(), io[0].center(), Color32::WHITE, false);
    ch::ic_midi(ui.painter(), io[1].center(), Color32::WHITE, true);
    if ui.interact(io[0], Id::unique("pr_midi_in"), Sense::click()).on_hover_text(tx("Ingresso MIDI (registrazione step) (Alt+I)", "MIDI In (Step Input) (Option-I)")).clicked() {
        app.step_input = !app.step_input;
    }
    if ui.interact(io[1], Id::unique("pr_midi_out"), Sense::click()).on_hover_text(tx("Uscita MIDI (anteprima nota) (Alt+O)", "MIDI Out (Note Preview) (Option-O)")).clicked() {
        app.ed.midi_out = !app.ed.midi_out;
    }
    if ch::toggle(ui, at(l + bx[4], 37.0), app.ed.pr_follow, ch::SEG_ON, true, "pr_follow", tx("Segui testina di riproduzione (Ctrl+Alt+<)", "Catch Playhead"), ch::ic_follow) {
        app.ed.pr_follow = !app.ed.pr_follow;
    }
    if ch::toggle(ui, at(l + bx[5], 37.0), app.pr_link, ch::LINK_ON, true, "pr_link", tx("Link", "Link"), ch::ic_link) {
        app.pr_link = !app.pr_link;
    }
    let mut ct = Tool::from_id(&app.editing.cmd_tool_piano).unwrap_or(Tool::Pencil);
    // Strumenti: gruppo di 87 centrato nella barra (AX 1355…1442 con la barra 237…2560); con la
    // barra stretta (finestra da 1024) subito dopo Link.
    let link_end = l + bx[5] + 37.0;
    let centered = (l + ((r - l) - 87.0) / 2.0).round();
    let tx0 = if centered >= link_end + 12.0 && r - 448.0 >= centered + 87.0 + 12.0 { centered } else { link_end + 8.0 };
    if ch::tools(ui, [mt(tx0 + 1.0, 42.0), mt(tx0 + 44.0, 42.0)], &mut app.pr_tool, &mut ct) {
        app.editing.cmd_tool_piano = ct.id().to_string();
        crate::settings::set_editing(&app.editing);
    }
    let left_end = tx0 + 87.0;
    // Posizione del puntatore (nota e posizione sotto il mouse nella griglia), riquadro #1e1e1e.
    if r - 626.0 >= left_end + 12.0 {
        let pr = Rect::from_min_size(pos2(r - 626.0, y), vec2(122.0, 26.0));
        let p = ui.painter();
        p.rect_filled(pr, CornerRadius::same(7), Color32::from_rgb(0x1e, 0x1e, 0x1e));
        if let Some((pitch, tick)) = ui.data(|d| d.get_temp::<(u8, u64)>(Id::unique("pr_pointer"))) {
            p.text(pr.center(), Align2::CENTER_CENTER, pointer_text(&app.project, pitch, tick), FontId::proportional(13.0), Color32::from_gray(0xd8));
        }
    }
    // Allinea: pulsante blu acceso/spento + menu a comparsa (Logic 13); barra stretta: solo l'icona.
    if r - 448.0 >= left_end + 12.0 {
        let pw = at(r - 448.0, 33.0);
        ui.painter().text(pos2(r - 454.0, pw.center().y), Align2::RIGHT_CENTER, tx("Allinea:", "Snap:"), FontId::proportional(13.0), Color32::from_gray(0xa6));
        crate::timeline::seg_group(ui, &[pw], &[app.pr_snap.on]);
        crate::widgets::paint_glyph(ui.painter(), pw.center(), crate::widgets::Glyph::Power, Color32::WHITE);
        if ui.interact(pw, Id::unique("pr_snap_power"), Sense::click()).on_hover_text(tx("Allinea alla griglia", "Snap to Grid")).clicked() {
            app.pr_snap.on = !app.pr_snap.on;
        }
        let resp = ch::popup_button(ui, at(r - 415.0, 205.0), &app.pr_snap.value.label(), "pr_snap");
        egui::Popup::menu(&resp).show(|ui| ch::snap_items(ui, &mut app.pr_snap));
    } else if r - 247.0 >= left_end + 12.0 {
        let mr = at(r - 247.0, 41.0);
        crate::timeline::seg_group(ui, &[mr], &[false]);
        crate::widgets::paint_glyph(ui.painter(), mr.center() - vec2(8.0, 1.0), crate::widgets::Glyph::SnapMenu, Color32::WHITE);
        crate::widgets::paint_glyph(ui.painter(), mr.center() + vec2(10.0, 0.0), crate::widgets::Glyph::ChevronDown, Color32::from_gray(0xb0));
        let resp = ui.interact(mr, Id::unique("pr_snap_ic"), Sense::click()).on_hover_text(tx("Allinea", "Snap"));
        egui::Popup::menu(&resp).show(|ui| ch::snap_items(ui, &mut app.pr_snap));
    }
    if r - 204.0 >= left_end + 12.0 && ch::toggle(ui, at(r - 204.0, 37.0), app.ed.pr_auto_zoom, ch::SEG_ON, true, "pr_autozoom", tx("Zoom orizzontale automatico", "Horizontal Auto Zoom"), ch::ic_autozoom_h) {
        app.ed.pr_auto_zoom = !app.ed.pr_auto_zoom;
    }
    if r - 161.0 >= left_end + 12.0 {
        // Cursori di zoom nel riquadro scuro #1e1e1e (come l'area tracce della 13).
        let zbox = Rect::from_min_max(pos2(r - 161.0, y + 1.0), pos2(r - 10.0, y + 25.0));
        let p = ui.painter();
        p.rect_filled(zbox, CornerRadius::same(7), Color32::from_rgb(0x1e, 0x1e, 0x1e));
        p.line_segment([pos2(r - 84.0 + 0.5, y + 6.0), pos2(r - 84.0 + 0.5, y + 20.0)], Stroke::new(1.0, Color32::from_rgb(0x3a, 0x3a, 0x3a)));
        crate::widgets::paint_glyph(p, pos2(r - 151.0, y + 13.0), crate::widgets::Glyph::ArrowsV, Color32::from_gray(0xe0));
        crate::widgets::paint_glyph(p, pos2(r - 75.0, y + 13.0), crate::widgets::Glyph::ArrowsH, Color32::from_gray(0xe0));
        let vz = Rect::from_min_size(pos2(r - 141.0, y + 1.0), vec2(50.0, 24.0));
        let hz = Rect::from_min_size(pos2(r - 66.0, y + 1.0), vec2(51.0, 24.0));
        let mut fv = app.ed.pr_vzoom;
        if crate::timeline::zoom_slider(ui, vz, &mut fv, "pr_vz").on_hover_text(tx("Zoom verticale", "Vertical Zoom")).changed() {
            app.ed.pr_vzoom = fv;
        }
        let (lo, hi) = (4f32.ln(), crate::timeline::MAX_PX_PER_BEAT.ln());
        let mut fh = ((app.pr_px_per_beat.ln() - lo) / (hi - lo)).clamp(0.0, 1.0);
        if crate::timeline::zoom_slider(ui, hz, &mut fh, "pr_hz").on_hover_text(tx("Zoom orizzontale", "Horizontal Zoom")).changed() {
            app.pr_px_per_beat = (lo + fh * (hi - lo)).exp();
            app.ed.pr_auto_zoom = false;
            app.ed.pr_auto_was = false;
            app.ed.pr_zoom_saved = None;
        }
    }
}

/// Zoom orizzontale automatico del Piano roll: la regione riempie la vista (10 pt a sinistra e
/// 9 a destra) e la segue quando cambia lunghezza o regione, a ogni larghezza dell'editor.
/// Accenderlo ricorda lo zoom di prima, spegnerlo lo ripristina; uno zoom manuale (cursore,
/// Ctrl+rotella, strumento Zoom) lo spegne e lo zoom resta quello scelto.
pub fn pr_auto_zoom(app: &mut SonoraApp, region_len: u64, view_w: f32) {
    let e = &mut app.ed;
    if e.pr_auto_zoom != e.pr_auto_was {
        if e.pr_auto_zoom {
            e.pr_zoom_saved = Some((app.pr_px_per_beat, app.pr_scroll_x));
            e.pr_auto_set = None;
        } else if let Some((ppb, sx)) = e.pr_zoom_saved.take() {
            app.pr_px_per_beat = ppb;
            app.pr_scroll_x = sx;
        }
        e.pr_auto_was = e.pr_auto_zoom;
    }
    if e.pr_auto_zoom && e.pr_auto_set.is_some_and(|v| (v - app.pr_px_per_beat).abs() > 1e-3) {
        e.pr_auto_zoom = false;
        e.pr_auto_was = false;
        e.pr_zoom_saved = None;
        e.pr_auto_set = None;
        return;
    }
    if !e.pr_auto_zoom {
        return;
    }
    let beats = (region_len as f32 / PPQ as f32).max(0.25);
    app.pr_px_per_beat = ((view_w - 19.0) / beats).clamp(4.0, crate::timeline::MAX_PX_PER_BEAT);
    app.pr_scroll_x = 0.0;
    app.ed.pr_auto_set = Some(app.pr_px_per_beat);
}

#[cfg(test)]
mod auto_zoom_tests {
    /// Bug 28/11: lo zoom orizzontale automatico del Piano roll adatta la regione alla larghezza
    /// della vista; spegnendolo torna lo zoom di prima, uno zoom manuale lo spegne.
    #[test]
    fn zoom_automatico_del_piano_roll() {
        let mut app = crate::menumodel::parity::base_app();
        app.pr_px_per_beat = 50.0;
        let len = engine::PPQ * 16;
        for w in [600.0f32, 1200.0] {
            super::pr_auto_zoom(&mut app, len, w);
            assert!((app.pr_px_per_beat * 16.0 - (w - 19.0)).abs() < 0.5);
        }
        app.ed.pr_auto_zoom = false;
        super::pr_auto_zoom(&mut app, len, 1200.0);
        assert_eq!(app.pr_px_per_beat, 50.0, "spento: torna lo zoom di prima");
        app.ed.pr_auto_zoom = true;
        super::pr_auto_zoom(&mut app, len, 1200.0);
        app.pr_px_per_beat = 120.0;
        super::pr_auto_zoom(&mut app, len, 1200.0);
        assert!(!app.ed.pr_auto_zoom, "lo zoom manuale spegne lo zoom automatico");
        assert_eq!(app.pr_px_per_beat, 120.0);
    }
}

/// Larghezze di inspector e tastiera (con i nomi della batteria: tastiera 22 + nomi 120).
pub fn pr_columns(insp_w0: f32, is_drums: bool) -> (f32, f32) {
    use crate::editorparity::chrome as ch;
    let keys_w = if is_drums { 142.0 } else { ch::KEYS_W };
    let insp_w = if insp_w0 > 0.0 { (insp_w0 + ch::KEYS_W - keys_w).max(if is_drums { ch::PR_INSP_W_DRUMS } else { 0.0 }) } else { 0.0 };
    (insp_w, keys_w)
}

#[cfg(test)]
mod drum_cols_tests {
    use crate::editorparity::chrome as ch;
    /// Bug 28/11: con la batteria l'inspector resta largo 187 (PNG della finestra 1024: 0…187,
    /// tastiera e nomi fino a 329) e non si schiaccia nell'area editor della finestra principale.
    #[test]
    fn colonne_del_piano_roll_della_batteria() {
        assert_eq!(super::pr_columns(ch::PR_INSP_W_WIN, true), (187.0, 142.0));
        // Sessione 27: inspector dell'area editor della 13 largo 294 (12.3: 238): con la batteria
        // la griglia resta dove sarebbe senza (294 + 38 = 190 + 142), sopra il minimo di 187.
        assert_eq!(super::pr_columns(ch::PR_INSP_W, true), (190.0, 142.0));
        assert_eq!(super::pr_columns(ch::PR_INSP_W, false), (ch::PR_INSP_W, ch::KEYS_W));
    }
}

#[cfg(test)]
mod logic13_tests {
    use crate::editorparity::chrome as ch;

    /// Sessione 27: barra, legenda e righello del Piano roll alle quote dell'AX della 13
    /// (`pianoroll_regione_vuota_2560x1396_IT.json`: editor da y 872, barra 910…950, righello
    /// 950…995, inspector 237…531, tastiera 531…569; pulsanti della barra a x dal bordo 237).
    #[test]
    fn piano_roll_come_logic_13() {
        let d: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("/home/claude/audit13/ax/finestre/pianoroll_regione_vuota_2560x1396_IT.json").unwrap()).unwrap();
        fn find<'a>(n: &'a serde_json::Value, desc: &str, out: &mut Vec<&'a serde_json::Value>) {
            if n["desc"].as_str() == Some(desc) || n["title"].as_str() == Some(desc) {
                out.push(n);
            }
            if let Some(c) = n["ch"].as_array() {
                for x in c {
                    find(x, desc, out);
                }
            }
        }
        let get = |desc: &str| {
            let mut v = Vec::new();
            find(&d["tree"], desc, &mut v);
            // I gruppi «Piano roll» sono dopo il pulsante di scelta omonimo: solo i non pulsanti.
            let n = v.into_iter().find(|n| n["pos"][1].as_f64().unwrap_or(0.0) > 860.0 && (desc != "Piano roll" || n["role"].as_str() == Some("AXGroup"))).unwrap_or_else(|| panic!("{desc}"));
            (n["pos"][0].as_f64().unwrap() as f32, n["pos"][1].as_f64().unwrap() as f32, n["size"][0].as_f64().unwrap() as f32, n["size"][1].as_f64().unwrap() as f32)
        };
        let l = 237.0;
        let bar = get("Piano roll");
        assert_eq!((bar.1 - 872.0, bar.3), (ch::HEADER_H, ch::BAR_H));
        let leg = get("Legenda di Piano roll");
        assert_eq!((leg.1 - bar.1, leg.2 - ch::KEYS_W, leg.3), (ch::BAR_H, ch::PR_INSP_W, ch::LEGEND_H));
        let names = ["Modalità contratta", "Mostra/nascondi automazione", "Ingresso MIDI (registrazione step)", "Uscita MIDI (anteprima nota)", "Segui testina di riproduzione", "Link"];
        for (k, n) in names.iter().enumerate() {
            let b = get(n);
            assert_eq!(b.0 - l, super::PR_BAR_X[k], "{n}");
            assert_eq!(b.1 - bar.1, 7.0, "{n}");
        }
        let m = get("Modifica");
        assert_eq!((m.0 - l, m.2, m.3), (10.0, 85.0, 24.0));
        // Ciclo nel righello: la zona del ciclo è alta 24 come «ciclo regione».
        let c = get("ciclo regione");
        assert_eq!((c.1, c.3), (leg.1, ch::RULER_TOP_H));
        // Riquadro della posizione del puntatore e testo («F2   8 1 4 1»).
        let p = engine::Project::default();
        let t = p.ticks_per_bar() * 7 + engine::PPQ * 3;
        assert_eq!(super::pointer_text(&p, 53, t), "F2   8 4 1 1");
        assert_eq!(get("Allinea").0 - 2560.0, -448.0);
        assert_eq!(get("Tipo di allineamento").0 - 2560.0, -415.0);
        assert_eq!(get("Zoom orizzontale automatico").0 - 2560.0, -204.0);
    }

    /// Sessione 28: posizione verticale all'apertura di una regione vuota. Nell'AX della 13 la barra
    /// verticale delle note è alta 417 (area visibile) e il fondo del tasto C3 sta 199 pt sotto la
    /// cima dei tasti (1167 + 27 − 995): con le righe di 16 pt la regola di Sonora deve mettere il
    /// fondo della riga del Do3 alla stessa quota (±1 pt).
    #[test]
    fn tastiera_all_apertura_come_logic_13() {
        let d: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("/home/claude/audit13/ax/finestre/pianoroll_regione_vuota_2560x1396_IT.json").unwrap()).unwrap();
        fn find<'a>(n: &'a serde_json::Value, f: &dyn Fn(&serde_json::Value) -> bool) -> Option<&'a serde_json::Value> {
            if f(n) {
                return Some(n);
            }
            n["ch"].as_array()?.iter().find_map(|x| find(x, f))
        }
        let num = |n: &serde_json::Value, k: &str, i: usize| n[k][i].as_f64().unwrap() as f32;
        let kb = find(&d["tree"], &|n| n["desc"].as_str() == Some("Tastiera “Piano roll”")).unwrap();
        let c3 = find(kb, &|n| n["role"].as_str() == Some("AXButton") && n["title"].as_str() == Some("C3")).unwrap();
        // Barra verticale dell'area delle note (x 2542, dalla cima dei tasti).
        let vbar = find(&d["tree"], &|n| n["role"].as_str() == Some("AXScrollBar") && n["pos"][0].as_f64() == Some(2542.0) && n["pos"][1].as_f64().unwrap_or(0.0) > 990.0).unwrap();
        let view_h = num(vbar, "size", 1);
        assert_eq!(view_h, 417.0);
        assert!((vbar["value"].as_f64().unwrap() - 0.5444).abs() < 1e-3);
        let c3_bottom = num(c3, "pos", 1) + num(c3, "size", 1) - num(kb, "pos", 1);
        let kh = crate::editorparity::pr_row_h(0.6667).round();
        assert_eq!(kh, 16.0);
        let y = super::pr_open_scroll(128.0 * kh, view_h).round();
        let sonora = (128.0 - 60.0) * kh - y;
        assert!((sonora - c3_bottom).abs() <= 1.0, "Sonora {sonora}, Logic {c3_bottom}");
    }
}
