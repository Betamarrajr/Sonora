//! Fase 17 — Surround (interfaccia): Surround Panner / Surround Balancer / 3D Object Panner nel
//! channel strip, nell'intestazione della traccia e nelle finestre; formato d'ingresso e uscita
//! surround; misuratori multicanale e canale surround master; Assegnazioni I/O e ordine dei
//! misuratori; impostazioni surround del progetto e creazione di progetti surround.
//! (Finestra del plug-in Dolby Atmos ed effetti multicanale: `spatialui.rs`.)

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use engine::lang::tx;
use engine::surround::{self as sur, IoAssign, IoInit, MeterOrder, Spk, SrcKind, SurFx, SurInsert, SurroundFormat, TrackSurround};
use engine::{AutoParam, Output};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const GREEN: Color32 = Color32::from_rgb(0x52, 0xd2, 0x6a);
const BLUE: Color32 = Color32::from_rgb(0x4a, 0x9e, 0xff);
const ORANGE: Color32 = Color32::from_rgb(0xf0, 0x9a, 0x3a);
const FIELD_BG: Color32 = Color32::from_gray(26);

/// Impostazioni globali: Impostazioni ▸ Vista ▸ Mixer ▸ Ordine canali, Impostazioni ▸ Audio ▸
/// Assegnazioni I/O, panner predefinito (Salva come predefinito).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SurPrefs {
    pub meter_order: MeterOrder,
    pub io: IoAssign,
    pub default_panner: Option<TrackSurround>,
}

fn prefs_path() -> PathBuf {
    crate::settings::dir().join("surround.json")
}

/// Cartella dei preset del panner (come le impostazioni dei plug-in).
fn presets_dir() -> PathBuf {
    crate::settings::dir().join("Plug-In Settings").join("Surround Panner and 3D Object Panner")
}

/// Finestra di un panner: traccia fissa o collegata alla selezione (pulsante Link).
#[derive(Clone, Debug)]
pub struct PannerWin {
    pub id: u64,
    pub track: u64,
    pub link: bool,
}

#[derive(Default)]
pub struct SurPanState {
    pub prefs: SurPrefs,
    loaded: bool,
    pub panners: Vec<PannerWin>,
    next_win: u64,
    tmeters: Vec<[f32; sur::NSPK]>,
    mmeter: [f32; sur::NSPK],
    /// Finestra Assegnazioni I/O e sottoscheda (0 Uscita, 1 Estensioni bounce, 2 Ingresso).
    pub io_open: bool,
    pub io_tab: u8,
    /// Impostazioni ▸ Vista (scheda Mixer).
    pub view_open: bool,
    preset_name: String,
    clip: Option<TrackSurround>,
}

impl SurPanState {
    pub fn ensure_loaded(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Ok(s) = std::fs::read_to_string(prefs_path()) {
            if let Ok(p) = serde_json::from_str(&s) {
                self.prefs = p;
            }
        }
    }
    pub fn save(&self) {
        let p = prefs_path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(&self.prefs) {
            let _ = std::fs::write(p, s);
        }
    }
}

/// Progetto surround (o Spatial Audio)?
pub fn active(app: &SonoraApp) -> bool {
    sur::is_surround(&app.project)
}

/// Prima di mandare il progetto al motore: le assegnazioni I/O globali vanno nel progetto e il
/// panner predefinito dell'utente diventa quello del progetto.
pub fn sync(app: &mut SonoraApp) {
    app.surpan.ensure_loaded();
    if app.project.surround.io != app.surpan.prefs.io {
        app.project.surround.io = app.surpan.prefs.io.clone();
    }
    if app.project.surround.default_panner.is_none() && app.surpan.prefs.default_panner.is_some() {
        app.project.surround.default_panner = app.surpan.prefs.default_panner.clone();
    }
}

/// Traccia nuova: in un progetto Spatial Audio con Dolby Atmos ogni traccia nuova è una traccia letto.
pub fn new_track_hook(app: &mut SonoraApp, id: u64) {
    if !app.project.surround.atmos() {
        return;
    }
    let ok = app.project.track(id).is_some_and(|t| t.output == Output::Master && !t.vca && !t.folder);
    if ok {
        sur::set_output(&mut app.project, id, Output::Surround);
    }
}

/// Decadimento dei misuratori multicanale (come gli altri misuratori).
pub fn update_meters(app: &mut SonoraApp) {
    let n = app.project.tracks.len();
    let sh = app.audio.shared.clone();
    let s = &mut app.surpan;
    s.tmeters.resize(n, [0.0; sur::NSPK]);
    let fall = 0.88;
    for i in 0..n.min(engine::engine::MAX_METER_TRACKS) {
        for k in sur::ALL_SPK {
            let m = &mut s.tmeters[i][k.idx()];
            *m = sh.surround.track(i, k).max(*m * fall);
        }
    }
    for k in sur::ALL_SPK {
        let m = &mut s.mmeter[k.idx()];
        *m = sh.surround.master(k).max(*m * fall);
    }
}

// ------------------------------------------------------------------ geometria (testata)

/// Angolo in −180…180.
pub fn wrap180(a: f32) -> f32 {
    let mut a = a % 360.0;
    if a < -180.0 {
        a += 360.0;
    }
    if a >= 180.0 {
        a -= 360.0;
    }
    a
}

/// Punto del campo (x destra, y avanti, raggio 1 = anello) → pixel.
pub fn unit_to_px(c: Pos2, r: f32, x: f32, y: f32) -> Pos2 {
    pos2(c.x + x * r, c.y - y * r)
}

/// Pixel → punto del campo.
pub fn px_to_unit(c: Pos2, r: f32, m: Pos2) -> (f32, f32) {
    ((m.x - c.x) / r, (c.y - m.y) / r)
}

/// Punto di un angolo (gradi, 0 davanti, positivo a destra) a distanza `rr` dal centro.
pub fn at_angle(a: f32, rr: f32) -> (f32, f32) {
    let a = a.to_radians();
    (a.sin() * rr, a.cos() * rr)
}

/// Posizioni dei puck L e R di una sorgente stereo (stesso raggio del puck centrale).
pub fn stereo_pucks(ts: &TrackSurround) -> [(f32, f32); 2] {
    let (x, y) = ts.puck();
    let rr = (x * x + y * y).sqrt();
    [at_angle(ts.angle - ts.spread / 2.0, rr), at_angle(ts.angle + ts.spread / 2.0, rr)]
}

/// Trascinamento del puck L (`which` 1) o R (2): l'altro si muove in modo simmetrico, cioè
/// cambiano lo spread e la diversity (o l'elevazione in modalità sferica); il puck centrale
/// (0) sposta angolo e diversity mantenendo lo spread.
pub fn drag_puck(ts: &mut TrackSurround, which: u8, x: f32, y: f32, lock_div: bool, lock_angle: bool) {
    if which == 0 {
        ts.set_puck(x, y, lock_div, lock_angle);
        return;
    }
    if !lock_angle {
        let a = x.atan2(y).to_degrees();
        let half = wrap180(a - ts.angle);
        ts.spread = (if which == 1 { -2.0 } else { 2.0 } * half).clamp(-180.0, 180.0);
    }
    if !lock_div {
        let rad = (x * x + y * y).sqrt().min(1.0);
        if ts.spherical {
            ts.elevation = ((1.0 - rad) * 90.0).clamp(0.0, 90.0);
        } else {
            ts.diversity = (1.0 - rad).clamp(0.0, 1.0);
        }
    }
}

/// Spigoli del riquadro della separazione (unità del campo): davanti ±XF, dietro ±XR, Y.
pub fn separation_frame(ts: &TrackSurround) -> [(f32, f32); 4] {
    let fx = 0.25 + 0.65 * ts.xf.clamp(0.0, 1.0);
    let rx = 0.25 + 0.65 * ts.xr.clamp(0.0, 1.0);
    let y = 0.25 + 0.65 * ts.sep_y.clamp(0.0, 1.0);
    [(-fx, y), (fx, y), (rx, -y), (-rx, -y)]
}

/// Trascinamento di uno spigolo (0 davanti sx, 1 davanti dx, 2 dietro dx, 3 dietro sx) o di un
/// lato (4 davanti, 5 dietro, 6 sinistro, 7 destro) del riquadro della separazione.
pub fn drag_separation(ts: &mut TrackSurround, part: u8, x: f32, y: f32) {
    let inv = |v: f32| ((v.abs() - 0.25) / 0.65).clamp(0.0, 1.0);
    match part {
        0 | 1 | 4 => {
            if part != 4 {
                ts.xf = inv(x);
            }
            ts.sep_y = inv(y);
        }
        2 | 3 | 5 => {
            if part != 5 {
                ts.xr = inv(x);
            }
            ts.sep_y = inv(y);
        }
        _ => {
            ts.xf = inv(x);
            ts.xr = inv(x);
        }
    }
}

