//! Effetti Legacy della Fase 24.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «Legacy effects» (365–381). I plug-in
//! legacy esistono per la compatibilità con i progetti creati con versioni
//! precedenti. Il modulo ne riproduce i parametri e un DSP funzionante,
//! riusando `Bq`/`OnePole` (distortion) e il motore `RvCore` (reverb).

use crate::effects::distortion::Bq;
use crate::effects::pedals::Os2;
use crate::effects::reverb::{RvCore, RvSettings};

#[inline]
fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

#[inline]
fn soft(x: f32) -> f32 {
    x.tanh()
}

// ── Legacy AVerb ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AverBParams {
    pub predelay_ms: f32,
    pub reflectivity: f32,
    pub room_size: f32,
    pub density_time: f32,
    pub mix: f32,
}

impl Default for AverBParams {
    fn default() -> Self {
        AverBParams {
            predelay_ms: 0.0,
            reflectivity: 50.0,
            room_size: 50.0,
            density_time: 50.0,
            mix: 50.0,
        }
    }
}

/// Riverbero semplice con un solo controllo Densità/Tempo.
#[derive(Clone)]
pub struct AverB {
    sr: f32,
    core: RvCore,
    pub params: AverBParams,
}

impl AverB {
    pub fn new(sr: f32) -> Self {
        let mut a = AverB { sr: 0.0, core: RvCore::new(sr), params: AverBParams::default() };
        a.set_sample_rate(sr);
        a
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.core = RvCore::new(self.sr);
    }
    pub fn set_params(&mut self, p: AverBParams) {
        self.params = p;
    }
    pub fn reset(&mut self) {
        self.core = RvCore::new(self.sr);
    }
    fn settings(&self) -> RvSettings {
        let p = self.params;
        RvSettings {
            size: p.room_size.clamp(0.0, 100.0),
            decay: 0.3 + p.density_time.clamp(0.0, 100.0) * 0.06,
            density: p.density_time.clamp(0.0, 100.0),
            damping: (100.0 - p.reflectivity).clamp(0.0, 100.0),
            predelay: p.predelay_ms.max(0.0) * self.sr / 1000.0,
            early: p.reflectivity.clamp(0.0, 100.0),
            late: 100.0,
            ..RvSettings::default()
        }
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let s = self.settings();
        let mix = self.params.mix.clamp(0.0, 100.0) * 0.01;
        for i in 0..n {
            let (wl, wr) = self.core.process_sample(l[i], r[i], &s);
            l[i] = l[i] * (1.0 - mix) + wl * mix;
            r[i] = r[i] * (1.0 - mix) + wr * mix;
        }
    }
}

// ── Legacy Bass Amp ─────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LegacyBassAmpParams {
    pub model: u8,
    pub pre_gain: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub mid_freq: f32,
    pub output: f32,
}

impl Default for LegacyBassAmpParams {
    fn default() -> Self {
        LegacyBassAmpParams {
            model: 0,
            pre_gain: 30.0,
            bass: 0.0,
            mid: 0.0,
            treble: 0.0,
            mid_freq: 700.0,
            output: 0.0,
        }
    }
}

/// Colore di base per ciascuno dei nove modelli.
fn bass_model_eq(model: u8) -> (f32, f32, f32) {
    // (freq, guadagno dB, Q) di una campana di caratterizzazione.
    match model {
        1 => (500.0, 3.0, 0.8),    // American Deep
        2 => (800.0, 2.5, 0.8),    // American Scoop (bassi medi)
        3 => (5000.0, 3.0, 0.8),   // American Bright
        5 => (2500.0, 3.0, 0.8),   // New American Bright
        6 => (1500.0, -3.0, 0.8),  // Top Class DI Warm
        7 => (700.0, 3.0, 0.8),    // Top Class DI Deep
        _ => (1000.0, 0.0, 0.8),   // Basic / Mid (lineare)
    }
}

#[derive(Clone)]
pub struct LegacyBassAmp {
    sr: f32,
    low_l: Bq,
    low_r: Bq,
    mid_l: Bq,
    mid_r: Bq,
    hi_l: Bq,
    hi_r: Bq,
    model_l: Bq,
    model_r: Bq,
    os: Os2,
    pub params: LegacyBassAmpParams,
}

impl LegacyBassAmp {
    pub fn new(sr: f32) -> Self {
        let mut a = LegacyBassAmp {
            sr: 0.0,
            low_l: Bq::default(),
            low_r: Bq::default(),
            mid_l: Bq::default(),
            mid_r: Bq::default(),
            hi_l: Bq::default(),
            hi_r: Bq::default(),
            model_l: Bq::default(),
            model_r: Bq::default(),
            os: Os2::default(),
            params: LegacyBassAmpParams::default(),
        };
        a.set_sample_rate(sr);
        a
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.update();
    }
    pub fn set_params(&mut self, p: LegacyBassAmpParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        let mf = p.mid_freq.clamp(200.0, 3000.0);
        self.low_l.low_shelf(100.0, p.bass, self.sr);
        self.low_r.low_shelf(100.0, p.bass, self.sr);
        self.mid_l.peak(mf, 0.9, p.mid, self.sr);
        self.mid_r.peak(mf, 0.9, p.mid, self.sr);
        self.hi_l.high_shelf(3000.0, p.treble, self.sr);
        self.hi_r.high_shelf(3000.0, p.treble, self.sr);
        let (f, g, q) = bass_model_eq(p.model);
        self.model_l.peak(f, q, g, self.sr);
        self.model_r.peak(f, q, g, self.sr);
    }
    pub fn reset(&mut self) {
        self.low_l.reset();
        self.low_r.reset();
        self.mid_l.reset();
        self.mid_r.reset();
        self.hi_l.reset();
        self.hi_r.reset();
        self.model_l.reset();
        self.model_r.reset();
        self.os.reset();
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let drive = db(self.params.pre_gain.clamp(0.0, 100.0) * 0.24);
        let out = db(self.params.output);
        for i in 0..n {
            let (sl, sr) = self.os.process(l[i] * drive, r[i] * drive, 0, &|x, _| soft(x));
            let mut xl = sl;
            let mut xr = sr;
            xl = self.model_l.process(xl);
            xr = self.model_r.process(xr);
            xl = self.low_l.process(xl);
            xr = self.low_r.process(xr);
            xl = self.mid_l.process(xl);
            xr = self.mid_r.process(xr);
            xl = self.hi_l.process(xl);
            xr = self.hi_r.process(xr);
            l[i] = (xl * out).clamp(-8.0, 8.0);
            r[i] = (xr * out).clamp(-8.0, 8.0);
        }
    }
}

