//! Filtri della Fase 24: AutoFilter, Fuzz-Wah e Spectral Gate.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «Filter effects» (139–177).
//! I DSP riutilizzano i filtri di servizio di `distortion` (`OnePole`, `Bq`).

use crate::effects::distortion::{Bq, OnePole};

#[inline]
fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

#[inline]
fn ms_coef(ms: f32, sr: f32) -> f32 {
    if ms <= 0.0 {
        1.0
    } else {
        (1.0 - (-1.0 / (ms * 0.001 * sr.max(1.0))).exp()).clamp(0.0, 1.0)
    }
}

/// Nomi delle forme d'onda dei due LFO (AutoFilter, EVOC 20).
pub const WAVE_NAMES: &[&str] = &[
    "Triangolo",
    "Dente di sega ↑",
    "Dente di sega ↓",
    "Quadra bipolare",
    "Quadra unipolare",
    "Casuale (S&H)",
    "Casuale levigata",
];

/// Generatore di forme d'onda LFO, fase in cicli `0..1`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lfo {
    phase: f32,
    hold: f32,
    seed: u32,
}

impl Lfo {
    #[inline]
    fn rnd(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16_777_216.0 * 2.0 - 1.0
    }
    /// Avanza di `inc` cicli e restituisce il valore in −1…1.
    pub fn next(&mut self, inc: f32, wave: u8, pw: f32) -> f32 {
        self.next_at(inc, wave, pw, 0.0)
    }
    /// Come `next`, ma valuta la forma con uno sfasamento di `offset` cicli
    /// (usato per Sync Phase e Stereo Phase).
    pub fn next_at(&mut self, inc: f32, wave: u8, pw: f32, offset: f32) -> f32 {
        let prev = self.phase;
        self.phase = (self.phase + inc).fract();
        let p = (self.phase + offset).rem_euclid(1.0);
        match wave {
            0 => 4.0 * (p - 0.5).abs() - 1.0, // triangolo
            1 => 2.0 * p - 1.0,               // sega ↑
            2 => 1.0 - 2.0 * p,               // sega ↓
            3 => {
                if p < pw {
                    1.0
                } else {
                    -1.0
                }
            }
            4 => {
                if p < pw {
                    1.0
                } else {
                    0.0
                }
            }
            5 => {
                if self.phase < prev {
                    self.hold = self.rnd();
                }
                self.hold
            }
            _ => {
                if self.phase < prev {
                    self.hold = self.rnd();
                }
                self.hold
            }
        }
    }
}

// ── AutoFilter ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AutoFilterParams {
    pub filter_on: bool,
    pub cutoff: f32,
    pub resonance: f32,
    /// 0 LP, 1 BP, 2 HP, 3 PK.
    pub ftype: u8,
    /// 0 = 6 dB, 1 = 12 dB, 2 = 18 dB, 3 = 24 dB.
    pub slope: u8,
    pub fatness: f32,
    pub spread: f32,
    pub env_amount: f32,
    pub lfo_amount: f32,
    pub env_on: bool,
    pub threshold: f32,
    pub dynamic: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub dist_on: bool,
    pub pre_filter: f32,
    pub post_filter: f32,
    /// 0 Classic, 1 Tube, 2 Scream.
    pub dist_mode: u8,
    pub lfo_on: bool,
    pub sync: bool,
    pub rate: f32,
    pub sync_phase: f32,
    pub stereo_phase: f32,
    pub retrigger: bool,
    pub waveform: u8,
    pub pulse_width: f32,
    pub dry: f32,
    pub main_out: f32,
}

impl Default for AutoFilterParams {
    fn default() -> Self {
        AutoFilterParams {
            filter_on: true,
            cutoff: 1000.0,
            resonance: 20.0,
            ftype: 0,
            slope: 1,
            fatness: 0.0,
            spread: 0.0,
            env_amount: 0.0,
            lfo_amount: 0.0,
            env_on: false,
            threshold: -20.0,
            dynamic: 50.0,
            attack: 10.0,
            decay: 200.0,
            sustain: 50.0,
            release: 200.0,
            dist_on: false,
            pre_filter: 0.0,
            post_filter: 0.0,
            dist_mode: 0,
            lfo_on: false,
            sync: false,
            rate: 1.0,
            sync_phase: 0.0,
            stereo_phase: 0.0,
            retrigger: false,
            waveform: 0,
            pulse_width: 50.0,
            dry: 0.0,
            main_out: 0.0,
        }
    }
}

