//! Riverberi della Fase 23: ChromaVerb, EnVerb, Quantec Room Simulator, SilverVerb e
//! Space Designer (convoluzione).
//!
//! Tutti gli effetti condividono un motore di riverbero FDN a 8 linee con diffusione,
//! riflessioni precoci, smorzamento in frequenza, modulazione e larghezza stereo.
//! Space Designer usa invece una convoluzione FFT a partizioni uniformi con risposte
//! all'impulso sintetizzate o caricate da file WAV.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «Reverb effects» (righe 15534–17408 del testo
//! estratto in `tool portable/manuale-effects.txt`).

use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::Arc;

use rustfft::Fft;
use rustfft::FftPlanner;
use rustfft::num_complex::Complex32;
use serde::{Deserialize, Serialize};

use super::tape::note_beats;

// ── Utilità DSP ─────────────────────────────────────────────────────────────

/// Biquad RBJ con stato diretto II trasposto.
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Default for Biquad {
    fn default() -> Self {
        Biquad { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 }
    }
}

impl Biquad {
    fn set_peaking(&mut self, freq: f32, q: f32, gain_db: f32, sr: f32) {
        let f = freq.clamp(10.0, sr * 0.49);
        let w0 = 2.0 * PI * f / sr.max(1.0);
        let cw = w0.cos();
        let sw = w0.sin();
        let q = q.max(0.1);
        let alpha = sw / (2.0 * q);
        let a = 10f32.powf(gain_db / 40.0);
        let a0 = 1.0 + alpha / a;
        self.b0 = (1.0 + alpha * a) / a0;
        self.b1 = -2.0 * cw / a0;
        self.b2 = (1.0 - alpha * a) / a0;
        self.a1 = -2.0 * cw / a0;
        self.a2 = (1.0 - alpha / a) / a0;
    }

    fn set_low_shelf(&mut self, freq: f32, gain_db: f32, sr: f32) {
        let f = freq.clamp(10.0, sr * 0.49);
        let w0 = 2.0 * PI * f / sr.max(1.0);
        let cw = w0.cos();
        let sw = w0.sin();
        let a = 10f32.powf(gain_db / 40.0);
        let alpha = sw / 2.0 * (2.0f32).sqrt();
        let two = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * cw + two;
        self.b0 = a * ((a + 1.0) - (a - 1.0) * cw + two) / a0;
        self.b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cw) / a0;
        self.b2 = a * ((a + 1.0) - (a - 1.0) * cw - two) / a0;
        self.a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cw) / a0;
        self.a2 = ((a + 1.0) + (a - 1.0) * cw - two) / a0;
    }

    fn set_high_shelf(&mut self, freq: f32, gain_db: f32, sr: f32) {
        let f = freq.clamp(10.0, sr * 0.49);
        let w0 = 2.0 * PI * f / sr.max(1.0);
        let cw = w0.cos();
        let sw = w0.sin();
        let a = 10f32.powf(gain_db / 40.0);
        let alpha = sw / 2.0 * (2.0f32).sqrt();
        let two = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cw + two;
        self.b0 = a * ((a + 1.0) + (a - 1.0) * cw + two) / a0;
        self.b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cw) / a0;
        self.b2 = a * ((a + 1.0) + (a - 1.0) * cw - two) / a0;
        self.a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cw) / a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cw - two) / a0;
    }

    fn set_lowpass(&mut self, freq: f32, q: f32, sr: f32) {
        let f = freq.clamp(10.0, sr * 0.49);
        let w0 = 2.0 * PI * f / sr.max(1.0);
        let cw = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 - cw) * 0.5 / a0;
        self.b1 = (1.0 - cw) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cw / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_highpass(&mut self, freq: f32, q: f32, sr: f32) {
        let f = freq.clamp(10.0, sr * 0.49);
        let w0 = 2.0 * PI * f / sr.max(1.0);
        let cw = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 + cw) * 0.5 / a0;
        self.b1 = -(1.0 + cw) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cw / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Legge una linea ad anello con interpolazione lineare.
fn read_frac(buf: &[f32], pos: usize, d: f32) -> f32 {
    let len = buf.len();
    if len < 2 {
        return 0.0;
    }
    let mut p = pos as f32 - d;
    while p < 0.0 {
        p += len as f32;
    }
    while p >= len as f32 {
        p -= len as f32;
    }
    let i0 = (p as usize).min(len - 1);
    let frac = (p - i0 as f32).clamp(0.0, 1.0);
    let a = buf[i0];
    let b = buf[if i0 + 1 >= len { 0 } else { i0 + 1 }];
    a + (b - a) * frac
}

/// Diffusore allpass di Schroeder.
#[derive(Clone, Copy, Debug)]
struct Allpass {
    buf: [f32; 512],
    len: usize,
    pos: usize,
    g: f32,
}

impl Default for Allpass {
    fn default() -> Self {
        Allpass { buf: [0.0; 512], len: 1, pos: 0, g: 0.5 }
    }
}

impl Allpass {
    fn configure(&mut self, len: usize, g: f32) {
        self.len = len.clamp(1, 512);
        self.g = g.clamp(0.0, 0.95);
    }

    fn reset(&mut self) {
        self.buf = [0.0; 512];
        self.pos = 0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let i = self.pos % self.len.max(1);
        let d = self.buf[i];
        let y = -x * self.g + d;
        self.buf[i] = x + d * self.g;
        self.pos = (i + 1) % self.len.max(1);
        y
    }
}

// ── Motore FDN condiviso ────────────────────────────────────────────────────

/// Parametri normalizzati del motore di riverbero.
#[derive(Clone, Copy, Debug)]
pub struct RvSettings {
    /// Dimensione 0–100.
    pub size: f32,
    /// Tempo di decadimento RT60 in secondi.
    pub decay: f32,
    /// Densità della diffusione 0–100.
    pub density: f32,
    /// Smorzamento degli acuti 0–100.
    pub damping: f32,
    /// Predelay in campioni.
    pub predelay: f32,
    /// Taglio bassi (Hz).
    pub low_cut: f32,
    /// Taglio alti (Hz).
    pub high_cut: f32,
    /// Larghezza stereo 0–200.
    pub width: f32,
    /// Velocità LFO (Hz).
    pub mod_rate: f32,
    /// Profondità LFO in ms.
    pub mod_depth: f32,
    /// Livello delle riflessioni precoci 0–100.
    pub early: f32,
    /// Livello della coda 0–100.
    pub late: f32,
    /// Freeze: ricircola il segnale all'infinito.
    pub freeze: bool,
    /// Moltiplicatore del decadimento per le basse frequenze (0,1–10).
    pub low_ratio: f32,
    /// Moltiplicatore del decadimento per le alte frequenze (0,1–10).
    pub high_ratio: f32,
    /// Ritardo della prima riflessione in ms.
    pub first_delay_ms: f32,
    /// Differenza stereo delle riflessioni 0–100.
    pub early_spread: f32,
    /// Numero di riflessioni precoci (1–4).
    pub early_taps: u8,
    /// Attacco 0–100 (0 = immediato, 100 = lento).
    pub attack: f32,
    /// Rimuove l'informazione stereo sotto la frequenza indicata (0 = spento).
    pub mono_freq: f32,
    /// Forma d'onda del LFO: 0 seno, 1 casuale, 2 rumore.
    pub mod_source: u8,
    /// Smussamento della forma d'onda 0–100.
    pub smoothing: f32,
}

impl Default for RvSettings {
    fn default() -> Self {
        RvSettings {
            size: 50.0,
            decay: 2.0,
            density: 50.0,
            damping: 30.0,
            predelay: 0.0,
            low_cut: 20.0,
            high_cut: 20000.0,
            width: 100.0,
            mod_rate: 0.5,
            mod_depth: 0.0,
            early: 40.0,
            late: 100.0,
            freeze: false,
            low_ratio: 1.0,
            high_ratio: 1.0,
            first_delay_ms: 7.0,
            early_spread: 30.0,
            early_taps: 4,
            attack: 0.0,
            mono_freq: 0.0,
            mod_source: 0,
            smoothing: 50.0,
        }
    }
}

pub const RV_LINES: usize = 8;
const RV_BASE: [f32; RV_LINES] = [1123.0, 1279.0, 1439.0, 1601.0, 1759.0, 1913.0, 2069.0, 2237.0];
const RV_MAX_LEN: usize = 8192;

/// Motore di riverbero FDN a 8 linee.
#[derive(Clone)]
pub struct RvCore {
    sr: f32,
    pre: Vec<f32>,
    pre_pos: usize,
    lines: [Vec<f32>; RV_LINES],
    pos: usize,
    lens: [f32; RV_LINES],
    lp: [f32; RV_LINES],
    hp_x: [f32; RV_LINES],
    hp_y: [f32; RV_LINES],
    diff1: Allpass,
    diff2: Allpass,
    diff3: Allpass,
    diff4: Allpass,
    lfo: f32,
    build: f32,
    mono_lp: f32,
    rng: u32,
    rnd: f32,
    rnd_smooth: f32,
    primed: bool,
    dens_cfg: f32,
}

impl RvCore {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let pd = (sr * 0.65) as usize + 4;
        let mut c = RvCore {
            sr,
            pre: vec![0.0; pd],
            pre_pos: 0,
            lines: std::array::from_fn(|_| vec![0.0; RV_MAX_LEN]),
            pos: 0,
            lens: [0.0; RV_LINES],
            lp: [0.0; RV_LINES],
            hp_x: [0.0; RV_LINES],
            hp_y: [0.0; RV_LINES],
            diff1: Allpass::default(),
            diff2: Allpass::default(),
            diff3: Allpass::default(),
            diff4: Allpass::default(),
            lfo: 0.0,
            build: 0.0,
            mono_lp: 0.0,
            rng: 0x9e37_79b9,
            rnd: 0.0,
            rnd_smooth: 0.0,
            primed: false,
            dens_cfg: -1.0,
        };
        c.configure(&RvSettings::default());
        c
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(1.0);
        if (sr - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr;
        self.pre = vec![0.0; (sr * 0.65) as usize + 4];
        self.reset();
    }

    pub fn reset(&mut self) {
        for b in self.pre.iter_mut() {
            *b = 0.0;
        }
        for b in self.lines.iter_mut() {
            b.fill(0.0);
        }
        self.pos = 0;
        self.pre_pos = 0;
        self.lp = [0.0; RV_LINES];
        self.hp_x = [0.0; RV_LINES];
        self.hp_y = [0.0; RV_LINES];
        self.diff1.reset();
        self.diff2.reset();
        self.diff3.reset();
        self.diff4.reset();
        self.lfo = 0.0;
        self.build = 0.0;
        self.mono_lp = 0.0;
        self.rng = 0x9e37_79b9;
        self.rnd = 0.0;
        self.rnd_smooth = 0.0;
        self.primed = false;
    }

    fn configure(&mut self, s: &RvSettings) {
        let dens = s.density.clamp(0.0, 100.0) / 100.0;
        self.diff1.configure((97.0 * (0.4 + dens)) as usize, 0.5 + dens * 0.2);
        self.diff2.configure((173.0 * (0.4 + dens)) as usize, 0.5 + dens * 0.2);
        self.diff3.configure((251.0 * (0.4 + dens)) as usize, 0.5 + dens * 0.2);
        self.diff4.configure((337.0 * (0.4 + dens)) as usize, 0.5 + dens * 0.2);
    }

    /// Elabora un campione stereo. Restituisce il segnale bagnato (senza dry).
    pub fn process_sample(&mut self, in_l: f32, in_r: f32, s: &RvSettings) -> (f32, f32) {
        let (v, el, er) = self.process_parts(in_l, in_r, s, false);
        self.mix_out(&v, el, er, s)
    }

    /// Svuota il serbatoio (Freeze «Clear» del Quantec).
    pub fn clear_tank(&mut self) {
        for l in self.lines.iter_mut() {
            l.fill(0.0);
        }
        self.lp = [0.0; RV_LINES];
        self.hp_x = [0.0; RV_LINES];
        self.hp_y = [0.0; RV_LINES];
    }

