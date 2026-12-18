//! Delay Designer — delay multitap con 26 tap, ispirato all'omonimo effetto di Logic Pro.
//!
//! Ogni tap ha tempo di ritardo, livello, pan, spread, trasposizione (semitoni + cent),
//! filtro passa-alto/passa-basso con pendenza 6/12 dB e risonanza, mute. I parametri
//! globali sono Sync (griglia musicale e swing), Feedback (tap scelto e livello) e Mix Dry/Wet.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «Delay Designer» (righe 2780–3488 del testo
//! estratto in `tool portable/manuale-effects.txt`).

use std::f32::consts::PI;

use serde::{Deserialize, Serialize};

use super::tape::{note_beats, note_label};

/// Numero massimo di tap.
pub const DD_TAPS: usize = 26;
/// Ritardo massimo (10 secondi, come nel manuale).
pub const DD_MAX_MS: f32 = 10_000.0;
/// Lettere dei tap (A…Z).
pub const DD_LETTERS: [&str; DD_TAPS] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z",
];

/// Parametri di un singolo tap.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DdTap {
    /// Tap attivo.
    pub on: bool,
    /// Tempo di ritardo in ms (0…10000).
    pub delay_ms: f32,
    /// Livello in dB (−60…+6).
    pub level_db: f32,
    /// Pan: 100 = tutto a sinistra, −100 = tutto a destra.
    pub pan: f32,
    /// Larghezza stereo (0 = mono, 100 = invariato, 200 = extra wide).
    pub spread: f32,
    /// Trasposizione attiva.
    pub pitch_on: bool,
    /// Semitoni (−24…24).
    pub transpose: f32,
    /// Fine tune in cent (−100…100).
    pub fine: f32,
    /// Filtro attivo.
    pub filter_on: bool,
    /// Cutoff passa-alto (Hz).
    pub hp_hz: f32,
    /// Cutoff passa-basso (Hz).
    pub lp_hz: f32,
    /// Pendenza: false = 6 dB, true = 12 dB.
    pub slope12: bool,
    /// Risonanza (0–100).
    pub resonance: f32,
    /// Tap muto.
    pub mute: bool,
}

impl Default for DdTap {
    fn default() -> Self {
        DdTap {
            on: false,
            delay_ms: 250.0,
            level_db: 0.0,
            pan: 0.0,
            spread: 100.0,
            pitch_on: false,
            transpose: 0.0,
            fine: 0.0,
            filter_on: false,
            hp_hz: 20.0,
            lp_hz: 20000.0,
            slope12: false,
            resonance: 0.0,
            mute: false,
        }
    }
}

/// Parametri globali e tap di Delay Designer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DelayDesignerParams {
    /// Sync: aggancia i tap alla griglia musicale.
    pub sync: bool,
    /// Valore del menu Grid (0…20, come il menu Note).
    pub grid: u8,
    /// Swing in % (50 = griglia uniforme).
    pub swing: f32,
    /// Feedback attivo.
    pub feedback_on: bool,
    /// Tap usato per il feedback (0…25).
    pub feedback_tap: u8,
    /// Livello del feedback (0–100 %).
    pub feedback_level: f32,
    /// Livello del segnale originale (0–100).
    pub dry: f32,
    /// Livello del segnale elaborato (0–100).
    pub wet: f32,
    /// I 26 tap.
    pub taps: [DdTap; DD_TAPS],
}

impl Default for DelayDesignerParams {
    fn default() -> Self {
        let mut taps = [DdTap::default(); DD_TAPS];
        // Patch iniziale: quattro tap su 1/16 a 120 BPM, livelli decrescenti.
        for (i, t) in taps.iter_mut().enumerate().take(4) {
            t.on = true;
            t.delay_ms = 125.0 * (i as f32 + 1.0);
            t.level_db = -(i as f32) * 3.0;
        }
        DelayDesignerParams {
            sync: false,
            grid: 6, // 1/16
            swing: 50.0,
            feedback_on: false,
            feedback_tap: 0,
            feedback_level: 50.0,
            dry: 100.0,
            wet: 50.0,
            taps,
        }
    }
}

/// Etichetta della griglia (riusa il menu Note: 1/64 … 1/1 con punto e terzina).
pub fn grid_label(idx: u8) -> &'static str {
    note_label(idx)
}

// ── Filtri ──────────────────────────────────────────────────────────────────

