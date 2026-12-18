//! Effetti di intonazione della Fase 23: Pitch Correction, Pitch Shifter e
//! Vocal Transformer.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «Pitch effects» (righe 15042–15440
//! del testo estratto in `tool portable/manuale-effects.txt`).
//!
//! Il motore di trasposizione è un granular shifter a due tap con finestra di
//! Hann in crossfade; la correzione d'intonazione usa un rilevatore di altezza
//! per autocorrelazione e quantizza l'altezza sulla scala scelta.

use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

use super::modulation::Biquad;

// ── Scale e note ────────────────────────────────────────────────────────────

/// Nomi delle dodici note (indice 0 = C).
pub const NOTE_NAMES_12: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Scale/accordi del menu Scale/Chord con i gradi in semitoni.
pub const SCALES: &[(&str, &[i32])] = &[
    ("Cromatica", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
    ("Maggiore", &[0, 2, 4, 5, 7, 9, 11]),
    ("Minore", &[0, 2, 3, 5, 7, 8, 10]),
    ("Minore armonica", &[0, 2, 3, 5, 7, 8, 11]),
    ("Minore melodica", &[0, 2, 3, 5, 7, 9, 11]),
    ("Pentatonica maggiore", &[0, 2, 4, 7, 9]),
    ("Pentatonica minore", &[0, 3, 5, 7, 10]),
    ("Blues", &[0, 3, 5, 6, 7, 10]),
    ("Dorica", &[0, 2, 3, 5, 7, 9, 10]),
    ("Misolidia", &[0, 2, 4, 5, 7, 9, 10]),
    ("Lidia", &[0, 2, 4, 6, 7, 9, 11]),
    ("Frigia", &[0, 1, 3, 5, 7, 8, 10]),
    ("Locria", &[0, 1, 3, 5, 6, 8, 10]),
    ("Toni interi", &[0, 2, 4, 6, 8, 10]),
    ("Diminuita", &[0, 2, 3, 5, 6, 8, 9, 11]),
    ("Drone", &[0, 7]),
    ("Nota singola", &[0]),
    ("Scala utente", &[0, 2, 4, 5, 7, 9, 11]),
];

/// Intervalli (semitoni) di una scala.
pub fn scale_intervals(idx: u8) -> &'static [i32] {
    SCALES[(idx as usize).min(SCALES.len() - 1)].1
}

/// Nome di una scala.
pub fn scale_name(idx: u8) -> &'static str {
    SCALES[(idx as usize).min(SCALES.len() - 1)].0
}

/// Converte hertz in MIDI (A4 = 440 Hz, nota 69).
pub fn hz_to_midi(hz: f32) -> f32 {
    69.0 + 12.0 * (hz.max(1e-6) / 440.0).log2()
}

/// Converte MIDI in hertz.
pub fn midi_to_hz(m: f32) -> f32 {
    440.0 * 2.0f32.powf((m - 69.0) / 12.0)
}

/// Nota della scala più vicina (MIDI frazionario) con tolleranza in cent.
///
/// Restituisce `None` quando l'altezza rientra nella zona di tolleranza.
pub fn quantize_midi(midi: f32, root: u8, scale: u8, tolerance_cents: f32) -> Option<f32> {
    let intervals = scale_intervals(scale);
    let root = root as i32;
    let mut best = f32::INFINITY;
    let mut best_m = midi.round();
    // Cerca la nota della scala più vicina nelle ottave attorno al valore.
    for oct in -1..=10 {
        for iv in intervals {
            let pc = (root + *iv).rem_euclid(12);
            let cand = (oct * 12 + pc) as f32;
            let d = (cand - midi).abs();
            if d < best {
                best = d;
                best_m = cand;
            }
        }
    }
    let cents = best * 100.0;
    if cents <= tolerance_cents {
        None
    } else {
        Some(best_m)
    }
}

// ── Rilevamento dell'altezza ────────────────────────────────────────────────

/// Rilevatore di altezza per autocorrelazione.
#[derive(Clone)]
pub struct PitchDetect {
    sr: f32,
    buf: Vec<f32>,
    pos: usize,
    hop: usize,
    since: usize,
    pub hz: f32,
    pub conf: f32,
    x: Vec<f32>,
    xd: Vec<f32>,
}

