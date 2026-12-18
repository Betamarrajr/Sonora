//! Step Editor (regioni MIDI) e Step Sequencer (regioni motivo).
//!
//! Lo Step Editor mostra le note come griglia; lo Step Sequencer mostra un pattern
//! con righe per nota, velocity bar, tie, chance, rotazione e loop per riga.

use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2};
use engine::{Note, PPQ};
use engine::lang::tx;
use engine::{Step, StepEditMode, StepPattern, StepPlayMode, StepRate, StepRow};

use crate::app::SonoraApp;
use crate::theme;

// ── Step Editor (regioni MIDI normali) ──────────────────────────────────────
//
// Come in Logic: corsie (Lane) raccolte in un Set di corsie; ogni corsia mostra una nota
// (velocity) o un controller come barre verticali sulla griglia.

/// Contenuto di una corsia.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LaneKind {
    /// Velocity di tutte le note (None) o di una sola altezza.
    Velocity(Option<u8>),
    Ctrl(engine::CtrlKind, u8),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub name: String,
    pub kind: LaneKind,
    pub grid: u64,
    pub pen: f32,
    pub delay: i64,
    /// Larghezza penna "Lunghezza nota": le note si vedono lunghe quanto sono (solo Stato Nota).
    pub note_len: bool,
    /// Stile: 0 Senza cornici, 1 Valori con cornice.
    pub style: u8,
    /// Lunghezza delle note nuove (tick).
    pub length: u64,
    /// Canale MIDI (0 = tutti i canali, casella spenta).
    pub channel: u8,
    /// Modalità charleston: nelle corsie adiacenti del gruppo c'è un solo evento per posizione.
    pub hihat: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LaneSet {
    pub name: String,
    pub lanes: Vec<Lane>,
}

impl Lane {
    fn new(name: &str, kind: LaneKind) -> Lane {
        Lane { name: name.into(), kind, grid: PPQ / 4, pen: 6.0, delay: 0, note_len: false, style: 0, length: PPQ / 4, channel: 0, hihat: false }
    }
}

fn midi_controls() -> Vec<Lane> {
    use engine::CtrlKind as K;
    vec![
        Lane::new(tx("Velocity nota", "Note Velocity"), LaneKind::Velocity(None)),
        Lane::new("Volume", LaneKind::Ctrl(K::Control, 7)),
        Lane::new("Pan", LaneKind::Ctrl(K::Control, 10)),
        Lane::new("Modulation", LaneKind::Ctrl(K::Control, 1)),
        Lane::new("Expression", LaneKind::Ctrl(K::Control, 11)),
        Lane::new("Sustain", LaneKind::Ctrl(K::Control, 64)),
        Lane::new("Pitch Bend", LaneKind::Ctrl(K::PitchBend, 0)),
        Lane::new("Aftertouch", LaneKind::Ctrl(K::Aftertouch, 0)),
    ]
}

fn gm_drums() -> Vec<Lane> {
    [(36, "Kick 1"), (38, "Snare 1"), (37, "Side Stick"), (39, "Clap"), (42, "Hi-Hat Closed"), (44, "Hi-Hat Pedal"), (46, "Hi-Hat Open"), (41, "Low Tom"), (45, "Mid Tom"), (48, "High Tom"), (49, "Crash"), (51, "Ride")]
        .iter()
        .map(|(p, n)| Lane { hihat: matches!(p, 42 | 44 | 46), ..Lane::new(n, LaneKind::Velocity(Some(*p))) })
        .collect()
}

/// Set Automatico: velocity più i controller usati dalla regione.
fn automatic(r: &engine::Region) -> Vec<Lane> {
    let mut v = vec![Lane::new(tx("Velocity nota", "Note Velocity"), LaneKind::Velocity(None))];
    let mut used: Vec<(engine::CtrlKind, u8)> = r.ctrl.iter().map(|e| (e.kind, e.num)).collect();
    used.sort();
    used.dedup();
    for (k, n) in used {
        let name = match k {
            engine::CtrlKind::Control => {
                let s = engine::cc_name(n);
                if s.is_empty() { format!("Control {n}") } else { s.to_string() }
            }
            engine::CtrlKind::PitchBend => "Pitch Bend".into(),
            engine::CtrlKind::Aftertouch => "Aftertouch".into(),
            engine::CtrlKind::PolyAftertouch => "Poly Aftertouch".into(),
            engine::CtrlKind::Program => tx("Programma", "Program").into(),
        };
        v.push(Lane::new(&name, LaneKind::Ctrl(k, n)));
    }
    v
}

const LANE_H: f32 = 46.0;
const NAME_W: f32 = 120.0;