/// Biquad RBJ (12 dB/ottava) con stato diretto II trasposto.
#[derive(Clone, Copy, Debug)]
struct Biquad {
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
    fn set_lowpass(&mut self, freq: f32, q: f32, sr: f32) {
        let (w0, cw, alpha) = coeffs(freq, q, sr);
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 - cw) * 0.5 / a0;
        self.b1 = (1.0 - cw) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cw / a0;
        self.a2 = (1.0 - alpha) / a0;
        let _ = w0;
    }

    fn set_highpass(&mut self, freq: f32, q: f32, sr: f32) {
        let (_w0, cw, alpha) = coeffs(freq, q, sr);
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

fn coeffs(freq: f32, q: f32, sr: f32) -> (f32, f32, f32) {
    let f = freq.clamp(10.0, sr * 0.49);
    let w0 = 2.0 * PI * f / sr.max(1.0);
    let cw = w0.cos();
    let q = q.max(0.1);
    let alpha = w0.sin() / (2.0 * q);
    (w0, cw, alpha)
}

/// Filtro di un tap: passa-alto e passa-basso in serie o in parallelo.
#[derive(Clone, Copy, Debug)]
struct TapFilter {
    hp: [Biquad; 2],
    lp: [Biquad; 2],
    /// Stato e coefficiente dei filtri a un polo (pendenza 6 dB).
    hp6_lp: f32,
    lp6_y: f32,
    a_hp6: f32,
    a_lp6: f32,
    hp_hz: f32,
    lp_hz: f32,
    on: bool,
    slope12: bool,
    parallel: bool,
    q: f32,
}

impl Default for TapFilter {
    fn default() -> Self {
        TapFilter {
            hp: [Biquad::default(); 2],
            lp: [Biquad::default(); 2],
            hp6_lp: 0.0,
            lp6_y: 0.0,
            a_hp6: 0.0,
            a_lp6: 0.0,
            hp_hz: 20.0,
            lp_hz: 20000.0,
            on: false,
            slope12: false,
            parallel: false,
            q: 0.707,
        }
    }
}

impl TapFilter {
    fn configure(&mut self, t: &DdTap, sr: f32) {
        self.on = t.filter_on;
        self.hp_hz = t.hp_hz.clamp(10.0, sr * 0.49);
        self.lp_hz = t.lp_hz.clamp(10.0, sr * 0.49);
        self.slope12 = t.slope12;
        self.parallel = self.hp_hz >= self.lp_hz;
        self.q = if t.slope12 {
            0.5 * 24.0f32.powf(t.resonance.clamp(0.0, 100.0) / 100.0)
        } else {
            0.707
        };
        let a = |f: f32| (-2.0 * PI * f / sr.max(1.0)).exp().clamp(0.0, 0.9999);
        self.a_hp6 = a(self.hp_hz);
        self.a_lp6 = a(self.lp_hz);
        self.hp[0].set_highpass(self.hp_hz, self.q, sr);
        self.lp[0].set_lowpass(self.lp_hz, self.q, sr);
    }

    fn reset(&mut self) {
        self.hp[0].reset();
        self.lp[0].reset();
        self.hp6_lp = 0.0;
        self.lp6_y = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        if !self.on {
            return x;
        }
        if self.slope12 {
            return if self.parallel {
                self.hp[0].process(x) + self.lp[0].process(x)
            } else {
                self.lp[0].process(self.hp[0].process(x))
            };
        }
        // Pendenza a un polo: 6 dB/ottava.
        self.hp6_lp = (1.0 - self.a_hp6) * x + self.a_hp6 * self.hp6_lp;
        let h = x - self.hp6_lp;
        self.lp6_y = (1.0 - self.a_lp6) * h + self.a_lp6 * self.lp6_y;
        if self.parallel {
            h + self.lp6_y
        } else {
            self.lp6_y
        }
    }
}

// ── Pitch shifter granulare ─────────────────────────────────────────────────

/// Shifter granulare a due teste con finestra di Hann.
#[derive(Clone)]
struct PitchTap {
    buf: Vec<f32>,
    pos: usize,
    phase: f32,
}

impl PitchTap {
    const GRAIN: usize = 2048;

    fn new() -> Self {
        PitchTap { buf: vec![0.0; Self::GRAIN], pos: 0, phase: 0.0 }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
        self.phase = 0.0;
    }

    /// Scrive `x` e restituisce il segnale trasposto di `ratio`.
    fn process(&mut self, x: f32, ratio: f32) -> f32 {
        let g = Self::GRAIN;
        self.buf[self.pos] = x;
        let p1 = self.phase;
        let p2 = (self.phase + g as f32 * 0.5) % g as f32;
        let read = |buf: &[f32], pos: usize, ph: f32| -> f32 {
            let mut p = pos as f32 - ph;
            while p < 0.0 {
                p += g as f32;
            }
            let i0 = (p as usize).min(g - 1);
            let frac = (p - i0 as f32).clamp(0.0, 1.0);
            let a = buf[i0];
            let b = buf[if i0 + 1 >= g { 0 } else { i0 + 1 }];
            a + (b - a) * frac
        };
        let a = read(&self.buf, self.pos, p1);
        let b = read(&self.buf, self.pos, p2);
        let w1 = (PI * p1 / g as f32).sin();
        let w2 = (PI * p2 / g as f32).sin();
        let out = a * w1 * w1 + b * w2 * w2;
        self.phase += ratio;
        while self.phase >= g as f32 {
            self.phase -= g as f32;
        }
        self.pos += 1;
        if self.pos >= g {
            self.pos = 0;
        }
        out
    }
}

// ── Delay Designer ──────────────────────────────────────────────────────────

/// Processore Delay Designer.
#[derive(Clone)]
pub struct DelayDesigner {
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    pos: usize,
    sr: f32,
    filters: [[TapFilter; 2]; DD_TAPS],
    pitch: [[PitchTap; 2]; DD_TAPS],
    /// Ritardi effettivi smussati (campioni) per tap e canale.
    delay: [[f32; 2]; DD_TAPS],
    primed: bool,
    pub params: DelayDesignerParams,
}

impl DelayDesigner {
    /// Crea il processore al sample rate indicato.
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let n = (sr * (DD_MAX_MS * 0.001 + 0.05)) as usize + 4;
        let mut d = DelayDesigner {
            buf_l: vec![0.0; n],
            buf_r: vec![0.0; n],
            pos: 0,
            sr,
            filters: [[TapFilter::default(); 2]; DD_TAPS],
            pitch: std::array::from_fn(|_| [PitchTap::new(), PitchTap::new()]),
            delay: [[0.0; 2]; DD_TAPS],
            primed: false,
            params: DelayDesignerParams::default(),
        };
        let p = d.params;
        d.set_params(p);
        d
    }

    /// Aggiorna i parametri e i coefficienti dei filtri.
    pub fn set_params(&mut self, p: DelayDesignerParams) {
        self.params = p;
        for (i, t) in p.taps.iter().enumerate() {
            for c in 0..2 {
                self.filters[i][c].configure(t, self.sr);
            }
        }
    }

    /// Cambia sample rate (rialloca linee, filtri e shifter).
    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(1.0);
        if (sr - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr;
        let n = (sr * (DD_MAX_MS * 0.001 + 0.05)) as usize + 4;
        self.buf_l = vec![0.0; n];
        self.buf_r = vec![0.0; n];
        self.pitch = std::array::from_fn(|_| [PitchTap::new(), PitchTap::new()]);
        let p = self.params;
        self.set_params(p);
        self.reset();
    }

    /// Azzera linee, filtri, shifter e smussamento.
    pub fn reset(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.pos = 0;
        self.delay = [[0.0; 2]; DD_TAPS];
        self.primed = false;
        for i in 0..DD_TAPS {
            for c in 0..2 {
                self.filters[i][c].reset();
                self.pitch[i][c].reset();
            }
        }
    }

    /// Passo della griglia in ms per il tempo e la risoluzione indicati.
    pub fn grid_step_ms(bpm: f32, grid: u8) -> f32 {
        note_beats(grid) * 60_000.0 / bpm.max(1.0)
    }

    /// Posizione quantizzata sulla griglia, con swing (%).
    pub fn quantize(ms: f32, step: f32, swing: f32) -> f32 {
        if step <= 0.0 {
            return ms;
        }
        let k = (ms / step).round().max(0.0) as i32;
        let sw = swing.clamp(0.0, 100.0) / 50.0;
        let pairs = k / 2;
        let rem = k % 2;
        (pairs as f32 * (step * sw + step) + rem as f32 * step * sw).clamp(0.0, DD_MAX_MS)
    }

    /// Ritardo effettivo di un tap in ms (quantizzato se Sync è attivo).
    pub fn tap_delay_ms(&self, i: usize, bpm: f32) -> f32 {
        let p = &self.params;
        let t = &p.taps[i.min(DD_TAPS - 1)];
        if p.sync {
            let step = Self::grid_step_ms(bpm, p.grid);
            Self::quantize(t.delay_ms, step, p.swing)
        } else {
            t.delay_ms.clamp(0.0, DD_MAX_MS)
        }
    }

    /// Elabora un blocco stereo in place.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let dry = p.dry.clamp(0.0, 100.0) * 0.01;
        let wet = p.wet.clamp(0.0, 100.0) * 0.01;
        let fb_gain = p.feedback_level.clamp(0.0, 100.0) * 0.01;
        let fb_idx = (p.feedback_tap as usize).min(DD_TAPS - 1);
        let len = self.buf_l.len();
        // Ritardi target in campioni.
        let mut tgt = [[0.0f32; 2]; DD_TAPS];
        for i in 0..DD_TAPS {
            let d = (self.tap_delay_ms(i, bpm) * 0.001 * self.sr).clamp(0.0, (len - 2) as f32);
            tgt[i] = [d, d];
        }
        if !self.primed {
            self.delay = tgt;
            self.primed = true;
        }
        let smooth = (1.0 - (-1.0 / (0.010 * self.sr)).exp()).max(0.0005);
        // Guadagni di pan (equal power) e livelli.
        let mut gain_l = [0.0f32; DD_TAPS];
        let mut gain_r = [0.0f32; DD_TAPS];
        let mut level = [0.0f32; DD_TAPS];
        let mut ratio = [1.0f32; DD_TAPS];
        for i in 0..DD_TAPS {
            let t = &p.taps[i];
            let ang = (100.0 - t.pan.clamp(-100.0, 100.0)) * 0.0025 * PI;
            gain_l[i] = ang.cos();
            gain_r[i] = ang.sin();
            level[i] = if !t.on || t.mute { 0.0 } else { 10f32.powf(t.level_db.clamp(-60.0, 6.0) / 20.0) };
            if t.pitch_on {
                let semis = t.transpose.clamp(-24.0, 24.0) + t.fine.clamp(-100.0, 100.0) * 0.01;
                ratio[i] = 2f32.powf(semis / 12.0);
            }
        }
        for i in 0..n {
            let in_l = l[i];
            let in_r = r[i];
            let mut wl = 0.0f32;
            let mut wr = 0.0f32;
            let mut fbl = 0.0f32;
            let mut fbr = 0.0f32;
            for t in 0..DD_TAPS {
                let tap = &p.taps[t];
                if !tap.on || tap.mute {
                    continue;
                }
                self.delay[t][0] += (tgt[t][0] - self.delay[t][0]) * smooth;
                self.delay[t][1] += (tgt[t][1] - self.delay[t][1]) * smooth;
                let dl = if self.delay[t][0] < 0.5 {
                    in_l
                } else {
                    read_frac(&self.buf_l, self.pos, self.delay[t][0].clamp(0.0, (len - 2) as f32))
                };
                let dr = if self.delay[t][1] < 0.5 {
                    in_r
                } else {
                    read_frac(&self.buf_r, self.pos, self.delay[t][1].clamp(0.0, (len - 2) as f32))
                };
                let mut sl = dl;
                let mut sr_ = dr;
                if tap.pitch_on && (ratio[t] - 1.0).abs() > 1e-4 {
                    sl = self.pitch[t][0].process(sl, ratio[t]);
                    sr_ = self.pitch[t][1].process(sr_, ratio[t]);
                }
                let fl = self.filters[t][0].process(sl);
                let fr = self.filters[t][1].process(sr_);
                // Spread stereo in mid/side.
                let w = tap.spread.clamp(0.0, 200.0) * 0.01;
                let mid = (fl + fr) * 0.5;
                let side = (fl - fr) * 0.5 * w;
                let (tl, tr) = (mid + side, mid - side);
                let ol = tl * gain_l[t] * level[t];
                let or = tr * gain_r[t] * level[t];
                wl += ol;
                wr += or;
                if p.feedback_on && t == fb_idx {
                    fbl = ol * fb_gain;
                    fbr = or * fb_gain;
                }
            }
            self.buf_l[self.pos] = in_l + fbl;
            self.buf_r[self.pos] = in_r + fbr;
            self.pos += 1;
            if self.pos >= len {
                self.pos = 0;
            }
            l[i] = in_l * dry + wl * wet;
            r[i] = in_r * dry + wr * wet;
        }
    }
}

