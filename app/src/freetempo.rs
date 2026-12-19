//! Registrazione ritmo libera (Free Tempo Recording), come in Logic Pro: si registra subito, senza
//! conteggio né metronomo, con la traccia in assolo; alla fine una finestra chiede come trattare il
//! tempo della regione registrata.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText};
use engine::lang::tx;

/// Stato del progetto da ripristinare alla fine della registrazione.
#[derive(Clone, Debug)]
pub struct FreeTempo {
    track: u64,
    metronome: bool,
    click_rec: bool,
    count_in: bool,
    cycle: bool,
    solos: Vec<(u64, bool)>,
    armed: Vec<(u64, bool)>,
}

/// Scelte della finestra finale.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    RegionToProject,
    AverageToProject,
    ProjectToRegion,
    Nothing,
}

impl SonoraApp {
    /// Avvia una registrazione a tempo libero sulla traccia audio con il fuoco.
    pub fn free_tempo_record(&mut self) {
        if self.recording() {
            return;
        }
        // Traccia audio o MIDI (strumento software o MIDI esterno) selezionata.
        let Some(track) = self.selected_track.filter(|t| self.project.track(*t).is_some_and(|x| !x.protect && !matches!(x.instrument, engine::Instrument::Aux))) else {
            self.status = tx("Registrazione ritmo libera: seleziona una traccia audio o MIDI", "Free Tempo Recording: select an audio or MIDI track").into();
            return;
        };
        let st = FreeTempo {
            track,
            metronome: self.project.metronome,
            click_rec: self.project.click.click_rec,
            count_in: self.project.count_in_on,
            cycle: self.project.loop_enabled,
            solos: self.project.tracks.iter().map(|t| (t.id, t.solo)).collect(),
            armed: self.project.tracks.iter().map(|t| (t.id, t.rec_armed)).collect(),
        };
        // Niente metronomo né conteggio, la traccia in assolo: si sente solo ciò che si suona.
        self.project.metronome = false;
        self.project.click.click_rec = false;
        self.project.count_in_on = false;
        self.project.loop_enabled = false;
        for t in &mut self.project.tracks {
            t.solo = t.id == track;
            if t.id != track {
                if let engine::Instrument::Audio(a) = &mut t.instrument {
                    a.armed = false;
                }
            }
            t.rec_armed = false;
        }
        if let Some(t) = self.project.track_mut(track) {
            match &mut t.instrument {
                engine::Instrument::Audio(a) => a.armed = true,
                _ => t.rec_armed = true,
            }
        }
        self.free_tempo = Some(st);
        self.start_recording();
        if !self.recording() {
            self.restore_free_tempo();
        }
    }

    fn restore_free_tempo(&mut self) -> Option<u64> {
        let st = self.free_tempo.take()?;
        self.project.metronome = st.metronome;
        self.project.click.click_rec = st.click_rec;
        self.project.count_in_on = st.count_in;
        self.project.loop_enabled = st.cycle;
        for (id, solo) in st.solos {
            if let Some(t) = self.project.track_mut(id) {
                t.solo = solo;
            }
        }
        for (id, armed) in st.armed {
            if let Some(t) = self.project.track_mut(id) {
                t.rec_armed = armed;
            }
        }
        Some(st.track)
    }

    /// Fine della registrazione: con il ritmo libero si ripristina il progetto e si apre la finestra.
    pub fn finish_free_tempo(&mut self, made: &[(u64, u64)]) {
        let Some(track) = self.restore_free_tempo() else { return };
        let regions: Vec<u64> = made.iter().filter(|(t, _)| *t == track).map(|(_, r)| *r).collect();
        if regions.is_empty() {
            return;
        }
        for &r in &regions {
            if let Some(c) = self.region_ref(r).and_then(|g| g.audio.clone()) {
                let _ = self.pool.request_tempo(c.file);
            }
        }
        self.free_tempo_dialog = Some(regions);
    }

