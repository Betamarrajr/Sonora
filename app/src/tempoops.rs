//! Modifica ▸ Ritmo ▸ Operazioni sul ritmo… e Interprete ritmo… (Fase 13), come in Logic.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Color32, RichText, Sense, Stroke, pos2, vec2};
use engine::lang::tx;
use engine::{PPQ, Project, TempoChange};

/// Le 7 operazioni di Logic.
pub fn op_names() -> [&'static str; 7] {
    [
        tx("Crea curva del ritmo", "Create Tempo Curve"),
        tx("Crea ritmo costante", "Create Constant Tempo"),
        tx("Scala modifiche di ritmo esistenti", "Scale Existing Tempo Changes"),
        tx("Allunga curva del ritmo esistente", "Stretch Existing Tempo Curve"),
        tx("Assottiglia modifiche di ritmo esistenti", "Thin Out Existing Tempo Changes"),
        tx("Ritmo casuale", "Randomize Tempo"),
        tx("Arrotonda modifiche di ritmo esistenti", "Round Existing Tempo Changes"),
    ]
}

/// Densità: (tick, nome).
pub const DENSITY: [(u64, &str); 6] = [(PPQ * 4, "1/1"), (PPQ * 2, "1/2"), (PPQ, "1/4"), (PPQ / 2, "1/8"), (PPQ / 4, "1/16"), (PPQ / 8, "1/32")];

#[derive(Clone, Debug)]
pub struct TempoOps {
    pub op: u8,
    pub from: u64,
    pub to: u64,
    pub bpm_from: f64,
    pub bpm_to: f64,
    /// Scala/Allunga (%), Ritmo casuale (± BPM), Arrotonda (passo in BPM).
    pub amount: f64,
    /// Tipo di curva (-1…1, 0 = lineare).
    pub curve: f64,
    /// Tipo di curva: 0 esponenziale, 1 a S, 2 parabolica.
    pub curve_type: u8,
    /// Scala modifiche di ritmo esistenti: scostamento in % (positivo = più veloce).
    pub scale: f64,
    pub density: u64,
    pub continue_new: bool,
    /// Stato prima dell'ultimo Applica (pulsante Annulla).
    pub undo: Option<(f64, Vec<TempoChange>)>,
}

impl TempoOps {
    pub fn new(p: &Project, from: u64, to: u64) -> Self {
        let b = p.bpm_at(from);
        TempoOps { op: 0, from, to, bpm_from: b, bpm_to: (b * 1.25).round(), amount: 100.0, curve: 0.0, curve_type: 0, scale: 0.0, density: PPQ, continue_new: false, undo: None }
    }
}

fn set_at(p: &mut Project, tick: u64, bpm: f64) {
    let bpm = bpm.clamp(5.0, 990.0);
    if tick == 0 {
        p.bpm = bpm;
    } else {
        p.tempo_changes.retain(|c| c.tick != tick);
        p.tempo_changes.push(TempoChange { tick, bpm });
    }
}

/// Applica l'operazione al progetto.
/// Forma della curva (0…1) per Tipo di curva e Curvatura (positiva: accelera dopo; negativa: prima).
pub fn curve_shape(kind: u8, c: f64, x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    match kind {
        // A S: transizione morbida al centro, più ripida con la curvatura.
        1 => {
            let k = 4.0 + c.abs() * 12.0;
            let s = |v: f64| 1.0 / (1.0 + (-k * (v - 0.5)).exp());
            (s(x) - s(0.0)) / (s(1.0) - s(0.0))
        }
        // Parabolica: mescola lineare e quadratica.
        2 => {
            let q = if c >= 0.0 { x * x } else { 1.0 - (1.0 - x) * (1.0 - x) };
            x + (q - x) * c.abs()
        }
        _ => x.powf(2f64.powf(c * 3.0)),
    }
}

/// Ritmo medio tra due posizioni (battiti al minuto): default di Crea ritmo costante.
pub fn average_tempo(p: &Project, from: u64, to: u64) -> f64 {
    let secs = p.tick_to_seconds(to as f64) - p.tick_to_seconds(from as f64);
    if secs <= 0.0 {
        return p.bpm_at(from);
    }
    (to - from) as f64 / PPQ as f64 * 60.0 / secs
}