/// Legge la linea ad anello con interpolazione lineare.
fn read_frac(buf: &[f32], pos: usize, d: f32) -> f32 {
    let len = buf.len();
    if len < 2 {
        return 0.0;
    }
    let mut p = pos as f32 - d;
    if p < 0.0 {
        p += len as f32;
    }
    let i0 = (p as usize).min(len - 1);
    let frac = (p - i0 as f32).clamp(0.0, 1.0);
    let a = buf[i0];
    let b = buf[if i0 + 1 >= len { 0 } else { i0 + 1 }];
    a + (b - a) * frac
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48000.0;
    const BPM: f32 = 120.0;

    fn one_tap(delay_ms: f32) -> DelayDesignerParams {
        let mut p = DelayDesignerParams { dry: 0.0, wet: 100.0, ..Default::default() };
        for t in p.taps.iter_mut() {
            *t = DdTap::default();
        }
        p.taps[0] = DdTap { on: true, delay_ms, level_db: 0.0, ..DdTap::default() };
        p
    }

    #[test]
    fn tap_produce_un_eco() {
        let mut d = DelayDesigner::new(SR);
        d.set_params(one_tap(100.0));
        let n = 6000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        d.process(&mut l, &mut r, BPM);
        let at = (0.100 * SR) as usize;
        assert!(l[at].abs() > 0.5, "tap assente: {}", l[at]);
        assert!(r[at].abs() > 0.5, "tap assente a destra");
        assert!(l[at - 10].abs() < 1e-4, "tap in anticipo");
    }

    #[test]
    fn ventisei_tap_sono_supportati() {
        let mut p = one_tap(10.0);
        for (i, t) in p.taps.iter_mut().enumerate() {
            *t = DdTap { on: true, delay_ms: 10.0 + i as f32 * 10.0, level_db: -20.0, ..DdTap::default() };
        }
        let mut d = DelayDesigner::new(SR);
        d.set_params(p);
        let n = 14000;
        let mut l = vec![0.0f32; n];
        l[0] = 1.0;
        let mut r = l.clone();
        d.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.is_finite()), "uscita non finita");
        assert!(l[480].abs() > 1e-4, "il tap A non suona");
        assert!(l[12480].abs() > 1e-4, "il tap Z non suona");
    }

    #[test]
    fn mute_e_livello_controllano_il_tap() {
        let mut p = one_tap(50.0);
        p.taps[0].mute = true;
        let mut d = DelayDesigner::new(SR);
        d.set_params(p);
        let n = 4000;
        let mut l = vec![0.0f32; n];
        l[0] = 1.0;
        let mut r = l.clone();
        d.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.abs() < 1e-9), "il mute non silenzia il tap");
    }

    #[test]
    fn pan_posiziona_il_tap() {
        let mut p = one_tap(50.0);
        p.taps[0].pan = 100.0; // tutto a sinistra
        let mut d = DelayDesigner::new(SR);
        d.set_params(p);
        let n = 4000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        d.process(&mut l, &mut r, BPM);
        let at = 2400;
        assert!(l[at].abs() > 0.5, "pan a sinistra assente: {}", l[at]);
        assert!(r[at].abs() < 1e-6, "il pan a sinistra perde a destra: {}", r[at]);
    }

    #[test]
    fn filtro_passa_basso_attenua_gli_acuti() {
        let mut p = one_tap(50.0);
        p.taps[0].filter_on = true;
        p.taps[0].slope12 = true;
        p.taps[0].lp_hz = 300.0;
        p.taps[0].hp_hz = 20.0;
        let mut d = DelayDesigner::new(SR);
        d.set_params(p);
        let n = 4000;
        let mut l = vec![0.0f32; n];
        for i in 0..480 {
            l[i] = if (i / 4) % 2 == 0 { 1.0 } else { -1.0 };
        }
        let mut r = l.clone();
        d.process(&mut l, &mut r, BPM);
        let tail: f32 = l[2400..].iter().map(|v| v.abs()).sum();
        assert!(tail < 50.0, "il passa-basso non attenua: {}", tail);
    }

    #[test]
    fn sync_quantizza_sulla_griglia() {
        // 1/16 a 120 BPM = 125 ms; 380 ms → 375 ms.
        let step = DelayDesigner::grid_step_ms(BPM, 6);
        assert!((step - 125.0).abs() < 1e-4, "passo griglia errato: {}", step);
        assert!((DelayDesigner::quantize(380.0, step, 50.0) - 375.0).abs() < 1e-4);
        assert!((DelayDesigner::quantize(130.0, step, 50.0) - 125.0).abs() < 1e-4);
    }

    #[test]
    fn swing_allunga_gli_incrementi_dispari() {
        let step = 100.0;
        let straight = DelayDesigner::quantize(300.0, step, 50.0);
        let swung = DelayDesigner::quantize(300.0, step, 66.0);
        assert!((straight - 300.0).abs() < 1e-4);
        assert!(swung > straight, "lo swing non allunga la griglia: {} / {}", swung, straight);
    }

    #[test]
    fn sync_sposta_il_tap_sulla_griglia_nel_dsp() {
        let mut p = one_tap(380.0);
        p.sync = true;
        p.grid = 6; // 1/16 = 125 ms a 120 BPM
        let mut d = DelayDesigner::new(SR);
        d.set_params(p);
        let n = 20000;
        let mut l = vec![0.0f32; n];
        l[0] = 1.0;
        let mut r = l.clone();
        d.process(&mut l, &mut r, BPM);
        let at = (0.375 * SR) as usize;
        assert!(l[at].abs() > 0.5, "tap non quantizzato a 375 ms: {}", l[at]);
    }

    #[test]
    fn feedback_ripete_il_pattern() {
        let mut p = one_tap(50.0);
        p.feedback_on = true;
        p.feedback_tap = 0;
        p.feedback_level = 50.0;
        let mut d = DelayDesigner::new(SR);
        d.set_params(p);
        let n = 8000;
        let mut l = vec![0.0f32; n];
        l[0] = 1.0;
        let mut r = l.clone();
        d.process(&mut l, &mut r, BPM);
        let d1 = 2400;
        let e1 = l[d1].abs();
        let e2 = l[2 * d1].abs();
        assert!(e1 > 0.5, "primo tap debole: {}", e1);
        assert!(e2 > 0.1 && e2 < e1, "feedback non produce repeat: {}", e2);
    }

    #[test]
    fn dry_wet_controllano_il_mix() {
        let mut p = one_tap(50.0);
        p.dry = 0.0;
        p.wet = 0.0;
        let mut d = DelayDesigner::new(SR);
        d.set_params(p);
        let mut l = vec![0.5f32; 512];
        let mut r = vec![-0.5f32; 512];
        d.process(&mut l, &mut r, BPM);
        assert!(l.iter().chain(r.iter()).all(|v| v.abs() < 1e-6));
    }

    #[test]
    fn pitch_trasposto_produce_un_segnale_diverso() {
        let mut p = one_tap(50.0);
        p.taps[0].pitch_on = true;
        p.taps[0].transpose = 12.0;
        let mut d = DelayDesigner::new(SR);
        d.set_params(p);
        let n = 12000;
        let mut l = vec![0.0f32; n];
        for (i, v) in l.iter_mut().enumerate() {
            *v = (2.0 * PI * 440.0 * i as f32 / SR).sin();
        }
        let mut r = l.clone();
        d.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.is_finite()), "pitch non finito");
        let energy: f32 = l[2400..].iter().map(|v| v.abs()).sum();
        assert!(energy > 10.0, "il pitch non produce segnale: {}", energy);
    }

    #[test]
    fn ritardo_massimo_dieci_secondi() {
        let mut d = DelayDesigner::new(44100.0);
        d.set_params(one_tap(9999.0));
        let n = (10.0 * 44100.0) as usize;
        let mut l = vec![0.0f32; n];
        l[0] = 1.0;
        let mut r = l.clone();
        d.process(&mut l, &mut r, 120.0);
        let at = (9.999f32 * 44100.0).round() as usize;
        assert!(l[at].abs() > 0.5, "il tap a 10 s non suona: {}", l[at]);
    }

    #[test]
    fn cambio_sample_rate_rialloca() {
        let mut d = DelayDesigner::new(44100.0);
        d.set_params(one_tap(100.0));
        d.set_sample_rate(96000.0);
        let n = 20000;
        let mut l = vec![0.0f32; n];
        l[0] = 1.0;
        let mut r = l.clone();
        d.process(&mut l, &mut r, 120.0);
        let at = (0.100 * 96000.0) as usize;
        assert!(l[at].abs() > 0.5, "ritardo errato dopo il cambio di sample rate: {}", l[at]);
    }
}
