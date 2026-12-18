//! Intestazioni delle tracce come in Logic: numero, icona, nome, pulsanti configurabili
//! (On/Off, Mute, Solo, Record, Input Monitoring, Freeze, Protect, Hide), volume e pan,
//! scorrimento sui pulsanti (slide activation), zoom individuale e riordino trascinando.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Rect, Sense, Stroke, Ui, pos2, vec2};
use engine::lang::tx;
use engine::{HeaderConfig, Instrument};

/// Pulsanti dell'intestazione.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Btn {
    OnOff,
    Mute,
    Solo,
    Record,
    Input,
    Freeze,
    Protect,
    Hide,
}

impl Btn {
    fn letter(self) -> &'static str {
        match self {
            Btn::OnOff => "●",
            Btn::Mute => "M",
            Btn::Solo => "S",
            Btn::Record => "R",
            Btn::Input => "I",
            Btn::Freeze => "F",
            Btn::Protect => "P",
            Btn::Hide => "H",
        }
    }
    fn tip(self) -> &'static str {
        match self {
            Btn::OnOff => tx("Traccia accesa/spenta (Alt+clic: spenta lasciando i plug-in caricati)", "Track On/Off (Option-click: take offline, keep plug-ins loaded)"),
            Btn::Mute => tx("Mute (Ctrl+clic: tutte le tracce)", "Mute (Command-click: all tracks)"),
            Btn::Solo => tx("Solo (Ctrl+clic: tutte le tracce)", "Solo (Command-click: all tracks)"),
            Btn::Record => tx("Abilita registrazione (Alt+clic: solo questa traccia)", "Record Enable (Option-click: this track only)"),
            Btn::Input => tx("Monitoraggio ingresso", "Input Monitoring"),
            Btn::Freeze => tx("Freeze", "Freeze"),
            Btn::Protect => tx("Proteggi traccia (Ctrl+clic: tutte)", "Protect Track (Command-click: all)"),
            Btn::Hide => tx("Nascondi traccia", "Hide Track"),
        }
    }
    fn color(self) -> Color32 {
        match self {
            Btn::OnOff => Color32::from_rgb(0x4a, 0x9e, 0xff),
            Btn::Mute => theme::MUTE,
            Btn::Solo => theme::SOLO,
            Btn::Record => theme::METER_RED,
            Btn::Input => Color32::from_rgb(0xf0, 0x9a, 0x3a),
            Btn::Freeze => Color32::from_rgb(0x6c, 0xc8, 0xe8),
            Btn::Protect => Color32::from_rgb(0x56, 0xc8, 0x6a),
            Btn::Hide => Color32::from_rgb(0x56, 0xc8, 0x6a),
        }
    }
}

/// Indice del channel strip usato dalla traccia (sé stessa o quella condivisa).
pub fn owner_index(app: &SonoraApp, i: usize) -> usize {
    let t = &app.project.tracks[i];
    t.channel_of.and_then(|o| app.project.tracks.iter().position(|x| x.id == o)).unwrap_or(i)
}

/// Stato attuale di un pulsante.
pub fn state(app: &SonoraApp, i: usize, b: Btn) -> bool {
    let o = owner_index(app, i);
    let t = &app.project.tracks[i];
    match b {
        Btn::OnOff => !t.off,
        Btn::Mute => app.project.tracks[o].mute,
        Btn::Solo => t.solo,
        Btn::Record => match &t.instrument {
            Instrument::Audio(p) => p.armed,
            _ => t.rec_armed,
        },
        Btn::Input => match &t.instrument {
            Instrument::Audio(p) => p.monitor,
            _ => t.input_monitor,
        },
        Btn::Freeze => app.project.tracks[o].frozen.is_some(),
        Btn::Protect => t.protect,
        Btn::Hide => t.hidden,
    }
}

/// Imposta un pulsante (con i suoi effetti collaterali).
pub fn set(app: &mut SonoraApp, i: usize, b: Btn, on: bool, alt: bool) {
    if state(app, i, b) == on && !(b == Btn::OnOff && alt) {
        return;
    }
    let o = owner_index(app, i);
    match b {
        Btn::OnOff => {
            // Prima di scaricare i plug-in se ne salva lo stato.
            app.plugins.store_states(&mut app.project);
            let t = &mut app.project.tracks[i];
            t.off = !on;
            t.off_keep = !on && alt;
        }
        Btn::Mute => app.project.tracks[o].mute = on,
        Btn::Solo => {
            app.project.tracks[i].solo = on;
            app.solo_recall.clear();
        }
        Btn::Record => {
            let t = &mut app.project.tracks[i];
            match &mut t.instrument {
                Instrument::Audio(p) => p.armed = on,
                _ => t.rec_armed = on,
            }
        }
        Btn::Input => {
            let t = &mut app.project.tracks[i];
            match &mut t.instrument {
                Instrument::Audio(p) => p.monitor = on,
                _ => t.input_monitor = on,
            }
        }
        Btn::Freeze => {
            let id = app.project.tracks[o].id;
            app.pending_freeze = Some(id);
        }
        Btn::Protect => app.project.tracks[i].protect = on,
        Btn::Hide => {
            app.project.tracks[i].hidden = on;
            // Gruppi con "Hide" collegato: tutte le tracce del gruppo.
            if let Some(g) = app.project.tracks[i].group.and_then(|g| app.project.groups.iter().find(|x| x.id == g && x.enabled && x.hide && app.project.settings.groups_active)).map(|g| g.id) {
                for t in app.project.tracks.iter_mut().filter(|t| t.group == Some(g)) {
                    t.hidden = on;
                }
            }
        }
    }
}

