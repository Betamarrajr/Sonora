//! Automazione nell'area delle tracce (tasto A) e registrazione Touch/Latch/Write.

use crate::app::SonoraApp;
use crate::theme;
use crate::timeline::View;
use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use engine::lang::tx;
use engine::{AutoMode, AutoParam, AutoPoint, Instrument, PPQ, Project, Track};

/// Nome di un parametro automatizzabile.
pub fn param_name(app: &SonoraApp, t: &Track, p: AutoParam) -> String {
    match p {
        AutoParam::Volume => tx("Volume", "Volume").into(),
        AutoParam::Pan => tx("Panning", "Pan").into(),
        AutoParam::Mute => tx("Muto", "Mute").into(),
        AutoParam::Send(b) => engine::tf!("Mandata → {}", "Send → {}", app.project.aux_for_bus(b).map(|a| a.name.clone()).unwrap_or_else(|| engine::bus_label(b))),
        AutoParam::Builtin(i) => engine::builtin_params(&t.instrument).get(i as usize).map(|b| b.name().to_string()).unwrap_or_default(),
        AutoParam::Fx(i) => engine::FX_PARAMS.get(i as usize).map(|b| b.name().to_string()).unwrap_or_default(),
        AutoParam::Spatial(i) => engine::surround::SPATIAL_PARAMS.get(i as usize).map(|b| b.name().to_string()).unwrap_or_default(),
        AutoParam::Plugin { uid, id } => {
            let pname = app.project.plugin_refs().into_iter().find(|(_, r)| r.uid == uid).map(|(_, r)| r.name.clone()).unwrap_or_default();
            let par = app.param_cache.get(&uid).and_then(|v| v.iter().find(|x| x.id == id)).map(|x| x.title.clone()).unwrap_or_else(|| format!("#{id}"));
            format!("{pname}: {par}")
        }
        AutoParam::Sfx { slot, param } => {
            let Some(fx) = t.sfx.get(slot as usize) else { return String::new() };
            let pname = engine::audiofx::AudioFx::params(fx.kind()).get(param as usize).map(|b| b.name().to_string()).unwrap_or_default();
            format!("{} ▸ {pname}", fx.label())
        }
    }
}

/// Testo del valore (dB, pan, Hz…).
pub fn value_text(app: &SonoraApp, t: &Track, p: AutoParam, v: f32) -> String {
    match p {
        AutoParam::Volume | AutoParam::Send(_) => {
            if v <= -59.9 {
                "-∞ dB".into()
            } else {
                format!("{v:+.1} dB")
            }
        }
        AutoParam::Pan => crate::mixer::pan_label(v),
        AutoParam::Mute => if v > 0.5 { tx("Mute", "Muted") } else { tx("Attivo", "On") }.into(),
        AutoParam::Builtin(i) => engine::builtin_params(&t.instrument).get(i as usize).map(|b| format!("{v:.2}{}", b.unit)).unwrap_or_default(),
        AutoParam::Fx(i) => engine::FX_PARAMS.get(i as usize).map(|b| format!("{v:.2}{}", b.unit)).unwrap_or_default(),
        AutoParam::Spatial(i) => engine::surround::value_text(i, v),
        AutoParam::Plugin { uid, id } => app.plugins.param_text(uid, id, v as f64),
        AutoParam::Sfx { slot, param } => {
            let kind = t.sfx.get(slot as usize).map(|fx| fx.kind());
            // Plug-in con i passi di Logic: stesso testo della vista Controlli.
            if let Some(s) = kind.and_then(|k| engine::logicpar::text_of(k, param, v)) {
                return s.to_string();
            }
            kind.and_then(|k| engine::audiofx::AudioFx::params(k).get(param as usize))
                .map(|b| format!("{v:.2}{}", b.unit))
                .unwrap_or_default()
        }
    }
}

/// Posizione verticale (0 = basso, 1 = alto) di un valore.
pub(crate) fn frac_of(t: &Track, p: AutoParam, v: f32) -> f32 {
    let (min, max, _) = engine::param_range(p, Some(&t.instrument), Some(&t.sfx));
    match p {
        AutoParam::Volume | AutoParam::Send(_) => ((v.clamp(-60.0, 6.0) + 60.0) / 66.0).powf(2.0),
        AutoParam::Builtin(i) if engine::builtin_params(&t.instrument).get(i as usize).is_some_and(|b| b.log) => ((v.max(min).ln() - min.ln()) / (max.ln() - min.ln())).clamp(0.0, 1.0),
        // Plug-in con i passi di Logic: la curva è lineare rispetto al passo interno.
        AutoParam::Sfx { slot, param } if sfx_logic(t, slot, param).is_some() => sfx_logic(t, slot, param).map_or(0.0, |lp| lp.frac(lp.step_of(v))),
        _ => ((v - min) / (max - min)).clamp(0.0, 1.0),
    }
}

pub(crate) fn value_of(t: &Track, p: AutoParam, f: f32) -> f32 {
    let f = f.clamp(0.0, 1.0);
    let (min, max, _) = engine::param_range(p, Some(&t.instrument), Some(&t.sfx));
    match p {
        AutoParam::Volume | AutoParam::Send(_) => ((f.sqrt() * 66.0 - 60.0) * 10.0).round() / 10.0,
        AutoParam::Mute => (f > 0.5) as u8 as f32,
        AutoParam::Builtin(i) if engine::builtin_params(&t.instrument).get(i as usize).is_some_and(|b| b.log) => (min.ln() + f * (max.ln() - min.ln())).exp(),
        AutoParam::Sfx { slot, param } if sfx_logic(t, slot, param).is_some() => sfx_logic(t, slot, param).map_or(f, |lp| lp.value(lp.step_at(f))),
        _ => min + f * (max - min),
    }
}

/// Parametro a passi di Logic (cursori e menu) di un effetto della traccia.
fn sfx_logic(t: &Track, slot: u8, param: u8) -> Option<&'static engine::logicpar::LParam> {
    let k = t.sfx.get(slot as usize)?.kind();
    engine::logicpar::by_eng(k, param).filter(|p| matches!(p.kind, engine::logicpar::LKind::Slider))
}

/// Valore attuale del controllo (per le corsie vuote e la registrazione).
pub fn current_value(app: &SonoraApp, t: &Track, p: AutoParam) -> f32 {
    match p {
        AutoParam::Plugin { uid, id } => app.plugins.param_value(uid, id).unwrap_or(0.0) as f32,
        _ => t.param_value(p).unwrap_or_else(|| engine::param_range(p, Some(&t.instrument), Some(&t.sfx)).2),
    }
}

/// Plug-in della traccia (strumento ed effetti): (uid, nome).
pub(crate) fn track_plugins(t: &Track) -> Vec<(u64, String)> {
    let mut v = Vec::new();
    if let Instrument::Plugin(p) = &t.instrument {
        v.push((p.uid, p.name.clone()));
    }
    v.extend(t.inserts.iter().map(|p| (p.uid, p.name.clone())));
    v
}