// ── Legacy DeEsser ──────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LegacyDeEsserParams {
    pub detector_freq: f32,
    pub sensitivity: f32,
    /// 0 Det, 1 Sup, 2 Sens, 3 Off.
    pub monitor: u8,
    pub suppressor_freq: f32,
    pub strength: f32,
    pub smoothing: f32,
}

impl Default for LegacyDeEsserParams {
    fn default() -> Self {
        LegacyDeEsserParams {
            detector_freq: 6000.0,
            sensitivity: 50.0,
            monitor: 3,
            suppressor_freq: 6000.0,
            strength: 50.0,
            smoothing: 50.0,
        }
    }
}

#[derive(Clone)]
pub struct LegacyDeEsser {
    sr: f32,
    det_l: Bq,
    det_r: Bq,
    sup_l: Bq,
    sup_r: Bq,
    env: f32,
    pub params: LegacyDeEsserParams,
}

impl LegacyDeEsser {
    pub fn new(sr: f32) -> Self {
        let mut d = LegacyDeEsser {
            sr: 0.0,
            det_l: Bq::default(),
            det_r: Bq::default(),
            sup_l: Bq::default(),
            sup_r: Bq::default(),
            env: 0.0,
            params: LegacyDeEsserParams::default(),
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
    pub fn set_params(&mut self, p: LegacyDeEsserParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        let df = p.detector_freq.clamp(1000.0, 10000.0);
        let sf = p.suppressor_freq.clamp(1000.0, 10000.0);
        self.det_l.bandpass(df, 1.2, self.sr);
        self.det_r.bandpass(df, 1.2, self.sr);
        self.sup_l.bandpass(sf, 1.2, self.sr);
        self.sup_r.bandpass(sf, 1.2, self.sr);
    }
    pub fn reset(&mut self) {
        self.det_l.reset();
        self.det_r.reset();
        self.sup_l.reset();
        self.sup_r.reset();
        self.env = 0.0;
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        // Soglia: sensibilità alta → soglia bassa.
        let thr = 0.25 * (1.0 - p.sensitivity.clamp(0.0, 100.0) * 0.009);
        let sm = p.smoothing.clamp(0.0, 100.0) * 0.0005;
        let atk = 0.5 + sm;
        let rel = 0.02 + sm;
        let max_gr = p.strength.clamp(0.0, 100.0) * 0.24;
        for i in 0..n {
            let dl = self.det_l.process(l[i]).abs();
            let dr = self.det_r.process(r[i]).abs();
            let d = dl.max(dr);
            let c = if d > self.env { atk } else { rel };
            self.env += (d - self.env) * c;
            // Riduzione in dB dipendente da quanto si supera la soglia.
            let over = if self.env > thr { 1.0 } else { 0.0 };
            let gr = max_gr * over;
            if p.monitor == 0 {
                // Monitor Detector.
                l[i] = self.det_l.process(l[i]).clamp(-8.0, 8.0);
                r[i] = self.det_r.process(r[i]).clamp(-8.0, 8.0);
                continue;
            }
            let sl = self.sup_l.process(l[i]);
            let sr2 = self.sup_r.process(r[i]);
            let g = db(-gr);
            l[i] = (l[i] - sl + sl * g).clamp(-8.0, 8.0);
            r[i] = (r[i] - sr2 + sr2 * g).clamp(-8.0, 8.0);
        }
    }
}

// ── Legacy Denoiser ─────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LegacyDenoiserParams {
    pub threshold: f32,
    pub reduce: f32,
    /// Tipo di rumore: 0 = bianco, positivo = rosa, negativo = blu.
    pub noise_type: f32,
    pub smooth_freq: f32,
    pub smooth_time: f32,
    pub smooth_transition: f32,
}

impl Default for LegacyDenoiserParams {
    fn default() -> Self {
        LegacyDenoiserParams {
            threshold: -60.0,
            reduce: 30.0,
            noise_type: 0.0,
            smooth_freq: 50.0,
            smooth_time: 100.0,
            smooth_transition: 50.0,
        }
    }
}

#[derive(Clone)]
pub struct LegacyDenoiser {
    sr: f32,
    env: f32,
    /// Stato dei filtri di pesatura del rumore (un polo a 1 kHz).
    lp: [f32; 2],
    pub params: LegacyDenoiserParams,
}

impl LegacyDenoiser {
    pub fn new(sr: f32) -> Self {
        let mut d = LegacyDenoiser {
            sr: sr.max(1.0),
            env: 0.0,
            lp: [0.0; 2],
            params: LegacyDenoiserParams::default(),
        };
        d.set_sample_rate(sr);
        d
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(1.0);
    }
    pub fn set_params(&mut self, p: LegacyDenoiserParams) {
        self.params = p;
    }
    pub fn reset(&mut self) {
        self.env = 0.0;
        self.lp = [0.0; 2];
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let thr = db(p.threshold.clamp(-96.0, 0.0));
        let gr = db(-p.reduce.clamp(0.0, 96.0));
        // Tempo di rilascio: più alto = più lento.
        let tc = (p.smooth_time.clamp(1.0, 1000.0) / 1000.0 * self.sr).max(1.0);
        let a = 1.0 / tc;
        // Pesatura del rumore: 0 = bianco (banda intera), positivo = rosa
        // (più energia in basso), negativo = blu (più energia in alto).
        let tilt = p.noise_type.clamp(-100.0, 100.0) * 0.01;
        let amt = tilt.abs();
        let coef = 1.0 - (-std::f32::consts::TAU * 1000.0 / self.sr).exp();
        for i in 0..n {
            let mut band = [0.0f32; 2];
            let mut det = 0.0f32;
            for (ch, x) in [l[i], r[i]].into_iter().enumerate() {
                self.lp[ch] += coef * (x - self.lp[ch]);
                let b = if tilt > 0.0 { self.lp[ch] } else { x - self.lp[ch] };
                band[ch] = b;
                det += (x.abs() * (1.0 - amt) + b.abs() * amt) * 0.5;
            }
            self.env += (det - self.env) * a;
            let g = if self.env < thr { gr } else { 1.0 };
            // La riduzione è pesata sulla banda scelta; con Noise Type 0
            // coincide con la riduzione a larga banda.
            let red = 1.0 - g;
            l[i] = (l[i] - red * (l[i] * (1.0 - amt) + band[0] * amt)).clamp(-8.0, 8.0);
            r[i] = (r[i] - red * (r[i] * (1.0 - amt) + band[1] * amt)).clamp(-8.0, 8.0);
        }
    }
}

// ── Legacy Ducker ───────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LegacyDuckerParams {
    pub ducking: bool,
    pub amount: f32,
    pub threshold: f32,
    pub attack: f32,
    pub hold: f32,
    pub release: f32,
    pub lookahead: bool,
}

