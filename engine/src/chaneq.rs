//! Channel EQ a 8 bande (come il Channel EQ di Logic): taglio basso, shelf basso, 4 campane,
//! shelf alto, taglio alto; ogni banda con attivazione, frequenza, guadagno (pendenza per i tagli)
//! e Q. Le bande 2, 4 e 7 sono quelle dell'EQ a 3 bande di prima (bassi 120 Hz, medi 1 kHz,
//! alti 7 kHz): i loro guadagni restano i campi `eq_low_db`, `eq_mid_db`, `eq_high_db` di
//! `FxSettings`, così i progetti vecchi suonano uguale.

use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum BandKind {
    LowCut,
    LowShelf,
    Peak,
    HighShelf,
    HighCut,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Band {
    pub on: bool,
    pub kind: BandKind,
    pub freq: f32,
    /// Guadagno in dB; per i tagli è la pendenza: 6, 12, 24 o 48 dB/ott.
    pub gain: f32,
    pub q: f32,
}

impl Default for Band {
    fn default() -> Self {
        Band { on: true, kind: BandKind::Peak, freq: 1000.0, gain: 0.0, q: 0.71 }
    }
}

/// Indici delle bande che corrispondono all'EQ a 3 bande.
pub const LOW: usize = 1;
pub const MID: usize = 3;
pub const HIGH: usize = 6;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ChannelEq {
    pub bands: Vec<Band>,
    /// Guadagno generale di uscita (Master Gain), in dB.
    pub master_db: f32,
    /// Analyzer On/Off (pulsante Analyzer).
    pub analyzer: bool,
    /// Analyzer Resolution: 0 Low (2048 punti), 1 Medium (4096), 2 High (8192).
    pub an_res: u8,
    /// Analyzer Top: valore in dB del bordo alto della scala dell'analizzatore (+20…−40, passi di 5).
    pub an_top_db: f32,
    /// Analyzer Position: falso Pre EQ, vero Post EQ.
    pub an_post: bool,
    /// Analyzer Mode: falso Peak, vero RMS.
    pub an_rms: bool,
    /// Analyzer Decay in dB/s.
    pub an_decay: f32,
    /// Gain-Q Coupling (pulsante Q-Couple).
    pub q_couple: bool,
    /// Gain-Q Couple Mode: 0 Proportional, 1 Light, 2 Medium, 3 Strong, 4–6 Asymmetric Light/Medium/Strong.
    pub q_mode: u8,
    /// Oversampling (pulsante HQ).
    pub hq: bool,
    /// Visualize Master Gain (curva del grafico con il guadagno generale).
    pub vis_master: bool,
    /// EQ dB Scale Mode: 0 Linear 12 dB, 1 Linear 30 dB, 2 Linear 60 dB, 3 Warped.
    pub scale_mode: u8,
    /// EQ Scale Shift: −5…+5 (spostamento della scala del grafico).
    pub scale_shift: f32,
    /// Analyzer Range: 0 = 60 dB, 1 = 120 dB.
    pub an_range: u8,
}

impl Default for ChannelEq {
    /// Preset di default di Logic (plugin_params/ChannelEQ.json): Low Cut 20 Hz 12 dB/Oct Q 0.71
    /// spento, Low Shelf 75 Hz Q 1.00, Peak 100/250/1040/2500 Hz con Q 0.60/0.30/0.41/0.20,
    /// High Shelf 7500 Hz Q 1.00, High Cut 20000 Hz 24 dB/Oct Q 0.71 spento.
    fn default() -> Self {
        let b = |on, kind, freq, gain, q| Band { on, kind, freq, gain, q };
        ChannelEq {
            master_db: 0.0,
            bands: vec![
                b(false, BandKind::LowCut, 20.0, 12.0, Q127_DEF_CUT),
                b(true, BandKind::LowShelf, 75.0, 0.0, 1.0),
                b(true, BandKind::Peak, 100.0, 0.0, q127(33)),
                b(true, BandKind::Peak, 250.0, 0.0, q127(20)),
                b(true, BandKind::Peak, 1040.0, 0.0, q127(26)),
                b(true, BandKind::Peak, 2500.0, 0.0, q127(13)),
                b(true, BandKind::HighShelf, 7500.0, 0.0, 1.0),
                b(false, BandKind::HighCut, 20000.0, 24.0, Q127_DEF_CUT),
            ],
            analyzer: true,
            an_res: 1,
            an_top_db: 0.0,
            an_post: true,
            an_rms: false,
            an_decay: 10.0,
            q_couple: true,
            q_mode: 5,
            hq: false,
            vis_master: true,
            scale_mode: 1,
            scale_shift: 0.0,
            an_range: 0,
        }
    }
}

/// Q dei cursori a 128 passi di Logic: 0,1 · 1000^(i/127) (0,10…100).
pub fn q127(i: u32) -> f32 {
    0.1 * 1000f32.powf(i as f32 / 127.0)
}
/// Q degli shelf a 53 passi: 0,1 · 20^(i/52) (0,10…2,00).
pub fn q52(i: u32) -> f32 {
    0.1 * 20f32.powf(i as f32 / 52.0)
}
const Q127_DEF_CUT: f32 = 0.70858785;

/// Gain-Q coupling: Q effettivo = Q · (1 + c·√|guadagno dB|), con `c` per il modo (aumenti, tagli).
/// Misurato sui PNG dell'Editor di Logic (Asymmetric Medium, Peak 2 a 250 Hz: +12 dB Q 0,10 →
/// 0,133; +24 dB Q 0,30 → 0,439; −24 dB Q 0,30 → 1,13): c = 0,095 per gli aumenti e 0,565 per i
/// tagli. Gli altri modi non sono misurati: scalati dal Medium secondo il manuale (Light più
/// debole, Strong più forte, Asymmetric più forte sui tagli, Proportional il più marcato).
pub const COUPLE: [(f32, f32); 7] = [(0.30, 0.30), (0.048, 0.048), (0.095, 0.095), (0.19, 0.19), (0.048, 0.283), (0.095, 0.565), (0.19, 1.13)];

/// Q degli shelf: il Q 1,00 di Logic corrisponde a un Q 0,726 della forma classica (misurato su
/// `06_shelf_basso+12_alto-12.png`, uguale per +12 e −12 dB: nessun gain-Q coupling sugli shelf).
pub const SHELF_Q: f32 = 0.726;

/// Parametri di una banda per la superficie (Frequenza, Guadagno/pendenza, Q, Bypass).
pub const PARAMS: usize = 4;

impl ChannelEq {
    pub fn band(&self, k: usize) -> Option<&Band> {
        self.bands.get(k)
    }
    /// Parametro `p` della banda `k` normalizzato 0..1.
    pub fn get_norm(&self, k: usize, p: usize) -> Option<f32> {
        let b = self.bands.get(k)?;
        Some(match p {
            0 => freq_norm(b.freq),
            1 if is_cut(b.kind) => slope_index(b.gain) as f32 / 5.0,
            1 => (b.gain + 24.0) / 48.0,
            2 => ((b.q.clamp(0.1, 100.0)).ln() - 0.1f32.ln()) / (100f32.ln() - 0.1f32.ln()),
            _ => (!b.on) as u8 as f32,
        })
    }
    pub fn set_norm(&mut self, k: usize, p: usize, f: f32) {
        let f = f.clamp(0.0, 1.0);
        let Some(b) = self.bands.get_mut(k) else { return };
        match p {
            0 => b.freq = norm_freq(f),
            1 if is_cut(b.kind) => b.gain = SLOPES[(f * 5.0).round() as usize],
            1 => b.gain = ((f * 48.0 - 24.0) * 10.0).round() / 10.0,
            2 => b.q = (0.1f32.ln() + f * (100f32.ln() - 0.1f32.ln())).exp(),
            _ => b.on = f < 0.5,
        }
    }
    /// Testo del parametro.
    pub fn text(&self, k: usize, p: usize) -> String {
        let Some(b) = self.bands.get(k) else { return String::new() };
        match p {
            0 if b.freq >= 1000.0 => format!("{:.1}k", b.freq / 1000.0),
            0 => format!("{:.0}Hz", b.freq),
            1 if is_cut(b.kind) => format!("{:.0}dB/O", b.gain),
            1 => format!("{:+.1}dB", b.gain),
            2 => format!("Q{:.2}", b.q),
            _ => if b.on { "On".into() } else { "Off".into() },
        }
    }
    /// Banda con il Q effettivo (Gain-Q coupling sulle campane).
    pub fn eff_band(&self, b: &Band) -> Band {
        let mut e = b.clone();
        if self.q_couple && b.kind == BandKind::Peak {
            let (cb, cc) = COUPLE[(self.q_mode as usize).min(6)];
            let c = if b.gain >= 0.0 { cb } else { cc };
            e.q = (b.q * (1.0 + c * b.gain.abs().sqrt())).clamp(0.05, 200.0);
        }
        e
    }
    /// Risposta in dB alla frequenza `hz` del filtro digitale a `sr` (senza Master Gain).
    pub fn response_db(&self, hz: f32, sr: f32) -> f32 {
        self.bands.iter().filter(|b| b.on).map(|b| band_coeffs(&self.eff_band(b), sr).iter().map(|c| c.mag_db(hz, sr)).sum::<f32>()).sum()
    }
    /// Risposta del prototipo analogico (quella che disegna il grafico di Logic), in dB, con il
    /// Master Gain se `master`.
    pub fn analog_db(&self, hz: f32, master: bool) -> f32 {
        let s: f32 = self.bands.iter().filter(|b| b.on).map(|b| band_analog_db(&self.eff_band(b), hz)).sum();
        s + if master { self.master_db } else { 0.0 }
    }
}

/// Modulo in dB del prototipo analogico di una banda (stesse formule dei coefficienti digitali).
pub fn band_analog_db(b: &Band, hz: f32) -> f32 {
    let w = hz as f64 / b.freq.max(1.0) as f64;
    let db = |re: f64, im: f64| 10.0 * (re * re + im * im).max(1e-30).log10();
    // H(jw) = N/D per biquad: (n0 - n2 w² + j n1 w) / (d0 - d2 w² + j d1 w).
    let bq = |n: [f64; 3], d: [f64; 3]| db(n[0] - n[2] * w * w, n[1] * w) - db(d[0] - d[2] * w * w, d[1] * w);
    let g = b.gain as f64;
    let out = match b.kind {
        BandKind::Peak => {
            let a = 10f64.powf(g / 40.0);
            let q = b.q.max(0.01) as f64;
            bq([1.0, a / q, 1.0], [1.0, 1.0 / (a * q), 1.0])
        }
        BandKind::LowShelf | BandKind::HighShelf => {
            let a = 10f64.powf(g / 40.0);
            let k = a.sqrt() / (SHELF_Q * b.q.max(0.01)) as f64;
            let ga = 20.0 * a.log10();
            if b.kind == BandKind::LowShelf { ga + bq([a, k, 1.0], [1.0, k, a]) } else { ga + bq([1.0, k, a], [a, k, 1.0]) }
        }
        BandKind::LowCut | BandKind::HighCut => {
            let hp = b.kind == BandKind::LowCut;
            let (first, qs) = cut_sections(b.gain, b.q);
            let mut s = 0.0;
            if first {
                s += if hp { db(0.0, w) - db(1.0, w) } else { -db(1.0, w) };
            }
            for q in qs {
                let q = q as f64;
                s += if hp { bq([0.0, 0.0, 1.0], [1.0, 1.0 / q, 1.0]) } else { bq([1.0, 0.0, 0.0], [1.0, 1.0 / q, 1.0]) };
            }
            s
        }
    };
    out as f32
}

/// Sezioni dei filtri di taglio (Butterworth, misurato sui PNG `08_LowCut_100Hz_ordine_0…5`:
/// −3 dB alla frequenza per tutte le pendenze): se c'è la sezione del primo ordine e i Q delle
/// sezioni del secondo ordine; il Q di Logic scala l'ultima sezione (0,71 = Butterworth).
pub fn cut_sections(slope: f32, q: f32) -> (bool, Vec<f32>) {
    let k = q.max(0.05) / std::f32::consts::FRAC_1_SQRT_2;
    let (first, base): (bool, &[f32]) = match slope_index(slope) {
        0 => (true, &[]),
        1 => (false, &[0.70710677]),
        2 => (true, &[1.0]),
        3 => (false, &[0.5411961, 1.306563]),
        4 => (false, &[0.5176381, 0.70710677, 1.9318517]),
        _ => (false, &[0.5097956, 0.6013449, 0.89997622, 2.5629154]),
    };
    let n = base.len();
    (first, base.iter().enumerate().map(|(i, &x)| if i + 1 == n { x * k } else { x }).collect())
}

/// Pendenze dei filtri di taglio (Low/High Cut Slope di Logic).
pub const SLOPES: [f32; 6] = [6.0, 12.0, 18.0, 24.0, 36.0, 48.0];
pub fn slope_index(g: f32) -> usize {
    SLOPES.iter().position(|s| (*s - g).abs() < 0.5).unwrap_or(1)
}
pub fn is_cut(k: BandKind) -> bool {
    matches!(k, BandKind::LowCut | BandKind::HighCut)
}
pub fn freq_norm(hz: f32) -> f32 {
    ((hz.clamp(20.0, 20000.0) / 20.0).ln() / 1000f32.ln()).clamp(0.0, 1.0)
}
pub fn norm_freq(f: f32) -> f32 {
    20.0 * 1000f32.powf(f.clamp(0.0, 1.0))
}

/// Biquad (forma diretta I, normalizzato).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Coef {
    pub b: [f32; 3],
    pub a: [f32; 2],
}