pub fn apply(p: &mut Project, o: &TempoOps, seed: u64) {
    let (from, to) = (o.from.min(o.to), o.from.max(o.to).max(o.from.min(o.to) + 1));
    let after = p.bpm_at(to);
    let dens = o.density.max(1);
    match o.op {
        0 | 1 => {
            p.tempo_changes.retain(|c| c.tick < from || c.tick >= to);
            if o.op == 1 {
                set_at(p, from, o.bpm_from);
            } else {
                let mut t = from;
                while t < to {
                    let x = (t - from) as f64 / (to - from) as f64;
                    set_at(p, t, o.bpm_from + (o.bpm_to - o.bpm_from) * curve_shape(o.curve_type, o.curve, x));
                    t += dens;
                }
            }
            let end = if o.continue_new { if o.op == 1 { o.bpm_from } else { o.bpm_to } } else { after };
            set_at(p, to, end);
        }
        2 => {
            let f = 1.0 + o.scale / 100.0;
            let start = p.bpm_at(from);
            set_at(p, from, start * f);
            for c in p.tempo_changes.iter_mut().filter(|c| c.tick > from && c.tick < to) {
                c.bpm = (c.bpm * f).clamp(5.0, 990.0);
            }
        }
        3 => {
            let f = o.amount / 100.0;
            let moved: Vec<TempoChange> = p.tempo_changes.iter().filter(|c| c.tick >= from && c.tick < to).copied().collect();
            p.tempo_changes.retain(|c| c.tick < from || c.tick >= to);
            for c in moved {
                let t = from + ((c.tick - from) as f64 * f) as u64;
                p.tempo_changes.retain(|x| x.tick != t);
                p.tempo_changes.push(TempoChange { tick: t, bpm: c.bpm });
            }
        }
        4 => {
            let mut last: Option<u64> = None;
            let mut v: Vec<TempoChange> = p.tempo_changes.clone();
            v.sort_by_key(|c| c.tick);
            v.retain(|c| {
                if c.tick < from || c.tick >= to {
                    return true;
                }
                let keep = last.is_none_or(|l| c.tick >= l + dens);
                if keep {
                    last = Some(c.tick);
                }
                keep
            });
            p.tempo_changes = v;
        }
        5 => {
            let mut s = seed | 1;
            let mut rnd = move || {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                (s % 10_000) as f64 / 5_000.0 - 1.0
            };
            let mut t = from;
            while t < to {
                let b = p.bpm_at(t);
                set_at(p, t, b + rnd() * o.amount.abs());
                t += dens;
            }
            set_at(p, to, after);
        }
        _ => {
            let step = o.amount.abs().max(0.01);
            if from == 0 {
                p.bpm = (p.bpm / step).round() * step;
            }
            for c in p.tempo_changes.iter_mut().filter(|c| c.tick >= from && c.tick < to) {
                c.bpm = ((c.bpm / step).round() * step).clamp(5.0, 990.0);
            }
        }
    }
    p.normalize_tempo();
    p.refresh_audio_lengths();
}