impl Default for LegacyDuckerParams {
    fn default() -> Self {
        LegacyDuckerParams {
            ducking: true,
            amount: 20.0,
            threshold: -20.0,
            attack: 50.0,
            hold: 200.0,
            release: 500.0,
            lookahead: false,
        }
    }
}

#[derive(Clone)]
pub struct LegacyDucker {
    sr: f32,
    env: f32,
    hold_cnt: usize,
    gain: f32,
    pub params: LegacyDuckerParams,
}

impl LegacyDucker {
    pub fn new(sr: f32) -> Self {
        let mut d = LegacyDucker {
            sr: sr.max(1.0),
            env: 0.0,
            hold_cnt: 0,
            gain: 1.0,
            params: LegacyDuckerParams::default(),
        };
        d.set_sample_rate(sr);
        d
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(1.0);
    }
    pub fn set_params(&mut self, p: LegacyDuckerParams) {
        self.params = p;
    }
    pub fn reset(&mut self) {
        self.env = 0.0;
        self.hold_cnt = 0;
        self.gain = 1.0;
    }
    pub fn process(
        &mut self,
        l: &mut [f32],
        r: &mut [f32],
        key: Option<(&[f32], &[f32])>,
    ) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        if !p.ducking {
            return;
        }
        let thr = db(p.threshold.clamp(-60.0, 0.0));
        let target = db(-p.amount.clamp(0.0, 60.0));
        let atk = (1.0 / (p.attack.clamp(1.0, 2000.0) / 1000.0 * self.sr)).clamp(1e-4, 1.0);
        let rel = (1.0 / (p.release.clamp(1.0, 4000.0) / 1000.0 * self.sr)).clamp(1e-4, 1.0);
        let hold_len = (p.hold.clamp(0.0, 4000.0) / 1000.0 * self.sr) as usize;
        for i in 0..n {
            let k = match key {
                Some((kl, kr)) => {
                    let a = kl.get(i).copied().unwrap_or(0.0);
                    let b = kr.get(i).copied().unwrap_or(0.0);
                    (a.abs() + b.abs()) * 0.5
                }
                None => (l[i].abs() + r[i].abs()) * 0.5,
            };
            self.env += (k - self.env) * 0.05;
            if self.env > thr {
                self.hold_cnt = hold_len;
            } else if self.hold_cnt > 0 {
                self.hold_cnt -= 1;
            }
            let want = if self.env > thr || self.hold_cnt > 0 { target } else { 1.0 };
            let a = if want < self.gain { atk } else { rel };
            self.gain += (want - self.gain) * a;
            l[i] = (l[i] * self.gain).clamp(-8.0, 8.0);
            r[i] = (r[i] * self.gain).clamp(-8.0, 8.0);
        }
    }
}

// ── Legacy DJ EQ ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LegacyDjEqParams {
    pub high_shelf: f32,
    pub freq: f32,
    pub q: f32,
    pub gain: f32,
    pub low_shelf: f32,
}

impl Default for LegacyDjEqParams {
    fn default() -> Self {
        LegacyDjEqParams { high_shelf: 0.0, freq: 1000.0, q: 1.0, gain: 0.0, low_shelf: 0.0 }
    }
}

/// Tre bande: shelf alti (fisso), campana, shelf bassi (fisso).
#[derive(Clone)]
pub struct LegacyDjEq {
    sr: f32,
    lo_l: Bq,
    lo_r: Bq,
    mid_l: Bq,
    mid_r: Bq,
    hi_l: Bq,
    hi_r: Bq,
    pub params: LegacyDjEqParams,
}