pub fn show(app: &mut SonoraApp, ui: &mut Ui) {
    let Some(region) = app.selected_region_ref().cloned() else {
        ui.label(RichText::new(tx("Seleziona una regione MIDI", "Select a MIDI region")).color(theme::TEXT_DIM));
        return;
    };
    if region.pattern.is_some() {
        // Disegnato da crate::stepseq (piano.rs instrada le regioni motivo).
        return;
    }
    // Set di corsie: 0 = Automatico, poi i set dell'utente.
    let lanes: Vec<Lane> = match app.se_set {
        0 => automatic(&region),
        k => app.se_sets.get(k - 1).map(|s| s.lanes.clone()).unwrap_or_else(|| automatic(&region)),
    };
    app.se_lane = app.se_lane.min(lanes.len().saturating_sub(1));
    // In Logic i menu locali dell'editor stanno su una barra più chiara.
    egui::Frame::new().fill(theme::MENU_LOCAL).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            crate::theme::menu_btn(ui, tx("Corsie", "Lanes"), |ui| lanes_menu(app, ui, &region, &lanes));
            crate::theme::menu_btn(ui, tx("Modifica", "Edit"), |ui| {
                if crate::theme::btn(ui, tx("Elimina gli eventi della corsia", "Delete Lane Events")).clicked() {
                    if let Some(l) = lanes.get(app.se_lane).cloned() {
                        clear_lane(app, &l);
                    }
                    ui.close();
                }
            });
            crate::theme::menu_btn(ui, tx("Funzioni", "Functions"), |ui| {
                if crate::theme::btn(ui, tx("Trasformazione MIDI…", "MIDI Transform…")).clicked() {
                    app.win.transform = Some(Default::default());
                    ui.close();
                }
            });
            crate::theme::menu_btn(ui, tx("Vista", "View"), |ui| {
                if crate::theme::sel_label(ui, !app.se_hide_inspector, tx("Mostra inspector", "Show Inspector")).clicked() {
                    app.se_hide_inspector = !app.se_hide_inspector;
                    ui.close();
                }
            });
            ui.separator();
            ui.label(RichText::new(tx("Set di corsie:", "Lane Set:")).color(theme::TEXT_DIM));
            let cur = if app.se_set == 0 { tx("Automatico", "Automatic").to_string() } else { app.se_sets.get(app.se_set - 1).map(|s| s.name.clone()).unwrap_or_default() };
            crate::theme::menu_btn(ui, cur, |ui| {
                if crate::theme::sel_label(ui, app.se_set == 0, tx("Automatico", "Automatic")).clicked() {
                    app.se_set = 0;
                    ui.close();
                }
                for k in 0..app.se_sets.len() {
                    let n = app.se_sets[k].name.clone();
                    if crate::theme::sel_label(ui, app.se_set == k + 1, n).clicked() {
                        app.se_set = k + 1;
                        ui.close();
                    }
                }
                ui.separator();
                if ui.add(crate::theme::selb(ui, app.se_auto_define, tx("Definizione automatica", "Auto Define"))).clicked() {
                    app.se_auto_define = !app.se_auto_define;
                    ui.close();
                }
                if crate::theme::sel_label(ui, app.se_fix.is_some(), tx("Fissa valore", "Fix Value")).clicked() {
                    app.se_fix = if app.se_fix.is_some() { None } else { Some(0.75) };
                    ui.close();
                }
                ui.separator();
                if crate::theme::btn(ui, tx("Rinomina set di corsie…", "Rename Lane Set…")).clicked() {
                    app.se_renaming = app.se_set > 0;
                    ui.close();
                }
                if ui.add_enabled(app.se_set > 0, crate::theme::btnw(ui, tx("Elimina set di corsie", "Delete Lane Set"))).clicked() {
                    app.se_sets.remove(app.se_set - 1);
                    app.se_set = 0;
                    ui.close();
                }
            });
            if app.se_renaming {
                if let Some(s) = app.se_sets.get_mut(app.se_set.wrapping_sub(1)) {
                    if ui.text_edit_singleline(&mut s.name).lost_focus() {
                        app.se_renaming = false;
                    }
                } else {
                    app.se_renaming = false;
                }
            }
        });
    });
    ui.separator();
    let mut area = ui.available_rect_before_wrap();
    // Inspector della corsia.
    if !app.se_hide_inspector {
        let insp = Rect::from_min_size(area.min, Vec2::new(190.0, area.height()));
        let mut iu = ui.new_child(egui::UiBuilder::new().max_rect(insp.shrink(4.0)));
        lane_inspector(app, &mut iu, &lanes);
        area.min.x += 194.0;
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    let ui = &mut child;
    let ppt = (app.pr_px_per_beat / PPQ as f32).max(0.05);
    egui::ScrollArea::both().id_salt("step_editor_scroll").show(ui, |ui| {
        let w = NAME_W + region.length as f32 * ppt + 20.0;
        for (li, lane) in lanes.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, LANE_H), Sense::click_and_drag());
            let p = ui.painter();
            let name_r = Rect::from_min_size(rect.min, Vec2::new(NAME_W, LANE_H));
            let sel = app.se_lane == li;
            let sel = sel || app.se_all_lanes;
            p.rect_filled(name_r, 0.0, if sel { theme::LANE_SEL } else { theme::PANEL_DARK });
            p.text(name_r.left_center() + Vec2::new(16.0, 0.0), Align2::LEFT_CENTER, &lane.name, FontId::proportional(10.5), theme::TEXT);
            // Punto a sinistra del nome: gruppo charleston (corsie di nota adiacenti).
            if matches!(lane.kind, LaneKind::Velocity(Some(_))) {
                let dot = Rect::from_center_size(name_r.left_center() + Vec2::new(8.0, 0.0), Vec2::splat(10.0));
                p.circle(dot.center(), 3.5, if lane.hihat { theme::ACCENT } else { Color32::TRANSPARENT }, Stroke::new(1.0, theme::TEXT_DIM));
                if ui.interact(dot, ui.id().with(("se_hh", li)), Sense::click()).on_hover_text(tx("Modalità charleston", "Hi-Hat Mode")).clicked() {
                    let mut l = lane.clone();
                    l.hihat = !l.hihat;
                    set_lane(app, &lanes, li, l);
                }
            }
            let lr = Rect::from_min_max(pos2(rect.left() + NAME_W, rect.top()), rect.max);
            p.rect_filled(lr, 0.0, Color32::from_gray(30));
            // Griglia.
            let g = lane.grid.max(1);
            let mut t = 0;
            while t <= region.length {
                let x = lr.left() + t as f32 * ppt;
                let c = if t % (PPQ * 4) == 0 { Color32::from_gray(80) } else if t % PPQ == 0 { Color32::from_gray(55) } else { Color32::from_gray(40) };
                p.line_segment([pos2(x, lr.top()), pos2(x, lr.bottom())], Stroke::new(1.0, c));
                t += g;
            }
            // Barre dei valori.
            let bar = |v: f32, tick: u64, len: u64, col: Color32| {
                let x = lr.left() + tick as f32 * ppt;
                let h = (lr.height() - 4.0) * v.clamp(0.0, 1.0);
                // Larghezza: penna, o la lunghezza della nota con "Lunghezza nota".
                let w = if lane.note_len && len > 0 { (len as f32 * ppt).max(2.0) } else { lane.pen };
                if lane.style == 1 {
                    p.rect_stroke(Rect::from_min_max(pos2(x + 1.0, lr.top() + 2.0), pos2(x + 1.0 + w, lr.bottom() - 2.0)), 1.0, Stroke::new(1.0, col.gamma_multiply(0.7)), egui::StrokeKind::Inside);
                }
                p.rect_filled(Rect::from_min_max(pos2(x + 1.0, lr.bottom() - 2.0 - h), pos2(x + 1.0 + w, lr.bottom() - 2.0)), 1.0, col);
            };
            match lane.kind {
                LaneKind::Velocity(pitch) => {
                    for n in region.notes.iter().filter(|n| pitch.is_none_or(|pp| pp == n.pitch)) {
                        bar(n.velocity as f32 / 127.0, n.start, n.length, if n.muted { Color32::from_gray(90) } else { theme::METER_GREEN });
                    }
                }
                LaneKind::Ctrl(k, num) => {
                    for e in region.ctrl.iter().filter(|e| e.kind == k && (k != engine::CtrlKind::Control || e.num == num)) {
                        let v = if k == engine::CtrlKind::PitchBend { (e.value + 8192) as f32 / 16383.0 } else { e.value as f32 / 127.0 };
                        bar(v, e.tick, 0, theme::METER_GREEN);
                    }
                }
            }
            if resp.clicked() || resp.drag_started() {
                app.se_lane = li;
                app.se_all_lanes = false;
            }
            // Disegno con il mouse: clic/trascinamento scrive (o modifica) il valore allo step.
            if let Some(pt) = resp.interact_pointer_pos().filter(|pt| pt.x >= lr.left()) {
                if resp.clicked() || resp.dragged() {
                    let tick = (((pt.x - lr.left()) / ppt) as u64 / g * g).min(region.length.saturating_sub(1));
                    let mut v = ((lr.bottom() - 2.0 - pt.y) / (lr.height() - 4.0)).clamp(0.0, 1.0);
                    let erase = ui.input(|i| i.modifiers.shift);
                    // Fissa valore: i nuovi eventi prendono il valore preimpostato; un clic su un
                    // evento esistente lo prende come valore preimpostato (e non lo cambia).
                    if let Some(fv) = app.se_fix {
                        if resp.clicked() {
                            if let Some(ev) = lane_value_at(&region, lane, tick, g) {
                                app.se_fix = Some(ev);
                                continue;
                            }
                        }
                        if lane_value_at(&region, lane, tick, g).is_some() {
                            continue;
                        }
                        v = fv;
                    }
                    write_lane(app, &lanes, li, tick, g, v, erase, resp.clicked());
                }
            }
        }
    });
}