/// Elemento del riquadro della separazione più vicino a (x, y) entro `tol` (unità del campo).
pub fn separation_hit(ts: &TrackSurround, x: f32, y: f32, tol: f32) -> Option<u8> {
    let f = separation_frame(ts);
    for (k, p) in f.iter().enumerate() {
        if (p.0 - x).hypot(p.1 - y) < tol {
            return Some(k as u8);
        }
    }
    let seg = |a: (f32, f32), b: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
        (a.0 + t * dx - x).hypot(a.1 + t * dy - y)
    };
    for (part, a, b) in [(4u8, f[0], f[1]), (5, f[3], f[2]), (6, f[0], f[3]), (7, f[1], f[2])] {
        if seg(a, b) < tol {
            return Some(part);
        }
    }
    None
}

/// 3D Object Panner: posizione dal puntatore in una griglia (0 superiore: sinistra/destra e
/// dietro/davanti; 1 inferiore: sinistra/destra e su/giù). `u`, `v` in −1…1 (v verso l'alto).
pub fn drag_object(ts: &mut TrackSurround, grid: u8, which: u8, u: f32, v: f32) {
    let u = u.clamp(-1.0, 1.0);
    if which == 0 {
        ts.obj.x = u;
        if grid == 0 {
            ts.obj.y = v.clamp(-1.0, 1.0);
        } else {
            ts.obj.z = ((v + 1.0) / 2.0).clamp(0.0, 1.0);
        }
    } else {
        // L o R: cambia lo spread; trascinando oltre il centro i canali si invertono.
        let d = u - ts.obj.x;
        ts.obj.spread = (if which == 1 { -d } else { d }).clamp(-1.0, 1.0);
    }
}

/// Alt+clic nel piano del 3D Object Panner: centro davanti.
pub fn reset_object(ts: &mut TrackSurround) {
    ts.obj.x = 0.0;
    ts.obj.y = 1.0;
    ts.obj.z = 0.0;
}

/// Valore predefinito di un parametro (Alt+clic su un campo).
pub fn reset_param(ts: &mut TrackSurround, i: u8) {
    if let Some(d) = sur::SPATIAL_PARAMS.get(i as usize) {
        ts.set(i, d.default);
    }
}

/// Canali del misuratore di una traccia surround nell'ordine delle impostazioni (None: il
/// canale non è surround e usa il misuratore stereo).
pub fn meter_chans(p: &engine::Project, order: MeterOrder, levels: &[f32; sur::NSPK], i: usize) -> Option<Vec<(Spk, f32)>> {
    let t = p.tracks.get(i)?;
    if t.output != Output::Surround || !sur::is_surround(p) {
        return None;
    }
    let f = sur::bed_format(p);
    Some(order.order(f.speakers()).into_iter().map(|s| (s, levels[s.idx()])).collect())
}

/// Formati d'ingresso offerti dal pulsante Formato (Surround solo nei progetti surround).
pub fn input_formats(surround: bool) -> Vec<engine::InputFormat> {
    let mut v = engine::InputFormat::ALL.to_vec();
    if surround {
        v.push(engine::InputFormat::Surround);
    }
    v
}

/// Uscita alle tracce indicate; restituisce false se qualcuna l'ha rifiutata.
pub fn apply_output(p: &mut engine::Project, ids: &[u64], o: Output) -> bool {
    let mut ok = true;
    for &t in ids {
        if !sur::set_output(p, t, o) {
            ok = false;
        }
    }
    ok
}

// ------------------------------------------------------------------ misuratori

/// Misuratore multicanale senza etichette (colonne collegate; i canali in alto separati).
pub fn multi_meter(ui: &mut Ui, size: egui::Vec2, chans: &[(Spk, f32)]) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(2), theme::LCD_BG);
    let ear: Vec<(Spk, f32)> = chans.iter().copied().filter(|c| !c.0.is_top()).collect();
    let top: Vec<(Spk, f32)> = chans.iter().copied().filter(|c| c.0.is_top()).collect();
    let n = chans.len().max(1) as f32;
    let gap = if top.is_empty() || ear.is_empty() { 0.0 } else { 3.0 };
    let w = ((rect.width() - 2.0 - gap) / n - 1.0).max(1.0);
    let mut x = rect.left() + 1.0;
    for (k, (_, lv)) in ear.iter().chain(top.iter()).enumerate() {
        if k == ear.len() && gap > 0.0 {
            x += gap;
        }
        let db = crate::widgets::gain_to_db(*lv).max(-60.0);
        let frac = ((db + 60.0) / 66.0).clamp(0.0, 1.0);
        let bar = Rect::from_min_max(pos2(x, rect.bottom() - 1.0 - frac * (rect.height() - 2.0)), pos2(x + w, rect.bottom() - 1.0));
        let col = if db > -0.5 {
            theme::METER_RED
        } else if db > -9.0 {
            theme::METER_YELLOW
        } else {
            theme::METER_GREEN
        };
        p.rect_filled(bar, 0.0, col);
        x += w + 1.0;
    }
    let y0 = rect.bottom() - 1.0 - (60.0 / 66.0) * (rect.height() - 2.0);
    p.line_segment([pos2(rect.left(), y0), pos2(rect.right(), y0)], Stroke::new(1.0, Color32::from_gray(90)));
    // I misuratori non hanno etichette: l'ordine (Impostazioni ▸ Vista ▸ Mixer) nel suggerimento.
    let _ = resp.on_hover_text(chans.iter().map(|c| c.0.label()).collect::<Vec<_>>().join(" "));
}

/// Canali del misuratore della traccia `i` (mixer e intestazione).
pub fn track_meter_chans(app: &SonoraApp, i: usize) -> Option<Vec<(Spk, f32)>> {
    let m = app.surpan.tmeters.get(i).copied().unwrap_or([0.0; sur::NSPK]);
    meter_chans(&app.project, app.surpan.prefs.meter_order, &m, i)
}

// ------------------------------------------------------------------ uscita del channel strip

/// Uscita alle tracce selezionate (se la traccia cliccata è tra quelle selezionate).
pub fn set_output_sel(app: &mut SonoraApp, i: usize, o: Output) {
    let id = app.project.tracks[i].id;
    let ids: Vec<u64> = if app.track_sel.contains(&id) { app.track_sel.clone() } else { vec![id] };
    if !apply_output(&mut app.project, &ids, o) {
        app.status = tx("Solo le tracce mono e stereo di un progetto Dolby Atmos possono essere tracce oggetto.", "Only mono and stereo tracks of a Dolby Atmos project can be object tracks.").into();
    }
}

/// Voce Surround del sottomenu Uscita.
pub fn output_submenu_item(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    let cur = app.project.tracks[i].output;
    if crate::theme::sel_label(ui, cur == Output::Surround, tx("Surround", "Surround")).clicked() {
        set_output_sel(app, i, Output::Surround);
        ui.close();
    }
}

/// Voci Pan e 3D Object Panner in fondo al menu dell'uscita.
pub fn output_pan_items(app: &mut SonoraApp, ui: &mut Ui, i: usize) {
    let cur = app.project.tracks[i].output;
    if crate::theme::sel_label(ui, cur != Output::Object, tx("Panning", "Pan")).clicked() {
        if cur == Output::Object {
            set_output_sel(app, i, Output::Surround);
        }
        ui.close();
    }
    if app.project.surround.atmos() {
        let ok = sur::source_kind(&app.project.tracks[i]) != SrcKind::Surround;
        if ui.add_enabled(ok, crate::theme::selb(ui, cur == Output::Object, "3D Object Panner")).clicked() {
            set_output_sel(app, i, Output::Object);
            ui.close();
        }
    }
}

// ------------------------------------------------------------------ controllo nel channel strip

pub fn open_panner(app: &mut SonoraApp, track: u64) {
    if app.surpan.panners.iter().any(|w| w.track == track && !w.link) {
        return;
    }
    app.surpan.next_win += 1;
    let id = app.surpan.next_win;
    app.surpan.panners.push(PannerWin { id, track, link: false });
}