impl PitchDetect {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        PitchDetect {
            sr,
            buf: vec![0.0; 4096],
            pos: 0,
            hop: 2048,
            since: 0,
            hz: 0.0,
            conf: 0.0,
            x: Vec::with_capacity(4096),
            xd: Vec::with_capacity(4096),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.buf.fill(0.0);
        self.pos = 0;
        self.since = 0;
        self.hz = 0.0;
        self.conf = 0.0;
    }

    pub fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
        self.since = 0;
        self.hz = 0.0;
        self.conf = 0.0;
    }

    /// Alimenta un campione; aggiorna `hz`/`conf` ogni `hop` campioni.
    pub fn push(&mut self, x: f32) {
        self.buf[self.pos] = x;
        self.pos = (self.pos + 1) % self.buf.len();
        self.since += 1;
        if self.since < self.hop {
            return;
        }
        self.since = 0;
        self.analyze();
    }

    fn analyze(&mut self) {
        let n = self.buf.len();
        let lag_min = (self.sr / 1200.0).max(2.0) as usize;
        let lag_max = ((self.sr / 40.0) as usize).min(n / 2);
        // Copia lineare del buffer circolare, senza componente continua.
        // Buffer di lavoro preallocati: niente allocazioni nel thread audio.
        let mut x = std::mem::take(&mut self.x);
        x.resize(n, 0.0);
        for i in 0..n {
            x[i] = self.buf[(self.pos + i) % n];
        }
        let mean = x.iter().sum::<f32>() / n as f32;
        for v in x.iter_mut() {
            *v -= mean;
        }
        // Prima ricerca su segnale decimato (~12 kHz), poi rifinitura a piena
        // frequenza attorno al picco: costa ~1/15 della ricerca completa, che
        // in un solo callback poteva causare dropout (pop) sull'uscita.
        let d = ((self.sr / 12000.0).round() as usize).max(1);
        let nd = n / d;
        let mut xd = std::mem::take(&mut self.xd);
        xd.clear();
        for j in 0..nd {
            xd.push(x[j * d..(j + 1) * d].iter().sum::<f32>() / d as f32);
        }
        let res = Self::search(&x, &xd, d, lag_min, lag_max);
        self.x = x;
        self.xd = xd;
        match res {
            Some((hz_lag, c)) => {
                self.hz = self.sr / hz_lag.max(1.0);
                self.conf = c.min(1.0);
            }
            None => {
                self.hz = 0.0;
                self.conf = 0.0;
            }
        }
    }

    /// Correlazione normalizzata di `x` al ritardo `lag`.
    fn corr(x: &[f32], lag: usize) -> f32 {
        let m = x.len() - lag;
        let (mut xy, mut e1, mut e2) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..m {
            let (a, b) = (x[i], x[i + lag]);
            xy += a * b;
            e1 += a * a;
            e2 += b * b;
        }
        xy / (e1.max(1e-9) * e2.max(1e-9)).sqrt()
    }

    /// Restituisce (periodo in campioni, confidenza) o `None`.
    fn search(x: &[f32], xd: &[f32], d: usize, lag_min: usize, lag_max: usize) -> Option<(f32, f32)> {
        if x.iter().map(|v| v * v).sum::<f32>() < 1e-9 {
            return None;
        }
        let lo = (lag_min / d).max(1);
        let hi = (lag_max / d).min(xd.len() / 2);
        if hi <= lo + 2 {
            return None;
        }
        let mut rs = [0.0f32; 512];
        let cnt = (hi - lo + 1).min(rs.len());
        let mut rmax = 0.0f32;
        for k in 0..cnt {
            rs[k] = Self::corr(xd, lo + k);
            rmax = rmax.max(rs[k]);
        }
        if rmax < 0.3 {
            return None;
        }
        // Primo picco locale abbastanza alto: evita gli errori di ottava
        // (il massimo assoluto può cadere su un multiplo del periodo).
        let thr = rmax * 0.9;
        let mut k = (0..cnt).fold(0, |b, i| if rs[i] > rs[b] { i } else { b });
        for i in 1..cnt.saturating_sub(1) {
            if rs[i] >= thr && rs[i] >= rs[i - 1] && rs[i] >= rs[i + 1] {
                k = i;
                break;
            }
        }
        // Rifinitura a piena frequenza.
        let c = (lo + k) * d;
        let a = c.saturating_sub(d + 1).max(lag_min);
        let b = (c + d + 1).min(lag_max);
        let mut best = a;
        let mut rb = f32::MIN;
        for lag in a..=b {
            let r = Self::corr(x, lag);
            if r > rb {
                rb = r;
                best = lag;
            }
        }
        if rb < 0.3 {
            return None;
        }
        // Interpolazione parabolica del picco: il periodo è frazionario.
        let r0 = if best > lag_min { Self::corr(x, best - 1) } else { rb };
        let r2 = if best < lag_max { Self::corr(x, best + 1) } else { rb };
        let den = r0 - 2.0 * rb + r2;
        let delta = if den.abs() > 1e-9 { (0.5 * (r0 - r2) / den).clamp(-0.5, 0.5) } else { 0.0 };
        Some((best as f32 + delta, rb))
    }
}

