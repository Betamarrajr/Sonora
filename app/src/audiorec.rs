//! Registrazione audio: raccoglie l'ingresso catturato dal motore e, allo stop, scrive un file
//! per traccia (formato e profondità di Impostazioni > Registrazione) e applica le regole di
//! Logic per le registrazioni sovrapposte (cartelle take, nuove tracce, alternative, Sostituisci).

use crate::audiopool::AudioPool;
use engine::recapply::{AudioPass, AudioRec, apply_audio};
use engine::{AudioClip, AudioData, AudioFileRef, CaptureChunk, Instrument, Project, RecordingPrefs};
use std::collections::VecDeque;
use std::path::Path;

/// Secondi conservati dell'ingresso in sola riproduzione (Acquisizione flashback, punch rapido).
pub const HISTORY_SECS: usize = 60;

struct Target {
    track: u64,
    input: usize,
    stereo: bool,
    data: Vec<Vec<f32>>,
}

pub struct AudioRecorder {
    targets: Vec<Target>,
    /// Inizio di ogni passaggio: (tick, fotogramma).
    passes: Vec<(f64, usize)>,
    last_tick: f64,
    frames: usize,
    /// Fotogrammi iniziali registrati prima del punto di registrazione (punch rapido).
    handle: usize,
    sample_rate: u32,
    cycle: Option<(f64, f64)>,
    punch: Option<(u64, u64)>,
    /// Posizione da cui si registra (fine del conteggio o punto di punch).
    pub start_tick: f64,
}

/// Tracce audio abilitate alla registrazione (le tracce protette non registrano).
pub fn armed_tracks(project: &Project) -> Vec<u64> {
    project.tracks.iter().filter(|t| !t.protect && matches!(&t.instrument, Instrument::Audio(p) if p.armed)).map(|t| t.id).collect()
}

/// Ultimi secondi di ingresso ascoltati durante la riproduzione, per canale d'ingresso.
#[derive(Default)]
pub struct InputHistory {
    sample_rate: u32,
    /// Canali (0..n) conservati.
    channels: Vec<Vec<f32>>,
    /// Tick all'inizio di ogni blocco: (indice del fotogramma, tick).
    ticks: VecDeque<(usize, f64)>,
    /// Fotogrammi già scartati dall'inizio (indice assoluto del primo conservato).
    dropped: usize,
    /// Riproduzioni distinte: (primo fotogramma assoluto, ultimo).
    pub runs: Vec<(usize, usize)>,
    playing: bool,
    /// Ingresso a trasporto fermo (per l'Accordatore).
    idle: Vec<Vec<f32>>,
}

impl InputHistory {
    pub fn new(sample_rate: u32) -> Self {
        InputHistory { sample_rate, ..Default::default() }
    }

    fn total(&self) -> usize {
        self.dropped + self.channels.first().map(|c| c.len()).unwrap_or(0)
    }

    /// Fine di una riproduzione: la prossima ne inizia una nuova.
    pub fn stopped(&mut self) {
        self.playing = false;
    }

    pub fn push(&mut self, c: &CaptureChunk) {
        let ch = c.channels as usize;
        let n = c.frames as usize;
        if ch == 0 || n == 0 {
            return;
        }
        if self.channels.len() != ch {
            self.channels = vec![Vec::new(); ch];
            self.ticks.clear();
            self.runs.clear();
            self.dropped = 0;
        }
        let at = self.total();
        // Nuova riproduzione o il ciclo torna indietro: si apre un nuovo tratto solo alla ripartenza.
        if !self.playing {
            self.runs.push((at, at));
            self.playing = true;
        }
        self.ticks.push_back((at, c.tick));
        for f in 0..n {
            for (k, v) in self.channels.iter_mut().enumerate() {
                v.push(c.data[f * ch + k]);
            }
        }
        if let Some(r) = self.runs.last_mut() {
            r.1 = at + n;
        }
        // Al massimo HISTORY_SECS secondi.
        let max = HISTORY_SECS * self.sample_rate.max(1) as usize;
        let len = self.channels[0].len();
        if len > max + self.sample_rate as usize {
            let cut = len - max;
            for v in &mut self.channels {
                v.drain(..cut);
            }
            self.dropped += cut;
            while self.ticks.front().is_some_and(|t| t.0 < self.dropped) {
                self.ticks.pop_front();
            }
            self.runs.retain(|r| r.1 > self.dropped);
            for r in &mut self.runs {
                r.0 = r.0.max(self.dropped);
            }
        }
    }