fn applies(app: &SonoraApp, i: usize, b: Btn) -> bool {
    let t = &app.project.tracks[i];
    let has_channel = !matches!(t.instrument, Instrument::Aux) || t.stack.is_some();
    if t.folder {
        // La traccia cartella non ha un channel strip: solo Mute, Solo, Protect e Hide.
        return matches!(b, Btn::Mute | Btn::Solo | Btn::Protect | Btn::Hide);
    }
    match b {
        Btn::Record | Btn::Input => matches!(t.instrument, Instrument::Audio(_) | Instrument::Synth(_) | Instrument::Drums(_) | Instrument::Plugin(_)) && t.stack.is_none(),
        Btn::Freeze => !matches!(t.instrument, Instrument::Aux),
        Btn::OnOff => has_channel,
        _ => true,
    }
}

/// Pulsante dell'intestazione con clic, Ctrl+clic (tutte le tracce), Alt+clic e scorrimento.
thread_local! {
    /// Geometria di Logic per il prossimo pulsante: (larghezza, altezza, angoli arrotondati a
    /// sinistra, a destra). AX: M 22, S 21, R 22, I 21, alti 19, a coppie unite.
    static LOGIC_BTN: std::cell::Cell<Option<(f32, f32, bool, bool)>> = const { std::cell::Cell::new(None) };
}

fn button(app: &mut SonoraApp, ui: &mut Ui, i: usize, b: Btn, size: f32) {
    let id = app.project.tracks[i].id;
    let lg = LOGIC_BTN.with(|c| c.take());
    let (w, hh) = lg.map(|g| (g.0, g.1)).unwrap_or((size, size - 2.0));
    let (rect, resp) = ui.allocate_exact_size(vec2(w, hh), Sense::click_and_drag());
    let on = state(app, i, b);
    let lit = match b {
        Btn::OnOff => on,
        _ => on,
    };
    // Record: lampeggia quando la traccia è pronta (abilitata e non in registrazione).
    let blink = b == Btn::Record && on && !app.recording() && (ui.input(|i| i.time) * 2.0).fract() < 0.5;
    let col = b.color();
    let bg = if lit && !blink {
        col
    } else if resp.hovered() {
        Color32::from_gray(0x5a)
    } else {
        // Logic 13 (PNG 2560x1396): coppie M|S e R|I a pillola #4f4f4f con il bordo #4a4a4a.
        Color32::from_gray(0x4f)
    };
    // Mute che lampeggia in blu quando la traccia è silenziata da un solo altrui.
    let soloed_out = b == Btn::Mute && !on && app.project.any_solo() && !app.project.tracks[i].solo;
    let p = ui.painter();
    let cr = match lg {
        Some((_, _, l, r)) => CornerRadius { nw: if l { 6 } else { 0 }, sw: if l { 6 } else { 0 }, ne: if r { 6 } else { 0 }, se: if r { 6 } else { 0 } },
        None => CornerRadius::same(3),
    };
    p.rect_filled(rect, cr, bg);
    if lg.is_some() {
        p.rect_stroke(rect, cr, Stroke::new(1.0, Color32::from_gray(0x4a)), egui::StrokeKind::Inside);
        // Divisorio sottile fra i due pulsanti della coppia.
        if let Some((_, _, l, r)) = lg {
            if !l && !(lit && !blink) {
                p.line_segment([pos2(rect.left() + 0.5, rect.top() + 4.0), pos2(rect.left() + 0.5, rect.bottom() - 4.0)], Stroke::new(1.0, Color32::from_gray(0x6a)));
            }
            let _ = r;
        }
    }
    if soloed_out && (ui.input(|i| i.time) * 2.0).fract() < 0.5 {
        p.rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.5, theme::MUTE), egui::StrokeKind::Inside);
    }
    let fg = if lit && !blink {
        Color32::BLACK
    } else if b == Btn::Record {
        // Logic 13: R con la lettera rossa (#e5484d), le altre bianche.
        Color32::from_rgb(0xe5, 0x48, 0x4d)
    } else {
        Color32::WHITE
    };
    if b == Btn::OnOff {
        crate::widgets::paint_glyph(p, rect.center(), crate::widgets::Glyph::Power, fg);
    } else {
        let f = if lg.is_some() { FontId::new(11.0, egui::FontFamily::Name("bold".into())) } else { FontId::proportional((size * 0.55).min(11.0)) };
        p.text(rect.center(), Align2::CENTER_CENTER, b.letter(), f, fg);
    }
    if resp.drag_started() || resp.clicked() {
        let (cmd, alt) = ui.input(|i| (i.modifiers.command, i.modifiers.alt));
        let new = !on;
        if cmd && matches!(b, Btn::Mute | Btn::Solo | Btn::Protect) {
            // Tutte le tracce nello stesso stato cambiano come quella cliccata.
            for k in 0..app.project.tracks.len() {
                if applies(app, k, b) && state(app, k, b) == on {
                    set(app, k, b, new, false);
                }
            }
        } else if alt && b == Btn::Record {
            // Alt+clic: solo questa traccia pronta; su una traccia già pronta le disabilita tutte.
            let all_off = on;
            for k in 0..app.project.tracks.len() {
                if applies(app, k, Btn::Record) {
                    set(app, k, Btn::Record, !all_off && k == i, false);
                }
            }
        } else {
            set(app, i, b, new, alt);
            if b != Btn::Freeze {
                app.header_swipe = Some((b, new, vec![id]));
            }
        }
    }
    let _ = resp.on_hover_text(b.tip());
    // Scorrimento: i pulsanti dello stesso tipo attraversati prendono lo stesso stato.
    if let Some((sb, val, done)) = app.header_swipe.clone() {
        if sb == b && !done.contains(&id) && ui.input(|i| i.pointer.primary_down()) && ui.ctx().pointer_latest_pos().is_some_and(|p| p.y >= rect.top() && p.y <= rect.bottom()) {
            set(app, i, b, val, false);
            if let Some(s) = &mut app.header_swipe {
                s.2.push(id);
            }
        }
    }
}

