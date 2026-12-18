//! Distorsioni della Fase 24: Bitcrusher, ChromaGlow, Clip Distortion, Distortion,
//! Distortion II, Overdrive, Phase Distortion; più gli effetti Specialized Exciter
//! e SubBass.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «Distortion effects» (78–86) e
//! «Specialized effects» (351–354).

use std::f32::consts::TAU;

// ── Filtri di servizio ───────────────────────────────────────────────────────

/// Filtro a un polo (6 dB/ott) con uscita passa-basso e passa-alto.
#[derive(Clone, Copy, Debug, Default)]
pub struct OnePole {
    a: f32,
    y: f32,
}

impl OnePole {
    pub fn set_lowpass(&mut self, hz: f32, sr: f32) {
        let f = hz.clamp(10.0, sr * 0.49);
        self.a = 1.0 - (-TAU * f / sr.max(1.0)).exp();
    }
    pub fn reset(&mut self) {
        self.y = 0.0;
    }
    #[inline]
    pub fn lp(&mut self, x: f32) -> f32 {
        self.y += self.a * (x - self.y);
        self.y
    }
    #[inline]
    pub fn hp(&mut self, x: f32) -> f32 {
        let l = self.lp(x);
        x - l
    }
}

/// Biquad RBJ (forma diretta II trasposta).
#[derive(Clone, Copy, Debug, Default)]
pub struct Bq {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Bq {
    fn from(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        Bq { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    /// Riporta il filtro alla funzione identità (passa tutto).
    /// Copia solo i coefficienti (lo stato resta): stesso filtro sull'altro canale.
    pub fn copy_coefs(&mut self, o: &Bq) {
        self.b0 = o.b0;
        self.b1 = o.b1;
        self.b2 = o.b2;
        self.a1 = o.a1;
        self.a2 = o.a2;
    }
    /// Filtro neutro. Conserva lo stato (z1, z2): i pedali lo chiamano a ogni
    /// cambio di parametro e l'azzeramento faceva un clic.
    pub fn identity(&mut self) {
        let (z1, z2) = (self.z1, self.z2);
        *self = Bq { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1, z2 };
    }
    /// Modulo della risposta in frequenza a `hz` (guadagno lineare).
    pub fn magnitude(&self, hz: f32, sr: f32) -> f32 {
        let w = TAU * hz.clamp(1.0, sr.max(2.0) * 0.49) / sr.max(2.0);
        let (c1, s1) = (w.cos(), w.sin());
        let (c2, s2) = ((2.0 * w).cos(), (2.0 * w).sin());
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        ((nr * nr + ni * ni) / (dr * dr + di * di).max(1e-20)).sqrt()
    }
    pub fn lowpass(&mut self, hz: f32, q: f32, sr: f32) {
        let f = hz.clamp(10.0, sr * 0.49);
        let w = TAU * f / sr.max(1.0);
        let (cw, sw) = (w.cos(), w.sin());
        let alpha = sw / (2.0 * q.max(0.05));
        let n = Self::from((1.0 - cw) * 0.5, 1.0 - cw, (1.0 - cw) * 0.5, 1.0 + alpha, -2.0 * cw, 1.0 - alpha);
        let (z1, z2) = (self.z1, self.z2);
        *self = n;
        self.z1 = z1;
        self.z2 = z2;
    }
    pub fn highpass(&mut self, hz: f32, q: f32, sr: f32) {
        let f = hz.clamp(10.0, sr * 0.49);
        let w = TAU * f / sr.max(1.0);
        let (cw, sw) = (w.cos(), w.sin());
        let alpha = sw / (2.0 * q.max(0.05));
        let n = Self::from((1.0 + cw) * 0.5, -(1.0 + cw), (1.0 + cw) * 0.5, 1.0 + alpha, -2.0 * cw, 1.0 - alpha);
        let (z1, z2) = (self.z1, self.z2);
        *self = n;
        self.z1 = z1;
        self.z2 = z2;
    }
    pub fn bandpass(&mut self, hz: f32, q: f32, sr: f32) {
        let f = hz.clamp(10.0, sr * 0.49);
        let w = TAU * f / sr.max(1.0);
        let (cw, sw) = (w.cos(), w.sin());
        let alpha = sw / (2.0 * q.max(0.05));
        let n = Self::from(alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cw, 1.0 - alpha);
        let (z1, z2) = (self.z1, self.z2);
        *self = n;
        self.z1 = z1;
        self.z2 = z2;
    }
    pub fn high_shelf(&mut self, hz: f32, gain_db: f32, sr: f32) {
        let f = hz.clamp(10.0, sr * 0.49);
        let a = 10f32.powf(gain_db / 40.0);
        let w = TAU * f / sr.max(1.0);
        let (cw, sw) = (w.cos(), w.sin());
        let alpha = sw / 2.0 * (2.0f32).sqrt();
        let sq = 2.0 * a.sqrt() * alpha;
        let n = Self::from(
            a * ((a + 1.0) + (a - 1.0) * cw + sq),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cw),
            a * ((a + 1.0) + (a - 1.0) * cw - sq),
            (a + 1.0) - (a - 1.0) * cw + sq,
            2.0 * ((a - 1.0) - (a + 1.0) * cw),
            (a + 1.0) - (a - 1.0) * cw - sq,
        );
        let (z1, z2) = (self.z1, self.z2);
        *self = n;
        self.z1 = z1;
        self.z2 = z2;
    }
    pub fn low_shelf(&mut self, hz: f32, gain_db: f32, sr: f32) {
        let f = hz.clamp(10.0, sr * 0.49);
        let a = 10f32.powf(gain_db / 40.0);
        let w = TAU * f / sr.max(1.0);
        let (cw, sw) = (w.cos(), w.sin());
        let alpha = sw / 2.0 * (2.0f32).sqrt();
        let sq = 2.0 * a.sqrt() * alpha;
        let n = Self::from(
            a * ((a + 1.0) - (a - 1.0) * cw + sq),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cw),
            a * ((a + 1.0) - (a - 1.0) * cw - sq),
            (a + 1.0) + (a - 1.0) * cw + sq,
            -2.0 * ((a - 1.0) + (a + 1.0) * cw),
            (a + 1.0) + (a - 1.0) * cw - sq,
        );
        let (z1, z2) = (self.z1, self.z2);
        *self = n;
        self.z1 = z1;
        self.z2 = z2;
    }
    /// Filtro a campana (peaking EQ).
    pub fn peak(&mut self, hz: f32, q: f32, gain_db: f32, sr: f32) {
        let f = hz.clamp(10.0, sr * 0.49);
        let a = 10f32.powf(gain_db / 40.0);
        let w = TAU * f / sr.max(1.0);
        let (cw, sw) = (w.cos(), w.sin());
        let alpha = sw / (2.0 * q.max(0.05));
        let n = Self::from(
            1.0 + alpha * a,
            -2.0 * cw,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cw,
            1.0 - alpha / a,
        );
        let (z1, z2) = (self.z1, self.z2);
        *self = n;
        self.z1 = z1;
        self.z2 = z2;
    }
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[inline]
fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

// ── Bitcrusher ───────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BitcrusherParams {
    /// 0 Fold, 1 Clip, 2 Wrap.
    pub mode: u8,
    pub drive_db: f32,
    pub resolution: f32,
    pub downsampling: f32,
    pub mix: f32,
    pub clip_level_db: f32,
}

impl Default for BitcrusherParams {
    fn default() -> Self {
        BitcrusherParams { mode: 0, drive_db: 0.0, resolution: 24.0, downsampling: 1.0, mix: 100.0, clip_level_db: 0.0 }
    }
}

#[derive(Clone)]
pub struct Bitcrusher {
    sr: f32,
    hold: [f32; 2],
    count: [f32; 2],
    pub params: BitcrusherParams,
}

/// Ripiegamento a triangolo in [-t, t] (identità per |x| ≤ t). La versione
/// precedente restituiva solo valori ≥ 0: raddrizzava il segnale (DC forte).
fn fold(x: f32, t: f32) -> f32 {
    let p = 4.0 * t;
    let mut y = (x + t).rem_euclid(p);
    if y > 2.0 * t {
        y = p - y;
    }
    y - t
}

fn wrap(x: f32, t: f32) -> f32 {
    let p = 2.0 * t;
    (x + t).rem_euclid(p) - t
}

impl Bitcrusher {
    pub fn new(sr: f32) -> Self {
        let mut b = Bitcrusher { sr: 0.0, hold: [0.0; 2], count: [0.0; 2], params: BitcrusherParams::default() };
        b.set_sample_rate(sr);
        b
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.params = BitcrusherParams::default();
    }
    pub fn set_params(&mut self, p: BitcrusherParams) {
        self.params = p;
    }
    pub fn reset(&mut self) {
        self.hold = [0.0; 2];
        self.count = [0.0; 2];
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let p = self.params;
        let g = db(p.drive_db);
        let t = db(p.clip_level_db).clamp(1e-4, 4.0);
        let bits = p.resolution.clamp(1.0, 24.0);
        let step = (2.0 * t / (2f32.powf(bits) - 1.0)).max(1e-7);
        let ds = p.downsampling.clamp(1.0, 64.0).round().max(1.0) as usize;
        let mix = p.mix.clamp(0.0, 100.0) * 0.01;
        for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
            for i in 0..n {
                let dry = buf[i];
                let mut x = dry * g;
                x = match p.mode {
                    0 => fold(x, t),
                    2 => wrap(x, t),
                    _ => x.clamp(-t, t),
                };
                x = (x / step).round() * step;
                // Downsampling: campiona e mantieni.
                if self.count[ch] <= 0.0 {
                    self.hold[ch] = x;
                }
                self.count[ch] += 1.0;
                if self.count[ch] >= ds as f32 {
                    self.count[ch] = 0.0;
                }
                buf[i] = dry * (1.0 - mix) + self.hold[ch] * mix;
            }
        }
    }
}

