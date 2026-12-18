//! Acquisizione flashback (Flashback Capture, Maiusc+R), Spot Erase e note suonate a trasporto
//! fermo, come in Logic Pro:
//! - MIDI in riproduzione: una regione con tutto ciò che si è suonato (in ciclo una take per passaggio);
//! - MIDI da fermo: le note suonate dall'ultima riproduzione, con i tempi del progetto, alla posizione
//!   del cursore (dopo una pausa di 20 s le note precedenti si perdono; quelle prima di una pausa di
//!   1,5 battute restano nascoste prima dell'inizio della regione);
//! - audio in riproduzione: l'ingresso della traccia audio con il fuoco (almeno 4 s di riproduzione,
//!   al massimo un minuto), dal punto in cui arriva il segnale.

use crate::app::SonoraApp;
use crate::recorder::Recorder;
use engine::lang::tx;
use engine::recapply::{AudioPass, AudioRec, apply_audio};
use engine::{AudioClip, AudioData, AudioFileRef, Instrument, MidiMsg, Note, PPQ, RecordedEvent, Region};
use std::time::{Duration, Instant};

/// Pausa oltre la quale le note suonate da fermo vengono dimenticate.
const STOP_FORGET: Duration = Duration::from_secs(20);
/// Soglia di segnale per l'audio (circa -50 dB).
const SIGNAL: f32 = 0.003;

impl SonoraApp {
    /// C'è qualcosa da acquisire? (il pulsante Acquisizione flashback si accende).
    pub fn flashback_available(&self) -> bool {
        let Some(t) = self.selected_track.and_then(|t| self.project.track(t)) else { return false };
        if t.is_audio() {
            return self.flash_audio_run().is_some();
        }
        let has_on = |e: &RecordedEvent| e.track == t.id && matches!(e.msg, MidiMsg::NoteOn { velocity, .. } if velocity > 0);
        self.capture_buf.iter().any(has_on) || (self.topts.flash_stop_mode && self.flash_stop.iter().any(|(_, e)| has_on(e)))
    }

    /// Evento suonato a trasporto fermo.
    pub fn flash_stop_event(&mut self, ev: &RecordedEvent) {
        let now = Instant::now();
        if self.flash_stop.last().is_some_and(|(t, _)| now.duration_since(*t) > STOP_FORGET) {
            self.flash_stop.clear();
        }
        if self.flash_stop.len() < 100_000 {
            self.flash_stop.push((now, ev.clone()));
        }
    }

    /// Acquisizione flashback sulla traccia con il fuoco.
    pub fn flashback_capture(&mut self) {
        let Some(track) = self.selected_track.filter(|t| self.project.track(*t).is_some_and(|x| !x.protect)) else {
            self.status = tx("Seleziona una traccia", "Select a track").into();
            return;
        };
        if self.project.track(track).is_some_and(|t| t.is_audio()) {
            return self.flashback_audio(track);
        }
        let events: Vec<RecordedEvent> = self.capture_buf.iter().filter(|e| e.track == track).cloned().collect();
        let has_notes = |v: &[RecordedEvent]| v.iter().any(|e| matches!(e.msg, MidiMsg::NoteOn { velocity, .. } if velocity > 0));
        if has_notes(&events) {
            let first = events.first().map(|e| e.tick).unwrap_or(0.0);
            let last = events.iter().map(|e| e.tick).fold(first, f64::max);
            let prefs = self.rec_prefs.clone();
            let from = if self.project.loop_enabled { self.project.loop_start as f64 } else { first };
            let mut rec = Recorder::start(&mut self.project, track, from, &prefs);
            for e in events {
                rec.follow(&mut self.project, e.tick);
                rec.handle(&mut self.project, e);
            }
            let n = rec.count();
            let end = if self.playing() { self.position().max(last) } else { last + PPQ as f64 / 4.0 };
            let sel = self.selected_region_ids();
            let made = rec.stop(&mut self.project, end, &prefs, &sel);
            self.capture_buf.clear();
            if let Some(&r) = made.last() {
                self.select_region(track, r);
            }
            self.status = engine::tf!("Acquisizione flashback: {n} note", "Flashback Capture: {n} notes");
            return;
        }
        if self.topts.flash_stop_mode || !self.flash_stop.is_empty() {
            let evs: Vec<(Instant, RecordedEvent)> = std::mem::take(&mut self.flash_stop).into_iter().filter(|(_, e)| e.track == track || e.track == 0).collect();
            if evs.iter().any(|(_, e)| matches!(e.msg, MidiMsg::NoteOn { velocity, .. } if velocity > 0)) {
                return self.flashback_stopped(track, evs);
            }
        }
        self.status = tx("Niente da acquisire: suona qualcosa, poi usa Acquisizione flashback (Maiusc+R)", "Nothing to capture: play something, then use Flashback Capture (Shift+R)").into();
    }

