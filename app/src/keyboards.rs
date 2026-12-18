//! Tastiere e finestre di inserimento, come in Logic Pro:
//! - Tastiera musicale (Ctrl+K): finestra con la disposizione dei tasti; Z/X ottava, C/V velocity,
//!   1/2 pitch bend, 3–8 modulazione, Tab sustain;
//! - Tastiera a schermo (Finestra > Mostra tastiera): clic sui tasti, più in basso = più forte,
//!   panoramica con il rettangolo blu e i triangoli per l'ottava;
//! - Tastiera di inserimento step: durate, terzina, punto, accordo, velocity da ppp a fff, canale,
//!   sostieni note inserite, quantizza;
//! - Ripetizione nota (Note Repeat) e Spot Erase in finestre fluttuanti.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Color32, Key, Rect, RichText, Sense, Stroke, pos2, vec2};
use engine::lang::tx;
use engine::{Command, MidiMsg, Note, PPQ, Region};

/// Stato delle tastiere e delle finestre di inserimento.
pub struct KeyboardState {
    /// Tastiera a schermo: prima nota visibile (Do) e note tenute.
    pub kb_low: u8,
    held: Option<u8>,
    /// Tastiera musicale: velocity, modulazione e sustain.
    pub typing_vel: u8,
    pub typing_mod: u8,
    pub typing_sustain: bool,
    bend_held: Option<Key>,
    /// Inserimento step: durata (tick), terzina, punto, accordo, velocity, canale, quantizza.
    pub step_len: u64,
    pub triplet: bool,
    triplet_left: u8,
    pub dot: bool,
    pub chord: bool,
    pub step_vel: u8,
    pub step_channel: u8,
    pub quantize: bool,
    /// Ultime note inserite (per "Sostieni note inserite").
    last_inserted: Vec<(u64, usize)>,
    /// Ripetizione nota: finestra aperta, velocity (0 = come suonata), dettagli.
    pub repeat_win: bool,
    pub repeat_vel: u8,
    pub repeat_more: bool,
}

impl Default for KeyboardState {
    fn default() -> Self {
        KeyboardState {
            kb_low: 48,
            held: None,
            typing_vel: 100,
            typing_mod: 0,
            typing_sustain: false,
            bend_held: None,
            step_len: PPQ / 4,
            triplet: false,
            triplet_left: 0,
            dot: false,
            chord: false,
            step_vel: 80,
            step_channel: 1,
            quantize: false,
            last_inserted: Vec::new(),
            repeat_win: false,
            repeat_vel: 0,
            repeat_more: false,
        }
    }
}

/// Velocity dei pulsanti della tastiera step (ppp … fff).
const DYN: [(&str, u8); 8] = [("ppp", 16), ("pp", 32), ("p", 48), ("mp", 64), ("mf", 80), ("f", 96), ("ff", 112), ("fff", 127)];
const LENS: [(&str, u64); 8] = [("1/1", PPQ * 4), ("1/2", PPQ * 2), ("1/4", PPQ), ("1/8", PPQ / 2), ("1/16", PPQ / 4), ("1/32", PPQ / 8), ("1/64", PPQ / 16), ("1/128", PPQ / 32)];

/// Panoramica della tastiera completa (barra della Superficie sonora): 128 note in miniatura.
pub fn mini_keyboard(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, 2.0, Color32::from_gray(0x30));
    let whites: Vec<u8> = (0..128u8).filter(|n| !is_black(*n)).collect();
    let ww = r.width() / whites.len() as f32;
    for (i, _) in whites.iter().enumerate() {
        let x = r.left() + i as f32 * ww;
        p.rect_filled(Rect::from_min_size(pos2(x, r.top() + 4.0), vec2((ww - 0.6).max(0.6), r.height() - 4.0)), 0.0, Color32::from_gray(0xd0));
    }
    for (i, &n) in whites.iter().enumerate() {
        if n < 127 && is_black(n + 1) {
            let x = r.left() + (i + 1) as f32 * ww - ww * 0.3;
            p.rect_filled(Rect::from_min_size(pos2(x, r.top() + 4.0), vec2(ww * 0.6, (r.height() - 4.0) * 0.6)), 0.0, Color32::from_gray(0x20));
        }
    }
}