// ── Shifter granulare ───────────────────────────────────────────────────────

/// Grana allineata al periodo dell'intonazione rilevata.
///
/// La grana deve contenere un numero **pari** di periodi: i due tap sono
/// distanziati di mezza grana, quindi solo con un numero pari di periodi
/// leggono la stessa fase e non si cancellano. Inoltre il salto di grana
/// avviene su un confine di periodo, senza discontinuità di fase: è questo
/// che rende la trasposizione esatta invece di un loop con battimenti.
fn period_aligned_grain(grain: f32, sr: f32, hz: f32) -> f32 {
    if !(20.0..sr * 0.45).contains(&hz) {
        return grain;
    }
    let period = sr / hz;
    let max_g = sr * 0.12;
    let mut m = (grain / period / 2.0).round().max(1.0);
    while m * 2.0 * period > max_g && m > 1.0 {
        m -= 1.0;
    }
    (m * 2.0 * period).max(32.0)
}

/// Shifter granulare a due tap con crossfade di Hann.
#[derive(Clone)]
pub struct GrainShift {
    buf: Vec<f32>,
    pos: usize,
    phase: f32,
    sr: f32,
    /// Grana bloccata per ciascun tap: cambia solo quando il tap riparte
    /// (peso della finestra nullo), così la variazione della grana non
    /// sposta la lettura a metà grano (era la causa dei clic).
    g: [f32; 2],
}

impl GrainShift {
    pub fn new(sr: f32) -> Self {
        GrainShift {
            buf: vec![0.0; (sr.max(1.0) * 0.25) as usize + 8],
            pos: 0,
            phase: 0.0,
            sr: sr.max(1.0),
            g: [0.0; 2],
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.buf = vec![0.0; (self.sr * 0.25) as usize + 8];
        self.pos = 0;
        self.phase = 0.0;
        self.g = [0.0; 2];
    }

    pub fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
        self.phase = 0.0;
        self.g = [0.0; 2];
    }

    fn read(&self, d: f32) -> f32 {
        let len = self.buf.len();
        let mut p = self.pos as f32 - d;
        while p < 0.0 {
            p += len as f32;
        }
        while p >= len as f32 {
            p -= len as f32;
        }
        let i0 = p as usize;
        let f = p - i0 as f32;
        let a = self.buf[i0];
        let b = self.buf[if i0 + 1 >= len { 0 } else { i0 + 1 }];
        a + (b - a) * f
    }

    /// Processa un campione con rapporto `ratio` e grana in campioni.
    pub fn process(&mut self, x: f32, ratio: f32, grain: f32, crossfade: f32) -> f32 {
        self.buf[self.pos] = x;
        self.pos = (self.pos + 1) % self.buf.len();
        let gt = grain.clamp(16.0, (self.buf.len() - 8) as f32 * 0.5);
        for g in self.g.iter_mut() {
            if *g <= 0.0 {
                *g = gt;
            }
        }
        let r = ratio.clamp(0.25, 4.0);
        let gs = 0.5 * (self.g[0] + self.g[1]);
        let o1 = self.phase;
        let o2 = (o1 + 0.5).rem_euclid(1.0);
        // Il puntatore di lettura avanza di `r` campioni per campione.
        self.phase += (1.0 - r) / gs;
        self.phase = self.phase.rem_euclid(1.0);
        let p1 = self.phase;
        let p2 = (self.phase + 0.5).rem_euclid(1.0);
        // Ripartenza del tap (salto di fase): adotta la grana corrente.
        if (p1 - o1).abs() > 0.5 {
            self.g[0] = gt;
        }
        if (p2 - o2).abs() > 0.5 {
            self.g[1] = gt;
        }
        let cf = crossfade.clamp(0.0, 1.0);
        let w = |p: f32| {
            let hann = 0.5 - 0.5 * (TAU * p).cos();
            let lin = 1.0 - (2.0 * p - 1.0).abs();
            hann * (1.0 - cf) + lin * cf
        };
        let a = self.read(p1 * self.g[0] + 1.0) * w(p1);
        let b = self.read(p2 * self.g[1] + 1.0) * w(p2);
        a + b
    }
}