    /// Tick del fotogramma assoluto `f` (dal blocco che lo contiene).
    pub fn tick_of(&self, f: usize, project: &Project) -> Option<f64> {
        let k = self.ticks.iter().rposition(|t| t.0 <= f)?;
        let (f0, t0) = self.ticks[k];
        let secs = project.tick_to_seconds(t0) + (f - f0) as f64 / self.sample_rate.max(1) as f64;
        Some(project.seconds_to_tick(secs))
    }

    /// Campioni dei canali [a, a+1] (o solo a) tra i fotogrammi assoluti [from, to).
    pub fn slice(&self, input: usize, stereo: bool, from: usize, to: usize) -> Vec<Vec<f32>> {
        let n = self.channels.len();
        if n == 0 || to <= from {
            return Vec::new();
        }
        let (a, b) = (from.max(self.dropped) - self.dropped, to.max(self.dropped) - self.dropped);
        let i0 = input.min(n - 1);
        let i1 = if stereo { (input + 1).min(n - 1) } else { i0 };
        let take = |i: usize| self.channels[i][a.min(self.channels[i].len())..b.min(self.channels[i].len())].to_vec();
        if stereo { vec![take(i0), take(i1)] } else { vec![take(i0)] }
    }

    /// Ingresso a trasporto fermo (Accordatore): sostituisce gli ultimi campioni della coda idle.
    pub fn push_idle(&mut self, c: &CaptureChunk) {
        let ch = c.channels as usize;
        let n = c.frames as usize;
        if ch == 0 || n == 0 {
            return;
        }
        if self.idle.len() != ch {
            self.idle = vec![Vec::new(); ch];
        }
        for f in 0..n {
            for (k, v) in self.idle.iter_mut().enumerate() {
                v.push(c.data[f * ch + k]);
            }
        }
        for v in &mut self.idle {
            let extra = v.len().saturating_sub(8192);
            v.drain(..extra);
        }
    }

    /// Ultimi `n` campioni del canale `input` (fermo: coda idle; in riproduzione: lo storico).
    pub fn recent(&self, input: usize, n: usize, playing: bool) -> Vec<f32> {
        if !playing {
            let Some(v) = self.idle.get(input.min(self.idle.len().saturating_sub(1))) else { return Vec::new() };
            return v[v.len().saturating_sub(n)..].to_vec();
        }
        let end = self.end();
        self.slice(input, false, end.saturating_sub(n), end).into_iter().next().unwrap_or_default()
    }

    /// Ultimo fotogramma conservato.
    pub fn end(&self) -> usize {
        self.total()
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
}

impl AudioRecorder {
    /// `handles`: storico dell'ingresso da anteporre (punch rapido durante la riproduzione).
    pub fn new(project: &Project, sample_rate: u32, start_tick: f64, history: Option<&InputHistory>) -> Option<AudioRecorder> {
        let mut targets: Vec<Target> = project
            .tracks
            .iter()
            .filter(|t| !t.protect)
            .filter_map(|t| match &t.instrument {
                Instrument::Audio(p) if p.armed => Some(Target { track: t.id, input: p.input as usize, stereo: p.stereo, data: vec![Vec::new(); if p.stereo { 2 } else { 1 }] }),
                _ => None,
            })
            .collect();
        if targets.is_empty() {
            return None;
        }
        // Punch rapido: l'audio della riproduzione in corso è già stato ascoltato; diventa la
        // "maniglia" prima del punto di registrazione (la regione si può allungare a sinistra).
        let mut handle = 0;
        if let Some(h) = history.filter(|h| h.playing) {
            if let Some(&(run_start, run_end)) = h.runs.last() {
                for t in &mut targets {
                    t.data = h.slice(t.input, t.stereo, run_start, run_end);
                    if t.data.is_empty() {
                        t.data = vec![Vec::new(); if t.stereo { 2 } else { 1 }];
                    }
                }
                handle = targets.iter().map(|t| t.data[0].len()).min().unwrap_or(0);
                for t in &mut targets {
                    for c in &mut t.data {
                        c.truncate(handle);
                    }
                }
            }
        }
        let cycle = (project.loop_enabled && project.loop_end > project.loop_start).then(|| (project.loop_start as f64, project.loop_end as f64));
        let punch = (project.punch_enabled && project.punch_end > project.punch_start).then_some((project.punch_start, project.punch_end));
        Some(AudioRecorder { targets, passes: Vec::new(), last_tick: f64::NEG_INFINITY, frames: handle, handle, sample_rate, cycle, punch, start_tick })
    }