pub fn tempo_operations(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_tempo_ops {
        return;
    }
    if app.tempo_ops.is_none() {
        let (from, to) = if app.project.loop_enabled && app.project.loop_end > app.project.loop_start { (app.project.loop_start, app.project.loop_end) } else { (0, app.project.ticks_per_bar() * 4) };
        app.tempo_ops = Some(TempoOps::new(&app.project, from, to));
    }
    let mut o = app.tempo_ops.take().unwrap();
    let mut open = true;
    let mut close = false;
    egui::Window::new(tx("Operazioni sul ritmo", "Tempo Operations")).open(&mut open).resizable(false).default_width(560.0).show(ctx, |ui| {
        egui::Grid::new("tops").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label(tx("Operazione:", "Operation:"));
            let names = op_names();
            let prev_op = o.op;
            egui::ComboBox::from_id_salt("tops_op").width(300.0).selected_text(names[o.op as usize % 7]).show_ui(ui, |ui| {
                for (k, n) in names.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut o.op, k as u8, *n);
                }
            });
            if o.op == 1 && prev_op != 1 {
                // Crea ritmo costante: per default il ritmo medio del tratto selezionato.
                o.bpm_from = (average_tempo(&app.project, o.from.min(o.to), o.from.max(o.to)) * 10000.0).round() / 10000.0;
            }
            ui.end_row();
            ui.label(tx("Posizione:", "Position:"));
            ui.horizontal(|ui| {
                pos_edit(ui, &app.project, &mut o.from, "tops_from");
                ui.label("—");
                pos_edit(ui, &app.project, &mut o.to, "tops_to");
            });
            ui.end_row();
            ui.label(tx("Tempo:", "Time:"));
            let secs = |t: u64| {
                let s = app.project.tick_to_seconds(t as f64);
                format!("{:02}:{:02}:{:02}.{:02}", (s / 3600.0) as u64, (s / 60.0) as u64 % 60, s as u64 % 60, ((s.fract()) * 100.0) as u64)
            };
            ui.label(RichText::new(format!("{}  —  {}", secs(o.from), secs(o.to))).monospace().color(theme::TEXT_DIM));
            ui.end_row();
            ui.label(tx("Ritmo:", "Tempo:"));
            ui.horizontal(|ui| match o.op {
                0 => {
                    ui.add(egui::DragValue::new(&mut o.bpm_from).range(5.0..=990.0).speed(0.1).max_decimals(4));
                    ui.label("—");
                    ui.add(egui::DragValue::new(&mut o.bpm_to).range(5.0..=990.0).speed(0.1).max_decimals(4));
                }
                1 => {
                    ui.add(egui::DragValue::new(&mut o.bpm_from).range(5.0..=990.0).speed(0.1).max_decimals(4));
                }
                2 => {
                    ui.label(tx("Scala", "Scale"));
                    ui.add(egui::DragValue::new(&mut o.scale).range(-90.0..=900.0).speed(0.5).suffix(" %"));
                }
                3 => {
                    ui.label(tx("Allunga", "Stretch"));
                    ui.add(egui::DragValue::new(&mut o.amount).range(10.0..=1000.0).speed(0.5).suffix(" %"));
                }
                5 => {
                    ui.label("±");
                    ui.add(egui::DragValue::new(&mut o.amount).range(0.0..=100.0).speed(0.1).suffix(" bpm"));
                }
                6 => {
                    ui.add(egui::DragValue::new(&mut o.amount).range(0.01..=10.0).speed(0.01).suffix(" bpm"));
                }
                _ => {
                    ui.label(RichText::new("—").color(theme::TEXT_DIM));
                }
            });
            ui.end_row();
            ui.label(tx("Tipo di curva:", "Curve Type:"));
            ui.add_enabled_ui(o.op == 0, |ui| {
                ui.horizontal(|ui| {
                    let kinds = [tx("Esponenziale", "Exponential"), tx("A S", "S-Curve"), tx("Parabolica", "Parabolic")];
                    egui::ComboBox::from_id_salt("tops_ct").selected_text(kinds[o.curve_type as usize % 3]).show_ui(ui, |ui| {
                        for (k, l) in kinds.iter().enumerate() {
                            crate::theme::sel_value(ui, &mut o.curve_type, k as u8, *l);
                        }
                    });
                    ui.label(tx("Curvatura", "Curvature"));
                    ui.add(egui::DragValue::new(&mut o.curve).range(-1.0..=1.0).speed(0.01).max_decimals(4));
                });
            });
            ui.end_row();
            ui.label(tx("Densità:", "Density:"));
            ui.add_enabled_ui(matches!(o.op, 0 | 4 | 5), |ui| {
                let cur = DENSITY.iter().find(|d| d.0 == o.density).map(|d| d.1).unwrap_or("1/4");
                egui::ComboBox::from_id_salt("tops_dens").selected_text(cur).show_ui(ui, |ui| {
                    for (t, n) in DENSITY {
                        crate::theme::sel_value(ui, &mut o.density, t, n);
                    }
                });
            });
            ui.end_row();
            ui.label("");
            ui.add_enabled(matches!(o.op, 0 | 1), egui::Checkbox::new(&mut o.continue_new, tx("Continua con nuovo ritmo", "Continue with new Tempo")));
            ui.end_row();
        });
        // Grafico "Ritmo": anteprima del risultato.
        let mut prev = app.project.clone();
        apply(&mut prev, &o, 7);
        ui.add_space(6.0);
        ui.label(RichText::new(tx("Ritmo", "Tempo")).size(11.0).color(theme::TEXT_DIM));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().max(500.0), 140.0), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 3.0, theme::LCD_BG);
        let (a, b) = (o.from.min(o.to), o.from.max(o.to).max(o.from.min(o.to) + 1));
        let span = (b - a) as f64;
        let pad = span * 0.1;
        let t0 = (a as f64 - pad).max(0.0);
        let t1 = b as f64 + pad;
        let n = 200;
        let vals = |pr: &Project| -> Vec<f64> { (0..=n).map(|k| pr.bpm_at((t0 + (t1 - t0) * k as f64 / n as f64) as u64)).collect() };
        let before = vals(&app.project);
        let after = vals(&prev);
        let lo = before.iter().chain(after.iter()).cloned().fold(f64::MAX, f64::min) - 5.0;
        let hi = before.iter().chain(after.iter()).cloned().fold(f64::MIN, f64::max) + 5.0;
        let y = |v: f64| rect.bottom() - 6.0 - ((v - lo) / (hi - lo).max(1.0)) as f32 * (rect.height() - 12.0);
        let x = |k: usize| rect.left() + rect.width() * k as f32 / n as f32;
        for (k, v) in [lo.ceil(), ((lo + hi) / 2.0).round(), hi.floor()].iter().enumerate() {
            let _ = k;
            p.text(pos2(rect.left() + 4.0, y(*v)), egui::Align2::LEFT_CENTER, format!("{v:.0}"), egui::FontId::proportional(9.0), theme::TEXT_DIM);
        }
        let xa = rect.left() + rect.width() * ((a as f64 - t0) / (t1 - t0)) as f32;
        let xb = rect.left() + rect.width() * ((b as f64 - t0) / (t1 - t0)) as f32;
        p.rect_filled(egui::Rect::from_min_max(pos2(xa, rect.top()), pos2(xb, rect.bottom())), 0.0, Color32::from_white_alpha(10));
        let line = |vs: &Vec<f64>, c: Color32| egui::Shape::line((0..=n).map(|k| pos2(x(k), y(vs[k]))).collect(), Stroke::new(1.5, c));
        p.add(line(&before, Color32::from_gray(110)));
        p.add(line(&after, Color32::from_rgb(0xe0, 0x40, 0x40)));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                close = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::btn(ui, RichText::new(tx("Applica", "Apply")).strong()).clicked() {
                    o.undo = Some((app.project.bpm, app.project.tempo_changes.clone()));
                    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
                    apply(&mut app.project, &o, seed);
                    app.status = tx("Operazione sul ritmo applicata", "Tempo operation applied").into();
                }
                if ui.add_enabled(o.undo.is_some(), crate::theme::btnw(ui, tx("Annulla operazione", "Undo"))).clicked() {
                    if let Some((bpm, ch)) = o.undo.take() {
                        app.project.bpm = bpm;
                        app.project.tempo_changes = ch;
                        app.project.refresh_audio_lengths();
                    }
                }
            });
        });
    });
    if open && !close {
        app.tempo_ops = Some(o);
    } else {
        app.show_tempo_ops = false;
    }
}