/// Valore (0..1) dell'evento della corsia allo step, se c'è.
fn lane_value_at(r: &engine::Region, lane: &Lane, tick: u64, g: u64) -> Option<f32> {
    match lane.kind {
        LaneKind::Velocity(pitch) => r.notes.iter().find(|n| n.start >= tick && n.start < tick + g && pitch.is_none_or(|p| p == n.pitch)).map(|n| n.velocity as f32 / 127.0),
        LaneKind::Ctrl(k, num) => r.ctrl.iter().find(|e| e.kind == k && (k != engine::CtrlKind::Control || e.num == num) && e.tick >= tick && e.tick < tick + g).map(|e| if k == engine::CtrlKind::PitchBend { (e.value + 8192) as f32 / 16383.0 } else { e.value as f32 / 127.0 }),
    }
}

/// Corsie del gruppo charleston che contiene la corsia `li` (corsie adiacenti in modalità charleston).
fn hihat_group(lanes: &[Lane], li: usize) -> Vec<u8> {
    if !lanes.get(li).is_some_and(|l| l.hihat) {
        return Vec::new();
    }
    let mut a = li;
    while a > 0 && lanes[a - 1].hihat {
        a -= 1;
    }
    let mut b = li;
    while b + 1 < lanes.len() && lanes[b + 1].hihat {
        b += 1;
    }
    lanes[a..=b].iter().filter_map(|l| if let LaneKind::Velocity(Some(p)) = l.kind { Some(p) } else { None }).collect()
}

