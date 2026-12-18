//! Processori di imaging della Fase 24: Binaural Post-Processing, Direction
//! Mixer e Stereo Spread.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «Imaging processors» (166–174). Il
//! modulo riusa i biquad (`Bq`) e i filtri a un polo (`OnePole`) di
//! `distortion`.

use crate::effects::distortion::{Bq, OnePole};

#[inline]
fn deg(x: f32) -> f32 {
    x * std::f32::consts::PI / 180.0
}

// ── Binaural Post-Processing ────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BinauralParams {
    /// 0 Headphone FF, 1 Headphone HB, 2 Headphone DF, 3 Speaker CTC.
    pub compensation_mode: u8,
    /// Angolo dei diffusori per la cancellazione della diafonia (0–90°).
    pub ctc_angle: f32,
}

impl Default for BinauralParams {
    fn default() -> Self {
        BinauralParams { compensation_mode: 0, ctc_angle: 30.0 }
    }
}

/// Post-processing binaurale: compensazione per cuffie/diffusori.
#[derive(Clone)]
pub struct BinauralPost {
    sr: f32,
    hs_l: Bq,
    hs_r: Bq,
    hp_l: OnePole,
    hp_r: OnePole,
    // Ritardi per la cancellazione della diafonia (CTC).
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    pos: usize,
    cur_delay: usize,
    pub params: BinauralParams,
}

impl BinauralPost {
    pub fn new(sr: f32) -> Self {
        let mut b = BinauralPost {
            sr: 0.0,
            hs_l: Bq::default(),
            hs_r: Bq::default(),
            hp_l: OnePole::default(),
            hp_r: OnePole::default(),
            buf_l: vec![0.0; 256],
            buf_r: vec![0.0; 256],
            pos: 0,
            cur_delay: 1,
            params: BinauralParams::default(),
        };
        b.set_sample_rate(sr);
        b
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.buf_l = vec![0.0; (self.sr * 0.01) as usize + 8];
        self.buf_r = vec![0.0; self.buf_l.len()];
        self.update();
    }
    pub fn set_params(&mut self, p: BinauralParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        match p.compensation_mode {
            1 => {
                // HB: neutro sul piano orizzontale.
                self.hs_l.high_shelf(4000.0, 0.8, self.sr);
                self.hs_r.high_shelf(4000.0, 0.8, self.sr);
                self.hp_l.set_lowpass(1.0, self.sr);
                self.hp_r.set_lowpass(1.0, self.sr);
            }
            2 => {
                // DF: compensazione a campo diffuso, più presenza in alto.
                self.hs_l.high_shelf(1800.0, 4.0, self.sr);
                self.hs_r.high_shelf(1800.0, 4.0, self.sr);
                self.hp_l.set_lowpass(60.0, self.sr);
                self.hp_r.set_lowpass(60.0, self.sr);
            }
            3 => {
                // CTC: la curva resta piatta, agisce la diafonia.
                self.hs_l.high_shelf(12000.0, 0.0, self.sr);
                self.hs_r.high_shelf(12000.0, 0.0, self.sr);
                self.hp_l.set_lowpass(1.0, self.sr);
                self.hp_r.set_lowpass(1.0, self.sr);
            }
            _ => {
                // FF: neutro frontalmente.
                self.hs_l.high_shelf(2500.0, 1.5, self.sr);
                self.hs_r.high_shelf(2500.0, 1.5, self.sr);
                self.hp_l.set_lowpass(1.0, self.sr);
                self.hp_r.set_lowpass(1.0, self.sr);
            }
        }
        // Ritardo da cancellazione: cresce con l'angolo dei diffusori.
        let secs = 0.0002 + 0.0008 * (p.ctc_angle.clamp(0.0, 90.0) / 90.0);
        self.cur_delay = ((self.sr * secs) as usize).clamp(1, self.buf_l.len() - 1);
    }
    pub fn reset(&mut self) {
        self.hs_l.reset();
        self.hs_r.reset();
        self.hp_l.reset();
        self.hp_r.reset();
        for v in self.buf_l.iter_mut() {
            *v = 0.0;
        }
        for v in self.buf_r.iter_mut() {
            *v = 0.0;
        }
        self.pos = 0;
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        if self.params.compensation_mode == 3 {
            // Cancellazione della diafonia: sottrae una copia ritardata del
            // canale opposto.
            let k = 0.7 * (self.params.ctc_angle.clamp(0.0, 90.0) / 90.0);
            let len = self.buf_l.len();
            for i in 0..n {
                let xl = l[i];
                let xr = r[i];
                let read = (self.pos + len - self.cur_delay) % len;
                let dl = self.buf_l[read];
                let dr = self.buf_r[read];
                self.buf_l[self.pos] = xl;
                self.buf_r[self.pos] = xr;
                self.pos = (self.pos + 1) % len;
                l[i] = (xl - k * dr).clamp(-8.0, 8.0);
                r[i] = (xr - k * dl).clamp(-8.0, 8.0);
            }
        } else {
            for i in 0..n {
                let hl = self.hp_l.hp(l[i]);
                let hr = self.hp_r.hp(r[i]);
                l[i] = self.hs_l.process(hl);
                r[i] = self.hs_r.process(hr);
            }
        }
    }
}