// ── ChromaGlow ───────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChromaGlowParams {
    /// 0 Retro Tube, 1 Modern Tube, 2 Magnetic, 3 Squeeze, 4 Analog Preamp.
    pub model: u8,
    pub style: u8,
    pub drive_db: f32,
    pub bypass_below: bool,
    pub bypass_freq: f32,
    pub level_in_db: f32,
    pub level_out_db: f32,
    pub mix: f32,
    pub low_cut: bool,
    pub low_cut_freq: f32,
    pub high_cut: bool,
    pub high_cut_freq: f32,
    /// Pendenza del taglio bassi (0 = 6, 1 = 12, 2 = 18, 3 = 24 dB/ott).
    pub low_cut_slope: u8,
    pub low_cut_reso: f32,
    /// Taglio bassi applicato prima della saturazione (altrimenti dopo).
    pub low_cut_pre: bool,
    pub high_cut_slope: u8,
    pub high_cut_reso: f32,
    pub high_cut_pre: bool,
}

impl Default for ChromaGlowParams {
    fn default() -> Self {
        ChromaGlowParams {
            model: 0,
            style: 0,
            drive_db: 0.0,
            bypass_below: false,
            bypass_freq: 500.0,
            level_in_db: 0.0,
            level_out_db: 0.0,
            mix: 100.0,
            low_cut: false,
            low_cut_freq: 100.0,
            high_cut: false,
            high_cut_freq: 12000.0,
            low_cut_slope: 1,
            low_cut_reso: 0.0,
            low_cut_pre: false,
            high_cut_slope: 1,
            high_cut_reso: 0.0,
            high_cut_pre: false,
        }
    }
}

