//! Smart Controls (tasto B): otto manopole che controllano i parametri principali della traccia.
//! Senza una mappatura propria vengono collegate automaticamente, come in Logic.

use crate::app::{BottomTab, SonoraApp};
use crate::automation::{current_value, param_name, value_text};
use crate::piano::tabs;
use crate::theme;
use crate::widgets::knob;
use eframe::egui::{self, Color32, RichText, Ui};
use engine::lang::tx;
use engine::{AutoParam, Instrument, SmartControl, SmartLayout, SmartPreset, Track};

/// Mappatura automatica per il tipo di traccia.
pub fn auto_map(app: &mut SonoraApp, t: &Track) -> Vec<SmartControl> {
    let mk = |p: AutoParam, name: String| SmartControl { name, target: Some(p), min: 0.0, max: 1.0, midi_cc: 0, invert: false, scaling: 0, more: Vec::new(), curve: Vec::new() };
    let mut v: Vec<SmartControl> = Vec::new();
    match &t.instrument {
        Instrument::Synth(_) | Instrument::Drums(_) => {
            for (k, b) in engine::builtin_params(&t.instrument).iter().enumerate().take(8) {
                v.push(mk(AutoParam::Builtin(k as u8), b.name().into()));
            }
        }
        Instrument::Plugin(p) => {
            let uid = p.uid;
            if !app.param_cache.contains_key(&uid) {
                let ps = app.plugins.params(uid);
                if !ps.is_empty() {
                    app.param_cache.insert(uid, ps);
                }
            }
            if let Some(ps) = app.param_cache.get(&uid) {
                for p in ps.iter().filter(|p| p.automatable && p.steps == 0).take(8) {
                    v.push(mk(AutoParam::Plugin { uid, id: p.id }, p.title.clone()));
                }
            }
        }
        _ => {}
    }
    // Il resto: effetti del canale.
    let fill = [AutoParam::Fx(0), AutoParam::Fx(1), AutoParam::Fx(2), AutoParam::Fx(3), AutoParam::Fx(4), AutoParam::Fx(5), AutoParam::Volume, AutoParam::Pan];
    for p in fill {
        if v.len() >= 8 {
            break;
        }
        v.push(mk(p, param_name(app, t, p)));
    }
    v
}

/// Valore normalizzato 0..1 di un parametro (per la manopola).
fn norm(t: &Track, p: AutoParam, v: f32) -> f32 {
    let (min, max, _) = engine::param_range(p, Some(&t.instrument), Some(&t.sfx));
    let log = matches!(p, AutoParam::Builtin(i) if engine::builtin_params(&t.instrument).get(i as usize).is_some_and(|b| b.log));
    if log {
        ((v.max(min).ln() - min.ln()) / (max.ln() - min.ln())).clamp(0.0, 1.0)
    } else if matches!(p, AutoParam::Volume | AutoParam::Send(_)) {
        ((v.clamp(-60.0, 6.0) + 60.0) / 66.0).powf(2.0)
    } else {
        ((v - min) / (max - min)).clamp(0.0, 1.0)
    }
}

fn denorm(t: &Track, p: AutoParam, f: f32) -> f32 {
    let (min, max, _) = engine::param_range(p, Some(&t.instrument), Some(&t.sfx));
    let f = f.clamp(0.0, 1.0);
    let log = matches!(p, AutoParam::Builtin(i) if engine::builtin_params(&t.instrument).get(i as usize).is_some_and(|b| b.log));
    if log {
        (min.ln() + f * (max.ln() - min.ln())).exp()
    } else if matches!(p, AutoParam::Volume | AutoParam::Send(_)) {
        f.sqrt() * 66.0 - 60.0
    } else {
        min + f * (max - min)
    }
}

/// Layout del menu (inventati per Sonora): (nome IT, nome EN, numero di manopole).
pub const LAYOUTS: [(&str, &str, usize); 14] = [
    ("Batteria acustica", "Acoustic Drums", 8),
    ("Canale aux", "Aux Channel", 8),
    ("Amplificatore combo", "Combo Amp", 8),
    ("Amplificatore per basso", "Bass Amp", 8),
    ("Basso elettrico", "Electric Bass", 5),
    ("Piano elettrico 8", "Electric Piano 8", 8),
    ("Piano elettrico 12", "Electric Piano 12", 12),
    ("Batteria elettronica 10", "Electronic Drums 10", 10),
    ("Audio generico 8", "General Audio 8", 8),
    ("Audio generico 12", "General Audio 12", 12),
    ("Generico 8", "Generic 8", 8),
    ("Generico 12", "Generic 12", 12),
    ("Sintetizzatore 8", "Synth 8", 8),
    ("Sintetizzatore 12", "Synth 12", 12),
];

fn layout_name(k: usize) -> &'static str {
    let l = LAYOUTS[k % LAYOUTS.len()];
    if engine::lang::english() { l.1 } else { l.0 }
}

/// Layout scelto automaticamente in base allo strumento.
fn auto_layout(t: &Track) -> usize {
    match &t.instrument {
        Instrument::Drums(_) => 7,
        Instrument::Synth(_) => 12,
        Instrument::SessionPlayer(_) => 4,
        Instrument::Audio(_) => 8,
        Instrument::Aux => 1,
        _ => 10,
    }
}

fn knob_count(t: &Track) -> usize {
    let k = if t.smart_style == 0 { auto_layout(t) } else { t.smart_style as usize - 1 };
    LAYOUTS[k % LAYOUTS.len()].2
}