// ── Linea di ritardo per il segnale dry ─────────────────────────────────────

/// Linea di ritardo frazionaria usata per allineare il dry al wet
/// (compensazione di latenza). Con ritardo 0 è trasparente.
#[derive(Clone)]
pub struct DryTap {
    buf: Vec<f32>,
    pos: usize,
    sr: f32,
}

impl DryTap {
    pub fn new(sr: f32) -> Self {
        DryTap { buf: vec![0.0; (sr.max(1.0) * 0.25) as usize + 8], pos: 0, sr: sr.max(1.0) }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.buf = vec![0.0; (self.sr * 0.25) as usize + 8];
        self.pos = 0;
    }

    pub fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    pub fn push(&mut self, x: f32) {
        self.buf[self.pos] = x;
        self.pos = (self.pos + 1) % self.buf.len();
    }

    /// Legge il campione ritardato di `d` campioni (0 = ultimo scritto).
    pub fn read(&self, d: f32) -> f32 {
        let len = self.buf.len();
        let d = d.clamp(0.0, (len - 2) as f32);
        let mut p = self.pos as f32 - 1.0 - d;
        while p < 0.0 {
            p += len as f32;
        }
        let i0 = p as usize;
        let f = p - i0 as f32;
        let a = self.buf[i0];
        let b = self.buf[(i0 + 1) % len];
        a + (b - a) * f
    }
}

// ── Pitch Correction ────────────────────────────────────────────────────────

/// Parametri del Pitch Correction.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PitchCorrectionParams {
    pub root: u8,
    pub scale: u8,
    pub neural: bool,
    pub range_low: bool,
    pub response: f32,
    pub tolerance: f32,
    pub global_tuning: bool,
    pub reference: f32,
    pub detune: f32,
    pub bypass: bool,
}

impl Default for PitchCorrectionParams {
    fn default() -> Self {
        PitchCorrectionParams {
            root: 0,
            scale: 0,
            neural: true,
            range_low: false,
            response: 30.0,
            tolerance: 20.0,
            global_tuning: true,
            reference: 0.0,
            detune: 0.0,
            bypass: false,
        }
    }
}

/// Correzione d'intonazione con quantizzazione sulla scala.
#[derive(Clone)]
pub struct PitchCorrection {
    sr: f32,
    det: PitchDetect,
    sh: [GrainShift; 2],
    ratio: f32,
    pub params: PitchCorrectionParams,
}

impl PitchCorrection {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        PitchCorrection {
            sr,
            det: PitchDetect::new(sr),
            sh: [GrainShift::new(sr), GrainShift::new(sr)],
            ratio: 1.0,
            params: PitchCorrectionParams::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        self.det.set_sample_rate(sr);
        self.sh[0].set_sample_rate(sr);
        self.sh[1].set_sample_rate(sr);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.det.reset();
        self.sh[0].reset();
        self.sh[1].reset();
        self.ratio = 1.0;
    }

    pub fn set_params(&mut self, p: PitchCorrectionParams) {
        self.params = p;
    }

    /// Rapporto di correzione corrente (per la visualizzazione).
    pub fn correction_cents(&self) -> f32 {
        1200.0 * self.ratio.max(1e-6).log2()
    }