#[derive(Clone)]
pub struct ChromaGlow {
    sr: f32,
    /// Filtri di taglio bassi/alti (2 stadi per canale per le pendenze alte).
    low: [[Bq; 2]; 2],
    high: [[Bq; 2]; 2],
    bypass: [OnePole; 2],
    comp: [f32; 2],
    pub params: ChromaGlowParams,
}

/// Curve di saturazione per i cinque modelli di ChromaGlow.
#[inline]
fn sat(x: f32, model: u8, style: u8) -> f32 {
    match model {
        // Tubo valvolare: asimmetria con armoniche pari.
        0 => {
            let k = if style == 0 { 1.6 } else { 2.4 };
            let even = if style == 0 { 0.12 } else { 0.25 };
            (x * k).tanh() + even * (x * x * 0.5 * x.signum()).tanh() * 0.5
        }
        // Tubo moderno: più compatto.
        1 => {
            let k = if style == 0 { 1.2 } else { 2.0 };
            let n = x * k;
            n / (1.0 + n.abs())
        }
        // Magnetico (nastro): compressione dolce + tanh.
        2 => {
            let k = if style == 0 { 1.0 } else { 1.8 };
            (x * k).tanh() * (1.0 - 0.08 * (x * x).min(1.0))
        }
        // Squeeze: spinta da compressore.
        3 => {
            let k = if style == 0 { 2.0 } else { 4.0 };
            let y = x * k;
            y / (1.0 + y.abs() * 0.8) * 1.4
        }
        // Preamplificatore analogico.
        _ => {
            let k = if style == 0 { 0.8 } else { 1.4 };
            x * k - (x * k).powi(3) / 3.0
        }
    }
}

