//! Editor di partitura (Score Editor): vista lineare, a pagina e Lead Sheet, sopra il motore di
//! notazione (`notation`). Clic per selezionare, doppio clic (o strumento Nota) per inserire,
//! trascinamento per cambiare altezza (per gradi della tonalità) e posizione, Canc per eliminare,
//! simboli della Part Box sul rigo.

use crate::app::SonoraApp;
use crate::notation::{self, Anchor, Canvas, Clef, Col, NoteRef};
use crate::theme;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, Ui, pos2, vec2};
use engine::{PPQ, ScoreSymbol, ScoreText, ScoreViewMode, tx};

// ------------------------------------------------------------------ superficie egui

struct EguiCanvas<'a> {
    p: &'a egui::Painter,
    off: egui::Vec2,
}

fn c32(c: Col) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

impl Canvas for EguiCanvas<'_> {
    fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: Col) {
        self.p.line_segment([pos2(a.0, a.1) + self.off, pos2(b.0, b.1) + self.off], Stroke::new(w, c32(c)));
    }
    fn polyline(&mut self, pts: &[(f32, f32)], w: f32, c: Col) {
        let v: Vec<Pos2> = pts.iter().map(|p| pos2(p.0, p.1) + self.off).collect();
        self.p.add(egui::Shape::line(v, Stroke::new(w, c32(c))));
    }
    fn fill(&mut self, pts: &[(f32, f32)], c: Col) {
        let v: Vec<Pos2> = pts.iter().map(|p| pos2(p.0, p.1) + self.off).collect();
        self.p.add(egui::Shape::convex_polygon(v, c32(c), Stroke::NONE));
    }
    fn text(&mut self, p: (f32, f32), s: &str, size: f32, anchor: Anchor, c: Col, bold: bool) {
        let a = match anchor {
            Anchor::Left => Align2::LEFT_CENTER,
            Anchor::Center => Align2::CENTER_CENTER,
            Anchor::Right => Align2::RIGHT_CENTER,
        };
        let font = FontId::proportional(size);
        if bold {
            // Grassetto simulato con un doppio passaggio.
            self.p.text(pos2(p.0 + 0.5, p.1) + self.off, a, s, font.clone(), c32(c));
        }
        self.p.text(pos2(p.0, p.1) + self.off, a, s, font, c32(c));
    }
}

// ------------------------------------------------------------------ cosa mostrare

/// Tracce della partitura: lo Score Set scelto, altrimenti la traccia della regione selezionata.
pub fn shown_tracks(app: &SonoraApp) -> Vec<u64> {
    if let Some(set) = app.score_set_sel.and_then(|k| app.project.score_sets.get(k)) {
        if !set.track_ids.is_empty() {
            return app.project.tracks.iter().filter(|t| set.track_ids.contains(&t.id)).map(|t| t.id).collect();
        }
    }
    app.selected_region.map(|(t, _)| t).or(app.selected_track).into_iter().collect()
}

/// Intervallo delle misure: dalla prima all'ultima regione MIDI delle tracce (almeno 4 battute).
pub fn shown_range(app: &SonoraApp, tracks: &[u64]) -> (u64, u64) {
    let regs = tracks.iter().filter_map(|t| app.project.track(*t)).flat_map(|t| t.regions.iter()).filter(|r| r.audio.is_none());
    let (mut a, mut b) = (u64::MAX, 0u64);
    for r in regs {
        a = a.min(r.start);
        b = b.max(r.end());
    }
    if a == u64::MAX {
        a = 0;
        b = 0;
    }
    let from = app.project.bar_at(a).start;
    let min_end = app.project.bar_at(from).start + app.project.ticks_per_bar() * 4;
    (from, b.max(min_end))
}

// ------------------------------------------------------------------ editor

/// Altezza della corsia di automazione sotto la Partitura.
pub const SCORE_AUTO_H: f32 = 90.0;

/// `View` di riferimento per la corrispondenza della Partitura (passo medio per allineamento).
fn warp_view(w: &[(f64, f32)]) -> crate::timeline::View {
    let ppt = match (w.first(), w.last()) {
        (Some(a), Some(b)) if b.0 > a.0 => ((b.1 - a.1) as f64 / (b.0 - a.0)) as f32,
        _ => 0.05,
    };
    crate::timeline::View { left: w.first().map(|p| p.1).unwrap_or(0.0), ppt: ppt.max(1e-4), scroll: 0.0 }
}

