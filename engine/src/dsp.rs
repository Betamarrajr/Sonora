//! Blocchi DSP di base: filtri, compressore, riverbero, rumore.

use std::f32::consts::PI;

/// Generatore di rumore bianco deterministico (xorshift32).
#[derive(Clone)]
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Noise(seed.max(1))
    }
    #[inline]
    pub fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Filtro biquad (forma diretta I trasposta), coefficienti RBJ.
#[derive(Clone, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
    /// Ultimi parametri usati, per ricalcolare solo quando cambiano.
    key: (u8, f32, f32),
}

impl Biquad {
    pub fn identity() -> Self {
        Biquad { b0: 1.0, ..Default::default() }
    }

    fn set(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    /// kind: 0 = low shelf, 1 = peaking (Q=0.7), 2 = high shelf.
    pub fn configure(&mut self, kind: u8, freq: f32, gain_db: f32, sr: f32) {
        if self.key == (kind, freq, gain_db) && self.b0 != 0.0 {
            return;
        }
        self.key = (kind, freq, gain_db);
        if gain_db.abs() < 0.01 {
            self.set(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
            return;
        }
        let a = 10f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sr;
        let (sin, cos) = w0.sin_cos();
        match kind {
            1 => {
                let alpha = sin / (2.0 * 0.7);
                self.set(1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a);
            }
            _ => {
                // Shelf con pendenza S = 1.
                let alpha = sin / 2.0 * 2f32.sqrt();
                let sq = 2.0 * a.sqrt() * alpha;
                if kind == 0 {
                    self.set(
                        a * ((a + 1.0) - (a - 1.0) * cos + sq),
                        2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                        a * ((a + 1.0) - (a - 1.0) * cos - sq),
                        (a + 1.0) + (a - 1.0) * cos + sq,
                        -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                        (a + 1.0) + (a - 1.0) * cos - sq,
                    );
                } else {
                    self.set(
                        a * ((a + 1.0) + (a - 1.0) * cos + sq),
                        -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                        a * ((a + 1.0) + (a - 1.0) * cos - sq),
                        (a + 1.0) - (a - 1.0) * cos + sq,
                        2.0 * ((a - 1.0) - (a + 1.0) * cos),
                        (a + 1.0) - (a - 1.0) * cos - sq,
                    );
                }
            }
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// Filtro a variabili di stato (topologia TPT), uscite LP/BP/HP.
#[derive(Clone, Default)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
}

pub struct SvfOut {
    pub lp: f32,
    pub bp: f32,
    pub hp: f32,
}

impl Svf {
    /// `res` 0..1 (1 = vicino all'auto-oscillazione).
    #[inline]
    pub fn process(&mut self, x: f32, cutoff: f32, res: f32, sr: f32) -> SvfOut {
        let fc = cutoff.clamp(20.0, sr * 0.45);
        let g = (PI * fc / sr).tan();
        let k = 2.0 - 1.95 * res.clamp(0.0, 1.0);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        SvfOut { lp: v2, bp: v1, hp: x - k * v1 - v2 }
    }
}

/// Compressore feed-forward stereo collegato, rilevatore di picco.
#[derive(Clone, Default)]
pub struct Compressor {
    env: f32,
}

impl Compressor {
    /// Restituisce il guadagno da applicare al campione corrente.
    #[inline]
    pub fn gain(&mut self, level: f32, threshold_db: f32, ratio: f32, sr: f32) -> f32 {
        let att = (-1.0 / (0.005 * sr)).exp();
        let rel = (-1.0 / (0.120 * sr)).exp();
        let coef = if level > self.env { att } else { rel };
        self.env = coef * self.env + (1.0 - coef) * level;
        let db = 20.0 * self.env.max(1e-9).log10();
        let over = db - threshold_db;
        if over <= 0.0 {
            1.0
        } else {
            let reduced = over / ratio.max(1.0);
            10f32.powf((reduced - over) / 20.0)
        }
    }
}

/// Riverbero a pettini e passa-tutto (stile Schroeder/Moorer).
pub struct Reverb {
    combs_l: Vec<Comb>,
    combs_r: Vec<Comb>,
    aps_l: Vec<Allpass>,
    aps_r: Vec<Allpass>,
}

struct Comb {
    buf: Vec<f32>,
    idx: usize,
    store: f32,
}

struct Allpass {
    buf: Vec<f32>,
    idx: usize,
}

impl Comb {
    #[inline]
    fn process(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.buf[self.idx];
        self.store = out * (1.0 - damp) + self.store * damp;
        self.buf[self.idx] = x + self.store * feedback;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

impl Allpass {
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let b = self.buf[self.idx];
        let out = b - x;
        self.buf[self.idx] = x + b * 0.5;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

impl Reverb {
    pub fn new(sr: f32) -> Self {
        // Ritardi in campioni riferiti a 44.1 kHz, scalati alla frequenza reale.
        let scale = sr / 44100.0;
        let comb_lens = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
        let ap_lens = [556, 441, 341, 225];
        let spread = 23;
        let mk_comb = |n: usize| Comb { buf: vec![0.0; ((n as f32 * scale) as usize).max(1)], idx: 0, store: 0.0 };
        let mk_ap = |n: usize| Allpass { buf: vec![0.0; ((n as f32 * scale) as usize).max(1)], idx: 0 };
        Reverb {
            combs_l: comb_lens.iter().map(|&n| mk_comb(n)).collect(),
            combs_r: comb_lens.iter().map(|&n| mk_comb(n + spread)).collect(),
            aps_l: ap_lens.iter().map(|&n| mk_ap(n)).collect(),
            aps_r: ap_lens.iter().map(|&n| mk_ap(n + spread)).collect(),
        }
    }

    /// Elabora un campione stereo, restituisce solo il segnale riverberato.
    #[inline]
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let input = (l + r) * 0.015;
        let (fb, damp) = (0.84, 0.25);
        let mut ol = 0.0;
        let mut or = 0.0;
        for c in &mut self.combs_l {
            ol += c.process(input, fb, damp);
        }
        for c in &mut self.combs_r {
            or += c.process(input, fb, damp);
        }
        for a in &mut self.aps_l {
            ol = a.process(ol);
        }
        for a in &mut self.aps_r {
            or = a.process(or);
        }
        (ol, or)
    }

    pub fn clear(&mut self) {
        for c in self.combs_l.iter_mut().chain(self.combs_r.iter_mut()) {
            c.buf.iter_mut().for_each(|v| *v = 0.0);
            c.store = 0.0;
        }
        for a in self.aps_l.iter_mut().chain(self.aps_r.iter_mut()) {
            a.buf.iter_mut().for_each(|v| *v = 0.0);
        }
    }
}

/// Pan a potenza costante: restituisce (guadagno L, guadagno R).
#[inline]
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let p = (pan.clamp(-1.0, 1.0) + 1.0) * 0.25 * PI;
    (p.cos(), p.sin())
}

pub fn midi_to_freq(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}