impl ChromaGlow {
    pub fn new(sr: f32) -> Self {
        let mut c = ChromaGlow {
            sr: 0.0,
            low: [[Bq::default(); 2]; 2],
            high: [[Bq::default(); 2]; 2],
            bypass: [OnePole::default(); 2],
            comp: [1.0; 2],
            params: ChromaGlowParams::default(),
        };
        c.set_sample_rate(sr);
        c
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        let p = self.params;
        self.set_params(p);
    }
    pub fn set_params(&mut self, p: ChromaGlowParams) {
        self.params = p;
        let ql = 0.5 + p.low_cut_reso.clamp(0.0, 100.0) * 0.095;
        let qh = 0.5 + p.high_cut_reso.clamp(0.0, 100.0) * 0.095;
        let nl = 1 + p.low_cut_slope.min(3) as usize / 2;
        let nh = 1 + p.high_cut_slope.min(3) as usize / 2;
        for ch in 0..2 {
            for k in 0..2 {
                if k < nl {
                    self.low[ch][k].highpass(p.low_cut_freq, ql, self.sr);
                } else {
                    self.low[ch][k].identity();
                }
                if k < nh {
                    self.high[ch][k].lowpass(p.high_cut_freq, qh, self.sr);
                } else {
                    self.high[ch][k].identity();
                }
            }
        }
        for f in self.bypass.iter_mut() {
            f.set_lowpass(p.bypass_freq, self.sr);
        }
    }
    pub fn reset(&mut self) {
        for ch in 0..2 {
            for k in 0..2 {
                self.low[ch][k].reset();
                self.high[ch][k].reset();
            }
        }
        for f in self.bypass.iter_mut() {
            f.reset();
        }
        self.comp = [1.0; 2];
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let p = self.params;
        let g = db(p.drive_db + p.level_in_db);
        let out = db(p.level_out_db);
        let mix = p.mix.clamp(0.0, 100.0) * 0.01;
        let nl = 1 + p.low_cut_slope.min(3) as usize / 2;
        let nh = 1 + p.high_cut_slope.min(3) as usize / 2;
        for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
            for i in 0..n {
                let dry = buf[i];
                // Bypass sotto la soglia: il filtro a un polo segue l'inviluppo.
                if p.bypass_below {
                    let low = self.bypass[ch].lp(dry.abs());
                    if low < 0.01 {
                        buf[i] = dry;
                        continue;
                    }
                }
                // Tagli Pre: applicati prima della saturazione.
                let mut x = dry * g;
                if p.low_cut && p.low_cut_pre {
                    for k in 0..nl {
                        x = self.low[ch][k].process(x);
                    }
                }
                if p.high_cut && p.high_cut_pre {
                    for k in 0..nh {
                        x = self.high[ch][k].process(x);
                    }
                }
                let mut wet = sat(x, p.model, p.style);
                // Compressione dolce del rilevatore (inviluppo).
                let env = wet.abs();
                let target = 1.0 / (1.0 + env * 0.3);
                self.comp[ch] += (target - self.comp[ch]) * 0.002;
                wet *= self.comp[ch];
                // Tagli Post: applicati dopo la saturazione (default).
                if p.high_cut && !p.high_cut_pre {
                    for k in 0..nh {
                        wet = self.high[ch][k].process(wet);
                    }
                }
                if p.low_cut && !p.low_cut_pre {
                    for k in 0..nl {
                        wet = self.low[ch][k].process(wet);
                    }
                }
                buf[i] = (dry * (1.0 - mix) + wet * out * mix).clamp(-8.0, 8.0);
            }
        }
    }
}

// ── Clip Distortion ──────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ClipDistortionParams {
    pub input_gain_db: f32,
    pub drive: f32,
    pub tone: f32,
    pub symmetry: f32,
    pub clip_filter: f32,
    pub mix: f32,
    pub high_shelf_freq: f32,
    pub high_shelf_db: f32,
    pub lp_filter: f32,
    pub output_gain_db: f32,
}

impl Default for ClipDistortionParams {
    fn default() -> Self {
        ClipDistortionParams {
            input_gain_db: 0.0,
            drive: 50.0,
            tone: 200.0,
            symmetry: 0.0,
            clip_filter: 8000.0,
            mix: 100.0,
            high_shelf_freq: 8000.0,
            high_shelf_db: 0.0,
            lp_filter: 20000.0,
            output_gain_db: 0.0,
        }
    }
}