#[derive(Clone)]
pub struct AutoFilter {
    sr: f32,
    filt: [[Bq; 4]; 2],
    fat: [Bq; 2],
    tilt: [OnePole; 2],
    lfo: [Lfo; 2],
    env: f32,
    stage: f32,
    gate: bool,
    peak: f32,
    pub params: AutoFilterParams,
}

impl AutoFilter {
    pub fn new(sr: f32) -> Self {
        let mut a = AutoFilter {
            sr: 0.0,
            filt: [[Bq::default(); 4]; 2],
            fat: [Bq::default(); 2],
            tilt: [OnePole::default(); 2],
            lfo: [Lfo::default(); 2],
            env: 0.0,
            stage: 0.0,
            gate: false,
            peak: 0.0,
            params: AutoFilterParams::default(),
        };
        a.set_sample_rate(sr);
        a
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.params = AutoFilterParams::default();
        self.update();
    }
    pub fn set_params(&mut self, p: AutoFilterParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        let q = 0.5 + p.resonance.clamp(0.0, 100.0) * 0.095;
        // Numero di biquad in cascata secondo la pendenza (6/12/18/24 dB).
        let n = 1 + p.slope.min(3) as usize / 2;
        for ch in 0..2 {
            let off = if ch == 1 { p.spread.clamp(0.0, 100.0) * 0.02 } else { 0.0 };
            let c = (p.cutoff * (1.0 + off)).clamp(20.0, self.sr * 0.49);
            for i in 0..n {
                match p.ftype {
                    1 => self.filt[ch][i].bandpass(c, q, self.sr),
                    2 => self.filt[ch][i].highpass(c, q, self.sr),
                    3 => self.filt[ch][i].peak(c, q, p.resonance.clamp(0.0, 100.0) * 0.12, self.sr),
                    _ => self.filt[ch][i].lowpass(c, q, self.sr),
                }
            }
            self.fat[ch].high_shelf(120.0, p.fatness.clamp(0.0, 100.0) * 0.06, self.sr);
            self.tilt[ch].set_lowpass(8000.0, self.sr);
        }
    }
    pub fn reset(&mut self) {
        for ch in 0..2 {
            for f in self.filt[ch].iter_mut() {
                f.reset();
            }
            self.fat[ch].reset();
            self.tilt[ch].reset();
        }
        self.env = 0.0;
        self.stage = 0.0;
        self.gate = false;
        self.peak = 0.0;
    }
    #[inline]
    fn distort(x: f32, mode: u8) -> f32 {
        match mode {
            1 => (x * 1.4).tanh(),
            2 => x.clamp(-0.7, 0.7) * 1.4,
            _ => {
                if x >= 0.0 {
                    x.tanh()
                } else {
                    (x * 2.0).tanh() * 0.5
                }
            }
        }
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        // Con Sync attivo la velocità è una divisione musicale del tempo.
        let lfo_rate = if p.sync {
            crate::effects::modulation::sync_hz(p.rate.round().clamp(0.0, 20.0) as u8, bpm)
        } else {
            p.rate
        };
        let inc = |rate: f32| rate.max(0.001) / self.sr;
        let dry = p.dry.clamp(0.0, 100.0) * 0.01;
        let out = db(p.main_out);
        // attacco lineare (passo per campione), decay/release esponenziali
        let atk_step = 1.0 / (p.attack.max(0.0) * 0.001 * self.sr).max(1.0);
        let dec = ms_coef(p.decay, self.sr);
        let sus = p.sustain.clamp(0.0, 100.0) * 0.01;
        let rel = ms_coef(p.release, self.sr);
        let thr = db(p.threshold);
        let dyna = p.dynamic.clamp(0.0, 100.0) * 0.01;
        for i in 0..n {
            let dl = l[i];
            let dr = r[i];
            // Inviluppo ADSR innescato quando l'ingresso supera la soglia.
            let ax = dl.abs().max(dr.abs());
            let gate = ax > thr;
            if gate && !self.gate {
                // fronte di salita: attacco; con Retrigger l'LFO riparte da capo
                self.stage = 1.0;
                self.peak = (1.0 - dyna) + dyna * ((ax / thr.max(1e-6)).log2().max(0.0) * 0.25 + 0.25).min(1.0);
                if p.retrigger {
                    for lf in self.lfo.iter_mut() {
                        lf.phase = 0.0;
                    }
                }
            } else if !gate && self.gate {
                self.stage = 0.0;
            }
            self.gate = gate;
            let env = if p.env_on {
                if self.stage == 1.0 {
                    self.env += self.peak * atk_step;
                    if self.env >= self.peak {
                        self.env = self.peak;
                        self.stage = 2.0;
                    }
                } else if self.stage == 2.0 {
                    self.env += (sus * self.peak - self.env) * dec;
                } else {
                    self.env += (0.0 - self.env) * rel;
                }
                self.env
            } else {
                0.0
            };
            let mut outs = [0.0f32; 2];
            for ch in 0..2 {
                let xin = if ch == 0 { dl } else { dr };
                let mut x = if p.dist_on {
                    Self::distort(xin * (1.0 + p.pre_filter.clamp(0.0, 100.0) * 0.08), p.dist_mode)
                } else {
                    xin
                };
                // Modulazione del cutoff: inviluppo + LFO (fino a ±4 ottave).
                let mut modv = env * (p.env_amount.clamp(0.0, 100.0) * 0.01) * 4.0;
                if p.lfo_on {
                    let ph = p.sync_phase.clamp(0.0, 100.0) * 0.01;
                    let st_ph = if ch == 1 { p.stereo_phase.clamp(-180.0, 180.0) / 360.0 } else { 0.0 };
                    let v = self.lfo[ch].next_at(
                        inc(lfo_rate),
                        p.waveform,
                        p.pulse_width.clamp(0.0, 100.0) * 0.01,
                        ph + st_ph,
                    );
                    modv += v * (p.lfo_amount.clamp(0.0, 100.0) * 0.01) * 4.0;
                }
                if modv != 0.0 {
                    let q = 0.5 + p.resonance.clamp(0.0, 100.0) * 0.095;
                    let c = (p.cutoff * 2f32.powf(modv)).clamp(20.0, self.sr * 0.49);
                    for i2 in 0..1 + p.slope.min(3) as usize / 2 {
                        match p.ftype {
                            1 => self.filt[ch][i2].bandpass(c, q, self.sr),
                            2 => self.filt[ch][i2].highpass(c, q, self.sr),
                            3 => self.filt[ch][i2].peak(c, q, p.resonance.clamp(0.0, 100.0) * 0.12, self.sr),
                            _ => self.filt[ch][i2].lowpass(c, q, self.sr),
                        }
                    }
                }
                x = self.fat[ch].process(x);
                if p.filter_on {
                    for i2 in 0..1 + p.slope.min(3) as usize / 2 {
                        x = self.filt[ch][i2].process(x);
                    }
                }
                if p.dist_on {
                    x = Self::distort(x * (1.0 + p.post_filter.clamp(0.0, 100.0) * 0.08), p.dist_mode);
                }
                outs[ch] = xin * dry + x * (1.0 - dry);
            }
            l[i] = (outs[0] * out).clamp(-8.0, 8.0);
            r[i] = (outs[1] * out).clamp(-8.0, 8.0);
        }
    }
}