/// Disegno del controllo compatto (circolare per il Surround Panner, quadrato per il 3D Object
/// Panner) e interazione: trascina il puck, doppio clic apre la finestra, Alt+clic ripristina,
/// Ctrl+clic (menu contestuale) Pan / 3D Object Panner.
fn compact_pan(app: &mut SonoraApp, ui: &mut Ui, i: usize, size: f32, elevation: bool) -> bool {
    let t = &app.project.tracks[i];
    let id = t.id;
    let fmt = sur::bed_format(&app.project);
    let object = t.output == Output::Object && app.project.surround.atmos();
    let src = sur::source_kind(t);
    let mut ts = t.surround.clone();
    let mut changed = false;
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
    let p = ui.painter();
    let c = rect.center();
    let r = size / 2.0 - 3.0;
    if object {
        let sq = rect.shrink(1.0);
        p.rect_filled(sq, CornerRadius::same(2), FIELD_BG);
        p.rect_stroke(sq, CornerRadius::same(2), Stroke::new(1.0, Color32::from_gray(80)), StrokeKind::Inside);
        p.line_segment([pos2(c.x, sq.top() + 2.0), pos2(c.x, sq.bottom() - 2.0)], Stroke::new(0.5, Color32::from_gray(60)));
        p.line_segment([pos2(sq.left() + 2.0, c.y), pos2(sq.right() - 2.0, c.y)], Stroke::new(0.5, Color32::from_gray(60)));
        for pt in ts.object_points(src == SrcKind::Stereo) {
            p.circle_filled(unit_to_px(c, r, pt[0], pt[1]), (size / 20.0).max(1.5), GREEN);
        }
    } else {
        p.circle_filled(c, r + 2.0, FIELD_BG);
        p.circle_stroke(c, r, Stroke::new(1.0, Color32::from_gray(80)));
        // Punti degli altoparlanti a livello delle orecchie: il formato surround del progetto.
        for s in fmt.ear() {
            let (x, y) = at_angle(s.az(), 1.0);
            let col = if ts.speaker_on(s) { BLUE } else { Color32::from_gray(70) };
            p.circle_filled(unit_to_px(c, r, x, y), (size / 32.0).max(1.2), col);
        }
        let (x, y) = ts.puck();
        if src == SrcKind::Stereo {
            // Area ombreggiata dello spread.
            let pk = stereo_pucks(&ts);
            p.line_segment([unit_to_px(c, r, pk[0].0, pk[0].1), unit_to_px(c, r, pk[1].0, pk[1].1)], Stroke::new((size / 14.0).max(1.5), Color32::from_rgba_unmultiplied(0x52, 0xd2, 0x6a, 60)));
            p.circle_filled(unit_to_px(c, r, pk[0].0, pk[0].1), (size / 28.0).max(1.2), BLUE);
            p.circle_filled(unit_to_px(c, r, pk[1].0, pk[1].1), (size / 28.0).max(1.2), GREEN);
        }
        p.circle_filled(unit_to_px(c, r, x, y), (size / 20.0).max(1.8), if src == SrcKind::Surround { Color32::WHITE } else { GREEN });
    }
    let alt = ui.input(|i| i.modifiers.alt);
    if resp.double_clicked() {
        open_panner(app, id);
    } else if resp.clicked() && alt {
        if object {
            reset_object(&mut ts);
        } else {
            ts.reset_puck();
        }
        changed = true;
    } else if resp.dragged() {
        if let Some(m) = resp.interact_pointer_pos() {
            let (x, y) = px_to_unit(c, r, m);
            let (x, y) = (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0));
            let mods = ui.input(|i| i.modifiers);
            if object {
                ts.obj.x = x;
                ts.obj.y = y;
            } else {
                ts.set_puck(x, y, mods.command && !mods.shift, mods.command && mods.shift);
            }
            changed = true;
        }
    }
    let atmos = app.project.surround.atmos();
    resp.context_menu(|ui| {
        if crate::theme::sel_label(ui, !object, tx("Panning", "Pan")).clicked() {
            if object {
                set_output_sel(app, i, Output::Surround);
            }
            ui.close();
        }
        if atmos && ui.add_enabled(src != SrcKind::Surround, crate::theme::selb(ui, object, "3D Object Panner")).clicked() {
            set_output_sel(app, i, Output::Object);
            ui.close();
        }
    });
    // Cursore Elevazione accanto al controllo (formati con canali in alto e oggetti).
    if elevation && (fmt.has_height() || object) {
        let (er, eresp) = ui.allocate_exact_size(vec2(9.0, size), Sense::click_and_drag());
        let p = ui.painter();
        p.rect_filled(Rect::from_center_size(er.center(), vec2(3.0, size - 6.0)), CornerRadius::same(1), theme::LCD_BG);
        let frac = if object { ts.obj.z } else { ts.elevation / 90.0 };
        let y = er.bottom() - 3.0 - frac * (size - 6.0);
        p.rect_filled(Rect::from_center_size(pos2(er.center().x, y), vec2(8.0, 4.0)), CornerRadius::same(1), GREEN);
        if eresp.clicked() && alt {
            if object {
                ts.obj.z = 0.0;
            } else {
                ts.elevation = 0.0;
            }
            changed = true;
        } else if eresp.dragged() {
            if let Some(m) = eresp.interact_pointer_pos() {
                let f = ((er.bottom() - 3.0 - m.y) / (size - 6.0)).clamp(0.0, 1.0);
                if object {
                    ts.obj.z = f;
                } else {
                    ts.elevation = f * 90.0;
                }
                changed = true;
            }
        }
        let _ = eresp.on_hover_text(tx("Elevazione", "Elevation"));
    }
    let tip = if object { engine::tf!("Sinistra/Destra {:.2} · Dietro/Davanti {:.2} · Elevazione {:.2}", "Left/Right {:.2} · Back/Front {:.2} · Elevation {:.2}", ts.obj.x, ts.obj.y, ts.obj.z) } else { engine::tf!("Angolo {:.0}° · Diversity {:.2}", "Angle {:.0}° · Diversity {:.2}", ts.angle, ts.diversity) };
    let _ = resp.on_hover_text(engine::tf!("{tip}\nDoppio clic: finestra del panner · Alt+clic: ripristina", "{tip}\nDouble-click: panner window · Option-click: reset"));
    if changed {
        app.selected_track = Some(id);
        app.project.tracks[i].surround = ts;
    }
    changed
}

/// Panner nel channel strip al posto della manopola Pan. Restituisce false se la traccia non
/// esce su Surround o su un oggetto (il chiamante disegna la manopola Pan).
pub fn strip_pan(app: &mut SonoraApp, ui: &mut Ui, i: usize, width: f32) -> bool {
    let t = &app.project.tracks[i];
    if !sur::is_spatial_out(t.output) || !active(app) {
        return false;
    }
    let object = t.output == Output::Object && app.project.surround.atmos();
    let heights = sur::bed_format(&app.project).has_height() || object;
    let size = (if heights { width - 14.0 } else { width }).min(56.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.add_space(((width - size - if heights { 12.0 } else { 0.0 }) / 2.0).max(0.0));
        compact_pan(app, ui, i, size, true);
    });
    let ts = &app.project.tracks[i].surround;
    let label = if object { format!("{:.2} {:.2}", ts.obj.x, ts.obj.y) } else { format!("{:.0}° {:.2}", ts.angle, ts.diversity) };
    ui.label(RichText::new(label).size(9.5).monospace());
    true
}

/// Panner nell'intestazione della traccia (al posto della manopola Pan).
pub fn header_pan(app: &mut SonoraApp, ui: &mut Ui, i: usize) -> bool {
    let t = &app.project.tracks[i];
    if !sur::is_spatial_out(t.output) || !active(app) {
        return false;
    }
    compact_pan(app, ui, i, 18.0, false);
    true
}

// ------------------------------------------------------------------ canale surround master

/// Il canale Stereo Out resta visibile nei progetti surround solo se qualche traccia esce
/// ancora sull'uscita stereo.
pub fn show_stereo_out(app: &SonoraApp) -> bool {
    !active(app) || app.project.tracks.iter().any(|t| t.output == Output::Master && !t.vca && !t.folder)
}

/// Clic su un insert del master surround: apre la finestra del plug-in.
pub fn open_master_insert(app: &mut SonoraApp, k: usize) {
    // Finestre dei plug-in del master surround: spatialui.rs (agente C).
    crate::spatialui::open_master_insert(app, k);
}

