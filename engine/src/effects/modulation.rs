//! Effetti di modulazione della Fase 23: Chorus, Ensemble, Flanger, Microphaser,
//! Modulation Delay, Phaser, Ringshifter, Rotor Cabinet, Scanner Vibrato, Spreader
//! e Tremolo.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «Modulation effects» (righe 12117–12947
//! del testo estratto in `tool portable/manuale-effects.txt`).

use std::f32::consts::PI;
use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

use super::tape::note_beats;

/// Frequenza di un valore del menu Note sincronizzato al tempo (Hz).
pub fn sync_hz(note: u8, bpm: f32) -> f32 {
    let beats = note_beats(note).max(1.0 / 64.0);
    (bpm.max(1.0) / 60.0) / beats
}

// ── Utilità DSP ─────────────────────────────────────────────────────────────

/// Linea di ritardo con lettura interpolata.
#[derive(Clone)]
pub struct DelayLine {
    buf: Vec<f32>,
    pos: usize,
}

impl DelayLine {
    pub fn new(max: usize) -> Self {
        DelayLine { buf: vec![0.0; max.max(4)], pos: 0 }
    }

    pub fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    pub fn write(&mut self, x: f32) {
        self.buf[self.pos] = x;
        self.pos = (self.pos + 1) % self.buf.len();
    }

    pub fn read(&self, d: f32) -> f32 {
        let len = self.buf.len();
        let mut p = self.pos as f32 - d;
        while p < 0.0 {
            p += len as f32;
        }
        while p >= len as f32 {
            p -= len as f32;
        }
        let i0 = p as usize;
        let frac = p - i0 as f32;
        let a = self.buf[i0];
        let b = self.buf[if i0 + 1 >= len { 0 } else { i0 + 1 }];
        a + (b - a) * frac
    }

    pub fn process(&mut self, x: f32, d: f32) -> f32 {
        self.write(x);
        self.read(d.max(1.0))
    }
}

/// Filtro a un polo (passa-basso / passa-alto).
#[derive(Clone, Copy, Debug, Default)]
pub struct OnePole {
    a: f32,
    y: f32,
    x1: f32,
}

impl OnePole {
    pub fn lowpass(&mut self, hz: f32, sr: f32) {
        self.a = (-TAU * hz.clamp(5.0, sr * 0.49) / sr.max(1.0)).exp();
    }

    pub fn reset(&mut self) {
        self.y = 0.0;
        self.x1 = 0.0;
    }

    pub fn lp(&mut self, x: f32) -> f32 {
        self.y = x + self.a * (self.y - x);
        self.y
    }

    pub fn hp(&mut self, x: f32) -> f32 {
        let lp = self.lp(x);
        x - lp
    }
}

/// Allpass del primo ordine.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ap1 {
    a: f32,
    x1: f32,
    y1: f32,
}

impl Ap1 {
    pub fn set_freq(&mut self, hz: f32, sr: f32) {
        let f = hz.clamp(10.0, sr * 0.49);
        let t = (PI * f / sr.max(1.0)).tan();
        self.a = (t - 1.0) / (t + 1.0);
    }

    pub fn set_coef(&mut self, a: f32) {
        self.a = a.clamp(-0.999, 0.999);
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.a * x + self.x1 - self.a * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
}

/// Biquad RBJ minimale (usato per i tagli della modulazione).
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
    pub fn lowpass(&mut self, hz: f32, q: f32, sr: f32) {
        let f = hz.clamp(10.0, sr * 0.49);
        let w = TAU * f / sr.max(1.0);
        let cw = w.cos();
        let alpha = w.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 - cw) * 0.5 / a0;
        self.b1 = (1.0 - cw) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cw / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    pub fn highpass(&mut self, hz: f32, q: f32, sr: f32) {
        let f = hz.clamp(10.0, sr * 0.49);
        let w = TAU * f / sr.max(1.0);
        let cw = w.cos();
        let alpha = w.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 + cw) * 0.5 / a0;
        self.b1 = -(1.0 + cw) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cw / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    /// Passa-banda RBJ con guadagno di picco unitario (skirt costante).
    pub fn bandpass(&mut self, hz: f32, q: f32, sr: f32) {
        let f = hz.clamp(10.0, sr * 0.49);
        let w = TAU * f / sr.max(1.0);
        let cw = w.cos();
        let alpha = w.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = -2.0 * cw / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Rete di Hilbert approssimata con allpass in quadratura (per lo shifter).
#[derive(Clone, Copy, Debug, Default)]
pub struct Quad {
    i: [Ap1; 4],
    q: [Ap1; 4],
}

impl Quad {
    pub fn set_sample_rate(&mut self, sr: f32) {
        // Frequenze dei poli: la catena «i» e la catena «q» differiscono di 90°
        // nella banda audio utile.
        let fi = [80.0, 240.0, 900.0, 3200.0];
        let fq = [160.0, 480.0, 1800.0, 6400.0];
        for k in 0..4 {
            self.i[k].set_freq(fi[k], sr);
            self.q[k].set_freq(fq[k], sr);
        }
    }

    pub fn reset(&mut self) {
        for a in self.i.iter_mut() {
            a.reset();
        }
        for a in self.q.iter_mut() {
            a.reset();
        }
    }

    /// Restituisce (in fase, in quadratura).
    pub fn process(&mut self, x: f32) -> (f32, f32) {
        let mut a = x;
        for s in self.i.iter_mut() {
            a = s.process(a);
        }
        let mut b = x;
        for s in self.q.iter_mut() {
            b = s.process(b);
        }
        (a, b)
    }
}

/// Forma d'onda LFO con simmetria e smussamento.
pub fn lfo_shape(phase: f32, symmetry: f32, smoothing: f32) -> f32 {
    let mut ph = phase.rem_euclid(TAU) / TAU;
    let sym = (symmetry.clamp(-100.0, 100.0) + 100.0) * 0.005;
    if sym > 0.001 && sym < 0.999 {
        ph = if ph < sym { ph / sym * 0.5 } else { 0.5 + (ph - sym) / (1.0 - sym) * 0.5 };
    }
    let tri = 1.0 - 4.0 * (ph - 0.5).abs();
    let sine = (ph * TAU).sin();
    let s = smoothing.clamp(0.0, 100.0) * 0.01;
    sine * (1.0 - s) + tri * s
}

// ── Chorus ──────────────────────────────────────────────────────────────────

/// Parametri del Chorus.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChorusParams {
    pub rate: f32,
    pub intensity: f32,
    pub d_mode: bool,
    pub mix: f32,
}

impl Default for ChorusParams {
    fn default() -> Self {
        ChorusParams { rate: 1.2, intensity: 40.0, d_mode: false, mix: 50.0 }
    }
}

/// Chorus a due voci con LFO in quadratura.
#[derive(Clone)]
pub struct Chorus {
    sr: f32,
    dl: [DelayLine; 2],
    phase: f32,
    hp: [OnePole; 2],
    lp: [OnePole; 2],
    pub params: ChorusParams,
}

impl Chorus {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let mut c = Chorus {
            sr,
            dl: [DelayLine::new((sr * 0.06) as usize + 8), DelayLine::new((sr * 0.06) as usize + 8)],
            phase: 0.0,
            hp: [OnePole::default(); 2],
            lp: [OnePole::default(); 2],
            params: ChorusParams::default(),
        };
        c.set_params(c.params);
        c
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        let n = (sr * 0.06) as usize + 8;
        self.dl = [DelayLine::new(n), DelayLine::new(n)];
        self.reset();
    }

    pub fn reset(&mut self) {
        for d in self.dl.iter_mut() {
            d.reset();
        }
        for f in self.hp.iter_mut() {
            f.reset();
        }
        for f in self.lp.iter_mut() {
            f.reset();
        }
        self.phase = 0.0;
    }

    pub fn set_params(&mut self, p: ChorusParams) {
        self.params = p;
        for f in self.hp.iter_mut() {
            f.lowpass(250.0, self.sr);
        }
        for f in self.lp.iter_mut() {
            f.lowpass(7000.0, self.sr);
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], _bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let rate = p.rate.clamp(0.05, 10.0);
        let depth = p.intensity.clamp(0.0, 100.0) * 0.01 * 0.008 * sr;
        let base = 0.012 * sr;
        let m = p.mix.clamp(0.0, 100.0) * 0.01;
        for i in 0..n {
            self.phase += TAU * rate / sr;
            if self.phase >= TAU {
                self.phase -= TAU;
            }
            let dl = base + depth * (0.5 + 0.5 * self.phase.sin());
            let dr = base + depth * (0.5 + 0.5 * (self.phase + PI * 0.5).sin());
            let mut wl = self.dl[0].process(l[i], dl);
            let mut wr = self.dl[1].process(r[i], dr);
            if p.d_mode {
                wl = self.lp[0].lp(self.hp[0].hp(wl));
                wr = self.lp[1].lp(self.hp[1].hp(wr));
            }
            l[i] = l[i] * (1.0 - m) + wl * m;
            r[i] = r[i] * (1.0 - m) + wr * m;
        }
    }
}

// ── Ensemble ────────────────────────────────────────────────────────────────