pub fn show(app: &mut SonoraApp, ui: &mut Ui) {
    egui::Frame::new().fill(theme::MENU_LOCAL).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            tabs(app, ui, BottomTab::Smart);
            ui.separator();
            if crate::theme::sel_label(ui, app.smart_insp, "ℹ").on_hover_text(tx("Inspector Smart Control", "Smart Controls inspector")).clicked() {
                app.smart_insp = !app.smart_insp;
            }
            if crate::theme::sel_label(ui, !app.smart_master, tx("Traccia", "Track")).clicked() {
                app.smart_master = false;
            }
            if crate::theme::sel_label(ui, app.smart_master, tx("Master", "Master")).clicked() {
                app.smart_master = true;
            }
            // Confronta: si accende quando si modifica un controllo.
            let cmp = app.smart_compare.is_some();
            if ui.add_enabled(cmp, crate::theme::btnw(ui, tx("Confronta", "Compare")).selected(app.smart_compare_on)).clicked() {
                compare_swap(app);
            }
            ui.separator();
            for (k, l) in [(0u8, tx("Controlli", "Controls")), (1, tx("Tasti articolazione", "Keyswitches")), (2, tx("EQ", "EQ"))] {
                if crate::theme::sel_label(ui, app.smart_tab == k, l).clicked() {
                    app.smart_tab = k;
                    if k == 2 {
                        // Come in Logic, aprendo la scheda EQ il canale riceve il suo Channel EQ.
                        if let Some(t) = app.selected_track.and_then(|t| app.project.track_mut(t)) {
                            t.fx.eq_on = true;
                        }
                    }
                }
            }
            // Pulsante Arpeggiatore e suo menu, in alto a destra (s4_155).
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| crate::plugui::arp::smart_button(app, ui));
        });
    });
    if app.smart_master {
        if app.project.master_inserts.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(tx(
                    "Inserisci un plug-in sul channel strip della traccia per usare gli Smart Control. Puoi rifinire le mappature dei controlli nell'inspector Smart Control.",
                    "Insert a plug-in on the track's channel strip to use Smart Controls. You can refine screen control mappings in the Smart Controls inspector.",
                )).color(theme::TEXT_DIM));
            });
        } else {
            ui.label(RichText::new(tx("Plug-in del master:", "Master plug-ins:")).color(theme::TEXT_DIM));
            for pl in &app.project.master_inserts {
                ui.label(&pl.name);
            }
        }
        return;
    }
    let Some(tid) = app.selected_track else {
        ui.label(RichText::new(tx("Seleziona una traccia", "Select a track")).color(theme::TEXT_DIM));
        return;
    };
    let Some(t) = app.project.track(tid).cloned() else { return };
    let mut controls = if t.smart.is_empty() { auto_map(app, &t) } else { t.smart.clone() };
    let n = knob_count(&t);
    controls.resize(n.max(controls.len().min(n)), SmartControl { name: String::new(), target: None, min: 0.0, max: 1.0, midi_cc: 0, invert: false, scaling: 0, more: Vec::new(), curve: Vec::new() });
    controls.truncate(n);
    let mut area = ui.available_rect_before_wrap();
    if app.smart_insp {
        let insp = egui::Rect::from_min_size(area.min, egui::vec2(230.0, area.height()));
        let mut iu = ui.new_child(egui::UiBuilder::new().max_rect(insp.shrink(6.0)));
        egui::ScrollArea::vertical().id_salt("smart_insp").show(&mut iu, |ui| inspector(app, ui, &t, &controls));
        area.min.x += 236.0;
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    let ui = &mut child;
    match app.smart_tab {
        1 => keyswitches(app, ui, &t),
        2 => eq_tab(app, ui, tid),
        _ => controls_tab(app, ui, &t, &controls),
    }
}

fn compare_swap(app: &mut SonoraApp) {
    let Some(tid) = app.selected_track else { return };
    let Some(saved) = app.smart_compare.clone() else { return };
    let Some(t) = app.project.track(tid).cloned() else { return };
    let now: Vec<(AutoParam, f32)> = saved.iter().map(|(p, _)| (*p, current_value(app, &t, *p))).collect();
    if let Some(tr) = app.project.track_mut(tid) {
        for (p, v) in &saved {
            tr.set_param_value(*p, *v);
        }
    }
    app.smart_compare = Some(now);
    app.smart_compare_on = !app.smart_compare_on;
}

fn controls_tab(app: &mut SonoraApp, ui: &mut Ui, t: &Track, controls: &[SmartControl]) {
    let tid = t.id;
    let cols = if controls.len() > 8 { controls.len().div_ceil(2) } else { t.smart_layout.cols() };
    ui.add_space(8.0);
    egui::ScrollArea::both().id_salt("smart").auto_shrink([false, false]).show(ui, |ui| {
        egui::Grid::new("smart_grid").spacing([18.0, 10.0]).show(ui, |ui| {
            for (k, c) in controls.iter().enumerate() {
                ui.vertical_centered(|ui| {
                    ui.set_width(96.0);
                    let sel = app.smart_sel == k;
                    if crate::theme::sel_label(ui, sel, RichText::new(if c.name.is_empty() { "—".to_string() } else { c.name.clone() }).size(11.0).strong()).clicked() {
                        app.smart_sel = k;
                    }
                    match c.target {
                        Some(p) => {
                            let v = current_value(app, t, p);
                            let span = (c.max - c.min).max(1e-6);
                            let n = match p {
                                AutoParam::Plugin { .. } => v,
                                _ => norm(t, p, v),
                            };
                            let _ = span;
                            let maps = c.mappings();
                            let mut f = maps[0].unapply(n);
                            let r = knob(ui, &mut f, 0.0, 1.0, 0.0, 46.0, Color32::from_rgb(0x6c, 0xc8, 0xe8), matches!(p, AutoParam::Pan | AutoParam::Fx(0) | AutoParam::Fx(1) | AutoParam::Fx(2)));
                            if r.drag_started() || r.clicked() {
                                app.smart_sel = k;
                            }
                            if r.changed() {
                                if app.smart_compare.is_none() {
                                    let saved: Vec<(AutoParam, f32)> = controls.iter().filter_map(|c| c.target).map(|p| (p, current_value(app, t, p))).collect();
                                    app.smart_compare = Some(saved);
                                    app.smart_compare_on = false;
                                }
                                for m in &maps {
                                    let n2 = m.apply(f);
                                    let p = m.target;
                                    match p {
                                        AutoParam::Plugin { uid, id } => app.plugins.set_parameter(uid, id, n2 as f64),
                                        _ => {
                                            let val = denorm(t, p, n2);
                                            if let Some(tr) = app.project.track_mut(tid) {
                                                tr.set_param_value(p, val);
                                            }
                                        }
                                    }
                                }
                            }
                            let txt = if app.smart_pct { format!("{:.0} %", f * 100.0) } else { value_text(app, t, p, v) };
                            ui.label(RichText::new(txt).size(10.0).monospace().color(theme::TEXT_DIM));
                            mapping_bar(ui, c.min, c.max, f);
                        }
                        None => {
                            ui.add_space(50.0);
                            ui.label(RichText::new(tx("Non mappato", "Unmapped")).size(10.0).color(theme::TEXT_DIM));
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        crate::theme::menu_btn(ui, RichText::new(tx("Assegna", "Learn")).size(9.5), |ui| {
                            assign_menu(app, ui, t, k, controls);
                        });
                        if c.midi_cc > 0 {
                            ui.label(RichText::new(format!("CC {}", c.midi_cc)).size(9.0).monospace().color(theme::TEXT_DIM));
                        }
                    });
                });
                if (k + 1) % cols.max(1) == 0 {
                    ui.end_row();
                }
            }
        });
    });
}