    pub fn detected_hz(&self) -> f32 {
        self.det.hz
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], _bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        if p.bypass {
            self.ratio = 1.0;
            return;
        }
        let sr = self.sr;
        let grain = 0.045 * sr;
        let resp = p.response.clamp(0.0, 200.0) * 0.001;
        let smooth = if resp <= 0.0001 {
            1.0
        } else {
            1.0 - (-1.0 / (resp * sr)).exp()
        };
        let reference = if p.global_tuning { 0.0 } else { p.reference };
        for i in 0..n {
            let mono = (l[i] + r[i]) * 0.5;
            self.det.push(mono);
            let hz = self.det.hz;
            let target: f32;
            if hz > 20.0 && self.det.conf > 0.3 {
                let midi = hz_to_midi(hz * 2.0f32.powf(reference / 1200.0));
                if let Some(q) = quantize_midi(midi, p.root, p.scale, p.tolerance * 1.0) {
                    let cents = (q - midi) * 100.0;
                    target = 2.0f32.powf((cents + p.detune) / 1200.0);
                } else {
                    target = 2.0f32.powf(p.detune / 1200.0);
                }
            } else {
                target = 2.0f32.powf(p.detune / 1200.0);
            }
            self.ratio += (target - self.ratio) * smooth;
            let ratio = self.ratio.clamp(0.25, 4.0);
            let g = period_aligned_grain(grain, sr, hz);
            let wl = self.sh[0].process(l[i], ratio, g, 0.0);
            let wr = self.sh[1].process(r[i], ratio, g, 0.0);
            l[i] = wl;
            r[i] = wr;
        }
    }
}

// ── Pitch Shifter ───────────────────────────────────────────────────────────

/// Parametri del Pitch Shifter.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PitchShifterParams {
    pub semitones: f32,
    pub cents: f32,
    pub mix: f32,
    pub latency_comp: bool,
    pub stereo_invert: bool,
    pub timing: u8,
    pub delay_ms: f32,
    pub crossfade: f32,
}

impl Default for PitchShifterParams {
    fn default() -> Self {
        PitchShifterParams {
            semitones: 0.0,
            cents: 0.0,
            mix: 50.0,
            latency_comp: false,
            stereo_invert: false,
            timing: 1,
            delay_ms: 20.0,
            crossfade: 50.0,
        }
    }
}

/// Traspositore granulare con algoritmi di timing.
#[derive(Clone)]
pub struct PitchShifter {
    sr: f32,
    det: PitchDetect,
    sh: [GrainShift; 2],
    dry: [DryTap; 2],
    ratio: f32,
    /// Mix e quota di shifter (0 = trasparente) livellati: niente salti.
    mix_s: f32,
    wet_s: f32,
    comp_s: f32,
    pub params: PitchShifterParams,
}

impl PitchShifter {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        PitchShifter {
            sr,
            det: PitchDetect::new(sr),
            sh: [GrainShift::new(sr), GrainShift::new(sr)],
            dry: [DryTap::new(sr), DryTap::new(sr)],
            ratio: 1.0,
            mix_s: -1.0,
            wet_s: -1.0,
            comp_s: -1.0,
            params: PitchShifterParams::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        self.det.set_sample_rate(sr);
        for s in self.sh.iter_mut() {
            s.set_sample_rate(sr);
        }
        for s in self.dry.iter_mut() {
            s.set_sample_rate(sr);
        }
        self.reset();
    }

    pub fn reset(&mut self) {
        self.det.reset();
        for s in self.sh.iter_mut() {
            s.reset();
        }
        for s in self.dry.iter_mut() {
            s.reset();
        }
        self.ratio = 1.0;
        self.mix_s = -1.0;
        self.wet_s = -1.0;
        self.comp_s = -1.0;
    }

    pub fn set_params(&mut self, p: PitchShifterParams) {
        self.params = p;
    }

    fn grain(&self, p: &PitchShifterParams, detected: f32) -> f32 {
        let sr = self.sr;
        let g = match p.timing {
            0 => 0.020,
            1 => 0.040,
            2 => 0.060,
            3 => (p.delay_ms.clamp(1.0, 100.0) * 0.001).max(0.005),
            _ => {
                if detected > 20.0 {
                    (3.0 / detected).clamp(0.020, 0.100)
                } else {
                    0.040
                }
            }
        };
        g * sr
    }