/// Parametri dell'Ensemble.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnsembleParams {
    pub lfo1_on: bool,
    pub lfo1_rate: f32,
    pub lfo1_int: f32,
    pub lfo2_on: bool,
    pub lfo2_rate: f32,
    pub lfo2_int: f32,
    pub rand_on: bool,
    pub rand_rate: f32,
    pub rand_int: f32,
    pub voices: u8,
    pub spread: f32,
    pub phase: f32,
    pub volume_comp: f32,
    pub mix: f32,
}

impl Default for EnsembleParams {
    fn default() -> Self {
        EnsembleParams {
            lfo1_on: true,
            lfo1_rate: 0.6,
            lfo1_int: 40.0,
            lfo2_on: true,
            lfo2_rate: 1.1,
            lfo2_int: 30.0,
            rand_on: false,
            rand_rate: 2.0,
            rand_int: 20.0,
            voices: 4,
            spread: 100.0,
            phase: 90.0,
            volume_comp: 50.0,
            mix: 50.0,
        }
    }
}

/// Ensemble a più voci.
#[derive(Clone)]
pub struct Ensemble {
    sr: f32,
    dl: [DelayLine; 2],
    ph1: f32,
    ph2: f32,
    rnd: u32,
    rnd_val: f32,
    pub params: EnsembleParams,
}

impl Ensemble {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        Ensemble {
            sr,
            dl: [DelayLine::new((sr * 0.08) as usize + 8), DelayLine::new((sr * 0.08) as usize + 8)],
            ph1: 0.0,
            ph2: 0.0,
            rnd: 0x1234_5678,
            rnd_val: 0.0,
            params: EnsembleParams::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        let n = (sr * 0.08) as usize + 8;
        self.dl = [DelayLine::new(n), DelayLine::new(n)];
        self.reset();
    }

    pub fn reset(&mut self) {
        for d in self.dl.iter_mut() {
            d.reset();
        }
        self.ph1 = 0.0;
        self.ph2 = 0.0;
        self.rnd = 0x1234_5678;
        self.rnd_val = 0.0;
    }

    pub fn set_params(&mut self, p: EnsembleParams) {
        self.params = p;
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], _bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let nv = p.voices.clamp(1, 8) as usize;
        let m = p.mix.clamp(0.0, 100.0) * 0.01;
        let spread = p.spread.clamp(0.0, 200.0) * 0.01;
        let phase_amt = p.phase.clamp(-180.0, 180.0) / 180.0;
        let comp = p.volume_comp.clamp(0.0, 100.0) * 0.01;
        let norm = if comp <= 0.001 {
            1.0 / nv as f32
        } else {
            let a = 1.0 / nv as f32;
            let b = 1.0 / (nv as f32).sqrt();
            a + (b - a) * comp
        };
        for i in 0..n {
            self.ph1 += TAU * p.lfo1_rate.clamp(0.01, 20.0) / sr;
            self.ph2 += TAU * p.lfo2_rate.clamp(0.01, 20.0) / sr;
            if self.ph1 >= TAU {
                self.ph1 -= TAU;
            }
            if self.ph2 >= TAU {
                self.ph2 -= TAU;
            }
            self.rnd ^= self.rnd << 13;
            self.rnd ^= self.rnd >> 17;
            self.rnd ^= self.rnd << 5;
            let white = (self.rnd as f32 / u32::MAX as f32) * 2.0 - 1.0;
            let a = (-TAU * p.rand_rate.clamp(0.01, 20.0) / sr).exp();
            self.rnd_val = white + a * (self.rnd_val - white);
            self.dl[0].write(l[i]);
            self.dl[1].write(r[i]);
            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;
            for v in 0..nv {
                let off = if nv > 1 { v as f32 / (nv - 1) as f32 } else { 0.0 };
                let po = off * phase_amt * PI;
                let modv = (if p.lfo1_on { self.ph1.sin() * p.lfo1_int } else { 0.0 })
                    + (if p.lfo2_on { (self.ph2 + po).sin() * p.lfo2_int } else { 0.0 })
                    + (if p.rand_on { self.rnd_val * p.rand_int } else { 0.0 });
                let d = (0.010 + v as f32 * 0.0012) * sr + modv * 0.00008 * sr;
                let d = d.clamp(1.0, (sr * 0.07) as f32);
                let pan = if nv > 1 { (off - 0.5) * spread } else { 0.0 };
                let gl = (0.5 - pan * 0.5).clamp(0.0, 1.0);
                let gr = (0.5 + pan * 0.5).clamp(0.0, 1.0);
                sum_l += self.dl[0].read(d) * gl;
                sum_r += self.dl[1].read(d) * gr;
            }
            let wl = sum_l * norm;
            let wr = sum_r * norm;
            l[i] = l[i] * (1.0 - m) + wl * m;
            r[i] = r[i] * (1.0 - m) + wr * m;
        }
    }
}

// ── Flanger ─────────────────────────────────────────────────────────────────

/// Parametri del Flanger.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlangerParams {
    pub sync: bool,
    pub rate: f32,
    pub intensity: f32,
    pub feedback: f32,
    pub mix: f32,
}

impl Default for FlangerParams {
    fn default() -> Self {
        FlangerParams { sync: false, rate: 0.5, intensity: 50.0, feedback: 40.0, mix: 50.0 }
    }
}

/// Flanger con feedback.
#[derive(Clone)]
pub struct Flanger {
    sr: f32,
    dl: [DelayLine; 2],
    phase: f32,
    fb: [f32; 2],
    pub params: FlangerParams,
}

impl Flanger {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        Flanger {
            sr,
            dl: [DelayLine::new((sr * 0.03) as usize + 8), DelayLine::new((sr * 0.03) as usize + 8)],
            phase: 0.0,
            fb: [0.0; 2],
            params: FlangerParams::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        let n = (sr * 0.03) as usize + 8;
        self.dl = [DelayLine::new(n), DelayLine::new(n)];
        self.reset();
    }

    pub fn reset(&mut self) {
        for d in self.dl.iter_mut() {
            d.reset();
        }
        self.phase = 0.0;
        self.fb = [0.0; 2];
    }

    pub fn set_params(&mut self, p: FlangerParams) {
        self.params = p;
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let rate = if p.sync {
            sync_hz(p.rate.max(0.0).min(20.0) as u8, bpm)
        } else {
            p.rate.clamp(0.02, 20.0)
        };
        let depth = p.intensity.clamp(0.0, 100.0) * 0.01 * 0.006 * sr;
        let base = 0.0006 * sr + depth * 0.5;
        let fb = p.feedback.clamp(-100.0, 100.0) * 0.01;
        let m = p.mix.clamp(0.0, 100.0) * 0.01;
        for i in 0..n {
            self.phase += TAU * rate / sr;
            if self.phase >= TAU {
                self.phase -= TAU;
            }
            let dl = base + depth * (0.5 + 0.5 * self.phase.sin());
            let dr = base + depth * (0.5 + 0.5 * (self.phase + PI * 0.5).sin());
            let wl = self.dl[0].process(l[i] + self.fb[0] * fb, dl);
            let wr = self.dl[1].process(r[i] + self.fb[1] * fb, dr);
            self.fb[0] = wl;
            self.fb[1] = wr;
            l[i] = l[i] * (1.0 - m) + wl * m;
            r[i] = r[i] * (1.0 - m) + wr * m;
        }
    }
}

// ── Microphaser ─────────────────────────────────────────────────────────────

/// Parametri del Microphaser.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MicrophaserParams {
    pub sync: bool,
    pub rate: f32,
    pub intensity: f32,
    pub feedback: f32,
}

impl Default for MicrophaserParams {
    fn default() -> Self {
        MicrophaserParams { sync: false, rate: 0.5, intensity: 50.0, feedback: 30.0 }
    }
}

/// Microphaser a quattro stadi con feedback.
#[derive(Clone)]
pub struct Microphaser {
    sr: f32,
    ap: [[Ap1; 4]; 2],
    phase: f32,
    fb: [f32; 2],
    pub params: MicrophaserParams,
}

impl Microphaser {
    pub fn new(sr: f32) -> Self {
        let mut m = Microphaser {
            sr: sr.max(1.0),
            ap: [[Ap1::default(); 4]; 2],
            phase: 0.0,
            fb: [0.0; 2],
            params: MicrophaserParams::default(),
        };
        m.set_params(m.params);
        m
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.set_params(self.params);
        self.reset();
    }

    pub fn reset(&mut self) {
        for ch in self.ap.iter_mut() {
            for a in ch.iter_mut() {
                a.reset();
            }
        }
        self.phase = 0.0;
        self.fb = [0.0; 2];
    }

    pub fn set_params(&mut self, p: MicrophaserParams) {
        self.params = p;
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let rate = if p.sync {
            sync_hz(p.rate.max(0.0).min(20.0) as u8, bpm)
        } else {
            p.rate.clamp(0.02, 20.0)
        };
        let depth = p.intensity.clamp(0.0, 100.0) * 0.01;
        let fb = p.feedback.clamp(0.0, 100.0) * 0.01;
        for i in 0..n {
            self.phase += TAU * rate / sr;
            if self.phase >= TAU {
                self.phase -= TAU;
            }
            for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
                let ph = self.phase + if ch == 1 { PI * 0.5 } else { 0.0 };
                let f = 200.0 * (1.0 + depth * 12.0 * (0.5 + 0.5 * ph.sin()));
                for a in self.ap[ch].iter_mut() {
                    a.set_freq(f, sr);
                }
                let mut y = buf[i] + self.fb[ch] * fb;
                for a in self.ap[ch].iter_mut() {
                    y = a.process(y);
                }
                self.fb[ch] = y;
                buf[i] = buf[i] * 0.5 + y * 0.5;
            }
        }
    }
}