pub fn score_editor(app: &mut SonoraApp, ui: &mut Ui) {
    use crate::editorparity::chrome as ch;
    let tracks = shown_tracks(app);
    let mut area = ui.available_rect_before_wrap();
    // Legenda (colonna di 100 pt con il pulsante delle tracce globali) e righello (23 + 21).
    let linear = app.score_view == ScoreViewMode::Linear;
    let legend = Rect::from_min_size(area.min, vec2(ch::SC_HEAD_W, ch::LEGEND_H));
    let ruler = Rect::from_min_max(pos2(legend.right(), area.top()), pos2(area.right(), area.top() + ch::RULER_TOP_H));
    let strip = Rect::from_min_max(pos2(legend.right(), ruler.bottom()), pos2(area.right(), legend.bottom()));
    {
        let p = ui.painter();
        p.rect_filled(legend, 0.0, ch::BAR);
        p.line_segment([pos2(area.left(), area.top() + 0.5), pos2(area.right(), area.top() + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x3f, 0x3f, 0x3f)));
        // Logic 13 (PNG partitura_focus_editor_2560x1396): righello come quello del Piano roll,
        // zona del ciclo con le righe diagonali e il ciclo giallo, scala #141414.
        p.rect_filled(Rect::from_min_max(ruler.min, strip.max), 0.0, theme::BG);
        p.line_segment([pos2(ruler.left(), ruler.top() + 0.5), pos2(ruler.right(), ruler.top() + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x16, 0x16, 0x16)));
    }
    // Sessione 27: area del ciclo nel righello della vista lineare (misure della partitura), come
    // nell'area tracce: clic, trascinamento, bordi, Maiusc e Comando (cycleruler.rs).
    let cycle_zone = Rect::from_min_max(pos2(ruler.left(), ruler.top() + 1.0), ruler.max);
    let warp0 = app.score_warp.clone();
    let mut cyc = (0.0f32, 0.0f32);
    if linear && warp0.len() >= 2 {
        let v = warp_view(&warp0);
        let p = ui.painter_at(cycle_zone);
        cyc = crate::timeline::with_warp(&warp0, || crate::cycleruler::paint(&p, cycle_zone, v, &app.project));
        let step = app.tstep(v.ppt.max(1e-4));
        crate::timeline::with_warp(&warp0, || crate::cycleruler::interact(app, ui, cycle_zone, v, step, egui::Id::unique("sc_cycle")));
    }
    let gr = Rect::from_min_size(legend.min + vec2(56.0, 11.0), vec2(35.0, 23.0));
    if ch::toggle(ui, gr, app.ed.sc_globals, ch::SEG_ON, true, "sc_globals", tx("Mostra/nascondi tracce globali (G)", "Show/Hide Global Tracks (G)"), |p, c, col| crate::widgets::paint_glyph(p, c, crate::widgets::Glyph::GlobalTracks, col)) {
        app.ed.sc_globals = !app.ed.sc_globals;
    }
    area.min.y = legend.bottom();
    let mut bar_xs: Vec<(f32, u64, Vec<f32>)> = Vec::new();
    // Tracce globali (manuale: solo nella vista lineare) sotto il righello, con le misure
    // allineate a quelle della partitura (corrispondenza del fotogramma prima).
    let warp = app.score_warp.clone();
    let wview = warp_view(&warp);
    if app.ed.sc_globals && linear && warp.len() >= 2 {
        let tpb = app.project.ticks_per_bar();
        let fr = Rect::from_min_max(area.min, area.max);
        let y = crate::timeline::with_warp(&warp, || crate::timeline::global_rows(app, ui, fr, legend.right(), area.top(), wview, tpb, 2));
        area.min.y = y;
    }
    // Automazione (A, pulsante della barra): corsia sotto la partitura e controlli in fondo
    // all'inspector (manuale, «Usare l'automazione nella Partitura»).
    let auto_track = if app.score_show_auto { tracks.first().and_then(|t| app.project.tracks.iter().position(|x| x.id == *t)) } else { None };
    let auto_lane = auto_track.filter(|_| linear).map(|_| {
        let r = Rect::from_min_max(pos2(area.left(), area.bottom() - SCORE_AUTO_H), area.max);
        area.max.y = r.top();
        r
    });
    if app.score_insp {
        let insp = Rect::from_min_size(area.min, vec2(200.0, area.height().max(360.0)));
        // Lo spazio dell'inspector fa parte dell'editor (anche nella finestra staccata).
        ui.painter().rect_filled(insp, 0.0, theme::INSPECTOR);
        ui.expand_to_include_rect(insp);
        let mut iu = ui.new_child(egui::UiBuilder::new().max_rect(insp.shrink(4.0)));
        egui::ScrollArea::vertical().id_salt("score_insp").show(&mut iu, |ui| inspector(app, ui));
        if let Some(i) = auto_track {
            let bottom = insp.bottom().min(area.bottom());
            let row = Rect::from_min_max(pos2(insp.left(), bottom - crate::automation::AUTO_ROW_H - 4.0), pos2(insp.right(), bottom - 4.0));
            ui.painter().rect_filled(row.expand2(vec2(0.0, 2.0)), 0.0, theme::INSPECTOR);
            let [b, m, p] = crate::automation::header_rects(Rect::from_min_max(pos2(row.left() - 63.0, row.top()), row.max));
            crate::automation::header_controls_in(app, ui, i, [b, m, p], row);
        }
        area.min.x += 204.0;
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    let ui = &mut child;
    if tracks.is_empty() {
        ui.label(RichText::new(tx("Seleziona una traccia o una regione MIDI", "Select a track or a MIDI region")).color(theme::TEXT_DIM));
        return;
    }
    let (from, mut to) = shown_range(app, &tracks);
    if linear {
        // Vista lineare: misure fino a riempire la vista (in Logic il righello continua).
        let bar_w = 4.05 * 7.0 * app.score_zoom * app.project.ticks_per_bar() as f32 / engine::PPQ as f32;
        let n = (ui.available_width() / bar_w.max(1.0)).ceil() as u64 + 2;
        to = to.max(from + app.project.ticks_per_bar() * n);
    }
    let mut parts = notation::build_parts(&app.project, &tracks, from, to);
    if linear {
        notation::apply_logic_rests(&mut parts);
    }
    let lead = app.project.score_settings.style == 4 || app.score_view == ScoreViewMode::LeadSheet;
    let page = app.score_view == ScoreViewMode::Page;
    let avail = ui.available_width().max(400.0);
    // Vista pagine: pagine bianche (proporzioni A4) con il numero di pagina in alto a destra.
    let page_w = (avail - 60.0).clamp(400.0, 820.0);
    let wrap = match app.score_view {
        ScoreViewMode::Linear => None,
        ScoreViewMode::Page => Some(page_w - 40.0),
        _ => Some(avail),
    };
    let marks = app.project.score_marks.clone();
    let sel = app.score_sel.clone();
    egui::ScrollArea::both().id_salt("score_scroll").auto_shrink([false, false]).show(ui, |ui| {
        let mut probe = NullCanvas;
        let title = if page { Some((app.project.score_settings.title.clone(), app.project.score_settings.composer.clone())).filter(|t| !t.0.is_empty()) } else { None };
        let msel = app.score_mark_sel.clone();
        let o = notation::Opts { zoom: app.score_zoom, wrap, lead_sheet: lead, selected: &sel, title, ink: notation::INK, marks: &marks, sel_marks: &msel, logic: linear };
        let size = notation::render(&app.project, &parts, &o, &mut probe);
        let painter_bg;
        let (rect, resp, off) = if page {
            let ph = page_w * 1.414;
            let pages = ((size.height + 40.0) / ph).ceil().max(1.0) as usize;
            let total = vec2(page_w + 40.0, pages as f32 * (ph + 20.0) + 20.0).max(vec2(ui.available_width(), ui.available_height()));
            let (r, resp) = ui.allocate_exact_size(total, egui::Sense::click_and_drag());
            painter_bg = ui.painter_at(r);
            painter_bg.rect_filled(r, 0.0, Color32::from_gray(90));
            let x0 = r.left() + ((r.width() - page_w) / 2.0).max(20.0);
            for k in 0..pages {
                let pr = Rect::from_min_size(pos2(x0, r.top() + 20.0 + k as f32 * (ph + 20.0)), vec2(page_w, ph));
                painter_bg.rect_filled(pr, 0.0, Color32::WHITE);
                if app.project.score_settings.show_page_numbers {
                    painter_bg.text(pr.right_top() + vec2(-20.0, 16.0), Align2::RIGHT_CENTER, (k + 1).to_string(), FontId::proportional(12.0), Color32::from_gray(40));
                }
            }
            (r, resp, vec2(x0 - r.left() + 20.0, 40.0))
        } else {
            let w = size.width.max(ui.available_width());
            let h = size.height.max(ui.available_height());
            let (r, resp) = ui.allocate_exact_size(vec2(w, h), egui::Sense::click_and_drag());
            painter_bg = ui.painter_at(r);
            // Carta beige come in Logic.
            // Logic (PNG): fuori dalle regioni #bfbfb6, dentro #ebebde.
            painter_bg.rect_filled(r, 0.0, if linear { Color32::from_rgb(0xbf, 0xbf, 0xb6) } else { Color32::from_rgb(0xf7, 0xf3, 0xe6) });
            (r, resp, vec2(0.0, 0.0))
        };
        let draw_rect = Rect::from_min_size(rect.min + off, rect.size());
        // Sfondo delle regioni (vista lineare): dall'inizio alla fine della regione nella
        // posizione delle misure calcolata dal motore (passaggio di prova senza disegno).
        if linear {
            let lay0 = &size;
            for tid in &tracks {
                let Some(t) = app.project.track(*tid) else { continue };
                for rg in t.regions.iter().filter(|r| r.audio.is_none()) {
                    let (s0, s1) = notation::logic_span(rg.start, rg.end());
                    if let (Some(a), Some(b)) = (lay0.x_of(s0), lay0.x_of(s1)) {
                        let rr = Rect::from_min_max(pos2(draw_rect.left() + a, draw_rect.top() + 1.0), pos2(draw_rect.left() + b, draw_rect.bottom()));
                        painter_bg.rect_filled(rr, egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, Color32::from_rgb(0xeb, 0xeb, 0xde));
                    }
                }
            }
        }
        let mut cv = EguiCanvas { p: &painter_bg, off: draw_rect.min.to_vec2() };
        let lay = notation::render(&app.project, &parts, &o, &mut cv);
        for b in &lay.bars {
            if b.y0 <= lay.bars.first().map(|f| f.y0).unwrap_or(0.0) + 1.0 {
                // Righello: numero sulla misura e tacche dei battiti dalla stessa corrispondenza
                // tempo → x della partitura (PNG: battiti a 472/488/513 nella misura 2).
                let beat = app.project.bar_at(b.start);
                let step = (b.len / beat.beats.max(1) as u64).max(1);
                // La parte di misura prima della regione non ha né numero né tacche (PNG: niente
                // «1» né battiti fra la colonna e l'inizio della regione).
                let hide_before = if linear && b.anchors.len() > 2 && b.anchors[0].1 == b.x0 && b.anchors[1].0 > 0 { b.anchors[1].0 } else { 0 };
                let ticks: Vec<f32> = (1..beat.beats as u64).filter(|k| k * step >= hide_before).map(|k| draw_rect.left() + b.x_of(b.start + k * step)).collect();
                let label = if hide_before > 0 { f32::NEG_INFINITY } else { draw_rect.left() + b.x_of(b.start) };
                bar_xs.push((label, beat.index + 1, ticks));
            }
        }
        if linear {
            // Corrispondenza tick → x delle misure (e dei battiti) per tracce globali e automazione.
            let y0 = lay.bars.first().map(|f| f.y0).unwrap_or(0.0);
            let mut pts: Vec<(f64, f32)> = Vec::new();
            for b in lay.bars.iter().filter(|b| b.y0 <= y0 + 1.0) {
                let beats = app.project.bar_at(b.start).beats.max(1) as u64;
                let step = (b.len / beats).max(1);
                for k in 0..beats {
                    let t = b.start + k * step;
                    pts.push((t as f64, draw_rect.left() + b.x_of(t)));
                }
                pts.push(((b.start + b.len) as f64, draw_rect.left() + b.x1));
            }
            pts.dedup_by(|a, b| a.0 <= b.0);
            if pts != app.score_warp {
                app.score_warp = pts;
                ui.ctx().request_repaint();
            }
        }
        draw_playhead(app, &painter_bg, &lay, draw_rect);
        if linear {
            // Colonna fissa con chiavi e tempo in chiave: resta ferma scorrendo (il contenuto
            // passa sotto, velato).
            let vis = ui.clip_rect();
            let fifths = lay.bars.first().map(|b| b.fifths).unwrap_or(0);
            let col_w = notation::logic_column_width(fifths, 7.0 * app.score_zoom);
            let col = Rect::from_min_size(pos2(vis.left(), draw_rect.top()), vec2(col_w, draw_rect.height()));
            let cp = ui.painter_at(Rect::from_min_max(pos2(vis.left(), vis.top()), pos2(vis.left() + col_w + 1.0, vis.bottom())));
            cp.rect_filled(col, 0.0, Color32::from_rgba_unmultiplied(0xbf, 0xbf, 0xb6, 235));
            cp.line_segment([pos2(col.right() + 0.5, vis.top()), pos2(col.right() + 0.5, vis.bottom())], Stroke::new(1.0, Color32::from_rgb(0x99, 0x99, 0x92)));
            let sig = parts.first().and_then(|pt| pt.measures.first()).and_then(|m| m.first()).map(|m| m.sig).unwrap_or((4, 4));
            let mut ccv = EguiCanvas { p: &cp, off: vec2(vis.left(), draw_rect.top()) };
            notation::draw_logic_column(&app.project, &lay, sig, fifths, &mut ccv, notation::INK);
        }
        // Riproduzione con scorrimento: la vista segue la testina.
        if (app.ed.sc_follow || app.score_scroll_play) && app.playing() {
            let pos = app.position().max(0.0) as u64;
            if let Some(b) = lay.bars.iter().find(|b| pos >= b.start && pos < b.start + b.len) {
                // Scorre solo quando la battuta esce dalla vista (a pagina, senza animazione): prima
                // lo scorrimento a ogni fotogramma faceva lampeggiare i bordi della vista.
                let br = Rect::from_min_max(draw_rect.min + vec2(b.x0, b.y0), draw_rect.min + vec2(b.x1, b.y1));
                if app.score_scroll_play {
                    // Riproduzione con scorrimento: testina al centro, sfondo che scorre.
                    let x = (draw_rect.left() + b.x_of(pos)).round();
                    let r = Rect::from_center_size(pos2(x, br.center().y), vec2(1.0, br.height()));
                    ui.scroll_to_rect_animation(r, Some(egui::Align::Center), egui::style::ScrollAnimation::none());
                } else if !ui.clip_rect().contains_rect(br) {
                    ui.scroll_to_rect_animation(br, Some(egui::Align::Min), egui::style::ScrollAnimation::none());
                }
            }
        }
        // Mostra intestazioni regioni: nome della regione sopra la battuta in cui inizia.
        if app.score_region_headers {
            for tid in parts.iter().map(|p| p.track) {
                let Some(t) = app.project.track(tid) else { continue };
                for r in t.regions.iter().filter(|r| r.audio.is_none()) {
                    if let Some(b) = lay.bars.iter().find(|b| r.start >= b.start && r.start < b.start + b.len) {
                        let x = b.x_of(r.start);
                        let at = draw_rect.min + vec2(x, b.y0 - 14.0);
                        let g = painter_bg.text(at, Align2::LEFT_BOTTOM, &r.name, FontId::proportional(10.0), Color32::WHITE);
                        painter_bg.rect_filled(g.expand(2.0), 2.0, crate::theme::track_color(t.color).gamma_multiply(0.85));
                        painter_bg.text(at, Align2::LEFT_BOTTOM, &r.name, FontId::proportional(10.0), Color32::WHITE);
                    }
                }
            }
        }
        handle_input(app, ui, &lay, draw_rect, &resp);
    });
    // Corsia di automazione della prima traccia mostrata, con le misure della partitura.
    if let (Some(i), Some(lr)) = (auto_track, auto_lane) {
        let warp = app.score_warp.clone();
        let v = warp_view(&warp);
        ui.painter().rect_filled(lr, 0.0, theme::EDITOR_BG);
        ui.painter().line_segment([pos2(lr.left(), lr.top() + 0.5), pos2(lr.right(), lr.top() + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x1c, 0x1c, 0x1c)));
        let mut lu = ui.new_child(egui::UiBuilder::new().max_rect(lr));
        crate::timeline::with_warp(&warp, || crate::automation::lane(app, &mut lu, i, lr, v));
        if !app.score_insp {
            // Senza inspector i controlli stanno nell'angolo in basso a sinistra della corsia.
            let row = Rect::from_min_max(pos2(lr.left() + 4.0, lr.bottom() - crate::automation::AUTO_ROW_H), pos2(lr.left() + 230.0, lr.bottom()));
            let rects = crate::automation::header_rects(Rect::from_min_max(pos2(row.left() - 63.0, row.top()), row.max));
            crate::automation::header_controls_in(app, &mut lu, i, rects, row);
        }
    }
    // Numeri di misura sul righello, allineati alle misure della partitura.
    let p = ui.painter_at(Rect::from_min_max(ruler.min, strip.max));
    for (x, n, ticks) in bar_xs {
        for t in ticks {
            if t >= ruler.left() {
                p.line_segment([pos2(t.round() + 0.5, strip.top() + 7.0), pos2(t.round() + 0.5, strip.bottom())], Stroke::new(1.0, Color32::from_rgb(0x70, 0x71, 0x71)));
            }
        }
        if x < ruler.left() {
            continue;
        }
        let on = app.project.loop_enabled && x >= cyc.0 && x < cyc.1;
        p.line_segment([pos2(x.round() + 0.5, ruler.top() + 1.0), pos2(x.round() + 0.5, strip.bottom())], Stroke::new(1.0, if on { Color32::BLACK } else { Color32::from_gray(0x55) }));
        p.text(pos2(x.round() + 4.0, ruler.top() + 10.0), Align2::LEFT_CENTER, n.to_string(), FontId::proportional(13.0), if on { Color32::BLACK } else { Color32::from_gray(0xd0) });
    }
}

struct NullCanvas;
impl Canvas for NullCanvas {
    fn line(&mut self, _: (f32, f32), _: (f32, f32), _: f32, _: Col) {}
    fn polyline(&mut self, _: &[(f32, f32)], _: f32, _: Col) {}
    fn fill(&mut self, _: &[(f32, f32)], _: Col) {}
    fn text(&mut self, _: (f32, f32), _: &str, _: f32, _: Anchor, _: Col, _: bool) {}
}

/// Intestazione di sezione dell'Inspector della Partitura (AX: gruppo con il triangolo 29×23 a
/// +7, «Regione:» a 30 e il valore in grassetto; aperta come in Logic). Alta 38 pt.
fn sec_header(ui: &mut Ui, key: &str, label: &str, value: &str) -> bool {
    let id = egui::Id::unique(("sc_insp_hdr", key));
    let mut open: bool = ui.data_mut(|d| d.get_persisted(id)).unwrap_or(true);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), egui::Sense::click());
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(id, open));
    }
    let p = ui.painter();
    p.line_segment([pos2(rect.left(), rect.top() + 0.5), pos2(rect.right(), rect.top() + 0.5)], Stroke::new(1.0, Color32::from_rgb(0x3f, 0x3f, 0x3f)));
    let g = if open { crate::widgets::Glyph::ChevronDown } else { crate::widgets::Glyph::ChevronRight };
    crate::widgets::paint_glyph(p, pos2(rect.left() + 14.0, rect.top() + 18.5), g, Color32::from_gray(0xda));
    let lg = p.layout_no_wrap(label.to_string(), FontId::proportional(13.0), Color32::from_gray(0xb5));
    let lw = lg.size().x;
    p.galley(pos2(rect.left() + 30.0, rect.top() + 19.0 - lg.size().y / 2.0), lg, Color32::from_gray(0xb5));
    let vx = rect.left() + 30.0 + lw + 5.0;
    p.with_clip_rect(Rect::from_min_max(pos2(vx, rect.top()), pos2(rect.right() - 8.0, rect.bottom()))).text(pos2(vx, rect.top() + 19.0), Align2::LEFT_CENTER, value, FontId::new(13.0, egui::FontFamily::Name("bold".into())), Color32::WHITE);
    open
}