#[derive(Clone)]
pub struct ClipDistortion {
    sr: f32,
    tone: [OnePole; 2],
    clip_lp: [OnePole; 2],
    shelf: [Bq; 2],
    lp: [OnePole; 2],
    pub params: ClipDistortionParams,
}

impl ClipDistortion {
    pub fn new(sr: f32) -> Self {
        let mut c = ClipDistortion {
            sr: 0.0,
            tone: [OnePole::default(); 2],
            clip_lp: [OnePole::default(); 2],
            shelf: [Bq::default(); 2],
            lp: [OnePole::default(); 2],
            params: ClipDistortionParams::default(),
        };
        c.set_sample_rate(sr);
        c
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        let p = ClipDistortionParams::default();
        self.set_params(p);
    }
    pub fn set_params(&mut self, p: ClipDistortionParams) {
        self.params = p;
        for f in self.tone.iter_mut() {
            f.set_lowpass(p.tone, self.sr);
        }
        for f in self.clip_lp.iter_mut() {
            f.set_lowpass(p.clip_filter, self.sr);
        }
        for f in self.lp.iter_mut() {
            f.set_lowpass(p.lp_filter, self.sr);
        }
        for f in self.shelf.iter_mut() {
            f.high_shelf(p.high_shelf_freq, p.high_shelf_db, self.sr);
        }
    }
    pub fn reset(&mut self) {
        for f in self.tone.iter_mut() {
            f.reset();
        }
        for f in self.clip_lp.iter_mut() {
            f.reset();
        }
        for f in self.lp.iter_mut() {
            f.reset();
        }
        for f in self.shelf.iter_mut() {
            f.reset();
        }
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let p = self.params;
        let ing = db(p.input_gain_db);
        let drive = 1.0 + p.drive.clamp(0.0, 100.0) * 0.1;
        let out = db(p.output_gain_db);
        let mix = p.mix.clamp(0.0, 100.0) * 0.01;
        let shift = p.symmetry.clamp(-100.0, 100.0) * 0.005;
        for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
            for i in 0..n {
                let dry = buf[i];
                let mut x = dry * ing;
                x = self.shelf[ch].process(x);
                x = self.tone[ch].hp(x);
                x = (x * drive + shift).clamp(-1.0, 1.0) - shift;
                x = self.clip_lp[ch].lp(x);
                x = self.lp[ch].lp(x);
                buf[i] = (dry * (1.0 - mix) + x * out * mix).clamp(-8.0, 8.0);
            }
        }
    }
}

// ── Distortion / Overdrive ───────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DistortionParams {
    pub drive: f32,
    pub tone: f32,
    pub output_db: f32,
    pub level_comp: bool,
}

impl Default for DistortionParams {
    fn default() -> Self {
        DistortionParams { drive: 50.0, tone: 8000.0, output_db: 0.0, level_comp: false }
    }
}

/// Distortion e Overdrive condividono la struttura; cambia la curva.
#[derive(Clone)]
pub struct Distortion {
    sr: f32,
    tone: [OnePole; 2],
    /// Anti-DC a 10 Hz: la curva asimmetrica genera un offset continuo.
    dc: [OnePole; 2],
    pub overdrive: bool,
    pub params: DistortionParams,
}

impl Distortion {
    pub fn new(sr: f32, overdrive: bool) -> Self {
        let mut d = Distortion { sr: 0.0, tone: [OnePole::default(); 2], dc: [OnePole::default(); 2], overdrive, params: DistortionParams::default() };
        d.set_sample_rate(sr);
        d
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        let p = DistortionParams::default();
        self.set_params(p);
    }
    pub fn set_params(&mut self, p: DistortionParams) {
        self.params = p;
        for f in self.tone.iter_mut() {
            f.set_lowpass(p.tone, self.sr);
        }
        for f in self.dc.iter_mut() {
            f.set_lowpass(10.0, self.sr);
        }
    }
    pub fn reset(&mut self) {
        for f in self.tone.iter_mut().chain(self.dc.iter_mut()) {
            f.reset();
        }
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let p = self.params;
        let g = 1.0 + p.drive.clamp(0.0, 100.0) * 0.12;
        let comp = if p.level_comp { 0.5 } else { 1.0 };
        let out = db(p.output_db) * comp;
        for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
            for i in 0..n {
                let x = buf[i] * g;
                let y = if self.overdrive {
                    // Overdrive simmetrico (valvole): tanh addolcito.
                    (x * 1.2).tanh()
                } else {
                    // Distortion a transistor bipolare: asimmetria.
                    if x >= 0.0 {
                        x.tanh()
                    } else {
                        (x * 1.6).tanh() / 1.6
                    }
                };
                let y = if self.overdrive { y } else { self.dc[ch].hp(y) };
                buf[i] = (self.tone[ch].lp(y) * out).clamp(-8.0, 8.0);
            }
        }
    }
}