// ── Modulation Delay ────────────────────────────────────────────────────────

/// Parametri del Modulation Delay.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModDelayParams {
    pub intensity: f32,
    pub time_ms: f32,
    pub feedback: f32,
    pub de_warble: bool,
    pub constant_mod: bool,
    pub d_mode: bool,
    pub rate1: f32,
    pub rate2: f32,
    pub link: bool,
    pub lfo_mix: f32,
    pub phase: f32,
    pub distribution: u8,
    pub filter: bool,
    pub low_cut: f32,
    pub high_cut: f32,
    pub volume_mod: f32,
    pub out_mix: f32,
}

impl Default for ModDelayParams {
    fn default() -> Self {
        ModDelayParams {
            intensity: 40.0,
            time_ms: 12.0,
            feedback: 20.0,
            de_warble: false,
            constant_mod: false,
            d_mode: false,
            rate1: 0.6,
            rate2: 1.4,
            link: true,
            lfo_mix: 50.0,
            phase: 90.0,
            distribution: 0,
            filter: false,
            low_cut: 100.0,
            high_cut: 8000.0,
            volume_mod: 0.0,
            out_mix: 50.0,
        }
    }
}

/// Delay modulato con due LFO, feedback e filtri.
#[derive(Clone)]
pub struct ModDelay {
    sr: f32,
    dl: [DelayLine; 2],
    ph1: f32,
    ph2: f32,
    fb: [f32; 2],
    ap: [Ap1; 2],
    lp: [Biquad; 2],
    hp: [Biquad; 2],
    pub params: ModDelayParams,
}

impl ModDelay {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let mut m = ModDelay {
            sr,
            dl: [DelayLine::new((sr * 0.25) as usize + 8), DelayLine::new((sr * 0.25) as usize + 8)],
            ph1: 0.0,
            ph2: 0.0,
            fb: [0.0; 2],
            ap: [Ap1::default(); 2],
            lp: [Biquad::default(); 2],
            hp: [Biquad::default(); 2],
            params: ModDelayParams::default(),
        };
        m.set_params(m.params);
        m
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        let n = (sr * 0.25) as usize + 8;
        self.dl = [DelayLine::new(n), DelayLine::new(n)];
        self.set_params(self.params);
        self.reset();
    }

    pub fn reset(&mut self) {
        for d in self.dl.iter_mut() {
            d.reset();
        }
        for f in self.ap.iter_mut() {
            f.reset();
        }
        for f in self.lp.iter_mut() {
            f.reset();
        }
        for f in self.hp.iter_mut() {
            f.reset();
        }
        self.ph1 = 0.0;
        self.ph2 = 0.0;
        self.fb = [0.0; 2];
    }

    pub fn set_params(&mut self, p: ModDelayParams) {
        self.params = p;
        let sr = self.sr;
        // Filter (manuale): passa-tutto con 90° a Low Cut (sinistra) e High Cut (destra).
        self.ap[0].set_freq(p.low_cut, sr);
        self.ap[1].set_freq(p.high_cut, sr);
        // D-Mode: filtraggio spaziale fisso del segnale bagnato
        for f in self.lp.iter_mut() {
            f.lowpass(8000.0, 0.707, sr);
        }
        for f in self.hp.iter_mut() {
            f.highpass(180.0, 0.707, sr);
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], _bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let base = (p.time_ms.clamp(0.1, 200.0) * 0.001 * sr).max(2.0);
        let mut depth = p.intensity.clamp(0.0, 100.0) * 0.01 * base * 0.45;
        let mix = p.lfo_mix.clamp(0.0, 100.0) * 0.01;
        let r1 = p.rate1.clamp(0.01, 20.0);
        let r2 = p.rate2.clamp(0.01, 20.0);
        if p.constant_mod {
            depth /= 1.0 + (r1 + r2) * 0.5;
        }
        let fb = p.feedback.clamp(-100.0, 100.0) * 0.01;
        let phase_r = p.phase.clamp(-180.0, 180.0) * PI / 180.0;
        // Distribuzione: offset di fase aggiuntivo per il canale destro.
        let dist_r = match p.distribution {
            1 => PI,
            2 => PI * 0.5,
            3 | 4 => PI * 0.25,
            _ => 0.0,
        };
        let m = p.out_mix.clamp(-100.0, 100.0) * 0.01;
        let vmod = p.volume_mod.clamp(0.0, 100.0) * 0.01;
        for i in 0..n {
            self.ph1 += TAU * r1 / sr;
            self.ph2 += TAU * r2 / sr;
            if self.ph1 >= TAU {
                self.ph1 -= TAU;
            }
            if self.ph2 >= TAU {
                self.ph2 -= TAU;
            }
            for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
                let ph = (if ch == 1 && p.link { phase_r } else { 0.0 })
                    + if ch == 1 { dist_r } else { 0.0 };
                let lfo = self.ph1.sin() * (1.0 - mix) + self.ph2.sin() * mix;
                let lfo = if ch == 1 { (self.ph1 + ph).sin() * (1.0 - mix) + (self.ph2 + ph).sin() * mix } else { lfo };
                // +1: la linea scrive prima di leggere, il ritardo effettivo è d − 1
                let d = (base + depth * lfo).clamp(1.0, (sr * 0.24) as f32) + 1.0;
                let dry_in = buf[i] + self.fb[ch] * fb;
                let wet = if p.de_warble {
                    // Due letture in opposizione di fase: la media annulla il
                    // Doppler mantenendo il movimento del comb.
                    let d2 = (base - depth * lfo).clamp(1.0, (sr * 0.24) as f32) + 1.0;
                    self.dl[ch].write(dry_in);
                    (self.dl[ch].read(d) + self.dl[ch].read(d2)) * 0.5
                } else {
                    self.dl[ch].process(dry_in, d)
                };
                self.fb[ch] = wet;
                let mut w = wet;
                if p.filter {
                    w = self.ap[ch].process(w);
                }
                if p.d_mode {
                    // stile «Dimension»: bagnato a banda limitata, in controfase a destra
                    w = self.hp[ch].process(self.lp[ch].process(w));
                    if ch == 1 {
                        w = -w;
                    }
                }
                let amp = 1.0 - vmod * 0.5 * (0.5 + 0.5 * lfo);
                buf[i] = buf[i] * (1.0 - m.abs()) + w * m * amp;
            }
        }
    }
}

// ── Phaser ──────────────────────────────────────────────────────────────────

/// Parametri del Phaser.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhaserParams {
    pub stages: u8,
    pub sweep_mode: u8,
    pub ceiling: f32,
    pub floor: f32,
    pub rate1: f32,
    pub sync1: bool,
    pub rate2: f32,
    pub sync2: bool,
    pub phase: f32,
    pub lfo_mix: f32,
    pub distribution: u8,
    pub level: f32,
    pub warmth: bool,
    pub low_cut: f32,
    pub high_cut: f32,
    pub filter: bool,
    pub out_mix: f32,
}

impl Default for PhaserParams {
    fn default() -> Self {
        PhaserParams {
            stages: 6,
            sweep_mode: 0,
            ceiling: 8000.0,
            floor: 200.0,
            rate1: 0.5,
            sync1: false,
            rate2: 0.9,
            sync2: false,
            phase: 90.0,
            lfo_mix: 50.0,
            distribution: 0,
            level: 40.0,
            warmth: false,
            low_cut: 20.0,
            high_cut: 20000.0,
            filter: false,
            out_mix: 50.0,
        }
    }
}

/// Phaser a stadi variabili con inviluppo e filtri.
#[derive(Clone)]
pub struct Phaser {
    sr: f32,
    ap: [[Ap1; 12]; 2],
    comb: [DelayLine; 2],
    ph1: f32,
    ph2: f32,
    env: f32,
    fb: [f32; 2],
    lp: [Biquad; 2],
    hp: [Biquad; 2],
    pub params: PhaserParams,
}