fn pos_edit(ui: &mut egui::Ui, p: &Project, tick: &mut u64, id: &str) {
    let key = egui::Id::unique(id);
    let mut s: String = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| p.format_position(*tick));
    let r = ui.add(egui::TextEdit::singleline(&mut s).desired_width(100.0).font(egui::TextStyle::Monospace));
    if r.lost_focus() {
        if let Some(t) = crate::windows::parse_position(p, &s) {
            *tick = t;
        }
        s = p.format_position(*tick);
    } else if !r.has_focus() {
        s = p.format_position(*tick);
    }
    ui.data_mut(|d| d.insert_temp(key, s));
}

// ------------------------------------------------------------------ Interprete ritmo

#[derive(Clone, Debug)]
pub struct Interpreter {
    pub tap_step: u64,
    /// Finestra in tick di Logic (1/3840 di nota intera); 0 = ogni tocco è accettato.
    pub window: u64,
    pub response: u32,
    pub max_change: f64,
    pub count_in: u32,
    pub smoothing: bool,
    pub record: bool,
    /// Tutti i tocchi ricevuti (per il conteggio) e l'ultimo accettato.
    pub taps: Vec<f64>,
    pub last_ok: Option<f64>,
    pub raw: Vec<f64>,
    /// Ultimi lampeggi degli indicatori Pre e Post (secondi dell'orologio della UI) e se il
    /// tocco era nella finestra (giallo) o fuori (rosso).
    pub pre_flash: f64,
    pub post_flash: f64,
    pub in_range: bool,
    pub bpm: Option<f64>,
}

impl Default for Interpreter {
    fn default() -> Self {
        Interpreter { tap_step: PPQ, window: 3840, response: 4, max_change: 4.0, count_in: 4, smoothing: true, record: true, taps: Vec::new(), last_ok: None, raw: Vec::new(), pre_flash: -1.0, post_flash: -1.0, in_range: true, bpm: None }
    }
}