    /// Finestra dopo una registrazione a tempo libero.
    pub fn free_tempo_window(&mut self, ctx: &egui::Context) {
        let Some(regions) = self.free_tempo_dialog.clone() else { return };
        let Some(rid) = regions.first().copied() else {
            self.free_tempo_dialog = None;
            return;
        };
        let file = self.region_ref(rid).and_then(|r| r.audio.as_ref().map(|c| c.file));
        // Stima: (BPM, primo battito in secondi dall'inizio della regione). None = analisi in corso.
        let est: Option<Option<(f64, f64)>> = match file {
            Some(f) => {
                let sr = self.project.audio_file(f).map(|a| a.sample_rate).unwrap_or(48000) as f64;
                self.pool.request_tempo(f).map(|o| o.map(|t| (t.bpm, t.first_beat as f64 / sr)))
            }
            None => {
                let r = self.region_ref(rid).cloned();
                Some(r.and_then(|r| {
                    let pb = self.project.bpm_at(r.start);
                    let on: Vec<f64> = r.notes.iter().map(|n| n.start as f64 * 60.0 / (pb * engine::PPQ as f64)).collect();
                    midi_tempo(&on)
                }))
            }
        };
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("free_tempo")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new(tx("Registrazione ritmo libera", "Free Tempo Recording")).strong().size(14.0));
            ui.add_space(4.0);
            match est {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tx("Analisi del ritmo della regione…", "Analyzing the region tempo…"));
                    });
                    ctx.request_repaint();
                }
                Some(Some((bpm, _))) => {
                    ui.label(engine::tf!("Tempo della regione: {:.2} BPM (progetto: {:.2} BPM)", "Region tempo: {:.2} BPM (project: {:.2} BPM)", bpm, self.project.bpm));
                }
                Some(None) => {
                    ui.label(RichText::new(tx("Nessun ritmo riconoscibile nella regione.", "No recognizable tempo in the region.")).color(theme::TEXT_DIM));
                }
            }
            ui.add_space(6.0);
            let ok = matches!(est, Some(Some(_)));
            if ui.add_enabled(ok, crate::theme::btnw(ui, tx("Applica il ritmo della regione al progetto", "Apply region tempo to project"))).clicked() {
                choice = Some(Choice::RegionToProject);
            }
            if ui.add_enabled(ok, crate::theme::btnw(ui, tx("Applica il ritmo medio della regione al progetto", "Apply average region tempo to project"))).clicked() {
                choice = Some(Choice::AverageToProject);
            }
            if ui.add_enabled(ok, crate::theme::btnw(ui, tx("Applica il ritmo del progetto alla regione", "Apply project tempo to region"))).clicked() {
                choice = Some(Choice::ProjectToRegion);
            }
            if crate::theme::btn(ui, tx("Non analizzare il ritmo della regione né modificare il ritmo del progetto", "Don't analyze region tempo or change project tempo")).clicked() {
                choice = Some(Choice::Nothing);
            }
        });
        let Some(choice) = choice else { return };
        self.free_tempo_dialog = None;
        let Some(Some((bpm, first_secs))) = est else { return };
        let is_midi = file.is_none();
        let pb = self.region_ref(rid).map(|r| self.project.bpm_at(r.start)).unwrap_or(self.project.bpm);
        if is_midi && choice != Choice::Nothing {
            // MIDI registrato a tempo libero: le posizioni si riportano sulla griglia del tempo suonato
            // (stessa durata reale se il progetto prende il tempo della regione).
            let k = bpm / pb;
            for &r in &regions {
                if let Some(g) = self.region_mut(r) {
                    for n in &mut g.notes {
                        n.start = (n.start as f64 * k).round() as u64;
                        n.length = ((n.length as f64 * k).round() as u64).max(1);
                    }
                    g.length = ((g.length as f64 * k).round() as u64).max(1);
                }
            }
        }
        match choice {
            Choice::RegionToProject | Choice::AverageToProject => {
                // Il progetto prende il tempo della regione; con "tempo della regione" il primo
                // battito della registrazione va sul tempo forte più vicino.
                let at = self.region_ref(rid).map(|r| r.start).unwrap_or(0);
                if at == 0 || self.project.tempo_changes.is_empty() {
                    self.project.bpm = bpm;
                } else {
                    self.project.tempo_changes.push(engine::TempoChange { tick: at, bpm });
                    self.project.normalize_tempo();
                }
                if choice == Choice::RegionToProject {
                    if let Some(r) = self.region_ref(rid).cloned() {
                        let beat_tick = self.project.seconds_to_tick(self.project.tick_to_seconds(r.start as f64) + first_secs);
                        let bar = self.project.bar_at(beat_tick.max(0.0) as u64);
                        let target = if beat_tick - bar.start as f64 > bar.len as f64 / 2.0 { bar.end() } else { bar.start } as f64;
                        let ns = (r.start as f64 + target - beat_tick).max(0.0) as u64;
                        if let Some(g) = self.region_mut(rid) {
                            g.start = ns;
                        }
                    }
                }
                for &r in &regions {
                    if let Some(c) = self.region_mut(r).and_then(|g| g.audio.as_mut()) {
                        c.follow_tempo = Some(bpm);
                    }
                }
                self.status = engine::tf!("Tempo del progetto: {:.2} BPM", "Project tempo: {:.2} BPM", bpm);
            }
            Choice::ProjectToRegion => {
                for &r in &regions {
                    if let Some(c) = self.region_mut(r).and_then(|g| g.audio.as_mut()) {
                        c.follow_tempo = Some(bpm);
                        c.stretch = bpm / pb;
                    }
                    let st = self.region_ref(r).map(|g| g.start).unwrap_or(0);
                    if let Some(len) = self.region_ref(r).and_then(|g| g.audio.clone()).and_then(|c| self.project.clip_len_ticks(st, &c)) {
                        if let Some(g) = self.region_mut(r) {
                            g.length = len;
                        }
                    }
                }
                self.status = tx("La regione segue il ritmo del progetto", "The region follows the project tempo").into();
            }
            Choice::Nothing => {}
        }
    }
}