/// Modifica la mappatura del controllo `k` (crea la mappatura personalizzata se serve).
fn edit_control(app: &mut SonoraApp, tid: u64, controls: &[SmartControl], k: usize, f: impl FnOnce(&mut SmartControl)) {
    if let Some(t) = app.project.track_mut(tid) {
        if t.smart.is_empty() {
            t.smart = controls.to_vec();
        }
        if t.smart.len() <= k {
            t.smart.resize(k + 1, SmartControl { name: String::new(), target: None, min: 0.0, max: 1.0, midi_cc: 0, invert: false, scaling: 0, more: Vec::new(), curve: Vec::new() });
        }
        f(&mut t.smart[k]);
    }
}

/// Inspector Smart Control: layout, nome del controllo, mappatura e assegnazione esterna (K.9).
fn inspector(app: &mut SonoraApp, ui: &mut Ui, t: &Track, controls: &[SmartControl]) {
    let tid = t.id;
    let cur = if t.smart_style == 0 { tx("Smart Control automatici", "Automatic Smart Controls").to_string() } else { layout_name(t.smart_style as usize - 1).to_string() };
    crate::theme::menu_btn(ui, RichText::new(if t.smart_style == 0 { layout_name(auto_layout(t)).to_string() } else { cur.clone() }).strong(), |ui| {
        if crate::theme::sel_label(ui, t.smart_style == 0, tx("Smart Control automatici", "Automatic Smart Controls")).clicked() {
            if let Some(tr) = app.project.track_mut(tid) {
                tr.smart_style = 0;
            }
            ui.close();
        }
        ui.separator();
        for k in 0..LAYOUTS.len() {
            if crate::theme::sel_label(ui, t.smart_style as usize == k + 1, layout_name(k)).clicked() {
                if let Some(tr) = app.project.track_mut(tid) {
                    tr.smart_style = k as u8 + 1;
                }
                ui.close();
            }
        }
        ui.separator();
        for l in SmartLayout::ALL {
            if crate::theme::sel_label(ui, t.smart_layout == l, l.label()).clicked() {
                if let Some(tr) = app.project.track_mut(tid) {
                    tr.smart_layout = l;
                }
                ui.close();
            }
        }
    });
    let k = app.smart_sel.min(controls.len().saturating_sub(1));
    let Some(c) = controls.get(k).cloned() else { return };
    ui.add_space(6.0);
    let mut name = c.name.clone();
    if ui.add(egui::TextEdit::singleline(&mut name).desired_width(200.0)).changed() {
        edit_control(app, tid, controls, k, |c| c.name = name);
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tx("Mappatura parametro", "Parameter Mapping")).strong());
        crate::theme::menu_btn(ui, "⊖", |ui| mapping_menu(app, ui, t, controls, k));
        // Apprendi: il prossimo parametro mosso (canale o plug-in) viene mappato al controllo.
        if crate::theme::sel_label(ui, app.smart_param_learn == Some(k), tx("Apprendi", "Learn")).on_hover_text(tx("Muovi un parametro della traccia per mapparlo", "Move a track parameter to map it")).clicked() {
            app.smart_param_learn = if app.smart_param_learn == Some(k) { None } else { Some(k) };
        }
    });
    // Elenco delle mappature: la prima determina il valore del controllo; si riordinano con ↑ ↓
    // e si seleziona quella da modificare (intervallo, inversione, grafico).
    let maps = c.mappings();
    let ms = app.smart_map_sel.min(maps.len().saturating_sub(1));
    let mut op: Option<(usize, i32)> = None;
    if maps.is_empty() {
        crate::theme::menu_btn(ui, tx("Non mappato", "Unmapped"), |ui| assign_menu(app, ui, t, k, controls));
    }
    for (j, m) in maps.iter().enumerate() {
        ui.horizontal(|ui| {
            if crate::theme::sel_label(ui, j == ms, RichText::new("☰").size(11.0)).on_hover_text(tx("Seleziona la mappatura", "Select the mapping")).clicked() {
                app.smart_map_sel = j;
            }
            if j == 0 {
                crate::theme::menu_btn(ui, param_name(app, t, m.target), |ui| assign_menu(app, ui, t, k, controls));
            } else if crate::theme::sel_label(ui, j == ms, RichText::new(param_name(app, t, m.target)).size(11.5)).clicked() {
                app.smart_map_sel = j;
            }
            ui.spacing_mut().item_spacing.x = 1.0;
            if j > 0 && ui.small_button("↑").clicked() {
                op = Some((j, -1));
            }
            if j + 1 < maps.len() && ui.small_button("↓").clicked() {
                op = Some((j, 1));
            }
            if maps.len() > 1 && ui.small_button("×").on_hover_text(tx("Elimina mappatura", "Delete Mapping")).clicked() {
                op = Some((j, 0));
            }
        });
    }
    if let Some((j, d)) = op {
        let mut v = maps.clone();
        if d == 0 {
            v.remove(j);
        } else {
            let to = (j as i32 + d) as usize;
            v.swap(j, to);
            app.smart_map_sel = to;
        }
        edit_control(app, tid, controls, k, |c| c.set_mappings(v));
    }
    if let Some(m) = maps.get(ms).cloned() {
        let edit = |app: &mut SonoraApp, f: &dyn Fn(&mut engine::SmartMapping)| {
            let mut v = maps.clone();
            f(&mut v[ms]);
            edit_control(app, tid, controls, k, |c| c.set_mappings(v));
        };
        egui::Grid::new("smart_map").num_columns(2).spacing([6.0, 4.0]).show(ui, |ui| {
            let (mut lo, mut hi) = (m.min * 100.0, m.max * 100.0);
            ui.label(tx("Intervallo min", "Range Min"));
            if ui.add(egui::Slider::new(&mut lo, 0.0..=100.0).suffix(" %")).changed() {
                edit(app, &|x| x.min = lo / 100.0);
            }
            ui.end_row();
            ui.label(tx("Intervallo max", "Range Max"));
            if ui.add(egui::Slider::new(&mut hi, 0.0..=100.0).suffix(" %")).changed() {
                edit(app, &|x| x.max = hi / 100.0);
            }
            ui.end_row();
            ui.label(tx("Inverti intervallo", "Invert Range"));
            let mut inv = m.invert;
            if crate::theme::check_box(ui, &mut inv, "").changed() {
                edit(app, &|x| x.invert = inv);
            }
            ui.end_row();
            ui.label(tx("Scala:", "Scaling:"));
            if crate::theme::btn(ui, tx("Apri", "Open")).clicked() {
                app.smart_graph = Some((tid, k, ms));
            }
            ui.end_row();
        });
    }
    ui.add_space(6.0);
    ui.label(RichText::new(tx("Assegnazione esterna", "External Assignment")).strong());
    ui.horizontal(|ui| {
        let mut cc = c.midi_cc as i32;
        ui.label("CC");
        if ui.add(egui::DragValue::new(&mut cc).range(0..=127)).on_hover_text(tx("0 = nessuna", "0 = none")).changed() {
            edit_control(app, tid, controls, k, |c| c.midi_cc = cc as u8);
        }
        if crate::theme::sel_label(ui, app.smart_learn == Some(k), tx("Apprendi", "Learn")).on_hover_text(tx("Muovi un controller MIDI per assegnarlo", "Move a MIDI controller to assign it")).clicked() {
            app.smart_learn = if app.smart_learn == Some(k) { None } else { Some(k) };
        }
    });
}