fn write_lane(app: &mut SonoraApp, lanes: &[Lane], li: usize, tick: u64, g: u64, v: f32, erase: bool, click: bool) {
    let Some(lane) = lanes.get(li).cloned() else { return };
    let group = hihat_group(lanes, li);
    let vel = (v * 127.0).round().max(1.0) as u8;
    let Some(r) = app.selected_region_mut() else { return };
    let at = (tick as i64 + lane.delay).max(0) as u64;
    match lane.kind {
        LaneKind::Velocity(pitch) => {
            let hit: Vec<usize> = r.notes.iter().enumerate().filter(|(_, n)| n.start >= tick && n.start < tick + g && pitch.is_none_or(|p| p == n.pitch)).map(|(i, _)| i).collect();
            if erase {
                for i in hit.into_iter().rev() {
                    r.notes.remove(i);
                }
            } else if hit.is_empty() {
                // Corsia di una nota (kit): un clic crea la nota, lunga quanto "Lunghezza" e
                // spostata del Ritardo; in modalità charleston toglie le note del gruppo allo step.
                if let (Some(p), true) = (pitch, click) {
                    if !group.is_empty() {
                        r.notes.retain(|n| !(group.contains(&n.pitch) && n.pitch != p && n.start >= tick && n.start < tick + g));
                    }
                    r.notes.push(Note::new(p, at, lane.length.max(1), vel));
                    r.notes.sort_by_key(|n| (n.start, n.pitch));
                }
            } else {
                for i in hit {
                    r.notes[i].velocity = vel;
                }
            }
        }
        LaneKind::Ctrl(k, num) => {
            let same = |e: &engine::CtrlEvent| e.kind == k && (k != engine::CtrlKind::Control || e.num == num) && e.tick >= tick && e.tick < tick + g;
            r.ctrl.retain(|e| !same(e));
            if !erase {
                let value = if k == engine::CtrlKind::PitchBend { (v * 16383.0) as i32 - 8192 } else { (v * 127.0).round() as i32 };
                r.ctrl.push(engine::CtrlEvent { tick: at, kind: k, num, value, channel: lane.channel });
                r.ctrl.sort_by_key(|e| e.tick);
            }
        }
    }
}

/// Sostituisce una corsia (il set Automatico diventa un set dell'utente).
fn set_lane(app: &mut SonoraApp, lanes: &[Lane], li: usize, l: Lane) {
    if app.se_set == 0 {
        let mut v = lanes.to_vec();
        if li < v.len() {
            v[li] = l;
        }
        app.se_sets.push(LaneSet { name: engine::tf!("Set di corsie {}", "Lane Set {}", app.se_sets.len() + 1), lanes: v });
        app.se_set = app.se_sets.len();
    } else if let Some(x) = app.se_sets.get_mut(app.se_set - 1).and_then(|s| s.lanes.get_mut(li)) {
        *x = l;
    }
}

/// Converti corsia: gli eventi della corsia diventano del tipo della corsia di destinazione,
/// con gli stessi valori (es. Volume → Pan).
fn convert_lane(app: &mut SonoraApp, from: &Lane, to: LaneKind) {
    let Some(r) = app.selected_region_mut() else { return };
    let LaneKind::Ctrl(fk, fnum) = from.kind else {
        if let (LaneKind::Velocity(Some(a)), LaneKind::Velocity(Some(b))) = (from.kind, to) {
            for n in r.notes.iter_mut().filter(|n| n.pitch == a) {
                n.pitch = b;
            }
        }
        return;
    };
    let LaneKind::Ctrl(tk, tnum) = to else { return };
    for e in r.ctrl.iter_mut().filter(|e| e.kind == fk && (fk != engine::CtrlKind::Control || e.num == fnum)) {
        let v = if fk == engine::CtrlKind::PitchBend { (e.value + 8192) as f32 / 16383.0 } else { e.value as f32 / 127.0 };
        e.kind = tk;
        e.num = tnum;
        e.value = if tk == engine::CtrlKind::PitchBend { (v * 16383.0) as i32 - 8192 } else { (v * 127.0).round() as i32 };
    }
}

/// Corsie per tutti i tipi di evento della regione (Crea più corsie ▸ Tutti).
fn lanes_for_events(r: &engine::Region) -> Vec<Lane> {
    let mut v = automatic(r);
    let mut pitches: Vec<u8> = r.notes.iter().map(|n| n.pitch).collect();
    pitches.sort_unstable();
    pitches.dedup();
    v.extend(pitches.into_iter().rev().map(|p| Lane::new(&note_name(p), LaneKind::Velocity(Some(p)))));
    v
}

fn clear_lane(app: &mut SonoraApp, lane: &Lane) {
    let Some(r) = app.selected_region_mut() else { return };
    match lane.kind {
        LaneKind::Velocity(Some(p)) => r.notes.retain(|n| n.pitch != p),
        LaneKind::Velocity(None) => {}
        LaneKind::Ctrl(k, num) => r.ctrl.retain(|e| !(e.kind == k && (k != engine::CtrlKind::Control || e.num == num))),
    }
}