impl Phaser {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let mut p = Phaser {
            sr,
            ap: [[Ap1::default(); 12]; 2],
            comb: [DelayLine::new((sr * 0.05) as usize + 8), DelayLine::new((sr * 0.05) as usize + 8)],
            ph1: 0.0,
            ph2: 0.0,
            env: 0.0,
            fb: [0.0; 2],
            lp: [Biquad::default(); 2],
            hp: [Biquad::default(); 2],
            params: PhaserParams::default(),
        };
        p.set_params(p.params);
        p
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        let n = (sr * 0.05) as usize + 8;
        self.comb = [DelayLine::new(n), DelayLine::new(n)];
        self.set_params(self.params);
        self.reset();
    }

    pub fn reset(&mut self) {
        for ch in self.ap.iter_mut() {
            for a in ch.iter_mut() {
                a.reset();
            }
        }
        for d in self.comb.iter_mut() {
            d.reset();
        }
        for f in self.lp.iter_mut() {
            f.reset();
        }
        for f in self.hp.iter_mut() {
            f.reset();
        }
        self.ph1 = 0.0;
        self.ph2 = 0.0;
        self.env = 0.0;
        self.fb = [0.0; 2];
    }

    pub fn set_params(&mut self, p: PhaserParams) {
        self.params = p;
        let sr = self.sr;
        for f in self.lp.iter_mut() {
            f.lowpass(p.high_cut, 0.707, sr);
        }
        for f in self.hp.iter_mut() {
            f.highpass(p.low_cut, 0.707, sr);
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let stages = p.stages.clamp(4, 12) as usize;
        let r1 = if p.sync1 {
            sync_hz(p.rate1.max(0.0).min(20.0) as u8, bpm)
        } else {
            p.rate1.clamp(0.01, 20.0)
        };
        let r2 = if p.sync2 {
            sync_hz(p.rate2.max(0.0).min(20.0) as u8, bpm)
        } else {
            p.rate2.clamp(0.01, 20.0)
        };
        let mix = p.lfo_mix.clamp(0.0, 100.0) * 0.01;
        let floor = p.floor.clamp(20.0, sr * 0.4);
        let ceil = p.ceiling.clamp(floor + 10.0, sr * 0.45);
        let phase_r = p.phase.clamp(-180.0, 180.0) * PI / 180.0;
        let level = p.level.clamp(0.0, 100.0) * 0.01;
        let out_mix = p.out_mix.clamp(-100.0, 100.0) * 0.01;
        let dist = match p.distribution {
            1 => 0.5,
            2 => 1.0,
            _ => 0.0,
        };
        for i in 0..n {
            self.ph1 += TAU * r1 / sr;
            self.ph2 += TAU * r2 / sr;
            if self.ph1 >= TAU {
                self.ph1 -= TAU;
            }
            if self.ph2 >= TAU {
                self.ph2 -= TAU;
            }
            let peak = l[i].abs().max(r[i].abs());
            let a_env = (-1.0 / (0.02 * sr)).exp();
            self.env = peak + a_env * (self.env - peak);
            let env_amt = (self.env * 4.0).min(1.0);
            for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
                let ph = if ch == 1 { phase_r } else { 0.0 };
                let lfo = (self.ph1 + ph).sin() * (1.0 - mix) + (self.ph2 + ph).sin() * mix;
                let lfo = match p.sweep_mode {
                    1 => env_amt * 2.0 - 1.0,
                    2 => lfo * 0.5 + (env_amt * 2.0 - 1.0) * 0.5,
                    _ => lfo,
                };
                let lfo = lfo + if ch == 1 { dist } else { 0.0 };
                let f = floor * (ceil / floor).powf((lfo * 0.5 + 0.5).clamp(0.0, 1.0));
                let mut y = buf[i] + self.fb[ch] * level;
                if stages % 2 == 1 {
                    // Stadio dispari: filtraggio a pettine.
                    let d = (sr / f).clamp(1.0, (sr * 0.04) as f32);
                    y = self.comb[ch].process(y, d) * 0.7 + y * 0.3;
                } else {
                    for a in self.ap[ch][..stages].iter_mut() {
                        a.set_freq(f, sr);
                        y = a.process(y);
                    }
                }
                if p.warmth {
                    y = (y * 1.6).tanh() * 0.7;
                }
                self.fb[ch] = y;
                let mut w = y;
                if p.filter {
                    w = self.lp[ch].process(w);
                    w = self.hp[ch].process(w);
                }
                buf[i] = buf[i] * (1.0 - out_mix.abs()) + w * out_mix;
            }
        }
    }
}

// ── Ringshifter ─────────────────────────────────────────────────────────────

/// Parametri del Ringshifter.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RingshifterParams {
    pub mode: u8,
    pub frequency: f32,
    pub lin_exp: bool,
    pub env_freq: f32,
    pub lfo_freq: f32,
    pub delay_sync: bool,
    pub delay_time: f32,
    pub delay_level: f32,
    pub delay_low_cut: f32,
    pub delay_high_cut: f32,
    pub lfo_on: bool,
    pub lfo_symmetry: f32,
    pub lfo_smooth: f32,
    pub lfo_rate: f32,
    pub lfo_sync: bool,
    pub env_on: bool,
    pub env_sensitivity: f32,
    pub env_attack: f32,
    pub env_decay: f32,
    pub dry_wet: f32,
    pub feedback: f32,
    pub stereo_width: f32,
    pub env_dw: f32,
    pub lfo_dw: f32,
}

impl Default for RingshifterParams {
    fn default() -> Self {
        RingshifterParams {
            mode: 0,
            frequency: 200.0,
            lin_exp: false,
            env_freq: 0.0,
            lfo_freq: 0.0,
            delay_sync: false,
            delay_time: 0.0,
            delay_level: 0.0,
            delay_low_cut: 20.0,
            delay_high_cut: 20000.0,
            lfo_on: false,
            lfo_symmetry: 0.0,
            lfo_smooth: 0.0,
            lfo_rate: 0.5,
            lfo_sync: false,
            env_on: false,
            env_sensitivity: 50.0,
            env_attack: 10.0,
            env_decay: 200.0,
            dry_wet: 50.0,
            feedback: 0.0,
            stereo_width: 100.0,
            env_dw: 0.0,
            lfo_dw: 0.0,
        }
    }
}

/// Ring modulator e frequency shifter.
#[derive(Clone)]
pub struct Ringshifter {
    sr: f32,
    quad: [Quad; 2],
    osc: [f32; 2],
    lfo: f32,
    env: f32,
    dl: [DelayLine; 2],
    lp: [Biquad; 2],
    hp: [Biquad; 2],
    fb: [f32; 2],
    pub params: RingshifterParams,
}

impl Ringshifter {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let mut r = Ringshifter {
            // `sr` parte da 0 così `set_sample_rate` esegue davvero
            // l'inizializzazione (i filtri in quadratura, i delay, i filtri).
            sr: 0.0,
            quad: [Quad::default(); 2],
            osc: [0.0; 2],
            lfo: 0.0,
            env: 0.0,
            dl: [DelayLine::new((sr * 0.5) as usize + 8), DelayLine::new((sr * 0.5) as usize + 8)],
            lp: [Biquad::default(); 2],
            hp: [Biquad::default(); 2],
            fb: [0.0; 2],
            params: RingshifterParams::default(),
        };
        r.set_sample_rate(sr);
        r
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        for q in self.quad.iter_mut() {
            q.set_sample_rate(sr);
        }
        let n = (sr * 0.5) as usize + 8;
        self.dl = [DelayLine::new(n), DelayLine::new(n)];
        self.set_params(self.params);
        self.reset();
    }

    pub fn reset(&mut self) {
        for q in self.quad.iter_mut() {
            q.reset();
        }
        for d in self.dl.iter_mut() {
            d.reset();
        }
        for f in self.lp.iter_mut() {
            f.reset();
        }
        for f in self.hp.iter_mut() {
            f.reset();
        }
        self.osc = [0.0; 2];
        self.lfo = 0.0;
        self.env = 0.0;
        self.fb = [0.0; 2];
    }

    pub fn set_params(&mut self, p: RingshifterParams) {
        self.params = p;
        let sr = self.sr;
        for f in self.lp.iter_mut() {
            f.lowpass(p.delay_high_cut, 0.707, sr);
        }
        for f in self.hp.iter_mut() {
            f.highpass(p.delay_low_cut, 0.707, sr);
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        self.process_key(l, r, bpm, None);
    }

    /// Processa con un eventuale segnale di side-chain: nella modalità
    /// «Side Chain Ring Mod» (3) il segnale chiave sostituisce l'oscillatore.
    pub fn process_key(
        &mut self,
        l: &mut [f32],
        r: &mut [f32],
        bpm: f32,
        key: Option<(&[f32], &[f32])>,
    ) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let lfo_rate = if p.lfo_sync {
            sync_hz(p.lfo_rate.max(0.0).min(20.0) as u8, bpm)
        } else {
            p.lfo_rate.clamp(0.01, 20.0)
        };
        let delay_s = if p.delay_sync {
            note_beats(p.delay_time.max(0.0).min(20.0) as u8) * 60.0 / bpm.max(1.0)
        } else {
            p.delay_time.clamp(0.0, 500.0) * 0.001
        };
        // retroazione limitata sotto l'unità: al 100% fischia ma resta stabile
        let fb = p.feedback.clamp(0.0, 100.0) * 0.0095;
        let width = p.stereo_width.clamp(0.0, 200.0) * 0.01;
        let base_dw = p.dry_wet.clamp(0.0, 100.0) * 0.01;
        let env_sens = p.env_sensitivity.clamp(0.0, 100.0) * 0.01;
        let atk = (-1.0 / ((p.env_attack.clamp(0.1, 500.0) * 0.001) * sr)).exp();
        let dec = (-1.0 / ((p.env_decay.clamp(0.1, 2000.0) * 0.001) * sr)).exp();
        for i in 0..n {
            // Inviluppo sul segnale d'ingresso.
            let peak = l[i].abs().max(r[i].abs());
            let c = if peak > self.env { atk } else { dec };
            self.env = peak + c * (self.env - peak);
            // LFO.
            self.lfo += TAU * lfo_rate / sr;
            if self.lfo >= TAU {
                self.lfo -= TAU;
            }
            let lfo = if p.lfo_on {
                lfo_shape(self.lfo, p.lfo_symmetry, p.lfo_smooth)
            } else {
                0.0
            };
            let env_mod = if p.env_on { self.env * env_sens } else { 0.0 };
            let dw = (base_dw
                + lfo * p.lfo_dw.clamp(0.0, 100.0) * 0.01
                + env_mod * p.env_dw.clamp(0.0, 100.0) * 0.01)
                .clamp(0.0, 1.0);
            for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
                let dir = if p.mode == 1 && ch == 1 { -1.0 } else { 1.0 };
                let mut f = p.frequency.clamp(-8000.0, 8000.0);
                if p.lin_exp {
                    f *= 2.0f32.powf(lfo * p.lfo_freq.clamp(0.0, 100.0) * 0.01);
                } else {
                    f += lfo * p.lfo_freq.clamp(0.0, 100.0) * 0.01 * 4000.0;
                }
                f += env_mod * p.env_freq.clamp(0.0, 100.0) * 0.01 * 4000.0;
                f *= dir;
                self.osc[ch] += TAU * f / sr;
                self.osc[ch] = self.osc[ch].rem_euclid(TAU);
                let x = buf[i] + self.fb[ch] * fb;
                let wet = match p.mode {
                    0 | 1 => {
                        let (a, b) = self.quad[ch].process(x);
                        let (s, c) = self.osc[ch].sin_cos();
                        a * c + b * s
                    }
                    2 => x * self.osc[ch].sin(),
                    _ => {
                        // Side Chain Ring Mod: il modulatore è il segnale chiave.
                        if let Some((kl, kr)) = key {
                            let kv = if ch == 0 { kl.get(i) } else { kr.get(i) }
                                .copied()
                                .unwrap_or(0.0)
                                .clamp(-1.0, 1.0);
                            x * kv
                        } else {
                            x * self.osc[ch].sin()
                        }
                    }
                };
                let mut y = if delay_s > 0.0 {
                    let d = (delay_s * sr).max(1.0);
                    let delayed = self.dl[ch].process(wet, d);
                    let mut dly = self.lp[ch].process(delayed);
                    dly = self.hp[ch].process(dly);
                    wet * (1.0 - p.delay_level * 0.01) + dly * (p.delay_level * 0.01)
                } else {
                    wet
                };
                // saturazione morbida nell'anello di retroazione
                self.fb[ch] = (y * 0.5).tanh() * 2.0;
                if p.mode == 2 || p.mode == 3 {
                    y *= 0.7;
                }
                let _ = width;
                buf[i] = buf[i] * (1.0 - dw) + y * dw;
            }
            // Larghezza stereo sul solo segnale bagnato: ricostruisce il side.
            let ml = (l[i] + r[i]) * 0.5;
            let sl = (l[i] - r[i]) * 0.5 * width;
            l[i] = ml + sl;
            r[i] = ml - sl;
        }
    }
}