// ── Distortion II ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Distortion2Params {
    pub pregain_db: f32,
    pub drive: f32,
    pub tone: f32,
    /// 0 Growl, 1 Bity, 2 Nasty, 3 Class AB soft, 4 Class AB hard.
    pub kind: u8,
    pub output_db: f32,
    pub mix: f32,
    pub level_comp: bool,
}

impl Default for Distortion2Params {
    fn default() -> Self {
        Distortion2Params { pregain_db: 0.0, drive: 50.0, tone: 6000.0, kind: 0, output_db: 0.0, mix: 100.0, level_comp: false }
    }
}

#[derive(Clone)]
pub struct Distortion2 {
    sr: f32,
    tone: [OnePole; 2],
    pub params: Distortion2Params,
}

impl Distortion2 {
    pub fn new(sr: f32) -> Self {
        let mut d = Distortion2 { sr: 0.0, tone: [OnePole::default(); 2], params: Distortion2Params::default() };
        d.set_sample_rate(sr);
        d
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        let p = Distortion2Params::default();
        self.set_params(p);
    }
    pub fn set_params(&mut self, p: Distortion2Params) {
        self.params = p;
        for f in self.tone.iter_mut() {
            f.set_lowpass(p.tone, self.sr);
        }
    }
    pub fn reset(&mut self) {
        for f in self.tone.iter_mut() {
            f.reset();
        }
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let p = self.params;
        let g = db(p.pregain_db) * (1.0 + p.drive.clamp(0.0, 100.0) * 0.1);
        let comp = if p.level_comp { 0.5 } else { 1.0 };
        let out = db(p.output_db) * comp;
        let mix = p.mix.clamp(0.0, 100.0) * 0.01;
        for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
            for i in 0..n {
                let dry = buf[i];
                let x = dry * g;
                let y = match p.kind {
                    0 => (x * 0.8).tanh(),                                   // Growl: morbido
                    1 => x.clamp(-0.7, 0.7) * 1.4,                           // Bity: duro
                    2 => (x * 2.0 + 0.35).tanh() - 0.35f32.tanh(),           // Nasty: asimmetrico
                    3 => (x * 1.1).tanh() * 1.0,                             // Class AB soft
                    _ => x.clamp(-0.9, 0.9),                                 // Class AB hard
                };
                let wet = self.tone[ch].lp(y) * out;
                buf[i] = (dry * (1.0 - mix) + wet * mix).clamp(-8.0, 8.0);
            }
        }
    }
}

// ── Phase Distortion ─────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PhaseDistortionParams {
    pub monitor: bool,
    pub cutoff: f32,
    pub resonance: f32,
    pub intensity: f32,
    pub phase_reverse: bool,
    /// Ritardo massimo in ms (la modulazione lo muove).
    pub delay_ms: f32,
    pub mix: f32,
}

impl Default for PhaseDistortionParams {
    fn default() -> Self {
        PhaseDistortionParams { monitor: false, cutoff: 1000.0, resonance: 20.0, intensity: 50.0, phase_reverse: false, delay_ms: 0.0, mix: 100.0 }
    }
}

#[derive(Clone)]
pub struct PhaseDistortion {
    sr: f32,
    buf: [Vec<f32>; 2],
    pos: usize,
    lp: [Bq; 2],
    pub params: PhaseDistortionParams,
}