/// Menu ⊖ della mappatura (K.9).
fn mapping_menu(app: &mut SonoraApp, ui: &mut Ui, t: &Track, controls: &[SmartControl], k: usize) {
    let tid = t.id;
    if crate::theme::btn(ui, tx("Taglia", "Cut")).clicked() {
        app.smart_clip = controls.get(k).cloned();
        edit_control(app, tid, controls, k, |c| c.target = None);
        ui.close();
    }
    if crate::theme::btn(ui, tx("Copia", "Copy")).clicked() {
        app.smart_clip = controls.get(k).cloned();
        ui.close();
    }
    if ui.add_enabled(app.smart_clip.is_some(), crate::theme::btnw(ui, tx("Incolla", "Paste"))).clicked() {
        if let Some(c) = app.smart_clip.clone() {
            edit_control(app, tid, controls, k, |x| {
                x.target = c.target;
                x.min = c.min;
                x.max = c.max;
                x.invert = c.invert;
                x.scaling = c.scaling;
                x.curve = c.curve.clone();
                x.more = c.more.clone();
            });
        }
        ui.close();
    }
    if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
        edit_control(app, tid, controls, k, |c| c.target = None);
        ui.close();
    }
    ui.add_enabled(false, crate::theme::btnw(ui, tx("Seleziona tutto", "Select All")));
    ui.separator();
    if crate::theme::btn(ui, tx("Mappa tutti i controlli", "Map all Controls")).clicked() {
        let auto = auto_map(app, t);
        if let Some(tr) = app.project.track_mut(tid) {
            tr.smart = auto;
        }
        ui.close();
    }
    if crate::theme::btn(ui, tx("Mappa tutti i controlli non mappati", "Map all Unmapped Controls")).clicked() {
        let auto = auto_map(app, t);
        if let Some(tr) = app.project.track_mut(tid) {
            if tr.smart.is_empty() {
                tr.smart = controls.to_vec();
            }
            for (i, c) in tr.smart.iter_mut().enumerate() {
                if c.target.is_none() {
                    if let Some(a) = auto.get(i) {
                        c.target = a.target;
                        c.name = a.name.clone();
                    }
                }
            }
        }
        ui.close();
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Aggiungi mappatura", "Add Mapping")).clicked() {
        // La nuova mappatura si assegna con Apprendi.
        app.smart_param_learn = Some(k);
        app.smart_learn_add = true;
        ui.close();
    }
    if crate::theme::btn(ui, tx("Copia tutte le mappature", "Copy All Mappings")).clicked() {
        app.smart_clip_all = Some(controls.to_vec());
        ui.close();
    }
    if ui.add_enabled(app.smart_clip_all.is_some(), crate::theme::btnw(ui, tx("Incolla mappature", "Paste Mappings"))).clicked() {
        if let (Some(all), Some(tr)) = (app.smart_clip_all.clone(), app.project.track_mut(tid)) {
            tr.smart = all;
        }
        ui.close();
    }
    if crate::theme::btn(ui, tx("Elimina tutte le mappature delle patch", "Delete all Patch Mappings")).clicked() {
        if let Some(tr) = app.project.track_mut(tid) {
            tr.smart = controls.iter().map(|c| SmartControl { target: None, ..c.clone() }).collect();
        }
        ui.close();
    }
    if crate::theme::btn(ui, tx("Sposta layout e mappature sulla traccia master", "Move Layout and Mappings to Master Track")).clicked() {
        app.smart_master = true;
        ui.close();
    }
    ui.separator();
    if crate::theme::sel_label(ui, app.smart_pct, tx("Mostra valore come percentuale", "Show Value as Percentage")).clicked() {
        app.smart_pct = !app.smart_pct;
        ui.close();
    }
}