/// Menu Corsie (K: Lanes).
fn lanes_menu(app: &mut SonoraApp, ui: &mut Ui, region: &engine::Region, lanes: &[Lane]) {
    let mut new_set = |app: &mut SonoraApp, name: String, lanes: Vec<Lane>| {
        app.se_sets.push(LaneSet { name, lanes });
        app.se_set = app.se_sets.len();
        app.se_lane = 0;
    };
    if crate::theme::btn(ui, tx("Nuovo set di corsie", "New Lane Set")).clicked() {
        new_set(app, engine::tf!("Set di corsie {}", "Lane Set {}", app.se_sets.len() + 1), midi_controls());
        ui.close();
    }
    if crate::theme::btn(ui, tx("Nuovo set di corsie per batteria GM", "New Lane Set for GM Drums")).clicked() {
        new_set(app, tx("Kit batteria GM", "GM Drum Kit").into(), gm_drums());
        ui.close();
    }
    if crate::theme::btn(ui, tx("Nuovo set di corsie per gli eventi attuali", "New Lane Set for Current Events")).clicked() {
        let mut v = automatic(region);
        let mut pitches: Vec<u8> = region.notes.iter().map(|n| n.pitch).collect();
        pitches.sort_unstable();
        pitches.dedup();
        v.extend(pitches.into_iter().rev().map(|p| Lane::new(&note_name(p), LaneKind::Velocity(Some(p)))));
        new_set(app, tx("Eventi attuali", "Current Events").into(), v);
        ui.close();
    }
    let user = app.se_set > 0;
    if ui.add_enabled(user, crate::theme::btnw(ui, tx("Cancella set di corsie", "Clear Lane Set"))).clicked() {
        if let Some(s) = app.se_sets.get_mut(app.se_set - 1) {
            s.lanes.clear();
        }
        ui.close();
    }
    if ui.add_enabled(user, crate::theme::btnw(ui, tx("Elimina set di corsie", "Delete Lane Set"))).clicked() {
        app.se_sets.remove(app.se_set - 1);
        app.se_set = 0;
        ui.close();
    }
    ui.separator();
    // Le modifiche delle corsie del set Automatico creano un set dell'utente, come in Logic.
    let ensure_user = |app: &mut SonoraApp| {
        if app.se_set == 0 {
            app.se_sets.push(LaneSet { name: engine::tf!("Set di corsie {}", "Lane Set {}", app.se_sets.len() + 1), lanes: lanes.to_vec() });
            app.se_set = app.se_sets.len();
        }
    };
    // Crea corsia: copia della corsia selezionata, inserita al suo posto (le seguenti scendono);
    // poi si cambia nell'inspector.
    if ui.add(crate::theme::btnw(ui, tx("Crea corsia", "Create Lane")).shortcut_text("Alt+Ctrl+N")).clicked() {
        ensure_user(app);
        let k = app.se_set - 1;
        let l = lanes.get(app.se_lane).cloned().unwrap_or_else(|| midi_controls().remove(1));
        let at = app.se_lane.min(app.se_sets[k].lanes.len());
        app.se_sets[k].lanes.insert(at, l);
        ui.close();
    }
    crate::theme::menu_btn(ui, tx("Crea più corsie…", "Create Multiple Lanes…"), |ui| {
        let all = lanes_for_events(region);
        if crate::theme::btn(ui, tx("Tutti", "All")).clicked() {
            ensure_user(app);
            let k = app.se_set - 1;
            for l in all.clone() {
                if !app.se_sets[k].lanes.iter().any(|x| x.kind == l.kind) {
                    app.se_sets[k].lanes.push(l);
                }
            }
            ui.close();
        }
        ui.separator();
        for l in all {
            if crate::theme::btn(ui, &l.name).clicked() {
                ensure_user(app);
                let k = app.se_set - 1;
                if !app.se_sets[k].lanes.iter().any(|x| x.kind == l.kind) {
                    app.se_sets[k].lanes.push(l);
                }
                ui.close();
            }
        }
    });
    if ui.add_enabled(!lanes.is_empty(), crate::theme::btnw(ui, tx("Elimina corsia", "Delete Lane"))).clicked() {
        ensure_user(app);
        let k = app.se_set - 1;
        if app.se_lane < app.se_sets[k].lanes.len() {
            app.se_sets[k].lanes.remove(app.se_lane);
        }
        ui.close();
    }
    crate::theme::menu_btn(ui, tx("Converti corsia…", "Convert Lane…"), |ui| {
        let from = lanes.get(app.se_lane).cloned();
        let mut targets = midi_controls();
        targets.remove(0);
        if let Some(LaneKind::Velocity(Some(_))) = from.as_ref().map(|l| l.kind) {
            targets = gm_drums();
        }
        for t in targets {
            if crate::theme::btn(ui, &t.name).clicked() {
                if let Some(f) = &from {
                    convert_lane(app, f, t.kind);
                    let mut nl = f.clone();
                    nl.kind = t.kind;
                    nl.name = t.name.clone();
                    set_lane(app, lanes, app.se_lane, nl);
                }
                ui.close();
            }
        }
    });
    if crate::theme::btn(ui, tx("Copia corsia", "Copy Lane")).clicked() {
        app.se_clip = lanes.get(app.se_lane).cloned();
        ui.close();
    }
    if ui.add_enabled(app.se_clip.is_some(), crate::theme::btnw(ui, tx("Incolla corsia", "Paste Lane"))).clicked() {
        ensure_user(app);
        let k = app.se_set - 1;
        if let Some(l) = app.se_clip.clone() {
            let at = (app.se_lane + 1).min(app.se_sets[k].lanes.len());
            app.se_sets[k].lanes.insert(at, l);
        }
        ui.close();
    }
    if crate::theme::btn(ui, tx("Seleziona tutte le corsie", "Select All Lanes")).clicked() {
        app.se_all_lanes = true;
        ui.close();
    }
}