    /// Note suonate da fermo: regione alla posizione del cursore.
    fn flashback_stopped(&mut self, track: u64, evs: Vec<(Instant, RecordedEvent)>) {
        let pos = self.position().max(0.0) as u64;
        let t0 = evs[0].0;
        let bpm = self.project.bpm_at(pos);
        let ticks_per_sec = bpm * PPQ as f64 / 60.0;
        // Pausa di 1,5 battute: le note prima restano fuori dalla parte visibile.
        let bar_secs = self.project.bar_at(pos).len as f64 / ticks_per_sec;
        let secs: Vec<f64> = evs.iter().map(|(t, _)| t.duration_since(t0).as_secs_f64()).collect();
        let mut anchor = 0.0;
        let mut prev_on: Option<f64> = None;
        for (k, (_, e)) in evs.iter().enumerate() {
            if matches!(e.msg, MidiMsg::NoteOn { velocity, .. } if velocity > 0) {
                if prev_on.is_some_and(|p| secs[k] - p >= bar_secs * 1.5) {
                    anchor = secs[k];
                }
                prev_on = Some(secs[k]);
            }
        }
        let with_tempo = self.topts.flash_stop_mode;
        let mut on: [Option<(f64, u8)>; 128] = [None; 128];
        let mut notes: Vec<(f64, Note)> = Vec::new();
        for (k, (_, e)) in evs.iter().enumerate() {
            let t = (secs[k] - anchor) * ticks_per_sec;
            match e.msg {
                MidiMsg::NoteOn { pitch, velocity } if velocity > 0 => on[pitch as usize] = Some((t, velocity)),
                MidiMsg::NoteOn { pitch, .. } | MidiMsg::NoteOff { pitch, .. } => {
                    if let Some((s, v)) = on[pitch as usize].take() {
                        let len = if with_tempo { (t - s).max(PPQ as f64 / 32.0) } else { 1.0 };
                        notes.push((s, Note { pitch, start: 0, length: len.round() as u64, velocity: v, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }));
                    }
                }
                _ => {}
            }
        }
        let end_t = secs.last().copied().unwrap_or(0.0) - anchor;
        for (p, o) in on.iter().enumerate() {
            if let Some((s, v)) = o {
                let len = if with_tempo { (end_t * ticks_per_sec - s).max(PPQ as f64 / 8.0) } else { 1.0 };
                notes.push((*s, Note { pitch: p as u8, start: 0, length: len.round() as u64, velocity: *v, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }));
            }
        }
        let mut visible = Vec::new();
        let mut hidden = Vec::new();
        for (s, n) in notes {
            if !with_tempo {
                visible.push(Note { start: 0, ..n });
            } else if s >= -0.5 {
                visible.push(Note { start: s.max(0.0).round() as u64, ..n });
            } else {
                hidden.push(Note { start: (-s).round() as u64, ..n });
            }
        }
        visible.sort_by_key(|n| (n.start, n.pitch));
        let end = visible.iter().map(|n| n.start + n.length).max().unwrap_or(PPQ);
        let b = self.project.bar_at(pos);
        let len = (self.project.bar_at(pos + end.max(1) - 1).end() - b.start).max(b.len);
        let id = self.project.alloc_id();
        let name = self.project.track(track).map(|t| t.name.clone()).unwrap_or_default();
        let mut r = Region::new(id, name, pos, len.max(1), visible);
        r.pre_notes = hidden;
        if let Some(t) = self.project.track_mut(track) {
            t.regions.push(r);
        }
        self.select_region(track, id);
        self.status = tx("Acquisizione flashback: note suonate da fermo", "Flashback Capture: notes played while stopped").into();
    }