fn is_black(p: u8) -> bool {
    matches!(p % 12, 1 | 3 | 6 | 8 | 10)
}

/// Disegna una tastiera tra `lo` e `hi` (incluse); restituisce la nota sotto il puntatore e la
/// sua altezza relativa (0 in alto, 1 in basso) per la velocity.
fn piano(ui: &mut egui::Ui, rect: Rect, lo: u8, hi: u8, lit: &[u8]) -> Option<(u8, f32)> {
    let p = ui.painter();
    let whites: Vec<u8> = (lo..=hi).filter(|n| !is_black(*n)).collect();
    let ww = rect.width() / whites.len().max(1) as f32;
    let pointer = ui.ctx().pointer_latest_pos().filter(|q| rect.contains(*q));
    let mut hit = None;
    let mut wx = Vec::new();
    for (i, &n) in whites.iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + i as f32 * ww, rect.top()), vec2(ww - 1.0, rect.height()));
        p.rect_filled(r, 2.0, if lit.contains(&n) { theme::ACCENT } else { Color32::from_gray(235) });
        if n % 12 == 0 {
            p.text(r.center_bottom() - vec2(0.0, 4.0), egui::Align2::CENTER_BOTTOM, crate::piano::note_name(n), egui::FontId::proportional(9.0), Color32::from_gray(90));
        }
        wx.push((n, r));
    }
    let bh = rect.height() * 0.6;
    let mut blacks = Vec::new();
    for (n, r) in &wx {
        let b = n + 1;
        if b <= hi && is_black(b) {
            let br = Rect::from_center_size(pos2(r.right() + 0.5, rect.top() + bh / 2.0), vec2(ww * 0.6, bh));
            p.rect_filled(br, 2.0, if lit.contains(&b) { theme::ACCENT } else { Color32::from_gray(30) });
            blacks.push((b, br));
        }
    }
    if let Some(q) = pointer {
        if let Some((n, r)) = blacks.iter().find(|(_, r)| r.contains(q)) {
            hit = Some((*n, ((q.y - r.top()) / r.height()).clamp(0.0, 1.0)));
        } else if let Some((n, r)) = wx.iter().find(|(_, r)| r.contains(q)) {
            hit = Some((*n, ((q.y - r.top()) / r.height()).clamp(0.0, 1.0)));
        }
    }
    hit
}

impl SonoraApp {
    fn live_note(&mut self, pitch: u8, vel: Option<u8>) {
        self.sync_engine();
        let msg = match vel {
            Some(v) => MidiMsg::NoteOn { pitch, velocity: v.max(1) },
            None => MidiMsg::NoteOff { pitch, velocity: engine::RELEASE_VELOCITY },
        };
        self.audio.send(Command::MidiIn { port: None, channel: 0, msg });
    }