// ── Rotor Cabinet ───────────────────────────────────────────────────────────

/// Tipi di cassa del Rotor Cabinet.
pub const ROTOR_CABINETS: [&str; 7] = [
    "Legno",
    "Aperto",
    "Singolo",
    "Diviso",
    "Legno + Tromba IR",
    "Aperto + Tromba IR",
    "Diviso + Tromba IR",
];
/// Controlli del motore.
pub const ROTOR_MOTORS: [&str; 4] = ["Normale", "Invertito", "Vintage", "Sincronizzato"];
/// Tipi di microfono.
pub const ROTOR_MICS: [&str; 3] = ["Dinamico", "Condensatore", "Mid-Side"];
/// Posizione del microfono.
pub const ROTOR_MIC_POS: [&str; 2] = ["Davanti", "Dietro"];

/// Parametri del Rotor Cabinet.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RotorParams {
    pub rotation: u8,
    pub cabinet: u8,
    pub deflector: bool,
    pub acceleration: f32,
    pub max_rate: f32,
    pub motor: u8,
    pub mic_type: u8,
    pub mic_position: u8,
    pub horn: f32,
    pub drum: f32,
    pub distance: f32,
    pub angle: f32,
    pub balance: f32,
}

impl Default for RotorParams {
    fn default() -> Self {
        RotorParams {
            rotation: 0,
            cabinet: 0,
            deflector: true,
            acceleration: 50.0,
            max_rate: 50.0,
            motor: 0,
            mic_type: 0,
            mic_position: 0,
            horn: 50.0,
            drum: 50.0,
            distance: 30.0,
            angle: 90.0,
            balance: 50.0,
        }
    }
}

/// Simulazione di cassa rotante.
#[derive(Clone)]
pub struct Rotor {
    sr: f32,
    horn_ph: f32,
    drum_ph: f32,
    horn_rate: f32,
    drum_rate: f32,
    horn_dl: [DelayLine; 2],
    drum_dl: [DelayLine; 2],
    horn_hp: [Biquad; 2],
    drum_lp: [Biquad; 2],
    color: [Biquad; 2],
    pub params: RotorParams,
}

impl Rotor {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let mut r = Rotor {
            sr,
            horn_ph: 0.0,
            drum_ph: 0.0,
            horn_rate: 0.0,
            drum_rate: 0.0,
            horn_dl: [DelayLine::new(512), DelayLine::new(512)],
            drum_dl: [DelayLine::new(512), DelayLine::new(512)],
            horn_hp: [Biquad::default(); 2],
            drum_lp: [Biquad::default(); 2],
            color: [Biquad::default(); 2],
            params: RotorParams::default(),
        };
        r.set_params(r.params);
        r
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        self.horn_dl = [DelayLine::new(1024), DelayLine::new(1024)];
        self.drum_dl = [DelayLine::new(1024), DelayLine::new(1024)];
        self.set_params(self.params);
        self.reset();
    }

    pub fn reset(&mut self) {
        for d in self.horn_dl.iter_mut() {
            d.reset();
        }
        for d in self.drum_dl.iter_mut() {
            d.reset();
        }
        for f in self.horn_hp.iter_mut() {
            f.reset();
        }
        for f in self.drum_lp.iter_mut() {
            f.reset();
        }
        for f in self.color.iter_mut() {
            f.reset();
        }
        self.horn_ph = 0.0;
        self.drum_ph = 0.0;
        self.horn_rate = 0.0;
        self.drum_rate = 0.0;
    }

    pub fn set_params(&mut self, p: RotorParams) {
        self.params = p;
        let sr = self.sr;
        let xover = match p.cabinet {
            2 => 2000.0,
            _ => 800.0,
        };
        for f in self.horn_hp.iter_mut() {
            f.highpass(xover, 0.707, sr);
        }
        for f in self.drum_lp.iter_mut() {
            f.lowpass(xover, 0.707, sr);
        }
        for f in self.color.iter_mut() {
            let hz = match p.mic_type {
                1 => 12000.0,
                2 => 6000.0,
                _ => 9000.0,
            };
            f.lowpass(hz, 0.707, sr);
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], _bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let (fast_h, slow_h) = match p.cabinet {
            2 => (7.2, 0.9),
            3 => (6.0, 0.7),
            4..=6 => (6.8, 0.8),
            _ => (6.8, 0.75),
        };
        let (fast_d, slow_d) = match p.cabinet {
            2 => (7.2, 0.9),
            3 => (5.4, 0.6),
            _ => (5.7, 0.68),
        };
        let target_h = match p.rotation {
            1 => 0.0,
            2 => fast_h * (0.5 + p.max_rate * 0.01),
            _ => slow_h * (0.5 + p.max_rate * 0.01),
        };
        let target_d = match p.rotation {
            1 => 0.0,
            2 => fast_d * (0.5 + p.max_rate * 0.01),
            _ => slow_d * (0.5 + p.max_rate * 0.01),
        };
        let target_d = if p.motor == 1 { -target_d } else { target_d };
        let acc = p.acceleration.clamp(0.0, 100.0);
        let k = 1.0 / (0.02 + acc * 0.02) / sr;
        let balance = p.balance.clamp(0.0, 100.0) * 0.01;
        let deflect = if p.deflector { 1.0 } else { 0.45 };
        let angle = p.angle.clamp(0.0, 180.0) * PI / 180.0;
        let dist = p.distance.clamp(0.0, 100.0) * 0.01;
        let horn_w = p.horn.clamp(0.0, 100.0) * 0.01;
        let drum_w = p.drum.clamp(0.0, 100.0) * 0.01;
        let mic_gain = match p.mic_type {
            1 => 0.9,
            2 => 0.85,
            _ => 1.0,
        };
        for i in 0..n {
            self.horn_rate += (target_h - self.horn_rate) * k;
            self.drum_rate += (target_d - self.drum_rate) * k;
            self.horn_ph += TAU * self.horn_rate / sr;
            self.drum_ph += TAU * self.drum_rate / sr;
            if self.horn_ph >= TAU {
                self.horn_ph -= TAU;
            }
            if self.drum_ph >= TAU {
                self.drum_ph -= TAU;
            }
            let hs = self.horn_ph.sin();
            let hc = self.horn_ph.cos();
            let ds = self.drum_ph.sin();
            let dc = self.drum_ph.cos();
            let hdl = (1.0 + hs * 1.2 * deflect) * 0.0008 * sr;
            let ddl = (1.0 + ds * 1.2) * 0.0009 * sr;
            let mut hl = [0.0f32; 2];
            let mut dl = [0.0f32; 2];
            for ch in 0..2 {
                let hx = self.horn_hp[ch].process(if ch == 0 { l[i] } else { r[i] });
                let dx = self.drum_lp[ch].process(if ch == 0 { l[i] } else { r[i] });
                hl[ch] = self.horn_dl[ch].process(hx, hdl) * (0.6 + 0.4 * hc.abs());
                dl[ch] = self.drum_dl[ch].process(dx, ddl) * (0.6 + 0.4 * dc.abs());
            }
            // Angolo dei microfoni e posizione.
            let spread = angle.sin() * 0.5;
            let front = if p.mic_position == 0 { 1.0 } else { 0.7 };
            let mut wl = (hl[0] * (0.5 + spread) + hl[1] * (0.5 - spread)) * horn_w * front;
            let mut wr = (hl[0] * (0.5 - spread) + hl[1] * (0.5 + spread)) * horn_w * front;
            wl += (dl[0] * (0.5 + spread * 0.5) + dl[1] * (0.5 - spread * 0.5)) * drum_w * front;
            wr += (dl[0] * (0.5 - spread * 0.5) + dl[1] * (0.5 + spread * 0.5)) * drum_w * front;
            wl = self.color[0].process(wl) * mic_gain;
            wr = self.color[1].process(wr) * mic_gain;
            let g = 0.7 * (1.0 - dist * 0.35);
            l[i] = l[i] * (1.0 - balance) * g + wl * balance;
            r[i] = r[i] * (1.0 - balance) * g + wr * balance;
        }
    }
}