/// Barra del volume nell'intestazione con il meter.
fn volume_slider(app: &mut SonoraApp, ui: &mut Ui, i: usize, w: f32) {
    let o = owner_index(app, i);
    // AX: cursore 116×18, valore = indice 0…233 del fader (173 = 0 dB), posizione lineare
    // nell'indice con il pallino da 18 pt (PNG: guida #3f3f3f, pallino #a3a3a3).
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 20.0), Sense::click_and_drag());
    use crate::faderlaw as fl;
    let to_f = |db: f32| fl::db_to_index_f(db) / fl::MAX_INDEX as f32;
    let to_db = |f: f32| {
        let v = fl::index_to_db((f.clamp(0.0, 1.0) * fl::MAX_INDEX as f32).round() as i32);
        if v.is_finite() { v } else { -144.0 }
    };
    let db = app.project.tracks[o].volume_db;
    if resp.dragged() {
        let f = ((ui.ctx().pointer_latest_pos().map(|p| p.x).unwrap_or(rect.left()) - rect.left() - 9.0) / (rect.width() - 18.0)).clamp(0.0, 1.0);
        app.project.tracks[o].volume_db = to_db(f);
    }
    if resp.clicked() && ui.input(|i| i.modifiers.alt) {
        app.project.tracks[o].volume_db = 0.0;
    }
    let p = ui.painter();
    // Come in ui_01: guida scura arrotondata alta ~8 pt, livello dentro, cursore tondo grigio.
    // Logic 13: pillola #2a2a2a alta 20, rientrata di 2 pt dai bordi dell'AX (405…517).
    let track = rect.shrink2(vec2(2.0, 0.0));
    p.rect_filled(track, 10.0, Color32::from_gray(0x2a));
    let lv = app.meters.get(o).map(|m| m.0.max(m.1)).unwrap_or(0.0);
    if lv > 1e-4 {
        let ldb = 20.0 * lv.log10();
        let lf = to_f(ldb);
        let c = if ldb > -0.5 {
            theme::METER_RED
        } else if ldb > -9.0 {
            theme::METER_YELLOW
        } else {
            theme::METER_GREEN
        };
        p.rect_filled(Rect::from_min_max(track.min + vec2(4.0, 6.0), pos2(track.left() + 4.0 + (track.width() - 8.0) * lf, track.bottom() - 6.0)), 3.0, c);
    }
    let x = rect.left() + 9.0 + (rect.width() - 18.0) * to_f(db);
    // Pallino grigio di 18 pt (#7e7e7e, bordo più chiaro).
    let kc = pos2(x, rect.center().y);
    p.circle_filled(kc, 9.0, if resp.dragged() { Color32::from_gray(0x9a) } else { Color32::from_gray(0x7e) });
    p.circle_stroke(kc, 8.5, Stroke::new(1.0, Color32::from_gray(0x92)));
    let _ = resp.on_hover_text(engine::tf!("Volume: {:.1} dB (Alt+clic: 0 dB)", "Volume: {:.1} dB (Option-click: 0 dB)", db));
}