    pub fn tracks(&self) -> Vec<u64> {
        self.targets.iter().map(|t| t.track).collect()
    }

    pub fn seconds(&self) -> f64 {
        (self.frames - self.handle) as f64 / self.sample_rate.max(1) as f64
    }

    pub fn push(&mut self, c: &CaptureChunk) {
        let ch = c.channels as usize;
        let n = c.frames as usize;
        if ch == 0 || n == 0 {
            return;
        }
        // Durante il conteggio non si registra: si comincia dal punto di registrazione.
        if self.passes.is_empty() && c.tick + 0.5 < self.start_tick {
            // Il blocco può contenere il punto di partenza: si salta la parte prima.
            return;
        }
        // Nuovo passaggio all'inizio o quando il ciclo torna indietro.
        if self.passes.is_empty() || c.tick + 1.0 < self.last_tick {
            self.passes.push((c.tick, self.frames));
        }
        self.last_tick = c.tick;
        for t in &mut self.targets {
            let a = t.input.min(ch - 1);
            let b = if t.stereo { (t.input + 1).min(ch - 1) } else { a };
            for f in 0..n {
                t.data[0].push(c.data[f * ch + a]);
                if t.stereo {
                    t.data[1].push(c.data[f * ch + b]);
                }
            }
        }
        self.frames += n;
    }