    fn grain_aligned(&self, p: &PitchShifterParams, detected: f32) -> f32 {
        period_aligned_grain(self.grain(p, detected), self.sr, detected)
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], _bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let cents = p.semitones * 100.0 + p.cents;
        let target = 2.0f32.powf(cents / 1200.0);
        let smooth = 1.0 - (-1.0 / (0.010 * sr)).exp();
        let mix = p.mix.clamp(0.0, 100.0) * 0.01;
        let cf = p.crossfade.clamp(0.0, 100.0) * 0.01;
        // A zero semitoni il wet coincide con il dry: si dissolve verso il
        // segnale diretto (niente comb filtering), ma lo shifter continua a
        // ricevere il segnale, così alla ripartenza non legge dati vecchi.
        let wet_t = if cents.abs() < 0.5 { 0.0 } else { 1.0 };
        if self.mix_s < 0.0 {
            self.mix_s = mix;
            self.wet_s = wet_t;
        }
        for i in 0..n {
            let (il, ir) = if p.stereo_invert { (r[i], l[i]) } else { (l[i], r[i]) };
            let mono = (l[i] + r[i]) * 0.5;
            self.det.push(mono);
            let grain = self.grain_aligned(&p, self.det.hz);
            self.ratio += (target - self.ratio) * smooth;
            self.mix_s += (mix - self.mix_s) * smooth;
            self.wet_s += (wet_t - self.wet_s) * smooth;
            let ratio = self.ratio.clamp(0.25, 4.0);
            let wl = self.sh[0].process(il, ratio, grain, cf);
            let wr = self.sh[1].process(ir, ratio, grain, cf);
            // Compensazione di latenza: allinea il dry alla latenza media
            // (livellata: la grana cambia con l'intonazione rilevata).
            let comp_t = if p.latency_comp { grain * 0.5 } else { 0.0 };
            if self.comp_s < 0.0 {
                self.comp_s = comp_t;
            }
            self.comp_s += (comp_t - self.comp_s) * smooth * 0.2;
            self.dry[0].push(il);
            self.dry[1].push(ir);
            let dl = self.dry[0].read(self.comp_s);
            let dr = self.dry[1].read(self.comp_s);
            let (ol, or) = if p.stereo_invert { (wr, wl) } else { (wl, wr) };
            // Trasparente: uscita = ingresso (con l'eventuale inversione).
            let (tl, tr) = (il, ir);
            let ws = self.wet_s;
            let ml = dl * (1.0 - self.mix_s) + ol * self.mix_s;
            let mr = dr * (1.0 - self.mix_s) + or * self.mix_s;
            l[i] = tl + (ml - tl) * ws;
            r[i] = tr + (mr - tr) * ws;
        }
    }
}

// ── Vocal Transformer ───────────────────────────────────────────────────────

/// Parametri del Vocal Transformer.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VocalTransformerParams {
    pub pitch: f32,
    pub robotize: bool,
    pub pitch_base: f32,
    pub tracking: f32,
    pub mix: f32,
    pub formant: f32,
    pub glide: f32,
    pub grain_ms: f32,
    pub keep_unvoiced: bool,
    pub detune: f32,
}

impl Default for VocalTransformerParams {
    fn default() -> Self {
        VocalTransformerParams {
            pitch: 0.0,
            robotize: false,
            pitch_base: 0.0,
            tracking: 100.0,
            mix: 50.0,
            formant: 0.0,
            glide: 50.0,
            grain_ms: 0.0,
            keep_unvoiced: false,
            detune: 0.0,
        }
    }
}

/// Banchi di formanti a tre bande.
#[derive(Clone)]
struct FormantBank {
    bp: [Biquad; 3],
}

impl FormantBank {
    fn new() -> Self {
        FormantBank { bp: [Biquad::default(); 3] }
    }

    fn set(&mut self, shift: f32, sr: f32) {
        let base = [500.0f32, 1500.0, 2500.0];
        let r = 2.0f32.powf(shift / 12.0);
        for (i, b) in self.bp.iter_mut().enumerate() {
            b.bandpass((base[i] * r).clamp(80.0, sr * 0.45), 2.5, sr);
        }
    }

    fn reset(&mut self) {
        for b in self.bp.iter_mut() {
            b.reset();
        }
    }

    fn process(&mut self, x: f32) -> f32 {
        let a = self.bp[0].process(x);
        let b = self.bp[1].process(x);
        let c = self.bp[2].process(x);
        (a + b * 0.8 + c * 0.6) * 0.8
    }
}

/// Traspositore vocale con formanti indipendenti e Robotize.
#[derive(Clone)]
pub struct VocalTransformer {
    sr: f32,
    det: PitchDetect,
    sh: [GrainShift; 2],
    dry: [DryTap; 2],
    fm: [FormantBank; 2],
    ratio: f32,
    pub params: VocalTransformerParams,
}

