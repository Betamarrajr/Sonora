//! Modalità della barra di controllo: Pausa, Punch automatico, Assolo (con Blocco assolo) e
//! Accordatore, come in Logic Pro.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Color32, RichText, Sense, Stroke, pos2, vec2};
use engine::lang::tx;
use engine::{Command, PPQ};

impl SonoraApp {
    /// Pausa: ferma senza le opzioni del pulsante Interrompi; Riproduci riprende da qui.
    pub fn pause(&mut self) {
        if self.playing() {
            self.stop_recording();
            self.audio.send(Command::Stop);
        } else {
            self.toggle_play();
        }
    }

    /// Primo tick visibile nell'area tracce.
    pub fn view_left_tick(&self) -> u64 {
        let ppt = self.px_per_beat / PPQ as f32;
        (self.scroll_x / ppt.max(1e-6)).max(0.0) as u64
    }

    /// Punch automatico: all'accensione la zona parte dal ciclo (o dalla battuta del cursore).
    pub fn toggle_autopunch(&mut self) {
        let pos = self.position().max(0.0) as u64;
        let p = &mut self.project;
        p.punch_enabled = !p.punch_enabled;
        if p.punch_enabled && p.punch_end <= p.punch_start {
            if p.loop_end > p.loop_start {
                p.punch_start = p.loop_start;
                p.punch_end = p.loop_end;
            } else {
                let b = p.bar_at(pos);
                p.punch_start = b.start;
                p.punch_end = p.bar_start(b.index + 2);
            }
        }
    }

    /// "La selezione a cornice (o la sua linea) attiva la registrazione con punch automatico".
    pub fn autopunch_tick(&mut self) {
        let Some(m) = self.marquee.as_ref().map(|m| (m.start, m.end)) else { return };
        if self.last_punch_marquee == Some(m) {
            return;
        }
        self.last_punch_marquee = Some(m);
        if m.1 > m.0 && self.topts.marquee_punch {
            self.project.punch_enabled = true;
            self.project.punch_start = m.0;
            self.project.punch_end = m.1;
        } else if m.1 <= m.0 && self.topts.marquee_line_punch {
            // Linea: dal punto fino alla fine del progetto.
            self.project.punch_enabled = true;
            self.project.punch_start = m.0;
            self.project.punch_end = self.project.song_end.max(m.0 + 1);
        }
    }

    /// Pulsante Assolo: le regioni selezionate suonano da sole.
    pub fn toggle_solo_mode(&mut self) {
        self.solo_mode = !self.solo_mode;
        self.sent_solo = None;
    }

    /// Invia al motore l'assolo delle regioni (pulsante Assolo o strumento Solo).
    pub fn solo_mode_tick(&mut self) {
        if self.solo_tool.is_some() {
            return;
        }
        let want: Vec<u64> = if self.solo_mode {
            if self.solo_lock { self.solo_locked.clone() } else { self.selected_region_ids() }
        } else {
            Vec::new()
        };
        if !self.solo_lock {
            self.solo_locked = want.clone();
        }
        if self.sent_solo.as_ref() != Some(&want) {
            self.audio.send(Command::SoloRegions(want.clone()));
            self.sent_solo = Some(want);
        }
    }

    /// L'Accordatore della barra di controllo è disponibile solo con una traccia audio
    /// selezionata (manuale, comandi della barra: «When an audio track is selected, this button
    /// turns the Tuner on or off»).
    pub fn tuner_available(&self) -> bool {
        self.selected_track.and_then(|t| self.project.track(t)).is_some_and(|t| t.is_audio())
    }