/// Riga dei parametri (AX: righe di 20 pt, etichetta allineata a destra in 6…120 con «:»,
/// valore da 122 largo 107).
fn prow(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), egui::Sense::hover());
    // Etichetta troppo lunga: accorciata con «...» come in Logic («Nessuna sovrappo...:»).
    let font = FontId::proportional(12.0);
    let mut txt = format!("{label}:");
    let chars: Vec<char> = label.chars().collect();
    let mut keep = chars.len();
    while keep > 3 && ui.painter().layout_no_wrap(txt.clone(), font.clone(), Color32::WHITE).size().x > 112.0 {
        keep -= 1;
        txt = format!("{}...", chars[..keep].iter().collect::<String>());
    }
    ui.painter().text(pos2(r.left() + 118.0, r.center().y), Align2::RIGHT_CENTER, txt, font, Color32::from_gray(0xc8));
    let vr = Rect::from_min_size(pos2(r.left() + 122.0, r.top()), vec2(107.0f32.min(r.right() - r.left() - 124.0), 20.0));
    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(vr).layout(egui::Layout::left_to_right(egui::Align::Center)));
    c.spacing_mut().interact_size.y = 18.0;
    add(&mut c);
}

/// Inspector della partitura: Filtro, Regione, Evento e Riquadro parti con la tavolozza (AX
/// partitura_1440x900_IT.json, y dall'alto dell'Inspector: Filtro +8, Regione +38 e righe da
/// +76, Evento +197 e righe da +235, Riquadro parti +316, tavolozza +354, note +429).
fn inspector(app: &mut SonoraApp, ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 0.0;
    // Filtro: etichetta a 11 e menu 181×23 a 48.
    let (fr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), egui::Sense::hover());
    ui.painter().text(pos2(fr.left() + 11.0, fr.top() + 19.5), Align2::LEFT_CENTER, tx("Filtro:", "Filter:"), FontId::proportional(12.0), Color32::from_gray(0xc8));
    let f = [tx("Tutti gli strumenti", "All Instruments"), tx("Strumento selezionato", "Selected Instrument")];
    let mut fc = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(fr.left() + 48.0, fr.top() + 8.0), vec2(181.0f32.min(fr.width() - 52.0), 23.0))));
    egui::ComboBox::from_id_salt("sc_filter").width(175.0f32.min(fr.width() - 58.0)).selected_text(f[app.score_filter as usize % 2]).show_ui(&mut fc, |ui| {
        for (k, l) in f.iter().enumerate() {
            crate::theme::sel_value(ui, &mut app.score_filter, k as u8, *l);
        }
    });
    let tid = shown_tracks(app).first().copied();
    if sec_header(ui, "region", tx("Regione:", "Region:"), "Default") {
        prow(ui, tx("Stile", "Style"), |ui| {
            let mut styles: Vec<String> = vec![tx("Automatico", "Auto").into(), tx("Pianoforte", "Piano").into(), tx("Violino", "Treble").into(), tx("Basso", "Bass").into(), tx("Percussioni", "Drums").into()];
            styles.extend(app.project.staff_styles.iter().map(|s| s.name.clone()));
            styles.push(tx("Lead sheet", "Lead Sheet").into());
            let lead_idx = styles.len() - 1;
            let cur = if app.project.score_settings.style == 4 { lead_idx } else { tid.and_then(|t| app.project.track(t)).map(|t| t.params.staff_style as usize).unwrap_or(0) };
            let mut v = cur;
            egui::ComboBox::from_id_salt("sc_style").width(100.0).selected_text(styles.get(cur).cloned().unwrap_or_default()).show_ui(ui, |ui| {
                for (k, l) in styles.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut v, k, l);
                }
            });
            if v != cur {
                if v == lead_idx {
                    app.project.score_settings.style = 4;
                } else {
                    app.project.score_settings.style = 0;
                    if let Some(t) = tid.and_then(|t| app.project.track_mut(t)) {
                        t.params.staff_style = v as u8;
                    }
                }
            }
        });
        let ss = &mut app.project.score_settings;
        prow(ui, tx("Quantizza", "Quantize"), |ui| {
            let qs: [((u64, u64), &str); 7] = [((0, 0), "Default"), ((PPQ / 4, 0), "16"), ((PPQ / 2, 0), "8"), ((PPQ / 4, PPQ / 6), "16,24"), ((PPQ / 2, PPQ / 3), "8,12"), ((PPQ / 8, 0), "32"), ((PPQ / 4, PPQ / 3), "16,12")];
            let cur = qs.iter().find(|q| q.0 == (ss.quant, ss.quant_tri)).map(|q| q.1).unwrap_or("Default");
            egui::ComboBox::from_id_salt("sc_q").width(100.0).selected_text(cur).show_ui(ui, |ui| {
                for ((a, b), l) in qs {
                    if crate::theme::sel_label(ui, (ss.quant, ss.quant_tri) == (a, b), l).clicked() {
                        ss.quant = a;
                        ss.quant_tri = b;
                    }
                }
            });
        });
        prow(ui, tx("Interpretazione", "Interpretation"), |ui| {
            crate::theme::check_box(ui, &mut ss.interpretation, "");
        });
        prow(ui, tx("Sincope", "Syncopation"), |ui| {
            crate::theme::check_box(ui, &mut ss.syncopation, "");
        });
        prow(ui, tx("Nessuna sovrapposizione", "No Overlap"), |ui| {
            crate::theme::check_box(ui, &mut ss.no_overlap, "");
        });
        prow(ui, tx("Punti max.", "Max. Dots"), |ui| {
            ui.add(egui::DragValue::new(&mut ss.max_dots).range(0..=3));
        });
        ui.add_space(1.0);
    }
    if sec_header(ui, "event", tx("Evento:", "Event:"), tx("Inserisci valori di default", "Insert Defaults")) {
        let ss = &mut app.project.score_settings;
        // La voce del rigo segue il canale MIDI (canale 1 = voce 1…), come in Logic.
        prow(ui, tx("Canale MIDI", "MIDI Channel"), |ui| {
            ui.add(egui::DragValue::new(&mut ss.ins_channel).range(1..=16));
        });
        prow(ui, "Velocity", |ui| {
            ui.add(egui::DragValue::new(&mut ss.ins_velocity).range(0..=127));
        });
        prow(ui, tx("Testo", "Text"), |ui| {
            let ts = [tx("Testo semplice", "Plain Text"), tx("Grassetto", "Bold"), tx("Titolo", "Title")];
            egui::ComboBox::from_id_salt("sc_ts").width(100.0).selected_text(ts[ss.ins_text_style as usize % 3]).show_ui(ui, |ui| {
                for (k, l) in ts.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut ss.ins_text_style, k as u8, *l);
                }
            });
        });
        // Seconda «Testo» = testo del brano (Lyric).
        prow(ui, tx("Testo", "Lyric"), |ui| {
            crate::theme::check_box(ui, &mut ss.ins_lyric, "");
        });
        ui.add_space(1.0);
    }
    if sec_header(ui, "partbox", tx("Riquadro parti:", "Part Box:"), tx("Personalizzato", "Custom")) {
        part_palette(app, ui);
    }
}