/// Scheda Tasti articolazione: le articolazioni del set della traccia.
fn keyswitches(app: &mut SonoraApp, ui: &mut Ui, t: &Track) {
    ui.add_space(8.0);
    match &t.articulation {
        Some(set) if !set.articulations.is_empty() => {
            ui.horizontal_wrapped(|ui| {
                for a in &set.articulations {
                    if ui.add(crate::theme::btnw(ui, &a.name).selected(app.pr_art == a.id).min_size(egui::vec2(110.0, 36.0))).clicked() {
                        app.pr_art = a.id;
                    }
                }
            });
        }
        _ => {
            ui.label(RichText::new(tx("La traccia non ha un set di articolazioni", "The track has no articulation set")).color(theme::TEXT_DIM));
        }
    }
}

/// Scheda EQ: il Channel EQ del canale (attivato aprendo la scheda).
fn eq_tab(app: &mut SonoraApp, ui: &mut Ui, tid: u64) {
    let Some(t) = app.project.track_mut(tid) else { return };
    let fx = &mut t.fx;
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, &mut fx.eq_on, "Channel EQ");
        if crate::theme::btn(ui, tx("Azzera", "Reset")).clicked() {
            fx.eq_low_db = 0.0;
            fx.eq_mid_db = 0.0;
            fx.eq_high_db = 0.0;
        }
    });
    // Curva dell'EQ.
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(700.0), 150.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, theme::LCD_BG);
    for db in [-12.0f32, 0.0, 12.0] {
        let y = rect.center().y - db / 18.0 * rect.height() * 0.45;
        p.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], egui::Stroke::new(1.0, Color32::from_gray(if db == 0.0 { 70 } else { 40 })));
    }
    let gain = |f: f32| -> f32 {
        let b = |fc: f32, g: f32, w: f32| g * (-((f / fc).ln() / w).powi(2)).exp();
        b(120.0, fx.eq_low_db, 1.2) + b(1000.0, fx.eq_mid_db, 1.0) + b(7000.0, fx.eq_high_db, 1.2)
    };
    let pts: Vec<egui::Pos2> = (0..=200)
        .map(|k| {
            let f = 20.0 * (1000.0f32).powf(k as f32 / 200.0);
            let x = rect.left() + rect.width() * k as f32 / 200.0;
            egui::pos2(x, rect.center().y - gain(f).clamp(-18.0, 18.0) / 18.0 * rect.height() * 0.45)
        })
        .collect();
    p.add(egui::Shape::line(pts, egui::Stroke::new(2.0, if fx.eq_on { Color32::from_rgb(0xf2, 0xc2, 0x1e) } else { Color32::from_gray(90) })));
    ui.horizontal(|ui| {
        for (l, v) in [(tx("Bassi (120 Hz)", "Low (120 Hz)"), &mut fx.eq_low_db), (tx("Medi (1 kHz)", "Mid (1 kHz)"), &mut fx.eq_mid_db), (tx("Alti (7 kHz)", "High (7 kHz)"), &mut fx.eq_high_db)] {
            ui.vertical(|ui| {
                ui.label(RichText::new(l).size(10.5));
                ui.add(egui::Slider::new(v, -18.0..=18.0).suffix(" dB"));
            });
        }
    });
}

/// Barra di mappatura: mostra l'intervallo min..max e la posizione corrente del valore.
fn mapping_bar(ui: &mut Ui, min: f32, max: f32, frac: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(80.0, 6.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, egui::CornerRadius::same(2), Color32::from_gray(35));
    let bar_left = rect.left() + min * rect.width();
    let bar_right = rect.left() + max * rect.width();
    let bar = egui::Rect::from_min_max(egui::pos2(bar_left, rect.top()), egui::pos2(bar_right, rect.bottom()));
    p.rect_filled(bar, egui::CornerRadius::same(2), Color32::from_rgba_premultiplied(0x6c, 0xc8, 0xe8, 60));
    let x = bar_left + frac * (bar_right - bar_left);
    p.circle_filled(egui::pos2(x, rect.center().y), 3.0, Color32::from_rgb(0x6c, 0xc8, 0xe8));
}

