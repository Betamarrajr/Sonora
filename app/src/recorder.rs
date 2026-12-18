//! Registrazione MIDI di una traccia: trasforma gli eventi catturati dal motore in note e, allo
//! stop, applica le regole di Logic per le registrazioni sovrapposte e il modo Sostituisci.
//!
//! Il pedale sustain (CC64) viene "incorporato" nelle durate: una nota rilasciata
//! con il pedale premuto termina quando il pedale viene alzato.

use engine::lang::tx;
use engine::recapply::{MidiRec, apply_midi};
use engine::{MidiCycleOn, MidiMsg, Note, PPQ, Project, RecordedEvent, RecordingPrefs, Region};

pub struct Recorder {
    pub track: u64,
    /// Regione mostrata durante la registrazione (sostituita dal risultato allo stop).
    pub region: u64,
    /// Si registra da questo tick (dopo il conteggio o al punto di punch).
    rec_start: f64,
    /// Note in corso: (inizio in tick, velocity, articolazione), indicizzate per altezza.
    active: [Option<(f64, u8, u8)>; 128],
    sustained: [bool; 128],
    sustain: bool,
    pub notes_recorded: usize,
    punch: Option<(f64, f64)>,
    cycle: Option<(f64, f64)>,
    /// Note (tick assoluti) di ogni passaggio del ciclo (uno solo senza ciclo).
    passes: Vec<Vec<Note>>,
    last_tick: f64,
    /// Inizio e fine della regione (battute intere).
    span: (u64, u64),
    /// Anteprima: tutti i passaggi uniti (Unisci) o solo l'ultimo.
    show_all: bool,
}

impl Recorder {
    /// Crea la regione di anteprima a partire dalla battuta che contiene `start`.
    pub fn start(project: &mut Project, track: u64, start: f64, prefs: &RecordingPrefs) -> Recorder {
        let span = |p: &Project, a: u64, b: u64| -> (u64, u64) {
            let s = p.snap_bar_floor(a);
            let e = p.bar_at(b.saturating_sub(1).max(s)).end();
            (s, e)
        };
        let punch = (project.punch_enabled && project.punch_end > project.punch_start).then(|| (project.punch_start as f64, project.punch_end as f64));
        let cycle = (project.loop_enabled && project.loop_end > project.loop_start).then(|| (project.loop_start as f64, project.loop_end as f64));
        let sp = if let Some((a, b)) = punch {
            span(project, a as u64, b as u64)
        } else if let Some((a, b)) = cycle {
            span(project, a as u64, b as u64)
        } else {
            let b = project.bar_at(start.max(0.0) as u64);
            (b.start, b.end())
        };
        let id = project.alloc_id();
        let mut reg = Region::new(id, tx("Registrazione", "Recording"), sp.0, sp.1 - sp.0, Vec::new());
        // Valori di default per la regione della traccia (Inspector, Logic 13).
        if let Some(d) = project.region_defaults.get(&track) {
            d.apply(&mut reg);
        }
        if let Some(t) = project.track_mut(track) {
            t.regions.push(reg);
        }
        let show_all = cycle.is_some() && matches!(prefs.midi_cycle_on, MidiCycleOn::Merge | MidiCycleOn::MergeCurrentOnly);
        Recorder { track, region: id, rec_start: start, active: [None; 128], sustained: [false; 128], sustain: false, notes_recorded: 0, punch, cycle, passes: vec![Vec::new()], last_tick: start, span: sp, show_all }
    }

    /// Riconosce il ritorno all'inizio del ciclo.
    fn check_wrap(&mut self, project: &mut Project, tick: f64) {
        let Some((ls, le)) = self.cycle else {
            self.last_tick = self.last_tick.max(tick);
            return;
        };
        if tick < self.last_tick - (le - ls) * 0.5 {
            for p in 0..128u8 {
                if self.active[p as usize].is_some() {
                    self.finish_note(project, p, le);
                }
            }
            self.passes.push(Vec::new());
            self.last_tick = tick;
            self.sync_region(project);
        } else {
            self.last_tick = self.last_tick.max(tick);
        }
    }

