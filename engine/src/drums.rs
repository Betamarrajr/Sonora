//! Drum machine sintetizzata: nessun campione, ogni suono è generato.

use crate::dsp::{Noise, Svf};
use crate::model::{DrumParams, db_to_gain, drum};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Kick,
    Snare,
    Clap,
    Rim,
    HatClosed,
    HatOpen,
    Tom(f32),
    Cymbal(f32),
}

fn kind_for(pitch: u8) -> Option<Kind> {
    Some(match pitch {
        drum::KICK | 35 => Kind::Kick,
        drum::SNARE | 40 => Kind::Snare,
        drum::CLAP => Kind::Clap,
        drum::RIM => Kind::Rim,
        drum::HAT_CLOSED | 44 => Kind::HatClosed,
        drum::HAT_OPEN => Kind::HatOpen,
        drum::TOM_LOW | 41 | 43 => Kind::Tom(90.0),
        drum::TOM_MID | 48 => Kind::Tom(130.0),
        drum::TOM_HIGH => Kind::Tom(180.0),
        drum::CRASH | 57 => Kind::Cymbal(1.2),
        drum::RIDE | 59 => Kind::Cymbal(0.7),
        _ => return None,
    })
}

struct Hit {
    kind: Kind,
    t: f32,
    phase: f32,
    vel: f32,
    filter: Svf,
    noise: Noise,
    done: bool,
}

pub struct Drums {
    hits: Vec<Hit>,
    seed: u32,
}

impl Default for Drums {
    fn default() -> Self {
        Drums::new()
    }
}

impl Drums {
    pub fn new() -> Self {
        Drums { hits: Vec::with_capacity(32), seed: 12345 }
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8) {
        let Some(kind) = kind_for(pitch) else { return };
        // Il charleston aperto viene chiuso da quello chiuso (gruppo "choke").
        if kind == Kind::HatClosed {
            for h in &mut self.hits {
                if h.kind == Kind::HatOpen {
                    h.done = true;
                }
            }
        }
        if self.hits.len() >= 32 {
            self.hits.remove(0);
        }
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.hits.push(Hit { kind, t: 0.0, phase: 0.0, vel: velocity as f32 / 127.0, filter: Svf::default(), noise: Noise::new(self.seed), done: false });
    }

    pub fn all_off(&mut self) {
        self.hits.clear();
    }

    pub fn active_voices(&self) -> usize {
        self.hits.len()
    }

    pub fn render(&mut self, p: &DrumParams, out: &mut [f32], sr: f32) {
        let gain = db_to_gain(p.gain_db);
        let tune = p.tune.clamp(0.25, 4.0);
        let dmul = p.decay.clamp(0.1, 4.0);
        let dt = 1.0 / sr;
        for h in &mut self.hits {
            for s in out.iter_mut() {
                if h.done {
                    break;
                }
                let t = h.t;
                let (y, len) = match h.kind {
                    Kind::Kick => {
                        let f = (45.0 + 110.0 * (-t * 30.0).exp()) * tune;
                        h.phase += f * dt;
                        let amp = (-t * 7.0 / dmul).exp();
                        let click = h.noise.next() * (-t * 400.0).exp() * 0.3;
                        (((h.phase * TAU).sin() * 1.4).tanh() * amp + click, 0.9 * dmul)
                    }
                    Kind::Snare => {
                        h.phase += 185.0 * tune * dt;
                        let tone = (h.phase * TAU).sin() * (-t * 25.0).exp() * 0.6;
                        let n = h.filter.process(h.noise.next(), 4500.0 * tune, 0.2, sr).hp;
                        (tone + n * (-t * 14.0 / dmul).exp() * 0.8, 0.5 * dmul)
                    }
                    Kind::Clap => {
                        // Tre impulsi ravvicinati seguiti da una coda.
                        let burst = [0.0f32, 0.011, 0.022].iter().map(|&o| if t >= o { (-(t - o) * 180.0).exp() } else { 0.0 }).sum::<f32>();
                        let tail = if t > 0.03 { (-(t - 0.03) * 18.0 / dmul).exp() * 0.6 } else { 0.0 };
                        let n = h.filter.process(h.noise.next(), 1200.0 * tune, 0.5, sr).bp;
                        (n * (burst + tail) * 1.6, 0.4 * dmul)
                    }
                    Kind::Rim => {
                        h.phase += 1700.0 * tune * dt;
                        ((h.phase * TAU).sin() * (-t * 90.0).exp() * 0.7, 0.1)
                    }
                    Kind::HatClosed | Kind::HatOpen => {
                        let decay = if h.kind == Kind::HatClosed { 45.0 } else { 6.0 };
                        let n = h.filter.process(h.noise.next(), 8000.0 * tune, 0.3, sr).hp;
                        (n * (-t * decay / dmul).exp() * 0.5, if h.kind == Kind::HatClosed { 0.15 } else { 1.0 } * dmul)
                    }
                    Kind::Tom(base) => {
                        let f = base * tune * (1.0 + 0.6 * (-t * 20.0).exp());
                        h.phase += f * dt;
                        ((h.phase * TAU).sin() * (-t * 8.0 / dmul).exp(), 0.8 * dmul)
                    }
                    Kind::Cymbal(tone) => {
                        let n = h.filter.process(h.noise.next(), 6000.0 * tone * tune, 0.1, sr).hp;
                        (n * (-t * 2.2 / (dmul * tone)).exp() * 0.35, 2.5 * dmul)
                    }
                };
                *s += y * h.vel * gain;
                h.t += dt;
                if h.t > len {
                    h.done = true;
                }
            }
        }
        self.hits.retain(|h| !h.done);
    }
}