/// Inspector della corsia: Nome, Griglia, Larghezza penna, Stile, Ritardo, Lunghezza, Stato,
/// Canale, Numero (manuale: "Lane parameters"). Con Seleziona tutte le corsie, Griglia, Penna,
/// Stile e Ritardo valgono per tutte.
fn lane_inspector(app: &mut SonoraApp, ui: &mut Ui, lanes: &[Lane]) {
    let Some(lane) = lanes.get(app.se_lane).cloned() else { return };
    let mut l = lane.clone();
    let dim = |s: &str| RichText::new(s.to_string()).size(11.0).color(theme::TEXT_DIM);
    ui.label(RichText::new(if app.se_all_lanes { tx("Tutte le corsie", "All Lanes").to_string() } else { engine::tf!("Corsia: {}", "Lane: {}", l.name) }).strong());
    egui::Grid::new("se_insp").num_columns(2).spacing([6.0, 4.0]).show(ui, |ui| {
        ui.label(dim(tx("Nome:", "Name:")));
        ui.add(egui::TextEdit::singleline(&mut l.name).desired_width(100.0));
        ui.end_row();
        ui.label(dim(tx("Griglia:", "Grid:")));
        let grids: [(u64, &str); 10] = [
            (PPQ * 4, tx("Nota da 1/1", "1/1 Note")),
            (PPQ * 2, tx("Nota da 1/2", "1/2 Note")),
            (PPQ, tx("Nota da 1/4", "1/4 Note")),
            (PPQ / 2, tx("Nota da 1/8", "1/8 Note")),
            (PPQ / 4, tx("Nota da 1/16", "1/16 Note")),
            (PPQ / 8, tx("Nota da 1/32", "1/32 Note")),
            (PPQ / 16, tx("Nota da 1/64", "1/64 Note")),
            (PPQ * 2 / 3, tx("Terzina da 1/4", "1/4 Triplet")),
            (PPQ / 3, tx("Terzina da 1/8", "1/8 Triplet")),
            (PPQ / 6, tx("Terzina da 1/16", "1/16 Triplet")),
        ];
        let cur = grids.iter().find(|g| g.0 == l.grid).map(|g| g.1).unwrap_or("");
        egui::ComboBox::from_id_salt("se_grid").selected_text(cur).show_ui(ui, |ui| {
            for (v, n) in grids {
                crate::theme::sel_value(ui, &mut l.grid, v, n);
            }
        });
        ui.end_row();
        ui.label(dim(tx("Larghezza penna:", "Pen Width:")));
        ui.horizontal(|ui| {
            ui.add_enabled(!l.note_len, egui::DragValue::new(&mut l.pen).range(1.0..=20.0));
            if matches!(l.kind, LaneKind::Velocity(_)) {
                crate::theme::check_box(ui, &mut l.note_len, tx("Lunghezza nota", "Note Length"));
            }
        });
        ui.end_row();
        ui.label(dim(tx("Stile:", "Style:")));
        let st = [tx("Senza cornici", "No Frames"), tx("Valori con cornice", "Framed Values")];
        egui::ComboBox::from_id_salt("se_style").selected_text(st[l.style as usize % 2]).show_ui(ui, |ui| {
            for (k, n) in st.iter().enumerate() {
                crate::theme::sel_value(ui, &mut l.style, k as u8, *n);
            }
        });
        ui.end_row();
        ui.label(dim(tx("Ritardo:", "Delay:")));
        ui.add(egui::DragValue::new(&mut l.delay).range(-(PPQ as i64)..=PPQ as i64).suffix(" tick"));
        ui.end_row();
        if matches!(l.kind, LaneKind::Velocity(_)) {
            ui.label(dim(tx("Lunghezza:", "Length:")));
            let (mut div, mut ticks) = ((l.length / (PPQ / 4)) as i64, (l.length % (PPQ / 4)) as i64);
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut div).range(0..=64));
                ui.add(egui::DragValue::new(&mut ticks).range(0..=(PPQ / 4) as i64 - 1));
            });
            l.length = (div as u64 * (PPQ / 4) + ticks as u64).max(1);
            ui.end_row();
        }
        ui.label(dim(tx("Stato:", "Status:")));
        let kinds: [(LaneKind, &str); 6] = [
            (LaneKind::Velocity(Some(36)), tx("Nota", "Note")),
            (LaneKind::Ctrl(engine::CtrlKind::Control, 7), tx("Controllo", "Control")),
            (LaneKind::Ctrl(engine::CtrlKind::Aftertouch, 0), "C-Press"),
            (LaneKind::Ctrl(engine::CtrlKind::PolyAftertouch, 60), "P-Press"),
            (LaneKind::Ctrl(engine::CtrlKind::Program, 0), tx("Modifica di programma", "Program Change")),
            (LaneKind::Ctrl(engine::CtrlKind::PitchBend, 0), "Pitch Bend"),
        ];
        let same = |a: LaneKind, b: LaneKind| match (a, b) {
            (LaneKind::Velocity(_), LaneKind::Velocity(_)) => true,
            (LaneKind::Ctrl(x, _), LaneKind::Ctrl(y, _)) => x == y,
            _ => false,
        };
        let cur = kinds.iter().find(|k| same(k.0, l.kind)).map(|k| k.1).unwrap_or("");
        egui::ComboBox::from_id_salt("se_status").selected_text(cur).show_ui(ui, |ui| {
            for (k, n) in kinds {
                if crate::theme::sel_label(ui, same(k, l.kind), n).clicked() && !same(k, l.kind) {
                    l.kind = k;
                }
            }
        });
        ui.end_row();
        ui.label(dim(tx("Canale MIDI:", "MIDI Channel:")));
        ui.horizontal(|ui| {
            let mut on = l.channel > 0;
            if crate::theme::check_box(ui, &mut on, "").changed() {
                l.channel = if on { 1 } else { 0 };
            }
            if l.channel > 0 {
                ui.add(egui::DragValue::new(&mut l.channel).range(1..=16));
            }
        });
        ui.end_row();
        ui.label(dim(match l.kind {
            LaneKind::Velocity(_) | LaneKind::Ctrl(engine::CtrlKind::PolyAftertouch, _) => tx("Tono:", "Pitch:"),
            _ => tx("Numero:", "Number:"),
        }));
        match &mut l.kind {
            LaneKind::Velocity(Some(n)) | LaneKind::Ctrl(engine::CtrlKind::PolyAftertouch, n) => {
                ui.add(egui::DragValue::new(n).range(0..=127).custom_formatter(|v, _| note_name(v as u8)));
            }
            LaneKind::Ctrl(engine::CtrlKind::Control, n) => {
                ui.add(egui::DragValue::new(n).range(0..=127).custom_formatter(|v, _| {
                    let s = engine::cc_name(v as u8);
                    if s.is_empty() { format!("{}", v as u8) } else { format!("{} {}", v as u8, s) }
                }));
            }
            _ => {
                ui.label("—");
            }
        }
        ui.end_row();
    });
    if l == lane {
        return;
    }
    if app.se_all_lanes {
        // Più corsie selezionate: cambiano insieme Griglia, Penna, Stile e Ritardo.
        let mut v = lanes.to_vec();
        for x in v.iter_mut() {
            x.grid = l.grid;
            x.pen = l.pen;
            x.style = l.style;
            x.delay = l.delay;
        }
        if app.se_set == 0 {
            app.se_sets.push(LaneSet { name: engine::tf!("Set di corsie {}", "Lane Set {}", app.se_sets.len() + 1), lanes: v });
            app.se_set = app.se_sets.len();
        } else if let Some(s) = app.se_sets.get_mut(app.se_set - 1) {
            s.lanes = v;
        }
    } else {
        set_lane(app, lanes, app.se_lane, l);
    }
}