/// Menu dei parametri automatizzabili della traccia (come il menu della corsia di Logic).
fn param_menu(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    let t = app.project.tracks[i].clone();
    let has = |p: AutoParam| t.lane(p).is_some_and(|l| !l.points.is_empty());
    let mut pick = None;
    let mut item = |ui: &mut Ui, p: AutoParam, name: String| {
        let label = if has(p) { format!("• {name}") } else { name };
        if crate::theme::sel_label(ui, t.auto_show == Some(p), label).clicked() {
            pick = Some(p);
        }
    };
    ui.set_min_width(220.0);
    if !t.vca || true {
        item(ui, AutoParam::Volume, tx("Volume", "Volume").into());
    }
    if !t.vca {
        item(ui, AutoParam::Pan, tx("Panning", "Pan").into());
    }
    item(ui, AutoParam::Mute, tx("Muto", "Mute").into());
    // Parametri del Surround Panner / Surround Balancer / 3D Object Panner.
    for p in crate::surpan::automation_params(app, &t) {
        let name = param_name(app, &t, p);
        item(ui, p, name);
    }
    if !t.sends.is_empty() {
        ui.separator();
        for s in &t.sends {
            item(ui, AutoParam::Send(s.bus), param_name(app, &t, AutoParam::Send(s.bus)));
        }
    }
    let bp = engine::builtin_params(&t.instrument);
    if !bp.is_empty() {
        ui.separator();
        ui.label(
            RichText::new(match &t.instrument {
                Instrument::Drums(_) => tx("Drum machine Sonora", "Sonora Drum Machine"),
                Instrument::SessionPlayer(_) => "Session Player",
                _ => tx("Synth Sonora", "Sonora Synth"),
            })
            .size(10.0)
            .color(theme::TEXT_DIM),
        );
        for (k, b) in bp.iter().enumerate() {
            item(ui, AutoParam::Builtin(k as u8), b.name().into());
        }
    }
    if !t.vca && !t.is_audio() || t.is_audio() {
        ui.separator();
        crate::theme::menu_btn(ui, tx("Effetti del canale", "Channel Effects"), |ui| {
            for (k, b) in engine::FX_PARAMS.iter().enumerate() {
                let p = AutoParam::Fx(k as u8);
                let label = if has(p) { format!("• {}", b.name()) } else { b.name().into() };
                if crate::theme::sel_label(ui, t.auto_show == Some(p), label).clicked() {
                    pick = Some(p);
                }
            }
        });
    }
    if !t.sfx.is_empty() {
        ui.separator();
        crate::theme::menu_btn(ui, tx("Effetti di Sonora", "Sonora Effects"), |ui| {
            for (slot, fx) in t.sfx.iter().enumerate() {
                let ps = engine::audiofx::AudioFx::params(fx.kind());
                if ps.is_empty() {
                    continue; // misuratori: nessun parametro
                }
                crate::theme::menu_btn(ui, fx.label(), |ui| {
                    for (k, b) in ps.iter().enumerate() {
                        let p = AutoParam::Sfx { slot: slot as u8, param: k as u8 };
                        let label = if has(p) { format!("• {}", b.name()) } else { b.name().into() };
                        if crate::theme::sel_label(ui, t.auto_show == Some(p), label).clicked() {
                            pick = Some(p);
                        }
                    }
                });
            }
        });
    }
    for (uid, name) in track_plugins(&t) {
        if !app.param_cache.contains_key(&uid) {
            let v = app.plugins.params(uid);
            if !v.is_empty() {
                app.param_cache.insert(uid, v);
            }
        }
        let params: Vec<(u32, String)> = app.param_cache.get(&uid).map(|v| v.iter().filter(|p| p.automatable).map(|p| (p.id, p.title.clone())).collect()).unwrap_or_default();
        crate::theme::menu_btn(ui, name, |ui| {
            egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                if params.is_empty() {
                    ui.label(RichText::new(tx("Nessun parametro (plug-in non caricato)", "No parameters (plug-in not loaded)")).size(10.5));
                }
                for (id, title) in params {
                    let p = AutoParam::Plugin { uid, id };
                    let label = if has(p) { format!("• {title}") } else { title };
                    if crate::theme::sel_label(ui, t.auto_show == Some(p), label).clicked() {
                        pick = Some(p);
                    }
                }
            });
        });
    }
    if let Some(p) = pick {
        app.project.tracks[i].auto_show = Some(p);
        ui.close();
    }
}

/// Controlli dell'automazione nell'intestazione della traccia (modo e parametro).
/// Altezza della riga dei controlli di automazione in fondo all'intestazione della traccia.
pub const AUTO_ROW_H: f32 = 22.0;

/// Colore di fondo del menu Modalità automazione dell'intestazione (manuale, «Mostrare le curve
/// di automazione»): grigio = Off, senape = Touch, arancione = Latch, viola = Write; in Read
/// testo verde su grigio senza dati di automazione, testo bianco su verde con dati.
pub fn header_mode_colors(mode: AutoMode, has_data: bool) -> (Color32, Color32) {
    let gray = Color32::from_gray(0x80);
    match mode {
        AutoMode::Off => (gray, Color32::WHITE),
        AutoMode::Read if has_data => (Color32::from_rgb(0x4c, 0xa8, 0x5a), Color32::WHITE),
        AutoMode::Read => (gray, theme::AUTO_READ_TEXT),
        AutoMode::Touch => (Color32::from_rgb(0xc9, 0xa2, 0x3c), Color32::BLACK),
        AutoMode::Latch => (Color32::from_rgb(0xe8, 0x8a, 0x34), Color32::BLACK),
        AutoMode::Write => (Color32::from_rgb(0x9a, 0x6a, 0xd8), Color32::BLACK),
    }
}

/// Rettangoli dei controlli di automazione dentro l'intestazione `rect` (alta quanto la riga
/// della traccia): pulsante Automazione, menu Modalità, menu Parametro. Stanno nella riga in
/// fondo, allineati al nome della traccia (x +71 come nome e pulsanti M S) e al bordo destro
/// dei controlli, senza uscire dal riquadro dell'intestazione.
pub fn header_rects(rect: Rect) -> [Rect; 3] {
    let h = 18.0;
    let top = rect.bottom() - AUTO_ROW_H + 1.0;
    let left = (rect.left() + 71.0).min(rect.right() - 120.0).max(rect.left() + 4.0);
    let right = rect.right() - 6.0;
    let b = Rect::from_min_size(pos2(left, top), vec2(20.0, h));
    let m = Rect::from_min_size(pos2(b.right() + 3.0, top), vec2(44.0, h));
    let p = Rect::from_min_max(pos2(m.right() + 3.0, top), pos2(right.max(m.right() + 24.0), top + h));
    [b, m, p]
}

fn chevron(p: &egui::Painter, c: Pos2, col: Color32) {
    let s = Stroke::new(1.2, col);
    p.line_segment([pos2(c.x - 3.0, c.y - 1.5), pos2(c.x, c.y + 1.5)], s);
    p.line_segment([pos2(c.x, c.y + 1.5), pos2(c.x + 3.0, c.y - 1.5)], s);
}

pub fn header_controls(app: &mut SonoraApp, ui: &mut Ui, i: usize, rect: Rect) {
    header_controls_in(app, ui, i, header_rects(rect), rect);
}