// ── Direction Mixer ─────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DirectionMixerParams {
    /// 0 LR, 1 MS.
    pub input: u8,
    /// Posizione centrale del fronte stereo (-180…180°).
    pub direction: f32,
    /// Larghezza del fronte stereo (1 = neutro, 0 = mono).
    pub spread: f32,
    /// Separa la modifica in due intervalli di frequenza.
    pub split: bool,
    pub crossover: f32,
    pub direction_high: f32,
    pub spread_high: f32,
    pub direction_low: f32,
    pub spread_low: f32,
}

impl Default for DirectionMixerParams {
    fn default() -> Self {
        DirectionMixerParams {
            input: 0,
            direction: 0.0,
            spread: 1.0,
            split: false,
            crossover: 1000.0,
            direction_high: 0.0,
            spread_high: 1.0,
            direction_low: 0.0,
            spread_low: 1.0,
        }
    }
}

/// Applica rotazione (direction) e larghezza (spread) a una coppia L/R.
#[inline]
fn rotate_spread(l: f32, r: f32, direction: f32, spread: f32, ms: bool) -> (f32, f32) {
    let a = deg(direction) * 0.5;
    let (c, s) = (a.cos(), a.sin());
    let l1 = c * l + s * r;
    let r1 = -s * l + c * r;
    let m1 = (l1 + r1) * 0.5;
    let s1 = (l1 - r1) * 0.5;
    let (m2, s2) = if ms {
        // In MS lo spread regola il livello del segnale side.
        (m1 * (2.0 - spread), s1 * spread)
    } else {
        (m1, s1 * spread)
    };
    (m2 + s2, m2 - s2)
}

#[derive(Clone)]
pub struct DirectionMixer {
    sr: f32,
    // Crossover a due vie (Linkwitz-Riley di 2º ordine in cascata).
    lp_l: [Bq; 2],
    lp_r: [Bq; 2],
    hp_l: [Bq; 2],
    hp_r: [Bq; 2],
    pub params: DirectionMixerParams,
}