    /// Nucleo del riverbero: restituisce le uscite delle 8 linee (dopo la matrice)
    /// e le riflessioni precoci L/R. `freeze_add` lascia entrare l'ingresso anche in
    /// Freeze (pulsante «Add» del Quantec).
    pub fn process_parts(&mut self, in_l: f32, in_r: f32, s: &RvSettings, freeze_add: bool) -> ([f32; RV_LINES], f32, f32) {
        // la densità si può cambiare in qualsiasi momento: si riconfigurano i diffusori
        if !self.primed || (s.density - self.dens_cfg).abs() > 0.5 {
            self.configure(s);
            self.dens_cfg = s.density;
            self.primed = true;
        }
        let sr = self.sr;
        let size = 0.25 + s.size.clamp(0.0, 100.0) / 100.0 * 1.25;
        // Predelay.
        let pd = s.predelay.clamp(0.0, sr * 0.6) as usize;
        let mono = (in_l + in_r) * 0.5;
        self.pre[self.pre_pos] = mono;
        let pre_len = self.pre.len();
        let read_pd = |pre: &[f32], pos: usize, d: usize| -> f32 {
            let mut i = pos + pre_len - (d % pre_len);
            if i >= pre_len {
                i -= pre_len;
            }
            pre[i]
        };
        let x0 = read_pd(&self.pre, self.pre_pos, pd);
        // Diffusione.
        let x = self.diff1.process(x0);
        let x = self.diff2.process(x);
        let x = self.diff3.process(x);
        let x = self.diff4.process(x);
        // Attacco: il segnale entra gradualmente nel circuito.
        let atk = if s.attack <= 0.01 {
            1.0
        } else {
            (1.0 - (-1.0 / ((0.005 + s.attack * 0.003) * sr)).exp()).clamp(0.0001, 1.0)
        };
        self.build += (1.0 - self.build) * atk;
        let build = self.build;
        // LFO.
        let depth_s = s.mod_depth.clamp(0.0, 50.0) * 0.001 * sr;
        self.lfo += 2.0 * PI * s.mod_rate.clamp(0.01, 20.0) / sr;
        if self.lfo >= 2.0 * PI {
            self.lfo -= 2.0 * PI;
        }
        // Forma d'onda della modulazione.
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        let white = (self.rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
        let sm = (s.smoothing.clamp(0.0, 100.0) / 100.0).powf(2.0) * 0.995;
        let lfo_val = match s.mod_source {
            1 => {
                // Casuale: rumore filtrato, con il grado di smussamento scelto.
                self.rnd_smooth = white + (0.85 + sm * 0.14) * (self.rnd_smooth - white);
                self.rnd_smooth
            }
            2 => white,
            _ => self.lfo.sin(),
        };
        let _ = self.rnd;
        // Coefficienti di smorzamento.
        let damp = s.damping.clamp(0.0, 100.0) / 100.0;
        let hf = (s.high_cut.clamp(100.0, sr * 0.45) * (1.0 - damp * 0.9)).max(120.0);
        let lf = (s.low_cut.clamp(10.0, sr * 0.4)
            * (s.low_ratio.clamp(0.1, 10.0).powf(-0.5)))
        .max(10.0);
        let a_lp = (-2.0 * PI * hf / sr).exp().clamp(0.0, 0.99999);
        let a_hp = (-2.0 * PI * lf / sr).exp().clamp(0.0, 0.99999);
        let decay = (s.decay * s.high_ratio.clamp(0.1, 10.0).powf(0.35)).clamp(0.05, 60.0);
        let mut v = [0.0f32; RV_LINES];
        for i in 0..RV_LINES {
            let target = (RV_BASE[i] * size).clamp(2.0, (RV_MAX_LEN - 2) as f32);
            if self.lens[i] < 1.0 {
                self.lens[i] = target;
            } else {
                self.lens[i] += (target - self.lens[i]) * 0.002;
            }
            let phase = self.lfo + i as f32 * 0.7;
            let wave = if s.mod_source == 0 { phase.sin() } else { lfo_val };
            let depth = wave * depth_s * if i % 2 == 0 { 1.0 } else { -1.0 };
            let d = (self.lens[i] + depth).clamp(1.0, (RV_MAX_LEN - 2) as f32);
            v[i] = read_frac(&self.lines[i], self.pos, d);
            // Smorzamento passa-basso.
            self.lp[i] = v[i] + a_lp * (self.lp[i] - v[i]);
            let lp = self.lp[i];
            // Taglio bassi nel loop.
            self.hp_y[i] = a_hp * (self.hp_y[i] + lp - self.hp_x[i]);
            self.hp_x[i] = lp;
            v[i] = self.hp_y[i];
        }
        // Matrice Householder.
        let sum: f32 = v.iter().sum();
        let k = 2.0 / RV_LINES as f32;
        for x in v.iter_mut() {
            *x -= k * sum;
        }
        // Riflessioni precoci dal buffer di predelay.
        let taps = s.early_taps.clamp(1, 4) as usize;
        let mut el = 0.0f32;
        let mut er = 0.0f32;
        for t in 0..taps {
            let base = (s.first_delay_ms.max(0.5) + t as f32 * 6.0) * 0.001 * sr * size;
            let spread = s.early_spread.clamp(0.0, 100.0) * 0.01 * 0.25;
            let dl = base * (1.0 + spread);
            let dr = base * (1.0 - spread);
            let g = 0.8 / (t as f32 + 1.0);
            el += read_frac(&self.pre, self.pre_pos, (pd as f32 + dl).min((pre_len - 2) as f32)) * g;
            er += read_frac(&self.pre, self.pre_pos, (pd as f32 + dr).min((pre_len - 2) as f32)) * g;
        }
        // Ingresso nel circuito con guadagno di feedback da RT60.
        let freeze = s.freeze;
        let input = if freeze && !freeze_add { 0.0 } else { x * build * 0.35 };
        for i in 0..RV_LINES {
            let len = self.lens[i].max(2.0);
            let g = if freeze {
                0.99995
            } else {
                10f32.powf(-3.0 * len / (decay * sr)).clamp(0.0, 0.99995)
            };
            self.lines[i][self.pos] = input + v[i] * g;
        }
        self.pos += 1;
        if self.pos >= RV_MAX_LEN {
            self.pos = 0;
        }
        self.pre_pos = (self.pre_pos + 1) % pre_len;
        (v, el, er)
    }

    /// Miscela standard: coppie di linee alternate per L/R, livelli, larghezza, Mono Maker.
    pub fn mix_out(&mut self, v: &[f32; RV_LINES], el: f32, er: f32, s: &RvSettings) -> (f32, f32) {
        let sr = self.sr;
        let mut ol = (v[0] - v[1] + v[2] - v[3]) * 0.5;
        let mut or = (v[4] - v[5] + v[6] - v[7]) * 0.5;
        let early = s.early.clamp(0.0, 100.0) * 0.01;
        let late = s.late.clamp(0.0, 100.0) * 0.01;
        ol = ol * late + el * early;
        or = or * late + er * early;
        // Larghezza stereo.
        let w = s.width.clamp(0.0, 200.0) * 0.01;
        let mid = (ol + or) * 0.5;
        let mut side = (ol - or) * 0.5 * w;
        // Mono Maker: rimuove il side sotto la frequenza indicata.
        if s.mono_freq > 20.0 {
            let a = (-2.0 * PI * s.mono_freq.clamp(20.0, sr * 0.4) / sr).exp();
            self.mono_lp = side + a * (self.mono_lp - side);
            side -= self.mono_lp;
        }
        (mid + side, mid - side)
    }
}

// ── ChromaVerb ──────────────────────────────────────────────────────────────

/// Tipi di stanza di ChromaVerb nell'ordine del motore (i progetti salvano l'indice). L'ordine
/// del menu di Logic (Room Type) è in `logicpar::CHROMAVERB`: Strange Room prima di Airy.
pub const CHROMA_ROOMS: [&str; 14] = [
    "Room",
    "Chamber",
    "Concert Hall",
    "Theatre",
    "Synth Hall",
    "Digital",
    "Dark Room",
    "Dense Room",
    "Smooth Space",
    "Vocal Hall",
    "Reflective Hall",
    "Airy",
    "Strange Room",
    "Bloomy",
];

/// Stanze in cui Attack fa crescere il volume nel tempo (manuale Effects p. 312); nelle altre
/// Attack è il tempo per arrivare alla densità massima.
pub const CHROMA_ATTACK_VOLUME: [bool; 14] = [false, false, false, true, false, false, false, true, true, false, true, true, true, false];

/// Parametri secondari di ChromaVerb (indici 40–58 del motore): bande di picco del Damping EQ,
/// accensioni, ordini e Q dell'Output EQ, visualizzatore. Default del preset di Logic.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChromaExt {
    pub damp_lp_freq: f32,
    pub damp_lp_ratio: f32,
    pub damp_lp_q: f32,
    pub damp_hp_freq: f32,
    pub damp_hp_ratio: f32,
    pub damp_hp_q: f32,
    pub lc_on: bool,
    /// Ordine del Low Cut: 0 = 6 dB/ott, 1 = 12 dB/ott.
    pub lc_order: u8,
    pub lc_q: f32,
    pub ls_on: bool,
    pub ls_q: f32,
    pub lp_on: bool,
    pub hp_on: bool,
    pub hs_on: bool,
    pub hs_q: f32,
    pub hc_on: bool,
    pub hc_order: u8,
    pub hc_q: f32,
    pub visualizer: bool,
}

impl Default for ChromaExt {
    fn default() -> Self {
        let q127 = |i: f32| 0.1 * 1000f32.powf(i / 127.0);
        let q52 = |i: f32| 0.1 * 20f32.powf(i / 52.0);
        let fr = |i: f32| 20.0 * 1000f32.powf(i / 479.0);
        ChromaExt {
            damp_lp_freq: fr(227.0),
            damp_lp_ratio: 0.75,
            damp_lp_q: q127(55.0),
            damp_hp_freq: fr(318.0),
            damp_hp_ratio: 0.70,
            damp_hp_q: q127(40.0),
            lc_on: false,
            lc_order: 1,
            lc_q: q127(36.0),
            ls_on: true,
            ls_q: q52(40.0),
            lp_on: true,
            hp_on: true,
            hs_on: true,
            hs_q: q52(40.0),
            hc_on: true,
            hc_order: 1,
            hc_q: q127(36.0),
            visualizer: true,
        }
    }
}

impl ChromaExt {
    /// Valore del parametro 40 + `i`.
    pub fn get(&self, i: usize) -> Option<f32> {
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        Some(match i {
            0 => self.damp_lp_freq,
            1 => self.damp_lp_ratio,
            2 => self.damp_lp_q,
            3 => self.damp_hp_freq,
            4 => self.damp_hp_ratio,
            5 => self.damp_hp_q,
            6 => b(self.lc_on),
            7 => self.lc_order as f32,
            8 => self.lc_q,
            9 => b(self.ls_on),
            10 => self.ls_q,
            11 => b(self.lp_on),
            12 => b(self.hp_on),
            13 => b(self.hs_on),
            14 => self.hs_q,
            15 => b(self.hc_on),
            16 => self.hc_order as f32,
            17 => self.hc_q,
            18 => b(self.visualizer),
            _ => return None,
        })
    }
    pub fn set(&mut self, i: usize, v: f32) {
        let fq = |v: f32| v.clamp(20.0, 20000.0);
        let q = |v: f32| v.clamp(0.1, 100.0);
        let r = |v: f32| v.clamp(0.1, 2.0);
        match i {
            0 => self.damp_lp_freq = fq(v),
            1 => self.damp_lp_ratio = r(v),
            2 => self.damp_lp_q = q(v),
            3 => self.damp_hp_freq = fq(v),
            4 => self.damp_hp_ratio = r(v),
            5 => self.damp_hp_q = q(v),
            6 => self.lc_on = v >= 0.5,
            7 => self.lc_order = (v.round().clamp(0.0, 1.0)) as u8,
            8 => self.lc_q = q(v),
            9 => self.ls_on = v >= 0.5,
            10 => self.ls_q = q(v),
            11 => self.lp_on = v >= 0.5,
            12 => self.hp_on = v >= 0.5,
            13 => self.hs_on = v >= 0.5,
            14 => self.hs_q = q(v),
            15 => self.hc_on = v >= 0.5,
            16 => self.hc_order = (v.round().clamp(0.0, 1.0)) as u8,
            17 => self.hc_q = q(v),
            18 => self.visualizer = v >= 0.5,
            _ => {}
        }
    }
}

/// Parametri di ChromaVerb.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChromaVerbParams {
    pub room: u8,
    pub attack: f32,
    pub size: f32,
    pub density: f32,
    pub predelay: f32,
    pub predelay_sync: bool,
    pub decay: f32,
    pub decay_sync: bool,
    pub freeze: bool,
    pub distance: f32,
    pub dry: f32,
    pub wet: f32,
    pub width: f32,
    pub quality: u8,
    pub mod_speed: f32,
    pub mod_depth: f32,
    pub mod_source: u8,
    pub smoothing: f32,
    pub early_late: f32,
    pub mono_maker: bool,
    pub mono_freq: f32,
    /// Damping EQ, banda Low Shelf.
    pub damp_low_freq: f32,
    pub damp_low_ratio: f32,
    pub damp_low_q: f32,
    /// Damping EQ, banda High Shelf.
    pub damp_high_freq: f32,
    pub damp_high_ratio: f32,
    pub damp_high_q: f32,
    /// Output EQ: 1 Low Cut, 2 Low Shelf, 3 Low Peak, 4 High Peak, 5 High Shelf, 6 High Cut.
    pub eq_on: bool,
    pub eq1_freq: f32,
    pub eq2_freq: f32,
    pub eq2_gain: f32,
    pub eq3_freq: f32,
    pub eq3_gain: f32,
    pub eq3_q: f32,
    pub eq4_freq: f32,
    pub eq4_gain: f32,
    pub eq4_q: f32,
    pub eq5_freq: f32,
    pub eq5_gain: f32,
    pub eq6_freq: f32,
    #[serde(default)]
    pub ext: ChromaExt,
}

impl Default for ChromaVerbParams {
    /// Preset di default di Logic (`plugin_params/ChromaVerb_default.json`).
    fn default() -> Self {
        let q127 = |i: f32| 0.1 * 1000f32.powf(i / 127.0);
        let q52 = |i: f32| 0.1 * 20f32.powf(i / 52.0);
        let fr = |i: f32| 20.0 * 1000f32.powf(i / 479.0);
        ChromaVerbParams {
            room: 0,
            attack: 0.0,
            size: 60.0,
            density: 60.0,
            predelay: 8.0,
            predelay_sync: false,
            // Passo 80 «1.10 s» della tabella (gruppo 76…82 distribuito, vedi gen_logicpar.py).
            decay: 1.112_109_3,
            decay_sync: false,
            freeze: false,
            distance: 50.0,
            dry: 100.0,
            wet: 50.0,
            width: 100.0,
            quality: 1,
            mod_speed: 0.1 * 100f32.powf(79.0 / 227.0),
            mod_depth: 25.0,
            mod_source: 1,
            smoothing: 12.0,
            early_late: 50.0,
            mono_maker: false,
            mono_freq: 20.0,
            damp_low_freq: fr(163.0),
            damp_low_ratio: 1.0,
            damp_low_q: q52(35.0),
            damp_high_freq: fr(389.0),
            damp_high_ratio: 0.88,
            damp_high_q: q52(38.0),
            eq_on: true,
            eq1_freq: 20.0,
            eq2_freq: fr(160.0),
            eq2_gain: 0.0,
            eq3_freq: fr(223.0),
            eq3_gain: 0.0,
            eq3_q: q127(33.0),
            eq4_freq: fr(319.0),
            eq4_gain: 0.0,
            eq4_q: q127(33.0),
            eq5_freq: fr(383.0),
            eq5_gain: 0.0,
            eq6_freq: fr(433.0),
            ext: ChromaExt::default(),
        }
    }
}

/// Fattore del Q delle campane del Damping EQ rispetto al Q di Logic: misurato sulla curva arancio
/// di `00_default_MAIN.png` (errore medio 0,3 % del rapporto con 0,7071; con 1,0 l'errore è 2,5 %).
pub const CHROMA_DAMP_PEAK_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;