    /// Note (assolute) mostrate nella regione durante la registrazione.
    fn composed(&self) -> Vec<Note> {
        let mut v: Vec<Note> = if self.show_all {
            self.passes.iter().flatten().copied().collect()
        } else {
            let cur = self.passes.last().cloned().unwrap_or_default();
            if cur.is_empty() && self.passes.len() > 1 { self.passes.iter().rev().find(|p| !p.is_empty()).cloned().unwrap_or_default() } else { cur }
        };
        v.sort_by_key(|n| (n.start, n.pitch));
        v
    }

    fn sync_region(&self, project: &mut Project) {
        let s = self.span.0;
        let notes: Vec<Note> = self.composed().into_iter().map(|n| Note { start: n.start.saturating_sub(s), ..n }).collect();
        let len = self.span.1 - self.span.0;
        if let Some(r) = self.region_mut(project) {
            r.notes = notes;
            r.start = s;
            r.length = len;
        }
    }

    fn region_mut<'a>(&self, project: &'a mut Project) -> Option<&'a mut Region> {
        project.track_mut(self.track)?.regions.iter_mut().find(|r| r.id == self.region)
    }

    /// Allunga la regione fino alla posizione corrente (fuori dal ciclo e dal punch).
    pub fn follow(&mut self, project: &mut Project, pos: f64) {
        self.check_wrap(project, pos);
        if self.cycle.is_some() || self.punch.is_some() || pos < self.rec_start {
            return;
        }
        let end = project.bar_at(pos.max(0.0) as u64).end();
        if end > self.span.1 {
            self.span.1 = end;
            self.sync_region(project);
        }
    }

    fn finish_note(&mut self, project: &mut Project, pitch: u8, end: f64) {
        let Some((on, vel, art)) = self.active[pitch as usize].take() else {
            return;
        };
        let end = match self.punch {
            Some((_, out)) => end.min(out),
            None => end,
        };
        self.sustained[pitch as usize] = false;
        // Con il ciclo la fine può "tornare indietro": la nota arriva alla fine del ciclo.
        let end = if end < on { self.cycle.map(|c| c.1).unwrap_or(on + PPQ as f64 / 4.0) } else { end };
        let length = (end - on).max(PPQ as f64 / 32.0);
        let n = Note { pitch, start: on.max(0.0).round() as u64, length: length.round() as u64, velocity: vel.max(1), art, muted: false, orig: None, locked: false, sattr: 0, channel: 0 };
        if let Some(p) = self.passes.last_mut() {
            p.push(n);
        }
        self.notes_recorded += 1;
        self.sync_region(project);
    }

    pub fn handle(&mut self, project: &mut Project, ev: RecordedEvent) {
        if ev.track != self.track {
            return;
        }
        self.check_wrap(project, ev.tick);
        match ev.msg {
            MidiMsg::NoteOn { pitch, velocity } if ev.tick + 0.5 >= self.rec_start && self.punch.is_none_or(|(a, b)| ev.tick >= a && ev.tick < b) => {
                if self.active[pitch as usize].is_some() {
                    self.finish_note(project, pitch, ev.tick);
                }
                self.active[pitch as usize] = Some((ev.tick.max(self.rec_start), velocity, ev.art));
            }
            MidiMsg::NoteOff { pitch, .. } => {
                if self.sustain {
                    self.sustained[pitch as usize] = true;
                } else {
                    self.finish_note(project, pitch, ev.tick);
                }
            }
            MidiMsg::Cc { cc: 64, value } => {
                let down = value >= 64;
                if self.sustain && !down {
                    for p in 0..128u8 {
                        if self.sustained[p as usize] {
                            self.finish_note(project, p, ev.tick);
                        }
                    }
                }
                self.sustain = down;
            }
            _ => {}
        }
    }

    /// Chiude le note aperte alla posizione `pos` e applica la registrazione al progetto.
    /// Restituisce le regioni create o modificate.
    pub fn stop(mut self, project: &mut Project, pos: f64, prefs: &RecordingPrefs, selected: &[u64]) -> Vec<u64> {
        for p in 0..128u8 {
            if self.active[p as usize].is_some() {
                self.finish_note(project, p, pos);
            }
        }
        // Via la regione di anteprima: il risultato dipende dalle impostazioni.
        if let Some(t) = project.track_mut(self.track) {
            t.regions.retain(|r| r.id != self.region);
        }
        if self.notes_recorded == 0 {
            return Vec::new();
        }
        let name = project.track(self.track).map(|t| t.name.clone()).unwrap_or_default();
        let replace = project.replace;
        let erase_duplicates = project.settings.recording.erase_duplicates;
        apply_midi(project, MidiRec { track: self.track, name, span: self.span, passes: self.passes, cycle: self.cycle.is_some(), prefs, replace, selected, erase_duplicates })
    }

    /// Note registrate finora (per i messaggi).
    pub fn count(&self) -> usize {
        self.notes_recorded
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::InstrumentKind;

    fn ev(track: u64, tick: f64, msg: MidiMsg) -> RecordedEvent {
        RecordedEvent { track, tick, msg, playing: true, art: 0 }
    }

    #[test]
    fn records_notes_and_sustain() {
        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Synth);
        let bar = p.ticks_per_bar() as f64;
        let prefs = RecordingPrefs::default();
        let mut r = Recorder::start(&mut p, t, bar + 100.0, &prefs);
        r.handle(&mut p, ev(t, bar + 960.0, MidiMsg::NoteOn { pitch: 60, velocity: 80 }));
        r.handle(&mut p, ev(t, bar + 1440.0, MidiMsg::NoteOff { pitch: 60, velocity: engine::RELEASE_VELOCITY }));
        r.handle(&mut p, ev(t, bar + 1920.0, MidiMsg::Cc { cc: 64, value: 127 }));
        r.handle(&mut p, ev(t, bar + 2000.0, MidiMsg::NoteOn { pitch: 64, velocity: 90 }));
        r.handle(&mut p, ev(t, bar + 2100.0, MidiMsg::NoteOff { pitch: 64, velocity: engine::RELEASE_VELOCITY }));
        r.handle(&mut p, ev(t, bar + 3000.0, MidiMsg::Cc { cc: 64, value: 0 }));
        r.handle(&mut p, ev(t, bar + 3200.0, MidiMsg::NoteOn { pitch: 67, velocity: 70 }));
        r.follow(&mut p, bar * 2.5);
        let made = r.stop(&mut p, bar + 3500.0, &prefs, &[]);
        assert_eq!(made.len(), 1);
        let reg = &p.track(t).unwrap().regions[0];
        assert_eq!(reg.start, bar as u64);
        assert_eq!(reg.length, 2 * bar as u64);
        let notes = &reg.notes;
        assert_eq!(notes[0], Note { pitch: 60, start: 960, length: 480, velocity: 80, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
        assert_eq!(notes[1], Note { pitch: 64, start: 2000, length: 1000, velocity: 90, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
        assert_eq!(notes[2], Note { pitch: 67, start: 3200, length: 300, velocity: 70, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
    }

    #[test]
    fn notes_before_record_start_are_ignored() {
        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Synth);
        let prefs = RecordingPrefs::default();
        let mut r = Recorder::start(&mut p, t, 3840.0, &prefs);
        r.handle(&mut p, ev(t, 100.0, MidiMsg::NoteOn { pitch: 50, velocity: 90 })); // conteggio
        r.handle(&mut p, ev(t, 200.0, MidiMsg::NoteOff { pitch: 50, velocity: engine::RELEASE_VELOCITY }));
        r.handle(&mut p, ev(t, 4000.0, MidiMsg::NoteOn { pitch: 60, velocity: 90 }));
        r.stop(&mut p, 4500.0, &prefs, &[]);
        let reg = &p.track(t).unwrap().regions[0];
        assert_eq!(reg.notes.len(), 1);
        assert_eq!(reg.notes[0].pitch, 60);
    }

    #[test]
    fn empty_recording_leaves_no_region() {
        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Synth);
        let prefs = RecordingPrefs::default();
        let r = Recorder::start(&mut p, t, 0.0, &prefs);
        assert_eq!(p.track(t).unwrap().regions.len(), 1);
        r.stop(&mut p, 1000.0, &prefs, &[]);
        assert!(p.track(t).unwrap().regions.is_empty());
    }

    #[test]
    fn punch_records_only_inside_range() {
        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Synth);
        let bar = p.ticks_per_bar();
        p.punch_enabled = true;
        p.punch_start = bar;
        p.punch_end = bar * 2;
        let prefs = RecordingPrefs::default();
        let mut r = Recorder::start(&mut p, t, 0.0, &prefs);
        let e = |tick: u64, msg| RecordedEvent { track: t, tick: tick as f64, msg, playing: true, art: 0 };
        r.handle(&mut p, e(100, MidiMsg::NoteOn { pitch: 50, velocity: 90 }));
        r.handle(&mut p, e(200, MidiMsg::NoteOff { pitch: 50, velocity: engine::RELEASE_VELOCITY }));
        r.handle(&mut p, e(bar + 10, MidiMsg::NoteOn { pitch: 60, velocity: 90 }));
        r.handle(&mut p, e(bar * 3, MidiMsg::NoteOff { pitch: 60, velocity: engine::RELEASE_VELOCITY }));
        r.handle(&mut p, e(bar * 2 + 5, MidiMsg::NoteOn { pitch: 70, velocity: 90 }));
        r.stop(&mut p, (bar * 3) as f64, &prefs, &[]);
        let reg = &p.track(t).unwrap().regions[0];
        assert_eq!((reg.start, reg.length), (bar, bar));
        assert_eq!(reg.notes, vec![Note { pitch: 60, start: 10, length: bar - 10, velocity: 90, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }]);
    }

    fn run(on: MidiCycleOn) -> Project {
        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Synth);
        p.loop_enabled = true;
        p.loop_start = 0;
        p.loop_end = PPQ * 4;
        let prefs = RecordingPrefs { midi_cycle_on: on, ..Default::default() };
        let mut r = Recorder::start(&mut p, t, 0.0, &prefs);
        let e = |tick: u64, msg| RecordedEvent { track: t, tick: tick as f64, msg, playing: true, art: 0 };
        r.handle(&mut p, e(100, MidiMsg::NoteOn { pitch: 60, velocity: 90 }));
        r.handle(&mut p, e(500, MidiMsg::NoteOff { pitch: 60, velocity: engine::RELEASE_VELOCITY }));
        r.follow(&mut p, 3000.0);
        r.follow(&mut p, 50.0);
        r.handle(&mut p, e(200, MidiMsg::NoteOn { pitch: 64, velocity: 90 }));
        r.handle(&mut p, e(700, MidiMsg::NoteOff { pitch: 64, velocity: engine::RELEASE_VELOCITY }));
        r.follow(&mut p, 3500.0);
        r.handle(&mut p, e(3600, MidiMsg::NoteOn { pitch: 67, velocity: 90 }));
        r.follow(&mut p, 20.0);
        r.stop(&mut p, 100.0, &prefs, &[]);
        p
    }

    #[test]
    fn cycle_takes_and_merge() {
        let p = run(MidiCycleOn::TakeFolder);
        let r = &p.tracks[0].regions[0];
        assert_eq!(r.takes.len(), 2);
        assert_eq!(r.takes[0].flat_notes().len(), 1);
        assert_eq!(r.takes[1].flat_notes().len(), 2);
        assert_eq!(r.takes[1].flat_notes()[1].length, PPQ * 4 - 3600);
        assert_eq!(r.active_take, 1);
        let p = run(MidiCycleOn::MergeCurrentOnly);
        assert!(p.tracks[0].regions[0].takes.is_empty());
        assert_eq!(p.tracks[0].regions[0].notes.len(), 3);
    }
}