/// Manopola Pan (o livello di una mandata) nell'intestazione.
fn pan_knob(app: &mut SonoraApp, ui: &mut Ui, i: usize, cfg: &HeaderConfig) {
    let o = owner_index(app, i);
    match cfg.pan_send {
        Some(bus) if app.project.tracks[o].sends.iter().any(|s| s.bus == bus) => {
            let mut v = app.project.tracks[o].sends.iter().find(|s| s.bus == bus).map(|s| s.level_db).unwrap_or(-60.0);
            let r = crate::widgets::knob(ui, &mut v, -60.0, 6.0, 0.0, 18.0, Color32::from_rgb(0x6c, 0xc8, 0x6a), false).on_hover_text(engine::tf!("Mandata Bus {}: {:.1} dB", "Send Bus {}: {:.1} dB", bus + 1, v));
            if r.changed() {
                if let Some(s) = app.project.tracks[o].sends.iter_mut().find(|s| s.bus == bus) {
                    s.level_db = v;
                }
            }
        }
        _ if crate::surpan::header_pan(app, ui, o) => {}
        _ => {
            let mut v = app.project.tracks[o].pan;
            let ks = ui.available_width().clamp(18.0, 25.0);
            let r = crate::widgets::knob(ui, &mut v, -1.0, 1.0, 0.0, ks, theme::ACCENT, true).on_hover_text(engine::tf!("Pan: {} (Alt+clic: centro)", "Pan: {} (Option-click: center)", crate::mixer::pan_label(v)));
            // Stessa manopola del mixer (pan_mixer.json): arco verde dal centro al valore.
            let sel = app.selected_track == Some(app.project.tracks[i].id) || app.track_sel.contains(&app.project.tracks[i].id);
            crate::mixer::paint_pan_knob(ui.painter(), r.rect.center(), ks, v, false, if sel { theme::TRACK_HDR_SEL } else { theme::TRACK_HDR });
            if r.clicked() && ui.input(|i| i.modifiers.alt) {
                v = 0.0;
            }
            if r.changed() || (r.clicked() && v == 0.0) {
                app.project.tracks[o].pan = v;
            }
        }
    }
}