const TAP_STEPS: [(u64, &str); 4] = [(PPQ * 2, "1/2"), (PPQ, "1/4"), (PPQ / 2, "1/8"), (PPQ / 4, "1/16")];

impl Interpreter {
    /// Un tocco all'istante `now` (secondi) con il ritmo corrente `cur`: restituisce il nuovo ritmo
    /// se il tocco è accettato dopo il conteggio (manuale di Logic, "Tempo Interpreter").
    pub fn tap(&mut self, now: f64, cur: f64) -> Option<f64> {
        self.pre_flash = now;
        // Una pausa lunga ricomincia il conteggio.
        if self.taps.last().is_some_and(|t| now - t > 3.0) {
            self.taps.clear();
            self.last_ok = None;
            self.raw.clear();
        }
        self.taps.push(now);
        let Some(prev) = self.last_ok else {
            self.last_ok = Some(now);
            self.in_range = true;
            return None;
        };
        // Durata attesa di un Valore tocchi al ritmo corrente, e quanti valori sono passati.
        let step_secs = 60.0 / cur.max(1.0) * self.tap_step as f64 / PPQ as f64;
        let dt = now - prev;
        let steps = (dt / step_secs).round().max(1.0);
        // Finestra: tick di Logic (3840 per nota intera) → secondi; metà prima e metà dopo il passo.
        let win_secs = self.window as f64 / 960.0 * 60.0 / cur.max(1.0);
        let err = (dt - steps * step_secs).abs();
        self.in_range = self.window == 0 || err <= win_secs / 2.0;
        if !self.in_range {
            return None;
        }
        self.last_ok = Some(now);
        self.post_flash = now;
        // Conteggio: si segue il ritmo dal primo tocco dopo i tocchi di conteggio.
        if self.taps.len() <= self.count_in as usize {
            return None;
        }
        let raw = 60.0 * steps * self.tap_step as f64 / PPQ as f64 / dt.max(1e-6);
        self.raw.push(raw);
        if self.raw.len() > 3 {
            self.raw.remove(0);
        }
        let target = if self.smoothing { self.raw.iter().sum::<f64>() / self.raw.len() as f64 } else { raw };
        // Risposta ritmo: valori alti seguono di più i tocchi (4 va bene quasi sempre).
        let k = (self.response as f64 / 8.0).min(1.0);
        let b = cur + ((target - cur) * k).clamp(-self.max_change, self.max_change);
        let b = (b * 100.0).round() / 100.0;
        self.bpm = Some(b);
        Some(b)
    }
}

impl SonoraApp {
    /// Un tocco (pulsante Batti, tasto T con la finestra aperta): dopo il conteggio il ritmo del
    /// progetto segue i tocchi; con Registrazione ritmo, in registrazione, si scrive l'elenco ritmo.
    pub fn interpreter_tap(&mut self, now: f64) {
        let Some(mut it) = self.tempo_interp.take() else { return };
        let pos = self.position().max(0.0) as u64;
        let cur = it.bpm.unwrap_or(self.project.bpm_at(pos));
        if let Some(b) = it.tap(now, cur) {
            if it.record && self.recording() {
                let t = pos / it.tap_step.max(1) * it.tap_step.max(1);
                set_at(&mut self.project, t, b);
                self.project.normalize_tempo();
            } else if self.project.tempo_changes.is_empty() {
                self.project.bpm = b;
            } else {
                // Senza registrazione si segue il ritmo battuto dal punto corrente.
                let at = self.project.bar_at(pos).start;
                set_at(&mut self.project, at, b);
                self.project.normalize_tempo();
            }
            self.project.refresh_audio_lengths();
        }
        self.tempo_interp = Some(it);
    }
}