    /// Accordatore (manuale degli effetti, «Use the Tuner utility»): analizza l'ingresso della
    /// traccia audio selezionata. Indicatore grafico in cent (verde = intonato, arancione =
    /// stonato), nota di riferimento, deviazione in cent, campo dell'intonazione di riferimento
    /// (trascina in verticale, 410…470 Hz a passi di 0,1, doppio clic = 440), pulsante Mute (silenzia
    /// il canale attivo) e menu Vista (orizzontale/verticale e dimensione).
    pub fn tuner_window(&mut self, ctx: &egui::Context) {
        if !self.show_tuner {
            if self.tuner.muted_track.is_some() {
                self.tuner_set_mute(false);
            }
            return;
        }
        let mut open = true;
        let input = match self.selected_track.and_then(|t| self.project.track(t)).map(|t| t.instrument.clone()) {
            Some(engine::Instrument::Audio(a)) => Some(a.input as usize),
            _ => None,
        };
        let sr = self.input_history.sample_rate().max(1) as usize;
        // Modalità di prova (SONORA_FAKE_TUNER_HZ=frequenza): sinusoide al posto dell'ingresso.
        let data = match fake_tuner_hz() {
            Some(f) => (0..4096).map(|i| (i as f32 * f * std::f32::consts::TAU / sr as f32).sin() * 0.5).collect(),
            None => input.map(|i| self.input_history.recent(i, 4096, self.playing())).unwrap_or_default(),
        };
        let reading = detect_pitch(&data, sr as f32).map(|f| tuner_reading(f, self.tuner.reference));
        // Lettura stabile: l'ultima nota resta visibile per un attimo quando il suono si spegne.
        let now = ctx.input(|i| i.time);
        if let Some(r) = reading {
            self.tuner.last = Some((r, now));
        }
        let shown = self.tuner.last.filter(|(_, t)| now - *t < 0.6).map(|(r, _)| r);
        let scale = [0.8f32, 1.0, 1.3][self.tuner.size.min(2) as usize];
        let vertical = self.tuner.vertical;
        let mut mute_click = false;
        egui::Window::new(tx("Accordatore", "Tuner")).id(egui::Id::unique("tuner_window")).default_pos(pos2(560.0, 180.0)).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            // Barra in alto: Mute, Vista, intonazione di riferimento.
            ui.horizontal(|ui| {
                let m = ui.add(crate::theme::btnw(ui, RichText::new("M").strong()).selected(self.tuner.muted_track.is_some()).min_size(vec2(24.0, 20.0))).on_hover_text(tx("Mute: silenzia il canale attivo", "Mute: silence the active channel"));
                if m.clicked() {
                    mute_click = true;
                }
                let v = crate::theme::btn(ui, tx("Vista", "View")).on_hover_text(tx("Vista orizzontale o verticale e dimensione", "Horizontal or vertical display and size"));
                egui::Popup::menu(&v).show(|ui| {
                    if crate::theme::sel_label(ui, !self.tuner.vertical, tx("Orizzontale", "Horizontal")).clicked() {
                        self.tuner.vertical = false;
                        ui.close();
                    }
                    if crate::theme::sel_label(ui, self.tuner.vertical, tx("Verticale", "Vertical")).clicked() {
                        self.tuner.vertical = true;
                        ui.close();
                    }
                    ui.separator();
                    for (k, l) in [tx("Piccola", "Small"), tx("Media", "Medium"), tx("Grande", "Large")].into_iter().enumerate() {
                        if crate::theme::sel_label(ui, self.tuner.size == k as u8, l).clicked() {
                            self.tuner.size = k as u8;
                            ui.close();
                        }
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("Hz").color(theme::TEXT_DIM));
                    let r = ui.add(egui::DragValue::new(&mut self.tuner.reference).range(410.0..=470.0).speed(0.1).fixed_decimals(1)).on_hover_text(tx("Intonazione di riferimento del La (trascina in verticale, doppio clic: 440)", "Reference tuning of A (drag vertically, double-click: 440)"));
                    if r.double_clicked() {
                        self.tuner.reference = 440.0;
                    }
                    self.tuner.reference = tuner_clamp_ref(self.tuner.reference);
                    ui.label(RichText::new(tx("La =", "A =")).color(theme::TEXT_DIM));
                });
            });
            let size = if vertical { vec2(120.0, 260.0) } else { vec2(300.0, 150.0) } * scale;
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            paint_tuner(ui.painter(), rect, shown, vertical, input.is_some() || fake_tuner_hz().is_some());
        });
        if mute_click {
            let on = self.tuner.muted_track.is_none();
            self.tuner_set_mute(on);
        }
        ctx.request_repaint();
        self.show_tuner = open;
    }

    /// Mute dell'Accordatore: silenzia (o ripristina) il canale della traccia audio selezionata.
    pub fn tuner_set_mute(&mut self, on: bool) {
        if on {
            if let Some(tid) = self.selected_track.filter(|_| self.tuner_available()) {
                if let Some(t) = self.project.track_mut(tid) {
                    self.tuner.muted_track = Some((tid, t.mute));
                    t.mute = true;
                }
            }
        } else if let Some((tid, was)) = self.tuner.muted_track.take() {
            if let Some(t) = self.project.track_mut(tid) {
                t.mute = was;
            }
        }
        self.sync_engine();
    }
}

/// Stato dell'Accordatore.
#[derive(Clone, Debug)]
pub struct TunerState {
    pub reference: f32,
    pub vertical: bool,
    pub size: u8,
    /// Traccia silenziata dal pulsante Mute e il suo stato di prima.
    pub muted_track: Option<(u64, bool)>,
    /// Ultima lettura e quando.
    pub last: Option<(TunerReading, f64)>,
}