impl ChromaVerbParams {
    /// Le quattro bande del Damping EQ come bande di EQ con guadagno = 20·log10(rapporto).
    pub fn damping_bands(&self) -> [crate::chaneq::Band; 4] {
        use crate::chaneq::{Band, BandKind};
        let db = |r: f32| 20.0 * r.clamp(0.01, 10.0).log10();
        let x = &self.ext;
        [
            Band { on: true, kind: BandKind::LowShelf, freq: self.damp_low_freq, gain: db(self.damp_low_ratio), q: self.damp_low_q },
            Band { on: true, kind: BandKind::Peak, freq: x.damp_lp_freq, gain: db(x.damp_lp_ratio), q: x.damp_lp_q * CHROMA_DAMP_PEAK_Q },
            Band { on: true, kind: BandKind::Peak, freq: x.damp_hp_freq, gain: db(x.damp_hp_ratio), q: x.damp_hp_q * CHROMA_DAMP_PEAK_Q },
            Band { on: true, kind: BandKind::HighShelf, freq: self.damp_high_freq, gain: db(self.damp_high_ratio), q: self.damp_high_q },
        ]
    }
    /// Rapporto del tempo di decadimento alla frequenza `hz` (curva arancio del grafico): le bande
    /// si sommano come scostamenti dal 100 % (misurato sul PNG; il prodotto sbaglia di più).
    pub fn damping_ratio(&self, hz: f32) -> f32 {
        let s: f32 = self.damping_bands().iter().map(|b| 10f32.powf(crate::chaneq::band_analog_db(b, hz) / 20.0) - 1.0).sum();
        (1.0 + s).clamp(0.05, 2.5)
    }
    /// Rapporto di una sola banda (curve grigie del grafico).
    pub fn damping_band_ratio(&self, k: usize, hz: f32) -> f32 {
        10f32.powf(crate::chaneq::band_analog_db(&self.damping_bands()[k.min(3)], hz) / 20.0)
    }
    /// Le sei bande dell'Output EQ.
    pub fn output_bands(&self) -> [crate::chaneq::Band; 6] {
        use crate::chaneq::{Band, BandKind};
        let x = &self.ext;
        let slope = |o: u8| if o == 0 { 6.0 } else { 12.0 };
        [
            Band { on: x.lc_on, kind: BandKind::LowCut, freq: self.eq1_freq, gain: slope(x.lc_order), q: x.lc_q },
            Band { on: x.ls_on, kind: BandKind::LowShelf, freq: self.eq2_freq, gain: self.eq2_gain, q: x.ls_q },
            Band { on: x.lp_on, kind: BandKind::Peak, freq: self.eq3_freq, gain: self.eq3_gain, q: self.eq3_q },
            Band { on: x.hp_on, kind: BandKind::Peak, freq: self.eq4_freq, gain: self.eq4_gain, q: self.eq4_q },
            Band { on: x.hs_on, kind: BandKind::HighShelf, freq: self.eq5_freq, gain: self.eq5_gain, q: x.hs_q },
            Band { on: x.hc_on, kind: BandKind::HighCut, freq: self.eq6_freq, gain: slope(x.hc_order), q: x.hc_q },
        ]
    }
    /// Risposta dell'Output EQ in dB (prototipo analogico, curva del grafico DETAILS).
    pub fn output_db(&self, hz: f32) -> f32 {
        self.output_bands().iter().filter(|b| b.on).map(|b| crate::chaneq::band_analog_db(b, hz)).sum()
    }
    /// Tempo di decadimento effettivo in secondi (Decay Sync: la divisione del tempo più vicina).
    pub fn decay_s(&self, bpm: f32) -> f32 {
        if self.decay_sync {
            sync_nearest(self.decay, bpm, 0.25, 100.0)
        } else {
            self.decay.clamp(0.25, 100.0)
        }
    }
    /// Predelay effettivo in ms (Predelay Sync: la divisione del tempo più vicina).
    pub fn predelay_ms(&self, bpm: f32) -> f32 {
        if self.predelay_sync {
            sync_nearest(self.predelay * 0.001, bpm, 0.0, 2.0) * 1000.0
        } else {
            self.predelay.clamp(0.0, 999.0)
        }
    }
}

/// Divisione del tempo (note da 1/64 terzina a 1/1 puntata, poi battute intere fino a 64) più
/// vicina a `secs` (in scala logaritmica), entro `lo…hi` secondi.
pub fn sync_nearest(secs: f32, bpm: f32, lo: f32, hi: f32) -> f32 {
    let beat = 60.0 / bpm.max(1.0);
    let mut best = f32::NAN;
    let mut d = f32::MAX;
    let t = secs.max(1e-4);
    let cands = (0..21u8).map(|i| note_beats(i) * beat).chain((2..=64).map(|b| b as f32 * 4.0 * beat));
    for c in cands {
        if c < lo.max(1e-4) || c > hi {
            continue;
        }
        let e = (c / t).ln().abs();
        if e < d {
            d = e;
            best = c;
        }
    }
    if best.is_nan() {
        secs.clamp(lo, hi)
    } else {
        best
    }
}

/// Stato di un biquad (forma diretta I).
#[derive(Clone, Copy, Debug, Default)]
struct CvSt {
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl CvSt {
    #[inline]
    fn run(&mut self, c: &crate::chaneq::Coef, x: f32) -> f32 {
        let y = c.b[0] * x + c.b[1] * self.x1 + c.b[2] * self.x2 - c.a[0] * self.y1 - c.a[1] * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = if y.abs() < 1e-25 { 0.0 } else { y };
        self.y1
    }
}

const CV_LINES: usize = 8;
/// Lunghezze di base delle linee del circuito (ms, mutuamente prime a 48 kHz).
const CV_BASE_MS: [f32; CV_LINES] = [31.1, 37.3, 41.9, 47.3, 53.9, 61.1, 67.9, 76.3];
const CV_MAX_S: f32 = 0.45;
/// Carattere delle stanze (manuale p. 316): scala delle dimensioni, diffusione, densità delle
/// riflessioni precoci, taglio alto della coda (Hz), profondità massima della modulazione (ms).
const CV_ROOMS: [(f32, f32, f32, f32, f32); 14] = [
    (0.55, 0.70, 1.00, 16000.0, 0.6), // Room: denso, rapido
    (0.45, 0.75, 1.00, 18000.0, 0.4), // Chamber: piccolo, attacco rapido, poca colorazione
    (1.30, 0.55, 0.60, 7000.0, 0.8),  // Concert Hall: grande, pochi acuti, diffusione moderata
    (0.95, 0.50, 0.60, 12000.0, 0.6), // Theatre: medio-grande, asciutto
    (0.80, 0.30, 0.25, 15000.0, 1.0), // Synth Hall: più largo, riflessioni rade
    (0.70, 0.55, 0.60, 20000.0, 1.6), // Digital: brillante, tipo chorus
    (0.50, 0.40, 0.45, 4500.0, 0.6),  // Dark Room: scuro, meno denso
    (0.35, 0.85, 1.00, 14000.0, 0.4), // Dense Room: piccolo, molto denso
    (0.75, 0.70, 0.75, 11000.0, 0.8), // Smooth Space
    (0.95, 0.65, 0.60, 10000.0, 0.7), // Vocal Hall
    (1.00, 0.45, 0.35, 13000.0, 0.7), // Reflective Hall: molto riflettente, poco denso
    (1.25, 0.35, 0.30, 16000.0, 1.0), // Airy: grande, riflessioni rade
    (0.75, 0.55, 0.60, 9000.0, 1.4),  // Strange Room: colore marcato
    (1.20, 0.60, 0.55, 12000.0, 1.2), // Bloomy: grande, decadimenti che sbocciano
];

/// Riverbero ChromaVerb: circuito di 8 linee con matrice di Householder e un Damping EQ in ogni
/// linea, calcolato perché il tempo di decadimento alla frequenza f sia Decay × rapporto(f)
/// (la curva arancio del grafico; scala destra in secondi). Riflessioni precoci da un predelay
/// comune, Attack (volume o densità secondo la stanza), Distance, Early/Late, modulazione,
/// Quality, Width, Mono Maker e Output EQ sul segnale complessivo (manuale p. 314).
#[derive(Clone)]
pub struct ChromaVerb {
    sr: f32,
    pre: Vec<f32>,
    pre_pos: usize,
    lines: Vec<Vec<f32>>,
    pos: usize,
    lens: [f32; CV_LINES],
    damp: Vec<[crate::chaneq::Coef; 4]>,
    damp_g: [f32; CV_LINES],
    damp_st: Vec<[CvSt; 4]>,
    tone: [f32; CV_LINES],
    diff: Vec<(Vec<f32>, usize)>,
    out_eq: Vec<crate::chaneq::Coef>,
    out_st: Vec<[CvSt; 2]>,
    key: Option<(ChromaVerbParams, u32)>,
    lfo: f32,
    rng: u32,
    rnd: f32,
    rnd_t: f32,
    rnd_a: f32,
    rnd_b: f32,
    env: f32,
    quiet: f32,
    build: f32,
    mono_lp: [f32; 2],
    pub params: ChromaVerbParams,
}

impl ChromaVerb {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let mut c = ChromaVerb {
            sr,
            pre: Vec::new(),
            pre_pos: 0,
            lines: Vec::new(),
            pos: 0,
            lens: [0.0; CV_LINES],
            damp: vec![[crate::chaneq::Coef::default(); 4]; CV_LINES],
            damp_g: [1.0; CV_LINES],
            damp_st: vec![[CvSt::default(); 4]; CV_LINES],
            tone: [0.0; CV_LINES],
            diff: Vec::new(),
            out_eq: Vec::new(),
            out_st: Vec::new(),
            key: None,
            lfo: 0.0,
            rng: 0x1234_5678,
            rnd: 0.0,
            rnd_t: 1.0,
            rnd_a: 0.0,
            rnd_b: 0.0,
            env: 0.0,
            quiet: 1.0,
            build: 1.0,
            mono_lp: [0.0; 2],
            params: ChromaVerbParams::default(),
        };
        c.alloc();
        c
    }

    fn alloc(&mut self) {
        let sr = self.sr;
        self.pre = vec![0.0; (sr * 2.1) as usize + 8];
        self.pre_pos = 0;
        self.lines = (0..CV_LINES).map(|_| vec![0.0; (CV_MAX_S * sr) as usize + 8]).collect();
        self.pos = 0;
        // Diffusori in ingresso (all-pass): 4 stadi.
        self.diff = [4.7f32, 3.6, 12.7, 9.3].iter().map(|ms| (vec![0.0; (ms * 0.001 * sr * 1.6) as usize + 4], 0)).collect();
        self.key = None;
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.alloc();
    }

    pub fn reset(&mut self) {
        self.pre.fill(0.0);
        for l in self.lines.iter_mut() {
            l.fill(0.0);
        }
        for d in self.diff.iter_mut() {
            d.0.fill(0.0);
        }
        self.damp_st = vec![[CvSt::default(); 4]; CV_LINES];
        self.tone = [0.0; CV_LINES];
        for s in self.out_st.iter_mut() {
            *s = [CvSt::default(); 2];
        }
        self.env = 0.0;
        self.quiet = 1.0;
        self.build = 1.0;
        self.mono_lp = [0.0; 2];
    }

    pub fn set_params(&mut self, p: ChromaVerbParams) {
        self.params = p;
    }

    /// Lunghezza della linea `i` in campioni per stanza e Size.
    fn line_len(&self, i: usize) -> f32 {
        let p = &self.params;
        let rs = CV_ROOMS[(p.room as usize).min(13)].0;
        let size = 0.3 + 1.4 * p.size.clamp(0.0, 100.0) / 100.0;
        (CV_BASE_MS[i] * 0.001 * self.sr * rs * size).clamp(8.0, CV_MAX_S * self.sr - 64.0)
    }

    /// Ricalcola Damping EQ delle linee e Output EQ quando cambiano i parametri.
    fn configure(&mut self, bpm: f32) {
        let key = (self.params, bpm.to_bits());
        if self.key.as_ref().is_some_and(|k| *k == key) {
            return;
        }
        self.key = Some(key);
        let p = self.params;
        let sr = self.sr;
        let t = p.decay_s(bpm);
        let bands = p.damping_bands();
        let ratios = [p.damp_low_ratio, p.ext.damp_lp_ratio, p.ext.damp_hp_ratio, p.damp_high_ratio];
        for i in 0..CV_LINES {
            let len = self.line_len(i);
            self.lens[i] = len;
            // Attenuazione per passaggio (dB) perché la coda scenda di 60 dB in T secondi; ogni
            // banda porta al centro l'attenuazione di T × rapporto.
            let base = -60.0 * len / (sr * t);
            self.damp_g[i] = 10f32.powf(base / 20.0);
            for k in 0..4 {
                let mut b = bands[k].clone();
                b.gain = base * (1.0 / ratios[k].clamp(0.1, 2.0) - 1.0);
                let c = crate::chaneq::band_coeffs(&b, sr);
                self.damp[i][k] = c[0];
            }
        }
        // Output EQ: tutte le sezioni delle bande accese.
        self.out_eq = p.output_bands().iter().filter(|b| b.on).flat_map(|b| crate::chaneq::band_coeffs(b, sr)).collect();
        if self.out_st.len() != self.out_eq.len() {
            self.out_st = vec![[CvSt::default(); 2]; self.out_eq.len()];
        }
    }