/// Menu preset Smart Controls: salva, carica, confronta.
fn smart_preset_menu(app: &mut SonoraApp, ui: &mut Ui, t: &Track) {
    let tid = t.id;
    if crate::theme::btn(ui, tx("Salva preset…", "Save Preset…")).clicked() {
        let name = t.name.clone();
        let controls = if t.smart.is_empty() { auto_map(app, t) } else { t.smart.clone() };
        let preset = SmartPreset { name: name.clone(), controls, layout: t.smart_layout };
        if let Some(existing) = app.project.smart_presets.iter_mut().find(|p| p.name == name) {
            *existing = preset;
        } else {
            app.project.smart_presets.push(preset);
        }
        app.status = engine::tf!("Preset Smart Controls «{}» salvato", "Smart Controls preset \"{}\" saved", name);
        ui.close();
    }
    if !app.project.smart_presets.is_empty() {
        ui.separator();
        ui.label(RichText::new(tx("Preset salvati", "Saved Presets")).size(10.0).color(theme::TEXT_DIM));
        let presets: Vec<(usize, String)> = app.project.smart_presets.iter().enumerate().map(|(k, p)| (k, p.name.clone())).collect();
        for (k, name) in presets {
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, &name).clicked() {
                    let preset = app.project.smart_presets[k].clone();
                    if let Some(t) = app.project.track_mut(tid) {
                        t.smart = preset.controls;
                        t.smart_layout = preset.layout;
                    }
                    app.status = engine::tf!("Preset «{}» caricato", "Preset \"{}\" loaded", name);
                    ui.close();
                }
                if ui.small_button("⊘").on_hover_text(tx("Confronta: evidenzia le differenze", "Compare: highlight differences")).clicked() {
                    let preset = app.project.smart_presets[k].clone();
                    let current = if let Some(t) = app.project.track(tid).cloned() {
                        let t = &t;
                        if t.smart.is_empty() { auto_map(app, t) } else { t.smart.clone() }
                    } else {
                        vec![]
                    };
                    let diffs: Vec<String> = preset.controls.iter().zip(current.iter()).enumerate().filter(|(_, (a, b))| a.target != b.target || (a.min - b.min).abs() > 0.01 || (a.max - b.max).abs() > 0.01).map(|(i, _)| format!("#{}", i + 1)).collect();
                    if diffs.is_empty() {
                        app.status = tx("Nessuna differenza", "No differences").into();
                    } else {
                        app.status = engine::tf!("Differenze nelle manopole: {}", "Differences in knobs: {}", diffs.join(", "));
                    }
                    ui.close();
                }
                if ui.small_button("×").on_hover_text(tx("Elimina", "Delete")).clicked() {
                    app.project.smart_presets.remove(k);
                    ui.close();
                }
            });
        }
    }
}

fn assign_menu(app: &mut SonoraApp, ui: &mut Ui, t: &Track, k: usize, controls: &[SmartControl]) {
    let mut pick: Option<Option<AutoParam>> = None;
    ui.set_min_width(220.0);
    if crate::theme::btn(ui, tx("Nessuna", "Unmapped")).clicked() {
        pick = Some(None);
    }
    ui.separator();
    let mut opts: Vec<AutoParam> = vec![AutoParam::Volume, AutoParam::Pan];
    opts.extend(t.sends.iter().map(|s| AutoParam::Send(s.bus)));
    opts.extend((0..engine::builtin_params(&t.instrument).len() as u8).map(AutoParam::Builtin));
    opts.extend((0..engine::FX_PARAMS.len() as u8).map(AutoParam::Fx));
    for p in opts {
        if crate::theme::btn(ui, param_name(app, t, p)).clicked() {
            pick = Some(Some(p));
        }
    }
    let mut plugins: Vec<(u64, String)> = Vec::new();
    if let Instrument::Plugin(p) = &t.instrument {
        plugins.push((p.uid, p.name.clone()));
    }
    plugins.extend(t.inserts.iter().map(|p| (p.uid, p.name.clone())));
    for (uid, name) in plugins {
        if !app.param_cache.contains_key(&uid) {
            let ps = app.plugins.params(uid);
            if !ps.is_empty() {
                app.param_cache.insert(uid, ps);
            }
        }
        let ps: Vec<(u32, String)> = app.param_cache.get(&uid).map(|v| v.iter().filter(|p| p.automatable).map(|p| (p.id, p.title.clone())).collect()).unwrap_or_default();
        crate::theme::menu_btn(ui, name, |ui| {
            egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                for (id, title) in ps {
                    if crate::theme::btn(ui, title).clicked() {
                        pick = Some(Some(AutoParam::Plugin { uid, id }));
                    }
                }
            });
        });
    }
    ui.separator();
    ui.label(RichText::new(tx("Intervallo di mappatura", "Mapping Range")).size(10.0).color(theme::TEXT_DIM));
    let current_min = controls.get(k).map(|c| c.min).unwrap_or(0.0);
    let current_max = controls.get(k).map(|c| c.max).unwrap_or(1.0);
    ui.horizontal(|ui| {
        ui.label("Min:");
        let mut min_str = format!("{:.0}%", current_min * 100.0);
        if ui.add(egui::TextEdit::singleline(&mut min_str).desired_width(40.0)).changed() {
            if let Ok(v) = min_str.trim_end_matches('%').parse::<f32>() {
                let tid = t.id;
                let mut list = controls.to_vec();
                list.resize(8.max(list.len()), SmartControl { name: String::new(), target: None, min: 0.0, max: 1.0, midi_cc: 0, invert: false, scaling: 0, more: Vec::new(), curve: Vec::new() });
                list[k].min = (v / 100.0).clamp(0.0, 1.0);
                if let Some(tr) = app.project.track_mut(tid) {
                    tr.smart = list;
                }
            }
        }
        ui.label("Max:");
        let mut max_str = format!("{:.0}%", current_max * 100.0);
        if ui.add(egui::TextEdit::singleline(&mut max_str).desired_width(40.0)).changed() {
            if let Ok(v) = max_str.trim_end_matches('%').parse::<f32>() {
                let tid = t.id;
                let mut list = controls.to_vec();
                list.resize(8.max(list.len()), SmartControl { name: String::new(), target: None, min: 0.0, max: 1.0, midi_cc: 0, invert: false, scaling: 0, more: Vec::new(), curve: Vec::new() });
                list[k].max = (v / 100.0).clamp(0.0, 1.0);
                if let Some(tr) = app.project.track_mut(tid) {
                    tr.smart = list;
                }
            }
        }
    });
    ui.separator();
    ui.label(RichText::new(tx("Controller MIDI", "MIDI Controller")).size(10.0).color(theme::TEXT_DIM));
    let current_cc = controls.get(k).map(|c| c.midi_cc).unwrap_or(0);
    ui.horizontal(|ui| {
        ui.label("CC:");
        let mut cc_val = current_cc as i32;
        if ui.add(egui::DragValue::new(&mut cc_val).range(0..=127).speed(1)).changed() {
            let tid = t.id;
            let mut list = controls.to_vec();
            list.resize(8.max(list.len()), SmartControl { name: String::new(), target: None, min: 0.0, max: 1.0, midi_cc: 0, invert: false, scaling: 0, more: Vec::new(), curve: Vec::new() });
            list[k].midi_cc = cc_val.clamp(0, 127) as u8;
            if let Some(tr) = app.project.track_mut(tid) {
                tr.smart = list;
            }
        }
        if current_cc > 0 && ui.small_button(tx("Rimuovi", "Remove")).clicked() {
            let tid = t.id;
            let mut list = controls.to_vec();
            list.resize(8.max(list.len()), SmartControl { name: String::new(), target: None, min: 0.0, max: 1.0, midi_cc: 0, invert: false, scaling: 0, more: Vec::new(), curve: Vec::new() });
            list[k].midi_cc = 0;
            if let Some(tr) = app.project.track_mut(tid) {
                tr.smart = list;
            }
        }
    });
    if let Some(p) = pick {
        let tid = t.id;
        let name = p.map(|p| param_name(app, t, p)).unwrap_or_default();
        let mut list = controls.to_vec();
        list.resize(8.max(list.len()), SmartControl { name: String::new(), target: None, min: 0.0, max: 1.0, midi_cc: 0, invert: false, scaling: 0, more: Vec::new(), curve: Vec::new() });
        let cc = list[k].midi_cc;
        list[k] = SmartControl { name: name.rsplit(": ").next().unwrap_or(&name).to_string(), target: p, min: 0.0, max: 1.0, midi_cc: cc, invert: false, scaling: 0, more: Vec::new(), curve: Vec::new() };
        if let Some(tr) = app.project.track_mut(tid) {
            tr.smart = list;
        }
        ui.close();
    }
}