impl Default for TunerState {
    fn default() -> Self {
        TunerState { reference: 440.0, vertical: false, size: 1, muted_track: None, last: None }
    }
}

/// Lettura dell'Accordatore: nota più vicina (MIDI) e deviazione in cent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TunerReading {
    pub note: u8,
    pub cents: f32,
    pub hz: f32,
}

impl TunerReading {
    /// Verde se intonata (entro ±3 cent), altrimenti arancione (manuale).
    pub fn in_tune(&self) -> bool {
        self.cents.abs() <= 3.0
    }
}

/// Nota più vicina e deviazione in cent rispetto all'intonazione di riferimento del La.
pub fn tuner_reading(hz: f32, reference: f32) -> TunerReading {
    let midi = 69.0 + 12.0 * (hz / reference).log2();
    let note = midi.round().clamp(0.0, 127.0);
    TunerReading { note: note as u8, cents: (midi - note) * 100.0, hz }
}

/// Intonazione di riferimento: 410…470 Hz a passi di 0,1 (manuale).
pub fn tuner_clamp_ref(v: f32) -> f32 {
    ((v.clamp(410.0, 470.0) * 10.0).round()) / 10.0
}

fn fake_tuner_hz() -> Option<f32> {
    std::env::var("SONORA_FAKE_TUNER_HZ").ok().and_then(|v| v.parse().ok())
}

/// Indicatore dell'Accordatore: arco di segmenti da −50 a +50 cent (orizzontale) o colonna
/// (verticale); i segmenti dal centro alla deviazione si accendono, verdi se intonata e arancioni
/// se no; sotto la nota e la deviazione in cent.
fn paint_tuner(p: &egui::Painter, rect: egui::Rect, r: Option<TunerReading>, vertical: bool, has_input: bool) {
    p.rect_filled(rect, 6.0, Color32::from_rgb(0x1c, 0x1d, 0x21));
    let green = Color32::from_rgb(0x4c, 0xd9, 0x64);
    let orange = Color32::from_rgb(0xff, 0x95, 0x2b);
    let off = Color32::from_gray(0x3a);
    let col = r.map(|r| if r.in_tune() { green } else { orange });
    let n = 25i32; // segmenti: −12…+12, uno ogni ~4 cent
    let lit = |k: i32| -> bool {
        let Some(r) = r else { return false };
        let c = k as f32 * 50.0 / 12.0;
        if k == 0 {
            return true;
        }
        (c > 0.0 && r.cents >= c - 2.0) || (c < 0.0 && r.cents <= c + 2.0)
    };
    let text_area;
    if vertical {
        let top = rect.top() + 12.0;
        let h = rect.height() * 0.62;
        let step = h / n as f32;
        for i in 0..n {
            let k = 12 - i;
            let y = top + i as f32 * step;
            let w = if k == 0 { rect.width() * 0.6 } else { rect.width() * 0.45 };
            let seg = egui::Rect::from_center_size(pos2(rect.center().x, y + step / 2.0), vec2(w, (step - 2.0).max(1.0)));
            p.rect_filled(seg, 1.0, if lit(k) { col.unwrap_or(off) } else { off });
        }
        text_area = egui::Rect::from_min_max(pos2(rect.left(), top + h + 4.0), rect.max);
    } else {
        let c = pos2(rect.center().x, rect.top() + rect.height() * 0.92);
        let rad = rect.height() * 0.8;
        for i in 0..n {
            let k = i - 12;
            let a = -std::f32::consts::FRAC_PI_2 + k as f32 * (std::f32::consts::PI * 0.3 / 12.0);
            let len = if k == 0 { 16.0 } else if k % 3 == 0 { 12.0 } else { 9.0 };
            let d = vec2(a.cos(), a.sin());
            p.line_segment([c + d * (rad - len), c + d * rad], Stroke::new(if k == 0 { 4.0 } else { 3.0 }, if lit(k) { col.unwrap_or(off) } else { off }));
        }
        text_area = egui::Rect::from_min_max(pos2(rect.left(), c.y - rad * 0.62), rect.max);
    }
    match r {
        Some(r) => {
            let name = crate::piano::note_name(r.note);
            p.text(pos2(text_area.center().x, text_area.top() + 14.0), egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(24.0), col.unwrap_or(Color32::WHITE));
            p.text(pos2(text_area.center().x, text_area.top() + 36.0), egui::Align2::CENTER_CENTER, format!("{:+.0} cent", r.cents), egui::FontId::proportional(12.0), Color32::from_gray(0xc8));
        }
        None => {
            let msg = if has_input { tx("Suona una nota", "Play a note") } else { tx("Seleziona una traccia audio", "Select an audio track") };
            p.text(pos2(text_area.center().x, text_area.top() + 20.0), egui::Align2::CENTER_CENTER, msg, egui::FontId::proportional(13.0), Color32::from_gray(0x90));
        }
    }
}