    /// Tasti della tastiera musicale oltre alle note: velocity, modulazione, pitch bend, sustain.
    pub fn typing_extra_keys(&mut self, ctx: &egui::Context) {
        let (c, v, tab, nums, bend_dn, bend_up, rel1, rel2) = ctx.input(|i| {
            let m = !i.modifiers.command && !i.modifiers.alt;
            let nums: Option<u8> = [(Key::Num3, 0u8), (Key::Num4, 1), (Key::Num5, 2), (Key::Num6, 3), (Key::Num7, 4), (Key::Num8, 5)].iter().find(|(k, _)| m && i.key_pressed(*k)).map(|x| x.1);
            (m && i.key_pressed(Key::C), m && i.key_pressed(Key::V), m && i.key_pressed(Key::Tab), nums, m && i.key_pressed(Key::Num1), m && i.key_pressed(Key::Num2), i.key_released(Key::Num1), i.key_released(Key::Num2))
        });
        if c {
            self.kb.typing_vel = self.kb.typing_vel.saturating_sub(20).max(1);
        }
        if v {
            self.kb.typing_vel = (self.kb.typing_vel as u16 + 20).min(127) as u8;
        }
        let send = |app: &mut SonoraApp, msg: MidiMsg| {
            app.sync_engine();
            app.audio.send(Command::MidiIn { port: None, channel: 0, msg });
        };
        if let Some(k) = nums {
            self.kb.typing_mod = [0u8, 25, 50, 75, 100, 127][k as usize];
            let m = self.kb.typing_mod;
            send(self, MidiMsg::Cc { cc: 1, value: m });
        }
        if tab {
            self.kb.typing_sustain = !self.kb.typing_sustain;
            let v = if self.kb.typing_sustain { 127 } else { 0 };
            send(self, MidiMsg::Cc { cc: 64, value: v });
            // Tab senza note tenute nell'inserimento step = pausa.
            if self.show_step_keyboard && !self.kb.typing_sustain {
                self.step_rest();
            }
        }
        if bend_dn || bend_up {
            self.kb.bend_held = Some(if bend_dn { Key::Num1 } else { Key::Num2 });
            send(self, MidiMsg::PitchBend(if bend_dn { 0 } else { 16383 }));
        }
        if (rel1 && self.kb.bend_held == Some(Key::Num1)) || (rel2 && self.kb.bend_held == Some(Key::Num2)) {
            self.kb.bend_held = None;
            send(self, MidiMsg::PitchBend(8192));
        }
    }

    /// Durata della prossima nota della tastiera step (terzina e punto applicati).
    fn step_length(&self) -> u64 {
        let mut l = self.kb.step_len;
        if self.kb.triplet {
            l = l * 2 / 3;
        }
        if self.kb.dot {
            l += l / 2;
        }
        l.max(1)
    }