/// Intestazione della traccia `i` nel rettangolo indicato.
pub fn header(app: &mut SonoraApp, ui: &mut Ui, i: usize, rect: Rect) {
    let cfg = app.project.settings.header.clone();
    let id = app.project.tracks[i].id;
    let focused = app.selected_track == Some(id);
    let selected = focused || app.track_sel.contains(&id);
    let off = app.project.tracks[i].off;
    let bg = if selected { theme::TRACK_HDR_SEL } else { theme::TRACK_HDR };
    ui.painter().rect_filled(rect, 0.0, bg);
    ui.painter().line_segment([rect.left_bottom() - vec2(0.0, 0.5), rect.right_bottom() - vec2(0.0, 0.5)], Stroke::new(1.0, Color32::from_gray(0x20)));
    crate::ctlsurf::paint_bar(app, ui.painter(), id, rect, false);
    let mut x = rect.left();

    // Numero della traccia (quella con il fuoco più chiara); clic = cambia il fuoco nella selezione.
    if cfg.numbers {
        // PNG base: colonna del numero larga 20 sullo stesso fondo dell'intestazione, divisorio
        // #424242, numero bianco da 13 pt centrato.
        let nr = Rect::from_min_max(pos2(x, rect.top()), pos2(x + 20.0, rect.bottom()));
        let fill = if focused && app.track_sel.len() > 1 { Color32::from_gray(0x80) } else { bg };
        ui.painter().rect_filled(nr, 0.0, fill);
        ui.painter().line_segment([pos2(nr.right() + 0.5, rect.top()), pos2(nr.right() + 0.5, rect.bottom())], Stroke::new(1.0, Color32::from_gray(0x20)));
        let num = app.project.tracks.iter().take(i + 1).filter(|t| !t.channel_only).count();
        // PNG 1:1: cifra a 246…249 × 190…198 (1 pt a destra e 1 pt sopra il centro geometrico).
        ui.painter().text(nr.center() + vec2(1.0, -1.0), Align2::CENTER_CENTER, num.to_string(), FontId::new(13.0, egui::FontFamily::Name("bold".into())), Color32::from_gray(0xe6));
        if ui.interact(nr, Id::unique(("trk_num", id)), Sense::click()).clicked() && app.track_sel.contains(&id) {
            app.selected_track = Some(id);
        }
        x += 21.0;
    }
    // Traccia groove: stella sul bordo sinistro e casella Match Groove Track.
    if cfg.groove {
        let gr = Rect::from_min_max(pos2(x, rect.top()), pos2(x + 14.0, rect.bottom()));
        let is_groove = app.project.groove_track == Some(id);
        let star_r = Rect::from_center_size(pos2(gr.center().x, rect.top() + 10.0), vec2(12.0, 12.0));
        let hovered = ui.rect_contains_pointer(gr);
        if is_groove || hovered {
            {
                // Stella a cinque punte disegnata.
                let c = star_r.center();
                let pts: Vec<egui::Pos2> = (0..10).map(|k| {
                    let a = (k as f32 * 36.0 - 90.0).to_radians();
                    let r = if k % 2 == 0 { 5.0 } else { 2.2 };
                    c + egui::vec2(a.cos() * r, a.sin() * r)
                }).collect();
                ui.painter().add(egui::Shape::closed_line(pts, egui::Stroke::new(1.2, if is_groove { theme::SOLO } else { theme::TEXT_DIM })));
            }
        }
        if ui.interact(star_r, Id::unique(("groove_star", id)), Sense::click()).on_hover_text(tx("Imposta come traccia groove", "Set as Groove Track")).clicked() {
            app.project.groove_track = if is_groove { None } else { Some(id) };
        }
        if app.project.groove_track.is_some() && !is_groove && rect.height() > 30.0 {
            let cb = Rect::from_center_size(pos2(gr.center().x, rect.top() + 26.0), vec2(10.0, 10.0));
            let m = app.project.tracks[i].groove_match;
            ui.painter().rect_stroke(cb, 2.0, Stroke::new(1.0, theme::TEXT_DIM), egui::StrokeKind::Middle);
            if m {
                crate::widgets::paint_glyph(ui.painter(), cb.center(), crate::widgets::Glyph::Check, theme::SOLO);
            }
            if ui.interact(cb, Id::unique(("groove_match", id)), Sense::click()).on_hover_text(tx("Segui la traccia groove (Match Groove Track)", "Match Groove Track")).clicked() {
                app.project.tracks[i].groove_match = !m;
            }
        }
        x += 14.0;
    }
    // Rientro delle tracce secondarie degli stack.
    let depth = {
        let mut d = 0;
        let mut p = app.project.tracks[i].parent;
        while let Some(pid) = p {
            d += 1;
            p = app.project.track(pid).and_then(|t| t.parent);
            if d > 8 {
                break;
            }
        }
        d
    };
    if depth > 0 {
        let w = 12.0 * depth as f32;
        ui.painter().rect_filled(Rect::from_min_max(pos2(x, rect.top()), pos2(x + w - 2.0, rect.bottom())), 0.0, theme::PANEL_DARK);
        x += w;
    }
    if cfg.color_bars {
        let color = theme::track_color(app.project.tracks[i].color);
        ui.painter().rect_filled(Rect::from_min_max(pos2(x, rect.top()), pos2(x + 4.0, rect.bottom())), 0.0, color);
        x += 4.0;
    }
    let content = Rect::from_min_max(pos2(x, rect.top()), rect.max);

    // Sfondo: selezione, menu contestuale, doppio clic (Libreria), trascinamento (riordino), zoom.
    let bg_resp = ui.interact(content, Id::unique(("header", id)), Sense::click_and_drag());
    if bg_resp.clicked() {
        let m = ui.input(|i| i.modifiers);
        app.click_track_mods(id, m.shift, m.command, m.alt);
    }
    if bg_resp.double_clicked() {
        let t = &app.project.tracks[i];
        let empty = t.inserts.is_empty() && !matches!(t.instrument, Instrument::Plugin(_));
        if empty {
            app.show_library = true;
        }
    }
    bg_resp.context_menu(|ui| crate::trackmenu::header_menu(app, ui, id));
    if i >= app.project.tracks.len() {
        return;
    }
    // Angolo in basso a sinistra: zoom individuale (Ctrl: tutte, Shift: ripristina).
    let corner = Rect::from_min_size(pos2(content.left(), rect.bottom() - 6.0), vec2(16.0, 6.0));
    let zr = ui.interact(corner, Id::unique(("trk_zoom", id)), Sense::drag()).on_hover_cursor(CursorIcon::ResizeVertical);
    if zr.dragged() {
        let (cmd, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
        let dz = zr.drag_delta().y / app.track_height.max(1.0);
        if shift {
            for t in app.project.tracks.iter_mut() {
                t.zoom = 1.0;
            }
        } else if cmd {
            for t in app.project.tracks.iter_mut() {
                t.zoom = (t.zoom + dz).clamp(0.5, 6.0);
            }
        } else {
            let t = &mut app.project.tracks[i];
            t.zoom = (t.zoom + dz).clamp(0.5, 6.0);
        }
    }
    let zoom_dragging = zr.dragged();
    if zoom_dragging || zr.hovered() {
        let z = app.project.tracks[i].zoom;
        zr.on_hover_text(format!("{:+.1}", (z - 1.0) * 10.0));
    }
    if bg_resp.drag_started() && !zoom_dragging {
        app.header_drag = Some(crate::app::HeaderDrag { track: id, copy: ui.input(|i| i.modifiers.alt) });
    }

    // Con l'automazione visibile la riga dei controlli di automazione occupa gli ultimi
    // `AUTO_ROW_H` pt: nome, icona e pulsanti restano disposti nell'altezza della traccia.
    let auto_h = if app.show_automation { crate::automation::AUTO_ROW_H } else { 0.0 };
    let rect = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - auto_h));
    let content = Rect::from_min_max(content.min, pos2(content.right(), rect.bottom()));
    let h = rect.height();
    let mut inner = content.shrink2(vec2(6.0, 4.0));
    // Triangolo dello stack.
    if app.project.tracks[i].stack.is_some() {
        let tri = Rect::from_min_size(pos2(inner.left(), inner.top() + 2.0), vec2(12.0, 12.0));
        let collapsed = app.project.tracks[i].collapsed;
        let c = tri.center();
        let pts = if collapsed { vec![pos2(c.x - 3.0, c.y - 5.0), pos2(c.x + 4.0, c.y), pos2(c.x - 3.0, c.y + 5.0)] } else { vec![pos2(c.x - 5.0, c.y - 3.0), pos2(c.x + 5.0, c.y - 3.0), pos2(c.x, c.y + 4.0)] };
        ui.painter().add(egui::Shape::convex_polygon(pts, theme::TEXT, Stroke::NONE));
        if ui.interact(tri, Id::unique(("stack_tri", id)), Sense::click()).on_hover_text(tx("Apri/chiudi lo stack (Alt+clic: tutti)", "Open/close the stack (Option-click: all)")).clicked() {
            if ui.input(|i| i.modifiers.alt) {
                for t in app.project.tracks.iter_mut().filter(|t| t.stack.is_some()) {
                    t.collapsed = !collapsed;
                }
            } else {
                app.project.tracks[i].collapsed = !collapsed;
            }
        }
        inner.set_left(inner.left() + 14.0);
    }
    // Icona.
    if cfg.icons && h >= 26.0 {
        let s = if h >= 50.0 { 28.0 } else { (h - 10.0).clamp(18.0, 32.0) };
        // Logic (h ≥ 50): icona 28×28 a +33 dal bordo, centrata in verticale.
        let ix = if h >= 50.0 { (rect.left() + 33.0).max(inner.left()) } else { inner.left() };
        let ir = Rect::from_min_size(pos2(ix, rect.top() + (h - s) * 0.5), vec2(s, s));
        let icon = crate::icons::icon_of(&app.project.tracks[i]);
        let fg = if off { Color32::from_gray(90) } else { Color32::from_gray(215) };
        // PNG: il riquadro sta a y 183 con la traccia a 151…216 (metà pixel verso l'alto).
        crate::icons::paint_track(ui.painter(), ir.translate(vec2(0.0, -0.5)), icon, fg, selected, off);
        let r = ui.interact(ir, Id::unique(("trk_icon", id)), Sense::click());
        if r.clicked() {
            app.click_track_mods(id, false, false, false);
        }
        r.context_menu(|ui| {
            if let Some(n) = crate::icons::palette(ui, app.project.tracks[i].icon, Color32::from_gray(215)) {
                app.project.tracks[i].icon = n;
                ui.close();
            }
        });
        inner.set_left(ir.right() + 6.0);
    }
    // Controlli a destra: pan e volume (se c'è spazio).
    // Doppia riga (nome sopra, pulsanti + volume sotto) già all'altezza predefinita di 36 pt, come in ui_01.
    let two = h >= 34.0;
    let show_mix = two;
    let mut right = inner.right();
    if show_mix && cfg.pan && !app.project.tracks[i].vca {
        let pr = if h >= 50.0 { Rect::from_min_size(pos2(rect.right() - 36.0, rect.top() + 29.0), vec2(25.0, 25.0)) } else { Rect::from_min_size(pos2(right - 20.0, rect.top() + (h - 20.0) * 0.5), vec2(20.0, 20.0)) };
        ui.scope_builder(egui::UiBuilder::new().max_rect(pr), |ui| pan_knob(app, ui, i, &cfg));
        right -= 24.0;
    }
    let buttons: Vec<Btn> = [
        (cfg.on_off, Btn::OnOff),
        (cfg.mute, Btn::Mute),
        (cfg.solo, Btn::Solo),
        (cfg.record, Btn::Record),
        (cfg.input_monitor, Btn::Input),
        (cfg.freeze, Btn::Freeze),
        (cfg.protect, Btn::Protect),
        (app.hide_view, Btn::Hide),
    ]
    .into_iter()
    .filter(|(on, b)| *on && applies(app, i, *b))
    .map(|(_, b)| b)
    .collect();
    let bsize = if two { (h * 0.3).clamp(12.0, 18.0) } else if h >= 30.0 { 18.0 } else { (h - 6.0).max(12.0) };
    let row_y = if two { rect.top() + h * 0.5 + 1.0 } else { rect.top() + (h - bsize) * 0.5 };
    let name_h = if h >= 50.0 { 36.0 } else if two { h * 0.5 - 2.0 } else { h };
    // Nome (e menu delle alternative).
    // Intestazione alta: PNG 1:1, nome da x +71 (come i pulsanti M S) con l'inchiostro a 177…186
    // (prima 4 pt a sinistra e 1 pt sopra).
    let name_left = if h >= 50.0 { (rect.left() + 71.0).max(inner.left()) } else { inner.left() };
    let name_top = if h >= 50.0 { rect.top() + 1.5 } else { rect.top() };
    let name_rect = Rect::from_min_max(pos2(name_left, name_top), pos2(if two { right } else { right - (bsize + 2.0) * buttons.len() as f32 - 4.0 }, name_top + name_h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(name_rect), |ui| {
        ui.horizontal_centered(|ui| {
            let t = &app.project.tracks[i];
            let col = if off {
                Color32::from_gray(110)
            } else if selected {
                Color32::WHITE
            } else {
                theme::TEXT
            };
            let mut name = t.name.clone();
            if t.channel_of.is_some() {
                name = format!("{name} +");
            }
            let alt = (cfg.alternatives || t.alternatives.len() > 1).then(|| t.alternatives.get(t.alt_active).map(|a| a.name.clone()).unwrap_or_else(|| "A".into()));
            let nr = ui.add(egui::Label::new(egui::RichText::new(name).strong().color(col)).truncate().sense(Sense::click()));
            if nr.double_clicked() {
                app.rename = Some((crate::app::RenameTarget::Track(id), app.project.tracks[i].name.clone()));
            } else if nr.clicked() {
                let m = ui.input(|i| i.modifiers);
                app.click_track_mods(id, m.shift, m.command, m.alt);
            }
            nr.context_menu(|ui| crate::trackmenu::header_menu(app, ui, id));
            if let Some(a) = alt {
                crate::theme::menu_btn(ui, egui::RichText::new(a).size(10.0), |ui| crate::trackmenu::alternatives_menu(app, ui, id));
            }
        });
    });
    // Intestazione alta (≥ 50 pt): geometria di Logic dall'AX (traccia da 65 pt larga 325):
    // nome a +68/+9, M S R I a +71/+33 (22, 21, 22, 21 × 19, coppie a +71 e +118), volume da +166
    // fino a 43 pt dal bordo destro, pan 25×25 a 36 pt dal bordo destro, +29.
    if h >= 50.0 {
        let l = rect.left();
        let y = rect.top() + 33.0;
        let mut x = l + 71.0;
        let mut k = 0;
        while k < buttons.len() {
            let pair = k + 1 < buttons.len() && matches!((buttons[k], buttons[k + 1]), (Btn::Mute, Btn::Solo) | (Btn::Record, Btn::Input));
            let ws: Vec<f32> = if pair { vec![22.0, 21.0] } else { vec![21.0] };
            for (j, w) in ws.iter().enumerate() {
                let r = Rect::from_min_size(pos2(x, y), vec2(*w, 19.0));
                LOGIC_BTN.with(|c| c.set(Some((*w, 19.0, j == 0, j + 1 == ws.len()))));
                let b = buttons[k + j];
                ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| button(app, ui, i, b, 19.0));
                x += w;
            }
            x += 4.0;
            k += ws.len();
        }
        let vx = (l + 166.0).max(x + 2.0);
        let vr = Rect::from_min_max(pos2(vx, y - 1.0), pos2(rect.right() - 43.0, y + 19.0));
        if app.show_flex && app.project.tracks[i].is_audio() {
            // Vista Flex (manuale: «A Track Flex button and Flex Mode pop-up menu appear in the
            // track header of each audio track»): pulsante Flex della traccia e menu della
            // modalità al posto del cursore del volume, stessa riga dei pulsanti.
            let fb = Rect::from_min_size(pos2(vx, y), vec2(21.0, 19.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(fb), |ui| crate::flexview::track_flex_button(app, ui, id, 21.0));
            let mr = Rect::from_min_max(pos2(fb.right() + 4.0, y - 1.0), pos2(rect.right() - 43.0, y + 19.0));
            if mr.width() >= 40.0 {
                ui.scope_builder(egui::UiBuilder::new().max_rect(mr), |ui| {
                    crate::inspector::compact_style(ui);
                    crate::flexview::mode_menu(app, ui, id, mr.width() - 8.0)
                });
            }
        } else if cfg.volume && vr.width() >= 30.0 && !app.project.tracks[i].vca {
            ui.scope_builder(egui::UiBuilder::new().max_rect(vr), |ui| volume_slider(app, ui, i, vr.width()));
        }
        if off {
            ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(60));
        }
        return;
    }
    // Pulsanti.
    let bx = if two { inner.left() } else { name_rect.right() + 4.0 };
    let brect = Rect::from_min_max(pos2(bx, row_y), pos2(right, row_y + bsize));
    let vol_w = (right - bx - (bsize + 2.0) * buttons.len() as f32 - 6.0).min(120.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(brect), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for b in &buttons {
                button(app, ui, i, *b, bsize);
            }
            // Mostra Flex: pulsante Flex della traccia e menu della modalità (tracce audio).
            if app.show_flex && app.project.tracks[i].is_audio() {
                crate::flexview::track_flex_button(app, ui, id, bsize);
                if two && vol_w >= 90.0 {
                    crate::flexview::mode_menu(app, ui, id, 84.0);
                }
            }
            if show_mix && cfg.volume && vol_w >= 30.0 && !app.project.tracks[i].vca {
                ui.add_space(4.0);
                volume_slider(app, ui, i, vol_w);
            }
        });
    });
    // Traccia spenta: velo grigio.
    if off {
        ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(60));
    }
}