    /// Tratto di riproduzione da acquisire per l'audio: (inizio, fine) in fotogrammi assoluti.
    fn flash_audio_run(&self) -> Option<(usize, usize)> {
        let sr = self.input_history.sample_rate().max(1) as usize;
        self.input_history.runs.iter().rev().find(|r| r.1 - r.0 >= 4 * sr && !self.flash_done.contains(&r.0)).copied()
    }

    /// Audio dell'ultima riproduzione sulla traccia audio con il fuoco.
    fn flashback_audio(&mut self, track: u64) {
        let Some((a, b)) = self.flash_audio_run() else {
            self.status = tx("Niente da acquisire: la riproduzione deve durare almeno 4 secondi", "Nothing to capture: playback must last at least 4 seconds").into();
            return;
        };
        let Some(Instrument::Audio(ap)) = self.project.track(track).map(|t| t.instrument.clone()) else { return };
        let data = self.input_history.slice(ap.input as usize, ap.stereo, a, b);
        if data.is_empty() {
            return;
        }
        // Solo dove arriva il segnale.
        let loud = |i: usize| data.iter().any(|c| c.get(i).is_some_and(|v| v.abs() > SIGNAL));
        let n = data[0].len();
        let Some(first) = (0..n).find(|&i| loud(i)) else {
            self.status = tx("Acquisizione flashback: nessun segnale in ingresso", "Flashback Capture: no input signal").into();
            return;
        };
        let last = (0..n).rev().find(|&i| loud(i)).unwrap_or(n - 1);
        let sr = self.input_history.sample_rate();
        let pad = (sr / 20) as usize;
        let (s, e) = (first.saturating_sub(pad), (last + pad).min(n));
        let chans: Vec<Vec<f32>> = data.iter().map(|c| c[s..e].to_vec()).collect();
        let audio = AudioData { sample_rate: sr, channels: chans };
        let prefs = self.rec_prefs.clone();
        let dir = self.project.settings.recording.path.clone().map(std::path::PathBuf::from).unwrap_or_else(|| crate::audiopool::record_dir(self.path.as_deref()));
        let _ = std::fs::create_dir_all(&dir);
        let tname = self.project.track(track).map(|t| t.name.clone()).unwrap_or_else(|| "Audio".into());
        let safe: String = tname.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
        let mut k = 1;
        let (path, stem) = loop {
            let stem = format!("{safe}#{k:02}");
            let p = dir.join(format!("{stem}.{}", prefs.file_type.ext()));
            if !p.exists() {
                break (p, stem);
            }
            k += 1;
        };
        let latency = (self.audio.latency_frames as i64 + self.audio_prefs.rec_delay as i64).max(0) as usize;
        let start_frame = a + s;
        let Some(tick0) = self.input_history.tick_of(start_frame.saturating_sub(latency), &self.project) else { return };
        if let Err(e) = engine::audiofile::write_audio(&path, &audio, prefs.file_type, prefs.bit_depth.bits(), 0) {
            self.status = engine::tf!("Acquisizione flashback non salvata: {e}", "Flashback Capture not saved: {e}");
            return;
        }
        let total = audio.frames() as u64;
        let fid = self.project.alloc_id();
        self.project.audio_files.push(AudioFileRef { id: fid, path: path.to_string_lossy().into_owned(), name: stem.clone(), sample_rate: sr, channels: audio.channels.len() as u16, frames: total });
        self.pool.insert(fid, audio);
        // In ciclo il tempo torna indietro a ogni passaggio: ogni passaggio diventa una take.
        let mut passes = Vec::new();
        let mut seg_start = 0u64;
        let mut seg_tick = tick0;
        let step = (sr / 100).max(1) as u64;
        let mut prev = tick0;
        let mut f = step;
        while f < total {
            let t = self.input_history.tick_of(start_frame + f as usize, &self.project).unwrap_or(prev);
            if t + 1.0 < prev {
                passes.push((seg_tick, seg_start, f - seg_start));
                seg_start = f;
                seg_tick = t;
            }
            prev = t;
            f += step;
        }
        passes.push((seg_tick, seg_start, total - seg_start));
        let audio_passes: Vec<AudioPass> = passes
            .into_iter()
            .filter(|p| p.2 > 0)
            .map(|(tick, off, frames)| {
                let st = tick.max(0.0).round() as u64;
                AudioPass { start: st, length: self.project.audio_len_ticks(st, frames, sr), clip: AudioClip { file: fid, offset: off, frames, ..Default::default() } }
            })
            .collect();
        let cycle = (self.project.loop_enabled && self.project.loop_end > self.project.loop_start).then_some((self.project.loop_start, self.project.loop_end));
        let colorize = self.project.settings.recording.colorize_takes;
        let made = apply_audio(&mut self.project, AudioRec { track, name: stem, passes: audio_passes, cycle, prefs: &prefs, replace: false, colorize });
        self.flash_done.push(a);
        if let Some(&r) = made.last() {
            self.select_region(track, r);
        }
        self.status = tx("Acquisizione flashback: audio aggiunto", "Flashback Capture: audio added").into();
    }