/// Tempo di una registrazione MIDI dagli attacchi delle note (secondi): periodo che allinea meglio
/// gli attacchi a battiti e ottavi, tra 70 e 160 BPM. Restituisce (BPM, primo battito in secondi).
pub fn midi_tempo(onsets: &[f64]) -> Option<(f64, f64)> {
    let mut on: Vec<f64> = onsets.to_vec();
    on.sort_by(|a, b| a.total_cmp(b));
    on.dedup_by(|a, b| (*a - *b).abs() < 0.03);
    if on.len() < 4 {
        return None;
    }
    let z = |period: f64| -> (f64, f64) {
        let (mut re, mut im) = (0.0, 0.0);
        for t in &on {
            let a = std::f64::consts::TAU * t / period;
            re += a.cos();
            im += a.sin();
        }
        ((re * re + im * im).sqrt() / on.len() as f64, im.atan2(re))
    };
    let mut best = (0.0, 0.0, 0.0);
    let mut bpm = 70.0;
    while bpm <= 160.0 {
        let p = 60.0 / bpm;
        let (a, ph) = z(p);
        let (b, _) = z(p / 2.0);
        let score = a * 0.65 + b * 0.35;
        if score > best.0 {
            best = (score, bpm, ph);
        }
        bpm += 0.05;
    }
    if best.0 < 0.3 {
        return None;
    }
    let p = 60.0 / best.1;
    let first = (best.2 / std::f64::consts::TAU * p).rem_euclid(p);
    Some(((best.1 * 100.0).round() / 100.0, first))
}

#[cfg(test)]
mod tests {
    #[test]
    fn midi_tempo_from_onsets() {
        // 97 BPM, quarti e qualche ottavo, con un po' di imprecisione umana.
        let p = 60.0 / 97.0;
        let mut on = Vec::new();
        for k in 0..32 {
            on.push(0.2 + k as f64 * p + if k % 3 == 0 { 0.008 } else { -0.005 });
            if k % 4 == 1 {
                on.push(0.2 + k as f64 * p + p / 2.0);
            }
        }
        let (bpm, first) = super::midi_tempo(&on).unwrap();
        assert!((bpm - 97.0).abs() < 0.6, "{bpm}");
        assert!((first - 0.2).abs() < 0.03, "{first}");
    }
}