/// Canale surround master: slot degli effetti multicanale, pulsante Bounce, fader e misuratori
/// di tutti i canali del formato (i canali in alto in una sezione separata).
pub fn surround_master_strip(app: &mut SonoraApp, ui: &mut Ui, height: f32, top: f32, strip_w: f32, slot_h: f32) {
    ui.label(RichText::new(tx("Effetto audio", "Audio FX")).size(9.0).color(theme::TEXT_DIM));
    let n = app.project.surround.master_inserts.len();
    let (mut remove, mut toggle, mut open) = (None, None, None);
    for k in 0..n {
        let ins = &app.project.surround.master_inserts[k];
        let fill = if ins.bypass { Color32::from_gray(55) } else { Color32::from_rgb(0x3c, 0x6a, 0x3c) };
        let r = ui.add_sized([crate::mixer::inner_w(), slot_h], crate::theme::btnw(ui, RichText::new(ins.fx.name()).size(9.5).color(Color32::WHITE)).fill(fill).truncate());
        if r.clicked() {
            if ui.input(|i| i.modifiers.alt) {
                toggle = Some(k);
            } else {
                open = Some(k);
            }
        }
        let bypass = ins.bypass;
        r.context_menu(|ui| {
            if crate::theme::btn(ui, if bypass { tx("Attiva", "Activate") } else { tx("Bypass", "Bypass") }).clicked() {
                toggle = Some(k);
                ui.close();
            }
            if crate::theme::btn(ui, tx("Nessun plug-in", "No Plug-in")).clicked() {
                remove = Some(k);
                ui.close();
            }
        });
    }
    if let Some(k) = open {
        open_master_insert(app, k);
    }
    if let Some(k) = toggle {
        let b = &mut app.project.surround.master_inserts[k].bypass;
        *b = !*b;
    }
    if let Some(k) = remove {
        app.project.surround.master_inserts.remove(k);
    }
    let r = ui.add_sized([crate::mixer::inner_w(), slot_h], crate::theme::btnw(ui, "").fill(Color32::from_gray(40)));
    egui::Popup::menu(&r).show(|ui| {
        if app.project.surround.atmos() && !app.project.surround.master_inserts.iter().any(|i| i.fx == SurFx::DolbyAtmos) && crate::theme::btn(ui, "Dolby Atmos").clicked() {
            app.project.surround.master_inserts.push(SurInsert { fx: SurFx::DolbyAtmos, bypass: false });
            ui.close();
        }
        // Effetti multicanale con i sottomenu dei formati (spatialui.rs).
        crate::spatialui::insert_menu(app, ui, None);
    });
    // Bounce dell'uscita surround (o del segnale del formato di monitoraggio).
    if ui.add_sized([crate::mixer::inner_w(), slot_h], crate::theme::btnw(ui, RichText::new("Bnc").size(10.0))).on_hover_text(tx("Esegui il bounce dell'uscita surround", "Bounce the surround output")).clicked() {
        app.export_wav();
    }
    let used = ui.cursor().top() - top;
    let fh = crate::mixer::fader_h(height, used + 15.0);
    let lay = sur::output_layout(&app.project);
    let chans: Vec<(Spk, f32)> = app.surpan.prefs.meter_order.order(&lay).into_iter().map(|s| (s, app.surpan.mmeter[s.idx()])).collect();
    crate::mixer::fader_ex(ui, &mut app.project.final_db, (0.0, 0.0), fh, false, Some(&chans));
    crate::mixer::blank_row(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        crate::mixer::strip_toggle(ui, &mut app.project.final_mute, "M", theme::MUTE, tx("Muto", "Mute"));
        crate::mixer::strip_toggle(ui, &mut app.project.final_dim, "D", Color32::from_rgb(0x6c, 0xa8, 0xe8), tx("Dim: abbassa tutte le uscite di 20 dB", "Dim: lowers all outputs by 20 dB"));
    });
    crate::mixer::name_label(ui, tx("Master", "Master"), Color32::from_rgb(0x8a, 0x5c, 0xd8));
}

// ------------------------------------------------------------------ finestre

pub fn windows(app: &mut SonoraApp, ctx: &egui::Context) {
    app.surpan.ensure_loaded();
    panner_windows(app, ctx);
    io_window(app, ctx);
}

/// Campo numerico (trascina, Maiusc fine, doppio clic per scrivere, Alt+clic: predefinito).
fn num(ui: &mut Ui, label: &str, ts: &mut TrackSurround, i: u8, speed: f64, dec: usize, enabled: bool) -> bool {
    let d = sur::SPATIAL_PARAMS[i as usize];
    let mut v = ts.get(i);
    let mut ch = false;
    ui.add_enabled_ui(enabled, |ui| ui.label(RichText::new(label).size(10.5).color(theme::TEXT_DIM)));
    let inf = matches!(i, 4 | 5);
    let r = ui.add_enabled(
        enabled,
        egui::DragValue::new(&mut v).range(d.min..=d.max).speed(speed).fixed_decimals(dec).custom_formatter(move |x, _| {
            if inf && x <= sur::MINUS_INF_DB as f64 + 0.01 {
                "-∞ dB".into()
            } else {
                format!("{x:.dec$}{}", d.unit)
            }
        }),
    );
    if r.clicked() && ui.input(|i| i.modifiers.alt) {
        reset_param(ts, i);
        ch = true;
    } else if r.changed() {
        ts.set(i, v);
        ch = true;
    }
    ui.end_row();
    ch
}

/// Cursore di livello (Livello centrale/LFE: +6…−82 dB, −82 = −∞).
fn level_slider(ui: &mut Ui, ts: &mut TrackSurround, i: u8, enabled: bool) -> bool {
    let mut v = ts.get(i);
    let r = ui.add_enabled(enabled, egui::Slider::new(&mut v, sur::MINUS_INF_DB..=6.0).show_value(false));
    if r.changed() {
        ts.set(i, v);
        return true;
    }
    false
}

fn panner_windows(app: &mut SonoraApp, ctx: &egui::Context) {
    let wins = app.surpan.panners.clone();
    let mut close = Vec::new();
    for w in wins {
        let tid = if w.link { app.selected_track.unwrap_or(w.track) } else { w.track };
        let Some(i) = app.project.tracks.iter().position(|t| t.id == tid) else {
            close.push(w.id);
            continue;
        };
        let t = &app.project.tracks[i];
        if !sur::is_spatial_out(t.output) || !active(app) {
            if !w.link {
                close.push(w.id);
            }
            continue;
        }
        let object = t.output == Output::Object && app.project.surround.atmos();
        let src = sur::source_kind(t);
        let kind = if object {
            "3D Object Panner"
        } else {
            match src {
                SrcKind::Mono => "Surround Panner (mono)",
                SrcKind::Stereo => "Surround Panner (stereo)",
                SrcKind::Surround => "Surround Balancer",
            }
        };
        let mut open = true;
        let title = format!("{} — {}", t.name, kind);
        let mut link = w.link;
        egui::Window::new(title).id(egui::Id::unique(("panner_win", w.id))).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if crate::theme::sel_label(ui, link, "🔗").on_hover_text(tx("Link: mostra il panner della traccia selezionata", "Link: show the pan control of the selected track")).clicked() {
                    link = !link;
                }
                panner_settings_menu(app, ui, i, object);
            });
            ui.separator();
            if object {
                object_panner(app, ui, i, src == SrcKind::Stereo);
            } else {
                surround_panner(app, ui, i, src);
            }
        });
        if let Some(x) = app.surpan.panners.iter_mut().find(|x| x.id == w.id) {
            x.link = link;
            if !link {
                x.track = tid;
            }
        }
        if !open {
            close.push(w.id);
        }
    }
    app.surpan.panners.retain(|w| !close.contains(&w.id));
}

fn preset_files() -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(presets_dir())
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).map(|p| (p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), p)).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Applica un'impostazione: il 3D Object Panner prende solo la posizione dell'oggetto, il
/// Surround Panner tutto tranne quella.
fn apply_setting(t: &mut TrackSurround, s: &TrackSurround, object: bool) {
    if object {
        t.obj = s.obj;
    } else {
        let o = t.obj;
        *t = s.clone();
        t.obj = o;
    }
}