/// Finestra Configure Track Header (Alt+T).
pub fn configure_ui(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_header_config {
        return;
    }
    let mut open = true;
    let mut cfg = app.project.settings.header.clone();
    egui::Window::new(tx("Configura intestazione traccia", "Track Header Configuration")).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
        ui.label(egui::RichText::new(tx("Pulsanti", "Buttons")).strong());
        ui.horizontal_wrapped(|ui| {
            crate::theme::check_box(ui, &mut cfg.on_off, tx("On/Off", "On/Off"));
            crate::theme::check_box(ui, &mut cfg.mute, tx("Muto", "Mute"));
            crate::theme::check_box(ui, &mut cfg.solo, tx("Assolo", "Solo"));
            crate::theme::check_box(ui, &mut cfg.record, tx("Abilita registrazione", "Record Enable"));
            crate::theme::check_box(ui, &mut cfg.input_monitor, tx("Monitoraggio ingresso", "Input Monitoring"));
            crate::theme::check_box(ui, &mut cfg.freeze, tx("Freeze", "Freeze"));
            crate::theme::check_box(ui, &mut cfg.protect, tx("Proteggi", "Protect"));
        });
        ui.separator();
        ui.label(egui::RichText::new(tx("Controlli", "Controls")).strong());
        ui.horizontal(|ui| {
            crate::theme::check_box(ui, &mut cfg.volume, tx("Volume", "Volume"));
            crate::theme::check_box(ui, &mut cfg.pan, tx("Panning", "Pan"));
            let label = match cfg.pan_send {
                None => tx("Pan/Bilanciamento", "Pan/Balance").to_string(),
                Some(b) => engine::tf!("Mandata Bus {}", "Send Bus {}", b + 1),
            };
            egui::ComboBox::from_id_salt("hdr_pan_send").selected_text(label).show_ui(ui, |ui| {
                crate::theme::sel_value(ui, &mut cfg.pan_send, None, tx("Pan/Bilanciamento", "Pan/Balance"));
                let mut buses: Vec<u8> = app.project.tracks.iter().flat_map(|t| t.sends.iter().map(|s| s.bus)).collect();
                buses.sort_unstable();
                buses.dedup();
                for b in buses {
                    crate::theme::sel_value(ui, &mut cfg.pan_send, Some(b), engine::tf!("Mandata Bus {}", "Send Bus {}", b + 1));
                }
            });
        });
        ui.separator();
        ui.label(egui::RichText::new(tx("Altre opzioni di visualizzazione", "Other View Options")).strong());
        ui.horizontal_wrapped(|ui| {
            crate::theme::check_box(ui, &mut cfg.numbers, tx("Numeri delle tracce", "Track Numbers"));
            crate::theme::check_box(ui, &mut cfg.color_bars, tx("Barre colorate", "Color Bars"));
            crate::theme::check_box(ui, &mut cfg.groove, tx("Traccia groove", "Groove Track"));
            crate::theme::check_box(ui, &mut cfg.icons, tx("Icone delle tracce", "Track Icons"));
            crate::theme::check_box(ui, &mut cfg.alternatives, tx("Alternative di traccia", "Track Alternatives"));
        });
    });
    if cfg != app.project.settings.header {
        app.project.settings.header = cfg;
    }
    if !open {
        app.show_header_config = false;
    }
}