/// Controlli di automazione (pulsante Automazione, Modalità, Parametro) nei rettangoli dati,
/// disegnati dentro `clip` (intestazione della traccia o inspector della Partitura).
pub fn header_controls_in(app: &mut SonoraApp, ui: &mut Ui, i: usize, rects: [Rect; 3], clip: Rect) {
    let [br, mr, pr] = rects;
    let rect = clip;
    let t = &app.project.tracks[i];
    let tid = t.id;
    let mode = t.auto_mode;
    let param = t.auto_show.unwrap_or(AutoParam::Volume);
    let pname = param_name(app, t, param);
    let reg = t.auto_region;
    let has_data = t.lane(param).is_some_and(|l| !l.points.is_empty()) || t.regions.iter().any(|r| r.automation.iter().any(|l| l.param == param && !l.points.is_empty()));
    let muted = t.auto_muted.contains(&param);
    let painter = ui.painter_at(rect);
    let font = FontId::proportional(11.0);
    // Pulsante Automazione: passa fra automazione della traccia e delle regioni.
    let bresp = ui.interact(br, Id::unique(("auto_btn", tid)), Sense::click()).on_hover_text(tx("Automazione della traccia o della regione", "Track or region automation"));
    let bfill = if bresp.hovered() { Color32::from_gray(0x90) } else { Color32::from_gray(0x80) };
    painter.rect_filled(br, CornerRadius::same(3), bfill);
    {
        // Icona: curva con due punti; in modo Regione la curva sta dentro un riquadro.
        let c = br.center();
        let col = if reg { theme::ACCENT } else { Color32::WHITE };
        if reg {
            painter.rect_stroke(Rect::from_center_size(c, vec2(14.0, 11.0)), CornerRadius::same(2), Stroke::new(1.0, col), StrokeKind::Inside);
        }
        let pts = [pos2(c.x - 6.0, c.y + 3.0), pos2(c.x - 1.5, c.y - 3.0), pos2(c.x + 2.0, c.y + 1.0), pos2(c.x + 6.0, c.y - 2.5)];
        painter.add(egui::Shape::line(pts.to_vec(), Stroke::new(1.2, col)));
        painter.circle_filled(pts[1], 1.6, col);
        painter.circle_filled(pts[2], 1.6, col);
    }
    if bresp.clicked() {
        app.project.tracks[i].auto_region = !reg;
    }
    // Menu Modalità automazione.
    let t0 = &app.project.tracks[i];
    let prefix = if t0.auto_relative && matches!(mode, AutoMode::Touch | AutoMode::Latch | AutoMode::Write) { "R-" } else if t0.auto_trim && matches!(mode, AutoMode::Touch | AutoMode::Latch) { "T-" } else { "" };
    let mlabel = format!("{prefix}{}", mode.label());
    let mresp = ui.interact(mr, Id::unique(("auto_mode", tid)), Sense::click()).on_hover_text(tx("Modalità automazione", "Automation Mode"));
    let (mfill, mtext) = header_mode_colors(mode, has_data);
    painter.rect_filled(mr, CornerRadius::same(3), if mresp.hovered() { theme::mix(mfill, Color32::WHITE, 0.12) } else { mfill });
    painter.with_clip_rect(mr.shrink(1.0)).text(pos2(mr.left() + 5.0, mr.center().y), Align2::LEFT_CENTER, mlabel, font.clone(), mtext);
    chevron(&painter, pos2(mr.right() - 7.0, mr.center().y), mtext);
    egui::Popup::menu(&mresp).show(|ui| {
        for m in AutoMode::ALL {
            if crate::theme::menu_check(ui, true, mode == m, m.label()).clicked() {
                app.project.tracks[i].auto_mode = m;
                ui.close();
            }
        }
        ui.separator();
        if crate::theme::menu_check(ui, true, app.project.auto_rec_midi, tx("Registra automazione con regioni MIDI", "Record Automation with MIDI Regions")).clicked() {
            app.project.auto_rec_midi = !app.project.auto_rec_midi;
        }
        ui.separator();
        let trim = app.project.tracks[i].auto_trim;
        if crate::theme::menu_check(ui, true, trim, tx("Taglia", "Trim")).clicked() {
            app.project.tracks[i].auto_trim = !trim;
        }
        let rel = app.project.tracks[i].auto_relative;
        if crate::theme::menu_check(ui, true, rel, tx("Relativa", "Relative")).clicked() {
            app.project.tracks[i].auto_relative = !rel;
        }
    });
    // Menu Parametro di automazione, con il pulsante On/Off che compare passandoci sopra.
    let presp = ui.interact(pr, Id::unique(("auto_param", tid)), Sense::click()).on_hover_text(tx("Parametro di automazione", "Automation Parameter"));
    let hover = ui.rect_contains_pointer(pr);
    painter.rect_filled(pr, CornerRadius::same(3), if presp.hovered() { Color32::from_gray(0x90) } else { Color32::from_gray(0x80) });
    let onoff = Rect::from_min_size(pr.min + vec2(2.0, 2.0), vec2(14.0, 14.0));
    let show_onoff = hover || muted;
    let tleft = if show_onoff { onoff.right() + 4.0 } else { pr.left() + 6.0 };
    let tcol = if muted { Color32::from_gray(0xb8) } else { Color32::WHITE };
    painter.with_clip_rect(Rect::from_min_max(pr.min, pos2(pr.right() - 13.0, pr.bottom()))).text(pos2(tleft, pr.center().y), Align2::LEFT_CENTER, pname, font, tcol);
    chevron(&painter, pos2(pr.right() - 7.0, pr.center().y), Color32::WHITE);
    let mut toggled = false;
    if show_onoff {
        let oresp = ui.interact(onoff, Id::unique(("auto_onoff", tid)), Sense::click()).on_hover_text(tx("Attiva/disattiva la curva di automazione", "Turn automation curve on/off"));
        let c = onoff.center();
        let col = if muted { Color32::from_gray(0x50) } else { theme::ACCENT };
        painter.circle_filled(c, 6.5, if muted { Color32::from_gray(0xa0) } else { Color32::from_gray(0x3a) });
        let s = Stroke::new(1.3, col);
        // Simbolo di accensione disegnato: arco aperto in alto e trattino verticale.
        let pts: Vec<Pos2> = (0..=20).map(|k| {
            // Da −55° a 215° (0° = destra, y verso il basso): apertura di 70° in alto.
            let a = (-55.0f32 + 270.0 * k as f32 / 20.0).to_radians();
            pos2(c.x + 3.6 * a.cos(), c.y + 3.6 * a.sin())
        }).collect();
        painter.add(egui::Shape::line(pts, s));
        painter.line_segment([pos2(c.x, c.y - 4.3), pos2(c.x, c.y - 0.5)], s);
        if oresp.clicked() {
            toggled = true;
            let t = &mut app.project.tracks[i];
            if let Some(k) = t.auto_muted.iter().position(|p| *p == param) {
                t.auto_muted.remove(k);
            } else {
                t.auto_muted.push(param);
            }
        }
    }
    if !toggled {
        egui::Popup::menu(&presp).show(|ui| param_menu(app, ui, i));
    }
}

/// Trascinamento nella corsia di automazione.
#[derive(Clone, Debug, PartialEq)]
pub enum AutoDrag {
    /// Punti spostati: (tick e valore originali) e posizione del clic.
    /// `rest`: gli altri punti della corsia all'inizio del trascinamento (i punti spostati si
    /// rimettono ogni fotogramma fra questi, senza lasciare copie nelle posizioni intermedie).
    Points { track: u64, param: AutoParam, orig: Vec<AutoPoint>, rest: Vec<AutoPoint>, press: Pos2 },
    /// Riquadro di selezione.
    Select { track: u64, start: Pos2 },
    /// Curvatura di un tratto (strumento Automation Curve): valore iniziale.
    Curve { track: u64, orig: f32 },
}