    /// Scrive i file e applica le regole delle registrazioni sovrapposte.
    /// `latency`: campioni di ritardo dell'ingresso rispetto a ciò che si sentiva.
    #[allow(clippy::too_many_arguments)]
    pub fn finish(self, project: &mut Project, pool: &mut AudioPool, dir: &Path, latency: usize, prefs: &RecordingPrefs) -> Result<Vec<(u64, u64)>, String> {
        if self.frames <= self.handle || self.passes.is_empty() {
            return Ok(Vec::new());
        }
        let sr = self.sample_rate as f64;
        // Passaggi: (tick iniziale, primo fotogramma, fotogrammi).
        let mut passes: Vec<(f64, usize, usize)> = Vec::new();
        for (i, &(tick, f0)) in self.passes.iter().enumerate() {
            let f1 = self.passes.get(i + 1).map(|p| p.1).unwrap_or(self.frames);
            if f1 > f0 {
                passes.push((tick, f0, f1 - f0));
            }
        }
        // Punch automatico: si tiene solo l'audio dentro la zona.
        if let Some((pi, po)) = self.punch {
            let (a, b) = (project.tick_to_seconds(pi as f64), project.tick_to_seconds(po as f64));
            passes = passes
                .into_iter()
                .filter_map(|(tick, f0, n)| {
                    let s0 = project.tick_to_seconds(tick);
                    let s1 = s0 + n as f64 / sr;
                    let (x0, x1) = (s0.max(a), s1.min(b));
                    if x1 <= x0 {
                        return None;
                    }
                    let skip = ((x0 - s0) * sr).round() as usize;
                    let len = (((x1 - x0) * sr).round() as usize).min(n - skip.min(n));
                    Some((project.seconds_to_tick(x0), f0 + skip, len))
                })
                .collect();
        }
        // Passaggi troppo brevi (meno di 20 ms) vengono ignorati.
        passes.retain(|p| p.2 as f64 / sr > 0.02);
        if passes.is_empty() {
            return Ok(Vec::new());
        }
        let rs = &project.settings.recording;
        let dir = rs.path.as_ref().map(std::path::PathBuf::from).unwrap_or_else(|| dir.to_path_buf());
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let replace = project.replace;
        let colorize = rs.colorize_takes;
        let cycle = self.cycle.map(|(a, b)| (a.round() as u64, b.round() as u64));
        let mut created = Vec::new();
        for t in self.targets {
            let track_name = project.track(t.track).map(|x| x.name.clone()).unwrap_or_else(|| "Audio".into());
            let data = AudioData { sample_rate: self.sample_rate, channels: t.data };
            let total = data.frames() as u64;
            // Nome come in Logic: "Traccia#01".
            let safe: String = track_name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
            let mut k = 1;
            let (path, stem) = loop {
                let stem = format!("{safe}#{k:02}");
                let p = dir.join(format!("{stem}.{}", prefs.file_type.ext()));
                if !p.exists() {
                    break (p, stem);
                }
                k += 1;
            };
            // Riferimento temporale BWF: inizio del primo passaggio, in campioni.
            let time_ref = (project.tick_to_seconds(passes[0].0) * sr).max(0.0) as u64;
            engine::audiofile::write_audio(&path, &data, prefs.file_type, prefs.bit_depth.bits(), time_ref)?;
            let fid = project.alloc_id();
            project.audio_files.push(AudioFileRef { id: fid, path: path.to_string_lossy().into_owned(), name: stem.clone(), sample_rate: self.sample_rate, channels: data.channels.len() as u16, frames: total });
            pool.insert(fid, data);
            let audio_passes: Vec<AudioPass> = passes
                .iter()
                .map(|&(tick, f0, n)| {
                    // Compensazione della latenza: il suono di questo istante è arrivato `latency` dopo.
                    let off = ((f0 + latency) as u64).min(total.saturating_sub(1));
                    let frames = (n as u64).min(total - off);
                    let start = tick.round().max(0.0) as u64;
                    AudioPass { start, length: project.audio_len_ticks(start, frames, self.sample_rate), clip: AudioClip { file: fid, offset: off, frames, ..Default::default() } }
                })
                .collect();
            let ids = apply_audio(project, AudioRec { track: t.track, name: stem, passes: audio_passes, cycle, prefs, replace, colorize });
            created.extend(ids.into_iter().map(|r| (t.track, r)));
        }
        Ok(created)
    }
}

/// Testo per lo stato dopo una registrazione audio.
pub fn summary(n: usize, secs: f64) -> String {
    if n == 1 { engine::tf!("Registrati {:.1} s di audio", "Recorded {:.1} s of audio", secs) } else { engine::tf!("Registrati {:.1} s di audio su {} tracce", "Recorded {:.1} s of audio on {} tracks", secs, n) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{BLOCK, InstrumentKind, MAX_INPUTS, PPQ};

    fn chunk(tick: f64, v: f32) -> CaptureChunk {
        let mut c = CaptureChunk { tick, frames: BLOCK as u16, channels: 2, data: [0.0; BLOCK * MAX_INPUTS] };
        for f in 0..BLOCK {
            c.data[f * 2] = v;
            c.data[f * 2 + 1] = -v;
        }
        c
    }

    fn armed_project() -> (Project, u64) {
        let mut p = Project::default();
        p.bpm = 120.0;
        let t = p.add_track(InstrumentKind::Audio);
        if let Instrument::Audio(a) = &mut p.track_mut(t).unwrap().instrument {
            a.armed = true;
            a.input = 1;
        }
        (p, t)
    }

    #[test]
    fn records_region_at_start_tick() {
        let (mut p, t) = armed_project();
        let mut r = AudioRecorder::new(&p, 48000, 3840.0, None).unwrap();
        let tps = PPQ as f64 * 2.0 / 48000.0;
        // Blocchi del conteggio (prima del punto di registrazione) vengono ignorati.
        r.push(&chunk(1000.0, 0.9));
        for i in 0..188 {
            r.push(&chunk(3840.0 + i as f64 * BLOCK as f64 * tps, 0.3));
        }
        let dir = std::env::temp_dir().join("sonora_rec_test");
        let mut pool = AudioPool::default();
        let made = r.finish(&mut p, &mut pool, &dir, 0, &RecordingPrefs::default()).unwrap();
        assert_eq!(made.len(), 1);
        let reg = &p.track(t).unwrap().regions[0];
        assert_eq!(reg.start, 3840);
        let c = reg.audio.as_ref().unwrap();
        assert_eq!(c.frames, 188 * BLOCK as u64);
        let f = p.audio_file(c.file).unwrap();
        assert!(f.path.ends_with(".wav"));
        let back = engine::audiofile::decode_file(Path::new(&f.path)).unwrap();
        assert!((back.channels[0][10] + 0.3).abs() < 1e-4, "ingresso 2 = canale destro");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cycle_passes_become_takes() {
        let (mut p, t) = armed_project();
        p.loop_enabled = true;
        p.loop_start = 0;
        p.loop_end = PPQ * 4; // 2 s
        let mut r = AudioRecorder::new(&p, 48000, 0.0, None).unwrap();
        let tps = PPQ as f64 * 2.0 / 48000.0;
        let per_pass = 750;
        for pass in 0..2 {
            for i in 0..per_pass {
                r.push(&chunk(i as f64 * BLOCK as f64 * tps, 0.1 * (pass + 1) as f32));
            }
        }
        for i in 0..100 {
            r.push(&chunk(i as f64 * BLOCK as f64 * tps, 0.3));
        }
        let dir = std::env::temp_dir().join("sonora_rec_test2");
        let mut pool = AudioPool::default();
        r.finish(&mut p, &mut pool, &dir, 0, &RecordingPrefs::default()).unwrap();
        let reg = &p.track(t).unwrap().regions[0];
        assert_eq!(reg.takes.len(), 3);
        assert_eq!(reg.start, 0);
        assert_eq!(reg.length, PPQ * 4);
        assert_eq!(reg.active_take, 2);
        let offs: Vec<u64> = reg.takes.iter().map(|t| t.parts[0].audio.as_ref().unwrap().offset).collect();
        assert_eq!(offs, vec![0, 750 * BLOCK as u64, 1500 * BLOCK as u64]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn punch_trims_audio_and_formats() {
        let (mut p, t) = armed_project();
        p.punch_enabled = true;
        p.punch_start = PPQ; // 0,5 s
        p.punch_end = PPQ * 2; // 1 s
        let mut r = AudioRecorder::new(&p, 48000, 0.0, None).unwrap();
        let tps = PPQ as f64 * 2.0 / 48000.0;
        for i in 0..750 {
            r.push(&chunk(i as f64 * BLOCK as f64 * tps, 0.2));
        }
        let dir = std::env::temp_dir().join("sonora_rec_test3");
        let mut pool = AudioPool::default();
        let prefs = RecordingPrefs { file_type: engine::RecFileType::Aiff, bit_depth: engine::RecBitDepth::B16, ..Default::default() };
        r.finish(&mut p, &mut pool, &dir, 0, &prefs).unwrap();
        let reg = &p.track(t).unwrap().regions[0];
        assert_eq!(reg.start, PPQ);
        let c = reg.audio.as_ref().unwrap();
        assert_eq!(c.offset, 24000);
        assert_eq!(c.frames, 24000);
        assert!(p.audio_file(c.file).unwrap().path.ends_with(".aif"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn quick_punch_keeps_handle() {
        let (mut p, t) = armed_project();
        let mut h = InputHistory::new(48000);
        let tps = PPQ as f64 * 2.0 / 48000.0;
        for i in 0..100 {
            h.push(&chunk(i as f64 * BLOCK as f64 * tps, 0.1));
        }
        let start = 100.0 * BLOCK as f64 * tps;
        let mut r = AudioRecorder::new(&p, 48000, start, Some(&h)).unwrap();
        for i in 100..200 {
            r.push(&chunk(i as f64 * BLOCK as f64 * tps, 0.4));
        }
        let dir = std::env::temp_dir().join("sonora_rec_test4");
        let mut pool = AudioPool::default();
        r.finish(&mut p, &mut pool, &dir, 0, &RecordingPrefs::default()).unwrap();
        let reg = &p.track(t).unwrap().regions[0];
        let c = reg.audio.as_ref().unwrap();
        assert_eq!(c.offset, 100 * BLOCK as u64, "la regione parte dal punto di punch");
        assert_eq!(p.audio_file(c.file).unwrap().frames, 200 * BLOCK as u64, "il file contiene anche la maniglia");
        let _ = std::fs::remove_dir_all(dir);
    }
}