/// Menu Impostazioni dell'intestazione (come nelle finestre dei plug-in).
fn panner_settings_menu(app: &mut SonoraApp, ui: &mut Ui, i: usize, object: bool) {
    let r = crate::theme::btn(ui, tx("Impostazioni ▾", "Settings ▾"));
    egui::Popup::menu(&r).show(|ui| {
        ui.set_min_width(200.0);
        if crate::theme::btn(ui, tx("Copia impostazione", "Copy Setting")).clicked() {
            app.surpan.clip = Some(app.project.tracks[i].surround.clone());
            ui.close();
        }
        if ui.add_enabled(app.surpan.clip.is_some(), crate::theme::btnw(ui, tx("Incolla impostazione", "Paste Setting"))).clicked() {
            if let Some(s) = app.surpan.clip.clone() {
                apply_setting(&mut app.project.tracks[i].surround, &s, object);
            }
            ui.close();
        }
        ui.separator();
        if crate::theme::btn(ui, tx("Ripristina impostazione", "Reset Setting")).clicked() {
            let d = app.surpan.prefs.default_panner.clone().unwrap_or_default();
            apply_setting(&mut app.project.tracks[i].surround, &d, object);
            ui.close();
        }
        if crate::theme::btn(ui, tx("Salva come predefinito", "Save As Default")).clicked() {
            let s = app.project.tracks[i].surround.clone();
            app.surpan.prefs.default_panner = Some(s.clone());
            app.surpan.save();
            app.project.surround.default_panner = Some(s);
            ui.close();
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut app.surpan.preset_name).desired_width(120.0).hint_text(tx("Nome", "Name")));
            if ui.add_enabled(!app.surpan.preset_name.trim().is_empty(), crate::theme::btnw(ui, tx("Salva come…", "Save As…"))).clicked() {
                let name = crate::bounce::safe(app.surpan.preset_name.trim());
                let d = presets_dir();
                let _ = std::fs::create_dir_all(&d);
                if let Ok(s) = serde_json::to_string_pretty(&app.project.tracks[i].surround) {
                    let _ = std::fs::write(d.join(format!("{name}.json")), s);
                }
                app.surpan.preset_name.clear();
                ui.close();
            }
        });
        let presets = preset_files();
        if !presets.is_empty() {
            ui.separator();
        }
        for (name, path) in presets {
            if crate::theme::btn(ui, &name).clicked() {
                if let Some(s) = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<TrackSurround>(&s).ok()) {
                    apply_setting(&mut app.project.tracks[i].surround, &s, object);
                }
                ui.close();
            }
        }
    });
}

/// Finestra del Surround Panner (mono/stereo) e del Surround Balancer.
fn surround_panner(app: &mut SonoraApp, ui: &mut Ui, i: usize, src: SrcKind) {
    let fmt = sur::bed_format(&app.project);
    let tid = app.project.tracks[i].id;
    let mut ts = app.project.tracks[i].surround.clone();
    let heights = fmt.has_height();
    let balancer = src == SrcKind::Surround;
    let mut changed = false;
    // Planare / Sferica (solo formati con canali in alto).
    if heights {
        ui.horizontal(|ui| {
            changed |= crate::theme::sel_value(ui, &mut ts.spherical, false, tx("Planare", "Planar")).changed();
            changed |= crate::theme::sel_value(ui, &mut ts.spherical, true, tx("Sferica", "Spherical")).changed();
        });
    } else if ts.spherical {
        ts.spherical = false;
        changed = true;
    }
    let size = 270.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
    let p = ui.painter();
    let c = rect.center();
    let r = size / 2.0 - 30.0;
    p.circle_filled(c, r + 12.0, Color32::from_gray(16));
    p.circle_filled(c, r, FIELD_BG);
    // Griglia: quattro cerchi concentrici e otto settori di 45°.
    for k in 1..=4 {
        p.circle_stroke(c, r * k as f32 / 4.0, Stroke::new(0.7, Color32::from_gray(60)));
    }
    for k in 0..8 {
        let (x, y) = at_angle(k as f32 * 45.0, 1.0);
        p.line_segment([c, unit_to_px(c, r, x, y)], Stroke::new(0.5, Color32::from_gray(55)));
    }
    // Vista sferica: cupola vista dall'alto (cerchio interno dei canali in alto).
    if ts.spherical {
        p.circle_stroke(c, r * 0.5, Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x52, 0xd2, 0x6a, 90)));
    }
    // Anello scuro con l'arco della diversity (stereo: blu L, verde R).
    if !balancer {
        let w = (ts.diversity * 360.0).max(0.0);
        let arcs: Vec<(f32, Color32)> = if src == SrcKind::Stereo { vec![(ts.angle - ts.spread / 2.0, BLUE), (ts.angle + ts.spread / 2.0, GREEN)] } else { vec![(ts.angle, GREEN)] };
        for (k, (a0, col)) in arcs.iter().enumerate() {
            let rr = r + 5.0 + k as f32 * 4.0;
            let steps = (w / 4.0).ceil().max(1.0) as usize;
            if w < 1.0 {
                let (x, y) = at_angle(*a0, 1.0);
                p.circle_filled(pos2(c.x + x * rr, c.y - y * rr), 2.0, *col);
            } else {
                let pts: Vec<Pos2> = (0..=steps).map(|j| {
                    let (x, y) = at_angle(a0 - w / 2.0 + w * j as f32 / steps as f32, 1.0);
                    pos2(c.x + x * rr, c.y - y * rr)
                }).collect();
                p.add(egui::Shape::line(pts, Stroke::new(2.0, *col)));
            }
        }
    }
    // Riquadro della separazione (arancione: stereo, verde: mono).
    let sep_ok = !balancer && !heights;
    if ts.separation && sep_ok {
        let col = if src == SrcKind::Stereo { ORANGE } else { GREEN };
        let f = separation_frame(&ts);
        let mut pts: Vec<Pos2> = f.iter().map(|q| unit_to_px(c, r, q.0, q.1)).collect();
        pts.push(pts[0]);
        p.add(egui::Shape::line(pts.clone(), Stroke::new(1.2, col)));
        for q in &pts[..4] {
            p.rect_filled(Rect::from_center_size(*q, vec2(5.0, 5.0)), 0.0, col);
        }
    }
    // Altoparlanti: blu a livello delle orecchie, verdi in alto (pieni = attivi). Niente LFE.
    let mut speaker_hit = None;
    let pointer = resp.interact_pointer_pos();
    for s in fmt.speakers().iter().copied().filter(|s| *s != Spk::Lfe) {
        let rr = if s.is_top() { 0.55 } else { (r + 18.0) / r };
        let (x, y) = at_angle(s.az(), rr);
        let pos = unit_to_px(c, r, x, y);
        let col = if s.is_top() { GREEN } else { BLUE };
        let sq = Rect::from_center_size(pos, vec2(11.0, 11.0));
        if ts.speaker_on(s) {
            p.rect_filled(sq, CornerRadius::same(2), col);
        } else {
            p.rect_stroke(sq, CornerRadius::same(2), Stroke::new(1.2, col), StrokeKind::Inside);
        }
        p.text(pos + vec2(0.0, if s.is_top() { 12.0 } else { -12.0 }), Align2::CENTER_CENTER, s.label(), FontId::proportional(9.0), theme::TEXT_DIM);
        if resp.clicked() && pointer.is_some_and(|m| sq.expand(3.0).contains(m)) {
            speaker_hit = Some(s);
        }
    }
    // Puck.
    let (px, py) = ts.puck();
    let main = unit_to_px(c, r, px, py);
    let st: Vec<Pos2> = if src == SrcKind::Stereo { stereo_pucks(&ts).iter().map(|q| unit_to_px(c, r, q.0, q.1)).collect() } else { Vec::new() };
    for (k, pos) in st.iter().enumerate() {
        let (l, col) = if k == 0 { ("L", BLUE) } else { ("R", GREEN) };
        p.circle_filled(*pos, 8.0, col);
        p.text(*pos, Align2::CENTER_CENTER, l, FontId::proportional(9.0), Color32::BLACK);
    }
    p.circle_filled(main, if src == SrcKind::Stereo { 4.0 } else { 7.0 }, if balancer { Color32::WHITE } else { GREEN });
    let drag_id = egui::Id::unique(("sp_drag", tid));
    if let Some(s) = speaker_hit {
        ts.toggle_speaker(s);
        changed = true;
    } else if let Some(m) = pointer {
        let mods = ui.input(|i| i.modifiers);
        let (x, y) = px_to_unit(c, r, m);
        if resp.drag_started() || resp.clicked() {
            // Cosa si trascina: L/R (1, 2), puck (0) o la separazione (10 + parte).
            let which: u8 = if let Some(k) = st.iter().position(|q| q.distance(m) < 9.0) {
                k as u8 + 1
            } else if main.distance(m) < 9.0 {
                0
            } else if ts.separation && sep_ok {
                separation_hit(&ts, x, y, 8.0 / r).map(|k| 10 + k).unwrap_or(0)
            } else {
                0
            };
            ui.ctx().data_mut(|d| d.insert_temp(drag_id, which));
        }
        let which: u8 = ui.ctx().data(|d| d.get_temp(drag_id)).unwrap_or(0);
        if resp.clicked() && mods.alt {
            // Alt+clic sul puck: angolo e diversity predefiniti.
            ts.reset_puck();
            changed = true;
        } else if resp.dragged() {
            if which >= 10 {
                drag_separation(&mut ts, which - 10, x, y);
            } else {
                drag_puck(&mut ts, which, x, y, mods.command && !mods.shift, mods.command && mods.shift);
            }
            changed = true;
        }
    }
    let _ = resp.on_hover_text(tx(
        "Trascina il puck · Ctrl: blocca la diversity · Ctrl+Maiusc: blocca l'angolo · Alt+clic: ripristina · clic su un altoparlante: attiva/disattiva",
        "Drag the puck · Command: lock diversity · Control-Command: lock angle · Option-click: reset · click a speaker: on/off",
    ));
    ui.add_space(4.0);
    egui::Grid::new(("sp_fields", tid)).num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        changed |= num(ui, tx("Angolo", "Angle"), &mut ts, 0, 0.5, 1, true);
        changed |= num(ui, if balancer { tx("Quantità", "Amount") } else { "Diversity" }, &mut ts, 1, 0.005, 2, true);
        changed |= num(ui, tx("Elevazione", "Elevation"), &mut ts, 2, 0.5, 1, heights);
        if src == SrcKind::Stereo {
            changed |= num(ui, "Spread", &mut ts, 3, 0.5, 1, true);
        }
    });
    ui.separator();
    // Offset di livello del centrale e dell'LFE (attivo solo se l'altoparlante centrale è acceso).
    let c_on = ts.speaker_on(Spk::C) && fmt.has(Spk::C);
    let lfe_on = fmt.has(Spk::Lfe);
    egui::Grid::new(("sp_levels", tid)).num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
        for (k, on) in [(4u8, c_on), (5u8, lfe_on)] {
            let label = if k == 4 { tx("Centro", "Center") } else { "LFE" };
            ui.add_enabled_ui(on, |ui| ui.label(RichText::new(label).size(10.5).color(theme::TEXT_DIM)));
            changed |= level_slider(ui, &mut ts, k, on);
            let mut v = ts.get(k);
            let r = ui.add_enabled(on, egui::DragValue::new(&mut v).range(sur::MINUS_INF_DB..=6.0).speed(0.2).custom_formatter(|x, _| if x <= sur::MINUS_INF_DB as f64 + 0.01 { "-∞ dB".into() } else { format!("{x:.1} dB") }));
            if r.clicked() && ui.input(|i| i.modifiers.alt) {
                reset_param(&mut ts, k);
                changed = true;
            } else if r.changed() {
                ts.set(k, v);
                changed = true;
            }
            ui.end_row();
        }
    });
    if sep_ok {
        ui.separator();
        changed |= ui.toggle_value(&mut ts.separation, tx("Separazione", "Separation")).changed();
        egui::Grid::new(("sp_sep", tid)).num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            let on = ts.separation;
            changed |= num(ui, tx("Separazione XF", "Separation XF"), &mut ts, 6, 0.005, 2, on);
            changed |= num(ui, tx("Separazione XR", "Separation XR"), &mut ts, 7, 0.005, 2, on);
            changed |= num(ui, tx("Separazione Y", "Separation Y"), &mut ts, 8, 0.005, 2, on);
        });
    }
    if changed {
        app.selected_track = Some(tid);
        app.project.tracks[i].surround = ts;
    }
}