impl LegacyDjEq {
    pub fn new(sr: f32) -> Self {
        let mut e = LegacyDjEq {
            sr: 0.0,
            lo_l: Bq::default(),
            lo_r: Bq::default(),
            mid_l: Bq::default(),
            mid_r: Bq::default(),
            hi_l: Bq::default(),
            hi_r: Bq::default(),
            params: LegacyDjEqParams::default(),
        };
        e.set_sample_rate(sr);
        e
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.update();
    }
    pub fn set_params(&mut self, p: LegacyDjEqParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        self.lo_l.low_shelf(150.0, p.low_shelf, self.sr);
        self.lo_r.low_shelf(150.0, p.low_shelf, self.sr);
        self.mid_l.peak(p.freq.clamp(20.0, 20000.0), p.q.max(0.05), p.gain, self.sr);
        self.mid_r.peak(p.freq.clamp(20.0, 20000.0), p.q.max(0.05), p.gain, self.sr);
        self.hi_l.high_shelf(6000.0, p.high_shelf, self.sr);
        self.hi_r.high_shelf(6000.0, p.high_shelf, self.sr);
    }
    pub fn reset(&mut self) {
        self.lo_l.reset();
        self.lo_r.reset();
        self.mid_l.reset();
        self.mid_r.reset();
        self.hi_l.reset();
        self.hi_r.reset();
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        for i in 0..n {
            let mut xl = self.lo_l.process(l[i]);
            let mut xr = self.lo_r.process(r[i]);
            xl = self.mid_l.process(xl);
            xr = self.mid_r.process(xr);
            xl = self.hi_l.process(xl);
            xr = self.hi_r.process(xr);
            l[i] = xl.clamp(-8.0, 8.0);
            r[i] = xr.clamp(-8.0, 8.0);
        }
    }
}

// ── Legacy Fat EQ ───────────────────────────────────────────────────────────

pub const FAT_BANDS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LegacyFatEqParams {
    pub band_on: [bool; FAT_BANDS],
    pub gain: [f32; FAT_BANDS],
    pub freq: [f32; FAT_BANDS],
    pub q: [f32; FAT_BANDS],
    /// Tipo di banda: 0 = prima opzione, 1 = seconda opzione.
    /// Banda 1: highpass / low shelf. Banda 2: low shelf / parametrica.
    /// Banda 3: sempre parametrica. Banda 4: parametrica / high shelf.
    /// Banda 5: high shelf / lowpass.
    pub band_type: [u8; FAT_BANDS],
    pub master: f32,
}

impl Default for LegacyFatEqParams {
    fn default() -> Self {
        LegacyFatEqParams {
            band_on: [true; FAT_BANDS],
            gain: [0.0; FAT_BANDS],
            freq: [60.0, 250.0, 1000.0, 4000.0, 12000.0],
            q: [0.71; FAT_BANDS],
            band_type: [1, 0, 0, 0, 0],
            master: 0.0,
        }
    }
}

#[derive(Clone)]
pub struct LegacyFatEq {
    sr: f32,
    bq: [[Bq; FAT_BANDS]; 2],
    pub params: LegacyFatEqParams,
}

impl LegacyFatEq {
    pub fn new(sr: f32) -> Self {
        let mut e = LegacyFatEq {
            sr: 0.0,
            bq: [[Bq::default(); FAT_BANDS]; 2],
            params: LegacyFatEqParams::default(),
        };
        e.set_sample_rate(sr);
        e
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.update();
    }
    pub fn set_params(&mut self, p: LegacyFatEqParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        for b in 0..FAT_BANDS {
            if !p.band_on[b] {
                continue;
            }
            let f = p.freq[b].clamp(20.0, 20000.0);
            let g = p.gain[b];
            let q = p.q[b].max(0.05);
            let ty = p.band_type[b];
            for ch in 0..2 {
                match b {
                    0 if ty == 0 => self.bq[ch][b].highpass(f, q, self.sr),
                    0 => self.bq[ch][b].low_shelf(f, g, self.sr),
                    1 if ty == 0 => self.bq[ch][b].low_shelf(f, g, self.sr),
                    1 => self.bq[ch][b].peak(f, q, g, self.sr),
                    3 if ty == 0 => self.bq[ch][b].peak(f, q, g, self.sr),
                    3 => self.bq[ch][b].high_shelf(f, g, self.sr),
                    4 if ty == 0 => self.bq[ch][b].high_shelf(f, g, self.sr),
                    4 => self.bq[ch][b].lowpass(f, q, self.sr),
                    _ => self.bq[ch][b].peak(f, q, g, self.sr),
                }
            }
        }
    }
    pub fn reset(&mut self) {
        for ch in 0..2 {
            for b in 0..FAT_BANDS {
                self.bq[ch][b].reset();
            }
        }
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let p = self.params;
        let master = db(p.master);
        for i in 0..n {
            let mut xl = l[i];
            let mut xr = r[i];
            for b in 0..FAT_BANDS {
                if p.band_on[b] {
                    xl = self.bq[0][b].process(xl);
                    xr = self.bq[1][b].process(xr);
                }
            }
            l[i] = (xl * master).clamp(-8.0, 8.0);
            r[i] = (xr * master).clamp(-8.0, 8.0);
        }
    }
}

// ── Legacy Single-Band EQ ───────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LegacySingleEqParams {
    /// 0 Low Shelf, 1 High Shelf, 2 Parametric, 3 Low Cut, 4 High Cut,
    /// 5 Low Pass, 6 High Pass.
    pub eq_type: u8,
    pub gain: f32,
    pub freq: f32,
    pub q: f32,
    pub order: f32,
    pub smoothing: f32,
}

impl Default for LegacySingleEqParams {
    fn default() -> Self {
        LegacySingleEqParams { eq_type: 2, gain: 0.0, freq: 1000.0, q: 1.0, order: 2.0, smoothing: 0.0 }
    }
}

#[derive(Clone)]
pub struct LegacySingleEq {
    sr: f32,
    bq: [Bq; 4],
    bq_r: [Bq; 4],
    pub params: LegacySingleEqParams,
}

