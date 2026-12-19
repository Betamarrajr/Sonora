//! Effetti audio interni di Sonora: EQ, dinamica, misuratori e utilità (Fase 22),
//! delay (Fase 23).
//!
//! Vivono negli slot "Effetti di Sonora" delle tracce e dello Stereo Out. Il
//! runtime è `FxEffState`: per ogni slot tiene lo stato DSP della variante
//! corrente e si risincronizza con la lista `AudioFx` del progetto a ogni
//! blocco. Le letture (misuratori, spettro, apprendimento del Match EQ)
//! finiscono in atomics statici letti dall'interfaccia.

use crate::chaneq::{self, ChannelEq, Coef, EqProc};
use crate::effects::delay_designer::{DdTap, DelayDesigner, DelayDesignerParams, DD_TAPS};
use crate::effects::delays::{Echo, EchoParams, SampleDelay, SampleDelayParams, StereoDelay, StereoDelayParams};
use crate::effects::distortion::{
    Bitcrusher, BitcrusherParams, ChromaGlow, ChromaGlowParams, ClipDistortion,
    ClipDistortionParams, Distortion, Distortion2, Distortion2Params, DistortionParams, Exciter,
    ExciterParams, PhaseDistortion, PhaseDistortionParams, SubBass, SubBassParams,
};
use crate::effects::filters::{
    AutoFilter, AutoFilterParams, FuzzWah, FuzzWahParams, SpectralGate, SpectralGateParams,
};
use crate::effects::imaging::{
    BinauralParams, BinauralPost, DirectionMixer, DirectionMixerParams, StereoSpread,
    StereoSpreadParams,
};
use crate::effects::amps::{
    AmpDesigner, AmpDesignerParams, BassAmpDesigner, BassAmpDesignerParams,
    BASS_GRAPHIC_BANDS,
};
pub use crate::effects::pedals::{BOARD_MIXER, BOARD_SPLITTER, PEDALBOARD_SLOTS};
use crate::effects::pedals::{BoardItem, Pedalboard, StompEngine, PEDALS};
use crate::effects::multifx::{
    BeatBreaker, BeatBreakerParams, MASTERING_CURVE_PTS, MasteringAssistant, MasteringParams,
    PhatFx, PhatFxParams, RemixFx, RemixFxParams, StepFx, StepFxParams, STEPFX_MAX_STEPS,
    STEPFX_TARGETS,
};
use crate::effects::legacy::{
    AverB, AverBParams, LegacyBassAmp, LegacyBassAmpParams, LegacyDeEsser, LegacyDeEsserParams,
    LegacyDenoiser, LegacyDenoiserParams, LegacyDjEq, LegacyDjEqParams, LegacyDucker,
    LegacyDuckerParams, LegacyFatEq, LegacyFatEqParams, LegacyGroove, LegacyGrooveParams,
    LegacyGuitarAmp, LegacyGuitarAmpParams, LegacySilverEq, LegacySilverEqParams, LegacySingleEq,
    LegacySingleEqParams, LegacySpeech, LegacySpeechParams, FAT_BANDS,
};
use crate::effects::vocoder::{
    EvocAnalysis, EvocFilterbank, EvocFilterbankParams, EvocTrackOsc, EvocTrackOscParams, MAX_BANDS,
};
use crate::effects::modulation::{
    Chorus, ChorusParams, Ensemble, EnsembleParams, Flanger, FlangerParams, Microphaser,
    MicrophaserParams, ModDelay, ModDelayParams, Phaser, PhaserParams, Ringshifter,
    RingshifterParams, Rotor, RotorParams, Scanner, ScannerParams, Spreader, SpreaderParams,
    Tremolo, TremoloParams,
};
use crate::effects::pitch::{
    PitchCorrection, PitchCorrectionParams, PitchShifter, PitchShifterParams, VocalTransformer,
    VocalTransformerParams,
};
use crate::effects::reverb::{
    ChromaExt, ChromaVerb, ChromaVerbParams, EnVerb, EnVerbParams, Quantec, QuantecExt, QuantecParams, SilverVerb,
    SilverVerbParams, SpaceDesigner, SpaceDesignerParams,
};
pub use crate::effects::reverb::load_ir_wav;
use crate::effects::tape::{TapeDelay, TapeDelayParams};
use crate::lang::tx;
use crate::mix::BuiltinParam;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};

// ── Letture condivise (thread audio → interfaccia) ──────────────────────────

/// Numero massimo di slot "Effetti di Sonora" per canale.
pub const MAX_FX_SLOTS: usize = 8;
/// Bande dello spettro (40 Hz … 20 kHz, logaritmiche).
pub const SPEC_BANDS: usize = 32;

/// Due banchi di letture: tracce (0–63) e istanze destre degli slot Dual mono (64–127).
const N_SLOT: usize = 128 * MAX_FX_SLOTS;
/// Offset dell'indice traccia per le letture dell'istanza destra di uno slot Dual mono.
pub const TI_DUAL_R: usize = 64;

/// Indici dentro la striscia di letture di `FX_READ`.
pub const R_PEAK_L: usize = 0;
pub const R_PEAK_R: usize = 1;
pub const R_RMS_L: usize = 2;
pub const R_RMS_R: usize = 3;
pub const R_CORR: usize = 4;
pub const R_CENTS: usize = 5;
pub const R_TUNE_LVL: usize = 6;
pub const R_BPM: usize = 7;
pub const R_LUFS_M: usize = 8;
pub const R_LUFS_S: usize = 9;
pub const R_LUFS_I: usize = 10;
pub const R_GR: usize = 11;
/// Nota più vicina rilevata dall'accordatore (numero MIDI, 69 = La4).
pub const R_KEYNOTE: usize = 12;
/// Peak hold del Level Meter (dB).
pub const R_HOLD_L: usize = 13;
pub const R_HOLD_R: usize = 14;
/// Loudness Range misurato (LU).
pub const R_LRA: usize = 15;
/// LED del BPM Counter: 1 = misurazione in corso.
pub const R_BPM_LED: usize = 16;
/// True peak (interpolato) del Level Meter.
pub const R_TP_L: usize = 17;
pub const R_TP_R: usize = 18;
pub const READ_WORDS: usize = 19;

static FX_READ: [AtomicU32; N_SLOT * READ_WORDS] =
    [const { AtomicU32::new(0) }; N_SLOT * READ_WORDS];
static FX_SPEC: [AtomicU32; N_SLOT * SPEC_BANDS] =
    [const { AtomicU32::new(0) }; N_SLOT * SPEC_BANDS];
/// Bande dell'Analyzer del Channel EQ.
pub const EQ_AN_BANDS: usize = 240;
static FX_EQAN: [AtomicU32; N_SLOT * EQ_AN_BANDS] = [const { AtomicU32::new(0) }; N_SLOT * EQ_AN_BANDS];
/// Curve apprese dal Match EQ: 8 bande sorgente + 8 riferimento (dB).
static FX_LEARN: [AtomicU32; N_SLOT * 16] = [const { AtomicU32::new(0) }; N_SLOT * 16];
/// Comandi dell'Action menu del Match EQ: bit 0 azzera la sorgente, bit 1 il riferimento.
static FX_LEARN_CMD: [AtomicU32; N_SLOT] = [const { AtomicU32::new(0) }; N_SLOT];
/// Comandi dei misuratori: bit 0 Level Meter, 1 Loudness, 2 BPM, 3 Correlation.
static FX_METER_CMD: [AtomicU32; N_SLOT] = [const { AtomicU32::new(0) }; N_SLOT];
/// Traccia del goniometro: 64 punti L/R per slot.
pub const TRACE_PTS: usize = 64;
static FX_TRACE: [AtomicU32; N_SLOT * TRACE_PTS * 2] =
    [const { AtomicU32::new(0) }; N_SLOT * TRACE_PTS * 2];
/// Curva EQ composita del Mastering Assistant (dB per punto).
static FX_CURVE: [AtomicU32; N_SLOT * MASTERING_CURVE_PTS] =
    [const { AtomicU32::new(0) }; N_SLOT * MASTERING_CURVE_PTS];
/// Tempo del progetto (BPM × 1000) per gli effetti sincronizzati (Tape Delay).
static FX_BPM: AtomicU32 = AtomicU32::new(120_000);

/// Aggiorna il tempo del progetto letto dagli effetti sincronizzati.
pub fn set_bpm(v: f64) {
    FX_BPM.store((v.clamp(1.0, 999.0) * 1000.0) as u32, Ordering::Relaxed);
}

/// Tempo del progetto corrente in BPM.
pub fn bpm() -> f32 {
    FX_BPM.load(Ordering::Relaxed) as f32 / 1000.0
}

#[inline]
fn rdi(ti: usize, si: usize, w: usize) -> usize {
    (ti.min(127) * MAX_FX_SLOTS + si) * READ_WORDS + w
}

#[inline]
fn spi(ti: usize, si: usize) -> usize {
    (ti.min(127) * MAX_FX_SLOTS + si) * SPEC_BANDS
}

#[inline]
fn wr(ti: usize, si: usize, w: usize, v: f32) {
    FX_READ[rdi(ti, si, w)].store(v.to_bits(), Ordering::Relaxed);
}

#[inline]
fn wr_spec(ti: usize, si: usize, band: usize, v: f32) {
    FX_SPEC[spi(ti, si) + band].store(v.to_bits(), Ordering::Relaxed);
}

/// Legge una parola di misura dello slot (`ti` = indice traccia, `si` = slot).
pub fn fx_read(ti: usize, si: usize, w: usize) -> f32 {
    f32::from_bits(FX_READ[rdi(ti, si, w)].load(Ordering::Relaxed))
}

/// Spettro (dB) dello slot.
pub fn fx_spec(ti: usize, si: usize) -> [f32; SPEC_BANDS] {
    let b = spi(ti, si);
    std::array::from_fn(|i| f32::from_bits(FX_SPEC[b + i].load(Ordering::Relaxed)))
}

/// Analyzer del Channel EQ: `EQ_AN_BANDS` bande logaritmiche 20 Hz–20 kHz, in dB (0 dB = sinusoide
/// a fondo scala), per slot.
pub fn fx_eq_analyzer(ti: usize, si: usize) -> Vec<f32> {
    let b = (ti.min(127) * MAX_FX_SLOTS + si) * EQ_AN_BANDS;
    (0..EQ_AN_BANDS).map(|i| f32::from_bits(FX_EQAN[b + i].load(Ordering::Relaxed))).collect()
}

/// Curve del Match EQ: (sorgente, riferimento) in dB sulle 8 bande.
pub fn fx_learn(ti: usize, si: usize) -> ([f32; 8], [f32; 8]) {
    let b = (ti.min(127) * MAX_FX_SLOTS + si) * 16;
    let rd = |i: usize| f32::from_bits(FX_LEARN[b + i].load(Ordering::Relaxed));
    (std::array::from_fn(rd), std::array::from_fn(|i| rd(8 + i)))
}

/// Curva EQ composita del Mastering Assistant, in dB per punto (20 Hz–20 kHz).
pub fn fx_curve(ti: usize, si: usize) -> [f32; MASTERING_CURVE_PTS] {
    let b = (ti.min(127) * MAX_FX_SLOTS + si) * MASTERING_CURVE_PTS;
    std::array::from_fn(|i| f32::from_bits(FX_CURVE[b + i].load(Ordering::Relaxed)))
}

#[inline]
fn wr_curve(ti: usize, si: usize, i: usize, v: f32) {
    let b = (ti.min(127) * MAX_FX_SLOTS + si) * MASTERING_CURVE_PTS;
    FX_CURVE[b + i].store(v.to_bits(), Ordering::Relaxed);
}

/// Azzera le letture (a Start).
pub fn fx_reset_readings() {
    FX_READ.iter().for_each(|a| a.store(0, Ordering::Relaxed));
    FX_SPEC.iter().for_each(|a| a.store(0, Ordering::Relaxed));
    FX_LEARN.iter().for_each(|a| a.store(0, Ordering::Relaxed));
    FX_LEARN_CMD.iter().for_each(|a| a.store(0, Ordering::Relaxed));
    FX_METER_CMD.iter().for_each(|a| a.store(0, Ordering::Relaxed));
    FX_TRACE.iter().for_each(|a| a.store(0, Ordering::Relaxed));
    FX_CURVE.iter().for_each(|a| a.store(0, Ordering::Relaxed));
}

/// Azzera lo spettro appreso del Match EQ (src: 0 sorgente, 1 riferimento).
pub fn fx_learn_clear(ti: usize, si: usize, src: usize) {
    // Anche all'istanza destra di uno slot Dual mono.
    for t in [ti, ti + TI_DUAL_R].into_iter().filter(|t| *t == ti || ti < TI_DUAL_R) {
        let i = t.min(127) * MAX_FX_SLOTS + si;
        FX_LEARN_CMD[i].fetch_or(1 << src.min(1), Ordering::Relaxed);
    }
}

/// Scrive una curva appresa del Match EQ (usata da Incolla).
pub fn fx_learn_set(ti: usize, si: usize, src: usize, k: usize, v: f32) {
    wr_learn(ti, si, src.min(1), k, v);
}

/// Azzera un misuratore (bit 0 Level Meter, 1 Loudness, 2 BPM, 3 Correlation).
pub fn fx_meter_reset(ti: usize, si: usize, bit: u32) {
    // Anche all'istanza destra di uno slot Dual mono.
    for t in [ti, ti + TI_DUAL_R].into_iter().filter(|t| *t == ti || ti < TI_DUAL_R) {
        let i = t.min(127) * MAX_FX_SLOTS + si;
        FX_METER_CMD[i].fetch_or(1 << bit.min(31), Ordering::Relaxed);
    }
}

/// Traccia del goniometro (coppie L/R) dell'ultimo blocco.
pub fn fx_trace(ti: usize, si: usize) -> [(f32, f32); TRACE_PTS] {
    let b = (ti.min(127) * MAX_FX_SLOTS + si) * TRACE_PTS * 2;
    let rd = |i: usize| f32::from_bits(FX_TRACE[b + i].load(Ordering::Relaxed));
    std::array::from_fn(|k| (rd(k * 2), rd(k * 2 + 1)))
}

fn wr_trace(ti: usize, si: usize, k: usize, l: f32, r: f32) {
    let b = (ti.min(127) * MAX_FX_SLOTS + si) * TRACE_PTS * 2;
    FX_TRACE[b + k * 2].store(l.to_bits(), Ordering::Relaxed);
    FX_TRACE[b + k * 2 + 1].store(r.to_bits(), Ordering::Relaxed);
}

// ── Basi DSP ────────────────────────────────────────────────────────────────

#[inline]
fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[inline]
fn lin_to_db(l: f32) -> f32 {
    20.0 * l.max(1e-9).log10()
}

/// Coefficienti RBJ completi: 0 passa-basso, 1 passa-alto, 2 passa-banda
/// (guadagno unitario), 3 shelf basso, 4 shelf alto, 5 campana.
fn rbj(kind: u8, freq: f32, gain_db: f32, q: f32, sr: f32) -> Coef {
    let w0 = (std::f32::consts::TAU * freq.clamp(5.0, sr * 0.49) / sr).min(3.10);
    let cs = w0.cos();
    let sn = w0.sin();
    let alpha = sn / (2.0 * q.max(0.05));
    let (b0, b1, b2, a0, a1, a2);
    match kind {
        0 => {
            b0 = (1.0 - cs) * 0.5;
            b1 = 1.0 - cs;
            b2 = b0;
            a0 = 1.0 + alpha;
            a1 = -2.0 * cs;
            a2 = 1.0 - alpha;
        }
        1 => {
            b0 = (1.0 + cs) * 0.5;
            b1 = -(1.0 + cs);
            b2 = b0;
            a0 = 1.0 + alpha;
            a1 = -2.0 * cs;
            a2 = 1.0 - alpha;
        }
        2 => {
            b0 = alpha;
            b1 = 0.0;
            b2 = -alpha;
            a0 = 1.0 + alpha;
            a1 = -2.0 * cs;
            a2 = 1.0 - alpha;
        }
        3 => {
            let a = 10f32.powf(gain_db / 40.0);
            let sq = 2.0 * a.sqrt() * alpha;
            b0 = a * ((a + 1.0) - (a - 1.0) * cs + sq);
            b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cs);
            b2 = a * ((a + 1.0) - (a - 1.0) * cs - sq);
            a0 = (a + 1.0) + (a - 1.0) * cs + sq;
            a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cs);
            a2 = (a + 1.0) + (a - 1.0) * cs - sq;
        }
        4 => {
            let a = 10f32.powf(gain_db / 40.0);
            let sq = 2.0 * a.sqrt() * alpha;
            b0 = a * ((a + 1.0) + (a - 1.0) * cs + sq);
            b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cs);
            b2 = a * ((a + 1.0) + (a - 1.0) * cs - sq);
            a0 = (a + 1.0) - (a - 1.0) * cs + sq;
            a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cs);
            a2 = (a + 1.0) - (a - 1.0) * cs - sq;
        }
        _ => {
            let a = 10f32.powf(gain_db / 40.0);
            b0 = 1.0 + alpha * a;
            b1 = -2.0 * cs;
            b2 = 1.0 - alpha * a;
            a0 = 1.0 + alpha / a;
            a1 = -2.0 * cs;
            a2 = 1.0 - alpha / a;
        }
    }
    Coef { b: [b0 / a0, b1 / a0, b2 / a0], a: [a1 / a0, a2 / a0] }
}

/// Catena di biquad DF1 trasposta da `Coef` (filtri a cascata).
#[derive(Clone, Default)]
struct BqChain {
    coefs: Vec<Coef>,
    z: Vec<[f32; 2]>,
}

impl BqChain {
    fn set(&mut self, coefs: Vec<Coef>) {
        // Lo stato si conserva se la struttura non cambia: azzerarlo a ogni
        // nuovo coefficiente (manopola, automazione) faceva un clic.
        if self.z.len() != coefs.len() {
            self.z = vec![[0.0; 2]; coefs.len()];
        }
        self.coefs = coefs;
    }
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let mut y = x;
        for i in 0..self.coefs.len() {
            let c = self.coefs[i];
            let o = c.b[0] * y + self.z[i][0];
            self.z[i][0] = c.b[1] * y - c.a[0] * o + self.z[i][1];
            self.z[i][1] = c.b[2] * y - c.a[1] * o;
            y = o;
        }
        y
    }
}

/// FFT radix-2 complessa, in place.
pub struct Fft {
    n: usize,
    rev: Vec<u32>,
    tw_re: Vec<f32>,
    tw_im: Vec<f32>,
}

impl Fft {
    pub fn new(n: usize) -> Self {
        assert!(n.is_power_of_two());
        let stages = n.trailing_zeros() as usize;
        let mut rev = Vec::with_capacity(n);
        for i in 0..n {
            let mut r = 0u32;
            for s in 0..stages {
                r |= (((i >> s) & 1) << (stages - 1 - s)) as u32;
            }
            rev.push(r);
        }
        let half = n / 2;
        let mut tw_re = Vec::with_capacity(half);
        let mut tw_im = Vec::with_capacity(half);
        for k in 0..half {
            let a = -std::f32::consts::TAU * k as f32 / n as f32;
            tw_re.push(a.cos());
            tw_im.push(a.sin());
        }
        Fft { n, rev, tw_re, tw_im }
    }

    pub fn forward(&self, re: &mut [f32], im: &mut [f32]) {
        self.run(re, im, false);
    }

    /// Trasformata inversa (scalata 1/n).
    pub fn inverse(&self, re: &mut [f32], im: &mut [f32]) {
        self.run(re, im, true);
    }

    fn run(&self, re: &mut [f32], im: &mut [f32], inv: bool) {
        let n = self.n;
        for i in 0..n {
            let j = self.rev[i] as usize;
            if j > i {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..half {
                    let tw = k * step;
                    let (wr, mut wi) = (self.tw_re[tw], self.tw_im[tw]);
                    if inv {
                        wi = -wi;
                    }
                    let i0 = start + k;
                    let i1 = i0 + half;
                    let tr = re[i1] * wr - im[i1] * wi;
                    let ti = re[i1] * wi + im[i1] * wr;
                    re[i1] = re[i0] - tr;
                    im[i1] = im[i0] - ti;
                    re[i0] += tr;
                    im[i0] += ti;
                }
            }
            len *= 2;
        }
        if inv {
            let s = 1.0 / n as f32;
            re.iter_mut().for_each(|v| *v *= s);
            im.iter_mut().for_each(|v| *v *= s);
        }
    }
}

// ── Default dei campi ───────────────────────────────────────────────────────

fn d_freqs() -> [f32; 8] { [40.0, 80.0, 160.0, 320.0, 640.0, 1280.0, 2560.0, 5120.0] }
fn d_qs() -> [f32; 8] { [1.0; 8] }
/// Profilo Match EQ non ancora appreso: silenzio su tutte le bande.
fn d_learn() -> [f32; 8] { [-96.0; 8] }
fn d_xover() -> [f32; 3] { [200.0, 1000.0, 6000.0] }
fn d1f() -> f32 { 1.0 }
fn d2f() -> f32 { 2.0 }
fn d3f() -> f32 { 3.0 }
fn d4f() -> f32 { 4.0 }
fn d2u() -> u8 { 2 }
fn d1u() -> u8 { 1 }
fn is_zero_u32(v: &u32) -> bool { *v == 0 }
fn d3u() -> u8 { 3 }
fn d6u() -> u8 { 6 }
fn dd_taps() -> [DdTap; DD_TAPS] { DelayDesignerParams::default().taps }
fn d12u() -> u8 { 12 }
fn d30f() -> f32 { 30.0 }
fn d_tape_sync() -> f32 { 0.25 }
fn d60f() -> f32 { 60.0 }
fn dm20() -> f32 { -20.0 }
fn dm23() -> f32 { -23.0 }
fn d1000() -> f32 { 1000.0 }
fn d100hz() -> f32 { 100.0 }
fn d10ms() -> f32 { 10.0 }
fn d120ms() -> f32 { 120.0 }
fn d1ms() -> f32 { 1.0 }
fn d100ms() -> f32 { 100.0 }
fn d5ms() -> f32 { 5.0 }
fn d2_5ms() -> f32 { 2.5 }
fn d150ms() -> f32 { 150.0 }
fn d6db() -> f32 { 6.0 }
fn d100() -> f32 { 100.0 }
fn d50f() -> f32 { 50.0 }
fn d200hz() -> f32 { 200.0 }
fn d12f() -> f32 { 12.0 }
fn d20ms() -> f32 { 20.0 }
fn d1500ms() -> f32 { 1500.0 }
fn d0_707() -> f32 { 0.707 }
fn d0_7() -> f32 { 0.7 }
fn dtrue() -> bool { true }
fn dm18() -> f32 { -18.0 }
fn dm12() -> f32 { -12.0 }
fn dm60() -> f32 { -60.0 }
fn dm50() -> f32 { -50.0 }
fn dm24() -> f32 { -24.0 }
fn dm30() -> f32 { -30.0 }
fn dm0_2() -> f32 { -0.2 }
fn d60hz() -> f32 { 60.0 }
fn d6500hz() -> f32 { 6500.0 }
fn d12000hz() -> f32 { 12000.0 }
fn d20hz() -> f32 { 20.0 }
fn d20000hz() -> f32 { 20000.0 }
fn d50hz() -> f32 { 50.0 }
fn d500hz() -> f32 { 500.0 }
fn d700hz() -> f32 { 700.0 }
fn d3000hz() -> f32 { 3000.0 }
fn d5000hz() -> f32 { 5000.0 }
fn d10000hz() -> f32 { 10000.0 }
fn d440hz() -> f32 { 440.0 }
fn d1200hz() -> f32 { 1200.0 }
fn d130hz() -> f32 { 130.0 }
fn d500ms() -> f32 { 500.0 }
fn d0_5() -> f32 { 0.5 }
fn d07f() -> f32 { 0.7 }
fn d10f() -> f32 { 10.0 }
fn d20f() -> f32 { 20.0 }
fn d80f() -> f32 { 80.0 }
fn d200f() -> f32 { 200.0 }
fn d300f() -> f32 { 300.0 }
fn d500f() -> f32 { 500.0 }
fn d1000f() -> f32 { 1000.0 }
fn d3000f() -> f32 { 3000.0 }
fn d6000f() -> f32 { 6000.0 }
fn d8000f() -> f32 { 8000.0 }
fn d10000f() -> f32 { 10000.0 }
fn d12000f() -> f32 { 12000.0 }
fn d20000f() -> f32 { 20000.0 }
fn d1_2() -> f32 { 1.2 }
fn d1_1() -> f32 { 1.1 }
fn d1_4() -> f32 { 1.4 }
fn d6f() -> f32 { 6.0 }
fn d0_9() -> f32 { 0.9 }
fn d0_6() -> f32 { 0.6 }
fn d0_3() -> f32 { 0.3 }
fn d40f() -> f32 { 40.0 }
fn d90f() -> f32 { 90.0 }
fn d4u() -> u8 { 4 }
fn d24f() -> f32 { 24.0 }
fn d120f() -> f32 { 120.0 }
fn d4000f() -> f32 { 4000.0 }
fn d2000f() -> f32 { 2000.0 }
fn d5f() -> f32 { 5.0 }
fn d10u() -> u8 { 10 }
fn d8u() -> u8 { 8 }
fn d700f() -> f32 { 700.0 }
fn d100f() -> f32 { 100.0 }
fn dmm60f() -> f32 { -60.0 }
fn dmm40f() -> f32 { -40.0 }
fn dmm20f() -> f32 { -20.0 }
fn d_fat_true() -> [bool; FAT_BANDS] { [true; FAT_BANDS] }
fn d_fat_gain() -> [f32; FAT_BANDS] { [0.0; FAT_BANDS] }
fn d_fat_freq() -> [f32; FAT_BANDS] { [60.0, 250.0, 1000.0, 4000.0, 12000.0] }
fn d_fat_q() -> [f32; FAT_BANDS] { [0.71; FAT_BANDS] }
fn d_fat_type() -> [u8; FAT_BANDS] { [1, 0, 0, 0, 0] }
fn d250f() -> f32 { 250.0 }
fn d_bass_graphic() -> [f32; BASS_GRAPHIC_BANDS] { [0.0; BASS_GRAPHIC_BANDS] }
fn d_bands20() -> [f32; MAX_BANDS] { [100.0; MAX_BANDS] }

// ── Tipi degli effetti ──────────────────────────────────────────────────────

pub const K_CHANNEL_EQ: u8 = 0;
pub const K_LINEAR_PHASE_EQ: u8 = 1;
pub const K_MATCH_EQ: u8 = 2;
pub const K_SINGLE_BAND_EQ: u8 = 3;
pub const K_VINTAGE_EQ: u8 = 4;
pub const K_COMPRESSOR: u8 = 5;
pub const K_LIMITER: u8 = 6;
pub const K_ADAPTIVE_LIMITER: u8 = 7;
pub const K_MULTIPRESSOR: u8 = 8;
pub const K_NOISE_GATE: u8 = 9;
pub const K_EXPANDER: u8 = 10;
pub const K_ENVELOPER: u8 = 11;
pub const K_DEESSER: u8 = 12;
pub const K_LEVEL_METER: u8 = 13;
pub const K_LOUDNESS_METER: u8 = 14;
pub const K_MULTI_METER: u8 = 15;
pub const K_CORRELATION: u8 = 16;
pub const K_BPM_COUNTER: u8 = 17;
pub const K_TUNER: u8 = 18;
pub const K_GAIN: u8 = 19;
pub const K_IO: u8 = 20;
pub const K_TEST_OSC: u8 = 21;
pub const K_DOWN_MIXER: u8 = 22;
pub const K_TAPE_DELAY: u8 = 23;
pub const K_ECHO: u8 = 24;
pub const K_SAMPLE_DELAY: u8 = 25;
pub const K_STEREO_DELAY: u8 = 26;
pub const K_DELAY_DESIGNER: u8 = 27;
pub const K_CHROMAVERB: u8 = 28;
pub const K_ENVERB: u8 = 29;
pub const K_QUANTEC: u8 = 30;
pub const K_SILVERVERB: u8 = 31;
pub const K_SPACE_DESIGNER: u8 = 32; 
pub const K_CHORUS: u8 = 33;         
pub const K_ENSEMBLE: u8 = 34;       
pub const K_FLANGER: u8 = 35;        
pub const K_MICROPHASER: u8 = 36;    
pub const K_MODULATION_DELAY: u8 = 37;
pub const K_PHASER: u8 = 38;         
pub const K_RINGSHIFTER: u8 = 39;    
pub const K_ROTOR_CABINET: u8 = 40;  
pub const K_SCANNER_VIBRATO: u8 = 41;
pub const K_SPREADER: u8 = 42;       
pub const K_TREMOLO: u8 = 43;        
pub const K_PITCH_CORRECTION: u8 = 44;
pub const K_PITCH_SHIFTER: u8 = 45;
pub const K_VOCAL_TRANSFORMER: u8 = 46;
// ── Distorsioni (Fase 24) ──
pub const K_BITCRUSHER: u8 = 47;
pub const K_CHROMAGLOW: u8 = 48;
pub const K_CLIP_DISTORTION: u8 = 49;
pub const K_DISTORTION: u8 = 50;
pub const K_DISTORTION_II: u8 = 51;
pub const K_OVERDRIVE: u8 = 52;
pub const K_PHASE_DISTORTION: u8 = 53;
// ── Specializzati (Fase 24) ──
pub const K_EXCITER: u8 = 54;
pub const K_SUBBASS: u8 = 55;
// ── Filtri (Fase 24) ──
pub const K_AUTO_FILTER: u8 = 56;
pub const K_FUZZ_WAH: u8 = 57;
pub const K_SPECTRAL_GATE: u8 = 58;
pub const K_EVOC_FILTERBANK: u8 = 59;
pub const K_EVOC_TRACK_OSC: u8 = 60;
// ── Imaging (Fase 24) ──
pub const K_BINAURAL_POST: u8 = 61;
pub const K_DIRECTION_MIXER: u8 = 62;
pub const K_STEREO_SPREAD: u8 = 63;
// ── Legacy (Fase 24) ──
pub const K_LEGACY_AVERB: u8 = 64;
pub const K_LEGACY_BASS_AMP: u8 = 65;
pub const K_LEGACY_DEESSER: u8 = 66;
pub const K_LEGACY_DENOISER: u8 = 67;
pub const K_LEGACY_DUCKER: u8 = 68;
pub const K_LEGACY_DJ_EQ: u8 = 69;
pub const K_LEGACY_FAT_EQ: u8 = 70;
pub const K_LEGACY_SINGLE_EQ: u8 = 71;
pub const K_LEGACY_SILVER_EQ: u8 = 72;
pub const K_LEGACY_GROOVE: u8 = 73;
pub const K_LEGACY_GUITAR_AMP: u8 = 74;
pub const K_LEGACY_SPEECH: u8 = 75;
// ── Amplificatori (Fase 24) ──
pub const K_AMP_DESIGNER: u8 = 76;
pub const K_BASS_AMP_DESIGNER: u8 = 77;
// ── Stompbox e Pedalboard (Fase 24) ──
pub const K_STOMP_BASE: u8 = 78;
pub const K_STOMP_LAST: u8 = K_STOMP_BASE + PEDALS as u8 - 1;
pub const K_PEDALBOARD: u8 = K_STOMP_LAST + 1;
// ── Multi-effetti e Mastering Assistant (Fase 24) ──
pub const K_PHAT_FX: u8 = K_PEDALBOARD + 1;
pub const K_REMIX_FX: u8 = K_PHAT_FX + 1;
pub const K_STEP_FX: u8 = K_REMIX_FX + 1;
pub const K_BEAT_BREAKER: u8 = K_STEP_FX + 1;
pub const K_MASTERING: u8 = K_BEAT_BREAKER + 1;
/// Vintage EQ: in Logic sono tre plug-in distinti (Console = `K_VINTAGE_EQ`).
/// Restano un'unica variante `AudioFx::VintageEq`: il tipo si ricava dal modello,
/// così i progetti salvati con il plug-in unico si riaprono come il plug-in giusto.
pub const K_VINTAGE_GRAPHIC_EQ: u8 = K_MASTERING + 1;
pub const K_VINTAGE_TUBE_EQ: u8 = K_VINTAGE_GRAPHIC_EQ + 1;
pub const KINDS: u8 = K_VINTAGE_TUBE_EQ + 1;

/// Indici globali (tabella completa `VINTAGE_PARAMS`) dei parametri di ciascun
/// plug-in Vintage: i quattro comuni (Drive, Output Model, Phase, Volume) e i propri.
fn vintage_map(kind: u8) -> &'static [usize] {
    const C: [usize; 15] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    const G: [usize; 16] = [1, 2, 3, 4, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27];
    const T: [usize; 20] = [1, 2, 3, 4, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43];
    match kind {
        K_VINTAGE_GRAPHIC_EQ => &G,
        K_VINTAGE_TUBE_EQ => &T,
        _ => &C,
    }
}

fn vintage_table(kind: u8) -> &'static [BuiltinParam] {
    use std::sync::OnceLock;
    static TABS: OnceLock<[Vec<BuiltinParam>; 3]> = OnceLock::new();
    let t = TABS.get_or_init(|| {
        let mk = |k: u8| vintage_map(k).iter().map(|&g| VINTAGE_PARAMS[g]).collect::<Vec<_>>();
        [mk(K_VINTAGE_EQ), mk(K_VINTAGE_GRAPHIC_EQ), mk(K_VINTAGE_TUBE_EQ)]
    });
    match kind {
        K_VINTAGE_GRAPHIC_EQ => &t[1],
        K_VINTAGE_TUBE_EQ => &t[2],
        _ => &t[0],
    }
}

/// Banda del Multipressor: dinamica indipendente.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MpBand {
    /// Espansione verso il basso attiva (l'equivalente del vecchio `up`).
    #[serde(default, alias = "up")]
    pub exp_on: bool,
    #[serde(default = "dm24")]
    pub thr_db: f32,
    #[serde(default = "d2f")]
    pub ratio: f32,
    #[serde(default)]
    pub out_db: f32,
    #[serde(default = "dtrue")]
    pub enabled: bool,
    #[serde(default)]
    pub bypass: bool,
    #[serde(default)]
    pub solo: bool,
    #[serde(default = "dm50")]
    pub exp_thr_db: f32,
    #[serde(default = "d2f")]
    pub exp_ratio: f32,
    #[serde(default = "d12f")]
    pub exp_reduction_db: f32,
    #[serde(default = "d10ms")]
    pub attack_ms: f32,
    #[serde(default = "d120ms")]
    pub release_ms: f32,
    /// Costante del rilevatore: piccola = Peak, grande = RMS (ms).
    #[serde(default = "d10ms")]
    pub detector_ms: f32,
}

impl Default for MpBand {
    fn default() -> Self {
        MpBand {
            exp_on: false,
            thr_db: -24.0,
            ratio: 2.0,
            out_db: 0.0,
            enabled: true,
            bypass: false,
            solo: false,
            exp_thr_db: -50.0,
            exp_ratio: 2.0,
            exp_reduction_db: 12.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            detector_ms: 10.0,
        }
    }
}

/// Effetto audio interno in uno slot (equivalente dei plug-in di Logic).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AudioFx {
    // ── EQ ──
    ChannelEq {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        eq: ChannelEq,
    },
    LinearPhaseEq {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        eq: ChannelEq,
    },
    MatchEq {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d_freqs")]
        freqs: [f32; 8],
        #[serde(default)]
        gains: [f32; 8],
        #[serde(default = "d_qs")]
        qs: [f32; 8],
        /// Apprendimento: 0 spento, 1 sorgente, 2 riferimento.
        #[serde(default)]
        learn: u8,
        #[serde(default = "d1f")]
        smoothing: f32,
        #[serde(default)]
        trim_db: f32,
        /// Curva EQ inserita (pulsante Match).
        #[serde(default)]
        match_on: bool,
        /// Percentuale di applicazione della curva (−100…200; negativa = inverte).
        #[serde(default = "d100")]
        apply: f32,
        /// 0 fase minima, 1 lineare, 2 minima a latenza zero.
        #[serde(default)]
        phase: u8,
        /// Ease-In: la curva sale da 0 dB tra le due frequenze.
        #[serde(default)]
        ease_in_on: bool,
        #[serde(default = "d20hz")]
        ease_in_lo: f32,
        #[serde(default = "d200hz")]
        ease_in_hi: f32,
        /// Ease-Out: la curva scende a 0 dB tra le due frequenze.
        #[serde(default)]
        ease_out_on: bool,
        #[serde(default = "d5000hz")]
        ease_out_lo: f32,
        #[serde(default = "d20000hz")]
        ease_out_hi: f32,
        #[serde(default)]
        limit_boost_on: bool,
        #[serde(default = "d6db")]
        limit_boost_db: f32,
        #[serde(default)]
        limit_cut_on: bool,
        #[serde(default = "d6db")]
        limit_cut_db: f32,
        /// Profilo appreso: sorgente e riferimento (dB sulle 8 bande). Salvato
        /// nel progetto per non dover ri-apprendere alla riapertura.
        #[serde(default = "d_learn")]
        learn_src: [f32; 8],
        #[serde(default = "d_learn")]
        learn_ref: [f32; 8],
    },
    SingleBandEq {
        #[serde(default)]
        enabled: bool,
        /// 0 taglio bassi, 1 shelf bassi, 2 campana, 3 shelf alti, 4 taglio alti.
        #[serde(default = "d2u")]
        kind: u8,
        #[serde(default = "d1000")]
        freq: f32,
        #[serde(default = "d3f")]
        gain_db: f32,
        #[serde(default = "d1f")]
        q: f32,
    },
    VintageEq {
        #[serde(default)]
        enabled: bool,
        /// 0 Console, 1 Graphic, 2 Tube.
        #[serde(default)]
        model: u8,
        /// Saturazione dello stadio d'uscita (0…24 dB).
        #[serde(default)]
        drive_db: f32,
        /// Stadio d'uscita scelto: 0 Smooth, 1 Punchy, 2 Silky.
        #[serde(default)]
        out_model: u8,
        /// 0 fase naturale, 1 fase lineare.
        #[serde(default)]
        linear_phase: bool,
        /// Volume generale in dB.
        #[serde(default)]
        volume_db: f32,

        // --- Console ---
        #[serde(default = "d1f")]
        c_eq_on: f32,
        #[serde(default)]
        c_lowcut_on: bool,
        #[serde(default = "d50hz")]
        c_lowcut_hz: f32,
        #[serde(default = "d1f")]
        c_low_on: f32,
        #[serde(default)]
        c_low_gain: f32,
        #[serde(default = "d60hz")]
        c_low_hz: f32,
        #[serde(default = "d1f")]
        c_mid_on: f32,
        #[serde(default)]
        c_mid_gain: f32,
        #[serde(default = "d700hz")]
        c_mid_hz: f32,
        #[serde(default = "d1f")]
        c_high_on: f32,
        #[serde(default)]
        c_high_gain: f32,

        // --- Graphic ---
        #[serde(default = "d1f")]
        g_eq_on: f32,
        /// Accordatura di tutte le bande in semitoni (−12…+12).
        #[serde(default)]
        g_tune: f32,
        #[serde(default)]
        g_bands: [f32; 10],

        // --- Tube ---
        #[serde(default = "d1f")]
        t_up_on: f32,
        #[serde(default)]
        t_low_boost: f32,
        #[serde(default)]
        t_low_atten: f32,
        #[serde(default = "d60hz")]
        t_low_hz: f32,
        #[serde(default)]
        t_high_boost: f32,
        #[serde(default = "d0_5")]
        t_high_bw: f32,
        #[serde(default = "d5000hz")]
        t_high_hz: f32,
        #[serde(default)]
        t_high_atten: f32,
        #[serde(default = "d10000hz")]
        t_atten_sel_hz: f32,
        #[serde(default = "d1f")]
        t_low_on: f32,
        #[serde(default = "d500hz")]
        t_llow_hz: f32,
        #[serde(default)]
        t_low_peak: f32,
        #[serde(default = "d1000")]
        t_dip_hz: f32,
        #[serde(default)]
        t_dip: f32,
        #[serde(default = "d3000hz")]
        t_lhigh_hz: f32,
        #[serde(default)]
        t_high_peak: f32,
    },
    // ── Dinamica ──
    Compressor {
        #[serde(default)]
        enabled: bool,
        /// Circuito: 0 Platinum Digital, 1 Vintage FET, 2 Vintage Opto, 3 Vintage VCA,
        /// 4 Studio VCA, 5 Studio FET, 6 Classic VCA (0–3 come nei progetti vecchi).
        #[serde(default)]
        mode: u8,
        #[serde(default = "dm18")]
        threshold_db: f32,
        #[serde(default = "d2f")]
        ratio: f32,
        #[serde(default = "d10ms")]
        attack_ms: f32,
        #[serde(default = "d120ms")]
        release_ms: f32,
        #[serde(default = "d6db")]
        knee_db: f32,
        #[serde(default = "d1f")]
        mix: f32,
        #[serde(default = "d100hz")]
        sidechain_hp: f32,
        /// 0 Off, 1 0 dB, 2 −12 dB (mantenuto f32 per i progetti vecchi).
        #[serde(default = "d1f")]
        auto_gain: f32,
        #[serde(default)]
        makeup_db: f32,
        #[serde(default)]
        input_gain_db: f32,
        #[serde(default)]
        auto_release: bool,
        /// 0 LP, 1 BP, 2 HP, 3 ParEQ, 4 HS.
        #[serde(default = "d2u")]
        sc_type: u8,
        #[serde(default = "d0_707")]
        sc_q: f32,
        #[serde(default)]
        sc_gain_db: f32,
        #[serde(default)]
        sc_listen: bool,
        #[serde(default)]
        limiter_on: bool,
        #[serde(default = "dm0_2")]
        limiter_threshold_db: f32,
        /// 0 Off, 1 Soft, 2 Hard, 3 Clip.
        #[serde(default)]
        distortion: u8,
        /// Output Gain di Logic (dB), separato dal Make Up.
        #[serde(default)]
        output_gain_db: f32,
        /// Knee di Logic 0–1 (sostituisce `knee_db`, che resta solo per i progetti vecchi).
        #[serde(default = "d0_7")]
        knee: f32,
        /// Peak/RMS del rilevatore: 0 Peak, 1 RMS (Logic: RMS).
        #[serde(default = "d1u")]
        peak_rms: u8,
        /// Side Chain Detection: 0 Max, 1 Sum.
        #[serde(default)]
        sc_detect: u8,
        /// Filtro della catena laterale (State): 0 Off, 1 Listen, 2 On.
        #[serde(default)]
        sc_state: u8,
        /// Display Select: 0 Meter, 1 Graph (stato dell'Editor, salvato come in Logic).
        #[serde(default)]
        display_sel: u8,
        /// View Select: 0 Side Chain, 1 Output.
        #[serde(default = "d1u")]
        view_sel: u8,
    },
    Limiter {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "dm0_2")]
        ceiling_db: f32,
        #[serde(default)]
        gain_db: f32,
        #[serde(default = "d5ms")]
        lookahead_ms: f32,
        #[serde(default = "d100ms")]
        release_ms: f32,
        #[serde(default = "d1f")]
        soft: f32,
        /// Livello di uscita separato dal guadagno d'ingresso.
        #[serde(default)]
        output_db: f32,
        /// 0 Legacy, 1 Precision.
        #[serde(default)]
        mode: u8,
        #[serde(default)]
        true_peak: bool,
    },
    AdaptiveLimiter {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "dm0_2")]
        ceiling_db: f32,
        #[serde(default)]
        drive_db: f32,
        #[serde(default = "d5ms")]
        lookahead_ms: f32,
        #[serde(default)]
        remove_dc: bool,
        #[serde(default)]
        true_peak: bool,
    },
    Multipressor {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d_xover")]
        crossover: [f32; 3],
        #[serde(default)]
        bands: [MpBand; 4],
        #[serde(default)]
        trim_db: f32,
        #[serde(default)]
        auto_gain: bool,
        #[serde(default)]
        lookahead_ms: f32,
    },
    NoiseGate {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "dm50")]
        threshold_db: f32,
        /// Riduzione massima a porta chiusa (dB; positiva = ducking in aumento).
        #[serde(default = "dm60")]
        reduction_db: f32,
        #[serde(default = "d1ms")]
        attack_ms: f32,
        #[serde(default = "d10ms")]
        hold_ms: f32,
        #[serde(default = "d100ms")]
        release_ms: f32,
        #[serde(default = "d2f")]
        hysteresis_db: f32,
        #[serde(default = "d2_5ms")]
        lookahead_ms: f32,
        /// 0 Gate, 1 Ducker.
        #[serde(default)]
        mode: u8,
        /// 0 Bandpass, 1 Band Reject.
        #[serde(default)]
        characteristics: u8,
        #[serde(default)]
        monitor: bool,
        #[serde(default)]
        filter_on: bool,
        #[serde(default = "d12000hz")]
        sc_high_hz: f32,
        #[serde(default = "d100hz")]
        sc_low_hz: f32,
    },
    Expander {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "dm30")]
        threshold_db: f32,
        /// 1:1 … 0.5:1 (0.5 = espansione 2:1 verso l'alto).
        #[serde(default = "d1f")]
        ratio: f32,
        #[serde(default)]
        gain_db: f32,
        #[serde(default)]
        auto_gain: bool,
        #[serde(default = "d6db")]
        knee_db: f32,
        #[serde(default = "d5ms")]
        attack_ms: f32,
        #[serde(default = "d150ms")]
        release_ms: f32,
        /// 0 Off, 1 Soft, 2 Hard.
        #[serde(default)]
        clip: u8,
        /// 0 Peak, 1 RMS.
        #[serde(default)]
        detector: u8,
    },
    Enveloper {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "dm60")]
        threshold_db: f32,
        /// −100…100 %: guadagno della fase di attacco.
        #[serde(default)]
        attack_gain_pct: f32,
        #[serde(default = "d20ms")]
        attack_ms: f32,
        #[serde(default = "d1500ms")]
        release_ms: f32,
        /// −100…100 %: guadagno della fase di rilascio.
        #[serde(default)]
        release_gain_pct: f32,
        #[serde(default)]
        out_db: f32,
        #[serde(default)]
        lookahead_ms: f32,
    },
    DeEsser {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d6500hz")]
        freq: f32,
        /// Soglia in dB (ex sensibilità).
        #[serde(default = "dm24")]
        sens_db: f32,
        #[serde(default = "d12f")]
        max_reduction_db: f32,
        /// 0 Relative, 1 Absolute.
        #[serde(default)]
        mode: u8,
        /// 0 Split, 1 Wide.
        #[serde(default)]
        range: u8,
        /// 0 Lowpass, 1 Peak.
        #[serde(default)]
        filter: u8,
        /// Filter Solo.
        #[serde(default)]
        listen: bool,
    },
    // ── Misuratori ──
    LevelMeter {
        #[serde(default)]
        enabled: bool,
        /// 0 Peak, 1 RMS, 2 Peak & RMS, 3 True Peak, 4 True Peak & RMS.
        #[serde(default)]
        mode: u8,
        /// Livello di riferimento (target) in dB.
        #[serde(default = "dm20")]
        target_db: f32,
    },
    LoudnessMeter {
        #[serde(default)]
        enabled: bool,
        /// Livello target della linea di riferimento (−30…0 LUFS).
        #[serde(default = "dm23")]
        target_lufs: f32,
        /// Start/Pausa dell'analisi di Loudness Range e Integrated.
        #[serde(default = "dtrue")]
        running: bool,
        /// Visualizzazione verticale (true) o orizzontale.
        #[serde(default = "dtrue")]
        vertical: bool,
    },
    MultiMeter {
        #[serde(default)]
        enabled: bool,
        /// 0 Analyzer, 1 Goniometer, 2 Full.
        #[serde(default)]
        view: u8,
        /// Massimo livello visualizzato (Top).
        #[serde(default)]
        top_db: f32,
        /// Escursione dinamica visualizzata (Range).
        #[serde(default = "d60f")]
        range_db: f32,
        /// 0 L, 1 R, 2 LRmax, 3 Mono.
        #[serde(default)]
        detect: u8,
        /// 0 Peak, 1 Slow RMS, 2 Fast RMS.
        #[serde(default)]
        mode: u8,
    },
    CorrelationMeter {
        #[serde(default)]
        enabled: bool,
        /// 0 veloce, 1 media, 2 lenta.
        #[serde(default = "d1u")]
        reaction: u8,
        /// Visualizzazione verticale (true) o orizzontale.
        #[serde(default = "dtrue")]
        vertical: bool,
    },
    BpmCounter {
        #[serde(default)]
        enabled: bool,
        /// 0 ×1, 1 ÷2, 2 ×2.
        #[serde(default)]
        mult: u8,
    },
    Tuner {
        #[serde(default)]
        enabled: bool,
        /// Frequenza di riferimento del La4 (410…470 Hz).
        #[serde(default = "d440hz")]
        reference_hz: f32,
        /// Silenzia il canale attivo mantenendo il rilevamento.
        #[serde(default)]
        mute: bool,
    },
    // ── Utilità ──
    Gain {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        gain_db: f32,
        #[serde(default)]
        phase_l: bool,
        #[serde(default)]
        phase_r: bool,
        /// −1 (tutto a sinistra) … 1 (tutto a destra).
        #[serde(default)]
        balance: f32,
        #[serde(default)]
        swap_lr: bool,
        #[serde(default)]
        mono: bool,
    },
    Io {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        gain_db: f32,
        #[serde(default)]
        input_gain_db: f32,
        #[serde(default = "d1f")]
        dry_wet: f32,
        #[serde(default)]
        latency_ms: f32,
        #[serde(default)]
        mid_side: bool,
    },
    TestOscillator {
        #[serde(default)]
        enabled: bool,
        /// 0 sinusoidale, 1 rumore bianco, 2 rumore rosa, 3 onda quadra, 4 impulso ago.
        #[serde(default)]
        kind: u8,
        #[serde(default = "d1000")]
        freq: f32,
        #[serde(default = "dm12")]
        level_db: f32,
        #[serde(default = "d1f")]
        mute_input: f32,
        /// 0 Test Tone, 1 Sine Sweep.
        #[serde(default)]
        mode: u8,
        #[serde(default = "d1f")]
        sweep_time_s: f32,
        /// true = spazzata logaritmica.
        #[serde(default)]
        sweep_log: bool,
        #[serde(default = "d20hz")]
        start_hz: f32,
        #[serde(default = "d20000hz")]
        end_hz: f32,
        /// 0 Single, 1 Continuous.
        #[serde(default)]
        trigger_mode: u8,
        #[serde(default)]
        trigger: bool,
        #[serde(default)]
        dim: bool,
        #[serde(default)]
        decorrelated: bool,
        #[serde(default)]
        anti_aliased: bool,
    },
    DownMixer {
        #[serde(default)]
        enabled: bool,
        /// Trim generale di uscita.
        #[serde(default)]
        gain_db: f32,
        /// Formato di destinazione: 0 stereo, 1 mono.
        #[serde(default, alias = "mode")]
        format: u8,
        /// Livello del canale sinistro in dB (−60 = muto).
        #[serde(default)]
        level_l: f32,
        /// Livello del canale destro in dB (−60 = muto).
        #[serde(default)]
        level_r: f32,
        /// Livello del mix mono in dB (−60 = muto).
        #[serde(default)]
        level_mono: f32,
    },
    // ── Delay ──
    TapeDelay {
        #[serde(default)]
        enabled: bool,
        /// Tempo Sync: sincronizza i repeat al tempo del progetto.
        #[serde(default)]
        sync: bool,
        /// Valore del menu Note (0…20), usato con Tempo Sync.
        #[serde(default = "d12u")]
        note: u8,
        /// Tempo di delay in millisecondi (1–2000), usato senza Tempo Sync.
        #[serde(default = "d500ms")]
        delay_ms: f32,
        /// Deviazione dalla griglia in % (−50…50).
        #[serde(default)]
        deviation: f32,
        /// Smussamento di LFO e flutter (0–100 %).
        #[serde(default = "d30f")]
        smoothing: f32,
        /// Clip Threshold in dB (−24…0).
        #[serde(default)]
        clip_db: f32,
        /// Ampiezza del segnale effetto in stereo (0–100 %).
        #[serde(default = "d50f")]
        spread: f32,
        /// Testina: 0 Clean, 1 Diffuse.
        #[serde(default)]
        tape_head: u8,
        /// Low Cut: passa-alto nel loop di feedback (Hz).
        #[serde(default = "d130hz")]
        low_cut: f32,
        /// High Cut: passa-basso nel loop di feedback (Hz).
        #[serde(default = "d1200hz")]
        high_cut: f32,
        /// Velocità dell'LFO (Hz).
        #[serde(default = "d1f")]
        lfo_rate: f32,
        /// Intensità dell'LFO (0–100 %).
        #[serde(default)]
        lfo_intensity: f32,
        /// Velocità del flutter (Hz).
        #[serde(default = "d5ms")]
        flutter_rate: f32,
        /// Intensità del flutter (0–100 %).
        #[serde(default)]
        flutter_intensity: f32,
        /// Quantità di segnale reimmesso nel feedback (0–100).
        #[serde(default)]
        feedback: f32,
        /// Freeze: cattura i repeat e li sostiene.
        #[serde(default)]
        freeze: bool,
        /// Livello del segnale originale (0–100).
        #[serde(default = "d100")]
        dry: f32,
        /// Livello del segnale ritardato (0–100).
        #[serde(default = "d50f")]
        wet: f32,
        /// Sync Time di Logic: durata del repeat in frazioni di intero (0,03…2,25), con Tempo Sync.
        #[serde(default = "d_tape_sync")]
        sync_time: f32,
        /// Menu Note di Logic (0 = 1/16 terzina … 16 = 1/1 puntata).
        #[serde(default = "d8u")]
        note_l: u8,
    },
    Echo {
        #[serde(default)]
        enabled: bool,
        /// Risoluzione della griglia (0…20: base × {diritta, puntata, terzina}).
        #[serde(default = "d12u")]
        note: u8,
        /// Quantità di segnale reimmesso (0–100).
        #[serde(default = "d50f")]
        feedback: f32,
        /// Contenuto armonico (0 = scuro, 100 = brillante).
        #[serde(default = "d50f")]
        color: f32,
        /// Livello del segnale originale (0–100).
        #[serde(default = "d100")]
        dry: f32,
        /// Livello del segnale ritardato (0–100).
        #[serde(default = "d50f")]
        wet: f32,
    },
    SampleDelay {
        #[serde(default)]
        enabled: bool,
        /// Unità: 0 campioni, 1 millisecondi.
        #[serde(default)]
        unit: u8,
        /// Link L & R: valori identici sui due canali.
        #[serde(default = "dtrue")]
        link: bool,
        /// Ritardo del canale sinistro (campioni o ms).
        #[serde(default)]
        delay_l: f32,
        /// Ritardo del canale destro (campioni o ms).
        #[serde(default)]
        delay_r: f32,
    },
    StereoDelay {
        #[serde(default)]
        enabled: bool,
        /// Ingresso: 0 Off, 1 Left, 2 Right, 3 L + R, 4 L − R.
        #[serde(default = "d3u")]
        input: u8,
        /// Tempo Sync.
        #[serde(default)]
        tempo_sync: bool,
        /// Routing: 0 Customized, 1 Straight, 2 Crossfeed, 3 90/10, 4 10/90,
        /// 5 Ping Pong L/R, 6 Pan L/R, 7 Rotate L/R.
        #[serde(default)]
        routing: u8,
        /// Stereo Link.
        #[serde(default = "dtrue")]
        stereo_link: bool,
        #[serde(default = "d12u")]
        note_l: u8,
        #[serde(default = "d12u")]
        note_r: u8,
        /// Tempo in ms (senza Tempo Sync).
        #[serde(default = "d500ms")]
        delay_l_ms: f32,
        #[serde(default = "d500ms")]
        delay_r_ms: f32,
        /// Deviazione dalla griglia in % (con Tempo Sync).
        #[serde(default)]
        deviation_l: f32,
        #[serde(default)]
        deviation_r: f32,
        #[serde(default = "d20hz")]
        low_cut_l: f32,
        #[serde(default = "d20hz")]
        low_cut_r: f32,
        #[serde(default = "d20000hz")]
        high_cut_l: f32,
        #[serde(default = "d20000hz")]
        high_cut_r: f32,
        #[serde(default = "d50f")]
        feedback_l: f32,
        #[serde(default = "d50f")]
        feedback_r: f32,
        #[serde(default)]
        feedback_phase_l: bool,
        #[serde(default)]
        feedback_phase_r: bool,
        /// Crossfeed Left → Right e Right → Left (0–100 %).
        #[serde(default)]
        crossfeed_lr: f32,
        #[serde(default)]
        crossfeed_rl: f32,
        #[serde(default)]
        crossfeed_phase: bool,
        /// Livello del segnale effetto per lato (0–100).
        #[serde(default = "d100")]
        out_l: f32,
        #[serde(default = "d100")]
        out_r: f32,
    },
    DelayDesigner {
        #[serde(default)]
        enabled: bool,
        /// Sync: aggancia i tap alla griglia musicale.
        #[serde(default)]
        sync: bool,
        /// Risoluzione della griglia (0…20).
        #[serde(default = "d6u")]
        grid: u8,
        /// Swing in % (50 = uniforme).
        #[serde(default = "d50f")]
        swing: f32,
        #[serde(default)]
        feedback_on: bool,
        /// Tap usato per il feedback (0…25).
        #[serde(default)]
        feedback_tap: u8,
        #[serde(default = "d50f")]
        feedback_level: f32,
        #[serde(default = "d100")]
        dry: f32,
        #[serde(default = "d50f")]
        wet: f32,
        /// I 26 tap.
        #[serde(default = "dd_taps")]
        taps: [DdTap; DD_TAPS],
    },
    ChromaVerb {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        room: u8,
        #[serde(default = "d50f")]
        attack: f32,
        #[serde(default = "d50f")]
        size: f32,
        #[serde(default = "d50f")]
        density: f32,
        #[serde(default)]
        predelay: f32,
        #[serde(default)]
        predelay_sync: bool,
        #[serde(default = "d2f")]
        decay: f32,
        #[serde(default)]
        decay_sync: bool,
        #[serde(default)]
        freeze: bool,
        #[serde(default = "d50f")]
        distance: f32,
        #[serde(default = "d100")]
        dry: f32,
        #[serde(default = "d50f")]
        wet: f32,
        #[serde(default = "d100")]
        width: f32,
        #[serde(default = "d2u")]
        quality: u8,
        #[serde(default = "d50f")]
        mod_speed: f32,
        #[serde(default = "d20f")]
        mod_depth: f32,
        #[serde(default)]
        mod_source: u8,
        #[serde(default = "d50f")]
        smoothing: f32,
        #[serde(default = "d50f")]
        early_late: f32,
        #[serde(default)]
        mono_maker: bool,
        #[serde(default = "d300f")]
        mono_freq: f32,
        #[serde(default = "d200f")]
        damp_low_freq: f32,
        #[serde(default = "d1f")]
        damp_low_ratio: f32,
        #[serde(default = "d07f")]
        damp_low_q: f32,
        #[serde(default = "d6000f")]
        damp_high_freq: f32,
        #[serde(default = "d1f")]
        damp_high_ratio: f32,
        #[serde(default = "d07f")]
        damp_high_q: f32,
        #[serde(default)]
        eq_on: bool,
        #[serde(default = "d80f")]
        eq1_freq: f32,
        #[serde(default = "d300f")]
        eq2_freq: f32,
        #[serde(default)]
        eq2_gain: f32,
        #[serde(default = "d1000f")]
        eq3_freq: f32,
        #[serde(default)]
        eq3_gain: f32,
        #[serde(default = "d1f")]
        eq3_q: f32,
        #[serde(default = "d3000f")]
        eq4_freq: f32,
        #[serde(default)]
        eq4_gain: f32,
        #[serde(default = "d1f")]
        eq4_q: f32,
        #[serde(default = "d8000f")]
        eq5_freq: f32,
        #[serde(default)]
        eq5_gain: f32,
        #[serde(default = "d12000f")]
        eq6_freq: f32,
        /// Parametri 40–58 (bande di picco del Damping EQ, Output EQ completo, visualizzatore).
        #[serde(default)]
        ext: ChromaExt,
    },
    EnVerb {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d10f")]
        attack: f32,
        #[serde(default = "d200f")]
        decay: f32,
        #[serde(default = "d50f")]
        sustain: f32,
        #[serde(default = "d500f")]
        release: f32,
        #[serde(default)]
        hold: f32,
        #[serde(default)]
        predelay: f32,
        #[serde(default)]
        dry_delay: f32,
        #[serde(default = "d50f")]
        density: f32,
        #[serde(default = "d100")]
        spread: f32,
        #[serde(default = "d8000f")]
        high_cut: f32,
        #[serde(default = "d500f")]
        crossover: f32,
        #[serde(default)]
        low_level: f32,
        #[serde(default = "d100")]
        dry: f32,
        #[serde(default = "d50f")]
        wet: f32,
    },
    Quantec {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        model: u8,
        #[serde(default = "d1000f")]
        room_size: f32,
        #[serde(default = "d2f")]
        reverb_time: f32,
        #[serde(default = "d1f")]
        low_mult: f32,
        #[serde(default = "d1f")]
        high_mult: f32,
        #[serde(default)]
        freeze: bool,
        #[serde(default)]
        enhance: bool,
        #[serde(default = "d10f")]
        first_delay: f32,
        #[serde(default)]
        reverb_delay: f32,
        #[serde(default = "d100")]
        dry_level: f32,
        #[serde(default = "d30f")]
        first_level: f32,
        #[serde(default = "d50f")]
        reverb_level: f32,
        #[serde(default = "d50f")]
        first_spread: f32,
        #[serde(default = "d10000f")]
        high_cut: f32,
        #[serde(default)]
        bass_gain: f32,
        #[serde(default = "d200f")]
        bass_xover: f32,
        #[serde(default)]
        ad_da: bool,
        #[serde(default)]
        ad_da_drive: f32,
        /// Reverb Density (YardStick); sostituisce il vecchio «Correlation» inventato.
        #[serde(default = "d100f")]
        density: f32,
        #[serde(default = "d50f")]
        reverb_correlation: f32,
        /// Parametri secondari ed estesi del manuale (Mode, Xover, Source, pattern…).
        #[serde(default)]
        ext: QuantecExt,
    },
    SilverVerb {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        predelay: f32,
        #[serde(default = "d50f")]
        reflectivity: f32,
        #[serde(default = "d50f")]
        size: f32,
        #[serde(default = "d50f")]
        density_time: f32,
        #[serde(default = "d20f")]
        low_cut: f32,
        #[serde(default = "d20000f")]
        high_cut: f32,
        #[serde(default)]
        mod_on: bool,
        #[serde(default = "d50f")]
        rate: f32,
        #[serde(default)]
        phase: f32,
        #[serde(default = "d20f")]
        intensity: f32,
        #[serde(default = "d100")]
        dry: f32,
        #[serde(default = "d50f")]
        wet: f32,
    },
    SpaceDesigner {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d1u")]
        mode: u8,
        #[serde(default = "d2u")]
        quality: u8,
        #[serde(default)]
        ir_offset: f32,
        #[serde(default)]
        reverse: bool,
        #[serde(default)]
        input: f32,
        #[serde(default)]
        predelay_sync: bool,
        #[serde(default)]
        predelay: f32,
        #[serde(default = "d2f")]
        length: f32,
        #[serde(default = "d100")]
        size: f32,
        #[serde(default = "d50f")]
        refl_shape: f32,
        #[serde(default = "d1000f")]
        xover: f32,
        #[serde(default = "d100")]
        lo_spread: f32,
        #[serde(default = "d100")]
        hi_spread: f32,
        #[serde(default = "d50f")]
        volume_comp: f32,
        #[serde(default)]
        latency_comp: bool,
        #[serde(default = "d100")]
        dry: f32,
        #[serde(default = "d50f")]
        wet: f32,
        /// Percorso del file IR (modalità Sampled).
        #[serde(default)]
        ir_path: String,
        /// Tipo di spazio per la IR sintetizzata.
        #[serde(default = "d1u")]
        ir_type: u8,
        /// Campioni della IR salvati nel progetto (modalità Sampled).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ir_l: Vec<f32>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ir_r: Vec<f32>,
        /// Canali incrociati per le IR true-stereo (4 canali).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ir_lr: Vec<f32>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ir_rl: Vec<f32>,
        /// Sample rate del file IR salvato (0 = sconosciuto).
        #[serde(default, skip_serializing_if = "is_zero_u32")]
        ir_sr: u32,
    },
    // ── Modulazione ──
    Chorus {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d1_2")]
        rate: f32,
        #[serde(default = "d40f")]
        intensity: f32,
        #[serde(default)]
        d_mode: bool,
        #[serde(default = "d50f")]
        mix: f32,
    },
    Ensemble {
        #[serde(default = "dtrue")]
        enabled: bool,
        #[serde(default = "dtrue")]
        lfo1_on: bool,
        #[serde(default = "d0_6")]
        lfo1_rate: f32,
        #[serde(default = "d40f")]
        lfo1_int: f32,
        #[serde(default = "dtrue")]
        lfo2_on: bool,
        #[serde(default = "d1_1")]
        lfo2_rate: f32,
        #[serde(default = "d30f")]
        lfo2_int: f32,
        #[serde(default)]
        rand_on: bool,
        #[serde(default = "d2f")]
        rand_rate: f32,
        #[serde(default = "d20f")]
        rand_int: f32,
        #[serde(default = "d4u")]
        voices: u8,
        #[serde(default = "d100")]
        spread: f32,
        #[serde(default = "d90f")]
        phase: f32,
        #[serde(default = "d50f")]
        volume_comp: f32,
        #[serde(default = "d50f")]
        mix: f32,
    },
    Flanger {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        sync: bool,
        #[serde(default = "d0_5")]
        rate: f32,
        #[serde(default = "d50f")]
        intensity: f32,
        #[serde(default = "d40f")]
        feedback: f32,
        #[serde(default = "d50f")]
        mix: f32,
    },
    Microphaser {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        sync: bool,
        #[serde(default = "d0_5")]
        rate: f32,
        #[serde(default = "d50f")]
        intensity: f32,
        #[serde(default = "d30f")]
        feedback: f32,
    },
    ModulationDelay {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d40f")]
        intensity: f32,
        #[serde(default = "d12f")]
        time_ms: f32,
        #[serde(default = "d20f")]
        feedback: f32,
        #[serde(default)]
        de_warble: bool,
        #[serde(default)]
        constant_mod: bool,
        #[serde(default)]
        d_mode: bool,
        #[serde(default = "d0_6")]
        rate1: f32,
        #[serde(default = "d1_4")]
        rate2: f32,
        #[serde(default = "dtrue")]
        link: bool,
        #[serde(default = "d50f")]
        lfo_mix: f32,
        #[serde(default = "d90f")]
        phase: f32,
        #[serde(default)]
        distribution: u8,
        #[serde(default)]
        filter: bool,
        #[serde(default = "d100")]
        low_cut: f32,
        #[serde(default = "d8000f")]
        high_cut: f32,
        #[serde(default)]
        volume_mod: f32,
        #[serde(default = "d50f")]
        out_mix: f32,
    },
    Phaser {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d6u")]
        stages: u8,
        #[serde(default)]
        sweep_mode: u8,
        #[serde(default = "d8000f")]
        ceiling: f32,
        #[serde(default = "d200f")]
        floor: f32,
        #[serde(default = "d0_5")]
        rate1: f32,
        #[serde(default)]
        sync1: bool,
        #[serde(default = "d0_9")]
        rate2: f32,
        #[serde(default)]
        sync2: bool,
        #[serde(default = "d90f")]
        phase: f32,
        #[serde(default = "d50f")]
        lfo_mix: f32,
        #[serde(default)]
        distribution: u8,
        #[serde(default = "d40f")]
        level: f32,
        #[serde(default)]
        warmth: bool,
        #[serde(default = "d20f")]
        low_cut: f32,
        #[serde(default = "d20000f")]
        high_cut: f32,
        #[serde(default)]
        filter: bool,
        #[serde(default = "d50f")]
        out_mix: f32,
    },
    Ringshifter {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        mode: u8,
        #[serde(default = "d200f")]
        frequency: f32,
        #[serde(default)]
        lin_exp: bool,
        #[serde(default)]
        env_freq: f32,
        #[serde(default)]
        lfo_freq: f32,
        #[serde(default)]
        delay_sync: bool,
        #[serde(default)]
        delay_time: f32,
        #[serde(default)]
        delay_level: f32,
        #[serde(default = "d20f")]
        delay_low_cut: f32,
        #[serde(default = "d20000f")]
        delay_high_cut: f32,
        #[serde(default)]
        lfo_on: bool,
        #[serde(default)]
        lfo_symmetry: f32,
        #[serde(default)]
        lfo_smooth: f32,
        #[serde(default = "d0_5")]
        lfo_rate: f32,
        #[serde(default)]
        lfo_sync: bool,
        #[serde(default)]
        env_on: bool,
        #[serde(default = "d50f")]
        env_sensitivity: f32,
        #[serde(default = "d10f")]
        env_attack: f32,
        #[serde(default = "d200f")]
        env_decay: f32,
        #[serde(default = "d50f")]
        dry_wet: f32,
        #[serde(default)]
        feedback: f32,
        #[serde(default = "d100")]
        stereo_width: f32,
        #[serde(default)]
        env_dw: f32,
        #[serde(default)]
        lfo_dw: f32,
    },
    RotorCabinet {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        rotation: u8,
        #[serde(default)]
        cabinet: u8,
        #[serde(default = "dtrue")]
        deflector: bool,
        #[serde(default = "d50f")]
        acceleration: f32,
        #[serde(default = "d50f")]
        max_rate: f32,
        #[serde(default)]
        motor: u8,
        #[serde(default)]
        mic_type: u8,
        #[serde(default)]
        mic_position: u8,
        #[serde(default = "d50f")]
        horn: f32,
        #[serde(default = "d50f")]
        drum: f32,
        #[serde(default = "d30f")]
        distance: f32,
        #[serde(default = "d90f")]
        angle: f32,
        #[serde(default = "d50f")]
        balance: f32,
    },
    ScannerVibrato {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        kind: u8,
        #[serde(default = "d50f")]
        depth: f32,
        #[serde(default)]
        stereo_phase: f32,
        #[serde(default = "d6f")]
        rate_left: f32,
        #[serde(default = "d6f")]
        rate_right: f32,
    },
    Spreader {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d0_3")]
        rate: f32,
        #[serde(default = "d40f")]
        intensity: f32,
        #[serde(default)]
        channel_delay: f32,
        #[serde(default = "d50f")]
        mix: f32,
    },
    Tremolo {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        sync: bool,
        #[serde(default = "d4f")]
        rate: f32,
        #[serde(default = "d50f")]
        depth: f32,
        #[serde(default)]
        smoothing: f32,
        #[serde(default)]
        distribution: u8,
        #[serde(default)]
        offset: f32,
        #[serde(default)]
        symmetry: f32,
        #[serde(default)]
        phase: f32,
    },
    // ── Intonazione ──
    PitchCorrection {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        root: u8,
        #[serde(default)]
        scale: u8,
        #[serde(default = "dtrue")]
        neural: bool,
        #[serde(default)]
        range_low: bool,
        #[serde(default = "d30f")]
        response: f32,
        #[serde(default = "d20f")]
        tolerance: f32,
        #[serde(default = "dtrue")]
        global_tuning: bool,
        #[serde(default)]
        reference: f32,
        #[serde(default)]
        detune: f32,
        #[serde(default)]
        bypass: bool,
    },
    PitchShifter {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        semitones: f32,
        #[serde(default)]
        cents: f32,
        #[serde(default = "d50f")]
        mix: f32,
        #[serde(default)]
        latency_comp: bool,
        #[serde(default)]
        stereo_invert: bool,
        #[serde(default = "d1u")]
        timing: u8,
        #[serde(default = "d20f")]
        delay_ms: f32,
        #[serde(default = "d50f")]
        crossfade: f32,
    },
    VocalTransformer {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        pitch: f32,
        #[serde(default)]
        robotize: bool,
        #[serde(default)]
        pitch_base: f32,
        #[serde(default = "d100")]
        tracking: f32,
        #[serde(default = "d50f")]
        mix: f32,
        #[serde(default)]
        formant: f32,
        #[serde(default = "d50f")]
        glide: f32,
        #[serde(default)]
        grain_ms: f32,
        #[serde(default)]
        keep_unvoiced: bool,
        #[serde(default)]
        detune: f32,
    },
    // ── Distorsioni (Fase 24) ──
    Bitcrusher {
        #[serde(default)]
        enabled: bool,
        /// 0 Fold, 1 Clip, 2 Wrap.
        #[serde(default)]
        mode: u8,
        #[serde(default)]
        drive_db: f32,
        #[serde(default = "d24f")]
        resolution: f32,
        #[serde(default = "d1f")]
        downsampling: f32,
        #[serde(default = "d100")]
        mix: f32,
        #[serde(default)]
        clip_level_db: f32,
    },
    ChromaGlow {
        #[serde(default)]
        enabled: bool,
        /// 0 Retro Tube, 1 Modern Tube, 2 Magnetic, 3 Squeeze, 4 Analog Preamp.
        #[serde(default)]
        model: u8,
        #[serde(default)]
        style: u8,
        #[serde(default)]
        drive_db: f32,
        #[serde(default)]
        bypass_below: bool,
        #[serde(default = "d500f")]
        bypass_freq: f32,
        #[serde(default)]
        level_in_db: f32,
        #[serde(default)]
        level_out_db: f32,
        #[serde(default = "d100")]
        mix: f32,
        #[serde(default)]
        low_cut: bool,
        #[serde(default = "d100hz")]
        low_cut_freq: f32,
        #[serde(default)]
        high_cut: bool,
        #[serde(default = "d12000f")]
        high_cut_freq: f32,
        #[serde(default = "d1u")]
        low_cut_slope: u8,
        #[serde(default)]
        low_cut_reso: f32,
        #[serde(default)]
        low_cut_pre: bool,
        #[serde(default = "d1u")]
        high_cut_slope: u8,
        #[serde(default)]
        high_cut_reso: f32,
        #[serde(default)]
        high_cut_pre: bool,
    },
    ClipDistortion {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        input_gain_db: f32,
        #[serde(default = "d50f")]
        drive: f32,
        #[serde(default = "d200f")]
        tone: f32,
        #[serde(default)]
        symmetry: f32,
        #[serde(default = "d8000f")]
        clip_filter: f32,
        #[serde(default = "d100")]
        mix: f32,
        #[serde(default = "d8000f")]
        high_shelf_freq: f32,
        #[serde(default)]
        high_shelf_db: f32,
        #[serde(default = "d20000f")]
        lp_filter: f32,
        #[serde(default)]
        output_gain_db: f32,
    },
    Distortion {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d50f")]
        drive: f32,
        #[serde(default = "d8000f")]
        tone: f32,
        #[serde(default)]
        output_db: f32,
        #[serde(default)]
        level_comp: bool,
    },
    Overdrive {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d50f")]
        drive: f32,
        #[serde(default = "d8000f")]
        tone: f32,
        #[serde(default)]
        output_db: f32,
        #[serde(default)]
        level_comp: bool,
    },
    Distortion2 {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        pregain_db: f32,
        #[serde(default = "d50f")]
        drive: f32,
        #[serde(default = "d6000f")]
        tone: f32,
        /// 0 Growl, 1 Bity, 2 Nasty, 3 Class AB soft, 4 Class AB hard.
        #[serde(default)]
        kind: u8,
        #[serde(default)]
        output_db: f32,
        #[serde(default = "d100")]
        mix: f32,
        #[serde(default)]
        level_comp: bool,
    },
    PhaseDistortion {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        monitor: bool,
        #[serde(default = "d1000f")]
        cutoff: f32,
        #[serde(default = "d20f")]
        resonance: f32,
        #[serde(default = "d50f")]
        intensity: f32,
        #[serde(default)]
        phase_reverse: bool,
        #[serde(default)]
        delay_ms: f32,
        #[serde(default = "d100")]
        mix: f32,
    },
    // ── Specializzati (Fase 24) ──
    Exciter {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d4000f")]
        freq: f32,
        #[serde(default = "dtrue")]
        dry_signal: bool,
        #[serde(default = "d50f")]
        harmonics: f32,
        #[serde(default = "dtrue")]
        color1: bool,
        #[serde(default)]
        color2: bool,
    },
    SubBass {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d50f")]
        high_ratio: f32,
        #[serde(default = "d120f")]
        high_center: f32,
        #[serde(default = "d1f")]
        high_bw: f32,
        #[serde(default = "d50f")]
        freq_mix: f32,
        #[serde(default = "d50f")]
        low_ratio: f32,
        #[serde(default = "d60f")]
        low_center: f32,
        #[serde(default = "d1f")]
        low_bw: f32,
        #[serde(default = "d100")]
        dry: f32,
        #[serde(default = "d100")]
        wet: f32,
    },
    // ── Filtri (Fase 24) ──
    AutoFilter {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "dtrue")]
        filter_on: bool,
        #[serde(default = "d1000f")]
        cutoff: f32,
        #[serde(default = "d20f")]
        resonance: f32,
        #[serde(default)]
        ftype: u8,
        #[serde(default = "d1u")]
        slope: u8,
        #[serde(default)]
        fatness: f32,
        #[serde(default)]
        spread: f32,
        #[serde(default)]
        env_amount: f32,
        #[serde(default)]
        lfo_amount: f32,
        #[serde(default)]
        env_on: bool,
        #[serde(default = "dm20")]
        threshold: f32,
        #[serde(default = "d50f")]
        dynamic: f32,
        #[serde(default = "d10ms")]
        attack: f32,
        #[serde(default = "d200f")]
        decay: f32,
        #[serde(default = "d50f")]
        sustain: f32,
        #[serde(default = "d200f")]
        release: f32,
        #[serde(default)]
        dist_on: bool,
        #[serde(default)]
        pre_filter: f32,
        #[serde(default)]
        post_filter: f32,
        #[serde(default)]
        dist_mode: u8,
        #[serde(default)]
        lfo_on: bool,
        #[serde(default)]
        sync: bool,
        #[serde(default = "d1f")]
        rate: f32,
        #[serde(default)]
        sync_phase: f32,
        #[serde(default)]
        stereo_phase: f32,
        #[serde(default)]
        retrigger: bool,
        #[serde(default)]
        waveform: u8,
        #[serde(default = "d50f")]
        pulse_width: f32,
        #[serde(default)]
        dry: f32,
        #[serde(default)]
        main_out: f32,
    },
    FuzzWah {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "dtrue")]
        comp_on: bool,
        #[serde(default = "d4f")]
        comp_ratio: f32,
        #[serde(default = "dtrue")]
        fuzz_on: bool,
        #[serde(default = "d50f")]
        fuzz_gain: f32,
        #[serde(default = "d50f")]
        fuzz_tone: f32,
        #[serde(default = "dtrue")]
        wah_on: bool,
        #[serde(default)]
        wah_type: u8,
        #[serde(default = "dtrue")]
        auto_gain: bool,
        #[serde(default = "d50f")]
        relative_q: f32,
        #[serde(default = "d100")]
        wah_level: f32,
        #[serde(default = "d50f")]
        depth: f32,
        #[serde(default = "d10ms")]
        attack: f32,
        #[serde(default = "d200f")]
        release: f32,
        #[serde(default = "d50f")]
        range: f32,
        #[serde(default)]
        range_min: f32,
        #[serde(default = "d100")]
        range_max: f32,
    },
    SpectralGate {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d0_5")]
        threshold: f32,
        #[serde(default = "d1f")]
        speed: f32,
        #[serde(default)]
        cf_mod: f32,
        #[serde(default)]
        bw_mod: f32,
        #[serde(default = "d1000f")]
        center_freq: f32,
        #[serde(default = "d2000f")]
        bandwidth: f32,
        #[serde(default)]
        low_level: f32,
        #[serde(default = "d50f")]
        super_energy: f32,
        #[serde(default = "d50f")]
        sub_energy: f32,
        #[serde(default)]
        high_level: f32,
        #[serde(default)]
        gain: f32,
    },
    // ── Vocoder (Fase 24) ──
    EvocFilterbank {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d80f")]
        low_freq: f32,
        #[serde(default = "d12000f")]
        high_freq: f32,
        #[serde(default = "d10u")]
        bands: u8,
        #[serde(default)]
        formant_shift: f32,
        #[serde(default)]
        lowest_mode: u8,
        #[serde(default)]
        highest_mode: u8,
        #[serde(default = "d20f")]
        resonance: f32,
        #[serde(default)]
        boost_a: f32,
        #[serde(default)]
        boost_b: f32,
        #[serde(default = "d2u")]
        slope: u8,
        #[serde(default = "d50f")]
        fade_ab: f32,
        #[serde(default = "d_bands20")]
        level_a: [f32; MAX_BANDS],
        #[serde(default = "d_bands20")]
        level_b: [f32; MAX_BANDS],
        #[serde(default)]
        shift_lfo_int: f32,
        #[serde(default = "d0_5")]
        shift_lfo_rate: f32,
        #[serde(default)]
        shift_lfo_wave: u8,
        #[serde(default)]
        fade_lfo_int: f32,
        #[serde(default = "d0_5")]
        fade_lfo_rate: f32,
        #[serde(default)]
        fade_lfo_wave: u8,
        #[serde(default)]
        overdrive: bool,
        #[serde(default)]
        level: f32,
        #[serde(default)]
        stereo_mode: u8,
        #[serde(default = "d50f")]
        width: f32,
    },
    EvocTrackOsc {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d2u")]
        synthesis_in: u8,
        #[serde(default = "d10u")]
        bands: u8,
        #[serde(default = "d1f")]
        fm_ratio: f32,
        #[serde(default)]
        fm_int: f32,
        #[serde(default)]
        coarse_tune: f32,
        #[serde(default)]
        fine_tune: f32,
        #[serde(default)]
        pitch_quantize: f32,
        #[serde(default)]
        quantize_glide: f32,
        #[serde(default)]
        root: u8,
        #[serde(default)]
        scale: u8,
        #[serde(default = "d2000f")]
        max_track: f32,
        #[serde(default = "d80f")]
        low_freq: f32,
        #[serde(default = "d12000f")]
        high_freq: f32,
        #[serde(default)]
        lowest_mode: u8,
        #[serde(default)]
        highest_mode: u8,
        #[serde(default = "d1f")]
        formant_stretch: f32,
        #[serde(default)]
        formant_shift: f32,
        #[serde(default = "d20f")]
        resonance: f32,
        #[serde(default)]
        shift_int: f32,
        #[serde(default)]
        pitch_int: f32,
        #[serde(default = "d5f")]
        lfo_rate: f32,
        #[serde(default)]
        lfo_wave: u8,
        #[serde(default)]
        signal: u8,
        #[serde(default)]
        level: f32,
        #[serde(default)]
        stereo_mode: u8,
        #[serde(default = "d50f")]
        width: f32,
        #[serde(default = "d2u")]
        track_mode: u8,
        #[serde(default)]
        osc_wave: f32,
        #[serde(default)]
        fixed_note: f32,
        /// Analysis In e U/V Detection (manuale).
        #[serde(default)]
        ana: EvocAnalysis,
    },
    // ── Imaging (Fase 24) ──
    BinauralPost {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        compensation_mode: u8,
        #[serde(default = "d30f")]
        ctc_angle: f32,
    },
    DirectionMixer {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        input: u8,
        #[serde(default)]
        direction: f32,
        #[serde(default = "d1f")]
        spread: f32,
        #[serde(default)]
        split: bool,
        #[serde(default = "d1000f")]
        crossover: f32,
        #[serde(default)]
        direction_high: f32,
        #[serde(default = "d1f")]
        spread_high: f32,
        #[serde(default)]
        direction_low: f32,
        #[serde(default = "d1f")]
        spread_low: f32,
    },
    StereoSpread {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d50f")]
        lower_intensity: f32,
        #[serde(default = "d50f")]
        upper_intensity: f32,
        #[serde(default = "d300f")]
        lower_freq: f32,
        #[serde(default = "d8000f")]
        upper_freq: f32,
        #[serde(default = "d8u")]
        order: u8,
    },
    // ── Legacy (Fase 24) ──
    LegacyAverb {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        predelay_ms: f32,
        #[serde(default = "d50f")]
        reflectivity: f32,
        #[serde(default = "d50f")]
        room_size: f32,
        #[serde(default = "d50f")]
        density_time: f32,
        #[serde(default = "d50f")]
        mix: f32,
    },
    LegacyBassAmp {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        model: u8,
        #[serde(default = "d30f")]
        pre_gain: f32,
        #[serde(default)]
        bass: f32,
        #[serde(default)]
        mid: f32,
        #[serde(default)]
        treble: f32,
        #[serde(default = "d700f")]
        mid_freq: f32,
        #[serde(default)]
        output: f32,
    },
    LegacyDeEsser {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d6000f")]
        detector_freq: f32,
        #[serde(default = "d50f")]
        sensitivity: f32,
        #[serde(default = "d3u")]
        monitor: u8,
        #[serde(default = "d6000f")]
        suppressor_freq: f32,
        #[serde(default = "d50f")]
        strength: f32,
        #[serde(default = "d50f")]
        smoothing: f32,
    },
    LegacyDenoiser {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "dmm60f")]
        threshold: f32,
        #[serde(default = "d30f")]
        reduce: f32,
        #[serde(default)]
        noise_type: f32,
        #[serde(default = "d50f")]
        smooth_freq: f32,
        #[serde(default = "d100f")]
        smooth_time: f32,
        #[serde(default = "d50f")]
        smooth_transition: f32,
    },
    LegacyDucker {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "dtrue")]
        ducking: bool,
        #[serde(default = "d20f")]
        amount: f32,
        #[serde(default = "dmm20f")]
        threshold: f32,
        #[serde(default = "d50f")]
        attack: f32,
        #[serde(default = "d200f")]
        hold: f32,
        #[serde(default = "d500f")]
        release: f32,
        #[serde(default)]
        lookahead: bool,
    },
    LegacyDjEq {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        high_shelf: f32,
        #[serde(default = "d1000f")]
        freq: f32,
        #[serde(default = "d1f")]
        q: f32,
        #[serde(default)]
        gain: f32,
        #[serde(default)]
        low_shelf: f32,
    },
    LegacyFatEq {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d_fat_true")]
        band_on: [bool; FAT_BANDS],
        #[serde(default = "d_fat_gain")]
        gain: [f32; FAT_BANDS],
        #[serde(default = "d_fat_freq")]
        freq: [f32; FAT_BANDS],
        #[serde(default = "d_fat_q")]
        q: [f32; FAT_BANDS],
        #[serde(default = "d_fat_type")]
        band_type: [u8; FAT_BANDS],
        #[serde(default)]
        master: f32,
    },
    LegacySingleEq {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "d2u")]
        eq_type: u8,
        #[serde(default)]
        gain: f32,
        #[serde(default = "d1000f")]
        freq: f32,
        #[serde(default = "d1f")]
        q: f32,
        #[serde(default = "d2f")]
        order: f32,
        #[serde(default)]
        smoothing: f32,
    },
    LegacySilverEq {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        high_shelf: f32,
        #[serde(default = "d8000f")]
        high_freq: f32,
        #[serde(default = "d1000f")]
        freq: f32,
        #[serde(default = "d1f")]
        q: f32,
        #[serde(default)]
        gain: f32,
        #[serde(default)]
        low_shelf: f32,
        #[serde(default = "d100f")]
        low_freq: f32,
    },
    LegacyGroove {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        source: u8,
        #[serde(default = "d1f")]
        grain_ms: f32,
        #[serde(default)]
        grid: u8,
        #[serde(default = "d50f")]
        swing: f32,
        #[serde(default)]
        accent: f32,
        #[serde(default = "d120f")]
        bpm: f32,
    },
    LegacyGuitarAmp {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        amp_model: u8,
        #[serde(default)]
        eq_model: u8,
        #[serde(default)]
        speaker: u8,
        #[serde(default = "d50f")]
        gain: f32,
        #[serde(default = "d50f")]
        bass: f32,
        #[serde(default = "d50f")]
        mids: f32,
        #[serde(default = "d50f")]
        treble: f32,
        #[serde(default = "d50f")]
        presence: f32,
        #[serde(default = "d50f")]
        master: f32,
        #[serde(default)]
        output: f32,
        #[serde(default)]
        tremolo_on: bool,
        #[serde(default)]
        trem_vib: bool,
        #[serde(default = "d3f")]
        tremolo_rate: f32,
        #[serde(default = "d50f")]
        tremolo_depth: f32,
        #[serde(default)]
        sync: bool,
        #[serde(default = "d120f")]
        bpm: f32,
        #[serde(default)]
        reverb_on: bool,
        #[serde(default)]
        reverb_type: u8,
        #[serde(default = "d30f")]
        reverb_level: f32,
        #[serde(default = "d50f")]
        mic_position: f32,
        #[serde(default)]
        mic_type: u8,
    },
    LegacySpeech {
        #[serde(default)]
        enabled: bool,
        #[serde(default = "dmm40f")]
        denoise: f32,
        #[serde(default)]
        mic_correction: bool,
        #[serde(default)]
        mic_model: u8,
        #[serde(default)]
        voice_enhance: bool,
        #[serde(default)]
        enhance_mode: u8,
    },
    // ── Amplificatori (Fase 24) ──
    AmpDesigner {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        model: u8,
        #[serde(default)]
        amp: u8,
        #[serde(default)]
        cabinet: u8,
        #[serde(default)]
        eq_type: u8,
        #[serde(default = "d5f")]
        gain: f32,
        #[serde(default = "d5f")]
        presence: f32,
        #[serde(default = "d5f")]
        master: f32,
        #[serde(default)]
        bass: f32,
        #[serde(default)]
        mids: f32,
        #[serde(default)]
        treble: f32,
        #[serde(default)]
        output: f32,
        #[serde(default)]
        reverb_on: bool,
        #[serde(default)]
        reverb_type: u8,
        #[serde(default = "d30f")]
        reverb_level: f32,
        #[serde(default)]
        trem_on: bool,
        #[serde(default)]
        trem_vib: bool,
        #[serde(default = "d50f")]
        depth: f32,
        #[serde(default = "d5f")]
        speed: f32,
        #[serde(default)]
        sync: bool,
        #[serde(default)]
        mic_type: u8,
        #[serde(default)]
        mic_x: f32,
        #[serde(default)]
        mic_y: f32,
    },
    BassAmpDesigner {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        amp: u8,
        #[serde(default)]
        cabinet: u8,
        #[serde(default)]
        channel: u8,
        #[serde(default)]
        bright: bool,
        #[serde(default = "d5f")]
        gain: f32,
        #[serde(default = "d5f")]
        master: f32,
        #[serde(default)]
        output: f32,
        #[serde(default = "dtrue")]
        eq_on: bool,
        #[serde(default)]
        bass: f32,
        #[serde(default)]
        mids: f32,
        #[serde(default)]
        treble: f32,
        #[serde(default)]
        low_sw: u8,
        #[serde(default)]
        mid123: u8,
        #[serde(default)]
        high_sw: u8,
        #[serde(default = "d5f")]
        di_boost: f32,
        #[serde(default)]
        di_hf_cut: bool,
        #[serde(default)]
        di_tone: u8,
        #[serde(default = "dtrue")]
        di_tone_on: bool,
        #[serde(default)]
        blend: f32,
        #[serde(default)]
        comp_on: bool,
        #[serde(default)]
        comp_hard: bool,
        #[serde(default = "d5f")]
        comp_amount: f32,
        #[serde(default)]
        comp_gain: f32,
        #[serde(default)]
        add_eq_on: bool,
        #[serde(default)]
        add_eq_type: u8,
        #[serde(default)]
        add_eq_post: bool,
        #[serde(default = "d_bass_graphic")]
        graphic: [f32; BASS_GRAPHIC_BANDS],
        #[serde(default)]
        hi_gain: f32,
        #[serde(default = "d2000f")]
        hi_freq: f32,
        #[serde(default = "d1f")]
        hi_q: f32,
        #[serde(default)]
        lo_gain: f32,
        #[serde(default = "d250f")]
        lo_freq: f32,
        #[serde(default = "d1f")]
        lo_q: f32,
        #[serde(default)]
        mic_type: u8,
        #[serde(default)]
        mic_x: f32,
        #[serde(default)]
        mic_y: f32,
    },
    // ── Stompbox e Pedalboard (Fase 24) ──
    Stomp {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        pedal: u8,
        #[serde(default)]
        p: Vec<f32>,
    },
    Pedalboard {
        #[serde(default)]
        enabled: bool,
        /// Selettore per ogni slot: 0 = vuoto, `id + 1` = stompbox `id`,
        /// `BOARD_SPLITTER` / `BOARD_MIXER` = utility.
        #[serde(default)]
        slots: Vec<u8>,
        /// Valori dei controlli di ogni slot (pedale o utility).
        #[serde(default)]
        params: Vec<Vec<f32>>,
        /// Bus di ogni slot: 0 = A, 1 = B.
        #[serde(default)]
        bus: Vec<u8>,
        /// Otto Macro A–H: `[bersaglio, valore]`; bersaglio 0 = libero,
        /// altrimenti `slot * 32 + parametro + 1`.
        #[serde(default)]
        macros: Vec<[f32; 2]>,
    },
    // ── Multi-effetti e Mastering Assistant (Fase 24) ──
    PhatFx {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        params: PhatFxParams,
    },
    RemixFx {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        params: RemixFxParams,
    },
    StepFx {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        params: StepFxParams,
    },
    BeatBreaker {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        params: BeatBreakerParams,
    },
    MasteringAssistant {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        params: MasteringParams,
    },
}

// ── Tabelle parametri (automazione e superfici) ─────────────────────────────

const fn p(it: &'static str, en: &'static str, min: f32, max: f32, default: f32, unit: &'static str, log: bool) -> BuiltinParam {
    BuiltinParam { it, en, min, max, default, unit, log }
}

const P_FREQ: BuiltinParam = p("Frequenza", "Frequency", 20.0, 20000.0, 1000.0, " Hz", true);
const P_GAIN: BuiltinParam = p("Guadagno", "Gain", -24.0, 24.0, 0.0, " dB", false);
const P_Q: BuiltinParam = p("Q", "Q", 0.1, 100.0, 0.71, "", false);

/// 8 bande × (frequenza, guadagno, q) + Master Gain.
/// Parametri di Channel EQ / Linear Phase EQ: frequenza, guadagno (pendenza per i
/// filtri di taglio), Q per le 8 bande, guadagno generale, poi l'accensione delle bande
/// (in coda, per non spostare gli indici già salvati nei progetti).
static EQ_PARAMS: [BuiltinParam; 46] = [
    p("Frequenza Low Cut", "Low Cut Frequency", 20.0, 20000.0, 20.0, " Hz", true),
    p("Pendenza Low Cut", "Low Cut Slope", 6.0, 48.0, 12.0, " dB/Oct", false),
    p("Q Low Cut", "Low Cut Q", 0.1, 100.0, 0.70858785, "", true),
    p("Frequenza Low Shelf", "Low Shelf Frequency", 20.0, 20000.0, 75.0, " Hz", true),
    p("Guadagno Low Shelf", "Low Shelf Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Q Low Shelf", "Low Shelf Q", 0.1, 2.0, 1.0, "", true),
    p("Frequenza Peak 1", "Peak 1 Frequency", 20.0, 20000.0, 100.0, " Hz", true),
    p("Guadagno Peak 1", "Peak 1 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Q Peak 1", "Peak 1 Q", 0.1, 100.0, 0.60190446, "", true),
    p("Frequenza Peak 2", "Peak 2 Frequency", 20.0, 20000.0, 250.0, " Hz", true),
    p("Guadagno Peak 2", "Peak 2 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Q Peak 2", "Peak 2 Q", 0.1, 100.0, 0.29678432, "", true),
    p("Frequenza Peak 3", "Peak 3 Frequency", 20.0, 20000.0, 1040.0, " Hz", true),
    p("Guadagno Peak 3", "Peak 3 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Q Peak 3", "Peak 3 Q", 0.1, 100.0, 0.41131375, "", true),
    p("Frequenza Peak 4", "Peak 4 Frequency", 20.0, 20000.0, 2500.0, " Hz", true),
    p("Guadagno Peak 4", "Peak 4 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Q Peak 4", "Peak 4 Q", 0.1, 100.0, 0.20280872, "", true),
    p("Frequenza High Shelf", "High Shelf Frequency", 20.0, 20000.0, 7500.0, " Hz", true),
    p("Guadagno High Shelf", "High Shelf Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Q High Shelf", "High Shelf Q", 0.1, 2.0, 1.0, "", true),
    p("Frequenza High Cut", "High Cut Frequency", 20.0, 20000.0, 20000.0, " Hz", true),
    p("Pendenza High Cut", "High Cut Slope", 6.0, 48.0, 24.0, " dB/Oct", false),
    p("Q High Cut", "High Cut Q", 0.1, 100.0, 0.70858785, "", true),
    p("Guadagno generale", "Master Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Low Cut attivo", "Low Cut On", 0.0, 1.0, 0.0, "", false),
    p("Low Shelf attivo", "Low Shelf On", 0.0, 1.0, 1.0, "", false),
    p("Peak 1 attivo", "Peak 1 On", 0.0, 1.0, 1.0, "", false),
    p("Peak 2 attivo", "Peak 2 On", 0.0, 1.0, 1.0, "", false),
    p("Peak 3 attivo", "Peak 3 On", 0.0, 1.0, 1.0, "", false),
    p("Peak 4 attivo", "Peak 4 On", 0.0, 1.0, 1.0, "", false),
    p("High Shelf attivo", "High Shelf On", 0.0, 1.0, 1.0, "", false),
    p("High Cut attivo", "High Cut On", 0.0, 1.0, 0.0, "", false),
    // 33–45: parametri della vista Controlli di Logic oltre alle bande (plugin_params/ChannelEQ.json).
    p("Analyzer On/Off", "Analyzer On/Off", 0.0, 1.0, 1.0, "", false),
    p("Analyzer Resolution", "Analyzer Resolution", 0.0, 2.0, 1.0, "", false),
    p("Analyzer Top", "Analyzer Top", -40.0, 20.0, 0.0, " dB", false),
    p("Analyzer Position", "Analyzer Position", 0.0, 1.0, 1.0, "", false),
    p("Analyzer Mode", "Analyzer Mode", 0.0, 1.0, 0.0, "", false),
    p("Analyzer Decay", "Analyzer Decay", 0.0, 30.0, 10.0, " dB/s", false),
    p("Gain-Q Coupling", "Gain-Q Coupling", 0.0, 1.0, 1.0, "", false),
    p("Gain-Q Couple Mode", "Gain-Q Couple Mode", 0.0, 6.0, 5.0, "", false),
    p("Oversampling", "Oversampling", 0.0, 1.0, 0.0, "", false),
    p("Visualize Master Gain", "Visualize Master Gain", 0.0, 1.0, 1.0, "", false),
    p("EQ dB Scale Mode", "EQ dB Scale Mode", 0.0, 3.0, 1.0, "", false),
    p("EQ Scale Shift", "EQ Scale Shift", -5.0, 5.0, 0.0, "", false),
    p("Analyzer Range", "Analyzer Range", 0.0, 1.0, 0.0, "", false),
];

static MATCH_PARAMS: [BuiltinParam; 29] = [
    p("Freq. 1", "Freq 1", 40.0, 12800.0, 40.0, " Hz", true),
    p("Freq. 2", "Freq 2", 40.0, 12800.0, 80.0, " Hz", true),
    p("Freq. 3", "Freq 3", 40.0, 12800.0, 160.0, " Hz", true),
    p("Freq. 4", "Freq 4", 40.0, 12800.0, 320.0, " Hz", true),
    p("Freq. 5", "Freq 5", 40.0, 12800.0, 640.0, " Hz", true),
    p("Freq. 6", "Freq 6", 40.0, 12800.0, 1280.0, " Hz", true),
    p("Freq. 7", "Freq 7", 40.0, 12800.0, 2560.0, " Hz", true),
    p("Freq. 8", "Freq 8", 40.0, 12800.0, 5120.0, " Hz", true),
    p("Guadagno 1", "Gain 1", -12.0, 12.0, 0.0, " dB", false),
    p("Guadagno 2", "Gain 2", -12.0, 12.0, 0.0, " dB", false),
    p("Guadagno 3", "Gain 3", -12.0, 12.0, 0.0, " dB", false),
    p("Guadagno 4", "Gain 4", -12.0, 12.0, 0.0, " dB", false),
    p("Guadagno 5", "Gain 5", -12.0, 12.0, 0.0, " dB", false),
    p("Guadagno 6", "Gain 6", -12.0, 12.0, 0.0, " dB", false),
    p("Guadagno 7", "Gain 7", -12.0, 12.0, 0.0, " dB", false),
    p("Guadagno 8", "Gain 8", -12.0, 12.0, 0.0, " dB", false),
    p("Match", "Match", 0.0, 1.0, 0.0, "", false),
    p("Applica", "Apply", -100.0, 200.0, 100.0, " %", false),
    p("Fase", "Phase", 0.0, 2.0, 0.0, "", false),
    p("Ease-In", "Ease-In", 0.0, 1.0, 0.0, "", false),
    p("Ease-In basso", "Ease-In Low", 20.0, 2000.0, 20.0, " Hz", true),
    p("Ease-In alto", "Ease-In High", 20.0, 2000.0, 200.0, " Hz", true),
    p("Ease-Out", "Ease-Out", 0.0, 1.0, 0.0, "", false),
    p("Ease-Out basso", "Ease-Out Low", 1000.0, 20000.0, 5000.0, " Hz", true),
    p("Ease-Out alto", "Ease-Out High", 1000.0, 20000.0, 20000.0, " Hz", true),
    p("Limite boost", "Limit Boost", 0.0, 1.0, 0.0, "", false),
    p("Boost massimo", "Limit Boost Max", 0.0, 24.0, 6.0, " dB", false),
    p("Limite taglio", "Limit Cut", 0.0, 1.0, 0.0, "", false),
    p("Taglio massimo", "Limit Cut Max", 0.0, 24.0, 6.0, " dB", false),
];

static SINGLE_PARAMS: [BuiltinParam; 3] = [P_FREQ, P_GAIN, P_Q];

static VINTAGE_PARAMS: [BuiltinParam; 44] = [
    p("Modello", "Model", 0.0, 2.0, 0.0, "", false),
    p("Drive", "Drive", 0.0, 24.0, 0.0, " dB", false),
    p("Stadio uscita", "Output Model", 0.0, 3.0, 0.0, "", false),
    p("Fase", "Phase", 0.0, 1.0, 0.0, "", false),
    p("Volume", "Volume", -25.0, 25.0, 0.0, " dB", false),
    // --- Console ---
    p("Console attivo", "Console In/Out", 0.0, 1.0, 1.0, "", false),
    p("Taglio bassi", "Low Cut", 0.0, 1.0, 0.0, "", false),
    p("Freq. taglio bassi", "Low Cut Freq", 50.0, 300.0, 50.0, " Hz", true),
    p("Bassi attivi", "Low On", 0.0, 1.0, 1.0, "", false),
    p("Guadagno bassi", "Low Gain", -16.0, 16.0, 0.0, " dB", false),
    p("Freq. bassi", "Low Freq", 35.0, 220.0, 60.0, " Hz", true),
    p("Medi attivi", "Mid On", 0.0, 1.0, 1.0, "", false),
    p("Guadagno medi", "Mid Gain", -18.0, 18.0, 0.0, " dB", false),
    p("Freq. medi", "Mid Freq", 360.0, 7200.0, 700.0, " Hz", true),
    p("Alti attivi", "High On", 0.0, 1.0, 1.0, "", false),
    p("Guadagno alti", "High Gain", -16.0, 16.0, 0.0, " dB", false),
    // --- Graphic ---
    p("Graphic attivo", "Graphic In/Out", 0.0, 1.0, 1.0, "", false),
    p("Accordatura", "Tune", -12.0, 12.0, 0.0, " st", false),
    p("Banda 31 Hz", "Band 31 Hz", -12.0, 12.0, 0.0, " dB", false),
    p("Banda 63 Hz", "Band 63 Hz", -12.0, 12.0, 0.0, " dB", false),
    p("Banda 125 Hz", "Band 125 Hz", -12.0, 12.0, 0.0, " dB", false),
    p("Banda 250 Hz", "Band 250 Hz", -12.0, 12.0, 0.0, " dB", false),
    p("Banda 500 Hz", "Band 500 Hz", -12.0, 12.0, 0.0, " dB", false),
    p("Banda 1 kHz", "Band 1 kHz", -12.0, 12.0, 0.0, " dB", false),
    p("Banda 2 kHz", "Band 2 kHz", -12.0, 12.0, 0.0, " dB", false),
    p("Banda 4 kHz", "Band 4 kHz", -12.0, 12.0, 0.0, " dB", false),
    p("Banda 8 kHz", "Band 8 kHz", -12.0, 12.0, 0.0, " dB", false),
    p("Banda 16 kHz", "Band 16 kHz", -12.0, 12.0, 0.0, " dB", false),
    // --- Tube ---
    p("Sezione alta attiva", "Upper In/Out", 0.0, 1.0, 1.0, "", false),
    p("Boost bassi", "Low Boost", 0.0, 13.5, 0.0, " dB", false),
    p("Attenua bassi", "Low Atten", 0.0, 17.5, 0.0, " dB", false),
    p("Freq. bassi", "Low Freq", 20.0, 100.0, 60.0, " Hz", true),
    p("Boost alti", "High Boost", 0.0, 18.0, 0.0, " dB", false),
    p("Larghezza alti", "High Bandwidth", 0.0, 1.0, 0.5, "", false),
    p("Freq. alti", "High Freq", 1000.0, 16000.0, 5000.0, " Hz", true),
    p("Attenua alti", "High Atten", 0.0, 16.0, 0.0, " dB", false),
    p("Freq. shelf alti", "High Atten Sel", 5000.0, 20000.0, 10000.0, " Hz", true),
    p("Sezione bassa attiva", "Lower In/Out", 0.0, 1.0, 1.0, "", false),
    p("Freq. bassi bassa", "Lower Low Freq", 200.0, 1000.0, 500.0, " Hz", true),
    p("Picco bassi", "Low Peak", 0.0, 10.0, 0.0, " dB", false),
    p("Freq. dip", "Dip Freq", 200.0, 5000.0, 1000.0, " Hz", true),
    p("Dip", "Dip", 0.0, 10.0, 0.0, " dB", false),
    p("Freq. alti bassa", "Lower High Freq", 1500.0, 5000.0, 3000.0, " Hz", true),
    p("Picco alti", "High Peak", 0.0, 8.0, 0.0, " dB", false),
];

// Range e default di Logic (plugin_params/Compressor.json). Nomi come nella vista Controlli di
// Logic (in inglese anche in italiano); i passi sono in `logicpar::COMPRESSOR`. Gli indici 0–19
// restano quelli dei progetti già salvati, 20–23 sono i parametri aggiunti dopo l'audit.
static COMP_PARAMS: [BuiltinParam; 24] = [
    p("Circuit Type", "Circuit Type", 0.0, 6.0, 0.0, "", false),
    p("Threshold", "Threshold", -50.0, 0.0, -20.0, " dB", false),
    p("Ratio", "Ratio", 1.0, 30.0, 2.1, ":1", true),
    p("Attack", "Attack", 0.0, 200.0, 15.0, " ms", false),
    p("Release", "Release", 5.0, 5000.0, 51.0, " ms", true),
    p("Knee", "Knee", 0.0, 1.0, 0.7, "", false),
    p("Mix", "Mix", 0.0, 1.0, 1.0, "", false),
    p("Frequency", "Frequency", 16.3516, 19912.0, 7040.0, " Hz", true),
    p("Auto Gain", "Auto Gain", 0.0, 2.0, 2.0, "", false),
    p("Make Up", "Make Up", -20.0, 50.0, 0.0, " dB", false),
    p("Input Gain", "Input Gain", -30.0, 30.0, 0.0, " dB", false),
    p("Auto Release", "Auto Release", 0.0, 1.0, 1.0, "", false),
    p("Mode", "Mode", 0.0, 4.0, 0.0, "", false),
    p("Q", "Q", 0.5, 5.0, 1.0, "", true),
    p("Gain", "Gain", -24.0, 24.0, 0.0, " dB", false),
    p("State", "State", 0.0, 2.0, 0.0, "", false),
    p("Limiter On", "Limiter On", 0.0, 1.0, 0.0, "", false),
    p("Limiter Threshold", "Limiter Threshold", -10.0, 0.0, 0.0, " dB", false),
    p("Distortion", "Distortion", 0.0, 3.0, 0.0, "", false),
    p("Output Gain", "Output Gain", -30.0, 30.0, 0.0, " dB", false),
    p("Peak/RMS", "Peak/RMS", 0.0, 1.0, 1.0, "", false),
    p("Side Chain Detection", "Side Chain Detection", 0.0, 1.0, 0.0, "", false),
    p("Display Select", "Display Select", 0.0, 1.0, 0.0, "", false),
    p("View Select", "View Select", 0.0, 1.0, 1.0, "", false),
];

static LIM_PARAMS: [BuiltinParam; 8] = [
    p("Soglia", "Threshold", -12.0, 0.0, -0.2, " dB", false),
    p("Guadagno", "Gain", -12.0, 24.0, 0.0, " dB", false),
    p("Anticipo", "Lookahead", 0.1, 10.0, 5.0, " ms", true),
    p("Rilascio", "Release", 10.0, 1000.0, 100.0, " ms", true),
    p("Gomito morbido", "Soft Knee", 0.0, 1.0, 1.0, "", false),
    p("Livello uscita", "Output Level", -12.0, 12.0, 0.0, " dB", false),
    p("Modalità", "Mode", 0.0, 1.0, 0.0, "", false),
    p("True Peak", "True Peak", 0.0, 1.0, 0.0, "", false),
];

static ADAPT_PARAMS: [BuiltinParam; 5] = [
    p("Guadagno", "Gain", -6.0, 12.0, 0.0, " dB", false),
    p("Soffitto uscita", "Out Ceiling", -12.0, 0.0, -0.2, " dB", false),
    p("Anticipo", "Lookahead", 0.1, 10.0, 5.0, " ms", true),
    p("Rimuovi DC", "Remove DC", 0.0, 1.0, 0.0, "", false),
    p("True Peak", "True Peak", 0.0, 1.0, 0.0, "", false),
];

static MULTI_PARAMS: [BuiltinParam; 58] = [
    p("Incroci 1", "Crossover 1", 40.0, 800.0, 200.0, " Hz", true),
    p("Incroci 2", "Crossover 2", 200.0, 4000.0, 1000.0, " Hz", true),
    p("Incroci 3", "Crossover 3", 2000.0, 16000.0, 6000.0, " Hz", true),
    p("Attiva banda 1", "Band 1 On", 0.0, 1.0, 1.0, "", false),
    p("Bypass banda 1", "Band 1 Bypass", 0.0, 1.0, 0.0, "", false),
    p("Solo banda 1", "Band 1 Solo", 0.0, 1.0, 0.0, "", false),
    p("Soglia compressione 1", "Band 1 Thresh", -60.0, 0.0, -24.0, " dB", false),
    p("Rapporto compressione 1", "Band 1 Ratio", 1.0, 20.0, 2.0, ":1", false),
    p("Guadagno banda 1", "Band 1 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Espansione banda 1", "Band 1 Expansion", 0.0, 1.0, 0.0, "", false),
    p("Soglia esp. banda 1", "Band 1 Exp Thresh", -60.0, 0.0, -50.0, " dB", false),
    p("Rapporto esp. banda 1", "Band 1 Exp Ratio", 1.0, 20.0, 2.0, ":1", false),
    p("Riduzione esp. banda 1", "Band 1 Exp Reduction", 0.0, 60.0, 12.0, " dB", false),
    p("Attacco banda 1", "Band 1 Attack", 0.1, 100.0, 10.0, " ms", true),
    p("Rilascio banda 1", "Band 1 Release", 5.0, 1000.0, 120.0, " ms", true),
    p("Peak/RMS banda 1", "Band 1 Peak/RMS", 0.0, 200.0, 10.0, " ms", false),
    p("Attiva banda 2", "Band 2 On", 0.0, 1.0, 1.0, "", false),
    p("Bypass banda 2", "Band 2 Bypass", 0.0, 1.0, 0.0, "", false),
    p("Solo banda 2", "Band 2 Solo", 0.0, 1.0, 0.0, "", false),
    p("Soglia compressione 2", "Band 2 Thresh", -60.0, 0.0, -24.0, " dB", false),
    p("Rapporto compressione 2", "Band 2 Ratio", 1.0, 20.0, 2.0, ":1", false),
    p("Guadagno banda 2", "Band 2 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Espansione banda 2", "Band 2 Expansion", 0.0, 1.0, 0.0, "", false),
    p("Soglia esp. banda 2", "Band 2 Exp Thresh", -60.0, 0.0, -50.0, " dB", false),
    p("Rapporto esp. banda 2", "Band 2 Exp Ratio", 1.0, 20.0, 2.0, ":1", false),
    p("Riduzione esp. banda 2", "Band 2 Exp Reduction", 0.0, 60.0, 12.0, " dB", false),
    p("Attacco banda 2", "Band 2 Attack", 0.1, 100.0, 10.0, " ms", true),
    p("Rilascio banda 2", "Band 2 Release", 5.0, 1000.0, 120.0, " ms", true),
    p("Peak/RMS banda 2", "Band 2 Peak/RMS", 0.0, 200.0, 10.0, " ms", false),
    p("Attiva banda 3", "Band 3 On", 0.0, 1.0, 1.0, "", false),
    p("Bypass banda 3", "Band 3 Bypass", 0.0, 1.0, 0.0, "", false),
    p("Solo banda 3", "Band 3 Solo", 0.0, 1.0, 0.0, "", false),
    p("Soglia compressione 3", "Band 3 Thresh", -60.0, 0.0, -24.0, " dB", false),
    p("Rapporto compressione 3", "Band 3 Ratio", 1.0, 20.0, 2.0, ":1", false),
    p("Guadagno banda 3", "Band 3 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Espansione banda 3", "Band 3 Expansion", 0.0, 1.0, 0.0, "", false),
    p("Soglia esp. banda 3", "Band 3 Exp Thresh", -60.0, 0.0, -50.0, " dB", false),
    p("Rapporto esp. banda 3", "Band 3 Exp Ratio", 1.0, 20.0, 2.0, ":1", false),
    p("Riduzione esp. banda 3", "Band 3 Exp Reduction", 0.0, 60.0, 12.0, " dB", false),
    p("Attacco banda 3", "Band 3 Attack", 0.1, 100.0, 10.0, " ms", true),
    p("Rilascio banda 3", "Band 3 Release", 5.0, 1000.0, 120.0, " ms", true),
    p("Peak/RMS banda 3", "Band 3 Peak/RMS", 0.0, 200.0, 10.0, " ms", false),
    p("Attiva banda 4", "Band 4 On", 0.0, 1.0, 1.0, "", false),
    p("Bypass banda 4", "Band 4 Bypass", 0.0, 1.0, 0.0, "", false),
    p("Solo banda 4", "Band 4 Solo", 0.0, 1.0, 0.0, "", false),
    p("Soglia compressione 4", "Band 4 Thresh", -60.0, 0.0, -24.0, " dB", false),
    p("Rapporto compressione 4", "Band 4 Ratio", 1.0, 20.0, 2.0, ":1", false),
    p("Guadagno banda 4", "Band 4 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Espansione banda 4", "Band 4 Expansion", 0.0, 1.0, 0.0, "", false),
    p("Soglia esp. banda 4", "Band 4 Exp Thresh", -60.0, 0.0, -50.0, " dB", false),
    p("Rapporto esp. banda 4", "Band 4 Exp Ratio", 1.0, 20.0, 2.0, ":1", false),
    p("Riduzione esp. banda 4", "Band 4 Exp Reduction", 0.0, 60.0, 12.0, " dB", false),
    p("Attacco banda 4", "Band 4 Attack", 0.1, 100.0, 10.0, " ms", true),
    p("Rilascio banda 4", "Band 4 Release", 5.0, 1000.0, 120.0, " ms", true),
    p("Peak/RMS banda 4", "Band 4 Peak/RMS", 0.0, 200.0, 10.0, " ms", false),
    p("Auto Gain", "Auto Gain", 0.0, 1.0, 0.0, "", false),
    p("Anticipo", "Lookahead", 0.0, 20.0, 0.0, " ms", false),
    p("Trim uscita", "Output Trim", -24.0, 24.0, 0.0, " dB", false),
];
static GATE_PARAMS: [BuiltinParam; 13] = [
    p("Soglia", "Threshold", -70.0, 0.0, -50.0, " dB", false),
    p("Riduzione", "Reduction", -60.0, 20.0, -60.0, " dB", false),
    p("Attacco", "Attack", 0.1, 100.0, 1.0, " ms", true),
    p("Mantenimento", "Hold", 0.0, 500.0, 10.0, " ms", false),
    p("Rilascio", "Release", 5.0, 1000.0, 100.0, " ms", true),
    p("Isteresi", "Hysteresis", 0.0, 12.0, 2.0, " dB", false),
    p("Anticipo", "Lookahead", 0.0, 10.0, 2.5, " ms", false),
    p("Modalità", "Mode", 0.0, 1.0, 0.0, "", false),
    p("Caratteristica", "Characteristics", 0.0, 1.0, 0.0, "", false),
    p("Monitor", "Monitor", 0.0, 1.0, 0.0, "", false),
    p("Filtro", "Filter", 0.0, 1.0, 0.0, "", false),
    p("Taglio alto", "High Cutoff", 1000.0, 20000.0, 12000.0, " Hz", true),
    p("Taglio basso", "Low Cutoff", 20.0, 1000.0, 100.0, " Hz", true),
];

static EXP_PARAMS: [BuiltinParam; 9] = [
    p("Soglia", "Threshold", -60.0, 0.0, -30.0, " dB", false),
    p("Rapporto", "Ratio", 0.5, 1.0, 1.0, "", false),
    p("Guadagno", "Gain", -20.0, 20.0, 0.0, " dB", false),
    p("Auto Gain", "Auto Gain", 0.0, 1.0, 0.0, "", false),
    p("Gomito", "Knee", 0.0, 24.0, 6.0, " dB", false),
    p("Attacco", "Attack", 0.1, 100.0, 5.0, " ms", true),
    p("Rilascio", "Release", 10.0, 1000.0, 150.0, " ms", true),
    p("Clip uscita", "Output Clip", 0.0, 2.0, 0.0, "", false),
    p("Peak/RMS", "Peak/RMS", 0.0, 1.0, 0.0, "", false),
];

static ENV_PARAMS: [BuiltinParam; 7] = [
    p("Soglia", "Threshold", -60.0, 0.0, -60.0, " dB", false),
    p("Guadagno attacco", "Attack Gain", -100.0, 100.0, 0.0, " %", false),
    p("Tempo attacco", "Attack Time", 0.1, 200.0, 20.0, " ms", true),
    p("Tempo rilascio", "Release Time", 1.0, 5000.0, 1500.0, " ms", true),
    p("Guadagno rilascio", "Release Gain", -100.0, 100.0, 0.0, " %", false),
    p("Livello uscita", "Out Level", -24.0, 24.0, 0.0, " dB", false),
    p("Anticipo", "Lookahead", 0.0, 10.0, 0.0, " ms", false),
];

static DEESS_PARAMS: [BuiltinParam; 7] = [
    p("Frequenza", "Frequency", 2000.0, 12000.0, 6500.0, " Hz", true),
    p("Soglia", "Threshold", -40.0, 0.0, -24.0, " dB", false),
    p("Riduzione massima", "Max Reduction", 0.0, 30.0, 12.0, " dB", false),
    p("Modalità", "Mode", 0.0, 1.0, 0.0, "", false),
    p("Intervallo", "Range", 0.0, 1.0, 0.0, "", false),
    p("Filtro", "Filter", 0.0, 1.0, 0.0, "", false),
    p("Filter Solo", "Filter Solo", 0.0, 1.0, 0.0, "", false),
];

static GAIN_PARAMS: [BuiltinParam; 6] = [
    p("Guadagno", "Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Fase sinistro", "Phase L", 0.0, 1.0, 0.0, "", false),
    p("Fase destro", "Phase R", 0.0, 1.0, 0.0, "", false),
    p("Bilanciamento", "Balance", -1.0, 1.0, 0.0, "", false),
    p("Scambia L/R", "Swap L/R", 0.0, 1.0, 0.0, "", false),
    p("Mono", "Mono", 0.0, 1.0, 0.0, "", false),
];

static IO_PARAMS: [BuiltinParam; 5] = [
    p("Guadagno", "Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Volume ingresso", "Input Volume", -24.0, 24.0, 0.0, " dB", false),
    p("Dry/Wet", "Dry/Wet", 0.0, 1.0, 1.0, "", false),
    p("Offset latenza", "Latency Offset", -100.0, 100.0, 0.0, " ms", false),
    p("Formato M/S", "Mid/Side", 0.0, 1.0, 0.0, "", false),
];

static OSC_PARAMS: [BuiltinParam; 13] = [
    p("Modalità", "Mode", 0.0, 1.0, 0.0, "", false),
    p("Forma d'onda", "Waveform", 0.0, 4.0, 0.0, "", false),
    p("Frequenza", "Frequency", 10.0, 20000.0, 1000.0, " Hz", true),
    p("Livello", "Level", -60.0, 0.0, -12.0, " dB", false),
    p("Attenua", "Dim", 0.0, 1.0, 0.0, "", false),
    p("Decorrelato", "Decorrelated", 0.0, 1.0, 0.0, "", false),
    p("Anti-aliasing", "Anti-aliased", 0.0, 1.0, 0.0, "", false),
    p("Durata spazzata", "Sweep Time", 0.1, 30.0, 1.0, " s", true),
    p("Scala spazzata", "Sweep Scale", 0.0, 1.0, 1.0, "", false),
    p("Frequenza iniziale", "Start Frequency", 20.0, 20000.0, 20.0, " Hz", true),
    p("Frequenza finale", "End Frequency", 20.0, 20000.0, 20000.0, " Hz", true),
    p("Trigger", "Trigger Mode", 0.0, 1.0, 0.0, "", false),
    p("Avvia", "Trigger", 0.0, 1.0, 0.0, "", false),
];

static TUNER_PARAMS: [BuiltinParam; 2] = [
    p("Riferimento", "Reference Tuning", 410.0, 470.0, 440.0, " Hz", false),
    p("Muto", "Mute", 0.0, 1.0, 0.0, "", false),
];

static DOWN_PARAMS: [BuiltinParam; 5] = [
    p("Guadagno", "Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Formato", "Format", 0.0, 1.0, 0.0, "", false),
    p("Livello sinistro", "Left Level", -60.0, 6.0, 0.0, " dB", false),
    p("Livello destro", "Right Level", -60.0, 6.0, 0.0, " dB", false),
    p("Livello mono", "Mono Level", -60.0, 6.0, 0.0, " dB", false),
];

static LEVEL_PARAMS: [BuiltinParam; 2] = [
    p("Modalità", "Mode", 0.0, 4.0, 0.0, "", false),
    p("Livello target", "Target Level", -60.0, 0.0, -20.0, " dB", false),
];

static LOUD_PARAMS: [BuiltinParam; 3] = [
    p("Livello target", "Target Level", -30.0, 0.0, -23.0, " LUFS", false),
    p("Avvia/Pausa", "Start/Pause", 0.0, 1.0, 1.0, "", false),
    p("Vista verticale", "Vertical View", 0.0, 1.0, 1.0, "", false),
];

static MULTIM_PARAMS: [BuiltinParam; 5] = [
    p("Vista", "View", 0.0, 2.0, 2.0, "", false),
    p("Top", "Top", -40.0, 0.0, 0.0, " dB", false),
    p("Range", "Range", 10.0, 90.0, 60.0, " dB", false),
    p("Rilevamento", "Detection", 0.0, 3.0, 2.0, "", false),
    p("Modo", "Mode", 0.0, 2.0, 0.0, "", false),
];

static CORR_PARAMS: [BuiltinParam; 2] = [
    p("Reazione", "Reaction", 0.0, 2.0, 1.0, "", false),
    p("Vista verticale", "Vertical View", 0.0, 1.0, 1.0, "", false),
];

static BPM_PARAMS: [BuiltinParam; 1] = [
    p("Moltiplicatore", "Multiplier", 0.0, 2.0, 0.0, "", false),
];

static TAPE_PARAMS: [BuiltinParam; 20] = [
    p("Tempo Sync", "Tempo Sync", 0.0, 1.0, 1.0, "", false),
    p("Nota", "Note (legacy)", 0.0, 20.0, 12.0, "", false),
    p("Delay Time", "Delay Time", 0.1, 2000.0, 666.6, " ms", true),
    p("Deviation", "Deviation", -34.0, 50.0, 0.0, " %", false),
    p("Smoothing", "Smoothing", 0.0, 1000.0, 40.0, " ms", false),
    p("Clip Threshold", "Clip Threshold", -20.0, 20.0, -5.4, " dB", false),
    p("Spread", "Spread", -100.0, 100.0, 0.0, "", false),
    p("Tape Head Mode", "Tape Head Mode", 0.0, 1.0, 0.0, "", false),
    p("Low Cut", "Low Cut", 20.0, 20000.0, 520.0, " Hz", true),
    p("High Cut", "High Cut", 20.0, 20000.0, 1500.0, " Hz", true),
    p("LFO Rate", "LFO Rate", 0.0, 10.0, 0.38, " Hz", false),
    p("LFO Intensity", "LFO Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Flutter Rate", "Flutter Rate", 0.0, 10.0, 1.6, " Hz", false),
    p("Flutter Intensity", "Flutter Intensity", 0.0, 100.0, 13.0, " %", false),
    p("Feedback", "Feedback", 0.0, 600.0, 61.0, " %", false),
    p("Freeze", "Freeze", 0.0, 1.0, 0.0, "", false),
    p("Dry", "Dry", 0.0, 100.0, 90.0, " %", false),
    p("Wet", "Wet", 0.0, 100.0, 30.0, " %", false),
    p("Sync Time", "Sync Time", 0.02, 2.25, 0.25, "", false),
    p("Note", "Note", 0.0, 16.0, 8.0, "", false),
];

static ECHO_PARAMS: [BuiltinParam; 5] = [
    p("Nota", "Note", 0.0, 20.0, 12.0, "", false),
    p("Feedback", "Feedback", 0.0, 100.0, 50.0, " %", false),
    p("Colore", "Color", 0.0, 100.0, 50.0, " %", false),
    p("Dry", "Dry", 0.0, 100.0, 100.0, " %", false),
    p("Wet", "Wet", 0.0, 100.0, 50.0, " %", false),
];

static SAMPLE_DELAY_PARAMS: [BuiltinParam; 4] = [
    p("Unità", "Unit", 0.0, 1.0, 0.0, "", false),
    p("Link L & R", "Link L & R", 0.0, 1.0, 1.0, "", false),
    p("Ritardo L", "Delay L", 0.0, 10000.0, 0.0, "", false),
    p("Ritardo R", "Delay R", 0.0, 10000.0, 0.0, "", false),
];

static STEREO_DELAY_PARAMS: [BuiltinParam; 23] = [
    p("Ingresso", "Input", 0.0, 4.0, 3.0, "", false),
    p("Tempo Sync", "Tempo Sync", 0.0, 1.0, 0.0, "", false),
    p("Routing", "Routing", 0.0, 7.0, 0.0, "", false),
    p("Stereo Link", "Stereo Link", 0.0, 1.0, 1.0, "", false),
    p("Nota L", "Note L", 0.0, 20.0, 12.0, "", false),
    p("Nota R", "Note R", 0.0, 20.0, 12.0, "", false),
    p("Tempo L", "Delay L", 1.0, 2000.0, 500.0, " ms", true),
    p("Tempo R", "Delay R", 1.0, 2000.0, 500.0, " ms", true),
    p("Deviation L", "Deviation L", -50.0, 50.0, 0.0, " %", false),
    p("Deviation R", "Deviation R", -50.0, 50.0, 0.0, " %", false),
    p("Low Cut L", "Low Cut L", 20.0, 20000.0, 20.0, " Hz", true),
    p("Low Cut R", "Low Cut R", 20.0, 20000.0, 20.0, " Hz", true),
    p("High Cut L", "High Cut L", 20.0, 20000.0, 20000.0, " Hz", true),
    p("High Cut R", "High Cut R", 20.0, 20000.0, 20000.0, " Hz", true),
    p("Feedback L", "Feedback L", 0.0, 100.0, 50.0, " %", false),
    p("Feedback R", "Feedback R", 0.0, 100.0, 50.0, " %", false),
    p("Fase feedback L", "Feedback Phase L", 0.0, 1.0, 0.0, "", false),
    p("Fase feedback R", "Feedback Phase R", 0.0, 1.0, 0.0, "", false),
    p("Crossfeed L→R", "Crossfeed L→R", 0.0, 100.0, 0.0, " %", false),
    p("Crossfeed R→L", "Crossfeed R→L", 0.0, 100.0, 0.0, " %", false),
    p("Fase crossfeed", "Crossfeed Phase", 0.0, 1.0, 0.0, "", false),
    p("Mix L", "Output Mix L", 0.0, 100.0, 100.0, " %", false),
    p("Mix R", "Output Mix R", 0.0, 100.0, 100.0, " %", false),
];

static DD_PARAMS: [BuiltinParam; 8] = [
    p("Tempo Sync", "Tempo Sync", 0.0, 1.0, 0.0, "", false),
    p("Griglia", "Grid", 0.0, 20.0, 6.0, "", false),
    p("Swing", "Swing", 0.0, 100.0, 50.0, " %", false),
    p("Feedback", "Feedback", 0.0, 1.0, 0.0, "", false),
    p("Tap feedback", "Feedback Tap", 0.0, 25.0, 0.0, "", false),
    p("Livello feedback", "Feedback Level", 0.0, 100.0, 50.0, " %", false),
    p("Dry", "Dry", 0.0, 100.0, 100.0, " %", false),
    p("Wet", "Wet", 0.0, 100.0, 50.0, " %", false),
];

static CHROMA_PARAMS: [BuiltinParam; 59] = [
    p("Room Type", "Room Type", 0.0, 13.0, 0.0, "", false),
    p("Attack", "Attack", 0.0, 100.0, 0.0, " %", false),
    p("Size", "Size", 0.0, 100.0, 60.0, " %", false),
    p("Density", "Density", 0.0, 100.0, 60.0, " %", false),
    p("Predelay", "Predelay", 0.0, 999.0, 8.0, " ms", false),
    p("Predelay Sync", "Predelay Sync", 0.0, 1.0, 0.0, "", false),
    p("Decay Time", "Decay Time", 0.25, 100.0, 1.1, " s", true),
    p("DecayTime Sync", "DecayTime Sync", 0.0, 1.0, 0.0, "", false),
    p("Freeze", "Freeze", 0.0, 1.0, 0.0, "", false),
    p("Distance", "Distance", 0.0, 100.0, 50.0, " %", false),
    p("Dry", "Dry", 0.0, 100.0, 100.0, " %", false),
    p("Wet", "Wet", 0.0, 100.0, 50.0, " %", false),
    p("Width", "Width", 0.0, 150.0, 100.0, " %", false),
    p("Quality", "Quality", 0.0, 2.0, 1.0, "", false),
    p("Modulation Speed", "Modulation Speed", 0.1, 10.0, 0.4966, " Hz", true),
    p("Modulation Depth", "Modulation Depth", 0.0, 100.0, 25.0, " %", false),
    p("Modulation Source", "Modulation Source", 0.0, 2.0, 1.0, "", false),
    p("Modulation Smoothing", "Modulation Smoothing", 0.0, 100.0, 12.0, " %", false),
    p("Early/Late Mix", "Early/Late Mix", 0.0, 100.0, 50.0, "", false),
    p("Mono Maker", "Mono Maker", 0.0, 1.0, 0.0, "", false),
    p("Mono Maker Freq", "Mono Maker Freq", 20.0, 500.0, 20.0, " Hz", true),
    p("Damping Low Shelf Freq", "Damping Low Shelf Freq", 20.0, 20000.0, 210.0, " Hz", true),
    p("Damping Low Shelf Ratio", "Damping Low Shelf Ratio", 0.1, 2.0, 1.0, " x", false),
    p("Damping Low Shelf Q", "Damping Low Shelf Q", 0.1, 2.0, 0.75, "", true),
    p("Damping High Shelf Freq", "Damping High Shelf Freq", 20.0, 20000.0, 5500.0, " Hz", true),
    p("Damping High Shelf Ratio", "Damping High Shelf Ratio", 0.1, 2.0, 0.88, " x", false),
    p("Damping High Shelf Q", "Damping High Shelf Q", 0.1, 2.0, 0.89, "", true),
    p("EQ On/Off", "EQ On/Off", 0.0, 1.0, 1.0, "", false),
    p("Low Cut Freq", "Low Cut Freq", 20.0, 20000.0, 20.0, " Hz", true),
    p("Low Shelf Freq", "Low Shelf Freq", 20.0, 20000.0, 200.0, " Hz", true),
    p("Low Shelf Gain", "Low Shelf Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Low Peak Freq", "Low Peak Freq", 20.0, 20000.0, 500.0, " Hz", true),
    p("Low Peak Gain", "Low Peak Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Low Peak Q", "Low Peak Q", 0.1, 100.0, 0.6, "", true),
    p("High Peak Freq", "High Peak Freq", 20.0, 20000.0, 2000.0, " Hz", true),
    p("High Peak Gain", "High Peak Gain", -24.0, 24.0, 0.0, " dB", false),
    p("High Peak Q", "High Peak Q", 0.1, 100.0, 0.6, "", true),
    p("High Shelf Freq", "High Shelf Freq", 20.0, 20000.0, 5000.0, " Hz", true),
    p("High Shelf Gain", "High Shelf Gain", -24.0, 24.0, 0.0, " dB", false),
    p("High Cut Freq", "High Cut Freq", 20.0, 20000.0, 10400.0, " Hz", true),
    p("Damping Low Peak Freq", "Damping Low Peak Freq", 20.0, 20000.0, 530.0, " Hz", true),
    p("Damping Low Peak Ratio", "Damping Low Peak Ratio", 0.1, 2.0, 0.75, " x", false),
    p("Damping Low Peak Q", "Damping Low Peak Q", 0.1, 100.0, 2.0, "", true),
    p("Damping High Peak Freq", "Damping High Peak Freq", 20.0, 20000.0, 1960.0, " Hz", true),
    p("Damping High Peak Ratio", "Damping High Peak Ratio", 0.1, 2.0, 0.7, " x", false),
    p("Damping High Peak Q", "Damping High Peak Q", 0.1, 100.0, 0.88, "", true),
    p("Low Cut On/Off", "Low Cut On/Off", 0.0, 1.0, 0.0, "", false),
    p("Low Cut Order", "Low Cut Order", 0.0, 1.0, 1.0, "", false),
    p("Low Cut Q", "Low Cut Q", 0.1, 100.0, 0.71, "", true),
    p("Low Shelf On/Off", "Low Shelf On/Off", 0.0, 1.0, 1.0, "", false),
    p("Low Shelf Q", "Low Shelf Q", 0.1, 2.0, 1.0, "", true),
    p("Low Peak On/Off", "Low Peak On/Off", 0.0, 1.0, 1.0, "", false),
    p("High Peak On/Off", "High Peak On/Off", 0.0, 1.0, 1.0, "", false),
    p("High Shelf On/Off", "High Shelf On/Off", 0.0, 1.0, 1.0, "", false),
    p("High Shelf Q", "High Shelf Q", 0.1, 2.0, 1.0, "", true),
    p("High Cut On/Off", "High Cut On/Off", 0.0, 1.0, 1.0, "", false),
    p("High Cut Order", "High Cut Order", 0.0, 1.0, 1.0, "", false),
    p("High Cut Q", "High Cut Q", 0.1, 100.0, 0.71, "", true),
    p("Visualizer", "Visualizer", 0.0, 1.0, 1.0, "", false),
];

static ENVERB_PARAMS: [BuiltinParam; 14] = [
    p("Attacco", "Attack", 0.0, 2000.0, 10.0, " ms", false),
    p("Decay", "Decay", 0.0, 2000.0, 200.0, " ms", false),
    p("Sustain", "Sustain", 0.0, 100.0, 50.0, " %", false),
    p("Rilascio", "Release", 0.0, 5000.0, 500.0, " ms", false),
    p("Mantenimento", "Hold", 0.0, 5000.0, 0.0, " ms", false),
    p("Predelay", "Predelay", 0.0, 500.0, 0.0, " ms", false),
    p("Ritardo dry", "Dry Signal Delay", 0.0, 500.0, 0.0, " ms", false),
    p("Densità", "Density", 0.0, 100.0, 50.0, " %", false),
    p("Ampiezza", "Spread", 0.0, 200.0, 100.0, " %", false),
    p("Taglio alto", "High Cut", 200.0, 20000.0, 8000.0, " Hz", true),
    p("Crossover", "Crossover", 50.0, 2000.0, 500.0, " Hz", true),
    p("Livello bassi", "Low Freq Level", -40.0, 12.0, 0.0, " dB", false),
    p("Dry", "Dry", 0.0, 100.0, 100.0, " %", false),
    p("Wet", "Wet", 0.0, 100.0, 50.0, " %", false),
];

static QUANTEC_PARAMS: [BuiltinParam; 31] = [
    p("Modello", "Model", 0.0, 1.0, 0.0, "", false),
    p("Volume stanza", "Room Size", 1.0, 1000000.0, 1000.0, " m³", true),
    p("Tempo riverbero", "Reverb Time", 0.2, 10.0, 2.0, " s", true),
    p("Moltiplicatore bassi", "Low Multiplier", 0.1, 10.0, 1.0, "", true),
    p("Moltiplicatore alti", "High Multiplier", 0.1, 10.0, 1.0, "", true),
    p("Freeze", "Freeze", 0.0, 1.0, 0.0, "", false),
    p("Enhance", "Enhance", 0.0, 1.0, 0.0, "", false),
    p("1ª riflessione", "1st Reflection Delay", 0.0, 200.0, 10.0, " ms", false),
    p("Ritardo riverbero", "Reverb Delay", 0.0, 200.0, 0.0, " ms", false),
    p("Livello dry", "Dry Level", 0.0, 100.0, 100.0, " %", false),
    p("Livello 1ª rifl.", "1st Reflection Level", 0.0, 100.0, 30.0, " %", false),
    p("Livello riverbero", "Reverb Level", 0.0, 100.0, 50.0, " %", false),
    p("Ampiezza 1ª rifl.", "1st Reflection Spread", 0.0, 100.0, 50.0, " %", false),
    p("Taglio alto", "Reverb High Cut", 1000.0, 20000.0, 10000.0, " Hz", true),
    p("Guadagno bassi", "Bass Gain", -20.0, 20.0, 0.0, " dB", false),
    p("Crossover bassi", "Bass Crossover", 50.0, 1000.0, 200.0, " Hz", true),
    p("Convertitori AD/DA", "AD/DA Converters", 0.0, 1.0, 0.0, "", false),
    p("Drive AD/DA", "AD/DA Drive", 0.0, 30.0, 0.0, " dB", false),
    p("Densità riverbero", "Reverb Density", 0.0, 200.0, 100.0, " %", false),
    p("Correlazione riv.", "Reverb Correlation", 0.0, 100.0, 50.0, " %", false),
    // secondari ed estesi (manuale, «QRS/YardStick secondary/extended parameters»)
    p("Modo", "Mode", 0.0, 2.0, 0.0, "", false),
    p("Xover bassi", "Low Xover", 50.0, 2000.0, 500.0, " Hz", true),
    p("Xover alti", "High Xover", 500.0, 10000.0, 2000.0, " Hz", true),
    p("Sorgente dry", "Dry Source", 0.0, 1.0, 0.0, "", false),
    p("Sorgente 1ª rifl.", "1st Reflection Source", 0.0, 1.0, 0.0, "", false),
    p("Inversione fase 1ª rifl.", "1st Phase Reverse", 0.0, 1.0, 0.0, "", false),
    p("Pattern correlazione L", "L Correlation Pattern", 0.0, 8.0, 1.0, "", false),
    p("Pattern correlazione R", "R Correlation Pattern", 0.0, 8.0, 2.0, "", false),
    p("Subsonic", "Subsonic", 0.0, 1.0, 0.0, "", false),
    p("Freeze Add", "Freeze Add", 0.0, 1.0, 0.0, "", false),
    p("Freeze Clear", "Freeze Clear", 0.0, 1.0, 0.0, "", false),
];

static SILVER_PARAMS: [BuiltinParam; 12] = [
    p("Predelay", "Predelay", 0.0, 500.0, 0.0, " ms", false),
    p("Riflettività", "Reflectivity", 0.0, 100.0, 50.0, " %", false),
    p("Dimensione", "Size", 0.0, 100.0, 50.0, " %", false),
    p("Densità/Tempo", "Density/Time", 0.0, 100.0, 50.0, " %", false),
    p("Taglio basso", "Low Cut", 20.0, 20000.0, 20.0, " Hz", true),
    p("Taglio alto", "High Cut", 20.0, 20000.0, 20000.0, " Hz", true),
    p("Modulazione", "Modulation", 0.0, 1.0, 0.0, "", false),
    p("Velocità", "Rate", 0.1, 10.0, 0.5, " Hz", true),
    p("Fase", "Phase", 0.0, 360.0, 0.0, "°", false),
    p("Intensità", "Intensity", 0.0, 100.0, 20.0, " %", false),
    p("Dry", "Dry", 0.0, 100.0, 100.0, " %", false),
    p("Wet", "Wet", 0.0, 100.0, 50.0, " %", false),
];

static SPACE_PARAMS: [BuiltinParam; 18] = [
    p("Modalità", "Mode", 0.0, 1.0, 1.0, "", false),
    p("Qualità", "Quality", 0.0, 3.0, 2.0, "", false),
    p("Offset IR", "IR Offset", 0.0, 100.0, 0.0, " %", false),
    p("Reverse", "Reverse", 0.0, 1.0, 0.0, "", false),
    p("Ingresso", "Input", 0.0, 2.0, 0.0, "", false),
    p("Predelay Sync", "Predelay Sync", 0.0, 1.0, 0.0, "", false),
    p("Predelay", "Predelay", 0.0, 500.0, 0.0, " ms", false),
    p("Lunghezza", "Length", 0.1, 10.0, 2.0, " s", true),
    p("Dimensione", "Size", 10.0, 500.0, 100.0, " %", false),
    p("Forma riflessioni", "Refl Shape", 0.0, 100.0, 50.0, " %", false),
    p("Crossover", "X-Over", 20.0, 20000.0, 1000.0, " Hz", true),
    p("Spread bassi", "Low Spread", 0.0, 200.0, 100.0, " %", false),
    p("Spread alti", "High Spread", 0.0, 200.0, 100.0, " %", false),
    p("Compensazione", "Volume Compensation", 0.0, 1.0, 1.0, "", false),
    p("Comp. latenza", "Latency Compensation", 0.0, 1.0, 0.0, "", false),
    p("Dry", "Dry", 0.0, 100.0, 100.0, " %", false),
    p("Wet", "Wet", 0.0, 100.0, 50.0, " %", false),
    p("Tipo IR sintetizzata", "Synthesized IR Type", 0.0, 4.0, 1.0, "", false),
];

static CHORUS_PARAMS: [BuiltinParam; 4] = [
    p("Velocità", "Rate", 0.05, 10.0, 1.2, " Hz", true),
    p("Intensità", "Intensity", 0.0, 100.0, 40.0, " %", false),
    p("D-Mode", "D-Mode", 0.0, 1.0, 0.0, "", false),
    p("Mix", "Mix", 0.0, 100.0, 50.0, " %", false),
];

static ENSEMBLE_PARAMS: [BuiltinParam; 14] = [
    p("LFO 1", "LFO 1", 0.0, 1.0, 1.0, "", false),
    p("Velocità LFO 1", "LFO 1 Rate", 0.01, 20.0, 0.6, " Hz", true),
    p("Intensità LFO 1", "LFO 1 Intensity", 0.0, 100.0, 40.0, " %", false),
    p("LFO 2", "LFO 2", 0.0, 1.0, 1.0, "", false),
    p("Velocità LFO 2", "LFO 2 Rate", 0.01, 20.0, 1.1, " Hz", true),
    p("Intensità LFO 2", "LFO 2 Intensity", 0.0, 100.0, 30.0, " %", false),
    p("Casuale", "Random", 0.0, 1.0, 0.0, "", false),
    p("Velocità casuale", "Random Rate", 0.01, 20.0, 2.0, " Hz", true),
    p("Intensità casuale", "Random Intensity", 0.0, 100.0, 20.0, " %", false),
    p("Voci", "Voices", 1.0, 8.0, 4.0, "", false),
    p("Ampiezza", "Spread", 0.0, 200.0, 100.0, " %", false),
    p("Fase", "Phase", -180.0, 180.0, 90.0, "°", false),
    p("Compensazione volume", "Volume Compensation", 0.0, 100.0, 50.0, " %", false),
    p("Mix uscita", "Output Mix", 0.0, 100.0, 50.0, " %", false),
];

static FLANGER_PARAMS: [BuiltinParam; 5] = [
    p("Sync", "Sync", 0.0, 1.0, 0.0, "", false),
    p("Velocità", "Rate", 0.02, 20.0, 0.5, " Hz", true),
    p("Intensità", "Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Feedback", "Feedback", -100.0, 100.0, 40.0, " %", false),
    p("Mix", "Mix", 0.0, 100.0, 50.0, " %", false),
];

static MICROPHASER_PARAMS: [BuiltinParam; 4] = [
    p("Sync", "Sync", 0.0, 1.0, 0.0, "", false),
    p("Velocità", "Rate", 0.02, 20.0, 0.5, " Hz", true),
    p("Intensità", "Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Feedback", "Feedback", 0.0, 100.0, 30.0, " %", false),
];

static MOD_DELAY_PARAMS: [BuiltinParam; 17] = [
    p("Intensità mod", "Mod Intensity", 0.0, 100.0, 40.0, " %", false),
    p("Tempo", "Time", 0.1, 200.0, 12.0, " ms", true),
    p("Feedback", "Feedback", -100.0, 100.0, 20.0, " %", false),
    p("De-Warble", "De-Warble", 0.0, 1.0, 0.0, "", false),
    p("Mod costante", "Constant Mod", 0.0, 1.0, 0.0, "", false),
    p("D-Mode", "D-Mode", 0.0, 1.0, 0.0, "", false),
    p("Velocità LFO 1", "Rate 1", 0.01, 20.0, 0.6, " Hz", true),
    p("Velocità LFO 2", "Rate 2", 0.01, 20.0, 1.4, " Hz", true),
    p("Link L & R", "Link L & R", 0.0, 1.0, 1.0, "", false),
    p("Mix LFO", "LFO Mix", 0.0, 100.0, 50.0, " %", false),
    p("Fase", "Phase", -180.0, 180.0, 90.0, "°", false),
    p("Distribuzione", "Distribution", 0.0, 4.0, 0.0, "", false),
    p("Filtro", "Filter", 0.0, 1.0, 0.0, "", false),
    p("Low Cut", "Low Cut", 20.0, 20000.0, 100.0, " Hz", true),
    p("High Cut", "High Cut", 20.0, 20000.0, 8000.0, " Hz", true),
    p("Volume Mod", "Volume Mod", 0.0, 100.0, 0.0, " %", false),
    p("Mix uscita", "Output Mix", -100.0, 100.0, 50.0, " %", false),
];

static PHASER_PARAMS: [BuiltinParam; 17] = [
    p("Stadi", "Stages", 4.0, 12.0, 6.0, "", false),
    p("Modo sweep", "Sweep Mode", 0.0, 2.0, 0.0, "", false),
    p("Ceiling", "Ceiling", 20.0, 20000.0, 8000.0, " Hz", true),
    p("Floor", "Floor", 20.0, 20000.0, 200.0, " Hz", true),
    p("Velocità 1", "Rate 1", 0.01, 20.0, 0.5, " Hz", true),
    p("Sync 1", "Sync 1", 0.0, 1.0, 0.0, "", false),
    p("Velocità 2", "Rate 2", 0.01, 20.0, 0.9, " Hz", true),
    p("Sync 2", "Sync 2", 0.0, 1.0, 0.0, "", false),
    p("Fase", "Phase", -180.0, 180.0, 90.0, "°", false),
    p("Mix LFO", "LFO Mix", 0.0, 100.0, 50.0, " %", false),
    p("Distribuzione", "Distribution", 0.0, 4.0, 0.0, "", false),
    p("Livello", "Level", 0.0, 100.0, 40.0, " %", false),
    p("Warmth", "Warmth", 0.0, 1.0, 0.0, "", false),
    p("Low Cut", "Low Cut", 20.0, 20000.0, 20.0, " Hz", true),
    p("High Cut", "High Cut", 20.0, 20000.0, 20000.0, " Hz", true),
    p("Filtro", "Filter", 0.0, 1.0, 0.0, "", false),
    p("Mix uscita", "Output Mix", -100.0, 100.0, 50.0, " %", false),
];

static RINGSHIFTER_PARAMS: [BuiltinParam; 24] = [
    p("Modalità", "Mode", 0.0, 3.0, 0.0, "", false),
    p("Frequenza", "Frequency", -8000.0, 8000.0, 200.0, " Hz", true),
    p("Lin/Exp", "Linear/Exponential", 0.0, 1.0, 0.0, "", false),
    p("Env Follow freq", "Env Follow Freq", 0.0, 100.0, 0.0, " %", false),
    p("LFO freq", "LFO Freq", 0.0, 100.0, 0.0, " %", false),
    p("Delay Sync", "Delay Sync", 0.0, 1.0, 0.0, "", false),
    p("Tempo delay", "Delay Time", 0.0, 500.0, 0.0, " ms", false),
    p("Livello delay", "Delay Level", 0.0, 100.0, 0.0, " %", false),
    p("Delay Low Cut", "Delay Low Cut", 20.0, 20000.0, 20.0, " Hz", true),
    p("Delay High Cut", "Delay High Cut", 20.0, 20000.0, 20000.0, " Hz", true),
    p("LFO attivo", "LFO Power", 0.0, 1.0, 0.0, "", false),
    p("Simmetria LFO", "LFO Symmetry", -100.0, 100.0, 0.0, " %", false),
    p("Smooth LFO", "LFO Smooth", 0.0, 100.0, 0.0, " %", false),
    p("Velocità LFO", "LFO Rate", 0.01, 20.0, 0.5, " Hz", true),
    p("LFO Sync", "LFO Sync", 0.0, 1.0, 0.0, "", false),
    p("Inviluppo attivo", "Env Power", 0.0, 1.0, 0.0, "", false),
    p("Sensibilità inv.", "Env Sensitivity", 0.0, 100.0, 50.0, " %", false),
    p("Attacco inv.", "Env Attack", 0.1, 500.0, 10.0, " ms", true),
    p("Rilascio inv.", "Env Decay", 0.1, 2000.0, 200.0, " ms", true),
    p("Dry/Wet", "Dry/Wet", 0.0, 100.0, 50.0, " %", false),
    p("Feedback", "Feedback", 0.0, 100.0, 0.0, " %", false),
    p("Larghezza stereo", "Stereo Width", 0.0, 200.0, 100.0, " %", false),
    p("Env Follow DW", "Env Follow Dry/Wet", 0.0, 100.0, 0.0, " %", false),
    p("LFO DW", "LFO Dry/Wet", 0.0, 100.0, 0.0, " %", false),
];

static ROTOR_PARAMS: [BuiltinParam; 13] = [
    p("Rotazione", "Rotation", 0.0, 2.0, 0.0, "", false),
    p("Cassa", "Cabinet Type", 0.0, 6.0, 0.0, "", false),
    p("Deflector", "Deflector", 0.0, 1.0, 1.0, "", false),
    p("Accelerazione", "Acceleration", 0.0, 100.0, 50.0, " %", false),
    p("Velocità max", "Max Rate", 0.0, 100.0, 50.0, " %", false),
    p("Motore", "Motor Control", 0.0, 3.0, 0.0, "", false),
    p("Microfono", "Mic Type", 0.0, 2.0, 0.0, "", false),
    p("Posizione mic", "Mic Position", 0.0, 1.0, 0.0, "", false),
    p("Horn", "Horn", 0.0, 100.0, 50.0, " %", false),
    p("Drum", "Drum", 0.0, 100.0, 50.0, " %", false),
    p("Distanza", "Distance", 0.0, 100.0, 30.0, " %", false),
    p("Angolo", "Angle", 0.0, 180.0, 90.0, "°", false),
    p("Bilanciamento", "Balance", 0.0, 100.0, 50.0, " %", false),
];

static SCANNER_PARAMS: [BuiltinParam; 5] = [
    p("Tipo", "Type", 0.0, 6.0, 0.0, "", false),
    p("Profondità", "Depth", 0.0, 100.0, 50.0, " %", false),
    p("Fase stereo", "Stereo Phase", -1.0, 360.0, 0.0, "°", false),
    p("Velocità sinistra", "Rate Left", 0.1, 20.0, 6.0, " Hz", true),
    p("Velocità destra", "Rate Right", 0.1, 20.0, 6.0, " Hz", true),
];

static SPREADER_PARAMS: [BuiltinParam; 4] = [
    p("Velocità", "Rate", 0.01, 20.0, 0.3, " Hz", true),
    p("Intensità", "Intensity", 0.0, 100.0, 40.0, " %", false),
    p("Ritardo canali", "Channel Delay", 0.0, 1000.0, 0.0, " samp", false),
    p("Mix", "Mix", 0.0, 100.0, 50.0, " %", false),
];

static TREMOLO_PARAMS: [BuiltinParam; 8] = [
    p("Sync", "Sync", 0.0, 1.0, 0.0, "", false),
    p("Velocità", "Rate", 0.01, 20.0, 4.0, " Hz", true),
    p("Profondità", "Depth", 0.0, 100.0, 50.0, " %", false),
    p("Smoothing", "Smoothing", 0.0, 100.0, 0.0, " %", false),
    p("Distribuzione", "Distribution", 0.0, 4.0, 0.0, "", false),
    p("Offset", "Offset", -100.0, 100.0, 0.0, " %", false),
    p("Simmetria", "Symmetry", 0.0, 100.0, 50.0, " %", false),
    p("Fase", "Phase", -180.0, 180.0, 0.0, "°", false),
];

static PITCH_CORR_PARAMS: [BuiltinParam; 10] = [
    p("Nota fondamentale", "Root Note", 0.0, 11.0, 0.0, "", false),
    p("Scala/Accordo", "Scale/Chord", 0.0, 17.0, 0.0, "", false),
    p("Rilevamento neurale", "Neural Pitch Detection", 0.0, 1.0, 1.0, "", false),
    p("Intervallo pitch", "Pitch Range", 0.0, 1.0, 0.0, "", false),
    p("Risposta", "Response", 0.0, 200.0, 30.0, " ms", true),
    p("Tolleranza", "Tolerance", 0.0, 100.0, 20.0, " cent", false),
    p("Accordatura globale", "Global Tuning", 0.0, 1.0, 1.0, "", false),
    p("Riferimento", "Reference", -100.0, 100.0, 0.0, " cent", false),
    p("Detune", "Detune", -100.0, 100.0, 0.0, " cent", false),
    p("Bypass totale", "Bypass All", 0.0, 1.0, 0.0, "", false),
];

static PITCH_SHIFT_PARAMS: [BuiltinParam; 8] = [
    p("Semitoni", "Semi Tones", -24.0, 24.0, 0.0, "", false),
    p("Cents", "Cents", -100.0, 100.0, 0.0, " cent", false),
    p("Mix", "Mix", 0.0, 100.0, 50.0, " %", false),
    p("Comp. latenza", "Latency Comp", 0.0, 1.0, 0.0, "", false),
    p("Link stereo", "Stereo Link", 0.0, 1.0, 0.0, "", false),
    p("Timing", "Timing", 0.0, 4.0, 1.0, "", false),
    p("Ritardo", "Delay", 1.0, 100.0, 20.0, " ms", true),
    p("Crossfade", "Crossfade", 0.0, 100.0, 50.0, " %", false),
];

static VOCAL_TRANS_PARAMS: [BuiltinParam; 10] = [
    p("Pitch", "Pitch", -24.0, 24.0, 0.0, " semitoni", false),
    p("Robotize", "Robotize", 0.0, 1.0, 0.0, "", false),
    p("Pitch base", "Pitch Base", -24.0, 24.0, 0.0, " semitoni", false),
    p("Tracking", "Tracking", 0.0, 100.0, 100.0, " %", false),
    p("Mix", "Mix", 0.0, 100.0, 50.0, " %", false),
    p("Formant", "Formant", -12.0, 12.0, 0.0, "", false),
    p("Glide", "Glide", 0.0, 2000.0, 50.0, " ms", true),
    p("Dimensione grana", "Grain Size", 0.0, 200.0, 0.0, " ms", true),
    p("Formanti", "Formants", 0.0, 1.0, 0.0, "", false),
    p("Detune", "Detune", -100.0, 100.0, 0.0, " cent", false),
];

// ── Tabelle parametri: distorsioni e specializzati (Fase 24) ────────────────

static BITCRUSHER_PARAMS: [BuiltinParam; 6] = [
    p("Modo", "Mode", 0.0, 2.0, 0.0, "", false),
    p("Drive", "Drive", -24.0, 24.0, 0.0, " dB", false),
    p("Risoluzione", "Resolution", 1.0, 24.0, 24.0, " bit", false),
    p("Downsampling", "Downsampling", 1.0, 64.0, 1.0, "x", false),
    p("Mix", "Mix", 0.0, 100.0, 100.0, " %", false),
    p("Livello di clip", "Clip Level", -40.0, 0.0, 0.0, " dB", false),
];

static CHROMAGLOW_PARAMS: [BuiltinParam; 18] = [
    p("Modello", "Model", 0.0, 4.0, 0.0, "", false),
    p("Stile", "Style", 0.0, 1.0, 0.0, "", false),
    p("Drive", "Drive", 0.0, 24.0, 0.0, " dB", false),
    p("Bypass sotto", "Bypass Below", 0.0, 1.0, 0.0, "", false),
    p("Bypass sotto frequenza", "Bypass Below Frequency", 20.0, 20000.0, 500.0, " Hz", true),
    p("Livello ingresso", "Level In", -24.0, 24.0, 0.0, " dB", false),
    p("Livello uscita", "Level Out", -24.0, 24.0, 0.0, " dB", false),
    p("Mix", "Mix", 0.0, 100.0, 100.0, " %", false),
    p("Taglio bassi", "Low Cut", 0.0, 1.0, 0.0, "", false),
    p("Taglio bassi frequenza", "Low Cut Frequency", 20.0, 20000.0, 100.0, " Hz", true),
    p("Taglio alti", "High Cut", 0.0, 1.0, 0.0, "", false),
    p("Taglio alti frequenza", "High Cut Frequency", 20.0, 20000.0, 12000.0, " Hz", true),
    p("Pendenza taglio bassi", "Low Cut Slope", 0.0, 3.0, 1.0, "", false),
    p("Risonanza taglio bassi", "Low Cut Resonance", 0.0, 100.0, 0.0, " %", false),
    p("Taglio bassi pre", "Low Cut Pre", 0.0, 1.0, 0.0, "", false),
    p("Pendenza taglio alti", "High Cut Slope", 0.0, 3.0, 1.0, "", false),
    p("Risonanza taglio alti", "High Cut Resonance", 0.0, 100.0, 0.0, " %", false),
    p("Taglio alti pre", "High Cut Pre", 0.0, 1.0, 0.0, "", false),
];

static CLIP_DISTORTION_PARAMS: [BuiltinParam; 10] = [
    p("Guadagno ingresso", "Input Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Drive", "Drive", 0.0, 100.0, 50.0, " %", false),
    p("Tono", "Tone", 20.0, 20000.0, 200.0, " Hz", true),
    p("Simmetria", "Symmetry", -100.0, 100.0, 0.0, " %", false),
    p("Filtro clip", "Clip Filter", 20.0, 20000.0, 8000.0, " Hz", true),
    p("Mix", "Mix", 0.0, 100.0, 100.0, " %", false),
    p("Freq. shelf alti", "High Shelf Frequency", 20.0, 20000.0, 8000.0, " Hz", true),
    p("Shelf alti", "High Shelf", -30.0, 30.0, 0.0, " dB", false),
    p("Filtro LP", "LP Filter", 20.0, 20000.0, 20000.0, " Hz", true),
    p("Guadagno uscita", "Output Gain", -24.0, 24.0, 0.0, " dB", false),
];

static DIST_PARAMS: [BuiltinParam; 4] = [
    p("Drive", "Drive", 0.0, 100.0, 50.0, " %", false),
    p("Tono", "Tone", 20.0, 20000.0, 8000.0, " Hz", true),
    p("Uscita", "Output", -24.0, 24.0, 0.0, " dB", false),
    p("Compensazione livello", "Level Compensation", 0.0, 1.0, 0.0, "", false),
];

static DISTORTION2_PARAMS: [BuiltinParam; 7] = [
    p("PreGain", "PreGain", -24.0, 24.0, 0.0, " dB", false),
    p("Drive", "Drive", 0.0, 100.0, 50.0, " %", false),
    p("Tono", "Tone", 20.0, 20000.0, 6000.0, " Hz", true),
    p("Tipo", "Type", 0.0, 4.0, 0.0, "", false),
    p("Uscita", "Output", -24.0, 24.0, 0.0, " dB", false),
    p("Mix", "Mix", 0.0, 100.0, 100.0, " %", false),
    p("Compensazione livello", "Level Compensation", 0.0, 1.0, 0.0, "", false),
];

static PHASE_DISTORTION_PARAMS: [BuiltinParam; 7] = [
    p("Monitor", "Monitor", 0.0, 1.0, 0.0, "", false),
    p("Cutoff", "Cutoff", 20.0, 20000.0, 1000.0, " Hz", true),
    p("Risonanza", "Resonance", 0.0, 100.0, 20.0, " %", false),
    p("Intensità", "Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Inversione fase", "Phase Reverse", 0.0, 1.0, 0.0, "", false),
    p("Ritardo", "Delay", 0.0, 100.0, 0.0, " ms", false),
    p("Mix", "Mix", 0.0, 100.0, 100.0, " %", false),
];

static EXCITER_PARAMS: [BuiltinParam; 5] = [
    p("Frequenza", "Frequency", 20.0, 20000.0, 4000.0, " Hz", true),
    p("Segnale dry", "Dry Signal", 0.0, 1.0, 1.0, "", false),
    p("Armoniche", "Harmonics", 0.0, 100.0, 50.0, " %", false),
    p("Colore 1", "Color 1", 0.0, 1.0, 1.0, "", false),
    p("Colore 2", "Color 2", 0.0, 1.0, 0.0, "", false),
];

static SUBBASS_PARAMS: [BuiltinParam; 9] = [
    p("Rapporto alti", "High Ratio", 1.0, 8.0, 2.0, "", false),
    p("Centro alti", "High Center", 20.0, 150.0, 120.0, " Hz", true),
    p("Banda alti", "High Bandwidth", 0.1, 10.0, 1.0, "", false),
    p("Mix frequenze", "Freq Mix", 0.0, 100.0, 50.0, " %", false),
    p("Rapporto bassi", "Low Ratio", 1.0, 8.0, 2.0, "", false),
    p("Centro bassi", "Low Center", 20.0, 150.0, 80.0, " Hz", true),
    p("Banda bassi", "Low Bandwidth", 0.1, 10.0, 1.0, "", false),
    p("Dry", "Dry", 0.0, 100.0, 100.0, " %", false),
    p("Wet", "Wet", 0.0, 100.0, 100.0, " %", false),
];

// ── Tabelle parametri: filtri (Fase 24) ─────────────────────────────────────

static AUTO_FILTER_PARAMS: [BuiltinParam; 30] = [
    p("Filtro", "Filter On", 0.0, 1.0, 1.0, "", false),
    p("Cutoff", "Cutoff", 20.0, 20000.0, 1000.0, " Hz", true),
    p("Risonanza", "Resonance", 0.0, 100.0, 20.0, " %", false),
    p("Tipo", "Type", 0.0, 3.0, 0.0, "", false),
    p("Pendenza", "Slope", 0.0, 3.0, 1.0, "", false),
    p("Grasso", "Fatness", 0.0, 100.0, 0.0, " %", false),
    p("Ampiezza", "Spread", -100.0, 100.0, 0.0, " %", false),
    p("Inviluppo", "Envelope", 0.0, 100.0, 0.0, " %", false),
    p("LFO", "LFO", 0.0, 100.0, 0.0, " %", false),
    p("Inv. attivo", "Env On", 0.0, 1.0, 0.0, "", false),
    p("Soglia", "Threshold", -40.0, 0.0, -20.0, " dB", false),
    p("Dinamica", "Dynamic", 0.0, 100.0, 50.0, " %", false),
    p("Attack", "Attack", 0.0, 500.0, 10.0, " ms", true),
    p("Decay", "Decay", 0.0, 2000.0, 200.0, " ms", true),
    p("Sustain", "Sustain", 0.0, 100.0, 50.0, " %", false),
    p("Release", "Release", 0.0, 2000.0, 200.0, " ms", true),
    p("Distorsione", "Distortion On", 0.0, 1.0, 0.0, "", false),
    p("Pre filtro", "Pre Filter", 0.0, 100.0, 0.0, " %", false),
    p("Post filtro", "Post Filter", 0.0, 100.0, 0.0, " %", false),
    p("Modo dist.", "Dist Mode", 0.0, 2.0, 0.0, "", false),
    p("LFO attivo", "LFO On", 0.0, 1.0, 0.0, "", false),
    p("Sync", "Sync", 0.0, 1.0, 0.0, "", false),
    p("Velocità", "Rate", 0.01, 20.0, 1.0, " Hz", true),
    p("Fase sync", "Sync Phase", 0.0, 100.0, 0.0, " %", false),
    p("Fase stereo", "Stereo Phase", -180.0, 180.0, 0.0, "°", false),
    p("Retrigger", "Retrigger", 0.0, 1.0, 0.0, "", false),
    p("Forma", "Waveform", 0.0, 6.0, 0.0, "", false),
    p("Larghezza imp.", "Pulse Width", 0.0, 100.0, 50.0, " %", false),
    p("Dry", "Dry", 0.0, 100.0, 0.0, " %", false),
    p("Uscita", "Main Out", -24.0, 24.0, 0.0, " dB", false),
];

static FUZZ_WAH_PARAMS: [BuiltinParam; 16] = [
    p("Compressore", "Compressor", 0.0, 1.0, 1.0, "", false),
    p("Rapporto", "Ratio", 1.0, 20.0, 4.0, ":1", false),
    p("Fuzz", "Fuzz", 0.0, 1.0, 1.0, "", false),
    p("Gain fuzz", "Fuzz Gain", 0.0, 100.0, 50.0, " %", false),
    p("Tono fuzz", "Fuzz Tone", 0.0, 100.0, 50.0, " %", false),
    p("Wah", "Auto Wah", 0.0, 1.0, 1.0, "", false),
    p("Tipo wah", "Wah Type", 0.0, 7.0, 0.0, "", false),
    p("Auto Gain", "Auto Gain", 0.0, 1.0, 1.0, "", false),
    p("Q relativo", "Relative Q", 0.0, 100.0, 50.0, " %", false),
    p("Livello wah", "Wah Level", 0.0, 100.0, 100.0, " %", false),
    p("Profondità", "Depth", 0.0, 100.0, 50.0, " %", false),
    p("Attack", "Attack", 0.0, 500.0, 10.0, " ms", true),
    p("Release", "Release", 0.0, 2000.0, 200.0, " ms", true),
    p("Range", "Range", 0.0, 100.0, 50.0, " %", false),
    p("Range min", "Range Min", 0.0, 100.0, 0.0, " %", false),
    p("Range max", "Range Max", 0.0, 100.0, 100.0, " %", false),
];

static SPECTRAL_GATE_PARAMS: [BuiltinParam; 11] = [
    p("Soglia", "Threshold", 0.0, 1.0, 0.5, "", false),
    p("Velocità", "Speed", 0.01, 20.0, 1.0, " Hz", true),
    p("Mod. CF", "CF Modulation", 0.0, 100.0, 0.0, " %", false),
    p("Mod. BW", "BW Modulation", 0.0, 100.0, 0.0, " %", false),
    p("Freq. centrale", "Center Freq", 20.0, 20000.0, 1000.0, " Hz", true),
    p("Banda", "Bandwidth", 20.0, 20000.0, 2000.0, " Hz", true),
    p("Livello bassi", "Low Level", 0.0, 100.0, 0.0, " %", false),
    p("Super Energy", "Super Energy", 0.0, 100.0, 50.0, " %", false),
    p("Sub Energy", "Sub Energy", 0.0, 100.0, 50.0, " %", false),
    p("Livello alti", "High Level", 0.0, 100.0, 0.0, " %", false),
    p("Guadagno", "Gain", -24.0, 24.0, 0.0, " dB", false),
];

// ── Tabelle parametri: vocoder (Fase 24) ────────────────────────────────────

static EVOC_FB_PARAMS: [BuiltinParam; 61] = [
    p("Freq. bassa", "Low Frequency", 20.0, 20000.0, 80.0, " Hz", true),
    p("Freq. alta", "High Frequency", 20.0, 20000.0, 12000.0, " Hz", true),
    p("Bande", "Bands", 1.0, 20.0, 10.0, "", false),
    p("Spostamento formanti", "Formant Shift", -24.0, 24.0, 0.0, " semitoni", false),
    p("Banda più bassa", "Lowest Band", 0.0, 1.0, 0.0, "", false),
    p("Banda più alta", "Highest Band", 0.0, 1.0, 0.0, "", false),
    p("Risonanza", "Resonance", 0.0, 100.0, 20.0, " %", false),
    p("Boost A", "Boost A", -24.0, 24.0, 0.0, " dB", false),
    p("Boost B", "Boost B", -24.0, 24.0, 0.0, " dB", false),
    p("Pendenza", "Slope", 1.0, 2.0, 2.0, "", false),
    p("Fade AB", "Fade AB", 0.0, 100.0, 50.0, " %", false),
    p("Livello A 1", "Level A 1", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 2", "Level A 2", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 3", "Level A 3", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 4", "Level A 4", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 5", "Level A 5", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 6", "Level A 6", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 7", "Level A 7", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 8", "Level A 8", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 9", "Level A 9", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 10", "Level A 10", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 11", "Level A 11", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 12", "Level A 12", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 13", "Level A 13", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 14", "Level A 14", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 15", "Level A 15", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 16", "Level A 16", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 17", "Level A 17", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 18", "Level A 18", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 19", "Level A 19", 0.0, 100.0, 100.0, " %", false),
    p("Livello A 20", "Level A 20", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 1", "Level B 1", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 2", "Level B 2", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 3", "Level B 3", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 4", "Level B 4", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 5", "Level B 5", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 6", "Level B 6", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 7", "Level B 7", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 8", "Level B 8", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 9", "Level B 9", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 10", "Level B 10", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 11", "Level B 11", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 12", "Level B 12", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 13", "Level B 13", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 14", "Level B 14", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 15", "Level B 15", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 16", "Level B 16", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 17", "Level B 17", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 18", "Level B 18", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 19", "Level B 19", 0.0, 100.0, 100.0, " %", false),
    p("Livello B 20", "Level B 20", 0.0, 100.0, 100.0, " %", false),
    p("Shift LFO intensità", "Shift LFO Intensity", 0.0, 100.0, 0.0, " %", false),
    p("Shift LFO velocità", "Shift LFO Rate", 0.01, 20.0, 0.5, " Hz", true),
    p("Shift LFO forma", "Shift LFO Waveform", 0.0, 6.0, 0.0, "", false),
    p("Fade LFO intensità", "Fade LFO Intensity", 0.0, 100.0, 0.0, " %", false),
    p("Fade LFO velocità", "Fade LFO Rate", 0.01, 20.0, 0.5, " Hz", true),
    p("Fade LFO forma", "Fade LFO Waveform", 0.0, 6.0, 0.0, "", false),
    p("Overdrive", "Overdrive", 0.0, 1.0, 0.0, "", false),
    p("Livello", "Level", -24.0, 24.0, 0.0, " dB", false),
    p("Modo stereo", "Stereo Mode", 0.0, 1.0, 0.0, "", false),
    p("Larghezza stereo", "Stereo Width", 0.0, 100.0, 50.0, " %", false),
];

static EVOC_TO_PARAMS: [BuiltinParam; 36] = [
    p("Sintesi in", "Synthesis In", 0.0, 2.0, 2.0, "", false),
    p("Bande", "Bands", 1.0, 20.0, 10.0, "", false),
    p("Rapporto FM", "FM Ratio", 0.25, 4.0, 1.0, "", false),
    p("Intensità FM", "FM Intensity", 0.0, 100.0, 0.0, " %", false),
    p("Accordatura grezza", "Coarse Tune", -24.0, 24.0, 0.0, " semitoni", false),
    p("Accordatura fine", "Fine Tune", -100.0, 100.0, 0.0, " cent", false),
    p("Quantizzazione intonazione", "Pitch Quantize", 0.0, 100.0, 0.0, " %", false),
    p("Glide quantizzazione", "Quantize Glide", 0.0, 100.0, 0.0, " %", false),
    p("Nota fondamentale", "Root", 0.0, 11.0, 0.0, "", false),
    p("Scala", "Scale", 0.0, 17.0, 0.0, "", false),
    p("Intonazione massima", "Max Track", 50.0, 4000.0, 2000.0, " Hz", true),
    p("Freq. bassa", "Low Frequency", 20.0, 20000.0, 80.0, " Hz", true),
    p("Freq. alta", "High Frequency", 20.0, 20000.0, 12000.0, " Hz", true),
    p("Banda più bassa", "Lowest Band", 0.0, 1.0, 0.0, "", false),
    p("Banda più alta", "Highest Band", 0.0, 1.0, 0.0, "", false),
    p("Stretch formanti", "Formant Stretch", 0.25, 4.0, 1.0, "", false),
    p("Spostamento formanti", "Formant Shift", -24.0, 24.0, 0.0, " semitoni", false),
    p("Risonanza", "Resonance", 0.0, 100.0, 20.0, " %", false),
    p("Intensità shift", "Shift Intensity", 0.0, 100.0, 0.0, " %", false),
    p("Intensità intonazione", "Pitch Intensity", 0.0, 100.0, 0.0, " %", false),
    p("LFO velocità", "LFO Rate", 0.01, 20.0, 5.0, " Hz", true),
    p("LFO forma", "LFO Waveform", 0.0, 6.0, 0.0, "", false),
    p("Segnale", "Signal", 0.0, 2.0, 0.0, "", false),
    p("Livello", "Level", -24.0, 24.0, 0.0, " dB", false),
    p("Modo stereo", "Stereo Mode", 0.0, 1.0, 0.0, "", false),
    p("Larghezza stereo", "Stereo Width", 0.0, 100.0, 50.0, " %", false),
    p("Modo tracking", "Track Mode", 0.0, 2.0, 2.0, "", false),
    p("Onda oscillatore", "Oscillator Wave", 0.0, 100.0, 0.0, "", false),
    p("Nota fissa", "Fixed Note", 0.0, 4000.0, 0.0, " Hz", true),
    // Analysis In e U/V Detection (in coda: indici salvati invariati)
    p("Attack", "Attack", 0.5, 500.0, 2.0, " ms", true),
    p("Release", "Release", 1.0, 2000.0, 10.0, " ms", true),
    p("Freeze", "Freeze", 0.0, 1.0, 0.0, "", false),
    p("Ingresso analisi", "Analysis In", 0.0, 1.0, 0.0, "", false),
    p("Sensibilità U/V", "U/V Sensitivity", 0.0, 100.0, 0.0, " %", false),
    p("Modo U/V", "U/V Mode", 0.0, 2.0, 0.0, "", false),
    p("Livello U/V", "U/V Level", 0.0, 100.0, 50.0, " %", false),
];

// ── Tabelle parametri: imaging (Fase 24) ────────────────────────────────────

static BINAURAL_POST_PARAMS: [BuiltinParam; 2] = [
    p("Modo di compensazione", "Compensation Mode", 0.0, 3.0, 0.0, "", false),
    p("Angolo diffusori (CTC)", "CTC Speaker Angle", 0.0, 90.0, 30.0, " °", false),
];

static DIRECTION_MIXER_PARAMS: [BuiltinParam; 9] = [
    p("Ingresso", "Input", 0.0, 1.0, 0.0, "", false),
    p("Direzione", "Direction", -180.0, 180.0, 0.0, " °", false),
    p("Spread", "Spread", 0.0, 2.0, 1.0, "", false),
    p("Split", "Split", 0.0, 1.0, 0.0, "", false),
    p("Crossover", "Crossover", 20.0, 20000.0, 1000.0, " Hz", true),
    p("Direzione alti", "Direction High", -180.0, 180.0, 0.0, " °", false),
    p("Spread alti", "Spread High", 0.0, 2.0, 1.0, "", false),
    p("Direzione bassi", "Direction Low", -180.0, 180.0, 0.0, " °", false),
    p("Spread bassi", "Spread Low", 0.0, 2.0, 1.0, "", false),
];

static STEREO_SPREAD_PARAMS: [BuiltinParam; 5] = [
    p("Intensità bassi", "Lower Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Intensità alti", "Upper Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Freq. inferiore", "Lower Frequency", 100.0, 20000.0, 300.0, " Hz", true),
    p("Freq. superiore", "Upper Frequency", 100.0, 20000.0, 8000.0, " Hz", true),
    p("Ordine", "Order", 1.0, 12.0, 8.0, "", false),
];

// ── Tabelle parametri: legacy (Fase 24) ─────────────────────────────────────

static LEGACY_AVERB_PARAMS: [BuiltinParam; 5] = [
    p("Predelay", "Predelay", 0.0, 200.0, 0.0, " ms", false),
    p("Riflettività", "Reflectivity", 0.0, 100.0, 50.0, " %", false),
    p("Dimensione stanza", "Room Size", 0.0, 100.0, 50.0, " %", false),
    p("Densità/Tempo", "Density/Time", 0.0, 100.0, 50.0, " %", false),
    p("Mix", "Mix", 0.0, 100.0, 50.0, " %", false),
];

static LEGACY_BASS_AMP_PARAMS: [BuiltinParam; 7] = [
    p("Modello", "Model", 0.0, 8.0, 0.0, "", false),
    p("Pre Gain", "Pre Gain", 0.0, 100.0, 30.0, " %", false),
    p("Bassi", "Bass", -24.0, 24.0, 0.0, " dB", false),
    p("Medi", "Mid", -24.0, 24.0, 0.0, " dB", false),
    p("Acuti", "Treble", -24.0, 24.0, 0.0, " dB", false),
    p("Freq. medi", "Mid Freq", 200.0, 3000.0, 700.0, " Hz", true),
    p("Livello uscita", "Output Level", -24.0, 24.0, 0.0, " dB", false),
];

static LEGACY_DEESSER_PARAMS: [BuiltinParam; 6] = [
    p("Freq. detector", "Detector Freq", 1000.0, 10000.0, 6000.0, " Hz", true),
    p("Sensibilità", "Sensitivity", 0.0, 100.0, 50.0, " %", false),
    p("Monitor", "Monitor", 0.0, 3.0, 3.0, "", false),
    p("Freq. soppressore", "Suppressor Freq", 1000.0, 10000.0, 6000.0, " Hz", true),
    p("Forza", "Strength", 0.0, 100.0, 50.0, " %", false),
    p("Smoothing", "Smoothing", 0.0, 100.0, 50.0, " %", false),
];

static LEGACY_DENOISER_PARAMS: [BuiltinParam; 6] = [
    p("Soglia", "Threshold", -96.0, 0.0, -60.0, " dB", false),
    p("Riduzione", "Reduce", 0.0, 96.0, 30.0, " dB", false),
    p("Tipo di rumore", "Noise Type", -100.0, 100.0, 0.0, "", false),
    p("Smooth frequenza", "Smooth Freq", 0.0, 100.0, 50.0, " %", false),
    p("Smooth tempo", "Smooth Time", 1.0, 1000.0, 100.0, " ms", false),
    p("Smooth transizione", "Smooth Transition", 0.0, 100.0, 50.0, " %", false),
];

static LEGACY_DUCKER_PARAMS: [BuiltinParam; 7] = [
    p("Ducking", "Ducking", 0.0, 1.0, 1.0, "", false),
    p("Quantità", "Amount", 0.0, 60.0, 20.0, " dB", false),
    p("Soglia", "Threshold", -60.0, 0.0, -20.0, " dB", false),
    p("Attacco", "Attack", 1.0, 2000.0, 50.0, " ms", false),
    p("Hold", "Hold", 0.0, 4000.0, 200.0, " ms", false),
    p("Rilascio", "Release", 1.0, 4000.0, 500.0, " ms", false),
    p("Lookahead", "Lookahead", 0.0, 1.0, 0.0, "", false),
];

static LEGACY_DJ_EQ_PARAMS: [BuiltinParam; 5] = [
    p("Shelf alti", "High Shelf", -30.0, 30.0, 0.0, " dB", false),
    p("Frequenza", "Frequency", 20.0, 20000.0, 1000.0, " Hz", true),
    p("Q", "Q-Factor", 0.1, 8.0, 1.0, "", false),
    p("Guadagno", "Gain", -30.0, 30.0, 0.0, " dB", false),
    p("Shelf bassi", "Low Shelf", -30.0, 30.0, 0.0, " dB", false),
];

static LEGACY_FAT_EQ_PARAMS: [BuiltinParam; 25] = [
    p("Banda 1 On", "Band 1 On", 0.0, 1.0, 1.0, "", false),
    p("Banda 1 Guadagno", "Band 1 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Banda 1 Freq", "Band 1 Freq", 20.0, 20000.0, 60.0, " Hz", true),
    p("Banda 1 Q", "Band 1 Q", 0.1, 8.0, 0.71, "", false),
    p("Banda 2 On", "Band 2 On", 0.0, 1.0, 1.0, "", false),
    p("Banda 2 Guadagno", "Band 2 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Banda 2 Freq", "Band 2 Freq", 20.0, 20000.0, 250.0, " Hz", true),
    p("Banda 2 Q", "Band 2 Q", 0.1, 8.0, 0.71, "", false),
    p("Banda 3 On", "Band 3 On", 0.0, 1.0, 1.0, "", false),
    p("Banda 3 Guadagno", "Band 3 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Banda 3 Freq", "Band 3 Freq", 20.0, 20000.0, 1000.0, " Hz", true),
    p("Banda 3 Q", "Band 3 Q", 0.1, 8.0, 0.71, "", false),
    p("Banda 4 On", "Band 4 On", 0.0, 1.0, 1.0, "", false),
    p("Banda 4 Guadagno", "Band 4 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Banda 4 Freq", "Band 4 Freq", 20.0, 20000.0, 4000.0, " Hz", true),
    p("Banda 4 Q", "Band 4 Q", 0.1, 8.0, 0.71, "", false),
    p("Banda 5 On", "Band 5 On", 0.0, 1.0, 1.0, "", false),
    p("Banda 5 Guadagno", "Band 5 Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Banda 5 Freq", "Band 5 Freq", 20.0, 20000.0, 12000.0, " Hz", true),
    p("Banda 5 Q", "Band 5 Q", 0.1, 8.0, 0.71, "", false),
    p("Master Gain", "Master Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Banda 1 tipo", "Band 1 Type", 0.0, 1.0, 1.0, "", false),
    p("Banda 2 tipo", "Band 2 Type", 0.0, 1.0, 0.0, "", false),
    p("Banda 4 tipo", "Band 4 Type", 0.0, 1.0, 0.0, "", false),
    p("Banda 5 tipo", "Band 5 Type", 0.0, 1.0, 0.0, "", false),
];

static LEGACY_SINGLE_EQ_PARAMS: [BuiltinParam; 6] = [
    p("Tipo", "Type", 0.0, 6.0, 2.0, "", false),
    p("Guadagno", "Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Frequenza", "Frequency", 20.0, 20000.0, 1000.0, " Hz", true),
    p("Q", "Q-Factor", 0.1, 8.0, 1.0, "", false),
    p("Ordine", "Order", 1.0, 4.0, 2.0, "", false),
    p("Smoothing", "Smoothing", 0.0, 100.0, 0.0, " %", false),
];

static LEGACY_SILVER_EQ_PARAMS: [BuiltinParam; 7] = [
    p("Shelf alti", "High Shelf", -24.0, 24.0, 0.0, " dB", false),
    p("Freq. alti", "High Frequency", 20.0, 20000.0, 8000.0, " Hz", true),
    p("Frequenza", "Frequency", 20.0, 20000.0, 1000.0, " Hz", true),
    p("Q", "Q-Factor", 0.1, 8.0, 1.0, "", false),
    p("Guadagno", "Gain", -24.0, 24.0, 0.0, " dB", false),
    p("Shelf bassi", "Low Shelf", -24.0, 24.0, 0.0, " dB", false),
    p("Freq. bassi", "Low Frequency", 20.0, 20000.0, 100.0, " Hz", true),
];

static LEGACY_GROOVE_PARAMS: [BuiltinParam; 6] = [
    p("Sorgente", "Source", 0.0, 1.0, 0.0, "", false),
    p("Dimensione grani", "Grain Size", 1.0, 20.0, 1.0, " ms", false),
    p("Griglia", "Grid", 0.0, 1.0, 0.0, "", false),
    p("Swing", "Swing", 50.0, 75.0, 50.0, " %", false),
    p("Accento", "Accent", -12.0, 12.0, 0.0, " dB", false),
    p("Tempo", "Tempo", 20.0, 400.0, 120.0, " BPM", false),
];

static LEGACY_GUITAR_AMP_PARAMS: [BuiltinParam; 21] = [
    p("Modello ampli", "Amp Model", 0.0, 10.0, 0.0, "", false),
    p("Modello EQ", "EQ Model", 0.0, 3.0, 0.0, "", false),
    p("Diffusore", "Speaker", 0.0, 14.0, 0.0, "", false),
    p("Gain", "Gain", 0.0, 100.0, 50.0, " %", false),
    p("Bassi", "Bass", 0.0, 100.0, 50.0, " %", false),
    p("Medi", "Mids", 0.0, 100.0, 50.0, " %", false),
    p("Acuti", "Treble", 0.0, 100.0, 50.0, " %", false),
    p("Presence", "Presence", 0.0, 100.0, 50.0, " %", false),
    p("Master", "Master", 0.0, 100.0, 50.0, " %", false),
    p("Uscita", "Output", -24.0, 24.0, 0.0, " dB", false),
    p("Tremolo", "Tremolo", 0.0, 1.0, 0.0, "", false),
    p("Tremolo/Vibrato", "Tremolo/Vibrato", 0.0, 1.0, 0.0, "", false),
    p("Velocità modulazione", "Modulation Rate", 0.1, 20.0, 3.0, " Hz", true),
    p("Profondità modulazione", "Modulation Depth", 0.0, 100.0, 50.0, " %", false),
    p("Sync", "Sync", 0.0, 1.0, 0.0, "", false),
    p("BPM", "BPM", 20.0, 400.0, 120.0, "", false),
    p("Riverbero", "Reverb", 0.0, 1.0, 0.0, "", false),
    p("Tipo riverbero", "Reverb Type", 0.0, 2.0, 0.0, "", false),
    p("Livello riverbero", "Reverb Level", 0.0, 100.0, 30.0, " %", false),
    p("Posizione microfono", "Mic Position", 0.0, 1.0, 0.0, "", false),
    p("Tipo microfono", "Mic Type", 0.0, 1.0, 0.0, "", false),
];

static LEGACY_SPEECH_PARAMS: [BuiltinParam; 5] = [
    p("Denoise", "Denoise", -60.0, -20.0, -40.0, " dB", false),
    p("Correzione microfono", "Mic Correction", 0.0, 1.0, 0.0, "", false),
    p("Modello microfono", "Mic Model", 0.0, 3.0, 0.0, "", false),
    p("Voice Enhance", "Voice Enhance", 0.0, 1.0, 0.0, "", false),
    p("Modo enhance", "Enhance Mode", 0.0, 3.0, 0.0, "", false),
];

// ── Tabelle parametri: amplificatori (Fase 24) ──────────────────────────────

static AMP_DESIGNER_PARAMS: [BuiltinParam; 22] = [
    p("Modello", "Model", 0.0, 25.0, 0.0, "", false),
    p("Amplificatore", "Amp", 0.0, 25.0, 0.0, "", false),
    p("Diffusore", "Cabinet", 0.0, 25.0, 0.0, "", false),
    p("Tipo EQ", "EQ Type", 0.0, 4.0, 0.0, "", false),
    p("Gain", "Gain", 0.0, 10.0, 5.0, "", false),
    p("Presence", "Presence", 0.0, 10.0, 5.0, "", false),
    p("Master", "Master", 0.0, 10.0, 5.0, "", false),
    p("Bassi", "Bass", -24.0, 24.0, 0.0, " dB", false),
    p("Medi", "Mids", -24.0, 24.0, 0.0, " dB", false),
    p("Acuti", "Treble", -24.0, 24.0, 0.0, " dB", false),
    p("Uscita", "Output", -24.0, 24.0, 0.0, " dB", false),
    p("Riverbero", "Reverb", 0.0, 1.0, 0.0, "", false),
    p("Tipo riverbero", "Reverb Type", 0.0, 9.0, 0.0, "", false),
    p("Livello riverbero", "Reverb Level", 0.0, 100.0, 30.0, " %", false),
    p("Tremolo", "Tremolo", 0.0, 1.0, 0.0, "", false),
    p("Tremolo/Vibrato", "Tremolo/Vibrato", 0.0, 1.0, 0.0, "", false),
    p("Profondità", "Depth", 0.0, 100.0, 50.0, " %", false),
    p("Velocità", "Speed", 0.05, 20.0, 5.0, " Hz", true),
    p("Sync", "Sync", 0.0, 1.0, 0.0, "", false),
    p("Tipo microfono", "Mic Type", 0.0, 6.0, 0.0, "", false),
    p("Posizione microfono", "Mic Position", 0.0, 100.0, 0.0, " %", false),
    p("Distanza microfono", "Mic Distance", 0.0, 100.0, 0.0, " %", false),
];

static BASS_AMP_DESIGNER_PARAMS: [BuiltinParam; 40] = [
    p("Amplificatore", "Amp", 0.0, 2.0, 0.0, "", false),
    p("Diffusore", "Cabinet", 0.0, 7.0, 0.0, "", false),
    p("Canale", "Channel", 0.0, 1.0, 0.0, "", false),
    p("Bright", "Bright", 0.0, 1.0, 0.0, "", false),
    p("Gain", "Gain", 0.0, 10.0, 5.0, "", false),
    p("Master", "Master", 0.0, 10.0, 5.0, "", false),
    p("Uscita", "Output", -24.0, 24.0, 0.0, " dB", false),
    p("EQ", "EQ", 0.0, 1.0, 1.0, "", false),
    p("Bassi", "Bass", -24.0, 24.0, 0.0, " dB", false),
    p("Medi", "Mids", -24.0, 24.0, 0.0, " dB", false),
    p("Acuti", "Treble", -24.0, 24.0, 0.0, " dB", false),
    p("Low", "Low", 0.0, 1.0, 0.0, "", false),
    p("Medi 1-2-3", "Mid 1-2-3", 0.0, 2.0, 0.0, "", false),
    p("High", "High", 0.0, 1.0, 0.0, "", false),
    p("Boost D.I.", "DI Boost", 0.0, 10.0, 5.0, "", false),
    p("Taglio alti D.I.", "DI HF Cut", 0.0, 1.0, 0.0, "", false),
    p("Tono D.I.", "DI Tone", 0.0, 6.0, 0.0, "", false),
    p("Tono D.I. attivo", "DI Tone On", 0.0, 1.0, 1.0, "", false),
    p("Blend", "Blend", -100.0, 100.0, 0.0, " %", false),
    p("Compressore", "Compressor", 0.0, 1.0, 0.0, "", false),
    p("Hard/Soft", "Hard/Soft", 0.0, 1.0, 0.0, "", false),
    p("Compressione", "Compression", 0.0, 10.0, 5.0, "", false),
    p("Gain compressore", "Compressor Gain", -24.0, 24.0, 0.0, " dB", false),
    p("EQ aggiuntivo", "Additional EQ", 0.0, 1.0, 0.0, "", false),
    p("Tipo EQ agg.", "Add. EQ Type", 0.0, 1.0, 0.0, "", false),
    p("EQ agg. pre/post", "Add. EQ Pre/Post", 0.0, 1.0, 0.0, "", false),
    p("Grafico 1 (80 Hz)", "Graphic 1 (80 Hz)", -24.0, 24.0, 0.0, " dB", false),
    p("Grafico 2 (200 Hz)", "Graphic 2 (200 Hz)", -24.0, 24.0, 0.0, " dB", false),
    p("Grafico 3 (600 Hz)", "Graphic 3 (600 Hz)", -24.0, 24.0, 0.0, " dB", false),
    p("Grafico 4 (1.6 kHz)", "Graphic 4 (1.6 kHz)", -24.0, 24.0, 0.0, " dB", false),
    p("Grafico 5 (5 kHz)", "Graphic 5 (5 kHz)", -24.0, 24.0, 0.0, " dB", false),
    p("HiMid guadagno", "HiMid Gain", -24.0, 24.0, 0.0, " dB", false),
    p("HiMid frequenza", "HiMid Freq", 200.0, 12000.0, 2000.0, " Hz", true),
    p("HiMid Q", "HiMid Q", 0.1, 8.0, 1.0, "", false),
    p("LoMid guadagno", "LoMid Gain", -24.0, 24.0, 0.0, " dB", false),
    p("LoMid frequenza", "LoMid Freq", 30.0, 2000.0, 250.0, " Hz", true),
    p("LoMid Q", "LoMid Q", 0.1, 8.0, 1.0, "", false),
    p("Tipo microfono", "Mic Type", 0.0, 2.0, 0.0, "", false),
    p("Posizione microfono X", "Mic Position X", 0.0, 100.0, 0.0, " %", false),
    p("Distanza microfono", "Mic Distance", 0.0, 100.0, 0.0, " %", false),
];

// ── Tabelle parametri: stompbox e Pedalboard (Fase 24) ──────────────────────

const P_DRIVE: BuiltinParam = p("Drive", "Drive", 0.0, 10.0, 5.0, "", false);
const P_LEVEL: BuiltinParam = p("Livello", "Level", 0.0, 10.0, 5.0, "", false);
const P_TONE: BuiltinParam = p("Tono", "Tone", 0.0, 10.0, 5.0, "", false);
const P_MIX: BuiltinParam = p("Mix", "Mix", 0.0, 100.0, 50.0, " %", false);
const P_FEEDBACK: BuiltinParam = p("Feedback", "Feedback", 0.0, 100.0, 40.0, " %", false);
const P_RATE: BuiltinParam = p("Velocità", "Rate", 0.05, 20.0, 1.0, " Hz", true);
const P_DEPTH: BuiltinParam = p("Profondità", "Depth", 0.0, 100.0, 50.0, " %", false);
const P_SYNC: BuiltinParam = p("Sync", "Sync", 0.0, 1.0, 0.0, "", false);
const P_BPM: BuiltinParam = p("Bpm", "Bpm", 20.0, 400.0, 120.0, " BPM", false);
const P_TIME: BuiltinParam = p("Tempo", "Time", 20.0, 1000.0, 300.0, " ms", true);

static STOMP_BLUE_ECHO: [BuiltinParam; 7] = [
    P_TIME, P_FEEDBACK, P_MIX,
    p("Taglio tono", "Tone Cut", 0.0, 2.0, 0.0, "", false),
    p("Mute", "Mute", 0.0, 1.0, 0.0, "", false),
    P_SYNC, P_BPM,
];
static STOMP_SPRING_BOX: [BuiltinParam; 4] = [
    p("Tempo", "Time", 0.0, 10.0, 5.0, "", false),
    P_TONE,
    p("Stile", "Style", 0.0, 4.0, 0.0, "", false),
    P_MIX,
];
static STOMP_TIE_DYE: [BuiltinParam; 8] = [
    P_TIME, P_FEEDBACK, P_TONE,
    p("Bright/Dark", "Bright/Dark", 0.0, 1.0, 0.0, "", false),
    P_MIX,
    p("Listen", "Listen", 0.0, 1.0, 0.0, "", false),
    P_SYNC, P_BPM,
];
static STOMP_TRU_TAPE: [BuiltinParam; 10] = [
    p("Norm/Rev", "Norm/Rev", 0.0, 1.0, 0.0, "", false),
    p("Taglio bassi", "Lo Cut", 0.0, 10.0, 5.0, "", false),
    p("Taglio alti", "Hi Cut", 0.0, 10.0, 5.0, "", false),
    p("Dirt", "Dirt", 0.0, 10.0, 3.0, "", false),
    p("Flutter", "Flutter", 0.0, 10.0, 3.0, "", false),
    P_SYNC, P_TIME, P_FEEDBACK, P_MIX, P_BPM,
];
static STOMP_CANDY_FUZZ: [BuiltinParam; 2] = [P_DRIVE, P_LEVEL];
static STOMP_DOUBLE_DRAGON: [BuiltinParam; 8] = [
    P_DRIVE, P_TONE, P_LEVEL,
    p("Ingresso", "Input", 0.0, 10.0, 5.0, "", false),
    p("Squash", "Squash", 0.0, 10.0, 3.0, "", false),
    p("Contorno", "Contour", 0.0, 10.0, 5.0, "", false),
    p("Bright/Fat", "Bright/Fat", 0.0, 1.0, 0.0, "", false),
    p("Mix", "Mix", 0.0, 100.0, 100.0, " %", false),
];
static STOMP_FUZZ_MACHINE: [BuiltinParam; 3] = [
    p("Fuzz", "Fuzz", 0.0, 10.0, 6.0, "", false), P_LEVEL, P_TONE,
];
static STOMP_GRINDER: [BuiltinParam; 4] = [
    p("Grind", "Grind", 0.0, 10.0, 6.0, "", false),
    p("Filtro", "Filter", 0.0, 10.0, 5.0, "", false),
    P_LEVEL,
    p("Full/Scoop", "Full/Scoop", 0.0, 1.0, 0.0, "", false),
];
static STOMP_GRIT: [BuiltinParam; 3] = [
    p("Volume", "Volume", 0.0, 10.0, 5.0, "", false),
    p("Filtro", "Filter", 0.0, 10.0, 5.0, "", false),
    p("Distorsione", "Distortion", 0.0, 10.0, 6.0, "", false),
];
static STOMP_HAPPY_FACE: [BuiltinParam; 2] = [
    p("Fuzz", "Fuzz", 0.0, 10.0, 6.0, "", false),
    p("Volume", "Volume", 0.0, 10.0, 5.0, "", false),
];
static STOMP_HI_DRIVE: [BuiltinParam; 2] = [
    P_LEVEL,
    p("Treble/Full", "Treble/Full", 0.0, 1.0, 0.0, "", false),
];
static STOMP_MONSTER_FUZZ: [BuiltinParam; 6] = [
    p("Roar", "Roar", 0.0, 10.0, 5.0, "", false),
    p("Growl", "Growl", 0.0, 10.0, 5.0, "", false),
    P_TONE,
    p("Texture", "Texture", 0.0, 10.0, 5.0, "", false),
    p("Grain", "Grain", 0.0, 10.0, 5.0, "", false),
    P_LEVEL,
];
static STOMP_OCTAFUZZ: [BuiltinParam; 3] = [
    p("Fuzz", "Fuzz", 0.0, 10.0, 6.0, "", false), P_LEVEL, P_TONE,
];
static STOMP_RAWK: [BuiltinParam; 3] = [
    p("Crunch", "Crunch", 0.0, 10.0, 6.0, "", false), P_LEVEL, P_TONE,
];
static STOMP_TUBE_BURNER: [BuiltinParam; 10] = [
    p("Fat", "Fat", 0.0, 1.0, 0.0, "", false),
    p("Bassi", "Low", 0.0, 10.0, 5.0, "", false),
    p("Freq medi", "Mid Freq", 0.0, 10.0, 5.0, "", false),
    p("Guadagno medi", "Mid Gain", 0.0, 10.0, 5.0, "", false),
    p("Acuti", "High", 0.0, 10.0, 5.0, "", false),
    P_TONE,
    p("Bias", "Bias", 0.0, 10.0, 5.0, "", false),
    p("Squash", "Squash", 0.0, 10.0, 3.0, "", false),
    P_DRIVE,
    p("Uscita", "Output", 0.0, 10.0, 5.0, "", false),
];
static STOMP_VINTAGE_DRIVE: [BuiltinParam; 4] = [
    P_TONE, P_DRIVE, P_LEVEL,
    p("Fat", "Fat", 0.0, 1.0, 0.0, "", false),
];
static STOMP_SQUASH: [BuiltinParam; 3] = [
    p("Sustain", "Sustain", 0.0, 10.0, 5.0, "", false),
    P_LEVEL,
    p("Attack", "Attack", 0.0, 1.0, 0.0, "", false),
];
static STOMP_AUTO_FUNK: [BuiltinParam; 5] = [
    p("Sensibilità", "Sensitivity", 0.0, 10.0, 5.0, "", false),
    p("Cutoff", "Cutoff", 0.0, 10.0, 5.0, "", false),
    p("BP/LP", "BP/LP", 0.0, 1.0, 0.0, "", false),
    p("Hi/Lo", "Hi/Lo", 0.0, 1.0, 0.0, "", false),
    p("Up/Down", "Up/Down", 0.0, 1.0, 0.0, "", false),
];
static STOMP_CLASSIC_WAH: [BuiltinParam; 1] = [
    p("Pedale", "Pedal", 0.0, 100.0, 40.0, " %", false),
];
static STOMP_GRAPHIC_EQ: [BuiltinParam; 8] = [
    p("100 Hz", "100 Hz", -24.0, 24.0, 0.0, " dB", false),
    p("200 Hz", "200 Hz", -24.0, 24.0, 0.0, " dB", false),
    p("400 Hz", "400 Hz", -24.0, 24.0, 0.0, " dB", false),
    p("800 Hz", "800 Hz", -24.0, 24.0, 0.0, " dB", false),
    p("1.6 kHz", "1.6 kHz", -24.0, 24.0, 0.0, " dB", false),
    p("3.2 kHz", "3.2 kHz", -24.0, 24.0, 0.0, " dB", false),
    p("6.4 kHz", "6.4 kHz", -24.0, 24.0, 0.0, " dB", false),
    p("Livello", "Level", -24.0, 24.0, 0.0, " dB", false),
];
static STOMP_MODERN_WAH: [BuiltinParam; 3] = [
    p("Q", "Q", 0.0, 10.0, 5.0, "", false),
    p("Modo", "Mode", 0.0, 3.0, 0.0, "", false),
    p("Pedale", "Pedal", 0.0, 100.0, 40.0, " %", false),
];
static STOMP_FLANGE_FACTORY: [BuiltinParam; 12] = [
    P_RATE, P_DEPTH,
    p("Risonanza", "Reso", 0.0, 100.0, 40.0, " %", false),
    P_MIX,
    p("Onda", "Wave", 0.0, 3.0, 0.0, "", false),
    p("Simmetria", "Symmetry", 0.0, 100.0, 50.0, " %", false),
    p("Curva", "Curve", 0.0, 100.0, 50.0, " %", false),
    p("Manuale", "Manual", 0.0, 10.0, 3.0, "", false),
    p("Bassi", "Low", 0.0, 10.0, 0.0, "", false),
    p("Acuti", "High", 0.0, 10.0, 10.0, "", false),
    P_SYNC, P_BPM,
];
static STOMP_HEAVENLY_CHORUS: [BuiltinParam; 7] = [
    P_RATE, P_DEPTH,
    p("Bright", "Bright", 0.0, 1.0, 0.0, "", false),
    P_FEEDBACK,
    p("Densità", "Density", 0.0, 100.0, 50.0, " %", false),
    P_SYNC, P_BPM,
];
static STOMP_PHASE_TRIPPER: [BuiltinParam; 5] = [
    P_RATE, P_DEPTH, P_FEEDBACK, P_SYNC, P_BPM,
];
static STOMP_PHAZE2: [BuiltinParam; 15] = [
    p("Rate LFO 1", "LFO 1 Rate", 0.05, 20.0, 0.5, " Hz", true),
    p("Floor LFO 1", "LFO 1 Floor", 0.0, 10.0, 2.0, "", false),
    p("Ceiling LFO 1", "LFO 1 Ceiling", 0.0, 10.0, 7.0, "", false),
    p("Order LFO 1", "LFO 1 Order", 0.0, 3.0, 0.0, "", false),
    p("Feedback LFO 1", "LFO 1 Feedback", 0.0, 100.0, 30.0, " %", false),
    p("Tono LFO 1", "LFO 1 Tone", 0.0, 10.0, 5.0, "", false),
    p("Rate LFO 2", "LFO 2 Rate", 0.05, 20.0, 0.5, " Hz", true),
    p("Floor LFO 2", "LFO 2 Floor", 0.0, 10.0, 2.0, "", false),
    p("Ceiling LFO 2", "LFO 2 Ceiling", 0.0, 10.0, 7.0, "", false),
    p("Order LFO 2", "LFO 2 Order", 0.0, 3.0, 0.0, "", false),
    p("Feedback LFO 2", "LFO 2 Feedback", 0.0, 100.0, 30.0, " %", false),
    p("Tono LFO 2", "LFO 2 Tone", 0.0, 10.0, 5.0, "", false),
    P_MIX, P_SYNC, P_BPM,
];
static STOMP_RETRO_CHORUS: [BuiltinParam; 4] = [P_RATE, P_DEPTH, P_SYNC, P_BPM];
static STOMP_ROBO_FLANGER: [BuiltinParam; 6] = [
    P_RATE, P_DEPTH, P_FEEDBACK,
    p("Manuale", "Manual", 0.0, 10.0, 3.0, "", false),
    P_SYNC, P_BPM,
];
static STOMP_ROSWELL_RINGER: [BuiltinParam; 5] = [
    p("Lin/Exp", "Lin/Exp", 0.0, 1.0, 0.0, "", false),
    p("Frequenza", "Frequency", 0.0, 10.0, 5.0, "", false),
    p("Fine", "Fine", 0.0, 100.0, 50.0, " %", false),
    P_FEEDBACK, P_MIX,
];
static STOMP_ROTO_PHASE: [BuiltinParam; 5] = [
    P_RATE,
    p("Intensità", "Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Vintage/Modern", "Vintage/Modern", 0.0, 1.0, 0.0, "", false),
    P_SYNC, P_BPM,
];
static STOMP_SPIN_BOX: [BuiltinParam; 6] = [
    p("Cabinet", "Cabinet", 0.0, 3.0, 0.0, "", false),
    p("Velocità fast", "Fast Rate", 0.0, 10.0, 7.0, "", false),
    p("Risposta", "Response", 0.0, 10.0, 5.0, "", false),
    P_DRIVE,
    p("Bright", "Bright", 0.0, 1.0, 0.0, "", false),
    p("Velocità", "Speed", 0.0, 2.0, 2.0, "", false),
];
static STOMP_THE_VIBE: [BuiltinParam; 5] = [
    P_RATE, P_DEPTH,
    p("Tipo", "Type", 0.0, 5.0, 0.0, "", false),
    P_SYNC, P_BPM,
];
static STOMP_TOTAL_TREMOLO: [BuiltinParam; 11] = [
    P_RATE, P_DEPTH,
    p("Onda", "Wave", 0.0, 100.0, 0.0, " %", false),
    p("Smussamento", "Smooth", 0.0, 100.0, 30.0, " %", false),
    p("Volume", "Volume", 0.0, 10.0, 5.0, "", false),
    P_SYNC, P_BPM,
    p("1/2 Speed", "1/2 Speed", 0.0, 1.0, 0.0, "", false),
    p("2x Speed", "2x Speed", 0.0, 1.0, 0.0, "", false),
    p("Speed Up", "Speed Up", 0.0, 1.0, 0.0, "", false),
    p("Slow Down", "Slow Down", 0.0, 1.0, 0.0, "", false),
];
static STOMP_TREM_O_TONE: [BuiltinParam; 5] = [
    P_RATE, P_DEPTH, P_LEVEL, P_SYNC, P_BPM,
];
static STOMP_DR_OCTAVE: [BuiltinParam; 4] = [
    p("Ottava 1", "Octave 1", 0.0, 10.0, 5.0, "", false),
    p("Ottava 2", "Octave 2", 0.0, 10.0, 0.0, "", false),
    p("Direct", "Direct", 0.0, 10.0, 5.0, "", false),
    P_DRIVE,
];
static STOMP_WHAM: [BuiltinParam; 3] = [
    p("Pedale", "Pedal", 0.0, 100.0, 50.0, " %", false),
    p("Tune", "Tune", 0.0, 10.0, 5.0, "", false),
    P_MIX,
];

static PEDALBOARD_PARAMS: [BuiltinParam; 28] = [
    p("Pedale 1", "Pedal 1", 0.0, 101.0, 0.0, "", false),
    p("Pedale 2", "Pedal 2", 0.0, 101.0, 0.0, "", false),
    p("Pedale 3", "Pedal 3", 0.0, 101.0, 0.0, "", false),
    p("Pedale 4", "Pedal 4", 0.0, 101.0, 0.0, "", false),
    p("Pedale 5", "Pedal 5", 0.0, 101.0, 0.0, "", false),
    p("Pedale 6", "Pedal 6", 0.0, 101.0, 0.0, "", false),
    p("Bus 1", "Bus 1", 0.0, 1.0, 0.0, "", false),
    p("Bus 2", "Bus 2", 0.0, 1.0, 0.0, "", false),
    p("Bus 3", "Bus 3", 0.0, 1.0, 0.0, "", false),
    p("Bus 4", "Bus 4", 0.0, 1.0, 0.0, "", false),
    p("Bus 5", "Bus 5", 0.0, 1.0, 0.0, "", false),
    p("Bus 6", "Bus 6", 0.0, 1.0, 0.0, "", false),
    p("Macro A bersaglio", "Macro A Target", 0.0, 223.0, 0.0, "", false),
    p("Macro B bersaglio", "Macro B Target", 0.0, 223.0, 0.0, "", false),
    p("Macro C bersaglio", "Macro C Target", 0.0, 223.0, 0.0, "", false),
    p("Macro D bersaglio", "Macro D Target", 0.0, 223.0, 0.0, "", false),
    p("Macro E bersaglio", "Macro E Target", 0.0, 223.0, 0.0, "", false),
    p("Macro F bersaglio", "Macro F Target", 0.0, 223.0, 0.0, "", false),
    p("Macro G bersaglio", "Macro G Target", 0.0, 223.0, 0.0, "", false),
    p("Macro H bersaglio", "Macro H Target", 0.0, 223.0, 0.0, "", false),
    p("Macro A valore", "Macro A Value", 0.0, 100.0, 0.0, " %", false),
    p("Macro B valore", "Macro B Value", 0.0, 100.0, 0.0, " %", false),
    p("Macro C valore", "Macro C Value", 0.0, 100.0, 0.0, " %", false),
    p("Macro D valore", "Macro D Value", 0.0, 100.0, 0.0, " %", false),
    p("Macro E valore", "Macro E Value", 0.0, 100.0, 0.0, " %", false),
    p("Macro F valore", "Macro F Value", 0.0, 100.0, 0.0, " %", false),
    p("Macro G valore", "Macro G Value", 0.0, 100.0, 0.0, " %", false),
    p("Macro H valore", "Macro H Value", 0.0, 100.0, 0.0, " %", false),
];

// ── Multi-effetti e Mastering Assistant (Fase 24) ──

static PHAT_FX_PARAMS: [BuiltinParam; 72] = [
    p("Distorsione 1", "Distortion 1", 0.0, 10.0, 3.0, "", false),
    p("Distorsione 2", "Distortion 2", 0.0, 10.0, 0.0, "", false),
    p("Distorsione 3", "Distortion 3", 0.0, 10.0, 0.0, "", false),
    p("Filtro", "Filter", 0.0, 10.0, 10.0, "", false),
    p("Risonanza", "Resonance", 0.0, 10.0, 0.0, "", false),
    p("Tipo filtro", "Filter Type", 0.0, 4.0, 0.0, "", false),
    p("Bassi", "Bass", 0.0, 10.0, 0.0, "", false),
    p("Compressore", "Compressor", 0.0, 10.0, 0.0, "", false),
    p("Tipo compressore", "Comp Type", 0.0, 7.0, 0.0, "", false),
    p("Modulazione", "Modulation", 0.0, 10.0, 0.0, "", false),
    p("Velocità", "Rate", 0.05, 20.0, 1.0, " Hz", false),
    p("Mix FX", "Mix FX", 0.0, 100.0, 100.0, " %", false),
    p("Uscita", "Output", -24.0, 24.0, 0.0, " dB", false),
    p("Tipo distorsione 1", "Distortion 1 Type", 0.0, 10.0, 0.0, "", false),
    p("Tipo distorsione 2", "Distortion 2 Type", 0.0, 10.0, 1.0, "", false),
    p("Tipo distorsione 3", "Distortion 3 Type", 0.0, 10.0, 3.0, "", false),
    p("Filtro attivo", "Filter On", 0.0, 1.0, 1.0, "", false),
    p("Drive filtro", "Filter Drive", 0.0, 10.0, 0.0, "", false),
    p("Mix filtro", "Filter Mix", 0.0, 100.0, 100.0, " %", false),
    p("Banda attiva", "Bandpass On", 0.0, 1.0, 0.0, "", false),
    p("Tipo banda", "Bandpass Type", 0.0, 3.0, 0.0, "", false),
    p("Banda bassa", "Band Low", 0.0, 10.0, 3.0, "", false),
    p("Banda alta", "Band High", 0.0, 10.0, 7.0, "", false),
    p("Risonanza bassa", "Low Res", 0.0, 10.0, 0.0, "", false),
    p("Risonanza alta", "High Res", 0.0, 10.0, 0.0, "", false),
    p("Reject", "Reject Mix", 0.0, 100.0, 0.0, " %", false),
    p("Tipo modulazione", "Mod FX Type", 0.0, 3.0, 0.0, "", false),
    p("Modulazione attiva", "Mod FX On", 0.0, 1.0, 1.0, "", false),
    p("Bassi attivi", "Bass On", 0.0, 1.0, 1.0, "", false),
    p("Accordatura bassi", "Bass Tune", 0.0, 10.0, 2.5, "", false),
    p("Tipo bassi", "Bass Type", 0.0, 3.0, 0.0, "", false),
    p("Compressore attivo", "Comp On", 0.0, 1.0, 1.0, "", false),
    p("Rilascio compressore", "Comp Release", 0.0, 10.0, 3.0, "", false),
    p("Inviluppo attivo", "Envelope On", 0.0, 1.0, 0.0, "", false),
    p("Bersaglio inviluppo", "Envelope Target", 0.0, 15.0, 0.0, "", false),
    p("Attacco inviluppo", "Envelope Attack", 0.0, 10.0, 1.0, "", false),
    p("Rilascio inviluppo", "Envelope Release", 0.0, 10.0, 3.0, "", false),
    p("Profondità inviluppo", "Envelope Depth", 0.0, 10.0, 0.0, "", false),
    p("LFO 1 attivo", "LFO 1 On", 0.0, 1.0, 0.0, "", false),
    p("LFO 1 forma", "LFO 1 Wave", 0.0, 4.0, 0.0, "", false),
    p("LFO 1 bersaglio", "LFO 1 Target", 0.0, 15.0, 0.0, "", false),
    p("LFO 1 velocità", "LFO 1 Rate", 0.05, 20.0, 1.0, " Hz", false),
    p("LFO 1 sync", "LFO 1 Sync", 0.0, 1.0, 0.0, "", false),
    p("LFO 1 divisione", "LFO 1 Division", 0.0, 8.0, 4.0, "", false),
    p("LFO 1 profondità", "LFO 1 Depth", 0.0, 10.0, 0.0, "", false),
    p("LFO 2 attivo", "LFO 2 On", 0.0, 1.0, 0.0, "", false),
    p("LFO 2 forma", "LFO 2 Wave", 0.0, 4.0, 0.0, "", false),
    p("LFO 2 bersaglio", "LFO 2 Target", 0.0, 15.0, 0.0, "", false),
    p("LFO 2 velocità", "LFO 2 Rate", 0.05, 20.0, 0.5, " Hz", false),
    p("LFO 2 sync", "LFO 2 Sync", 0.0, 1.0, 0.0, "", false),
    p("LFO 2 divisione", "LFO 2 Division", 0.0, 8.0, 5.0, "", false),
    p("LFO 2 profondità", "LFO 2 Depth", 0.0, 10.0, 0.0, "", false),
    p("XY X attivo", "XY X On", 0.0, 1.0, 0.0, "", false),
    p("XY X bersaglio 1", "XY X Target 1", 0.0, 15.0, 0.0, "", false),
    p("XY X profondità 1", "XY X Depth 1", 0.0, 100.0, 0.0, " %", false),
    p("XY X bersaglio 2", "XY X Target 2", 0.0, 15.0, 0.0, "", false),
    p("XY X profondità 2", "XY X Depth 2", 0.0, 100.0, 0.0, " %", false),
    p("XY Y attivo", "XY Y On", 0.0, 1.0, 0.0, "", false),
    p("XY Y bersaglio 1", "XY Y Target 1", 0.0, 15.0, 0.0, "", false),
    p("XY Y profondità 1", "XY Y Depth 1", 0.0, 100.0, 0.0, " %", false),
    p("XY Y bersaglio 2", "XY Y Target 2", 0.0, 15.0, 0.0, "", false),
    p("XY Y profondità 2", "XY Y Depth 2", 0.0, 100.0, 0.0, " %", false),
    p("XY X", "XY X", 0.0, 100.0, 50.0, " %", false),
    p("XY Y", "XY Y", 0.0, 100.0, 50.0, " %", false),
    p("Limitatore", "Limiter", 0.0, 2.0, 1.0, "", false),
    p("Ingresso", "Input", -24.0, 24.0, 0.0, " dB", false),
    p("Ordine 1", "Order 1", 0.0, 5.0, 2.0, "", false),
    p("Ordine 2", "Order 2", 0.0, 5.0, 1.0, "", false),
    p("Ordine 3", "Order 3", 0.0, 5.0, 3.0, "", false),
    p("Ordine 4", "Order 4", 0.0, 5.0, 4.0, "", false),
    p("Ordine 5", "Order 5", 0.0, 5.0, 5.0, "", false),
    p("Ordine 6", "Order 6", 0.0, 5.0, 0.0, "", false),
];

static REMIX_FX_PARAMS: [BuiltinParam; 20] = [
    p("XY sinistro: effetto", "Left XY Effect", 0.0, 5.0, 0.0, "", false),
    p("XY sinistro X", "Left XY X", 0.0, 100.0, 100.0, " %", false),
    p("XY sinistro Y", "Left XY Y", 0.0, 100.0, 0.0, " %", false),
    p("XY destro: effetto", "Right XY Effect", 0.0, 5.0, 0.0, "", false),
    p("XY destro X", "Right XY X", 0.0, 100.0, 100.0, " %", false),
    p("XY destro Y", "Right XY Y", 0.0, 100.0, 0.0, " %", false),
    p("Gater", "Gater", 0.0, 100.0, 0.0, " %", false),
    p("Downsampler", "Downsampler", 0.0, 100.0, 0.0, " %", false),
    p("Reverse", "Reverse", 0.0, 1.0, 0.0, "", false),
    p("Scratch", "Scratch", 0.0, 100.0, 0.0, " %", false),
    p("Tape Stop", "Tape Stop", 0.0, 100.0, 0.0, " %", false),
    p("Mix", "Mix", 0.0, 100.0, 100.0, " %", false),
    p("Gater: divisione", "Gater Division", 0.0, 10.0, 3.0, "", false),
    p("Gater: rumore", "Gater Noise", 0.0, 100.0, 0.0, " %", false),
    p("Downsampler: tipo", "Downsampler Type", 0.0, 1.0, 0.0, "", false),
    p("Reverse: divisione", "Reverse Division", 0.0, 10.0, 3.0, "", false),
    p("Scratch: divisione", "Scratch Division", 0.0, 10.0, 3.0, "", false),
    p("Tape Stop: divisione", "Tape Stop Division", 0.0, 10.0, 3.0, "", false),
    p("FX Lock", "FX Lock", 0.0, 1.0, 0.0, "", false),
    p("Reset", "Reset", 0.0, 1.0, 0.0, "", false),
];

static STEP_FX_PARAMS: [BuiltinParam; 82] = [
    p("Ingresso", "Input", -24.0, 24.0, 0.0, " dB", false),
    p("Mix", "Mix", 0.0, 100.0, 100.0, " %", false),
    p("Uscita", "Output", -24.0, 24.0, 0.0, " dB", false),
    p("Ordine 1", "Order 1", 0.0, 4.0, 0.0, "", false),
    p("Ordine 2", "Order 2", 0.0, 4.0, 1.0, "", false),
    p("Ordine 3", "Order 3", 0.0, 4.0, 2.0, "", false),
    p("Ordine 4", "Order 4", 0.0, 4.0, 3.0, "", false),
    p("Ordine 5", "Order 5", 0.0, 4.0, 4.0, "", false),
    p("Mod FX: attivo", "Mod FX: On", 0.0, 1.0, 1.0, "", false),
    p("Mod FX: delay", "Mod FX: Delay", 0.1, 50.0, 8.0, " ms", false),
    p("Mod FX: rate", "Mod FX: Rate", 0.05, 20.0, 0.5, " Hz", false),
    p("Mod FX: profondità", "Mod FX: Depth", 0.0, 100.0, 40.0, " %", false),
    p("Mod FX: feedback", "Mod FX: Feedback", 0.0, 95.0, 20.0, " %", false),
    p("Mod FX: mix", "Mod FX: Mix", 0.0, 100.0, 50.0, " %", false),
    p("Delay: attivo", "Delay: On", 0.0, 1.0, 0.0, "", false),
    p("Delay: tipo filtro", "Delay: Filter Type", 0.0, 2.0, 0.0, "", false),
    p("Delay: feedback", "Delay: Feedback", 0.0, 95.0, 30.0, " %", false),
    p("Delay: cutoff", "Delay: Cutoff", 20.0, 20000.0, 8000.0, " Hz", true),
    p("Delay: mix", "Delay: Mix", 0.0, 100.0, 30.0, " %", false),
    p("Delay: sync", "Delay: Sync", 0.0, 1.0, 0.0, "", false),
    p("Delay: tempo L", "Delay: Time L", 1.0, 2000.0, 250.0, " ms", true),
    p("Delay: tempo R", "Delay: Time R", 1.0, 2000.0, 375.0, " ms", true),
    p("Delay: divisione L", "Delay: Division L", 0.0, 10.0, 4.0, "", false),
    p("Delay: divisione R", "Delay: Division R", 0.0, 10.0, 5.0, "", false),
    p("Filtro: attivo", "Filter: On", 0.0, 1.0, 1.0, "", false),
    p("Filtro: tipo", "Filter: Type", 0.0, 8.0, 0.0, "", false),
    p("Filtro: cutoff", "Filter: Cutoff", 20.0, 20000.0, 12000.0, " Hz", true),
    p("Filtro: risonanza", "Filter: Resonance", 0.0, 100.0, 20.0, " %", false),
    p("Filtro: drive", "Filter: Drive", 0.0, 100.0, 0.0, " %", false),
    p("Filtro: mix", "Filter: Mix", 0.0, 100.0, 100.0, " %", false),
    p("Distorsione: attivo", "Distortion: On", 0.0, 1.0, 0.0, "", false),
    p("Distorsione: exciter", "Distortion: Exciter", 0.0, 100.0, 0.0, " %", false),
    p("Distorsione: dirt", "Distortion: Dirt", 0.0, 100.0, 0.0, " %", false),
    p("Riverbero: attivo", "Reverb: On", 0.0, 1.0, 0.0, "", false),
    p("Riverbero: tipo", "Reverb: Type", 0.0, 4.0, 1.0, "", false),
    p("Riverbero: tempo", "Reverb: Time", 0.0, 100.0, 40.0, " %", false),
    p("Riverbero: mix", "Reverb: Mix", 0.0, 100.0, 20.0, " %", false),
    p("Mod 1: attivo", "Mod 1: On", 0.0, 1.0, 0.0, "", false),
    p("Mod 1: bersaglio", "Mod 1: Target", 0.0, 28.0, 0.0, "", false),
    p("Mod 1: profondità", "Mod 1: Depth", -100.0, 100.0, 0.0, " %", false),
    p("Mod 1: velocità", "Mod 1: Rate", 0.0, 7.0, 3.0, "", false),
    p("Mod 1: swing", "Mod 1: Swing", 0.0, 100.0, 0.0, " %", false),
    p("Mod 1: passi", "Mod 1: Steps", 2.0, 128.0, 16.0, "", false),
    p("Mod 1: attack", "Mod 1: Attack", 0.0, 100.0, 2.0, " %", false),
    p("Mod 1: hold", "Mod 1: Hold", 0.0, 100.0, 80.0, " %", false),
    p("Mod 1: release", "Mod 1: Release", 0.0, 100.0, 18.0, " %", false),
    p("Mod 1: curva attack", "Mod 1: Attack Curve", -100.0, 100.0, 0.0, "", false),
    p("Mod 1: curva release", "Mod 1: Release Curve", -100.0, 100.0, 0.0, "", false),
    p("Mod 2: attivo", "Mod 2: On", 0.0, 1.0, 0.0, "", false),
    p("Mod 2: bersaglio", "Mod 2: Target", 0.0, 28.0, 0.0, "", false),
    p("Mod 2: profondità", "Mod 2: Depth", -100.0, 100.0, 0.0, " %", false),
    p("Mod 2: velocità", "Mod 2: Rate", 0.0, 7.0, 3.0, "", false),
    p("Mod 2: swing", "Mod 2: Swing", 0.0, 100.0, 0.0, " %", false),
    p("Mod 2: passi", "Mod 2: Steps", 2.0, 128.0, 16.0, "", false),
    p("Mod 2: attack", "Mod 2: Attack", 0.0, 100.0, 2.0, " %", false),
    p("Mod 2: hold", "Mod 2: Hold", 0.0, 100.0, 80.0, " %", false),
    p("Mod 2: release", "Mod 2: Release", 0.0, 100.0, 18.0, " %", false),
    p("Mod 2: curva attack", "Mod 2: Attack Curve", -100.0, 100.0, 0.0, "", false),
    p("Mod 2: curva release", "Mod 2: Release Curve", -100.0, 100.0, 0.0, "", false),
    p("Mod 3: attivo", "Mod 3: On", 0.0, 1.0, 0.0, "", false),
    p("Mod 3: bersaglio", "Mod 3: Target", 0.0, 28.0, 0.0, "", false),
    p("Mod 3: profondità", "Mod 3: Depth", -100.0, 100.0, 0.0, " %", false),
    p("Mod 3: velocità", "Mod 3: Rate", 0.0, 7.0, 3.0, "", false),
    p("Mod 3: swing", "Mod 3: Swing", 0.0, 100.0, 0.0, " %", false),
    p("Mod 3: passi", "Mod 3: Steps", 2.0, 128.0, 16.0, "", false),
    p("Mod 3: attack", "Mod 3: Attack", 0.0, 100.0, 2.0, " %", false),
    p("Mod 3: hold", "Mod 3: Hold", 0.0, 100.0, 80.0, " %", false),
    p("Mod 3: release", "Mod 3: Release", 0.0, 100.0, 18.0, " %", false),
    p("Mod 3: curva attack", "Mod 3: Attack Curve", -100.0, 100.0, 0.0, "", false),
    p("Mod 3: curva release", "Mod 3: Release Curve", -100.0, 100.0, 0.0, "", false),
    p("XY X attivo", "XY X On", 0.0, 1.0, 0.0, "", false),
    p("XY X bersaglio 1", "XY X Target 1", 0.0, 28.0, 11.0, "", false),
    p("XY X profondità 1", "XY X Depth 1", 0.0, 100.0, 50.0, " %", false),
    p("XY X bersaglio 2", "XY X Target 2", 0.0, 28.0, 0.0, "", false),
    p("XY X profondità 2", "XY X Depth 2", 0.0, 100.0, 0.0, " %", false),
    p("XY Y attivo", "XY Y On", 0.0, 1.0, 0.0, "", false),
    p("XY Y bersaglio 1", "XY Y Target 1", 0.0, 28.0, 12.0, "", false),
    p("XY Y profondità 1", "XY Y Depth 1", 0.0, 100.0, 50.0, " %", false),
    p("XY Y bersaglio 2", "XY Y Target 2", 0.0, 28.0, 0.0, "", false),
    p("XY Y profondità 2", "XY Y Depth 2", 0.0, 100.0, 0.0, " %", false),
    p("XY X", "XY X", 0.0, 100.0, 50.0, " %", false),
    p("XY Y", "XY Y", 0.0, 100.0, 50.0, " %", false),
];

static BEAT_BREAKER_PARAMS: [BuiltinParam; 46] = [
    p("Pattern", "Pattern", 0.0, 9.0, 0.0, "", false),
    p("Pattern Off", "Pattern Off", 0.0, 1.0, 0.0, "", false),
    p("Lunghezza", "Length", 1.0, 16.0, 4.0, " batt.", false),
    p("De-Click", "De-Click", 0.0, 100.0, 10.0, " %", false),
    p("Bypass Below", "Bypass Below", 20.0, 2000.0, 20.0, " Hz", true),
    p("Mix", "Mix", 0.0, 100.0, 100.0, " %", false),
    p("Modo di editing", "Edit Mode", 0.0, 5.0, 0.0, "", false),
    p("Sezione", "Slice", 0.0, 31.0, 0.0, "", false),
    p("Snap Output Beat", "Snap Output Beat", 0.0, 7.0, 5.0, "", false),
    p("Snap Input Beat", "Snap Input Beat", 0.0, 7.0, 5.0, "", false),
    p("Snap Speed", "Snap Speed", 0.0, 2.0, 0.0, "", false),
    p("Snap Cutoff", "Snap Cutoff", 0.0, 3.0, 0.0, "", false),
    p("Snap Resonance", "Snap Resonance", 0.0, 3.0, 0.0, "", false),
    p("Snap Volume", "Snap Volume", 0.0, 3.0, 0.0, "", false),
    p("Snap Pan", "Snap Pan", 0.0, 3.0, 0.0, "", false),
    p("Output Beat", "Output Beat", 0.0, 100.0, 0.0, " %", false),
    p("Input Beat", "Input Beat", 0.0, 100.0, 0.0, " %", false),
    p("Speed", "Speed", -200.0, 200.0, 100.0, " %", false),
    p("Curve", "Curve", -100.0, 100.0, 0.0, "", false),
    p("Repeat", "Repeat", 1.0, 8.0, 1.0, "", false),
    p("Filtro passa-alto", "Highpass Filter", 0.0, 1.0, 0.0, "", false),
    p("Cutoff", "Cutoff", 0.0, 100.0, 100.0, " %", false),
    p("Cutoff Slope", "Cutoff Slope", -100.0, 100.0, 0.0, "", false),
    p("Cutoff Curve", "Cutoff Curve", -100.0, 100.0, 0.0, "", false),
    p("Resonance", "Resonance", 0.0, 100.0, 0.0, " %", false),
    p("Volume", "Volume", 0.0, 100.0, 100.0, " %", false),
    p("Volume Slope", "Volume Slope", -100.0, 100.0, 0.0, "", false),
    p("Volume Curve", "Volume Curve", -100.0, 100.0, 0.0, "", false),
    p("Pan", "Pan", -100.0, 100.0, 0.0, "", false),
    p("Pan Slope", "Pan Slope", -100.0, 100.0, 0.0, "", false),
    p("Pan Curve", "Pan Curve", -100.0, 100.0, 0.0, "", false),
    p("Randomize multiplo", "Randomize Multiple", 0.0, 1.0, 0.0, "", false),
    p("Random Time", "Random Time", 0.0, 100.0, 100.0, " %", false),
    p("Random Repeat", "Random Repeat", 0.0, 100.0, 100.0, " %", false),
    p("Random Cutoff", "Random Cutoff", 0.0, 100.0, 100.0, " %", false),
    p("Random Resonance", "Random Resonance", 0.0, 100.0, 100.0, " %", false),
    p("Random Volume", "Random Volume", 0.0, 100.0, 100.0, " %", false),
    p("Random Pan", "Random Pan", 0.0, 100.0, 100.0, " %", false),
    p("Random Output Beat", "Random Output Beat", 0.0, 100.0, 100.0, " %", false),
    p("Intensità Time", "Time Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Intensità Repeat", "Repeat Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Intensità Cutoff", "Cutoff Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Intensità Resonance", "Resonance Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Intensità Volume", "Volume Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Intensità Pan", "Pan Intensity", 0.0, 100.0, 50.0, " %", false),
    p("Intensità Output Beat", "Output Beat Intensity", 0.0, 100.0, 50.0, " %", false),
];

static MASTERING_PARAMS: [BuiltinParam; 14] = [
    p("Carattere", "Character", 0.0, 3.0, 0.0, "", false),
    p("Auto EQ", "Auto EQ", 0.0, 100.0, 0.0, " %", false),
    p("Loudness", "Loudness", 0.0, 10.0, 5.0, "", false),
    p("Excite", "Excite", 0.0, 1.0, 0.0, "", false),
    p("Larghezza", "Width", 0.0, 200.0, 100.0, " %", false),
    p("Bypass", "Bypass", 0.0, 1.0, 0.0, "", false),
    p("Compensazione loudness", "Loudness Compensation", 0.0, 1.0, 0.0, "", false),
    p("EQ personalizzato", "Custom EQ", 0.0, 1.0, 0.0, "", false),
    p("Bassi frequenza", "Low Freq", 20.0, 200.0, 100.0, " Hz", true),
    p("Bassi guadagno", "Low Gain", -6.0, 6.0, 0.0, " dB", false),
    p("Medi frequenza", "Mid Freq", 200.0, 8000.0, 1000.0, " Hz", true),
    p("Medi guadagno", "Mid Gain", -6.0, 6.0, 0.0, " dB", false),
    p("Alti frequenza", "High Freq", 8000.0, 20000.0, 10000.0, " Hz", true),
    p("Alti guadagno", "High Gain", -6.0, 6.0, 0.0, " dB", false),
];


/// Tabella parametri dello stompbox `id` (0–34).
fn stomp_params(id: usize) -> &'static [BuiltinParam] {
    match id {
        0 => &STOMP_BLUE_ECHO,
        1 => &STOMP_SPRING_BOX,
        2 => &STOMP_TIE_DYE,
        3 => &STOMP_TRU_TAPE,
        4 => &STOMP_CANDY_FUZZ,
        5 => &STOMP_DOUBLE_DRAGON,
        6 => &STOMP_FUZZ_MACHINE,
        7 => &STOMP_GRINDER,
        8 => &STOMP_GRIT,
        9 => &STOMP_HAPPY_FACE,
        10 => &STOMP_HI_DRIVE,
        11 => &STOMP_MONSTER_FUZZ,
        12 => &STOMP_OCTAFUZZ,
        13 => &STOMP_RAWK,
        14 => &STOMP_TUBE_BURNER,
        15 => &STOMP_VINTAGE_DRIVE,
        16 => &STOMP_SQUASH,
        17 => &STOMP_AUTO_FUNK,
        18 => &STOMP_CLASSIC_WAH,
        19 => &STOMP_GRAPHIC_EQ,
        20 => &STOMP_MODERN_WAH,
        21 => &STOMP_FLANGE_FACTORY,
        22 => &STOMP_HEAVENLY_CHORUS,
        23 => &STOMP_PHASE_TRIPPER,
        24 => &STOMP_PHAZE2,
        25 => &STOMP_RETRO_CHORUS,
        26 => &STOMP_ROBO_FLANGER,
        27 => &STOMP_ROSWELL_RINGER,
        28 => &STOMP_ROTO_PHASE,
        29 => &STOMP_SPIN_BOX,
        30 => &STOMP_THE_VIBE,
        31 => &STOMP_TOTAL_TREMOLO,
        32 => &STOMP_TREM_O_TONE,
        33 => &STOMP_DR_OCTAVE,
        34 => &STOMP_WHAM,
        _ => &[],
    }
}

/// Nome inventato dello stompbox `id` (italiano, inglese).
fn pedal_label(id: usize) -> (&'static str, &'static str) {
    const N: [(&str, &str); PEDALS] = [
        ("Eco Semplice", "Simple Echo"),
        ("Molla a Cassa", "Spring Tank"),
        ("Eco Psichedelico", "Psychedelic Echo"),
        ("Eco a Nastro", "Tape Echo"),
        ("Fuzz Dolce", "Sweet Fuzz"),
        ("Doppio Drive", "Dual Drive"),
        ("Macchina Fuzz", "Fuzz Unit"),
        ("Macinino", "Grinder"),
        ("Granulosità", "Grit"),
        ("Fuzz Sorridente", "Smiley Fuzz"),
        ("Drive Alto", "Hi-Drive"),
        ("Fuzz Mostro", "Monster Fuzz"),
        ("Fuzz Ottava", "Octave Fuzz"),
        ("Distorsione Rock", "Rock Distortion"),
        ("Brucia Valvole", "Tube Burner"),
        ("Drive Vintage", "Vintage Drive"),
        ("Compressore Squash", "Squash Compressor"),
        ("Auto-Wah Funk", "Auto-Funk"),
        ("Wah Classico", "Classic Wah"),
        ("EQ Grafico", "Graphic EQ"),
        ("Wah Moderno", "Modern Wah"),
        ("Flanger Factory", "Flanger Factory"),
        ("Coro Celestiale", "Heavenly Chorus"),
        ("Phaser Semplice", "Simple Phaser"),
        ("Phaser Doppio", "Dual Phaser"),
        ("Coro Retro", "Retro Chorus"),
        ("Flanger Robo", "Robo Flanger"),
        ("Modulatore Anello", "Ring Modulator"),
        ("Fase Rotante", "Roto Phase"),
        ("Cassa Rotante", "Rotary Speaker"),
        ("Vibrato Scanner", "Scanner Vibe"),
        ("Tremolo Totale", "Total Tremolo"),
        ("Tremolo Semplice", "Simple Tremolo"),
        ("Ottavatore", "Octaver"),
        ("Pitch Wham", "Wham"),
    ];
    N[id.min(PEDALS - 1)]
}

/// Valori di default dei parametri del pedale `id`.
fn stomp_defaults(id: usize) -> Vec<f32> {
    stomp_params(id).iter().map(|b| b.default).collect()
}

/// Tabella dei parametri del pedale `id` (accessibile dall'interfaccia).
pub fn pedal_params(id: usize) -> &'static [BuiltinParam] {
    stomp_params(id)
}

/// Valori di fabbrica dei parametri del pedale `id`.
pub fn pedal_defaults(id: usize) -> Vec<f32> {
    stomp_defaults(id)
}

/// Identificatore del pedale a partire dal tipo (`K_STOMP_BASE..=K_STOMP_LAST`).
fn pedal_of_kind(kind: u8) -> Option<usize> {
    if (K_STOMP_BASE..=K_STOMP_LAST).contains(&kind) {
        Some((kind - K_STOMP_BASE) as usize)
    } else {
        None
    }
}

/// Nome inventato dello stompbox `id` (0–34) nella lingua corrente.
pub fn pedal_name(id: usize) -> &'static str {
    let (it, en) = pedal_label(id.min(PEDALS - 1));
    tx(it, en)
}

// ── Metodi dell'effetto ─────────────────────────────────────────────────────

impl AudioFx {
    /// Identificatore del tipo (0…23).
    pub fn kind(&self) -> u8 {
        match self {
            AudioFx::ChannelEq { .. } => K_CHANNEL_EQ,
            AudioFx::LinearPhaseEq { .. } => K_LINEAR_PHASE_EQ,
            AudioFx::MatchEq { .. } => K_MATCH_EQ,
            AudioFx::SingleBandEq { .. } => K_SINGLE_BAND_EQ,
            AudioFx::VintageEq { model, .. } => match model {
                1 => K_VINTAGE_GRAPHIC_EQ,
                2 => K_VINTAGE_TUBE_EQ,
                _ => K_VINTAGE_EQ,
            },
            AudioFx::Compressor { .. } => K_COMPRESSOR,
            AudioFx::Limiter { .. } => K_LIMITER,
            AudioFx::AdaptiveLimiter { .. } => K_ADAPTIVE_LIMITER,
            AudioFx::Multipressor { .. } => K_MULTIPRESSOR,
            AudioFx::NoiseGate { .. } => K_NOISE_GATE,
            AudioFx::Expander { .. } => K_EXPANDER,
            AudioFx::Enveloper { .. } => K_ENVELOPER,
            AudioFx::DeEsser { .. } => K_DEESSER,
            AudioFx::LevelMeter { .. } => K_LEVEL_METER,
            AudioFx::LoudnessMeter { .. } => K_LOUDNESS_METER,
            AudioFx::MultiMeter { .. } => K_MULTI_METER,
            AudioFx::CorrelationMeter { .. } => K_CORRELATION,
            AudioFx::BpmCounter { .. } => K_BPM_COUNTER,
            AudioFx::Tuner { .. } => K_TUNER,
            AudioFx::Gain { .. } => K_GAIN,
            AudioFx::Io { .. } => K_IO,
            AudioFx::TestOscillator { .. } => K_TEST_OSC,
            AudioFx::DownMixer { .. } => K_DOWN_MIXER,
            AudioFx::TapeDelay { .. } => K_TAPE_DELAY,
            AudioFx::Echo { .. } => K_ECHO,
            AudioFx::SampleDelay { .. } => K_SAMPLE_DELAY,
            AudioFx::StereoDelay { .. } => K_STEREO_DELAY,
            AudioFx::DelayDesigner { .. } => K_DELAY_DESIGNER,
            AudioFx::ChromaVerb { .. } => K_CHROMAVERB,
            AudioFx::EnVerb { .. } => K_ENVERB,
            AudioFx::Quantec { .. } => K_QUANTEC,
            AudioFx::SilverVerb { .. } => K_SILVERVERB,
            AudioFx::SpaceDesigner { .. } => K_SPACE_DESIGNER,
            AudioFx::Chorus { .. } => K_CHORUS,
            AudioFx::Ensemble { .. } => K_ENSEMBLE,
            AudioFx::Flanger { .. } => K_FLANGER,
            AudioFx::Microphaser { .. } => K_MICROPHASER,
            AudioFx::ModulationDelay { .. } => K_MODULATION_DELAY,
            AudioFx::Phaser { .. } => K_PHASER,
            AudioFx::Ringshifter { .. } => K_RINGSHIFTER,
            AudioFx::RotorCabinet { .. } => K_ROTOR_CABINET,
            AudioFx::ScannerVibrato { .. } => K_SCANNER_VIBRATO,
            AudioFx::Spreader { .. } => K_SPREADER,
            AudioFx::Tremolo { .. } => K_TREMOLO,
            AudioFx::PitchCorrection { .. } => K_PITCH_CORRECTION,
            AudioFx::PitchShifter { .. } => K_PITCH_SHIFTER,
            AudioFx::VocalTransformer { .. } => K_VOCAL_TRANSFORMER,
            AudioFx::Bitcrusher { .. } => K_BITCRUSHER,
            AudioFx::ChromaGlow { .. } => K_CHROMAGLOW,
            AudioFx::ClipDistortion { .. } => K_CLIP_DISTORTION,
            AudioFx::Distortion { .. } => K_DISTORTION,
            AudioFx::Overdrive { .. } => K_OVERDRIVE,
            AudioFx::Distortion2 { .. } => K_DISTORTION_II,
            AudioFx::PhaseDistortion { .. } => K_PHASE_DISTORTION,
            AudioFx::Exciter { .. } => K_EXCITER,
            AudioFx::SubBass { .. } => K_SUBBASS,
            AudioFx::AutoFilter { .. } => K_AUTO_FILTER,
            AudioFx::FuzzWah { .. } => K_FUZZ_WAH,
            AudioFx::SpectralGate { .. } => K_SPECTRAL_GATE,
            AudioFx::EvocFilterbank { .. } => K_EVOC_FILTERBANK,
            AudioFx::EvocTrackOsc { .. } => K_EVOC_TRACK_OSC,
            AudioFx::BinauralPost { .. } => K_BINAURAL_POST,
            AudioFx::DirectionMixer { .. } => K_DIRECTION_MIXER,
            AudioFx::StereoSpread { .. } => K_STEREO_SPREAD,
            AudioFx::LegacyAverb { .. } => K_LEGACY_AVERB,
            AudioFx::LegacyBassAmp { .. } => K_LEGACY_BASS_AMP,
            AudioFx::LegacyDeEsser { .. } => K_LEGACY_DEESSER,
            AudioFx::LegacyDenoiser { .. } => K_LEGACY_DENOISER,
            AudioFx::LegacyDucker { .. } => K_LEGACY_DUCKER,
            AudioFx::LegacyDjEq { .. } => K_LEGACY_DJ_EQ,
            AudioFx::LegacyFatEq { .. } => K_LEGACY_FAT_EQ,
            AudioFx::LegacySingleEq { .. } => K_LEGACY_SINGLE_EQ,
            AudioFx::LegacySilverEq { .. } => K_LEGACY_SILVER_EQ,
            AudioFx::LegacyGroove { .. } => K_LEGACY_GROOVE,
            AudioFx::LegacyGuitarAmp { .. } => K_LEGACY_GUITAR_AMP,
            AudioFx::LegacySpeech { .. } => K_LEGACY_SPEECH,
            AudioFx::AmpDesigner { .. } => K_AMP_DESIGNER,
            AudioFx::BassAmpDesigner { .. } => K_BASS_AMP_DESIGNER,
            AudioFx::Stomp { pedal, .. } => K_STOMP_BASE + (*pedal).min(PEDALS as u8 - 1),
            AudioFx::Pedalboard { .. } => K_PEDALBOARD,
            AudioFx::PhatFx { .. } => K_PHAT_FX,
            AudioFx::RemixFx { .. } => K_REMIX_FX,
            AudioFx::StepFx { .. } => K_STEP_FX,
            AudioFx::BeatBreaker { .. } => K_BEAT_BREAKER,
            AudioFx::MasteringAssistant { .. } => K_MASTERING,
        }
    }

    /// Nome localizzato del tipo.
    /// Nome del plug-in: in Logic italiano i nomi non sono tradotti (menu degli slot).
    pub fn label_of(kind: u8) -> String {
        match kind {
            K_CHANNEL_EQ => tx("Channel EQ", "Channel EQ"),
            K_LINEAR_PHASE_EQ => tx("Linear Phase EQ", "Linear Phase EQ"),
            K_MATCH_EQ => tx("Match EQ", "Match EQ"),
            K_SINGLE_BAND_EQ => tx("Single Band EQ", "Single Band EQ"),
            K_VINTAGE_EQ => tx("Vintage Console EQ", "Vintage Console EQ"),
            K_VINTAGE_GRAPHIC_EQ => tx("Vintage Graphic EQ", "Vintage Graphic EQ"),
            K_VINTAGE_TUBE_EQ => tx("Vintage Tube EQ", "Vintage Tube EQ"),
            K_COMPRESSOR => tx("Compressor", "Compressor"),
            K_LIMITER => tx("Limiter", "Limiter"),
            K_ADAPTIVE_LIMITER => tx("Adaptive Limiter", "Adaptive Limiter"),
            K_MULTIPRESSOR => tx("Multipressor", "Multipressor"),
            K_NOISE_GATE => tx("Noise Gate", "Noise Gate"),
            K_EXPANDER => tx("Expander", "Expander"),
            K_ENVELOPER => tx("Enveloper", "Enveloper"),
            K_DEESSER => tx("DeEsser 2", "DeEsser 2"),
            K_LEVEL_METER => tx("Level Meter", "Level Meter"),
            K_LOUDNESS_METER => tx("Loudness Meter", "Loudness Meter"),
            K_MULTI_METER => tx("MultiMeter", "MultiMeter"),
            K_CORRELATION => tx("Correlation Meter", "Correlation Meter"),
            K_BPM_COUNTER => tx("BPM Counter", "BPM Counter"),
            K_TUNER => tx("Tuner", "Tuner"),
            K_GAIN => tx("Gain", "Gain"),
            K_IO => tx("I/O", "I/O"),
            K_TEST_OSC => tx("Test Oscillator", "Test Oscillator"),
            K_DOWN_MIXER => tx("Down Mixer", "Down Mixer"),
            K_TAPE_DELAY => tx("Tape Delay", "Tape Delay"),
            K_ECHO => tx("Echo", "Echo"),
            K_SAMPLE_DELAY => tx("Sample Delay", "Sample Delay"),
            K_STEREO_DELAY => tx("Stereo Delay", "Stereo Delay"),
            K_DELAY_DESIGNER => tx("Delay Designer", "Delay Designer"),
            K_CHROMAVERB => tx("ChromaVerb", "ChromaVerb"),
            K_ENVERB => tx("EnVerb", "EnVerb"),
            K_QUANTEC => tx("Quantec Room Simulator", "Quantec Room Simulator"),
            K_SILVERVERB => tx("SilverVerb", "SilverVerb"),
            K_SPACE_DESIGNER => tx("Space Designer", "Space Designer"),
            K_CHORUS => tx("Chorus", "Chorus"),
            K_ENSEMBLE => tx("Ensemble", "Ensemble"),
            K_FLANGER => tx("Flanger", "Flanger"),
            K_MICROPHASER => tx("Microphaser", "Microphaser"),
            K_MODULATION_DELAY => tx("Modulation Delay", "Modulation Delay"),
            K_PHASER => tx("Phaser", "Phaser"),
            K_RINGSHIFTER => tx("Ringshifter", "Ringshifter"),
            K_ROTOR_CABINET => tx("Rotor Cabinet", "Rotor Cabinet"),
            K_SCANNER_VIBRATO => tx("Scanner Vibrato", "Scanner Vibrato"),
            K_SPREADER => tx("Spreader", "Spreader"),
            K_TREMOLO => tx("Tremolo", "Tremolo"),
            K_PITCH_CORRECTION => tx("Pitch Correction", "Pitch Correction"),
            K_PITCH_SHIFTER => tx("Pitch Shifter", "Pitch Shifter"),
            K_VOCAL_TRANSFORMER => tx("Vocal Transformer", "Vocal Transformer"),
            K_BITCRUSHER => tx("Bitcrusher", "Bitcrusher"),
            K_CHROMAGLOW => tx("ChromaGlow", "ChromaGlow"),
            K_CLIP_DISTORTION => tx("Clip Distortion", "Clip Distortion"),
            K_DISTORTION => tx("Distortion", "Distortion"),
            K_OVERDRIVE => tx("Overdrive", "Overdrive"),
            K_DISTORTION_II => tx("Distortion II", "Distortion II"),
            K_PHASE_DISTORTION => tx("Phase Distortion", "Phase Distortion"),
            K_EXCITER => tx("Exciter", "Exciter"),
            K_SUBBASS => tx("SubBass", "SubBass"),
            K_AUTO_FILTER => tx("AutoFilter", "AutoFilter"),
            K_FUZZ_WAH => tx("Fuzz-Wah", "Fuzz-Wah"),
            K_SPECTRAL_GATE => tx("Spectral Gate", "Spectral Gate"),
            K_EVOC_FILTERBANK => tx("EVOC 20 Filterbank", "EVOC 20 Filterbank"),
            K_EVOC_TRACK_OSC => tx("EVOC 20 TrackOscillator", "EVOC 20 TrackOscillator"),
            K_BINAURAL_POST => tx("Binaural Post-Processing", "Binaural Post-Processing"),
            K_DIRECTION_MIXER => tx("Direction Mixer", "Direction Mixer"),
            K_STEREO_SPREAD => tx("Stereo Spread", "Stereo Spread"),
            // Legacy: i nomi ufficiali non sono localizzati.
            K_LEGACY_AVERB => tx("AVerb (Legacy)", "AVerb (Legacy)"),
            K_LEGACY_BASS_AMP => tx("Bass Amp (Legacy)", "Bass Amp (Legacy)"),
            K_LEGACY_DEESSER => tx("DeEsser (Legacy)", "DeEsser (Legacy)"),
            K_LEGACY_DENOISER => tx("Denoiser (Legacy)", "Denoiser (Legacy)"),
            K_LEGACY_DUCKER => tx("Ducker (Legacy)", "Ducker (Legacy)"),
            K_LEGACY_DJ_EQ => tx("DJ EQ (Legacy)", "DJ EQ (Legacy)"),
            K_LEGACY_FAT_EQ => tx("Fat EQ (Legacy)", "Fat EQ (Legacy)"),
            K_LEGACY_SINGLE_EQ => tx("Single-Band EQ (Legacy)", "Single-Band EQ (Legacy)"),
            K_LEGACY_SILVER_EQ => tx("Silver EQ (Legacy)", "Silver EQ (Legacy)"),
            K_LEGACY_GROOVE => tx("Grooveshifter (Legacy)", "Grooveshifter (Legacy)"),
            K_LEGACY_GUITAR_AMP => tx("Guitar Amp Pro (Legacy)", "Guitar Amp Pro (Legacy)"),
            K_LEGACY_SPEECH => tx("Speech Enhancer (Legacy)", "Speech Enhancer (Legacy)"),
            K_AMP_DESIGNER => tx("Amp Modeler", "Amp Modeler"),
            K_BASS_AMP_DESIGNER => tx("Bass Amp", "Bass Amp"),
            K_PEDALBOARD => tx("Pedalboard", "Pedalboard"),
            K_PHAT_FX => tx("Phat FX", "Phat FX"),
            K_REMIX_FX => tx("Remix FX", "Remix FX"),
            K_STEP_FX => tx("Step FX", "Step FX"),
            K_BEAT_BREAKER => tx("Beat Breaker", "Beat Breaker"),
            K_MASTERING => tx("Mastering Assistant", "Mastering Assistant"),
            _ if pedal_of_kind(kind).is_some() => {
                let (it, en) = pedal_label(pedal_of_kind(kind).unwrap());
                tx(it, en)
            }
            _ => tx("Effetto", "Effect"),
        }
        .into()
    }

    pub fn label(&self) -> String {
        Self::label_of(self.kind())
    }

    /// 0 EQ, 1 dinamica, 2 misuratori, 3 utilità, 4 delay, 5 riverberi,
    /// 6 modulazione, 7 intonazione, 8 distorsione, 9 specializzati, 10 filtro,
    /// 11 imaging, 12 legacy, 13 amplificatori e pedali.
    pub fn category_of(kind: u8) -> u8 {
        match kind {
            0..=4 | K_VINTAGE_GRAPHIC_EQ | K_VINTAGE_TUBE_EQ => 0,
            5..=12 => 1,
            13..=18 => 2,
            19..=22 => 3,
            23..=27 => 4,
            28..=32 => 5,
            33..=43 => 6,
            44..=46 => 7,
            47..=53 => 8,
            54..=55 => 9,
            56..=60 => 10,
            61..=63 => 11,
            64..=75 => 12,
            76..=K_PEDALBOARD => 13,
            114..=117 => 14,
            _ => 15,
        }
    }

    /// Istanza predefinita del tipo (per i menu degli slot).
    pub fn default_of(kind: u8) -> AudioFx {
        match kind {
            K_VINTAGE_GRAPHIC_EQ | K_VINTAGE_TUBE_EQ => {
                let mut v = AudioFx::default_of(K_VINTAGE_EQ);
                if let AudioFx::VintageEq { model, out_model, .. } = &mut v {
                    // ogni EQ parte con il proprio stadio d'uscita (Punchy / Silky)
                    *model = if kind == K_VINTAGE_GRAPHIC_EQ { 1 } else { 2 };
                    *out_model = *model;
                }
                v
            }
            K_CHANNEL_EQ => AudioFx::ChannelEq { enabled: true, eq: ChannelEq::default() },
            K_LINEAR_PHASE_EQ => AudioFx::LinearPhaseEq { enabled: true, eq: ChannelEq::default() },
            K_MATCH_EQ => AudioFx::MatchEq {
                enabled: true,
                freqs: d_freqs(),
                gains: [0.0; 8],
                qs: d_qs(),
                learn: 0,
                smoothing: 1.0,
                trim_db: 0.0,
                match_on: false,
                apply: 100.0,
                phase: 0,
                ease_in_on: false,
                ease_in_lo: 20.0,
                ease_in_hi: 200.0,
                ease_out_on: false,
                ease_out_lo: 5000.0,
                ease_out_hi: 20000.0,
                limit_boost_on: false,
                limit_boost_db: 6.0,
                limit_cut_on: false,
                limit_cut_db: 6.0,
                learn_src: d_learn(),
                learn_ref: d_learn(),
            },
            K_SINGLE_BAND_EQ => AudioFx::SingleBandEq { enabled: true, kind: 2, freq: 1000.0, gain_db: 3.0, q: 1.0 },
            K_VINTAGE_EQ => AudioFx::VintageEq {
                enabled: true,
                model: 0,
                drive_db: 0.0,
                out_model: 0,
                linear_phase: false,
                volume_db: 0.0,
                c_eq_on: 1.0,
                c_lowcut_on: false,
                c_lowcut_hz: 50.0,
                c_low_on: 1.0,
                c_low_gain: 0.0,
                c_low_hz: 60.0,
                c_mid_on: 1.0,
                c_mid_gain: 0.0,
                c_mid_hz: 700.0,
                c_high_on: 1.0,
                c_high_gain: 0.0,
                g_eq_on: 1.0,
                g_tune: 0.0,
                g_bands: [0.0; 10],
                t_up_on: 1.0,
                t_low_boost: 0.0,
                t_low_atten: 0.0,
                t_low_hz: 60.0,
                t_high_boost: 0.0,
                t_high_bw: 0.5,
                t_high_hz: 5000.0,
                t_high_atten: 0.0,
                t_atten_sel_hz: 10000.0,
                t_low_on: 1.0,
                t_llow_hz: 500.0,
                t_low_peak: 0.0,
                t_dip_hz: 1000.0,
                t_dip: 0.0,
                t_lhigh_hz: 3000.0,
                t_high_peak: 0.0,
            },
            // Valori di «Preset di default» di Logic (plugin_params/Compressor_default.json).
            K_COMPRESSOR => AudioFx::Compressor {
                enabled: true,
                mode: 0,
                threshold_db: -20.0,
                ratio: 2.1,
                attack_ms: 15.0,
                release_ms: 51.0,
                knee_db: 6.0,
                mix: 1.0,
                sidechain_hp: 7040.0,
                auto_gain: 2.0,
                makeup_db: 0.0,
                input_gain_db: 0.0,
                auto_release: true,
                sc_type: 0,
                sc_q: 1.0,
                sc_gain_db: 0.0,
                sc_listen: false,
                limiter_on: false,
                limiter_threshold_db: 0.0,
                distortion: 0,
                output_gain_db: 0.0,
                knee: 0.7,
                peak_rms: 1,
                sc_detect: 0,
                sc_state: 0,
                display_sel: 0,
                view_sel: 1,
            },
            K_LIMITER => AudioFx::Limiter {
                enabled: true,
                ceiling_db: -0.2,
                gain_db: 0.0,
                lookahead_ms: 5.0,
                release_ms: 100.0,
                soft: 1.0,
                output_db: 0.0,
                mode: 0,
                true_peak: false,
            },
            K_ADAPTIVE_LIMITER => AudioFx::AdaptiveLimiter {
                enabled: true,
                ceiling_db: -0.2,
                drive_db: 0.0,
                lookahead_ms: 5.0,
                remove_dc: false,
                true_peak: false,
            },
            K_MULTIPRESSOR => AudioFx::Multipressor {
                enabled: true,
                crossover: d_xover(),
                bands: Default::default(),
                trim_db: 0.0,
                auto_gain: false,
                lookahead_ms: 0.0,
            },
            K_NOISE_GATE => AudioFx::NoiseGate {
                enabled: true,
                threshold_db: -50.0,
                reduction_db: -60.0,
                attack_ms: 1.0,
                hold_ms: 10.0,
                release_ms: 100.0,
                hysteresis_db: 2.0,
                lookahead_ms: 2.5,
                mode: 0,
                characteristics: 0,
                monitor: false,
                filter_on: false,
                sc_high_hz: 12000.0,
                sc_low_hz: 100.0,
            },
            K_EXPANDER => AudioFx::Expander {
                enabled: true,
                threshold_db: -30.0,
                ratio: 1.0,
                gain_db: 0.0,
                auto_gain: false,
                knee_db: 6.0,
                attack_ms: 5.0,
                release_ms: 150.0,
                clip: 0,
                detector: 0,
            },
            K_ENVELOPER => AudioFx::Enveloper {
                enabled: true,
                threshold_db: -60.0,
                attack_gain_pct: 0.0,
                attack_ms: 20.0,
                release_ms: 1500.0,
                release_gain_pct: 0.0,
                out_db: 0.0,
                lookahead_ms: 0.0,
            },
            K_DEESSER => AudioFx::DeEsser {
                enabled: true,
                freq: 6500.0,
                sens_db: -24.0,
                max_reduction_db: 12.0,
                mode: 0,
                range: 0,
                filter: 0,
                listen: false,
            },
            K_LEVEL_METER => AudioFx::LevelMeter { enabled: true, mode: 0, target_db: -20.0 },
            K_LOUDNESS_METER => AudioFx::LoudnessMeter { enabled: true, target_lufs: -23.0, running: true, vertical: true },
            K_MULTI_METER => AudioFx::MultiMeter { enabled: true, view: 2, top_db: 0.0, range_db: 60.0, detect: 2, mode: 0 },
            K_CORRELATION => AudioFx::CorrelationMeter { enabled: true, reaction: 1, vertical: true },
            K_BPM_COUNTER => AudioFx::BpmCounter { enabled: true, mult: 0 },
            K_TUNER => AudioFx::Tuner { enabled: true, reference_hz: 440.0, mute: false },
            K_GAIN => AudioFx::Gain {
                enabled: true,
                gain_db: 0.0,
                phase_l: false,
                phase_r: false,
                balance: 0.0,
                swap_lr: false,
                mono: false,
            },
            K_IO => AudioFx::Io {
                enabled: true,
                gain_db: 0.0,
                input_gain_db: 0.0,
                dry_wet: 1.0,
                latency_ms: 0.0,
                mid_side: false,
            },
            K_TEST_OSC => AudioFx::TestOscillator {
                enabled: true,
                kind: 0,
                freq: 1000.0,
                level_db: -12.0,
                mute_input: 1.0,
                mode: 0,
                sweep_time_s: 1.0,
                sweep_log: true,
                start_hz: 20.0,
                end_hz: 20000.0,
                trigger_mode: 0,
                trigger: false,
                dim: false,
                decorrelated: false,
                anti_aliased: false,
            },
            K_TAPE_DELAY => {
                // Preset di default di Logic (plugin_params/TapeDelay_default.json).
                let p = TapeDelayParams::default();
                AudioFx::TapeDelay {
                    enabled: true,
                    sync: p.sync,
                    note: p.note,
                    delay_ms: p.delay_ms,
                    deviation: p.deviation,
                    smoothing: p.smoothing,
                    clip_db: p.clip_db,
                    spread: p.spread,
                    tape_head: p.tape_head,
                    low_cut: p.low_cut,
                    high_cut: p.high_cut,
                    lfo_rate: p.lfo_rate,
                    lfo_intensity: p.lfo_intensity,
                    flutter_rate: p.flutter_rate,
                    flutter_intensity: p.flutter_intensity,
                    feedback: p.feedback,
                    freeze: p.freeze,
                    dry: p.dry,
                    wet: p.wet,
                    sync_time: p.sync_time,
                    note_l: p.note_l,
                }
            }
            K_ECHO => AudioFx::Echo {
                enabled: true,
                note: 12,
                feedback: 50.0,
                color: 50.0,
                dry: 100.0,
                wet: 50.0,
            },
            K_SAMPLE_DELAY => AudioFx::SampleDelay {
                enabled: true,
                unit: 0,
                link: true,
                delay_l: 0.0,
                delay_r: 0.0,
            },
            K_STEREO_DELAY => AudioFx::StereoDelay {
                enabled: true,
                input: 3,
                tempo_sync: false,
                routing: 0,
                stereo_link: true,
                note_l: 12,
                note_r: 12,
                delay_l_ms: 500.0,
                delay_r_ms: 500.0,
                deviation_l: 0.0,
                deviation_r: 0.0,
                low_cut_l: 20.0,
                low_cut_r: 20.0,
                high_cut_l: 20000.0,
                high_cut_r: 20000.0,
                feedback_l: 50.0,
                feedback_r: 50.0,
                feedback_phase_l: false,
                feedback_phase_r: false,
                crossfeed_lr: 0.0,
                crossfeed_rl: 0.0,
                crossfeed_phase: false,
                out_l: 100.0,
                out_r: 100.0,
            },
            K_DELAY_DESIGNER => {
                let p = DelayDesignerParams::default();
                AudioFx::DelayDesigner {
                    enabled: true,
                    sync: p.sync,
                    grid: p.grid,
                    swing: p.swing,
                    feedback_on: p.feedback_on,
                    feedback_tap: p.feedback_tap,
                    feedback_level: p.feedback_level,
                    dry: p.dry,
                    wet: p.wet,
                    taps: p.taps,
                }
            }
            K_CHROMAVERB => {
                let p = ChromaVerbParams::default();
                AudioFx::ChromaVerb {
                    enabled: true,
                    room: p.room,
                    attack: p.attack,
                    size: p.size,
                    density: p.density,
                    predelay: p.predelay,
                    predelay_sync: p.predelay_sync,
                    decay: p.decay,
                    decay_sync: p.decay_sync,
                    freeze: p.freeze,
                    distance: p.distance,
                    dry: p.dry,
                    wet: p.wet,
                    width: p.width,
                    quality: p.quality,
                    mod_speed: p.mod_speed,
                    mod_depth: p.mod_depth,
                    mod_source: p.mod_source,
                    smoothing: p.smoothing,
                    early_late: p.early_late,
                    mono_maker: p.mono_maker,
                    mono_freq: p.mono_freq,
                    damp_low_freq: p.damp_low_freq,
                    damp_low_ratio: p.damp_low_ratio,
                    damp_low_q: p.damp_low_q,
                    damp_high_freq: p.damp_high_freq,
                    damp_high_ratio: p.damp_high_ratio,
                    damp_high_q: p.damp_high_q,
                    eq_on: p.eq_on,
                    eq1_freq: p.eq1_freq,
                    eq2_freq: p.eq2_freq,
                    eq2_gain: p.eq2_gain,
                    eq3_freq: p.eq3_freq,
                    eq3_gain: p.eq3_gain,
                    eq3_q: p.eq3_q,
                    eq4_freq: p.eq4_freq,
                    eq4_gain: p.eq4_gain,
                    eq4_q: p.eq4_q,
                    eq5_freq: p.eq5_freq,
                    eq5_gain: p.eq5_gain,
                    eq6_freq: p.eq6_freq,
                    ext: p.ext,
                }
            }
            K_ENVERB => {
                let p = EnVerbParams::default();
                AudioFx::EnVerb {
                    enabled: true,
                    attack: p.attack,
                    decay: p.decay,
                    sustain: p.sustain,
                    release: p.release,
                    hold: p.hold,
                    predelay: p.predelay,
                    dry_delay: p.dry_delay,
                    density: p.density,
                    spread: p.spread,
                    high_cut: p.high_cut,
                    crossover: p.crossover,
                    low_level: p.low_level,
                    dry: p.dry,
                    wet: p.wet,
                }
            }
            K_QUANTEC => {
                let p = QuantecParams::default();
                AudioFx::Quantec {
                    enabled: true,
                    model: p.model,
                    room_size: p.room_size,
                    reverb_time: p.reverb_time,
                    low_mult: p.low_mult,
                    high_mult: p.high_mult,
                    freeze: p.freeze,
                    enhance: p.enhance,
                    first_delay: p.first_delay,
                    reverb_delay: p.reverb_delay,
                    dry_level: p.dry_level,
                    first_level: p.first_level,
                    reverb_level: p.reverb_level,
                    first_spread: p.first_spread,
                    high_cut: p.high_cut,
                    bass_gain: p.bass_gain,
                    bass_xover: p.bass_xover,
                    ad_da: p.ad_da,
                    ad_da_drive: p.ad_da_drive,
                    density: p.density,
                    reverb_correlation: p.reverb_correlation,
                    ext: p.ext,
                }
            }
            K_SILVERVERB => {
                let p = SilverVerbParams::default();
                AudioFx::SilverVerb {
                    enabled: true,
                    predelay: p.predelay,
                    reflectivity: p.reflectivity,
                    size: p.size,
                    density_time: p.density_time,
                    low_cut: p.low_cut,
                    high_cut: p.high_cut,
                    mod_on: p.mod_on,
                    rate: p.rate,
                    phase: p.phase,
                    intensity: p.intensity,
                    dry: p.dry,
                    wet: p.wet,
                }
            }
            K_SPACE_DESIGNER => {
                let p = SpaceDesignerParams::default();
                AudioFx::SpaceDesigner {
                    enabled: true,
                    mode: p.mode,
                    quality: p.quality,
                    ir_offset: p.ir_offset,
                    reverse: p.reverse,
                    input: p.input,
                    predelay_sync: p.predelay_sync,
                    predelay: p.predelay,
                    length: p.length,
                    size: p.size,
                    refl_shape: p.refl_shape,
                    xover: p.xover,
                    lo_spread: p.lo_spread,
                    hi_spread: p.hi_spread,
                    volume_comp: p.volume_comp,
                    latency_comp: p.latency_comp,
                    dry: p.dry,
                    wet: p.wet,
                    ir_path: p.ir_path,
                    ir_type: p.ir_type,
                    ir_l: Vec::new(),
                    ir_r: Vec::new(),
                    ir_lr: Vec::new(),
                    ir_rl: Vec::new(),
                    ir_sr: 0,
                }
            }
            K_CHORUS => {
                let p = ChorusParams::default();
                AudioFx::Chorus {
                    enabled: true,
                    rate: p.rate,
                    intensity: p.intensity,
                    d_mode: p.d_mode,
                    mix: p.mix,
                }
            }
            K_ENSEMBLE => {
                let p = EnsembleParams::default();
                AudioFx::Ensemble {
                    enabled: true,
                    lfo1_on: p.lfo1_on,
                    lfo1_rate: p.lfo1_rate,
                    lfo1_int: p.lfo1_int,
                    lfo2_on: p.lfo2_on,
                    lfo2_rate: p.lfo2_rate,
                    lfo2_int: p.lfo2_int,
                    rand_on: p.rand_on,
                    rand_rate: p.rand_rate,
                    rand_int: p.rand_int,
                    voices: p.voices,
                    spread: p.spread,
                    phase: p.phase,
                    volume_comp: p.volume_comp,
                    mix: p.mix,
                }
            }
            K_FLANGER => {
                let p = FlangerParams::default();
                AudioFx::Flanger {
                    enabled: true,
                    sync: p.sync,
                    rate: p.rate,
                    intensity: p.intensity,
                    feedback: p.feedback,
                    mix: p.mix,
                }
            }
            K_MICROPHASER => {
                let p = MicrophaserParams::default();
                AudioFx::Microphaser {
                    enabled: true,
                    sync: p.sync,
                    rate: p.rate,
                    intensity: p.intensity,
                    feedback: p.feedback,
                }
            }
            K_MODULATION_DELAY => {
                let p = ModDelayParams::default();
                AudioFx::ModulationDelay {
                    enabled: true,
                    intensity: p.intensity,
                    time_ms: p.time_ms,
                    feedback: p.feedback,
                    de_warble: p.de_warble,
                    constant_mod: p.constant_mod,
                    d_mode: p.d_mode,
                    rate1: p.rate1,
                    rate2: p.rate2,
                    link: p.link,
                    lfo_mix: p.lfo_mix,
                    phase: p.phase,
                    distribution: p.distribution,
                    filter: p.filter,
                    low_cut: p.low_cut,
                    high_cut: p.high_cut,
                    volume_mod: p.volume_mod,
                    out_mix: p.out_mix,
                }
            }
            K_PHASER => {
                let p = PhaserParams::default();
                AudioFx::Phaser {
                    enabled: true,
                    stages: p.stages,
                    sweep_mode: p.sweep_mode,
                    ceiling: p.ceiling,
                    floor: p.floor,
                    rate1: p.rate1,
                    sync1: p.sync1,
                    rate2: p.rate2,
                    sync2: p.sync2,
                    phase: p.phase,
                    lfo_mix: p.lfo_mix,
                    distribution: p.distribution,
                    level: p.level,
                    warmth: p.warmth,
                    low_cut: p.low_cut,
                    high_cut: p.high_cut,
                    filter: p.filter,
                    out_mix: p.out_mix,
                }
            }
            K_RINGSHIFTER => {
                let p = RingshifterParams::default();
                AudioFx::Ringshifter {
                    enabled: true,
                    mode: p.mode,
                    frequency: p.frequency,
                    lin_exp: p.lin_exp,
                    env_freq: p.env_freq,
                    lfo_freq: p.lfo_freq,
                    delay_sync: p.delay_sync,
                    delay_time: p.delay_time,
                    delay_level: p.delay_level,
                    delay_low_cut: p.delay_low_cut,
                    delay_high_cut: p.delay_high_cut,
                    lfo_on: p.lfo_on,
                    lfo_symmetry: p.lfo_symmetry,
                    lfo_smooth: p.lfo_smooth,
                    lfo_rate: p.lfo_rate,
                    lfo_sync: p.lfo_sync,
                    env_on: p.env_on,
                    env_sensitivity: p.env_sensitivity,
                    env_attack: p.env_attack,
                    env_decay: p.env_decay,
                    dry_wet: p.dry_wet,
                    feedback: p.feedback,
                    stereo_width: p.stereo_width,
                    env_dw: p.env_dw,
                    lfo_dw: p.lfo_dw,
                }
            }
            K_ROTOR_CABINET => {
                let p = RotorParams::default();
                AudioFx::RotorCabinet {
                    enabled: true,
                    rotation: p.rotation,
                    cabinet: p.cabinet,
                    deflector: p.deflector,
                    acceleration: p.acceleration,
                    max_rate: p.max_rate,
                    motor: p.motor,
                    mic_type: p.mic_type,
                    mic_position: p.mic_position,
                    horn: p.horn,
                    drum: p.drum,
                    distance: p.distance,
                    angle: p.angle,
                    balance: p.balance,
                }
            }
            K_SCANNER_VIBRATO => {
                let p = ScannerParams::default();
                AudioFx::ScannerVibrato {
                    enabled: true,
                    kind: p.kind,
                    depth: p.depth,
                    stereo_phase: p.stereo_phase,
                    rate_left: p.rate_left,
                    rate_right: p.rate_right,
                }
            }
            K_SPREADER => {
                let p = SpreaderParams::default();
                AudioFx::Spreader {
                    enabled: true,
                    rate: p.rate,
                    intensity: p.intensity,
                    channel_delay: p.channel_delay,
                    mix: p.mix,
                }
            }
            K_TREMOLO => {
                let p = TremoloParams::default();
                AudioFx::Tremolo {
                    enabled: true,
                    sync: p.sync,
                    rate: p.rate,
                    depth: p.depth,
                    smoothing: p.smoothing,
                    distribution: p.distribution,
                    offset: p.offset,
                    symmetry: p.symmetry,
                    phase: p.phase,
                }
            }
            K_PITCH_CORRECTION => {
                let p = PitchCorrectionParams::default();
                AudioFx::PitchCorrection {
                    enabled: true,
                    root: p.root,
                    scale: p.scale,
                    neural: p.neural,
                    range_low: p.range_low,
                    response: p.response,
                    tolerance: p.tolerance,
                    global_tuning: p.global_tuning,
                    reference: p.reference,
                    detune: p.detune,
                    bypass: p.bypass,
                }
            }
            K_PITCH_SHIFTER => {
                let p = PitchShifterParams::default();
                AudioFx::PitchShifter {
                    enabled: true,
                    semitones: p.semitones,
                    cents: p.cents,
                    mix: p.mix,
                    latency_comp: p.latency_comp,
                    stereo_invert: p.stereo_invert,
                    timing: p.timing,
                    delay_ms: p.delay_ms,
                    crossfade: p.crossfade,
                }
            }
            K_VOCAL_TRANSFORMER => {
                let p = VocalTransformerParams::default();
                AudioFx::VocalTransformer {
                    enabled: true,
                    pitch: p.pitch,
                    robotize: p.robotize,
                    pitch_base: p.pitch_base,
                    tracking: p.tracking,
                    mix: p.mix,
                    formant: p.formant,
                    glide: p.glide,
                    grain_ms: p.grain_ms,
                    keep_unvoiced: p.keep_unvoiced,
                    detune: p.detune,
                }
            }
            K_BITCRUSHER => {
                let p = BitcrusherParams::default();
                AudioFx::Bitcrusher {
                    enabled: true,
                    mode: p.mode,
                    drive_db: p.drive_db,
                    resolution: p.resolution,
                    downsampling: p.downsampling,
                    mix: p.mix,
                    clip_level_db: p.clip_level_db,
                }
            }
            K_CHROMAGLOW => {
                let p = ChromaGlowParams::default();
                AudioFx::ChromaGlow {
                    enabled: true,
                    model: p.model,
                    style: p.style,
                    drive_db: p.drive_db,
                    bypass_below: p.bypass_below,
                    bypass_freq: p.bypass_freq,
                    level_in_db: p.level_in_db,
                    level_out_db: p.level_out_db,
                    mix: p.mix,
                    low_cut: p.low_cut,
                    low_cut_freq: p.low_cut_freq,
                    high_cut: p.high_cut,
                    high_cut_freq: p.high_cut_freq,
                    low_cut_slope: p.low_cut_slope,
                    low_cut_reso: p.low_cut_reso,
                    low_cut_pre: p.low_cut_pre,
                    high_cut_slope: p.high_cut_slope,
                    high_cut_reso: p.high_cut_reso,
                    high_cut_pre: p.high_cut_pre,
                }
            }
            K_CLIP_DISTORTION => {
                let p = ClipDistortionParams::default();
                AudioFx::ClipDistortion {
                    enabled: true,
                    input_gain_db: p.input_gain_db,
                    drive: p.drive,
                    tone: p.tone,
                    symmetry: p.symmetry,
                    clip_filter: p.clip_filter,
                    mix: p.mix,
                    high_shelf_freq: p.high_shelf_freq,
                    high_shelf_db: p.high_shelf_db,
                    lp_filter: p.lp_filter,
                    output_gain_db: p.output_gain_db,
                }
            }
            K_DISTORTION => {
                let p = DistortionParams::default();
                AudioFx::Distortion {
                    enabled: true,
                    drive: p.drive,
                    tone: p.tone,
                    output_db: p.output_db,
                    level_comp: p.level_comp,
                }
            }
            K_OVERDRIVE => {
                let p = DistortionParams::default();
                AudioFx::Overdrive {
                    enabled: true,
                    drive: p.drive,
                    tone: p.tone,
                    output_db: p.output_db,
                    level_comp: p.level_comp,
                }
            }
            K_DISTORTION_II => {
                let p = Distortion2Params::default();
                AudioFx::Distortion2 {
                    enabled: true,
                    pregain_db: p.pregain_db,
                    drive: p.drive,
                    tone: p.tone,
                    kind: p.kind,
                    output_db: p.output_db,
                    mix: p.mix,
                    level_comp: p.level_comp,
                }
            }
            K_PHASE_DISTORTION => {
                let p = PhaseDistortionParams::default();
                AudioFx::PhaseDistortion {
                    enabled: true,
                    monitor: p.monitor,
                    cutoff: p.cutoff,
                    resonance: p.resonance,
                    intensity: p.intensity,
                    phase_reverse: p.phase_reverse,
                    delay_ms: p.delay_ms,
                    mix: p.mix,
                }
            }
            K_EXCITER => {
                let p = ExciterParams::default();
                AudioFx::Exciter {
                    enabled: true,
                    freq: p.freq,
                    dry_signal: p.dry_signal,
                    harmonics: p.harmonics,
                    color1: p.color1,
                    color2: p.color2,
                }
            }
            K_SUBBASS => {
                let p = SubBassParams::default();
                AudioFx::SubBass {
                    enabled: true,
                    high_ratio: p.high_ratio,
                    high_center: p.high_center,
                    high_bw: p.high_bw,
                    freq_mix: p.freq_mix,
                    low_ratio: p.low_ratio,
                    low_center: p.low_center,
                    low_bw: p.low_bw,
                    dry: p.dry,
                    wet: p.wet,
                }
            }
            K_AUTO_FILTER => {
                let p = AutoFilterParams::default();
                AudioFx::AutoFilter {
                    enabled: true,
                    filter_on: p.filter_on,
                    cutoff: p.cutoff,
                    resonance: p.resonance,
                    ftype: p.ftype,
                    slope: p.slope,
                    fatness: p.fatness,
                    spread: p.spread,
                    env_amount: p.env_amount,
                    lfo_amount: p.lfo_amount,
                    env_on: p.env_on,
                    threshold: p.threshold,
                    dynamic: p.dynamic,
                    attack: p.attack,
                    decay: p.decay,
                    sustain: p.sustain,
                    release: p.release,
                    dist_on: p.dist_on,
                    pre_filter: p.pre_filter,
                    post_filter: p.post_filter,
                    dist_mode: p.dist_mode,
                    lfo_on: p.lfo_on,
                    sync: p.sync,
                    rate: p.rate,
                    sync_phase: p.sync_phase,
                    stereo_phase: p.stereo_phase,
                    retrigger: p.retrigger,
                    waveform: p.waveform,
                    pulse_width: p.pulse_width,
                    dry: p.dry,
                    main_out: p.main_out,
                }
            }
            K_FUZZ_WAH => {
                let p = FuzzWahParams::default();
                AudioFx::FuzzWah {
                    enabled: true,
                    comp_on: p.comp_on,
                    comp_ratio: p.comp_ratio,
                    fuzz_on: p.fuzz_on,
                    fuzz_gain: p.fuzz_gain,
                    fuzz_tone: p.fuzz_tone,
                    wah_on: p.wah_on,
                    wah_type: p.wah_type,
                    auto_gain: p.auto_gain,
                    relative_q: p.relative_q,
                    wah_level: p.wah_level,
                    depth: p.depth,
                    attack: p.attack,
                    release: p.release,
                    range: p.range,
                    range_min: p.range_min,
                    range_max: p.range_max,
                }
            }
            K_SPECTRAL_GATE => {
                let p = SpectralGateParams::default();
                AudioFx::SpectralGate {
                    enabled: true,
                    threshold: p.threshold,
                    speed: p.speed,
                    cf_mod: p.cf_mod,
                    bw_mod: p.bw_mod,
                    center_freq: p.center_freq,
                    bandwidth: p.bandwidth,
                    low_level: p.low_level,
                    super_energy: p.super_energy,
                    sub_energy: p.sub_energy,
                    high_level: p.high_level,
                    gain: p.gain,
                }
            }
            K_EVOC_FILTERBANK => {
                let p = EvocFilterbankParams::default();
                AudioFx::EvocFilterbank {
                    enabled: true,
                    low_freq: p.low_freq,
                    high_freq: p.high_freq,
                    bands: p.bands,
                    formant_shift: p.formant_shift,
                    lowest_mode: p.lowest_mode,
                    highest_mode: p.highest_mode,
                    resonance: p.resonance,
                    boost_a: p.boost_a,
                    boost_b: p.boost_b,
                    slope: p.slope,
                    fade_ab: p.fade_ab,
                    level_a: p.level_a,
                    level_b: p.level_b,
                    shift_lfo_int: p.shift_lfo_int,
                    shift_lfo_rate: p.shift_lfo_rate,
                    shift_lfo_wave: p.shift_lfo_wave,
                    fade_lfo_int: p.fade_lfo_int,
                    fade_lfo_rate: p.fade_lfo_rate,
                    fade_lfo_wave: p.fade_lfo_wave,
                    overdrive: p.overdrive,
                    level: p.level,
                    stereo_mode: p.stereo_mode,
                    width: p.width,
                }
            }
            K_EVOC_TRACK_OSC => {
                let p = EvocTrackOscParams::default();
                AudioFx::EvocTrackOsc {
                    enabled: true,
                    synthesis_in: p.synthesis_in,
                    bands: p.bands,
                    fm_ratio: p.fm_ratio,
                    fm_int: p.fm_int,
                    coarse_tune: p.coarse_tune,
                    fine_tune: p.fine_tune,
                    pitch_quantize: p.pitch_quantize,
                    quantize_glide: p.quantize_glide,
                    root: p.root,
                    scale: p.scale,
                    max_track: p.max_track,
                    low_freq: p.low_freq,
                    high_freq: p.high_freq,
                    lowest_mode: p.lowest_mode,
                    highest_mode: p.highest_mode,
                    formant_stretch: p.formant_stretch,
                    formant_shift: p.formant_shift,
                    resonance: p.resonance,
                    shift_int: p.shift_int,
                    pitch_int: p.pitch_int,
                    lfo_rate: p.lfo_rate,
                    lfo_wave: p.lfo_wave,
                    signal: p.signal,
                    level: p.level,
                    stereo_mode: p.stereo_mode,
                    width: p.width,
                    track_mode: p.track_mode,
                    osc_wave: p.osc_wave,
                    fixed_note: p.fixed_note,
                    ana: p.ana,
                }
            }
            K_BINAURAL_POST => {
                let p = BinauralParams::default();
                AudioFx::BinauralPost {
                    enabled: true,
                    compensation_mode: p.compensation_mode,
                    ctc_angle: p.ctc_angle,
                }
            }
            K_DIRECTION_MIXER => {
                let p = DirectionMixerParams::default();
                AudioFx::DirectionMixer {
                    enabled: true,
                    input: p.input,
                    direction: p.direction,
                    spread: p.spread,
                    split: p.split,
                    crossover: p.crossover,
                    direction_high: p.direction_high,
                    spread_high: p.spread_high,
                    direction_low: p.direction_low,
                    spread_low: p.spread_low,
                }
            }
            K_STEREO_SPREAD => {
                let p = StereoSpreadParams::default();
                AudioFx::StereoSpread {
                    enabled: true,
                    lower_intensity: p.lower_intensity,
                    upper_intensity: p.upper_intensity,
                    lower_freq: p.lower_freq,
                    upper_freq: p.upper_freq,
                    order: p.order,
                }
            }
            // ── Legacy (Fase 24) ──
            K_LEGACY_AVERB => {
                let p = AverBParams::default();
                AudioFx::LegacyAverb {
                    enabled: true,
                    predelay_ms: p.predelay_ms,
                    reflectivity: p.reflectivity,
                    room_size: p.room_size,
                    density_time: p.density_time,
                    mix: p.mix,
                }
            }
            K_LEGACY_BASS_AMP => {
                let p = LegacyBassAmpParams::default();
                AudioFx::LegacyBassAmp {
                    enabled: true,
                    model: p.model,
                    pre_gain: p.pre_gain,
                    bass: p.bass,
                    mid: p.mid,
                    treble: p.treble,
                    mid_freq: p.mid_freq,
                    output: p.output,
                }
            }
            K_LEGACY_DEESSER => {
                let p = LegacyDeEsserParams::default();
                AudioFx::LegacyDeEsser {
                    enabled: true,
                    detector_freq: p.detector_freq,
                    sensitivity: p.sensitivity,
                    monitor: p.monitor,
                    suppressor_freq: p.suppressor_freq,
                    strength: p.strength,
                    smoothing: p.smoothing,
                }
            }
            K_LEGACY_DENOISER => {
                let p = LegacyDenoiserParams::default();
                AudioFx::LegacyDenoiser {
                    enabled: true,
                    threshold: p.threshold,
                    reduce: p.reduce,
                    noise_type: p.noise_type,
                    smooth_freq: p.smooth_freq,
                    smooth_time: p.smooth_time,
                    smooth_transition: p.smooth_transition,
                }
            }
            K_LEGACY_DUCKER => {
                let p = LegacyDuckerParams::default();
                AudioFx::LegacyDucker {
                    enabled: true,
                    ducking: p.ducking,
                    amount: p.amount,
                    threshold: p.threshold,
                    attack: p.attack,
                    hold: p.hold,
                    release: p.release,
                    lookahead: p.lookahead,
                }
            }
            K_LEGACY_DJ_EQ => {
                let p = LegacyDjEqParams::default();
                AudioFx::LegacyDjEq {
                    enabled: true,
                    high_shelf: p.high_shelf,
                    freq: p.freq,
                    q: p.q,
                    gain: p.gain,
                    low_shelf: p.low_shelf,
                }
            }
            K_LEGACY_FAT_EQ => {
                let p = LegacyFatEqParams::default();
                AudioFx::LegacyFatEq {
                    enabled: true,
                    band_on: p.band_on,
                    gain: p.gain,
                    freq: p.freq,
                    q: p.q,
                    band_type: p.band_type,
                    master: p.master,
                }
            }
            K_LEGACY_SINGLE_EQ => {
                let p = LegacySingleEqParams::default();
                AudioFx::LegacySingleEq {
                    enabled: true,
                    eq_type: p.eq_type,
                    gain: p.gain,
                    freq: p.freq,
                    q: p.q,
                    order: p.order,
                    smoothing: p.smoothing,
                }
            }
            K_LEGACY_SILVER_EQ => {
                let p = LegacySilverEqParams::default();
                AudioFx::LegacySilverEq {
                    enabled: true,
                    high_shelf: p.high_shelf,
                    high_freq: p.high_freq,
                    freq: p.freq,
                    q: p.q,
                    gain: p.gain,
                    low_shelf: p.low_shelf,
                    low_freq: p.low_freq,
                }
            }
            K_LEGACY_GROOVE => {
                let p = LegacyGrooveParams::default();
                AudioFx::LegacyGroove {
                    enabled: true,
                    source: p.source,
                    grain_ms: p.grain_ms,
                    grid: p.grid,
                    swing: p.swing,
                    accent: p.accent,
                    bpm: p.bpm,
                }
            }
            K_LEGACY_GUITAR_AMP => {
                let p = LegacyGuitarAmpParams::default();
                AudioFx::LegacyGuitarAmp {
                    enabled: true,
                    amp_model: p.amp_model,
                    eq_model: p.eq_model,
                    speaker: p.speaker,
                    gain: p.gain,
                    bass: p.bass,
                    mids: p.mids,
                    treble: p.treble,
                    presence: p.presence,
                    master: p.master,
                    output: p.output,
                    tremolo_on: p.tremolo_on,
                    trem_vib: p.trem_vib,
                    tremolo_rate: p.tremolo_rate,
                    tremolo_depth: p.tremolo_depth,
                    sync: p.sync,
                    bpm: p.bpm,
                    reverb_on: p.reverb_on,
                    reverb_type: p.reverb_type,
                    reverb_level: p.reverb_level,
                    mic_position: p.mic_position,
                    mic_type: p.mic_type,
                }
            }
            K_LEGACY_SPEECH => {
                let p = LegacySpeechParams::default();
                AudioFx::LegacySpeech {
                    enabled: true,
                    denoise: p.denoise,
                    mic_correction: p.mic_correction,
                    mic_model: p.mic_model,
                    voice_enhance: p.voice_enhance,
                    enhance_mode: p.enhance_mode,
                }
            }
            K_AMP_DESIGNER => {
                let p = AmpDesignerParams::default();
                AudioFx::AmpDesigner {
                    enabled: true,
                    model: p.model,
                    amp: p.amp,
                    cabinet: p.cabinet,
                    eq_type: p.eq_type,
                    gain: p.gain,
                    presence: p.presence,
                    master: p.master,
                    bass: p.bass,
                    mids: p.mids,
                    treble: p.treble,
                    output: p.output,
                    reverb_on: p.reverb_on,
                    reverb_type: p.reverb_type,
                    reverb_level: p.reverb_level,
                    trem_on: p.trem_on,
                    trem_vib: p.trem_vib,
                    depth: p.depth,
                    speed: p.speed,
                    sync: p.sync,
                    mic_type: p.mic_type,
                    mic_x: p.mic_x,
                    mic_y: p.mic_y,
                }
            }
            K_BASS_AMP_DESIGNER => {
                let p = BassAmpDesignerParams::default();
                AudioFx::BassAmpDesigner {
                    enabled: true,
                    amp: p.amp,
                    cabinet: p.cabinet,
                    channel: p.channel,
                    bright: p.bright,
                    gain: p.gain,
                    master: p.master,
                    output: p.output,
                    eq_on: p.eq_on,
                    bass: p.bass,
                    mids: p.mids,
                    treble: p.treble,
                    low_sw: p.low_sw,
                    mid123: p.mid123,
                    high_sw: p.high_sw,
                    di_boost: p.di_boost,
                    di_hf_cut: p.di_hf_cut,
                    di_tone: p.di_tone,
                    di_tone_on: p.di_tone_on,
                    blend: p.blend,
                    comp_on: p.comp_on,
                    comp_hard: p.comp_hard,
                    comp_amount: p.comp_amount,
                    comp_gain: p.comp_gain,
                    add_eq_on: p.add_eq_on,
                    add_eq_type: p.add_eq_type,
                    add_eq_post: p.add_eq_post,
                    graphic: p.graphic,
                    hi_gain: p.hi_gain,
                    hi_freq: p.hi_freq,
                    hi_q: p.hi_q,
                    lo_gain: p.lo_gain,
                    lo_freq: p.lo_freq,
                    lo_q: p.lo_q,
                    mic_type: p.mic_type,
                    mic_x: p.mic_x,
                    mic_y: p.mic_y,
                }
            }
            K_PEDALBOARD => AudioFx::Pedalboard {
                enabled: true,
                slots: vec![0; PEDALBOARD_SLOTS],
                params: vec![Vec::new(); PEDALBOARD_SLOTS],
                bus: vec![0; PEDALBOARD_SLOTS],
                macros: vec![[0.0, 0.0]; 8],
            },
            K_PHAT_FX => AudioFx::PhatFx { enabled: true, params: PhatFxParams::default() },
            K_REMIX_FX => AudioFx::RemixFx { enabled: true, params: RemixFxParams::default() },
            K_STEP_FX => AudioFx::StepFx { enabled: true, params: StepFxParams::default() },
            K_BEAT_BREAKER => AudioFx::BeatBreaker { enabled: true, params: BeatBreakerParams::default() },
            K_MASTERING => AudioFx::MasteringAssistant { enabled: true, params: MasteringParams::default() },
            _ if pedal_of_kind(kind).is_some() => {
                let id = pedal_of_kind(kind).unwrap();
                AudioFx::Stomp { enabled: true, pedal: id as u8, p: stomp_defaults(id) }
            }
            _ => AudioFx::DownMixer {
                enabled: true,
                gain_db: 0.0,
                format: 0,
                level_l: 0.0,
                level_r: 0.0,
                level_mono: 0.0,
            },
        }
    }

    /// Tutti gli effetti predefiniti, raggruppati per categoria.
    pub fn all_defaults() -> Vec<AudioFx> {
        (0..KINDS).map(AudioFx::default_of).collect()
    }

    /// Parametri automatizzabili del tipo.
    pub fn params(kind: u8) -> &'static [BuiltinParam] {
        match kind {
            K_CHANNEL_EQ | K_LINEAR_PHASE_EQ => &EQ_PARAMS,
            K_MATCH_EQ => &MATCH_PARAMS,
            K_SINGLE_BAND_EQ => &SINGLE_PARAMS,
            K_VINTAGE_EQ | K_VINTAGE_GRAPHIC_EQ | K_VINTAGE_TUBE_EQ => vintage_table(kind),
            K_COMPRESSOR => &COMP_PARAMS,
            K_LIMITER => &LIM_PARAMS,
            K_ADAPTIVE_LIMITER => &ADAPT_PARAMS,
            K_MULTIPRESSOR => &MULTI_PARAMS,
            K_NOISE_GATE => &GATE_PARAMS,
            K_EXPANDER => &EXP_PARAMS,
            K_ENVELOPER => &ENV_PARAMS,
            K_DEESSER => &DEESS_PARAMS,
            K_GAIN => &GAIN_PARAMS,
            K_IO => &IO_PARAMS,
            K_TEST_OSC => &OSC_PARAMS,
            K_TUNER => &TUNER_PARAMS,
            K_DOWN_MIXER => &DOWN_PARAMS,
            K_LEVEL_METER => &LEVEL_PARAMS,
            K_LOUDNESS_METER => &LOUD_PARAMS,
            K_MULTI_METER => &MULTIM_PARAMS,
            K_CORRELATION => &CORR_PARAMS,
            K_BPM_COUNTER => &BPM_PARAMS,
            K_TAPE_DELAY => &TAPE_PARAMS,
            K_ECHO => &ECHO_PARAMS,
            K_SAMPLE_DELAY => &SAMPLE_DELAY_PARAMS,
            K_STEREO_DELAY => &STEREO_DELAY_PARAMS,
            K_DELAY_DESIGNER => &DD_PARAMS,
            K_CHROMAVERB => &CHROMA_PARAMS,
            K_ENVERB => &ENVERB_PARAMS,
            K_QUANTEC => &QUANTEC_PARAMS,
            K_SILVERVERB => &SILVER_PARAMS,
            K_SPACE_DESIGNER => &SPACE_PARAMS,
            K_CHORUS => &CHORUS_PARAMS,
            K_ENSEMBLE => &ENSEMBLE_PARAMS,
            K_FLANGER => &FLANGER_PARAMS,
            K_MICROPHASER => &MICROPHASER_PARAMS,
            K_MODULATION_DELAY => &MOD_DELAY_PARAMS,
            K_PHASER => &PHASER_PARAMS,
            K_RINGSHIFTER => &RINGSHIFTER_PARAMS,
            K_ROTOR_CABINET => &ROTOR_PARAMS,
            K_SCANNER_VIBRATO => &SCANNER_PARAMS,
            K_SPREADER => &SPREADER_PARAMS,
            K_TREMOLO => &TREMOLO_PARAMS,
            K_PITCH_CORRECTION => &PITCH_CORR_PARAMS,
            K_PITCH_SHIFTER => &PITCH_SHIFT_PARAMS,
            K_VOCAL_TRANSFORMER => &VOCAL_TRANS_PARAMS,
            K_BITCRUSHER => &BITCRUSHER_PARAMS,
            K_CHROMAGLOW => &CHROMAGLOW_PARAMS,
            K_CLIP_DISTORTION => &CLIP_DISTORTION_PARAMS,
            K_DISTORTION | K_OVERDRIVE => &DIST_PARAMS,
            K_DISTORTION_II => &DISTORTION2_PARAMS,
            K_PHASE_DISTORTION => &PHASE_DISTORTION_PARAMS,
            K_EXCITER => &EXCITER_PARAMS,
            K_SUBBASS => &SUBBASS_PARAMS,
            K_AUTO_FILTER => &AUTO_FILTER_PARAMS,
            K_FUZZ_WAH => &FUZZ_WAH_PARAMS,
            K_SPECTRAL_GATE => &SPECTRAL_GATE_PARAMS,
            K_EVOC_FILTERBANK => &EVOC_FB_PARAMS,
            K_EVOC_TRACK_OSC => &EVOC_TO_PARAMS,
            K_BINAURAL_POST => &BINAURAL_POST_PARAMS,
            K_DIRECTION_MIXER => &DIRECTION_MIXER_PARAMS,
            K_STEREO_SPREAD => &STEREO_SPREAD_PARAMS,
            K_LEGACY_AVERB => &LEGACY_AVERB_PARAMS,
            K_LEGACY_BASS_AMP => &LEGACY_BASS_AMP_PARAMS,
            K_LEGACY_DEESSER => &LEGACY_DEESSER_PARAMS,
            K_LEGACY_DENOISER => &LEGACY_DENOISER_PARAMS,
            K_LEGACY_DUCKER => &LEGACY_DUCKER_PARAMS,
            K_LEGACY_DJ_EQ => &LEGACY_DJ_EQ_PARAMS,
            K_LEGACY_FAT_EQ => &LEGACY_FAT_EQ_PARAMS,
            K_LEGACY_SINGLE_EQ => &LEGACY_SINGLE_EQ_PARAMS,
            K_LEGACY_SILVER_EQ => &LEGACY_SILVER_EQ_PARAMS,
            K_LEGACY_GROOVE => &LEGACY_GROOVE_PARAMS,
            K_LEGACY_GUITAR_AMP => &LEGACY_GUITAR_AMP_PARAMS,
            K_LEGACY_SPEECH => &LEGACY_SPEECH_PARAMS,
            K_AMP_DESIGNER => &AMP_DESIGNER_PARAMS,
            K_BASS_AMP_DESIGNER => &BASS_AMP_DESIGNER_PARAMS,
            K_PEDALBOARD => &PEDALBOARD_PARAMS,
            K_PHAT_FX => &PHAT_FX_PARAMS,
            K_REMIX_FX => &REMIX_FX_PARAMS,
            K_STEP_FX => &STEP_FX_PARAMS,
            K_BEAT_BREAKER => &BEAT_BREAKER_PARAMS,
            K_MASTERING => &MASTERING_PARAMS,
            _ if pedal_of_kind(kind).is_some() => stomp_params(pedal_of_kind(kind).unwrap()),
            _ => &[],
        }
    }

    fn eq_ref(&self) -> Option<&ChannelEq> {
        match self {
            AudioFx::ChannelEq { eq, .. } | AudioFx::LinearPhaseEq { eq, .. } => Some(eq),
            _ => None,
        }
    }

    fn eq_mut(&mut self) -> Option<&mut ChannelEq> {
        match self {
            AudioFx::ChannelEq { eq, .. } | AudioFx::LinearPhaseEq { eq, .. } => Some(eq),
            _ => None,
        }
    }

    /// Legge il parametro `i` della tabella del tipo.
    pub fn get_param(&self, i: u8) -> Option<f32> {
        let i = i as usize;
        Some(match self.kind() {
            K_CHANNEL_EQ | K_LINEAR_PHASE_EQ => {
                if i >= 33 {
                    let e = self.eq_ref()?;
                    let f = |b: bool| if b { 1.0 } else { 0.0 };
                    match i {
                        33 => f(e.analyzer),
                        34 => e.an_res as f32,
                        35 => e.an_top_db,
                        36 => f(e.an_post),
                        37 => f(e.an_rms),
                        38 => e.an_decay,
                        39 => f(e.q_couple),
                        40 => e.q_mode as f32,
                        41 => f(e.hq),
                        42 => f(e.vis_master),
                        43 => e.scale_mode as f32,
                        44 => e.scale_shift,
                        45 => e.an_range as f32,
                        _ => return None,
                    }
                } else if i >= 25 {
                    let b = self.eq_ref()?.bands.get(i - 25)?;
                    if b.on { 1.0 } else { 0.0 }
                } else if i >= 24 {
                    self.eq_ref()?.master_db
                } else {
                    let b = self.eq_ref()?.bands.get(i / 3)?;
                    match i % 3 {
                        0 => b.freq,
                        1 => b.gain,
                        _ => b.q,
                    }
                }
            }
            K_MATCH_EQ => {
                let AudioFx::MatchEq {
                    freqs, gains, match_on, apply, phase, ease_in_on, ease_in_lo, ease_in_hi,
                    ease_out_on, ease_out_lo, ease_out_hi, limit_boost_on, limit_boost_db,
                    limit_cut_on, limit_cut_db, ..
                } = self else { return None };
                if i < 8 { return Some(freqs[i]); }
                if i < 16 { return Some(gains[i - 8]); }
                [
                    *match_on as u8 as f32,
                    *apply,
                    *phase as f32,
                    *ease_in_on as u8 as f32,
                    *ease_in_lo,
                    *ease_in_hi,
                    *ease_out_on as u8 as f32,
                    *ease_out_lo,
                    *ease_out_hi,
                    *limit_boost_on as u8 as f32,
                    *limit_boost_db,
                    *limit_cut_on as u8 as f32,
                    *limit_cut_db,
                ][i - 16]
            }
            K_SINGLE_BAND_EQ => {
                let AudioFx::SingleBandEq { freq, gain_db, q, .. } = self else { return None };
                [ *freq, *gain_db, *q ][i.min(2)]
            }
            K_VINTAGE_EQ | K_VINTAGE_GRAPHIC_EQ | K_VINTAGE_TUBE_EQ => {
                let i = *vintage_map(self.kind()).get(i)?;
                let AudioFx::VintageEq {
                    model, drive_db, out_model, linear_phase, volume_db,
                    c_eq_on, c_lowcut_on, c_lowcut_hz, c_low_on, c_low_gain, c_low_hz,
                    c_mid_on, c_mid_gain, c_mid_hz, c_high_on, c_high_gain,
                    g_eq_on, g_tune, g_bands,
                    t_up_on, t_low_boost, t_low_atten, t_low_hz, t_high_boost, t_high_bw, t_high_hz,
                    t_high_atten, t_atten_sel_hz, t_low_on, t_llow_hz, t_low_peak, t_dip_hz, t_dip,
                    t_lhigh_hz, t_high_peak, ..
                } = self else { return None };
                let mut v = vec![
                    *model as f32, *drive_db, *out_model as f32, *linear_phase as u8 as f32, *volume_db,
                    *c_eq_on, *c_lowcut_on as u8 as f32, *c_lowcut_hz, *c_low_on, *c_low_gain, *c_low_hz,
                    *c_mid_on, *c_mid_gain, *c_mid_hz, *c_high_on, *c_high_gain,
                    *g_eq_on, *g_tune,
                ];
                v.extend_from_slice(g_bands);
                v.extend_from_slice(&[
                    *t_up_on, *t_low_boost, *t_low_atten, *t_low_hz, *t_high_boost, *t_high_bw, *t_high_hz,
                    *t_high_atten, *t_atten_sel_hz, *t_low_on, *t_llow_hz, *t_low_peak, *t_dip_hz, *t_dip,
                    *t_lhigh_hz, *t_high_peak,
                ]);
                *v.get(i).unwrap_or(&0.0)
            }
            K_COMPRESSOR => {
                let AudioFx::Compressor { mode, threshold_db, ratio, attack_ms, release_ms, knee, mix, sidechain_hp, auto_gain, makeup_db, input_gain_db, auto_release, sc_type, sc_q, sc_gain_db, sc_state, limiter_on, limiter_threshold_db, distortion, output_gain_db, peak_rms, sc_detect, display_sel, view_sel, .. } = self else { return None };
                [
                    *mode as f32, *threshold_db, *ratio, *attack_ms, *release_ms, *knee, *mix, *sidechain_hp,
                    *auto_gain, *makeup_db, *input_gain_db, *auto_release as u8 as f32, *sc_type as f32, *sc_q,
                    *sc_gain_db, *sc_state as f32, *limiter_on as u8 as f32, *limiter_threshold_db, *distortion as f32,
                    *output_gain_db, *peak_rms as f32, *sc_detect as f32, *display_sel as f32, *view_sel as f32,
                ][i.min(23)]
            }
            K_LIMITER => {
                let AudioFx::Limiter { ceiling_db, gain_db, lookahead_ms, release_ms, soft, output_db, mode, true_peak , .. } = self else { return None };
                [
                    *ceiling_db, *gain_db, *lookahead_ms, *release_ms, *soft, *output_db, *mode as f32,
                    *true_peak as u8 as f32,
                ][i.min(7)]
            }
            K_ADAPTIVE_LIMITER => {
                let AudioFx::AdaptiveLimiter { ceiling_db, drive_db, lookahead_ms, remove_dc, true_peak , .. } = self else { return None };
                [
                    *drive_db, *ceiling_db, *lookahead_ms, *remove_dc as u8 as f32, *true_peak as u8 as f32,
                ][i.min(4)]
            }
            K_MULTIPRESSOR => {
                let AudioFx::Multipressor { crossover, bands, trim_db, auto_gain, lookahead_ms , .. } = self else { return None };
                if i < 3 {
                    crossover[i]
                } else if i < 55 {
                    let b = &bands[(i - 3) / 13];
                    match (i - 3) % 13 {
                        0 => b.enabled as u8 as f32,
                        1 => b.bypass as u8 as f32,
                        2 => b.solo as u8 as f32,
                        3 => b.thr_db,
                        4 => b.ratio,
                        5 => b.out_db,
                        6 => b.exp_on as u8 as f32,
                        7 => b.exp_thr_db,
                        8 => b.exp_ratio,
                        9 => b.exp_reduction_db,
                        10 => b.attack_ms,
                        11 => b.release_ms,
                        _ => b.detector_ms,
                    }
                } else {
                    match i {
                        55 => *auto_gain as u8 as f32,
                        56 => *lookahead_ms,
                        _ => *trim_db,
                    }
                }
            }
            K_NOISE_GATE => {
                let AudioFx::NoiseGate { threshold_db, reduction_db, attack_ms, hold_ms, release_ms, hysteresis_db, lookahead_ms, mode, characteristics, monitor, filter_on, sc_high_hz, sc_low_hz , .. } = self else { return None };
                [
                    *threshold_db, *reduction_db, *attack_ms, *hold_ms, *release_ms, *hysteresis_db, *lookahead_ms,
                    *mode as f32, *characteristics as f32, *monitor as u8 as f32, *filter_on as u8 as f32,
                    *sc_high_hz, *sc_low_hz,
                ][i.min(12)]
            }
            K_EXPANDER => {
                let AudioFx::Expander { threshold_db, ratio, gain_db, auto_gain, knee_db, attack_ms, release_ms, clip, detector , .. } = self else { return None };
                [
                    *threshold_db, *ratio, *gain_db, *auto_gain as u8 as f32, *knee_db, *attack_ms, *release_ms,
                    *clip as f32, *detector as f32,
                ][i.min(8)]
            }
            K_ENVELOPER => {
                let AudioFx::Enveloper { threshold_db, attack_gain_pct, attack_ms, release_ms, release_gain_pct, out_db, lookahead_ms , .. } = self else { return None };
                [ *threshold_db, *attack_gain_pct, *attack_ms, *release_ms, *release_gain_pct, *out_db, *lookahead_ms ][i.min(6)]
            }
            K_DEESSER => {
                let AudioFx::DeEsser { freq, sens_db, max_reduction_db, mode, range, filter, listen , .. } = self else { return None };
                [
                    *freq, *sens_db, *max_reduction_db, *mode as f32, *range as f32, *filter as f32,
                    *listen as u8 as f32,
                ][i.min(6)]
            }
            K_GAIN => {
                let AudioFx::Gain { gain_db, phase_l, phase_r, balance, swap_lr, mono , .. } = self else { return None };
                [
                    *gain_db, *phase_l as u8 as f32, *phase_r as u8 as f32, *balance,
                    *swap_lr as u8 as f32, *mono as u8 as f32,
                ][i.min(5)]
            }
            K_IO => {
                let AudioFx::Io { gain_db, input_gain_db, dry_wet, latency_ms, mid_side , .. } = self else { return None };
                [ *gain_db, *input_gain_db, *dry_wet, *latency_ms, *mid_side as u8 as f32 ][i.min(4)]
            }
            K_TEST_OSC => {
                let AudioFx::TestOscillator { mode, kind, freq, level_db, dim, decorrelated, anti_aliased, sweep_time_s, sweep_log, start_hz, end_hz, trigger_mode, trigger , .. } = self else { return None };
                [
                    *mode as f32, *kind as f32, *freq, *level_db, *dim as u8 as f32,
                    *decorrelated as u8 as f32, *anti_aliased as u8 as f32, *sweep_time_s,
                    *sweep_log as u8 as f32, *start_hz, *end_hz, *trigger_mode as f32,
                    *trigger as u8 as f32,
                ][i.min(12)]
            }
            K_TUNER => {
                let AudioFx::Tuner { reference_hz, mute , .. } = self else { return None };
                [ *reference_hz, *mute as u8 as f32 ][i.min(1)]
            }
            K_DOWN_MIXER => {
                let AudioFx::DownMixer { gain_db, format, level_l, level_r, level_mono , .. } = self else { return None };
                [ *gain_db, *format as f32, *level_l, *level_r, *level_mono ][i.min(4)]
            }
            K_LEVEL_METER => {
                let AudioFx::LevelMeter { mode, target_db, .. } = self else { return None };
                [ *mode as f32, *target_db ][i.min(1)]
            }
            K_LOUDNESS_METER => {
                let AudioFx::LoudnessMeter { target_lufs, running, vertical, .. } = self else { return None };
                [ *target_lufs, *running as u8 as f32, *vertical as u8 as f32 ][i.min(2)]
            }
            K_MULTI_METER => {
                let AudioFx::MultiMeter { view, top_db, range_db, detect, mode, .. } = self else { return None };
                [ *view as f32, *top_db, *range_db, *detect as f32, *mode as f32 ][i.min(4)]
            }
            K_CORRELATION => {
                let AudioFx::CorrelationMeter { reaction, vertical, .. } = self else { return None };
                [ *reaction as f32, *vertical as u8 as f32 ][i.min(1)]
            }
            K_BPM_COUNTER => {
                let AudioFx::BpmCounter { mult, .. } = self else { return None };
                [ *mult as f32 ][0]
            }
            K_TAPE_DELAY => {
                let AudioFx::TapeDelay {
                    sync, note, delay_ms, deviation, smoothing, clip_db, spread, tape_head,
                    low_cut, high_cut, lfo_rate, lfo_intensity, flutter_rate, flutter_intensity,
                    feedback, freeze, dry, wet, sync_time, note_l, ..
                } = self else { return None };
                if i == 18 {
                    return Some(*sync_time);
                }
                if i == 19 {
                    return Some(*note_l as f32);
                }
                [
                    *sync as u8 as f32, *note as f32, *delay_ms, *deviation, *smoothing, *clip_db,
                    *spread, *tape_head as f32, *low_cut, *high_cut, *lfo_rate, *lfo_intensity,
                    *flutter_rate, *flutter_intensity, *feedback, *freeze as u8 as f32, *dry, *wet,
                ][i.min(17)]
            }
            K_ECHO => {
                let AudioFx::Echo { note, feedback, color, dry, wet, .. } = self else { return None };
                [ *note as f32, *feedback, *color, *dry, *wet ][i.min(4)]
            }
            K_SAMPLE_DELAY => {
                let AudioFx::SampleDelay { unit, link, delay_l, delay_r, .. } = self else { return None };
                [ *unit as f32, *link as u8 as f32, *delay_l, *delay_r ][i.min(3)]
            }
            K_STEREO_DELAY => {
                let AudioFx::StereoDelay {
                    input, tempo_sync, routing, stereo_link, note_l, note_r, delay_l_ms, delay_r_ms,
                    deviation_l, deviation_r, low_cut_l, low_cut_r, high_cut_l, high_cut_r,
                    feedback_l, feedback_r, feedback_phase_l, feedback_phase_r,
                    crossfeed_lr, crossfeed_rl, crossfeed_phase, out_l, out_r, ..
                } = self else { return None };
                [
                    *input as f32, *tempo_sync as u8 as f32, *routing as f32,
                    *stereo_link as u8 as f32, *note_l as f32, *note_r as f32, *delay_l_ms,
                    *delay_r_ms, *deviation_l, *deviation_r, *low_cut_l, *low_cut_r, *high_cut_l,
                    *high_cut_r, *feedback_l, *feedback_r, *feedback_phase_l as u8 as f32,
                    *feedback_phase_r as u8 as f32, *crossfeed_lr, *crossfeed_rl,
                    *crossfeed_phase as u8 as f32, *out_l, *out_r,
                ][i.min(22)]
            }
            K_DELAY_DESIGNER => {
                let AudioFx::DelayDesigner {
                    sync, grid, swing, feedback_on, feedback_tap, feedback_level, dry, wet, ..
                } = self else { return None };
                [
                    *sync as u8 as f32, *grid as f32, *swing, *feedback_on as u8 as f32,
                    *feedback_tap as f32, *feedback_level, *dry, *wet,
                ][i.min(7)]
            }
            K_CHROMAVERB => {
                let AudioFx::ChromaVerb {
                    room, attack, size, density, predelay, predelay_sync, decay, decay_sync,
                    freeze, distance, dry, wet, width, quality, mod_speed, mod_depth, mod_source,
                    smoothing, early_late, mono_maker, mono_freq, damp_low_freq, damp_low_ratio,
                    damp_low_q, damp_high_freq, damp_high_ratio, damp_high_q, eq_on, eq1_freq,
                    eq2_freq, eq2_gain, eq3_freq, eq3_gain, eq3_q, eq4_freq, eq4_gain, eq4_q,
                    eq5_freq, eq5_gain, eq6_freq, ext, ..
                } = self else { return None };
                if i >= 40 {
                    return ext.get(i - 40);
                }
                [
                    *room as f32, *attack, *size, *density, *predelay, *predelay_sync as u8 as f32,
                    *decay, *decay_sync as u8 as f32, *freeze as u8 as f32, *distance, *dry, *wet,
                    *width, *quality as f32, *mod_speed, *mod_depth, *mod_source as f32,
                    *smoothing, *early_late, *mono_maker as u8 as f32, *mono_freq, *damp_low_freq,
                    *damp_low_ratio, *damp_low_q, *damp_high_freq, *damp_high_ratio, *damp_high_q,
                    *eq_on as u8 as f32, *eq1_freq, *eq2_freq, *eq2_gain, *eq3_freq, *eq3_gain,
                    *eq3_q, *eq4_freq, *eq4_gain, *eq4_q, *eq5_freq, *eq5_gain, *eq6_freq,
                ][i.min(39)]
            }
            K_ENVERB => {
                let AudioFx::EnVerb {
                    attack, decay, sustain, release, hold, predelay, dry_delay, density, spread,
                    high_cut, crossover, low_level, dry, wet, ..
                } = self else { return None };
                [
                    *attack, *decay, *sustain, *release, *hold, *predelay, *dry_delay, *density,
                    *spread, *high_cut, *crossover, *low_level, *dry, *wet,
                ][i.min(13)]
            }
            K_QUANTEC => {
                let AudioFx::Quantec {
                    model, room_size, reverb_time, low_mult, high_mult, freeze, enhance,
                    first_delay, reverb_delay, dry_level, first_level, reverb_level, first_spread,
                    high_cut, bass_gain, bass_xover, ad_da, ad_da_drive, density,
                    reverb_correlation, ext, ..
                } = self else { return None };
                if i >= 20 {
                    return ext.get(i - 20);
                }
                [
                    *model as f32, *room_size, *reverb_time, *low_mult, *high_mult,
                    *freeze as u8 as f32, *enhance as u8 as f32, *first_delay, *reverb_delay,
                    *dry_level, *first_level, *reverb_level, *first_spread, *high_cut, *bass_gain,
                    *bass_xover, *ad_da as u8 as f32, *ad_da_drive, *density,
                    *reverb_correlation,
                ][i.min(19)]
            }
            K_SILVERVERB => {
                let AudioFx::SilverVerb {
                    predelay, reflectivity, size, density_time, low_cut, high_cut, mod_on, rate,
                    phase, intensity, dry, wet, ..
                } = self else { return None };
                [
                    *predelay, *reflectivity, *size, *density_time, *low_cut, *high_cut,
                    *mod_on as u8 as f32, *rate, *phase, *intensity, *dry, *wet,
                ][i.min(11)]
            }
            K_SPACE_DESIGNER => {
                let AudioFx::SpaceDesigner {
                    mode, quality, ir_offset, reverse, input, predelay_sync, predelay, length,
                    size, refl_shape, xover, lo_spread, hi_spread, volume_comp, latency_comp,
                    dry, wet, ir_type, ..
                } = self else { return None };
                [
                    *mode as f32, *quality as f32, *ir_offset, *reverse as u8 as f32, *input,
                    *predelay_sync as u8 as f32, *predelay, *length, *size, *refl_shape, *xover,
                    *lo_spread, *hi_spread, *volume_comp, *latency_comp as u8 as f32, *dry, *wet,
                    *ir_type as f32,
                ][i.min(17)]
            }
            K_CHORUS => {
                let AudioFx::Chorus { rate, intensity, d_mode, mix, .. } = self else { return None };
                [*rate, *intensity, *d_mode as u8 as f32, *mix][i.min(3)]
            }
            K_ENSEMBLE => {
                let AudioFx::Ensemble {
                    lfo1_on, lfo1_rate, lfo1_int, lfo2_on, lfo2_rate, lfo2_int, rand_on,
                    rand_rate, rand_int, voices, spread, phase, volume_comp, mix, ..
                } = self else { return None };
                [
                    *lfo1_on as u8 as f32, *lfo1_rate, *lfo1_int, *lfo2_on as u8 as f32,
                    *lfo2_rate, *lfo2_int, *rand_on as u8 as f32, *rand_rate, *rand_int,
                    *voices as f32, *spread, *phase, *volume_comp, *mix,
                ][i.min(13)]
            }
            K_FLANGER => {
                let AudioFx::Flanger { sync, rate, intensity, feedback, mix, .. } = self else { return None };
                [*sync as u8 as f32, *rate, *intensity, *feedback, *mix][i.min(4)]
            }
            K_MICROPHASER => {
                let AudioFx::Microphaser { sync, rate, intensity, feedback, .. } = self else { return None };
                [*sync as u8 as f32, *rate, *intensity, *feedback][i.min(3)]
            }
            K_MODULATION_DELAY => {
                let AudioFx::ModulationDelay {
                    intensity, time_ms, feedback, de_warble, constant_mod, d_mode, rate1, rate2,
                    link, lfo_mix, phase, distribution, filter, low_cut, high_cut, volume_mod,
                    out_mix, ..
                } = self else { return None };
                [
                    *intensity, *time_ms, *feedback, *de_warble as u8 as f32,
                    *constant_mod as u8 as f32, *d_mode as u8 as f32, *rate1, *rate2,
                    *link as u8 as f32, *lfo_mix, *phase, *distribution as f32,
                    *filter as u8 as f32, *low_cut, *high_cut, *volume_mod, *out_mix,
                ][i.min(16)]
            }
            K_PHASER => {
                let AudioFx::Phaser {
                    stages, sweep_mode, ceiling, floor, rate1, sync1, rate2, sync2, phase,
                    lfo_mix, distribution, level, warmth, low_cut, high_cut, filter, out_mix, ..
                } = self else { return None };
                [
                    *stages as f32, *sweep_mode as f32, *ceiling, *floor, *rate1,
                    *sync1 as u8 as f32, *rate2, *sync2 as u8 as f32, *phase, *lfo_mix,
                    *distribution as f32, *level, *warmth as u8 as f32, *low_cut, *high_cut,
                    *filter as u8 as f32, *out_mix,
                ][i.min(16)]
            }
            K_RINGSHIFTER => {
                let AudioFx::Ringshifter {
                    mode, frequency, lin_exp, env_freq, lfo_freq, delay_sync, delay_time,
                    delay_level, delay_low_cut, delay_high_cut, lfo_on, lfo_symmetry,
                    lfo_smooth, lfo_rate, lfo_sync, env_on, env_sensitivity, env_attack,
                    env_decay, dry_wet, feedback, stereo_width, env_dw, lfo_dw, ..
                } = self else { return None };
                [
                    *mode as f32, *frequency, *lin_exp as u8 as f32, *env_freq, *lfo_freq,
                    *delay_sync as u8 as f32, *delay_time, *delay_level, *delay_low_cut,
                    *delay_high_cut, *lfo_on as u8 as f32, *lfo_symmetry, *lfo_smooth,
                    *lfo_rate, *lfo_sync as u8 as f32, *env_on as u8 as f32,
                    *env_sensitivity, *env_attack, *env_decay, *dry_wet, *feedback,
                    *stereo_width, *env_dw, *lfo_dw,
                ][i.min(23)]
            }
            K_ROTOR_CABINET => {
                let AudioFx::RotorCabinet {
                    rotation, cabinet, deflector, acceleration, max_rate, motor, mic_type,
                    mic_position, horn, drum, distance, angle, balance, ..
                } = self else { return None };
                [
                    *rotation as f32, *cabinet as f32, *deflector as u8 as f32, *acceleration,
                    *max_rate, *motor as f32, *mic_type as f32, *mic_position as f32, *horn,
                    *drum, *distance, *angle, *balance,
                ][i.min(12)]
            }
            K_SCANNER_VIBRATO => {
                let AudioFx::ScannerVibrato {
                    kind, depth, stereo_phase, rate_left, rate_right, ..
                } = self else { return None };
                [*kind as f32, *depth, *stereo_phase, *rate_left, *rate_right][i.min(4)]
            }
            K_SPREADER => {
                let AudioFx::Spreader { rate, intensity, channel_delay, mix, .. } = self else { return None };
                [*rate, *intensity, *channel_delay, *mix][i.min(3)]
            }
            K_TREMOLO => {
                let AudioFx::Tremolo {
                    sync, rate, depth, smoothing, distribution, offset, symmetry, phase, ..
                } = self else { return None };
                [
                    *sync as u8 as f32, *rate, *depth, *smoothing, *distribution as f32,
                    *offset, *symmetry, *phase,
                ][i.min(7)]
            }
            K_PITCH_CORRECTION => {
                let AudioFx::PitchCorrection {
                    root, scale, neural, range_low, response, tolerance, global_tuning,
                    reference, detune, bypass, ..
                } = self else { return None };
                [
                    *root as f32, *scale as f32, *neural as u8 as f32, *range_low as u8 as f32,
                    *response, *tolerance, *global_tuning as u8 as f32, *reference, *detune,
                    *bypass as u8 as f32,
                ][i.min(9)]
            }
            K_PITCH_SHIFTER => {
                let AudioFx::PitchShifter {
                    semitones, cents, mix, latency_comp, stereo_invert, timing, delay_ms,
                    crossfade, ..
                } = self else { return None };
                [
                    *semitones, *cents, *mix, *latency_comp as u8 as f32,
                    *stereo_invert as u8 as f32, *timing as f32, *delay_ms, *crossfade,
                ][i.min(7)]
            }
            K_VOCAL_TRANSFORMER => {
                let AudioFx::VocalTransformer {
                    pitch, robotize, pitch_base, tracking, mix, formant, glide, grain_ms,
                    keep_unvoiced, detune, ..
                } = self else { return None };
                [
                    *pitch, *robotize as u8 as f32, *pitch_base, *tracking, *mix, *formant,
                    *glide, *grain_ms, *keep_unvoiced as u8 as f32, *detune,
                ][i.min(9)]
            }
            K_BITCRUSHER => {
                let AudioFx::Bitcrusher {
                    mode, drive_db, resolution, downsampling, mix, clip_level_db, ..
                } = self else { return None };
                [*mode as f32, *drive_db, *resolution, *downsampling, *mix, *clip_level_db][i.min(5)]
            }
            K_CHROMAGLOW => {
                let AudioFx::ChromaGlow {
                    model, style, drive_db, bypass_below, bypass_freq, level_in_db, level_out_db,
                    mix, low_cut, low_cut_freq, high_cut, high_cut_freq, low_cut_slope,
                    low_cut_reso, low_cut_pre, high_cut_slope, high_cut_reso, high_cut_pre, ..
                } = self else { return None };
                [
                    *model as f32, *style as f32, *drive_db, *bypass_below as u8 as f32,
                    *bypass_freq, *level_in_db, *level_out_db, *mix, *low_cut as u8 as f32,
                    *low_cut_freq, *high_cut as u8 as f32, *high_cut_freq,
                    *low_cut_slope as f32, *low_cut_reso, *low_cut_pre as u8 as f32,
                    *high_cut_slope as f32, *high_cut_reso, *high_cut_pre as u8 as f32,
                ][i.min(17)]
            }
            K_CLIP_DISTORTION => {
                let AudioFx::ClipDistortion {
                    input_gain_db, drive, tone, symmetry, clip_filter, mix, high_shelf_freq,
                    high_shelf_db, lp_filter, output_gain_db, ..
                } = self else { return None };
                [
                    *input_gain_db, *drive, *tone, *symmetry, *clip_filter, *mix,
                    *high_shelf_freq, *high_shelf_db, *lp_filter, *output_gain_db,
                ][i.min(9)]
            }
            K_DISTORTION => {
                let AudioFx::Distortion { drive, tone, output_db, level_comp, .. } = self else { return None };
                [*drive, *tone, *output_db, *level_comp as u8 as f32][i.min(3)]
            }
            K_OVERDRIVE => {
                let AudioFx::Overdrive { drive, tone, output_db, level_comp, .. } = self else { return None };
                [*drive, *tone, *output_db, *level_comp as u8 as f32][i.min(3)]
            }
            K_DISTORTION_II => {
                let AudioFx::Distortion2 {
                    pregain_db, drive, tone, kind, output_db, mix, level_comp, ..
                } = self else { return None };
                [
                    *pregain_db, *drive, *tone, *kind as f32, *output_db, *mix,
                    *level_comp as u8 as f32,
                ][i.min(6)]
            }
            K_PHASE_DISTORTION => {
                let AudioFx::PhaseDistortion {
                    monitor, cutoff, resonance, intensity, phase_reverse, delay_ms, mix, ..
                } = self else { return None };
                [
                    *monitor as u8 as f32, *cutoff, *resonance, *intensity,
                    *phase_reverse as u8 as f32, *delay_ms, *mix,
                ][i.min(6)]
            }
            K_EXCITER => {
                let AudioFx::Exciter { freq, dry_signal, harmonics, color1, color2, .. } = self else { return None };
                [
                    *freq, *dry_signal as u8 as f32, *harmonics, *color1 as u8 as f32,
                    *color2 as u8 as f32,
                ][i.min(4)]
            }
            K_SUBBASS => {
                let AudioFx::SubBass {
                    high_ratio, high_center, high_bw, freq_mix, low_ratio, low_center, low_bw,
                    dry, wet, ..
                } = self else { return None };
                [
                    *high_ratio, *high_center, *high_bw, *freq_mix, *low_ratio, *low_center,
                    *low_bw, *dry, *wet,
                ][i.min(8)]
            }
            K_AUTO_FILTER => {
                let AudioFx::AutoFilter {
                    filter_on, cutoff, resonance, ftype, slope, fatness, spread, env_amount,
                    lfo_amount, env_on, threshold, dynamic, attack, decay, sustain, release,
                    dist_on, pre_filter, post_filter, dist_mode, lfo_on, sync, rate, sync_phase,
                    stereo_phase, retrigger, waveform, pulse_width, dry, main_out, ..
                } = self else { return None };
                [
                    *filter_on as u8 as f32, *cutoff, *resonance, *ftype as f32, *slope as f32,
                    *fatness, *spread, *env_amount, *lfo_amount, *env_on as u8 as f32,
                    *threshold, *dynamic, *attack, *decay, *sustain, *release,
                    *dist_on as u8 as f32, *pre_filter, *post_filter, *dist_mode as f32,
                    *lfo_on as u8 as f32, *sync as u8 as f32, *rate, *sync_phase,
                    *stereo_phase, *retrigger as u8 as f32, *waveform as f32, *pulse_width,
                    *dry, *main_out,
                ][i.min(29)]
            }
            K_FUZZ_WAH => {
                let AudioFx::FuzzWah {
                    comp_on, comp_ratio, fuzz_on, fuzz_gain, fuzz_tone, wah_on, wah_type,
                    auto_gain, relative_q, wah_level, depth, attack, release, range, range_min,
                    range_max, ..
                } = self else { return None };
                [
                    *comp_on as u8 as f32, *comp_ratio, *fuzz_on as u8 as f32, *fuzz_gain,
                    *fuzz_tone, *wah_on as u8 as f32, *wah_type as f32, *auto_gain as u8 as f32,
                    *relative_q, *wah_level, *depth, *attack, *release, *range, *range_min,
                    *range_max,
                ][i.min(15)]
            }
            K_SPECTRAL_GATE => {
                let AudioFx::SpectralGate {
                    threshold, speed, cf_mod, bw_mod, center_freq, bandwidth, low_level,
                    super_energy, sub_energy, high_level, gain, ..
                } = self else { return None };
                [
                    *threshold, *speed, *cf_mod, *bw_mod, *center_freq, *bandwidth, *low_level,
                    *super_energy, *sub_energy, *high_level, *gain,
                ][i.min(10)]
            }
            K_EVOC_FILTERBANK => {
                let AudioFx::EvocFilterbank {
                    low_freq, high_freq, bands, formant_shift, lowest_mode, highest_mode,
                    resonance, boost_a, boost_b, slope, fade_ab, level_a, level_b, shift_lfo_int,
                    shift_lfo_rate, shift_lfo_wave, fade_lfo_int, fade_lfo_rate, fade_lfo_wave,
                    overdrive, level, stereo_mode, width, ..
                } = self else { return None };
                match i {
                    0 => *low_freq,
                    1 => *high_freq,
                    2 => *bands as f32,
                    3 => *formant_shift,
                    4 => *lowest_mode as f32,
                    5 => *highest_mode as f32,
                    6 => *resonance,
                    7 => *boost_a,
                    8 => *boost_b,
                    9 => *slope as f32,
                    10 => *fade_ab,
                    11..=30 => level_a[i - 11],
                    31..=50 => level_b[i - 31],
                    51 => *shift_lfo_int,
                    52 => *shift_lfo_rate,
                    53 => *shift_lfo_wave as f32,
                    54 => *fade_lfo_int,
                    55 => *fade_lfo_rate,
                    56 => *fade_lfo_wave as f32,
                    57 => *overdrive as u8 as f32,
                    58 => *level,
                    59 => *stereo_mode as f32,
                    _ => *width,
                }
            }
            K_EVOC_TRACK_OSC => {
                let AudioFx::EvocTrackOsc {
                    synthesis_in, bands, fm_ratio, fm_int, coarse_tune, fine_tune, pitch_quantize,
                    quantize_glide, root, scale, max_track, low_freq, high_freq, lowest_mode,
                    highest_mode, formant_stretch, formant_shift, resonance, shift_int, pitch_int,
                    lfo_rate, lfo_wave, signal, level, stereo_mode, width, track_mode, osc_wave,
                    fixed_note, ana, ..
                } = self else { return None };
                if i >= 29 {
                    return ana.get(i - 29);
                }
                match i {
                    0 => *synthesis_in as f32,
                    1 => *bands as f32,
                    2 => *fm_ratio,
                    3 => *fm_int,
                    4 => *coarse_tune,
                    5 => *fine_tune,
                    6 => *pitch_quantize,
                    7 => *quantize_glide,
                    8 => *root as f32,
                    9 => *scale as f32,
                    10 => *max_track,
                    11 => *low_freq,
                    12 => *high_freq,
                    13 => *lowest_mode as f32,
                    14 => *highest_mode as f32,
                    15 => *formant_stretch,
                    16 => *formant_shift,
                    17 => *resonance,
                    18 => *shift_int,
                    19 => *pitch_int,
                    20 => *lfo_rate,
                    21 => *lfo_wave as f32,
                    22 => *signal as f32,
                    23 => *level,
                    24 => *stereo_mode as f32,
                    25 => *width,
                    26 => *track_mode as f32,
                    27 => *osc_wave,
                    _ => *fixed_note,
                }
            }
            K_BINAURAL_POST => {
                let AudioFx::BinauralPost { compensation_mode, ctc_angle, .. } = self else {
                    return None;
                };
                [*compensation_mode as f32, *ctc_angle][i.min(1)]
            }
            K_DIRECTION_MIXER => {
                let AudioFx::DirectionMixer {
                    input, direction, spread, split, crossover, direction_high, spread_high,
                    direction_low, spread_low, ..
                } = self else {
                    return None;
                };
                [
                    *input as f32,
                    *direction,
                    *spread,
                    *split as u8 as f32,
                    *crossover,
                    *direction_high,
                    *spread_high,
                    *direction_low,
                    *spread_low,
                ][i.min(8)]
            }
            K_STEREO_SPREAD => {
                let AudioFx::StereoSpread {
                    lower_intensity, upper_intensity, lower_freq, upper_freq, order, ..
                } = self else {
                    return None;
                };
                [
                    *lower_intensity,
                    *upper_intensity,
                    *lower_freq,
                    *upper_freq,
                    *order as f32,
                ][i.min(4)]
            }
            K_LEGACY_AVERB => {
                let AudioFx::LegacyAverb {
                    predelay_ms, reflectivity, room_size, density_time, mix, ..
                } = self else { return None };
                [*predelay_ms, *reflectivity, *room_size, *density_time, *mix][i.min(4)]
            }
            K_LEGACY_BASS_AMP => {
                let AudioFx::LegacyBassAmp {
                    model, pre_gain, bass, mid, treble, mid_freq, output, ..
                } = self else { return None };
                [
                    *model as f32, *pre_gain, *bass, *mid, *treble, *mid_freq, *output,
                ][i.min(6)]
            }
            K_LEGACY_DEESSER => {
                let AudioFx::LegacyDeEsser {
                    detector_freq, sensitivity, monitor, suppressor_freq, strength, smoothing, ..
                } = self else { return None };
                [
                    *detector_freq, *sensitivity, *monitor as f32, *suppressor_freq, *strength,
                    *smoothing,
                ][i.min(5)]
            }
            K_LEGACY_DENOISER => {
                let AudioFx::LegacyDenoiser {
                    threshold, reduce, noise_type, smooth_freq, smooth_time, smooth_transition, ..
                } = self else { return None };
                [
                    *threshold, *reduce, *noise_type, *smooth_freq, *smooth_time,
                    *smooth_transition,
                ][i.min(5)]
            }
            K_LEGACY_DUCKER => {
                let AudioFx::LegacyDucker {
                    ducking, amount, threshold, attack, hold, release, lookahead, ..
                } = self else { return None };
                [
                    *ducking as u8 as f32, *amount, *threshold, *attack, *hold, *release,
                    *lookahead as u8 as f32,
                ][i.min(6)]
            }
            K_LEGACY_DJ_EQ => {
                let AudioFx::LegacyDjEq { high_shelf, freq, q, gain, low_shelf, .. } = self else {
                    return None;
                };
                [*high_shelf, *freq, *q, *gain, *low_shelf][i.min(4)]
            }
            K_LEGACY_FAT_EQ => {
                let AudioFx::LegacyFatEq { band_on, gain, freq, q, band_type, master, .. } = self
                else {
                    return None;
                };
                if i >= FAT_BANDS * 4 {
                    // Dopo i 20 controlli di banda: Master e i quattro tipi.
                    match i - FAT_BANDS * 4 {
                        0 => *master,
                        1 => *band_type.first().unwrap_or(&1) as f32,
                        2 => *band_type.get(1).unwrap_or(&0) as f32,
                        3 => *band_type.get(3).unwrap_or(&0) as f32,
                        _ => *band_type.get(4).unwrap_or(&0) as f32,
                    }
                } else {
                    let b = i / 4;
                    let on = *band_on.get(b).unwrap_or(&true);
                    match i % 4 {
                        0 => on as u8 as f32,
                        1 => *gain.get(b).unwrap_or(&0.0),
                        2 => *freq.get(b).unwrap_or(&1000.0),
                        _ => *q.get(b).unwrap_or(&0.71),
                    }
                }
            }
            K_LEGACY_SINGLE_EQ => {
                let AudioFx::LegacySingleEq {
                    eq_type, gain, freq, q, order, smoothing, ..
                } = self else { return None };
                [
                    *eq_type as f32, *gain, *freq, *q, *order, *smoothing,
                ][i.min(5)]
            }
            K_LEGACY_SILVER_EQ => {
                let AudioFx::LegacySilverEq {
                    high_shelf, high_freq, freq, q, gain, low_shelf, low_freq, ..
                } = self else { return None };
                [
                    *high_shelf, *high_freq, *freq, *q, *gain, *low_shelf, *low_freq,
                ][i.min(6)]
            }
            K_LEGACY_GROOVE => {
                let AudioFx::LegacyGroove {
                    source, grain_ms, grid, swing, accent, bpm, ..
                } = self else { return None };
                [
                    *source as f32, *grain_ms, *grid as f32, *swing, *accent, *bpm,
                ][i.min(5)]
            }
            K_LEGACY_GUITAR_AMP => {
                let AudioFx::LegacyGuitarAmp {
                    amp_model, eq_model, speaker, gain, bass, mids, treble, presence, master,
                    output, tremolo_on, trem_vib, tremolo_rate, tremolo_depth, sync, bpm,
                    reverb_on, reverb_type, reverb_level, mic_position, mic_type, ..
                } = self else { return None };
                [
                    *amp_model as f32, *eq_model as f32, *speaker as f32, *gain, *bass,
                    *mids, *treble, *presence, *master, *output,
                    *tremolo_on as u8 as f32, *trem_vib as u8 as f32, *tremolo_rate,
                    *tremolo_depth, *sync as u8 as f32, *bpm, *reverb_on as u8 as f32,
                    *reverb_type as f32, *reverb_level, *mic_position, *mic_type as f32,
                ][i.min(20)]
            }
            K_LEGACY_SPEECH => {
                let AudioFx::LegacySpeech {
                    denoise, mic_correction, mic_model, voice_enhance, enhance_mode, ..
                } = self else { return None };
                [
                    *denoise, *mic_correction as u8 as f32, *mic_model as f32,
                    *voice_enhance as u8 as f32, *enhance_mode as f32,
                ][i.min(4)]
            }
            K_AMP_DESIGNER => {
                let AudioFx::AmpDesigner {
                    model, amp, cabinet, eq_type, gain, presence, master, bass, mids, treble,
                    output, reverb_on, reverb_type, reverb_level, trem_on, trem_vib, depth,
                    speed, sync, mic_type, mic_x, mic_y, ..
                } = self else { return None };
                [
                    *model as f32, *amp as f32, *cabinet as f32, *eq_type as f32, *gain,
                    *presence, *master, *bass, *mids, *treble, *output, *reverb_on as u8 as f32,
                    *reverb_type as f32, *reverb_level, *trem_on as u8 as f32,
                    *trem_vib as u8 as f32, *depth, *speed, *sync as u8 as f32,
                    *mic_type as f32, *mic_x, *mic_y,
                ][i.min(21)]
            }
            K_BASS_AMP_DESIGNER => {
                let AudioFx::BassAmpDesigner {
                    amp, cabinet, channel, bright, gain, master, output, eq_on, bass, mids,
                    treble, low_sw, mid123, high_sw, di_boost, di_hf_cut, di_tone, di_tone_on,
                    blend, comp_on, comp_hard, comp_amount, comp_gain, add_eq_on, add_eq_type,
                    add_eq_post, graphic, hi_gain, hi_freq, hi_q, lo_gain, lo_freq, lo_q,
                    mic_type, mic_x, mic_y, ..
                } = self else { return None };
                match i {
                    0 => *amp as f32,
                    1 => *cabinet as f32,
                    2 => *channel as f32,
                    3 => *bright as u8 as f32,
                    4 => *gain,
                    5 => *master,
                    6 => *output,
                    7 => *eq_on as u8 as f32,
                    8 => *bass,
                    9 => *mids,
                    10 => *treble,
                    11 => *low_sw as f32,
                    12 => *mid123 as f32,
                    13 => *high_sw as f32,
                    14 => *di_boost,
                    15 => *di_hf_cut as u8 as f32,
                    16 => *di_tone as f32,
                    17 => *di_tone_on as u8 as f32,
                    18 => *blend,
                    19 => *comp_on as u8 as f32,
                    20 => *comp_hard as u8 as f32,
                    21 => *comp_amount,
                    22 => *comp_gain,
                    23 => *add_eq_on as u8 as f32,
                    24 => *add_eq_type as f32,
                    25 => *add_eq_post as u8 as f32,
                    26..=30 => graphic[i - 26],
                    31 => *hi_gain,
                    32 => *hi_freq,
                    33 => *hi_q,
                    34 => *lo_gain,
                    35 => *lo_freq,
                    36 => *lo_q,
                    37 => *mic_type as f32,
                    38 => *mic_x,
                    _ => *mic_y,
                }
            }
            K_PEDALBOARD => {
                let AudioFx::Pedalboard { slots, bus, macros, .. } = self else { return None };
                match i {
                    0..=5 => *slots.get(i)? as f32,
                    6..=11 => *bus.get(i - 6)? as f32,
                    12..=19 => macros.get(i - 12)?[0],
                    _ => macros.get(i - 20)?[1],
                }
            }
            K_PHAT_FX => {
                let AudioFx::PhatFx { params: p, .. } = self else { return None };
                [
                    p.dist1, p.dist2, p.dist3, p.filter, p.resonance, p.filter_type as f32,
                    p.bass, p.comp, p.comp_type as f32, p.mod_depth, p.mod_rate, p.mix, p.output,
                    p.dist1_type as f32, p.dist2_type as f32, p.dist3_type as f32,
                    p.filter_on as u8 as f32, p.filter_drive, p.filter_mix,
                    p.band_on as u8 as f32, p.band_type as f32, p.band_low, p.band_high,
                    p.band_low_res, p.band_high_res, p.band_reject,
                    p.mod_type as f32, p.mod_on as u8 as f32,
                    p.bass_on as u8 as f32, p.bass_tune, p.bass_type as f32,
                    p.comp_on as u8 as f32, p.comp_release,
                    p.env_on as u8 as f32, p.env_target as f32, p.env_attack, p.env_release,
                    p.env_depth,
                    p.lfo1_on as u8 as f32, p.lfo1_wave as f32, p.lfo1_target as f32,
                    p.lfo1_rate, p.lfo1_sync as u8 as f32, p.lfo1_div as f32, p.lfo1_depth,
                    p.lfo2_on as u8 as f32, p.lfo2_wave as f32, p.lfo2_target as f32,
                    p.lfo2_rate, p.lfo2_sync as u8 as f32, p.lfo2_div as f32, p.lfo2_depth,
                    p.xy_x_on as u8 as f32, p.xy_x_t1 as f32, p.xy_x_d1, p.xy_x_t2 as f32,
                    p.xy_x_d2,
                    p.xy_y_on as u8 as f32, p.xy_y_t1 as f32, p.xy_y_d1, p.xy_y_t2 as f32,
                    p.xy_y_d2,
                    p.xy_x, p.xy_y, p.limiter as f32, p.input,
                    p.order[0] as f32, p.order[1] as f32, p.order[2] as f32,
                    p.order[3] as f32, p.order[4] as f32, p.order[5] as f32,
                ][i.min(71)]
            }
            K_REMIX_FX => {
                let AudioFx::RemixFx { params: p, .. } = self else { return None };
                [
                    p.pad_l_type as f32,
                    p.pad_l_x,
                    p.pad_l_y,
                    p.pad_r_type as f32,
                    p.pad_r_x,
                    p.pad_r_y,
                    p.gater,
                    p.downsampler,
                    p.reverse as u8 as f32,
                    p.scratch,
                    p.tape_stop,
                    p.mix,
                    p.gater_div as f32,
                    p.gater_noise,
                    p.downsampler_type as f32,
                    p.reverse_div as f32,
                    p.scratch_div as f32,
                    p.tape_div as f32,
                    p.fx_lock as u8 as f32,
                    p.reset as u8 as f32,
                ][i.min(19)]
            }
            K_STEP_FX => {
                let AudioFx::StepFx { params: p, .. } = self else { return None };
                [
                    p.input, p.mix, p.output,
                    p.order[0] as f32, p.order[1] as f32, p.order[2] as f32,
                    p.order[3] as f32, p.order[4] as f32,
                    p.modfx_on as u8 as f32, p.modfx_delay, p.modfx_rate, p.modfx_depth,
                    p.modfx_fb, p.modfx_mix,
                    p.delay_on as u8 as f32, p.delay_type as f32, p.delay_fb, p.delay_cutoff,
                    p.delay_mix, p.delay_sync as u8 as f32, p.delay_time_l, p.delay_time_r,
                    p.delay_div_l as f32, p.delay_div_r as f32,
                    p.filter_on as u8 as f32, p.filter_type as f32, p.filter_cutoff,
                    p.filter_res, p.filter_drive, p.filter_mix,
                    p.dist_on as u8 as f32, p.exciter, p.dirt,
                    p.rev_on as u8 as f32, p.rev_type as f32, p.rev_time, p.rev_mix,
                    p.mods[0].on as u8 as f32, p.mods[0].target as f32, p.mods[0].depth,
                    p.mods[0].rate as f32, p.mods[0].swing, p.mods[0].steps as f32,
                    p.mods[0].attack, p.mods[0].hold, p.mods[0].release,
                    p.mods[0].atk_curve, p.mods[0].rel_curve,
                    p.mods[1].on as u8 as f32, p.mods[1].target as f32, p.mods[1].depth,
                    p.mods[1].rate as f32, p.mods[1].swing, p.mods[1].steps as f32,
                    p.mods[1].attack, p.mods[1].hold, p.mods[1].release,
                    p.mods[1].atk_curve, p.mods[1].rel_curve,
                    p.mods[2].on as u8 as f32, p.mods[2].target as f32, p.mods[2].depth,
                    p.mods[2].rate as f32, p.mods[2].swing, p.mods[2].steps as f32,
                    p.mods[2].attack, p.mods[2].hold, p.mods[2].release,
                    p.mods[2].atk_curve, p.mods[2].rel_curve,
                    p.xy_x_on as u8 as f32, p.xy_x_t1 as f32, p.xy_x_d1,
                    p.xy_x_t2 as f32, p.xy_x_d2,
                    p.xy_y_on as u8 as f32, p.xy_y_t1 as f32, p.xy_y_d1,
                    p.xy_y_t2 as f32, p.xy_y_d2,
                    p.xy_x, p.xy_y,
                ][i.min(81)]
            }
            K_BEAT_BREAKER => {
                let AudioFx::BeatBreaker { params: p, .. } = self else { return None };
                let s = p.cur();
                [
                    p.pattern as f32,
                    p.off as u8 as f32,
                    p.pat().length as f32,
                    p.de_click,
                    p.bypass_below,
                    p.mix,
                    p.mode as f32,
                    p.sel as f32,
                    p.snap_out as f32,
                    p.snap_in as f32,
                    p.snap_speed as f32,
                    p.snap_cut as f32,
                    p.snap_res as f32,
                    p.snap_vol as f32,
                    p.snap_pan as f32,
                    s.ob * 100.0,
                    s.ib * 100.0,
                    s.sp,
                    s.cv,
                    s.rp as f32,
                    s.hp as u8 as f32,
                    s.co,
                    s.sl,
                    s.cc,
                    s.rq,
                    s.vo,
                    s.vs,
                    s.vc,
                    s.pa,
                    s.ps,
                    s.pc,
                    p.rnd_multiple as u8 as f32,
                    p.rnd_prob[0],
                    p.rnd_prob[1],
                    p.rnd_prob[2],
                    p.rnd_prob[3],
                    p.rnd_prob[4],
                    p.rnd_prob[5],
                    p.rnd_prob[6],
                    p.rnd_int[0],
                    p.rnd_int[1],
                    p.rnd_int[2],
                    p.rnd_int[3],
                    p.rnd_int[4],
                    p.rnd_int[5],
                    p.rnd_int[6],
                ][i.min(45)]
            }
            K_MASTERING => {
                let AudioFx::MasteringAssistant { params: p, .. } = self else { return None };
                [
                    p.character as f32, p.auto_eq, p.loudness, p.excite as u8 as f32, p.width,
                    p.bypass as u8 as f32, p.loudness_comp as u8 as f32, p.custom_eq as u8 as f32,
                    p.low_freq, p.low_gain, p.mid_freq, p.mid_gain, p.high_freq, p.high_gain,
                ][i.min(13)]
            }
            _ if pedal_of_kind(self.kind()).is_some() => {
                let id = pedal_of_kind(self.kind()).unwrap();
                let AudioFx::Stomp { p, .. } = self else { return None };
                let d = stomp_params(id).get(i).map(|b| b.default).unwrap_or(0.0);
                p.get(i).copied().unwrap_or(d)
            }
            _ => return None,
        })
    }

    /// Scrive il parametro `i` della tabella del tipo. Per i plug-in con i passi di Logic
    /// (`logicpar`) il valore va sul passo più vicino, come in Logic.
    pub fn set_param(&mut self, i: u8, v: f32) {
        let v = crate::logicpar::snap(self.kind(), i, v);
        self.set_param_raw(i, v);
    }

    /// Scrive il parametro senza agganciarlo ai passi (rampe di livellamento dell'audio).
    pub(crate) fn set_param_raw(&mut self, i: u8, v: f32) {
        let i = i as usize;
        match self.kind() {
            K_CHANNEL_EQ | K_LINEAR_PHASE_EQ => {
                let Some(eq) = self.eq_mut() else { return };
                if i >= 33 {
                    let on = v >= 0.5;
                    let u = |hi: f32| v.round().clamp(0.0, hi) as u8;
                    match i {
                        33 => eq.analyzer = on,
                        34 => eq.an_res = u(2.0),
                        35 => eq.an_top_db = v.clamp(-40.0, 20.0),
                        36 => eq.an_post = on,
                        37 => eq.an_rms = on,
                        38 => eq.an_decay = v.clamp(0.0, 30.0),
                        39 => eq.q_couple = on,
                        40 => eq.q_mode = u(6.0),
                        41 => eq.hq = on,
                        42 => eq.vis_master = on,
                        43 => eq.scale_mode = u(3.0),
                        44 => eq.scale_shift = v.round().clamp(-5.0, 5.0),
                        45 => eq.an_range = u(1.0),
                        _ => {}
                    }
                    return;
                }
                if i >= 25 {
                    if let Some(b) = eq.bands.get_mut(i - 25) {
                        b.on = v >= 0.5;
                    }
                    return;
                }
                if i >= 24 {
                    eq.master_db = v.clamp(-24.0, 24.0);
                    return;
                }
                let Some(b) = eq.bands.get_mut(i / 3) else { return };
                match i % 3 {
                    0 => b.freq = v.clamp(20.0, 20000.0),
                    1 => b.gain = v.clamp(-24.0, 48.0),
                    _ => b.q = v.clamp(0.1, 100.0),
                }
            }
            K_MATCH_EQ => {
                let AudioFx::MatchEq {
                    freqs, gains, match_on, apply, phase, ease_in_on, ease_in_lo, ease_in_hi,
                    ease_out_on, ease_out_lo, ease_out_hi, limit_boost_on, limit_boost_db,
                    limit_cut_on, limit_cut_db, ..
                } = self else { return };
                if i < 8 {
                    freqs[i] = v.clamp(40.0, 12800.0);
                } else if i < 16 {
                    gains[i - 8] = v.clamp(-12.0, 12.0);
                } else {
                    match i - 16 {
                        0 => *match_on = v >= 0.5,
                        1 => *apply = v.clamp(-100.0, 200.0),
                        2 => *phase = (v.max(0.0).min(2.0)) as u8,
                        3 => *ease_in_on = v >= 0.5,
                        4 => *ease_in_lo = v.clamp(20.0, 2000.0),
                        5 => *ease_in_hi = v.clamp(20.0, 2000.0),
                        6 => *ease_out_on = v >= 0.5,
                        7 => *ease_out_lo = v.clamp(1000.0, 20000.0),
                        8 => *ease_out_hi = v.clamp(1000.0, 20000.0),
                        9 => *limit_boost_on = v >= 0.5,
                        10 => *limit_boost_db = v.clamp(0.0, 24.0),
                        11 => *limit_cut_on = v >= 0.5,
                        _ => *limit_cut_db = v.clamp(0.0, 24.0),
                    }
                }
            }
            K_SINGLE_BAND_EQ => {
                let AudioFx::SingleBandEq { freq, gain_db, q, .. } = self else { return };
                match i.min(2) {
                    0 => *freq = v.clamp(20.0, 20000.0),
                    1 => *gain_db = v.clamp(-24.0, 48.0),
                    _ => *q = v.clamp(0.1, 100.0),
                }
            }
            K_VINTAGE_EQ | K_VINTAGE_GRAPHIC_EQ | K_VINTAGE_TUBE_EQ => {
                // il modello non è un parametro: è il plug-in stesso
                let Some(&i) = vintage_map(self.kind()).get(i) else { return };
                let AudioFx::VintageEq {
                    model, drive_db, out_model, linear_phase, volume_db,
                    c_eq_on, c_lowcut_on, c_lowcut_hz, c_low_on, c_low_gain, c_low_hz,
                    c_mid_on, c_mid_gain, c_mid_hz, c_high_on, c_high_gain,
                    g_eq_on, g_tune, g_bands,
                    t_up_on, t_low_boost, t_low_atten, t_low_hz, t_high_boost, t_high_bw, t_high_hz,
                    t_high_atten, t_atten_sel_hz, t_low_on, t_llow_hz, t_low_peak, t_dip_hz, t_dip,
                    t_lhigh_hz, t_high_peak, ..
                } = self else { return };
                match i.min(43) {
                    0 => *model = (v.max(0.0).min(2.0)) as u8,
                    1 => *drive_db = v.clamp(0.0, 24.0),
                    2 => *out_model = (v.max(0.0).min(3.0)) as u8,
                    3 => *linear_phase = v >= 0.5,
                    4 => *volume_db = v.clamp(-25.0, 25.0),
                    5 => *c_eq_on = if v >= 0.5 { 1.0 } else { 0.0 },
                    6 => *c_lowcut_on = v >= 0.5,
                    7 => *c_lowcut_hz = v.clamp(50.0, 300.0),
                    8 => *c_low_on = if v >= 0.5 { 1.0 } else { 0.0 },
                    9 => *c_low_gain = v.clamp(-16.0, 16.0),
                    10 => *c_low_hz = v.clamp(35.0, 220.0),
                    11 => *c_mid_on = if v >= 0.5 { 1.0 } else { 0.0 },
                    12 => *c_mid_gain = v.clamp(-18.0, 18.0),
                    13 => *c_mid_hz = v.clamp(360.0, 7200.0),
                    14 => *c_high_on = if v >= 0.5 { 1.0 } else { 0.0 },
                    15 => *c_high_gain = v.clamp(-16.0, 16.0),
                    16 => *g_eq_on = if v >= 0.5 { 1.0 } else { 0.0 },
                    17 => *g_tune = v.clamp(-12.0, 12.0),
                    18..=27 => g_bands[i - 18] = v.clamp(-12.0, 12.0),
                    28 => *t_up_on = if v >= 0.5 { 1.0 } else { 0.0 },
                    29 => *t_low_boost = v.clamp(0.0, 13.5),
                    30 => *t_low_atten = v.clamp(0.0, 17.5),
                    31 => *t_low_hz = v.clamp(20.0, 100.0),
                    32 => *t_high_boost = v.clamp(0.0, 18.0),
                    33 => *t_high_bw = v.clamp(0.0, 1.0),
                    34 => *t_high_hz = v.clamp(1000.0, 16000.0),
                    35 => *t_high_atten = v.clamp(0.0, 16.0),
                    36 => *t_atten_sel_hz = v.clamp(5000.0, 20000.0),
                    37 => *t_low_on = if v >= 0.5 { 1.0 } else { 0.0 },
                    38 => *t_llow_hz = v.clamp(200.0, 1000.0),
                    39 => *t_low_peak = v.clamp(0.0, 10.0),
                    40 => *t_dip_hz = v.clamp(200.0, 5000.0),
                    41 => *t_dip = v.clamp(0.0, 10.0),
                    42 => *t_lhigh_hz = v.clamp(1500.0, 5000.0),
                    _ => *t_high_peak = v.clamp(0.0, 8.0),
                }
            }
            K_COMPRESSOR => {
                let AudioFx::Compressor { mode, threshold_db, ratio, attack_ms, release_ms, knee, mix, sidechain_hp, auto_gain, makeup_db, input_gain_db, auto_release, sc_type, sc_q, sc_gain_db, sc_state, limiter_on, limiter_threshold_db, distortion, output_gain_db, peak_rms, sc_detect, display_sel, view_sel, .. } = self else { return };
                match i.min(23) {
                    0 => *mode = (v.max(0.0).min(6.0)).round() as u8,
                    1 => *threshold_db = v.clamp(-50.0, 0.0),
                    2 => *ratio = v.clamp(1.0, 30.0),
                    3 => *attack_ms = v.clamp(0.0, 200.0),
                    4 => *release_ms = v.clamp(5.0, 5000.0),
                    5 => *knee = v.clamp(0.0, 1.0),
                    6 => *mix = v.clamp(0.0, 1.0),
                    7 => *sidechain_hp = v.clamp(16.0, 20000.0),
                    8 => *auto_gain = v.clamp(0.0, 2.0),
                    9 => *makeup_db = v.clamp(-20.0, 50.0),
                    10 => *input_gain_db = v.clamp(-30.0, 30.0),
                    11 => *auto_release = v >= 0.5,
                    12 => *sc_type = (v.max(0.0).min(4.0)) as u8,
                    13 => *sc_q = v.clamp(0.5, 5.0),
                    14 => *sc_gain_db = v.clamp(-24.0, 24.0),
                    15 => *sc_state = v.round().clamp(0.0, 2.0) as u8,
                    16 => *limiter_on = v >= 0.5,
                    17 => *limiter_threshold_db = v.clamp(-10.0, 0.0),
                    18 => *distortion = (v.max(0.0).min(3.0)) as u8,
                    19 => *output_gain_db = v.clamp(-30.0, 30.0),
                    20 => *peak_rms = (v >= 0.5) as u8,
                    21 => *sc_detect = (v >= 0.5) as u8,
                    22 => *display_sel = (v >= 0.5) as u8,
                    _ => *view_sel = (v >= 0.5) as u8,
                }
            }
            K_LIMITER => {
                let AudioFx::Limiter { ceiling_db, gain_db, lookahead_ms, release_ms, soft, output_db, mode, true_peak , .. } = self else { return };
                match i.min(7) {
                    0 => *ceiling_db = v.clamp(-12.0, 0.0),
                    1 => *gain_db = v.clamp(-12.0, 24.0),
                    2 => *lookahead_ms = v.clamp(0.1, 10.0),
                    3 => *release_ms = v.clamp(10.0, 1000.0),
                    4 => *soft = v.clamp(0.0, 1.0),
                    5 => *output_db = v.clamp(-12.0, 12.0),
                    6 => *mode = (v.max(0.0).min(1.0)) as u8,
                    _ => *true_peak = v >= 0.5,
                }
            }
            K_ADAPTIVE_LIMITER => {
                let AudioFx::AdaptiveLimiter { ceiling_db, drive_db, lookahead_ms, remove_dc, true_peak , .. } = self else { return };
                match i.min(4) {
                    0 => *drive_db = v.clamp(-6.0, 12.0),
                    1 => *ceiling_db = v.clamp(-12.0, 0.0),
                    2 => *lookahead_ms = v.clamp(0.1, 10.0),
                    3 => *remove_dc = v >= 0.5,
                    _ => *true_peak = v >= 0.5,
                }
            }
            K_MULTIPRESSOR => {
                let AudioFx::Multipressor { crossover, bands, trim_db, auto_gain, lookahead_ms , .. } = self else { return };
                if i < 3 {
                    crossover[i] = v.clamp([40.0, 200.0, 2000.0][i], [800.0, 4000.0, 16000.0][i]);
                } else if i < 55 {
                    let b = &mut bands[(i - 3) / 13];
                    match (i - 3) % 13 {
                        0 => b.enabled = v >= 0.5,
                        1 => b.bypass = v >= 0.5,
                        2 => b.solo = v >= 0.5,
                        3 => b.thr_db = v.clamp(-60.0, 0.0),
                        4 => b.ratio = v.clamp(1.0, 20.0),
                        5 => b.out_db = v.clamp(-24.0, 24.0),
                        6 => b.exp_on = v >= 0.5,
                        7 => b.exp_thr_db = v.clamp(-60.0, 0.0),
                        8 => b.exp_ratio = v.clamp(1.0, 20.0),
                        9 => b.exp_reduction_db = v.clamp(0.0, 60.0),
                        10 => b.attack_ms = v.clamp(0.1, 100.0),
                        11 => b.release_ms = v.clamp(5.0, 1000.0),
                        _ => b.detector_ms = v.clamp(0.0, 200.0),
                    }
                } else {
                    match i {
                        55 => *auto_gain = v >= 0.5,
                        56 => *lookahead_ms = v.clamp(0.0, 20.0),
                        _ => *trim_db = v.clamp(-24.0, 24.0),
                    }
                }
            }
            K_NOISE_GATE => {
                let AudioFx::NoiseGate { threshold_db, reduction_db, attack_ms, hold_ms, release_ms, hysteresis_db, lookahead_ms, mode, characteristics, monitor, filter_on, sc_high_hz, sc_low_hz , .. } = self else { return };
                match i.min(12) {
                    0 => *threshold_db = v.clamp(-70.0, 0.0),
                    1 => *reduction_db = v.clamp(-60.0, 20.0),
                    2 => *attack_ms = v.clamp(0.1, 100.0),
                    3 => *hold_ms = v.clamp(0.0, 500.0),
                    4 => *release_ms = v.clamp(5.0, 1000.0),
                    5 => *hysteresis_db = v.clamp(0.0, 12.0),
                    6 => *lookahead_ms = v.clamp(0.0, 10.0),
                    7 => *mode = (v.max(0.0).min(1.0)) as u8,
                    8 => *characteristics = (v.max(0.0).min(1.0)) as u8,
                    9 => *monitor = v >= 0.5,
                    10 => *filter_on = v >= 0.5,
                    11 => *sc_high_hz = v.clamp(1000.0, 20000.0),
                    _ => *sc_low_hz = v.clamp(20.0, 1000.0),
                }
            }
            K_EXPANDER => {
                let AudioFx::Expander { threshold_db, ratio, gain_db, auto_gain, knee_db, attack_ms, release_ms, clip, detector , .. } = self else { return };
                match i.min(8) {
                    0 => *threshold_db = v.clamp(-60.0, 0.0),
                    1 => *ratio = v.clamp(0.5, 1.0),
                    2 => *gain_db = v.clamp(-20.0, 20.0),
                    3 => *auto_gain = v >= 0.5,
                    4 => *knee_db = v.clamp(0.0, 24.0),
                    5 => *attack_ms = v.clamp(0.1, 100.0),
                    6 => *release_ms = v.clamp(10.0, 1000.0),
                    7 => *clip = (v.max(0.0).min(2.0)) as u8,
                    _ => *detector = (v.max(0.0).min(1.0)) as u8,
                }
            }
            K_ENVELOPER => {
                let AudioFx::Enveloper { threshold_db, attack_gain_pct, attack_ms, release_ms, release_gain_pct, out_db, lookahead_ms , .. } = self else { return };
                match i.min(6) {
                    0 => *threshold_db = v.clamp(-60.0, 0.0),
                    1 => *attack_gain_pct = v.clamp(-100.0, 100.0),
                    2 => *attack_ms = v.clamp(0.1, 200.0),
                    3 => *release_ms = v.clamp(1.0, 5000.0),
                    4 => *release_gain_pct = v.clamp(-100.0, 100.0),
                    5 => *out_db = v.clamp(-24.0, 24.0),
                    _ => *lookahead_ms = v.clamp(0.0, 10.0),
                }
            }
            K_DEESSER => {
                let AudioFx::DeEsser { freq, sens_db, max_reduction_db, mode, range, filter, listen , .. } = self else { return };
                match i.min(6) {
                    0 => *freq = v.clamp(2000.0, 12000.0),
                    1 => *sens_db = v.clamp(-40.0, 0.0),
                    2 => *max_reduction_db = v.clamp(0.0, 30.0),
                    3 => *mode = (v.max(0.0).min(1.0)) as u8,
                    4 => *range = (v.max(0.0).min(1.0)) as u8,
                    5 => *filter = (v.max(0.0).min(1.0)) as u8,
                    _ => *listen = v >= 0.5,
                }
            }
            K_GAIN => {
                let AudioFx::Gain { gain_db, phase_l, phase_r, balance, swap_lr, mono , .. } = self else { return };
                match i.min(5) {
                    0 => *gain_db = v.clamp(-24.0, 24.0),
                    1 => *phase_l = v >= 0.5,
                    2 => *phase_r = v >= 0.5,
                    3 => *balance = v.clamp(-1.0, 1.0),
                    4 => *swap_lr = v >= 0.5,
                    _ => {
                        *mono = v >= 0.5;
                        // Il Mono disattiva lo scambio L/R (come nel manuale).
                        if *mono {
                            *swap_lr = false;
                        }
                    }
                }
            }
            K_IO => {
                let AudioFx::Io { gain_db, input_gain_db, dry_wet, latency_ms, mid_side , .. } = self else { return };
                match i.min(4) {
                    0 => *gain_db = v.clamp(-24.0, 24.0),
                    1 => *input_gain_db = v.clamp(-24.0, 24.0),
                    2 => *dry_wet = v.clamp(0.0, 1.0),
                    3 => *latency_ms = v.clamp(-100.0, 100.0),
                    _ => *mid_side = v >= 0.5,
                }
            }
            K_TEST_OSC => {
                let AudioFx::TestOscillator { mode, kind, freq, level_db, dim, decorrelated, anti_aliased, sweep_time_s, sweep_log, start_hz, end_hz, trigger_mode, trigger , .. } = self else { return };
                match i.min(12) {
                    0 => *mode = (v.max(0.0).min(1.0)) as u8,
                    1 => *kind = (v.max(0.0).min(4.0)) as u8,
                    2 => *freq = v.clamp(10.0, 20000.0),
                    3 => *level_db = v.clamp(-60.0, 0.0),
                    4 => *dim = v >= 0.5,
                    5 => *decorrelated = v >= 0.5,
                    6 => *anti_aliased = v >= 0.5,
                    7 => *sweep_time_s = v.clamp(0.1, 30.0),
                    8 => *sweep_log = v >= 0.5,
                    9 => *start_hz = v.clamp(20.0, 20000.0),
                    10 => *end_hz = v.clamp(20.0, 20000.0),
                    11 => *trigger_mode = (v.max(0.0).min(1.0)) as u8,
                    _ => *trigger = v >= 0.5,
                }
            }
            K_TUNER => {
                let AudioFx::Tuner { reference_hz, mute , .. } = self else { return };
                match i.min(1) {
                    0 => *reference_hz = v.clamp(410.0, 470.0),
                    _ => *mute = v >= 0.5,
                }
            }
            K_DOWN_MIXER => {
                let AudioFx::DownMixer { gain_db, format, level_l, level_r, level_mono , .. } = self else { return };
                match i.min(4) {
                    0 => *gain_db = v.clamp(-24.0, 24.0),
                    1 => *format = (v.max(0.0).min(1.0)) as u8,
                    2 => *level_l = v.clamp(-60.0, 6.0),
                    3 => *level_r = v.clamp(-60.0, 6.0),
                    _ => *level_mono = v.clamp(-60.0, 6.0),
                }
            }
            K_LEVEL_METER => {
                let AudioFx::LevelMeter { mode, target_db, .. } = self else { return };
                match i.min(1) {
                    0 => *mode = (v.max(0.0).min(4.0)) as u8,
                    _ => *target_db = v.clamp(-60.0, 0.0),
                }
            }
            K_LOUDNESS_METER => {
                let AudioFx::LoudnessMeter { target_lufs, running, vertical, .. } = self else { return };
                match i.min(2) {
                    0 => *target_lufs = v.clamp(-30.0, 0.0),
                    1 => *running = v >= 0.5,
                    _ => *vertical = v >= 0.5,
                }
            }
            K_MULTI_METER => {
                let AudioFx::MultiMeter { view, top_db, range_db, detect, mode, .. } = self else { return };
                match i.min(4) {
                    0 => *view = (v.max(0.0).min(2.0)) as u8,
                    1 => *top_db = v.clamp(-40.0, 0.0),
                    2 => *range_db = v.clamp(10.0, 90.0),
                    3 => *detect = (v.max(0.0).min(3.0)) as u8,
                    _ => *mode = (v.max(0.0).min(2.0)) as u8,
                }
            }
            K_CORRELATION => {
                let AudioFx::CorrelationMeter { reaction, vertical, .. } = self else { return };
                match i.min(1) {
                    0 => *reaction = (v.max(0.0).min(2.0)) as u8,
                    _ => *vertical = v >= 0.5,
                }
            }
            K_BPM_COUNTER => {
                let AudioFx::BpmCounter { mult, .. } = self else { return };
                *mult = (v.max(0.0).min(2.0)) as u8;
            }
            K_TAPE_DELAY => {
                let AudioFx::TapeDelay {
                    sync, note, delay_ms, deviation, smoothing, clip_db, spread, tape_head,
                    low_cut, high_cut, lfo_rate, lfo_intensity, flutter_rate, flutter_intensity,
                    feedback, freeze, dry, wet, sync_time, note_l, ..
                } = self else { return };
                if i == 18 {
                    *sync_time = v.clamp(0.02, 2.25);
                    return;
                }
                if i == 19 {
                    // Menu Note: sceglie anche la durata (Sync Time), Deviation resta (manuale p. 77).
                    *note_l = v.round().clamp(0.0, 16.0) as u8;
                    *sync_time = crate::effects::tape::NOTE_FRACS[*note_l as usize];
                    return;
                }
                match i.min(17) {
                    0 => *sync = v >= 0.5,
                    1 => *note = (v.max(0.0).min(20.0)) as u8,
                    2 => *delay_ms = v.clamp(0.1, 2000.0),
                    3 => *deviation = v.clamp(-50.0, 50.0),
                    4 => *smoothing = v.clamp(0.0, 1000.0),
                    5 => *clip_db = v.clamp(-20.0, 20.0),
                    6 => *spread = v.clamp(-100.0, 100.0),
                    7 => *tape_head = (v.max(0.0).min(1.0)) as u8,
                    8 => *low_cut = v.clamp(20.0, 20000.0),
                    9 => *high_cut = v.clamp(20.0, 20000.0),
                    10 => *lfo_rate = v.clamp(0.0, 10.0),
                    11 => *lfo_intensity = v.clamp(0.0, 100.0),
                    12 => *flutter_rate = v.clamp(0.0, 10.0),
                    13 => *flutter_intensity = v.clamp(0.0, 100.0),
                    14 => *feedback = v.clamp(0.0, 600.0),
                    15 => *freeze = v >= 0.5,
                    16 => *dry = v.clamp(0.0, 100.0),
                    _ => *wet = v.clamp(0.0, 100.0),
                }
            }
            K_ECHO => {
                let AudioFx::Echo { note, feedback, color, dry, wet, .. } = self else { return };
                match i.min(4) {
                    0 => *note = (v.max(0.0).min(20.0)) as u8,
                    1 => *feedback = v.clamp(0.0, 100.0),
                    2 => *color = v.clamp(0.0, 100.0),
                    3 => *dry = v.clamp(0.0, 100.0),
                    _ => *wet = v.clamp(0.0, 100.0),
                }
            }
            K_SAMPLE_DELAY => {
                let AudioFx::SampleDelay { unit, link, delay_l, delay_r, .. } = self else { return };
                match i.min(3) {
                    0 => *unit = if v >= 0.5 { 1 } else { 0 },
                    1 => *link = v >= 0.5,
                    2 => *delay_l = v.clamp(0.0, 10000.0),
                    _ => *delay_r = v.clamp(0.0, 10000.0),
                }
            }
            K_STEREO_DELAY => {
                let AudioFx::StereoDelay {
                    input, tempo_sync, routing, stereo_link, note_l, note_r, delay_l_ms, delay_r_ms,
                    deviation_l, deviation_r, low_cut_l, low_cut_r, high_cut_l, high_cut_r,
                    feedback_l, feedback_r, feedback_phase_l, feedback_phase_r,
                    crossfeed_lr, crossfeed_rl, crossfeed_phase, out_l, out_r, ..
                } = self else { return };
                match i.min(22) {
                    0 => *input = (v.max(0.0).min(4.0)) as u8,
                    1 => *tempo_sync = v >= 0.5,
                    2 => *routing = (v.max(0.0).min(7.0)) as u8,
                    3 => *stereo_link = v >= 0.5,
                    4 => *note_l = (v.max(0.0).min(20.0)) as u8,
                    5 => *note_r = (v.max(0.0).min(20.0)) as u8,
                    6 => *delay_l_ms = v.clamp(1.0, 2000.0),
                    7 => *delay_r_ms = v.clamp(1.0, 2000.0),
                    8 => *deviation_l = v.clamp(-50.0, 50.0),
                    9 => *deviation_r = v.clamp(-50.0, 50.0),
                    10 => *low_cut_l = v.clamp(20.0, 20000.0),
                    11 => *low_cut_r = v.clamp(20.0, 20000.0),
                    12 => *high_cut_l = v.clamp(20.0, 20000.0),
                    13 => *high_cut_r = v.clamp(20.0, 20000.0),
                    14 => *feedback_l = v.clamp(0.0, 100.0),
                    15 => *feedback_r = v.clamp(0.0, 100.0),
                    16 => *feedback_phase_l = v >= 0.5,
                    17 => *feedback_phase_r = v >= 0.5,
                    18 => *crossfeed_lr = v.clamp(0.0, 100.0),
                    19 => *crossfeed_rl = v.clamp(0.0, 100.0),
                    20 => *crossfeed_phase = v >= 0.5,
                    21 => *out_l = v.clamp(0.0, 100.0),
                    _ => *out_r = v.clamp(0.0, 100.0),
                }
            }
            K_DELAY_DESIGNER => {
                let AudioFx::DelayDesigner {
                    sync, grid, swing, feedback_on, feedback_tap, feedback_level, dry, wet, ..
                } = self else { return };
                match i.min(7) {
                    0 => *sync = v >= 0.5,
                    1 => *grid = (v.max(0.0).min(20.0)) as u8,
                    2 => *swing = v.clamp(0.0, 100.0),
                    3 => *feedback_on = v >= 0.5,
                    4 => *feedback_tap = (v.max(0.0).min(25.0)) as u8,
                    5 => *feedback_level = v.clamp(0.0, 100.0),
                    6 => *dry = v.clamp(0.0, 100.0),
                    _ => *wet = v.clamp(0.0, 100.0),
                }
            }
            K_CHROMAVERB => {
                let AudioFx::ChromaVerb {
                    room, attack, size, density, predelay, predelay_sync, decay, decay_sync,
                    freeze, distance, dry, wet, width, quality, mod_speed, mod_depth, mod_source,
                    smoothing, early_late, mono_maker, mono_freq, damp_low_freq, damp_low_ratio,
                    damp_low_q, damp_high_freq, damp_high_ratio, damp_high_q, eq_on, eq1_freq,
                    eq2_freq, eq2_gain, eq3_freq, eq3_gain, eq3_q, eq4_freq, eq4_gain, eq4_q,
                    eq5_freq, eq5_gain, eq6_freq, ext, ..
                } = self else { return };
                if i >= 40 {
                    ext.set(i - 40, v);
                    return;
                }
                match i.min(39) {
                    0 => *room = (v.max(0.0).min(13.0)) as u8,
                    1 => *attack = v.clamp(0.0, 100.0),
                    2 => *size = v.clamp(0.0, 100.0),
                    3 => *density = v.clamp(0.0, 100.0),
                    4 => *predelay = v.clamp(0.0, 999.0),
                    5 => *predelay_sync = v >= 0.5,
                    6 => *decay = v.clamp(0.25, 100.0),
                    7 => *decay_sync = v >= 0.5,
                    8 => *freeze = v >= 0.5,
                    9 => *distance = v.clamp(0.0, 100.0),
                    10 => *dry = v.clamp(0.0, 100.0),
                    11 => *wet = v.clamp(0.0, 100.0),
                    12 => *width = v.clamp(0.0, 150.0),
                    13 => *quality = (v.max(0.0).min(2.0)) as u8,
                    14 => *mod_speed = v.clamp(0.1, 10.0),
                    15 => *mod_depth = v.clamp(0.0, 100.0),
                    16 => *mod_source = (v.max(0.0).min(2.0)) as u8,
                    17 => *smoothing = v.clamp(0.0, 100.0),
                    18 => *early_late = v.clamp(0.0, 100.0),
                    19 => *mono_maker = v >= 0.5,
                    20 => *mono_freq = v.clamp(20.0, 500.0),
                    21 => *damp_low_freq = v.clamp(20.0, 20000.0),
                    22 => *damp_low_ratio = v.clamp(0.1, 2.0),
                    23 => *damp_low_q = v.clamp(0.1, 100.0),
                    24 => *damp_high_freq = v.clamp(20.0, 20000.0),
                    25 => *damp_high_ratio = v.clamp(0.1, 2.0),
                    26 => *damp_high_q = v.clamp(0.1, 100.0),
                    27 => *eq_on = v >= 0.5,
                    28 => *eq1_freq = v.clamp(20.0, 20000.0),
                    29 => *eq2_freq = v.clamp(20.0, 20000.0),
                    30 => *eq2_gain = v.clamp(-24.0, 24.0),
                    31 => *eq3_freq = v.clamp(20.0, 20000.0),
                    32 => *eq3_gain = v.clamp(-24.0, 24.0),
                    33 => *eq3_q = v.clamp(0.1, 100.0),
                    34 => *eq4_freq = v.clamp(20.0, 20000.0),
                    35 => *eq4_gain = v.clamp(-24.0, 24.0),
                    36 => *eq4_q = v.clamp(0.1, 100.0),
                    37 => *eq5_freq = v.clamp(20.0, 20000.0),
                    38 => *eq5_gain = v.clamp(-24.0, 24.0),
                    _ => *eq6_freq = v.clamp(20.0, 20000.0),
                }
            }
            K_ENVERB => {
                let AudioFx::EnVerb {
                    attack, decay, sustain, release, hold, predelay, dry_delay, density, spread,
                    high_cut, crossover, low_level, dry, wet, ..
                } = self else { return };
                match i.min(13) {
                    0 => *attack = v.clamp(0.0, 2000.0),
                    1 => *decay = v.clamp(0.0, 2000.0),
                    2 => *sustain = v.clamp(0.0, 100.0),
                    3 => *release = v.clamp(0.0, 5000.0),
                    4 => *hold = v.clamp(0.0, 5000.0),
                    5 => *predelay = v.clamp(0.0, 500.0),
                    6 => *dry_delay = v.clamp(0.0, 500.0),
                    7 => *density = v.clamp(0.0, 100.0),
                    8 => *spread = v.clamp(0.0, 200.0),
                    9 => *high_cut = v.clamp(200.0, 20000.0),
                    10 => *crossover = v.clamp(50.0, 2000.0),
                    11 => *low_level = v.clamp(-40.0, 12.0),
                    12 => *dry = v.clamp(0.0, 100.0),
                    _ => *wet = v.clamp(0.0, 100.0),
                }
            }
            K_QUANTEC => {
                let AudioFx::Quantec {
                    model, room_size, reverb_time, low_mult, high_mult, freeze, enhance,
                    first_delay, reverb_delay, dry_level, first_level, reverb_level, first_spread,
                    high_cut, bass_gain, bass_xover, ad_da, ad_da_drive, density,
                    reverb_correlation, ext, ..
                } = self else { return };
                if i >= 20 {
                    ext.set(i - 20, v);
                    return;
                }
                match i.min(19) {
                    0 => *model = if v >= 0.5 { 1 } else { 0 },
                    1 => *room_size = v.clamp(1.0, 1_000_000.0),
                    2 => *reverb_time = v.clamp(0.2, 10.0),
                    3 => *low_mult = v.clamp(0.1, 10.0),
                    4 => *high_mult = v.clamp(0.1, 10.0),
                    5 => *freeze = v >= 0.5,
                    6 => *enhance = v >= 0.5,
                    7 => *first_delay = v.clamp(0.0, 200.0),
                    8 => *reverb_delay = v.clamp(0.0, 200.0),
                    9 => *dry_level = v.clamp(0.0, 100.0),
                    10 => *first_level = v.clamp(0.0, 100.0),
                    11 => *reverb_level = v.clamp(0.0, 100.0),
                    12 => *first_spread = v.clamp(0.0, 100.0),
                    13 => *high_cut = v.clamp(1000.0, 20000.0),
                    14 => *bass_gain = v.clamp(-20.0, 20.0),
                    15 => *bass_xover = v.clamp(50.0, 1000.0),
                    16 => *ad_da = v >= 0.5,
                    17 => *ad_da_drive = v.clamp(0.0, 30.0),
                    18 => *density = v.clamp(0.0, 200.0),
                    _ => *reverb_correlation = v.clamp(0.0, 100.0),
                }
            }
            K_SILVERVERB => {
                let AudioFx::SilverVerb {
                    predelay, reflectivity, size, density_time, low_cut, high_cut, mod_on, rate,
                    phase, intensity, dry, wet, ..
                } = self else { return };
                match i.min(11) {
                    0 => *predelay = v.clamp(0.0, 500.0),
                    1 => *reflectivity = v.clamp(0.0, 100.0),
                    2 => *size = v.clamp(0.0, 100.0),
                    3 => *density_time = v.clamp(0.0, 100.0),
                    4 => *low_cut = v.clamp(20.0, 20000.0),
                    5 => *high_cut = v.clamp(20.0, 20000.0),
                    6 => *mod_on = v >= 0.5,
                    7 => *rate = v.clamp(0.1, 10.0),
                    8 => *phase = v.clamp(0.0, 360.0),
                    9 => *intensity = v.clamp(0.0, 100.0),
                    10 => *dry = v.clamp(0.0, 100.0),
                    _ => *wet = v.clamp(0.0, 100.0),
                }
            }
            K_SPACE_DESIGNER => {
                let AudioFx::SpaceDesigner {
                    mode, quality, ir_offset, reverse, input, predelay_sync, predelay, length,
                    size, refl_shape, xover, lo_spread, hi_spread, volume_comp, latency_comp,
                    dry, wet, ir_type, ..
                } = self else { return };
                match i.min(17) {
                    0 => *mode = if v >= 0.5 { 1 } else { 0 },
                    1 => *quality = (v.max(0.0).min(3.0)) as u8,
                    2 => *ir_offset = v.clamp(0.0, 100.0),
                    3 => *reverse = v >= 0.5,
                    4 => *input = v.clamp(0.0, 2.0),
                    5 => *predelay_sync = v >= 0.5,
                    6 => *predelay = v.clamp(0.0, 500.0),
                    7 => *length = v.clamp(0.1, 10.0),
                    8 => *size = v.clamp(10.0, 500.0),
                    9 => *refl_shape = v.clamp(0.0, 100.0),
                    10 => *xover = v.clamp(20.0, 20000.0),
                    11 => *lo_spread = v.clamp(0.0, 200.0),
                    12 => *hi_spread = v.clamp(0.0, 200.0),
                    13 => *volume_comp = if v >= 0.5 { 1.0 } else { 0.0 },
                    14 => *latency_comp = v >= 0.5,
                    15 => *dry = v.clamp(0.0, 100.0),
                    16 => *wet = v.clamp(0.0, 100.0),
                    _ => *ir_type = v.clamp(0.0, 4.0) as u8,
                }
            }
            K_CHORUS => {
                let AudioFx::Chorus { rate, intensity, d_mode, mix, .. } = self else { return };
                match i.min(3) {
                    0 => *rate = v.clamp(0.05, 10.0),
                    1 => *intensity = v.clamp(0.0, 100.0),
                    2 => *d_mode = v >= 0.5,
                    _ => *mix = v.clamp(0.0, 100.0),
                }
            }
            K_ENSEMBLE => {
                let AudioFx::Ensemble {
                    lfo1_on, lfo1_rate, lfo1_int, lfo2_on, lfo2_rate, lfo2_int, rand_on,
                    rand_rate, rand_int, voices, spread, phase, volume_comp, mix, ..
                } = self else { return };
                match i.min(13) {
                    0 => *lfo1_on = v >= 0.5,
                    1 => *lfo1_rate = v.clamp(0.01, 20.0),
                    2 => *lfo1_int = v.clamp(0.0, 100.0),
                    3 => *lfo2_on = v >= 0.5,
                    4 => *lfo2_rate = v.clamp(0.01, 20.0),
                    5 => *lfo2_int = v.clamp(0.0, 100.0),
                    6 => *rand_on = v >= 0.5,
                    7 => *rand_rate = v.clamp(0.01, 20.0),
                    8 => *rand_int = v.clamp(0.0, 100.0),
                    9 => *voices = (v.max(1.0).min(8.0)) as u8,
                    10 => *spread = v.clamp(0.0, 200.0),
                    11 => *phase = v.clamp(-180.0, 180.0),
                    12 => *volume_comp = v.clamp(0.0, 100.0),
                    _ => *mix = v.clamp(0.0, 100.0),
                }
            }
            K_FLANGER => {
                let AudioFx::Flanger { sync, rate, intensity, feedback, mix, .. } = self else { return };
                match i.min(4) {
                    0 => *sync = v >= 0.5,
                    1 => *rate = v.clamp(0.02, 20.0),
                    2 => *intensity = v.clamp(0.0, 100.0),
                    3 => *feedback = v.clamp(-100.0, 100.0),
                    _ => *mix = v.clamp(0.0, 100.0),
                }
            }
            K_MICROPHASER => {
                let AudioFx::Microphaser { sync, rate, intensity, feedback, .. } = self else { return };
                match i.min(3) {
                    0 => *sync = v >= 0.5,
                    1 => *rate = v.clamp(0.02, 20.0),
                    2 => *intensity = v.clamp(0.0, 100.0),
                    _ => *feedback = v.clamp(0.0, 100.0),
                }
            }
            K_MODULATION_DELAY => {
                let AudioFx::ModulationDelay {
                    intensity, time_ms, feedback, de_warble, constant_mod, d_mode, rate1, rate2,
                    link, lfo_mix, phase, distribution, filter, low_cut, high_cut, volume_mod,
                    out_mix, ..
                } = self else { return };
                match i.min(16) {
                    0 => *intensity = v.clamp(0.0, 100.0),
                    1 => *time_ms = v.clamp(0.1, 200.0),
                    2 => *feedback = v.clamp(-100.0, 100.0),
                    3 => *de_warble = v >= 0.5,
                    4 => *constant_mod = v >= 0.5,
                    5 => *d_mode = v >= 0.5,
                    6 => *rate1 = v.clamp(0.01, 20.0),
                    7 => *rate2 = v.clamp(0.01, 20.0),
                    8 => *link = v >= 0.5,
                    9 => *lfo_mix = v.clamp(0.0, 100.0),
                    10 => *phase = v.clamp(-180.0, 180.0),
                    11 => *distribution = (v.max(0.0).min(4.0)) as u8,
                    12 => *filter = v >= 0.5,
                    13 => *low_cut = v.clamp(20.0, 20000.0),
                    14 => *high_cut = v.clamp(20.0, 20000.0),
                    15 => *volume_mod = v.clamp(0.0, 100.0),
                    _ => *out_mix = v.clamp(-100.0, 100.0),
                }
            }
            K_PHASER => {
                let AudioFx::Phaser {
                    stages, sweep_mode, ceiling, floor, rate1, sync1, rate2, sync2, phase,
                    lfo_mix, distribution, level, warmth, low_cut, high_cut, filter, out_mix, ..
                } = self else { return };
                match i.min(16) {
                    0 => *stages = (v.max(4.0).min(12.0)) as u8,
                    1 => *sweep_mode = (v.max(0.0).min(2.0)) as u8,
                    2 => *ceiling = v.clamp(20.0, 20000.0),
                    3 => *floor = v.clamp(20.0, 20000.0),
                    4 => *rate1 = v.clamp(0.01, 20.0),
                    5 => *sync1 = v >= 0.5,
                    6 => *rate2 = v.clamp(0.01, 20.0),
                    7 => *sync2 = v >= 0.5,
                    8 => *phase = v.clamp(-180.0, 180.0),
                    9 => *lfo_mix = v.clamp(0.0, 100.0),
                    10 => *distribution = (v.max(0.0).min(4.0)) as u8,
                    11 => *level = v.clamp(0.0, 100.0),
                    12 => *warmth = v >= 0.5,
                    13 => *low_cut = v.clamp(20.0, 20000.0),
                    14 => *high_cut = v.clamp(20.0, 20000.0),
                    15 => *filter = v >= 0.5,
                    _ => *out_mix = v.clamp(-100.0, 100.0),
                }
            }
            K_RINGSHIFTER => {
                let AudioFx::Ringshifter {
                    mode, frequency, lin_exp, env_freq, lfo_freq, delay_sync, delay_time,
                    delay_level, delay_low_cut, delay_high_cut, lfo_on, lfo_symmetry,
                    lfo_smooth, lfo_rate, lfo_sync, env_on, env_sensitivity, env_attack,
                    env_decay, dry_wet, feedback, stereo_width, env_dw, lfo_dw, ..
                } = self else { return };
                match i.min(23) {
                    0 => *mode = (v.max(0.0).min(3.0)) as u8,
                    1 => *frequency = v.clamp(-8000.0, 8000.0),
                    2 => *lin_exp = v >= 0.5,
                    3 => *env_freq = v.clamp(0.0, 100.0),
                    4 => *lfo_freq = v.clamp(0.0, 100.0),
                    5 => *delay_sync = v >= 0.5,
                    6 => *delay_time = v.clamp(0.0, 500.0),
                    7 => *delay_level = v.clamp(0.0, 100.0),
                    8 => *delay_low_cut = v.clamp(20.0, 20000.0),
                    9 => *delay_high_cut = v.clamp(20.0, 20000.0),
                    10 => *lfo_on = v >= 0.5,
                    11 => *lfo_symmetry = v.clamp(-100.0, 100.0),
                    12 => *lfo_smooth = v.clamp(0.0, 100.0),
                    13 => *lfo_rate = v.clamp(0.01, 20.0),
                    14 => *lfo_sync = v >= 0.5,
                    15 => *env_on = v >= 0.5,
                    16 => *env_sensitivity = v.clamp(0.0, 100.0),
                    17 => *env_attack = v.clamp(0.1, 500.0),
                    18 => *env_decay = v.clamp(0.1, 2000.0),
                    19 => *dry_wet = v.clamp(0.0, 100.0),
                    20 => *feedback = v.clamp(0.0, 100.0),
                    21 => *stereo_width = v.clamp(0.0, 200.0),
                    22 => *env_dw = v.clamp(0.0, 100.0),
                    _ => *lfo_dw = v.clamp(0.0, 100.0),
                }
            }
            K_ROTOR_CABINET => {
                let AudioFx::RotorCabinet {
                    rotation, cabinet, deflector, acceleration, max_rate, motor, mic_type,
                    mic_position, horn, drum, distance, angle, balance, ..
                } = self else { return };
                match i.min(12) {
                    0 => *rotation = (v.max(0.0).min(2.0)) as u8,
                    1 => *cabinet = (v.max(0.0).min(6.0)) as u8,
                    2 => *deflector = v >= 0.5,
                    3 => *acceleration = v.clamp(0.0, 100.0),
                    4 => *max_rate = v.clamp(0.0, 100.0),
                    5 => *motor = (v.max(0.0).min(3.0)) as u8,
                    6 => *mic_type = (v.max(0.0).min(2.0)) as u8,
                    7 => *mic_position = (v.max(0.0).min(1.0)) as u8,
                    8 => *horn = v.clamp(0.0, 100.0),
                    9 => *drum = v.clamp(0.0, 100.0),
                    10 => *distance = v.clamp(0.0, 100.0),
                    11 => *angle = v.clamp(0.0, 180.0),
                    _ => *balance = v.clamp(0.0, 100.0),
                }
            }
            K_SCANNER_VIBRATO => {
                let AudioFx::ScannerVibrato {
                    kind, depth, stereo_phase, rate_left, rate_right, ..
                } = self else { return };
                match i.min(4) {
                    0 => *kind = (v.max(0.0).min(6.0)) as u8,
                    1 => *depth = v.clamp(0.0, 100.0),
                    2 => *stereo_phase = v.clamp(-1.0, 360.0),
                    3 => *rate_left = v.clamp(0.1, 20.0),
                    _ => *rate_right = v.clamp(0.1, 20.0),
                }
            }
            K_SPREADER => {
                let AudioFx::Spreader { rate, intensity, channel_delay, mix, .. } = self else { return };
                match i.min(3) {
                    0 => *rate = v.clamp(0.01, 20.0),
                    1 => *intensity = v.clamp(0.0, 100.0),
                    2 => *channel_delay = v.clamp(0.0, 1000.0),
                    _ => *mix = v.clamp(0.0, 100.0),
                }
            }
            K_TREMOLO => {
                let AudioFx::Tremolo {
                    sync, rate, depth, smoothing, distribution, offset, symmetry, phase, ..
                } = self else { return };
                match i.min(7) {
                    0 => *sync = v >= 0.5,
                    1 => *rate = v.clamp(0.01, 20.0),
                    2 => *depth = v.clamp(0.0, 100.0),
                    3 => *smoothing = v.clamp(0.0, 100.0),
                    4 => *distribution = (v.max(0.0).min(4.0)) as u8,
                    5 => *offset = v.clamp(-100.0, 100.0),
                    6 => *symmetry = v.clamp(0.0, 100.0),
                    _ => *phase = v.clamp(-180.0, 180.0),
                }
            }
            K_PITCH_CORRECTION => {
                let AudioFx::PitchCorrection {
                    root, scale, neural, range_low, response, tolerance, global_tuning,
                    reference, detune, bypass, ..
                } = self else { return };
                match i.min(9) {
                    0 => *root = (v.max(0.0).min(11.0)) as u8,
                    1 => *scale = (v.max(0.0).min(17.0)) as u8,
                    2 => *neural = v >= 0.5,
                    3 => *range_low = v >= 0.5,
                    4 => *response = v.clamp(0.0, 200.0),
                    5 => *tolerance = v.clamp(0.0, 100.0),
                    6 => *global_tuning = v >= 0.5,
                    7 => *reference = v.clamp(-100.0, 100.0),
                    8 => *detune = v.clamp(-100.0, 100.0),
                    _ => *bypass = v >= 0.5,
                }
            }
            K_PITCH_SHIFTER => {
                let AudioFx::PitchShifter {
                    semitones, cents, mix, latency_comp, stereo_invert, timing, delay_ms,
                    crossfade, ..
                } = self else { return };
                match i.min(7) {
                    0 => *semitones = v.clamp(-24.0, 24.0),
                    1 => *cents = v.clamp(-100.0, 100.0),
                    2 => *mix = v.clamp(0.0, 100.0),
                    3 => *latency_comp = v >= 0.5,
                    4 => *stereo_invert = v >= 0.5,
                    5 => *timing = (v.max(0.0).min(4.0)) as u8,
                    6 => *delay_ms = v.clamp(1.0, 100.0),
                    _ => *crossfade = v.clamp(0.0, 100.0),
                }
            }
            K_VOCAL_TRANSFORMER => {
                let AudioFx::VocalTransformer {
                    pitch, robotize, pitch_base, tracking, mix, formant, glide, grain_ms,
                    keep_unvoiced, detune, ..
                } = self else { return };
                match i.min(9) {
                    0 => *pitch = v.clamp(-24.0, 24.0),
                    1 => *robotize = v >= 0.5,
                    2 => *pitch_base = v.clamp(-24.0, 24.0),
                    3 => *tracking = v.clamp(0.0, 100.0),
                    4 => *mix = v.clamp(0.0, 100.0),
                    5 => *formant = v.clamp(-12.0, 12.0),
                    6 => *glide = v.clamp(0.0, 2000.0),
                    7 => *grain_ms = v.clamp(0.0, 200.0),
                    8 => *keep_unvoiced = v >= 0.5,
                    _ => *detune = v.clamp(-100.0, 100.0),
                }
            }
            K_BITCRUSHER => {
                let AudioFx::Bitcrusher {
                    mode, drive_db, resolution, downsampling, mix, clip_level_db, ..
                } = self else { return };
                match i.min(5) {
                    0 => *mode = v.clamp(0.0, 2.0) as u8,
                    1 => *drive_db = v.clamp(-24.0, 24.0),
                    2 => *resolution = v.clamp(1.0, 24.0),
                    3 => *downsampling = v.clamp(1.0, 64.0),
                    4 => *mix = v.clamp(0.0, 100.0),
                    _ => *clip_level_db = v.clamp(-40.0, 0.0),
                }
            }
            K_CHROMAGLOW => {
                let AudioFx::ChromaGlow {
                    model, style, drive_db, bypass_below, bypass_freq, level_in_db, level_out_db,
                    mix, low_cut, low_cut_freq, high_cut, high_cut_freq, low_cut_slope,
                    low_cut_reso, low_cut_pre, high_cut_slope, high_cut_reso, high_cut_pre, ..
                } = self else { return };
                match i.min(17) {
                    0 => *model = v.clamp(0.0, 4.0) as u8,
                    1 => *style = v.clamp(0.0, 1.0) as u8,
                    2 => *drive_db = v.clamp(0.0, 24.0),
                    3 => *bypass_below = v >= 0.5,
                    4 => *bypass_freq = v.clamp(20.0, 20000.0),
                    5 => *level_in_db = v.clamp(-24.0, 24.0),
                    6 => *level_out_db = v.clamp(-24.0, 24.0),
                    7 => *mix = v.clamp(0.0, 100.0),
                    8 => *low_cut = v >= 0.5,
                    9 => *low_cut_freq = v.clamp(20.0, 20000.0),
                    10 => *high_cut = v >= 0.5,
                    11 => *high_cut_freq = v.clamp(20.0, 20000.0),
                    12 => *low_cut_slope = v.clamp(0.0, 3.0) as u8,
                    13 => *low_cut_reso = v.clamp(0.0, 100.0),
                    14 => *low_cut_pre = v >= 0.5,
                    15 => *high_cut_slope = v.clamp(0.0, 3.0) as u8,
                    16 => *high_cut_reso = v.clamp(0.0, 100.0),
                    _ => *high_cut_pre = v >= 0.5,
                }
            }
            K_CLIP_DISTORTION => {
                let AudioFx::ClipDistortion {
                    input_gain_db, drive, tone, symmetry, clip_filter, mix, high_shelf_freq,
                    high_shelf_db, lp_filter, output_gain_db, ..
                } = self else { return };
                match i.min(9) {
                    0 => *input_gain_db = v.clamp(-24.0, 24.0),
                    1 => *drive = v.clamp(0.0, 100.0),
                    2 => *tone = v.clamp(20.0, 20000.0),
                    3 => *symmetry = v.clamp(-100.0, 100.0),
                    4 => *clip_filter = v.clamp(20.0, 20000.0),
                    5 => *mix = v.clamp(0.0, 100.0),
                    6 => *high_shelf_freq = v.clamp(20.0, 20000.0),
                    7 => *high_shelf_db = v.clamp(-30.0, 30.0),
                    8 => *lp_filter = v.clamp(20.0, 20000.0),
                    _ => *output_gain_db = v.clamp(-24.0, 24.0),
                }
            }
            K_DISTORTION => {
                let AudioFx::Distortion { drive, tone, output_db, level_comp, .. } = self else { return };
                match i.min(3) {
                    0 => *drive = v.clamp(0.0, 100.0),
                    1 => *tone = v.clamp(20.0, 20000.0),
                    2 => *output_db = v.clamp(-24.0, 24.0),
                    _ => *level_comp = v >= 0.5,
                }
            }
            K_OVERDRIVE => {
                let AudioFx::Overdrive { drive, tone, output_db, level_comp, .. } = self else { return };
                match i.min(3) {
                    0 => *drive = v.clamp(0.0, 100.0),
                    1 => *tone = v.clamp(20.0, 20000.0),
                    2 => *output_db = v.clamp(-24.0, 24.0),
                    _ => *level_comp = v >= 0.5,
                }
            }
            K_DISTORTION_II => {
                let AudioFx::Distortion2 {
                    pregain_db, drive, tone, kind, output_db, mix, level_comp, ..
                } = self else { return };
                match i.min(6) {
                    0 => *pregain_db = v.clamp(-24.0, 24.0),
                    1 => *drive = v.clamp(0.0, 100.0),
                    2 => *tone = v.clamp(20.0, 20000.0),
                    3 => *kind = v.clamp(0.0, 4.0) as u8,
                    4 => *output_db = v.clamp(-24.0, 24.0),
                    5 => *mix = v.clamp(0.0, 100.0),
                    _ => *level_comp = v >= 0.5,
                }
            }
            K_PHASE_DISTORTION => {
                let AudioFx::PhaseDistortion {
                    monitor, cutoff, resonance, intensity, phase_reverse, delay_ms, mix, ..
                } = self else { return };
                match i.min(6) {
                    0 => *monitor = v >= 0.5,
                    1 => *cutoff = v.clamp(20.0, 20000.0),
                    2 => *resonance = v.clamp(0.0, 100.0),
                    3 => *intensity = v.clamp(0.0, 100.0),
                    4 => *phase_reverse = v >= 0.5,
                    5 => *delay_ms = v.clamp(0.0, 100.0),
                    _ => *mix = v.clamp(0.0, 100.0),
                }
            }
            K_EXCITER => {
                let AudioFx::Exciter { freq, dry_signal, harmonics, color1, color2, .. } = self else { return };
                match i.min(4) {
                    0 => *freq = v.clamp(20.0, 20000.0),
                    1 => *dry_signal = v >= 0.5,
                    2 => *harmonics = v.clamp(0.0, 100.0),
                    3 => *color1 = v >= 0.5,
                    _ => *color2 = v >= 0.5,
                }
            }
            K_SUBBASS => {
                let AudioFx::SubBass {
                    high_ratio, high_center, high_bw, freq_mix, low_ratio, low_center, low_bw,
                    dry, wet, ..
                } = self else { return };
                match i.min(8) {
                    0 => *high_ratio = v.clamp(1.0, 8.0),
                    1 => *high_center = v.clamp(20.0, 150.0),
                    2 => *high_bw = v.clamp(0.1, 10.0),
                    3 => *freq_mix = v.clamp(0.0, 100.0),
                    4 => *low_ratio = v.clamp(1.0, 8.0),
                    5 => *low_center = v.clamp(20.0, 150.0),
                    6 => *low_bw = v.clamp(0.1, 10.0),
                    7 => *dry = v.clamp(0.0, 100.0),
                    _ => *wet = v.clamp(0.0, 100.0),
                }
            }
            K_AUTO_FILTER => {
                let AudioFx::AutoFilter {
                    filter_on, cutoff, resonance, ftype, slope, fatness, spread, env_amount,
                    lfo_amount, env_on, threshold, dynamic, attack, decay, sustain, release,
                    dist_on, pre_filter, post_filter, dist_mode, lfo_on, sync, rate, sync_phase,
                    stereo_phase, retrigger, waveform, pulse_width, dry, main_out, ..
                } = self else { return };
                match i.min(29) {
                    0 => *filter_on = v >= 0.5,
                    1 => *cutoff = v.clamp(20.0, 20000.0),
                    2 => *resonance = v.clamp(0.0, 100.0),
                    3 => *ftype = v.clamp(0.0, 3.0) as u8,
                    4 => *slope = v.clamp(0.0, 3.0) as u8,
                    5 => *fatness = v.clamp(0.0, 100.0),
                    6 => *spread = v.clamp(-100.0, 100.0),
                    7 => *env_amount = v.clamp(0.0, 100.0),
                    8 => *lfo_amount = v.clamp(0.0, 100.0),
                    9 => *env_on = v >= 0.5,
                    10 => *threshold = v.clamp(-40.0, 0.0),
                    11 => *dynamic = v.clamp(0.0, 100.0),
                    12 => *attack = v.clamp(0.0, 500.0),
                    13 => *decay = v.clamp(0.0, 2000.0),
                    14 => *sustain = v.clamp(0.0, 100.0),
                    15 => *release = v.clamp(0.0, 2000.0),
                    16 => *dist_on = v >= 0.5,
                    17 => *pre_filter = v.clamp(0.0, 100.0),
                    18 => *post_filter = v.clamp(0.0, 100.0),
                    19 => *dist_mode = v.clamp(0.0, 2.0) as u8,
                    20 => *lfo_on = v >= 0.5,
                    21 => *sync = v >= 0.5,
                    22 => *rate = v.clamp(0.01, 20.0),
                    23 => *sync_phase = v.clamp(0.0, 100.0),
                    24 => *stereo_phase = v.clamp(-180.0, 180.0),
                    25 => *retrigger = v >= 0.5,
                    26 => *waveform = v.clamp(0.0, 6.0) as u8,
                    27 => *pulse_width = v.clamp(0.0, 100.0),
                    28 => *dry = v.clamp(0.0, 100.0),
                    _ => *main_out = v.clamp(-24.0, 24.0),
                }
            }
            K_FUZZ_WAH => {
                let AudioFx::FuzzWah {
                    comp_on, comp_ratio, fuzz_on, fuzz_gain, fuzz_tone, wah_on, wah_type,
                    auto_gain, relative_q, wah_level, depth, attack, release, range, range_min,
                    range_max, ..
                } = self else { return };
                match i.min(15) {
                    0 => *comp_on = v >= 0.5,
                    1 => *comp_ratio = v.clamp(1.0, 20.0),
                    2 => *fuzz_on = v >= 0.5,
                    3 => *fuzz_gain = v.clamp(0.0, 100.0),
                    4 => *fuzz_tone = v.clamp(0.0, 100.0),
                    5 => *wah_on = v >= 0.5,
                    6 => *wah_type = v.clamp(0.0, 7.0) as u8,
                    7 => *auto_gain = v >= 0.5,
                    8 => *relative_q = v.clamp(0.0, 100.0),
                    9 => *wah_level = v.clamp(0.0, 100.0),
                    10 => *depth = v.clamp(0.0, 100.0),
                    11 => *attack = v.clamp(0.0, 500.0),
                    12 => *release = v.clamp(0.0, 2000.0),
                    13 => *range = v.clamp(0.0, 100.0),
                    14 => *range_min = v.clamp(0.0, 100.0),
                    _ => *range_max = v.clamp(0.0, 100.0),
                }
            }
            K_SPECTRAL_GATE => {
                let AudioFx::SpectralGate {
                    threshold, speed, cf_mod, bw_mod, center_freq, bandwidth, low_level,
                    super_energy, sub_energy, high_level, gain, ..
                } = self else { return };
                match i.min(10) {
                    0 => *threshold = v.clamp(0.0, 1.0),
                    1 => *speed = v.clamp(0.01, 20.0),
                    2 => *cf_mod = v.clamp(0.0, 100.0),
                    3 => *bw_mod = v.clamp(0.0, 100.0),
                    4 => *center_freq = v.clamp(20.0, 20000.0),
                    5 => *bandwidth = v.clamp(20.0, 20000.0),
                    6 => *low_level = v.clamp(0.0, 100.0),
                    7 => *super_energy = v.clamp(0.0, 100.0),
                    8 => *sub_energy = v.clamp(0.0, 100.0),
                    9 => *high_level = v.clamp(0.0, 100.0),
                    _ => *gain = v.clamp(-24.0, 24.0),
                }
            }
            K_EVOC_FILTERBANK => {
                let AudioFx::EvocFilterbank {
                    low_freq, high_freq, bands, formant_shift, lowest_mode, highest_mode,
                    resonance, boost_a, boost_b, slope, fade_ab, level_a, level_b, shift_lfo_int,
                    shift_lfo_rate, shift_lfo_wave, fade_lfo_int, fade_lfo_rate, fade_lfo_wave,
                    overdrive, level, stereo_mode, width, ..
                } = self else { return };
                match i.min(60) {
                    0 => *low_freq = v.clamp(20.0, 20000.0),
                    1 => *high_freq = v.clamp(20.0, 20000.0),
                    2 => *bands = v.clamp(1.0, 20.0) as u8,
                    3 => *formant_shift = v.clamp(-24.0, 24.0),
                    4 => *lowest_mode = v.clamp(0.0, 1.0) as u8,
                    5 => *highest_mode = v.clamp(0.0, 1.0) as u8,
                    6 => *resonance = v.clamp(0.0, 100.0),
                    7 => *boost_a = v.clamp(-24.0, 24.0),
                    8 => *boost_b = v.clamp(-24.0, 24.0),
                    9 => *slope = v.clamp(1.0, 2.0) as u8,
                    10 => *fade_ab = v.clamp(0.0, 100.0),
                    11..=30 => level_a[i - 11] = v.clamp(0.0, 100.0),
                    31..=50 => level_b[i - 31] = v.clamp(0.0, 100.0),
                    51 => *shift_lfo_int = v.clamp(0.0, 100.0),
                    52 => *shift_lfo_rate = v.clamp(0.01, 20.0),
                    53 => *shift_lfo_wave = v.clamp(0.0, 6.0) as u8,
                    54 => *fade_lfo_int = v.clamp(0.0, 100.0),
                    55 => *fade_lfo_rate = v.clamp(0.01, 20.0),
                    56 => *fade_lfo_wave = v.clamp(0.0, 6.0) as u8,
                    57 => *overdrive = v >= 0.5,
                    58 => *level = v.clamp(-24.0, 24.0),
                    59 => *stereo_mode = v.clamp(0.0, 1.0) as u8,
                    _ => *width = v.clamp(0.0, 100.0),
                }
            }
            K_EVOC_TRACK_OSC => {
                let AudioFx::EvocTrackOsc {
                    synthesis_in, bands, fm_ratio, fm_int, coarse_tune, fine_tune, pitch_quantize,
                    quantize_glide, root, scale, max_track, low_freq, high_freq, lowest_mode,
                    highest_mode, formant_stretch, formant_shift, resonance, shift_int, pitch_int,
                    lfo_rate, lfo_wave, signal, level, stereo_mode, width, track_mode, osc_wave,
                    fixed_note, ana, ..
                } = self else { return };
                if i >= 29 {
                    ana.set(i - 29, v);
                    return;
                }
                match i.min(28) {
                    0 => *synthesis_in = v.clamp(0.0, 2.0) as u8,
                    1 => *bands = v.clamp(1.0, 20.0) as u8,
                    2 => *fm_ratio = v.clamp(0.25, 4.0),
                    3 => *fm_int = v.clamp(0.0, 100.0),
                    4 => *coarse_tune = v.clamp(-24.0, 24.0),
                    5 => *fine_tune = v.clamp(-100.0, 100.0),
                    6 => *pitch_quantize = v.clamp(0.0, 100.0),
                    7 => *quantize_glide = v.clamp(0.0, 100.0),
                    8 => *root = v.clamp(0.0, 11.0) as u8,
                    9 => *scale = v.clamp(0.0, 17.0) as u8,
                    10 => *max_track = v.clamp(50.0, 4000.0),
                    11 => *low_freq = v.clamp(20.0, 20000.0),
                    12 => *high_freq = v.clamp(20.0, 20000.0),
                    13 => *lowest_mode = v.clamp(0.0, 1.0) as u8,
                    14 => *highest_mode = v.clamp(0.0, 1.0) as u8,
                    15 => *formant_stretch = v.clamp(0.25, 4.0),
                    16 => *formant_shift = v.clamp(-24.0, 24.0),
                    17 => *resonance = v.clamp(0.0, 100.0),
                    18 => *shift_int = v.clamp(0.0, 100.0),
                    19 => *pitch_int = v.clamp(0.0, 100.0),
                    20 => *lfo_rate = v.clamp(0.01, 20.0),
                    21 => *lfo_wave = v.clamp(0.0, 6.0) as u8,
                    22 => *signal = v.clamp(0.0, 2.0) as u8,
                    23 => *level = v.clamp(-24.0, 24.0),
                    24 => *stereo_mode = v.clamp(0.0, 1.0) as u8,
                    25 => *width = v.clamp(0.0, 100.0),
                    26 => *track_mode = v.clamp(0.0, 2.0) as u8,
                    27 => *osc_wave = v.clamp(0.0, 100.0),
                    _ => *fixed_note = v.clamp(0.0, 4000.0),
                }
            }
            K_BINAURAL_POST => {
                let AudioFx::BinauralPost { compensation_mode, ctc_angle, .. } = self else {
                    return;
                };
                match i.min(1) {
                    0 => *compensation_mode = v.clamp(0.0, 3.0) as u8,
                    _ => *ctc_angle = v.clamp(0.0, 90.0),
                }
            }
            K_DIRECTION_MIXER => {
                let AudioFx::DirectionMixer {
                    input, direction, spread, split, crossover, direction_high, spread_high,
                    direction_low, spread_low, ..
                } = self else {
                    return;
                };
                match i.min(8) {
                    0 => *input = v.clamp(0.0, 1.0) as u8,
                    1 => *direction = v.clamp(-180.0, 180.0),
                    2 => *spread = v.clamp(0.0, 2.0),
                    3 => *split = v >= 0.5,
                    4 => *crossover = v.clamp(20.0, 20000.0),
                    5 => *direction_high = v.clamp(-180.0, 180.0),
                    6 => *spread_high = v.clamp(0.0, 2.0),
                    7 => *direction_low = v.clamp(-180.0, 180.0),
                    _ => *spread_low = v.clamp(0.0, 2.0),
                }
            }
            K_STEREO_SPREAD => {
                let AudioFx::StereoSpread {
                    lower_intensity, upper_intensity, lower_freq, upper_freq, order, ..
                } = self else {
                    return;
                };
                match i.min(4) {
                    0 => *lower_intensity = v.clamp(0.0, 100.0),
                    1 => *upper_intensity = v.clamp(0.0, 100.0),
                    2 => *lower_freq = v.clamp(100.0, 20000.0),
                    3 => *upper_freq = v.clamp(100.0, 20000.0),
                    _ => *order = v.clamp(1.0, 12.0) as u8,
                }
            }
            K_LEGACY_AVERB => {
                let AudioFx::LegacyAverb {
                    predelay_ms, reflectivity, room_size, density_time, mix, ..
                } = self else {
                    return;
                };
                match i.min(4) {
                    0 => *predelay_ms = v.clamp(0.0, 200.0),
                    1 => *reflectivity = v.clamp(0.0, 100.0),
                    2 => *room_size = v.clamp(0.0, 100.0),
                    3 => *density_time = v.clamp(0.0, 100.0),
                    _ => *mix = v.clamp(0.0, 100.0),
                }
            }
            K_LEGACY_BASS_AMP => {
                let AudioFx::LegacyBassAmp {
                    model, pre_gain, bass, mid, treble, mid_freq, output, ..
                } = self else {
                    return;
                };
                match i.min(6) {
                    0 => *model = v.clamp(0.0, 8.0) as u8,
                    1 => *pre_gain = v.clamp(0.0, 100.0),
                    2 => *bass = v.clamp(-24.0, 24.0),
                    3 => *mid = v.clamp(-24.0, 24.0),
                    4 => *treble = v.clamp(-24.0, 24.0),
                    5 => *mid_freq = v.clamp(200.0, 3000.0),
                    _ => *output = v.clamp(-24.0, 24.0),
                }
            }
            K_LEGACY_DEESSER => {
                let AudioFx::LegacyDeEsser {
                    detector_freq, sensitivity, monitor, suppressor_freq, strength, smoothing, ..
                } = self else {
                    return;
                };
                match i.min(5) {
                    0 => *detector_freq = v.clamp(1000.0, 10000.0),
                    1 => *sensitivity = v.clamp(0.0, 100.0),
                    2 => *monitor = v.clamp(0.0, 3.0) as u8,
                    3 => *suppressor_freq = v.clamp(1000.0, 10000.0),
                    4 => *strength = v.clamp(0.0, 100.0),
                    _ => *smoothing = v.clamp(0.0, 100.0),
                }
            }
            K_LEGACY_DENOISER => {
                let AudioFx::LegacyDenoiser {
                    threshold, reduce, noise_type, smooth_freq, smooth_time, smooth_transition, ..
                } = self else {
                    return;
                };
                match i.min(5) {
                    0 => *threshold = v.clamp(-96.0, 0.0),
                    1 => *reduce = v.clamp(0.0, 96.0),
                    2 => *noise_type = v.clamp(-100.0, 100.0),
                    3 => *smooth_freq = v.clamp(0.0, 100.0),
                    4 => *smooth_time = v.clamp(1.0, 1000.0),
                    _ => *smooth_transition = v.clamp(0.0, 100.0),
                }
            }
            K_LEGACY_DUCKER => {
                let AudioFx::LegacyDucker {
                    ducking, amount, threshold, attack, hold, release, lookahead, ..
                } = self else {
                    return;
                };
                match i.min(6) {
                    0 => *ducking = v >= 0.5,
                    1 => *amount = v.clamp(0.0, 60.0),
                    2 => *threshold = v.clamp(-60.0, 0.0),
                    3 => *attack = v.clamp(1.0, 2000.0),
                    4 => *hold = v.clamp(0.0, 4000.0),
                    5 => *release = v.clamp(1.0, 4000.0),
                    _ => *lookahead = v >= 0.5,
                }
            }
            K_LEGACY_DJ_EQ => {
                let AudioFx::LegacyDjEq { high_shelf, freq, q, gain, low_shelf, .. } = self else {
                    return;
                };
                match i.min(4) {
                    0 => *high_shelf = v.clamp(-30.0, 30.0),
                    1 => *freq = v.clamp(20.0, 20000.0),
                    2 => *q = v.clamp(0.1, 8.0),
                    3 => *gain = v.clamp(-30.0, 30.0),
                    _ => *low_shelf = v.clamp(-30.0, 30.0),
                }
            }
            K_LEGACY_FAT_EQ => {
                let AudioFx::LegacyFatEq { band_on, gain, freq, q, band_type, master, .. } = self
                else {
                    return;
                };
                if i >= FAT_BANDS * 4 {
                    match i - FAT_BANDS * 4 {
                        0 => *master = v.clamp(-24.0, 24.0),
                        1 => band_type[0] = if v >= 0.5 { 1 } else { 0 },
                        2 => band_type[1] = if v >= 0.5 { 1 } else { 0 },
                        3 => band_type[3] = if v >= 0.5 { 1 } else { 0 },
                        _ => band_type[4] = if v >= 0.5 { 1 } else { 0 },
                    }
                    return;
                }
                let b = i / 4;
                match i % 4 {
                    0 => band_on[b] = v >= 0.5,
                    1 => gain[b] = v.clamp(-24.0, 24.0),
                    2 => freq[b] = v.clamp(20.0, 20000.0),
                    _ => q[b] = v.clamp(0.1, 8.0),
                }
            }
            K_LEGACY_SINGLE_EQ => {
                let AudioFx::LegacySingleEq {
                    eq_type, gain, freq, q, order, smoothing, ..
                } = self else {
                    return;
                };
                match i.min(5) {
                    0 => *eq_type = v.clamp(0.0, 6.0) as u8,
                    1 => *gain = v.clamp(-24.0, 24.0),
                    2 => *freq = v.clamp(20.0, 20000.0),
                    3 => *q = v.clamp(0.1, 8.0),
                    4 => *order = v.clamp(1.0, 4.0),
                    _ => *smoothing = v.clamp(0.0, 100.0),
                }
            }
            K_LEGACY_SILVER_EQ => {
                let AudioFx::LegacySilverEq {
                    high_shelf, high_freq, freq, q, gain, low_shelf, low_freq, ..
                } = self else {
                    return;
                };
                match i.min(6) {
                    0 => *high_shelf = v.clamp(-24.0, 24.0),
                    1 => *high_freq = v.clamp(20.0, 20000.0),
                    2 => *freq = v.clamp(20.0, 20000.0),
                    3 => *q = v.clamp(0.1, 8.0),
                    4 => *gain = v.clamp(-24.0, 24.0),
                    5 => *low_shelf = v.clamp(-24.0, 24.0),
                    _ => *low_freq = v.clamp(20.0, 20000.0),
                }
            }
            K_LEGACY_GROOVE => {
                let AudioFx::LegacyGroove {
                    source, grain_ms, grid, swing, accent, bpm, ..
                } = self else {
                    return;
                };
                match i.min(5) {
                    0 => *source = v.clamp(0.0, 1.0) as u8,
                    1 => *grain_ms = v.clamp(1.0, 20.0),
                    2 => *grid = v.clamp(0.0, 1.0) as u8,
                    3 => *swing = v.clamp(50.0, 75.0),
                    4 => *accent = v.clamp(-12.0, 12.0),
                    _ => *bpm = v.clamp(20.0, 400.0),
                }
            }
            K_LEGACY_GUITAR_AMP => {
                let AudioFx::LegacyGuitarAmp {
                    amp_model, eq_model, speaker, gain, bass, mids, treble, presence, master,
                    output, tremolo_on, trem_vib, tremolo_rate, tremolo_depth, sync, bpm,
                    reverb_on, reverb_type, reverb_level, mic_position, mic_type, ..
                } = self else {
                    return;
                };
                match i.min(20) {
                    0 => *amp_model = v.clamp(0.0, 10.0) as u8,
                    1 => *eq_model = v.clamp(0.0, 3.0) as u8,
                    2 => *speaker = v.clamp(0.0, 14.0) as u8,
                    3 => *gain = v.clamp(0.0, 100.0),
                    4 => *bass = v.clamp(0.0, 100.0),
                    5 => *mids = v.clamp(0.0, 100.0),
                    6 => *treble = v.clamp(0.0, 100.0),
                    7 => *presence = v.clamp(0.0, 100.0),
                    8 => *master = v.clamp(0.0, 100.0),
                    9 => *output = v.clamp(-24.0, 24.0),
                    10 => *tremolo_on = v >= 0.5,
                    11 => *trem_vib = v >= 0.5,
                    12 => *tremolo_rate = v.clamp(0.1, 20.0),
                    13 => *tremolo_depth = v.clamp(0.0, 100.0),
                    14 => *sync = v >= 0.5,
                    15 => *bpm = v.clamp(20.0, 400.0),
                    16 => *reverb_on = v >= 0.5,
                    17 => *reverb_type = v.clamp(0.0, 2.0) as u8,
                    18 => *reverb_level = v.clamp(0.0, 100.0),
                    19 => *mic_position = v.clamp(0.0, 1.0),
                    _ => *mic_type = v.clamp(0.0, 1.0) as u8,
                }
            }
            K_LEGACY_SPEECH => {
                let AudioFx::LegacySpeech {
                    denoise, mic_correction, mic_model, voice_enhance, enhance_mode, ..
                } = self else {
                    return;
                };
                match i.min(4) {
                    0 => *denoise = v.clamp(-60.0, -20.0),
                    1 => *mic_correction = v >= 0.5,
                    2 => *mic_model = v.clamp(0.0, 3.0) as u8,
                    3 => *voice_enhance = v >= 0.5,
                    _ => *enhance_mode = v.clamp(0.0, 3.0) as u8,
                }
            }
            K_AMP_DESIGNER => {
                let AudioFx::AmpDesigner {
                    model, amp, cabinet, eq_type, gain, presence, master, bass, mids, treble,
                    output, reverb_on, reverb_type, reverb_level, trem_on, trem_vib, depth,
                    speed, sync, mic_type, mic_x, mic_y, ..
                } = self else { return };
                match i {
                    0 => *model = v.clamp(0.0, 25.0) as u8,
                    1 => *amp = v.clamp(0.0, 25.0) as u8,
                    2 => *cabinet = v.clamp(0.0, 25.0) as u8,
                    3 => *eq_type = v.clamp(0.0, 4.0) as u8,
                    4 => *gain = v.clamp(0.0, 10.0),
                    5 => *presence = v.clamp(0.0, 10.0),
                    6 => *master = v.clamp(0.0, 10.0),
                    7 => *bass = v.clamp(-24.0, 24.0),
                    8 => *mids = v.clamp(-24.0, 24.0),
                    9 => *treble = v.clamp(-24.0, 24.0),
                    10 => *output = v.clamp(-24.0, 24.0),
                    11 => *reverb_on = v >= 0.5,
                    12 => *reverb_type = v.clamp(0.0, 9.0) as u8,
                    13 => *reverb_level = v.clamp(0.0, 100.0),
                    14 => *trem_on = v >= 0.5,
                    15 => *trem_vib = v >= 0.5,
                    16 => *depth = v.clamp(0.0, 100.0),
                    17 => *speed = v.clamp(0.05, 20.0),
                    18 => *sync = v >= 0.5,
                    19 => *mic_type = v.clamp(0.0, 6.0) as u8,
                    20 => *mic_x = v.clamp(0.0, 100.0),
                    _ => *mic_y = v.clamp(0.0, 100.0),
                }
            }
            K_BASS_AMP_DESIGNER => {
                let AudioFx::BassAmpDesigner {
                    amp, cabinet, channel, bright, gain, master, output, eq_on, bass, mids,
                    treble, low_sw, mid123, high_sw, di_boost, di_hf_cut, di_tone, di_tone_on,
                    blend, comp_on, comp_hard, comp_amount, comp_gain, add_eq_on, add_eq_type,
                    add_eq_post, graphic, hi_gain, hi_freq, hi_q, lo_gain, lo_freq, lo_q,
                    mic_type, mic_x, mic_y, ..
                } = self else { return };
                match i {
                    0 => *amp = v.clamp(0.0, 2.0) as u8,
                    1 => *cabinet = v.clamp(0.0, 7.0) as u8,
                    2 => *channel = v.clamp(0.0, 1.0) as u8,
                    3 => *bright = v >= 0.5,
                    4 => *gain = v.clamp(0.0, 10.0),
                    5 => *master = v.clamp(0.0, 10.0),
                    6 => *output = v.clamp(-24.0, 24.0),
                    7 => *eq_on = v >= 0.5,
                    8 => *bass = v.clamp(-24.0, 24.0),
                    9 => *mids = v.clamp(-24.0, 24.0),
                    10 => *treble = v.clamp(-24.0, 24.0),
                    11 => *low_sw = v.clamp(0.0, 1.0) as u8,
                    12 => *mid123 = v.clamp(0.0, 2.0) as u8,
                    13 => *high_sw = v.clamp(0.0, 1.0) as u8,
                    14 => *di_boost = v.clamp(0.0, 10.0),
                    15 => *di_hf_cut = v >= 0.5,
                    16 => *di_tone = v.clamp(0.0, 6.0) as u8,
                    17 => *di_tone_on = v >= 0.5,
                    18 => *blend = v.clamp(-100.0, 100.0),
                    19 => *comp_on = v >= 0.5,
                    20 => *comp_hard = v >= 0.5,
                    21 => *comp_amount = v.clamp(0.0, 10.0),
                    22 => *comp_gain = v.clamp(-24.0, 24.0),
                    23 => *add_eq_on = v >= 0.5,
                    24 => *add_eq_type = v.clamp(0.0, 1.0) as u8,
                    25 => *add_eq_post = v >= 0.5,
                    26..=30 => graphic[i - 26] = v.clamp(-24.0, 24.0),
                    31 => *hi_gain = v.clamp(-24.0, 24.0),
                    32 => *hi_freq = v.clamp(200.0, 12000.0),
                    33 => *hi_q = v.clamp(0.1, 8.0),
                    34 => *lo_gain = v.clamp(-24.0, 24.0),
                    35 => *lo_freq = v.clamp(30.0, 2000.0),
                    36 => *lo_q = v.clamp(0.1, 8.0),
                    37 => *mic_type = v.clamp(0.0, 2.0) as u8,
                    38 => *mic_x = v.clamp(0.0, 100.0),
                    _ => *mic_y = v.clamp(0.0, 100.0),
                }
            }
            K_PEDALBOARD => {
                let AudioFx::Pedalboard { slots, params, bus, macros, .. } = self else {
                    return;
                };
                slots.resize(PEDALBOARD_SLOTS, 0);
                params.resize(PEDALBOARD_SLOTS, Vec::new());
                bus.resize(PEDALBOARD_SLOTS, 0);
                macros.resize(8, [0.0, 0.0]);
                match i {
                    0..=5 => {
                        let s = i;
                        let new = v.clamp(0.0, BOARD_MIXER as f32) as u8;
                        if slots[s] != new {
                            slots[s] = new;
                            params[s].clear();
                        }
                    }
                    6..=11 => bus[i - 6] = v.clamp(0.0, 1.0) as u8,
                    12..=19 => macros[i - 12][0] = v.clamp(0.0, 223.0),
                    _ => macros[i - 20][1] = v.clamp(0.0, 100.0),
                }
            }
            K_PHAT_FX => {
                let AudioFx::PhatFx { params: p, .. } = self else { return };
                match i {
                    0 => p.dist1 = v.clamp(0.0, 10.0),
                    1 => p.dist2 = v.clamp(0.0, 10.0),
                    2 => p.dist3 = v.clamp(0.0, 10.0),
                    3 => p.filter = v.clamp(0.0, 10.0),
                    4 => p.resonance = v.clamp(0.0, 10.0),
                    5 => p.filter_type = v.clamp(0.0, 4.0) as u8,
                    6 => p.bass = v.clamp(0.0, 10.0),
                    7 => p.comp = v.clamp(0.0, 10.0),
                    8 => p.comp_type = v.clamp(0.0, 7.0) as u8,
                    9 => p.mod_depth = v.clamp(0.0, 10.0),
                    10 => p.mod_rate = v.clamp(0.05, 20.0),
                    11 => p.mix = v.clamp(0.0, 100.0),
                    12 => p.output = v.clamp(-24.0, 24.0),
                    13 => p.dist1_type = v.clamp(0.0, 10.0) as u8,
                    14 => p.dist2_type = v.clamp(0.0, 10.0) as u8,
                    15 => p.dist3_type = v.clamp(0.0, 10.0) as u8,
                    16 => p.filter_on = v >= 0.5,
                    17 => p.filter_drive = v.clamp(0.0, 10.0),
                    18 => p.filter_mix = v.clamp(0.0, 100.0),
                    19 => p.band_on = v >= 0.5,
                    20 => p.band_type = v.clamp(0.0, 3.0) as u8,
                    21 => p.band_low = v.clamp(0.0, 10.0),
                    22 => p.band_high = v.clamp(0.0, 10.0),
                    23 => p.band_low_res = v.clamp(0.0, 10.0),
                    24 => p.band_high_res = v.clamp(0.0, 10.0),
                    25 => p.band_reject = v.clamp(0.0, 100.0),
                    26 => p.mod_type = v.clamp(0.0, 3.0) as u8,
                    27 => p.mod_on = v >= 0.5,
                    28 => p.bass_on = v >= 0.5,
                    29 => p.bass_tune = v.clamp(0.0, 10.0),
                    30 => p.bass_type = v.clamp(0.0, 3.0) as u8,
                    31 => p.comp_on = v >= 0.5,
                    32 => p.comp_release = v.clamp(0.0, 10.0),
                    33 => p.env_on = v >= 0.5,
                    34 => p.env_target = v.clamp(0.0, 15.0) as u8,
                    35 => p.env_attack = v.clamp(0.0, 10.0),
                    36 => p.env_release = v.clamp(0.0, 10.0),
                    37 => p.env_depth = v.clamp(0.0, 10.0),
                    38 => p.lfo1_on = v >= 0.5,
                    39 => p.lfo1_wave = v.clamp(0.0, 4.0) as u8,
                    40 => p.lfo1_target = v.clamp(0.0, 15.0) as u8,
                    41 => p.lfo1_rate = v.clamp(0.05, 20.0),
                    42 => p.lfo1_sync = v >= 0.5,
                    43 => p.lfo1_div = v.clamp(0.0, 8.0) as u8,
                    44 => p.lfo1_depth = v.clamp(0.0, 10.0),
                    45 => p.lfo2_on = v >= 0.5,
                    46 => p.lfo2_wave = v.clamp(0.0, 4.0) as u8,
                    47 => p.lfo2_target = v.clamp(0.0, 15.0) as u8,
                    48 => p.lfo2_rate = v.clamp(0.05, 20.0),
                    49 => p.lfo2_sync = v >= 0.5,
                    50 => p.lfo2_div = v.clamp(0.0, 8.0) as u8,
                    51 => p.lfo2_depth = v.clamp(0.0, 10.0),
                    52 => p.xy_x_on = v >= 0.5,
                    53 => p.xy_x_t1 = v.clamp(0.0, 15.0) as u8,
                    54 => p.xy_x_d1 = v.clamp(0.0, 100.0),
                    55 => p.xy_x_t2 = v.clamp(0.0, 15.0) as u8,
                    56 => p.xy_x_d2 = v.clamp(0.0, 100.0),
                    57 => p.xy_y_on = v >= 0.5,
                    58 => p.xy_y_t1 = v.clamp(0.0, 15.0) as u8,
                    59 => p.xy_y_d1 = v.clamp(0.0, 100.0),
                    60 => p.xy_y_t2 = v.clamp(0.0, 15.0) as u8,
                    61 => p.xy_y_d2 = v.clamp(0.0, 100.0),
                    62 => p.xy_x = v.clamp(0.0, 100.0),
                    63 => p.xy_y = v.clamp(0.0, 100.0),
                    64 => p.limiter = v.clamp(0.0, 2.0) as u8,
                    65 => p.input = v.clamp(-24.0, 24.0),
                    66..=71 => {
                        p.order[i - 66] = v.clamp(0.0, 5.0) as u8;
                    }
                    _ => {}
                }
            }
            K_REMIX_FX => {
                let AudioFx::RemixFx { params: p, .. } = self else { return };
                match i {
                    0 => p.pad_l_type = v.clamp(0.0, 5.0) as u8,
                    1 => p.pad_l_x = v.clamp(0.0, 100.0),
                    2 => p.pad_l_y = v.clamp(0.0, 100.0),
                    3 => p.pad_r_type = v.clamp(0.0, 5.0) as u8,
                    4 => p.pad_r_x = v.clamp(0.0, 100.0),
                    5 => p.pad_r_y = v.clamp(0.0, 100.0),
                    6 => p.gater = v.clamp(0.0, 100.0),
                    7 => p.downsampler = v.clamp(0.0, 100.0),
                    8 => p.reverse = v >= 0.5,
                    9 => p.scratch = v.clamp(0.0, 100.0),
                    10 => p.tape_stop = v.clamp(0.0, 100.0),
                    11 => p.mix = v.clamp(0.0, 100.0),
                    12 => p.gater_div = v.clamp(0.0, 10.0) as u8,
                    13 => p.gater_noise = v.clamp(0.0, 100.0),
                    14 => p.downsampler_type = v.clamp(0.0, 1.0) as u8,
                    15 => p.reverse_div = v.clamp(0.0, 10.0) as u8,
                    16 => p.scratch_div = v.clamp(0.0, 10.0) as u8,
                    17 => p.tape_div = v.clamp(0.0, 10.0) as u8,
                    18 => p.fx_lock = v >= 0.5,
                    _ => p.reset = v >= 0.5,
                }
            }
            K_STEP_FX => {
                let AudioFx::StepFx { params: p, .. } = self else { return };
                // Indice del modulatore e parametro locale (11 per modulatore).
                if (37..70).contains(&i) {
                    let k = ((i - 37) / 11) as usize;
                    let j = (i - 37) % 11;
                    let m = &mut p.mods[k];
                    match j {
                        0 => m.on = v >= 0.5,
                        1 => m.target = v.clamp(0.0, (STEPFX_TARGETS - 1) as f32) as u8,
                        2 => m.depth = v.clamp(-100.0, 100.0),
                        3 => m.rate = v.clamp(0.0, 7.0) as u8,
                        4 => m.swing = v.clamp(0.0, 100.0),
                        5 => m.steps = v.clamp(2.0, STEPFX_MAX_STEPS as f32) as u8,
                        6 => m.attack = v.clamp(0.0, 100.0),
                        7 => m.hold = v.clamp(0.0, 100.0),
                        8 => m.release = v.clamp(0.0, 100.0),
                        9 => m.atk_curve = v.clamp(-100.0, 100.0),
                        _ => m.rel_curve = v.clamp(-100.0, 100.0),
                    }
                    return;
                }
                match i {
                    0 => p.input = v.clamp(-24.0, 24.0),
                    1 => p.mix = v.clamp(0.0, 100.0),
                    2 => p.output = v.clamp(-24.0, 24.0),
                    3 => p.order[0] = v.clamp(0.0, 4.0) as u8,
                    4 => p.order[1] = v.clamp(0.0, 4.0) as u8,
                    5 => p.order[2] = v.clamp(0.0, 4.0) as u8,
                    6 => p.order[3] = v.clamp(0.0, 4.0) as u8,
                    7 => p.order[4] = v.clamp(0.0, 4.0) as u8,
                    8 => p.modfx_on = v >= 0.5,
                    9 => p.modfx_delay = v.clamp(0.1, 50.0),
                    10 => p.modfx_rate = v.clamp(0.05, 20.0),
                    11 => p.modfx_depth = v.clamp(0.0, 100.0),
                    12 => p.modfx_fb = v.clamp(0.0, 95.0),
                    13 => p.modfx_mix = v.clamp(0.0, 100.0),
                    14 => p.delay_on = v >= 0.5,
                    15 => p.delay_type = v.clamp(0.0, 2.0) as u8,
                    16 => p.delay_fb = v.clamp(0.0, 95.0),
                    17 => p.delay_cutoff = v.clamp(20.0, 20000.0),
                    18 => p.delay_mix = v.clamp(0.0, 100.0),
                    19 => p.delay_sync = v >= 0.5,
                    20 => p.delay_time_l = v.clamp(1.0, 2000.0),
                    21 => p.delay_time_r = v.clamp(1.0, 2000.0),
                    22 => p.delay_div_l = v.clamp(0.0, 10.0) as u8,
                    23 => p.delay_div_r = v.clamp(0.0, 10.0) as u8,
                    24 => p.filter_on = v >= 0.5,
                    25 => p.filter_type = v.clamp(0.0, 8.0) as u8,
                    26 => p.filter_cutoff = v.clamp(20.0, 20000.0),
                    27 => p.filter_res = v.clamp(0.0, 100.0),
                    28 => p.filter_drive = v.clamp(0.0, 100.0),
                    29 => p.filter_mix = v.clamp(0.0, 100.0),
                    30 => p.dist_on = v >= 0.5,
                    31 => p.exciter = v.clamp(0.0, 100.0),
                    32 => p.dirt = v.clamp(0.0, 100.0),
                    33 => p.rev_on = v >= 0.5,
                    34 => p.rev_type = v.clamp(0.0, 4.0) as u8,
                    35 => p.rev_time = v.clamp(0.0, 100.0),
                    36 => p.rev_mix = v.clamp(0.0, 100.0),
                    70 => p.xy_x_on = v >= 0.5,
                    71 => p.xy_x_t1 = v.clamp(0.0, (STEPFX_TARGETS - 1) as f32) as u8,
                    72 => p.xy_x_d1 = v.clamp(0.0, 100.0),
                    73 => p.xy_x_t2 = v.clamp(0.0, (STEPFX_TARGETS - 1) as f32) as u8,
                    74 => p.xy_x_d2 = v.clamp(0.0, 100.0),
                    75 => p.xy_y_on = v >= 0.5,
                    76 => p.xy_y_t1 = v.clamp(0.0, (STEPFX_TARGETS - 1) as f32) as u8,
                    77 => p.xy_y_d1 = v.clamp(0.0, 100.0),
                    78 => p.xy_y_t2 = v.clamp(0.0, (STEPFX_TARGETS - 1) as f32) as u8,
                    79 => p.xy_y_d2 = v.clamp(0.0, 100.0),
                    80 => p.xy_x = v.clamp(0.0, 100.0),
                    _ => p.xy_y = v.clamp(0.0, 100.0),
                }
            }
            K_BEAT_BREAKER => {
                let AudioFx::BeatBreaker { params: p, .. } = self else { return };
                // Indici 15–30: parametri della sezione selezionata.
                if (15..31).contains(&i) {
                    let mut s = p.cur();
                    match i {
                        15 => s.ob = (v / 100.0).clamp(0.0, 1.0),
                        16 => s.ib = (v / 100.0).clamp(0.0, 1.0),
                        17 => s.sp = v.clamp(-200.0, 200.0),
                        18 => s.cv = v.clamp(-100.0, 100.0),
                        19 => s.rp = v.clamp(1.0, 8.0) as u8,
                        20 => s.hp = v >= 0.5,
                        21 => s.co = v.clamp(0.0, 100.0),
                        22 => s.sl = v.clamp(-100.0, 100.0),
                        23 => s.cc = v.clamp(-100.0, 100.0),
                        24 => s.rq = v.clamp(0.0, 100.0),
                        25 => s.vo = v.clamp(0.0, 100.0),
                        26 => s.vs = v.clamp(-100.0, 100.0),
                        27 => s.vc = v.clamp(-100.0, 100.0),
                        28 => s.pa = v.clamp(-100.0, 100.0),
                        29 => s.ps = v.clamp(-100.0, 100.0),
                        _ => s.pc = v.clamp(-100.0, 100.0),
                    }
                    p.set_cur(s);
                    return;
                }
                match i {
                    0 => p.pattern = v.clamp(0.0, 9.0) as u8,
                    1 => p.off = v >= 0.5,
                    2 => p.pat_mut().length = v.clamp(1.0, 16.0) as u8,
                    3 => p.de_click = v.clamp(0.0, 100.0),
                    4 => p.bypass_below = v.clamp(20.0, 2000.0),
                    5 => p.mix = v.clamp(0.0, 100.0),
                    6 => p.mode = v.clamp(0.0, 5.0) as u8,
                    7 => p.sel = v.clamp(0.0, 31.0) as u8,
                    8 => p.snap_out = v.clamp(0.0, 7.0) as u8,
                    9 => p.snap_in = v.clamp(0.0, 7.0) as u8,
                    10 => p.snap_speed = v.clamp(0.0, 2.0) as u8,
                    11 => p.snap_cut = v.clamp(0.0, 3.0) as u8,
                    12 => p.snap_res = v.clamp(0.0, 3.0) as u8,
                    13 => p.snap_vol = v.clamp(0.0, 3.0) as u8,
                    14 => p.snap_pan = v.clamp(0.0, 3.0) as u8,
                    31 => p.rnd_multiple = v >= 0.5,
                    32..=38 => p.rnd_prob[(i - 32) as usize] = v.clamp(0.0, 100.0),
                    _ => p.rnd_int[(i - 39).min(6) as usize] = v.clamp(0.0, 100.0),
                }
            }
            K_MASTERING => {
                let AudioFx::MasteringAssistant { params: p, .. } = self else { return };
                match i.min(13) {
                    0 => p.character = v.clamp(0.0, 3.0) as u8,
                    1 => p.auto_eq = v.clamp(0.0, 100.0),
                    2 => p.loudness = v.clamp(0.0, 10.0),
                    3 => p.excite = v >= 0.5,
                    4 => p.width = v.clamp(0.0, 200.0),
                    5 => p.bypass = v >= 0.5,
                    6 => p.loudness_comp = v >= 0.5,
                    7 => p.custom_eq = v >= 0.5,
                    8 => p.low_freq = v.clamp(20.0, 200.0),
                    9 => p.low_gain = v.clamp(-6.0, 6.0),
                    10 => p.mid_freq = v.clamp(200.0, 8000.0),
                    11 => p.mid_gain = v.clamp(-6.0, 6.0),
                    12 => p.high_freq = v.clamp(8000.0, 20000.0),
                    _ => p.high_gain = v.clamp(-6.0, 6.0),
                }
            }
            _ if pedal_of_kind(self.kind()).is_some() => {
                let id = pedal_of_kind(self.kind()).unwrap();
                let Some(b) = stomp_params(id).get(i) else { return };
                let v = v.clamp(b.min, b.max);
                let AudioFx::Stomp { p, .. } = self else { return };
                if p.len() < stomp_params(id).len() {
                    p.resize(stomp_params(id).len(), 0.0);
                }
                if let Some(slot) = p.get_mut(i) {
                    *slot = v;
                }
            }
            _ => {}
        }
    }

    pub fn set_enabled(&mut self, on: bool) {
        match self {
            AudioFx::ChannelEq { enabled, .. }
            | AudioFx::LinearPhaseEq { enabled, .. }
            | AudioFx::MatchEq { enabled, .. }
            | AudioFx::SingleBandEq { enabled, .. }
            | AudioFx::VintageEq { enabled, .. }
            | AudioFx::Compressor { enabled, .. }
            | AudioFx::Limiter { enabled, .. }
            | AudioFx::AdaptiveLimiter { enabled, .. }
            | AudioFx::Multipressor { enabled, .. }
            | AudioFx::NoiseGate { enabled, .. }
            | AudioFx::Expander { enabled, .. }
            | AudioFx::Enveloper { enabled, .. }
            | AudioFx::DeEsser { enabled, .. }
            | AudioFx::LevelMeter { enabled, .. }
            | AudioFx::LoudnessMeter { enabled, .. }
            | AudioFx::MultiMeter { enabled, .. }
            | AudioFx::CorrelationMeter { enabled, .. }
            | AudioFx::BpmCounter { enabled, .. }
            | AudioFx::Tuner { enabled, .. }
            | AudioFx::Gain { enabled, .. }
            | AudioFx::Io { enabled, .. }
            | AudioFx::TestOscillator { enabled, .. }
            | AudioFx::DownMixer { enabled, .. }
            | AudioFx::TapeDelay { enabled, .. }
            | AudioFx::Echo { enabled, .. }
            | AudioFx::SampleDelay { enabled, .. }
            | AudioFx::StereoDelay { enabled, .. }
            | AudioFx::DelayDesigner { enabled, .. }
            | AudioFx::ChromaVerb { enabled, .. }
            | AudioFx::EnVerb { enabled, .. }
            | AudioFx::Quantec { enabled, .. }
            | AudioFx::SilverVerb { enabled, .. }
            | AudioFx::SpaceDesigner { enabled, .. }
            | AudioFx::Chorus { enabled, .. }
            | AudioFx::Ensemble { enabled, .. }
            | AudioFx::Flanger { enabled, .. }
            | AudioFx::Microphaser { enabled, .. }
            | AudioFx::ModulationDelay { enabled, .. }
            | AudioFx::Phaser { enabled, .. }
            | AudioFx::Ringshifter { enabled, .. }
            | AudioFx::RotorCabinet { enabled, .. }
            | AudioFx::ScannerVibrato { enabled, .. }
            | AudioFx::Spreader { enabled, .. }
            | AudioFx::Tremolo { enabled, .. }
            | AudioFx::PitchCorrection { enabled, .. }
            | AudioFx::PitchShifter { enabled, .. }
            | AudioFx::VocalTransformer { enabled, .. } => *enabled = on,
            | AudioFx::Bitcrusher { enabled, .. }
            | AudioFx::ChromaGlow { enabled, .. }
            | AudioFx::ClipDistortion { enabled, .. }
            | AudioFx::Distortion { enabled, .. }
            | AudioFx::Overdrive { enabled, .. }
            | AudioFx::Distortion2 { enabled, .. }
            | AudioFx::PhaseDistortion { enabled, .. }
            | AudioFx::Exciter { enabled, .. }
            | AudioFx::SubBass { enabled, .. } => *enabled = on,
            | AudioFx::AutoFilter { enabled, .. }
            | AudioFx::FuzzWah { enabled, .. }
            | AudioFx::SpectralGate { enabled, .. } => *enabled = on,
            | AudioFx::EvocFilterbank { enabled, .. }
            | AudioFx::EvocTrackOsc { enabled, .. } => *enabled = on,
            | AudioFx::BinauralPost { enabled, .. }
            | AudioFx::DirectionMixer { enabled, .. }
            | AudioFx::StereoSpread { enabled, .. }
            | AudioFx::LegacyAverb { enabled, .. }
            | AudioFx::LegacyBassAmp { enabled, .. }
            | AudioFx::LegacyDeEsser { enabled, .. }
            | AudioFx::LegacyDenoiser { enabled, .. }
            | AudioFx::LegacyDucker { enabled, .. }
            | AudioFx::LegacyDjEq { enabled, .. }
            | AudioFx::LegacyFatEq { enabled, .. }
            | AudioFx::LegacySingleEq { enabled, .. }
            | AudioFx::LegacySilverEq { enabled, .. }
            | AudioFx::LegacyGroove { enabled, .. }
            | AudioFx::LegacyGuitarAmp { enabled, .. }
            | AudioFx::LegacySpeech { enabled, .. } => *enabled = on,
            | AudioFx::AmpDesigner { enabled, .. }
            | AudioFx::BassAmpDesigner { enabled, .. }
            | AudioFx::Stomp { enabled, .. }
            | AudioFx::Pedalboard { enabled, .. }
            | AudioFx::PhatFx { enabled, .. }
            | AudioFx::RemixFx { enabled, .. }
            | AudioFx::StepFx { enabled, .. }
            | AudioFx::BeatBreaker { enabled, .. }
            | AudioFx::MasteringAssistant { enabled, .. } => *enabled = on,
        }
    }
    pub fn enabled(&self) -> bool {
        match self {
            AudioFx::ChannelEq { enabled, .. }
            | AudioFx::LinearPhaseEq { enabled, .. }
            | AudioFx::MatchEq { enabled, .. }
            | AudioFx::SingleBandEq { enabled, .. }
            | AudioFx::VintageEq { enabled, .. }
            | AudioFx::Compressor { enabled, .. }
            | AudioFx::Limiter { enabled, .. }
            | AudioFx::AdaptiveLimiter { enabled, .. }
            | AudioFx::Multipressor { enabled, .. }
            | AudioFx::NoiseGate { enabled, .. }
            | AudioFx::Expander { enabled, .. }
            | AudioFx::Enveloper { enabled, .. }
            | AudioFx::DeEsser { enabled, .. }
            | AudioFx::LevelMeter { enabled, .. }
            | AudioFx::LoudnessMeter { enabled, .. }
            | AudioFx::MultiMeter { enabled, .. }
            | AudioFx::CorrelationMeter { enabled, .. }
            | AudioFx::BpmCounter { enabled, .. }
            | AudioFx::Tuner { enabled, .. }
            | AudioFx::Gain { enabled, .. }
            | AudioFx::Io { enabled, .. }
            | AudioFx::TestOscillator { enabled, .. }
            | AudioFx::DownMixer { enabled, .. }
            | AudioFx::TapeDelay { enabled, .. }
            | AudioFx::Echo { enabled, .. }
            | AudioFx::SampleDelay { enabled, .. }
            | AudioFx::StereoDelay { enabled, .. }
            | AudioFx::DelayDesigner { enabled, .. }
            | AudioFx::ChromaVerb { enabled, .. }
            | AudioFx::EnVerb { enabled, .. }
            | AudioFx::Quantec { enabled, .. }
            | AudioFx::SilverVerb { enabled, .. }
            | AudioFx::SpaceDesigner { enabled, .. }
            | AudioFx::Chorus { enabled, .. }
            | AudioFx::Ensemble { enabled, .. }
            | AudioFx::Flanger { enabled, .. }
            | AudioFx::Microphaser { enabled, .. }
            | AudioFx::ModulationDelay { enabled, .. }
            | AudioFx::Phaser { enabled, .. }
            | AudioFx::Ringshifter { enabled, .. }
            | AudioFx::RotorCabinet { enabled, .. }
            | AudioFx::ScannerVibrato { enabled, .. }
            | AudioFx::Spreader { enabled, .. }
            | AudioFx::Tremolo { enabled, .. }
            | AudioFx::PitchCorrection { enabled, .. }
            | AudioFx::PitchShifter { enabled, .. }
            | AudioFx::VocalTransformer { enabled, .. } => *enabled,
            | AudioFx::Bitcrusher { enabled, .. }
            | AudioFx::ChromaGlow { enabled, .. }
            | AudioFx::ClipDistortion { enabled, .. }
            | AudioFx::Distortion { enabled, .. }
            | AudioFx::Overdrive { enabled, .. }
            | AudioFx::Distortion2 { enabled, .. }
            | AudioFx::PhaseDistortion { enabled, .. }
            | AudioFx::Exciter { enabled, .. }
            | AudioFx::SubBass { enabled, .. } => *enabled,
            | AudioFx::AutoFilter { enabled, .. }
            | AudioFx::FuzzWah { enabled, .. }
            | AudioFx::SpectralGate { enabled, .. } => *enabled,
            | AudioFx::EvocFilterbank { enabled, .. }
            | AudioFx::EvocTrackOsc { enabled, .. } => *enabled,
            | AudioFx::BinauralPost { enabled, .. }
            | AudioFx::DirectionMixer { enabled, .. }
            | AudioFx::StereoSpread { enabled, .. }
            | AudioFx::LegacyAverb { enabled, .. }
            | AudioFx::LegacyBassAmp { enabled, .. }
            | AudioFx::LegacyDeEsser { enabled, .. }
            | AudioFx::LegacyDenoiser { enabled, .. }
            | AudioFx::LegacyDucker { enabled, .. }
            | AudioFx::LegacyDjEq { enabled, .. }
            | AudioFx::LegacyFatEq { enabled, .. }
            | AudioFx::LegacySingleEq { enabled, .. }
            | AudioFx::LegacySilverEq { enabled, .. }
            | AudioFx::LegacyGroove { enabled, .. }
            | AudioFx::LegacyGuitarAmp { enabled, .. }
            | AudioFx::LegacySpeech { enabled, .. } => *enabled,
            | AudioFx::AmpDesigner { enabled, .. }
            | AudioFx::BassAmpDesigner { enabled, .. }
            | AudioFx::Stomp { enabled, .. }
            | AudioFx::Pedalboard { enabled, .. }
            | AudioFx::PhatFx { enabled, .. }
            | AudioFx::RemixFx { enabled, .. }
            | AudioFx::StepFx { enabled, .. }
            | AudioFx::BeatBreaker { enabled, .. }
            | AudioFx::MasteringAssistant { enabled, .. } => *enabled,
        }
    }

    /// È un misuratore (non altera il segnale se non per le letture).
    pub fn is_meter(&self) -> bool {
        (13..=18).contains(&self.kind())
    }

    /// Latenza introdotta (campioni), per la compensazione.
    pub fn latency(&self, sr: f32) -> u32 {
        match self {
            AudioFx::LinearPhaseEq { enabled, .. } if *enabled => LP_LATENCY as u32,
            AudioFx::VintageEq { enabled, linear_phase, .. } if *enabled && *linear_phase => LP_LATENCY as u32,
            AudioFx::MatchEq { enabled, match_on, phase, .. } if *enabled && *match_on && *phase == 1 => LP_LATENCY as u32,
            AudioFx::Limiter { enabled, lookahead_ms, .. } if *enabled => (*lookahead_ms * 0.001 * sr) as u32,
            AudioFx::AdaptiveLimiter { enabled, lookahead_ms, .. } if *enabled => (*lookahead_ms * 0.001 * sr) as u32,
            AudioFx::NoiseGate { enabled, lookahead_ms, .. } if *enabled => (*lookahead_ms * 0.001 * sr) as u32,
            AudioFx::Enveloper { enabled, lookahead_ms, .. } if *enabled => (*lookahead_ms * 0.001 * sr) as u32,
            AudioFx::Multipressor { enabled, lookahead_ms, .. } if *enabled => (*lookahead_ms * 0.001 * sr) as u32,
            AudioFx::Io { enabled, latency_ms, .. } if *enabled && *latency_ms > 0.0 => (*latency_ms * 0.001 * sr) as u32,
            _ => 0,
        }
    }
}

// ── Runtime: EQ ─────────────────────────────────────────────────────────────

/// Finestra e passo dell'EQ a fase lineare (latenza 512 campioni).
const LP_N: usize = 1024;
const LP_HOP: usize = 256;
const LP_LATENCY: usize = 512;

/// EQ a fase lineare: convoluzione FFT con kernel a fase lineare (OLA).
struct LpRun {
    eq: ChannelEq,
    fft: Fft,
    hz: Vec<f32>,
    ring_l: Vec<f32>,
    ring_r: Vec<f32>,
    wpos: usize,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    opos: usize,
    olen: usize,
    re: Vec<f32>,
    im: Vec<f32>,
    im2: Vec<f32>,
    re2: Vec<f32>,
    hz_prev: Vec<f32>,
    pending: usize,
}

impl LpRun {
    fn new() -> Self {
        LpRun {
            eq: ChannelEq::default(),
            fft: Fft::new(LP_N),
            hz: vec![1.0; LP_N],
            ring_l: vec![0.0; LP_N],
            ring_r: vec![0.0; LP_N],
            wpos: 0,
            out_l: vec![0.0; LP_HOP * 2],
            out_r: vec![0.0; LP_HOP * 2],
            opos: 0,
            olen: 0,
            re: vec![0.0; LP_N],
            im: vec![0.0; LP_N],
            im2: vec![0.0; LP_N],
            re2: vec![0.0; LP_N],
            hz_prev: vec![1.0; LP_N],
            pending: 0,
        }
    }

    fn reset(&mut self) {
        self.ring_l.fill(0.0);
        self.ring_r.fill(0.0);
        self.out_l.fill(0.0);
        self.out_r.fill(0.0);
        self.wpos = 0;
        self.opos = 0;
        self.olen = 0;
        self.pending = 0;
    }

    /// Risposta desiderata per ogni bin (modulo, simmetrico).
    fn design(&mut self, eq: &ChannelEq, sr: f32) {
        self.eq = eq.clone();
        for k in 0..=LP_N / 2 {
            let f = (k as f32 * sr / LP_N as f32).max(1.0);
            let mut db = 0.0f32;
            for b in &eq.bands {
                if !b.on {
                    continue;
                }
                for c in crate::chaneq::band_coeffs(b, sr) {
                    db += c.mag_db(f, sr);
                }
            }
            let g = db_to_lin(db);
            self.hz[k] = g;
            if k > 0 && k < LP_N / 2 {
                self.hz[LP_N - k] = g;
            }
        }
    }

    fn process(&mut self, l: &mut [f32], r: &mut [f32], eq: &ChannelEq, sr: f32) {
        if *eq != self.eq {
            self.design(eq, sr);
        }
        // Ingresso e uscita campione per campione: la latenza resta
        // LP_LATENCY qualunque sia la dimensione del blocco (prima, con
        // blocchi > 256, la FIFO d'uscita traboccava: salti e dropout).
        for i in 0..l.len().min(r.len()) {
            self.ring_l[self.wpos] = l[i];
            self.ring_r[self.wpos] = r[i];
            self.wpos = (self.wpos + 1) % LP_N;
            self.pending += 1;
            if self.pending >= LP_HOP {
                self.pending -= LP_HOP;
                self.hop(sr);
            }
            if self.olen > 0 {
                l[i] = self.out_l[self.opos];
                r[i] = self.out_r[self.opos];
                self.opos = (self.opos + 1) % (LP_HOP * 2);
                self.olen -= 1;
            } else {
                l[i] = 0.0;
                r[i] = 0.0;
            }
        }
    }

    /// Un passo di 256 campioni: FFT della finestra, moltiplicazione, IFFT;
    /// la parte valida (768…1023) va nella FIFO d'uscita.
    fn hop(&mut self, _sr: f32) {
        let start = (self.wpos + LP_N - LP_HOP) % LP_N;
        // Kernel cambiato: l'hop si calcola con il vecchio e il nuovo e si
        // dissolve tra i due sui 256 campioni (lo scambio secco faceva un clic).
        let changed = self.hz_prev != self.hz;
        for ch in 0..2 {
            let ring = if ch == 0 { &self.ring_l } else { &self.ring_r };
            for i in 0..LP_N {
                self.re[i] = ring[(start + i) % LP_N];
                self.im[i] = 0.0;
            }
            self.fft.forward(&mut self.re, &mut self.im);
            if changed {
                self.re2.copy_from_slice(&self.re);
                self.im2.copy_from_slice(&self.im);
                Self::apply(&self.hz_prev, &mut self.re2, &mut self.im2);
                self.fft.inverse(&mut self.re2, &mut self.im2);
            }
            Self::apply(&self.hz, &mut self.re, &mut self.im);
            self.fft.inverse(&mut self.re, &mut self.im);
            let out = if ch == 0 { &mut self.out_l } else { &mut self.out_r };
            for j in 0..LP_HOP {
                // Campione j emesso j passi dopo: ritardo totale LP_LATENCY (512),
                // il minimo con kernel di ±256 campioni e hop di 256.
                let k = (LP_N - 1 + j) % LP_N;
                let mut y = self.re[k];
                if changed {
                    let g = (j as f32 + 0.5) / LP_HOP as f32;
                    y = self.re2[k] * (1.0 - g) + y * g;
                }
                out[(self.opos + self.olen + j) % (LP_HOP * 2)] = y;
            }
        }
        if changed {
            self.hz_prev.copy_from_slice(&self.hz);
        }
        self.olen = (self.olen + LP_HOP).min(LP_HOP * 2);
    }

    /// Moltiplica lo spettro per |H|·e^(−iπk/2) (shift causale di 256 campioni).
    fn apply(hz: &[f32], re: &mut [f32], im: &mut [f32]) {
        for k in 0..LP_N {
            let g = hz[k];
            let (c, s) = ROT[k & 3];
            let (wre, wim) = (re[k], im[k]);
            re[k] = g * (wre * c - wim * s);
            im[k] = g * (wre * s + wim * c);
        }
    }
}

/// Rotazione causale e^(−iπk/2) per k mod 4: (cos, sin).
const ROT: [(f32, f32); 4] = [(1.0, 0.0), (0.0, -1.0), (-1.0, 0.0), (0.0, 1.0)];

// ── Runtime: FxEffState ─────────────────────────────────────────────────────

/// Indice di traccia riservato allo Stereo Out nelle letture condivise.
pub const TI_MASTER: usize = 63;

/// Linea di ritardo interleaved L/R (anticipo di Limiter, Noise Gate, Adaptive Limiter).
struct Delay2 {
    buf: Vec<f32>,
    wpos: usize,
}

impl Delay2 {
    fn new() -> Self {
        Delay2 { buf: Vec::new(), wpos: 0 }
    }
    /// Imposta la lunghezza (campioni); se cambia, si svuota.
    fn set_len(&mut self, len: usize) {
        let n = len.max(1) * 2;
        if self.buf.len() != n {
            self.buf = vec![0.0; n];
            self.wpos = 0;
        }
    }
    /// Inserisce e restituisce il campione più vecchio (o l'ingresso se vuota).
    #[inline]
    fn push(&mut self, l: f32, r: f32) -> (f32, f32) {
        if self.buf.is_empty() {
            return (l, r);
        }
        let n = self.buf.len() / 2;
        let i = self.wpos * 2;
        let out = (self.buf[i], self.buf[i + 1]);
        self.buf[i] = l;
        self.buf[i + 1] = r;
        self.wpos = (self.wpos + 1) % n;
        out
    }
}

/// Vero se la chiave è cambiata (ricostruzione dei filtri solo al cambiamento).
fn key_changed(k: &mut Vec<f32>, now: &[f32]) -> bool {
    if k.len() != now.len() || k.iter().zip(now).any(|(a, b)| (a - b).abs() > 1e-6) {
        *k = now.to_vec();
        true
    } else {
        false
    }
}

/// Compressore: sette circuiti con rilevatore e ballistics diversi (manuale Effects,
/// «Compressor main/output/side chain parameters»).
struct CompRun {
    /// Potenze lisciate L/R per il rilevatore RMS.
    pw: [f32; 2],
    /// Livello del rilevatore (dominio lineare: Vintage VCA/FET/Opto, Studio FET).
    det: f32,
    sc: [BqChain; 2],
    auto: f32,
    key: Vec<f32>,
    /// Riduzione lisciata nel dominio dB (Platinum, Studio VCA, Classic VCA).
    gdb: f32,
    /// Media lenta della riduzione (Auto Release: rilascio dipendente dal programma).
    slow: f32,
    /// Livello d'uscita del campione precedente (retroazione dello Studio FET).
    fb: f32,
    /// Guadagno del limitatore integrato.
    lim_g: f32,
}

/// Letture dal vivo del Compressor: picchi d'ingresso (dopo Input Gain) e d'uscita, in dB.
/// Riusano le parole «hold» e «peak» dello slot, libere per questo effetto.
pub const R_COMP_IN_L: usize = R_HOLD_L;
pub const R_COMP_IN_R: usize = R_HOLD_R;
pub const R_COMP_OUT_L: usize = R_PEAK_L;
pub const R_COMP_OUT_R: usize = R_PEAK_R;

/// Ampiezza del gomito in dB per il Knee di Logic (0 = duro, 1 = 20 dB morbido).
pub const COMP_KNEE_DB: f32 = 20.0;

/// Riduzione statica (dB) per un livello oltre soglia `over`, con gomito `knee` dB.
fn comp_gr(over: f32, slope: f32, knee: f32) -> f32 {
    if knee <= 0.01 {
        if over > 0.0 { over * slope } else { 0.0 }
    } else if over <= -knee / 2.0 {
        0.0
    } else if over < knee / 2.0 {
        slope * (over + knee / 2.0) * (over + knee / 2.0) / (2.0 * knee)
    } else {
        over * slope
    }
}

/// Distorsione d'uscita del Compressor (manuale: «clipping above 0 dB»).
/// 1 Soft: arrotonda avvicinandosi a 0 dB e abbassa il livello; 2 Hard: transistor, taglio
/// brusco sopra 0 dB con un breve ginocchio; 3 Clip: taglio netto a 0 dB.
pub fn comp_distort(kind: u8, x: f32) -> f32 {
    match kind {
        1 => x.tanh(),
        2 => {
            let a = x.abs();
            let y = if a <= 0.9 { a } else { 0.9 + 0.1 * ((a - 0.9) / 0.1).tanh() };
            y.min(1.0).copysign(x)
        }
        3 => x.clamp(-1.0, 1.0),
        _ => x,
    }
}

impl CompRun {
    fn new() -> Self {
        CompRun { pw: [0.0; 2], det: 0.0, sc: [BqChain::default(), BqChain::default()], auto: 0.0, key: Vec::new(), gdb: 0.0, slow: 0.0, fb: 0.0, lim_g: 1.0 }
    }
    fn process(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32, key: Option<(&[f32], &[f32])>) {
        let AudioFx::Compressor {
            mode, threshold_db, ratio, attack_ms, release_ms, knee, mix, sidechain_hp, auto_gain, makeup_db,
            input_gain_db, auto_release, sc_type, sc_q, sc_gain_db, sc_state, limiter_on, limiter_threshold_db,
            distortion, output_gain_db, peak_rms, sc_detect, ..
        } = f
        else {
            return;
        };
        let (mode, thr, ratio, atk, rel) = (*mode, *threshold_db, ratio.max(1.0), *attack_ms, release_ms.max(1.0));
        let (mix, mk, auto_rel, lim_on, dist) = (mix.clamp(0.0, 1.0), *makeup_db, *auto_release, *limiter_on, *distortion);
        let slope = 1.0 - 1.0 / ratio;
        let (sc_f, sc_type, sc_q, sc_gain) = (*sidechain_hp, *sc_type, sc_q.max(0.1), *sc_gain_db);
        if key_changed(&mut self.key, &[sc_f, sr, sc_type as f32, sc_q, sc_gain]) {
            let co = vec![match sc_type {
                0 => rbj(0, sc_f, 0.0, sc_q, sr),
                1 => rbj(2, sc_f, 0.0, sc_q, sr),
                2 => rbj(1, sc_f, 0.0, sc_q, sr),
                3 => rbj(3, sc_f, sc_gain, sc_q, sr),
                _ => rbj(4, sc_f, sc_gain, sc_q, sr),
            }];
            self.sc[0].set(co.clone());
            self.sc[1].set(co);
        }
        // Parametri che Logic non mostra in un circuito non agiscono su quel circuito
        // (audit: Studio VCA/FET senza Knee; Classic VCA senza Knee, Attack e Release).
        let knee = match mode {
            4 | 5 | 6 => 0.0,
            3 => knee.clamp(0.0, 1.0) * COMP_KNEE_DB * 0.25, // Vintage VCA: gomito stretto
            _ => knee.clamp(0.0, 1.0) * COMP_KNEE_DB,
        };
        // Carattere dei circuiti (manuale: FET rapidi e «crunchy», VCA puliti, Opto con
        // rilascio non lineare, Platinum pulito e rapido).
        let a_ms = match mode {
            1 => atk.max(0.02).min(atk * 0.15), // Vintage FET: attacco rapidissimo
            5 => atk * 0.3,                     // Studio FET: rapido, in retroazione
            2 => atk * 1.5,                     // Vintage Opto: attacco lento
            6 => 15.0,                          // Classic VCA: attacco fisso
            4 => atk * 0.5,                     // Studio VCA: più rapido del Platinum
            _ => atk,
        };
        let ca = 1.0 - (-1.0 / (a_ms.max(0.02) * 0.001 * sr)).exp();
        let c_slow = 1.0 - (-1.0 / (0.3 * sr)).exp();
        // Rilevatore RMS: media della potenza su ~10 ms.
        let c_rms = 1.0 - (-1.0 / (0.010 * sr)).exp();
        let rel_dbs = 120.0 / sr;
        let comp_db = (-thr * slope).max(0.0);
        let auto_t = match *auto_gain as u8 {
            1 => comp_db,
            2 => (comp_db - 12.0).max(0.0),
            _ => 0.0,
        };
        let cauto = 1.0 - (-1.0 / (0.15 * sr)).exp();
        let ing = db_to_lin(*input_gain_db);
        let outg = db_to_lin(*output_gain_db);
        let lim_t = db_to_lin(*limiter_threshold_db).max(1e-6);
        let c_lim = 1.0 - (-1.0 / (0.050 * sr)).exp();
        // Logic 13 (Compressor_circuiti.json): Peak/RMS esiste solo in Platinum Digital; gli altri
        // circuiti rilevano sempre in RMS (il valore memorizzato resta quello scelto).
        let (rms, sum) = (*peak_rms == 1 || mode != 0, *sc_detect == 1);
        let mut gr_max = 0.0f32;
        let (mut pil, mut pir, mut pol, mut por) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for i in 0..l.len() {
            let (xl, xr) = (l[i] * ing, r[i] * ing);
            pil = pil.max(xl.abs());
            pir = pir.max(xr.abs());
            // Catena laterale: chiave esterna o ingresso della traccia («normal-ed»).
            let (kl, kr) = match key {
                Some((kl, kr)) => (kl[i], kr[i]),
                None => (xl, xr),
            };
            // State: Off = nessun filtro; Listen = si ascolta la catena filtrata; On = filtro attivo.
            let (dl, dr) = if *sc_state == 0 { (kl, kr) } else { (self.sc[0].process(kl), self.sc[1].process(kr)) };
            if *sc_state == 1 {
                l[i] = dl;
                r[i] = dr;
                pol = pol.max(dl.abs());
                por = por.max(dr.abs());
                continue;
            }
            // Detection: Max (canale più forte) o Sum (livello combinato); Peak o RMS.
            let lv = if rms {
                self.pw[0] += (dl * dl - self.pw[0]) * c_rms;
                self.pw[1] += (dr * dr - self.pw[1]) * c_rms;
                if sum { ((self.pw[0] + self.pw[1]) * 0.5).sqrt() } else { self.pw[0].max(self.pw[1]).sqrt() }
            } else if sum {
                (dl.abs() + dr.abs()) * 0.5
            } else {
                dl.abs().max(dr.abs())
            };
            // Rilascio: fisso o, con Auto Release, dipendente dal programma (più lungo quando
            // la riduzione dura, breve sui transitori isolati). L'Opto lo è sempre.
            // Classic VCA: Release e Auto Release disattivati (Auto Release fisso «On»): rilascio
            // dipendente dal programma su una base fissa di 100 ms (scelta di Sonora).
            let rel_eff = if mode == 6 {
                100.0 * (0.4 + 0.6 * (self.slow / 6.0).min(2.0))
            } else if auto_rel || mode == 2 {
                rel * (0.4 + 0.6 * (self.slow / 6.0).min(2.0))
            } else {
                rel
            };
            let cr = 1.0 - (-1.0 / (rel_eff.max(1.0) * 0.001 * sr)).exp();
            let gr = match mode {
                0 | 4 => {
                    // Platinum Digital, Studio VCA: ballistics nel dominio dB (puliti e precisi).
                    let t = comp_gr(lin_to_db(lv) - thr, slope, knee);
                    let c = if t > self.gdb { ca } else { cr };
                    self.gdb += (t - self.gdb) * c;
                    self.gdb
                }
                5 => {
                    // Studio FET: retroazione, il rilevatore ascolta l'uscita del campione prima.
                    let src = if key.is_some() || *sc_state == 2 { lv } else { self.fb };
                    let c = if src > self.det { ca } else { cr };
                    self.det += (src - self.det) * c;
                    comp_gr(lin_to_db(self.det) - thr, slope, knee) * 1.5
                }
                6 => {
                    // Classic VCA: attacco fisso, rilascio a velocità costante (120 dB/s).
                    let t = comp_gr(lin_to_db(lv) - thr, slope, knee);
                    if t > self.gdb {
                        self.gdb += (t - self.gdb) * ca;
                    } else {
                        self.gdb = (self.gdb - rel_dbs).max(t);
                    }
                    self.gdb
                }
                _ => {
                    // Vintage VCA / FET / Opto: rilevatore nel dominio lineare.
                    let c = if lv > self.det { ca } else { cr };
                    self.det += (lv - self.det) * c;
                    comp_gr(lin_to_db(self.det) - thr, slope, knee)
                }
            };
            self.slow += (gr - self.slow) * c_slow;
            gr_max = gr_max.max(gr);
            self.auto += (auto_t - self.auto) * cauto;
            let g = db_to_lin(mk + self.auto - gr);
            let mut yl = xl * (1.0 - mix) + xl * g * mix;
            let mut yr = xr * (1.0 - mix) + xr * g * mix;
            if mode == 5 {
                self.fb = (yl.abs().max(yr.abs())) / db_to_lin(mk + self.auto).max(1e-6);
            }
            if mode == 1 {
                // Vintage FET: colore «crunchy» sui transitori, crescente con la riduzione.
                let d = 1.0 + (gr / 12.0).min(1.0);
                yl = (yl * d).tanh() / d;
                yr = (yr * d).tanh() / d;
            }
            yl *= outg;
            yr *= outg;
            if lim_on {
                // Limitatore: attacco istantaneo, rilascio 50 ms; l'uscita non supera la soglia.
                let pk = yl.abs().max(yr.abs());
                let need = if pk > lim_t { lim_t / pk } else { 1.0 };
                self.lim_g = (self.lim_g + (1.0 - self.lim_g) * c_lim).min(need);
                yl *= self.lim_g;
                yr *= self.lim_g;
            }
            yl = comp_distort(dist, yl);
            yr = comp_distort(dist, yr);
            pol = pol.max(yl.abs());
            por = por.max(yr.abs());
            l[i] = yl;
            r[i] = yr;
        }
        wr(ti, si, R_GR, gr_max);
        wr(ti, si, R_COMP_IN_L, lin_to_db(pil));
        wr(ti, si, R_COMP_IN_R, lin_to_db(pir));
        wr(ti, si, R_COMP_OUT_L, lin_to_db(pol));
        wr(ti, si, R_COMP_OUT_R, lin_to_db(por));
    }
}

/// Limiter: anticipo, attacco istantaneo (coperto dall'anticipo), gomito morbido,
/// modalità Legacy/Precision, True Peak, livello di uscita.
struct LimRun {
    dl: Delay2,
    g: f32,
    pl: f32,
    pr: f32,
    key: Vec<f32>,
}

impl LimRun {
    fn new() -> Self {
        LimRun { dl: Delay2::new(), g: 1.0, pl: 0.0, pr: 0.0, key: Vec::new() }
    }
    fn process(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
        let (ceil, gain, look, rel, soft, out_db, mode, true_peak) = match f {
            AudioFx::Limiter { ceiling_db, gain_db, lookahead_ms, release_ms, soft, output_db, mode, true_peak, .. } => {
                (*ceiling_db, *gain_db, *lookahead_ms, *release_ms, soft.clamp(0.0, 1.0), *output_db, *mode, *true_peak)
            }
            _ => return,
        };
        let dlen = (look.max(0.1) * 0.001 * sr) as usize;
        if key_changed(&mut self.key, &[dlen as f32]) {
            self.dl.set_len(dlen);
        }
        let gl = db_to_lin(gain);
        // Precision: limitazione dura; Legacy: gomito regolabile.
        let knee = if mode == 1 { 0.0 } else { soft * 6.0 };
        let rel = if mode == 1 { rel * 0.5 } else { rel };
        let cr = 1.0 - (-1.0 / (rel.max(1.0) * 0.001 * sr)).exp();
        let outg = db_to_lin(out_db);
        let mut gr_max = 0.0f32;
        for i in 0..l.len() {
            let (yl, yr) = self.dl.push(l[i] * gl, r[i] * gl);
            let mut peak = yl.abs().max(yr.abs());
            if true_peak {
                // Stima del picco inter-campione con interpolazione lineare a metà campione.
                let tl = (yl + self.pl).abs() * 0.5;
                let tr = (yr + self.pr).abs() * 0.5;
                peak = peak.max(tl).max(tr);
            }
            self.pl = yl;
            self.pr = yr;
            let over = lin_to_db(peak) - ceil;
            let gr = if knee <= 0.01 {
                over.max(0.0)
            } else if over <= -knee / 2.0 {
                0.0
            } else if over < knee / 2.0 {
                (over + knee / 2.0) * (over + knee / 2.0) / (2.0 * knee)
            } else {
                over
            };
            gr_max = gr_max.max(gr);
            let g_t = db_to_lin(-gr);
            if g_t < self.g {
                self.g = g_t;
            } else {
                self.g += (g_t - self.g) * cr;
            }
            l[i] = yl * self.g * outg;
            r[i] = yr * self.g * outg;
        }
        wr(ti, si, R_GR, gr_max);
    }
}

/// Adaptive Limiter: saturazione morbida, rilascio adattivo, anticipo, rimozione DC, True Peak.
struct AdaptRun {
    dl: Delay2,
    g: f32,
    dens: f32,
    /// Stato del filtro che rimuove la continua: [ingresso precedente, uscita precedente] per canale.
    dc: [[f32; 2]; 2],
    pl: f32,
    pr: f32,
    key: Vec<f32>,
}

impl AdaptRun {
    fn new() -> Self {
        AdaptRun { dl: Delay2::new(), g: 1.0, dens: 0.0, dc: [[0.0; 2]; 2], pl: 0.0, pr: 0.0, key: Vec::new() }
    }
    fn process(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
        let (ceil, drive, look, remove_dc, true_peak) = match f {
            AudioFx::AdaptiveLimiter { ceiling_db, drive_db, lookahead_ms, remove_dc, true_peak, .. } => {
                (*ceiling_db, *drive_db, *lookahead_ms, *remove_dc, *true_peak)
            }
            _ => return,
        };
        let dlen = (look.max(0.1) * 0.001 * sr) as usize;
        if key_changed(&mut self.key, &[dlen as f32]) {
            self.dl.set_len(dlen);
        }
        let gl = db_to_lin(drive);
        let rdc = 0.999;
        let mut gr_max = 0.0f32;
        for i in 0..l.len() {
            let mut xl = l[i] * gl;
            let mut xr = r[i] * gl;
            if remove_dc {
                let yl = xl - self.dc[0][0] + rdc * self.dc[0][1];
                let yr = xr - self.dc[1][0] + rdc * self.dc[1][1];
                self.dc[0] = [xl, yl];
                self.dc[1] = [xr, yr];
                xl = yl;
                xr = yr;
            }
            // Saturazione morbida (carattere analogico).
            xl = (xl * 1.3).tanh() / 1.3;
            xr = (xr * 1.3).tanh() / 1.3;
            let (yl, yr) = self.dl.push(xl, xr);
            let mut peak = yl.abs().max(yr.abs());
            if true_peak {
                peak = peak.max((yl + self.pl).abs() * 0.5).max((yr + self.pr).abs() * 0.5);
            }
            self.pl = yl;
            self.pr = yr;
            let over = (lin_to_db(peak) - ceil).max(0.0);
            gr_max = gr_max.max(over);
            // Rilascio adattivo: con i picchi ravvicinati torna prima verso l'alto.
            self.dens += (if over > 0.0 { 1.0 } else { 0.0 } - self.dens) * 1e-4;
            let rel_ms = 100.0 * (1.0 + 2.0 * (1.0 - self.dens.min(1.0)));
            let cr = 1.0 - (-1.0 / (rel_ms * 0.001 * sr)).exp();
            let g_t = db_to_lin(-over);
            if g_t < self.g {
                self.g = g_t;
            } else {
                self.g += (g_t - self.g) * cr;
            }
            l[i] = yl * self.g;
            r[i] = yr * self.g;
        }
        wr(ti, si, R_GR, gr_max);
    }
}

/// Multipressor: quattro bande con incroci Linkwitz-Riley del 4° ordine.
struct MultiRun {
    /// [incrocio][0=lp, 1=hp][canale], due sezioni a cascata ciascuno.
    f: [[[BqChain; 2]; 2]; 3],
    env: [f32; 4],
    g: [f32; 4],
    dl: [Delay2; 4],
    auto: f32,
    key: Vec<f32>,
}

impl MultiRun {
    fn new() -> Self {
        MultiRun {
            f: std::array::from_fn(|_| std::array::from_fn(|_| [BqChain::default(), BqChain::default()])),
            env: [0.0; 4],
            g: [0.0; 4],
            dl: std::array::from_fn(|_| Delay2::new()),
            auto: 0.0,
            key: Vec::new(),
        }
    }
    fn process(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], fx: &AudioFx, sr: f32) {
        let (xover, bands, trim, auto_on, look) = match fx {
            AudioFx::Multipressor { crossover, bands, trim_db, auto_gain, lookahead_ms, .. } => {
                (*crossover, bands, *trim_db, *auto_gain, *lookahead_ms)
            }
            _ => return,
        };
        if key_changed(&mut self.key, &[xover[0], xover[1], xover[2], sr]) {
            for (k, x) in xover.iter().enumerate() {
                for c in 0..2 {
                    self.f[k][0][c].set(vec![rbj(0, *x, 0.0, 0.7071, sr), rbj(0, *x, 0.0, 0.7071, sr)]);
                    self.f[k][1][c].set(vec![rbj(1, *x, 0.0, 0.7071, sr), rbj(1, *x, 0.0, 0.7071, sr)]);
                }
            }
        }
        let dlen = (look.max(0.0) * 0.001 * sr) as usize;
        for d in self.dl.iter_mut() {
            d.set_len(dlen);
        }
        let solo_any = bands.iter().any(|b| b.solo && b.enabled && !b.bypass);
        let t = db_to_lin(trim);
        let cauto = 1.0 - (-1.0 / (0.15 * sr)).exp();
        let mut gr_max = 0.0f32;
        for i in 0..l.len() {
            let hp1l = self.f[0][1][0].process(l[i]);
            let hp1r = self.f[0][1][1].process(r[i]);
            let hp2l = self.f[1][1][0].process(hp1l);
            let hp2r = self.f[1][1][1].process(hp1r);
            let hp3l = self.f[2][1][0].process(hp2l);
            let hp3r = self.f[2][1][1].process(hp2r);
            let lp1l = self.f[0][0][0].process(l[i]);
            let lp1r = self.f[0][0][1].process(r[i]);
            let lp2l = self.f[1][0][0].process(hp1l);
            let lp2r = self.f[1][0][1].process(hp1r);
            let lp3l = self.f[2][0][0].process(hp2l);
            let lp3r = self.f[2][0][1].process(hp2r);
            let sig = [[lp1l, lp2l, lp3l, hp3l], [lp1r, lp2r, lp3r, hp3r]];
            let mut ol = 0.0;
            let mut orr = 0.0;
            let mut band_out = [0.0f32; 4];
            let mut band_out_r = [0.0f32; 4];
            for (b, k) in bands.iter().zip(0usize..4) {
                // Ritardo per il lookahead: il rilevatore lavora sul segnale non ritardato.
                let (dl, dr) = self.dl[k].push(sig[0][k], sig[1][k]);
                let peak = sig[0][k].abs().max(sig[1][k].abs());
                let rms = b.detector_ms > 1.0;
                let x = if rms { peak * peak } else { peak };
                let ca = 1.0 - (-1.0 / (b.attack_ms.max(0.1) * 0.001 * sr)).exp();
                let cr = 1.0 - (-1.0 / (b.release_ms.max(1.0) * 0.001 * sr)).exp();
                let cd = 1.0 - (-1.0 / (b.detector_ms.max(0.1) * 0.001 * sr)).exp();
                let c = if x > self.env[k] { cd.max(ca) } else { cd.min(cr) };
                self.env[k] += (x - self.env[k]) * c;
                let det = lin_to_db(if rms { self.env[k].max(0.0).sqrt() } else { self.env[k] });
                let comp = if det > b.thr_db {
                    -(det - b.thr_db) * (1.0 - 1.0 / b.ratio.max(1.0))
                } else {
                    0.0
                };
                let exp = if b.exp_on && det < b.exp_thr_db {
                    -((b.exp_thr_db - det) * (1.0 - 1.0 / b.exp_ratio.max(1.0))).min(b.exp_reduction_db)
                } else {
                    0.0
                };
                let target = comp + exp;
                let cg = if target > self.g[k] { ca } else { cr };
                self.g[k] += (target - self.g[k]) * cg;
                gr_max = gr_max.max(-self.g[k]);
                let gg = db_to_lin(self.g[k] + b.out_db);
                if solo_any && !b.solo {
                    // Solo attivo su un'altra banda: questa banda è esclusa dal mix.
                    band_out[k] = 0.0;
                    band_out_r[k] = 0.0;
                } else if !b.enabled || b.bypass {
                    // Dinamica spenta o bypass: la banda passa invariata (senza make-up).
                    band_out[k] = dl;
                    band_out_r[k] = dr;
                } else {
                    band_out[k] = dl * gg;
                    band_out_r[k] = dr * gg;
                }
                ol += band_out[k];
                orr += band_out_r[k];
            }
            // Auto Gain: compensa la riduzione media delle bande attive.
            let auto_t = if auto_on { gr_max.min(12.0) } else { 0.0 };
            self.auto += (auto_t - self.auto) * cauto;
            let ag = db_to_lin(self.auto);
            l[i] = ol * t * ag;
            r[i] = orr * t * ag;
        }
        wr(ti, si, R_GR, gr_max);
    }
}

/// Noise Gate / Ducker: isteresi, mantenimento, anticipo, filtri sidechain, Monitor.
struct GateRun {
    dl: Delay2,
    /// Passa-alto (Low Cutoff) e passa-basso (High Cutoff) del sidechain.
    hp: [BqChain; 2],
    lp: [BqChain; 2],
    det: f32,
    g: f32,
    hold: u32,
    open: bool,
    key: Vec<f32>,
}

impl GateRun {
    fn new() -> Self {
        GateRun {
            dl: Delay2::new(),
            hp: [BqChain::default(), BqChain::default()],
            lp: [BqChain::default(), BqChain::default()],
            det: 0.0,
            g: 0.0,
            hold: 0,
            open: false,
            key: Vec::new(),
        }
    }
    fn process(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32, key: Option<(&[f32], &[f32])>) {
        let (thr, red, atk, hold, rel, hyst, look, mode, charac, monitor, filt_on, hi, lo) = match f {
            AudioFx::NoiseGate {
                threshold_db, reduction_db, attack_ms, hold_ms, release_ms, hysteresis_db, lookahead_ms,
                mode, characteristics, monitor, filter_on, sc_high_hz, sc_low_hz, ..
            } => (
                *threshold_db, *reduction_db, *attack_ms, *hold_ms, *release_ms, *hysteresis_db,
                *lookahead_ms, *mode, *characteristics, *monitor, *filter_on, *sc_high_hz, *sc_low_hz,
            ),
            _ => return,
        };
        let dlen = (look.max(0.0) * 0.001 * sr) as usize;
        if key_changed(&mut self.key, &[dlen as f32, filt_on as u8 as f32, hi, lo, charac as f32, sr]) {
            self.dl.set_len(dlen);
            for c in 0..2 {
                self.hp[c].set(if filt_on { vec![rbj(1, lo, 0.0, 0.707, sr)] } else { Vec::new() });
                self.lp[c].set(if filt_on { vec![rbj(0, hi, 0.0, 0.707, sr)] } else { Vec::new() });
            }
        }
        let ca = 1.0 - (-1.0 / (atk.max(0.05) * 0.001 * sr)).exp();
        let cr = 1.0 - (-1.0 / (rel.max(1.0) * 0.001 * sr)).exp();
        let cd = 1.0 - (-1.0 / (0.5 * 0.001 * sr)).exp();
        let hold_n = (hold * 0.001 * sr) as u32;
        let g_floor = db_to_lin(red);
        for i in 0..l.len() {
            let (xl, xr) = (l[i], r[i]);
            // Sidechain esterno: il rilevatore (e il Monitor) usano la chiave.
            let (kl, kr) = match key {
                Some((kl, kr)) => (kl[i], kr[i]),
                None => (xl, xr),
            };
            let (mut sl, mut sr) = (kl, kr);
            if filt_on {
                sl = self.lp[0].process(self.hp[0].process(sl));
                sr = self.lp[1].process(self.hp[1].process(sr));
            }
            if charac == 1 {
                // Band Reject: il rilevatore guarda ciò che resta fuori dalla banda.
                sl = kl - sl;
                sr = kr - sr;
            }
            if monitor {
                // Monitor: si ascolta il segnale del sidechain (con i tagli attivi).
                l[i] = sl;
                r[i] = sr;
                continue;
            }
            let peak = sl.abs().max(sr.abs());
            let c = if peak > self.det { cd } else { cr };
            self.det += (peak - self.det) * c;
            let det_db = lin_to_db(self.det);
            if !self.open && det_db > thr {
                self.open = true;
                self.hold = hold_n;
            } else if self.open && det_db < thr - hyst.max(0.0) {
                if self.hold == 0 {
                    self.open = false;
                } else {
                    self.hold -= 1;
                }
            } else if self.open {
                self.hold = hold_n;
            }
            let g_t = if mode == 1 {
                // Ducker: riduce (o aumenta) quando il segnale supera la soglia.
                if self.open { g_floor } else { 1.0 }
            } else if self.open {
                1.0
            } else {
                g_floor
            };
            let c2 = if g_t > self.g { ca } else { cr };
            self.g += (g_t - self.g) * c2;
            let (yl, yr) = self.dl.push(xl, xr);
            l[i] = yl * self.g;
            r[i] = yr * self.g;
        }
        wr(ti, si, R_GR, (-lin_to_db(self.g)).max(0.0));
    }
}

/// Expander verso l'alto (come Logic): ratio 1:1…0.5:1, Gain, Auto Gain, Knee, Clip.
struct ExpRun {
    det: f32,
    auto: f32,
    g: f32,
}

impl ExpRun {
    fn new() -> Self {
        ExpRun { det: 0.0, auto: 0.0, g: 1.0 }
    }
    fn process(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32, key: Option<(&[f32], &[f32])>) {
        let (thr, ratio, gain_db, auto_on, knee, atk, rel, clip, det_mode) = match f {
            AudioFx::Expander { threshold_db, ratio, gain_db, auto_gain, knee_db, attack_ms, release_ms, clip, detector, .. } => {
                (*threshold_db, ratio.clamp(0.5, 1.0), *gain_db, *auto_gain, knee_db.max(0.0), *attack_ms, *release_ms, *clip, *detector)
            }
            _ => return,
        };
        let ca = 1.0 - (-1.0 / (atk.max(0.1) * 0.001 * sr)).exp();
        let cr = 1.0 - (-1.0 / (rel.max(1.0) * 0.001 * sr)).exp();
        let cauto = 1.0 - (-1.0 / (0.15 * sr)).exp();
        // ratio 0.5 = 2:1 verso l'alto; ratio 1 = nessuna espansione.
        let slope = 1.0 / ratio - 1.0;
        let mut exp_max = 0.0f32;
        for i in 0..l.len() {
            // Sidechain esterno: il rilevatore dell'espansione guarda la chiave.
            let peak = match key {
                Some((kl, kr)) => kl[i].abs().max(kr[i].abs()),
                None => l[i].abs().max(r[i].abs()),
            };
            let x = if det_mode == 1 { peak * peak } else { peak };
            let c = if x > self.det { ca } else { cr };
            self.det += (x - self.det) * c;
            let level = if det_mode == 1 { self.det.max(0.0).sqrt() } else { self.det };
            let over = lin_to_db(level) - thr;
            let exp = if knee <= 0.01 {
                if over > 0.0 { over * slope } else { 0.0 }
            } else if over <= -knee / 2.0 {
                0.0
            } else if over < knee / 2.0 {
                slope * (over + knee / 2.0) * (over + knee / 2.0) / (2.0 * knee)
            } else {
                over * slope
            };
            // Auto Gain compensa (in parte) la crescita di livello dell'espansione.
            let auto_t = if auto_on { -exp * 0.5 } else { 0.0 };
            self.auto += (auto_t - self.auto) * cauto;
            let g_t = db_to_lin(gain_db + exp + self.auto);
            let c2 = if g_t > self.g { ca } else { cr };
            self.g += (g_t - self.g) * c2;
            let mut yl = l[i] * self.g;
            let mut yr = r[i] * self.g;
            match clip {
                1 => {
                    yl = yl.tanh();
                    yr = yr.tanh();
                }
                2 => {
                    yl = yl.clamp(-1.0, 1.0);
                    yr = yr.clamp(-1.0, 1.0);
                }
                _ => {}
            }
            l[i] = yl;
            r[i] = yr;
            exp_max = exp_max.max(exp);
        }
        wr(ti, si, R_GR, exp_max);
    }
}

/// Enveloper: modella il livello della fase di attacco e di rilascio.
struct EnvRun {
    env: f32,
    prev: f32,
    g: f32,
    dl: Delay2,
    key: Vec<f32>,
}

impl EnvRun {
    fn new() -> Self {
        EnvRun { env: 0.0, prev: 0.0, g: 1.0, dl: Delay2::new(), key: Vec::new() }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
        let (thr, att_pct, atk, rel, rel_pct, out_db, look) = match f {
            AudioFx::Enveloper { threshold_db, attack_gain_pct, attack_ms, release_ms, release_gain_pct, out_db, lookahead_ms, .. } => {
                (*threshold_db, *attack_gain_pct, *attack_ms, *release_ms, *release_gain_pct, *out_db, *lookahead_ms)
            }
            _ => return,
        };
        let dlen = (look.max(0.0) * 0.001 * sr) as usize;
        if key_changed(&mut self.key, &[dlen as f32]) {
            self.dl.set_len(dlen);
        }
        let ca = 1.0 - (-1.0 / (atk.max(0.1) * 0.001 * sr)).exp();
        let cr = 1.0 - (-1.0 / (rel.max(1.0) * 0.001 * sr)).exp();
        let cg = 1.0 - (-1.0 / (5.0 * 0.001 * sr)).exp();
        let outg = db_to_lin(out_db);
        for i in 0..l.len() {
            let (dl, dr) = self.dl.push(l[i], r[i]);
            let peak = l[i].abs().max(r[i].abs());
            self.prev = self.env;
            let c = if peak > self.env { ca } else { cr };
            self.env += (peak - self.env) * c;
            let rising = self.env > self.prev;
            let active = lin_to_db(self.env) >= thr;
            // ±12 dB al 100 %: l'attacco alza/abbassa i transienti, il rilascio la coda.
            let target_db = if active {
                if rising { att_pct / 100.0 * 12.0 } else { rel_pct / 100.0 * 12.0 }
            } else {
                0.0
            };
            let g_t = db_to_lin(target_db);
            self.g += (g_t - self.g) * cg;
            l[i] = dl * self.g * outg;
            r[i] = dr * self.g * outg;
        }
    }
}

/// DeEsser 2: rilevatore Relative/Absolute, Max Reduction, Split/Wide, Lowpass/Peak.
struct DeEssRun {
    /// Filtro di rilevamento (peak) o passa-basso.
    bp: [BqChain; 2],
    /// Passa-basso per ricavare la banda alta quando il filtro è Lowpass.
    lp: [BqChain; 2],
    env: f32,
    full: f32,
    g: f32,
    key: Vec<f32>,
}

impl DeEssRun {
    fn new() -> Self {
        DeEssRun {
            bp: [BqChain::default(), BqChain::default()],
            lp: [BqChain::default(), BqChain::default()],
            env: 0.0,
            full: 0.0,
            g: 1.0,
            key: Vec::new(),
        }
    }
    fn process(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
        let (freq, sens, max_red, mode, range, filt, solo) = match f {
            AudioFx::DeEsser { freq, sens_db, max_reduction_db, mode, range, filter, listen, .. } => {
                (*freq, *sens_db, max_reduction_db.max(0.0), *mode, *range, *filter, *listen)
            }
            _ => return,
        };
        if key_changed(&mut self.key, &[freq, sr, filt as f32]) {
            // Peak: passa-banda stretta sul range sibilante; Lowpass: passa-basso per isolare la parte alta.
            let peak = vec![rbj(2, freq, 0.0, 1.4, sr)];
            let low = vec![rbj(0, freq, 0.0, 0.707, sr)];
            for c in 0..2 {
                self.bp[c].set(peak.clone());
                self.lp[c].set(low.clone());
            }
        }
        let cd = 1.0 - (-1.0 / (0.001 * sr)).exp();
        let cr = 1.0 - (-1.0 / (0.06 * sr)).exp();
        let ca = 1.0 - (-1.0 / (0.001 * sr)).exp();
        let mut gr = 0.0f32;
        for i in 0..l.len() {
            let (bl, br) = if filt == 0 {
                // Banda alta = ingresso − passa-basso.
                (l[i] - self.lp[0].process(l[i]), r[i] - self.lp[1].process(r[i]))
            } else {
                (self.bp[0].process(l[i]), self.bp[1].process(r[i]))
            };
            let peak = bl.abs().max(br.abs());
            let full = l[i].abs().max(r[i].abs());
            let c = if peak > self.env { cd } else { cr };
            self.env += (peak - self.env) * c;
            let cf = if full > self.full { cd } else { cr };
            self.full += (full - self.full) * cf;
            let band_db = lin_to_db(self.env);
            let over = if mode == 0 {
                // Relative: la banda filtrata viene amplificata dalla soglia e confrontata
                // con il livello a banda intera.
                (band_db + sens) - lin_to_db(self.full)
            } else {
                band_db - sens
            };
            let red = over.max(0.0).min(max_red);
            let g_t = db_to_lin(-red);
            let c2 = if g_t > self.g { ca } else { cr };
            self.g += (g_t - self.g) * c2;
            gr = (-lin_to_db(self.g)).max(0.0);
            if solo && range == 0 {
                l[i] = bl * self.g;
                r[i] = br * self.g;
            } else if range == 0 {
                // Split: attenua solo la banda.
                l[i] += bl * (self.g - 1.0);
                r[i] += br * (self.g - 1.0);
            } else {
                // Wide: attenua tutto il segnale.
                l[i] *= self.g;
                r[i] *= self.g;
            }
        }
        wr(ti, si, R_GR, gr);
    }
}

/// Stato DSP di uno slot «Effetti di Sonora».
/// I/O utility: volumi di ingresso/uscita, ritardo di compensazione, dry/wet, Mid/Side.
struct IoRun {
    dl: Delay2,
    key: Vec<f32>,
}

impl IoRun {
    fn new() -> Self {
        IoRun { dl: Delay2::new(), key: Vec::new() }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
        let (out_db, in_db, dry_wet, latency_ms, mid_side) = match f {
            AudioFx::Io { gain_db, input_gain_db, dry_wet, latency_ms, mid_side, .. } => {
                (*gain_db, *input_gain_db, dry_wet.clamp(0.0, 1.0), latency_ms.max(0.0), *mid_side)
            }
            _ => return,
        };
        let dlen = (latency_ms * 0.001 * sr) as usize;
        if dlen > 0 && key_changed(&mut self.key, &[dlen as f32]) {
            self.dl.set_len(dlen);
        }
        let g = db_to_lin(out_db + in_db);
        let dry = 1.0 - dry_wet;
        for i in 0..l.len() {
            let (xl, xr) = (l[i], r[i]);
            let (wl, wr) = if dlen > 0 { self.dl.push(xl, xr) } else { (xl, xr) };
            let (mut a, mut b) = (xl * dry + wl * g * dry_wet, xr * dry + wr * g * dry_wet);
            if mid_side {
                // Formato Mid/Side: il canale sinistro porta la somma, il destro la differenza.
                let m = (a + b) * 0.5;
                let s = (a - b) * 0.5;
                a = m;
                b = s;
            }
            l[i] = a;
            r[i] = b;
        }
    }
}

enum FxRun {
    None,
    ChannelEq(EqProc, Spec),
    LinearPhase(LpRun, Spec),
    Match(MatchRun),
    Single([BqChain; 2]),
    Vintage(VintageRun),
    Comp(CompRun),
    Lim(LimRun),
    Adapt(AdaptRun),
    Multi(MultiRun),
    Gate(GateRun),
    Expand(ExpRun),
    Env(EnvRun),
    DeEss(DeEssRun),
    Meters(MeterRun),
    Bpm(BpmRun),
    Tuner(TunerRun),
    Osc(OscRun),
    /// Tape Delay (Fase 23): eco con feedback filtrato.
    Tape(TapeDelay),
    /// Echo sincronizzato al tempo.
    Echo(Echo),
    /// Ritardo per canale in campioni.
    Sample(SampleDelay),
    /// Stereo Delay con routing e crossfeed.
    Stereo(StereoDelay),
    /// Delay Designer multitap.
    Dd(DelayDesigner),
    /// ChromaVerb.
    Chroma(ChromaVerb),
    /// EnVerb.
    Enverb(EnVerb),
    /// Quantec Room Simulator.
    Quant(Quantec),
    /// SilverVerb.
    Silver(SilverVerb),
    /// Space Designer (convoluzione).
    Space(SpaceDesigner),
    /// Chorus.
    Chorus(Chorus),
    /// Ensemble.
    Ensemble(Ensemble),
    /// Flanger.
    Flanger(Flanger),
    /// Microphaser.
    Micro(Microphaser),
    /// Modulation Delay.
    ModDelay(ModDelay),
    /// Phaser.
    Phaser(Phaser),
    /// Ringshifter.
    Ring(Ringshifter),
    /// Rotor Cabinet.
    Rotor(Rotor),
    /// Scanner Vibrato.
    Scanner(Scanner),
    /// Spreader.
    Spreader(Spreader),
    /// Tremolo.
    Tremolo(Tremolo),
    /// Pitch Correction.
    PitchCorr(PitchCorrection),
    /// Pitch Shifter.
    PitchShift(PitchShifter),
    /// Vocal Transformer.
    Vocal(VocalTransformer),
    /// I/O utility: ritardo di compensazione, dry/wet, formato Mid/Side.
    Io(IoRun),
    /// Bitcrusher.
    Bitcrush(Bitcrusher),
    /// ChromaGlow.
    Glow(ChromaGlow),
    /// Clip Distortion.
    Clip(ClipDistortion),
    /// Distortion / Overdrive (il flag `overdrive` distingue i due).
    Dist(Distortion),
    /// Distortion II.
    Dist2(Distortion2),
    /// Phase Distortion.
    PhaseDist(PhaseDistortion),
    /// Exciter.
    Exciter(Exciter),
    /// SubBass.
    SubBass(SubBass),
    /// AutoFilter.
    AutoFilt(AutoFilter),
    /// Fuzz-Wah.
    Fuzz(FuzzWah),
    /// Spectral Gate.
    Spectral(SpectralGate),
    /// EVOC 20 Filterbank.
    EvocFb(EvocFilterbank),
    /// EVOC 20 TrackOscillator.
    EvocTo(EvocTrackOsc),
    /// Post-processing binaurale.
    Binaural(BinauralPost),
    /// Direction Mixer.
    DirMix(DirectionMixer),
    /// Stereo Spread.
    Spread(StereoSpread),
    /// Legacy AVerb.
    LegacyAverb(AverB),
    /// Legacy Bass Amp.
    LegacyBass(LegacyBassAmp),
    /// Legacy DeEsser.
    LegacyDeEsser(LegacyDeEsser),
    /// Legacy Denoiser.
    LegacyDenoiser(LegacyDenoiser),
    /// Legacy Ducker.
    LegacyDucker(LegacyDucker),
    /// Legacy DJ EQ.
    LegacyDjEq(LegacyDjEq),
    /// Legacy Fat EQ.
    LegacyFatEq(LegacyFatEq),
    /// Legacy Single-Band EQ.
    LegacySingleEq(LegacySingleEq),
    /// Legacy Silver EQ.
    LegacySilverEq(LegacySilverEq),
    /// Legacy Grooveshifter.
    LegacyGroove(LegacyGroove),
    /// Legacy Guitar Amp Pro.
    LegacyGuitar(LegacyGuitarAmp),
    /// Legacy Speech Enhancer.
    LegacySpeech(LegacySpeech),
    /// Amp Designer (Fase 24).
    Amp(AmpDesigner),
    /// Bass Amp Designer (Fase 24).
    BassAmp(BassAmpDesigner),
    /// Stompbox singolo (Fase 24).
    Stomp(StompEngine),
    /// Pedalboard (Fase 24): catena di stompbox.
    Board(Pedalboard),
    /// Phat FX (Fase 24).
    Phat(PhatFx),
    /// Remix FX (Fase 24).
    Remix(RemixFx),
    /// Step FX (Fase 24).
    Step(StepFx),
    /// Beat Breaker (Fase 24).
    Breaker(BeatBreaker),
    /// Mastering Assistant (Fase 24).
    Mastering(MasteringAssistant),
    /// Nessuno stato (Gain, Down Mixer).
    Pass,
}

impl FxRun {
    fn of(kind: u8) -> FxRun {
        match kind {
            K_CHANNEL_EQ => FxRun::ChannelEq(Default::default(), Spec::new_eq()),
            K_LINEAR_PHASE_EQ => FxRun::LinearPhase(LpRun::new(), Spec::new()),
            K_MATCH_EQ => FxRun::Match(MatchRun::new()),
            K_SINGLE_BAND_EQ => FxRun::Single([BqChain::default(), BqChain::default()]),
            K_VINTAGE_EQ | K_VINTAGE_GRAPHIC_EQ | K_VINTAGE_TUBE_EQ => FxRun::Vintage(VintageRun::new()),
            K_COMPRESSOR => FxRun::Comp(CompRun::new()),
            K_LIMITER => FxRun::Lim(LimRun::new()),
            K_ADAPTIVE_LIMITER => FxRun::Adapt(AdaptRun::new()),
            K_MULTIPRESSOR => FxRun::Multi(MultiRun::new()),
            K_NOISE_GATE => FxRun::Gate(GateRun::new()),
            K_EXPANDER => FxRun::Expand(ExpRun::new()),
            K_ENVELOPER => FxRun::Env(EnvRun::new()),
            K_DEESSER => FxRun::DeEss(DeEssRun::new()),
            K_LEVEL_METER | K_LOUDNESS_METER | K_MULTI_METER | K_CORRELATION => FxRun::Meters(MeterRun::new()),
            K_BPM_COUNTER => FxRun::Bpm(BpmRun::new()),
            K_TUNER => FxRun::Tuner(TunerRun::new()),
            K_TEST_OSC => FxRun::Osc(OscRun::new()),
            K_TAPE_DELAY => FxRun::Tape(TapeDelay::new(48000.0)),
            K_ECHO => FxRun::Echo(Echo::new(48000.0)),
            K_SAMPLE_DELAY => FxRun::Sample(SampleDelay::new(48000.0)),
            K_STEREO_DELAY => FxRun::Stereo(StereoDelay::new(48000.0)),
            K_DELAY_DESIGNER => FxRun::Dd(DelayDesigner::new(48000.0)),
            K_CHROMAVERB => FxRun::Chroma(ChromaVerb::new(48000.0)),
            K_ENVERB => FxRun::Enverb(EnVerb::new(48000.0)),
            K_QUANTEC => FxRun::Quant(Quantec::new(48000.0)),
            K_SILVERVERB => FxRun::Silver(SilverVerb::new(48000.0)),
            K_SPACE_DESIGNER => FxRun::Space(SpaceDesigner::new(48000.0)),
            K_CHORUS => FxRun::Chorus(Chorus::new(48000.0)),
            K_ENSEMBLE => FxRun::Ensemble(Ensemble::new(48000.0)),
            K_FLANGER => FxRun::Flanger(Flanger::new(48000.0)),
            K_MICROPHASER => FxRun::Micro(Microphaser::new(48000.0)),
            K_MODULATION_DELAY => FxRun::ModDelay(ModDelay::new(48000.0)),
            K_PHASER => FxRun::Phaser(Phaser::new(48000.0)),
            K_RINGSHIFTER => FxRun::Ring(Ringshifter::new(48000.0)),
            K_ROTOR_CABINET => FxRun::Rotor(Rotor::new(48000.0)),
            K_SCANNER_VIBRATO => FxRun::Scanner(Scanner::new(48000.0)),
            K_SPREADER => FxRun::Spreader(Spreader::new(48000.0)),
            K_TREMOLO => FxRun::Tremolo(Tremolo::new(48000.0)),
            K_PITCH_CORRECTION => FxRun::PitchCorr(PitchCorrection::new(48000.0)),
            K_PITCH_SHIFTER => FxRun::PitchShift(PitchShifter::new(48000.0)),
            K_VOCAL_TRANSFORMER => FxRun::Vocal(VocalTransformer::new(48000.0)),
            K_IO => FxRun::Io(IoRun::new()),
            K_BITCRUSHER => FxRun::Bitcrush(Bitcrusher::new(48000.0)),
            K_CHROMAGLOW => FxRun::Glow(ChromaGlow::new(48000.0)),
            K_CLIP_DISTORTION => FxRun::Clip(ClipDistortion::new(48000.0)),
            K_DISTORTION => FxRun::Dist(Distortion::new(48000.0, false)),
            K_OVERDRIVE => FxRun::Dist(Distortion::new(48000.0, true)),
            K_DISTORTION_II => FxRun::Dist2(Distortion2::new(48000.0)),
            K_PHASE_DISTORTION => FxRun::PhaseDist(PhaseDistortion::new(48000.0)),
            K_EXCITER => FxRun::Exciter(Exciter::new(48000.0)),
            K_SUBBASS => FxRun::SubBass(SubBass::new(48000.0)),
            K_AUTO_FILTER => FxRun::AutoFilt(AutoFilter::new(48000.0)),
            K_FUZZ_WAH => FxRun::Fuzz(FuzzWah::new(48000.0)),
            K_SPECTRAL_GATE => FxRun::Spectral(SpectralGate::new(48000.0)),
            K_EVOC_FILTERBANK => FxRun::EvocFb(EvocFilterbank::new(48000.0)),
            K_EVOC_TRACK_OSC => FxRun::EvocTo(EvocTrackOsc::new(48000.0)),
            K_BINAURAL_POST => FxRun::Binaural(BinauralPost::new(48000.0)),
            K_DIRECTION_MIXER => FxRun::DirMix(DirectionMixer::new(48000.0)),
            K_STEREO_SPREAD => FxRun::Spread(StereoSpread::new(48000.0)),
            K_LEGACY_AVERB => FxRun::LegacyAverb(AverB::new(48000.0)),
            K_LEGACY_BASS_AMP => FxRun::LegacyBass(LegacyBassAmp::new(48000.0)),
            K_LEGACY_DEESSER => FxRun::LegacyDeEsser(LegacyDeEsser::new(48000.0)),
            K_LEGACY_DENOISER => FxRun::LegacyDenoiser(LegacyDenoiser::new(48000.0)),
            K_LEGACY_DUCKER => FxRun::LegacyDucker(LegacyDucker::new(48000.0)),
            K_LEGACY_DJ_EQ => FxRun::LegacyDjEq(LegacyDjEq::new(48000.0)),
            K_LEGACY_FAT_EQ => FxRun::LegacyFatEq(LegacyFatEq::new(48000.0)),
            K_LEGACY_SINGLE_EQ => FxRun::LegacySingleEq(LegacySingleEq::new(48000.0)),
            K_LEGACY_SILVER_EQ => FxRun::LegacySilverEq(LegacySilverEq::new(48000.0)),
            K_LEGACY_GROOVE => FxRun::LegacyGroove(LegacyGroove::new(48000.0)),
            K_LEGACY_GUITAR_AMP => FxRun::LegacyGuitar(LegacyGuitarAmp::new(48000.0)),
            K_LEGACY_SPEECH => FxRun::LegacySpeech(LegacySpeech::new(48000.0)),
            K_AMP_DESIGNER => FxRun::Amp(AmpDesigner::new(48000.0)),
            K_BASS_AMP_DESIGNER => FxRun::BassAmp(BassAmpDesigner::new(48000.0)),
            K_PEDALBOARD => FxRun::Board(Pedalboard::new(48000.0)),
            K_PHAT_FX => FxRun::Phat(PhatFx::new(48000.0)),
            K_REMIX_FX => FxRun::Remix(RemixFx::new(48000.0)),
            K_STEP_FX => FxRun::Step(StepFx::new(48000.0)),
            K_BEAT_BREAKER => FxRun::Breaker(BeatBreaker::new(48000.0)),
            K_MASTERING => FxRun::Mastering(MasteringAssistant::new(48000.0)),
            _ if pedal_of_kind(kind).is_some() => {
                FxRun::Stomp(StompEngine::new(48000.0))
            }
            _ => FxRun::Pass,
        }
    }

    fn matches(&self, kind: u8) -> bool {
        match self {
            FxRun::None => false,
            FxRun::Pass => kind == K_GAIN || kind == K_DOWN_MIXER,
            FxRun::Io(..) => kind == K_IO,
            FxRun::ChannelEq(..) => kind == K_CHANNEL_EQ,
            FxRun::LinearPhase(..) => kind == K_LINEAR_PHASE_EQ,
            FxRun::Match(..) => kind == K_MATCH_EQ,
            FxRun::Single(..) => kind == K_SINGLE_BAND_EQ,
            FxRun::Vintage(..) => matches!(kind, K_VINTAGE_EQ | K_VINTAGE_GRAPHIC_EQ | K_VINTAGE_TUBE_EQ),
            FxRun::Comp(..) => kind == K_COMPRESSOR,
            FxRun::Lim(..) => kind == K_LIMITER,
            FxRun::Adapt(..) => kind == K_ADAPTIVE_LIMITER,
            FxRun::Multi(..) => kind == K_MULTIPRESSOR,
            FxRun::Gate(..) => kind == K_NOISE_GATE,
            FxRun::Expand(..) => kind == K_EXPANDER,
            FxRun::Env(..) => kind == K_ENVELOPER,
            FxRun::DeEss(..) => kind == K_DEESSER,
            FxRun::Meters(..) => (K_LEVEL_METER..=K_CORRELATION).contains(&kind),
            FxRun::Bpm(..) => kind == K_BPM_COUNTER,
            FxRun::Tuner(..) => kind == K_TUNER,
            FxRun::Osc(..) => kind == K_TEST_OSC,
            FxRun::Tape(..) => kind == K_TAPE_DELAY,
            FxRun::Echo(..) => kind == K_ECHO,
            FxRun::Sample(..) => kind == K_SAMPLE_DELAY,
            FxRun::Stereo(..) => kind == K_STEREO_DELAY,
            FxRun::Dd(..) => kind == K_DELAY_DESIGNER,
            FxRun::Chroma(..) => kind == K_CHROMAVERB,
            FxRun::Enverb(..) => kind == K_ENVERB,
            FxRun::Quant(..) => kind == K_QUANTEC,
            FxRun::Silver(..) => kind == K_SILVERVERB,
            FxRun::Space(..) => kind == K_SPACE_DESIGNER,
            FxRun::Chorus(..) => kind == K_CHORUS,
            FxRun::Ensemble(..) => kind == K_ENSEMBLE,
            FxRun::Flanger(..) => kind == K_FLANGER,
            FxRun::Micro(..) => kind == K_MICROPHASER,
            FxRun::ModDelay(..) => kind == K_MODULATION_DELAY,
            FxRun::Phaser(..) => kind == K_PHASER,
            FxRun::Ring(..) => kind == K_RINGSHIFTER,
            FxRun::Rotor(..) => kind == K_ROTOR_CABINET,
            FxRun::Scanner(..) => kind == K_SCANNER_VIBRATO,
            FxRun::Spreader(..) => kind == K_SPREADER,
            FxRun::Tremolo(..) => kind == K_TREMOLO,
            FxRun::PitchCorr(..) => kind == K_PITCH_CORRECTION,
            FxRun::PitchShift(..) => kind == K_PITCH_SHIFTER,
            FxRun::Vocal(..) => kind == K_VOCAL_TRANSFORMER,
            FxRun::Bitcrush(..) => kind == K_BITCRUSHER,
            FxRun::Glow(..) => kind == K_CHROMAGLOW,
            FxRun::Clip(..) => kind == K_CLIP_DISTORTION,
            FxRun::Dist(p) => matches!(kind, K_DISTORTION | K_OVERDRIVE) && p.overdrive == (kind == K_OVERDRIVE),
            FxRun::Dist2(..) => kind == K_DISTORTION_II,
            FxRun::PhaseDist(..) => kind == K_PHASE_DISTORTION,
            FxRun::Exciter(..) => kind == K_EXCITER,
            FxRun::SubBass(..) => kind == K_SUBBASS,
            FxRun::AutoFilt(..) => kind == K_AUTO_FILTER,
            FxRun::Fuzz(..) => kind == K_FUZZ_WAH,
            FxRun::Spectral(..) => kind == K_SPECTRAL_GATE,
            FxRun::EvocFb(..) => kind == K_EVOC_FILTERBANK,
            FxRun::EvocTo(..) => kind == K_EVOC_TRACK_OSC,
            FxRun::Binaural(..) => kind == K_BINAURAL_POST,
            FxRun::DirMix(..) => kind == K_DIRECTION_MIXER,
            FxRun::Spread(..) => kind == K_STEREO_SPREAD,
            FxRun::LegacyAverb(..) => kind == K_LEGACY_AVERB,
            FxRun::LegacyBass(..) => kind == K_LEGACY_BASS_AMP,
            FxRun::LegacyDeEsser(..) => kind == K_LEGACY_DEESSER,
            FxRun::LegacyDenoiser(..) => kind == K_LEGACY_DENOISER,
            FxRun::LegacyDucker(..) => kind == K_LEGACY_DUCKER,
            FxRun::LegacyDjEq(..) => kind == K_LEGACY_DJ_EQ,
            FxRun::LegacyFatEq(..) => kind == K_LEGACY_FAT_EQ,
            FxRun::LegacySingleEq(..) => kind == K_LEGACY_SINGLE_EQ,
            FxRun::LegacySilverEq(..) => kind == K_LEGACY_SILVER_EQ,
            FxRun::LegacyGroove(..) => kind == K_LEGACY_GROOVE,
            FxRun::LegacyGuitar(..) => kind == K_LEGACY_GUITAR_AMP,
            FxRun::LegacySpeech(..) => kind == K_LEGACY_SPEECH,
            FxRun::Amp(..) => kind == K_AMP_DESIGNER,
            FxRun::BassAmp(..) => kind == K_BASS_AMP_DESIGNER,
            FxRun::Board(..) => kind == K_PEDALBOARD,
            FxRun::Phat(..) => kind == K_PHAT_FX,
            FxRun::Remix(..) => kind == K_REMIX_FX,
            FxRun::Step(..) => kind == K_STEP_FX,
            FxRun::Breaker(..) => kind == K_BEAT_BREAKER,
            FxRun::Mastering(..) => kind == K_MASTERING,
            FxRun::Stomp(..) => pedal_of_kind(kind).is_some(),
        }
    }

    fn slot(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32, key: Option<(&[f32], &[f32])>) {
        match self {
            FxRun::ChannelEq(p, sp) => slot_eq(ti, si, p, sp, l, r, f, sr),
            FxRun::LinearPhase(p, sp) => slot_lp(ti, si, p, sp, l, r, f, sr),
            FxRun::Match(p) => slot_match(ti, si, p, l, r, f, sr),
            FxRun::Single(p) => slot_single(ti, si, p, l, r, f, sr),
            FxRun::Vintage(p) => slot_vintage(ti, si, p, l, r, f, sr),
            FxRun::Comp(p) => p.process(ti, si, l, r, f, sr, key),
            FxRun::Lim(p) => p.process(ti, si, l, r, f, sr),
            FxRun::Adapt(p) => p.process(ti, si, l, r, f, sr),
            FxRun::Multi(p) => p.process(ti, si, l, r, f, sr),
            FxRun::Gate(p) => p.process(ti, si, l, r, f, sr, key),
            FxRun::Expand(p) => p.process(ti, si, l, r, f, sr, key),
            FxRun::Env(p) => p.process(l, r, f, sr),
            FxRun::DeEss(p) => p.process(ti, si, l, r, f, sr),
            FxRun::Meters(p) => p.process(ti, si, l, r, f, sr),
            FxRun::Bpm(p) => p.process(ti, si, l, r, f, sr),
            FxRun::Tuner(p) => p.process(ti, si, l, r, f, sr),
            FxRun::Osc(p) => p.process(l, r, f, sr),
            FxRun::Tape(p) => {
                if let AudioFx::TapeDelay {
                    sync, note, delay_ms, deviation, smoothing, clip_db, spread, tape_head,
                    low_cut, high_cut, lfo_rate, lfo_intensity, flutter_rate, flutter_intensity,
                    feedback, freeze, dry, wet, sync_time, note_l, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(TapeDelayParams {
                        sync_time: *sync_time,
                        note_l: *note_l,
                        sync: *sync,
                        note: *note,
                        delay_ms: *delay_ms,
                        deviation: *deviation,
                        smoothing: *smoothing,
                        clip_db: *clip_db,
                        spread: *spread,
                        tape_head: *tape_head,
                        low_cut: *low_cut,
                        high_cut: *high_cut,
                        lfo_rate: *lfo_rate,
                        lfo_intensity: *lfo_intensity,
                        flutter_rate: *flutter_rate,
                        flutter_intensity: *flutter_intensity,
                        feedback: *feedback,
                        freeze: *freeze,
                        dry: *dry,
                        wet: *wet,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Echo(p) => {
                if let AudioFx::Echo { note, feedback, color, dry, wet, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(EchoParams {
                        note: *note,
                        feedback: *feedback,
                        color: *color,
                        dry: *dry,
                        wet: *wet,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Sample(p) => {
                if let AudioFx::SampleDelay { unit, link, delay_l, delay_r, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(SampleDelayParams {
                        unit: *unit,
                        link: *link,
                        delay_l: *delay_l,
                        delay_r: *delay_r,
                    });
                    p.process(l, r);
                }
            }
            FxRun::Stereo(p) => {
                if let AudioFx::StereoDelay {
                    input, tempo_sync, routing, stereo_link, note_l, note_r, delay_l_ms, delay_r_ms,
                    deviation_l, deviation_r, low_cut_l, low_cut_r, high_cut_l, high_cut_r,
                    feedback_l, feedback_r, feedback_phase_l, feedback_phase_r,
                    crossfeed_lr, crossfeed_rl, crossfeed_phase, out_l, out_r, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(StereoDelayParams {
                        input: *input,
                        tempo_sync: *tempo_sync,
                        routing: *routing,
                        stereo_link: *stereo_link,
                        note_l: *note_l,
                        note_r: *note_r,
                        delay_l_ms: *delay_l_ms,
                        delay_r_ms: *delay_r_ms,
                        deviation_l: *deviation_l,
                        deviation_r: *deviation_r,
                        low_cut_l: *low_cut_l,
                        low_cut_r: *low_cut_r,
                        high_cut_l: *high_cut_l,
                        high_cut_r: *high_cut_r,
                        feedback_l: *feedback_l,
                        feedback_r: *feedback_r,
                        feedback_phase_l: *feedback_phase_l,
                        feedback_phase_r: *feedback_phase_r,
                        crossfeed_lr: *crossfeed_lr,
                        crossfeed_rl: *crossfeed_rl,
                        crossfeed_phase: *crossfeed_phase,
                        out_l: *out_l,
                        out_r: *out_r,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Dd(p) => {
                if let AudioFx::DelayDesigner {
                    sync, grid, swing, feedback_on, feedback_tap, feedback_level, dry, wet, taps, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(DelayDesignerParams {
                        sync: *sync,
                        grid: *grid,
                        swing: *swing,
                        feedback_on: *feedback_on,
                        feedback_tap: *feedback_tap,
                        feedback_level: *feedback_level,
                        dry: *dry,
                        wet: *wet,
                        taps: *taps,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Io(p) => p.process(l, r, f, sr),
            FxRun::Chroma(p) => {
                if let AudioFx::ChromaVerb {
                    room, attack, size, density, predelay, predelay_sync, decay, decay_sync,
                    freeze, distance, dry, wet, width, quality, mod_speed, mod_depth, mod_source,
                    smoothing, early_late, mono_maker, mono_freq, damp_low_freq, damp_low_ratio,
                    damp_low_q, damp_high_freq, damp_high_ratio, damp_high_q, eq_on, eq1_freq,
                    eq2_freq, eq2_gain, eq3_freq, eq3_gain, eq3_q, eq4_freq, eq4_gain, eq4_q,
                    eq5_freq, eq5_gain, eq6_freq, ext, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(ChromaVerbParams {
                        room: *room,
                        attack: *attack,
                        size: *size,
                        density: *density,
                        predelay: *predelay,
                        predelay_sync: *predelay_sync,
                        decay: *decay,
                        decay_sync: *decay_sync,
                        freeze: *freeze,
                        distance: *distance,
                        dry: *dry,
                        wet: *wet,
                        width: *width,
                        quality: *quality,
                        mod_speed: *mod_speed,
                        mod_depth: *mod_depth,
                        mod_source: *mod_source,
                        smoothing: *smoothing,
                        early_late: *early_late,
                        mono_maker: *mono_maker,
                        mono_freq: *mono_freq,
                        damp_low_freq: *damp_low_freq,
                        damp_low_ratio: *damp_low_ratio,
                        damp_low_q: *damp_low_q,
                        damp_high_freq: *damp_high_freq,
                        damp_high_ratio: *damp_high_ratio,
                        damp_high_q: *damp_high_q,
                        eq_on: *eq_on,
                        eq1_freq: *eq1_freq,
                        eq2_freq: *eq2_freq,
                        eq2_gain: *eq2_gain,
                        eq3_freq: *eq3_freq,
                        eq3_gain: *eq3_gain,
                        eq3_q: *eq3_q,
                        eq4_freq: *eq4_freq,
                        eq4_gain: *eq4_gain,
                        eq4_q: *eq4_q,
                        eq5_freq: *eq5_freq,
                        eq5_gain: *eq5_gain,
                        eq6_freq: *eq6_freq,
                        ext: *ext,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Enverb(p) => {
                if let AudioFx::EnVerb {
                    attack, decay, sustain, release, hold, predelay, dry_delay, density, spread,
                    high_cut, crossover, low_level, dry, wet, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(EnVerbParams {
                        attack: *attack,
                        decay: *decay,
                        sustain: *sustain,
                        release: *release,
                        hold: *hold,
                        predelay: *predelay,
                        dry_delay: *dry_delay,
                        density: *density,
                        spread: *spread,
                        high_cut: *high_cut,
                        crossover: *crossover,
                        low_level: *low_level,
                        dry: *dry,
                        wet: *wet,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Quant(p) => {
                if let AudioFx::Quantec {
                    model, room_size, reverb_time, low_mult, high_mult, freeze, enhance,
                    first_delay, reverb_delay, dry_level, first_level, reverb_level, first_spread,
                    high_cut, bass_gain, bass_xover, ad_da, ad_da_drive, density,
                    reverb_correlation, ext, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(QuantecParams {
                        ext: *ext,
                        model: *model,
                        room_size: *room_size,
                        reverb_time: *reverb_time,
                        low_mult: *low_mult,
                        high_mult: *high_mult,
                        freeze: *freeze,
                        enhance: *enhance,
                        first_delay: *first_delay,
                        reverb_delay: *reverb_delay,
                        dry_level: *dry_level,
                        first_level: *first_level,
                        reverb_level: *reverb_level,
                        first_spread: *first_spread,
                        high_cut: *high_cut,
                        bass_gain: *bass_gain,
                        bass_xover: *bass_xover,
                        ad_da: *ad_da,
                        ad_da_drive: *ad_da_drive,
                        density: *density,
                        reverb_correlation: *reverb_correlation,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Silver(p) => {
                if let AudioFx::SilverVerb {
                    predelay, reflectivity, size, density_time, low_cut, high_cut, mod_on, rate,
                    phase, intensity, dry, wet, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(SilverVerbParams {
                        predelay: *predelay,
                        reflectivity: *reflectivity,
                        size: *size,
                        density_time: *density_time,
                        low_cut: *low_cut,
                        high_cut: *high_cut,
                        mod_on: *mod_on,
                        rate: *rate,
                        phase: *phase,
                        intensity: *intensity,
                        dry: *dry,
                        wet: *wet,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Space(p) => {
                if let AudioFx::SpaceDesigner {
                    mode, quality, ir_offset, reverse, input, predelay_sync, predelay, length,
                    size, refl_shape, xover, lo_spread, hi_spread, volume_comp, latency_comp,
                    dry, wet, ir_path, ir_type, ir_l, ir_r, ir_lr, ir_rl, ir_sr, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_saved_ir(ir_path, ir_l, ir_r, ir_lr, ir_rl, *ir_sr);
                    p.set_params(SpaceDesignerParams {
                        mode: *mode,
                        quality: *quality,
                        ir_offset: *ir_offset,
                        reverse: *reverse,
                        input: *input,
                        predelay_sync: *predelay_sync,
                        predelay: *predelay,
                        length: *length,
                        size: *size,
                        refl_shape: *refl_shape,
                        xover: *xover,
                        lo_spread: *lo_spread,
                        hi_spread: *hi_spread,
                        volume_comp: *volume_comp,
                        latency_comp: *latency_comp,
                        dry: *dry,
                        wet: *wet,
                        ir_path: ir_path.clone(),
                        ir_type: *ir_type,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Chorus(p) => {
                if let AudioFx::Chorus { rate, intensity, d_mode, mix, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(ChorusParams {
                        rate: *rate,
                        intensity: *intensity,
                        d_mode: *d_mode,
                        mix: *mix,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Ensemble(p) => {
                if let AudioFx::Ensemble {
                    lfo1_on, lfo1_rate, lfo1_int, lfo2_on, lfo2_rate, lfo2_int, rand_on,
                    rand_rate, rand_int, voices, spread, phase, volume_comp, mix, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(EnsembleParams {
                        lfo1_on: *lfo1_on,
                        lfo1_rate: *lfo1_rate,
                        lfo1_int: *lfo1_int,
                        lfo2_on: *lfo2_on,
                        lfo2_rate: *lfo2_rate,
                        lfo2_int: *lfo2_int,
                        rand_on: *rand_on,
                        rand_rate: *rand_rate,
                        rand_int: *rand_int,
                        voices: *voices,
                        spread: *spread,
                        phase: *phase,
                        volume_comp: *volume_comp,
                        mix: *mix,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Flanger(p) => {
                if let AudioFx::Flanger { sync, rate, intensity, feedback, mix, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(FlangerParams {
                        sync: *sync,
                        rate: *rate,
                        intensity: *intensity,
                        feedback: *feedback,
                        mix: *mix,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Micro(p) => {
                if let AudioFx::Microphaser { sync, rate, intensity, feedback, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(MicrophaserParams {
                        sync: *sync,
                        rate: *rate,
                        intensity: *intensity,
                        feedback: *feedback,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::ModDelay(p) => {
                if let AudioFx::ModulationDelay {
                    intensity, time_ms, feedback, de_warble, constant_mod, d_mode, rate1, rate2,
                    link, lfo_mix, phase, distribution, filter, low_cut, high_cut, volume_mod,
                    out_mix, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(ModDelayParams {
                        intensity: *intensity,
                        time_ms: *time_ms,
                        feedback: *feedback,
                        de_warble: *de_warble,
                        constant_mod: *constant_mod,
                        d_mode: *d_mode,
                        rate1: *rate1,
                        rate2: *rate2,
                        link: *link,
                        lfo_mix: *lfo_mix,
                        phase: *phase,
                        distribution: *distribution,
                        filter: *filter,
                        low_cut: *low_cut,
                        high_cut: *high_cut,
                        volume_mod: *volume_mod,
                        out_mix: *out_mix,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Phaser(p) => {
                if let AudioFx::Phaser {
                    stages, sweep_mode, ceiling, floor, rate1, sync1, rate2, sync2, phase,
                    lfo_mix, distribution, level, warmth, low_cut, high_cut, filter, out_mix, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(PhaserParams {
                        stages: *stages,
                        sweep_mode: *sweep_mode,
                        ceiling: *ceiling,
                        floor: *floor,
                        rate1: *rate1,
                        sync1: *sync1,
                        rate2: *rate2,
                        sync2: *sync2,
                        phase: *phase,
                        lfo_mix: *lfo_mix,
                        distribution: *distribution,
                        level: *level,
                        warmth: *warmth,
                        low_cut: *low_cut,
                        high_cut: *high_cut,
                        filter: *filter,
                        out_mix: *out_mix,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Ring(p) => {
                if let AudioFx::Ringshifter {
                    mode, frequency, lin_exp, env_freq, lfo_freq, delay_sync, delay_time,
                    delay_level, delay_low_cut, delay_high_cut, lfo_on, lfo_symmetry,
                    lfo_smooth, lfo_rate, lfo_sync, env_on, env_sensitivity, env_attack,
                    env_decay, dry_wet, feedback, stereo_width, env_dw, lfo_dw, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(RingshifterParams {
                        mode: *mode,
                        frequency: *frequency,
                        lin_exp: *lin_exp,
                        env_freq: *env_freq,
                        lfo_freq: *lfo_freq,
                        delay_sync: *delay_sync,
                        delay_time: *delay_time,
                        delay_level: *delay_level,
                        delay_low_cut: *delay_low_cut,
                        delay_high_cut: *delay_high_cut,
                        lfo_on: *lfo_on,
                        lfo_symmetry: *lfo_symmetry,
                        lfo_smooth: *lfo_smooth,
                        lfo_rate: *lfo_rate,
                        lfo_sync: *lfo_sync,
                        env_on: *env_on,
                        env_sensitivity: *env_sensitivity,
                        env_attack: *env_attack,
                        env_decay: *env_decay,
                        dry_wet: *dry_wet,
                        feedback: *feedback,
                        stereo_width: *stereo_width,
                        env_dw: *env_dw,
                        lfo_dw: *lfo_dw,
                    });
                    p.process_key(l, r, bpm(), key);
                }
            }
            FxRun::Rotor(p) => {
                if let AudioFx::RotorCabinet {
                    rotation, cabinet, deflector, acceleration, max_rate, motor, mic_type,
                    mic_position, horn, drum, distance, angle, balance, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(RotorParams {
                        rotation: *rotation,
                        cabinet: *cabinet,
                        deflector: *deflector,
                        acceleration: *acceleration,
                        max_rate: *max_rate,
                        motor: *motor,
                        mic_type: *mic_type,
                        mic_position: *mic_position,
                        horn: *horn,
                        drum: *drum,
                        distance: *distance,
                        angle: *angle,
                        balance: *balance,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Scanner(p) => {
                if let AudioFx::ScannerVibrato {
                    kind, depth, stereo_phase, rate_left, rate_right, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(ScannerParams {
                        kind: *kind,
                        depth: *depth,
                        stereo_phase: *stereo_phase,
                        rate_left: *rate_left,
                        rate_right: *rate_right,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Spreader(p) => {
                if let AudioFx::Spreader { rate, intensity, channel_delay, mix, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(SpreaderParams {
                        rate: *rate,
                        intensity: *intensity,
                        channel_delay: *channel_delay,
                        mix: *mix,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Tremolo(p) => {
                if let AudioFx::Tremolo {
                    sync, rate, depth, smoothing, distribution, offset, symmetry, phase, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(TremoloParams {
                        sync: *sync,
                        rate: *rate,
                        depth: *depth,
                        smoothing: *smoothing,
                        distribution: *distribution,
                        offset: *offset,
                        symmetry: *symmetry,
                        phase: *phase,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::PitchCorr(p) => {
                if let AudioFx::PitchCorrection {
                    root, scale, neural, range_low, response, tolerance, global_tuning,
                    reference, detune, bypass, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(PitchCorrectionParams {
                        root: *root,
                        scale: *scale,
                        neural: *neural,
                        range_low: *range_low,
                        response: *response,
                        tolerance: *tolerance,
                        global_tuning: *global_tuning,
                        reference: *reference,
                        detune: *detune,
                        bypass: *bypass,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::PitchShift(p) => {
                if let AudioFx::PitchShifter {
                    semitones, cents, mix, latency_comp, stereo_invert, timing, delay_ms,
                    crossfade, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(PitchShifterParams {
                        semitones: *semitones,
                        cents: *cents,
                        mix: *mix,
                        latency_comp: *latency_comp,
                        stereo_invert: *stereo_invert,
                        timing: *timing,
                        delay_ms: *delay_ms,
                        crossfade: *crossfade,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Vocal(p) => {
                if let AudioFx::VocalTransformer {
                    pitch, robotize, pitch_base, tracking, mix, formant, glide, grain_ms,
                    keep_unvoiced, detune, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(VocalTransformerParams {
                        pitch: *pitch,
                        robotize: *robotize,
                        pitch_base: *pitch_base,
                        tracking: *tracking,
                        mix: *mix,
                        formant: *formant,
                        glide: *glide,
                        grain_ms: *grain_ms,
                        keep_unvoiced: *keep_unvoiced,
                        detune: *detune,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Bitcrush(p) => {
                if let AudioFx::Bitcrusher {
                    mode, drive_db, resolution, downsampling, mix, clip_level_db, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(BitcrusherParams {
                        mode: *mode,
                        drive_db: *drive_db,
                        resolution: *resolution,
                        downsampling: *downsampling,
                        mix: *mix,
                        clip_level_db: *clip_level_db,
                    });
                    p.process(l, r);
                }
            }
            FxRun::Glow(p) => {
                if let AudioFx::ChromaGlow {
                    model, style, drive_db, bypass_below, bypass_freq, level_in_db, level_out_db,
                    mix, low_cut, low_cut_freq, high_cut, high_cut_freq, low_cut_slope,
                    low_cut_reso, low_cut_pre, high_cut_slope, high_cut_reso, high_cut_pre, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(ChromaGlowParams {
                        model: *model,
                        style: *style,
                        drive_db: *drive_db,
                        bypass_below: *bypass_below,
                        bypass_freq: *bypass_freq,
                        level_in_db: *level_in_db,
                        level_out_db: *level_out_db,
                        mix: *mix,
                        low_cut: *low_cut,
                        low_cut_freq: *low_cut_freq,
                        high_cut: *high_cut,
                        high_cut_freq: *high_cut_freq,
                        low_cut_slope: *low_cut_slope,
                        low_cut_reso: *low_cut_reso,
                        low_cut_pre: *low_cut_pre,
                        high_cut_slope: *high_cut_slope,
                        high_cut_reso: *high_cut_reso,
                        high_cut_pre: *high_cut_pre,
                    });
                    p.process(l, r);
                }
            }
            FxRun::Clip(p) => {
                if let AudioFx::ClipDistortion {
                    input_gain_db, drive, tone, symmetry, clip_filter, mix, high_shelf_freq,
                    high_shelf_db, lp_filter, output_gain_db, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(ClipDistortionParams {
                        input_gain_db: *input_gain_db,
                        drive: *drive,
                        tone: *tone,
                        symmetry: *symmetry,
                        clip_filter: *clip_filter,
                        mix: *mix,
                        high_shelf_freq: *high_shelf_freq,
                        high_shelf_db: *high_shelf_db,
                        lp_filter: *lp_filter,
                        output_gain_db: *output_gain_db,
                    });
                    p.process(l, r);
                }
            }
            FxRun::Dist(p) => {
                if let AudioFx::Distortion { drive, tone, output_db, level_comp, .. }
                | AudioFx::Overdrive { drive, tone, output_db, level_comp, .. } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(DistortionParams {
                        drive: *drive,
                        tone: *tone,
                        output_db: *output_db,
                        level_comp: *level_comp,
                    });
                    p.process(l, r);
                }
            }
            FxRun::Dist2(p) => {
                if let AudioFx::Distortion2 {
                    pregain_db, drive, tone, kind, output_db, mix, level_comp, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(Distortion2Params {
                        pregain_db: *pregain_db,
                        drive: *drive,
                        tone: *tone,
                        kind: *kind,
                        output_db: *output_db,
                        mix: *mix,
                        level_comp: *level_comp,
                    });
                    p.process(l, r);
                }
            }
            FxRun::PhaseDist(p) => {
                if let AudioFx::PhaseDistortion {
                    monitor, cutoff, resonance, intensity, phase_reverse, delay_ms, mix, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(PhaseDistortionParams {
                        monitor: *monitor,
                        cutoff: *cutoff,
                        resonance: *resonance,
                        intensity: *intensity,
                        phase_reverse: *phase_reverse,
                        delay_ms: *delay_ms,
                        mix: *mix,
                    });
                    p.process(l, r);
                }
            }
            FxRun::Exciter(p) => {
                if let AudioFx::Exciter { freq, dry_signal, harmonics, color1, color2, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(ExciterParams {
                        freq: *freq,
                        dry_signal: *dry_signal,
                        harmonics: *harmonics,
                        color1: *color1,
                        color2: *color2,
                    });
                    p.process(l, r);
                }
            }
            FxRun::SubBass(p) => {
                if let AudioFx::SubBass {
                    high_ratio, high_center, high_bw, freq_mix, low_ratio, low_center, low_bw,
                    dry, wet, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(SubBassParams {
                        high_ratio: *high_ratio,
                        high_center: *high_center,
                        high_bw: *high_bw,
                        freq_mix: *freq_mix,
                        low_ratio: *low_ratio,
                        low_center: *low_center,
                        low_bw: *low_bw,
                        dry: *dry,
                        wet: *wet,
                    });
                    p.process(l, r);
                }
            }
            FxRun::AutoFilt(p) => {
                if let AudioFx::AutoFilter {
                    filter_on, cutoff, resonance, ftype, slope, fatness, spread, env_amount,
                    lfo_amount, env_on, threshold, dynamic, attack, decay, sustain, release,
                    dist_on, pre_filter, post_filter, dist_mode, lfo_on, sync, rate, sync_phase,
                    stereo_phase, retrigger, waveform, pulse_width, dry, main_out, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(AutoFilterParams {
                        filter_on: *filter_on,
                        cutoff: *cutoff,
                        resonance: *resonance,
                        ftype: *ftype,
                        slope: *slope,
                        fatness: *fatness,
                        spread: *spread,
                        env_amount: *env_amount,
                        lfo_amount: *lfo_amount,
                        env_on: *env_on,
                        threshold: *threshold,
                        dynamic: *dynamic,
                        attack: *attack,
                        decay: *decay,
                        sustain: *sustain,
                        release: *release,
                        dist_on: *dist_on,
                        pre_filter: *pre_filter,
                        post_filter: *post_filter,
                        dist_mode: *dist_mode,
                        lfo_on: *lfo_on,
                        sync: *sync,
                        rate: *rate,
                        sync_phase: *sync_phase,
                        stereo_phase: *stereo_phase,
                        retrigger: *retrigger,
                        waveform: *waveform,
                        pulse_width: *pulse_width,
                        dry: *dry,
                        main_out: *main_out,
                    });
                    p.process(l, r, bpm());
                }
            }
            FxRun::Fuzz(p) => {
                if let AudioFx::FuzzWah {
                    comp_on, comp_ratio, fuzz_on, fuzz_gain, fuzz_tone, wah_on, wah_type,
                    auto_gain, relative_q, wah_level, depth, attack, release, range, range_min,
                    range_max, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(FuzzWahParams {
                        comp_on: *comp_on,
                        comp_ratio: *comp_ratio,
                        fuzz_on: *fuzz_on,
                        fuzz_gain: *fuzz_gain,
                        fuzz_tone: *fuzz_tone,
                        wah_on: *wah_on,
                        wah_type: *wah_type,
                        auto_gain: *auto_gain,
                        relative_q: *relative_q,
                        wah_level: *wah_level,
                        depth: *depth,
                        attack: *attack,
                        release: *release,
                        range: *range,
                        range_min: *range_min,
                        range_max: *range_max,
                    });
                    p.process(l, r);
                }
            }
            FxRun::Spectral(p) => {
                if let AudioFx::SpectralGate {
                    threshold, speed, cf_mod, bw_mod, center_freq, bandwidth, low_level,
                    super_energy, sub_energy, high_level, gain, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(SpectralGateParams {
                        threshold: *threshold,
                        speed: *speed,
                        cf_mod: *cf_mod,
                        bw_mod: *bw_mod,
                        center_freq: *center_freq,
                        bandwidth: *bandwidth,
                        low_level: *low_level,
                        super_energy: *super_energy,
                        sub_energy: *sub_energy,
                        high_level: *high_level,
                        gain: *gain,
                    });
                    p.process(l, r);
                }
            }
            FxRun::EvocFb(p) => {
                if let AudioFx::EvocFilterbank {
                    low_freq, high_freq, bands, formant_shift, lowest_mode, highest_mode,
                    resonance, boost_a, boost_b, slope, fade_ab, level_a, level_b, shift_lfo_int,
                    shift_lfo_rate, shift_lfo_wave, fade_lfo_int, fade_lfo_rate, fade_lfo_wave,
                    overdrive, level, stereo_mode, width, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(EvocFilterbankParams {
                        low_freq: *low_freq,
                        high_freq: *high_freq,
                        bands: *bands,
                        formant_shift: *formant_shift,
                        lowest_mode: *lowest_mode,
                        highest_mode: *highest_mode,
                        resonance: *resonance,
                        boost_a: *boost_a,
                        boost_b: *boost_b,
                        slope: *slope,
                        fade_ab: *fade_ab,
                        level_a: *level_a,
                        level_b: *level_b,
                        shift_lfo_int: *shift_lfo_int,
                        shift_lfo_rate: *shift_lfo_rate,
                        shift_lfo_wave: *shift_lfo_wave,
                        fade_lfo_int: *fade_lfo_int,
                        fade_lfo_rate: *fade_lfo_rate,
                        fade_lfo_wave: *fade_lfo_wave,
                        overdrive: *overdrive,
                        level: *level,
                        stereo_mode: *stereo_mode,
                        width: *width,
                    });
                    p.process(l, r);
                }
            }
            FxRun::EvocTo(p) => {
                if let AudioFx::EvocTrackOsc {
                    synthesis_in, bands, fm_ratio, fm_int, coarse_tune, fine_tune, pitch_quantize,
                    quantize_glide, root, scale, max_track, low_freq, high_freq, lowest_mode,
                    highest_mode, formant_stretch, formant_shift, resonance, shift_int, pitch_int,
                    lfo_rate, lfo_wave, signal, level, stereo_mode, width, track_mode, osc_wave,
                    fixed_note, ana, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(EvocTrackOscParams {
                        synthesis_in: *synthesis_in,
                        bands: *bands,
                        fm_ratio: *fm_ratio,
                        fm_int: *fm_int,
                        coarse_tune: *coarse_tune,
                        fine_tune: *fine_tune,
                        pitch_quantize: *pitch_quantize,
                        quantize_glide: *quantize_glide,
                        root: *root,
                        scale: *scale,
                        max_track: *max_track,
                        low_freq: *low_freq,
                        high_freq: *high_freq,
                        lowest_mode: *lowest_mode,
                        highest_mode: *highest_mode,
                        formant_stretch: *formant_stretch,
                        formant_shift: *formant_shift,
                        resonance: *resonance,
                        shift_int: *shift_int,
                        pitch_int: *pitch_int,
                        lfo_rate: *lfo_rate,
                        lfo_wave: *lfo_wave,
                        signal: *signal,
                        level: *level,
                        stereo_mode: *stereo_mode,
                        width: *width,
                        track_mode: *track_mode,
                        osc_wave: *osc_wave,
                        fixed_note: *fixed_note,
                        ana: *ana,
                    });
                    p.process(l, r, key);
                }
            }
            FxRun::Binaural(p) => {
                if let AudioFx::BinauralPost { compensation_mode, ctc_angle, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(BinauralParams {
                        compensation_mode: *compensation_mode,
                        ctc_angle: *ctc_angle,
                    });
                    p.process(l, r);
                }
            }
            FxRun::DirMix(p) => {
                if let AudioFx::DirectionMixer {
                    input, direction, spread, split, crossover, direction_high, spread_high,
                    direction_low, spread_low, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(DirectionMixerParams {
                        input: *input,
                        direction: *direction,
                        spread: *spread,
                        split: *split,
                        crossover: *crossover,
                        direction_high: *direction_high,
                        spread_high: *spread_high,
                        direction_low: *direction_low,
                        spread_low: *spread_low,
                    });
                    p.process(l, r);
                }
            }
            FxRun::Spread(p) => {
                if let AudioFx::StereoSpread {
                    lower_intensity, upper_intensity, lower_freq, upper_freq, order, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(StereoSpreadParams {
                        lower_intensity: *lower_intensity,
                        upper_intensity: *upper_intensity,
                        lower_freq: *lower_freq,
                        upper_freq: *upper_freq,
                        order: *order,
                    });
                    p.process(l, r);
                }
            }
            FxRun::LegacyAverb(p) => {
                if let AudioFx::LegacyAverb {
                    predelay_ms, reflectivity, room_size, density_time, mix, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(AverBParams {
                        predelay_ms: *predelay_ms,
                        reflectivity: *reflectivity,
                        room_size: *room_size,
                        density_time: *density_time,
                        mix: *mix,
                    });
                    p.process(l, r);
                }
            }
            FxRun::LegacyBass(p) => {
                if let AudioFx::LegacyBassAmp {
                    model, pre_gain, bass, mid, treble, mid_freq, output, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(LegacyBassAmpParams {
                        model: *model,
                        pre_gain: *pre_gain,
                        bass: *bass,
                        mid: *mid,
                        treble: *treble,
                        mid_freq: *mid_freq,
                        output: *output,
                    });
                    p.process(l, r);
                }
            }
            FxRun::LegacyDeEsser(p) => {
                if let AudioFx::LegacyDeEsser {
                    detector_freq, sensitivity, monitor, suppressor_freq, strength, smoothing, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(LegacyDeEsserParams {
                        detector_freq: *detector_freq,
                        sensitivity: *sensitivity,
                        monitor: *monitor,
                        suppressor_freq: *suppressor_freq,
                        strength: *strength,
                        smoothing: *smoothing,
                    });
                    p.process(l, r);
                }
            }
            FxRun::LegacyDenoiser(p) => {
                if let AudioFx::LegacyDenoiser {
                    threshold, reduce, noise_type, smooth_freq, smooth_time, smooth_transition, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(LegacyDenoiserParams {
                        threshold: *threshold,
                        reduce: *reduce,
                        noise_type: *noise_type,
                        smooth_freq: *smooth_freq,
                        smooth_time: *smooth_time,
                        smooth_transition: *smooth_transition,
                    });
                    p.process(l, r);
                }
            }
            FxRun::LegacyDucker(p) => {
                if let AudioFx::LegacyDucker {
                    ducking, amount, threshold, attack, hold, release, lookahead, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(LegacyDuckerParams {
                        ducking: *ducking,
                        amount: *amount,
                        threshold: *threshold,
                        attack: *attack,
                        hold: *hold,
                        release: *release,
                        lookahead: *lookahead,
                    });
                    p.process(l, r, key);
                }
            }
            FxRun::LegacyDjEq(p) => {
                if let AudioFx::LegacyDjEq { high_shelf, freq, q, gain, low_shelf, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(LegacyDjEqParams {
                        high_shelf: *high_shelf,
                        freq: *freq,
                        q: *q,
                        gain: *gain,
                        low_shelf: *low_shelf,
                    });
                    p.process(l, r);
                }
            }
            FxRun::LegacyFatEq(p) => {
                if let AudioFx::LegacyFatEq { band_on, gain, freq, q, band_type, master, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(LegacyFatEqParams {
                        band_on: *band_on,
                        gain: *gain,
                        freq: *freq,
                        q: *q,
                        band_type: *band_type,
                        master: *master,
                    });
                    p.process(l, r);
                }
            }
            FxRun::LegacySingleEq(p) => {
                if let AudioFx::LegacySingleEq {
                    eq_type, gain, freq, q, order, smoothing, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(LegacySingleEqParams {
                        eq_type: *eq_type,
                        gain: *gain,
                        freq: *freq,
                        q: *q,
                        order: *order,
                        smoothing: *smoothing,
                    });
                    p.process(l, r);
                }
            }
            FxRun::LegacySilverEq(p) => {
                if let AudioFx::LegacySilverEq {
                    high_shelf, high_freq, freq, q, gain, low_shelf, low_freq, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(LegacySilverEqParams {
                        high_shelf: *high_shelf,
                        high_freq: *high_freq,
                        freq: *freq,
                        q: *q,
                        gain: *gain,
                        low_shelf: *low_shelf,
                        low_freq: *low_freq,
                    });
                    p.process(l, r);
                }
            }
            FxRun::LegacyGroove(p) => {
                if let AudioFx::LegacyGroove {
                    source, grain_ms, grid, swing, accent, bpm, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(LegacyGrooveParams {
                        source: *source,
                        grain_ms: *grain_ms,
                        grid: *grid,
                        swing: *swing,
                        accent: *accent,
                        bpm: *bpm,
                    });
                    p.process(l, r);
                }
            }
            FxRun::LegacyGuitar(p) => {
                if let AudioFx::LegacyGuitarAmp {
                    amp_model, eq_model, speaker, gain, bass, mids, treble, presence, master,
                    output, tremolo_on, trem_vib, tremolo_rate, tremolo_depth, sync, bpm,
                    reverb_on, reverb_type, reverb_level, mic_position, mic_type, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(LegacyGuitarAmpParams {
                        amp_model: *amp_model,
                        eq_model: *eq_model,
                        speaker: *speaker,
                        gain: *gain,
                        bass: *bass,
                        mids: *mids,
                        treble: *treble,
                        presence: *presence,
                        master: *master,
                        output: *output,
                        tremolo_on: *tremolo_on,
                        trem_vib: *trem_vib,
                        tremolo_rate: *tremolo_rate,
                        tremolo_depth: *tremolo_depth,
                        sync: *sync,
                        bpm: *bpm,
                        reverb_on: *reverb_on,
                        reverb_type: *reverb_type,
                        reverb_level: *reverb_level,
                        mic_position: *mic_position,
                        mic_type: *mic_type,
                    });
                    p.process(l, r);
                }
            }
            FxRun::LegacySpeech(p) => {
                if let AudioFx::LegacySpeech {
                    denoise, mic_correction, mic_model, voice_enhance, enhance_mode, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(LegacySpeechParams {
                        denoise: *denoise,
                        mic_correction: *mic_correction,
                        mic_model: *mic_model,
                        voice_enhance: *voice_enhance,
                        enhance_mode: *enhance_mode,
                    });
                    p.process(l, r);
                }
            }
            FxRun::Amp(p) => {
                if let AudioFx::AmpDesigner {
                    model, amp, cabinet, eq_type, gain, presence, master, bass, mids, treble,
                    output, reverb_on, reverb_type, reverb_level, trem_on, trem_vib, depth,
                    speed, sync, mic_type, mic_x, mic_y, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(AmpDesignerParams {
                        model: *model,
                        amp: *amp,
                        cabinet: *cabinet,
                        eq_type: *eq_type,
                        gain: *gain,
                        presence: *presence,
                        master: *master,
                        bass: *bass,
                        mids: *mids,
                        treble: *treble,
                        output: *output,
                        reverb_on: *reverb_on,
                        reverb_type: *reverb_type,
                        reverb_level: *reverb_level,
                        trem_on: *trem_on,
                        trem_vib: *trem_vib,
                        depth: *depth,
                        speed: *speed,
                        sync: *sync,
                        mic_type: *mic_type,
                        mic_x: *mic_x,
                        mic_y: *mic_y,
                    });
                    p.process_bpm(l, r, bpm());
                }
            }
            FxRun::BassAmp(p) => {
                if let AudioFx::BassAmpDesigner {
                    amp, cabinet, channel, bright, gain, master, output, eq_on, bass, mids,
                    treble, low_sw, mid123, high_sw, di_boost, di_hf_cut, di_tone, di_tone_on,
                    blend, comp_on, comp_hard, comp_amount, comp_gain, add_eq_on, add_eq_type,
                    add_eq_post, graphic, hi_gain, hi_freq, hi_q, lo_gain, lo_freq, lo_q,
                    mic_type, mic_x, mic_y, ..
                } = f
                {
                    p.set_sample_rate(sr);
                    p.set_params(BassAmpDesignerParams {
                        amp: *amp,
                        cabinet: *cabinet,
                        channel: *channel,
                        bright: *bright,
                        gain: *gain,
                        master: *master,
                        output: *output,
                        eq_on: *eq_on,
                        bass: *bass,
                        mids: *mids,
                        treble: *treble,
                        low_sw: *low_sw,
                        mid123: *mid123,
                        high_sw: *high_sw,
                        di_boost: *di_boost,
                        di_hf_cut: *di_hf_cut,
                        di_tone: *di_tone,
                        di_tone_on: *di_tone_on,
                        blend: *blend,
                        comp_on: *comp_on,
                        comp_hard: *comp_hard,
                        comp_amount: *comp_amount,
                        comp_gain: *comp_gain,
                        add_eq_on: *add_eq_on,
                        add_eq_type: *add_eq_type,
                        add_eq_post: *add_eq_post,
                        graphic: *graphic,
                        hi_gain: *hi_gain,
                        hi_freq: *hi_freq,
                        hi_q: *hi_q,
                        lo_gain: *lo_gain,
                        lo_freq: *lo_freq,
                        lo_q: *lo_q,
                        mic_type: *mic_type,
                        mic_x: *mic_x,
                        mic_y: *mic_y,
                    });
                    p.process(l, r);
                }
            }
            FxRun::Stomp(p) => {
                if let AudioFx::Stomp { pedal, p: vals, .. } = f {
                    p.set_sample_rate(sr);
                    p.configure_pedal(*pedal, vals);
                    p.process(l, r);
                }
            }
            FxRun::Board(p) => {
                if let AudioFx::Pedalboard { slots, params, bus, macros, .. } = f {
                    p.set_sample_rate(sr);
                    let mut items: Vec<BoardItem> = Vec::with_capacity(slots.len());
                    for (si, &s) in slots.iter().enumerate() {
                        let vals = params.get(si).map(|v| v.as_slice()).unwrap_or(&[]);
                        match s {
                            0 => {}
                            BOARD_SPLITTER => items.push(BoardItem::Splitter {
                                mode: vals.first().copied().unwrap_or(0.0) as u8,
                                freq: vals.get(1).copied().unwrap_or(800.0),
                            }),
                            BOARD_MIXER => items.push(BoardItem::Mixer {
                                mode: vals.first().copied().unwrap_or(1.0) as u8,
                                mix: vals.get(1).copied().unwrap_or(50.0) * 0.01,
                                pan_a: vals.get(2).copied().unwrap_or(50.0),
                                pan_b: vals.get(3).copied().unwrap_or(50.0),
                            }),
                            _ => {
                                let id = (s - 1) as usize;
                                if id >= PEDALS {
                                    continue;
                                }
                                let defs = stomp_params(id);
                                let mut v = if vals.is_empty() {
                                    stomp_defaults(id)
                                } else {
                                    vals.to_vec()
                                };
                                v.resize(defs.len(), 0.0);
                                // Macro A–H: bersaglio `slot*32 + parametro + 1`.
                                for m in macros.iter() {
                                    let t = m[0].round().max(0.0) as usize;
                                    if t == 0 {
                                        continue;
                                    }
                                    let mslot = (t - 1) / 32;
                                    let mparam = (t - 1) % 32;
                                    if mslot != si || mparam >= defs.len() {
                                        continue;
                                    }
                                    let d = &defs[mparam];
                                    let frac = (m[1] * 0.01).clamp(0.0, 1.0);
                                    v[mparam] = if d.log && d.min > 0.0 && d.max > d.min {
                                        d.min * (d.max / d.min).powf(frac)
                                    } else {
                                        d.min + (d.max - d.min) * frac
                                    };
                                }
                                items.push(BoardItem::Pedal {
                                    id: id as u8,
                                    params: v,
                                    bus: bus.get(si).copied().unwrap_or(0),
                                });
                            }
                        }
                    }
                    p.set_board(&items);
                    p.process(l, r);
                }
            }
            FxRun::Phat(p) => {
                if let AudioFx::PhatFx { params, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(*params);
                    p.process(l, r);
                }
            }
            FxRun::Remix(p) => {
                if let AudioFx::RemixFx { params, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(*params);
                    p.process(l, r);
                }
            }
            FxRun::Step(p) => {
                if let AudioFx::StepFx { params, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(params.clone());
                    p.process(l, r);
                }
            }
            FxRun::Breaker(p) => {
                if let AudioFx::BeatBreaker { params, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(params.clone());
                    p.process(l, r);
                }
            }
            FxRun::Mastering(p) => {
                if let AudioFx::MasteringAssistant { params, .. } = f {
                    p.set_sample_rate(sr);
                    p.set_params(*params);
                    p.process(l, r);
                    // Grafici della finestra: spettro, curva EQ e misure.
                    for k in 0..SPEC_BANDS {
                        wr_spec(ti, si, k, p.spec[k] * 60.0 - 60.0);
                    }
                    for (k, v) in p.curve().iter().enumerate() {
                        wr_curve(ti, si, k, *v);
                    }
                    wr(ti, si, R_LUFS_M, p.lufs_m);
                    wr(ti, si, R_LUFS_S, p.lufs_s);
                    wr(ti, si, R_LUFS_I, p.lufs_i);
                    wr(ti, si, R_CORR, p.corr);
                }
            }
            FxRun::Pass => slot_pass(l, r, f),
            FxRun::None => {}
        }
    }
}

/// Runtime degli slot «Effetti di Sonora» di un canale (traccia o Stereo Out).
pub struct FxEffState {
    runs: Vec<FxRun>,
    sr: f32,
    /// Stato per slot: bypass, livellamento parametri, cronologia d'ingresso.
    slots: Vec<SlotState>,
    tmp_l: Vec<f32>,
    tmp_r: Vec<f32>,
}

impl Default for FxEffState {
    fn default() -> Self {
        FxEffState { runs: Vec::new(), sr: 0.0, slots: Vec::new(), tmp_l: Vec::new(), tmp_r: Vec::new() }
    }
}

/// Campioni di ingresso tenuti mentre lo slot è in bypass: alla riaccensione
/// l'effetto riparte da zero e viene «scaldato» con questa cronologia, così
/// linee di ritardo, grani e lookahead contengono già il segnale recente
/// (niente gradino quando arriva il primo campione ritardato).
const SLOT_HIST: usize = 8192;
/// Passo del livellamento: i parametri cambiano ogni 16 campioni.
const SMOOTH_SUB: usize = 16;

struct SlotHist {
    l: Vec<f32>,
    r: Vec<f32>,
    pos: usize,
    len: usize,
}

impl SlotHist {
    fn push(&mut self, l: &[f32], r: &[f32]) {
        for (a, b) in l.iter().zip(r) {
            self.l[self.pos] = *a;
            self.r[self.pos] = *b;
            self.pos = (self.pos + 1) % SLOT_HIST;
        }
        self.len = (self.len + l.len().min(r.len())).min(SLOT_HIST);
    }
}

/// Livellamento generico dei parametri di guadagno e mix di uno slot.
///
/// Gli effetti leggono i parametri a ogni blocco: un salto del valore
/// (automazione a gradino, clic su una manopola) diventava un gradino di
/// guadagno. Qui i parametri «continui di livello» (vedi [`smoothed_param`])
/// seguono il valore di destinazione con costante di ~20 ms; durante la
/// rampa lo slot elabora sottoblocchi di 16 campioni con una copia di
/// lavoro dell'effetto. Fuori dalla rampa non costa nulla.
struct ParamSmooth {
    kind: u8,
    mask: Vec<bool>,
    cur: Vec<f32>,
    work: Option<AudioFx>,
    ramping: bool,
}

/// Parametro da livellare: guadagni, livelli, mix, drive, tono, profondità.
/// Esclusi interruttori e menu (0/1 senza unità) e i parametri che
/// ricostruiscono tabelle costose (tempi, dimensioni).
pub fn smoothed_param(p: &BuiltinParam) -> bool {
    let unit = p.unit.trim();
    let int = |v: f32| v.fract() == 0.0;
    // Interruttori e menu: senza unità, estremi interi e pochi valori.
    if unit.is_empty() && int(p.min) && int(p.max) && int(p.default) && p.max - p.min <= 8.0 {
        return false;
    }
    if ["Mode", "Type", "Model", "Sync", "Comp", "Link"].iter().any(|k| p.en.contains(k)) {
        return false;
    }
    const KEYS: [&str; 12] =
        ["Mix", "Level", "Gain", "Volume", "Output", "Drive", "Wet", "Dry", "Trim", "Tone", "Depth", "Input"];
    let named = KEYS.iter().any(|k| p.en.contains(k));
    named && (unit == "dB" || unit == "%" || unit.is_empty())
}

impl ParamSmooth {
    fn new() -> Self {
        ParamSmooth { kind: u8::MAX, mask: Vec::new(), cur: Vec::new(), work: None, ramping: false }
    }

    /// Allinea lo stato al valore di destinazione (nessuna rampa).
    fn snap(&mut self, f: &AudioFx) {
        let ps = AudioFx::params(f.kind());
        self.kind = f.kind();
        self.mask = ps.iter().map(smoothed_param).collect();
        self.cur = (0..ps.len()).map(|i| f.get_param(i as u8).unwrap_or(ps[i].default)).collect();
        self.ramping = false;
    }

    fn process(
        &mut self, run: &mut FxRun, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32,
        key: Option<(&[f32], &[f32])>,
    ) {
        if self.kind != f.kind() {
            self.snap(f);
            run.slot(ti, si, l, r, f, sr, key);
            return;
        }
        let ps = AudioFx::params(f.kind());
        let mut active = false;
        for i in 0..ps.len() {
            if !self.mask[i] {
                continue;
            }
            let t = f.get_param(i as u8).unwrap_or(ps[i].default);
            if (t - self.cur[i]).abs() > 1e-5 * (ps[i].max - ps[i].min).abs().max(1e-6) {
                active = true;
                break;
            }
        }
        if !active {
            self.ramping = false;
            run.slot(ti, si, l, r, f, sr, key);
            return;
        }
        // Inizio rampa: copia di lavoro aggiornata (anche i campi non
        // parametrici, per esempio la IR di Space Designer).
        if !self.ramping || self.work.as_ref().map(|w| w.kind() != f.kind()).unwrap_or(true) {
            self.work = Some(f.clone());
            self.ramping = true;
        }
        let Some(w) = self.work.as_mut() else { return };
        for i in 0..ps.len() {
            if !self.mask[i] {
                if let Some(v) = f.get_param(i as u8) {
                    w.set_param_raw(i as u8, v);
                }
            }
        }
        w.set_enabled(true);
        let k = 1.0 - (-(SMOOTH_SUB as f32) / (0.020 * sr.max(1.0))).exp();
        let n = l.len().min(r.len());
        let mut a = 0;
        while a < n {
            let b = (a + SMOOTH_SUB).min(n);
            for i in 0..ps.len() {
                if !self.mask[i] {
                    continue;
                }
                let t = f.get_param(i as u8).unwrap_or(ps[i].default);
                let eps = 1e-5 * (ps[i].max - ps[i].min).abs().max(1e-6);
                let c = &mut self.cur[i];
                *c += (t - *c) * k;
                if (t - *c).abs() <= eps {
                    *c = t;
                }
                w.set_param_raw(i as u8, *c);
            }
            let kk = key.map(|(kl, kr)| {
                (&kl[a.min(kl.len())..b.min(kl.len())], &kr[a.min(kr.len())..b.min(kr.len())])
            });
            run.slot(ti, si, &mut l[a..b], &mut r[a..b], w, sr, kk);
            a = b;
        }
    }
}

struct SlotState {
    /// Quota «attivo» (0..1); -1 = non ancora visto.
    on: f32,
    sm: ParamSmooth,
    hist: Option<Box<SlotHist>>,
}

impl SlotState {
    fn new() -> Self {
        SlotState { on: -1.0, sm: ParamSmooth::new(), hist: None }
    }
}

/// Un passo di uno slot: bypass con dissolvenza, riaccensione «scaldata»,
/// parametri livellati.
fn slot_step(
    run: &mut FxRun, st: &mut SlotState, tmp_l: &mut Vec<f32>, tmp_r: &mut Vec<f32>, ti: usize, si: usize,
    l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32, key: Option<(&[f32], &[f32])>,
) {
    let en = f.enabled();
    if st.on < 0.0 {
        st.on = if en { 1.0 } else { 0.0 };
    }
    let n = l.len().min(r.len());
    if !en && st.on == 0.0 {
        // In bypass: tiene solo la cronologia d'ingresso.
        let h = st.hist.get_or_insert_with(|| {
            Box::new(SlotHist { l: vec![0.0; SLOT_HIST], r: vec![0.0; SLOT_HIST], pos: 0, len: 0 })
        });
        h.push(&l[..n], &r[..n]);
        return;
    }
    if !run.matches(f.kind()) {
        *run = FxRun::of(f.kind());
    }
    let t = if en { 1.0 } else { 0.0 };
    if st.on == t {
        st.sm.process(run, ti, si, l, r, f, sr, key);
        return;
    }
    // Riaccensione: stato nuovo, scaldato con l'ingresso recente (uscita scartata).
    if en && st.on == 0.0 {
        if let Some(h) = st.hist.as_mut() {
            *run = FxRun::of(f.kind());
            st.sm.snap(f);
            let start = (h.pos + SLOT_HIST - h.len) % SLOT_HIST;
            let mut done = 0;
            while done < h.len {
                let m = (h.len - done).min(256);
                tmp_l.clear();
                tmp_r.clear();
                for j in 0..m {
                    let p = (start + done + j) % SLOT_HIST;
                    tmp_l.push(h.l[p]);
                    tmp_r.push(h.r[p]);
                }
                run.slot(ti, si, &mut tmp_l[..], &mut tmp_r[..], f, sr, None);
                done += m;
            }
            h.len = 0;
        }
    }
    tmp_l.clear();
    tmp_l.extend_from_slice(&l[..n]);
    tmp_r.clear();
    tmp_r.extend_from_slice(&r[..n]);
    st.sm.process(run, ti, si, &mut tmp_l[..], &mut tmp_r[..], f, sr, key);
    // Dissolvenza di 10 ms (lineare: dry e wet sono di solito correlati).
    let step = 1.0 / (0.010 * sr).max(1.0);
    for i in 0..n {
        st.on = if t > st.on { (st.on + step).min(1.0) } else { (st.on - step).max(0.0) };
        let g = st.on;
        l[i] = l[i] * (1.0 - g) + tmp_l[i] * g;
        r[i] = r[i] * (1.0 - g) + tmp_r[i] * g;
    }
}

impl FxEffState {
    /// Elabora la lista `sfx` senza chiave esterna (segnale interno).
    pub fn process(&mut self, ti: usize, l: &mut [f32], r: &mut [f32], sr: f32, sfx: &[AudioFx]) {
        self.process_key(ti, l, r, sr, sfx, None);
    }

    /// Elabora la lista `sfx` (con l'automazione già applicata dal chiamante). `key` è il segnale
    /// della chiave sidechain esterna (L, R), se una traccia è scelta come sorgente.
    pub fn process_key(&mut self, ti: usize, l: &mut [f32], r: &mut [f32], sr: f32, sfx: &[AudioFx], key: Option<(&[f32], &[f32])>) {
        if self.sr != sr {
            self.sr = sr;
            self.runs.clear();
            self.slots.clear();
        }
        while self.runs.len() < sfx.len() {
            self.runs.push(FxRun::None);
        }
        self.runs.truncate(sfx.len());
        while self.slots.len() < sfx.len() {
            self.slots.push(SlotState::new());
        }
        self.slots.truncate(sfx.len());
        for (si, f) in sfx.iter().enumerate() {
            slot_step(&mut self.runs[si], &mut self.slots[si], &mut self.tmp_l, &mut self.tmp_r, ti, si, l, r, f, sr, key);
        }
    }

    /// Elabora il solo slot `si` della catena (formato Dual mono: un'istanza per lato) con le
    /// letture dal vivo pubblicate all'indice `ti` e allo slot `si`.
    pub fn process_slot(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], sr: f32, f: &AudioFx, key: Option<(&[f32], &[f32])>) {
        if self.sr != sr {
            self.sr = sr;
            self.runs.clear();
            self.slots.clear();
        }
        if self.runs.is_empty() {
            self.runs.push(FxRun::None);
        }
        if self.slots.is_empty() {
            self.slots.push(SlotState::new());
        }
        slot_step(&mut self.runs[0], &mut self.slots[0], &mut self.tmp_l, &mut self.tmp_r, ti, si, l, r, f, sr, key);
    }

    /// Azzera gli stati DSP (a Start o alla chiusura del progetto).
    pub fn reset(&mut self) {
        self.runs.clear();
        self.slots.clear();
    }
}

/// Gain, I/O, Down Mixer: nessuno stato DSP.
fn slot_pass(l: &mut [f32], r: &mut [f32], f: &AudioFx) {
    match f {
        AudioFx::Gain { gain_db, phase_l, phase_r, balance, swap_lr, mono, .. } => {
            let g = db_to_lin(*gain_db);
            // Balance: attenua il canale opposto (a -1 solo sinistro, a +1 solo destro).
            let (bl, br) = if *balance < 0.0 {
                (1.0, (1.0 + balance).clamp(0.0, 1.0))
            } else {
                ((1.0 - balance).clamp(0.0, 1.0), 1.0)
            };
            for i in 0..l.len() {
                let mut a = l[i] * g * if *phase_l { -1.0 } else { 1.0 };
                let mut b = r[i] * g * if *phase_r { -1.0 } else { 1.0 };
                // Balance prima dello scambio (come nel manuale).
                a *= bl;
                b *= br;
                if *swap_lr && !*mono {
                    std::mem::swap(&mut a, &mut b);
                }
                if *mono {
                    let m = (a + b) * 0.5;
                    a = m;
                    b = m;
                }
                l[i] = a;
                r[i] = b;
            }
        }
        AudioFx::DownMixer { gain_db, format, level_l, level_r, level_mono, .. } => {
            let g = db_to_lin(*gain_db);
            // −60 dB è il fondo scala degli slider: trattato come muto.
            let lv = |db: f32| if db <= -59.5 { 0.0 } else { db_to_lin(db) };
            match format {
                1 => {
                    // Destinazione mono: somma dei due canali a −6 dB.
                    let gm = g * lv(*level_mono);
                    for i in 0..l.len() {
                        let m = (l[i] + r[i]) * 0.5 * gm;
                        l[i] = m;
                        r[i] = m;
                    }
                }
                _ => {
                    // Destinazione stereo: un livello per canale.
                    let gl = g * lv(*level_l);
                    let gr = g * lv(*level_r);
                    for i in 0..l.len() {
                        l[i] *= gl;
                        r[i] *= gr;
                    }
                }
            }
        }
        _ => {}
    }
}

// ── Runtime: EQ ─────────────────────────────────────────────────────────────

/// Scrive una curva appresa del Match EQ (src: 0 sorgente, 1 riferimento).
fn wr_learn(ti: usize, si: usize, src: usize, k: usize, v: f32) {
    let i = (ti.min(127) * MAX_FX_SLOTS + si) * 16 + src * 8 + k;
    FX_LEARN[i].store(v.to_bits(), Ordering::Relaxed);
}

/// Analyzer FFT del Channel EQ (manuale: FFT con bande logaritmiche; risoluzione 2048/4096/8192
/// punti; Peak o RMS; decadimento in dB/s). Un'analisi ogni 1024 campioni.
struct EqAn {
    ffts: [Fft; 3],
    ring: Vec<f32>,
    wpos: usize,
    cnt: usize,
    re: Vec<f32>,
    im: Vec<f32>,
    val: Vec<f32>,
}

impl EqAn {
    const HOP: usize = 1024;
    fn new() -> EqAn {
        EqAn { ffts: [Fft::new(2048), Fft::new(4096), Fft::new(8192)], ring: vec![0.0; 8192], wpos: 0, cnt: 0, re: vec![0.0; 8192], im: vec![0.0; 8192], val: vec![-200.0; EQ_AN_BANDS] }
    }
    fn feed(&mut self, ti: usize, si: usize, l: &[f32], r: &[f32], sr: f32, eq: &ChannelEq) {
        for i in 0..l.len() {
            self.ring[self.wpos] = 0.5 * (l[i] + r[i]);
            self.wpos = (self.wpos + 1) % 8192;
            self.cnt += 1;
            if self.cnt >= Self::HOP {
                self.cnt = 0;
                self.analyze(sr, eq);
                let b = (ti.min(127) * MAX_FX_SLOTS + si) * EQ_AN_BANDS;
                for (k, v) in self.val.iter().enumerate() {
                    FX_EQAN[b + k].store(v.to_bits(), Ordering::Relaxed);
                }
            }
        }
    }
    /// Frequenza al centro della banda `k`.
    fn band_hz(k: usize) -> f32 {
        20.0 * 1000f32.powf((k as f32 + 0.5) / EQ_AN_BANDS as f32)
    }
    fn analyze(&mut self, sr: f32, eq: &ChannelEq) {
        let ri = (eq.an_res as usize).min(2);
        let n = 2048 << ri;
        for i in 0..n {
            let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos();
            self.re[i] = self.ring[(self.wpos + 8192 - n + i) % 8192] * w;
            self.im[i] = 0.0;
        }
        self.ffts[ri].forward(&mut self.re[..n], &mut self.im[..n]);
        // Ampiezza di una sinusoide: |X| · 4 / n con la finestra di Hann.
        let pw = |k: usize, re: &[f32], im: &[f32]| (re[k] * re[k] + im[k] * im[k]) * (16.0 / (n * n) as f32);
        let dt = Self::HOP as f32 / sr;
        for k in 0..EQ_AN_BANDS {
            let (f0, f1) = (20.0 * 1000f32.powf(k as f32 / EQ_AN_BANDS as f32), 20.0 * 1000f32.powf((k + 1) as f32 / EQ_AN_BANDS as f32));
            let (b0, b1) = ((f0 * n as f32 / sr).ceil() as usize, (f1 * n as f32 / sr).floor() as usize);
            let p = if b1 >= b0 && b1 < n / 2 {
                // Peak: bin più forte della banda; RMS: media della potenza.
                let it = (b0..=b1).map(|b| pw(b, &self.re, &self.im));
                if eq.an_rms { it.clone().sum::<f32>() / (b1 - b0 + 1) as f32 } else { it.fold(0.0, f32::max) }
            } else {
                // Banda più stretta di un bin (bassi): interpolazione fra i due bin vicini.
                let x = Self::band_hz(k) * n as f32 / sr;
                let i0 = (x.floor() as usize).clamp(1, n / 2 - 2);
                let t = (x - i0 as f32).clamp(0.0, 1.0);
                pw(i0, &self.re, &self.im) * (1.0 - t) + pw(i0 + 1, &self.re, &self.im) * t
            };
            let db = 10.0 * p.max(1e-20).log10();
            let prev = self.val[k];
            self.val[k] = if db >= prev {
                if eq.an_rms { prev.max(-200.0) + (db - prev.max(-200.0)) * 0.5 } else { db }
            } else if eq.an_decay <= 0.0 {
                prev
            } else {
                (prev - eq.an_decay * dt).max(db)
            };
        }
    }
}

/// Analizzatore di spettro dei display degli EQ (32 bande log 40 Hz…20 kHz).
struct Spec {
    fft: Fft,
    ring: Vec<f32>,
    wpos: usize,
    cnt: usize,
    re: Vec<f32>,
    im: Vec<f32>,
    win: Vec<f32>,
    smooth: [f32; SPEC_BANDS],
    /// 0 Peak, 1 Slow RMS, 2 Fast RMS (MultiMeter).
    smode: u8,
    /// Analyzer del Channel EQ (solo negli slot di Channel EQ).
    eqa: Option<Box<EqAn>>,
}

impl Spec {
    fn new() -> Spec {
        Spec {
            fft: Fft::new(512),
            ring: vec![0.0; 512],
            wpos: 0,
            cnt: 0,
            re: vec![0.0; 512],
            im: vec![0.0; 512],
            win: (0..512).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / 511.0).cos()).collect(),
            smooth: [0.0; SPEC_BANDS],
            smode: 0,
            eqa: None,
        }
    }
    fn new_eq() -> Spec {
        let mut s = Spec::new();
        s.eqa = Some(Box::new(EqAn::new()));
        s
    }
    /// Analyzer del Channel EQ (risoluzione, modo, decadimento dai parametri di Logic).
    fn feed_eq(&mut self, ti: usize, si: usize, l: &[f32], r: &[f32], sr: f32, eq: &ChannelEq) {
        if let Some(a) = &mut self.eqa {
            a.feed(ti, si, l, r, sr, eq);
        }
    }
    fn set_mode(&mut self, mode: u8) {
        self.smode = mode.min(2);
    }
    fn feed(&mut self, ti: usize, si: usize, l: &[f32], r: &[f32], sr: f32) {
        self.feed_det(ti, si, l, r, sr, 3);
    }
    /// Alimenta l'analizzatore scegliendo il canale (0 L, 1 R, 2 LRmax, 3 Mono).
    fn feed_det(&mut self, ti: usize, si: usize, l: &[f32], r: &[f32], sr: f32, det: u8) {
        for i in 0..l.len() {
            let s = match det {
                0 => l[i],
                1 => r[i],
                2 => {
                    if l[i].abs() >= r[i].abs() {
                        l[i]
                    } else {
                        r[i]
                    }
                }
                _ => (l[i] + r[i]) * 0.5,
            };
            self.ring[self.wpos] = s;
            self.wpos = (self.wpos + 1) % 512;
            self.cnt += 1;
            if self.cnt >= 512 {
                self.cnt = 0;
                self.analyze(ti, si, sr);
            }
        }
    }
    fn analyze(&mut self, ti: usize, si: usize, sr: f32) {
        for i in 0..512 {
            self.re[i] = self.ring[(self.wpos + i) % 512] * self.win[i];
            self.im[i] = 0.0;
        }
        self.fft.forward(&mut self.re, &mut self.im);
        let (f0, f1) = (40.0f32, 20000.0f32);
        let log_span = (f1 / f0).ln();
        let mut mags = [0.0f32; SPEC_BANDS];
        for k in 1..256 {
            let f = k as f32 * sr / 512.0;
            if f < f0 * 0.7 || f > f1 * 1.4 {
                continue;
            }
            let band = (((f / f0).ln() / log_span).clamp(0.0, 1.0) * (SPEC_BANDS - 1) as f32 + 0.5) as usize;
            let m = (self.re[k] * self.re[k] + self.im[k] * self.im[k]).sqrt() / 128.0;
            mags[band] = mags[band].max(m);
        }
        for (k, m) in mags.iter().enumerate() {
            let db = lin_to_db(*m);
            let prev = self.smooth[k];
            let nv = match self.smode {
                // Peak: attacco immediato, rilascio lento.
                0 => {
                    if db > prev {
                        db
                    } else {
                        prev + (db - prev) * 0.25
                    }
                }
                // Slow RMS: media lenta.
                1 => prev + (db - prev) * 0.2,
                // Fast RMS: media più rapida.
                _ => prev + (db - prev) * 0.55,
            };
            self.smooth[k] = nv;
            wr_spec(ti, si, k, nv);
        }
    }
}

/// Bande del Channel EQ corrispondenti ai parametri dell'EQ vintage scelto.
fn vintage_bands(f: &AudioFx) -> ([chaneq::Band; 12], usize) {
    let mut out: [chaneq::Band; 12] = std::array::from_fn(|_| chaneq::Band::default());
    let mut n = 0usize;
    let AudioFx::VintageEq {
        model, c_eq_on, c_lowcut_on, c_lowcut_hz, c_low_on, c_low_gain, c_low_hz,
        c_mid_on, c_mid_gain, c_mid_hz, c_high_on, c_high_gain,
        g_eq_on, g_tune, g_bands,
        t_up_on, t_low_boost, t_low_atten, t_low_hz, t_high_boost, t_high_bw, t_high_hz,
        t_high_atten, t_atten_sel_hz, t_low_on, t_llow_hz, t_low_peak, t_dip_hz, t_dip,
        t_lhigh_hz, t_high_peak, ..
    } = f else { return (out, 0) };
    let on = |v: f32| v >= 0.5;
    let mut push = |kind: chaneq::BandKind, freq: f32, gain: f32, q: f32| {
        if n < 12 && gain.abs() > 0.005 {
            out[n] = chaneq::Band { on: true, kind, freq, gain, q };
            n += 1;
        }
    };
    match *model {
        1 => {
            if on(*g_eq_on) {
                // Accordatura proporzionale di tutte le bande (semitoni).
                let ratio = 2f32.powf(*g_tune / 12.0);
                const BASE: [f32; 10] = [31.5, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
                for k in 0..10 {
                    let g = g_bands[k];
                    // Q proporzionale: banda larga a basso guadagno, stretta ad alto guadagno.
                    let q = 0.9 + 2.6 * (g.abs() / 12.0).min(1.0);
                    push(chaneq::BandKind::Peak, BASE[k] * ratio, g, q);
                }
            }
        }
        2 => {
            if on(*t_up_on) {
                // Sezione alta: shelf bassi, campana alti con larghezza regolabile, shelf di attenuazione.
                push(chaneq::BandKind::LowShelf, *t_low_hz, t_low_boost - t_low_atten, 0.7);
                if *t_high_boost > 0.005 {
                    let q = 0.5 + 2.0 * (1.0 - t_high_bw.clamp(0.0, 1.0));
                    push(chaneq::BandKind::Peak, *t_high_hz, *t_high_boost, q);
                }
                push(chaneq::BandKind::HighShelf, *t_atten_sel_hz, -*t_high_atten, 0.7);
            }
            if on(*t_low_on) {
                // Sezione bassa: picco bassi, dip e picco alti.
                push(chaneq::BandKind::LowShelf, *t_llow_hz, *t_low_peak, 0.7);
                push(chaneq::BandKind::Peak, *t_dip_hz, -*t_dip, 1.0);
                push(chaneq::BandKind::Peak, *t_lhigh_hz, *t_high_peak, 0.9);
            }
        }
        _ => {
            if on(*c_eq_on) {
                if *c_lowcut_on {
                    // Taglio bassi a 18 dB/ottava: 12 dB + 6 dB in cascata.
                    push(chaneq::BandKind::LowCut, *c_lowcut_hz, 12.0, 0.707);
                    push(chaneq::BandKind::LowCut, *c_lowcut_hz * 0.7, 6.0, 0.707);
                }
                if on(*c_low_on) {
                    push(chaneq::BandKind::LowShelf, *c_low_hz, *c_low_gain, 0.7);
                }
                if on(*c_mid_on) {
                    push(chaneq::BandKind::Peak, *c_mid_hz, *c_mid_gain, 1.0);
                }
                if on(*c_high_on) {
                    // Shelf alti fisso a 12 kHz, come l'unità originale.
                    push(chaneq::BandKind::HighShelf, 12000.0, *c_high_gain, 0.7);
                }
            }
        }
    }
    (out, n)
}

/// Saturazione dello stadio d'uscita (Smooth, Punchy, Silky).
fn vintage_saturate(x: f32, model: u8) -> f32 {
    match model {
        1 => {
            // Punchy: asimmetrica, con armoniche pari (il DC viene rimosso dopo).
            let y = x + 0.12 * x * x;
            (y * 1.2).tanh() / 1.2
        }
        2 => {
            // Silky: valvolare morbida, leggera asimmetria.
            x.tanh() * (1.0 + 0.04 * x)
        }
        _ => {
            // Smooth: saturazione simmetrica, prevalentemente armoniche dispari.
            (x * 1.4).tanh() / 1.4
        }
    }
}

/// EQ vintage: Console, Graphic e Tube, stadio d'uscita saturabile, fase naturale o lineare.
struct VintageRun {
    b: [[BqChain; 12]; 2],
    eq: ChannelEq,
    lp: LpRun,
    nbands: usize,
    key: Vec<f32>,
    /// Blocco DC dello stadio Punchy: [ingresso precedente, uscita precedente] per canale.
    dc: [[f32; 2]; 2],
}

impl VintageRun {
    fn new() -> VintageRun {
        VintageRun {
            b: [(); 2].map(|_| std::array::from_fn(|_| BqChain::default())),
            eq: ChannelEq { bands: Vec::new(), master_db: 0.0, q_couple: false, ..Default::default() },
            lp: LpRun::new(),
            nbands: 0,
            key: Vec::new(),
            dc: [[0.0; 2]; 2],
        }
    }
    fn process(&mut self, _ti: usize, _si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
        let (model, drive, out_model, linear, vol) = match f {
            AudioFx::VintageEq { model, drive_db, out_model, linear_phase, volume_db, .. } => {
                (*model, *drive_db, *out_model, *linear_phase, *volume_db)
            }
            _ => return,
        };
        let (bands, n) = vintage_bands(f);
        // Chiave dei filtri: modello, fase e bande effettive.
        let mut changed = self.key.len() != 3 + n * 4;
        if !changed {
            let mut it = self.key.iter();
            changed |= *it.next().unwrap() != model as f32;
            changed |= *it.next().unwrap() != linear as u8 as f32;
            changed |= *it.next().unwrap() != sr;
            for bd in &bands[..n] {
                changed |= *it.next().unwrap() != bd.freq;
                changed |= *it.next().unwrap() != bd.gain;
                changed |= *it.next().unwrap() != bd.q;
                changed |= *it.next().unwrap() != bd.kind as u8 as f32;
            }
        }
        if changed {
            self.key.clear();
            self.key.extend_from_slice(&[model as f32, linear as u8 as f32, sr]);
            for bd in &bands[..n] {
                self.key.extend_from_slice(&[bd.freq, bd.gain, bd.q, bd.kind as u8 as f32]);
            }
            self.nbands = n;
            self.eq = ChannelEq { bands: bands[..n].to_vec(), master_db: 0.0, q_couple: false, ..Default::default() };
            if linear {
                self.lp.reset();
                self.lp.design(&self.eq, sr);
            } else {
                for ch in 0..2 {
                    for k in 0..12 {
                        if k < n {
                            self.b[ch][k].set(chaneq::band_coeffs(&bands[k], sr));
                        } else {
                            self.b[ch][k].set(Vec::new());
                        }
                    }
                }
            }
        }
        // Filtri: fase lineare via OLA, altrimenti biquad in cascata.
        if linear {
            let lp = &mut self.lp;
            lp.process(l, r, &self.eq, sr);
        } else {
            let n = self.nbands.min(12);
            for i in 0..l.len() {
                let mut a = l[i];
                let mut b = r[i];
                for k in 0..n {
                    a = self.b[0][k].process(a);
                    b = self.b[1][k].process(b);
                }
                l[i] = a;
                r[i] = b;
            }
        }
        // Volume e stadio d'uscita.
        let vg = db_to_lin(vol);
        let dg = db_to_lin(drive);
        // Output Model «Off» (3) spegne lo stadio d'uscita
        let sat = drive > 0.01 && out_model != 3;
        for i in 0..l.len() {
            let mut a = l[i] * vg;
            let mut b = r[i] * vg;
            if sat {
                a = vintage_saturate(a * dg, out_model) / dg;
                b = vintage_saturate(b * dg, out_model) / dg;
                if out_model == 1 {
                    // Rimuove la continua introdotta dalla saturazione asimmetrica.
                    let ya = a - self.dc[0][0] + 0.999 * self.dc[0][1];
                    let yb = b - self.dc[1][0] + 0.999 * self.dc[1][1];
                    self.dc[0] = [a, ya];
                    self.dc[1] = [b, yb];
                    a = ya;
                    b = yb;
                }
            }
            l[i] = a;
            r[i] = b;
        }
    }
}
/// Curva effettiva del Match EQ: Apply, Ease-In/Out e limiti di boost/taglio.
fn match_curve(f: &AudioFx) -> [f32; 8] {
    let AudioFx::MatchEq {
        freqs, gains, apply, ease_in_on, ease_in_lo, ease_in_hi,
        ease_out_on, ease_out_lo, ease_out_hi, limit_boost_on, limit_boost_db,
        limit_cut_on, limit_cut_db, ..
    } = f else { return [0.0; 8] };
    let a = apply / 100.0;
    let mut out = [0.0f32; 8];
    for k in 0..8 {
        let mut g = gains[k] * a;
        let fr = freqs[k].max(1.0);
        // Ease-In: 0 dB sotto il limite basso, curva piena sopra quello alto.
        if *ease_in_on {
            let lo = ease_in_lo.min(*ease_in_hi).max(1.0);
            let hi = ease_in_lo.max(*ease_in_hi).max(1.0);
            g *= ramp(fr, lo, hi);
        }
        // Ease-Out: curva piena sotto il limite basso, 0 dB sopra quello alto.
        if *ease_out_on {
            let lo = ease_out_lo.min(*ease_out_hi).max(1.0);
            let hi = ease_out_lo.max(*ease_out_hi).max(1.0);
            g *= 1.0 - ramp(fr, lo, hi);
        }
        if *limit_boost_on {
            g = g.min(*limit_boost_db);
        }
        if *limit_cut_on {
            g = g.max(-*limit_cut_db);
        }
        out[k] = g;
    }
    out
}

/// Rampa logaritmica 0→1 tra due frequenze.
fn ramp(f: f32, lo: f32, hi: f32) -> f32 {
    if hi <= lo * 1.0001 {
        return if f >= hi { 1.0 } else { 0.0 };
    }
    ((f / lo).ln() / (hi / lo).ln()).clamp(0.0, 1.0)
}

/// Match EQ: otto bande campana, apprendimento dello spettro medio e fase lineare.
struct MatchRun {
    bq: [[BqChain; 8]; 2],
    fft: Fft,
    ring: Vec<f32>,
    wpos: usize,
    cnt: usize,
    re: Vec<f32>,
    im: Vec<f32>,
    win: Vec<f32>,
    /// Accumulatore per sorgente (0) e riferimento (1).
    acc: [[f64; 8]; 2],
    accw: [[f64; 8]; 2],
    eq: ChannelEq,
    lp: LpRun,
    key: Vec<f32>,
    /// Ultimo profilo salvato applicato (per ripristinarlo alla riapertura).
    seed: Vec<f32>,
}

impl MatchRun {
    fn new() -> MatchRun {
        MatchRun {
            bq: [(); 2].map(|_| std::array::from_fn(|_| BqChain::default())),
            fft: Fft::new(2048),
            ring: vec![0.0; 2048],
            wpos: 0,
            cnt: 0,
            re: vec![0.0; 2048],
            im: vec![0.0; 2048],
            win: (0..2048).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / 2047.0).cos()).collect(),
            acc: [[0.0; 8]; 2],
            accw: [[0.0; 8]; 2],
            eq: ChannelEq { bands: Vec::new(), master_db: 0.0, q_couple: false, ..Default::default() },
            lp: LpRun::new(),
            key: Vec::new(),
            seed: Vec::new(),
        }
    }
    fn process(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
        let (freqs, qs, learn, smoothing, trim, match_on, phase, msrc, mref) = match f {
            AudioFx::MatchEq {
                freqs, qs, learn, smoothing, trim_db, match_on, phase,
                learn_src, learn_ref, ..
            } => (*freqs, *qs, *learn, *smoothing, *trim_db, *match_on, *phase, *learn_src, *learn_ref),
            _ => return,
        };
        // Ripristina il profilo appreso salvato nel progetto (se presente).
        let seed: Vec<f32> = msrc.iter().chain(mref.iter()).copied().collect();
        if seed != self.seed {
            self.seed = seed;
            if msrc.iter().chain(mref.iter()).any(|v| *v > -90.0) {
                for (src, arr) in [(0usize, msrc), (1, mref)] {
                    for k in 0..8 {
                        wr_learn(ti, si, src, k, arr[k]);
                        self.acc[src][k] = if arr[k] > -90.0 {
                            10f64.powf(arr[k] as f64 / 10.0)
                        } else {
                            0.0
                        };
                        self.accw[src][k] = if arr[k] > -90.0 { 1.0 } else { 0.0 };
                    }
                }
            }
        }
        // Action menu: azzeramento dello spettro appreso.
        let slot = ti.min(127) * MAX_FX_SLOTS + si;
        let cmd = FX_LEARN_CMD[slot].swap(0, Ordering::Relaxed);
        if cmd != 0 {
            for src in 0..2 {
                if cmd & (1 << src) != 0 {
                    self.acc[src] = [0.0; 8];
                    self.accw[src] = [0.0; 8];
                    for k in 0..8 {
                        wr_learn(ti, si, src, k, -96.0);
                    }
                }
            }
        }
        // Apprendimento: spettro medio del segnale in ingresso (prima dell'EQ).
        if learn > 0 {
            for i in 0..l.len() {
                self.ring[self.wpos] = (l[i] + r[i]) * 0.5;
                self.wpos = (self.wpos + 1) % 2048;
                self.cnt += 1;
                if self.cnt >= 1024 {
                    self.cnt = 0;
                    self.learn_hop(ti, si, sr, learn, smoothing, &freqs);
                }
            }
        }
        let gains = match_curve(f);
        let linear = phase == 1;
        let key = [&freqs[..], &gains[..], &qs[..], &[sr, match_on as u8 as f32, phase as f32]].concat();
        if key_changed(&mut self.key, &key) && match_on {
            if linear {
                self.eq = ChannelEq {
                    bands: (0..8)
                        .map(|k| chaneq::Band {
                            on: true,
                            kind: chaneq::BandKind::Peak,
                            freq: freqs[k],
                            gain: gains[k],
                            q: qs[k],
                        })
                        .collect(),
                    master_db: 0.0,
                    q_couple: false,
                    ..Default::default()
                };
                self.lp.reset();
                self.lp.design(&self.eq, sr);
            } else {
                for c in 0..2 {
                    for k in 0..8 {
                        self.bq[c][k].set(vec![rbj(5, freqs[k], gains[k], qs[k], sr)]);
                    }
                }
            }
        }
        let t = db_to_lin(trim);
        if match_on {
            if linear {
                self.lp.process(l, r, &self.eq, sr);
            } else {
                for i in 0..l.len() {
                    let mut a = l[i];
                    let mut b = r[i];
                    for k in 0..8 {
                        a = self.bq[0][k].process(a);
                        b = self.bq[1][k].process(b);
                    }
                    l[i] = a;
                    r[i] = b;
                }
            }
        }
        if (t - 1.0).abs() > 1e-6 {
            for i in 0..l.len() {
                l[i] *= t;
                r[i] *= t;
            }
        }
    }
    fn learn_hop(&mut self, ti: usize, si: usize, sr: f32, learn: u8, smoothing: f32, freqs: &[f32; 8]) {
        let start = self.wpos;
        for i in 0..2048 {
            self.re[i] = self.ring[(start + i) % 2048] * self.win[i];
            self.im[i] = 0.0;
        }
        self.fft.forward(&mut self.re, &mut self.im);
        // Confini delle 8 bande: punti medi tra le frequenze centrali.
        let mut edges = [0.0f32; 9];
        for k in 0..7 {
            edges[k + 1] = (freqs[k] + freqs[k + 1]) * 0.5;
        }
        edges[8] = 1e9;
        let mut e = [0.0f64; 8];
        let mut w = [0.0f64; 8];
        for b in 1..1024 {
            let ff = b as f32 * sr / 2048.0;
            let m = (self.re[b] * self.re[b] + self.im[b] * self.im[b]) as f64;
            for k in 0..8 {
                if ff >= edges[k] && ff < edges[k + 1] {
                    e[k] += m;
                    w[k] += 1.0;
                    break;
                }
            }
        }
        // Media mobile esponenziale: `smoothing` è la costante di tempo in secondi.
        let alpha = ((1024.0 / sr) / smoothing.max(0.05)).min(1.0) as f64;
        let src = (learn as usize - 1).min(1);
        for k in 0..8 {
            if w[k] > 0.0 {
                self.acc[src][k] += (e[k] / w[k] - self.acc[src][k]) * alpha;
                self.accw[src][k] += (1.0 - self.accw[src][k]) * alpha;
            }
            let db = if self.accw[src][k] > 1e-9 && self.acc[src][k] > 0.0 {
                10.0 * (self.acc[src][k] / self.accw[src][k]).log10() as f32
            } else {
                -96.0
            };
            wr_learn(ti, si, src, k, db);
        }
    }
}

/// Slot con Channel EQ (fase minima a 8 bande).
fn slot_eq(ti: usize, si: usize, p: &mut EqProc, sp: &mut Spec, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
    let AudioFx::ChannelEq { eq, .. } = f else { return };
    p.configure(eq, sr);
    // Analyzer di Logic: prima (Pre EQ) o dopo (Post EQ) l'equalizzazione, solo se acceso.
    if eq.analyzer && !eq.an_post {
        sp.feed_eq(ti, si, l, r, sr, eq);
    }
    if !p.is_flat() {
        for i in 0..l.len() {
            let (a, b) = p.process(l[i], r[i]);
            l[i] = a;
            r[i] = b;
        }
    }
    if eq.analyzer && eq.an_post {
        sp.feed_eq(ti, si, l, r, sr, eq);
    }
    sp.feed(ti, si, l, r, sr);
}

/// Slot con EQ a fase lineare (OLA).
fn slot_lp(ti: usize, si: usize, p: &mut LpRun, sp: &mut Spec, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
    let AudioFx::LinearPhaseEq { eq, .. } = f else { return };
    p.process(l, r, eq, sr);
    let m = db_to_lin(eq.master_db);
    if (m - 1.0).abs() > 1e-6 {
        for i in 0..l.len() {
            l[i] *= m;
            r[i] *= m;
        }
    }
    sp.feed(ti, si, l, r, sr);
}

/// Slot con Match EQ.
fn slot_match(ti: usize, si: usize, p: &mut MatchRun, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
    p.process(ti, si, l, r, f, sr);
}

/// Slot con EQ a banda singola.
fn slot_single(_ti: usize, _si: usize, p: &mut [BqChain; 2], l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
    let (kind, freq, gain, q) = match f {
        AudioFx::SingleBandEq { kind, freq, gain_db, q, .. } => (*kind, *freq, *gain_db, *q),
        _ => return,
    };
    let mut co: Vec<Coef> = Vec::new();
    match kind {
        0 => {
            // Taglio bassi: passa-alto 12 dB/ottava.
            let c = rbj(1, freq, 0.0, 0.707, sr);
            co.push(c);
            co.push(c);
        }
        4 => {
            // Taglio alti: passa-basso 12 dB/ottava.
            let c = rbj(0, freq, 0.0, 0.707, sr);
            co.push(c);
            co.push(c);
        }
        1 => co.push(rbj(3, freq, gain, q, sr)),
        3 => co.push(rbj(4, freq, gain, q, sr)),
        _ => co.push(rbj(5, freq, gain, q, sr)),
    }
    let same = p[0].coefs.len() == co.len() && p[0].coefs.iter().zip(&co).all(|(a, b)| a.b == b.b && a.a == b.a);
    if !same {
        p[0].set(co.clone());
        p[1].set(co);
    }
    for i in 0..l.len() {
        l[i] = p[0].process(l[i]);
        r[i] = p[1].process(r[i]);
    }
}

/// Slot con EQ vintage.
fn slot_vintage(ti: usize, si: usize, p: &mut VintageRun, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
    p.process(ti, si, l, r, f, sr);
}

/// Misuratori: picco, RMS, correlazione e sonorità K-ponderata.
/// Bande dell'istogramma del Loudness Range (0,1 LU da −70 a 0 LUFS).
const LRA_BINS: usize = 700;

/// Interpolazione cubica di Catmull-Rom (true peak a 4×).
#[inline]
fn catmull(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * (2.0 * p1
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

struct MeterRun {
    pk_l: f32,
    pk_r: f32,
    /// True peak interpolato.
    tp_l: f32,
    tp_r: f32,
    /// Campioni precedenti per l'interpolazione cubica.
    z1_l: f32,
    z2_l: f32,
    z1_r: f32,
    z2_r: f32,
    /// Peak hold e relativi timer (secondi).
    hold_l: f32,
    hold_r: f32,
    ms_l: f32,
    ms_r: f32,
    lr: f32,
    /// Storia della correlazione (per la barra di movimento).
    corr_hist: [f32; TRACE_PTS],
    corr_pos: usize,
    corr_min: f32,
    corr_t: f64,
    /// Catene K-ponderazione (pre-emphasis + passa-alto RLB).
    k: [[BqChain; 2]; 2],
    kms_l: f32,
    kms_r: f32,
    sms_l: f32,
    sms_r: f32,
    il: f64,
    icnt: f64,
    /// Istogramma della sonorità a breve termine per il Loudness Range.
    hist: Vec<u32>,
    hist_t: f64,
    /// Analizzatore del MultiMeter.
    spec: Spec,
    key: Vec<f32>,
}

impl MeterRun {
    fn new() -> MeterRun {
        MeterRun {
            pk_l: 0.0,
            pk_r: 0.0,
            tp_l: 0.0,
            tp_r: 0.0,
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
            hold_l: 0.0,
            hold_r: 0.0,
            ms_l: 0.0,
            ms_r: 0.0,
            lr: 0.0,
            corr_hist: [0.0; TRACE_PTS],
            corr_pos: 0,
            corr_min: 1.0,
            corr_t: 0.0,
            k: [(); 2].map(|_| [BqChain::default(), BqChain::default()]),
            kms_l: 0.0,
            kms_r: 0.0,
            sms_l: 0.0,
            sms_r: 0.0,
            il: 0.0,
            icnt: 0.0,
            hist: vec![0; LRA_BINS],
            hist_t: 0.0,
            spec: Spec::new(),
            key: Vec::new(),
        }
    }

    /// Loudness Range (LU) dall'istogramma, con gating relativo a −20 LU.
    fn lra(&self) -> f32 {
        let mut sum = 0.0f64;
        let mut n = 0.0f64;
        for (i, &c) in self.hist.iter().enumerate() {
            if c > 0 {
                let v = -70.0 + (i as f32 + 0.5) * 0.1;
                sum += v as f64 * c as f64;
                n += c as f64;
            }
        }
        if n < 2.0 {
            return 0.0;
        }
        let rel = (sum / n) as f32 - 20.0;
        let mut total = 0.0f64;
        for (i, &c) in self.hist.iter().enumerate() {
            let v = -70.0 + (i as f32 + 0.5) * 0.1;
            if v >= rel {
                total += c as f64;
            }
        }
        if total < 2.0 {
            return 0.0;
        }
        let (mut acc, mut p10, mut p95) = (0.0f64, None, 0.0f32);
        for (i, &c) in self.hist.iter().enumerate() {
            let v = -70.0 + (i as f32 + 0.5) * 0.1;
            if v >= rel && c > 0 {
                acc += c as f64;
                if p10.is_none() && acc >= total * 0.10 {
                    p10 = Some(v);
                }
                if acc >= total * 0.95 {
                    p95 = v;
                    break;
                }
            }
        }
        (p95 - p10.unwrap_or(p95)).max(0.0)
    }

    fn process(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
        let kind = f.kind();
        let need_k = kind == K_LOUDNESS_METER || kind == K_MULTI_METER;
        // Parametri del misuratore corrente.
        let (running, reaction, lvmode) = match f {
            AudioFx::LoudnessMeter { running, .. } => (*running, 1, 0),
            AudioFx::CorrelationMeter { reaction, .. } => (true, *reaction, 0),
            AudioFx::LevelMeter { mode, .. } => (true, 1, *mode),
            _ => (true, 1, 0),
        };
        // Comandi di azzeramento: bit 0 Level Meter, 1 Loudness, 3 Correlation.
        let slot = ti.min(127) * MAX_FX_SLOTS + si;
        let cmd = FX_METER_CMD[slot].fetch_and(!((1 << 0) | (1 << 1) | (1 << 3)), Ordering::Relaxed);
        if cmd & 1 != 0 {
            self.pk_l = 0.0;
            self.pk_r = 0.0;
            self.tp_l = 0.0;
            self.tp_r = 0.0;
            self.z1_l = 0.0;
            self.z2_l = 0.0;
            self.z1_r = 0.0;
            self.z2_r = 0.0;
            self.hold_l = 0.0;
            self.hold_r = 0.0;
        }
        if cmd & 2 != 0 {
            self.il = 0.0;
            self.icnt = 0.0;
            self.hist.iter_mut().for_each(|v| *v = 0);
            self.hist_t = 0.0;
        }
        if cmd & 8 != 0 {
            self.lr = 0.0;
            self.corr_hist = [0.0; TRACE_PTS];
            self.corr_pos = 0;
            self.corr_min = 1.0;
            self.corr_t = 0.0;
        }
        if need_k && key_changed(&mut self.key, &[sr]) {
            let c = [rbj(4, 1500.0, 4.0, 0.707, sr), rbj(1, 38.0, 0.0, 0.5, sr)];
            for ch in 0..2 {
                for (j, co) in c.iter().enumerate() {
                    self.k[ch][j].set(vec![*co]);
                }
            }
        }
        let tp = (-1.0 / (0.15 * sr)).exp(); // decadimento del picco
        let tr = (-1.0 / (0.05 * sr)).exp(); // RMS ~50 ms
        let tc_secs = match reaction {
            0 => 0.1,
            2 => 1.0,
            _ => 0.3,
        };
        let tc = (-1.0 / (tc_secs * sr)).exp(); // correlazione (Reaction)
        let tm = (-1.0 / (0.4 * sr)).exp(); // momentaneo 400 ms
        let ts = (-1.0 / (1.0 * sr)).exp(); // breve ~3 s (approssimato)
        let g70 = 10f32.powf(-70.0 / 10.0);
        for i in 0..l.len() {
            let (xl, xr) = (l[i], r[i]);
            self.pk_l = (self.pk_l * tp).max(xl.abs());
            self.pk_r = (self.pk_r * tp).max(xr.abs());
            // True peak: Catmull-Rom sui quattro campioni attorno al segmento.
            let p3l = if i + 1 < l.len() { l[i + 1] } else { xl };
            let p3r = if i + 1 < r.len() { r[i + 1] } else { xr };
            let mut tpl = self.z1_l.abs().max(xl.abs());
            let mut tpr = self.z1_r.abs().max(xr.abs());
            for k in 1..4 {
                let t = k as f32 * 0.25;
                tpl = tpl.max(catmull(self.z2_l, self.z1_l, xl, p3l, t).abs());
                tpr = tpr.max(catmull(self.z2_r, self.z1_r, xr, p3r, t).abs());
            }
            self.tp_l = (self.tp_l * tp).max(tpl);
            self.tp_r = (self.tp_r * tp).max(tpr);
            self.z2_l = self.z1_l;
            self.z1_l = xl;
            self.z2_r = self.z1_r;
            self.z1_r = xr;
            self.ms_l += (xl * xl - self.ms_l) * (1.0 - tr);
            self.ms_r += (xr * xr - self.ms_r) * (1.0 - tr);
            self.lr += (xl * xr - self.lr) * (1.0 - tc);
            if need_k {
                let kl = self.k[0].iter_mut().fold(xl, |v, b| b.process(v));
                let kr = self.k[1].iter_mut().fold(xr, |v, b| b.process(v));
                self.kms_l += (kl * kl - self.kms_l) * (1.0 - tm);
                self.kms_r += (kr * kr - self.kms_r) * (1.0 - tm);
                self.sms_l += (kl * kl - self.sms_l) * (1.0 - ts);
                self.sms_r += (kr * kr - self.sms_r) * (1.0 - ts);
                if running && self.kms_l + self.kms_r > g70 {
                    self.il += (self.kms_l + self.kms_r) as f64;
                    self.icnt += 1.0;
                }
                // Istogramma della sonorità a breve termine (ogni 100 ms).
                if running {
                    self.hist_t += 1.0 / sr as f64;
                    if self.hist_t >= 0.1 {
                        self.hist_t -= 0.1;
                        let lufs = -0.691 + lin_to_db(self.sms_l + self.sms_r) * 0.5;
                        let bi = (((lufs + 70.0) * 10.0).round() as i32).clamp(0, LRA_BINS as i32 - 1) as usize;
                        self.hist[bi] = self.hist[bi].saturating_add(1);
                    }
                }
            }
            // Storia della correlazione (ogni 100 ms).
            if kind == K_CORRELATION {
                self.corr_t += 1.0 / sr as f64;
                if self.corr_t >= 0.1 {
                    self.corr_t -= 0.1;
                    let c = (self.lr / (self.ms_l.max(1e-12) * self.ms_r.max(1e-12)).sqrt()).clamp(-1.0, 1.0);
                    self.corr_hist[self.corr_pos] = c;
                    self.corr_pos = (self.corr_pos + 1) % TRACE_PTS;
                    self.corr_min = self.corr_min.min(c);
                }
            }
        }
        // Peak hold: valore massimo del tipo selezionato dall'ultimo azzeramento.
        if kind == K_LEVEL_METER {
            let (hl, hr) = match lvmode {
                1 => (self.ms_l.sqrt(), self.ms_r.sqrt()),
                3 | 4 => (self.tp_l, self.tp_r),
                _ => (self.pk_l, self.pk_r),
            };
            self.hold_l = self.hold_l.max(hl);
            self.hold_r = self.hold_r.max(hr);
        }
        let corr = self.lr / (self.ms_l.max(1e-12) * self.ms_r.max(1e-12)).sqrt();
        wr(ti, si, R_PEAK_L, lin_to_db(self.pk_l));
        wr(ti, si, R_PEAK_R, lin_to_db(self.pk_r));
        wr(ti, si, R_TP_L, lin_to_db(self.tp_l));
        wr(ti, si, R_TP_R, lin_to_db(self.tp_r));
        wr(ti, si, R_RMS_L, lin_to_db(self.ms_l.sqrt()));
        wr(ti, si, R_RMS_R, lin_to_db(self.ms_r.sqrt()));
        wr(ti, si, R_CORR, corr.clamp(-1.0, 1.0));
        if kind == K_LEVEL_METER {
            wr(ti, si, R_HOLD_L, lin_to_db(self.hold_l));
            wr(ti, si, R_HOLD_R, lin_to_db(self.hold_r));
        }
        if need_k {
            wr(ti, si, R_LUFS_M, -0.691 + lin_to_db(self.kms_l + self.kms_r) * 0.5);
            wr(ti, si, R_LUFS_S, -0.691 + lin_to_db(self.sms_l + self.sms_r) * 0.5);
            let i_db = if self.icnt > 0.0 {
                -0.691 + 10.0 * (self.il / self.icnt).log10() as f32
            } else {
                -70.0
            };
            wr(ti, si, R_LUFS_I, i_db);
            wr(ti, si, R_LRA, self.lra());
        }
        // Correlazione: storia per la barra di movimento e picco negativo.
        if kind == K_CORRELATION {
            for k in 0..TRACE_PTS {
                let v = self.corr_hist[(self.corr_pos + k) % TRACE_PTS];
                wr_trace(ti, si, k, v, if k == 0 { self.corr_min } else { 0.0 });
            }
        }
        // Goniometro e analizzatore del MultiMeter.
        if kind == K_MULTI_METER {
            let (detect, mode) = match f {
                AudioFx::MultiMeter { detect, mode, .. } => (*detect, *mode),
                _ => (2, 0),
            };
            self.spec.set_mode(mode);
            self.spec.feed_det(ti, si, l, r, sr, detect);
            let n = l.len().max(1);
            for k in 0..TRACE_PTS {
                let start = k * n / TRACE_PTS;
                let end = ((k + 1) * n / TRACE_PTS).max(start + 1).min(n);
                let (mut bl, mut br) = (0.0f32, 0.0f32);
                for i in start..end {
                    if l[i].abs() > bl.abs() {
                        bl = l[i];
                    }
                    if r[i].abs() > br.abs() {
                        br = r[i];
                    }
                }
                wr_trace(ti, si, k, bl.clamp(-1.0, 1.0), br.clamp(-1.0, 1.0));
            }
        }
    }
}

/// BPM Counter: stima del tempo dai picchi d'inviluppo.
struct BpmRun {
    env: f32,
    pev: f32,
    avg: f32,
    last_onset: Option<f64>,
    ivals: Vec<f32>,
    t: f64,
    bpm: f32,
    hold: u32,
    /// Istante dell'ultima misura accettata (per il LED).
    last_change: f64,
}

impl BpmRun {
    fn new() -> BpmRun {
        BpmRun {
            env: 0.0,
            pev: 0.0,
            avg: 0.0,
            last_onset: None,
            ivals: Vec::new(),
            t: 0.0,
            bpm: 0.0,
            hold: 0,
            last_change: 0.0,
        }
    }
    fn process(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
        let mult = match f {
            AudioFx::BpmCounter { mult, .. } => *mult,
            _ => 0,
        };
        // Click sul display: azzera la misura (bit 2 dei comandi dei misuratori).
        let slot = ti.min(127) * MAX_FX_SLOTS + si;
        let cmd = FX_METER_CMD[slot].fetch_and(!(1 << 2), Ordering::Relaxed);
        if cmd & 4 != 0 {
            self.bpm = 0.0;
            self.ivals.clear();
            self.last_onset = None;
            self.last_change = self.t;
            self.hold = 0;
        }
        let ce = (-1.0 / (0.02 * sr)).exp();
        let cm = (-1.0 / (1.5 * sr)).exp();
        for i in 0..l.len() {
            let s = (l[i] * l[i] + r[i] * r[i]).sqrt() * 0.7071;
            self.env += (s - self.env) * (1.0 - ce);
            self.avg += (self.env - self.avg) * (1.0 - cm);
            self.t += 1.0 / sr as f64;
            let thr = (self.avg * 1.3).max(0.02);
            if self.env > thr && self.pev <= thr && self.hold == 0 {
                self.hold = (0.12 * sr) as u32;
                if let Some(lt) = self.last_onset {
                    let iv = (self.t - lt) as f32;
                    if iv > 0.15 && iv < 3.0 {
                        // Il campo di misura del manuale va da 80 a 160 BPM.
                        let mut bpm = 60.0 / iv;
                        while bpm < 80.0 {
                            bpm *= 2.0;
                        }
                        while bpm > 160.0 {
                            bpm /= 2.0;
                        }
                        self.ivals.push(bpm);
                        if self.ivals.len() > 24 {
                            self.ivals.remove(0);
                        }
                        let mut sorted = self.ivals.clone();
                        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                        self.bpm = sorted[sorted.len() / 2];
                        self.last_change = self.t;
                    }
                }
                self.last_onset = Some(self.t);
            }
            self.pev = self.env;
            if self.hold > 0 {
                self.hold -= 1;
            }
        }
        // Pulsanti ÷2 e ×2: agiscono solo sulla visualizzazione.
        let shown = match mult {
            1 => self.bpm * 0.5,
            2 => self.bpm * 2.0,
            _ => self.bpm,
        };
        wr(ti, si, R_BPM, shown);
        // LED: acceso (lampeggiante) durante la misura, spento a misura conclusa.
        let measuring = self.bpm <= 0.0 || self.t - self.last_change < 1.5;
        wr(ti, si, R_BPM_LED, if measuring { 1.0 } else { 0.0 });
    }
}

/// Accordatore: autocorrelazione sul segnale decimato (≈ sr/4).
struct TunerRun {
    ring: Vec<f32>,
    wpos: usize,
    cnt: usize,
    dec: [f32; 4],
    di: usize,
    lvl: f32,
    cents: f32,
    /// Frequenza del La4 impostata dall'utente.
    reference: f32,
    /// Nota MIDI più vicina (0 = nessun segnale).
    keynote: f32,
    rate: f32,
}

impl TunerRun {
    fn new() -> TunerRun {
        TunerRun {
            ring: vec![0.0; 1024],
            wpos: 0,
            cnt: 0,
            dec: [0.0; 4],
            di: 0,
            lvl: 0.0,
            cents: 0.0,
            reference: 440.0,
            keynote: 0.0,
            rate: 0.0,
        }
    }
    fn process(&mut self, ti: usize, si: usize, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
        let (reference, mute) = match f {
            AudioFx::Tuner { reference_hz, mute, .. } => (*reference_hz, *mute),
            _ => return,
        };
        self.reference = reference.clamp(410.0, 470.0);
        if self.rate == 0.0 {
            self.rate = sr / 4.0;
        }
        for i in 0..l.len() {
            let m = (l[i] + r[i]) * 0.5;
            if m.abs() > self.lvl {
                self.lvl = m.abs();
            } else {
                self.lvl += (m.abs() - self.lvl) * 1e-4;
            }
            self.dec[self.di] = m;
            self.di = (self.di + 1) & 3;
            if self.di == 0 {
                let d = (self.dec[0] + self.dec[1] + self.dec[2] + self.dec[3]) * 0.25;
                self.ring[self.wpos] = d;
                self.wpos = (self.wpos + 1) % 1024;
                self.cnt += 1;
                if self.cnt >= 1024 {
                    self.cnt = 0;
                    self.analyze();
                }
            }
        }
        if mute {
            // Mute: silenzia il canale attivo, il rilevamento continua.
            l.fill(0.0);
            r.fill(0.0);
        }
        wr(ti, si, R_CENTS, self.cents);
        wr(ti, si, R_KEYNOTE, self.keynote);
        wr(ti, si, R_TUNE_LVL, lin_to_db(self.lvl));
    }
    fn analyze(&mut self) {
        let n = 1024usize;
        let mut x = [0.0f32; 1024];
        let mut e0 = 0.0f32;
        for j in 0..n {
            x[j] = self.ring[(self.wpos + j) % n];
            e0 += x[j] * x[j];
        }
        if e0 < 1e-5 {
            self.cents = 0.0;
            self.keynote = 0.0;
            return;
        }
        let rate = self.rate.max(1000.0);
        let lag_min = (rate / 550.0) as usize;
        let lag_max = ((rate / 60.0) as usize).min(n / 2);
        let mut best = (0.0f32, 0usize);
        for lag in lag_min.max(2)..lag_max.max(lag_min.max(2) + 1) {
            let mut c = 0.0f32;
            let mut et = 0.0f32;
            for j in 0..n - lag {
                c += x[j] * x[j + lag];
                et += x[j + lag] * x[j + lag];
            }
            let score = c / (e0 * et.max(1e-20)).sqrt();
            if score > best.0 {
                best = (score, lag);
            }
        }
        if best.0 < 0.5 || best.1 == 0 {
            self.cents = 0.0;
            self.keynote = 0.0;
            return;
        }
        // Raffinamento parabolico sul massimo.
        let sc = |lg: usize| -> f32 {
            let mut c = 0.0f32;
            let mut et = 0.0f32;
            for j in 0..n - lg {
                c += x[j] * x[j + lg];
                et += x[j + lg] * x[j + lg];
            }
            c / (e0 * et.max(1e-20)).sqrt()
        };
        let (sm, sp) = (sc(best.1 - 1), sc(best.1 + 1));
        let den = sm - 2.0 * best.0 + sp;
        let d = if den.abs() > 1e-9 { (0.5 * (sm - sp) / den).clamp(-1.0, 1.0) } else { 0.0 };
        let lf = rate / (best.1 as f32 + d);
        let semis = 12.0 * (lf / self.reference.max(1.0)).log2();
        self.cents = ((semis - semis.round()) * 100.0).clamp(-50.0, 50.0);
        // Nota MIDI assoluta (La4 = 69), arrotondata alla più vicina.
        self.keynote = (69.0 + semis).round().clamp(0.0, 127.0);
    }
}

/// Oscillatore di prova: tono stabile o spazzata, forme d'onda e rumori.
struct OscRun {
    ph: f64,
    seed: u64,
    rseed: u64,
    /// Filtri rosa (7 coefficienti) per sinistro e destro decorrelato.
    b: [f32; 7],
    rb: [f32; 7],
    sweep_pos: f32,
    sweeping: bool,
    prev_trigger: bool,
}

/// Correzione polyBLEP per le onde quadre anti-alias.
fn polyblep(t: f64, dt: f64) -> f32 {
    if dt <= 0.0 {
        return 0.0;
    }
    if t < dt {
        let x = t / dt;
        (x + x - x * x - 1.0) as f32
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        (x * x + x + x + 1.0) as f32
    } else {
        0.0
    }
}

impl OscRun {
    fn new() -> OscRun {
        OscRun {
            ph: 0.0,
            seed: 12345,
            rseed: 98765,
            b: [0.0; 7],
            rb: [0.0; 7],
            sweep_pos: 0.0,
            sweeping: false,
            prev_trigger: false,
        }
    }
    fn white(&mut self, second: bool) -> f32 {
        let s = if second { &mut self.rseed } else { &mut self.seed };
        *s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*s >> 33) as f32 / 2147483648.0 - 1.0
    }
    fn pink(&mut self, second: bool) -> f32 {
        let w = self.white(second);
        let b = if second { &mut self.rb } else { &mut self.b };
        b[0] = 0.99886 * b[0] + w * 0.0555179;
        b[1] = 0.99332 * b[1] + w * 0.0750759;
        b[2] = 0.96900 * b[2] + w * 0.1538520;
        b[3] = 0.86650 * b[3] + w * 0.3104856;
        b[4] = 0.55000 * b[4] + w * 0.5329522;
        b[5] = -0.7616 * b[5] - w * 0.0168980;
        let p = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362;
        b[6] = w * 0.115926;
        p * 0.11
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], f: &AudioFx, sr: f32) {
        let (mode, kind, freq, level, mute, dim, decorr, aa, stime, slog, start, end, tmode, trig) = match f {
            AudioFx::TestOscillator {
                mode, kind, freq, level_db, mute_input, dim, decorrelated, anti_aliased,
                sweep_time_s, sweep_log, start_hz, end_hz, trigger_mode, trigger, ..
            } => (
                *mode, *kind, *freq, *level_db, *mute_input > 0.5, *dim, *decorrelated,
                *anti_aliased, *sweep_time_s, *sweep_log, *start_hz, *end_hz, *trigger_mode, *trigger,
            ),
            _ => return,
        };
        if trig && !self.prev_trigger {
            self.sweeping = true;
            self.sweep_pos = 0.0;
        }
        self.prev_trigger = trig;
        let g = db_to_lin(level - if dim { 18.0 } else { 0.0 });
        let dur = (stime.max(0.1) * sr).max(1.0);
        for i in 0..l.len() {
            let f0 = if mode == 1 && self.sweeping {
                let t = self.sweep_pos.clamp(0.0, 1.0);
                let ff = if slog {
                    start * (end / start.max(1.0)).powf(t)
                } else {
                    start + (end - start) * t
                };
                self.sweep_pos += 1.0 / dur;
                if self.sweep_pos >= 1.0 {
                    if tmode == 1 {
                        self.sweep_pos = 0.0;
                    } else {
                        self.sweep_pos = 1.0;
                        self.sweeping = false;
                    }
                }
                ff
            } else {
                freq
            };
            let inc = (f0.clamp(1.0, sr * 0.49) / sr) as f64;
            let (sl, srr) = match kind {
                1 => (self.white(false), self.white(decorr)),
                2 => (self.pink(false), self.pink(decorr)),
                3 => {
                    let mut s = if self.ph < 0.5 { 1.0 } else { -1.0 };
                    if aa {
                        s -= polyblep(self.ph, inc);
                        s += polyblep((self.ph + 0.5) % 1.0, inc);
                    }
                    (s, s)
                }
                4 => {
                    let s = if self.ph < inc { 1.0 } else { 0.0 };
                    (s, s)
                }
                _ => {
                    let s = (std::f32::consts::TAU * self.ph as f32).sin();
                    (s, s)
                }
            };
            let sl = sl * g;
            let srr = srr * g;
            l[i] = if mute { sl } else { l[i] + sl };
            r[i] = if mute { srr } else { r[i] + srr };
            self.ph += inc;
            if self.ph >= 1.0 {
                self.ph -= 1.0;
            }
        }
    }
}
