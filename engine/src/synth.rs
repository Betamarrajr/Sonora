//! Synth polifonico sottrattivo: 2 oscillatori, filtro passa-basso, ADSR.

use crate::dsp::{Svf, midi_to_freq};
use crate::model::{SynthParams, Waveform, db_to_gain};

const MAX_VOICES: usize = 16;

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone)]
struct Envelope {
    stage: Stage,
    level: f32,
    release_from: f32,
    release_pos: f32,
}

impl Envelope {
    fn new() -> Self {
        Envelope { stage: Stage::Idle, level: 0.0, release_from: 0.0, release_pos: 0.0 }
    }

    #[inline]
    fn next(&mut self, p: &SynthParams, sr: f32) -> f32 {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += 1.0 / (p.attack.max(0.001) * sr);
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.level -= (1.0 - p.sustain) / (p.decay.max(0.001) * sr);
                if self.level <= p.sustain {
                    self.level = p.sustain;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.level = p.sustain,
            Stage::Release => {
                self.release_pos += 1.0 / (p.release.max(0.001) * sr);
                if self.release_pos >= 1.0 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                } else {
                    self.level = self.release_from * (1.0 - self.release_pos);
                }
            }
        }
        self.level
    }

    fn release(&mut self) {
        if self.stage != Stage::Idle && self.stage != Stage::Release {
            self.release_from = self.level;
            self.release_pos = 0.0;
            self.stage = Stage::Release;
        }
    }
}

#[derive(Clone)]
struct Voice {
    note: u8,
    velocity: f32,
    phase1: f32,
    phase2: f32,
    tri1: f32,
    tri2: f32,
    env: Envelope,
    filter: Svf,
    /// Contatore per rubare la voce più vecchia.
    age: u64,
}

impl Voice {
    fn active(&self) -> bool {
        self.env.stage != Stage::Idle
    }
}

/// Correzione PolyBLEP per ridurre l'aliasing ai salti della forma d'onda.
#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

#[inline]
fn osc(w: Waveform, phase: f32, dt: f32, tri_state: &mut f32) -> f32 {
    match w {
        Waveform::Sine => (phase * std::f32::consts::TAU).sin(),
        Waveform::Saw => 2.0 * phase - 1.0 - poly_blep(phase, dt),
        Waveform::Square | Waveform::Triangle => {
            let mut sq = if phase < 0.5 { 1.0 } else { -1.0 };
            sq += poly_blep(phase, dt);
            sq -= poly_blep((phase + 0.5) % 1.0, dt);
            if w == Waveform::Square {
                sq
            } else {
                // Triangolo come integrale (con perdita) della quadra.
                *tri_state = dt * 4.0 * sq + (1.0 - dt * 0.5) * *tri_state;
                *tri_state
            }
        }
    }
}

pub struct Synth {
    voices: Vec<Voice>,
    counter: u64,
    /// Impostazioni progetto ▸ Accordatura (None = temperamento equabile a 440 Hz).
    pub tuning: Option<Box<crate::psettings::Tuning>>,
}

impl Default for Synth {
    fn default() -> Self {
        Synth::new()
    }
}

impl Synth {
    pub fn new() -> Self {
        let v = Voice { note: 0, velocity: 0.0, phase1: 0.0, phase2: 0.0, tri1: 0.0, tri2: 0.0, env: Envelope::new(), filter: Svf::default(), age: 0 };
        Synth { voices: vec![v; MAX_VOICES], counter: 0, tuning: None }
    }

    pub fn note_on(&mut self, note: u8, velocity: u8) {
        self.counter += 1;
        // Voce libera, altrimenti ruba la più vecchia.
        let idx = self.voices.iter().position(|v| !v.active()).unwrap_or_else(|| self.voices.iter().enumerate().min_by_key(|(_, v)| v.age).map(|(i, _)| i).unwrap());
        let v = &mut self.voices[idx];
        v.note = note;
        v.velocity = velocity as f32 / 127.0;
        v.phase1 = 0.0;
        v.phase2 = 0.25;
        v.tri1 = 0.0;
        v.tri2 = 0.0;
        v.filter = Svf::default();
        v.env = Envelope::new();
        v.env.stage = Stage::Attack;
        v.age = self.counter;
    }

    pub fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.note == note && v.active() && v.env.stage != Stage::Release {
                v.env.release();
            }
        }
    }

    pub fn all_off(&mut self) {
        for v in &mut self.voices {
            v.env.release();
        }
    }

    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active()).count()
    }

    /// Aggiunge (somma) l'uscita mono nel buffer.
    pub fn render(&mut self, p: &SynthParams, out: &mut [f32], sr: f32) {
        let gain = db_to_gain(p.gain_db);
        let detune = 2f32.powf(p.detune_cents / 1200.0);
        // Accordatura: scarto statico della nota e correzione Hermode dell'accordo tenuto.
        let mut hmt = [0f32; MAX_VOICES];
        if let Some(t) = self.tuning.as_deref().filter(|t| t.mode == crate::psettings::TuningMode::Hermode) {
            let held: Vec<(usize, u8)> = self.voices.iter().enumerate().filter(|(_, v)| v.active() && v.env.stage != Stage::Release).map(|(i, v)| (i, v.note)).collect();
            let notes: Vec<u8> = held.iter().map(|x| x.1).collect();
            for ((i, _), c) in held.iter().zip(t.hermode(&notes)) {
                hmt[*i] = c;
            }
        }
        let tuning = self.tuning.as_deref();
        for (vi, v) in self.voices.iter_mut().enumerate().filter(|(_, v)| v.active()) {
            let cents = tuning.map(|t| t.cents(v.note) + hmt[vi]).unwrap_or(0.0);
            let f = midi_to_freq(v.note as f32 + cents / 100.0);
            let dt1 = f / sr;
            let dt2 = f * detune / sr;
            for s in out.iter_mut() {
                let env = v.env.next(p, sr);
                if v.env.stage == Stage::Idle {
                    break;
                }
                let o1 = osc(p.waveform, v.phase1, dt1, &mut v.tri1);
                let o2 = osc(p.waveform, v.phase2, dt2, &mut v.tri2);
                v.phase1 = (v.phase1 + dt1) % 1.0;
                v.phase2 = (v.phase2 + dt2) % 1.0;
                let cutoff = p.cutoff * 2f32.powf(p.filter_env * env);
                let y = v.filter.process((o1 + o2) * 0.5, cutoff, p.resonance, sr).lp;
                *s += y * env * v.velocity * gain;
            }
        }
    }
}