impl LegacySingleEq {
    pub fn new(sr: f32) -> Self {
        let mut e = LegacySingleEq {
            sr: 0.0,
            bq: [Bq::default(); 4],
            bq_r: [Bq::default(); 4],
            params: LegacySingleEqParams::default(),
        };
        e.set_sample_rate(sr);
        e
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.update();
    }
    pub fn set_params(&mut self, p: LegacySingleEqParams) {
        self.params = p;
        self.update();
    }
    fn eff_order(&self) -> usize {
        match self.params.eq_type {
            3 | 4 | 5 | 6 => self.params.order.clamp(1.0, 4.0) as usize,
            _ => 1,
        }
    }
    fn update(&mut self) {
        let p = self.params;
        let f = p.freq.clamp(20.0, 20000.0);
        let q = p.q.max(0.05);
        let order = self.eff_order();
        for i in 0..4 {
            self.bq[i] = Bq::default();
            self.bq_r[i] = Bq::default();
        }
        for i in 0..order {
            match p.eq_type {
                0 => self.bq[i].low_shelf(f, p.gain, self.sr),
                1 => self.bq[i].high_shelf(f, p.gain, self.sr),
                2 => self.bq[i].peak(f, q, p.gain, self.sr),
                3 => self.bq[i].highpass(f, 0.707, self.sr), // Low Cut
                4 => self.bq[i].lowpass(f, 0.707, self.sr),  // High Cut
                5 => self.bq[i].lowpass(f, q, self.sr),      // Low Pass
                _ => self.bq[i].highpass(f, q, self.sr),     // High Pass
            }
            self.bq_r[i] = self.bq[i];
        }
    }
    pub fn reset(&mut self) {
        for i in 0..4 {
            self.bq[i].reset();
            self.bq_r[i].reset();
        }
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let order = self.eff_order();
        for i in 0..n {
            let mut xl = l[i];
            let mut xr = r[i];
            for s in 0..order {
                xl = self.bq[s].process(xl);
                xr = self.bq_r[s].process(xr);
            }
            l[i] = xl.clamp(-8.0, 8.0);
            r[i] = xr.clamp(-8.0, 8.0);
        }
    }
}

// ── Legacy Silver EQ ────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LegacySilverEqParams {
    pub high_shelf: f32,
    pub high_freq: f32,
    pub freq: f32,
    pub q: f32,
    pub gain: f32,
    pub low_shelf: f32,
    pub low_freq: f32,
}

impl Default for LegacySilverEqParams {
    fn default() -> Self {
        LegacySilverEqParams {
            high_shelf: 0.0,
            high_freq: 8000.0,
            freq: 1000.0,
            q: 1.0,
            gain: 0.0,
            low_shelf: 0.0,
            low_freq: 100.0,
        }
    }
}

#[derive(Clone)]
pub struct LegacySilverEq {
    sr: f32,
    lo_l: Bq,
    lo_r: Bq,
    mid_l: Bq,
    mid_r: Bq,
    hi_l: Bq,
    hi_r: Bq,
    pub params: LegacySilverEqParams,
}

impl LegacySilverEq {
    pub fn new(sr: f32) -> Self {
        let mut e = LegacySilverEq {
            sr: 0.0,
            lo_l: Bq::default(),
            lo_r: Bq::default(),
            mid_l: Bq::default(),
            mid_r: Bq::default(),
            hi_l: Bq::default(),
            hi_r: Bq::default(),
            params: LegacySilverEqParams::default(),
        };
        e.set_sample_rate(sr);
        e
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.update();
    }
    pub fn set_params(&mut self, p: LegacySilverEqParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        self.lo_l.low_shelf(p.low_freq.clamp(20.0, 20000.0), p.low_shelf, self.sr);
        self.lo_r.low_shelf(p.low_freq.clamp(20.0, 20000.0), p.low_shelf, self.sr);
        self.mid_l.peak(p.freq.clamp(20.0, 20000.0), p.q.max(0.05), p.gain, self.sr);
        self.mid_r.peak(p.freq.clamp(20.0, 20000.0), p.q.max(0.05), p.gain, self.sr);
        self.hi_l.high_shelf(p.high_freq.clamp(20.0, 20000.0), p.high_shelf, self.sr);
        self.hi_r.high_shelf(p.high_freq.clamp(20.0, 20000.0), p.high_shelf, self.sr);
    }
    pub fn reset(&mut self) {
        self.lo_l.reset();
        self.lo_r.reset();
        self.mid_l.reset();
        self.mid_r.reset();
        self.hi_l.reset();
        self.hi_r.reset();
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        for i in 0..n {
            let mut xl = self.lo_l.process(l[i]);
            let mut xr = self.lo_r.process(r[i]);
            xl = self.mid_l.process(xl);
            xr = self.mid_r.process(xr);
            xl = self.hi_l.process(xl);
            xr = self.hi_r.process(xr);
            l[i] = xl.clamp(-8.0, 8.0);
            r[i] = xr.clamp(-8.0, 8.0);
        }
    }
}

// ── Legacy Grooveshifter ────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LegacyGrooveParams {
    /// 0 Beat, 1 Tonal.
    pub source: u8,
    pub grain_ms: f32,
    /// 0 = 1/8, 1 = 1/16.
    pub grid: u8,
    pub swing: f32,
    pub accent: f32,
    /// Tempo di riferimento in BPM (Grooveshifter segue il tempo del progetto).
    pub bpm: f32,
}

impl Default for LegacyGrooveParams {
    fn default() -> Self {
        LegacyGrooveParams { source: 0, grain_ms: 1.0, grid: 0, swing: 50.0, accent: 0.0, bpm: 120.0 }
    }
}