/// Gruppi della tavolozza del Riquadro parti (riga 1: «Tutto» 103 pt + 4 pulsanti da 35; righe 2
/// e 3: 7 pulsanti). Manuale (Part box): alterazioni, metri, pause, abbellimenti, teste delle
/// note e chiavi si trascinano sul rigo (o si scelgono e si fa clic col pulsante).
pub(crate) const PALETTE: [(&str, &str, Option<&[engine::ScoreSymbol]>); 17] = {
    use engine::ScoreSymbol as S;
    [
        ("note", "", Some(&[S::Note])),
        ("ped", "", Some(&[S::PedalDown, S::PedalUp])),
        ("ott", "", Some(&[S::Ottava8va, S::Ottava8vb])),
        ("dyn", "", Some(&[S::Crescendo, S::Decrescendo])),
        ("art", "", Some(&[S::Accent, S::Staccato, S::Tenuto])),
        ("orn", "", Some(&[S::Trill, S::Mordent, S::Turn])),
        ("slur", "", Some(&[S::Slur])),
        ("acc", "", Some(&S::ACCIDENTALS)),
        ("time", "", Some(&S::TIMES)),
        ("rep", "", Some(&[S::RepeatStart, S::RepeatEnd])),
        ("ferm", "", Some(&[S::Fermata, S::Breath])),
        ("rest", "", Some(&S::RESTS)),
        ("text", "", Some(&[S::Text])),
        ("segno", "", Some(&[S::Segno, S::Coda])),
        ("grace", "", Some(&S::GRACES)),
        ("head", "", Some(&S::HEADS)),
        ("clef", "", Some(&S::CLEFS)),
    ]
};

fn part_palette(app: &mut SonoraApp, ui: &mut Ui) {
    let key = egui::Id::unique("sc_palette_group");
    let mut group: usize = ui.data_mut(|d| d.get_persisted(key)).unwrap_or(1);
    let w = ui.available_width();
    let (pr, _) = ui.allocate_exact_size(vec2(w, 75.0), egui::Sense::hover());
    let mut slots: Vec<(Rect, Option<usize>)> = vec![(Rect::from_min_size(pr.min, vec2(103.0, 25.0)), None)];
    let w1 = (w - 101.0) / 4.0;
    for k in 0..4 {
        slots.push((Rect::from_min_size(pos2(pr.left() + 101.0 + w1 * k as f32, pr.top()), vec2(w1, 25.0)), Some(k)));
    }
    let cw = w / 7.0;
    for row in 0..2 {
        for k in 0..7 {
            slots.push((Rect::from_min_size(pos2(pr.left() + cw * k as f32, pr.top() + 25.0 * (row + 1) as f32), vec2(cw, 25.0)), Some(4 + row * 7 + k)));
        }
    }
    let p = ui.painter().clone();
    p.rect_filled(pr, 0.0, Color32::from_rgb(0x4a, 0x4a, 0x4a));
    for (r, g) in &slots {
        let gi = g.map(|g| g + 1).unwrap_or(0);
        let entry = g.and_then(|g| PALETTE.get(g));
        if g.is_some() && entry.is_none() {
            p.rect_stroke(*r, 0.0, Stroke::new(1.0, Color32::from_rgb(0x3c, 0x3c, 0x3c)), egui::StrokeKind::Inside);
            continue;
        }
        let en = g.is_none() || entry.is_some_and(|e| e.2.is_some());
        let on = gi == group;
        if on {
            p.rect_filled(r.shrink(1.0), 3.0, Color32::from_rgb(0x27, 0x6e, 0xb8));
        }
        p.rect_stroke(*r, 0.0, Stroke::new(1.0, Color32::from_rgb(0x3c, 0x3c, 0x3c)), egui::StrokeKind::Inside);
        let col = if !en { Color32::from_gray(0x70) } else { Color32::WHITE };
        let label = match entry {
            None => tx("Tutto", "All").to_string(),
            Some(e) => e.1.to_string(),
        };
        if entry.is_some_and(|e| e.0 == "note") {
            // Croma disegnata (testa, gambo e cediglia).
            let c = r.center() + vec2(-3.0, 5.0);
            p.add(egui::Shape::ellipse_filled(c, vec2(3.6, 2.6), col));
            p.line_segment([c + vec2(3.2, 0.0), c + vec2(3.2, -12.0)], Stroke::new(1.2, col));
            p.line_segment([c + vec2(3.2, -12.0), c + vec2(7.0, -7.0)], Stroke::new(1.2, col));
        } else if let Some(sym) = entry.and_then(|e| e.2).and_then(|v| v.first()) {
            // Icona disegnata del primo simbolo del gruppo (niente glifi dei font).
            let ink = [col.r(), col.g(), col.b(), 255];
            let mut cv = EguiCanvas { p: &p, off: vec2(0.0, 0.0) };
            notation::draw_symbol_icon(&mut cv, *sym, (r.center().x, r.center().y), ink);
        } else {
            p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(if gi == 0 { 13.0 } else { 12.0 }), col);
        }
        let resp = ui.interact(*r, egui::Id::unique(("sc_pal", gi)), if en { egui::Sense::click() } else { egui::Sense::hover() });
        if resp.clicked() {
            group = gi;
            ui.data_mut(|d| d.insert_persisted(key, group));
        }
    }
    // Contenuto del gruppo (AX: gruppo NOTES alto 168, pulsanti 16×50 a x 24+17k, righe a +10,
    // +61, +112: valori, terzine, puntati).
    let groups: Vec<usize> = if group == 0 { (0..PALETTE.len()).filter(|g| PALETTE[*g].2.is_some()).collect() } else { vec![group - 1] };
    for g in groups {
        let syms = PALETTE[g].2.unwrap_or(&[]);
        if syms == [engine::ScoreSymbol::Note] {
            note_values(app, ui);
            continue;
        }
        // Simboli del gruppo su più righe (pulsanti 36×32 a passo 40).
        let cols = (((w - 24.0) / 40.0).floor() as usize).max(1);
        let rows = syms.len().div_ceil(cols);
        let (gr, _) = ui.allocate_exact_size(vec2(w, 12.0 + 36.0 * rows as f32), egui::Sense::hover());
        for (k, sym) in syms.iter().enumerate() {
            let r = Rect::from_min_size(pos2(gr.left() + 24.0 + 40.0 * (k % cols) as f32, gr.top() + 6.0 + 36.0 * (k / cols) as f32), vec2(36.0, 32.0));
            let on = app.score_tool == Some(*sym);
            if on {
                ui.painter().rect_filled(r, 3.0, Color32::from_rgb(0x27, 0x6e, 0xb8));
            }
            let mut cv = EguiCanvas { p: ui.painter(), off: vec2(0.0, 0.0) };
            notation::draw_symbol_icon(&mut cv, *sym, (r.center().x, r.center().y), if on { [255, 255, 255, 255] } else { [235, 235, 235, 255] });
            let resp = ui.interact(r, egui::Id::unique(("sc_sym", g, k)), egui::Sense::click_and_drag()).on_hover_text(sym.label());
            if resp.clicked() {
                app.score_tool = if on { None } else { Some(*sym) };
            }
            palette_drag(app, ui, &resp, *sym);
        }
    }
}