// ── Fuzz-Wah ────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FuzzWahParams {
    pub comp_on: bool,
    pub comp_ratio: f32,
    pub fuzz_on: bool,
    pub fuzz_gain: f32,
    pub fuzz_tone: f32,
    pub wah_on: bool,
    /// 0 Classic, 1 Retro, 2 Modern, 3 Opto 1, 4 Opto 2, 5 Resonant LP, 6 Resonant HP, 7 Peak.
    pub wah_type: u8,
    pub auto_gain: bool,
    pub relative_q: f32,
    pub wah_level: f32,
    pub depth: f32,
    pub attack: f32,
    pub release: f32,
    pub range: f32,
    pub range_min: f32,
    pub range_max: f32,
}

impl Default for FuzzWahParams {
    fn default() -> Self {
        FuzzWahParams {
            comp_on: true,
            comp_ratio: 4.0,
            fuzz_on: true,
            fuzz_gain: 50.0,
            fuzz_tone: 50.0,
            wah_on: true,
            wah_type: 0,
            auto_gain: true,
            relative_q: 50.0,
            wah_level: 100.0,
            depth: 50.0,
            attack: 10.0,
            release: 200.0,
            range: 50.0,
            range_min: 0.0,
            range_max: 100.0,
        }
    }
}

#[derive(Clone)]
pub struct FuzzWah {
    sr: f32,
    wah: [Bq; 2],
    tone_lp: [OnePole; 2],
    tone_hp: [OnePole; 2],
    env: f32,
    gain: f32,
    pub params: FuzzWahParams,
}