impl SonoraApp {
    /// Un controller MIDI: con Apprendi attivo viene assegnato al controllo selezionato; altrimenti
    /// muove i controlli Smart della traccia selezionata a cui è assegnato.
    pub fn smart_midi_cc(&mut self, cc: u8, value: u8) {
        let Some(tid) = self.selected_track else { return };
        let Some(t) = self.project.track(tid).cloned() else { return };
        let controls = if t.smart.is_empty() { auto_map(self, &t) } else { t.smart.clone() };
        if let Some(k) = self.smart_learn.take() {
            edit_control(self, tid, &controls, k, |c| c.midi_cc = cc);
            self.status = engine::tf!("Controller {} assegnato", "Controller {} assigned", cc);
            return;
        }
        for m in controls.iter().filter(|c| c.midi_cc == cc && cc > 0).flat_map(|c| c.mappings()) {
            let p = m.target;
            let n2 = m.apply(value as f32 / 127.0);
            match p {
                AutoParam::Plugin { uid, id } => self.plugins.set_parameter(uid, id, n2 as f64),
                _ => {
                    let val = denorm(&t, p, n2);
                    if let Some(tr) = self.project.track_mut(tid) {
                        tr.set_param_value(p, val);
                    }
                }
            }
        }
    }
}

/// Apprendi (inspector Smart Control): il parametro mosso sulla traccia selezionata viene mappato
/// al controllo selezionato (o aggiunto come mappatura con Aggiungi mappatura).
pub fn learn_param(app: &mut SonoraApp, before: &engine::Project) {
    let Some(k) = app.smart_param_learn else { return };
    let Some(tid) = app.selected_track else { return };
    let (Some(old), Some(now)) = (before.track(tid), app.project.track(tid).cloned()) else { return };
    let mut changed = crate::automation::changed_params(old, &now);
    for (uid, id) in app.plugins.touched() {
        changed.push(AutoParam::Plugin { uid, id });
    }
    let Some(p) = changed.first().copied() else { return };
    let controls = if now.smart.is_empty() { auto_map(app, &now) } else { now.smart.clone() };
    let name = param_name(app, &now, p);
    let add = app.smart_learn_add;
    edit_control(app, tid, &controls, k, |c| {
        if add && c.target.is_some() {
            if !c.more.iter().any(|m| m.target == p) && c.target != Some(p) {
                c.more.push(engine::SmartMapping::new(p));
            }
        } else {
            c.target = Some(p);
            c.name = name;
        }
    });
    app.smart_learn_add = false;
    app.smart_param_learn = None;
}