/// Finestra del 3D Object Panner: griglia superiore (sinistra/destra, dietro/davanti) e
/// inferiore (sinistra/destra, su/giù).
fn object_panner(app: &mut SonoraApp, ui: &mut Ui, i: usize, stereo: bool) {
    let mut ts = app.project.tracks[i].surround.clone();
    let mut changed = false;
    let tid = app.project.tracks[i].id;
    for grid in 0..2u8 {
        let size = vec2(250.0, if grid == 0 { 210.0 } else { 120.0 });
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(3), Color32::from_gray(20));
        let inner = rect.shrink(12.0);
        for k in 1..4 {
            let x = inner.left() + inner.width() * k as f32 / 4.0;
            p.line_segment([pos2(x, inner.top()), pos2(x, inner.bottom())], Stroke::new(0.5, Color32::from_gray(55)));
            let y = inner.top() + inner.height() * k as f32 / 4.0;
            p.line_segment([pos2(inner.left(), y), pos2(inner.right(), y)], Stroke::new(0.5, Color32::from_gray(55)));
        }
        p.rect_stroke(inner, CornerRadius::ZERO, Stroke::new(1.0, Color32::from_gray(80)), StrokeKind::Inside);
        // Ascoltatore al centro (vista dall'alto) o in basso (vista frontale).
        let head = if grid == 0 { inner.center() } else { pos2(inner.center().x, inner.bottom() - 6.0) };
        p.circle_stroke(head, 5.0, Stroke::new(1.0, theme::TEXT_DIM));
        let map = |pt: [f32; 3]| -> Pos2 {
            let x = inner.center().x + pt[0] * inner.width() / 2.0;
            let y = if grid == 0 { inner.center().y - pt[1] * inner.height() / 2.0 } else { inner.bottom() - pt[2] * inner.height() };
            pos2(x, y)
        };
        let center = [ts.obj.x, ts.obj.y, ts.obj.z];
        let pts = ts.object_points(stereo);
        // Alone della dimensione.
        let halo = 4.0 + ts.obj.size * 34.0;
        p.circle_filled(map(center), halo + 4.0, Color32::from_rgba_unmultiplied(0x52, 0xd2, 0x6a, 40));
        if stereo {
            for (k, (l, col)) in [("L", BLUE), ("R", GREEN)].iter().enumerate() {
                p.circle_filled(map(pts[k]), 8.0, *col);
                p.text(map(pts[k]), Align2::CENTER_CENTER, *l, FontId::proportional(9.0), Color32::BLACK);
            }
            p.circle_filled(map(center), 4.0, GREEN);
        } else {
            p.circle_filled(map(center), 7.0, GREEN);
        }
        if let Some(m) = resp.interact_pointer_pos() {
            let id = egui::Id::unique(("obj_drag", tid, grid));
            if resp.drag_started() || resp.clicked() {
                let which: u8 = if stereo { (0..2).find(|k| map(pts[*k]).distance(m) < 9.0).map(|k| k as u8 + 1).unwrap_or(0) } else { 0 };
                ui.ctx().data_mut(|d| d.insert_temp(id, which));
            }
            let which: u8 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(0);
            let u = (m.x - inner.center().x) / (inner.width() / 2.0);
            let v = if grid == 0 { (inner.center().y - m.y) / (inner.height() / 2.0) } else { (inner.bottom() - m.y) / inner.height() * 2.0 - 1.0 };
            if resp.clicked() && ui.input(|i| i.modifiers.alt) {
                reset_object(&mut ts);
                changed = true;
            } else if resp.dragged() || resp.clicked() {
                drag_object(&mut ts, grid, which, u, v);
                changed = true;
            }
        }
        let _ = resp.on_hover_text(if grid == 0 { tx("Sinistra/destra e davanti/dietro · Alt+clic: centro davanti", "Left/right and front/back · Option-click: center front") } else { tx("Sinistra/destra e su/giù", "Left/right and up/down") });
    }
    egui::Grid::new(("obj_fields", tid)).num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        changed |= num(ui, tx("Sinistra/Destra", "Left/Right"), &mut ts, 9, 0.005, 2, true);
        changed |= num(ui, tx("Dietro/Davanti", "Back/Front"), &mut ts, 10, 0.005, 2, true);
        changed |= num(ui, tx("Elevazione", "Elevation"), &mut ts, 11, 0.005, 2, true);
        changed |= num(ui, tx("Dimensione", "Size"), &mut ts, 12, 0.005, 2, true);
        if stereo {
            changed |= num(ui, "Spread", &mut ts, 13, 0.005, 2, true);
        }
    });
    if changed {
        app.selected_track = Some(tid);
        app.project.tracks[i].surround = ts;
    }
}

// ------------------------------------------------------------------ Assegnazioni I/O