    /// Inserisce una nota alla posizione del cursore nella regione selezionata (o in una nuova).
    pub fn step_insert(&mut self, pitch: u8, velocity: u8) {
        let Some(track) = self.selected_track.filter(|t| self.project.track(*t).is_some_and(|x| !x.is_audio())) else {
            self.status = tx("Seleziona una traccia di strumento", "Select a software instrument track").into();
            return;
        };
        let mut pos = self.position().max(0.0) as u64;
        if self.kb.quantize {
            let step = self.kb.step_len.max(1);
            pos = (pos + step / 2) / step * step;
        }
        let len = self.step_length();
        let rid = match self.selected_region.filter(|(t, _)| *t == track).map(|(_, r)| r).filter(|r| self.region_ref(*r).is_some_and(|g| g.start <= pos && g.audio.is_none())) {
            Some(r) => r,
            None => {
                let b = self.project.bar_at(pos);
                let id = self.project.alloc_id();
                let name = self.project.track(track).map(|t| t.name.clone()).unwrap_or_default();
                if let Some(t) = self.project.track_mut(track) {
                    t.regions.push(Region::new(id, name, b.start, b.len, Vec::new()));
                }
                self.select_region(track, id);
                id
            }
        };
        let erase = self.project.settings.recording.erase_duplicates;
        let mut idx = 0;
        if let Some(r) = self.region_mut(rid) {
            let rel = pos - r.start;
            if erase {
                r.notes.retain(|n| n.pitch != pitch || n.start.abs_diff(rel) > 100);
            }
            r.notes.push(Note { pitch, start: rel, length: len, velocity, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
            r.notes.sort_by_key(|n| (n.start, n.pitch));
            idx = r.notes.iter().position(|n| n.pitch == pitch && n.start == rel).unwrap_or(0);
            if rel + len > r.length {
                r.length = rel + len;
            }
            r.store_active_take();
        }
        if !self.kb.chord {
            self.kb.last_inserted.clear();
        }
        self.kb.last_inserted.push((rid, idx));
        self.selected_notes = vec![idx];
        if !self.kb.chord {
            self.seek(pos + len);
            if self.kb.triplet {
                self.kb.triplet_left = self.kb.triplet_left.saturating_sub(1);
                if self.kb.triplet_left == 0 {
                    self.kb.triplet = false;
                }
            }
        }
        self.status = engine::tf!("Inserimento step: {}", "Step input: {}", self.project.format_position(self.position().max(0.0) as u64));
    }

    /// "Sostieni note inserite": allunga le ultime note; senza note selezionate inserisce una pausa.
    fn step_sustain(&mut self) {
        let len = self.step_length();
        let notes = std::mem::take(&mut self.kb.last_inserted);
        if notes.is_empty() || self.selected_notes.is_empty() {
            return self.step_rest();
        }
        for (rid, i) in &notes {
            if let Some(r) = self.region_mut(*rid) {
                if let Some(n) = r.notes.get_mut(*i) {
                    n.length += len;
                    let end = n.start + n.length;
                    if end > r.length {
                        r.length = end;
                    }
                }
                r.store_active_take();
            }
        }
        self.kb.last_inserted = notes;
        let p = self.position().max(0.0) as u64;
        self.seek(p + len);
    }

    /// Pausa: il cursore avanza della durata scelta.
    pub fn step_rest(&mut self) {
        let p = self.position().max(0.0) as u64;
        let len = self.step_length();
        self.seek(p + len);
        self.kb.last_inserted.clear();
    }
}

/// Tutte le finestre del modulo.
pub fn windows(app: &mut SonoraApp, ctx: &egui::Context) {
    if app.musical_typing {
        app.typing_extra_keys(ctx);
        typing_window(app, ctx);
    }
    // Logic 13: la tastiera grafica è diventata la Superficie sonora (⌘K).
    crate::playsurface::window(app, ctx);
    if app.show_step_keyboard {
        step_window(app, ctx);
    }
    if app.kb.repeat_win {
        repeat_window(app, ctx);
    }
    if app.spot_erase {
        spot_window(app, ctx);
    }
}

/// Pulsanti per passare tra tastiera musicale e tastiera a schermo.
fn switcher(app: &mut SonoraApp, ui: &mut egui::Ui, typing: bool) {
    ui.horizontal(|ui| {
        if crate::theme::sel_label(ui, !typing, tx("Tastiera", "Keyboard")).clicked() && typing {
            app.musical_typing = false;
            app.show_keyboard = true;
        }
        if crate::theme::sel_label(ui, typing, tx("Tastiera musicale", "Musical Typing")).clicked() && !typing {
            app.show_keyboard = false;
            app.musical_typing = true;
        }
    });
}

fn typing_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new(tx("Tastiera musicale", "Musical Typing")).open(&mut open).collapsible(false).resizable(false).default_pos([60.0, 520.0]).show(ctx, |ui| {
        switcher(app, ui, true);
        let (rect, _) = ui.allocate_exact_size(vec2(560.0, 150.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 6.0, theme::PANEL_DARK);
        let key = |p: &egui::Painter, r: Rect, top: &str, bottom: &str, on: bool| {
            p.rect_filled(r, 4.0, if on { theme::ACCENT } else { Color32::from_gray(70) });
            p.text(r.center_top() + vec2(0.0, 4.0), egui::Align2::CENTER_TOP, top, egui::FontId::proportional(13.0), Color32::WHITE);
            p.text(r.center_bottom() - vec2(0.0, 4.0), egui::Align2::CENTER_BOTTOM, bottom, egui::FontId::proportional(9.0), theme::TEXT_DIM);
        };
        // Riga dei numeri: pitch bend e modulazione.
        let row0 = [("1", tx("Bend −", "Bend −")), ("2", tx("Bend +", "Bend +")), ("3", tx("Mod off", "Mod off")), ("4", "Mod"), ("5", "Mod"), ("6", "Mod"), ("7", "Mod"), ("8", "Mod")];
        for (i, (k, l)) in row0.iter().enumerate() {
            key(p, Rect::from_min_size(rect.min + vec2(10.0 + i as f32 * 44.0, 8.0), vec2(40.0, 34.0)), k, l, false);
        }
        let held: Vec<u8> = app.typing_held_pitches();
        let base = (app.typing_octave + 1) * 12;
        let upper = [("W", 1), ("E", 3), ("T", 6), ("Y", 8), ("U", 10)];
        let lower = [("A", 0), ("S", 2), ("D", 4), ("F", 5), ("G", 7), ("H", 9), ("J", 11), ("K", 12)];
        for (k, s) in upper {
            let x = match s {
                1 => 1.0,
                3 => 2.0,
                6 => 4.0,
                8 => 5.0,
                _ => 6.0,
            };
            let pitch = (base + s) as u8;
            key(p, Rect::from_min_size(rect.min + vec2(10.0 + x * 44.0 - 22.0 + 44.0, 48.0), vec2(40.0, 34.0)), k, &crate::piano::note_name(pitch), held.contains(&pitch));
        }
        for (i, (k, s)) in lower.iter().enumerate() {
            let pitch = (base + s) as u8;
            key(p, Rect::from_min_size(rect.min + vec2(54.0 + i as f32 * 44.0, 88.0), vec2(40.0, 34.0)), k, &crate::piano::note_name(pitch), held.contains(&pitch));
        }
        key(p, Rect::from_min_size(rect.min + vec2(10.0, 88.0), vec2(40.0, 34.0)), "Tab", tx("Sustain", "Sustain"), app.kb.typing_sustain);
        p.text(rect.left_bottom() + vec2(10.0, -6.0), egui::Align2::LEFT_BOTTOM, engine::tf!("Z/X ottava: {}   C/V velocity: {}", "Z/X octave: {}   C/V velocity: {}", crate::piano::note_name(base as u8), app.kb.typing_vel), egui::FontId::proportional(11.0), theme::TEXT_DIM);
    });
    if !open {
        app.musical_typing = false;
    }
}

fn keyboard_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new(tx("Tastiera", "Keyboard")).open(&mut open).collapsible(false).resizable(true).default_size([720.0, 170.0]).default_pos([60.0, 560.0]).show(ctx, |ui| {
        switcher(app, ui, false);
        // Panoramica: tutta l'estensione con il rettangolo blu sulla parte visibile.
        let w = ui.available_width().max(300.0);
        let (ov, resp) = ui.allocate_exact_size(vec2(w, 14.0), Sense::click_and_drag());
        let p = ui.painter();
        p.rect_filled(ov, 2.0, Color32::from_gray(50));
        let span = 36u8;
        let fx = |n: f32| ov.left() + 16.0 + n / 128.0 * (ov.width() - 32.0);
        let blue = Rect::from_min_max(pos2(fx(app.kb.kb_low as f32), ov.top()), pos2(fx((app.kb.kb_low + span) as f32), ov.bottom()));
        p.rect_stroke(blue, 2.0, Stroke::new(1.5, Color32::from_rgb(0x4a, 0x90, 0xe2)), egui::StrokeKind::Inside);
        // Triangoli: un'ottava sotto o sopra.
        let left = Rect::from_min_size(ov.min, vec2(14.0, 14.0));
        let right = Rect::from_min_size(pos2(ov.right() - 14.0, ov.top()), vec2(14.0, 14.0));
        p.add(egui::Shape::convex_polygon(vec![left.center() + vec2(3.0, -4.0), left.center() + vec2(3.0, 4.0), left.center() + vec2(-3.0, 0.0)], theme::TEXT, Stroke::NONE));
        p.add(egui::Shape::convex_polygon(vec![right.center() + vec2(-3.0, -4.0), right.center() + vec2(3.0, 0.0), right.center() + vec2(-3.0, 4.0)], theme::TEXT, Stroke::NONE));
        if resp.clicked() || resp.dragged() {
            if let Some(q) = resp.interact_pointer_pos() {
                if left.contains(q) && resp.clicked() {
                    app.kb.kb_low = app.kb.kb_low.saturating_sub(12);
                } else if right.contains(q) && resp.clicked() {
                    app.kb.kb_low = (app.kb.kb_low + 12).min(127 - span);
                } else {
                    let n = ((q.x - ov.left() - 16.0) / (ov.width() - 32.0) * 128.0) as i32 - span as i32 / 2;
                    app.kb.kb_low = ((n.clamp(0, 127 - span as i32) / 12) * 12) as u8;
                }
            }
        }
        let h = ui.available_height().max(80.0);
        let (rect, kresp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        let lit: Vec<u8> = app.kb.held.into_iter().collect();
        let hit = piano(ui, rect, app.kb.kb_low, (app.kb.kb_low + span).min(127), &lit);
        // Più in basso sul tasto = velocity più alta.
        if kresp.is_pointer_button_down_on() {
            if let Some((n, y)) = hit {
                if app.kb.held != Some(n) {
                    if let Some(o) = app.kb.held.take() {
                        app.live_note(o, None);
                    }
                    let v = (20.0 + y * 107.0) as u8;
                    app.live_note(n, Some(v));
                    app.kb.held = Some(n);
                    if app.show_step_keyboard && !app.playing() {
                        app.step_insert(n, v);
                    }
                }
            }
        } else if let Some(o) = app.kb.held.take() {
            app.live_note(o, None);
        }
    });
    if !open {
        app.show_keyboard = false;
    }
}

fn step_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new(tx("Tastiera di inserimento step", "Step Input Keyboard")).open(&mut open).collapsible(false).resizable(false).default_pos([60.0, 600.0]).show(ctx, |ui| {
        ui.horizontal(|ui| {
            for (l, t) in LENS {
                if crate::theme::sel_label(ui, app.kb.step_len == t, l).on_hover_text(tx("Durata della nota", "Note length")).clicked() {
                    app.kb.step_len = t;
                }
            }
            ui.separator();
            if crate::theme::sel_label(ui, app.kb.triplet, "3").on_hover_text(tx("Terzina: le prossime tre note", "Triplet: the next three notes")).clicked() {
                app.kb.triplet = !app.kb.triplet;
                app.kb.triplet_left = if app.kb.triplet { 3 } else { 0 };
            }
            if crate::theme::sel_label(ui, app.kb.dot, "•").on_hover_text(tx("Punto: metà della durata in più", "Dot: half the length more")).clicked() {
                app.kb.dot = !app.kb.dot;
            }
        });
        ui.horizontal(|ui| {
            for (l, v) in DYN {
                if crate::theme::sel_label(ui, app.kb.step_vel == v, RichText::new(l).italics()).on_hover_text(engine::tf!("Velocity {v}", "Velocity {v}")).clicked() {
                    app.kb.step_vel = v;
                }
            }
            ui.separator();
            if crate::theme::btn(ui, tx("Sostieni", "Sustain")).on_hover_text(tx("Sostieni note inserite (senza note selezionate: pausa)", "Sustain inserted notes (no selected notes: rest)")).clicked() {
                app.step_sustain();
            }
            if crate::theme::sel_label(ui, app.kb.quantize, "Q").on_hover_text(tx("Quantizza la prossima nota", "Quantize the next note")).clicked() {
                app.kb.quantize = !app.kb.quantize;
            }
            if crate::theme::sel_label(ui, app.kb.chord, tx("Accordo", "Chord")).on_hover_text(tx("Note sovrapposte: il cursore non avanza", "Stacked notes: the playhead doesn't advance")).clicked() {
                app.kb.chord = !app.kb.chord;
                if !app.kb.chord {
                    let p = app.position().max(0.0) as u64;
                    let l = app.step_length();
                    app.seek(p + l);
                }
            }
            egui::ComboBox::from_id_salt("step_ch").width(54.0).selected_text(engine::tf!("Can. {}", "Ch. {}", app.kb.step_channel)).show_ui(ui, |ui| {
                for c in 1..=16u8 {
                    crate::theme::sel_value(ui, &mut app.kb.step_channel, c, c.to_string());
                }
            });
        });
        let (rect, resp) = ui.allocate_exact_size(vec2(560.0, 70.0), Sense::click());
        let hit = piano(ui, rect, 36, 96, &[]);
        if resp.clicked() {
            if let Some((n, _)) = hit {
                let v = app.kb.step_vel;
                app.live_note(n, Some(v));
                app.pending_note_offs.push((std::time::Instant::now() + std::time::Duration::from_millis(200), app.selected_track.unwrap_or(0), n));
                app.step_insert(n, v);
            }
        }
        ui.label(RichText::new(tx("Clic su un tasto: nota alla posizione del cursore, che poi avanza.", "Click a key: note at the playhead, which then advances.")).size(10.5).color(theme::TEXT_DIM));
    });
    if !open {
        app.show_step_keyboard = false;
    }
}

fn repeat_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let mut open = true;
    let mut changed = false;
    egui::Window::new(tx("Ripetizione nota", "Note Repeat")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.horizontal(|ui| {
            if crate::theme::sel_label(ui, app.kb.repeat_more, if app.kb.repeat_more { "⌄" } else { "›" }).clicked() {
                app.kb.repeat_more = !app.kb.repeat_more;
            }
            if crate::theme::check_box(ui, &mut app.note_repeat, tx("Attiva", "On")).changed() {
                changed = true;
            }
        });
        egui::Grid::new("nr").num_columns(2).show(ui, |ui| {
            ui.label(tx("Frequenza", "Rate"));
            let rates = [(PPQ, "1/4"), (PPQ / 2, "1/8"), (PPQ / 3, "1/8T"), (PPQ / 4, "1/16"), (PPQ / 6, "1/16T"), (PPQ / 8, "1/32"), (PPQ / 12, "1/32T"), (PPQ / 16, "1/64")];
            let cur = rates.iter().find(|r| r.0 == app.repeat_rate).map(|r| r.1).unwrap_or("1/16");
            egui::ComboBox::from_id_salt("nr_rate").selected_text(cur).show_ui(ui, |ui| {
                for (t, l) in rates {
                    changed |= crate::theme::sel_value(ui, &mut app.repeat_rate, t, l).changed();
                }
            });
            ui.end_row();
            ui.label(tx("Velocity", "Velocity"));
            ui.horizontal(|ui| {
                let mut as_played = app.kb.repeat_vel == 0;
                if crate::theme::check_box(ui, &mut as_played, tx("Come suonata", "As played")).changed() {
                    app.kb.repeat_vel = if as_played { 0 } else { 100 };
                    changed = true;
                }
                if !as_played {
                    changed |= ui.add(egui::DragValue::new(&mut app.kb.repeat_vel).range(1..=127)).changed();
                }
            });
            ui.end_row();
            ui.label(tx("Gate", "Gate"));
            changed |= ui.add(egui::Slider::new(&mut app.repeat_gate, 0.05..=1.0).custom_formatter(|v, _| format!("{:.0} %", v * 100.0))).changed();
            ui.end_row();
        });
        if app.kb.repeat_more {
            ui.label(RichText::new(tx("I controller MIDI per frequenza, velocity e gate si assegnano con Apprendi nella finestra dei comandi da tastiera (Fase 20).", "MIDI controllers for rate, velocity and gate are assigned with Learn in the Key Commands window (Phase 20).")).size(10.5).color(theme::TEXT_DIM));
        }
    });
    if changed {
        app.send_note_repeat();
    }
    if !open {
        app.kb.repeat_win = false;
    }
}

fn spot_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Spot Erase").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            let t = ui.input(|i| i.time);
            let on = (t * 2.0) as i64 % 2 == 0;
            ui.painter().circle_filled(r.center(), 7.0, if on { Color32::from_rgb(0xe0, 0x3a, 0x30) } else { Color32::from_rgb(0x70, 0x20, 0x1c) });
            ui.label(tx("Tieni premuta una nota: le sue occorrenze sulla traccia selezionata vengono cancellate al passaggio del cursore.", "Hold a note: its instances on the selected track are erased as the playhead passes."));
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    });
    if !open {
        app.spot_erase = false;
    }
}