/// Definizione automatica (Ctrl+A nello Step Editor): un evento cliccato nell'Elenco eventi diventa
/// una corsia del set; se la corsia esiste già viene solo selezionata.
pub fn auto_define(app: &mut SonoraApp, kind: LaneKind, name: String) {
    if !app.se_auto_define {
        return;
    }
    let Some(r) = app.selected_region_ref().cloned() else { return };
    let lanes: Vec<Lane> = if app.se_set == 0 { automatic(&r) } else { app.se_sets[app.se_set - 1].lanes.clone() };
    if let Some(i) = lanes.iter().position(|l| l.kind == kind) {
        app.se_lane = i;
        return;
    }
    if app.se_set == 0 {
        app.se_sets.push(LaneSet { name: engine::tf!("Set di corsie {}", "Lane Set {}", app.se_sets.len() + 1), lanes });
        app.se_set = app.se_sets.len();
    }
    let k = app.se_set - 1;
    app.se_sets[k].lanes.push(Lane::new(&name, kind));
    app.se_lane = app.se_sets[k].lanes.len() - 1;
}


// ── Step Sequencer (regioni motivo) ─────────────────────────────────────────

/// Colore delle regioni motivo e delle righe dello Step Sequencer.
pub const PATTERN_COLOR: Color32 = crate::stepseq::PATTERN_COLOR;