/// Altezza fondamentale con l'autocorrelazione normalizzata (YIN semplificato).
pub fn detect_pitch(x: &[f32], sr: f32) -> Option<f32> {
    let n = x.len();
    if n < 1024 {
        return None;
    }
    let rms = (x.iter().map(|v| v * v).sum::<f32>() / n as f32).sqrt();
    if rms < 0.005 {
        return None;
    }
    let min_lag = (sr / 1200.0) as usize;
    let max_lag = ((sr / 40.0) as usize).min(n / 2);
    let w = n - max_lag;
    // Funzione differenza cumulata normalizzata.
    let mut d = vec![0.0f32; max_lag + 1];
    for (tau, dv) in d.iter_mut().enumerate().skip(1) {
        let mut s = 0.0;
        for i in 0..w {
            let e = x[i] - x[i + tau];
            s += e * e;
        }
        *dv = s;
    }
    let mut cum = 0.0;
    let mut dn = vec![1.0f32; max_lag + 1];
    for tau in 1..=max_lag {
        cum += d[tau];
        dn[tau] = if cum > 0.0 { d[tau] * tau as f32 / cum } else { 1.0 };
    }
    let mut tau = min_lag.max(2);
    while tau < max_lag {
        if dn[tau] < 0.15 {
            while tau + 1 < max_lag && dn[tau + 1] < dn[tau] {
                tau += 1;
            }
            // Interpolazione parabolica.
            let (a, b, c) = (dn[tau - 1], dn[tau], dn[tau + 1]);
            let den = a - 2.0 * b + c;
            let off = if den.abs() > 1e-9 { 0.5 * (a - c) / den } else { 0.0 };
            return Some(sr / (tau as f32 + off));
        }
        tau += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn detects_a440() {
        let sr = 48000.0;
        let x: Vec<f32> = (0..4096).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / sr).sin() * 0.5).collect();
        let f = super::detect_pitch(&x, sr).unwrap();
        assert!((f - 440.0).abs() < 1.0, "{f}");
    }

    #[test]
    fn accordatore_nota_e_cent() {
        use super::*;
        let r = tuner_reading(440.0, 440.0);
        assert_eq!(r.note, 69);
        assert!(r.cents.abs() < 0.01 && r.in_tune());
        // 446 Hz con La = 440: La, +23,4 cent, stonata (arancione).
        let r = tuner_reading(446.0, 440.0);
        assert_eq!(r.note, 69);
        assert!((r.cents - 23.4).abs() < 0.2 && !r.in_tune(), "{:?}", r);
        // Con La = 446 la stessa nota è intonata.
        assert!(tuner_reading(446.0, 446.0).in_tune());
        // Mi sotto (329,63 Hz) leggermente calante.
        let r = tuner_reading(328.0, 440.0);
        assert_eq!(r.note, 64);
        assert!(r.cents < -3.0);
        assert_eq!(tuner_clamp_ref(400.0), 410.0);
        assert_eq!(tuner_clamp_ref(471.0), 470.0);
        assert_eq!(tuner_clamp_ref(441.04), 441.0);
        // Rilevamento + lettura su una sinusoide.
        let sr = 48000.0;
        let x: Vec<f32> = (0..4096).map(|i| (i as f32 * 196.0 * std::f32::consts::TAU / sr).sin() * 0.5).collect();
        let f = detect_pitch(&x, sr).unwrap();
        assert_eq!(tuner_reading(f, 440.0).note, 55);
    }
}

#[cfg(test)]
mod tuner_app_tests {
    #[test]
    fn accordatore_attivo_solo_con_traccia_audio_e_mute() {
        let mut app = crate::menumodel::parity::base_app();
        // Traccia audio selezionata: disponibile.
        assert!(app.tuner_available());
        let tid = app.selected_track.unwrap();
        // Mute dell'Accordatore: silenzia il canale attivo e lo ripristina.
        app.tuner_set_mute(true);
        assert!(app.project.track(tid).unwrap().mute);
        app.tuner_set_mute(false);
        assert!(!app.project.track(tid).unwrap().mute);
        // Traccia strumento selezionata: non disponibile.
        app.new_track_below(engine::InstrumentKind::Synth);
        assert!(!app.project.track(app.selected_track.unwrap()).unwrap().is_audio());
        assert!(!app.tuner_available());
        // Nessuna traccia selezionata.
        app.selected_track = None;
        assert!(!app.tuner_available());
    }
}