impl Coef {
    const ID: Coef = Coef { b: [1.0, 0.0, 0.0], a: [0.0, 0.0] };
    fn norm(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Coef {
        Coef { b: [b0 / a0, b1 / a0, b2 / a0], a: [a1 / a0, a2 / a0] }
    }
    /// Modulo in dB alla frequenza `hz`.
    pub fn mag_db(&self, hz: f32, sr: f32) -> f32 {
        let w = 2.0 * PI * hz / sr;
        let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let nr = self.b[0] + self.b[1] * c1 + self.b[2] * c2;
        let ni = -(self.b[1] * s1 + self.b[2] * s2);
        let dr = 1.0 + self.a[0] * c1 + self.a[1] * c2;
        let di = -(self.a[0] * s1 + self.a[1] * s2);
        10.0 * ((nr * nr + ni * ni) / (dr * dr + di * di).max(1e-20)).max(1e-20).log10()
    }
}

/// Coefficienti (uno o più stadi) di una banda.
pub fn band_coeffs(b: &Band, sr: f32) -> Vec<Coef> {
    let f = b.freq.clamp(10.0, sr * 0.49);
    let w0 = 2.0 * PI * f / sr;
    let (sin, cos) = w0.sin_cos();
    match b.kind {
        BandKind::Peak => {
            if b.gain.abs() < 0.01 {
                return vec![Coef::ID];
            }
            let a = 10f32.powf(b.gain / 40.0);
            let alpha = sin / (2.0 * b.q.max(0.05));
            vec![Coef::norm(1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a)]
        }
        BandKind::LowShelf | BandKind::HighShelf => {
            if b.gain.abs() < 0.01 {
                return vec![Coef::ID];
            }
            let a = 10f32.powf(b.gain / 40.0);
            // Q dello shelf: Q di Logic × SHELF_Q (misurato).
            let alpha = sin / (2.0 * SHELF_Q * b.q.max(0.05));
            let sq = 2.0 * a.sqrt() * alpha;
            if b.kind == BandKind::LowShelf {
                vec![Coef::norm(a * ((a + 1.0) - (a - 1.0) * cos + sq), 2.0 * a * ((a - 1.0) - (a + 1.0) * cos), a * ((a + 1.0) - (a - 1.0) * cos - sq), (a + 1.0) + (a - 1.0) * cos + sq, -2.0 * ((a - 1.0) + (a + 1.0) * cos), (a + 1.0) + (a - 1.0) * cos - sq)]
            } else {
                vec![Coef::norm(a * ((a + 1.0) + (a - 1.0) * cos + sq), -2.0 * a * ((a - 1.0) + (a + 1.0) * cos), a * ((a + 1.0) + (a - 1.0) * cos - sq), (a + 1.0) - (a - 1.0) * cos + sq, 2.0 * ((a - 1.0) - (a + 1.0) * cos), (a + 1.0) - (a - 1.0) * cos - sq)]
            }
        }
        BandKind::LowCut | BandKind::HighCut => {
            let hp = b.kind == BandKind::LowCut;
            let (first, qs) = cut_sections(b.gain, b.q);
            let mut v = Vec::new();
            if first {
                // Primo ordine (trasformata bilineare).
                let k = (w0 / 2.0).tan();
                v.push(if hp { Coef::norm(1.0, -1.0, 0.0, 1.0 + k, k - 1.0, 0.0) } else { Coef::norm(k, k, 0.0, 1.0 + k, k - 1.0, 0.0) });
            }
            for q in qs {
                let alpha = sin / (2.0 * q);
                v.push(if hp { Coef::norm((1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha) } else { Coef::norm((1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha) });
            }
            v
        }
    }
}

/// Stato di un filtro biquad.
#[derive(Clone, Copy, Debug, Default)]
struct St {
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

/// Filtro mezza banda per il sovracampionamento ×2 dell'HQ (sinc finestrato, 31 coefficienti).
fn halfband() -> Vec<f32> {
    const N: usize = 31;
    let m = (N - 1) as f32 / 2.0;
    let mut h: Vec<f32> = (0..N)
        .map(|i| {
            let x = i as f32 - m;
            let sinc = if x == 0.0 { 0.5 } else { (PI * x * 0.5).sin() / (PI * x) };
            let w = 0.42 - 0.5 * (2.0 * PI * i as f32 / (N - 1) as f32).cos() + 0.08 * (4.0 * PI * i as f32 / (N - 1) as f32).cos();
            sinc * w
        })
        .collect();
    let s: f32 = h.iter().sum();
    h.iter_mut().for_each(|v| *v /= s);
    h
}

/// Elaborazione stereo del Channel EQ (nel thread audio, senza allocazioni dopo la configurazione).
/// Comprende il Master Gain e, con HQ, il sovracampionamento ×2 (filtri calcolati a 2·sr).
#[derive(Clone, Debug, Default)]
pub struct EqProc {
    key: Option<(ChannelEq, u32)>,
    coefs: Vec<Coef>,
    st: Vec<[St; 2]>,
    master: f32,
    hq: bool,
    hb: Vec<f32>,
    /// Storia dell'ingresso (frequenza base) e del segnale sovracampionato, per canale.
    xin: [Vec<f32>; 2],
    xos: [Vec<f32>; 2],
}

impl EqProc {
    pub fn configure(&mut self, eq: &ChannelEq, sr: f32) {
        if self.key.as_ref().is_some_and(|(e, s)| e == eq && *s == sr as u32) {
            return;
        }
        self.coefs.clear();
        self.hq = eq.hq && !eq.bands.iter().all(|b| !b.on);
        let fsr = if self.hq { sr * 2.0 } else { sr };
        for b in eq.bands.iter().filter(|b| b.on) {
            self.coefs.extend(band_coeffs(&eq.eff_band(b), fsr).into_iter().filter(|c| *c != Coef::ID));
        }
        self.st.resize(self.coefs.len(), [St::default(); 2]);
        self.master = if eq.master_db.abs() < 1e-4 { 1.0 } else { 10f32.powf(eq.master_db / 20.0) };
        if self.hq && self.hb.is_empty() {
            self.hb = halfband();
            for k in 0..2 {
                self.xin[k] = vec![0.0; 16];
                self.xos[k] = vec![0.0; 31];
            }
        }
        self.key = Some((eq.clone(), sr as u32));
    }
    pub fn is_flat(&self) -> bool {
        self.coefs.is_empty() && self.master == 1.0
    }
    #[inline]
    fn filt(coefs: &[Coef], st: &mut [[St; 2]], k: usize, mut x: f32) -> f32 {
        for (c, st) in coefs.iter().zip(st.iter_mut()) {
            let s = &mut st[k];
            let y = c.b[0] * x + c.b[1] * s.x1 + c.b[2] * s.x2 - c.a[0] * s.y1 - c.a[1] * s.y2;
            s.x2 = s.x1;
            s.x1 = x;
            s.y2 = s.y1;
            s.y1 = if y.abs() < 1e-30 { 0.0 } else { y };
            x = s.y1;
        }
        x
    }
    #[inline]
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let mut v = [l, r];
        if self.coefs.is_empty() {
        } else if !self.hq {
            for k in 0..2 {
                v[k] = Self::filt(&self.coefs, &mut self.st, k, v[k]);
            }
        } else {
            for k in 0..2 {
                // Interpolazione ×2 (polifase), filtri a 2·sr, decimazione con lo stesso filtro.
                let xin = &mut self.xin[k];
                xin.rotate_right(1);
                xin[0] = v[k];
                let (mut e, mut o) = (0.0, 0.0);
                for j in 0..16 {
                    if 2 * j < 31 {
                        e += self.hb[2 * j] * xin[j];
                    }
                    if 2 * j + 1 < 31 {
                        o += self.hb[2 * j + 1] * xin[j];
                    }
                }
                // Prima il campione pari (2n), poi il dispari (2n+1).
                let a = Self::filt(&self.coefs, &mut self.st, k, 2.0 * e);
                let b = Self::filt(&self.coefs, &mut self.st, k, 2.0 * o);
                let xos = &mut self.xos[k];
                xos.rotate_right(2);
                xos[1] = a;
                xos[0] = b;
                v[k] = self.hb.iter().zip(xos.iter()).map(|(h, x)| h * x).sum();
            }
        }
        (v[0] * self.master, v[1] * self.master)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SR: f32 = 48000.0;

    fn sine_gain(eq: &ChannelEq, hz: f32) -> f32 {
        let mut p = EqProc::default();
        p.configure(eq, SR);
        let n = 48000;
        let (mut pin, mut pout) = (0.0f32, 0.0f32);
        for i in 0..n {
            let x = (2.0 * PI * hz * i as f32 / SR).sin();
            let (y, _) = p.process(x, x);
            if i > n / 2 {
                pin = pin.max(x.abs());
                pout = pout.max(y.abs());
            }
        }
        20.0 * (pout / pin).log10()
    }

    #[test]
    fn flat_by_default() {
        let eq = ChannelEq::default();
        assert!(eq.response_db(1000.0, SR).abs() < 0.01);
        let mut p = EqProc::default();
        p.configure(&eq, SR);
        assert!(p.is_flat());
        assert_eq!(p.process(0.3, -0.2), (0.3, -0.2));
    }

    #[test]
    fn peak_shelf_and_cut() {
        let mut eq = ChannelEq::default();
        // Frequenze e Q dell'EQ a 3 bande di prima, senza Gain-Q coupling.
        eq.q_couple = false;
        eq.bands[MID].freq = 1000.0;
        eq.bands[MID].q = 0.71;
        eq.bands[LOW].freq = 120.0;
        eq.bands[LOW].q = 0.71 / SHELF_Q;
        eq.bands[MID].gain = 6.0;
        assert!((eq.response_db(1000.0, SR) - 6.0).abs() < 0.1);
        assert!((sine_gain(&eq, 1000.0) - 6.0).abs() < 0.3);
        assert!(sine_gain(&eq, 100.0).abs() < 0.5);
        eq.bands[MID].gain = 0.0;
        eq.bands[LOW].gain = -12.0;
        assert!(eq.response_db(30.0, SR) < -11.0);
        assert!(eq.response_db(5000.0, SR).abs() < 0.5);
        // Taglio basso a 100 Hz, 24 dB/ott: a 25 Hz almeno −40 dB circa.
        eq.bands[LOW].gain = 0.0;
        eq.bands[0].on = true;
        eq.bands[0].freq = 100.0;
        eq.bands[0].gain = 24.0;
        assert!(eq.response_db(25.0, SR) < -40.0);
        assert!(eq.response_db(2000.0, SR).abs() < 0.2);
        assert!(sine_gain(&eq, 30.0) < -25.0);
        // Pendenze 6 e 48 dB/ott e taglio alto.
        eq.bands[0].gain = 6.0;
        let g6 = eq.response_db(25.0, SR);
        eq.bands[0].gain = 48.0;
        assert!(eq.response_db(25.0, SR) < g6 - 30.0);
        eq.bands[0].on = false;
        eq.bands[7].on = true;
        eq.bands[7].freq = 2000.0;
        assert!(eq.response_db(10000.0, SR) < -20.0);
        // Banda spenta: nessun effetto.
        eq.bands[7].on = false;
        eq.bands[4].gain = 9.0;
        eq.bands[4].on = false;
        assert!(eq.response_db(2500.0, SR).abs() < 0.01);
    }

    #[test]
    fn normalized_params() {
        let mut eq = ChannelEq::default();
        eq.set_norm(3, 0, 0.5);
        assert!((eq.bands[3].freq - 632.5).abs() < 1.0);
        eq.set_norm(3, 1, 1.0);
        assert_eq!(eq.bands[3].gain, 24.0);
        eq.set_norm(0, 1, 1.0);
        assert_eq!(eq.bands[0].gain, 48.0);
        eq.set_norm(3, 3, 1.0);
        assert!(!eq.bands[3].on);
        for p in 0..PARAMS {
            let v = eq.get_norm(5, p).unwrap();
            let mut e2 = eq.clone();
            e2.set_norm(5, p, v);
            assert!((e2.get_norm(5, p).unwrap() - v).abs() < 0.02, "{p}");
        }
        assert_eq!(eq.text(3, 1), "+24.0dB");
        assert_eq!(eq.text(0, 1), "48dB/O");
    }
}