/// Scale del motivo: (nome IT, nome EN, intervalli).
pub const SCALES: [(&str, &str, &[u8]); 13] = [
    ("Maggiore (ionia)", "Major (Ionian)", &[0, 2, 4, 5, 7, 9, 11]),
    ("Minore naturale (eolia)", "Natural Minor (Aeolian)", &[0, 2, 3, 5, 7, 8, 10]),
    ("Dorica", "Dorian", &[0, 2, 3, 5, 7, 9, 10]),
    ("Frigia", "Phrygian", &[0, 1, 3, 5, 7, 8, 10]),
    ("Lidia", "Lydian", &[0, 2, 4, 6, 7, 9, 11]),
    ("Misolidia", "Mixolydian", &[0, 2, 4, 5, 7, 9, 10]),
    ("Locria", "Locrian", &[0, 1, 3, 5, 6, 8, 10]),
    ("Minore armonica", "Harmonic Minor", &[0, 2, 3, 5, 7, 8, 11]),
    ("Minore melodica", "Melodic Minor", &[0, 2, 3, 5, 7, 9, 11]),
    ("Pentatonica maggiore", "Major Pentatonic", &[0, 2, 4, 7, 9]),
    ("Pentatonica minore", "Minor Pentatonic", &[0, 3, 5, 7, 10]),
    ("Blues", "Blues", &[0, 3, 5, 6, 7, 10]),
    ("Cromatica", "Chromatic", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
];

pub const ROOTS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// Otto righe sulla scala (dalla tonica all'ottava sopra, dall'alto in basso): C3…C2 in Do maggiore.
fn scale_rows(root: u8, scale: u8, steps: u8) -> Vec<StepRow> {
    let iv = SCALES[scale as usize % SCALES.len()].2;
    let base = 48 + root % 12;
    let mut pitches: Vec<u8> = (0..8).map(|k| base + 12 * (k / iv.len()) as u8 + iv[k % iv.len()]).collect();
    if iv.len() == 7 {
        pitches[7] = base + 12;
    }
    pitches.reverse();
    pitches.into_iter().map(|p| StepRow::new(p, note_name(p), steps)).collect()
}

/// Motivo nuovo come in Logic: vuoto, 8 righe sulla scala del progetto.
pub fn new_scale_pattern(project: &engine::Project) -> StepPattern {
    let key = project.key_at(0);
    let mut pat = StepPattern { key_source: true, scale_root: key.root % 12, scale: if key.minor { 1 } else { 0 }, ..Default::default() };
    pat.rows = scale_rows(pat.scale_root, pat.scale, pat.step_count);
    pat
}

/// Motivo nuovo per la traccia: elementi del kit sulle tracce batteria (come Logic con una
/// batteria elettronica: righe Kick 1 … Perc 4), scala del progetto sulle altre.
pub fn pattern_for_track(project: &engine::Project, track: u64) -> StepPattern {
    let drums = project.track(track).is_some_and(|t| t.kind() == engine::InstrumentKind::Drums || t.session_player().is_some_and(|sp| sp.kind == engine::model::SessionPlayerKind::Drummer));
    if drums { engine::stepseq::kit_pattern() } else { new_scale_pattern(project) }
}

pub fn refresh(app: &mut SonoraApp) {
    // Fine dell'ascolto della riga.
    if let Some((t, pitch, at)) = app.seq_audition {
        if at.elapsed().as_millis() > 250 {
            app.note_off(t, pitch);
            app.seq_audition = None;
        }
    }
    let cells = app.project.live_grid.scenes.iter_mut().flat_map(|s| s.cells.values_mut()).filter_map(|c| c.content.as_deref_mut());
    for r in app.project.tracks.iter_mut().flat_map(|t| t.regions.iter_mut()).chain(cells) {
        {
            if let Some(p) = r.pattern.as_ref() {
                let notes = p.to_notes(r.length, r.id);
                if notes != r.notes {
                    r.notes = notes;
                }
                // Righe di automazione: diventano l'automazione della regione.
                let lanes = p.to_automation(r.length);
                for l in lanes {
                    match r.automation.iter_mut().find(|x| x.param == l.param) {
                        Some(x) if *x != l => *x = l,
                        Some(_) => {}
                        None => r.automation.push(l),
                    }
                }
            }
        }
    }
}

/// Crea una regione motivo (Crea regione motivo) nella traccia selezionata: viola, 2 battute, con
/// il nome della traccia e 8 righe vuote sulla scala del progetto, come in Logic.
pub fn create_pattern_region(app: &mut SonoraApp) {
    let Some(sel) = app.selected_track else { return; };
    let id = app.project.alloc_id();
    let tpb = app.project.ticks_per_bar();
    let start = app.project.bar_at(app.position().max(0.0) as u64).start;
    // Funzioni ▸ Archivia come modello di motivo di default: il motivo nuovo della traccia parte da lì.
    let pat = app.ss.templates.get(&sel).cloned().unwrap_or_else(|| pattern_for_track(&app.project, sel));
    let name = app.project.track(sel).map(|t| t.name.clone()).unwrap_or_else(|| tx("Motivo", "Pattern").to_string());
    let mut region = engine::Region::new(id, name, start, tpb * 2, Vec::new());
    region.notes = pat.to_notes(region.length, id);
    region.pattern = Some(Box::new(pat));
    if let Some(track) = app.project.tracks.iter_mut().find(|t| t.id == sel) {
        track.regions.push(region);
        track.regions.sort_by_key(|r| r.start);
    }
    app.select_region(sel, id);
}

/// Salva il pattern della regione selezionata in formato JSON.
pub fn save_pattern(app: &SonoraApp) -> Option<String> {
    let region = app.selected_region_ref()?;
    let pat = region.pattern.as_ref()?;
    serde_json::to_string_pretty(pat.as_ref()).ok()
}

/// Carica un pattern da JSON nella regione selezionata.
pub fn load_pattern(app: &mut SonoraApp, json: &str) -> bool {
    if let Ok(pat) = serde_json::from_str::<StepPattern>(json) {
        if let Some(r) = app.selected_region_mut() {
            r.pattern = Some(Box::new(pat));
            return true;
        }
    }
    false
}

fn note_name(pitch: u8) -> String {
    // Convenzione di Logic: il Do centrale (60) è C3.
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", NAMES[pitch as usize % 12], pitch as i32 / 12 - crate::prefs::oct_base())
}

/// Elementi del kit di batteria (numerazione General MIDI).
const GM_KIT: &[(u8, &str)] = &[
    (36, "Kick 1"), (35, "Kick 2"), (38, "Snare 1"), (40, "Snare 2"), (37, "Side Stick"), (39, "Clap"),
    (42, "Hi-Hat Closed"), (44, "Hi-Hat Pedal"), (46, "Hi-Hat Open"), (41, "Low Tom"), (45, "Mid Tom"),
    (48, "High Tom"), (49, "Crash"), (51, "Ride"), (54, "Tambourine"), (56, "Cowbell"), (70, "Shaker"),
];