impl PhaseDistortion {
    pub fn new(sr: f32) -> Self {
        let mut p = PhaseDistortion {
            sr: 0.0,
            buf: [Vec::new(), Vec::new()],
            pos: 0,
            lp: [Bq::default(); 2],
            params: PhaseDistortionParams::default(),
        };
        p.set_sample_rate(sr);
        p
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        let len = (self.sr * 0.11) as usize + 4;
        self.buf = [vec![0.0; len], vec![0.0; len]];
        self.pos = 0;
        // conserva i parametri correnti (ricalcola solo i filtri)
        let p = self.params;
        self.set_params(p);
    }
    pub fn set_params(&mut self, p: PhaseDistortionParams) {
        self.params = p;
        for b in self.lp.iter_mut() {
            b.lowpass(p.cutoff.clamp(10.0, self.sr * 0.45), (p.resonance.clamp(0.0, 100.0) * 0.1 + 0.5).max(0.5), self.sr);
        }
    }
    pub fn reset(&mut self) {
        for b in self.buf.iter_mut() {
            b.iter_mut().for_each(|x| *x = 0.0);
        }
        for b in self.lp.iter_mut() {
            b.reset();
        }
        self.pos = 0;
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let p = self.params;
        let len = self.buf[0].len().max(4);
        let mix = p.mix.clamp(0.0, 100.0) * 0.01;
        // Linea di ritardo modulata dal segnale stesso filtrato passa-basso
        // (catena laterale interna): più energia sotto il taglio = più ritardo.
        let max_d = (p.delay_ms.clamp(0.0, 100.0) * 0.001 * self.sr).max(1.0);
        let inten = p.intensity.clamp(0.0, 100.0) * 0.01;
        for i in 0..n {
            for ch in 0..2 {
                let dry = if ch == 0 { l[i] } else { r[i] };
                let key = self.lp[ch].process(dry);
                let m = 0.5 + 0.5 * (key * 4.0).tanh();
                // Phase Reverse: sul canale destro il ritardo cala dove a sinistra cresce
                let m = if ch == 1 && p.phase_reverse { 1.0 - m } else { m };
                let d = (max_d * (1.0 - inten) + max_d * inten * m).clamp(1.0, (len - 2) as f32);
                self.buf[ch][self.pos] = dry;
                let rp = (self.pos as f32 - d).rem_euclid(len as f32);
                let i0 = rp.floor() as usize % len;
                let i1 = (i0 + 1) % len;
                let fr = rp - rp.floor();
                let wet = self.buf[ch][i0] * (1.0 - fr) + self.buf[ch][i1] * fr;
                // Monitor: si ascolta in isolamento il segnale della catena laterale filtrata
                let y = if p.monitor { key } else { dry * (1.0 - mix) + wet * mix };
                if ch == 0 {
                    l[i] = y.clamp(-8.0, 8.0);
                } else {
                    r[i] = y.clamp(-8.0, 8.0);
                }
            }
            self.pos = (self.pos + 1) % len;
        }
    }
}

// ── Exciter ──────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ExciterParams {
    pub freq: f32,
    pub dry_signal: bool,
    pub harmonics: f32,
    pub color1: bool,
    pub color2: bool,
}

impl Default for ExciterParams {
    fn default() -> Self {
        ExciterParams { freq: 4000.0, dry_signal: true, harmonics: 50.0, color1: true, color2: false }
    }
}

#[derive(Clone)]
pub struct Exciter {
    sr: f32,
    hp: [Bq; 2],
    pub params: ExciterParams,
}

impl Exciter {
    pub fn new(sr: f32) -> Self {
        let mut e = Exciter { sr: 0.0, hp: [Bq::default(); 2], params: ExciterParams::default() };
        e.set_sample_rate(sr);
        e
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        let p = ExciterParams::default();
        self.set_params(p);
    }
    pub fn set_params(&mut self, p: ExciterParams) {
        self.params = p;
        for f in self.hp.iter_mut() {
            f.highpass(p.freq, 0.707, self.sr);
        }
    }
    pub fn reset(&mut self) {
        for f in self.hp.iter_mut() {
            f.reset();
        }
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let p = self.params;
        let h = p.harmonics.clamp(0.0, 100.0) * 0.01;
        for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
            for i in 0..n {
                let dry = buf[i];
                let hi = self.hp[ch].process(dry);
                let mut harm = hi * (1.0 + h * 3.0);
                if p.color2 {
                    harm = (harm * 2.0).tanh();
                } else if p.color1 {
                    harm = harm.tanh();
                } else {
                    harm = harm / (1.0 + harm.abs());
                }
                // Genera armoniche sopra la soglia (raddrizzamento morbido).
                let harm_gen = harm * h;
                buf[i] = if p.dry_signal { dry + harm_gen } else { harm_gen };
                buf[i] = buf[i].clamp(-8.0, 8.0);
            }
        }
    }
}