/// Sposta ritmicamente il materiale per dare swing.
#[derive(Clone)]
pub struct LegacyGroove {
    sr: f32,
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    pos: usize,
    sub: f32,
    pub params: LegacyGrooveParams,
}

impl LegacyGroove {
    pub fn new(sr: f32) -> Self {
        let mut g = LegacyGroove {
            sr: 0.0,
            buf_l: Vec::new(),
            buf_r: Vec::new(),
            pos: 0,
            sub: 0.0,
            params: LegacyGrooveParams::default(),
        };
        g.set_sample_rate(sr);
        g
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        let cap = (self.sr * 0.5) as usize + 8;
        self.buf_l = vec![0.0; cap];
        self.buf_r = vec![0.0; cap];
        self.pos = 0;
    }
    pub fn set_params(&mut self, p: LegacyGrooveParams) {
        self.params = p;
    }
    pub fn reset(&mut self) {
        for v in self.buf_l.iter_mut() {
            *v = 0.0;
        }
        for v in self.buf_r.iter_mut() {
            *v = 0.0;
        }
        self.pos = 0;
        self.sub = 0.0;
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let bpm = p.bpm.clamp(20.0, 400.0);
        // Durata di una suddivisione (1/8 o 1/16) in campioni.
        let beat = 60.0 / bpm * self.sr; // un quarto
        let subdiv = if p.grid == 1 { beat * 0.25 } else { beat * 0.5 };
        // Swing 50 %: nessuno spostamento; 75 %: ritardo massimo sugli ottavi pari.
        let swing = (p.swing.clamp(50.0, 75.0) - 50.0) / 25.0; // 0..1
        let max_delay = subdiv * 0.5 * swing;
        let accent = db(p.accent.clamp(-12.0, 12.0));
        let len = self.buf_l.len();
        for i in 0..n {
            self.buf_l[self.pos] = l[i];
            self.buf_r[self.pos] = r[i];
            // Indice della suddivisione corrente.
            let idx = (self.sub / subdiv) as i64;
            let even = idx % 2 == 0;
            let delay = if even { max_delay } else { 0.0 };
            // Il ritardo non può superare il buffer (tempi lenti): prima andava in overflow.
            let d = (delay as usize).min(len.saturating_sub(2));
            let read = (self.pos + len - 1 - d) % len;
            let g = if even { accent } else { 1.0 };
            l[i] = (self.buf_l[read] * g).clamp(-8.0, 8.0);
            r[i] = (self.buf_r[read] * g).clamp(-8.0, 8.0);
            self.pos = (self.pos + 1) % len;
            self.sub = (self.sub + 1.0) % (subdiv * 2.0);
        }
    }
}

// ── Legacy Guitar Amp Pro ───────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LegacyGuitarAmpParams {
    pub amp_model: u8,
    pub eq_model: u8,
    pub speaker: u8,
    pub gain: f32,
    pub bass: f32,
    pub mids: f32,
    pub treble: f32,
    pub presence: f32,
    pub master: f32,
    pub output: f32,
    pub tremolo_on: bool,
    /// `false` = tremolo (ampiezza), `true` = vibrato (intonazione).
    pub trem_vib: bool,
    pub tremolo_rate: f32,
    pub tremolo_depth: f32,
    pub sync: bool,
    pub bpm: f32,
    pub reverb_on: bool,
    /// 0 corto, 1 medio, 2 lungo (tre molle).
    pub reverb_type: u8,
    pub reverb_level: f32,
    pub mic_position: f32,
    pub mic_type: u8,
}

impl Default for LegacyGuitarAmpParams {
    fn default() -> Self {
        LegacyGuitarAmpParams {
            amp_model: 0,
            eq_model: 0,
            speaker: 0,
            gain: 50.0,
            bass: 50.0,
            mids: 50.0,
            treble: 50.0,
            presence: 50.0,
            master: 50.0,
            output: 0.0,
            tremolo_on: false,
            trem_vib: false,
            tremolo_rate: 3.0,
            tremolo_depth: 50.0,
            sync: false,
            bpm: 120.0,
            reverb_on: false,
            reverb_type: 0,
            reverb_level: 30.0,
            mic_position: 0.0,
            mic_type: 0,
        }
    }
}

#[derive(Clone)]
pub struct LegacyGuitarAmp {
    sr: f32,
    lo_l: Bq,
    lo_r: Bq,
    mid_l: Bq,
    mid_r: Bq,
    hi_l: Bq,
    hi_r: Bq,
    pres_l: Bq,
    pres_r: Bq,
    mic_lm_l: Bq,
    mic_lm_r: Bq,
    cab_l: Bq,
    cab_r: Bq,
    core: RvCore,
    phase: f32,
    vb_l: Vec<f32>,
    vb_r: Vec<f32>,
    vb_pos: usize,
    os_pre: Os2,
    os_post: Os2,
    pub params: LegacyGuitarAmpParams,
}