pub const WAH_TYPES: &[&str] = &[
    "Classic Wah",
    "Retro Wah",
    "Modern Wah",
    "Opto Wah 1",
    "Opto Wah 2",
    "Resonant LP",
    "Resonant HP",
    "Peak",
];

impl FuzzWah {
    pub fn new(sr: f32) -> Self {
        let mut w = FuzzWah {
            sr: 0.0,
            wah: [Bq::default(); 2],
            tone_lp: [OnePole::default(); 2],
            tone_hp: [OnePole::default(); 2],
            env: 0.0,
            gain: 1.0,
            params: FuzzWahParams::default(),
        };
        w.set_sample_rate(sr);
        w
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.params = FuzzWahParams::default();
        for ch in 0..2 {
            self.tone_lp[ch].set_lowpass(5000.0, self.sr);
            self.tone_hp[ch].set_lowpass(200.0, self.sr);
        }
    }
    pub fn set_params(&mut self, p: FuzzWahParams) {
        self.params = p;
    }
    pub fn reset(&mut self) {
        for ch in 0..2 {
            self.wah[ch].reset();
            self.tone_lp[ch].reset();
            self.tone_hp[ch].reset();
        }
        self.env = 0.0;
        self.gain = 1.0;
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let p = self.params;
        let atk = ms_coef(p.attack, self.sr);
        let rel = ms_coef(p.release, self.sr);
        let q = 0.7 + p.relative_q.clamp(0.0, 100.0) * 0.12;
        let depth = p.depth.clamp(0.0, 100.0) * 0.01;
        let rmin = p.range_min.clamp(0.0, 100.0) * 0.01;
        let rmax = p.range_max.clamp(0.0, 100.0) * 0.01;
        let ratio = p.comp_ratio.max(1.0);
        for i in 0..n {
            let mut outs = [0.0f32; 2];
            for ch in 0..2 {
                let xin = if ch == 0 { l[i] } else { r[i] };
                let mut x = xin;
                // Compressore d'ingresso.
                if p.comp_on {
                    let ax = x.abs();
                    if ax > 0.25 {
                        let over = ax / 0.25;
                        let g = over.powf(1.0 / ratio - 1.0);
                        x *= g;
                    }
                }
                // Fuzz.
                if p.fuzz_on {
                    let g = 1.0 + p.fuzz_gain.clamp(0.0, 100.0) * 0.15;
                    let y = (x * g).clamp(-1.0, 1.0);
                    // Asimmetria tipica dei fuzz a transistor.
                    let y = y + 0.15 * y * y;
                    let tone = p.fuzz_tone.clamp(0.0, 100.0) * 0.01;
                    let lp = self.tone_lp[ch].lp(y);
                    let hp = self.tone_hp[ch].hp(y);
                    x = lp * (1.0 - tone) + (y - hp) * tone;
                }
                // Auto Wah.
                if p.wah_on {
                    // Range = posizione del pedale (MIDI); Depth la sposta verso l'inviluppo;
                    // Range Min/Max delimitano l'escursione.
                    let pos = (p.range.clamp(0.0, 100.0) * 0.01 * (1.0 - depth) + self.env * depth).clamp(0.0, 1.0);
                    let ped = rmin + (rmax - rmin) * pos;
                    let f = 300.0 * 2f32.powf(ped * 3.6);
                    match p.wah_type {
                        5 => self.wah[ch].lowpass(f, q, self.sr),
                        6 => self.wah[ch].highpass(f, q, self.sr),
                        7 => self.wah[ch].high_shelf(f, 18.0, self.sr),
                        _ => self.wah[ch].bandpass(f, q, self.sr),
                    }
                    x = self.wah[ch].process(x) + x * (1.0 - p.wah_level.clamp(0.0, 100.0) * 0.01);
                }
                outs[ch] = x;
            }
            // Inviluppo comune (segue l'ingresso).
            let ax = l[i].abs().max(r[i].abs());
            let c = if ax > self.env { atk } else { rel };
            self.env += (ax - self.env) * c;
            // Auto Gain: mantiene stabile il livello d'uscita.
            if p.auto_gain {
                let target = 1.0 / (1.0 + self.env * 2.0).max(0.2);
                self.gain += (target - self.gain) * 0.001;
            } else {
                self.gain = 1.0;
            }
            l[i] = (outs[0] * self.gain).clamp(-8.0, 8.0);
            r[i] = (outs[1] * self.gain).clamp(-8.0, 8.0);
        }
    }
}