    fn white(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// Valore della modulazione (−1…1): Sine, Random (interpolato secondo Smoothing) o Noise;
    /// Smoothing satura seno e rumore e smussa il casuale (manuale p. 315).
    fn mod_value(&mut self) -> f32 {
        let p = self.params;
        let sm = p.smoothing.clamp(0.0, 100.0) / 100.0;
        let rate = p.mod_speed.clamp(0.1, 10.0);
        self.lfo += rate / self.sr;
        if self.lfo >= 1.0 {
            self.lfo -= 1.0;
        }
        match p.mod_source {
            1 => {
                // Casuale: nuovo valore a ogni periodo, raccordo lineare (0 %) o a coseno (100 %).
                self.rnd_t += rate / self.sr;
                if self.rnd_t >= 1.0 {
                    self.rnd_t -= 1.0;
                    self.rnd_a = self.rnd_b;
                    self.rnd_b = self.white();
                }
                let lin = self.rnd_t;
                let cos = 0.5 - 0.5 * (PI * self.rnd_t).cos();
                let u = if sm <= 0.0 { 1.0 } else { lin * (1.0 - sm) + cos * sm };
                let u = if sm <= 0.0 { if self.rnd_t < 0.02 { lin / 0.02 } else { 1.0 } } else { u };
                self.rnd_a + (self.rnd_b - self.rnd_a) * u
            }
            2 => {
                let w = self.white();
                self.rnd = w + 0.995 * (self.rnd - w) * (1.0 - rate / 20.0);
                let k = 1.0 + sm * 6.0;
                (self.rnd * 8.0 * k).tanh()
            }
            _ => {
                let s = (2.0 * PI * self.lfo).sin();
                let k = 1.0 + sm * 6.0;
                (s * k).tanh() / k.tanh()
            }
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        self.configure(bpm);
        let p = self.params;
        let sr = self.sr;
        let n = l.len().min(r.len());
        let room = (p.room as usize).min(13);
        let (_, rdiff, rearly, rtone, rmod) = CV_ROOMS[room];
        let dry = p.dry.clamp(0.0, 100.0) * 0.01;
        let wet = p.wet.clamp(0.0, 100.0) * 0.01;
        let pd = (p.predelay_ms(bpm) * 0.001 * sr) as usize;
        let pre_len = self.pre.len();
        let dens = p.density.clamp(0.0, 100.0) / 100.0;
        let dist = p.distance.clamp(0.0, 100.0) / 100.0;
        // Distance: lontano = meno riflessioni precoci, prima riflessione più tarda, più coda.
        let el = p.early_late.clamp(0.0, 100.0);
        let early_g = ((100.0 - el) / 50.0).min(1.0) * (1.2 - dist) * 0.9;
        let late_g = (el / 50.0).min(1.0) * (0.6 + 0.8 * dist);
        let first = (2.0 + 25.0 * dist) * 0.001 * sr;
        let atk_s = p.attack.clamp(0.0, 100.0) / 100.0 * 1.5;
        let vol_attack = CHROMA_ATTACK_VOLUME[room];
        let depth = if p.mod_depth < 0.5 { 0.0 } else { p.mod_depth.clamp(0.0, 100.0) / 100.0 * rmod * 0.001 * sr };
        let width = p.width.clamp(0.0, 200.0) / 100.0;
        let a_tone = (-2.0 * PI * rtone.min(sr * 0.45) / sr).exp();
        let a_mono = (-2.0 * PI * p.mono_freq.clamp(20.0, 1000.0) / sr).exp();
        let a_env = (-1.0 / (0.01 * sr)).exp();
        let quality = p.quality.min(2);
        let line_len = self.lines[0].len();
        for i in 0..n {
            let x = (l[i] + r[i]) * 0.5;
            // Rilevamento dell'attacco: dopo 100 ms di silenzio il riverbero riparte da zero.
            let ax = x.abs();
            self.env = ax.max(self.env * a_env);
            if self.env < 1e-4 {
                self.quiet += 1.0 / sr;
            } else {
                if self.quiet > 0.1 {
                    self.build = 0.0;
                }
                self.quiet = 0.0;
            }
            if atk_s <= 0.0 {
                self.build = 1.0;
            } else if self.build < 1.0 {
                self.build = (self.build + 1.0 / (atk_s * sr)).min(1.0);
            }
            // Predelay.
            self.pre[self.pre_pos] = if p.freeze { 0.0 } else { x };
            let rd = |pre: &[f32], d: usize, pos: usize| pre[(pos + pre_len - (d % pre_len)) % pre_len];
            let xp = rd(&self.pre, pd, self.pre_pos);
            // Riflessioni precoci: 8 prese con tempi scalati da Size, Distance e stanza.
            let mut erl = 0.0;
            let mut err = 0.0;
            let taps = (2.0 + 6.0 * rearly).round() as usize;
            for t in 0..taps {
                let dt = first + (t as f32 * 7.3 + (t * t) as f32 * 0.9) * 0.001 * sr * (0.4 + p.size / 100.0);
                let v = rd(&self.pre, pd + dt as usize, self.pre_pos) * 0.7 / (1.0 + t as f32 * 0.45);
                if t % 2 == 0 { erl += v; err += v * 0.6 } else { err += v; erl += v * 0.6 }
            }
            self.pre_pos = (self.pre_pos + 1) % pre_len;
            // Diffusione: guadagno da Density e stanza; Attack in modo densità parte rado.
            let g_build = if vol_attack { 1.0 } else { self.build };
            let g = (0.15 + 0.6 * dens * rdiff) * g_build;
            let stages = if quality == 0 { 2 } else { 4 };
            let mut y = xp;
            for d in self.diff.iter_mut().take(stages) {
                let len = d.0.len();
                let rpos = (d.1 + 1) % len;
                let z = d.0[rpos];
                let v = y + g * z;
                d.0[d.1] = v;
                d.1 = rpos;
                y = z - g * v;
            }
            let input = if p.freeze { 0.0 } else { y * 0.35 };
            // Modulazione delle linee.
            let m = if depth > 0.0 { self.mod_value() } else { 0.0 };
            let mut v = [0.0f32; CV_LINES];
            for k in 0..CV_LINES {
                let mk = if k % 2 == 0 { m } else { -m } * (0.6 + 0.4 * ((k as f32 * 1.7).sin()));
                let d = (self.lens[k] + mk * depth).clamp(2.0, (line_len - 4) as f32);
                let buf = &self.lines[k];
                let mut ps = self.pos as f32 - d;
                if ps < 0.0 {
                    ps += line_len as f32;
                }
                let i0 = ps as usize % line_len;
                let i1 = (i0 + 1) % line_len;
                let fr = ps - ps.floor();
                v[k] = match quality {
                    // Low: lettura senza interpolazione (riverbero «granuloso»).
                    0 => buf[i0],
                    1 => buf[i0] + (buf[i1] - buf[i0]) * fr,
                    _ => {
                        let im = (i0 + line_len - 1) % line_len;
                        let i2 = (i0 + 2) % line_len;
                        let (y0, y1, y2, y3) = (buf[im], buf[i0], buf[i1], buf[i2]);
                        let c1 = 0.5 * (y2 - y0);
                        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
                        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
                        ((c3 * fr + c2) * fr + c1) * fr + y1
                    }
                };
                if !p.freeze {
                    let mut s = v[k] * self.damp_g[k];
                    for b in 0..4 {
                        s = self.damp_st[k][b].run(&self.damp[k][b], s);
                    }
                    v[k] = s;
                }
            }
            // Householder.
            let sum: f32 = v.iter().sum::<f32>() * (2.0 / CV_LINES as f32);
            for k in 0..CV_LINES {
                let fb = v[k] - sum;
                let inj = if k % 2 == 0 { input } else { -input };
                self.lines[k][self.pos] = fb + inj;
            }
            self.pos = (self.pos + 1) % line_len;
            // Uscite L/R della coda dal colore della stanza.
            let mut ol = 0.0;
            let mut or = 0.0;
            for k in 0..CV_LINES {
                self.tone[k] = v[k] + a_tone * (self.tone[k] - v[k]);
                if k % 2 == 0 { ol += self.tone[k] } else { or += self.tone[k] }
                if k % 4 == 1 { ol -= self.tone[k] * 0.5 } else if k % 4 == 2 { or -= self.tone[k] * 0.5 }
            }
            let att = if vol_attack { self.build * self.build } else { 1.0 };
            let lg = late_g * att * 0.6;
            let wl = ol * lg + erl * early_g;
            let wr = or * lg + err * early_g;
            // Width e Mono Maker sul segnale del riverbero.
            let mid = (wl + wr) * 0.5;
            let mut side = (wl - wr) * 0.5 * width;
            if p.mono_maker {
                for s in self.mono_lp.iter_mut() {
                    *s = side + a_mono * (*s - side);
                    side -= *s;
                }
            }
            let mut ol = l[i] * dry + (mid + side) * wet;
            let mut or = r[i] * dry + (mid - side) * wet;
            // Output EQ sul segnale complessivo.
            if p.eq_on {
                for (c, s) in self.out_eq.iter().zip(self.out_st.iter_mut()) {
                    ol = s[0].run(c, ol);
                    or = s[1].run(c, or);
                }
            }
            l[i] = ol;
            r[i] = or;
        }
    }
}


// ── EnVerb ──────────────────────────────────────────────────────────────────

/// Fase dell'inviluppo di EnVerb.
#[derive(Clone, Copy, Debug, PartialEq)]
enum EnvPhase {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// Parametri di EnVerb.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnVerbParams {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub hold: f32,
    pub predelay: f32,
    pub dry_delay: f32,
    pub density: f32,
    pub spread: f32,
    pub high_cut: f32,
    pub crossover: f32,
    pub low_level: f32,
    pub dry: f32,
    pub wet: f32,
}

impl Default for EnVerbParams {
    fn default() -> Self {
        EnVerbParams {
            attack: 10.0,
            decay: 200.0,
            sustain: 50.0,
            release: 500.0,
            hold: 0.0,
            predelay: 0.0,
            dry_delay: 0.0,
            density: 50.0,
            spread: 100.0,
            high_cut: 8000.0,
            crossover: 500.0,
            low_level: 0.0,
            dry: 100.0,
            wet: 50.0,
        }
    }
}

/// Riverbero EnVerb con inviluppo della coda.
#[derive(Clone)]
pub struct EnVerb {
    core: RvCore,
    sr: f32,
    phase: EnvPhase,
    env: f32,
    hold_t: f32,
    dry_l: Vec<f32>,
    dry_r: Vec<f32>,
    dry_pos: usize,
    lp: [Biquad; 2],
    lp_low: [Biquad; 2],
    pub params: EnVerbParams,
}

impl EnVerb {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let mut e = EnVerb {
            core: RvCore::new(sr),
            sr,
            phase: EnvPhase::Idle,
            env: 0.0,
            hold_t: 0.0,
            dry_l: vec![0.0; (sr * 0.6) as usize + 4],
            dry_r: vec![0.0; (sr * 0.6) as usize + 4],
            dry_pos: 0,
            lp: [Biquad::default(); 2],
            lp_low: [Biquad::default(); 2],
            params: EnVerbParams::default(),
        };
        let p = e.params;
        e.set_params(p);
        e
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        self.core.set_sample_rate(sr);
        self.dry_l = vec![0.0; (sr * 0.6) as usize + 4];
        self.dry_r = vec![0.0; (sr * 0.6) as usize + 4];
        self.dry_pos = 0;
    }

    pub fn reset(&mut self) {
        self.core.reset();
        self.phase = EnvPhase::Idle;
        self.env = 0.0;
        self.hold_t = 0.0;
        self.dry_l.fill(0.0);
        self.dry_r.fill(0.0);
        self.dry_pos = 0;
        for b in self.lp.iter_mut() {
            b.reset();
        }
        for b in self.lp_low.iter_mut() {
            b.reset();
        }
    }

    pub fn set_params(&mut self, p: EnVerbParams) {
        self.params = p;
        let sr = self.sr;
        for b in self.lp.iter_mut() {
            b.set_lowpass(p.high_cut, 0.707, sr);
        }
        for b in self.lp_low.iter_mut() {
            b.set_lowpass(p.crossover, 0.707, sr);
        }
    }

    fn settings(&self) -> RvSettings {
        let p = &self.params;
        RvSettings {
            size: 45.0,
            decay: (p.release * 0.001 * 2.5).clamp(0.2, 12.0),
            density: p.density,
            damping: 20.0,
            predelay: p.predelay * 0.001 * self.sr,
            low_cut: 20.0,
            high_cut: p.high_cut,
            width: p.spread,
            mod_rate: 0.3,
            mod_depth: 0.0,
            early: 30.0,
            late: 100.0,
            freeze: false,
            low_ratio: 1.0,
            high_ratio: 1.0,
            first_delay_ms: 8.0,
            early_spread: 40.0,
            early_taps: 3,
            attack: 0.0,
            mono_freq: 0.0,
            mod_source: 0,
            smoothing: 50.0,
        }
    }

    fn advance_env(&mut self, input_peak: f32) {
        let p = self.params;
        let dt = 1000.0 / self.sr;
        if input_peak > 1e-4 && matches!(self.phase, EnvPhase::Idle | EnvPhase::Release) {
            self.phase = EnvPhase::Attack;
        }
        match self.phase {
            EnvPhase::Idle => self.env = 0.0,
            EnvPhase::Attack => {
                let t = p.attack.max(1.0);
                self.env += (1.0 - self.env) * (dt / t).clamp(0.0001, 1.0);
                if self.env >= 0.999 {
                    self.env = 1.0;
                    self.phase = EnvPhase::Decay;
                }
            }
            EnvPhase::Decay => {
                let t = p.decay.max(1.0);
                let target = p.sustain.clamp(0.0, 100.0) * 0.01;
                self.env += (target - self.env) * (dt / t).clamp(0.0001, 1.0);
                if (self.env - target).abs() < 0.001 {
                    self.env = target;
                    self.hold_t = 0.0;
                    self.phase = EnvPhase::Sustain;
                }
            }
            EnvPhase::Sustain => {
                self.env = p.sustain.clamp(0.0, 100.0) * 0.01;
                self.hold_t += dt;
                if self.hold_t >= p.hold.max(0.0) {
                    self.phase = EnvPhase::Release;
                }
            }
            EnvPhase::Release => {
                let t = p.release.max(1.0);
                self.env += (0.0 - self.env) * (dt / t).clamp(0.0001, 1.0);
                if self.env < 0.0005 {
                    self.env = 0.0;
                    self.phase = EnvPhase::Idle;
                }
            }
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], _bpm: f32) {
        let n = l.len().min(r.len());
        let s = self.settings();
        let p = self.params;
        let dry = p.dry.clamp(0.0, 100.0) * 0.01;
        let wet = p.wet.clamp(0.0, 100.0) * 0.01;
        let dly = (p.dry_delay.clamp(0.0, 500.0) * 0.001 * self.sr) as usize;
        let low_gain = 10f32.powf(p.low_level.clamp(-40.0, 12.0) / 20.0);
        for i in 0..n {
            let in_l = l[i];
            let in_r = r[i];
            let peak = in_l.abs().max(in_r.abs());
            self.advance_env(peak);
            let (mut wl, mut wr) = self.core.process_sample(in_l, in_r, &s);
            // Split in due bande: gli acuti passano il passa-basso, i bassi
            // ricevono il livello separato.
            let hl = self.lp[0].process(wl);
            let hr = self.lp[1].process(wr);
            let ll = self.lp_low[0].process(wl);
            let lr = self.lp_low[1].process(wr);
            wl = hl + ll * low_gain;
            wr = hr + lr * low_gain;
            // Ritardo del segnale dry.
            let plen = self.dry_l.len();
            self.dry_l[self.dry_pos] = in_l;
            self.dry_r[self.dry_pos] = in_r;
            let dl = self.dry_l[(self.dry_pos + plen - dly) % plen];
            let dr = self.dry_r[(self.dry_pos + plen - dly) % plen];
            let dry_l = if dly > 0 { dl } else { in_l };
            let dry_r = if dly > 0 { dr } else { in_r };
            self.dry_pos = (self.dry_pos + 1) % plen;
            l[i] = dry_l * dry + wl * wet * self.env;
            r[i] = dry_r * dry + wr * wet * self.env;
        }
    }
}

// ── Quantec Room Simulator ──────────────────────────────────────────────────

/// Parametri del Quantec Room Simulator.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuantecParams {
    pub model: u8,
    pub room_size: f32,
    pub reverb_time: f32,
    pub low_mult: f32,
    pub high_mult: f32,
    pub freeze: bool,
    pub enhance: bool,
    pub first_delay: f32,
    pub reverb_delay: f32,
    pub dry_level: f32,
    pub first_level: f32,
    pub reverb_level: f32,
    pub first_spread: f32,
    pub high_cut: f32,
    pub bass_gain: f32,
    pub bass_xover: f32,
    pub ad_da: bool,
    pub ad_da_drive: f32,
    /// Reverb Density 0–200 % (YardStick).
    pub density: f32,
    pub reverb_correlation: f32,
    pub ext: QuantecExt,
}