/// Trascinamento di un simbolo dalla tavolozza (manuale: «Drag it to the score at the point where
/// you want to add it»): il simbolo segue il puntatore e al rilascio lo inserisce la partitura
/// sotto il punto (`handle_input`).
fn palette_drag(app: &mut SonoraApp, ui: &Ui, resp: &egui::Response, sym: ScoreSymbol) {
    if resp.drag_started() {
        app.score_drag_sym = Some(sym);
    }
    if app.score_drag_sym != Some(sym) {
        return;
    }
    if resp.dragged() {
        if let Some(p) = ui.ctx().pointer_latest_pos() {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("sc_drag_sym")));
            painter.circle_filled(p, 15.0, Color32::from_rgba_unmultiplied(0xeb, 0xeb, 0xde, 200));
            let mut cv = EguiCanvas { p: &painter, off: vec2(0.0, 0.0) };
            notation::draw_symbol_icon(&mut cv, sym, (p.x, p.y), notation::INK);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
    }
    if resp.drag_stopped() {
        app.score_drag_sym = None;
        if let Some(p) = ui.ctx().pointer_latest_pos() {
            app.score_drop = Some((sym, p, ui.ctx().cumulative_frame_nr()));
        }
    }
}

/// Valori di nota del Riquadro parti (tre righe: 1/1…1/128, terzine, puntati).
fn note_values(app: &mut SonoraApp, ui: &mut Ui) {
    let (gr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 168.0), egui::Sense::hover());
    let rows: [Vec<(u64, u8)>; 3] = [
        (0..8).map(|k| (PPQ * 4 >> k, 0)).collect(),
        (1..7).map(|k| (PPQ * 8 / 3 >> k, 1)).collect(),
        (0..7).map(|k| (PPQ * 6 >> k, 2)).collect(),
    ];
    for (ri, row) in rows.iter().enumerate() {
        for (k, &(ticks, kind)) in row.iter().enumerate() {
            let r = Rect::from_min_size(pos2(gr.left() + 24.0 + 17.0 * k as f32, gr.top() + 10.0 + 51.0 * ri as f32), vec2(16.0, 50.0));
            let on = app.score_tool == Some(engine::ScoreSymbol::Note) && app.pr_default_len == Some(ticks);
            if on {
                ui.painter().rect_filled(r, 2.0, Color32::from_rgb(0x27, 0x6e, 0xb8));
            }
            let base = if kind == 1 { ticks * 3 / 2 } else if kind == 2 { ticks * 2 / 3 } else { ticks };
            let mut cv = EguiCanvas { p: ui.painter(), off: vec2(0.0, 0.0) };
            notation::draw_value_icon(&mut cv, base, kind, (r.center().x - 2.0, r.bottom() - 10.0), [240, 240, 240, 255]);
            let resp = ui.interact(r, egui::Id::unique(("sc_val", ri, k)), egui::Sense::click_and_drag());
            if resp.clicked() || resp.drag_started() {
                app.pr_default_len = Some(ticks);
                app.score_tool = Some(engine::ScoreSymbol::Note);
            }
            palette_drag(app, ui, &resp, engine::ScoreSymbol::Note);
        }
    }
}

/// Barra dei menu locali della Partitura (AX, x dal bordo sinistro dell'editor: Livello su +9,
/// Layout/Modifica/Funzioni/Vista +50 (78/88/87/67), vista lineare/a più righe/pagine +377
/// (33/32/32, accesa viola #9b4ec2), Automazione +481, Ingresso/Uscita MIDI +523/+556,
/// Segui +595, Link +637, strumenti +680/+724; da destra Zoom verticale automatico −131 e
/// cursore −65).
pub fn toolbar_pub(app: &mut SonoraApp, ui: &mut Ui, bar: Rect) {
    use crate::app::Tool;
    use crate::editorparity::chrome as ch;
    use eframe::egui::{CornerRadius, Id, Sense};
    ui.painter().rect_filled(bar, 0.0, ch::BAR);
    let (l, r, y) = (bar.left(), bar.right(), bar.top() + 8.0);
    let at = |x: f32, w: f32| Rect::from_min_size(pos2(x, y), vec2(w, 23.0));
    // Livello su: disattivato (nessuna cartella o regione da cui risalire).
    let _ = ch::toggle(ui, at(l + 9.0, 35.0), false, ch::SEG_ON, false, "sc_up", tx("Livello su", "Up One Level"), |p, c, col| crate::widgets::paint_glyph(p, c, crate::widgets::Glyph::GlobalTracksUp, col));
    let before_sel = app.selected_notes.clone();
    let menus = [(at(l + 50.0, 78.0), tx("Layout", "Layout")), (at(l + 128.0, 88.0), tx("Modifica", "Edit")), (at(l + 216.0, 87.0), tx("Funzioni", "Functions")), (at(l + 303.0, 67.0), tx("Vista", "View"))];
    ch::menus(app, ui, &menus, &mut |app, k, m| match k {
        0 => crate::scoremenus::layout_mb(app, m),
        1 => crate::scoremenus::edit_mb(app, m),
        2 => crate::scoremenus::functions_mb(app, m),
        _ => crate::scoremenus::view_mb(app, m),
    });
    // I comandi del piano roll lavorano su `selected_notes`: la selezione della partitura segue.
    if app.selected_notes != before_sel {
        if let Some((t, rg)) = app.selected_region {
            app.score_sel = app.selected_notes.iter().map(|&i| NoteRef { track: t, region: rg, index: i }).collect();
        }
    }
    // Vista lineare / a più righe / pagine (gruppo di scelta, acceso viola).
    let vr = [at(l + 377.0, 33.0), at(l + 410.0, 32.0), at(l + 442.0, 32.0)];
    let modes = [ScoreViewMode::Linear, ScoreViewMode::Wrapped, ScoreViewMode::Page];
    let cur = match app.score_view {
        ScoreViewMode::Linear => 0,
        ScoreViewMode::Page => 2,
        _ => 1,
    };
    {
        let all = vr[0].union(vr[2]);
        let p = ui.painter();
        p.rect_filled(all, CornerRadius::same(5), Color32::from_rgb(0x58, 0x58, 0x58));
        let cr = match cur {
            0 => CornerRadius { nw: 5, sw: 5, ne: 0, se: 0 },
            2 => CornerRadius { nw: 0, sw: 0, ne: 5, se: 5 },
            _ => CornerRadius::ZERO,
        };
        p.rect_filled(vr[cur], cr, Color32::from_rgb(0x9b, 0x4e, 0xc2));
    }
    for k in 0..3 {
        ch::ic_view(ui.painter(), vr[k].center(), if k == cur { Color32::WHITE } else { Color32::from_gray(0xae) }, k as u8);
        let tip = [tx("Vista lineare", "Linear View"), tx("Vista a più righe", "Wrapped View"), tx("Vista pagine (Ctrl+Alt+P)", "Page View (Control-P)")][k];
        if ui.interact(vr[k], Id::unique(("sc_view", k)), Sense::click()).on_hover_text(tip).clicked() {
            app.score_view = modes[k];
        }
    }
    if ch::toggle(ui, at(l + 481.0, 37.0), app.score_show_auto, ch::SEG_ON, true, "sc_auto", tx("Mostra/nascondi automazione (A)", "Show/Hide Automation (A)"), ch::ic_auto) {
        app.score_show_auto = !app.score_show_auto;
    }
    let io = [at(l + 523.0, 33.0), at(l + 556.0, 32.0)];
    ch::pair(ui, io, [app.step_input, app.ed.midi_out], [ch::SEG_ON, ch::OUT_ON]);
    ch::ic_midi(ui.painter(), io[0].center(), Color32::WHITE, false);
    ch::ic_midi(ui.painter(), io[1].center(), Color32::WHITE, true);
    if ui.interact(io[0], Id::unique("sc_midi_in"), Sense::click()).on_hover_text(tx("Ingresso MIDI (Alt+I)", "MIDI In (Option-I)")).clicked() {
        app.step_input = !app.step_input;
    }
    if ui.interact(io[1], Id::unique("sc_midi_out"), Sense::click()).on_hover_text(tx("Uscita MIDI (Alt+O)", "MIDI Out (Option-O)")).clicked() {
        app.ed.midi_out = !app.ed.midi_out;
    }
    if ch::toggle(ui, at(l + 595.0, 37.0), app.ed.sc_follow, ch::SEG_ON, true, "sc_follow", tx("Segui testina di riproduzione", "Catch Playhead"), ch::ic_follow) {
        app.ed.sc_follow = !app.ed.sc_follow;
    }
    if ch::toggle(ui, at(l + 637.0, 37.0), app.ed.sc_link != 0, ch::LINK_ON, true, "sc_link", tx("Link", "Link"), ch::ic_link) {
        app.ed.sc_link = if app.ed.sc_link == 0 { 2 } else { 0 };
    }
    let mut lt = app.pr_tool;
    let mut ct = Tool::from_id(&app.editing.cmd_tool_piano).unwrap_or(Tool::Pencil);
    if ch::tools(ui, [at(l + 680.0, 44.0), at(l + 724.0, 43.0)], &mut lt, &mut ct) {
        app.editing.cmd_tool_piano = ct.id().to_string();
        crate::settings::set_editing(&app.editing);
    }
    app.pr_tool = lt;
    let left_end = l + 767.0;
    if r - 131.0 >= left_end + 12.0 && ch::toggle(ui, at(r - 131.0, 37.0), app.ed.sc_auto_zoom_v, ch::SEG_ON, true, "sc_azv", tx("Zoom verticale automatico", "Vertical Auto Zoom"), ch::ic_autozoom_v) {
        app.ed.sc_auto_zoom_v = !app.ed.sc_auto_zoom_v;
    }
    if r - 84.0 >= left_end + 12.0 {
        let zbox = Rect::from_min_max(pos2(r - 84.0, y), pos2(r - 10.0, y + 23.0));
        ui.painter().rect_filled(zbox, CornerRadius::same(5), Color32::from_rgb(0x3c, 0x3c, 0x3c));
        crate::widgets::paint_glyph(ui.painter(), pos2(r - 75.0, y + 10.5), crate::widgets::Glyph::ArrowsV, Color32::from_gray(0xb0));
        let vz = Rect::from_min_size(pos2(r - 65.0, bar.top() + 6.0), vec2(49.0, 25.0));
        // Zoom verticale: AX 0,4545 = spazio fra le linee di 11 pt (zoom 11/7).
        let mut f = ((app.score_zoom - 0.6) / (2.737 - 0.6)).clamp(0.0, 1.0);
        if crate::timeline::zoom_slider(ui, vz, &mut f, "sc_vz").on_hover_text(tx("Zoom verticale", "Vertical Zoom")).changed() {
            app.score_zoom = 0.6 + f * (2.737 - 0.6);
        }
    }
}