// ── Scanner Vibrato ─────────────────────────────────────────────────────────

/// Tipi dello Scanner Vibrato.
pub const SCANNER_TYPES: [&str; 7] = ["V1", "V2", "V3", "C1", "C2", "C3", "C0"];

/// Parametri dello Scanner Vibrato.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScannerParams {
    pub kind: u8,
    pub depth: f32,
    pub stereo_phase: f32,
    pub rate_left: f32,
    pub rate_right: f32,
}

impl Default for ScannerParams {
    fn default() -> Self {
        ScannerParams { kind: 0, depth: 50.0, stereo_phase: 0.0, rate_left: 6.0, rate_right: 6.0 }
    }
}

/// Scanner vibrato a linea di ritardo a più stadi.
#[derive(Clone)]
pub struct Scanner {
    sr: f32,
    dl: [DelayLine; 2],
    ph: [f32; 2],
    pub params: ScannerParams,
}

impl Scanner {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        Scanner {
            sr,
            dl: [DelayLine::new((sr * 0.02) as usize + 8), DelayLine::new((sr * 0.02) as usize + 8)],
            ph: [0.0; 2],
            params: ScannerParams::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        let n = (sr * 0.02) as usize + 8;
        self.dl = [DelayLine::new(n), DelayLine::new(n)];
        self.reset();
    }

    pub fn reset(&mut self) {
        for d in self.dl.iter_mut() {
            d.reset();
        }
        self.ph = [0.0; 2];
    }

    pub fn set_params(&mut self, p: ScannerParams) {
        self.params = p;
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], _bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let kind = p.kind.min(6) as usize;
        let (is_chorus, intensity) = match kind {
            0 => (false, 1.0),
            1 => (false, 1.6),
            2 => (false, 2.2),
            3 => (true, 0.7),
            4 => (true, 1.0),
            5 => (true, 1.4),
            _ => (false, 0.0),
        };
        if intensity == 0.0 {
            return;
        }
        let depth = p.depth.clamp(0.0, 100.0) * 0.01;
        let free = p.stereo_phase < 0.0;
        let phase_r = if free { 0.0 } else { p.stereo_phase.clamp(0.0, 360.0) * PI / 180.0 };
        let rl = p.rate_left.clamp(0.1, 20.0);
        let rr = if free { p.rate_right.clamp(0.1, 20.0) } else { rl };
        let chorus_mix = if is_chorus { 0.5 + depth * 0.5 } else { 1.0 };
        for i in 0..n {
            for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
                let rate = if ch == 1 { rr } else { rl };
                self.ph[ch] += TAU * rate / sr;
                if self.ph[ch] >= TAU {
                    self.ph[ch] -= TAU;
                }
                let ph = self.ph[ch] + if ch == 1 { phase_r } else { 0.0 };
                // Linea a 6 stadi: la finestra rotante legge tra i tap.
                let step = 0.0011 * sr;
                // Scansione avanti e indietro sui 6 tap (0→5→0): con la rampa
                // 0..6 il passaggio dal tap 5 al tap 0 era un salto (clic).
                let u = ph.rem_euclid(TAU) / TAU;
                let scan = (1.0 - (2.0 * u - 1.0).abs()) * 5.0;
                let mut y = 0.0f32;
                for k in 0..6 {
                    let w = 1.0 - (scan - k as f32).abs().min(1.0);
                    if w > 0.0 {
                        let d = step * (k as f32 + 1.0) * (1.0 + 0.25 * depth * intensity);
                        y += self.dl[ch].read(d) * w;
                    }
                }
                self.dl[ch].write(buf[i]);
                // L'intensità agisce sulla profondità, non sul livello.
                let wet = y;
                buf[i] = buf[i] * (1.0 - chorus_mix) + wet * chorus_mix;
            }
        }
    }
}

// ── Spreader ────────────────────────────────────────────────────────────────

/// Parametri dello Spreader.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpreaderParams {
    pub rate: f32,
    pub intensity: f32,
    pub channel_delay: f32,
    pub mix: f32,
}

impl Default for SpreaderParams {
    fn default() -> Self {
        SpreaderParams { rate: 0.3, intensity: 40.0, channel_delay: 0.0, mix: 50.0 }
    }
}

/// Allargatore stereo a modulazione di frequenza.
#[derive(Clone)]
pub struct Spreader {
    sr: f32,
    quad: [Quad; 2],
    osc: [f32; 2],
    dl: [DelayLine; 2],
    pub params: SpreaderParams,
}

impl Spreader {
    pub fn new(sr: f32) -> Self {
        let mut s = Spreader {
            // `sr` parte da 0 così `set_sample_rate` esegue davvero
            // l'inizializzazione (i filtri in quadratura).
            sr: 0.0,
            quad: [Quad::default(); 2],
            osc: [0.0; 2],
            dl: [DelayLine::new(4096), DelayLine::new(4096)],
            params: SpreaderParams::default(),
        };
        s.set_sample_rate(sr);
        s
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        for q in self.quad.iter_mut() {
            q.set_sample_rate(sr);
        }
        self.dl = [DelayLine::new(4096), DelayLine::new(4096)];
        self.reset();
    }

    pub fn reset(&mut self) {
        for q in self.quad.iter_mut() {
            q.reset();
        }
        for d in self.dl.iter_mut() {
            d.reset();
        }
        self.osc = [0.0; 2];
    }

    pub fn set_params(&mut self, p: SpreaderParams) {
        self.params = p;
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], _bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let shift = p.intensity.clamp(0.0, 100.0) * 0.05;
        let delay = (p.channel_delay.clamp(0.0, 1000.0) * 0.001 * sr).max(1.0);
        let m = p.mix.clamp(0.0, 100.0) * 0.01;
        let rate = p.rate.clamp(0.01, 20.0);
        for i in 0..n {
            let lfo = (TAU * rate * i as f32 / sr).sin();
            for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
                let dir = if ch == 0 { 1.0 } else { -1.0 };
                let f = shift * dir * (1.0 + lfo * 0.5);
                self.osc[ch] += TAU * f / sr;
                self.osc[ch] = self.osc[ch].rem_euclid(TAU);
                let (a, b) = self.quad[ch].process(buf[i]);
                let (s, c) = self.osc[ch].sin_cos();
                let sh = a * c + b * s;
                let d = if ch == 1 { delay } else { 1.0 };
                let out = self.dl[ch].process(sh, d);
                buf[i] = buf[i] * (1.0 - m) + out * m;
            }
        }
    }
}

// ── Tremolo ─────────────────────────────────────────────────────────────────

/// Parametri del Tremolo.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TremoloParams {
    pub sync: bool,
    pub rate: f32,
    pub depth: f32,
    pub smoothing: f32,
    pub distribution: u8,
    pub offset: f32,
    pub symmetry: f32,
    pub phase: f32,
}

impl Default for TremoloParams {
    fn default() -> Self {
        TremoloParams {
            sync: false,
            rate: 4.0,
            depth: 50.0,
            smoothing: 0.0,
            distribution: 0,
            offset: 0.0,
            symmetry: 50.0,
            phase: 0.0,
        }
    }
}

/// Tremolo stereo con forma d'onda modellabile.
#[derive(Clone)]
pub struct Tremolo {
    sr: f32,
    ph: f32,
    /// Guadagno applicato, livellato (~1 ms): con Smoothing 0 l'onda quadra
    /// commutava il guadagno in un campione, con un clic a ogni fronte.
    gm: [f32; 2],
    pub params: TremoloParams,
}

impl Tremolo {
    pub fn new(sr: f32) -> Self {
        Tremolo { sr: sr.max(1.0), ph: 0.0, gm: [-1.0; 2], params: TremoloParams::default() }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
    }

    pub fn reset(&mut self) {
        self.ph = 0.0;
        self.gm = [-1.0; 2];
    }