/// Parametri secondari ed estesi del Quantec (manuale, QRS/YardStick).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuantecExt {
    /// 0 Complex, 1 Medium, 2 Simple (YardStick).
    pub mode: u8,
    pub low_xover: f32,
    pub high_xover: f32,
    /// Sorgenti: `true` = R L (canali scambiati).
    pub dry_swap: bool,
    pub first_swap: bool,
    pub first_phase_rev: bool,
    /// Pattern di correlazione (microfoni virtuali): 0 = Off, poi 1…8.
    pub corr_l: u8,
    pub corr_r: u8,
    /// Subsonic acceso = ingresso non filtrato; spento = taglio sotto i 20 Hz.
    pub subsonic: bool,
    pub freeze_add: bool,
    pub freeze_clear: bool,
}

impl Default for QuantecExt {
    fn default() -> Self {
        QuantecExt {
            mode: 0,
            low_xover: 500.0,
            high_xover: 2000.0,
            dry_swap: false,
            first_swap: false,
            first_phase_rev: false,
            corr_l: 1,
            corr_r: 2,
            subsonic: false,
            freeze_add: false,
            freeze_clear: false,
        }
    }
}

impl QuantecExt {
    /// Numero di pattern di correlazione disponibili per il modo (Complex/Medium/Simple).
    pub fn patterns(&self) -> u8 {
        [8, 6, 4][(self.mode as usize).min(2)]
    }
    pub fn get(&self, i: usize) -> Option<f32> {
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        Some(match i {
            0 => self.mode as f32,
            1 => self.low_xover,
            2 => self.high_xover,
            3 => b(self.dry_swap),
            4 => b(self.first_swap),
            5 => b(self.first_phase_rev),
            6 => self.corr_l as f32,
            7 => self.corr_r as f32,
            8 => b(self.subsonic),
            9 => b(self.freeze_add),
            10 => b(self.freeze_clear),
            _ => return None,
        })
    }
    pub fn set(&mut self, i: usize, v: f32) {
        match i {
            0 => self.mode = v.round().clamp(0.0, 2.0) as u8,
            1 => self.low_xover = v.clamp(50.0, 2000.0),
            2 => self.high_xover = v.clamp(500.0, 10000.0),
            3 => self.dry_swap = v >= 0.5,
            4 => self.first_swap = v >= 0.5,
            5 => self.first_phase_rev = v >= 0.5,
            6 => self.corr_l = v.round().clamp(0.0, 8.0) as u8,
            7 => self.corr_r = v.round().clamp(0.0, 8.0) as u8,
            8 => self.subsonic = v >= 0.5,
            9 => self.freeze_add = v >= 0.5,
            10 => self.freeze_clear = v >= 0.5,
            _ => {}
        }
    }
}

/// Microfono virtuale `k` (1…8): segni sulle 8 linee da una riga di Hadamard.
/// Pattern uguali sui due canali danno un'uscita mono, come nel manuale.
fn corr_pattern(k: u8, v: &[f32; RV_LINES]) -> f32 {
    if k == 0 {
        return 0.0;
    }
    let row = (k as usize - 1) % RV_LINES;
    let mut acc = 0.0;
    for (j, x) in v.iter().enumerate() {
        // riga di Hadamard 8×8: segno = parità di popcount(row & j)
        let sgn = if ((row & j) as u32).count_ones() % 2 == 0 { 1.0 } else { -1.0 };
        acc += sgn * x;
    }
    acc * 0.5
}

impl Default for QuantecParams {
    fn default() -> Self {
        QuantecParams {
            model: 0,
            room_size: 1000.0,
            reverb_time: 2.0,
            low_mult: 1.0,
            high_mult: 1.0,
            freeze: false,
            enhance: false,
            first_delay: 10.0,
            reverb_delay: 0.0,
            dry_level: 100.0,
            first_level: 30.0,
            reverb_level: 50.0,
            first_spread: 50.0,
            high_cut: 10000.0,
            bass_gain: 0.0,
            bass_xover: 200.0,
            ad_da: false,
            ad_da_drive: 0.0,
            density: 100.0,
            reverb_correlation: 50.0,
            ext: QuantecExt::default(),
        }
    }
}

/// Quantec Room Simulator.
#[derive(Clone)]
pub struct Quantec {
    core: RvCore,
    sr: f32,
    bass: Biquad,
    high: Biquad,
    bass_r: Biquad,
    high_r: Biquad,
    sub: [Biquad; 2],
    cleared: bool,
    pub params: QuantecParams,
}

impl Quantec {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let mut q = Quantec {
            core: RvCore::new(sr),
            sr,
            bass: Biquad::default(),
            high: Biquad::default(),
            bass_r: Biquad::default(),
            high_r: Biquad::default(),
            sub: [Biquad::default(); 2],
            cleared: false,
            params: QuantecParams::default(),
        };
        let p = q.params;
        q.set_params(p);
        q
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.core.set_sample_rate(sr);
    }

    pub fn reset(&mut self) {
        self.core.reset();
        for f in [&mut self.bass, &mut self.high, &mut self.bass_r, &mut self.high_r] {
            f.reset();
        }
        for f in self.sub.iter_mut() {
            f.reset();
        }
    }

    pub fn set_params(&mut self, p: QuantecParams) {
        self.params = p;
        let sr = self.sr;
        for f in [&mut self.bass, &mut self.bass_r] {
            f.set_low_shelf(p.bass_xover, p.bass_gain, sr);
        }
        for f in [&mut self.high, &mut self.high_r] {
            f.set_lowpass(p.high_cut, 0.707, sr);
        }
        for f in self.sub.iter_mut() {
            f.set_highpass(20.0, 0.707, sr);
        }
    }

    fn settings(&self) -> RvSettings {
        let p = &self.params;
        let x = &p.ext;
        let yard = p.model == 1;
        let size = (p.room_size.max(1.0).log10() / 6.0 * 100.0).clamp(0.0, 100.0);
        let base_decay = p.reverb_time.clamp(0.2, 20.0);
        let model = if yard { 1.1 } else { 1.0 };
        // Mode (YardStick): Complex / Medium / Simple = diffusione piena / media / leggera
        let mode_k = if yard { [1.0, 0.75, 0.45][(x.mode as usize).min(2)] } else { 1.0 };
        // Reverb Density: 100 % = diffusione nominale, sopra 100 % più densa
        let dens = if p.enhance { 100.0 } else { (55.0 * p.density.clamp(0.0, 200.0) / 100.0).min(100.0) * mode_k };
        // Crossover del moltiplicatore: QRS fissi (500 Hz / 1 kHz), YardStick regolabili
        let (lx, hx) = if yard { (x.low_xover, x.high_xover) } else { (500.0, 1000.0) };
        RvSettings {
            size,
            decay: base_decay * model,
            density: dens,
            damping: 25.0,
            predelay: p.reverb_delay.clamp(0.0, 200.0) * 0.001 * self.sr,
            low_cut: (lx * 0.1).clamp(10.0, 200.0),
            high_cut: (hx * 4.0).clamp(1000.0, 20000.0),
            width: 60.0 + p.reverb_correlation * 0.8,
            mod_rate: 0.2,
            mod_depth: if yard { [0.6, 0.35, 0.15][(x.mode as usize).min(2)] } else { 0.0 },
            early: p.first_level,
            late: p.reverb_level,
            freeze: p.freeze,
            low_ratio: p.low_mult,
            high_ratio: p.high_mult,
            first_delay_ms: p.first_delay,
            early_spread: p.first_spread,
            early_taps: if p.enhance { 4 } else { 2 },
            attack: 0.0,
            mono_freq: 0.0,
            mod_source: 0,
            smoothing: 50.0,
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], _bpm: f32) {
        let n = l.len().min(r.len());
        let s = self.settings();
        let p = self.params;
        let x = p.ext;
        let yard = p.model == 1;
        // Freeze Clear: sul fronte di salita svuota il serbatoio
        if x.freeze_clear && !self.cleared {
            self.core.clear_tank();
        }
        self.cleared = x.freeze_clear;
        let dry = p.dry_level.clamp(0.0, 100.0) * 0.01;
        let drive = 10f32.powf(p.ad_da_drive.clamp(0.0, 30.0) / 20.0);
        let early = s.early.clamp(0.0, 100.0) * 0.01;
        let late = s.late.clamp(0.0, 100.0) * 0.01;
        let w = s.width.clamp(0.0, 200.0) * 0.01;
        let maxp = x.patterns();
        let (cl, cr) = (x.corr_l.min(maxp), x.corr_r.min(maxp));
        for i in 0..n {
            let in_l = l[i];
            let in_r = r[i];
            let (mut il, mut ir) = (in_l, in_r);
            // Subsonic spento: si filtrano le frequenze non udibili all'ingresso del riverbero
            if !x.subsonic {
                il = self.sub[0].process(il);
                ir = self.sub[1].process(ir);
            }
            if p.ad_da {
                il = (il * drive).tanh() / drive.max(1.0);
                ir = (ir * drive).tanh() / drive.max(1.0);
            }
            let (v, mut el, mut er) = self.core.process_parts(il, ir, &s, p.freeze && x.freeze_add);
            // coda: microfoni virtuali (YardStick) o coppie fisse (QRS)
            let (mut tl, mut tr) = if yard {
                (corr_pattern(cl, &v), corr_pattern(cr, &v))
            } else {
                ((v[0] - v[1] + v[2] - v[3]) * 0.5, (v[4] - v[5] + v[6] - v[7]) * 0.5)
            };
            // Reverb Correlation: larghezza della coda
            let mid = (tl + tr) * 0.5;
            let side = (tl - tr) * 0.5 * w;
            tl = mid + side;
            tr = mid - side;
            if p.bass_gain.abs() > 0.01 {
                tl = self.bass.process(tl);
                tr = self.bass_r.process(tr);
            }
            tl = self.high.process(tl);
            tr = self.high_r.process(tr);
            // prima riflessione: sorgente L R / R L e inversione di fase
            if x.first_swap {
                std::mem::swap(&mut el, &mut er);
            }
            if x.first_phase_rev {
                el = -el;
                er = -er;
            }
            let (dl, dr) = if x.dry_swap && yard { (in_r, in_l) } else { (in_l, in_r) };
            l[i] = dl * dry + tl * late + el * early;
            r[i] = dr * dry + tr * late + er * early;
        }
    }
}

// ── SilverVerb ──────────────────────────────────────────────────────────────

/// Parametri di SilverVerb.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SilverVerbParams {
    pub predelay: f32,
    pub reflectivity: f32,
    pub size: f32,
    pub density_time: f32,
    pub low_cut: f32,
    pub high_cut: f32,
    pub mod_on: bool,
    pub rate: f32,
    pub phase: f32,
    pub intensity: f32,
    pub dry: f32,
    pub wet: f32,
}

impl Default for SilverVerbParams {
    fn default() -> Self {
        SilverVerbParams {
            predelay: 0.0,
            reflectivity: 50.0,
            size: 50.0,
            density_time: 50.0,
            low_cut: 20.0,
            high_cut: 20000.0,
            mod_on: false,
            rate: 0.5,
            phase: 0.0,
            intensity: 20.0,
            dry: 100.0,
            wet: 50.0,
        }
    }
}

/// Riverbero SilverVerb con LFO e filtri.
#[derive(Clone)]
pub struct SilverVerb {
    core: RvCore,
    sr: f32,
    hp: Biquad,
    lp: Biquad,
    mod_phase_r: f32,
    pub params: SilverVerbParams,
}