/// Impostazioni ▸ Audio ▸ Assegnazioni I/O: Uscita, Estensioni bounce, Ingresso.
fn io_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.surpan.io_open {
        return;
    }
    let mut open = true;
    let mut prefs = app.surpan.prefs.clone();
    let mut tab = app.surpan.io_tab;
    // Il menu mostra 16 canali o più se l'interfaccia ne ha di più.
    let nch: u8 = 16;
    egui::Window::new(tx("Assegnazioni I/O", "I/O Assignments")).open(&mut open).resizable(false).collapsible(false).default_width(380.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            for (k, l) in [(0u8, tx("Uscita", "Output")), (1, tx("Estensioni bounce", "Bounce Extensions")), (2, tx("Ingresso", "Input"))] {
                crate::theme::sel_value(ui, &mut tab, k, l);
            }
        });
        ui.separator();
        ui.label(RichText::new(tx("Surround", "Surround")).strong());
        let f = prefs.io.show_as;
        egui::ComboBox::from_label(tx("Mostra come", "Show as")).selected_text(f.name()).show_ui(ui, |ui| {
            for x in SurroundFormat::ALL {
                crate::theme::sel_value(ui, &mut prefs.io.show_as, x, x.name());
            }
        });
        let f = prefs.io.show_as;
        if tab == 1 {
            egui::Grid::new("io_ext").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                if prefs.io.ext.len() < sur::NSPK {
                    prefs.io.ext.resize(sur::NSPK, String::new());
                }
                for s in f.table_order() {
                    ui.label(s.name());
                    ui.add(egui::TextEdit::singleline(&mut prefs.io.ext[s.idx()]).desired_width(90.0));
                    ui.end_row();
                }
            });
            if crate::theme::btn(ui, tx("Ripristina estensioni", "Reset Extensions")).clicked() {
                prefs.io.ext = sur::default_exts();
            }
        } else {
            let input = tab == 2;
            ui.horizontal(|ui| {
                ui.label(tx("Inizializza:", "Initialize:"));
                for (b, l) in [(IoInit::Default, tx("Default", "Default")), (IoInit::Itu, "ITU"), (IoInit::Wg4, "WG-4")] {
                    if crate::theme::btn(ui, l).clicked() {
                        if input {
                            prefs.io.set_input(f, b.map(f));
                        } else {
                            prefs.io.set_output(f, b.map(f));
                        }
                    }
                }
            });
            let mut map = if input { prefs.io.input_of(f) } else { prefs.io.output_of(f) };
            let mut ch = false;
            egui::Grid::new(("io_map", input)).num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                for s in f.table_order() {
                    let k = f.speakers().iter().position(|x| *x == s).unwrap_or(0);
                    ui.label(s.name());
                    let cur = map[k];
                    let lbl = if cur == 0 { tx("Nessuno", "None").to_string() } else { engine::tf!("{} {}", "{} {}", if input { tx("Ingresso", "Input") } else { tx("Uscita", "Output") }, cur) };
                    egui::ComboBox::from_id_salt(("io_ch", input, k)).selected_text(lbl).width(110.0).show_ui(ui, |ui| {
                        if crate::theme::sel_label(ui, cur == 0, tx("Nessuno", "None")).clicked() {
                            map[k] = 0;
                            ch = true;
                        }
                        for c in 1..=nch {
                            if crate::theme::sel_label(ui, cur == c, c.to_string()).clicked() {
                                map[k] = c;
                                ch = true;
                            }
                        }
                    });
                    ui.end_row();
                }
            });
            if ch {
                if input {
                    prefs.io.set_input(f, map);
                } else {
                    prefs.io.set_output(f, map);
                }
            }
            ui.label(RichText::new(tx("Il formato qui cambia solo la disposizione delle uscite; quello del progetto si sceglie in Impostazioni progetto ▸ Audio.", "The format here only changes the routing layout; the project format is set in Project Settings ▸ Audio.")).size(10.0).color(theme::TEXT_DIM));
        }
    });
    if prefs != app.surpan.prefs {
        app.surpan.prefs = prefs;
        app.surpan.save();
    }
    app.surpan.io_tab = tab;
    app.surpan.io_open = open;
}

/// Menu Ordine canali (anche per altre schede delle impostazioni).
pub fn meter_order_combo(ui: &mut Ui, order: &mut MeterOrder) {
    egui::ComboBox::from_label(tx("Ordine canali", "Channel Order")).selected_text(order.name()).show_ui(ui, |ui| {
        for o in MeterOrder::ALL {
            crate::theme::sel_value(ui, order, o, o.name());
        }
    });
}

// ------------------------------------------------------------------ impostazioni del progetto

/// Impostazioni progetto ▸ Audio ▸ Generali: Spatial Audio e Formato surround. Restituisce la
/// frequenza dei fotogrammi quando Dolby Atmos la porta a 24 fps.
pub fn project_audio_settings(ui: &mut Ui, p: &mut engine::Project) -> Option<f32> {
    let mut fps = None;
    ui.add_space(6.0);
    let mut spatial = p.surround.spatial;
    let mut f = p.surround.format;
    egui::Grid::new("ps_surround").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label(tx("Formato surround", "Surround Format"));
        format_combo(ui, "ps_surfmt", &mut f, p.surround.atmos());
        ui.end_row();
        ui.label(tx("Spatial Audio", "Spatial Audio"));
        spatial_combo(ui, "ps_spatial", &mut spatial);
        ui.end_row();
    });
    if f != p.surround.format {
        p.surround.format = f;
    }
    if spatial != p.surround.spatial {
        sur::set_spatial(p, spatial);
        if spatial == sur::SpatialAudio::DolbyAtmos {
            fps = Some(24.0);
        }
    }
    if p.surround.atmos() {
        let sr = p.settings.sample_rate;
        if sr != 0 && sr != 48000 && sr != 96000 {
            ui.label(RichText::new(tx("Dolby Atmos lavora a 48 o 96 kHz: Sonora converte in tempo reale.", "Dolby Atmos works at 48 or 96 kHz: Sonora converts in real time.")).size(10.0).color(theme::TEXT_DIM));
        }
    }
    fps
}

pub fn spatial_combo(ui: &mut Ui, id: &str, s: &mut sur::SpatialAudio) {
    let name = |s: sur::SpatialAudio| match s {
        sur::SpatialAudio::Off => tx("Off", "Off"),
        sur::SpatialAudio::DolbyAtmos => "Dolby Atmos",
    };
    egui::ComboBox::from_id_salt(id).selected_text(name(*s)).show_ui(ui, |ui| {
        for x in [sur::SpatialAudio::Off, sur::SpatialAudio::DolbyAtmos] {
            crate::theme::sel_value(ui, s, x, name(x));
        }
    });
}

/// Menu Formato surround (con Dolby Atmos solo 5.1, 7.1 e 7.1.2).
pub fn format_combo(ui: &mut Ui, id: &str, f: &mut SurroundFormat, atmos: bool) {
    let list: &[SurroundFormat] = if atmos { &SurroundFormat::ATMOS } else { &SurroundFormat::ALL };
    egui::ComboBox::from_id_salt(id).selected_text(f.name()).show_ui(ui, |ui| {
        for x in list {
            crate::theme::sel_value(ui, f, *x, x.name());
        }
    });
}

/// Nuovo progetto (Scegli un progetto ▸ Dettagli): formato surround e Spatial Audio.
pub fn apply_new_project(p: &mut engine::Project, f: SurroundFormat, spatial: sur::SpatialAudio) {
    if spatial == sur::SpatialAudio::DolbyAtmos {
        sur::set_spatial(p, spatial);
        p.surround.format = if SurroundFormat::ATMOS.contains(&f) { f } else { SurroundFormat::F712 };
    } else {
        p.surround.format = f;
    }
}

/// Spatial Audio scelto nei Dettagli: 24 fps e formato 7.1.2 (modificabili).
pub fn chooser_spatial_changed(spatial: sur::SpatialAudio, f: &mut SurroundFormat, fps: &mut f32) {
    if spatial == sur::SpatialAudio::DolbyAtmos {
        *f = SurroundFormat::F712;
        *fps = 24.0;
    } else if *f == SurroundFormat::F712 {
        *f = SurroundFormat::F51;
    }
}

// ------------------------------------------------------------------ automazione

/// Parametri del panner nel sottomenu Principale del menu dei parametri di automazione.
pub fn automation_params(app: &SonoraApp, t: &engine::Track) -> Vec<AutoParam> {
    if !active(app) {
        return Vec::new();
    }
    sur::automation_params(t, app.project.surround.atmos())
}