    pub fn set_params(&mut self, p: TremoloParams) {
        self.params = p;
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let rate = if p.sync {
            sync_hz(p.rate.max(0.0).min(20.0) as u8, bpm)
        } else {
            p.rate.clamp(0.01, 20.0)
        };
        let depth = p.depth.clamp(0.0, 100.0) * 0.01;
        let phase_r = p.phase.clamp(-180.0, 180.0) * PI / 180.0;
        let dist = match p.distribution {
            1 => PI,
            2 => PI * 0.5,
            _ => 0.0,
        };
        // Forma d'onda del Tremolo: con Smoothing 0 il segnale è un'onda
        // quadra il cui duty cycle è dato da Symmetry (50% = quadra
        // simmetrica). Aumentando Smoothing i fronti si arrotondano fino
        // alla sinusoide.
        let duty = p.symmetry.clamp(0.0, 100.0) * 0.01;
        let smooth = p.smoothing.clamp(0.0, 100.0) * 0.01;
        let slew = 1.0 - (-1.0 / (0.0008 * sr)).exp();
        for i in 0..n {
            self.ph += TAU * rate / sr;
            if self.ph >= TAU {
                self.ph -= TAU;
            }
            for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
                let off = if ch == 1 { phase_r + dist } else { 0.0 };
                let ph = (self.ph + off).rem_euclid(TAU) / TAU;
                let square = if ph < duty { 1.0 } else { -1.0 };
                let sine = (ph * TAU).sin();
                let shape = square * (1.0 - smooth) + sine * smooth;
                let m = 1.0 - depth * (0.5 - 0.5 * shape);
                let m = (m + p.offset.clamp(-100.0, 100.0) * 0.01).clamp(0.0, 2.0);
                let g = &mut self.gm[ch];
                if *g < 0.0 {
                    *g = m;
                }
                *g += (m - *g) * slew;
                buf[i] *= *g;
            }
        }
    }
}

