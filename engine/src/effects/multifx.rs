//! Multi-effetti e Mastering Assistant della Fase 24.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «Multi-effects» (263–292) e
//! «Mastering Assistant» (173–176). Il modulo raccoglie i quattro multi-effetti
//! (Phat FX, Remix FX, Step FX, Beat Breaker) e il Mastering Assistant come
//! catene DSP autonome, senza alcun asset o nome proprietario.

use std::f32::consts::{PI, TAU};

use crate::effects::distortion::Bq;
use crate::effects::reverb::{RvCore, RvSettings};

#[inline]
fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

#[inline]
fn soft(x: f32) -> f32 {
    x.tanh()
}

/// Riduce un parametro 0–100 alla frazione 0–1.
#[inline]
fn pct(v: f32) -> f32 {
    (v.clamp(0.0, 100.0) / 100.0).clamp(0.0, 1.0)
}

/// Frequenza da un parametro 0–10 su scala logaritmica `lo..hi`.
#[inline]
fn map_hz(v: f32, lo: f32, hi: f32) -> f32 {
    let t = (v.clamp(0.0, 10.0) / 10.0).clamp(0.0, 1.0);
    lo * (hi / lo).powf(t)
}

/// Traspositore granulare a due teste (scratch e Tape Stop del Remix FX).
#[derive(Clone, Default)]
struct Shifter {
    buf: Vec<f32>,
    w: usize,
    phase: f32,
}