/// Grafico di mappatura del parametro (Scala: Apri): asse orizzontale = ingresso del controllo,
/// verticale = uscita. Curve predefinite, clic per aggiungere un punto, trascinamento per spostarlo,
/// clic destro per eliminarlo, Alt+trascinamento su un tratto per incurvarlo; Inverti, Azzera,
/// Copia e Incolla (manuale: "Scale Smart Control values").
pub fn graph_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some((tid, k, ms)) = app.smart_graph else { return };
    let Some(t) = app.project.track(tid).cloned() else {
        app.smart_graph = None;
        return;
    };
    let controls = if t.smart.is_empty() { auto_map(app, &t) } else { t.smart.clone() };
    let Some(maps) = controls.get(k).map(|c| c.mappings()) else { return };
    let Some(mut m) = maps.get(ms).cloned() else {
        app.smart_graph = None;
        return;
    };
    let before = m.clone();
    let mut open = true;
    egui::Window::new(param_name(app, &t, m.target)).id(egui::Id::new("smart_graph")).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
        ui.horizontal(|ui| {
            for (j, l) in [tx("Lineare", "Linear"), tx("Logaritmica", "Logarithmic"), tx("Esponenziale", "Exponential"), tx("A S", "S-Curve"), tx("A gradini", "Steps")].iter().enumerate() {
                if ui.small_button(*l).clicked() {
                    m.curve = engine::preset_curve(j);
                }
            }
        });
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(320.0, 240.0), egui::Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 3.0, theme::LCD_BG);
        for i in 1..4 {
            let x = rect.left() + rect.width() * i as f32 / 4.0;
            let y = rect.top() + rect.height() * i as f32 / 4.0;
            p.vline(x, rect.y_range(), egui::Stroke::new(1.0, Color32::from_gray(45)));
            p.hline(rect.x_range(), y, egui::Stroke::new(1.0, Color32::from_gray(45)));
        }
        let to_s = |x: f32, y: f32| egui::pos2(rect.left() + x * rect.width(), rect.bottom() - y * rect.height());
        let from_s = |q: egui::Pos2| (((q.x - rect.left()) / rect.width()).clamp(0.0, 1.0), ((rect.bottom() - q.y) / rect.height()).clamp(0.0, 1.0));
        let line: Vec<egui::Pos2> = (0..=100).map(|i| i as f32 / 100.0).map(|x| to_s(x, engine::eval_curve(&m.curve, x))).collect();
        p.add(egui::Shape::line(line, egui::Stroke::new(2.0, Color32::from_rgb(0x6c, 0xc8, 0xe8))));
        for (x, y) in &m.curve {
            p.circle_filled(to_s(*x, *y), 3.5, Color32::WHITE);
        }
        let drag_id = egui::Id::new("smart_graph_drag");
        let near = |m: &engine::SmartMapping, q: egui::Pos2| m.curve.iter().position(|(x, y)| to_s(*x, *y).distance(q) < 8.0);
        if let Some(q) = resp.interact_pointer_pos() {
            let alt = ui.input(|i| i.modifiers.alt);
            if resp.drag_started() {
                let idx = near(&m, q).or_else(|| {
                    if alt {
                        return None;
                    }
                    // Nuovo punto sulla curva.
                    let (x, _) = from_s(q);
                    if m.curve.is_empty() {
                        m.curve = vec![(0.0, 0.0), (1.0, 1.0)];
                    }
                    m.curve.push((x, engine::eval_curve(&m.curve, x)));
                    m.curve.sort_by(|a, b| a.0.total_cmp(&b.0));
                    near(&m, to_s(x, engine::eval_curve(&m.curve, x)))
                });
                ui.data_mut(|d| d.insert_temp(drag_id, idx.map(|i| i as i64).unwrap_or(if alt { -2 } else { -1 })));
            }
            let idx: i64 = ui.data(|d| d.get_temp(drag_id)).unwrap_or(-1);
            if resp.dragged() {
                let (x, y) = from_s(q);
                if idx >= 0 && (idx as usize) < m.curve.len() {
                    let i = idx as usize;
                    // Gli estremi restano sui bordi orizzontali.
                    let lo = if i == 0 { 0.0 } else { m.curve[i - 1].0 + 0.001 };
                    let hi = if i + 1 == m.curve.len() { 1.0 } else { m.curve[i + 1].0 - 0.001 };
                    m.curve[i] = (x.clamp(lo, hi.max(lo)), y);
                    ui.painter().text(q + egui::vec2(10.0, -10.0), egui::Align2::LEFT_BOTTOM, format!("{:.0} → {:.0}", x * 100.0, y * 100.0), egui::FontId::monospace(10.0), Color32::WHITE);
                } else if idx == -2 {
                    // Alt+trascinamento: il tratto si incurva (punto intermedio spostato in verticale).
                    let (x0, _) = from_s(resp.interact_pointer_pos().unwrap_or(q));
                    if m.curve.is_empty() {
                        m.curve = vec![(0.0, 0.0), (1.0, 1.0)];
                    }
                    let a = m.curve.iter().rposition(|(px, _)| *px <= x0).unwrap_or(0);
                    let b = (a + 1).min(m.curve.len() - 1);
                    if b > a {
                        let (ax, ay) = m.curve[a];
                        let (bx, by) = m.curve[b];
                        let dy = -resp.drag_delta().y / rect.height();
                        let mid = ((ax + bx) / 2.0, ((ay + by) / 2.0 + dy).clamp(0.0, 1.0));
                        let existing = m.curve.iter().position(|(px, _)| (*px - mid.0).abs() < 0.002);
                        match existing {
                            Some(e) => m.curve[e].1 = (m.curve[e].1 + dy).clamp(0.0, 1.0),
                            None => {
                                m.curve.insert(b, mid);
                            }
                        }
                    }
                }
            }
        }
        if resp.secondary_clicked() {
            if let Some(q) = resp.interact_pointer_pos() {
                if let Some(i) = near(&m, q) {
                    m.curve.remove(i);
                }
            }
        }
        ui.horizontal(|ui| {
            ui.label(engine::tf!("Intervallo: {:.0} – {:.0} %", "Range: {:.0} – {:.0} %", m.min * 100.0, m.max * 100.0));
        });
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Inverti", "Invert")).clicked() {
                if m.curve.is_empty() {
                    m.curve = vec![(0.0, 0.0), (1.0, 1.0)];
                }
                for pt in m.curve.iter_mut() {
                    pt.1 = 1.0 - pt.1;
                }
            }
            if crate::theme::btn(ui, tx("Azzera", "Reset")).clicked() {
                m.curve.clear();
            }
            ui.separator();
            if crate::theme::btn(ui, tx("Copia", "Copy")).clicked() {
                app.smart_graph_clip = Some(m.curve.clone());
            }
            if ui.add_enabled(app.smart_graph_clip.is_some(), crate::theme::btnw(ui, tx("Incolla", "Paste"))).clicked() {
                if let Some(c) = app.smart_graph_clip.clone() {
                    m.curve = c;
                }
            }
        });
    });
    if m != before {
        let mut v = maps.clone();
        v[ms] = m;
        edit_control(app, tid, &controls, k, |c| c.set_mappings(v));
    }
    if !open {
        app.smart_graph = None;
    }
}