fn draw_playhead(app: &SonoraApp, p: &egui::Painter, lay: &notation::Layout, rect: Rect) {
    let pos = app.position().max(0.0) as u64;
    if let Some(b) = lay.bars.iter().find(|b| pos >= b.start && pos < b.start + b.len) {
        let x = b.x_of(pos);
        p.line_segment([rect.min + vec2(x, b.y0), rect.min + vec2(x, b.y1)], Stroke::new(1.2, Color32::from_rgb(200, 60, 60)));
    }
}

fn region_for_tick(app: &SonoraApp, track: u64, tick: u64) -> Option<u64> {
    let t = app.project.track(track)?;
    t.regions.iter().filter(|r| r.audio.is_none() && r.pattern.is_none()).find(|r| tick >= r.start && tick < r.end()).map(|r| r.id)
}

fn note_of(app: &SonoraApp, r: NoteRef) -> Option<engine::Note> {
    app.project.region_by_id(r.region)?.notes.get(r.index).copied()
}

fn handle_input(app: &mut SonoraApp, ui: &Ui, lay: &notation::Layout, rect: Rect, resp: &egui::Response) {
    let to_local = |p: Pos2| ((p.x - rect.left()), (p.y - rect.top()));
    let shift = ui.input(|i| i.modifiers.shift);

    // Simbolo rilasciato qui dalla tavolozza del Riquadro parti.
    if let Some((sym, pos, fr)) = app.score_drop {
        if ui.ctx().cumulative_frame_nr() > fr + 1 {
            app.score_drop = None;
        } else if rect.contains(pos) && ui.clip_rect().contains(pos) {
            app.score_drop = None;
            let (x, y) = to_local(pos);
            if sym == ScoreSymbol::Note {
                insert_note(app, lay, x, y);
            } else {
                insert_symbol(app, lay, x, y, sym);
            }
            return;
        }
    }

    // Simboli: clic per selezionare (Maiusc aggiunge), trascinamento verticale per spostarli.
    let mark_at = |p: Pos2| -> Option<usize> {
        let (x, y) = to_local(p);
        lay.marks.iter().find(|(b, _)| x >= b.0 && x <= b.2 && y >= b.1 && y <= b.3).map(|m| m.1)
    };
    let sp = lay.staves.first().map(|s| s.sp).unwrap_or(8.0);
    if resp.drag_started() {
        if let Some(k) = ui.input(|i| i.pointer.press_origin()).and_then(mark_at) {
            if !app.score_mark_sel.contains(&k) {
                app.score_mark_sel = vec![k];
            }
            let orig = app.score_mark_sel.iter().filter_map(|&j| app.project.score_marks.get(j).map(|m| (j, m.dy))).collect();
            app.score_mark_drag = Some((orig, ui.input(|i| i.pointer.press_origin()).map(|p| p.y).unwrap_or(0.0)));
        }
    }
    if let Some((orig, y0)) = app.score_mark_drag.clone() {
        if resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                let d = ((y0 - p.y) / sp * 2.0).round() / 2.0;
                for (j, dy) in orig {
                    if let Some(m) = app.project.score_marks.get_mut(j) {
                        m.dy = dy + d;
                    }
                }
            }
        }
        if resp.drag_stopped() {
            app.score_mark_drag = None;
        }
        return;
    }
    // Doppio clic sulla pausa di più misure: finestra Lunghezza automatica / misure / tipo.
    if resp.double_clicked() {
        if let Some(k) = resp.interact_pointer_pos().and_then(mark_at) {
            if app.project.score_marks.get(k).is_some_and(|m| m.symbol == ScoreSymbol::RestMulti) {
                app.score_multirest_dlg = Some(k);
                return;
            }
        }
    }
    if resp.clicked() {
        if let Some(k) = resp.interact_pointer_pos().and_then(mark_at) {
            if shift {
                if let Some(i) = app.score_mark_sel.iter().position(|x| *x == k) {
                    app.score_mark_sel.remove(i);
                } else {
                    app.score_mark_sel.push(k);
                }
            } else {
                app.score_mark_sel = vec![k];
            }
            return;
        }
        if !shift {
            app.score_mark_sel.clear();
        }
    }
    if !app.score_mark_sel.is_empty() && resp.hovered() && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
        let mut v = std::mem::take(&mut app.score_mark_sel);
        v.sort_unstable();
        for k in v.into_iter().rev() {
            if k < app.project.score_marks.len() {
                app.project.score_marks.remove(k);
            }
        }
        return;
    }

    // Trascinamento di una nota: in verticale per gradi della tonalità, in orizzontale sulla griglia.
    if resp.drag_started() {
        if let Some(p) = resp.interact_pointer_pos() {
            let (x, y) = to_local(p);
            if let Some(r) = lay.head_at(x, y) {
                if let Some(n) = note_of(app, r) {
                    let start = app.project.region_by_id(r.region).map(|g| g.start + n.start).unwrap_or(0);
                    app.score_drag = Some((r, n.pitch, start, p));
                    if !app.score_sel.contains(&r) {
                        app.score_sel = vec![r];
                    }
                }
            }
        }
    }
    if let (Some((r, pitch0, start0, p0)), Some(p)) = (app.score_drag, resp.interact_pointer_pos()) {
        if resp.dragged() {
            let (x, y) = to_local(p0);
            let staff = lay.staff_at(x, y).cloned();
            if let Some(sb) = staff {
                let dsteps = ((p0.y - p.y) / (sb.sp / 2.0)).round() as i32;
                let new_pitch = if sb.clef == Clef::Perc {
                    let s = notation::drum_spell(pitch0).step + dsteps;
                    notation::drum_pitch_for_step(s)
                } else {
                    let f = lay.fifths_at(start0);
                    let s = notation::spell(pitch0, f).step + dsteps;
                    // Inserimento diatonico: si segue la scala della tonalità; altrimenti a semitoni.
                    if dsteps == 0 {
                        pitch0
                    } else if app.score_diatonic {
                        notation::step_to_pitch(s, f)
                    } else {
                        (pitch0 as i32 + dsteps).clamp(0, 127) as u8
                    }
                };
                let bar_w = lay.bars.first().map(|b| (b.x1 - b.x0) / b.len.max(1) as f32).unwrap_or(0.05);
                let dt = ((p.x - p0.x) / bar_w.max(1e-4) / notation::Q as f32).round() as i64 * notation::Q as i64;
                let new_abs = (start0 as i64 + dt).max(0) as u64;
                if let Some(g) = app.project.region_mut(r.region) {
                    let rel = new_abs.saturating_sub(g.start).min(g.length.saturating_sub(1));
                    if let Some(n) = g.notes.get_mut(r.index) {
                        n.pitch = new_pitch;
                        n.start = rel;
                    }
                }
            }
        }
    }
    if resp.drag_stopped() {
        if let Some((r, ..)) = app.score_drag.take() {
            // Riordina le note della regione mantenendo la selezione sulla nota spostata.
            if let Some(g) = app.project.region_mut(r.region) {
                if let Some(moved) = g.notes.get(r.index).copied() {
                    g.notes.sort_by_key(|n| (n.start, n.pitch));
                    if let Some(i) = g.notes.iter().position(|n| *n == moved) {
                        app.score_sel = vec![NoteRef { index: i, ..r }];
                    }
                }
            }
        }
    }

    // Clic: selezione o simbolo della Part Box.
    if resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let (x, y) = to_local(p);
            match app.score_tool {
                Some(sym) if sym != ScoreSymbol::Note => insert_symbol(app, lay, x, y, sym),
                Some(ScoreSymbol::Note) => insert_note(app, lay, x, y),
                _ => match lay.head_at(x, y) {
                    Some(r) => {
                        if shift {
                            if let Some(k) = app.score_sel.iter().position(|s| *s == r) {
                                app.score_sel.remove(k);
                            } else {
                                app.score_sel.push(r);
                            }
                        } else {
                            app.score_sel = vec![r];
                        }
                        app.select_region(r.track, r.region);
                        app.selected_notes = app.score_sel.iter().filter(|s| s.region == r.region).map(|s| s.index).collect();
                        if let Some(n) = note_of(app, r) {
                            audition(app, r.track, n.pitch, n.velocity);
                        }
                    }
                    None if !shift => app.score_sel.clear(),
                    None => {}
                },
            }
        }
    }
    if resp.double_clicked() && app.score_tool.is_none() {
        if let Some(p) = resp.interact_pointer_pos() {
            let (x, y) = to_local(p);
            // Doppio clic sulla pausa di più misure: finestra Lunghezza automatica / misure / tipo.
            if let Some(k) = lay.marks.iter().find(|(b, _)| x >= b.0 && x <= b.2 && y >= b.1 && y <= b.3).map(|m| m.1) {
                if app.project.score_marks.get(k).is_some_and(|m| m.symbol == ScoreSymbol::RestMulti) {
                    app.score_multirest_dlg = Some(k);
                    return;
                }
            }
            if lay.head_at(x, y).is_none() {
                insert_note(app, lay, x, y);
            } else {
                // Impostazioni ▸ Partitura ▸ Il doppio clic apre: Lista eventi o Piano roll.
                match app.prefs.score_dblclick {
                    1 => {
                        let ctx = ui.ctx().clone();
                        app.run_action(&ctx, crate::keys::Action::OpenEventList);
                    }
                    2 | 3 => app.bottom = Some(crate::app::BottomTab::PianoRoll),
                    _ => {}
                }
            }
        }
    }

    // Canc / Backspace: elimina le note selezionate.
    if resp.hovered() && !app.score_sel.is_empty() && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
        delete_selected(app);
    }

    resp.context_menu(|ui| {
        if ui.add_enabled(!app.score_sel.is_empty(), crate::theme::btnw(ui, tx("Elimina note selezionate", "Delete Selected Notes"))).clicked() {
            delete_selected(app);
            ui.close();
        }
        ui.separator();
        if let Some(pp) = ui.ctx().pointer_latest_pos() {
            let (x, y) = to_local(pp);
            let tick = lay.tick_at(x, y);
            if ui.add_enabled(tick.is_some(), crate::theme::btnw(ui, tx("Aggiungi testo…", "Add Text…"))).clicked() {
                if let Some(tick) = tick {
                    app.project.score_texts.push(ScoreText { tick, pitch: 72, text: String::new(), is_lyric: false });
                    app.score_editing_text = Some(app.project.score_texts.len() - 1);
                }
                ui.close();
            }
            if ui.add_enabled(tick.is_some(), crate::theme::btnw(ui, tx("Aggiungi testo del brano…", "Add Lyric…"))).clicked() {
                if let Some(tick) = tick {
                    app.project.score_texts.push(ScoreText { tick, pitch: 0, text: String::new(), is_lyric: true });
                    app.score_editing_text = Some(app.project.score_texts.len() - 1);
                }
                ui.close();
            }
            // Simboli e testi vicini al clic.
            let near: Vec<usize> = app.project.score_marks.iter().enumerate().filter(|(_, m)| tick.is_some_and(|t| m.tick.abs_diff(t) <= PPQ / 2)).map(|(k, _)| k).collect();
            if !near.is_empty() && crate::theme::btn(ui, tx("Elimina simboli in questo punto", "Delete Symbols Here")).clicked() {
                for k in near.into_iter().rev() {
                    app.project.score_marks.remove(k);
                }
                ui.close();
            }
            let texts: Vec<usize> = app.project.score_texts.iter().enumerate().filter(|(_, s)| tick.is_some_and(|t| s.tick.abs_diff(t) <= PPQ / 2)).map(|(k, _)| k).collect();
            for k in texts {
                let label = engine::tf!("Modifica «{}»", "Edit “{}”", app.project.score_texts[k].text);
                if crate::theme::btn(ui, label).clicked() {
                    app.score_editing_text = Some(k);
                    ui.close();
                }
            }
        }
    });
}