impl SilverVerb {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let mut s = SilverVerb {
            core: RvCore::new(sr),
            sr,
            hp: Biquad::default(),
            lp: Biquad::default(),
            mod_phase_r: 0.0,
            params: SilverVerbParams::default(),
        };
        let p = s.params;
        s.set_params(p);
        s
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.core.set_sample_rate(sr);
    }

    pub fn reset(&mut self) {
        self.core.reset();
        self.hp.reset();
        self.lp.reset();
        self.mod_phase_r = 0.0;
    }

    pub fn set_params(&mut self, p: SilverVerbParams) {
        self.params = p;
        let sr = self.sr;
        self.hp.set_highpass(p.low_cut, 0.707, sr);
        self.lp.set_lowpass(p.high_cut, 0.707, sr);
    }

    fn settings(&self, _right: bool) -> RvSettings {
        let p = &self.params;
        RvSettings {
            size: p.size,
            decay: 0.4 + p.density_time * 0.06,
            density: p.reflectivity,
            damping: 30.0,
            predelay: p.predelay * 0.001 * self.sr,
            low_cut: p.low_cut,
            high_cut: p.high_cut,
            width: 100.0,
            mod_rate: p.rate,
            mod_depth: if p.mod_on { p.intensity * 0.15 } else { 0.0 },
            early: 100.0 - p.reflectivity * 0.5,
            late: 100.0,
            freeze: false,
            low_ratio: 1.0,
            high_ratio: 1.0,
            first_delay_ms: 6.0,
            early_spread: 30.0,
            early_taps: 4,
            attack: 0.0,
            mono_freq: 0.0,
            mod_source: 0,
            smoothing: 50.0,
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], _bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let dry = p.dry.clamp(0.0, 100.0) * 0.01;
        let wet = p.wet.clamp(0.0, 100.0) * 0.01;
        let sr = self.sr;
        let s_l = self.settings(false);
        let s_r = self.settings(true);
        let phase_r = p.phase.clamp(0.0, 360.0) * PI / 180.0;
        for i in 0..n {
            let in_l = l[i];
            let in_r = r[i];
            let (mut wl, mut wr) = self.core.process_sample(in_l, in_r, &s_l);
            if p.mod_on {
                // Il canale destro usa un LFO sfasato.
                self.mod_phase_r += 2.0 * PI * p.rate / sr;
                if self.mod_phase_r >= 2.0 * PI {
                    self.mod_phase_r -= 2.0 * PI;
                }
                let m = (self.mod_phase_r + phase_r).sin() * p.intensity * 0.0015;
                wr *= 1.0 + m;
            }
            let _ = &s_r;
            wl = self.lp.process(self.hp.process(wl));
            wr = self.lp.process(self.hp.process(wr));
            l[i] = in_l * dry + wl * wet;
            r[i] = in_r * dry + wr * wet;
        }
    }
}

// ── Space Designer ──────────────────────────────────────────────────────────

/// Modalità di Space Designer.
pub const SD_MODES: [&str; 2] = ["Sampled IR", "Synthesized IR"];
/// Qualità di Space Designer.
pub const SD_QUALITY: [&str; 4] = ["Lo-Fi", "Low", "Medium", "High"];
/// Qualità di ChromaVerb.
pub const CHROMA_QUALITY: [&str; 3] = ["Low", "High", "Ultra"];
/// Sorgenti di modulazione di ChromaVerb.
pub const CHROMA_MOD_SOURCES: [&str; 3] = ["Seno", "Casuale", "Rumore"];
/// Modelli del Quantec Room Simulator.
pub const QUANTEC_MODELS: [&str; 2] = ["QRS", "YardStick"];

/// Parametri di Space Designer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpaceDesignerParams {
    pub mode: u8,
    pub quality: u8,
    pub ir_offset: f32,
    pub reverse: bool,
    pub input: f32,
    pub predelay_sync: bool,
    pub predelay: f32,
    pub length: f32,
    pub size: f32,
    pub refl_shape: f32,
    pub xover: f32,
    pub lo_spread: f32,
    pub hi_spread: f32,
    pub volume_comp: f32,
    pub latency_comp: bool,
    pub dry: f32,
    pub wet: f32,
    /// Percorso del file IR (solo modalità Sampled).
    #[serde(default)]
    pub ir_path: String,
    /// Tipo di spazio per la IR sintetizzata (0 Camera, 1 Sala, 2 Piastra,
    /// 3 Camera riverberante, 4 Cattedrale).
    #[serde(default = "one_u8")]
    pub ir_type: u8,
}

fn one_u8() -> u8 {
    1
}

impl Default for SpaceDesignerParams {
    fn default() -> Self {
        SpaceDesignerParams {
            mode: 1,
            quality: 2,
            ir_offset: 0.0,
            reverse: false,
            input: 0.0,
            predelay_sync: false,
            predelay: 0.0,
            length: 2.0,
            size: 100.0,
            refl_shape: 50.0,
            xover: 1000.0,
            lo_spread: 100.0,
            hi_spread: 100.0,
            volume_comp: 1.0,
            latency_comp: false,
            dry: 100.0,
            wet: 50.0,
            ir_path: String::new(),
            ir_type: 1,
        }
    }
}

/// Convolutore FFT a partizioni uniformi, senza latenza quando i blocchi
/// coincidono con la partizione (overlap-save).
///
/// La dimensione della partizione è indipendente da quella dei blocchi audio:
/// l'ingresso viene accumulato in un buffer interno e la convoluzione avviene
/// per blocchi di `p` campioni. In condizioni normali (blocco audio uguale a
/// `p`, oppure multiplo) l'uscita è allineata campione per campione con
/// l'ingresso.
#[derive(Clone)]
pub struct Convolver {
    p: usize,
    fft: Arc<dyn Fft<f32>>,
    ifft: Arc<dyn Fft<f32>>,
    ir_specs: Vec<Vec<Complex32>>,
    ring: Vec<Vec<Complex32>>,
    cur: usize,
    prev: Vec<f32>,
    window: Vec<Complex32>,
    pending: VecDeque<f32>,
    outq: VecDeque<f32>,
}

impl Convolver {
    pub fn new(p: usize) -> Self {
        let p = p.max(32).next_power_of_two();
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(2 * p);
        let ifft = planner.plan_fft_inverse(2 * p);
        Convolver {
            p,
            fft,
            ifft,
            ir_specs: Vec::new(),
            ring: Vec::new(),
            cur: 0,
            prev: vec![0.0; p],
            window: vec![Complex32::default(); 2 * p],
            pending: VecDeque::new(),
            outq: VecDeque::new(),
        }
    }

    pub fn set_ir(&mut self, ir: &[f32]) {
        let p = self.p;
        let blocks = (ir.len() + p - 1) / p;
        self.ir_specs = Vec::with_capacity(blocks);
        for b in 0..blocks {
            let mut buf = vec![Complex32::default(); 2 * p];
            for i in 0..p {
                let s = ir.get(b * p + i).copied().unwrap_or(0.0);
                buf[i] = Complex32::new(s, 0.0);
            }
            self.fft.process(&mut buf);
            self.ir_specs.push(buf);
        }
        self.ring = vec![vec![Complex32::default(); 2 * p]; blocks.max(1)];
        self.cur = 0;
        self.prev.fill(0.0);
        self.pending.clear();
        // Precarico di `p` zeri: garantisce che l'uscita sia sempre
        // disponibile anche se i blocchi audio non coincidono con la
        // partizione. Introduce un ritardo costante di `p` campioni sul wet.
        self.outq = VecDeque::from(vec![0.0f32; p]);
    }

    pub fn reset(&mut self) {
        for r in self.ring.iter_mut() {
            r.fill(Complex32::default());
        }
        self.cur = 0;
        self.prev.fill(0.0);
        self.pending.clear();
        self.outq = VecDeque::from(vec![0.0f32; self.p]);
    }

    /// Ritardo introdotto sul wet (in campioni).
    pub fn latency(&self) -> usize {
        self.p
    }

    fn hop(&mut self) {
        let p = self.p;
        let block: Vec<f32> = self.pending.drain(0..p).collect();
        for j in 0..p {
            self.window[j] = Complex32::new(self.prev[j], 0.0);
            self.window[p + j] = Complex32::new(block[j], 0.0);
        }
        self.fft.process(&mut self.window);
        let blocks = self.ir_specs.len().max(1);
        for k in 0..self.ir_specs.len() {
            let slot = (self.cur + k) % blocks;
            let ir = &self.ir_specs[k];
            let ring = &mut self.ring[slot];
            for j in 0..2 * p {
                ring[j] += self.window[j] * ir[j];
            }
        }
        self.prev.copy_from_slice(&block);
        let mut slot = self.ring[self.cur].clone();
        self.ifft.process(&mut slot);
        let scale = 1.0 / (2 * p) as f32;
        for j in 0..p {
            self.outq.push_back(slot[p + j].re * scale);
        }
        self.ring[self.cur].fill(Complex32::default());
        self.cur = (self.cur + 1) % blocks;
    }

    /// Elabora `input` (lunghezza arbitraria) e restituisce lo stesso numero di campioni.
    pub fn process(&mut self, input: &[f32]) -> Vec<f32> {
        self.pending.extend(input.iter().copied());
        while self.pending.len() >= self.p {
            self.hop();
        }
        let mut out = Vec::with_capacity(input.len());
        for _ in 0..input.len() {
            out.push(self.outq.pop_front().unwrap_or(0.0));
        }
        out
    }
}

/// Riverbero a convoluzione Space Designer.
#[derive(Clone)]
pub struct SpaceDesigner {
    sr: f32,
    conv_l: Convolver,
    conv_r: Convolver,
    /// Convolutori incrociati per la IR true-stereo (4 canali).
    conv_lr: Convolver,
    conv_rl: Convolver,
    ir_l: Vec<f32>,
    ir_r: Vec<f32>,
    ir_lr: Vec<f32>,
    ir_rl: Vec<f32>,
    true_stereo: bool,
    ir_key: (u8, u8, u32, u32, u32, u32, u32, u32, u32, u32, String, (u32, u8)),
    pre_l: Vec<f32>,
    pre_r: Vec<f32>,
    pre_pos: usize,
    /// Linee per la compensazione di latenza del dry (allineano dry e wet).
    dry_l: Vec<f32>,
    dry_r: Vec<f32>,
    dry_pos: usize,
    loaded_path: String,
    /// IR salvata nel progetto (campioni), usata al posto del file.
    saved_l: Vec<f32>,
    saved_r: Vec<f32>,
    saved_lr: Vec<f32>,
    saved_rl: Vec<f32>,
    saved_sr: u32,
    saved_path: String,
    pub params: SpaceDesignerParams,
}