impl Shifter {
    fn set_len(&mut self, n: usize) {
        self.buf = vec![0.0; n.max(8)];
        self.w = 0;
        self.phase = 0.0;
    }
    fn reset(&mut self) {
        for v in self.buf.iter_mut() {
            *v = 0.0;
        }
        self.w = 0;
        self.phase = 0.0;
    }
    fn process(&mut self, x: f32, ratio: f32) -> f32 {
        let n = self.buf.len();
        if n < 64 {
            return x;
        }
        self.buf[self.w] = x;
        let l = (n / 2) as f32;
        self.phase += 1.0 - ratio;
        while self.phase >= l {
            self.phase -= l;
        }
        while self.phase < 0.0 {
            self.phase += l;
        }
        let read = |buf: &[f32], w: usize, d: f32| -> f32 {
            let mut rp = w as f32 - d;
            while rp < 0.0 {
                rp += n as f32;
            }
            while rp >= n as f32 {
                rp -= n as f32;
            }
            let i0 = rp as usize % n;
            let i1 = (i0 + 1) % n;
            let fr = rp - rp.floor();
            buf[i0] * (1.0 - fr) + buf[i1] * fr
        };
        let g1 = (std::f32::consts::PI * self.phase / l).sin();
        let d2 = (self.phase + l * 0.5) % l;
        let g2 = (std::f32::consts::PI * d2 / l).sin();
        let out = g1 * read(&self.buf, self.w, self.phase) + g2 * read(&self.buf, self.w, d2);
        self.w = (self.w + 1) % n;
        out
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Phat FX — multi-effetto «colorante».
// ═══════════════════════════════════════════════════════════════════════════

pub const PHAT_FX_DISTORTIONS: usize = 3;
pub const PHAT_FX_COMP_TYPES: usize = 8;
pub const PHAT_FX_FILTER_TYPES: usize = 5;

/// Tipi di distorsione di Phat FX.
pub const PHAT_FX_DIST_TYPES: [&str; 11] = [
    "Soft Saturation",
    "Diode",
    "Dirt",
    "Grit",
    "Tube",
    "Scream",
    "Squared",
    "Bitcrusher",
    "Downsampler",
    "Exciter",
    "Vari Drive",
];

/// Tipi di modulazione (Mod FX).
pub const PHAT_FX_MOD_TYPES: [&str; 4] = ["Chorus", "Doubler", "Ensemble", "Flanger"];

/// Tipi di esaltatore di bassi.
pub const PHAT_FX_BASS_TYPES: [&str; 4] = ["Shelf", "Peak", "Low Boost", "Tube"];

/// Forme d'onda degli LFO.
pub const PHAT_FX_LFO_WAVES: [&str; 5] = ["Seno", "Triangolo", "Rampa ↑", "Rampa ↓", "Quadra"];

/// Bersagli dei modulatori (indice nel campo `*_target`).
pub const PHAT_FX_TARGETS: [&str; 16] = [
    "Nessuno",
    "Distorsione 1",
    "Distorsione 2",
    "Distorsione 3",
    "Filtro",
    "Risonanza",
    "Drive filtro",
    "Bassi",
    "Compressore",
    "Modulazione",
    "Velocità mod",
    "Mix FX",
    "Uscita",
    "Banda bassa",
    "Banda alta",
    "Reject",
];

/// Divisioni di sincronia degli LFO (in beat).
pub const PHAT_FX_SYNC_DIV: [f32; 9] = [16.0, 8.0, 4.0, 2.0, 1.0, 0.5, 0.25, 0.125, 0.0625];

/// Unità della catena, nell'ordine predefinito.
pub const PHAT_FX_UNITS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PhatFxParams {
    pub dist1: f32,
    pub dist2: f32,
    pub dist3: f32,
    pub filter: f32,
    pub resonance: f32,
    pub filter_type: u8,
    pub bass: f32,
    pub comp: f32,
    pub comp_type: u8,
    pub mod_depth: f32,
    pub mod_rate: f32,
    pub mix: f32,
    pub output: f32,
    // Distorsioni: tipo per stadio.
    pub dist1_type: u8,
    pub dist2_type: u8,
    pub dist3_type: u8,
    // Filtro.
    pub filter_on: bool,
    pub filter_drive: f32,
    pub filter_mix: f32,
    // Bandpass.
    pub band_on: bool,
    pub band_type: u8,
    pub band_low: f32,
    pub band_high: f32,
    pub band_low_res: f32,
    pub band_high_res: f32,
    pub band_reject: f32,
    // Mod FX.
    pub mod_on: bool,
    pub mod_type: u8,
    // Bass enhancer.
    pub bass_on: bool,
    pub bass_tune: f32,
    pub bass_type: u8,
    // Compressore.
    pub comp_on: bool,
    pub comp_release: f32,
    // Envelope follower.
    pub env_on: bool,
    pub env_target: u8,
    pub env_attack: f32,
    pub env_release: f32,
    pub env_depth: f32,
    // LFO 1 e 2.
    pub lfo1_on: bool,
    pub lfo1_wave: u8,
    pub lfo1_target: u8,
    pub lfo1_rate: f32,
    pub lfo1_sync: bool,
    pub lfo1_div: u8,
    pub lfo1_depth: f32,
    pub lfo2_on: bool,
    pub lfo2_wave: u8,
    pub lfo2_target: u8,
    pub lfo2_rate: f32,
    pub lfo2_sync: bool,
    pub lfo2_div: u8,
    pub lfo2_depth: f32,
    // XY pad: due bersagli per asse.
    pub xy_x_on: bool,
    pub xy_x_t1: u8,
    pub xy_x_d1: f32,
    pub xy_x_t2: u8,
    pub xy_x_d2: f32,
    pub xy_y_on: bool,
    pub xy_y_t1: u8,
    pub xy_y_d1: f32,
    pub xy_y_t2: u8,
    pub xy_y_d2: f32,
    pub xy_x: f32,
    pub xy_y: f32,
    // Master.
    pub limiter: u8,
    pub input: f32,
    /// Ordine delle unità (0 banda, 1 filtro, 2 distorsioni, 3 bassi,
    /// 4 compressore, 5 modulazione).
    pub order: [u8; PHAT_FX_UNITS],
}

impl Default for PhatFxParams {
    fn default() -> Self {
        PhatFxParams {
            dist1: 3.0,
            dist2: 0.0,
            dist3: 0.0,
            filter: 10.0,
            resonance: 0.0,
            filter_type: 0,
            bass: 0.0,
            comp: 0.0,
            comp_type: 0,
            mod_depth: 0.0,
            mod_rate: 1.0,
            mix: 100.0,
            output: 0.0,
            dist1_type: 0,
            dist2_type: 1,
            dist3_type: 3,
            filter_on: true,
            filter_drive: 0.0,
            filter_mix: 100.0,
            band_on: false,
            band_type: 0,
            band_low: 3.0,
            band_high: 7.0,
            band_low_res: 0.0,
            band_high_res: 0.0,
            band_reject: 0.0,
            mod_on: true,
            mod_type: 0,
            bass_on: true,
            bass_tune: 2.5,
            bass_type: 0,
            comp_on: true,
            comp_release: 3.0,
            env_on: false,
            env_target: 0,
            env_attack: 1.0,
            env_release: 3.0,
            env_depth: 0.0,
            lfo1_on: false,
            lfo1_wave: 0,
            lfo1_target: 0,
            lfo1_rate: 1.0,
            lfo1_sync: false,
            lfo1_div: 4,
            lfo1_depth: 0.0,
            lfo2_on: false,
            lfo2_wave: 0,
            lfo2_target: 0,
            lfo2_rate: 0.5,
            lfo2_sync: false,
            lfo2_div: 5,
            lfo2_depth: 0.0,
            xy_x_on: false,
            xy_x_t1: 0,
            xy_x_d1: 0.0,
            xy_x_t2: 0,
            xy_x_d2: 0.0,
            xy_y_on: false,
            xy_y_t1: 0,
            xy_y_d1: 0.0,
            xy_y_t2: 0,
            xy_y_d2: 0.0,
            xy_x: 50.0,
            xy_y: 50.0,
            limiter: 1,
            input: 0.0,
            order: [2, 1, 3, 4, 5, 0],
        }
    }
}

/// Rapporto di compressione per tipo di circuito emulato.
fn comp_ratio(t: u8) -> f32 {
    match t {
        0 => 2.0,
        1 => 8.0,  // Clip
        2 => 4.0,  // Platinum
        3 => 3.0,  // Studio VCA
        4 => 6.0,  // FET
        5 => 4.0,  // Classic VCA
        6 => 3.0,  // Vintage VCA
        _ => 2.5,  // Opto
    }
}

/// Stato di un bitcrusher/downsampler/exciter.
#[derive(Clone, Copy, Default)]
struct CrushState {
    n: u32,
    hold: f32,
}

/// Sovracampionatore 2× a 16 tap (polifase, finestra di Blackman).
///
/// Serve al blocco distorsioni di Phat FX: i modelli circuitali sono non
/// lineari e senza sovracampionamento genererebbero aliasing sulle armoniche
/// alte.
#[derive(Clone)]
struct Os2x {
    h: [f32; 16],
    up: [[f32; 16]; 2],
    down: [[f32; 16]; 2],
}

impl Default for Os2x {
    fn default() -> Self {
        let mut os = Os2x {
            h: [0.0; 16],
            up: [[0.0; 16]; 2],
            down: [[0.0; 16]; 2],
        };
        let m = 16.0;
        let mut sum = 0.0;
        for k in 0..16 {
            let n = k as f32 - (m - 1.0) * 0.5;
            let sinc = if n.abs() < 1e-6 {
                0.5
            } else {
                (std::f32::consts::PI * 0.5 * n).sin() / (std::f32::consts::PI * n)
            };
            let w = 0.42 - 0.5 * (TAU * k as f32 / (m - 1.0)).cos()
                + 0.08 * (2.0 * TAU * k as f32 / (m - 1.0)).cos();
            os.h[k] = sinc * w;
            sum += os.h[k];
        }
        if sum.abs() > 1e-9 {
            for v in os.h.iter_mut() {
                *v /= sum;
            }
        }
        os
    }
}

impl Os2x {
    fn reset(&mut self) {
        for ch in 0..2 {
            self.up[ch] = [0.0; 16];
            self.down[ch] = [0.0; 16];
        }
    }

    #[inline]
    fn push(hist: &mut [f32; 16], h: &[f32; 16], v: f32) -> f32 {
        hist.copy_within(1.., 0);
        hist[15] = v;
        let mut y = 0.0;
        for k in 0..16 {
            y += h[k] * hist[15 - k];
        }
        y
    }

    /// Due campioni a 2·SR (zero-stuffing con guadagno 2×).
    #[inline]
    fn up(&mut self, ch: usize, x: f32) -> [f32; 2] {
        let a = 2.0 * Self::push(&mut self.up[ch], &self.h, x);
        let b = 2.0 * Self::push(&mut self.up[ch], &self.h, 0.0);
        [a, b]
    }

    /// Riporta a SR i due campioni elaborati a 2·SR.
    #[inline]
    fn down(&mut self, ch: usize, a: f32, b: f32) -> f32 {
        let _ = Self::push(&mut self.down[ch], &self.h, a);
        Self::push(&mut self.down[ch], &self.h, b)
    }
}

/// Curva di trasferimento di uno stadio a triodo (modello Koren) risolta
/// sulla retta di carico e tabulata una volta sola.
#[derive(Clone, Default)]
struct TriodeCurve {
    /// Tensione anodica per griglia da -8 V a +2 V.
    vp: Vec<f32>,
    /// Tensione anodica al punto di riposo (griglia a -1,2 V).
    bias_vp: f32,
    /// Pendenza locale normalizzata (V anodici per unità d'ingresso).
    gain: f32,
}

impl TriodeCurve {
    const VG_MIN: f32 = -8.0;
    const VG_MAX: f32 = 2.0;
    const N: usize = 1025;
    const BIAS: f32 = -1.2;

    fn build() -> Self {
        let mut vp = Vec::with_capacity(Self::N);
        for i in 0..Self::N {
            let vg = Self::VG_MIN
                + (Self::VG_MAX - Self::VG_MIN) * i as f32 / (Self::N - 1) as f32;
            vp.push(Self::plate(vg));
        }
        let at = |vg: f32| -> f32 {
            let t = ((vg - Self::VG_MIN) / (Self::VG_MAX - Self::VG_MIN))
                .clamp(0.0, 1.0)
                * (Self::N - 1) as f32;
            let i0 = t as usize;
            let i1 = (i0 + 1).min(Self::N - 1);
            let fr = t - t.floor();
            vp[i0] * (1.0 - fr) + vp[i1] * fr
        };
        let bias_vp = at(Self::BIAS);
        // Pendenza locale al punto di riposo (derivata centrale).
        let d = 0.01;
        let slope = (at(Self::BIAS + d) - at(Self::BIAS - d)) / (2.0 * d);
        TriodeCurve {
            vp,
            bias_vp,
            gain: (slope * 1.6).max(0.05),
        }
    }

    /// Tensione anodica dello stadio con retta di carico (bisezione).
    fn plate(vg: f32) -> f32 {
        const MU: f32 = 100.0;
        const KP: f32 = 600.0;
        const KG1: f32 = 1060.0;
        const SUPPLY: f32 = 300.0;
        const RP: f32 = 100_000.0;
        let ip = |vp: f32| -> f32 {
            let z = (KP * (1.0 / MU + vg / vp.max(1.0))).clamp(-30.0, 30.0);
            let e1 = (vp / KP) * (1.0 + z.exp()).ln();
            if e1 > 0.0 {
                e1.powf(1.5) / KG1
            } else {
                0.0
            }
        };
        let (mut lo, mut hi) = (0.0f32, SUPPLY);
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            if mid + RP * ip(mid) < SUPPLY {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    }

    #[inline]
    fn sample(&self, vg: f32) -> f32 {
        let t = ((vg - Self::VG_MIN) / (Self::VG_MAX - Self::VG_MIN)).clamp(0.0, 1.0)
            * (Self::N - 1) as f32;
        let i0 = t as usize;
        let i1 = (i0 + 1).min(Self::N - 1);
        let fr = t - t.floor();
        self.vp[i0] * (1.0 - fr) + self.vp[i1] * fr
    }
}

/// Diodi in antiparallelo (equazione di Shockley) risolti con Newton-Raphson.
#[inline]
fn diode_pair(x: f32, drive: f32) -> f32 {
    const VT: f32 = 0.025_852;
    const IS: f32 = 1e-12;
    const R: f32 = 1000.0;
    let vin = x * drive * 0.9;
    let mut v = vin.clamp(-0.75, 0.75);
    for _ in 0..8 {
        let e = (v / VT).clamp(-40.0, 40.0);
        let sh = 0.5 * (e.exp() - (-e).exp());
        let ch = 0.5 * (e.exp() + (-e).exp());
        let f = (vin - v) / R - 2.0 * IS * sh;
        let df = -1.0 / R - 2.0 * IS * ch / VT;
        v -= f / df;
        if !v.is_finite() {
            v = 0.0;
            break;
        }
        v = v.clamp(-2.0, 2.0);
    }
    v / (0.9 * drive.sqrt())
}

/// Stadio a triodo: curva Koren applicata alla griglia.
#[inline]
fn triode_stage(x: f32, drive: f32, tri: &TriodeCurve) -> f32 {
    let vg = TriodeCurve::BIAS + x * drive * 1.6;
    (tri.sample(vg) - tri.bias_vp) / (tri.gain * drive.sqrt())
}

/// Stadio a transistore (Ebers-Moll semplificato) con resistenza di base.
#[inline]
fn transistor_stage(x: f32, drive: f32, vc0: f32) -> f32 {
    const VT: f32 = 0.025_852;
    const IS: f32 = 1e-14;
    const RB: f32 = 1000.0;
    const RC: f32 = 4700.0;
    const VCC: f32 = 5.0;
    let vin = 0.62 + x * drive * 0.5;
    let mut vbe = 0.6f32;
    for _ in 0..8 {
        let e = (vbe / VT).clamp(-40.0, 40.0);
        let ic = IS * e.exp();
        let f = (vin - vbe) / RB - ic;
        let df = -1.0 / RB - ic / VT;
        vbe -= f / df;
        if !vbe.is_finite() {
            vbe = 0.6;
            break;
        }
        vbe = vbe.clamp(0.0, 2.0);
    }
    let ic = IS * (vbe / VT).clamp(-40.0, 40.0).exp();
    let vc = (VCC - ic * RC).max(0.0);
    (vc0 - vc) / (1.49 * drive.sqrt())
}

/// Tensione di collettore a riposo dello stadio a transistore.
fn transistor_vc0() -> f32 {
    const VT: f32 = 0.025_852;
    const IS: f32 = 1e-14;
    const RB: f32 = 1000.0;
    const RC: f32 = 4700.0;
    const VCC: f32 = 5.0;
    let vin = 0.62f32;
    let mut vbe = 0.6f32;
    for _ in 0..8 {
        let e = (vbe / VT).clamp(-40.0, 40.0);
        let ic = IS * e.exp();
        let f = (vin - vbe) / RB - ic;
        let df = -1.0 / RB - ic / VT;
        vbe -= f / df;
        if !vbe.is_finite() {
            vbe = 0.6;
            break;
        }
        vbe = vbe.clamp(0.0, 2.0);
    }
    let ic = IS * (vbe / VT).clamp(-40.0, 40.0).exp();
    (VCC - ic * RC).max(0.0)
}

#[derive(Clone)]
pub struct PhatFx {
    sr: f32,
    p: PhatFxParams,
    cfg: PhatFxParams,
    fl: [Bq; 2],
    band_lo: [Bq; 2],
    band_hi: [Bq; 2],
    bass: [Bq; 2],
    dc_l: f32,
    dc_r: f32,
    y_l: f32,
    y_r: f32,
    env: f32,
    lfo1_ph: f32,
    lfo2_ph: f32,
    mdl: Vec<f32>,
    modr: Vec<f32>,
    w: usize,
    phase: f32,
    fb_l: f32,
    fb_r: f32,
    crush_l: [CrushState; 3],
    crush_r: [CrushState; 3],
    /// Sovracampionamento 2× del blocco distorsioni.
    os: Os2x,
    /// Curva del triodo e punto di riposo del transistore.
    tri: TriodeCurve,
    tc0: f32,
}

impl PhatFx {
    pub fn new(sr: f32) -> Self {
        let mut e = PhatFx {
            sr: 0.0,
            p: PhatFxParams::default(),
            cfg: PhatFxParams {
                filter: -1.0,
                ..PhatFxParams::default()
            },
            fl: [Bq::default(); 2],
            band_lo: [Bq::default(); 2],
            band_hi: [Bq::default(); 2],
            bass: [Bq::default(); 2],
            dc_l: 0.0,
            dc_r: 0.0,
            y_l: 0.0,
            y_r: 0.0,
            env: 0.0,
            lfo1_ph: 0.0,
            lfo2_ph: 0.0,
            mdl: Vec::new(),
            modr: Vec::new(),
            w: 0,
            phase: 0.0,
            fb_l: 0.0,
            fb_r: 0.0,
            crush_l: [CrushState::default(); 3],
            crush_r: [CrushState::default(); 3],
            os: Os2x::default(),
            tri: TriodeCurve::build(),
            tc0: transistor_vc0(),
        };
        e.set_sample_rate(sr);
        e
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(1.0);
        if (sr - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr;
        let cap = (sr * 0.05) as usize + 8;
        self.mdl = vec![0.0; cap];
        self.modr = vec![0.0; cap];
        self.w = 0;
        self.reset();
        self.cfg = PhatFxParams {
            filter: -1.0,
            ..self.p
        };
        let p = self.p;
        self.configure(&p);
    }

    fn configure(&mut self, p: &PhatFxParams) {
        if *p == self.cfg {
            return;
        }
        let sr = self.sr;
        let hz = map_hz(p.filter, 20.0, 20000.0);
        let q = 0.707 + p.resonance * 0.7;
        for i in 0..2 {
            let f = &mut self.fl[i];
            match p.filter_type {
                0 => f.lowpass(hz, q, sr),
                1 => f.highpass(hz, q, sr),
                2 => f.bandpass(hz, q, sr),
                3 => f.peak(hz, q, -24.0, sr),
                4 => f.peak(hz, q, 12.0, sr),
                _ => f.lowpass(hz, q, sr),
            }
        }
        // Bandpass: due filtri (passa-alto + passa-basso) oppure un passa-banda
        // singolo, secondo il tipo.
        let lo = map_hz(p.band_low, 20.0, 20000.0);
        let hi = map_hz(p.band_high, 20.0, 20000.0).max(lo * 1.05);
        let center = (lo * hi).sqrt();
        let ql = 0.707 + p.band_low_res * 0.7;
        let qh = 0.707 + p.band_high_res * 0.7;
        for i in 0..2 {
            match p.band_type {
                1 => {
                    self.band_lo[i].bandpass(center, 0.707 + p.band_low_res * 1.5, sr);
                    self.band_hi[i].identity();
                }
                2 => {
                    self.band_lo[i].bandpass(center, 1.5 + p.band_low_res * 2.0, sr);
                    self.band_hi[i].identity();
                }
                3 => {
                    self.band_lo[i].highpass(lo, ql * 0.5, sr);
                    self.band_hi[i].lowpass(hi, qh * 0.5, sr);
                }
                _ => {
                    self.band_lo[i].highpass(lo, ql, sr);
                    self.band_hi[i].lowpass(hi, qh, sr);
                }
            }
        }
        let bhz = map_hz(p.bass_tune, 40.0, 400.0);
        for i in 0..2 {
            match p.bass_type {
                1 => self.bass[i].peak(bhz, 1.0, p.bass * 1.5, sr),
                2 => self.bass[i].low_shelf(bhz, p.bass * 2.0, sr),
                _ => self.bass[i].low_shelf(bhz, p.bass * 1.2, sr),
            }
        }
        self.cfg = *p;
    }

    pub fn set_params(&mut self, p: PhatFxParams) {
        self.p = p;
        self.configure(&p);
    }

    pub fn reset(&mut self) {
        for i in 0..2 {
            self.fl[i].reset();
            self.band_lo[i].reset();
            self.band_hi[i].reset();
            self.bass[i].reset();
        }
        self.dc_l = 0.0;
        self.dc_r = 0.0;
        self.y_l = 0.0;
        self.y_r = 0.0;
        self.env = 0.0;
        self.lfo1_ph = 0.0;
        self.lfo2_ph = 0.0;
        for v in self.mdl.iter_mut() {
            *v = 0.0;
        }
        for v in self.modr.iter_mut() {
            *v = 0.0;
        }
        self.w = 0;
        self.phase = 0.0;
        self.fb_l = 0.0;
        self.fb_r = 0.0;
        self.crush_l = [CrushState::default(); 3];
        self.crush_r = [CrushState::default(); 3];
        self.os.reset();
    }

    /// Applica una modulazione (in frazione del fondo scala) a un bersaglio.
    fn add_target(p: &mut PhatFxParams, t: u8, amt: f32) {
        match t {
            1 => p.dist1 = (p.dist1 + amt * 10.0).clamp(0.0, 10.0),
            2 => p.dist2 = (p.dist2 + amt * 10.0).clamp(0.0, 10.0),
            3 => p.dist3 = (p.dist3 + amt * 10.0).clamp(0.0, 10.0),
            4 => p.filter = (p.filter + amt * 10.0).clamp(0.0, 10.0),
            5 => p.resonance = (p.resonance + amt * 10.0).clamp(0.0, 10.0),
            6 => p.filter_drive = (p.filter_drive + amt * 10.0).clamp(0.0, 10.0),
            7 => p.bass = (p.bass + amt * 10.0).clamp(0.0, 10.0),
            8 => p.comp = (p.comp + amt * 10.0).clamp(0.0, 10.0),
            9 => p.mod_depth = (p.mod_depth + amt * 10.0).clamp(0.0, 10.0),
            10 => p.mod_rate = (p.mod_rate * (1.0 + amt)).clamp(0.05, 20.0),
            11 => p.mix = (p.mix + amt * 100.0).clamp(0.0, 100.0),
            12 => p.output = (p.output + amt * 24.0).clamp(-24.0, 24.0),
            13 => p.band_low = (p.band_low + amt * 10.0).clamp(0.0, 10.0),
            14 => p.band_high = (p.band_high + amt * 10.0).clamp(0.0, 10.0),
            15 => p.band_reject = (p.band_reject + amt * 100.0).clamp(0.0, 100.0),
            _ => {}
        }
    }

    /// Forma d'onda dell'LFO, fase 0–1.
    #[inline]
    fn lfo_wave(w: u8, ph: f32) -> f32 {
        let ph = ph - ph.floor();
        match w {
            0 => (TAU * ph).sin(),
            1 => 1.0 - 4.0 * (ph - 0.5).abs(),
            2 => 2.0 * ph - 1.0,
            3 => 1.0 - 2.0 * ph,
            _ => {
                if ph < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
        }
    }

    /// Un campione di distorsione, con stato per bitcrusher/downsampler/exciter.
    ///
    /// I tipi analogici usano modelli circuitali: diodi in antiparallelo
    /// (Shockley + Newton), triodo (Koren sulla retta di carico), transistore
    /// (Ebers-Moll). Il blocco viene elaborato a 2·SR, quindi i tipi digitali
    /// compensano il raddoppio della frequenza di lavoro.
    #[inline]
    fn dist_sample(
        x: f32,
        amount: f32,
        ty: u8,
        st: &mut CrushState,
        tri: &TriodeCurve,
        tc0: f32,
        os: bool,
    ) -> f32 {
        if amount <= 0.001 {
            return x;
        }
        let t = (amount.clamp(0.0, 10.0) / 10.0).clamp(0.0, 1.0);
        let drive = 1.0 + t * 12.0;
        let wet = match ty {
            // Soft Saturation: valvola morbida asimmetrica.
            0 => {
                let s = if x >= 0.0 {
                    (x * drive).tanh()
                } else {
                    (x * drive * 0.6).tanh() * 0.8
                };
                s / drive.sqrt()
            }
            // Diodo: coppia in antiparallelo.
            1 => diode_pair(x, drive),
            // Dirt: stadio a triodo spinto.
            2 => triode_stage(x, drive * 1.6, tri),
            // Grit: stadio a transistore.
            3 => transistor_stage(x, drive, tc0),
            // Tube: triodo classico.
            4 => triode_stage(x, drive, tri),
            // Scream: triodo con enfasi degli alti.
            5 => {
                let a = if os { 0.0253 } else { 0.05 };
                let lp = st.hold + (x - st.hold) * a;
                st.hold = lp;
                let hp = x - lp;
                triode_stage(x + hp * 1.5, drive, tri)
            }
            // Squared: clip duro.
            6 => (x * drive).clamp(-1.0, 1.0) * 0.9,
            // Bitcrusher: quantizzazione da 16 a 3 bit.
            7 => {
                let bits = 16.0 - t * 13.0;
                let step = 2f32.powf(-bits);
                (x / step).round() * step
            }
            // Downsampler: sample & hold (frequenza dipendente).
            8 => {
                let f = 1 + (t * t * 63.0 * if os { 2.0 } else { 1.0 }) as u32;
                st.n += 1;
                if st.n >= f {
                    st.n = 0;
                    st.hold = x;
                }
                st.hold
            }
            // Exciter: enfasi degli alti e saturazione.
            9 => {
                let a = if os { 0.0253 } else { 0.05 };
                let hp = x - st.hold;
                st.hold += (x - st.hold) * a;
                x + (hp * hp * hp).tanh() * t * 2.0
            }
            // Vari Drive: boost pulito a valvola.
            _ => triode_stage(x, 1.0 + t * 3.0, tri),
        };
        x + (wet - x) * t
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let base = self.p;
        let sr = self.sr;
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        // Inviluppo del compressore e dell'envelope follower.
        let atk = 1.0f32 - (-1.0f32 / (0.005f32 * sr)).exp();
        let rel_s = 0.01 + (base.comp_release.clamp(0.0, 10.0) / 10.0) * 0.99;
        let rel = 1.0f32 - (-1.0f32 / (rel_s * sr)).exp();
        // Envelope follower: segue il livello d'ingresso del blocco.
        let mut lvl = 0.0f32;
        for i in 0..n {
            lvl = lvl.max(l[i].abs()).max(r[i].abs());
        }
        let e_atk = 0.001 + 10f32.powf(base.env_attack.clamp(0.0, 10.0) / 10.0 * 3.0) * 0.001;
        let e_rel = 0.001 + 10f32.powf(base.env_release.clamp(0.0, 10.0) / 10.0 * 3.0) * 0.001;
        let ea = 1.0f32 - (-1.0f32 / (e_atk * sr)).exp();
        let er = 1.0f32 - (-1.0f32 / (e_rel * sr)).exp();
        let target = lvl.min(2.0);
        let coef = if target > self.env { ea } else { er };
        self.env += (target - self.env) * coef;

        // Modulatori: si aggiornano una volta per blocco (control rate).
        let bpm = crate::audiofx::bpm();
        let mut mp = base;
        if base.env_on && base.env_target != 0 {
            Self::add_target(&mut mp, base.env_target, self.env * (base.env_depth / 10.0));
        }
        let lfo_rate = |on: bool, sync: bool, rate: f32, div: u8| -> f32 {
            if !on {
                return 0.0;
            }
            if sync {
                let beats = PHAT_FX_SYNC_DIV[(div as usize).min(PHAT_FX_SYNC_DIV.len() - 1)];
                (bpm / 60.0) / beats.max(0.0625)
            } else {
                rate.clamp(0.05, 20.0)
            }
        };
        let r1 = lfo_rate(base.lfo1_on, base.lfo1_sync, base.lfo1_rate, base.lfo1_div);
        if base.lfo1_on && base.lfo1_target != 0 {
            let v = Self::lfo_wave(base.lfo1_wave, self.lfo1_ph);
            Self::add_target(&mut mp, base.lfo1_target, v * (base.lfo1_depth / 10.0));
        }
        let r2 = lfo_rate(base.lfo2_on, base.lfo2_sync, base.lfo2_rate, base.lfo2_div);
        if base.lfo2_on && base.lfo2_target != 0 {
            let v = Self::lfo_wave(base.lfo2_wave, self.lfo2_ph);
            Self::add_target(&mut mp, base.lfo2_target, v * (base.lfo2_depth / 10.0));
        }
        let xy_x = (base.xy_x.clamp(0.0, 100.0) / 100.0 - 0.5) * 2.0;
        let xy_y = (base.xy_y.clamp(0.0, 100.0) / 100.0 - 0.5) * 2.0;
        if base.xy_x_on {
            if base.xy_x_t1 != 0 {
                Self::add_target(&mut mp, base.xy_x_t1, xy_x * base.xy_x_d1 / 100.0);
            }
            if base.xy_x_t2 != 0 {
                Self::add_target(&mut mp, base.xy_x_t2, xy_x * base.xy_x_d2 / 100.0);
            }
        }
        if base.xy_y_on {
            if base.xy_y_t1 != 0 {
                Self::add_target(&mut mp, base.xy_y_t1, xy_y * base.xy_y_d1 / 100.0);
            }
            if base.xy_y_t2 != 0 {
                Self::add_target(&mut mp, base.xy_y_t2, xy_y * base.xy_y_d2 / 100.0);
            }
        }
        self.lfo1_ph = (self.lfo1_ph + r1 * n as f32 / sr).fract();
        self.lfo2_ph = (self.lfo2_ph + r2 * n as f32 / sr).fract();
        self.configure(&mp);

        let thresh_db = -mp.comp * 3.0;
        let ratio = comp_ratio(mp.comp_type);
        let comp_on = mp.comp_on && mp.comp > 0.001;
        let mod_len = self.mdl.len();
        let mod_on = mp.mod_on && mp.mod_depth > 0.001;
        let mix = pct(mp.mix);
        let out = db(mp.output);
        let in_gain = db(mp.input);
        let band_on = mp.band_on;
        let band_reject = pct(mp.band_reject);
        let filter_on = mp.filter_on;
        let fdrive = 1.0 + mp.filter_drive * 0.5;
        let fmix = pct(mp.filter_mix);
        let bass_on = mp.bass_on;
        let order = unique_order(mp.order);
        let mod_base = match mp.mod_type {
            1 => 0.025,
            2 => 0.018,
            3 => 0.002,
            _ => 0.012,
        };
        let mod_depth_s = match mp.mod_type {
            1 => 0.001,
            2 => 0.007,
            3 => 0.0018,
            _ => 0.004,
        };
        let limiter = mp.limiter;

        for i in 0..n {
            let dl = l[i] * in_gain;
            let dr = r[i] * in_gain;
            let mut xl = dl;
            let mut xr = dr;
            for &st in order.iter() {
                match st {
                    // Banda.
                    0 if band_on => {
                        let bl = self.band_hi[0].process(self.band_lo[0].process(xl));
                        let br = self.band_hi[1].process(self.band_lo[1].process(xr));
                        xl = bl + (xl - bl) * band_reject;
                        xr = br + (xr - br) * band_reject;
                    }
                    // Filtro.
                    1 if filter_on => {
                        let pre_l = (xl * fdrive).tanh() / fdrive.sqrt();
                        let pre_r = (xr * fdrive).tanh() / fdrive.sqrt();
                        let fl = self.fl[0].process(pre_l);
                        let fr = self.fl[1].process(pre_r);
                        xl += (fl - xl) * fmix;
                        xr += (fr - xr) * fmix;
                    }
                    // Tre distorsioni in serie, a 2·SR (modelli circuitali).
                    2 => {
                        let ul = self.os.up(0, xl);
                        let ur = self.os.up(1, xr);
                        let mut ol = [0.0f32; 2];
                        let mut or_ = [0.0f32; 2];
                        for k in 0..2 {
                            let mut a = Self::dist_sample(
                                ul[k], mp.dist1, mp.dist1_type, &mut self.crush_l[0],
                                &self.tri, self.tc0, true,
                            );
                            let mut b = Self::dist_sample(
                                ur[k], mp.dist1, mp.dist1_type, &mut self.crush_r[0],
                                &self.tri, self.tc0, true,
                            );
                            a = Self::dist_sample(
                                a, mp.dist2, mp.dist2_type, &mut self.crush_l[1],
                                &self.tri, self.tc0, true,
                            );
                            b = Self::dist_sample(
                                b, mp.dist2, mp.dist2_type, &mut self.crush_r[1],
                                &self.tri, self.tc0, true,
                            );
                            ol[k] = Self::dist_sample(
                                a, mp.dist3, mp.dist3_type, &mut self.crush_l[2],
                                &self.tri, self.tc0, true,
                            );
                            or_[k] = Self::dist_sample(
                                b, mp.dist3, mp.dist3_type, &mut self.crush_r[2],
                                &self.tri, self.tc0, true,
                            );
                        }
                        xl = self.os.down(0, ol[0], ol[1]);
                        xr = self.os.down(1, or_[0], or_[1]);
                    }
                    // Esaltatore di bassi.
                    3 if bass_on => {
                        xl = self.bass[0].process(xl);
                        xr = self.bass[1].process(xr);
                    }
                    // Compressore.
                    4 if comp_on => {
                        let level = xl.abs().max(xr.abs());
                        self.env += (level - self.env) * if level > self.env { atk } else { rel };
                        let lv = 20.0 * self.env.max(1e-6).log10();
                        let gr = if lv > thresh_db {
                            (lv - thresh_db) * (1.0 - 1.0 / ratio)
                        } else {
                            0.0
                        };
                        let g = db(-gr);
                        xl *= g;
                        xr *= g;
                    }
                    // Modulazione (chorus/doubler/ensemble/flanger).
                    5 if mod_on && mod_len > 64 => {
                        let md = (mp.mod_depth.clamp(0.0, 10.0) / 10.0).clamp(0.0, 1.0);
                        let lfo = (TAU * self.phase).sin();
                        let dly = (mod_base + mod_depth_s * (lfo * 0.5 + 0.5)) * sr;
                        let read = |buf: &[f32], w: usize, d: f32| -> f32 {
                            let mut rp = w as f32 - d;
                            while rp < 0.0 {
                                rp += mod_len as f32;
                            }
                            let i0 = rp as usize % mod_len;
                            let i1 = (i0 + 1) % mod_len;
                            let fr = rp - rp.floor();
                            buf[i0] * (1.0 - fr) + buf[i1] * fr
                        };
                        let mut wl = read(&self.mdl, self.w, dly);
                        let mut wr = read(&self.modr, self.w, dly);
                        if mp.mod_type == 2 {
                            let d2 = dly * 1.5;
                            wl += read(&self.mdl, self.w, d2) * 0.5;
                            wr += read(&self.modr, self.w, d2) * 0.5;
                        }
                        if mp.mod_type == 3 {
                            wl += self.fb_l * 0.4;
                            wr += self.fb_r * 0.4;
                        }
                        self.mdl[self.w] = xl + if mp.mod_type == 3 { wl * 0.5 } else { 0.0 };
                        self.modr[self.w] = xr + if mp.mod_type == 3 { wr * 0.5 } else { 0.0 };
                        self.fb_l = wl;
                        self.fb_r = wr;
                        self.w = (self.w + 1) % mod_len;
                        self.phase = (self.phase + mp.mod_rate / sr).fract();
                        xl = xl * (1.0 - 0.5 * md) + wl * 0.5 * md;
                        xr = xr * (1.0 - 0.5 * md) + wr * 0.5 * md;
                    }
                    _ => {}
                }
            }
            // DC blocker.
            self.y_l = xl - self.dc_l + 0.995 * self.y_l;
            self.dc_l = xl;
            self.y_r = xr - self.dc_r + 0.995 * self.y_r;
            self.dc_r = xr;
            xl = self.y_l;
            xr = self.y_r;
            // Mix e master.
            let mut ol = (dl + (xl - dl) * mix) * out;
            let mut or = (dr + (xr - dr) * mix) * out;
            match limiter {
                1 => {
                    ol = ol.tanh();
                    or = or.tanh();
                }
                2 => {
                    ol = ol.clamp(-0.98, 0.98);
                    or = or.clamp(-0.98, 0.98);
                }
                _ => {}
            }
            l[i] = ol;
            r[i] = or;
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Remix FX — due pad XY e pulsanti tempo/effetto.
// ═══════════════════════════════════════════════════════════════════════════

pub const REMIX_PAD_TYPES: usize = 6;

/// Divisioni musicali del Remix FX, in beat per ciclo.
pub const REMIX_DIV: [f32; 11] = [
    4.0, 2.0, 1.0, 0.5, 0.25, 0.125, 0.0625, 0.03125, 0.6667, 0.3333, 0.1667,
];

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct RemixFxParams {
    pub pad_l_type: u8,
    pub pad_l_x: f32,
    pub pad_l_y: f32,
    pub pad_r_type: u8,
    pub pad_r_x: f32,
    pub pad_r_y: f32,
    pub gater: f32,
    pub downsampler: f32,
    pub reverse: bool,
    pub scratch: f32,
    pub tape_stop: f32,
    pub mix: f32,
    /// Divisione del Gater (indice in `REMIX_DIV`).
    pub gater_div: u8,
    /// Rumore iniettato dal Gater (0–100 %).
    pub gater_noise: f32,
    /// 0 = Classic, 1 = Extreme (risonanza aggiunta).
    pub downsampler_type: u8,
    /// Divisione del Reverse.
    pub reverse_div: u8,
    /// Divisione dello Scratch.
    pub scratch_div: u8,
    /// Divisione del Tape Stop.
    pub tape_div: u8,
    /// FX Lock: congela i valori X/Y correnti dei due pad.
    pub fx_lock: bool,
    /// Reset: ferma immediatamente gli effetti dei pad XY.
    pub reset: bool,
}

impl Default for RemixFxParams {
    fn default() -> Self {
        RemixFxParams {
            pad_l_type: 0,
            pad_l_x: 100.0,
            pad_l_y: 0.0,
            pad_r_type: 0,
            pad_r_x: 100.0,
            pad_r_y: 0.0,
            gater: 0.0,
            downsampler: 0.0,
            reverse: false,
            scratch: 0.0,
            tape_stop: 0.0,
            mix: 100.0,
            gater_div: 3,
            gater_noise: 0.0,
            downsampler_type: 0,
            reverse_div: 3,
            scratch_div: 3,
            tape_div: 3,
            fx_lock: false,
            reset: false,
        }
    }
}

#[derive(Clone)]
pub struct RemixFx {
    sr: f32,
    p: RemixFxParams,
    fl: [Bq; 2],
    fr: [Bq; 2],
    ds_bq: [Bq; 2],
    phl: f32,
    phr: f32,
    dl: Vec<f32>,
    dr: Vec<f32>,
    rev_l: Vec<f32>,
    rev_r: Vec<f32>,
    rev_w: usize,
    rev_idx: usize,
    w: usize,
    core: RvCore,
    scr_l: Shifter,
    scr_r: Shifter,
    gate_phase: f32,
    gate_smooth: f32,
    ds_hold_l: f32,
    ds_hold_r: f32,
    ds_cnt: usize,
    noise_seed: u32,
    /// Valori X/Y congelati da FX Lock.
    lock_vals: [f32; 4],
    lock_on: bool,
}

impl RemixFx {
    pub fn new(sr: f32) -> Self {
        let mut e = RemixFx {
            sr: 0.0,
            p: RemixFxParams::default(),
            fl: [Bq::default(); 2],
            fr: [Bq::default(); 2],
            ds_bq: [Bq::default(); 2],
            phl: 0.0,
            phr: 0.0,
            dl: Vec::new(),
            dr: Vec::new(),
            rev_l: Vec::new(),
            rev_r: Vec::new(),
            rev_w: 0,
            rev_idx: 0,
            w: 0,
            core: RvCore::new(sr),
            scr_l: Shifter::default(),
            scr_r: Shifter::default(),
            gate_phase: 0.0,
            gate_smooth: 1.0,
            ds_hold_l: 0.0,
            ds_hold_r: 0.0,
            ds_cnt: 0,
            noise_seed: 0x9E37_79B9,
            lock_vals: [100.0, 0.0, 100.0, 0.0],
            lock_on: false,
        };
        e.set_sample_rate(sr);
        e
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(1.0);
        if (sr - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr;
        let cap = (sr * 1.2) as usize + 8;
        self.dl = vec![0.0; cap];
        self.dr = vec![0.0; cap];
        let rcap = (sr * 4.0) as usize + 8;
        self.rev_l = vec![0.0; rcap];
        self.rev_r = vec![0.0; rcap];
        self.rev_w = 0;
        self.rev_idx = 0;
        self.w = 0;
        self.core = RvCore::new(sr);
        let sl = (sr * 0.06) as usize | 1;
        self.scr_l.set_len(sl);
        self.scr_r.set_len(sl);
        self.reset();
    }

    pub fn set_params(&mut self, p: RemixFxParams) {
        self.p = p;
        self.configure();
    }

    fn configure(&mut self) {
        let sr = self.sr;
        // Pad sinistro.
        {
            let hz = map_hz((self.p.pad_l_x / 10.0).clamp(0.0, 10.0), 20.0, 20000.0);
            let q = 0.707 + self.p.pad_l_y * 0.1;
            for i in 0..2 {
                self.fl[i].lowpass(hz, q, sr);
            }
        }
        {
            let hz = map_hz((self.p.pad_r_x / 10.0).clamp(0.0, 10.0), 20.0, 20000.0);
            let q = 0.707 + self.p.pad_r_y * 0.1;
            for i in 0..2 {
                self.fr[i].lowpass(hz, q, sr);
            }
        }
        for i in 0..2 {
            if self.p.downsampler_type == 1 {
                self.ds_bq[i].peak(1500.0, 6.0, 12.0, sr);
            } else {
                self.ds_bq[i].identity();
            }
        }
    }

    pub fn reset(&mut self) {
        self.fl = [Bq::default(); 2];
        self.fr = [Bq::default(); 2];
        self.ds_bq = [Bq::default(); 2];
        for v in self.dl.iter_mut() {
            *v = 0.0;
        }
        for v in self.dr.iter_mut() {
            *v = 0.0;
        }
        for v in self.rev_l.iter_mut() {
            *v = 0.0;
        }
        for v in self.rev_r.iter_mut() {
            *v = 0.0;
        }
        self.rev_w = 0;
        self.rev_idx = 0;
        self.w = 0;
        self.core = RvCore::new(self.sr);
        self.scr_l.reset();
        self.scr_r.reset();
        self.gate_phase = 0.0;
        self.gate_smooth = 1.0;
        self.ds_hold_l = 0.0;
        self.ds_hold_r = 0.0;
        self.ds_cnt = 0;
        self.configure();
    }

    /// Applica un pad XY a una coppia di campioni.
    #[inline]
    fn pad(ty: u8, x: f32, y: f32, ph: &mut f32, l: f32, r: f32, sr: f32) -> (f32, f32) {
        let xf = pct(x);
        let yf = pct(y);
        match ty {
            0 => {
                // Filtro: X = taglio, Y = risonanza (già nel biquad).
                (l, r)
            }
            1 => {
                // Wobble: X = velocità, Y = profondità (VCA modulato).
                *ph += TAU * (0.2 + xf * 12.0) / sr;
                if *ph >= TAU {
                    *ph -= TAU;
                }
                let g = 1.0 - yf * (ph.sin() * 0.5 + 0.5);
                (l * g, r * g)
            }
            2 => {
                // Orbit: X = velocità, Y = profondità (pan rotante).
                *ph += TAU * (0.1 + xf * 4.0) / sr;
                if *ph >= TAU {
                    *ph -= TAU;
                }
                let s = ph.sin() * yf;
                let gl = (1.0 - s).min(1.0);
                let gr = (1.0 + s).min(1.0);
                (l * gl, r * gr)
            }
            _ => (l, r),
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        // FX Lock / Reset: il lock congela i valori X/Y al momento in cui viene
        // attivato; Reset riporta i pad al valore neutro (filtro aperto, nessuna
        // risonanza) senza disattivare i lock attivi, come nel manuale.
        let p0 = self.p;
        if p0.reset {
            self.lock_vals = [100.0, 0.0, 100.0, 0.0];
        }
        if p0.fx_lock {
            if !self.lock_on {
                self.lock_vals = [p0.pad_l_x, p0.pad_l_y, p0.pad_r_x, p0.pad_r_y];
                self.lock_on = true;
            }
        } else {
            self.lock_on = false;
        }
        let (plx, ply, prx, pry) = if p0.reset {
            (100.0, 0.0, 100.0, 0.0)
        } else if self.lock_on {
            (self.lock_vals[0], self.lock_vals[1], self.lock_vals[2], self.lock_vals[3])
        } else {
            (p0.pad_l_x, p0.pad_l_y, p0.pad_r_x, p0.pad_r_y)
        };
        // I valori efficaci alimentano anche i filtri dei pad (configure).
        self.p.pad_l_x = plx;
        self.p.pad_l_y = ply;
        self.p.pad_r_x = prx;
        self.p.pad_r_y = pry;
        self.configure();
        let p = self.p;
        let sr = self.sr;
        let n = l.len().min(r.len());
        let cap = self.dl.len();
        let mix = pct(p.mix);
        let ds = if p.downsampler > 0.001 {
            (1.0 + pct(p.downsampler) * 31.0) as usize
        } else {
            1
        };
        let scratch_on = p.scratch > 0.001;
        let tape_on = p.tape_stop > 0.001;
        let mut tape = 0.0f32;
        let bpm = crate::audiofx::bpm().max(1.0);

        for i in 0..n {
            let dl0 = l[i];
            let dr0 = r[i];
            let mut xl = dl0;
            let mut xr = dr0;
            // Pad sinistro (filtro + modulazione).
            if p.pad_l_type == 0 {
                xl = self.fl[0].process(xl);
                xr = self.fl[1].process(xr);
            }
            let (a, b) = Self::pad(p.pad_l_type, p.pad_l_x, p.pad_l_y, &mut self.phl, xl, xr, sr);
            xl = a;
            xr = b;
            // Ritardo/repeat del pad destro.
            self.dl[self.w] = xl;
            self.dr[self.w] = xr;
            if p.pad_r_type == 3 {
                // Repeater: X = velocità (frazione di secondo), Y = feedback.
                let t = (0.01 + pct(p.pad_r_x) * 0.5) * sr;
                let mut rp = self.w as f32 - t;
                while rp < 0.0 {
                    rp += cap as f32;
                }
                let i0 = rp as usize % cap;
                let i1 = (i0 + 1) % cap;
                let fr = rp - rp.floor();
                let rl = self.dl[i0] * (1.0 - fr) + self.dl[i1] * fr;
                let rr = self.dr[i0] * (1.0 - fr) + self.dr[i1] * fr;
                let fb = pct(p.pad_r_y) * 0.9;
                xl = xl * 0.5 + rl * fb;
                xr = xr * 0.5 + rr * fb;
            } else if p.pad_r_type == 5 {
                // Delay: X = tempo, Y = feedback.
                let t = (0.02 + pct(p.pad_r_x) * 0.75) * sr;
                let mut rp = self.w as f32 - t;
                while rp < 0.0 {
                    rp += cap as f32;
                }
                let i0 = rp as usize % cap;
                let i1 = (i0 + 1) % cap;
                let fr = rp - rp.floor();
                let rl = self.dl[i0] * (1.0 - fr) + self.dl[i1] * fr;
                let rr = self.dr[i0] * (1.0 - fr) + self.dr[i1] * fr;
                let fb = pct(p.pad_r_y) * 0.85;
                self.dl[self.w] = xl + rl * fb;
                self.dr[self.w] = xr + rr * fb;
                xl = xl * (1.0 - pct(p.pad_r_x)) + rl * pct(p.pad_r_x);
                xr = xr * (1.0 - pct(p.pad_r_x)) + rr * pct(p.pad_r_x);
            } else if p.pad_r_type == 4 {
                // Reverb: X = dimensione, Y = mix.
                let st = RvSettings {
                    size: 0.4 + pct(p.pad_r_x) * 0.6,
                    decay: 1.5,
                    ..RvSettings::default()
                };
                let (wl, wr) = self.core.process_sample(xl, xr, &st);
                let m = pct(p.pad_r_y);
                xl = xl * (1.0 - m) + wl * m;
                xr = xr * (1.0 - m) + wr * m;
            } else if p.pad_r_type == 1 {
                // Wobble sul pad destro.
                let (a, b) = Self::pad(1, p.pad_r_x, p.pad_r_y, &mut self.phr, xl, xr, sr);
                xl = a;
                xr = b;
            } else if p.pad_r_type == 2 {
                let (a, b) = Self::pad(2, p.pad_r_x, p.pad_r_y, &mut self.phr, xl, xr, sr);
                xl = a;
                xr = b;
            } else if p.pad_r_type == 0 {
                xl = self.fr[0].process(xl);
                xr = self.fr[1].process(xr);
            }
            self.w = (self.w + 1) % cap;
            // Gater sincronizzato al tempo (divisione musicale) con rumore.
            if p.gater > 0.001 {
                let beats = REMIX_DIV[(p.gater_div as usize).min(REMIX_DIV.len() - 1)];
                let rate = (bpm / 60.0) / beats.max(0.01);
                self.gate_phase = (self.gate_phase + rate / sr).fract();
                let target = if self.gate_phase < 0.5 {
                    1.0 - pct(p.gater)
                } else {
                    1.0
                };
                // Lisciatura per evitare i click del gate.
                self.gate_smooth += (target - self.gate_smooth) * 0.01;
                xl *= self.gate_smooth;
                xr *= self.gate_smooth;
                if p.gater_noise > 0.001 {
                    self.noise_seed ^= self.noise_seed << 13;
                    self.noise_seed ^= self.noise_seed >> 17;
                    self.noise_seed ^= self.noise_seed << 5;
                    let rnd = (self.noise_seed as f32 / u32::MAX as f32) * 2.0 - 1.0;
                    let a = rnd * pct(p.gater_noise) * 0.02 * pct(p.gater);
                    xl += a;
                    xr += a;
                }
            } else {
                self.gate_smooth += (1.0 - self.gate_smooth) * 0.01;
            }
            // Downsampler (sample & hold), con risonanza in modalità Extreme.
            if ds > 1 {
                if self.ds_cnt == 0 {
                    self.ds_hold_l = xl;
                    self.ds_hold_r = xr;
                }
                self.ds_cnt = (self.ds_cnt + 1) % ds;
                xl = self.ds_hold_l;
                xr = self.ds_hold_r;
                if p.downsampler_type == 1 {
                    xl = xl * 0.6 + self.ds_bq[0].process(xl) * 0.6;
                    xr = xr * 0.6 + self.ds_bq[1].process(xr) * 0.6;
                }
            }
            // Scratch e Tape Stop (traspositore granulare), con divisione.
            if scratch_on {
                let div = REMIX_DIV[(p.scratch_div as usize).min(REMIX_DIV.len() - 1)];
                let speed = (1.0 + div * 2.0).min(3.0);
                let ratio = (0.5 + pct(p.scratch) * 1.5) * speed;
                xl = self.scr_l.process(xl, ratio);
                xr = self.scr_r.process(xr, ratio);
            }
            if tape_on {
                if tape <= 0.0 {
                    tape = 1.0;
                }
                let div = REMIX_DIV[(p.tape_div as usize).min(REMIX_DIV.len() - 1)];
                let secs = (div * 0.5).clamp(0.05, 4.0);
                let down = pct(p.tape_stop) * (1.0 / (sr * secs));
                tape = (tape - down).max(0.15);
                xl = self.scr_l.process(xl, tape);
                xr = self.scr_r.process(xr, tape);
            }
            // Reverse su una finestra musicale: si registra un blocco e si
            // riproduce al contrario durante il successivo (latenza = finestra).
            if p.reverse {
                let beats = REMIX_DIV[(p.reverse_div as usize).min(REMIX_DIV.len() - 1)];
                let rcap = self.rev_l.len();
                let win = (((beats * 60.0 / bpm) * sr) as usize).clamp(64, rcap / 2);
                let j = self.rev_idx % win;
                let rp = (self.rev_w + rcap - (2 * j + 1)) % rcap;
                let rl = self.rev_l[rp];
                let rr = self.rev_r[rp];
                self.rev_l[self.rev_w] = xl;
                self.rev_r[self.rev_w] = xr;
                self.rev_idx += 1;
                self.rev_w = (self.rev_w + 1) % rcap;
                xl = rl;
                xr = rr;
            }
            // Mix.
            let ol = dl0 + (xl - dl0) * mix;
            let or = dr0 + (xr - dr0) * mix;
            l[i] = ol;
            r[i] = or;
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Step FX — tre modulatori a passi + inviluppo.
// ═══════════════════════════════════════════════════════════════════════════

pub const STEPFX_RATES: usize = 8;

/// Durata di un passo, in battute, per ogni velocità (1/4 ... 1/64).
const STEP_BEATS: [f32; STEPFX_RATES] = [1.0, 0.5, 0.25, 0.125, 0.0625, 0.03125, 0.015625, 0.0078125];

/// Numero massimo di passi di un modulatore.
pub const STEPFX_MAX_STEPS: usize = 128;

/// Bersagli disponibili per i modulatori e per il pad XY.
pub const STEPFX_TARGETS: usize = 29;
pub const STEPFX_TARGET_NAMES: [&str; STEPFX_TARGETS] = [
    "—",
    "Mod FX: Delay",
    "Mod FX: Rate",
    "Mod FX: Depth",
    "Mod FX: Feedback",
    "Mod FX: Mix",
    "Delay: Feedback",
    "Delay: Cutoff",
    "Delay: Mix",
    "Delay: Time L",
    "Delay: Time R",
    "Filter: Cutoff",
    "Filter: Resonance",
    "Filter: Drive",
    "Filter: Mix",
    "Distortion: Exciter",
    "Distortion: Dirt",
    "Reverb: Time",
    "Reverb: Mix",
    "Master: Input",
    "Master: Mix",
    "Master: Output",
    "Gate",
    "Pan",
    "Mod 1: Depth",
    "Mod 2: Depth",
    "Mod 3: Depth",
    "XY X",
    "XY Y",
];

/// Un modulatore a passi con inviluppo A/H/R.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StepMod {
    pub on: bool,
    pub target: u8,
    pub depth: f32,
    pub rate: u8,
    pub swing: f32,
    pub steps: u8,
    pub attack: f32,
    pub hold: f32,
    pub release: f32,
    pub atk_curve: f32,
    pub rel_curve: f32,
    /// Livello dei 128 passi (0–100).
    pub levels: Vec<f32>,
    /// Durata del passo in percento (25/50/75/100) oppure 101 = legatura.
    pub lens: Vec<u8>,
}

impl Default for StepMod {
    fn default() -> Self {
        StepMod {
            on: false,
            target: 0,
            depth: 0.0,
            rate: 3,
            swing: 0.0,
            steps: 16,
            attack: 2.0,
            hold: 80.0,
            release: 18.0,
            atk_curve: 0.0,
            rel_curve: 0.0,
            levels: vec![100.0; STEPFX_MAX_STEPS],
            lens: vec![100; STEPFX_MAX_STEPS],
        }
    }
}

impl StepMod {
    /// Riempie il pattern con uno dei preset disponibili (0–7).
    pub fn apply_preset(&mut self, preset: u8) {
        let n = self.levels.len().min(STEPFX_MAX_STEPS);
        let mut rng = 0x1234_5678u32 ^ (preset as u32 + 1).wrapping_mul(2_654_435_761);
        for i in 0..n {
            let v = match preset {
                0 => {
                    if i % 2 == 0 {
                        100.0
                    } else {
                        30.0
                    }
                }
                1 => [100.0, 40.0, 70.0, 20.0, 90.0, 50.0, 80.0, 10.0][i % 8],
                2 => (i as f32 / (n.saturating_sub(1)).max(1) as f32) * 100.0,
                3 => {
                    rng ^= rng << 13;
                    rng ^= rng >> 17;
                    rng ^= rng << 5;
                    (rng % 101) as f32
                }
                4 => 100.0,
                5 => {
                    if i % 4 == 0 {
                        100.0
                    } else {
                        55.0
                    }
                }
                6 => 50.0 + 50.0 * (TAU * i as f32 / 16.0).sin(),
                7 => {
                    if (i * 5) % 16 < 6 {
                        100.0
                    } else {
                        0.0
                    }
                }
                _ => 100.0,
            };
            self.levels[i] = v.clamp(0.0, 100.0);
        }
        for v in self.lens.iter_mut() {
            *v = 100;
        }
    }

    /// Garantisce che i vettori dei passi abbiano la lunghezza massima.
    pub fn ensure(&mut self) {
        if self.levels.len() != STEPFX_MAX_STEPS {
            self.levels.resize(STEPFX_MAX_STEPS, 100.0);
        }
        if self.lens.len() != STEPFX_MAX_STEPS {
            self.lens.resize(STEPFX_MAX_STEPS, 100);
        }
        self.steps = self.steps.clamp(2, STEPFX_MAX_STEPS as u8);
        self.target = self.target.min((STEPFX_TARGETS - 1) as u8);
        self.rate = self.rate.min((STEPFX_RATES - 1) as u8);
    }
}

/// Parametri di Step FX: tre modulatori, cinque unità e pad XY.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StepFxParams {
    pub input: f32,
    pub mix: f32,
    pub output: f32,
    /// Ordine delle cinque unità (0 Mod FX, 1 Delay, 2 Filter, 3 Distortion, 4 Reverb).
    pub order: [u8; 5],
    pub modfx_on: bool,
    pub modfx_delay: f32,
    pub modfx_rate: f32,
    pub modfx_depth: f32,
    pub modfx_fb: f32,
    pub modfx_mix: f32,
    pub delay_on: bool,
    pub delay_type: u8,
    pub delay_fb: f32,
    pub delay_cutoff: f32,
    pub delay_mix: f32,
    pub delay_sync: bool,
    pub delay_time_l: f32,
    pub delay_time_r: f32,
    pub delay_div_l: u8,
    pub delay_div_r: u8,
    pub filter_on: bool,
    pub filter_type: u8,
    pub filter_cutoff: f32,
    pub filter_res: f32,
    pub filter_drive: f32,
    pub filter_mix: f32,
    pub dist_on: bool,
    pub exciter: f32,
    pub dirt: f32,
    pub rev_on: bool,
    pub rev_type: u8,
    pub rev_time: f32,
    pub rev_mix: f32,
    pub mods: [StepMod; 3],
    /// Modulatore selezionato nell'editor (0–2).
    pub sel_mod: u8,
    pub xy_x_on: bool,
    pub xy_x_t1: u8,
    pub xy_x_d1: f32,
    pub xy_x_t2: u8,
    pub xy_x_d2: f32,
    pub xy_y_on: bool,
    pub xy_y_t1: u8,
    pub xy_y_d1: f32,
    pub xy_y_t2: u8,
    pub xy_y_d2: f32,
    pub xy_x: f32,
    pub xy_y: f32,
}

impl Default for StepFxParams {
    fn default() -> Self {
        StepFxParams {
            input: 0.0,
            mix: 100.0,
            output: 0.0,
            order: [0, 1, 2, 3, 4],
            modfx_on: true,
            modfx_delay: 8.0,
            modfx_rate: 0.5,
            modfx_depth: 40.0,
            modfx_fb: 20.0,
            modfx_mix: 50.0,
            delay_on: false,
            delay_type: 0,
            delay_fb: 30.0,
            delay_cutoff: 8000.0,
            delay_mix: 30.0,
            delay_sync: false,
            delay_time_l: 250.0,
            delay_time_r: 375.0,
            delay_div_l: 4,
            delay_div_r: 5,
            filter_on: true,
            filter_type: 0,
            filter_cutoff: 12000.0,
            filter_res: 20.0,
            filter_drive: 0.0,
            filter_mix: 100.0,
            dist_on: false,
            exciter: 0.0,
            dirt: 0.0,
            rev_on: false,
            rev_type: 1,
            rev_time: 40.0,
            rev_mix: 20.0,
            mods: [StepMod::default(), StepMod::default(), StepMod::default()],
            sel_mod: 0,
            xy_x_on: false,
            xy_x_t1: 11,
            xy_x_d1: 50.0,
            xy_x_t2: 0,
            xy_x_d2: 0.0,
            xy_y_on: false,
            xy_y_t1: 12,
            xy_y_d1: 50.0,
            xy_y_t2: 0,
            xy_y_d2: 0.0,
            xy_x: 50.0,
            xy_y: 50.0,
        }
    }
}

impl StepFxParams {
    /// Applica una modulazione (frazione del fondo scala, −1…1) a un bersaglio.
    pub fn apply_target(p: &mut StepFxParams, t: u8, amt: f32) {
        let a = amt.clamp(-1.0, 1.0);
        match t {
            1 => p.modfx_delay = (p.modfx_delay + a * 50.0).clamp(0.1, 50.0),
            2 => p.modfx_rate = (p.modfx_rate * 2f32.powf(a * 4.0)).clamp(0.05, 20.0),
            3 => p.modfx_depth = (p.modfx_depth + a * 100.0).clamp(0.0, 100.0),
            4 => p.modfx_fb = (p.modfx_fb + a * 95.0).clamp(0.0, 95.0),
            5 => p.modfx_mix = (p.modfx_mix + a * 100.0).clamp(0.0, 100.0),
            6 => p.delay_fb = (p.delay_fb + a * 95.0).clamp(0.0, 95.0),
            7 => p.delay_cutoff = (p.delay_cutoff * 2f32.powf(a * 5.0)).clamp(20.0, 20000.0),
            8 => p.delay_mix = (p.delay_mix + a * 100.0).clamp(0.0, 100.0),
            9 => p.delay_time_l = (p.delay_time_l + a * 1000.0).clamp(1.0, 2000.0),
            10 => p.delay_time_r = (p.delay_time_r + a * 1000.0).clamp(1.0, 2000.0),
            11 => p.filter_cutoff = (p.filter_cutoff * 2f32.powf(a * 6.0)).clamp(20.0, 20000.0),
            12 => p.filter_res = (p.filter_res + a * 100.0).clamp(0.0, 100.0),
            13 => p.filter_drive = (p.filter_drive + a * 100.0).clamp(0.0, 100.0),
            14 => p.filter_mix = (p.filter_mix + a * 100.0).clamp(0.0, 100.0),
            15 => p.exciter = (p.exciter + a * 100.0).clamp(0.0, 100.0),
            16 => p.dirt = (p.dirt + a * 100.0).clamp(0.0, 100.0),
            17 => p.rev_time = (p.rev_time + a * 100.0).clamp(0.0, 100.0),
            18 => p.rev_mix = (p.rev_mix + a * 100.0).clamp(0.0, 100.0),
            19 => p.input = (p.input + a * 24.0).clamp(-24.0, 24.0),
            20 => p.mix = (p.mix + a * 100.0).clamp(0.0, 100.0),
            21 => p.output = (p.output + a * 24.0).clamp(-24.0, 24.0),
            24 => p.mods[0].depth = (p.mods[0].depth + a * 100.0).clamp(-100.0, 100.0),
            25 => p.mods[1].depth = (p.mods[1].depth + a * 100.0).clamp(-100.0, 100.0),
            26 => p.mods[2].depth = (p.mods[2].depth + a * 100.0).clamp(-100.0, 100.0),
            27 => p.xy_x = (p.xy_x + a * 100.0).clamp(0.0, 100.0),
            28 => p.xy_y = (p.xy_y + a * 100.0).clamp(0.0, 100.0),
            _ => {}
        }
    }
}

/// Lettura frazionaria da un buffer circolare (interpolazione lineare).
#[inline]
fn read_frac(buf: &[f32], w: usize, d: f32) -> f32 {
    let cap = buf.len();
    if cap == 0 {
        return 0.0;
    }
    let mut pos = w as f32 - d;
    while pos < 0.0 {
        pos += cap as f32;
    }
    let i0 = (pos.floor() as usize) % cap;
    let i1 = (i0 + 1) % cap;
    let fr = pos - pos.floor();
    buf[i0] * (1.0 - fr) + buf[i1] * fr
}

#[derive(Clone)]
pub struct StepFx {
    sr: f32,
    p: StepFxParams,
    mstep: [usize; 3],
    mcnt: [usize; 3],
    mdur: [usize; 3],
    mod_buf: [Vec<f32>; 2],
    mod_w: usize,
    mod_ph: f32,
    dly: [Vec<f32>; 2],
    dly_w: usize,
    dly_f: [Bq; 2],
    flt: [Bq; 2],
    flt2: [Bq; 2],
    dist_st: [CrushState; 2],
    rev: RvCore,
    rev_set: RvSettings,
}

impl StepFx {
    pub fn new(sr: f32) -> Self {
        let mut e = StepFx {
            sr: sr.max(1.0),
            p: StepFxParams::default(),
            mstep: [0; 3],
            mcnt: [0; 3],
            mdur: [1; 3],
            mod_buf: [Vec::new(), Vec::new()],
            mod_w: 0,
            mod_ph: 0.0,
            dly: [Vec::new(), Vec::new()],
            dly_w: 0,
            dly_f: [Bq::default(); 2],
            flt: [Bq::default(); 2],
            flt2: [Bq::default(); 2],
            dist_st: [CrushState::default(); 2],
            rev: RvCore::new(sr.max(1.0)),
            rev_set: RvSettings::default(),
        };
        e.alloc_buffers();
        e
    }

    fn alloc_buffers(&mut self) {
        let sr = self.sr;
        let mcap = (sr * 0.06) as usize + 8;
        let dcap = (sr * 2.2) as usize + 8;
        self.mod_buf = [vec![0.0; mcap], vec![0.0; mcap]];
        self.dly = [vec![0.0; dcap], vec![0.0; dcap]];
        self.mod_w = 0;
        self.dly_w = 0;
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(1.0);
        if (sr - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr;
        self.rev.set_sample_rate(sr);
        self.alloc_buffers();
        self.reset();
    }

    pub fn reset(&mut self) {
        for b in self.mod_buf.iter_mut() {
            b.fill(0.0);
        }
        for b in self.dly.iter_mut() {
            b.fill(0.0);
        }
        self.mod_w = 0;
        self.dly_w = 0;
        self.mod_ph = 0.0;
        for f in self.dly_f.iter_mut().chain(self.flt.iter_mut()).chain(self.flt2.iter_mut()) {
            f.reset();
        }
        self.dist_st = [CrushState::default(); 2];
        self.rev = RvCore::new(self.sr);
        self.mstep = [0; 3];
        self.mcnt = [0; 3];
        self.mdur = [1; 3];
    }

    pub fn set_params(&mut self, p: StepFxParams) {
        self.p = p;
        for m in self.p.mods.iter_mut() {
            m.ensure();
        }
        // La durata del passo corrente dipende dai parametri: la si ricalcola.
        for k in 0..3 {
            let steps = (self.p.mods[k].steps.max(2) as usize).min(STEPFX_MAX_STEPS);
            if self.mstep[k] >= steps {
                self.mstep[k] = 0;
            }
            self.mdur[k] = self.step_len(k);
        }
    }

    /// Durata del passo corrente in campioni.
    fn step_len(&self, k: usize) -> usize {
        let m = &self.p.mods[k];
        let steps = (m.steps.max(2) as usize).min(STEPFX_MAX_STEPS);
        let idx = self.mstep[k].min(steps.saturating_sub(1));
        let base = STEP_BEATS[(m.rate as usize).min(STEPFX_RATES - 1)];
        let bpm = crate::audiofx::bpm().max(1.0);
        let base_n = (self.sr * 60.0 / bpm * base).max(2.0);
        let lens = m.lens.get(idx).copied().unwrap_or(100);
        let frac = if lens == 0 {
            1.0
        } else if lens >= 101 {
            2.0
        } else {
            (lens as f32 / 100.0).clamp(0.25, 1.0)
        };
        let sw = m.swing.clamp(0.0, 100.0) / 100.0 * 0.5;
        let swing = if idx % 2 == 1 { 1.0 + sw } else { 1.0 - sw };
        (base_n * frac * swing).max(2.0) as usize
    }

    /// Inviluppo A/H/R del passo corrente (0…1).
    fn env(&self, k: usize) -> f32 {
        let m = &self.p.mods[k];
        let dur = self.mdur[k].max(1) as f32;
        let pos = (self.mcnt[k] as f32 / dur).clamp(0.0, 1.0);
        let (mut a, mut h, mut r) = (
            (m.attack / 100.0).clamp(0.0, 1.0),
            (m.hold / 100.0).clamp(0.0, 1.0),
            (m.release / 100.0).clamp(0.0, 1.0),
        );
        let sum = a + h + r;
        if sum > 1.0 {
            a /= sum;
            h /= sum;
            r /= sum;
        }
        let shape = |x: f32, curve: f32| -> f32 {
            let e = 2f32.powf(curve.clamp(-100.0, 100.0) / 50.0);
            x.clamp(0.0, 1.0).powf(e)
        };
        if pos < a {
            shape(pos / a.max(1e-6), m.atk_curve)
        } else if pos < a + h {
            1.0
        } else if pos < a + h + r {
            shape(1.0 - (pos - a - h) / r.max(1e-6), m.rel_curve)
        } else {
            0.0
        }
    }

    /// Livello del passo corrente (0…1), comprensivo dell'inviluppo.
    fn mod_level(&self, k: usize) -> f32 {
        let m = &self.p.mods[k];
        let steps = (m.steps.max(2) as usize).min(STEPFX_MAX_STEPS);
        let idx = self.mstep[k].min(steps.saturating_sub(1));
        if m.lens.get(idx).copied().unwrap_or(100) == 0 {
            return 0.0;
        }
        let lev = (m.levels.get(idx).copied().unwrap_or(100.0) / 100.0).clamp(0.0, 1.0);
        lev * self.env(k)
    }

    fn advance(&mut self, k: usize) {
        let steps = (self.p.mods[k].steps.max(2) as usize).min(STEPFX_MAX_STEPS);
        self.mcnt[k] += 1;
        if self.mcnt[k] >= self.mdur[k].max(1) {
            self.mcnt[k] = 0;
            self.mstep[k] = (self.mstep[k] + 1) % steps;
            self.mdur[k] = self.step_len(k);
        }
    }

    /// Guadagno del gate (1 = aperto) secondo i modulatori e l'XY.
    fn gate_gain(&self) -> f32 {
        let mut g = 1.0f32;
        for k in 0..3 {
            let m = &self.p.mods[k];
            if m.on && m.target == 22 {
                let v = self.mod_level(k);
                let d = (m.depth.abs() / 100.0).clamp(0.0, 1.0);
                g *= 1.0 - d * (1.0 - v);
            }
        }
        let x = self.p.xy_x.clamp(0.0, 100.0) / 100.0;
        let y = self.p.xy_y.clamp(0.0, 100.0) / 100.0;
        if self.p.xy_x_on {
            if self.p.xy_x_t1 == 22 {
                g *= 1.0 - (self.p.xy_x_d1 / 100.0).clamp(0.0, 1.0) * (1.0 - x);
            }
            if self.p.xy_x_t2 == 22 {
                g *= 1.0 - (self.p.xy_x_d2 / 100.0).clamp(0.0, 1.0) * (1.0 - x);
            }
        }
        if self.p.xy_y_on {
            if self.p.xy_y_t1 == 22 {
                g *= 1.0 - (self.p.xy_y_d1 / 100.0).clamp(0.0, 1.0) * (1.0 - y);
            }
            if self.p.xy_y_t2 == 22 {
                g *= 1.0 - (self.p.xy_y_d2 / 100.0).clamp(0.0, 1.0) * (1.0 - y);
            }
        }
        g.clamp(0.0, 1.0)
    }

    /// Posizione del pan (−1…1) secondo i modulatori e l'XY.
    fn pan_value(&self) -> f32 {
        let mut pan = 0.0f32;
        for k in 0..3 {
            let m = &self.p.mods[k];
            if m.on && m.target == 23 {
                pan += (self.mod_level(k) * 2.0 - 1.0) * (m.depth / 100.0);
            }
        }
        let x = (self.p.xy_x.clamp(0.0, 100.0) / 100.0) * 2.0 - 1.0;
        let y = (self.p.xy_y.clamp(0.0, 100.0) / 100.0) * 2.0 - 1.0;
        if self.p.xy_x_on {
            if self.p.xy_x_t1 == 23 {
                pan += x * self.p.xy_x_d1 / 100.0;
            }
            if self.p.xy_x_t2 == 23 {
                pan += x * self.p.xy_x_d2 / 100.0;
            }
        }
        if self.p.xy_y_on {
            if self.p.xy_y_t1 == 23 {
                pan += y * self.p.xy_y_d1 / 100.0;
            }
            if self.p.xy_y_t2 == 23 {
                pan += y * self.p.xy_y_d2 / 100.0;
            }
        }
        pan.clamp(-1.0, 1.0)
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let sr = self.sr;
        let bpm = crate::audiofx::bpm().max(1.0);
        // Parametri modulati al controllo di blocco.
        let mut mp = self.p.clone();
        let xy_x = self.p.xy_x.clamp(0.0, 100.0) * 0.02 - 1.0;
        let xy_y = self.p.xy_y.clamp(0.0, 100.0) * 0.02 - 1.0;
        if self.p.xy_x_on {
            StepFxParams::apply_target(&mut mp, self.p.xy_x_t1, xy_x * self.p.xy_x_d1 / 100.0);
            StepFxParams::apply_target(&mut mp, self.p.xy_x_t2, xy_x * self.p.xy_x_d2 / 100.0);
        }
        if self.p.xy_y_on {
            StepFxParams::apply_target(&mut mp, self.p.xy_y_t1, xy_y * self.p.xy_y_d1 / 100.0);
            StepFxParams::apply_target(&mut mp, self.p.xy_y_t2, xy_y * self.p.xy_y_d2 / 100.0);
        }
        for k in 0..3 {
            let m = &self.p.mods[k];
            if m.on && m.target != 0 && m.target != 22 && m.target != 23 {
                let v = self.mod_level(k);
                StepFxParams::apply_target(&mut mp, m.target, v * m.depth / 100.0);
            }
        }

        let in_gain = db(mp.input);
        let out_gain = db(mp.output);
        let mix = pct(mp.mix);
        let order = unique_order(mp.order);

        // Mod FX.
        let mf_on = mp.modfx_on;
        let mf_base = (mp.modfx_delay.clamp(0.1, 50.0) * 0.001 * sr).max(1.0);
        let mf_dep = (mp.modfx_depth / 100.0) * 0.005 * sr;
        let mf_fb = (mp.modfx_fb / 100.0).clamp(0.0, 0.95);
        let mf_mix = pct(mp.modfx_mix);
        let mf_rate = mp.modfx_rate.clamp(0.05, 20.0);
        let mf_cap = self.mod_buf[0].len();

        // Delay.
        let dl_on = mp.delay_on;
        let dl_sync = mp.delay_sync;
        let dl_div_l = REMIX_DIV[(mp.delay_div_l as usize).min(REMIX_DIV.len() - 1)];
        let dl_div_r = REMIX_DIV[(mp.delay_div_r as usize).min(REMIX_DIV.len() - 1)];
        let dl_l = if dl_sync {
            (60.0 / bpm * dl_div_l * sr).clamp(2.0, sr * 2.0)
        } else {
            (mp.delay_time_l.clamp(1.0, 2000.0) * 0.001 * sr).clamp(2.0, sr * 2.0)
        };
        let dl_r = if dl_sync {
            (60.0 / bpm * dl_div_r * sr).clamp(2.0, sr * 2.0)
        } else {
            (mp.delay_time_r.clamp(1.0, 2000.0) * 0.001 * sr).clamp(2.0, sr * 2.0)
        };
        let dl_fb = (mp.delay_fb / 100.0).clamp(0.0, 0.95);
        let dl_mix = pct(mp.delay_mix);
        let dl_cap = self.dly[0].len();
        for ch in 0..2 {
            let hz = mp.delay_cutoff.clamp(20.0, 20000.0);
            let q = 0.707;
            match mp.delay_type {
                1 => self.dly_f[ch].bandpass(hz, q, sr),
                2 => self.dly_f[ch].highpass(hz, q, sr),
                _ => self.dly_f[ch].lowpass(hz, q, sr),
            }
        }

        // Filtro.
        let fl_on = mp.filter_on;
        let fl_type = mp.filter_type.min(8);
        let fl_mix = pct(mp.filter_mix);
        let fl_drive = 1.0 + (mp.filter_drive / 100.0) * 12.0;
        let fl_q = 0.5 + (mp.filter_res / 100.0) * 15.0;
        let fl_hz = mp.filter_cutoff.clamp(20.0, 20000.0);
        let fl_2pole = matches!(fl_type, 1 | 2 | 5);
        for ch in 0..2 {
            match fl_type {
                6 => self.flt[ch].bandpass(fl_hz, fl_q, sr),
                7 => self.flt[ch].highpass(fl_hz, fl_q, sr),
                8 => self.flt[ch].peak(fl_hz, fl_q, -40.0, sr),
                _ => self.flt[ch].lowpass(fl_hz, fl_q, sr),
            }
            if fl_2pole {
                self.flt2[ch].lowpass(fl_hz, fl_q, sr);
            } else {
                self.flt2[ch].identity();
            }
        }

        // Distorsione.
        let ds_on = mp.dist_on;
        let exc = (mp.exciter / 100.0).clamp(0.0, 1.0);
        let dirt = (mp.dirt / 100.0).clamp(0.0, 1.0);
        let dirt_drive = 1.0 + dirt * 8.0;

        // Riverbero.
        let rv_on = mp.rev_on;
        let rv_mix = pct(mp.rev_mix);
        let (rv_size, rv_damp) = match mp.rev_type {
            0 => (30.0, 45.0),
            2 => (70.0, 30.0),
            3 => (55.0, 20.0),
            4 => (90.0, 25.0),
            _ => (50.0, 35.0),
        };
        self.rev_set = RvSettings {
            size: rv_size,
            decay: 0.2 + (mp.rev_time / 100.0).powi(2) * 12.0,
            density: 60.0,
            damping: rv_damp,
            width: 100.0,
            early: 35.0,
            late: 100.0,
            ..RvSettings::default()
        };

        for i in 0..n {
            for k in 0..3 {
                if self.p.mods[k].on {
                    self.advance(k);
                }
            }
            let dl0 = l[i] * in_gain;
            let dr0 = r[i] * in_gain;
            let mut xl = dl0;
            let mut xr = dr0;
            for &u in order.iter() {
                match u {
                    // Mod FX (chorus).
                    0 if mf_on => {
                        let ph = self.mod_ph;
                        let lfo_l = 0.5 + 0.5 * (TAU * ph).sin();
                        let lfo_r = 0.5 + 0.5 * (TAU * (ph + 0.25)).sin();
                        let dll = (mf_base + mf_dep * lfo_l).clamp(1.0, mf_cap as f32 - 2.0);
                        let drr = (mf_base + mf_dep * lfo_r).clamp(1.0, mf_cap as f32 - 2.0);
                        let rl = read_frac(&self.mod_buf[0], self.mod_w, dll);
                        let rr = read_frac(&self.mod_buf[1], self.mod_w, drr);
                        self.mod_buf[0][self.mod_w] = xl + rl * mf_fb;
                        self.mod_buf[1][self.mod_w] = xr + rr * mf_fb;
                        self.mod_w = (self.mod_w + 1) % mf_cap;
                        self.mod_ph = (ph + mf_rate / sr).fract();
                        xl += (rl - xl) * mf_mix;
                        xr += (rr - xr) * mf_mix;
                    }
                    // Delay stereo con filtro nel feedback.
                    1 if dl_on => {
                        let rl = read_frac(&self.dly[0], self.dly_w, dl_l);
                        let rr = read_frac(&self.dly[1], self.dly_w, dl_r);
                        let fl = self.dly_f[0].process(rl);
                        let fr = self.dly_f[1].process(rr);
                        self.dly[0][self.dly_w] = xl + fl * dl_fb;
                        self.dly[1][self.dly_w] = xr + fr * dl_fb;
                        self.dly_w = (self.dly_w + 1) % dl_cap;
                        xl += (rl - xl) * dl_mix;
                        xr += (rr - xr) * dl_mix;
                    }
                    // Filtro multimodale.
                    2 if fl_on => {
                        let mut a = self.flt[0].process(xl);
                        let mut b = self.flt[1].process(xr);
                        if fl_2pole {
                            a = self.flt2[0].process(a);
                            b = self.flt2[1].process(b);
                        }
                        if fl_type == 5 {
                            a = (a * fl_drive).tanh() / fl_drive.sqrt();
                            b = (b * fl_drive).tanh() / fl_drive.sqrt();
                        }
                        xl += (a - xl) * fl_mix;
                        xr += (b - xr) * fl_mix;
                    }
                    // Distorsione (exciter + dirt).
                    3 if ds_on => {
                        for (ch, x) in [&mut xl, &mut xr].into_iter().enumerate() {
                            let hp = *x - self.dist_st[ch].hold;
                            self.dist_st[ch].hold += (*x - self.dist_st[ch].hold) * 0.05;
                            *x += (hp * hp * hp).tanh() * exc * 2.0;
                            if dirt > 0.001 {
                                let w = (*x * dirt_drive).tanh() / dirt_drive.sqrt();
                                *x += (w - *x) * dirt;
                            }
                        }
                    }
                    // Riverbero.
                    4 if rv_on => {
                        let (a, b) = self.rev.process_sample(xl, xr, &self.rev_set);
                        xl += (a - xl) * rv_mix;
                        xr += (b - xr) * rv_mix;
                    }
                    _ => {}
                }
            }
            // Gate e pan (bersagli dei modulatori).
            let g = self.gate_gain();
            xl *= g;
            xr *= g;
            let pan = self.pan_value();
            if pan.abs() > 1e-4 {
                let ang = (pan * 0.5 + 0.5) * (PI * 0.5);
                xl *= ang.cos() * std::f32::consts::SQRT_2;
                xr *= ang.sin() * std::f32::consts::SQRT_2;
            }
            l[i] = (dl0 + (xl - dl0) * mix) * out_gain;
            r[i] = (dr0 + (xr - dr0) * mix) * out_gain;
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Beat Breaker — affettamento, riordino e processamento per sezione.
// ═══════════════════════════════════════════════════════════════════════════

pub const BEAT_BREAKER_MODES: usize = 6;
pub const BB_PATTERNS: usize = 10;
pub const BB_MAX_SLICES: usize = 32;

/// Nomi delle modalità di editing (indice 0–5).
pub const BB_MODE_NAMES: [&str; BEAT_BREAKER_MODES] =
    ["Tempo", "Ripeti", "Taglio", "Risonanza", "Volume", "Pan"];

/// Una sezione (slice) di un pattern.
///
/// I campi corrispondono ai parametri dei sei modi di editing: Output Beat e
/// Input Beat sono posizioni normalizzate (0–1) nel pattern, Speed e Curve
/// agiscono sulla lettura, Repeat, Cutoff/Slope/Curve e Resonance sul filtro,
/// Volume e Pan con le rispettive pendenze e curve.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BbSlice {
    /// Output Beat: posizione della sezione nel pattern (0–1).
    pub ob: f32,
    /// Input Beat: punto di partenza nel materiale d'ingresso (0–1).
    pub ib: f32,
    /// Speed in percento (−200…200, 100 = velocità naturale).
    pub sp: f32,
    /// Curve della velocità (−100…100).
    pub cv: f32,
    /// Numero di ripetizioni (1–8).
    pub rp: u8,
    /// Tipo di filtro: false = passa-basso, true = passa-alto.
    pub hp: bool,
    /// Cutoff 0–100 (scala logaritmica 20 Hz–20 kHz).
    pub co: f32,
    /// Pendenza del cutoff lungo la sezione (−100…100).
    pub sl: f32,
    /// Curva della pendenza del cutoff (−100…100).
    pub cc: f32,
    /// Risonanza 0–100.
    pub rq: f32,
    /// Volume 0–100.
    pub vo: f32,
    /// Pendenza del volume lungo la sezione (−100…100).
    pub vs: f32,
    /// Curva della pendenza del volume (−100…100).
    pub vc: f32,
    /// Pan −100 (sinistra) … 100 (destra).
    pub pa: f32,
    /// Pendenza del pan lungo la sezione (−100…100).
    pub ps: f32,
    /// Curva della pendenza del pan (−100…100).
    pub pc: f32,
}

impl Default for BbSlice {
    fn default() -> Self {
        BbSlice {
            ob: 0.0,
            ib: 0.0,
            sp: 100.0,
            cv: 0.0,
            rp: 1,
            hp: false,
            co: 100.0,
            sl: 0.0,
            cc: 0.0,
            rq: 0.0,
            vo: 100.0,
            vs: 0.0,
            vc: 0.0,
            pa: 0.0,
            ps: 0.0,
            pc: 0.0,
        }
    }
}

/// Un pattern: la lunghezza in battute e le sezioni che lo compongono.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BbPattern {
    pub length: u8,
    pub slices: Vec<BbSlice>,
}

impl Default for BbPattern {
    fn default() -> Self {
        BbPattern::with_slices(8)
    }
}

impl BbPattern {
    /// Pattern di `n` sezioni equispaziate, ciascuna con Input Beat uguale
    /// all'Output Beat (riproduzione lineare).
    pub fn with_slices(n: usize) -> Self {
        let n = n.clamp(1, BB_MAX_SLICES);
        let mut slices = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f32 / n as f32;
            slices.push(BbSlice {
                ob: t,
                ib: t,
                ..BbSlice::default()
            });
        }
        BbPattern { length: 4, slices }
    }

    /// Pattern predefiniti (1–9) usati per riempire gli slot.
    fn preset(k: usize) -> Self {
        let mut p = BbPattern::default();
        match k {
            1 => {
                for s in p.slices.iter_mut() {
                    s.ib = (1.0 - s.ob).clamp(0.0, 1.0);
                }
            }
            2 => {
                for (i, s) in p.slices.iter_mut().enumerate() {
                    if i % 2 == 1 {
                        s.rp = 2;
                    }
                }
            }
            3 => {
                for (i, s) in p.slices.iter_mut().enumerate() {
                    s.hp = i % 2 == 0;
                    s.co = if i % 2 == 0 { 25.0 } else { 70.0 };
                    s.rq = 30.0;
                }
            }
            4 => {
                for (i, s) in p.slices.iter_mut().enumerate() {
                    s.vs = if i % 2 == 0 { -80.0 } else { 80.0 };
                }
            }
            5 => {
                for (i, s) in p.slices.iter_mut().enumerate() {
                    s.pa = if i % 2 == 0 { -100.0 } else { 100.0 };
                }
            }
            6 => {
                p = BbPattern::with_slices(16);
            }
            7 => {
                for (i, s) in p.slices.iter_mut().enumerate() {
                    s.sp = 50.0 + 150.0 * i as f32 / 7.0;
                }
            }
            8 => {
                p = BbPattern::with_slices(4);
            }
            _ => {
                for (i, s) in p.slices.iter_mut().enumerate() {
                    if i % 4 == 3 {
                        s.rp = 4;
                    }
                }
            }
        }
        p
    }
}

/// Valori di aggancio (Snap) per le posizioni, in frazioni del pattern.
const BB_SNAP_FRAC: [f32; 8] = [
    0.0,
    1.0,
    0.5,
    0.25,
    0.125,
    0.0625,
    1.0 / 32.0,
    1.0 / 12.0,
];

/// Aggancia una posizione normalizzata alla griglia scelta (0 = libero).
pub fn bb_snap_frac(v: f32, mode: u8) -> f32 {
    let v = v.clamp(0.0, 1.0);
    let g = BB_SNAP_FRAC[(mode as usize).min(BB_SNAP_FRAC.len() - 1)];
    if g <= 0.0 {
        v
    } else {
        ((v / g).round() * g).clamp(0.0, 1.0)
    }
}

/// Aggancia un valore percentuale con passo fine/medio/grossolano.
pub fn bb_snap_lin(v: f32, mode: u8) -> f32 {
    let step = match mode {
        0 => return v,
        1 => 0.01,
        2 => 0.05,
        _ => 0.1,
    };
    (v / step).round() * step
}

/// Aggancia la velocità a divisioni temporali o a semitoni.
pub fn bb_snap_speed(v: f32, mode: u8) -> f32 {
    match mode {
        0 => v.clamp(-200.0, 200.0),
        1 => ((v / 25.0).round() * 25.0).clamp(-200.0, 200.0),
        _ => {
            if v.abs() < 1.0 {
                return 0.0;
            }
            let n = (12.0 * (v.abs() / 100.0).max(1e-6).log2()).round();
            (v.signum() * 100.0 * 2f32.powf(n / 12.0)).clamp(-200.0, 200.0)
        }
    }
}

/// Parametri di Beat Breaker: dieci pattern, sezione selezionata e controlli
/// globali (De-Click, Bypass Below, Mix) più le impostazioni di randomizzazione.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BeatBreakerParams {
    /// Pattern attivo (0–9).
    pub pattern: u8,
    /// Pattern Off: passa il segnale non elaborato.
    pub off: bool,
    /// De-Click 0–100 (dissolvenza ai bordi delle sezioni).
    pub de_click: f32,
    /// Bypass Below in Hz: sotto questa frequenza passa il segnale originale.
    pub bypass_below: f32,
    pub mix: f32,
    /// Modo di editing selezionato (0–5).
    pub mode: u8,
    /// Sezione selezionata.
    pub sel: u8,
    /// Aggancio di Output Beat, Input Beat, Speed, Cutoff, Resonance, Volume, Pan.
    pub snap_out: u8,
    pub snap_in: u8,
    pub snap_speed: u8,
    pub snap_cut: u8,
    pub snap_res: u8,
    pub snap_vol: u8,
    pub snap_pan: u8,
    /// I dieci slot di pattern.
    pub pats: Vec<BbPattern>,
    /// Randomize: modalità multipla (true) o solo modo corrente (false).
    pub rnd_multiple: bool,
    /// Probabilità e intensità per i sette gruppi (Time, Repeat, Cutoff,
    /// Resonance, Volume, Pan, Output Beat).
    pub rnd_prob: [f32; 7],
    pub rnd_int: [f32; 7],
    /// Gruppi abilitati nella randomizzazione multipla.
    pub rnd_enabled: [bool; 7],
    /// Stato del generatore pseudo-casuale (persistito nel progetto).
    pub seed: u32,
    /// Nomi degli slot di pattern (Pattern Slot Edit).
    pub names: Vec<String>,
}

impl Default for BeatBreakerParams {
    fn default() -> Self {
        let mut pats = Vec::with_capacity(BB_PATTERNS);
        for k in 0..BB_PATTERNS {
            pats.push(if k == 0 {
                BbPattern::default()
            } else {
                BbPattern::preset(k)
            });
        }
        BeatBreakerParams {
            pattern: 0,
            off: false,
            de_click: 10.0,
            bypass_below: 20.0,
            mix: 100.0,
            mode: 0,
            sel: 0,
            snap_out: 5,
            snap_in: 5,
            snap_speed: 0,
            snap_cut: 0,
            snap_res: 0,
            snap_vol: 0,
            snap_pan: 0,
            pats,
            rnd_multiple: false,
            rnd_prob: [100.0; 7],
            rnd_int: [50.0; 7],
            rnd_enabled: [true; 7],
            seed: 0x51ed_2701,
            names: (1..=BB_PATTERNS)
                .map(|i| format!("Pattern {i}"))
                .collect(),
        }
    }
}

impl BeatBreakerParams {
    pub fn pat(&self) -> &BbPattern {
        &self.pats[(self.pattern as usize).min(BB_PATTERNS - 1)]
    }

    pub fn pat_mut(&mut self) -> &mut BbPattern {
        let i = (self.pattern as usize).min(BB_PATTERNS - 1);
        &mut self.pats[i]
    }

    /// Sezione selezionata (o la prima se il pattern è vuoto).
    pub fn cur(&self) -> BbSlice {
        let p = self.pat();
        p.slices
            .get((self.sel as usize).min(p.slices.len().saturating_sub(1)))
            .copied()
            .unwrap_or_default()
    }

    pub fn set_cur(&mut self, s: BbSlice) {
        let sel = self.sel as usize;
        let p = self.pat_mut();
        if p.slices.is_empty() {
            p.slices.push(s);
        } else {
            let n = p.slices.len();
            p.slices[sel.min(n - 1)] = s;
        }
    }

    /// Aggiunge una sezione subito dopo quella selezionata.
    pub fn add_slice(&mut self) {
        let mut s = self.cur();
        s.ob = (s.ob + 0.0625).clamp(0.0, 1.0);
        s.ib = s.ob;
        let p = self.pat_mut();
        if p.slices.len() < BB_MAX_SLICES {
            p.slices.push(s);
        }
    }

    /// Rimuove la sezione selezionata (resta almeno una sezione).
    pub fn remove_slice(&mut self) {
        let sel = self.sel as usize;
        let p = self.pat_mut();
        if p.slices.len() > 1 && sel < p.slices.len() {
            p.slices.remove(sel);
        }
        let n = p.slices.len();
        self.sel = self.sel.min(n.saturating_sub(1) as u8);
    }

    /// Applica l'aggancio alle posizioni della sezione selezionata.
    pub fn snap_slice(&mut self) {
        let mut s = self.cur();
        s.ob = bb_snap_frac(s.ob, self.snap_out);
        s.ib = bb_snap_frac(s.ib, self.snap_in);
        s.sp = bb_snap_speed(s.sp, self.snap_speed);
        s.co = bb_snap_lin(s.co, self.snap_cut);
        s.rq = bb_snap_lin(s.rq, self.snap_res);
        s.vo = bb_snap_lin(s.vo, self.snap_vol);
        s.pa = bb_snap_lin(s.pa, self.snap_pan);
        self.set_cur(s);
    }

    fn rnd_unit(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed & 0x00ff_ffff) as f32 / 16_777_216.0
    }

    /// Randomizza le sezioni secondo probabilità e intensità configurate.
    pub fn randomize(&mut self) {
        let groups: Vec<usize> = if self.rnd_multiple {
            (0..7).filter(|&i| self.rnd_enabled[i]).collect()
        } else {
            vec![(self.mode as usize).min(6)]
        };
        let prob = self.rnd_prob;
        let inten = self.rnd_int;
        let (so, si, ss, sc, sr, sv, sp) = (
            self.snap_out,
            self.snap_in,
            self.snap_speed,
            self.snap_cut,
            self.snap_res,
            self.snap_vol,
            self.snap_pan,
        );
        // Si lavora su una copia per poter avanzare il generatore casuale
        // (prestito mutabile di `self`) mentre si modificano le sezioni.
        let mut pat = self.pat().clone();
        for s in pat.slices.iter_mut() {
            for &g in groups.iter() {
                if self.rnd_unit() * 100.0 >= prob[g] {
                    continue;
                }
                let i = inten[g] / 100.0;
                match g {
                    0 => {
                        s.ib = bb_snap_frac((s.ib + (self.rnd_unit() * 2.0 - 1.0) * i).clamp(0.0, 1.0), si);
                        s.sp = bb_snap_speed(
                            (s.sp + (self.rnd_unit() * 2.0 - 1.0) * i * 150.0).clamp(-200.0, 200.0),
                            ss,
                        );
                        s.cv = ((s.cv + (self.rnd_unit() * 2.0 - 1.0) * i * 100.0).clamp(-100.0, 100.0)
                            * 100.0)
                            .round()
                            / 100.0;
                    }
                    1 => s.rp = 1 + (self.rnd_unit() * 8.0) as u8 % 8,
                    2 => {
                        s.hp = self.rnd_unit() >= 0.5;
                        s.co = bb_snap_lin((s.co + (self.rnd_unit() * 2.0 - 1.0) * i * 50.0).clamp(0.0, 100.0), sc);
                        s.sl = (s.sl + (self.rnd_unit() * 2.0 - 1.0) * i * 100.0).clamp(-100.0, 100.0);
                        s.cc = (s.cc + (self.rnd_unit() * 2.0 - 1.0) * i * 100.0).clamp(-100.0, 100.0);
                    }
                    3 => s.rq = bb_snap_lin((s.rq + (self.rnd_unit() * 2.0 - 1.0) * i * 50.0).clamp(0.0, 100.0), sr),
                    4 => {
                        s.vo = bb_snap_lin((s.vo + (self.rnd_unit() * 2.0 - 1.0) * i * 50.0).clamp(0.0, 100.0), sv);
                        s.vs = (s.vs + (self.rnd_unit() * 2.0 - 1.0) * i * 100.0).clamp(-100.0, 100.0);
                        s.vc = (s.vc + (self.rnd_unit() * 2.0 - 1.0) * i * 100.0).clamp(-100.0, 100.0);
                    }
                    5 => {
                        s.pa = bb_snap_lin((s.pa + (self.rnd_unit() * 2.0 - 1.0) * i * 100.0).clamp(-100.0, 100.0), sp);
                        s.ps = (s.ps + (self.rnd_unit() * 2.0 - 1.0) * i * 100.0).clamp(-100.0, 100.0);
                        s.pc = (s.pc + (self.rnd_unit() * 2.0 - 1.0) * i * 100.0).clamp(-100.0, 100.0);
                    }
                    _ => {
                        s.ob = bb_snap_frac((s.ob + (self.rnd_unit() * 2.0 - 1.0) * i * 0.25).clamp(0.0, 1.0), so);
                    }
                }
            }
        }
        self.pat_mut().slices = pat.slices;
    }
}

/// Lettura frazionaria da un buffer circolare, con indice assoluto.
#[inline]
fn bb_read(buf: &[f32], pos: f32) -> f32 {
    let cap = buf.len();
    if cap == 0 {
        return 0.0;
    }
    let mut p = pos.rem_euclid(cap as f32);
    let i0 = p as usize % cap;
    let i1 = (i0 + 1) % cap;
    p -= p.floor();
    buf[i0] * (1.0 - p) + buf[i1] * p
}

/// Curva applicata a una posizione normalizzata (0–1).
#[inline]
fn bb_warp(u: f32, curve: f32) -> f32 {
    let e = 2f32.powf((curve.clamp(-100.0, 100.0) / 50.0).clamp(-4.0, 4.0));
    u.clamp(0.0, 1.0).powf(e)
}

#[derive(Clone)]
pub struct BeatBreaker {
    sr: f32,
    p: BeatBreakerParams,
    bl: Vec<f32>,
    br: Vec<f32>,
    /// Lunghezza del loop in campioni.
    len: usize,
    /// Posizione corrente nel loop.
    t: usize,
    /// Sezioni ordinate per Output Beat.
    order: Vec<usize>,
    /// Filtro di sezione.
    fl: [Bq; 2],
    /// Separazione del Bypass Below (segnale asciutto ed elaborato).
    lp_dry: [Bq; 2],
    lp_wet: [Bq; 2],
    /// Contatore per l'aggiornamento periodico dei filtri.
    fc: usize,
    /// Numero di campioni di De-Click.
    declick: usize,
    /// Ultima sezione attiva (per la dissolvenza in ingresso).
    last: usize,
    last_pos: usize,
}

impl BeatBreaker {
    pub fn new(sr: f32) -> Self {
        let mut e = BeatBreaker {
            sr: 0.0,
            p: BeatBreakerParams::default(),
            bl: Vec::new(),
            br: Vec::new(),
            len: 0,
            t: 0,
            order: Vec::new(),
            fl: [Bq::default(); 2],
            lp_dry: [Bq::default(); 2],
            lp_wet: [Bq::default(); 2],
            fc: 0,
            declick: 0,
            last: usize::MAX,
            last_pos: 0,
        };
        e.set_sample_rate(sr);
        e
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(1.0);
        if (sr - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr;
        self.len = 0;
        self.alloc();
        self.reset();
    }

    fn alloc(&mut self) {
        let bpm = crate::audiofx::bpm().max(1.0);
        let beats = self.p.pat().length.clamp(1, 16) as f32;
        let len = ((60.0 / bpm) * beats * self.sr) as usize;
        let len = len.clamp(256, (self.sr * 60.0) as usize);
        if len != self.len {
            self.len = len;
            self.bl = vec![0.0; len];
            self.br = vec![0.0; len];
            self.t = 0;
            self.last = usize::MAX;
        }
    }

    pub fn set_params(&mut self, p: BeatBreakerParams) {
        self.p = p;
        self.alloc();
    }

    pub fn reset(&mut self) {
        for v in self.bl.iter_mut() {
            *v = 0.0;
        }
        for v in self.br.iter_mut() {
            *v = 0.0;
        }
        self.t = 0;
        self.fc = 0;
        self.last = usize::MAX;
        self.last_pos = 0;
        for f in self
            .fl
            .iter_mut()
            .chain(self.lp_dry.iter_mut())
            .chain(self.lp_wet.iter_mut())
        {
            f.reset();
        }
    }

    /// Ordina le sezioni per Output Beat (a parità, per indice).
    fn sort_slices(&mut self) {
        let p = self.p.pat();
        let mut order: Vec<usize> = (0..p.slices.len()).collect();
        order.sort_by(|&a, &b| {
            p.slices[a]
                .ob
                .partial_cmp(&p.slices[b].ob)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });
        self.order = order;
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        self.alloc();
        self.sort_slices();
        if self.len == 0 || self.bl.len() != self.len {
            return;
        }
        let len = self.len;
        let mix = pct(self.p.mix);
        let declick = ((self.p.de_click.clamp(0.0, 100.0) / 100.0) * 0.05 * self.sr) as usize;
        self.declick = declick;
        let bypass = self.p.bypass_below.clamp(20.0, 2000.0);
        let split = bypass > 22.0;
        if split {
            for ch in 0..2 {
                self.lp_dry[ch].lowpass(bypass, 0.707, self.sr);
                self.lp_wet[ch].lowpass(bypass, 0.707, self.sr);
            }
        }
        let dry_only = self.p.off;
        let p = self.p.clone();
        let pat = p.pat();
        let nslices = pat.slices.len();
        if nslices == 0 {
            return;
        }

        for i in 0..n {
            let dl = l[i];
            let dr = r[i];
            self.bl[self.t] = dl;
            self.br[self.t] = dr;
            if dry_only {
                l[i] = dl;
                r[i] = dr;
                self.t = (self.t + 1) % len;
                continue;
            }

            let frac = self.t as f32 / len as f32;
            // Sezione attiva: l'ultima con Output Beat <= posizione.
            let mut k = 0usize;
            for (j, &idx) in self.order.iter().enumerate() {
                if pat.slices[idx].ob <= frac {
                    k = j;
                } else {
                    break;
                }
            }
            let idx = self.order[k];
            let s = pat.slices[idx];
            let start = ((s.ob.clamp(0.0, 1.0) * len as f32) as usize).min(len - 1);
            let next_start = self
                .order
                .get(k + 1)
                .map(|&j| (pat.slices[j].ob.clamp(0.0, 1.0) * len as f32) as usize)
                .unwrap_or(len);
            let dur = next_start.saturating_sub(start).max(1);
            let pos = self.t.saturating_sub(start).min(dur - 1);
            let u = pos as f32 / dur as f32;
            let u2 = bb_warp(u, s.cv);

            // Ripetizioni: la sorgente avanza su una frazione della sezione.
            let rep = s.rp.clamp(1, 8) as f32;
            let ru = (u2 * rep).fract();
            let rate = (s.sp.clamp(-200.0, 200.0) / 100.0).clamp(-2.0, 2.0);
            let span = dur as f32 * rate / rep;
            let src = s.ib.clamp(0.0, 1.0) * len as f32 + ru * span;
            // Indice assoluto nel buffer circolare: con sezioni lineari la
            // lettura coincide con la posizione d'uscita (nessuna latenza).
            let read_pos = src;
            let mut xl = bb_read(&self.bl, read_pos);
            let mut xr = bb_read(&self.br, read_pos);

            // Filtro di sezione: cutoff con pendenza e curva.
            let base = 20.0 * 1000f32.powf(s.co.clamp(0.0, 100.0) / 100.0);
            let cw = bb_warp(u2, s.cc);
            let hz = (base * 2f32.powf((s.sl / 100.0) * 6.0 * (cw * 2.0 - 1.0)))
                .clamp(20.0, self.sr * 0.45);
            let q = 0.707 + (s.rq.clamp(0.0, 100.0) / 100.0) * 15.0;
            if self.fc == 0 {
                for ch in 0..2 {
                    if s.hp {
                        self.fl[ch].highpass(hz, q, self.sr);
                    } else {
                        self.fl[ch].lowpass(hz, q, self.sr);
                    }
                }
            }
            xl = self.fl[0].process(xl);
            xr = self.fl[1].process(xr);
            self.fc = (self.fc + 1) % 16;

            // Volume e pan con pendenze e curve.
            let vw = bb_warp(u2, s.vc);
            let gain = ((s.vo.clamp(0.0, 100.0) / 100.0) * (1.0 + (s.vs / 100.0) * vw))
                .clamp(0.0, 2.0);
            let pw = bb_warp(u2, s.pc);
            let pan = ((s.pa / 100.0) + (s.ps / 100.0) * pw).clamp(-1.0, 1.0);
            let ang = (pan * 0.5 + 0.5) * (PI * 0.5);
            let gl = ang.cos() * std::f32::consts::SQRT_2;
            let gr = ang.sin() * std::f32::consts::SQRT_2;

            // De-Click ai bordi della sezione.
            let mut fade = 1.0f32;
            if self.declick > 0 {
                let d = self.declick as f32;
                fade = (pos as f32 / d).min((dur - pos) as f32 / d).clamp(0.0, 1.0);
            }

            let wl = xl * gl * gain * fade;
            let wr = xr * gr * gain * fade;
            let mut ol = dl + (wl - dl) * mix;
            let mut or = dr + (wr - dr) * mix;

            // Bypass Below: le basse frequenze restano quelle asciutte.
            if split {
                let low_dry_l = self.lp_dry[0].process(dl);
                let low_dry_r = self.lp_dry[1].process(dr);
                let low_wet_l = self.lp_wet[0].process(ol);
                let low_wet_r = self.lp_wet[1].process(or);
                ol = low_dry_l + (ol - low_wet_l);
                or = low_dry_r + (or - low_wet_r);
            }

            l[i] = ol;
            r[i] = or;
            if self.last != idx {
                self.last = idx;
                self.last_pos = 0;
            }
            self.last_pos += 1;
            self.t = (self.t + 1) % len;
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Mastering Assistant — analisi, EQ, dinamica e stereo.
// ═══════════════════════════════════════════════════════════════════════════

pub const MASTERING_CHARACTERS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MasteringParams {
    pub character: u8,
    pub auto_eq: f32,
    pub loudness: f32,
    pub excite: bool,
    pub width: f32,
    /// Bypass interno: passa il segnale non elaborato.
    pub bypass: bool,
    /// Compensazione di loudness: riallinea il volume elaborato a quello in ingresso.
    pub loudness_comp: bool,
    /// EQ personalizzato a 3 bande.
    pub custom_eq: bool,
    pub low_freq: f32,
    pub low_gain: f32,
    pub mid_freq: f32,
    pub mid_gain: f32,
    pub high_freq: f32,
    pub high_gain: f32,
}

impl Default for MasteringParams {
    fn default() -> Self {
        MasteringParams {
            character: 0,
            auto_eq: 0.0,
            loudness: 5.0,
            excite: false,
            width: 100.0,
            bypass: false,
            loudness_comp: false,
            custom_eq: false,
            low_freq: 100.0,
            low_gain: 0.0,
            mid_freq: 1000.0,
            mid_gain: 0.0,
            high_freq: 10000.0,
            high_gain: 0.0,
        }
    }
}

#[derive(Clone)]
pub struct MasteringAssistant {
    sr: f32,
    p: MasteringParams,
    low: [f32; 2],
    mid_lp: [f32; 2],
    low_env: f32,
    high_env: f32,
    mid_env: f32,
    g_low: f32,
    g_high: f32,
    ls: [Bq; 2],
    hs: [Bq; 2],
    /// EQ personalizzato (low shelf, campana, high shelf).
    ceq_ls: [Bq; 2],
    ceq_mid: [Bq; 2],
    ceq_hs: [Bq; 2],
    sat_l: f32,
    sat_r: f32,
    y_l: f32,
    y_r: f32,
    gain: f32,
    exc_l: f32,
    exc_r: f32,
    // ── Analisi per i grafici della finestra ────────────────────────────────
    /// Banco di 32 filtri passa-banda per lo spettro d'ingresso.
    bands: [Bq; 32],
    band_acc: [f32; 32],
    /// Spettro normalizzato 0–1 (media mobile) e sua tenuta di picco.
    pub spec: [f32; 32],
    spec_peak: [f32; 32],
    /// Correlazione L/R (−1…1) con media mobile.
    pub corr: f32,
    cl2: f32,
    cr2: f32,
    clr: f32,
    /// Loudness momentanea e breve in LUFS.
    pub lufs_m: f32,
    pub lufs_s: f32,
    /// Loudness integrata (media a lungo termine) in LUFS.
    pub lufs_i: f32,
    ms_m: f32,
    ms_s: f32,
    ms_i: f32,
    /// Cronologia della loudness momentanea (grafico nel tempo).
    loud_hist: [f32; 128],
    loud_pos: usize,
    hist_cnt: usize,
    /// Curva EQ composita in dB, calcolata su richiesta.
    curve_cache: [f32; MASTERING_CURVE_PTS],
}

/// Numero di punti della curva EQ composita del Mastering Assistant.
pub const MASTERING_CURVE_PTS: usize = 64;

/// Frequenza del punto `i` della curva EQ (20 Hz … 20 kHz, logaritmica).
pub fn mastering_curve_freq(i: usize) -> f32 {
    20.0 * 1000f32.powf(i as f32 / (MASTERING_CURVE_PTS - 1) as f32)
}

impl MasteringAssistant {
    pub fn new(sr: f32) -> Self {
        let mut e = MasteringAssistant {
            sr: 0.0,
            p: MasteringParams::default(),
            low: [0.0; 2],
            mid_lp: [0.0; 2],
            low_env: 0.0,
            high_env: 0.0,
            mid_env: 0.0,
            g_low: 1.0,
            g_high: 1.0,
            ls: [Bq::default(); 2],
            hs: [Bq::default(); 2],
            ceq_ls: [Bq::default(); 2],
            ceq_mid: [Bq::default(); 2],
            ceq_hs: [Bq::default(); 2],
            sat_l: 0.0,
            sat_r: 0.0,
            y_l: 0.0,
            y_r: 0.0,
            gain: 1.0,
            exc_l: 0.0,
            exc_r: 0.0,
            bands: [Bq::default(); 32],
            band_acc: [0.0; 32],
            spec: [0.0; 32],
            spec_peak: [0.0; 32],
            corr: 0.0,
            cl2: 0.0,
            cr2: 0.0,
            clr: 0.0,
            lufs_m: -70.0,
            lufs_s: -70.0,
            lufs_i: -70.0,
            ms_m: 0.0,
            ms_s: 0.0,
            ms_i: 0.0,
            loud_hist: [-70.0; 128],
            loud_pos: 0,
            hist_cnt: 0,
            curve_cache: [0.0; MASTERING_CURVE_PTS],
        };
        e.set_sample_rate(sr);
        e.configure();
        e
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(1.0);
        if (sr - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr;
        self.reset();
        self.configure();
    }

    fn configure(&mut self) {
        let sr = self.sr;
        for i in 0..2 {
            self.ls[i].low_shelf(250.0, 0.0, sr);
            self.hs[i].high_shelf(3000.0, 0.0, sr);
        }
        // Banco di analisi dello spettro: 32 passa-banda logaritmici.
        for (i, b) in self.bands.iter_mut().enumerate() {
            let f = 40.0 * (20000.0f32 / 40.0).powf(i as f32 / 31.0);
            b.bandpass(f, 1.2, sr);
        }
        self.update_eq();
        self.update_custom_eq();
    }

    /// Curva EQ composita (Auto EQ + EQ personalizzato) in dB.
    pub fn curve(&self) -> &[f32; MASTERING_CURVE_PTS] {
        &self.curve_cache
    }

    fn update_curve(&mut self) {
        let sr = self.sr;
        let ceq = self.p.custom_eq;
        for i in 0..MASTERING_CURVE_PTS {
            let f = mastering_curve_freq(i);
            let mut m = self.ls[0].magnitude(f, sr) * self.hs[0].magnitude(f, sr);
            if ceq {
                m *= self.ceq_ls[0].magnitude(f, sr)
                    * self.ceq_mid[0].magnitude(f, sr)
                    * self.ceq_hs[0].magnitude(f, sr);
            }
            self.curve_cache[i] = 20.0 * m.max(1e-6).log10();
        }
    }

    /// Configura l'EQ personalizzato a 3 bande.
    fn update_custom_eq(&mut self) {
        let sr = self.sr;
        let p = self.p;
        for i in 0..2 {
            self.ceq_ls[i].low_shelf(p.low_freq.clamp(20.0, 200.0), p.low_gain.clamp(-6.0, 6.0), sr);
            self.ceq_mid[i].peak(p.mid_freq.clamp(200.0, 8000.0), 1.0, p.mid_gain.clamp(-6.0, 6.0), sr);
            self.ceq_hs[i].high_shelf(p.high_freq.clamp(8000.0, 20000.0), p.high_gain.clamp(-6.0, 6.0), sr);
        }
    }

    /// Riscrive le shelf in base ai guadagni correnti di Auto EQ.
    fn update_eq(&mut self) {
        let sr = self.sr;
        let lo_db = 20.0 * self.g_low.max(1e-4).log10();
        let hi_db = 20.0 * self.g_high.max(1e-4).log10();
        for i in 0..2 {
            self.ls[i].low_shelf(250.0, lo_db, sr);
            self.hs[i].high_shelf(3000.0, hi_db, sr);
        }
    }

    pub fn set_params(&mut self, p: MasteringParams) {
        self.p = p;
        self.update_custom_eq();
    }

    pub fn reset(&mut self) {
        self.low = [0.0; 2];
        self.mid_lp = [0.0; 2];
        self.low_env = 0.0;
        self.high_env = 0.0;
        self.mid_env = 0.0;
        self.g_low = 1.0;
        self.g_high = 1.0;
        self.sat_l = 0.0;
        self.sat_r = 0.0;
        self.y_l = 0.0;
        self.y_r = 0.0;
        self.gain = 1.0;
        self.exc_l = 0.0;
        self.exc_r = 0.0;
        self.spec = [0.0; 32];
        self.spec_peak = [0.0; 32];
        self.band_acc = [0.0; 32];
        for b in self.bands.iter_mut() {
            b.reset();
        }
        self.corr = 0.0;
        self.cl2 = 0.0;
        self.cr2 = 0.0;
        self.clr = 0.0;
        self.ms_m = 0.0;
        self.ms_s = 0.0;
        self.ms_i = 0.0;
        self.lufs_m = -70.0;
        self.lufs_s = -70.0;
        self.lufs_i = -70.0;
        self.loud_hist = [-70.0; 128];
        self.loud_pos = 0;
        self.hist_cnt = 0;
        self.update_eq();
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let p = self.p;
        if p.bypass {
            return;
        }
        let sr = self.sr;
        let n = l.len().min(r.len());
        // Coefficienti dei rilevatori di banda (un polo ciascuno).
        let lp_low = 1.0 - (-TAU * 250.0 / sr).exp();
        let lp_mid = 1.0 - (-TAU * 3000.0 / sr).exp();
        let env_a = 1.0 - (-1.0 / (0.20 * sr)).exp();
        let gain_a = 1.0 - (-1.0 / (0.30 * sr)).exp();
        let eq_on = p.auto_eq > 0.001;
        let width = pct(p.width / 2.0); // 0 → mono, 0.5 → 100 %, 1 → 200 %
        let target_db = -14.0 + (p.loudness - 5.0) * 2.4;

        let (mut sl2, mut sr2, mut slr) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..n {
            let in_l = l[i];
            let in_r = r[i];
            sl2 += in_l * in_l;
            sr2 += in_r * in_r;
            slr += in_l * in_r;
            // Analisi dello spettro d'ingresso (banco di passa-banda).
            let mono = (in_l + in_r) * 0.5;
            for k in 0..32 {
                let y = self.bands[k].process(mono);
                self.band_acc[k] += y * y;
            }
            let mut xl = l[i];
            let mut xr = r[i];
            // Carattere.
            match p.character {
                1 => {
                    // Valvola: saturazione asimmetrica (armoniche pari).
                    let nl = soft(xl * 1.4) * 0.85 + soft(xl * 2.8) * 0.15;
                    let nr = soft(xr * 1.4) * 0.85 + soft(xr * 2.8) * 0.15;
                    xl = xl * 0.4 + nl * 0.6;
                    xr = xr * 0.4 + nr * 0.6;
                }
                2 => {
                    // Punch: enfasi dei transienti + compressione morbida.
                    self.sat_l += 0.4 * (xl - self.sat_l);
                    self.sat_r += 0.4 * (xr - self.sat_r);
                    let tl = (xl - self.sat_l).abs();
                    let tr = (xr - self.sat_r).abs();
                    xl = soft(xl * (1.0 + tl.min(1.0) * 0.3));
                    xr = soft(xr * (1.0 + tr.min(1.0) * 0.3));
                }
                3 => {
                    // Trasparente: shelf alto dolce.
                    // gestito dal filtro Auto EQ
                }
                _ => {}
            }
            // Analisi di banda (3 sonde: bassi, medi, alti).
            self.low[0] += lp_low * (xl - self.low[0]);
            self.low[1] += lp_low * (xr - self.low[1]);
            self.mid_lp[0] += lp_mid * (xl - self.mid_lp[0]);
            self.mid_lp[1] += lp_mid * (xr - self.mid_lp[1]);
            let lo_p = (self.low[0].abs() + self.low[1].abs()) * 0.5;
            let mid_p = ((self.mid_lp[0] - self.low[0]).abs() + (self.mid_lp[1] - self.low[1]).abs()) * 0.5;
            let hi_p = ((xl - self.mid_lp[0]).abs() + (xr - self.mid_lp[1]).abs()) * 0.5;
            self.low_env += env_a * (lo_p - self.low_env);
            self.high_env += env_a * (hi_p - self.high_env);
            self.mid_env += env_a * (mid_p - self.mid_env);
            // Auto EQ: avvicina i tre estremi alla media.
            if eq_on {
                let mean = (self.low_env + self.mid_env.max(1e-5) + self.high_env) / 3.0;
                let amt = pct(p.auto_eq);
                let dl = ((mean.max(1e-5) / self.low_env.max(1e-5)).clamp(0.25, 4.0)).log2() * 3.0;
                let dh = ((mean.max(1e-5) / self.high_env.max(1e-5)).clamp(0.25, 4.0)).log2() * 3.0;
                let tgl = db((dl * amt).clamp(-8.0, 8.0));
                let tgh = db((dh * amt).clamp(-8.0, 8.0));
                self.g_low += (tgl - self.g_low) * 0.001;
                self.g_high += (tgh - self.g_high) * 0.001;
            } else {
                self.g_low += (1.0 - self.g_low) * 0.01;
                self.g_high += (1.0 - self.g_high) * 0.01;
            }
            // Applica le shelf (aggiornate periodicamente).
            xl = self.ls[0].process(xl);
            xr = self.ls[1].process(xr);
            xl = self.hs[0].process(xl);
            xr = self.hs[1].process(xr);
            // EQ personalizzato (bassi, medi, alti).
            if p.custom_eq {
                xl = self.ceq_ls[0].process(xl);
                xr = self.ceq_ls[1].process(xr);
                xl = self.ceq_mid[0].process(xl);
                xr = self.ceq_mid[1].process(xr);
                xl = self.ceq_hs[0].process(xl);
                xr = self.ceq_hs[1].process(xr);
            }
            // Excite: saturazione degli acuti (solo contenuto armonico).
            if p.excite {
                self.exc_l += lp_mid * (xl - self.exc_l);
                self.exc_r += lp_mid * (xr - self.exc_r);
                let hl = xl - self.exc_l;
                let hr = xr - self.exc_r;
                xl += (soft(hl * 3.0) - hl * 3.0) * 0.5;
                xr += (soft(hr * 3.0) - hr * 3.0) * 0.5;
            }
            // Loudness: guadagno verso il target con limitazione morbida.
            let det = (xl + xr).abs() * 0.5;
            let det_db = 20.0 * det.max(1e-6).log10();
            let want = db((target_db - det_db).clamp(-12.0, 12.0));
            self.gain += (want - self.gain) * gain_a;
            xl *= self.gain;
            xr *= self.gain;
            // Compensazione di loudness: annulla il guadagno applicato.
            if p.loudness_comp {
                let c = 1.0 / self.gain.max(1e-3);
                xl *= c;
                xr *= c;
            }
            xl = soft(xl * 1.2) / 1.2;
            xr = soft(xr * 1.2) / 1.2;
            // Larghezza stereo (M/S).
            let m = (xl + xr) * 0.5;
            let s = (xl - xr) * 0.5 * (width * 2.0);
            l[i] = m + s;
            r[i] = m - s;
        }
        self.update_eq();
        // ── Analisi per i grafici ──────────────────────────────────────────
        let inv = 1.0 / n.max(1) as f32;
        for k in 0..32 {
            let rms = (self.band_acc[k] * inv).sqrt();
            let dbv = 20.0 * (rms + 1e-9).log10();
            let norm = ((dbv + 60.0) / 60.0).clamp(0.0, 1.0);
            self.spec[k] += (norm - self.spec[k]) * 0.35;
            self.spec_peak[k] = (self.spec_peak[k] - 0.004).max(self.spec[k]);
            self.band_acc[k] = 0.0;
        }
        let den = (sl2 * sr2).sqrt().max(1e-12);
        let c = (slr / den).clamp(-1.0, 1.0);
        self.corr += (c - self.corr) * 0.2;
        let ms = (sl2 + sr2) * 0.5 * inv;
        let a_m = 1.0 - (-1.0f32 / (0.4 * sr)).exp();
        let a_s = 1.0 - (-1.0f32 / (3.0 * sr)).exp();
        self.ms_m += (ms - self.ms_m) * (a_m * n as f32).min(1.0);
        self.ms_s += (ms - self.ms_s) * (a_s * n as f32).min(1.0);
        self.lufs_m = -0.691 + 10.0 * (self.ms_m + 1e-12).log10();
        self.lufs_s = -0.691 + 10.0 * (self.ms_s + 1e-12).log10();
        let a_i = 1.0 - (-1.0f32 / (10.0 * sr)).exp();
        self.ms_i += (ms - self.ms_i) * (a_i * n as f32).min(1.0);
        self.lufs_i = -0.691 + 10.0 * (self.ms_i + 1e-12).log10();
        self.hist_cnt += n;
        if self.hist_cnt >= (sr * 0.05) as usize {
            self.hist_cnt = 0;
            let n_hist = self.loud_hist.len();
            self.loud_hist[self.loud_pos] = self.lufs_m;
            self.loud_pos = (self.loud_pos + 1) % n_hist;
        }
        self.update_curve();
    }

    /// Cronologia della loudness momentanea (LUFS), dal più vecchio al più recente.
    pub fn loudness_history(&self) -> [f32; 128] {
        let n = self.loud_hist.len();
        std::array::from_fn(|i| self.loud_hist[(self.loud_pos + i) % n])
    }
}
/// L'ordine delle unità è una permutazione (in Logic si trascinano i blocchi):
/// i doppioni vengono scartati e le unità mancanti accodate.
fn unique_order<const N: usize>(o: [u8; N]) -> [u8; N] {
    let mut out = [0u8; N];
    let mut used = [false; N];
    let mut k = 0;
    for &u in o.iter() {
        let u = (u as usize).min(N - 1);
        if !used[u] {
            used[u] = true;
            out[k] = u as u8;
            k += 1;
        }
    }
    for u in 0..N {
        if !used[u] {
            out[k] = u as u8;
            k += 1;
        }
    }
    out
}