impl DirectionMixer {
    pub fn new(sr: f32) -> Self {
        let mut d = DirectionMixer {
            sr: 0.0,
            lp_l: [Bq::default(); 2],
            lp_r: [Bq::default(); 2],
            hp_l: [Bq::default(); 2],
            hp_r: [Bq::default(); 2],
            params: DirectionMixerParams::default(),
        };
        d.set_sample_rate(sr);
        d
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.update();
    }
    pub fn set_params(&mut self, p: DirectionMixerParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let f = self.params.crossover.clamp(20.0, self.sr * 0.45);
        for i in 0..2 {
            self.lp_l[i].lowpass(f, 0.707, self.sr);
            self.lp_r[i].lowpass(f, 0.707, self.sr);
            self.hp_l[i].highpass(f, 0.707, self.sr);
            self.hp_r[i].highpass(f, 0.707, self.sr);
        }
    }
    pub fn reset(&mut self) {
        for i in 0..2 {
            self.lp_l[i].reset();
            self.lp_r[i].reset();
            self.hp_l[i].reset();
            self.hp_r[i].reset();
        }
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let ms = p.input == 1;
        for i in 0..n {
            // In MS il canale sinistro è M e il destro è S: si decodifica.
            let (mut xl, mut xr) = if ms {
                let m = l[i];
                let s = r[i];
                (m + s, m - s)
            } else {
                (l[i], r[i])
            };
            if p.split {
                let t = self.lp_l[1].process(xl);
                let lo_l = self.lp_l[0].process(t);
                let t = self.lp_r[1].process(xr);
                let lo_r = self.lp_r[0].process(t);
                let t = self.hp_l[1].process(xl);
                let hi_l = self.hp_l[0].process(t);
                let t = self.hp_r[1].process(xr);
                let hi_r = self.hp_r[0].process(t);
                let (lo_l, lo_r) =
                    rotate_spread(lo_l, lo_r, p.direction_low, p.spread_low, ms);
                let (hi_l, hi_r) =
                    rotate_spread(hi_l, hi_r, p.direction_high, p.spread_high, ms);
                xl = lo_l + hi_l;
                xr = lo_r + hi_r;
            } else {
                let (a, b) = rotate_spread(xl, xr, p.direction, p.spread, ms);
                xl = a;
                xr = b;
            }
            l[i] = xl.clamp(-8.0, 8.0);
            r[i] = xr.clamp(-8.0, 8.0);
        }
    }
}

// ── Stereo Spread ───────────────────────────────────────────────────────────

pub const MAX_SPREAD_BANDS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StereoSpreadParams {
    pub lower_intensity: f32,
    pub upper_intensity: f32,
    pub lower_freq: f32,
    pub upper_freq: f32,
    pub order: u8,
}

impl Default for StereoSpreadParams {
    fn default() -> Self {
        StereoSpreadParams {
            lower_intensity: 50.0,
            upper_intensity: 50.0,
            lower_freq: 300.0,
            upper_freq: 8000.0,
            order: 8,
        }
    }
}

#[derive(Clone)]
pub struct StereoSpread {
    sr: f32,
    bp: [Bq; MAX_SPREAD_BANDS],
    pub params: StereoSpreadParams,
}

impl StereoSpread {
    pub fn new(sr: f32) -> Self {
        let mut s = StereoSpread {
            sr: 0.0,
            bp: [Bq::default(); MAX_SPREAD_BANDS],
            params: StereoSpreadParams::default(),
        };
        s.set_sample_rate(sr);
        s
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.update();
    }
    pub fn set_params(&mut self, p: StereoSpreadParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        let n = (p.order.clamp(1, MAX_SPREAD_BANDS as u8)) as usize;
        let lo = p.lower_freq.clamp(20.0, self.sr * 0.45);
        let hi = p.upper_freq.clamp(lo * 1.05, self.sr * 0.49);
        // Bande log-spaziate fra lower e upper; Q tale da coprire l'intervallo.
        let ratio = if n > 1 { (hi / lo).powf(1.0 / (n - 1) as f32) } else { 1.0 };
        let q = (n as f32 * 0.6).clamp(0.7, 8.0);
        let mut f = lo;
        for i in 0..n {
            self.bp[i].bandpass(f, q, self.sr);
            f *= ratio;
        }
    }
    pub fn reset(&mut self) {
        for b in self.bp.iter_mut() {
            b.reset();
        }
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let bands = (p.order.clamp(1, MAX_SPREAD_BANDS as u8)) as usize;
        for i in 0..n {
            let mid = (l[i] + r[i]) * 0.5;
            let mut dl = 0.0f32;
            let mut dr = 0.0f32;
            for b in 0..bands {
                let t = if bands > 1 {
                    b as f32 / (bands - 1) as f32
                } else {
                    0.0
                };
                let int = (p.lower_intensity + (p.upper_intensity - p.lower_intensity) * t)
                    .clamp(0.0, 100.0)
                    * 0.01;
                let v = self.bp[b].process(mid) * int;
                if b % 2 == 0 {
                    dl += v;
                    dr -= v;
                } else {
                    dr += v;
                    dl -= v;
                }
            }
            l[i] = (l[i] + dl).clamp(-8.0, 8.0);
            r[i] = (r[i] + dr).clamp(-8.0, 8.0);
        }
    }
}