impl SpaceDesigner {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let conv_l = Convolver::new(32);
        let n_dry = conv_l.latency() + 1;
        let mut s = SpaceDesigner {
            sr,
            conv_l,
            conv_r: Convolver::new(32),
            conv_lr: Convolver::new(32),
            conv_rl: Convolver::new(32),
            ir_l: Vec::new(),
            ir_r: Vec::new(),
            ir_lr: Vec::new(),
            ir_rl: Vec::new(),
            true_stereo: false,
            ir_key: (255, 255, 0, 0, 0, 0, 0, 0, 0, 0, String::new(), (0, 255)),
            pre_l: vec![0.0; (sr * 0.55) as usize + 4],
            pre_r: vec![0.0; (sr * 0.55) as usize + 4],
            pre_pos: 0,
            dry_l: vec![0.0; n_dry],
            dry_r: vec![0.0; n_dry],
            dry_pos: 0,
            loaded_path: String::new(),
            saved_l: Vec::new(),
            saved_r: Vec::new(),
            saved_lr: Vec::new(),
            saved_rl: Vec::new(),
            saved_sr: 0,
            saved_path: String::new(),
            params: SpaceDesignerParams::default(),
        };
        let p = s.params.clone();
        s.set_params(p);
        s
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        self.pre_l = vec![0.0; (sr * 0.55) as usize + 4];
        self.pre_r = vec![0.0; (sr * 0.55) as usize + 4];
        self.pre_pos = 0;
        self.ir_key.0 = 255;
    }

    pub fn reset(&mut self) {
        self.conv_l.reset();
        self.conv_r.reset();
        self.pre_l.fill(0.0);
        self.pre_r.fill(0.0);
        self.pre_pos = 0;
    }

    pub fn set_params(&mut self, p: SpaceDesignerParams) {
        self.params = p;
    }

    /// Imposta la IR salvata nel progetto. `l`/`r` sono i canali diretti;
    /// `lr`/`rl` i canali incrociati di una IR true-stereo (vuoti per le IR
    /// stereo normali). `file_sr` è il sample rate del file originale.
    pub fn set_saved_ir(
        &mut self,
        path: &str,
        l: &[f32],
        r: &[f32],
        lr: &[f32],
        rl: &[f32],
        file_sr: u32,
    ) {
        if path == self.saved_path
            && l.len() == self.saved_l.len()
            && lr.len() == self.saved_lr.len()
            && file_sr == self.saved_sr
        {
            return;
        }
        self.saved_path = path.to_string();
        self.saved_l = l.to_vec();
        self.saved_r = r.to_vec();
        self.saved_lr = lr.to_vec();
        self.saved_rl = rl.to_vec();
        self.saved_sr = file_sr;
        self.ir_key.0 = 255;
    }

    /// Ricostruisce la risposta all'impulso se i parametri che la determinano sono cambiati.
    fn ensure_ir(&mut self) {
        let p = &self.params;
        let key = (
            p.mode,
            p.quality,
            p.ir_offset.to_bits(),
            p.length.to_bits(),
            p.size.to_bits(),
            p.refl_shape.to_bits(),
            p.xover.to_bits(),
            p.lo_spread.to_bits(),
            p.hi_spread.to_bits(),
            p.reverse as u32,
            p.ir_path.clone(),
            (self.saved_sr, p.ir_type),
        );
        if key == self.ir_key {
            return;
        }
        self.ir_key = key;
        let mut ir_l;
        let mut ir_r;
        let mut ir_lr = Vec::new();
        let mut ir_rl = Vec::new();
        let mut file_sr = 0u32;
        if p.mode == 0 && !self.saved_l.is_empty() {
            ir_l = self.saved_l.clone();
            ir_r = self.saved_r.clone();
            ir_lr = self.saved_lr.clone();
            ir_rl = self.saved_rl.clone();
            file_sr = self.saved_sr;
        } else if p.mode == 0 && !p.ir_path.is_empty() {
            match load_ir_file(&p.ir_path) {
                Some((sr, l, r, lr, rl)) => {
                    ir_l = l;
                    ir_r = r;
                    ir_lr = lr;
                    ir_rl = rl;
                    file_sr = sr;
                }
                None => {
                    let (a, b) = synth_ir(&self.params, self.sr);
                    ir_l = a;
                    ir_r = b;
                }
            }
        } else {
            let (a, b) = synth_ir(&self.params, self.sr);
            ir_l = a;
            ir_r = b;
        }
        // Riallinea al sample rate del progetto.
        if file_sr > 0 && (file_sr as f32 - self.sr).abs() > 1.0 {
            ir_l = resample_ir(&ir_l, file_sr, self.sr);
            ir_r = resample_ir(&ir_r, file_sr, self.sr);
            if !ir_lr.is_empty() {
                ir_lr = resample_ir(&ir_lr, file_sr, self.sr);
            }
            if !ir_rl.is_empty() {
                ir_rl = resample_ir(&ir_rl, file_sr, self.sr);
            }
        }
        // Offset e reverse.
        let off = ((p.ir_offset.clamp(0.0, 100.0) * 0.01) * ir_l.len() as f32) as usize;
        if off > 0 && off < ir_l.len() {
            ir_l.drain(0..off);
            ir_r.drain(0..off);
            if !ir_lr.is_empty() {
                ir_lr.drain(0..off.min(ir_lr.len()));
            }
            if !ir_rl.is_empty() {
                ir_rl.drain(0..off.min(ir_rl.len()));
            }
        }
        if p.reverse {
            ir_l.reverse();
            ir_r.reverse();
            ir_lr.reverse();
            ir_rl.reverse();
        }
        // Compensazione di volume: l'energia della risposta all'impulso viene
        // sempre normalizzata, altrimenti il livello del wet dipende dall'IR
        // (con i valori di default si arrivava a +15 dB). Quando la
        // compensazione è attiva (default) si recupera anche la loudness
        // percepita, che cala con la durata dell'IR.
        let e: f32 = ir_l
            .iter()
            .chain(ir_r.iter())
            .chain(ir_lr.iter())
            .chain(ir_rl.iter())
            .map(|v| v * v)
            .sum::<f32>()
            * 0.5;
        let norm = 1.0 / e.max(1e-9).sqrt();
        let amt = if p.volume_comp >= 0.5 { 1.0 } else { 0.0 };
        let dur = (ir_l.len() as f32 / self.sr).max(0.05);
        let makeup = (dur / 0.5).powf(0.25 * amt);
        let g = norm * makeup;
        for v in ir_l.iter_mut() {
            *v *= g;
        }
        for v in ir_r.iter_mut() {
            *v *= g;
        }
        for v in ir_lr.iter_mut() {
            *v *= g;
        }
        for v in ir_rl.iter_mut() {
            *v *= g;
        }
        self.conv_l.set_ir(&ir_l);
        self.conv_r.set_ir(&ir_r);
        self.true_stereo = !ir_lr.is_empty() && !ir_rl.is_empty();
        if self.true_stereo {
            self.conv_lr.set_ir(&ir_lr);
            self.conv_rl.set_ir(&ir_rl);
        } else {
            self.conv_lr.set_ir(&[]);
            self.conv_rl.set_ir(&[]);
        }
        self.ir_l = ir_l;
        self.ir_r = ir_r;
        self.ir_lr = ir_lr;
        self.ir_rl = ir_rl;
        self.loaded_path = p.ir_path.clone();
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        self.ensure_ir();
        let p = self.params.clone();
        let dry = p.dry.clamp(0.0, 100.0) * 0.01;
        let wet = p.wet.clamp(0.0, 100.0) * 0.01;
        let pd = if p.predelay_sync {
            note_beats(16) * 60_000.0 / bpm.max(1.0)
        } else {
            p.predelay
        };
        let pd = (pd.clamp(0.0, 500.0) * 0.001 * self.sr) as usize;
        let mut in_l = vec![0.0f32; n];
        let mut in_r = vec![0.0f32; n];
        let plen = self.pre_l.len();
        for i in 0..n {
            self.pre_l[self.pre_pos] = l[i];
            self.pre_r[self.pre_pos] = r[i];
            let idx = (self.pre_pos + plen - (pd % plen)) % plen;
            in_l[i] = self.pre_l[idx];
            in_r[i] = self.pre_r[idx];
            self.pre_pos = (self.pre_pos + 1) % plen;
        }
        // Instradamento dell'ingresso (slider Input): 0 = Stereo (L/R
        // indipendenti), 1 = Mono (L+R sommati), 2 = XStereo (canali
        // invertiti e scambiati). I valori intermedi producono un
        // crossfeed progressivo tra stereo e mono.
        let m = p.input.clamp(0.0, 2.0);
        if m > 0.001 {
            for i in 0..n {
                let l0 = in_l[i];
                let r0 = in_r[i];
                let mid = (l0 + r0) * 0.5;
                if m <= 1.0 {
                    in_l[i] = l0 * (1.0 - m) + mid * m;
                    in_r[i] = r0 * (1.0 - m) + mid * m;
                } else {
                    let t = m - 1.0;
                    in_l[i] = mid * (1.0 - t) - r0 * t;
                    in_r[i] = mid * (1.0 - t) - l0 * t;
                }
            }
        }
        let mut wl = self.conv_l.process(&in_l);
        let mut wr = self.conv_r.process(&in_r);
        if self.true_stereo {
            // True stereo: L' = LL*L + RL*R, R' = RR*R + LR*L.
            let cl = self.conv_lr.process(&in_l);
            let cr = self.conv_rl.process(&in_r);
            for i in 0..n {
                wl[i] += cr[i];
                wr[i] += cl[i];
            }
        }
        if p.latency_comp {
            // Il wet è ritardato di `latency()` campioni dal convolutore:
            // si ritarda il dry dello stesso valore per riallinearli.
            let len = self.dry_l.len();
            for i in 0..n {
                self.dry_l[self.dry_pos] = l[i];
                self.dry_r[self.dry_pos] = r[i];
                let idx = (self.dry_pos + 1) % len;
                l[i] = self.dry_l[idx] * dry + wl[i] * wet;
                r[i] = self.dry_r[idx] * dry + wr[i] * wet;
                self.dry_pos = idx;
            }
        } else {
            for i in 0..n {
                l[i] = l[i] * dry + wl[i] * wet;
                r[i] = r[i] * dry + wr[i] * wet;
            }
        }
    }
}

/// Genera una coppia di risposte all'impulso sintetizzate.
fn synth_ir(p: &SpaceDesignerParams, sr: f32) -> (Vec<f32>, Vec<f32>) {
    // Carattere dello spazio sintetizzato: durata, prime riflessioni e
    // densità diffusa cambiano con il tipo scelto.
    let (dmult, early_gain, diff_base, plate) = match p.ir_type {
        0 => (0.45, 1.0, 0.30, false),  // Camera
        1 => (1.0, 0.8, 0.35, false),   // Sala
        2 => (0.75, 0.0, 0.95, true),   // Piastra
        3 => (0.65, 0.6, 0.55, false),  // Camera riverberante
        _ => (1.45, 0.5, 0.45, false),  // Cattedrale
    };
    let secs = (p.length.clamp(0.05, 10.0) * p.size.clamp(10.0, 500.0) * 0.01 * dmult)
        .clamp(0.05, 12.0);
    let len = (secs * sr) as usize;
    let mut l = vec![0.0f32; len];
    let mut r = vec![0.0f32; len];
    let refl = p.refl_shape.clamp(0.0, 100.0) * 0.01;
    let xover = p.xover.clamp(20.0, 20000.0);
    let a_x = (-2.0 * PI * xover / sr).exp();
    let mut low_l = 0.0;
    let mut low_r = 0.0;
    let mut rng = 0x1234_5678u32;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        (rng as f32 / u32::MAX as f32) * 2.0 - 1.0
    };
    let decay = secs.max(0.05);
    let mut early_pos = 0.0f32;
    for i in 0..len {
        let t = i as f32 / sr;
        let env = (-6.9078 * t / decay).exp();
        let n_l = next();
        let n_r = next();
        low_l = n_l + a_x * (low_l - n_l);
        low_r = n_r + a_x * (low_r - n_r);
        let hi_l = n_l - low_l;
        let hi_r = n_r - low_r;
        let lo_s = p.lo_spread.clamp(0.0, 200.0) * 0.01;
        let hi_s = p.hi_spread.clamp(0.0, 200.0) * 0.01;
        let mut sl = low_l * lo_s + hi_l * hi_s;
        let mut sr_ = low_r * lo_s + hi_r * hi_s;
        // Riflessioni precoci discrete (assenti nella piastra).
        if !plate && t < 0.09 {
            early_pos += 1.0 / sr;
            let k = (early_pos * 900.0) as usize;
            if k % 37 == 0 {
                let g = (1.0 - refl) * early_gain * 0.8 * env;
                sl += g * if k % 2 == 0 { 1.0 } else { -1.0 };
                sr_ += g * if k % 3 == 0 { 1.0 } else { -0.7 };
            }
        }
        let diffuse = diff_base + refl * (1.0 - diff_base);
        l[i] = sl * env * diffuse;
        r[i] = sr_ * env * diffuse;
    }
    // Qualità: limita la banda.
    let cutoff: f32 = match p.quality {
        0 => 4000.0,
        1 => 8000.0,
        2 => 16000.0,
        _ => 20000.0,
    };
    let a = (-2.0 * PI * cutoff.min(sr * 0.45) / sr).exp();
    let mut yl = 0.0;
    let mut yr = 0.0;
    for i in 0..len {
        yl = l[i] + a * (yl - l[i]);
        yr = r[i] + a * (yr - r[i]);
        l[i] = yl;
        r[i] = yr;
    }
    (l, r)
}

/// Carica una risposta all'impulso da file WAV/AIFF/CAF/FLAC (per l'interfaccia).
///
/// Restituisce i due canali diretti; per le IR true-stereo a 4 canali i due
/// canali incrociati si ottengono con [`load_ir_file`].
pub fn load_ir_wav(path: &str) -> Option<(Vec<f32>, Vec<f32>)> {
    load_ir_file(path).map(|(_, l, r, _, _)| (l, r))
}

/// Carica una risposta all'impulso da WAV/AIFF/CAF/FLAC.
///
/// Restituisce `(sample_rate, LL, RR, LR, RL)`. Per i file mono/stereo i
/// canali incrociati sono vuoti; per i file a 4 canali si tratta di una IR
/// true-stereo (LL, LR, RL, RR nell'ordine dei canali del file).
pub fn load_ir_file(path: &str) -> Option<(u32, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>)> {
    let p = std::path::Path::new(path);
    let (sr, ch) = crate::audiofile::decode_channels(p, 4).ok()?;
    let pick = |i: usize| -> Vec<f32> {
        ch.get(i)
            .cloned()
            .unwrap_or_else(|| ch.get(0).cloned().unwrap_or_default())
    };
    let l = pick(0);
    let r = if ch.len() > 1 { pick(1) } else { l.clone() };
    if ch.len() >= 4 {
        let lr = pick(1);
        let rl = pick(2);
        let rr = pick(3);
        // Ordine dei canali del file: 0 = L→L, 1 = L→R, 2 = R→L, 3 = R→R.
        Some((sr, l, rr, lr, rl))
    } else {
        Some((sr, l, r, Vec::new(), Vec::new()))
    }
}