impl LegacyGuitarAmp {
    pub fn new(sr: f32) -> Self {
        let mut a = LegacyGuitarAmp {
            sr: 0.0,
            lo_l: Bq::default(),
            lo_r: Bq::default(),
            mid_l: Bq::default(),
            mid_r: Bq::default(),
            hi_l: Bq::default(),
            hi_r: Bq::default(),
            pres_l: Bq::default(),
            pres_r: Bq::default(),
            mic_lm_l: Bq::default(),
            mic_lm_r: Bq::default(),
            cab_l: Bq::default(),
            cab_r: Bq::default(),
            core: RvCore::new(sr),
            phase: 0.0,
            vb_l: Vec::new(),
            vb_r: Vec::new(),
            vb_pos: 0,
            os_pre: Os2::default(),
            os_post: Os2::default(),
            params: LegacyGuitarAmpParams::default(),
        };
        a.set_sample_rate(sr);
        a
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.core = RvCore::new(self.sr);
        // Linea di ritardo per il vibrato (fino a ~5 ms).
        let len = (self.sr * 0.005) as usize + 8;
        self.vb_l = vec![0.0; len];
        self.vb_r = vec![0.0; len];
        self.vb_pos = 0;
        self.update();
    }
    pub fn set_params(&mut self, p: LegacyGuitarAmpParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        // Modello EQ: British1/British2/American/Modern cambiano il bilanciamento.
        let (bass_bias, mid_bias, treble_bias) = match p.eq_model {
            0 => (2.5, 1.0, -1.0),  // British 1
            1 => (1.5, 2.0, 1.5),   // British 2
            2 => (3.0, -1.0, -2.0), // American (bassi in evidenza)
            _ => (0.5, 0.0, 3.0),   // Modern (alti in evidenza)
        };
        // Posizione del microfono: al centro (0) più corpo, fuori asse (1) più sottile.
        let (pos_bass, pos_treb) = if p.mic_position >= 0.5 { (-2.0, 1.5) } else { (2.0, 0.0) };
        // Tipo di microfono: il dinamico è più brillante e più magro sui medio-bassi.
        let (mic_bass, mic_lm, mic_treb) =
            if p.mic_type >= 1 { (-0.5, -2.0, 2.0) } else { (0.0, 0.0, 0.0) };
        let bass = bass_bias + pos_bass + mic_bass + (p.bass.clamp(0.0, 100.0) - 50.0) * 0.24;
        let mid = mid_bias + (p.mids.clamp(0.0, 100.0) - 50.0) * 0.24;
        let treble =
            treble_bias + pos_treb + mic_treb + (p.treble.clamp(0.0, 100.0) - 50.0) * 0.24;
        let presence = (p.presence.clamp(0.0, 100.0) - 50.0) * 0.24;
        self.lo_l.low_shelf(250.0, bass, self.sr);
        self.lo_r.low_shelf(250.0, bass, self.sr);
        self.mid_l.peak(700.0, 0.8, mid, self.sr);
        self.mid_r.peak(700.0, 0.8, mid, self.sr);
        self.hi_l.high_shelf(2500.0, treble, self.sr);
        self.hi_r.high_shelf(2500.0, treble, self.sr);
        // Presence: agisce solo sullo stadio di uscita (Master).
        self.pres_l.high_shelf(4000.0, presence, self.sr);
        self.pres_r.high_shelf(4000.0, presence, self.sr);
        // Microfono dinamico: medio-bassi più asciutti.
        self.mic_lm_l.peak(350.0, 0.9, mic_lm, self.sr);
        self.mic_lm_r.peak(350.0, 0.9, mic_lm, self.sr);
        // Cono del diffusore: taglio alto variabile con il modello.
        // Il modello «DI Box» (l'ultimo) esclude la simulazione del diffusore.
        let cab_f = if p.speaker >= 14 {
            20000.0
        } else {
            3000.0 + (13.0 - p.speaker.min(13) as f32) * 600.0
        };
        self.cab_l.lowpass(cab_f, 0.707, self.sr);
        self.cab_r.lowpass(cab_f, 0.707, self.sr);
    }
    /// Guadagno extra (dB) del modello di ampli: i modelli «gain» saturano di più.
    fn model_gain_db(&self) -> f32 {
        match self.params.amp_model {
            3 | 4 => 8.0,   // US Hot Combo / US Hot Top
            7 | 8 => 6.0,   // British Gain / Modern Gain
            9 => 4.0,       // American Gain
            1 | 5 | 10 => 2.0, // Top 50W / Custom / Clean Tube
            _ => 0.0,
        }
    }
    pub fn reset(&mut self) {
        self.lo_l.reset();
        self.lo_r.reset();
        self.mid_l.reset();
        self.mid_r.reset();
        self.hi_l.reset();
        self.hi_r.reset();
        self.pres_l.reset();
        self.pres_r.reset();
        self.mic_lm_l.reset();
        self.mic_lm_r.reset();
        self.cab_l.reset();
        self.cab_r.reset();
        for v in self.vb_l.iter_mut() {
            *v = 0.0;
        }
        for v in self.vb_r.iter_mut() {
            *v = 0.0;
        }
        self.vb_pos = 0;
        self.core = RvCore::new(self.sr);
        self.os_pre.reset();
        self.os_post.reset();
        self.phase = 0.0;
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let drive = db(p.gain.clamp(0.0, 100.0) * 0.24 + self.model_gain_db());
        let output = db(p.output);
        // Master: più alto = più saturazione e compressione (e più volume).
        let mpre = 0.7 + p.master.clamp(0.0, 100.0) * 0.008;
        let mpost = 0.35 + p.master.clamp(0.0, 100.0) * 0.0105;
        let rev = if p.reverb_on { p.reverb_level.clamp(0.0, 100.0) * 0.01 } else { 0.0 };
        // Tre tipi di riverbero a molla: corto, medio, lungo.
        let rs = match p.reverb_type {
            1 => RvSettings {
                size: 30.0,
                decay: 1.1,
                damping: 55.0,
                early: 20.0,
                ..RvSettings::default()
            },
            2 => RvSettings {
                size: 42.0,
                decay: 1.5,
                damping: 40.0,
                early: 15.0,
                ..RvSettings::default()
            },
            _ => RvSettings {
                size: 16.0,
                decay: 0.7,
                damping: 70.0,
                early: 25.0,
                ..RvSettings::default()
            },
        };
        let depth = if p.tremolo_on { p.tremolo_depth.clamp(0.0, 100.0) * 0.01 } else { 0.0 };
        let rate = if p.sync {
            sync_rate(p.tremolo_rate, p.bpm)
        } else {
            p.tremolo_rate.clamp(0.1, 20.0)
        };
        let inc = rate / self.sr;
        let vib = p.trem_vib;
        let vb_len = self.vb_l.len();
        let vib_max = (self.sr * 0.004) as f32;
        for i in 0..n {
            let (sl, sr) = self.os_pre.process(l[i] * drive, r[i] * drive, 0, &|x, _| soft(x));
            let mut xl = sl;
            let mut xr = sr;
            xl = self.lo_l.process(xl);
            xr = self.lo_r.process(xr);
            xl = self.mid_l.process(xl);
            xr = self.mid_r.process(xr);
            xl = self.hi_l.process(xl);
            xr = self.hi_r.process(xr);
            xl = self.cab_l.process(xl);
            xr = self.cab_r.process(xr);
            xl = self.mic_lm_l.process(xl);
            xr = self.mic_lm_r.process(xr);
            // Tremolo (ampiezza) o vibrato (intonazione).
            let osc = (std::f32::consts::TAU * self.phase).sin();
            self.phase = (self.phase + inc).fract();
            if depth > 0.0 && vb_len > 8 {
                if vib {
                    let d = (0.5 - 0.5 * osc) * depth * vib_max;
                    self.vb_l[self.vb_pos] = xl;
                    self.vb_r[self.vb_pos] = xr;
                    let read = (self.vb_pos as f32 + vb_len as f32 - d) as usize % vb_len;
                    xl = self.vb_l[read];
                    xr = self.vb_r[read];
                    self.vb_pos = (self.vb_pos + 1) % vb_len;
                } else {
                    let m = 1.0 - depth * 0.5 * (1.0 - osc);
                    xl *= m;
                    xr *= m;
                }
            }
            let (wl, wr) = self.core.process_sample(xl, xr, &rs);
            xl = xl * (1.0 - rev) + wl * rev;
            xr = xr * (1.0 - rev) + wr * rev;
            // Presence e Master (stadio di uscita).
            xl = self.pres_l.process(xl);
            xr = self.pres_r.process(xr);
            let (ml, mr) = self.os_post.process(xl * mpre, xr * mpre, 0, &|x, _| soft(x));
            xl = ml * mpost;
            xr = mr * mpost;
            l[i] = (xl * output).clamp(-8.0, 8.0);
            r[i] = (xr * output).clamp(-8.0, 8.0);
        }
    }
}