fn insert_note(app: &mut SonoraApp, lay: &notation::Layout, x: f32, y: f32) {
    let (Some(sb), Some(tick)) = (lay.staff_at(x, y).cloned(), lay.tick_at(x, y)) else { return };
    let clef = notation::clef_at(sb.clef, &sb.clefs, tick);
    let step = clef.bottom_step() + ((sb.bottom - y) / (sb.sp / 2.0)).round() as i32;
    let pitch = if clef == Clef::Perc { notation::drum_pitch_for_step(step) } else { notation::step_to_pitch(step, lay.fifths_at(tick)) };
    let length = app.pr_default_len.unwrap_or(PPQ);
    let rid = match region_for_tick(app, sb.track, tick) {
        Some(r) => r,
        None => {
            // Nessuna regione in quel punto: se ne crea una di una battuta, come in Logic.
            let start = app.project.bar_at(tick).start;
            let len = app.project.bar_at(tick).len;
            app.create_region(sb.track, start, len);
            match app.selected_region {
                Some((_, r)) => r,
                None => return,
            }
        }
    };
    // Evento: Inserisci valori di default (inspector della partitura): velocity e canale MIDI.
    let ss = &app.project.score_settings;
    let velocity = if ss.ins_velocity > 0 { ss.ins_velocity } else { app.pr_velocity };
    let channel = ss.ins_channel.clamp(0, 16);
    let art = app.pr_art;
    if let Some(g) = app.project.region_mut(rid) {
        let rel = tick.saturating_sub(g.start);
        let n = engine::Note { pitch, start: rel, length: length.min(g.length.saturating_sub(rel)).max(1), velocity, art, muted: false, orig: None, locked: false, sattr: 0, channel };
        g.notes.push(n);
        g.notes.sort_by_key(|n| (n.start, n.pitch));
        if let Some(i) = g.notes.iter().position(|x| *x == n) {
            app.score_sel = vec![NoteRef { track: sb.track, region: rid, index: i }];
        }
    }
    audition(app, sb.track, pitch, velocity);
}

/// Inserisce un simbolo del Riquadro parti nel punto (x, y) della partitura (clic con il simbolo
/// scelto o rilascio di un trascinamento dalla tavolozza). Manuale, capitolo Part box:
/// - alterazioni e teste: sulla nota sotto il punto (o su tutte le selezionate se è fra queste);
///   l'alterazione cambia l'altezza MIDI della nota;
/// - metri: cambio di metro globale all'inizio della misura (A/B apre la finestra Metro);
/// - abbellimenti: nota indipendente breve che suona subito prima del punto;
/// - chiavi: cambio di chiave sul rigo da quel punto;
/// - pause: pausa del valore scelto (la pausa multipla conta le misure vuote seguenti).
pub fn insert_symbol(app: &mut SonoraApp, lay: &notation::Layout, x: f32, y: f32, sym: ScoreSymbol) {
    let head = lay.head_at(x, y);
    let targets: Vec<NoteRef> = match head {
        Some(r) if app.score_sel.contains(&r) => app.score_sel.clone(),
        Some(r) => vec![r],
        None => Vec::new(),
    };
    if let Some(a) = sym.accidental() {
        for r in &targets {
            apply_accidental(app, lay, *r, a);
        }
        if let Some(n) = targets.first().and_then(|r| note_of(app, *r).map(|n| (r.track, n))) {
            audition(app, n.0, n.1.pitch, n.1.velocity);
        }
        return;
    }
    if let Some(h) = sym.head() {
        for r in &targets {
            if let Some(n) = app.project.region_mut(r.region).and_then(|g| g.notes.get_mut(r.index)) {
                n.sattr = engine::sattr::set(n.sattr, engine::sattr::HEAD, h);
            }
        }
        return;
    }
    let (Some(sb), Some(tick)) = (lay.staff_at(x, y).cloned(), lay.tick_at(x, y)) else { return };
    if sym == ScoreSymbol::Text {
        let pitch = (60 + ((sb.bottom - y) / (sb.sp / 2.0)) as i32).clamp(0, 127) as u8;
        app.project.score_texts.push(ScoreText { tick, pitch, text: String::new(), is_lyric: false });
        app.score_editing_text = Some(app.project.score_texts.len() - 1);
        return;
    }
    if let Some((b, u, sy)) = sym.time_sig() {
        let bar = app.project.bar_at(tick);
        if b == 0 {
            app.sig_dialog = Some(crate::timeline::SigDialog { key: false, index: None, tick: bar.start, beats: bar.beats, unit: bar.unit, root: 0, minor: false });
        } else {
            set_signature(&mut app.project, bar.start, b, u, sy);
        }
        return;
    }
    if let Some(kind) = sym.grace() {
        let clef = notation::clef_at(sb.clef, &sb.clefs, tick);
        let step = clef.bottom_step() + ((sb.bottom - y) / (sb.sp / 2.0)).round() as i32;
        let pitch = if clef == Clef::Perc { notation::drum_pitch_for_step(step) } else { notation::step_to_pitch(step, lay.fifths_at(tick)) };
        insert_grace(app, sb.track, tick, pitch, kind);
        return;
    }
    let staff = sb.staff as u8;
    if sym.clef().is_some() || sym.rest_len().is_some() {
        // Chiavi e pause sul rigo del punto; le pause si allineano al loro valore.
        let tick = match sym.rest_len() {
            Some(l) if l > 0 => {
                let bar = app.project.bar_at(tick);
                bar.start + (tick - bar.start) / l.min(PPQ) * l.min(PPQ)
            }
            Some(_) => app.project.bar_at(tick).start,
            None => {
                // Cambio di chiave senza note fra l'inizio della misura e il punto: all'inizio
                // della misura (nello spazio dopo la stanghetta, prima del metro).
                let bar = app.project.bar_at(tick);
                let busy = app.project.track(sb.track).is_some_and(|t| t.regions.iter().any(|r| r.notes.iter().any(|n| (bar.start..=tick).contains(&(r.start + n.start)))));
                if busy { tick } else { bar.start }
            }
        };
        app.project.score_marks.retain(|m| !(m.track == sb.track && m.staff == staff && m.tick == tick && m.symbol.clef().is_some() && sym.clef().is_some()));
        app.project.score_marks.push(engine::model::ScoreMark { track: sb.track, tick, symbol: sym, length: 0, dy: 0.0, staff, var: 0 });
        return;
    }
    let length = if matches!(sym, ScoreSymbol::Slur | ScoreSymbol::Crescendo | ScoreSymbol::Decrescendo | ScoreSymbol::Ottava8va | ScoreSymbol::Ottava8vb) { PPQ * 2 } else { 0 };
    app.project.score_marks.push(engine::model::ScoreMark { track: sb.track, tick, symbol: sym, length, dy: 0.0, staff: 0, var: 0 });
}