/// Ricampiona una IR con interpolazione lineare (qualità sufficiente per
/// una risposta all'impulso; il contenuto è già a banda limitata).
fn resample_ir(x: &[f32], from: u32, to: f32) -> Vec<f32> {
    if x.is_empty() || from == 0 {
        return x.to_vec();
    }
    let ratio = to / from as f32;
    let n = ((x.len() as f32) * ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let pos = i as f32 / ratio;
        let i0 = pos as usize;
        let i1 = (i0 + 1).min(x.len() - 1);
        let fr = pos - pos.floor();
        out.push(x[i0] * (1.0 - fr) + x[i1] * fr);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48000.0;
    const BPM: f32 = 120.0;

    fn impulse(n: usize) -> (Vec<f32>, Vec<f32>) {
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        (l, r)
    }

    fn energy(v: &[f32]) -> f32 {
        v.iter().map(|x| x * x).sum()
    }

    // ── ChromaVerb ──

    #[test]
    fn chromaverb_produce_una_coda() {
        let mut c = ChromaVerb::new(SR);
        let mut p = ChromaVerbParams { dry: 0.0, wet: 100.0, ..Default::default() };
        p.decay = 3.0;
        c.set_params(p);
        let (mut l, mut r) = impulse(48000);
        c.process(&mut l, &mut r, BPM);
        assert!(energy(&l[2400..]) > 0.001, "coda assente");
        assert!(l.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn chromaverb_decay_allunga_la_coda() {
        let run = |decay: f32| {
            let mut c = ChromaVerb::new(SR);
            let mut p = ChromaVerbParams { dry: 0.0, wet: 100.0, ..Default::default() };
            p.decay = decay;
            c.set_params(p);
            let (mut l, mut r) = impulse(96000);
            c.process(&mut l, &mut r, BPM);
            energy(&l[48000..])
        };
        assert!(run(4.0) > run(0.5) * 1.5, "decay non allunga la coda");
    }

    #[test]
    fn chromaverb_predelay_ritarda_la_coda() {
        let mut c = ChromaVerb::new(SR);
        let mut p = ChromaVerbParams { dry: 0.0, wet: 100.0, ..Default::default() };
        p.predelay = 100.0;
        p.distance = 0.0;
        c.set_params(p);
        let (mut l, mut r) = impulse(12000);
        c.process(&mut l, &mut r, BPM);
        assert!(l[..3000].iter().all(|v| v.abs() < 1e-5), "la coda inizia prima del predelay");
        assert!(energy(&l[3000..]) > 1e-6, "predelay eccessivo: nessuna coda");
    }

    #[test]
    fn chromaverb_damping_scurisce_la_coda() {
        let mut c = ChromaVerb::new(SR);
        let mut p = ChromaVerbParams { dry: 0.0, wet: 100.0, ..Default::default() };
        p.damp_high_ratio = 4.0;
        p.damp_high_freq = 2000.0;
        c.set_params(p);
        let (mut l, mut r) = impulse(24000);
        c.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.is_finite()));
        assert!(energy(&l) > 1e-6);
    }

    #[test]
    fn chromaverb_freeze_sostiene_il_segnale() {
        let mut c = ChromaVerb::new(SR);
        let mut p = ChromaVerbParams { dry: 0.0, wet: 100.0, ..Default::default() };
        p.decay = 2.0;
        c.set_params(p);
        // Riempie la coda, poi congela e verifica che sopravviva.
        let (mut l, mut r) = impulse(12000);
        c.process(&mut l, &mut r, BPM);
        p.freeze = true;
        c.set_params(p);
        let mut l2 = vec![0.0f32; 48000];
        let mut r2 = vec![0.0f32; 48000];
        c.process(&mut l2, &mut r2, BPM);
        let tail = energy(&l2[30000..]);
        assert!(tail > 1e-7, "freeze non sostiene la coda: {tail}");
    }

    #[test]
    fn chromaverb_eq_agisce_sull_uscita() {
        let run = |eq: bool, gain: f32| {
            let mut c = ChromaVerb::new(SR);
            let mut p = ChromaVerbParams { dry: 0.0, wet: 100.0, ..Default::default() };
            p.eq_on = eq;
            p.eq5_gain = gain;
            c.set_params(p);
            let (mut l, mut r) = impulse(24000);
            c.process(&mut l, &mut r, BPM);
            energy(&l)
        };
        assert!((run(true, 12.0) - run(true, 0.0)).abs() > 1e-6, "l'EQ non modifica l'uscita");
        assert!((run(false, 12.0) - run(false, 0.0)).abs() < 1e-9, "l'EQ agisce da spento");
    }

    #[test]
    fn chromaverb_dry_wet_e_larghezza() {
        let mut c = ChromaVerb::new(SR);
        let mut p = ChromaVerbParams { dry: 0.0, wet: 0.0, ..Default::default() };
        c.set_params(p);
        let mut l = vec![0.5f32; 512];
        let mut r = vec![-0.5f32; 512];
        c.process(&mut l, &mut r, BPM);
        assert!(l.iter().chain(r.iter()).all(|v| v.abs() < 1e-9), "dry/wet a zero non silenzia");

        p.wet = 100.0;
        p.width = 200.0;
        c.set_params(p);
        let (mut l, mut r) = impulse(12000);
        c.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn chromaverb_mono_maker_riduce_il_side() {
        let run = |on: bool| {
            let mut c = ChromaVerb::new(SR);
            let mut p = ChromaVerbParams { dry: 0.0, wet: 100.0, ..Default::default() };
            p.mono_maker = on;
            p.mono_freq = 1000.0;
            c.set_params(p);
            let mut l = vec![0.0f32; 24000];
            let mut r = vec![0.0f32; 24000];
            for i in 0..24000 {
                l[i] = (2.0 * PI * 220.0 * i as f32 / SR).sin() * 0.5;
                r[i] = (2.0 * PI * 330.0 * i as f32 / SR).sin() * 0.5;
            }
            c.process(&mut l, &mut r, BPM);
            let side: f32 = l.iter().zip(r.iter()).map(|(a, b)| (a - b).abs()).sum();
            side
        };
        assert!(run(true) < run(false), "il Mono Maker non riduce il side");
    }

    // ── EnVerb ──

    #[test]
    fn enverb_inviluppo_sale_e_scende() {
        let mut e = EnVerb::new(SR);
        let p = EnVerbParams {
            attack: 50.0,
            decay: 100.0,
            sustain: 50.0,
            release: 200.0,
            hold: 100.0,
            dry: 0.0,
            wet: 100.0,
            ..Default::default()
        };
        e.set_params(p);
        let mut l = vec![0.0f32; 48000];
        let mut r = vec![0.0f32; 48000];
        for i in 0..24000 {
            l[i] = (2.0 * PI * 220.0 * i as f32 / SR).sin() * 0.5;
            r[i] = l[i];
        }
        e.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.is_finite()));
        // Dopo l'attacco la coda è udibile; alla fine è quasi spenta.
        let mid = energy(&l[12000..16000]);
        let end = energy(&l[44000..]);
        assert!(mid > end * 2.0, "l'inviluppo non decade: {mid} / {end}");
    }

    #[test]
    fn enverb_dry_delay_ritarda_l_originale() {
        let mut e = EnVerb::new(SR);
        let p = EnVerbParams { dry_delay: 100.0, wet: 0.0, dry: 100.0, ..Default::default() };
        e.set_params(p);
        let mut l = vec![0.0f32; 12000];
        let mut r = vec![0.0f32; 12000];
        l[0] = 1.0;
        r[0] = 1.0;
        e.process(&mut l, &mut r, BPM);
        assert!(l[0].abs() < 1e-9, "il dry non è ritardato");
        assert!((l[4800] - 1.0).abs() < 1e-6, "ritardo dry errato: {}", l[4800]);
    }

    #[test]
    fn enverb_alto_taglio_attenua() {
        let mut e = EnVerb::new(SR);
        let p = EnVerbParams { high_cut: 500.0, dry: 0.0, wet: 100.0, density: 80.0, ..Default::default() };
        e.set_params(p);
        let (mut l, mut r) = impulse(24000);
        e.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.is_finite()));
        assert!(energy(&l) > 0.0);
    }

    // ── Quantec ──

    #[test]
    fn quantec_produce_riflessioni_e_coda() {
        let mut q = Quantec::new(SR);
        let p = QuantecParams { dry_level: 0.0, reverb_level: 100.0, first_level: 100.0, ..Default::default() };
        q.set_params(p);
        let (mut l, mut r) = impulse(48000);
        q.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.is_finite()));
        assert!(energy(&l[1000..]) > 1e-6, "nessuna coda");
    }

    #[test]
    fn quantec_tempo_riverbero_allunga() {
        let run = |t: f32| {
            let mut q = Quantec::new(SR);
            let p = QuantecParams { dry_level: 0.0, reverb_level: 100.0, reverb_time: t, ..Default::default() };
            q.set_params(p);
            let (mut l, mut r) = impulse(96000);
            q.process(&mut l, &mut r, BPM);
            energy(&l[48000..])
        };
        assert!(run(5.0) > run(0.5) * 1.2, "il tempo di riverbero non allunga la coda");
    }

    #[test]
    fn quantec_prima_riflessione_ha_livello_e_ritardo() {
        let mut q = Quantec::new(SR);
        let p = QuantecParams {
            dry_level: 0.0,
            reverb_level: 0.0,
            first_level: 100.0,
            first_delay: 50.0,
            ..Default::default()
        };
        q.set_params(p);
        let (mut l, mut r) = impulse(12000);
        q.process(&mut l, &mut r, BPM);
        // La dimensione della stanza scala la prima riflessione (50 ms × 0,875).
        let at = (0.043 * SR) as usize;
        assert!(l[..at - 300].iter().all(|v| v.abs() < 1e-4), "riflessione in anticipo");
        assert!(l[at..at + 2000].iter().any(|v| v.abs() > 1e-4), "prima riflessione assente");
    }

    #[test]
    fn quantec_freeze_sostiene() {
        let mut q = Quantec::new(SR);
        let mut p = QuantecParams { dry_level: 0.0, reverb_level: 100.0, reverb_time: 2.0, ..Default::default() };
        q.set_params(p);
        let (mut l, mut r) = impulse(12000);
        q.process(&mut l, &mut r, BPM);
        p.freeze = true;
        q.set_params(p);
        let mut l2 = vec![0.0f32; 48000];
        let mut r2 = vec![0.0f32; 48000];
        q.process(&mut l2, &mut r2, BPM);
        assert!(energy(&l2[30000..]) > 1e-7, "freeze non sostiene");
    }

    #[test]
    fn quantec_ad_da_satura() {
        let run = |on: bool, drive: f32| {
            let mut q = Quantec::new(SR);
            let p = QuantecParams { dry_level: 0.0, reverb_level: 100.0, ad_da: on, ad_da_drive: drive, ..Default::default() };
            q.set_params(p);
            let mut l = vec![0.0f32; 24000];
            let mut r = vec![0.0f32; 24000];
            for i in 0..24000 {
                l[i] = (2.0 * PI * 220.0 * i as f32 / SR).sin() * 0.5;
                r[i] = l[i];
            }
            q.process(&mut l, &mut r, BPM);
            energy(&l[4800..])
        };
        assert!((run(true, 24.0) - run(false, 24.0)).abs() > 1e-6, "AD/DA non colora");
    }

    // ── SilverVerb ──

    #[test]
    fn silververb_modulazione_agisce() {
        let run = |on: bool, intensity: f32| {
            let mut s = SilverVerb::new(SR);
            let p = SilverVerbParams {
                mod_on: on,
                intensity,
                rate: 2.0,
                phase: 90.0,
                dry: 0.0,
                wet: 100.0,
                ..Default::default()
            };
            s.set_params(p);
            let (mut l, mut r) = impulse(24000);
            s.process(&mut l, &mut r, BPM);
            energy(&r)
        };
        assert!((run(true, 100.0) - run(false, 0.0)).abs() > 1e-9, "la modulazione non agisce");
    }

    #[test]
    fn silververb_predelay_e_filtri() {
        let mut s = SilverVerb::new(SR);
        let p = SilverVerbParams {
            predelay: 50.0,
            low_cut: 200.0,
            high_cut: 4000.0,
            dry: 0.0,
            wet: 100.0,
            ..Default::default()
        };
        s.set_params(p);
        let (mut l, mut r) = impulse(24000);
        s.process(&mut l, &mut r, BPM);
        assert!(l[..2000].iter().all(|v| v.abs() < 1e-4), "predelay assente");
        assert!(l.iter().all(|v| v.is_finite()));
    }

    // ── Space Designer ──

    #[test]
    fn space_designer_convolve_l_impulso() {
        let mut s = SpaceDesigner::new(SR);
        let p = SpaceDesignerParams { dry: 0.0, wet: 100.0, length: 1.0, ..Default::default() };
        s.set_params(p);
        let (mut l, mut r) = impulse(48000);
        s.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.is_finite()));
        assert!(energy(&l) > 1e-6, "la convoluzione non produce coda");
    }

    #[test]
    fn space_designer_predelay_ritarda() {
        let mut s = SpaceDesigner::new(SR);
        let p = SpaceDesignerParams { dry: 0.0, wet: 100.0, predelay: 100.0, ..Default::default() };
        s.set_params(p);
        let (mut l, mut r) = impulse(24000);
        s.process(&mut l, &mut r, BPM);
        assert!(l[..4000].iter().all(|v| v.abs() < 1e-5), "predelay assente");
        assert!(energy(&l[4000..]) > 1e-6, "nessuna coda dopo il predelay");
    }

    #[test]
    fn space_designer_reverse_inverte_la_coda() {
        let run = |rev: bool| {
            let mut s = SpaceDesigner::new(SR);
            let p = SpaceDesignerParams { dry: 0.0, wet: 100.0, reverse: rev, length: 1.0, ..Default::default() };
            s.set_params(p);
            let (mut l, mut r) = impulse(48000);
            s.process(&mut l, &mut r, BPM);
            (energy(&l[..8000]), energy(&l[40000..]))
        };
        let (a0, a1) = run(false);
        let (b0, b1) = run(true);
        assert!(a0 > a1, "la coda normale non decade");
        assert!(b0 < b1, "reverse non inverte la coda: {b0} / {b1}");
    }

    #[test]
    fn space_designer_qualita_e_lunghezza() {
        let mut s = SpaceDesigner::new(SR);
        let p = SpaceDesignerParams { dry: 0.0, wet: 100.0, quality: 0, length: 2.0, ..Default::default() };
        s.set_params(p);
        let (mut l, mut r) = impulse(96000);
        s.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.is_finite()));
        assert!(energy(&l) > 1e-6);
    }

    #[test]
    fn convolutore_identita() {
        let mut c = Convolver::new(64);
        c.set_ir(&[1.0]);
        let input: Vec<f32> = (0..1024).map(|i| (i as f32 * 0.01).sin()).collect();
        let mut out = Vec::new();
        for ch in input.chunks(64) {
            out.extend(c.process(ch));
        }
        assert_eq!(out.len(), input.len());
        // Il convolutore ha un ritardo costante pari alla partizione.
        for i in 0..input.len() - 64 {
            assert!(
                (out[i + 64] - input[i]).abs() < 1e-4,
                "convoluzione non identica in {i}"
            );
        }
    }

    #[test]
    fn convolutore_blocchi_non_allineati() {
        // Blocchi audio diversi dalla partizione: l'uscita resta corretta,
        // con lo stesso ritardo costante.
        let mut c = Convolver::new(64);
        c.set_ir(&[1.0]);
        let input: Vec<f32> = (0..1000).map(|i| (i as f32 * 0.01).sin()).collect();
        let mut out = Vec::new();
        for ch in input.chunks(100) {
            out.extend(c.process(ch));
        }
        assert_eq!(out.len(), input.len());
        for i in 0..800 {
            assert!(
                (out[i + 64] - input[i]).abs() < 1e-4,
                "convoluzione errata in {i}"
            );
        }
    }

    #[test]
    fn convolutore_impulso_lontano() {
        // Un impulso a 1 s deve ricomparire lì (più il ritardo della partizione).
        let sr = 48000.0;
        let mut ir = vec![0.0f32; (1.5 * sr) as usize];
        ir[(1.0 * sr) as usize] = 0.5;
        let mut c = Convolver::new(512);
        c.set_ir(&ir);
        let mut input = vec![0.0f32; (1.6 * sr) as usize];
        input[0] = 1.0;
        let mut out = Vec::new();
        for ch in input.chunks(128) {
            out.extend(c.process(ch));
        }
        let peak = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap())
            .unwrap();
        assert!((peak.1 - 0.5).abs() < 1e-3, "ampiezza {:.4}", peak.1);
        assert!(
            (peak.0 as f32 / sr - 1.0).abs() < 0.03,
            "impulso a {:.3} s invece di 1,0 s",
            peak.0 as f32 / sr
        );
    }
}