// ── Test ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48000.0;
    const BPM: f32 = 120.0;

    fn sine(n: usize, hz: f32, amp: f32) -> Vec<f32> {
        (0..n).map(|i| (TAU * hz * i as f32 / SR).sin() * amp).collect()
    }

    fn energy(v: &[f32]) -> f32 {
        v.iter().map(|x| x * x).sum()
    }

    fn rms(v: &[f32]) -> f32 {
        (energy(v) / v.len().max(1) as f32).sqrt()
    }

    fn zero_cross(v: &[f32]) -> usize {
        v.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count()
    }

    // ── Chorus ──

    #[test]
    fn chorus_modula_e_rispetta_il_mix() {
        let mut c = Chorus::new(SR);
        let mut p = ChorusParams { rate: 2.0, intensity: 80.0, mix: 100.0, ..Default::default() };
        c.set_params(p);
        let mut l = sine(12000, 440.0, 0.5);
        let mut r = l.clone();
        c.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.is_finite()));
        assert!(energy(&l) > 0.1, "il chorus non produce uscita");

        // Mix a zero: il segnale resta quello d'ingresso.
        let mut c2 = Chorus::new(SR);
        p.mix = 0.0;
        c2.set_params(p);
        let orig = sine(2048, 440.0, 0.5);
        let mut l2 = orig.clone();
        let mut r2 = orig.clone();
        c2.process(&mut l2, &mut r2, BPM);
        for i in 0..l2.len() {
            assert!((l2[i] - orig[i]).abs() < 1e-6, "mix 0 non è trasparente");
        }
    }

    #[test]
    fn chorus_intensita_cambia_il_ritardo() {
        let run = |intensity: f32| {
            let mut c = Chorus::new(SR);
            c.set_params(ChorusParams { rate: 3.0, intensity, mix: 100.0, d_mode: false });
            let mut l = sine(6000, 220.0, 0.5);
            let mut r = l.clone();
            c.process(&mut l, &mut r, BPM);
            rms(&l)
        };
        assert!((run(0.0) - run(100.0)).abs() > 1e-6, "l'intensità non agisce");
    }

    #[test]
    fn chorus_d_mode_colora() {
        let run = |d: bool| {
            let mut c = Chorus::new(SR);
            c.set_params(ChorusParams { rate: 1.0, intensity: 50.0, mix: 100.0, d_mode: d });
            let mut l = sine(8000, 300.0, 0.5);
            let mut r = l.clone();
            c.process(&mut l, &mut r, BPM);
            rms(&l)
        };
        assert!((run(true) - run(false)).abs() > 1e-6, "il D-Mode non colora");
    }

    // ── Ensemble ──

    #[test]
    fn ensemble_voci_e_lfo_agiscono() {
        let base = EnsembleParams { mix: 100.0, ..Default::default() };
        let run = |p: EnsembleParams| {
            let mut e = Ensemble::new(SR);
            e.set_params(p);
            let mut l = sine(8000, 330.0, 0.5);
            let mut r = l.clone();
            e.process(&mut l, &mut r, BPM);
            rms(&l)
        };
        let a = run(base);
        let mut b = base;
        b.voices = 8;
        let c = run(b);
        assert!((a - c).abs() > 1e-6, "il numero di voci non agisce");
        let mut d = base;
        d.lfo1_on = false;
        d.lfo2_on = false;
        d.rand_on = false;
        assert!((run(d) - a).abs() > 1e-6, "gli LFO non agiscono");
        let mut e = base;
        e.volume_comp = 100.0;
        assert!((run(e) - a).abs() > 1e-6, "la compensazione non agisce");
    }

    // ── Flanger ──

    #[test]
    fn flanger_feedback_e_mix_agiscono() {
        let run = |fb: f32, mix: f32| {
            let mut f = Flanger::new(SR);
            f.set_params(FlangerParams { sync: false, rate: 1.0, intensity: 80.0, feedback: fb, mix });
            let mut l = sine(8000, 440.0, 0.5);
            let mut r = l.clone();
            f.process(&mut l, &mut r, BPM);
            rms(&l)
        };
        assert!((run(80.0, 50.0) - run(-80.0, 50.0)).abs() > 1e-6, "il feedback non agisce");
        assert!((run(40.0, 0.0) - run(40.0, 100.0)).abs() > 1e-6, "il mix non agisce");
    }

    #[test]
    fn flanger_sync_usa_il_tempo() {
        let mut f = Flanger::new(SR);
        f.set_params(FlangerParams { sync: true, rate: 12.0, intensity: 60.0, feedback: 0.0, mix: 100.0 });
        let mut l = sine(4000, 440.0, 0.5);
        let mut r = l.clone();
        f.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.is_finite()));
    }

    // ── Microphaser ──

    #[test]
    fn microphaser_intensita_e_feedback() {
        let run = |intensity: f32, fb: f32| {
            let mut m = Microphaser::new(SR);
            m.set_params(MicrophaserParams { sync: false, rate: 2.0, intensity, feedback: fb });
            let mut l = sine(8000, 500.0, 0.5);
            let mut r = l.clone();
            m.process(&mut l, &mut r, BPM);
            rms(&l)
        };
        assert!((run(0.0, 30.0) - run(100.0, 30.0)).abs() > 1e-7, "l'intensità non agisce");
        assert!((run(50.0, 0.0) - run(50.0, 90.0)).abs() > 1e-7, "il feedback non agisce");
    }

    // ── Modulation Delay ──

    #[test]
    fn mod_delay_tempo_e_feedback() {
        let run = |time: f32, fb: f32| {
            let mut m = ModDelay::new(SR);
            m.set_params(ModDelayParams {
                intensity: 0.0,
                time_ms: time,
                feedback: fb,
                out_mix: 100.0,
                ..Default::default()
            });
            let mut l = vec![0.0f32; 12000];
            l[0] = 1.0;
            let mut r = l.clone();
            m.process(&mut l, &mut r, BPM);
            let at = (time * 0.001 * SR) as usize;
            let peak = l
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .map(|(i, _)| i)
                .unwrap_or(0);
            (l[at].abs(), peak, energy(&l))
        };
        let (a, pa, _) = run(10.0, 0.0);
        let (b, pb, _) = run(30.0, 0.0);
        assert!(a > 0.2 && b > 0.2, "il tempo non posiziona il delay: {a} {b}");
        assert!(
            pa.abs_diff((10.0 * 0.001 * SR) as usize) <= 2 && pb.abs_diff((30.0 * 0.001 * SR) as usize) <= 2,
            "il picco non è al tempo richiesto: {pa} {pb}"
        );
        assert!(run(20.0, 60.0).2 > run(20.0, 0.0).2 * 1.2, "il feedback non agisce");
    }

    #[test]
    fn mod_delay_filtri_e_volume_mod_agiscono() {
        let run = |p: ModDelayParams| {
            let mut m = ModDelay::new(SR);
            m.set_params(p);
            let mut l = sine(12000, 300.0, 0.5);
            let mut r = l.clone();
            m.process(&mut l, &mut r, BPM);
            rms(&l)
        };
        let base = ModDelayParams { intensity: 60.0, out_mix: 100.0, ..Default::default() };
        let a = run(base);
        let mut b = base;
        b.filter = true;
        assert!((run(b) - a).abs() > 1e-7, "il filtro non agisce");
        let mut c = base;
        c.volume_mod = 100.0;
        assert!((run(c) - a).abs() > 1e-7, "la volume mod non agisce");
        let mut d = base;
        d.de_warble = true;
        assert!((run(d) - a).abs() > 1e-7, "il de-warble non agisce");
        // Low/High Cut sono le frequenze del passa-tutto: agiscono con Filter acceso.
        let mut e = b;
        e.low_cut = 2000.0;
        e.high_cut = 4000.0;
        assert!((run(e) - run(b)).abs() > 1e-7, "i tagli non agiscono");
        let mut g = base;
        g.d_mode = true;
        assert!((run(g) - a).abs() > 1e-7, "il D-Mode non agisce");
    }

    // ── Phaser ──

    #[test]
    fn phaser_stadi_e_livello_agiscono() {
        let run = |stages: u8, level: f32, warmth: bool| {
            let mut p = Phaser::new(SR);
            p.set_params(PhaserParams { stages, level, warmth, ..Default::default() });
            let mut l = sine(8000, 440.0, 0.5);
            let mut r = l.clone();
            p.process(&mut l, &mut r, BPM);
            rms(&l)
        };
        assert!((run(4, 40.0, false) - run(12, 40.0, false)).abs() > 1e-7, "gli stadi non agiscono");
        assert!((run(6, 0.0, false) - run(6, 90.0, false)).abs() > 1e-7, "il livello non agisce");
        assert!((run(6, 40.0, true) - run(6, 40.0, false)).abs() > 1e-7, "il warmth non agisce");
    }

    #[test]
    fn phaser_ceiling_floor_e_sweep() {
        let run = |floor: f32, ceil: f32, mode: u8| {
            let mut p = Phaser::new(SR);
            p.set_params(PhaserParams {
                floor,
                ceiling: ceil,
                sweep_mode: mode,
                rate1: 2.0,
                ..Default::default()
            });
            let mut l = sine(8000, 440.0, 0.5);
            let mut r = l.clone();
            p.process(&mut l, &mut r, BPM);
            rms(&l)
        };
        assert!((run(100.0, 2000.0, 0) - run(1000.0, 8000.0, 0)).abs() > 1e-7, "il range non agisce");
        assert!((run(200.0, 5000.0, 0) - run(200.0, 5000.0, 1)).abs() > 1e-7, "lo sweep mode non agisce");
    }

    // ── Ringshifter ──

    #[test]
    fn ringshifter_freq_shift_e_ring_mod() {
        let run = |mode: u8, freq: f32| {
            let mut r = Ringshifter::new(SR);
            r.set_params(RingshifterParams { mode, frequency: freq, dry_wet: 100.0, ..Default::default() });
            let mut l = sine(8000, 440.0, 0.5);
            let mut rr = l.clone();
            r.process(&mut l, &mut rr, BPM);
            (zero_cross(&l), energy(&l))
        };
        let (z0, _) = run(0, 200.0);
        let (z1, _) = run(0, 0.0);
        assert!(z0 != z1, "lo shift di frequenza non cambia il segnale");
        let (_, e) = run(2, 300.0);
        assert!(e > 0.01, "il ring modulator non produce uscita");
    }

    #[test]
    fn ringshifter_lfo_env_e_delay_agiscono() {
        let base = RingshifterParams {
            mode: 0,
            frequency: 200.0,
            dry_wet: 100.0,
            ..Default::default()
        };
        let run = |p: RingshifterParams| {
            let mut r = Ringshifter::new(SR);
            r.set_params(p);
            let mut l = sine(8000, 440.0, 0.5);
            let mut rr = l.clone();
            r.process(&mut l, &mut rr, BPM);
            rms(&l)
        };
        let a = run(base);
        let mut b = base;
        b.lfo_on = true;
        b.lfo_rate = 3.0;
        b.lfo_freq = 100.0;
        assert!((run(b) - a).abs() > 1e-7, "l'LFO non agisce");
        let mut c = base;
        c.env_on = true;
        c.env_freq = 100.0;
        c.env_sensitivity = 100.0;
        assert!((run(c) - a).abs() > 1e-7, "l'inviluppo non agisce");
        let mut d = base;
        d.delay_time = 5.0;
        d.delay_level = 100.0;
        assert!((run(d) - a).abs() > 1e-7, "il delay non agisce");
        let mut e = base;
        e.feedback = 80.0;
        assert!((run(e) - a).abs() > 1e-7, "il feedback non agisce");
        let mut f = base;
        f.stereo_width = 200.0;
        let mut r = Ringshifter::new(SR);
        r.set_params(f);
        let mut l = sine(4000, 440.0, 0.5);
        let mut rr = vec![0.0f32; 4000];
        r.process(&mut l, &mut rr, BPM);
        let side: f32 = l.iter().zip(rr.iter()).map(|(a, b)| (a - b).abs()).sum();
        assert!(side > 0.01, "la larghezza stereo non agisce");
    }

    // ── Rotor Cabinet ──

    #[test]
    fn rotor_rotazione_e_balance_agiscono() {
        let run = |rotation: u8, balance: f32| {
            let mut r = Rotor::new(SR);
            r.set_params(RotorParams { rotation, balance, ..Default::default() });
            let mut l = sine(12000, 440.0, 0.5);
            let mut rr = l.clone();
            r.process(&mut l, &mut rr, BPM);
            (rms(&l), energy(&l[6000..]))
        };
        let (a, _) = run(0, 100.0);
        let (b, _) = run(2, 100.0);
        assert!((a - b).abs() > 1e-7, "la velocità di rotazione non agisce");
        assert!((run(0, 0.0).0 - a).abs() > 1e-7, "il balance non agisce");
    }

    #[test]
    fn rotor_microfoni_e_cassa_agiscono() {
        let run = |mic: u8, cab: u8| {
            let mut r = Rotor::new(SR);
            r.set_params(RotorParams { mic_type: mic, cabinet: cab, ..Default::default() });
            let mut l = sine(8000, 600.0, 0.5);
            let mut rr = l.clone();
            r.process(&mut l, &mut rr, BPM);
            rms(&l)
        };
        assert!((run(0, 0) - run(1, 0)).abs() > 1e-7, "il microfono non agisce");
        assert!((run(0, 0) - run(0, 3)).abs() > 1e-7, "la cassa non agisce");
    }

    // ── Scanner Vibrato ──

    #[test]
    fn scanner_tipi_e_rate_agiscono() {
        let run = |kind: u8, rate: f32| {
            let mut s = Scanner::new(SR);
            s.set_params(ScannerParams { kind, depth: 50.0, stereo_phase: 0.0, rate_left: rate, rate_right: rate });
            let mut l = sine(8000, 440.0, 0.5);
            let mut r = l.clone();
            s.process(&mut l, &mut r, BPM);
            rms(&l)
        };
        assert!((run(0, 6.0) - run(1, 6.0)).abs() > 1e-7, "il tipo non agisce");
        assert!((run(0, 3.0) - run(0, 9.0)).abs() > 1e-7, "la velocità non agisce");
        // C0 non processa.
        let mut s = Scanner::new(SR);
        s.set_params(ScannerParams { kind: 6, ..Default::default() });
        let orig = sine(1024, 440.0, 0.5);
        let mut l = orig.clone();
        let mut r = orig.clone();
        s.process(&mut l, &mut r, BPM);
        assert!((l[500] - orig[500]).abs() < 1e-9, "C0 non è trasparente");
    }

    // ── Spreader ──

    #[test]
    fn spreader_allarga_il_campo() {
        let run = |intensity: f32, delay: f32| {
            let mut s = Spreader::new(SR);
            s.set_params(SpreaderParams { rate: 0.5, intensity, channel_delay: delay, mix: 100.0 });
            let mut l = sine(8000, 440.0, 0.5);
            let mut r = l.clone();
            s.process(&mut l, &mut r, BPM);
            let side: f32 = l.iter().zip(r.iter()).map(|(a, b)| (a - b).abs()).sum();
            side
        };
        assert!(run(100.0, 0.0) > run(0.0, 0.0) + 1e-6, "l'intensità non allarga");
        assert!(run(0.0, 50.0) > run(0.0, 0.0) + 1e-6, "il ritardo di canale non allarga");
    }

    // ── Tremolo ──

    #[test]
    fn tremolo_profonda_e_forma_agiscono() {
        let run = |p: TremoloParams| {
            let mut t = Tremolo::new(SR);
            t.set_params(p);
            let mut l = vec![0.5f32; 8000];
            let mut r = vec![0.5f32; 8000];
            t.process(&mut l, &mut r, BPM);
            (rms(&l), l[4000])
        };
        let base = TremoloParams { rate: 5.0, depth: 50.0, ..Default::default() };
        let a = run(base);
        let mut b = base;
        b.depth = 100.0;
        assert!((run(b).0 - a.0).abs() > 1e-7, "la profondità non agisce");
        let mut c = base;
        c.symmetry = 80.0;
        // Il duty cycle cambia: confronta l'energia, non un singolo campione
        // che può cadere nello stesso stato dell'onda quadra.
        assert!((run(c).0 - a.0).abs() > 1e-7, "la simmetria non agisce");
        let mut d = base;
        d.smoothing = 100.0;
        assert!((run(d).1 - a.1).abs() > 1e-7, "lo smoothing non agisce");
        let mut e = base;
        e.phase = 180.0;
        let (_, lv) = run(e);
        let mut t = Tremolo::new(SR);
        t.set_params(e);
        let mut l = vec![0.5f32; 8000];
        let mut r = vec![0.5f32; 8000];
        t.process(&mut l, &mut r, BPM);
        assert!((l[4000] - r[4000]).abs() > 1e-7, "la fase non separa i canali");
        let _ = lv;
        let mut f = base;
        f.sync = true;
        f.rate = 12.0;
        assert!(run(f).0 > 0.0);
    }
}