// ── SubBass ──────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SubBassParams {
    pub high_ratio: f32,
    pub high_center: f32,
    pub high_bw: f32,
    pub freq_mix: f32,
    pub low_ratio: f32,
    pub low_center: f32,
    pub low_bw: f32,
    pub dry: f32,
    pub wet: f32,
}

impl Default for SubBassParams {
    fn default() -> Self {
        SubBassParams { high_ratio: 2.0, high_center: 120.0, high_bw: 1.0, freq_mix: 50.0, low_ratio: 2.0, low_center: 80.0, low_bw: 1.0, dry: 100.0, wet: 100.0 }
    }
}

/// Inseguitore di frequenza di una banda: periodo misurato tra due
/// attraversamenti dello zero in salita, poi oscillatore sinusoidale a f/Ratio.
#[derive(Clone, Copy, Debug, Default)]
struct Track {
    prev: f32,
    count: f32,
    freq: f32,
    ph: f32,
    env: f32,
}

impl Track {
    fn process(&mut self, b: f32, ratio: f32, sr: f32, lo: f32, hi: f32) -> f32 {
        self.count += 1.0;
        if b >= 0.0 && self.prev < 0.0 {
            let f = sr / self.count.max(1.0);
            // si accettano solo periodi plausibili per la banda (altezza stabile)
            if f >= lo && f <= hi {
                self.freq = if self.freq > 0.0 { self.freq + (f - self.freq) * 0.5 } else { f };
            }
            self.count = 0.0;
        }
        self.prev = b;
        // inviluppo RMS approssimato della banda
        self.env += (b * b - self.env) * (30.0 / sr);
        let amp = (2.0 * self.env.max(0.0)).sqrt();
        if self.freq <= 0.0 {
            return 0.0;
        }
        self.ph = (self.ph + self.freq / ratio.max(1.0) / sr).fract();
        (self.ph * std::f32::consts::TAU).sin() * amp
    }
}

#[derive(Clone)]
pub struct SubBass {
    sr: f32,
    bp: [[Bq; 2]; 2],
    tr: [[Track; 2]; 2],
    pub params: SubBassParams,
}

impl SubBass {
    pub fn new(sr: f32) -> Self {
        let mut s = SubBass { sr: 0.0, bp: [[Bq::default(); 2]; 2], tr: [[Track::default(); 2]; 2], params: SubBassParams::default() };
        s.set_sample_rate(sr);
        s
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        let p = self.params;
        self.set_params(p);
    }
    pub fn set_params(&mut self, p: SubBassParams) {
        self.params = p;
        // Bandwidth in ottave → Q del passa-banda
        let q = |bw: f32| {
            let bw = bw.clamp(0.1, 10.0);
            let t = 2f32.powf(bw);
            (t.sqrt() / (t - 1.0)).clamp(0.1, 20.0)
        };
        for ch in 0..2 {
            self.bp[0][ch].bandpass(p.high_center, q(p.high_bw), self.sr);
            self.bp[1][ch].bandpass(p.low_center, q(p.low_bw), self.sr);
        }
    }
    pub fn reset(&mut self) {
        for b in self.bp.iter_mut() {
            for f in b.iter_mut() {
                f.reset();
            }
        }
        self.tr = [[Track::default(); 2]; 2];
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let p = self.params;
        // Freq Mix: 0 = solo banda bassa, 100 = solo banda alta
        let fmix = p.freq_mix.clamp(0.0, 100.0) * 0.01;
        let ratio = [p.high_ratio.clamp(1.0, 8.0), p.low_ratio.clamp(1.0, 8.0)];
        let center = [p.high_center, p.low_center];
        let bw = [p.high_bw.clamp(0.1, 10.0), p.low_bw.clamp(0.1, 10.0)];
        let gain = [2.0 * fmix, 2.0 * (1.0 - fmix)];
        let dry = p.dry.clamp(0.0, 100.0) * 0.01;
        let wet = p.wet.clamp(0.0, 100.0) * 0.01;
        let sr = self.sr;
        for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
            for x in buf.iter_mut().take(n) {
                let mut sub = 0.0;
                for band in 0..2 {
                    let b = self.bp[band][ch].process(*x);
                    let half = 2f32.powf(bw[band] * 0.5 + 0.5);
                    let (lo, hi) = (center[band] / half, center[band] * half);
                    sub += self.tr[band][ch].process(b, ratio[band], sr, lo, hi) * gain[band];
                }
                *x = (*x * dry + sub * wet).clamp(-8.0, 8.0);
            }
        }
    }
}