/// Velocità di modulazione sincronizzata: la posizione del controllo Rate
/// seleziona una divisione musicale del tempo del progetto.
fn sync_rate(knob_hz: f32, bpm: f32) -> f32 {
    const DIV: [f32; 10] = [0.125, 0.25, 0.375, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0];
    let t = (knob_hz.clamp(0.1, 20.0) / 0.1).ln() / (20.0_f32 / 0.1).ln();
    let i = ((1.0 - t.clamp(0.0, 1.0)) * (DIV.len() - 1) as f32).round() as usize;
    (bpm.clamp(20.0, 400.0) / 60.0 / DIV[i.min(DIV.len() - 1)]).clamp(0.05, 20.0)
}

// ── Legacy Speech Enhancer ──────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LegacySpeechParams {
    pub denoise: f32,
    pub mic_correction: bool,
    pub mic_model: u8,
    pub voice_enhance: bool,
    pub enhance_mode: u8,
}

impl Default for LegacySpeechParams {
    fn default() -> Self {
        LegacySpeechParams {
            denoise: -40.0,
            mic_correction: false,
            mic_model: 0,
            voice_enhance: false,
            enhance_mode: 0,
        }
    }
}

#[derive(Clone)]
pub struct LegacySpeech {
    sr: f32,
    eq_l: Bq,
    eq_r: Bq,
    env: f32,
    pub params: LegacySpeechParams,
}

impl LegacySpeech {
    pub fn new(sr: f32) -> Self {
        let mut s = LegacySpeech {
            sr: 0.0,
            eq_l: Bq::default(),
            eq_r: Bq::default(),
            env: 0.0,
            params: LegacySpeechParams::default(),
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
    pub fn set_params(&mut self, p: LegacySpeechParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        // Modello microfono: lievi differenze nella curva di correzione.
        let (f, g) = match p.mic_model {
            0 => (3000.0, 4.0),
            1 => (2500.0, 3.0),
            2 => (4000.0, 5.0),
            _ => (3500.0, 3.5),
        };
        if p.mic_correction {
            self.eq_l.high_shelf(f, g, self.sr);
            self.eq_r.high_shelf(f, g, self.sr);
        } else {
            self.eq_l.high_shelf(12000.0, 0.0, self.sr);
            self.eq_r.high_shelf(12000.0, 0.0, self.sr);
        }
    }
    pub fn reset(&mut self) {
        self.eq_l.reset();
        self.eq_r.reset();
        self.env = 0.0;
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let thr = db(p.denoise.clamp(-60.0, -20.0));
        for i in 0..n {
            let x = ((l[i] + r[i]) * 0.5).abs();
            self.env += (x - self.env) * 0.002;
            let g = if self.env < thr * 0.5 { 0.2 } else { 1.0 };
            let mut xl = l[i] * g;
            let mut xr = r[i] * g;
            xl = self.eq_l.process(xl);
            xr = self.eq_r.process(xr);
            if p.voice_enhance {
                // Compressione multibanda semplificata: enfasi sulla voce.
                let boost = match p.enhance_mode {
                    1 => 1.4, // Solo femminile
                    2 => 1.2, // Voice Over femminile
                    3 => 1.3, // Solo maschile
                    _ => 1.15, // Voice Over maschile
                };
                xl = (xl * boost).tanh();
                xr = (xr * boost).tanh();
            }
            l[i] = xl.clamp(-8.0, 8.0);
            r[i] = xr.clamp(-8.0, 8.0);
        }
    }
}