impl VocalTransformer {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let mut v = VocalTransformer {
            sr,
            det: PitchDetect::new(sr),
            sh: [GrainShift::new(sr), GrainShift::new(sr)],
            dry: [DryTap::new(sr), DryTap::new(sr)],
            fm: [FormantBank::new(), FormantBank::new()],
            ratio: 1.0,
            params: VocalTransformerParams::default(),
        };
        v.set_params(v.params);
        v
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        let sr = sr.max(1.0);
        self.sr = sr;
        self.det.set_sample_rate(sr);
        for s in self.sh.iter_mut() {
            s.set_sample_rate(sr);
        }
        for s in self.dry.iter_mut() {
            s.set_sample_rate(sr);
        }
        self.set_params(self.params);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.det.reset();
        for s in self.sh.iter_mut() {
            s.reset();
        }
        for s in self.dry.iter_mut() {
            s.reset();
        }
        for f in self.fm.iter_mut() {
            f.reset();
        }
        self.ratio = 1.0;
    }

    pub fn set_params(&mut self, p: VocalTransformerParams) {
        self.params = p;
        for f in self.fm.iter_mut() {
            f.set(p.formant, self.sr);
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], _bpm: f32) {
        let n = l.len().min(r.len());
        let p = self.params;
        let sr = self.sr;
        let grain = if p.grain_ms <= 0.1 {
            0.050 * sr
        } else {
            (p.grain_ms.clamp(1.0, 200.0) * 0.001).max(0.005) * sr
        };
        let glide = p.glide.clamp(0.0, 2000.0) * 0.001;
        let smooth = if glide <= 0.0001 {
            1.0
        } else {
            1.0 - (-1.0 / (glide * sr)).exp()
        };
        let mix = p.mix.clamp(0.0, 100.0) * 0.01;
        let famt = (p.formant.abs() / 12.0).min(1.0);
        // A trasposizione e formanti neutri il segnale deve restare intatto:
        // niente shifter (quindi niente ritardo di mezza grana) e nessuna perdita.
        if p.pitch.abs() < 0.01 && p.detune.abs() < 0.01 && p.formant.abs() < 0.01 && !p.robotize {
            return;
        }
        for i in 0..n {
            let mono = (l[i] + r[i]) * 0.5;
            self.det.push(mono);
            let hz = self.det.hz;
            let mut semis = p.pitch + p.detune / 100.0;
            if p.robotize && hz > 20.0 && self.det.conf > 0.3 {
                let midi = hz_to_midi(hz);
                let target = midi.round() + p.pitch_base;
                let follow = p.tracking.clamp(0.0, 100.0) * 0.01;
                semis += (target - midi) * follow;
            }
            let target = 2.0f32.powf(semis / 12.0);
            self.ratio += (target - self.ratio) * smooth;
            let ratio = self.ratio.clamp(0.25, 4.0);
            let g = period_aligned_grain(grain, sr, hz);
            let wl = self.sh[0].process(l[i], ratio, g, 0.0);
            let wr = self.sh[1].process(r[i], ratio, g, 0.0);
            self.dry[0].push(l[i]);
            self.dry[1].push(r[i]);
            let dl = self.dry[0].read(0.0);
            let dr = self.dry[1].read(0.0);
            // Formanti: si elaborano solo i segnali voiced quando richiesto.
            let voiced = self.det.conf > 0.3;
            let (fl, fr) = if p.keep_unvoiced && !voiced {
                (wl, wr)
            } else {
                (self.fm[0].process(wl), self.fm[1].process(wr))
            };
            let (ml, mr) = if famt > 0.0 {
                (wl * (1.0 - famt) + fl * famt, wr * (1.0 - famt) + fr * famt)
            } else {
                (wl, wr)
            };
            l[i] = dl * (1.0 - mix) + ml * mix;
            r[i] = dr * (1.0 - mix) + mr * mix;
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

    fn zero_cross(v: &[f32]) -> usize {
        v.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count()
    }

    #[test]
    fn quantize_sceglie_la_nota_della_scala() {
        // 442 Hz è vicino al LA (69); in scala cromatica con tolleranza 0.
        let q = quantize_midi(hz_to_midi(442.0), 0, 0, 0.0);
        assert!(q.is_some());
        let q = q.unwrap();
        assert!((q - 69.0).abs() < 0.5, "nota quantizzata errata: {q}");
        // Con tolleranza ampia nessuna correzione.
        assert!(quantize_midi(hz_to_midi(442.0), 0, 0, 100.0).is_none());
        // In scala maggiore di DO, il FA# viene corretto al FA o SOL.
        let q = quantize_midi(66.0, 0, 1, 0.0).unwrap();
        assert!(q == 65.0 || q == 67.0, "scala maggiore: {q}");
    }

    #[test]
    fn rilevatore_trova_la_frequenza() {
        let mut d = PitchDetect::new(SR);
        let s = sine(12000, 220.0, 0.5);
        for x in s {
            d.push(x);
        }
        assert!(d.conf > 0.5, "confidenza bassa: {}", d.conf);
        assert!((d.hz - 220.0).abs() < 8.0, "altezza errata: {}", d.hz);
    }

    #[test]
    fn pitch_shifter_alza_di_un_ottava() {
        let mut ps = PitchShifter::new(SR);
        ps.set_params(PitchShifterParams {
            semitones: 12.0,
            cents: 0.0,
            mix: 100.0,
            timing: 2,
            ..Default::default()
        });
        let mut l = sine(16000, 220.0, 0.5);
        let mut r = l.clone();
        ps.process(&mut l, &mut r, BPM);
        let zc = zero_cross(&l[8000..]);
        // 220 Hz → 440 Hz: circa il doppio dei passaggi per zero.
        let expected = 440.0 * 8000.0 / SR * 2.0;
        assert!((zc as f32 - expected).abs() < expected * 0.25, "zc={zc}, atteso≈{expected}");
        assert!(l.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn pitch_shifter_mix_zero_e_trasparente() {
        let mut ps = PitchShifter::new(SR);
        ps.set_params(PitchShifterParams { mix: 0.0, ..Default::default() });
        let orig = sine(4096, 300.0, 0.5);
        let mut l = orig.clone();
        let mut r = orig.clone();
        ps.process(&mut l, &mut r, BPM);
        // Il dry è trasparente (nessuna compensazione di latenza attiva).
        for i in 200..l.len() {
            assert!((l[i] - orig[i]).abs() < 1e-3, "mix 0 non trasparente a {i}");
        }
    }

    #[test]
    fn pitch_correction_corregge_e_bypass_e_trasparente() {
        // Nota leggermente calante: 438 Hz invece di 440.
        let mut pc = PitchCorrection::new(SR);
        pc.set_params(PitchCorrectionParams {
            tolerance: 0.0,
            response: 5.0,
            ..Default::default()
        });
        let mut l = sine(24000, 438.0, 0.5);
        let mut r = l.clone();
        pc.process(&mut l, &mut r, BPM);
        assert!(l.iter().all(|v| v.is_finite()));
        assert!(energy(&l[12000..]) > 1.0, "correzione senza uscita");
        assert!(pc.detected_hz() > 400.0, "altezza non rilevata: {}", pc.detected_hz());

        let mut pc = PitchCorrection::new(SR);
        pc.set_params(PitchCorrectionParams { bypass: true, ..Default::default() });
        let orig = sine(2048, 300.0, 0.5);
        let mut l = orig.clone();
        let mut r = orig.clone();
        pc.process(&mut l, &mut r, BPM);
        assert_eq!(l, orig, "bypass non trasparente");
    }

    #[test]
    fn vocal_transformer_cambia_pitch_e_formanti() {
        let run = |p: VocalTransformerParams| {
            let mut v = VocalTransformer::new(SR);
            v.set_params(p);
            let mut l = sine(16000, 220.0, 0.5);
            let mut r = l.clone();
            v.process(&mut l, &mut r, BPM);
            (zero_cross(&l[8000..]), energy(&l[8000..]))
        };
        let base = VocalTransformerParams { mix: 100.0, glide: 1.0, ..Default::default() };
        let (z0, _) = run(base);
        let mut up = base;
        up.pitch = 12.0;
        let (z1, _) = run(up);
        assert!(z1 > z0, "il pitch non alza l'ottava: {z0} → {z1}");
        let mut form = base;
        form.formant = 12.0;
        let (_, e0) = run(base);
        let (_, e1) = run(form);
        assert!((e1 - e0).abs() > 1e-6, "i formanti non agiscono");
        let mut rob = base;
        rob.robotize = true;
        rob.pitch_base = 0.0;
        let (_, e2) = run(rob);
        assert!(e2.is_finite());
    }
}