/// Curva di automazione sopra le regioni della traccia, con modifica dei punti.
pub fn lane(app: &mut SonoraApp, ui: &mut Ui, i: usize, lane: Rect, view: View) {
    if app.project.tracks[i].auto_region {
        region_lane(app, ui, i, lane, view);
        return;
    }
    let t = app.project.tracks[i].clone();
    let tid = t.id;
    let param = t.auto_show.unwrap_or(AutoParam::Volume);
    let area = lane.shrink2(vec2(0.0, 3.0));
    let painter = ui.painter_at(lane);
    painter.rect_filled(lane, 0.0, Color32::from_black_alpha(90));
    let col = match param {
        AutoParam::Volume => Color32::from_rgb(0x6c, 0xd8, 0x6c),
        AutoParam::Pan => Color32::from_rgb(0x6c, 0xb8, 0xf0),
        AutoParam::Mute => Color32::from_rgb(0xf0, 0x7a, 0x6c),
        AutoParam::Send(_) => Color32::from_rgb(0x6c, 0xd8, 0xd8),
        _ => Color32::from_rgb(0xe8, 0xc0, 0x5c),
    };
    // Curva silenziata con il pulsante On/Off: grigia (manuale).
    let col = if t.auto_muted.contains(&param) { Color32::from_gray(0x8a) } else { col };
    let y_of = |v: f32| area.bottom() - frac_of(&t, param, v) * area.height();
    let v_of = |y: f32| value_of(&t, param, (area.bottom() - y) / area.height());
    let points: Vec<AutoPoint> = t.lane(param).map(|l| l.points.clone()).unwrap_or_default();
    let cur = current_value(app, &t, param);
    // Linea: piatta al valore del controllo se la corsia è vuota.
    if points.is_empty() {
        let y = y_of(cur);
        painter.line_segment([pos2(lane.left(), y), pos2(lane.right(), y)], Stroke::new(1.0, col.gamma_multiply(0.45)));
    } else {
        let mut line = Vec::with_capacity(points.len() * 2 + 2);
        line.push(pos2(lane.left(), y_of(points[0].value)));
        for (k, p) in points.iter().enumerate() {
            let x = view.x(p.tick as f64);
            if k > 0 {
                let a = points[k - 1];
                if param == AutoParam::Mute || a.step {
                    // Mute e tratti a gradino.
                    line.push(pos2(x, y_of(a.value)));
                } else if a.curve.abs() > 1e-4 {
                    // Tratto curvo (strumento Automation Curve).
                    let x0 = view.x(a.tick as f64);
                    for j in 1..24 {
                        let f = j as f32 / 24.0;
                        let v = a.value + (p.value - a.value) * engine::curve_shape(f, a.curve);
                        line.push(pos2(x0 + (x - x0) * f, y_of(v)));
                    }
                }
            }
            line.push(pos2(x, y_of(p.value)));
        }
        line.push(pos2(lane.right(), y_of(points.last().unwrap().value)));
        painter.add(Shape::line(line, Stroke::new(1.6, col)));
        for p in &points {
            let c = pos2(view.x(p.tick as f64), y_of(p.value));
            if !lane.expand(4.0).contains(c) {
                continue;
            }
            let sel = app.auto_sel.iter().any(|s| s.0 == tid && s.1 == param && s.2 == p.tick);
            painter.circle_filled(c, if sel { 4.0 } else { 3.0 }, if sel { Color32::WHITE } else { col });
        }
    }
    painter.text(lane.left_bottom() + vec2(6.0, -3.0), Align2::LEFT_BOTTOM, param_name(app, &t, param), FontId::proportional(10.0), col.gamma_multiply(0.9));

    let resp = ui.interact(lane, Id::unique(("autolane", tid)), Sense::click_and_drag());
    let hit = |p: Pos2| points.iter().position(|q| (pos2(view.x(q.tick as f64), y_of(q.value)) - p).length() < 6.0);
    if let Some(h) = resp.hover_pos() {
        if hit(h).is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        } else {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
        // Valore sotto il puntatore.
        painter.text(h + vec2(10.0, -14.0), Align2::LEFT_BOTTOM, value_text(app, &t, param, v_of(h.y)), FontId::proportional(10.5), Color32::WHITE);
    }
    // Relativa: la curva risultante (primaria + secondaria) disegnata più chiara sopra la primaria.
    if let (Some(rel), Some(prim)) = (t.auto_rel.iter().find(|l| l.param == param), t.lane(param)) {
        if !rel.points.is_empty() {
            let n = 120;
            let pts: Vec<Pos2> = (0..=n)
                .filter_map(|k| {
                    let x = lane.left() + lane.width() * k as f32 / n as f32;
                    let tk = view.tick(x).max(0.0);
                    let v = prim.value_at(tk)? + rel.value_at(tk).unwrap_or(0.0);
                    Some(pos2(x, y_of(v)))
                })
                .collect();
            painter.add(egui::Shape::line(pts, Stroke::new(1.2, Color32::from_rgb(0xf0, 0xe0, 0x90))));
        }
    }
    let shift = ui.input(|i| i.modifiers.shift);
    let snap = |app: &SonoraApp, x: f32| -> u64 {
        let tick = view.tick(x).max(0.0);
        // Allinea ▸ Allinea automazione (Attivo, valore e scarto); Ctrl inverte l'allineamento.
        let g = crate::snap::len(&app.project, app.tstep(view.ppt), tick as u64).max(1);
        let on = app.snap.auto_on != ui.input(|i| i.modifiers.command);
        if on {
            let mut a = app.snap;
            a.auto_on = true;
            crate::snap::snap_automation(&a, tick, g)
        } else {
            tick as u64
        }
    };
    // Segmento sotto il puntatore: indice del punto da cui parte.
    let seg_at = |x: f32| -> Option<usize> {
        let tick = view.tick(x);
        let k = points.partition_point(|q| (q.tick as f64) <= tick);
        (k > 0 && k < points.len()).then(|| k - 1)
    };
    let (alt, cmd) = ui.input(|i| (i.modifiers.alt, i.modifiers.command));
    let curve_tool = app.tool == crate::app::Tool::AutoCurve || (app.tool == crate::app::Tool::Pointer && cmd && shift);
    // Strumento Automation Curve: Alt+clic su un tratto = gradino; trascinare = curvare.
    if curve_tool && resp.clicked() && alt {
        if let Some(k) = resp.interact_pointer_pos().and_then(|p| seg_at(p.x)) {
            let l = app.project.tracks[i].lane_mut(param);
            l.points[k].step = !l.points[k].step;
        }
        return;
    }
    if curve_tool && (resp.dragged() || resp.drag_started()) {
        if let (Some(press), Some(cur)) = (ui.input(|i| i.pointer.press_origin()), resp.interact_pointer_pos()) {
            if hit(press).is_none() {
                if let Some(k) = seg_at(press.x) {
                    let rising = points[k + 1].value >= points[k].value;
                    let dy = (cur.y - press.y) / area.height();
                    let mut c = if rising { dy * 2.0 } else { -dy * 2.0 };
                    if resp.drag_started() {
                        app.auto_drag = Some(AutoDrag::Curve { track: tid, orig: points[k].curve });
                    }
                    if let Some(AutoDrag::Curve { orig, .. }) = app.auto_drag.clone() {
                        c = (orig + c).clamp(-1.0, 1.0);
                    }
                    let l = app.project.tracks[i].lane_mut(param);
                    l.points[k].curve = c;
                    l.points[k].step = false;
                }
            }
        }
        if resp.drag_stopped() {
            app.auto_drag = None;
        }
        return;
    }
    // Strumento Matita: disegna la curva trascinando.
    if app.tool == crate::app::Tool::Pencil && resp.dragged() {
        if let (Some(cur), Some(prev)) = (resp.interact_pointer_pos(), resp.interact_pointer_pos().map(|c| c - resp.drag_delta())) {
            let (a, b) = (view.tick(prev.x).max(0.0) as u64, view.tick(cur.x).max(0.0) as u64);
            let v = v_of(cur.y);
            let l = app.project.tracks[i].lane_mut(param);
            l.write(a.min(b), a.max(b) + 1, v);
            if app.project.tracks[i].auto_mode == AutoMode::Off {
                app.project.tracks[i].auto_mode = AutoMode::Read;
            }
        }
        return;
    }
    // Strumento Automation Select: clic sul vuoto non crea punti, il trascinamento seleziona.
    let select_tool = app.tool == crate::app::Tool::AutoSelect;
    // Puntatore sulla curva (entro 4 pt dalla linea disegnata).
    let lane_now = t.lane(param).cloned();
    let on_curve = |p: Pos2| -> bool { lane_now.as_ref().and_then(|l| l.value_at(view.tick(p.x))).is_some_and(|v| (y_of(v) - p.y).abs() <= 4.0) };
    if resp.clicked() {
        app.selected_track = Some(tid);
        if let Some(p) = resp.interact_pointer_pos() {
            match hit(p) {
                Some(k) => {
                    let tick = points[k].tick;
                    if shift {
                        if let Some(j) = app.auto_sel.iter().position(|s| s.0 == tid && s.1 == param && s.2 == tick) {
                            app.auto_sel.remove(j);
                        } else {
                            app.auto_sel.push((tid, param, tick));
                        }
                    } else {
                        app.auto_sel = vec![(tid, param, tick)];
                    }
                }
                None if select_tool => {
                    if !shift {
                        app.auto_sel.retain(|s| s.0 != tid);
                    }
                }
                None if !points.is_empty() && !on_curve(p) && app.tool != crate::app::Tool::Pencil => {
                    // Manuale: un clic sullo sfondo della corsia deseleziona tutti i punti (i
                    // punti nuovi si creano cliccando sulla curva o con un doppio clic).
                    if !shift {
                        app.auto_sel.retain(|s| s.0 != tid);
                    }
                }
                None if points.is_empty() && app.tool != crate::app::Tool::Pencil => {
                    // Curva vuota: il primo clic crea un punto all'inizio del progetto con il
                    // valore attuale del controllo (manuale).
                    let l = app.project.tracks[i].lane_mut(param);
                    l.points.insert(0, AutoPoint::new(0, cur));
                    app.auto_sel = vec![(tid, param, 0)];
                    if app.project.tracks[i].auto_mode == AutoMode::Off {
                        app.project.tracks[i].auto_mode = AutoMode::Read;
                    }
                }
                None => {
                    // Clic sulla curva (o con la Matita): nuovo punto nel punto cliccato.
                    let tick = snap(app, p.x);
                    let v = v_of(p.y);
                    let l = app.project.tracks[i].lane_mut(param);
                    l.points.retain(|q| q.tick != tick);
                    let at = l.points.partition_point(|q| q.tick < tick);
                    l.points.insert(at, AutoPoint::new(tick, v));
                    app.auto_sel = vec![(tid, param, tick)];
                    // Con la prima curva la traccia legge l'automazione.
                    if app.project.tracks[i].auto_mode == AutoMode::Off {
                        app.project.tracks[i].auto_mode = AutoMode::Read;
                    }
                }
            }
        }
    }
    if resp.double_clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            match hit(p) {
                Some(k) => {
                    let tick = points[k].tick;
                    app.project.tracks[i].lane_mut(param).points.retain(|q| q.tick != tick);
                    app.auto_sel.clear();
                }
                // Manuale: doppio clic in un'area vuota della corsia = nuovo punto lì.
                None if !select_tool && !points.is_empty() && !on_curve(p) => {
                    let tick = snap(app, p.x);
                    let v = v_of(p.y);
                    let l = app.project.tracks[i].lane_mut(param);
                    l.points.retain(|q| q.tick != tick);
                    let at = l.points.partition_point(|q| q.tick < tick);
                    l.points.insert(at, AutoPoint::new(tick, v));
                    app.auto_sel = vec![(tid, param, tick)];
                }
                None => {}
            }
        }
    }
    if resp.drag_started() {
        if let Some(press) = ui.input(|i| i.pointer.press_origin()) {
            match hit(press) {
                Some(k) => {
                    let tick = points[k].tick;
                    if !app.auto_sel.iter().any(|s| s.0 == tid && s.1 == param && s.2 == tick) {
                        app.auto_sel = vec![(tid, param, tick)];
                    }
                    let is_sel = |q: &AutoPoint| app.auto_sel.iter().any(|s| s.0 == tid && s.1 == param && s.2 == q.tick);
                    let orig: Vec<AutoPoint> = points.iter().filter(|q| is_sel(q)).copied().collect();
                    let rest: Vec<AutoPoint> = points.iter().filter(|q| !is_sel(q)).copied().collect();
                    app.auto_drag = Some(AutoDrag::Points { track: tid, param, orig, rest, press });
                }
                None => app.auto_drag = Some(AutoDrag::Select { track: tid, start: press }),
            }
        }
    }
    if resp.dragged() {
        if let (Some(drag), Some(cur)) = (app.auto_drag.clone(), resp.interact_pointer_pos()) {
            match drag {
                AutoDrag::Points { track, param: dp, orig, rest, press } if track == tid && dp == param => {
                    let dt = ((cur.x - press.x) / view.ppt) as i64;
                    let df = (press.y - cur.y) / area.height();
                    let others = rest;
                    let mut moved: Vec<AutoPoint> = orig
                        .iter()
                        .map(|o| {
                            let f = frac_of(&t, param, o.value) + df;
                            AutoPoint { tick: (o.tick as i64 + dt).max(0) as u64, value: value_of(&t, param, f), ..*o }
                        })
                        .collect();
                    // Un punto non scavalca i vicini non selezionati.
                    for m in &mut moved {
                        while others.iter().any(|q| q.tick == m.tick) {
                            m.tick += 1;
                        }
                    }
                    let mut all = others;
                    all.extend(moved.iter().copied());
                    all.sort_by_key(|q| q.tick);
                    app.project.tracks[i].lane_mut(param).points = all;
                    app.auto_sel = moved.iter().map(|m| (tid, param, m.tick)).collect();
                    if let Some(m) = moved.first() {
                        painter.text(cur + vec2(10.0, -14.0), Align2::LEFT_BOTTOM, value_text(app, &t, param, m.value), FontId::proportional(10.5), Color32::WHITE);
                    }
                }
                AutoDrag::Select { track, start } if track == tid => {
                    let r = Rect::from_two_pos(start, cur);
                    ui.painter().rect_filled(r, 0.0, theme::ACCENT.gamma_multiply(0.12));
                    ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
                    if !shift {
                        app.auto_sel.retain(|s| !(s.0 == tid && s.1 == param));
                    }
                    for q in &points {
                        let c = pos2(view.x(q.tick as f64), y_of(q.value));
                        if r.contains(c) && !app.auto_sel.iter().any(|s| s.0 == tid && s.1 == param && s.2 == q.tick) {
                            app.auto_sel.push((tid, param, q.tick));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if resp.drag_stopped() {
        app.auto_drag = None;
    }
    resp.context_menu(|ui| {
        if crate::theme::btn(ui, tx("Elimina i punti selezionati", "Delete Selected Points")).clicked() {
            delete_selected(app);
            ui.close();
        }
        if crate::theme::btn(ui, tx("Elimina l'automazione visibile", "Delete Visible Automation on Selected Track")).clicked() {
            app.project.tracks[i].automation.retain(|l| l.param != param);
            ui.close();
        }
        if crate::theme::btn(ui, tx("Elimina tutta l'automazione della traccia", "Delete All Automation on Selected Track")).clicked() {
            app.project.tracks[i].automation.clear();
            ui.close();
        }
        if crate::theme::btn(ui, tx("Semplifica (togli punti superflui)", "Thin Automation Data")).clicked() {
            app.project.tracks[i].lane_mut(param).thin(0.01);
            ui.close();
        }
    });
}

/// Elimina i punti di automazione selezionati. Restituisce false se non ce n'erano.
pub fn delete_selected(app: &mut SonoraApp) -> bool {
    if app.auto_sel.is_empty() {
        return false;
    }
    let sel = std::mem::take(&mut app.auto_sel);
    for (tid, p, tick) in sel {
        if let Some(t) = app.project.track_mut(tid) {
            if let Some(l) = t.automation.iter_mut().find(|l| l.param == p) {
                l.points.retain(|q| q.tick != tick);
            }
        }
    }
    true
}

/// Parametri che la traccia sta scrivendo in questo momento (per la registrazione).
pub(crate) fn changed_params(before: &Track, now: &Track) -> Vec<AutoParam> {
    let mut v = Vec::new();
    for p in [AutoParam::Volume, AutoParam::Pan, AutoParam::Mute] {
        if before.param_value(p) != now.param_value(p) {
            v.push(p);
        }
    }
    for s in &now.sends {
        let p = AutoParam::Send(s.bus);
        if before.param_value(p) != Some(s.level_db) {
            v.push(p);
        }
    }
    for k in 0..engine::builtin_params(&now.instrument).len() as u8 {
        let p = AutoParam::Builtin(k);
        if before.param_value(p) != now.param_value(p) {
            v.push(p);
        }
    }
    for k in 0..engine::FX_PARAMS.len() as u8 {
        let p = AutoParam::Fx(k);
        if before.param_value(p) != now.param_value(p) {
            v.push(p);
        }
    }
    for (slot, fx) in now.sfx.iter().enumerate() {
        for k in 0..engine::audiofx::AudioFx::params(fx.kind()).len() as u8 {
            let p = AutoParam::Sfx { slot: slot as u8, param: k };
            if before.param_value(p) != now.param_value(p) {
                v.push(p);
            }
        }
    }
    v.extend(crate::surpan::changed_params(before, now));
    v
}

/// Lettura: i controlli seguono la curva (in riproduzione o quando il cursore si sposta).
pub fn apply_read(app: &mut SonoraApp) {
    let pos = app.position().max(0.0);
    let playing = app.playing();
    if !playing && (pos - app.auto_read_pos).abs() < 0.5 {
        return;
    }
    app.auto_read_pos = pos;
    let active = app.auto_active();
    let mut plugin_vals: Vec<(u64, u32, f64)> = Vec::new();
    for k in 0..app.project.tracks.len() {
        let t = &app.project.tracks[k];
        if !t.auto_mode.reads() || t.automation.is_empty() {
            continue;
        }
        let tid = t.id;
        let lanes: Vec<(AutoParam, f32)> = t.automation.iter().filter(|l| !active.contains(&(tid, l.param))).filter_map(|l| l.value_at(pos).map(|v| (l.param, v))).collect();
        for (p, v) in lanes {
            match p {
                AutoParam::Plugin { uid, id } => plugin_vals.push((uid, id, v as f64)),
                _ => {
                    // Arrotondato come i controlli (2 decimali), così non sembrano mossi.
                    let v = (v * 100.0).round() / 100.0;
                    // Anche la copia già inviata al motore: non serve rimandare il progetto.
                    let same = app.project.tracks[k].param_value(p) == app.sent_param(tid, p);
                    app.project.tracks[k].set_param_value(p, v);
                    if same {
                        app.set_sent_param(tid, p, v);
                    }
                }
            }
        }
    }
    for (uid, id, v) in plugin_vals {
        app.plugins.show_value(uid, id, v);
    }
    if let Some(v) = app.project.master_automation.as_ref().and_then(|l| l.value_at(pos)) {
        app.project.master_volume_db = v;
        app.set_sent_master(v);
    }
    // Canale Master: il fader segue l'automazione in Read (il motore la legge da sé).
    if app.project.final_auto_read {
        if let Some(v) = app.project.final_automation.as_ref().and_then(|l| l.value_at(pos)) {
            app.project.final_db = v;
        }
    }
}

/// Scrittura (Touch, Latch, Write) durante la riproduzione.
pub fn record(app: &mut SonoraApp, ctx: &egui::Context, before: &Project) {
    let playing = app.playing();
    let pointer_down = ctx.input(|i| i.pointer.any_down());
    if !playing {
        crate::ctlsurf::take_moved(app);
        app.auto_touch.clear();
        app.auto_latch.clear();
        app.auto_last.clear();
        app.auto_orig.clear();
        app.auto_trim_ref.clear();
        app.sync_overrides();
        return;
    }
    let pos = app.position().max(0.0) as u64;
    // Parametri dei plug-in mossi dall'utente.
    let edits = app.plugins.take_edits();
    let touched_plugins = app.plugins.touched();
    // Fase 20: fader e V-Pot mossi o toccati sulle superfici di controllo.
    let surf_moved = crate::ctlsurf::take_moved(app);
    let surf_held = crate::ctlsurf::held_params(app);
    for k in 0..app.project.tracks.len() {
        let t = &app.project.tracks[k];
        let mode = t.auto_mode;
        if !matches!(mode, AutoMode::Touch | AutoMode::Latch | AutoMode::Write) {
            continue;
        }
        let tid = t.id;
        let Some(old) = before.tracks.iter().find(|x| x.id == tid) else { continue };
        // Un tocco inizia solo da un'azione dell'utente (mouse o tastiera), non da arrotondamenti dei controlli.
        let user = pointer_down || ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
        let mut now: Vec<AutoParam> = if user { changed_params(old, t) } else { Vec::new() };
        let uids: Vec<u64> = track_plugins(t).into_iter().map(|(u, _)| u).collect();
        for (uid, id, _) in &edits {
            if uids.contains(uid) {
                now.push(AutoParam::Plugin { uid: *uid, id: *id });
            }
        }
        for (uid, id) in &touched_plugins {
            if uids.contains(uid) {
                now.push(AutoParam::Plugin { uid: *uid, id: *id });
            }
        }
        for (t, p) in &surf_moved {
            if *t == tid && !now.contains(p) {
                now.push(*p);
            }
        }
        // Impostazioni ▸ Automazione ▸ Scrivi l'automazione per (Volume, Pan, Mute, Mandata, Plug-in).
        let wf = app.prefs.write_for;
        now.retain(|p| match p {
            AutoParam::Volume => wf[0],
            AutoParam::Pan => wf[1],
            AutoParam::Mute => wf[2],
            AutoParam::Send(_) => wf[3],
            AutoParam::Plugin { .. } => wf[4],
            _ => true,
        });
        for p in now {
            if !app.auto_touch.contains(&(tid, p)) {
                app.auto_touch.push((tid, p));
                // Curva originale: al rilascio (Touch) si torna a seguirla.
                let orig = app.project.tracks[k].lane(p).cloned();
                app.auto_orig.retain(|x| x.0 != (tid, p));
                if let Some(o) = orig {
                    app.auto_orig.push(((tid, p), o));
                }
                // Inizio del tocco: il punto di partenza segue la curva esistente.
                let t = &mut app.project.tracks[k];
                let l = t.lane_mut(p);
                if let Some(v) = l.value_at(pos as f64) {
                    if pos > 0 {
                        l.write(pos.saturating_sub(2), pos.saturating_sub(1), v);
                    }
                }
            }
        }
        if mode == AutoMode::Write {
            // Write: volume, pan e mute (e le corsie esistenti) vengono riscritti dal cursore.
            let mut ps = vec![AutoParam::Volume, AutoParam::Pan, AutoParam::Mute];
            ps.extend(app.project.tracks[k].automation.iter().map(|l| l.param));
            for p in ps {
                if !app.auto_touch.contains(&(tid, p)) {
                    app.auto_touch.push((tid, p));
                }
            }
        }
    }
    // Fine del tocco: in Touch si torna alla curva, in Latch si continua a scrivere fino allo stop.
    if !pointer_down {
        let plugin_held: Vec<(u64, u32)> = touched_plugins;
        let ended: Vec<(u64, AutoParam)> = app
            .auto_touch
            .iter()
            .copied()
            .filter(|(t, p)| {
                let mode = app.project.track(*t).map(|t| t.auto_mode).unwrap_or(AutoMode::Off);
                let held = matches!(p, AutoParam::Plugin { uid, id } if plugin_held.contains(&(*uid, *id))) || surf_held.contains(&(*t, *p));
                mode != AutoMode::Write && !held
            })
            .collect();
        for e in ended {
            app.auto_touch.retain(|x| *x != e);
            app.auto_last.retain(|x| x.0 != e);
            // Touch: ritorno alla curva originale in 200 ms (come il "ramp time" di Logic).
            let orig = app.auto_orig.iter().position(|x| x.0 == e).map(|i| app.auto_orig.remove(i).1);
            let is_touch = app.project.track(e.0).is_some_and(|t| t.auto_mode == AutoMode::Touch);
            if let (true, Some(o)) = (is_touch, orig) {
                let ramp = (0.2 * app.project.bpm_at(pos) / 60.0 * PPQ as f64) as u64;
                let to = pos + ramp.max(1);
                if let Some(v) = o.value_at(to as f64) {
                    if let Some(t) = app.project.track_mut(e.0) {
                        let l = t.lane_mut(e.1);
                        l.points.retain(|q| q.tick <= pos || q.tick > to);
                        let at = l.points.partition_point(|q| q.tick < to);
                        l.points.insert(at, AutoPoint::new(to, v));
                    }
                }
            }
            if app.project.track(e.0).is_some_and(|t| t.auto_mode == AutoMode::Latch) && !app.auto_latch.contains(&e) {
                app.auto_latch.push(e);
            }
        }
    }
    // Scrittura dei valori correnti.
    let writing: Vec<(u64, AutoParam)> = app.auto_touch.iter().chain(app.auto_latch.iter()).copied().collect();
    for (tid, p) in writing {
        let Some(k) = app.project.tracks.iter().position(|t| t.id == tid) else { continue };
        let mut v = current_value(app, &app.project.tracks[k], p);
        let trim_param = matches!(p, AutoParam::Volume | AutoParam::Pan | AutoParam::Send(_));
        // Relativa (Touch, Latch, Write; volume, pan e mandate): lo scostamento va nella curva
        // secondaria, che si somma alla primaria.
        if app.project.tracks[k].auto_relative && trim_param {
            let base = app.project.tracks[k].lane(p).and_then(|l| l.value_at(pos as f64));
            if let Some(b) = base {
                let from = app.auto_last.iter().find(|x| x.0 == (tid, p)).map(|x| x.1).unwrap_or(pos);
                let from = if from > pos { pos } else { from };
                let t = &mut app.project.tracks[k];
                let lane = match t.auto_rel.iter().position(|l| l.param == p) {
                    Some(i) => &mut t.auto_rel[i],
                    None => {
                        t.auto_rel.push(engine::AutoLane { param: p, points: Vec::new() });
                        t.auto_rel.last_mut().unwrap()
                    }
                };
                lane.write(from, pos, v - b);
                match app.auto_last.iter_mut().find(|x| x.0 == (tid, p)) {
                    Some(x) => x.1 = pos,
                    None => app.auto_last.push(((tid, p), pos)),
                }
                continue;
            }
        }
        // Taglia (Touch, Latch; volume, pan e mandate): sposta la curva esistente.
        if app.project.tracks[k].auto_trim && trim_param && app.project.tracks[k].auto_mode != AutoMode::Write {
            let orig = app.auto_orig.iter().find(|x| x.0 == (tid, p)).map(|x| x.1.clone());
            let start = app.auto_trim_ref.iter().find(|x| x.0 == (tid, p)).map(|x| x.1);
            let start = match start {
                Some(s) => s,
                None => {
                    app.auto_trim_ref.push(((tid, p), v));
                    v
                }
            };
            if let Some(o) = orig.and_then(|o| o.value_at(pos as f64)) {
                v = o + (v - start);
            }
        }
        let from = app.auto_last.iter().find(|x| x.0 == (tid, p)).map(|x| x.1).unwrap_or(pos);
        // Ciclo: il cursore è tornato indietro.
        let from = if from > pos { pos } else { from };
        app.project.tracks[k].lane_mut(p).write(from, pos, v);
        match app.auto_last.iter_mut().find(|x| x.0 == (tid, p)) {
            Some(x) => x.1 = pos,
            None => app.auto_last.push(((tid, p), pos)),
        }
    }
    app.sync_overrides();
}

// ------------------------------------------------------------------ Automation Event List

/// Automation Event List (Ctrl+Alt+E): la stessa interfaccia dell'Elenco eventi, con gli eventi
/// di automazione come Stato "F" (fader), Ch 1, Num (7 = volume, 10 = pan…), Val 0–127.
pub fn event_list(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_auto_event_list {
        return;
    }
    let Some(tid) = app.selected_track else {
        app.show_auto_event_list = false;
        return;
    };
    let Some(t) = app.project.track(tid).cloned() else {
        app.show_auto_event_list = false;
        return;
    };
    let p = app.project.clone();
    let num_of = |par: AutoParam, k: usize| -> u32 {
        match par {
            AutoParam::Volume => 7,
            AutoParam::Pan => 10,
            AutoParam::Mute => 50,
            AutoParam::Send(b) => 28 + b as u32,
            _ => 64 + k as u32,
        }
    };
    let mut rows: Vec<(u64, usize, usize)> = Vec::new();
    for (li, l) in t.automation.iter().enumerate() {
        for (pi, q) in l.points.iter().enumerate() {
            rows.push((q.tick, li, pi));
        }
    }
    rows.sort();
    let mut open = true;
    let mut edits: Vec<(usize, usize, Option<u64>, Option<f32>)> = Vec::new();
    let mut delete: Option<(usize, usize)> = None;
    egui::Window::new(engine::tf!("Automazione traccia Cartella principale:{}", "Track Automation Root Folder:{}", t.name)).open(&mut open).default_width(560.0).default_height(420.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            crate::theme::menu_btn(ui, tx("Modifica", "Edit"), |ui| {
                if crate::theme::btn(ui, tx("Elimina tutti gli eventi", "Delete All Events")).clicked() {
                    if let Some(tt) = app.project.track_mut(tid) {
                        tt.automation.clear();
                    }
                    ui.close();
                }
            });
            crate::theme::menu_btn(ui, tx("Funzioni", "Functions"), |ui| {
                ui.add_enabled(false, crate::theme::btnw(ui, tx("Quantizza eventi", "Quantize Events")));
            });
            crate::theme::menu_btn(ui, tx("Vista", "View"), |ui| {
                if crate::theme::sel_label(ui, app.win.ev_relative, tx("Posizione relativa", "Relative Position")).clicked() {
                    app.win.ev_relative = !app.win.ev_relative;
                }
            });
        });
        ui.separator();
        egui::ScrollArea::vertical().max_height(ui.available_height() - 24.0).show(ui, |ui| {
            egui::Grid::new("auto_ev").striped(true).num_columns(9).show(ui, |ui| {
                for h in ["L", "M", tx("Posizione", "Position"), tx("Stato", "Status"), "Ch", "Num", "Val", tx("Lunghezza/Info", "Length/Info"), ""] {
                    ui.label(RichText::new(h).size(11.0).color(theme::TEXT_DIM));
                }
                ui.end_row();
                for &(tick, li, pi) in &rows {
                    let l = &t.automation[li];
                    let q = l.points[pi];
                    ui.label("");
                    ui.label("");
                    let mut tk = tick;
                    let r = ui.add(egui::DragValue::new(&mut tk).speed(PPQ as f64 / 16.0).custom_formatter(|v, _| p.format_position(v.max(0.0) as u64)));
                    if r.changed() {
                        edits.push((li, pi, Some(tk), None));
                    }
                    ui.label("F");
                    ui.label("1");
                    ui.label(num_of(l.param, li).to_string());
                    // Valore 0–127: la frazione del parametro (per il volume 90 = 0 dB).
                    let f = frac_of(&t, l.param, q.value);
                    let mut v127 = (f * 127.0).round() as i32;
                    if ui.add(egui::DragValue::new(&mut v127).range(0..=127)).changed() {
                        edits.push((li, pi, None, Some(value_of(&t, l.param, v127 as f32 / 127.0))));
                    }
                    ui.label(param_name(app, &t, l.param));
                    if ui.small_button("×").clicked() {
                        delete = Some((li, pi));
                    }
                    ui.end_row();
                }
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(engine::tf!("{} eventi", "{} Events", rows.len())).color(theme::TEXT_DIM));
        });
    });
    if let Some(tt) = app.project.track_mut(tid) {
        for (li, pi, tk, v) in edits {
            if let Some(q) = tt.automation.get_mut(li).and_then(|l| l.points.get_mut(pi)) {
                if let Some(tk) = tk {
                    q.tick = tk;
                }
                if let Some(v) = v {
                    q.value = v;
                }
            }
            if let Some(l) = tt.automation.get_mut(li) {
                l.points.sort_by_key(|q| q.tick);
            }
        }
        if let Some((li, pi)) = delete {
            if let Some(l) = tt.automation.get_mut(li) {
                if pi < l.points.len() {
                    l.points.remove(pi);
                }
            }
        }
    }
    if !open {
        app.show_auto_event_list = false;
    }
}

/// Automazione di regione (pulsante Regione nell'intestazione): le curve dentro le regioni;
/// clic = nuovo punto nella regione sotto il puntatore.
fn region_lane(app: &mut SonoraApp, ui: &mut Ui, i: usize, lane: Rect, view: View) {
    let t = app.project.tracks[i].clone();
    let param = t.auto_show.unwrap_or(AutoParam::Volume);
    let area = lane.shrink2(vec2(0.0, 3.0));
    let painter = ui.painter_at(lane);
    painter.rect_filled(lane, 0.0, Color32::from_black_alpha(90));
    let col = Color32::from_rgb(0xe8, 0xc0, 0x5c);
    let y_of = |v: f32| area.bottom() - frac_of(&t, param, v) * area.height();
    for r in &t.regions {
        let x0 = view.x(r.start as f64);
        let x1 = view.x(r.end() as f64);
        painter.rect_stroke(Rect::from_min_max(pos2(x0, area.top()), pos2(x1, area.bottom())), 2.0, Stroke::new(1.0, Color32::from_white_alpha(30)), egui::StrokeKind::Inside);
        if let Some(l) = r.automation.iter().find(|l| l.param == param) {
            let pts: Vec<Pos2> = l.points.iter().filter(|p| p.tick <= r.length).map(|p| pos2(view.x((r.start + p.tick) as f64), y_of(p.value))).collect();
            if pts.len() > 1 {
                painter.add(egui::Shape::line(pts.clone(), Stroke::new(1.5, col)));
            }
            for q in pts {
                painter.circle_filled(q, 3.0, col);
            }
        }
    }
    let resp = ui.interact(lane, ui.scope_id().with(("region_auto", t.id)), Sense::click());
    if resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let tick = view.tick(p.x).max(0.0) as u64;
            let v = value_of(&t, param, (area.bottom() - p.y) / area.height());
            if let Some(r) = app.project.tracks[i].regions.iter_mut().find(|r| r.start <= tick && tick < r.end()) {
                let rel = tick - r.start;
                match r.automation.iter_mut().find(|l| l.param == param) {
                    Some(l) => {
                        l.points.push(AutoPoint::new(rel, v));
                        l.points.sort_by_key(|q| q.tick);
                    }
                    None => r.automation.push(engine::AutoLane { param, points: vec![AutoPoint::new(rel, v)] }),
                }
            }
        }
    }
}

#[cfg(test)]
mod drag_tests {
    use crate::timeline::View;
    use eframe::egui::{self, Event, PointerButton, Rect, pos2, vec2};
    use engine::{AutoParam, AutoPoint};

    fn frame(app: &mut crate::app::SonoraApp, ctx: &egui::Context, lane: Rect, view: View, events: Vec<Event>) {
        let inp = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 300.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(inp, |ui| super::lane(app, ui, 0, lane, view));
        out.textures_delta.clear();
    }

    /// Bug 28/11: trascinare un punto esistente lo sposta senza lasciare copie (prima ogni
    /// fotogramma lasciava un punto nella posizione intermedia). Il clic sullo sfondo deseleziona,
    /// il clic sulla curva aggiunge un punto (manuale, «Aggiungere punti di automazione»).
    #[test]
    fn trascinare_un_punto_lo_sposta_senza_crearne_altri() {
        let mut app = crate::menumodel::parity::base_app();
        app.show_automation = true;
        let lane = Rect::from_min_size(pos2(100.0, 50.0), vec2(600.0, 100.0));
        let view = View { left: 100.0, ppt: 0.25, scroll: 0.0 };
        {
            let l = app.project.tracks[0].lane_mut(AutoParam::Volume);
            l.points = vec![AutoPoint::new(0, 0.0), AutoPoint::new(800, -6.0), AutoPoint::new(1600, 0.0)];
        }
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, lane, view, Vec::new());
        // Posizione a schermo del punto centrale (tick 800).
        let t = app.project.tracks[0].clone();
        let area = lane.shrink2(vec2(0.0, 3.0));
        let y = area.bottom() - super::frac_of(&t, AutoParam::Volume, -6.0) * area.height();
        let p0 = pos2(view.x(800.0), y);
        frame(&mut app, &ctx, lane, view, vec![Event::PointerMoved(p0)]);
        frame(&mut app, &ctx, lane, view, vec![Event::PointerButton { pos: p0, button: PointerButton::Primary, pressed: true, modifiers: Default::default() }]);
        let mut p = p0;
        for _ in 0..12 {
            p += vec2(6.0, -2.0);
            frame(&mut app, &ctx, lane, view, vec![Event::PointerMoved(p)]);
        }
        frame(&mut app, &ctx, lane, view, vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Default::default() }]);
        frame(&mut app, &ctx, lane, view, Vec::new());
        let pts = &app.project.tracks[0].lane(AutoParam::Volume).unwrap().points;
        assert_eq!(pts.len(), 3, "il trascinamento non crea punti: {pts:?}");
        assert!(pts[1].tick > 800 && pts[1].value > -6.0, "il punto si è spostato: {:?}", pts[1]);
    }
}