// ── Spectral Gate ───────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SpectralGateParams {
    pub threshold: f32,
    pub speed: f32,
    pub cf_mod: f32,
    pub bw_mod: f32,
    pub center_freq: f32,
    pub bandwidth: f32,
    pub low_level: f32,
    pub super_energy: f32,
    pub sub_energy: f32,
    pub high_level: f32,
    pub gain: f32,
}

impl Default for SpectralGateParams {
    fn default() -> Self {
        SpectralGateParams {
            threshold: 0.5,
            speed: 1.0,
            cf_mod: 0.0,
            bw_mod: 0.0,
            center_freq: 1000.0,
            bandwidth: 2000.0,
            low_level: 0.0,
            super_energy: 50.0,
            sub_energy: 50.0,
            high_level: 0.0,
            gain: 0.0,
        }
    }
}

#[derive(Clone)]
pub struct SpectralGate {
    sr: f32,
    low: [[Bq; 2]; 2],
    mid: [[Bq; 2]; 2],
    high: [[Bq; 2]; 2],
    env: f32,
    lfo: Lfo,
    pub params: SpectralGateParams,
}

impl SpectralGate {
    pub fn new(sr: f32) -> Self {
        let mut s = SpectralGate {
            sr: 0.0,
            low: [[Bq::default(); 2]; 2],
            mid: [[Bq::default(); 2]; 2],
            high: [[Bq::default(); 2]; 2],
            env: 0.0,
            lfo: Lfo::default(),
            params: SpectralGateParams::default(),
        };
        s.set_sample_rate(sr);
        s
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.params = SpectralGateParams::default();
        self.update();
    }
    pub fn set_params(&mut self, p: SpectralGateParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        let cf = p.center_freq.clamp(20.0, self.sr * 0.49);
        let bw = p.bandwidth.clamp(20.0, self.sr * 0.49).max(cf * 0.05);
        let lo = (cf - bw * 0.5).max(20.0);
        let hi = (cf + bw * 0.5).min(self.sr * 0.49);
        for ch in 0..2 {
            let q = cf / bw;
            self.low[ch][0].lowpass(lo, 0.707, self.sr);
            self.mid[ch][0].bandpass(cf, q.max(0.3), self.sr);
            self.high[ch][0].highpass(hi, 0.707, self.sr);
        }
    }
    pub fn reset(&mut self) {
        for ch in 0..2 {
            self.low[ch][0].reset();
            self.mid[ch][0].reset();
            self.high[ch][0].reset();
        }
        self.env = 0.0;
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let p = self.params;
        let inc = p.speed.max(0.001) / self.sr;
        let thr = p.threshold.clamp(0.0, 1.0);
        let gain = db(p.gain);
        let lowl = p.low_level.clamp(0.0, 100.0) * 0.01;
        let highl = p.high_level.clamp(0.0, 100.0) * 0.01;
        let super_e = p.super_energy.clamp(0.0, 100.0) * 0.01;
        let sub_e = p.sub_energy.clamp(0.0, 100.0) * 0.01;
        for i in 0..n {
            let dl = l[i];
            let dr = r[i];
            let mut cm = [0.0f32; 2];
            for ch in 0..2 {
                let x = if ch == 0 { dl } else { dr };
                let lo_b = self.low[ch][0].process(x);
                let mid_b = self.mid[ch][0].process(x);
                let hi_b = self.high[ch][0].process(x);
                let e = mid_b.abs();
                self.env += (e - self.env) * 0.01;
                // Il gate divide sopra/sotto soglia; le due energie pesano le bande.
                let above = if self.env > thr { 1.0 } else { 0.0 };
                let gated = mid_b * (2.0 * (sub_e * (1.0 - above) + super_e * above));
                cm[ch] = lo_b * lowl + gated + hi_b * highl;
            }
            // Modulazione del centro/banda tramite l'intensità (qui un tremolo sul gate).
            let m = 1.0
                + p.cf_mod.clamp(0.0, 100.0) * 0.01 * self.lfo.next(inc, 0, 0.5) * 0.25
                + p.bw_mod.clamp(0.0, 100.0) * 0.01 * self.lfo.next(inc, 0, 0.5) * 0.25;
            l[i] = (cm[0] * m * gain).clamp(-8.0, 8.0);
            r[i] = (cm[1] * m * gain).clamp(-8.0, 8.0);
        }
    }
}