/// Alterazione del Riquadro parti su una nota: la nota resta sul suo grado scritto e prende
/// l'alterazione (♯ +1, ♭ −1, ♮ 0, 𝄪 +2, 𝄫 −2), cambiando l'altezza MIDI; la grafia la mostra.
pub fn apply_accidental(app: &mut SonoraApp, lay: &notation::Layout, r: NoteRef, a: i8) {
    let Some(g) = app.project.region_by_id(r.region) else { return };
    let Some(n) = g.notes.get(r.index).copied() else { return };
    let tr = g.transpose as i32;
    let shown = (n.pitch as i32 + tr).clamp(0, 127) as u8;
    let f = match n.sattr & 3 {
        1 => 7,
        2 => -7,
        _ => lay.fifths_at(g.start + n.start),
    };
    let (new_shown, attr) = notation::apply_alter(shown, n.sattr, f, a);
    if let Some(m) = app.project.region_mut(r.region).and_then(|g| g.notes.get_mut(r.index)) {
        m.pitch = (new_shown as i32 - tr).clamp(0, 127) as u8;
        m.sattr = attr;
    }
}

/// Cambio di metro globale all'inizio della battuta (anche il simbolo C / C tagliato).
pub fn set_signature(p: &mut engine::Project, bar_start: u64, beats: u32, unit: u32, sym: u8) {
    if bar_start == 0 {
        p.beats_per_bar = beats;
        p.beat_unit = unit;
        p.sig_sym0 = sym;
    } else {
        p.signature_changes.retain(|c| c.tick != bar_start);
        p.signature_changes.push(engine::SignatureChange { tick: bar_start, beats, unit, sym });
    }
    p.normalize_signatures();
}

/// Abbellimento: nota breve (1/64) indipendente che finisce sul punto e suona prima della nota.
pub fn insert_grace(app: &mut SonoraApp, track: u64, tick: u64, pitch: u8, kind: u32) {
    let len = PPQ / 16;
    let rid = match region_for_tick(app, track, tick).or_else(|| region_for_tick(app, track, tick.saturating_sub(1))) {
        Some(r) => r,
        None => {
            let bar = app.project.bar_at(tick);
            app.create_region(track, bar.start, bar.len);
            match app.selected_region {
                Some((_, r)) => r,
                None => return,
            }
        }
    };
    let velocity = app.pr_velocity;
    let channel = app.project.score_settings.ins_channel.clamp(0, 16);
    if let Some(g) = app.project.region_mut(rid) {
        let rel_end = tick.saturating_sub(g.start).max(len);
        let mut n = engine::Note::new(pitch, rel_end - len, len, velocity);
        n.channel = channel;
        n.sattr = engine::sattr::set(engine::sattr::set(0, engine::sattr::INDEP, 1), engine::sattr::GRACE, kind);
        g.notes.push(n);
        g.notes.sort_by_key(|n| (n.start, n.pitch));
        if let Some(i) = g.notes.iter().position(|x| *x == n) {
            app.score_sel = vec![NoteRef { track, region: rid, index: i }];
        }
    }
    audition(app, track, pitch, velocity);
}

/// Finestra della pausa di più misure (doppio clic): Lunghezza automatica, numero di misure e
/// tipo (moderna o «da chiesa»), come la finestra del manuale.
pub fn multirest_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(k) = app.score_multirest_dlg else { return };
    let Some(m) = app.project.score_marks.get(k).cloned() else {
        app.score_multirest_dlg = None;
        return;
    };
    let mut open = true;
    let mut close = false;
    let mut mk = m.clone();
    egui::Window::new(tx("Pausa di più misure", "Multiple Bar Rest")).id(egui::Id::unique("sc_multirest")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        let mut auto = mk.length == 0;
        if crate::theme::check_box(ui, &mut auto, tx("Lunghezza automatica", "Auto Length")).changed() {
            mk.length = if auto { 0 } else { 2 };
        }
        ui.horizontal(|ui| {
            ui.label(tx("Misure:", "Bars:"));
            let mut n = mk.length.max(1) as u32;
            if ui.add_enabled(!auto, egui::DragValue::new(&mut n).range(1..=999)).changed() {
                mk.length = n as u64;
            }
        });
        ui.horizontal(|ui| {
            ui.label(tx("Tipo:", "Type:"));
            if crate::theme::sel_label(ui, mk.var == 0, tx("Moderna", "Modern")).clicked() {
                mk.var = 0;
            }
            if crate::theme::sel_label(ui, mk.var == 1, tx("Da chiesa", "Church")).clicked() {
                mk.var = 1;
            }
        });
        if crate::theme::btn(ui, "OK").clicked() {
            close = true;
        }
    });
    if mk != m {
        app.project.score_marks[k] = mk;
    }
    if !open || close {
        app.score_multirest_dlg = None;
    }
}

/// Ascolto breve della nota toccata.
fn audition(app: &mut SonoraApp, track: u64, pitch: u8, velocity: u8) {
    app.note_on(track, pitch, velocity);
    app.pending_note_offs.push((std::time::Instant::now() + std::time::Duration::from_millis(300), track, pitch));
}

fn delete_selected(app: &mut SonoraApp) {
    let mut sel = std::mem::take(&mut app.score_sel);
    sel.sort_by(|a, b| b.index.cmp(&a.index));
    for r in sel {
        if let Some(g) = app.project.region_mut(r.region) {
            if r.index < g.notes.len() {
                g.notes.remove(r.index);
            }
        }
    }
    app.selected_notes.clear();
}

// ------------------------------------------------------------------ Part Box

pub fn part_box(app: &mut SonoraApp, ui: &mut Ui) {
    if !app.score_part_box {
        return;
    }
    egui::Panel::right("score_part_box").default_size(150.0).resizable(true).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(RichText::new(tx("Part Box", "Part Box")).strong());
            ui.separator();
            ui.label(RichText::new(tx("Note (valore da inserire)", "Notes (value to insert)")).size(10.0).color(theme::TEXT_DIM));
            for (label, ticks) in [
                (tx("Semibreve", "Whole"), PPQ * 4),
                (tx("Minima", "Half"), PPQ * 2),
                (tx("Semiminima", "Quarter"), PPQ),
                (tx("Croma", "Eighth"), PPQ / 2),
                (tx("Semicroma", "Sixteenth"), PPQ / 4),
                (tx("Biscroma", "32nd"), PPQ / 8),
                (tx("Minima di terzina", "Half Triplet"), PPQ * 4 / 3),
                (tx("Semiminima di terzina", "Quarter Triplet"), PPQ * 2 / 3),
                (tx("Croma di terzina", "Eighth Triplet"), PPQ / 3),
                (tx("Semicroma di terzina", "Sixteenth Triplet"), PPQ / 6),
            ] {
                if crate::theme::sel_label(ui, app.pr_default_len == Some(ticks) && app.score_tool == Some(ScoreSymbol::Note), label).clicked() {
                    app.pr_default_len = Some(ticks);
                    app.score_tool = Some(ScoreSymbol::Note);
                }
            }
            ui.separator();
            ui.label(RichText::new(tx("Simboli (clic sul rigo)", "Symbols (click on the staff)")).size(10.0).color(theme::TEXT_DIM));
            for sym in ScoreSymbol::ALL.into_iter().filter(|s| !matches!(s, ScoreSymbol::Note | ScoreSymbol::Rest)) {
                if crate::theme::sel_label(ui, app.score_tool == Some(sym), sym.label()).clicked() {
                    app.score_tool = if app.score_tool == Some(sym) { None } else { Some(sym) };
                }
            }
        });
    });
}

// ------------------------------------------------------------------ finestra di modifica testo

pub fn text_edit_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(idx) = app.score_editing_text else { return };
    if idx >= app.project.score_texts.len() {
        app.score_editing_text = None;
        return;
    }
    let mut open = true;
    let title = if app.project.score_texts[idx].is_lyric { tx("Testo del brano", "Lyric") } else { tx("Testo", "Text") };
    let mut delete = false;
    egui::Window::new(title).open(&mut open).default_width(280.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(tx("Testo", "Text"));
            let r = ui.text_edit_singleline(&mut app.project.score_texts[idx].text);
            r.request_focus();
        });
        ui.horizontal(|ui| {
            ui.label(tx("Posizione", "Position"));
            ui.label(app.project.format_position(app.project.score_texts[idx].tick));
        });
        crate::theme::check_box(ui, &mut app.project.score_texts[idx].is_lyric, tx("Testo del brano (sotto il rigo)", "Lyric (below the staff)"));
        if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
            delete = true;
        }
    });
    if delete {
        app.project.score_texts.remove(idx);
        app.score_editing_text = None;
        return;
    }
    if !open {
        // Un testo lasciato vuoto non resta nella partitura.
        if app.project.score_texts.get(idx).is_some_and(|t| t.text.trim().is_empty()) {
            app.project.score_texts.remove(idx);
        }
        app.score_editing_text = None;
    }
}

// ------------------------------------------------------------------ finestra staccata

pub fn score_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_score_editor {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Editor partitura", "Score Editor")).open(&mut open).default_size([800.0, 500.0]).resizable(true).show(ctx, |ui| {
        part_box(app, ui);
        score_editor(app, ui);
    });
    app.show_score_editor = open;
}

/// Allinea i simboli selezionati alla stessa altezza (quella del primo selezionato).
pub fn align_marks(app: &mut SonoraApp) {
    let Some(&first) = app.score_mark_sel.first() else { return };
    let Some(dy) = app.project.score_marks.get(first).map(|m| m.dy) else { return };
    for &k in &app.score_mark_sel {
        if let Some(m) = app.project.score_marks.get_mut(k) {
            m.dy = dy;
        }
    }
}

pub fn delete_selected_pub(app: &mut SonoraApp) {
    delete_selected(app);
}

pub fn inspector_pub(app: &mut SonoraApp, ui: &mut Ui) {
    egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| inspector(app, ui));
}