    /// Spot Erase: tenendo premuta una nota, le sue occorrenze sulla traccia vengono cancellate
    /// al passaggio del cursore.
    pub fn spot_erase_event(&mut self, ev: &RecordedEvent) {
        match ev.msg {
            MidiMsg::NoteOn { pitch, velocity } if velocity > 0 => {
                if !self.spot_held.contains(&pitch) {
                    self.spot_held.push(pitch);
                }
            }
            MidiMsg::NoteOn { pitch, .. } | MidiMsg::NoteOff { pitch, .. } => self.spot_held.retain(|p| *p != pitch),
            _ => {}
        }
    }

    /// Cancella le note tenute (Spot Erase) che il cursore sta attraversando.
    pub fn spot_erase_tick(&mut self) {
        if !self.spot_erase || self.spot_held.is_empty() || !self.playing() {
            self.spot_last = None;
            return;
        }
        let Some(track) = self.selected_track else { return };
        let now = self.position();
        let from = self.spot_last.unwrap_or(now);
        self.spot_last = Some(now);
        let (a, b) = if from <= now { (from, now) } else { (0.0, now) };
        let held = self.spot_held.clone();
        let mut erased = 0;
        if let Some(t) = self.project.track_mut(track) {
            for r in t.regions.iter_mut().filter(|r| r.audio.is_none()) {
                let s = r.start as f64;
                let before = r.notes.len();
                r.notes.retain(|n| !(held.contains(&n.pitch) && s + (n.start as f64) + (n.length as f64) > a && s + (n.start as f64) <= b + 1.0));
                erased += before - r.notes.len();
                if before != r.notes.len() {
                    r.store_active_take();
                }
            }
        }
        if erased > 0 {
            self.status = engine::tf!("Spot Erase: {erased} note cancellate", "Spot Erase: {erased} notes erased");
        }
    }
}