pub fn interpreter_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut it) = app.tempo_interp.take() else { return };
    let mut open = true;
    let now = ctx.input(|i| i.time);
    let mut tap = false;
    egui::Window::new(engine::tf!("{} - Interprete ritmo", "{} - Tempo Interpreter", app.project.name)).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
        egui::Grid::new("tinterp").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
            ui.label(tx("Valore tocchi:", "Tap Step:"));
            let cur = TAP_STEPS.iter().find(|s| s.0 == it.tap_step).map(|s| s.1).unwrap_or("1/4");
            egui::ComboBox::from_id_salt("ti_step").selected_text(cur).show_ui(ui, |ui| {
                for (t, n) in TAP_STEPS {
                    crate::theme::sel_value(ui, &mut it.tap_step, t, n);
                }
            });
            ui.end_row();
            ui.label(tx("Finestra:", "Window:"));
            ui.add(egui::DragValue::new(&mut it.window).range(0..=15360).suffix(if engine::lang::english() { " Ticks" } else { " Tick" }));
            ui.end_row();
            ui.label(tx("Risposta ritmo:", "Tempo Response:"));
            ui.add(egui::DragValue::new(&mut it.response).range(1..=16));
            ui.end_row();
            ui.label(tx("Modifica max. ritmo:", "Max. Tempo Change:"));
            ui.add(egui::DragValue::new(&mut it.max_change).range(0.1..=50.0).speed(0.1).max_decimals(1).suffix(" bpm"));
            ui.end_row();
            ui.label(tx("Conteggio tocchi:", "Tap Count-In:"));
            ui.add(egui::DragValue::new(&mut it.count_in).range(1..=16));
            ui.end_row();
        });
        crate::theme::check_box(ui, &mut it.smoothing, tx("Smussatura", "Smoothing"));
        crate::theme::check_box(ui, &mut it.record, tx("Registrazione ritmo", "Tempo Recording"));
        ui.horizontal(|ui| {
            let led = |ui: &mut egui::Ui, on: bool, ok: bool| {
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                let c = if !on { Color32::from_gray(60) } else if ok { Color32::from_rgb(0xf2, 0xc2, 0x1e) } else { Color32::from_rgb(0xe0, 0x40, 0x40) };
                ui.painter().circle_filled(r.center(), 4.5, c);
            };
            ui.label("Pre:");
            led(ui, now - it.pre_flash < 0.12, it.in_range);
            ui.label("Post:");
            led(ui, now - it.post_flash < 0.12, true);
            ui.add_space(16.0);
            if crate::theme::btn(ui, tx("Batti (T)", "Tap (T)")).clicked() {
                tap = true;
            }
            if let Some(b) = it.bpm {
                ui.label(RichText::new(format!("{b:.2} bpm")).monospace());
            }
        });
        ui.add_space(4.0);
        ui.label(RichText::new(tx(
            "Quando questa finestra è aperta, può essere riprodotta solo la traccia dello strumento software selezionato.",
            "Only the selected software instrument track can play when this window is open.",
        )).size(10.5).color(theme::TEXT_DIM));
    });
    if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::T)) {
        tap = true;
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
    if open {
        app.tempo_interp = Some(it);
        if tap {
            app.interpreter_tap(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curva_e_costante() {
        let mut p = Project::default();
        let bar = p.ticks_per_bar();
        let mut o = TempoOps::new(&p, bar, bar * 2);
        o.bpm_from = 100.0;
        o.bpm_to = 140.0;
        apply(&mut p, &o, 1);
        assert!((p.bpm_at(bar) - 100.0).abs() < 1e-6);
        assert!(p.bpm_at(bar * 2 - 1) >= 129.9);
        assert!((p.bpm_at(bar * 2) - 120.0).abs() < 1e-6, "senza Continua torna al ritmo precedente");
        o.op = 1;
        o.continue_new = true;
        apply(&mut p, &o, 1);
        assert!((p.bpm_at(bar * 3) - 100.0).abs() < 1e-6);
        o.op = 6;
        o.amount = 1.0;
        apply(&mut p, &o, 1);
    }

    /// Interprete ritmo: conteggio, finestra e Modifica max. ritmo.
    #[test]
    fn interprete_tocchi() {
        let mut it = Interpreter { smoothing: false, response: 8, ..Default::default() };
        // 4 tocchi di conteggio a 120 bpm (0,5 s): nessun cambio.
        for k in 0..4 {
            assert!(it.tap(k as f64 * 0.5, 120.0).is_none());
        }
        // Tocchi a 0,48 s (125 bpm): il ritmo sale di al massimo 4 bpm per tocco.
        let b = it.tap(1.5 + 0.48, 120.0).unwrap();
        assert!((b - 124.0).abs() < 0.01, "{b}");
        // Con una finestra di 1/8 un tocco a metà tra due passi è fuori: ignorato.
        it.window = 480;
        assert!(it.tap(1.98 + 0.25, b).is_none());
        assert!(!it.in_range);
        // Finestra 0: ogni tocco è accettato.
        it.window = 0;
        assert!(it.tap(1.98 + 0.73, b).is_some());
    }
}