/// Parametri del panner cambiati dall'utente (registrazione Touch/Latch/Write).
pub fn changed_params(before: &engine::Track, now: &engine::Track) -> Vec<AutoParam> {
    if before.surround == now.surround {
        return Vec::new();
    }
    (0..sur::SPATIAL_PARAMS.len() as u8).filter(|i| before.surround.get(*i) != now.surround.get(*i)).map(AutoParam::Spatial).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn conversioni_campo_pixel() {
        let c = pos2(100.0, 100.0);
        let p = unit_to_px(c, 50.0, 0.5, 1.0);
        assert_eq!(p, pos2(125.0, 50.0));
        let (x, y) = px_to_unit(c, 50.0, p);
        assert!(close(x, 0.5) && close(y, 1.0));
        // 0° davanti, 90° a destra.
        let (x, y) = at_angle(90.0, 1.0);
        assert!(close(x, 1.0) && close(y, 0.0));
        assert!(close(wrap180(190.0), -170.0) && close(wrap180(-190.0), 170.0) && close(wrap180(180.0), -180.0));
    }

    #[test]
    fn puck_angolo_e_diversity() {
        let mut ts = TrackSurround::default();
        // Sul bordo a destra: angolo 90°, diversity 0; al centro: diversity 1.
        drag_puck(&mut ts, 0, 1.0, 0.0, false, false);
        assert!(close(ts.angle, 90.0) && close(ts.diversity, 0.0));
        drag_puck(&mut ts, 0, 0.0, 0.5, false, false);
        assert!(close(ts.angle, 0.0) && close(ts.diversity, 0.5));
        // Ctrl: diversity bloccata; Ctrl+Maiusc: angolo bloccato.
        drag_puck(&mut ts, 0, -1.0, 0.0, true, false);
        assert!(close(ts.angle, -90.0) && close(ts.diversity, 0.5));
        drag_puck(&mut ts, 0, 0.0, -0.2, false, true);
        assert!(close(ts.angle, -90.0) && close(ts.diversity, 0.8));
        // Alt+clic: predefiniti.
        ts.reset_puck();
        assert_eq!((ts.angle, ts.diversity), (0.0, 0.0));
        // Sferica: la distanza dal centro dà l'elevazione.
        ts.spherical = true;
        drag_puck(&mut ts, 0, 0.0, 0.0, false, false);
        assert!(close(ts.elevation, 90.0));
    }

    #[test]
    fn puck_stereo_spread() {
        let mut ts = TrackSurround::default();
        let pk = stereo_pucks(&ts);
        // Spread 90°: L a −45°, R a +45° sul bordo.
        assert!(close(pk[0].0, -(45f32.to_radians().sin())) && close(pk[1].0, 45f32.to_radians().sin()));
        // Trascinando R a 90° lo spread diventa 180°; L oltre il centro inverte i canali.
        let (x, y) = at_angle(90.0, 1.0);
        drag_puck(&mut ts, 2, x, y, false, false);
        assert!(close(ts.spread, 180.0));
        let (x, y) = at_angle(30.0, 1.0);
        drag_puck(&mut ts, 1, x, y, false, false);
        assert!(close(ts.spread, -60.0));
        // Il puck centrale mantiene lo spread.
        drag_puck(&mut ts, 0, 0.0, -1.0, false, false);
        assert!(close(ts.spread, -60.0) && close(ts.angle.abs(), 180.0));
    }

    #[test]
    fn riquadro_separazione() {
        let mut ts = TrackSurround::default();
        ts.separation = true;
        let f = separation_frame(&ts);
        assert!(close(f[1].0, 0.9) && close(f[1].1, 0.9));
        // Spigolo davanti a destra: XF e Y.
        assert_eq!(separation_hit(&ts, 0.9, 0.9, 0.05), Some(1));
        drag_separation(&mut ts, 1, 0.575, 0.25);
        assert!(close(ts.xf, 0.5) && close(ts.sep_y, 0.0) && close(ts.xr, 1.0));
        // Lato destro: XF e XR insieme.
        drag_separation(&mut ts, 7, 0.25, 0.0);
        assert!(close(ts.xf, 0.0) && close(ts.xr, 0.0));
        ts.reset_separation();
        assert_eq!((ts.xf, ts.xr, ts.sep_y), (1.0, 1.0, 1.0));
        // Alt+clic su un campo: valore predefinito.
        ts.xf = 0.3;
        reset_param(&mut ts, 6);
        assert_eq!(ts.xf, 1.0);
        ts.lfe_db = 0.0;
        reset_param(&mut ts, 5);
        assert_eq!(ts.lfe_db, sur::MINUS_INF_DB);
    }

    #[test]
    fn oggetto_3d() {
        let mut ts = TrackSurround::default();
        drag_object(&mut ts, 0, 0, -0.5, -1.0);
        assert!(close(ts.obj.x, -0.5) && close(ts.obj.y, -1.0) && close(ts.obj.z, 0.0));
        // Griglia inferiore: su/giù (−1 pavimento → 0, +1 → soffitto).
        drag_object(&mut ts, 1, 0, -0.5, 1.0);
        assert!(close(ts.obj.z, 1.0) && close(ts.obj.y, -1.0));
        // L e R cambiano lo spread; oltre il centro si invertono.
        drag_object(&mut ts, 0, 2, 0.0, 0.0);
        assert!(close(ts.obj.spread, 0.5));
        drag_object(&mut ts, 0, 1, 0.0, 0.0);
        assert!(close(ts.obj.spread, -0.5));
        let pts = ts.object_points(true);
        assert!(pts[0][0] > pts[1][0]);
        reset_object(&mut ts);
        assert_eq!((ts.obj.x, ts.obj.y, ts.obj.z), (0.0, 1.0, 0.0));
    }

    #[test]
    fn uscita_formato_e_misuratori() {
        let mut p = engine::Project::default();
        let a = p.add_track(engine::InstrumentKind::Audio);
        let b = p.add_track(engine::InstrumentKind::Audio);
        assert!(!sur::is_surround(&p));
        assert!(!input_formats(false).contains(&engine::InputFormat::Surround));
        assert!(input_formats(true).contains(&engine::InputFormat::Surround));
        // Output ▸ Surround su più tracce: il progetto diventa surround.
        assert!(apply_output(&mut p, &[a, b], Output::Surround));
        assert!(sur::is_surround(&p));
        // Un oggetto non è possibile senza Dolby Atmos.
        assert!(!apply_output(&mut p, &[a], Output::Object));
        let mut lv = [0f32; sur::NSPK];
        lv[Spk::C.idx()] = 0.5;
        let ch = meter_chans(&p, MeterOrder::Dts, &lv, 0).unwrap();
        // 5.1 DTS: L R Ls Rs C LFE.
        assert_eq!(ch.iter().map(|c| c.0).collect::<Vec<_>>(), vec![Spk::L, Spk::R, Spk::Ls, Spk::Rs, Spk::C, Spk::Lfe]);
        assert_eq!(ch[4].1, 0.5);
        let ch = meter_chans(&p, MeterOrder::Smpte, &lv, 0).unwrap();
        assert_eq!(ch[2].0, Spk::C);
        // Ritorno a stereo.
        assert!(apply_output(&mut p, &[a, b], Output::Master));
        assert!(!sur::is_surround(&p));
        assert!(meter_chans(&p, MeterOrder::Dts, &lv, 0).is_none());
    }

    #[test]
    fn nuovo_progetto_surround() {
        let mut p = engine::Project::default();
        apply_new_project(&mut p, SurroundFormat::F714, sur::SpatialAudio::Off);
        assert_eq!(p.surround.format, SurroundFormat::F714);
        let mut p = engine::Project::default();
        apply_new_project(&mut p, SurroundFormat::F71, sur::SpatialAudio::DolbyAtmos);
        assert!(p.surround.atmos() && p.surround.format == SurroundFormat::F71 && p.frame_rate == 24.0);
        // Dettagli: Dolby Atmos porta 7.1.2 e 24 fps.
        let (mut f, mut fps) = (SurroundFormat::F51, 25.0);
        chooser_spatial_changed(sur::SpatialAudio::DolbyAtmos, &mut f, &mut fps);
        assert_eq!((f, fps), (SurroundFormat::F712, 24.0));
    }

    #[test]
    fn automazione_del_panner() {
        let mut p = engine::Project::default();
        let id = p.add_track(engine::InstrumentKind::Audio);
        p.track_mut(id).unwrap().output = Output::Surround;
        let before = p.track(id).unwrap().clone();
        p.track_mut(id).unwrap().surround.angle = 45.0;
        p.track_mut(id).unwrap().surround.lfe_db = 0.0;
        assert_eq!(changed_params(&before, p.track(id).unwrap()), vec![AutoParam::Spatial(0), AutoParam::Spatial(5)]);
        // Il valore di automazione passa al panner.
        p.track_mut(id).unwrap().set_param_value(AutoParam::Spatial(1), 0.25);
        assert_eq!(p.track(id).unwrap().surround.diversity, 0.25);
    }

    #[test]
    fn preferenze_serializzate() {
        let mut s = SurPrefs::default();
        s.meter_order = MeterOrder::Film;
        s.io.set_output(SurroundFormat::F51, vec![6, 5, 4, 3, 2, 1]);
        s.default_panner = Some(TrackSurround { angle: 30.0, ..Default::default() });
        let j = serde_json::to_string(&s).unwrap();
        let b: SurPrefs = serde_json::from_str(&j).unwrap();
        assert_eq!(b, s);
        assert_eq!(b.io.out_for(SurroundFormat::F51, Spk::L), 6);
    }
}
