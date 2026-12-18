//! Stompbox e Pedalboard della Fase 24.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «Pedalboard» (36–44) e «Stompboxes»
//! (45–56). Il modulo raccoglie i 35 pedali in un unico motore (`StompEngine`)
//! e il contenitore `Pedalboard` come catena di pedali in serie.

use std::f32::consts::TAU;

use crate::effects::distortion::{Bq, OnePole};
use crate::effects::reverb::{RvCore, RvSettings};

pub const PEDALS: usize = 35;

#[inline]
fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

#[inline]
fn soft(x: f32) -> f32 {
    x.tanh()
}

/// Mappa un parametro 0–10 su un fattore lineare (1 al centro, 0 in basso).
#[inline]
fn k10(v: f32) -> f32 {
    v.clamp(0.0, 10.0)
}

/// Frequenza di taglio da un parametro 0–10 su una scala logaritmica `lo..hi`.
#[inline]
fn map_hz(v: f32, lo: f32, hi: f32) -> f32 {
    let t = (v.clamp(0.0, 10.0) / 10.0).clamp(0.0, 1.0);
    lo * (hi / lo).powf(t)
}

/// Cella passa-tutto del primo ordine (fasi e scanner vibrato).
#[derive(Clone, Copy, Default)]
struct Ap {
    x1: f32,
    y1: f32,
}

impl Ap {
    #[inline]
    fn process(&mut self, x: f32, g: f32) -> f32 {
        let y = -g * x + self.x1 + g * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

/// Filtro a variabile di stato (per wah e auto-wah, taglio modulabile).
#[derive(Clone, Copy, Default)]
struct Svf {
    low: f32,
    band: f32,
}

impl Svf {
    #[inline]
    fn process(&mut self, x: f32, f: f32, q: f32) -> (f32, f32) {
        let high = x - self.low - q * self.band;
        self.band += f * high;
        self.low += f * self.band;
        (self.low, self.band)
    }
    fn reset(&mut self) {
        self.low = 0.0;
        self.band = 0.0;
    }
}

#[inline]
fn svf_coef(hz: f32, sr: f32) -> f32 {
    (2.0 * (std::f32::consts::PI * hz.clamp(20.0, sr * 0.45) / sr).sin()).clamp(0.001, 1.9)
}

/// Divisioni musicali (in battiti di semiminima) usate dai controlli Sync:
/// dalla più corta alla più lunga.
const SYNC_DIV: [f32; 12] = [
    0.0625, 0.09375, 0.125, 0.1875, 0.25, 0.375, 0.5, 0.75, 1.0, 1.5, 2.0, 4.0,
];

/// Converte la posizione normalizzata di un controllo Sync in battiti.
#[inline]
fn sync_beats(t: f32) -> f32 {
    let i = (t.clamp(0.0, 1.0) * (SYNC_DIV.len() - 1) as f32).round() as usize;
    SYNC_DIV[i.min(SYNC_DIV.len() - 1)]
}

/// Sovracampionamento 2× con filtro a mezza banda (16 tap, finestra di
/// Blackman): le distorsioni lavorano a 2·SR e il segnale viene decimato
/// con lo stesso filtro, riducendo l'aliasing delle armoniche.
const OS_TAPS: usize = 16;

#[derive(Clone)]
pub(crate) struct Os2 {
    h: [f32; OS_TAPS],
    up: [[f32; OS_TAPS]; 2],
    down: [[f32; OS_TAPS]; 2],
}

impl Default for Os2 {
    fn default() -> Self {
        let mut os = Os2 {
            h: [0.0; OS_TAPS],
            up: [[0.0; OS_TAPS]; 2],
            down: [[0.0; OS_TAPS]; 2],
        };
        os.init();
        os
    }
}

impl Os2 {
    fn init(&mut self) {
        let m = OS_TAPS as f32;
        let mut sum = 0.0;
        for k in 0..OS_TAPS {
            let n = k as f32 - (m - 1.0) * 0.5;
            // Sinc a metà banda: cutoff 0.25 della frequenza di 2·SR.
            let sinc = if n.abs() < 1e-6 {
                0.5
            } else {
                (std::f32::consts::PI * 0.5 * n).sin() / (std::f32::consts::PI * n)
            };
            let w = 0.42 - 0.5 * (TAU * k as f32 / (m - 1.0)).cos()
                + 0.08 * (2.0 * TAU * k as f32 / (m - 1.0)).cos();
            self.h[k] = sinc * w;
            sum += self.h[k];
        }
        if sum.abs() > 1e-9 {
            for v in self.h.iter_mut() {
                *v /= sum;
            }
        }
    }

    pub(crate) fn reset(&mut self) {
        for ch in 0..2 {
            self.up[ch] = [0.0; OS_TAPS];
            self.down[ch] = [0.0; OS_TAPS];
        }
    }

    #[inline]
    fn push(hist: &mut [f32; OS_TAPS], h: &[f32; OS_TAPS], v: f32) -> f32 {
        hist.copy_within(1.., 0);
        hist[OS_TAPS - 1] = v;
        let mut y = 0.0;
        for k in 0..OS_TAPS {
            y += h[k] * hist[OS_TAPS - 1 - k];
        }
        y
    }

    /// Processa un campione per canale attraverso `shape` a 2·SR.
    #[inline]
    pub(crate) fn process(&mut self, xl: f32, xr: f32, curve: u8, shaper: &impl Fn(f32, u8) -> f32) -> (f32, f32) {
        let mut out = [0.0f32; 2];
        for ch in 0..2 {
            let x = if ch == 0 { xl } else { xr };
            // Due campioni a 2·SR: il primo è il campione reale, il secondo il
            // campione interpolato a zero (zero-stuffing), con guadagno 2×.
            let ya = 2.0 * Self::push(&mut self.up[ch], &self.h, x);
            let yb = 2.0 * Self::push(&mut self.up[ch], &self.h, 0.0);
            let sa = shaper(ya, curve);
            let sb = shaper(yb, curve);
            let _ = Self::push(&mut self.down[ch], &self.h, sa);
            out[ch] = Self::push(&mut self.down[ch], &self.h, sb);
        }
        (out[0], out[1])
    }
}

/// Traspositore granulare a due teste con crossfade (ottave e Wham).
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
    /// Scrive `x` e restituisce il campione trasposto per rapporto `ratio`
    /// (0,5 = ottava in giù, 2 = ottava in su).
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
        let d1 = self.phase;
        let d2 = if self.phase + l * 0.5 >= l {
            self.phase - l * 0.5
        } else {
            self.phase + l * 0.5
        };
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
        let g1 = (std::f32::consts::PI * d1 / l).sin();
        let g2 = (std::f32::consts::PI * d2 / l).sin();
        let out = g1 * read(&self.buf, self.w, d1) + g2 * read(&self.buf, self.w, d2);
        self.w = (self.w + 1) % n;
        out
    }
}

/// Motore di un singolo stompbox: il pedale `pedal` con i valori `p`.
#[derive(Clone)]
pub struct StompEngine {
    sr: f32,
    pedal: u8,
    /// Filtro anti-DC (≈10 Hz) all'uscita delle distorsioni: le curve
    /// asimmetriche producevano offset continui fino a 0,4.
    dcb: [[f32; 2]; 2],
    p: Vec<f32>,
    dl: Vec<f32>,
    dr: Vec<f32>,
    w: usize,
    ph: f32,
    ph2: f32,
    env: f32,
    roto: f32,
    // celle passa-tutto: L/R × due catene (0–7 L1, 8–15 R1, 16–23 L2, 24–31 R2)
    ap: [Ap; 32],
    // stato di retroazione delle catene di fase (persistente tra i blocchi)
    st: [f32; 4],
    f: [Bq; 10],
    // stessi filtri per il canale destro (stato separato: niente diafonia L/R)
    fr: [Bq; 10],
    // filtro prima della saturazione (Hi-Drive Treble, Tube Burner Fat), uno per canale
    pre: [Bq; 2],
    o: [OnePole; 2],
    svf: [Svf; 2],
    core: RvCore,
    os: Os2,
    os_on: bool,
    shl: Shifter,
    shr: Shifter,
    shl2: Shifter,
    shr2: Shifter,
}

impl StompEngine {
    pub fn new(sr: f32) -> Self {
        let mut e = StompEngine {
            sr: 0.0,
            pedal: 0,
            dcb: [[0.0; 2]; 2],
            p: Vec::new(),
            dl: Vec::new(),
            dr: Vec::new(),
            w: 0,
            ph: 0.0,
            ph2: 0.0,
            env: 0.0,
            roto: 0.0,
            ap: [Ap::default(); 32],
            st: [0.0; 4],
            f: [Bq::default(); 10],
            fr: [Bq::default(); 10],
            pre: [Bq::default(); 2],
            o: [OnePole::default(); 2],
            svf: [Svf::default(); 2],
            core: RvCore::new(sr),
            os: Os2::default(),
            os_on: true,
            shl: Shifter::default(),
            shr: Shifter::default(),
            shl2: Shifter::default(),
            shr2: Shifter::default(),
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
        self.w = 0;
        let sl = (sr * 0.06) as usize | 1;
        self.shl.set_len(sl);
        self.shr.set_len(sl);
        self.shl2.set_len(sl);
        self.shr2.set_len(sl);
        self.core = RvCore::new(sr);
        self.configure();
    }

    pub fn set_pedal(&mut self, pedal: u8, params: &[f32]) {
        self.pedal = pedal;
        self.p = params.to_vec();
        self.reset_state();
        self.configure();
    }

    pub fn set_params(&mut self, params: &[f32]) {
        if self.p.as_slice() == params {
            return;
        }
        self.p = params.to_vec();
        self.configure();
    }

    /// Attiva o disattiva il sovracampionamento 2× delle distorsioni
    /// (attivo per default; serve anche come riferimento nelle misure).
    pub fn set_oversampling(&mut self, on: bool) {
        if self.os_on != on {
            self.os_on = on;
            self.os.reset();
        }
    }

    /// Aggiorna pedale e valori: azzera lo stato solo se il pedale cambia.
    pub fn configure_pedal(&mut self, pedal: u8, params: &[f32]) {
        if self.pedal != pedal {
            self.set_pedal(pedal, params);
        } else {
            self.set_params(params);
        }
    }

    fn reset_state(&mut self) {
        for v in self.dl.iter_mut() {
            *v = 0.0;
        }
        for v in self.dr.iter_mut() {
            *v = 0.0;
        }
        self.w = 0;
        self.ph = 0.0;
        self.ph2 = 0.0;
        self.env = 0.0;
        self.roto = 0.0;
        self.st = [0.0; 4];
        for a in self.ap.iter_mut() {
            a.reset();
        }
        for f in self.f.iter_mut().chain(self.fr.iter_mut()) {
            f.reset();
        }
        for f in self.pre.iter_mut() {
            f.reset();
        }
        self.svf = [Svf::default(); 2];
        self.shl.reset();
        self.shr.reset();
        self.shl2.reset();
        self.shr2.reset();
        self.os.reset();
    }

    pub fn reset(&mut self) {
        self.reset_state();
        self.core = RvCore::new(self.sr);
    }

    #[inline]
    fn g(&self, i: usize) -> f32 {
        self.p.get(i).copied().unwrap_or(0.0)
    }

    /// Coefficienti statici dei filtri di tono, in base al pedale.
    fn configure(&mut self) {
        let sr = self.sr;
        for f in self.f.iter_mut() {
            f.identity();
        }
        for f in self.pre.iter_mut() {
            f.identity();
        }
        match self.pedal {
            // Blue Echo: filtro di tono Lo/Hi.
            0 => {
                let cut = self.g(3);
                if cut >= 0.5 && cut < 1.5 {
                    self.f[0].lowpass(2500.0, 0.707, sr);
                } else if cut >= 1.5 {
                    self.f[0].highpass(500.0, 0.707, sr);
                } else {
                    self.f[0].lowpass(sr * 0.45, 0.707, sr);
                }
            }
            // Tie Dye Delay: tono e bright/dark.
            2 => {
                let tone = map_hz(self.g(2), 800.0, 12000.0);
                if self.g(3) >= 0.5 {
                    self.f[0].high_shelf(3000.0, 6.0, sr);
                    self.f[1].lowpass(tone.max(4000.0), 0.707, sr);
                } else {
                    self.f[0].lowpass(tone, 0.707, sr);
                }
            }
            // Tru-Tape Delay: tagli lo/hi.
            3 => {
                self.f[0].highpass(map_hz(self.g(1), 20.0, 800.0), 0.707, sr);
                self.f[1].lowpass(map_hz(self.g(2), 1500.0, 12000.0), 0.707, sr);
            }
            // Double Dragon: tono + bright/fat + contour.
            5 => {
                self.f[0].lowpass(map_hz(self.g(1), 1500.0, 12000.0), 0.707, sr);
                if self.g(6) >= 0.5 {
                    self.f[1].low_shelf(120.0, 6.0, sr);
                }
                // Contour: enfasi/taglio dei medi, neutro a 5.
                self.f[2].peak(700.0, 0.9, (self.g(5) - 5.0) * 1.4, sr);
            }
            // Fuzz Machine / Octafuzz / Rawk: tono.
            6 | 12 | 13 => {
                self.f[0].lowpass(map_hz(self.g(2), 1200.0, 12000.0), 0.707, sr);
            }
            // Grinder: filtro + full/scoop.
            7 => {
                self.f[0].peak(900.0, 1.0, if self.g(3) >= 0.5 { -9.0 } else { 4.0 }, sr);
                self.f[1].lowpass(map_hz(self.g(1), 1500.0, 12000.0), 0.707, sr);
            }
            // Grit: filtro.
            8 => {
                self.f[0].lowpass(map_hz(self.g(1), 1200.0, 12000.0), 0.707, sr);
            }
            // Hi-Drive: Treble satura solo la parte acuta (scaffale fisso), Full tutta la banda.
            10 => {
                if self.g(1) >= 0.5 {
                    for f in self.pre.iter_mut() {
                        f.highpass(900.0, 0.707, sr);
                    }
                }
            }
            // Monster Fuzz: tono.
            11 => {
                self.f[0].lowpass(map_hz(self.g(2), 1200.0, 12000.0), 0.707, sr);
            }
            // Tube Burner: EQ a tre bande + tono finale.
            14 => {
                // Fat: enfasi delle basse prima della saturazione
                if self.g(0) >= 0.5 {
                    for f in self.pre.iter_mut() {
                        f.low_shelf(120.0, 6.0, sr);
                    }
                }
                self.f[0].low_shelf(150.0, (self.g(1) - 5.0) * 3.6, sr);
                self.f[1].peak(map_hz(self.g(2), 200.0, 4000.0), 1.0, (self.g(3) - 5.0) * 3.6, sr);
                self.f[2].high_shelf(4000.0, (self.g(4) - 5.0) * 3.6, sr);
                self.f[3].lowpass(map_hz(self.g(5), 1500.0, 14000.0), 0.707, sr);
            }
            // Vintage Drive: tono + fat.
            15 => {
                self.f[0].lowpass(map_hz(self.g(0), 1500.0, 10000.0), 0.707, sr);
                if self.g(3) >= 0.5 {
                    self.f[1].low_shelf(120.0, 6.0, sr);
                }
            }
            // Graphic EQ: 7 bande di picco.
            19 => {
                const FR: [f32; 7] = [100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0];
                for b in 0..7 {
                    self.f[b].peak(FR[b], 1.0, self.g(b).clamp(-24.0, 24.0), sr);
                }
            }
            // Heavenly Chorus: bright (EQ fissa).
            22 => {
                if self.g(2) >= 0.5 {
                    self.f[0].high_shelf(4000.0, 4.0, sr);
                }
            }
            // Flange Factory: tagli lo/hi.
            21 => {
                self.f[0].highpass(map_hz(self.g(8), 20.0, 2000.0), 0.707, sr);
                self.f[1].lowpass(map_hz(self.g(9), 1000.0, 16000.0), 0.707, sr);
            }
            // Phaze 2: tono per ciascun LFO.
            24 => {
                // Tone: a sinistra passa-basso, a destra passa-alto, al centro neutro
                for (k, idx) in [(0usize, 5usize), (1, 11)] {
                    let t = self.g(idx).clamp(0.0, 10.0);
                    if t < 4.9 {
                        self.f[k].lowpass(map_hz(t * 2.0, 600.0, 18000.0), 0.707, sr);
                    } else if t > 5.1 {
                        self.f[k].highpass(map_hz((t - 5.0) * 2.0, 20.0, 2500.0), 0.707, sr);
                    }
                }
            }
            // Spin Box: cabinet (EQ) e bright.
            29 => {
                let cab = self.g(0) as i32;
                let (lo, hi) = [(80.0, 5000.0), (60.0, 7000.0), (100.0, 4000.0), (120.0, 9000.0)]
                    [cab.clamp(0, 3) as usize];
                self.f[0].highpass(lo, 0.707, sr);
                self.f[1].lowpass(hi, 0.707, sr);
                if self.g(4) >= 0.5 {
                    self.f[2].high_shelf(3500.0, 5.0, sr);
                }
            }
            _ => {}
        }
        for (g, f) in self.fr.iter_mut().zip(self.f.iter()) {
            g.copy_coefs(f);
        }
    }

    fn delay_ms(&self, time_idx: usize, sync_idx: usize, bpm_idx: usize) -> f32 {
        let sync = self.g(sync_idx) >= 0.5;
        if sync {
            // Con Sync il controllo Time seleziona una divisione musicale:
            // la posizione del knob (20–1000 ms) mappa la tabella in modo
            // monotono, così il valore non viene ignorato.
            let t = (self.g(time_idx).clamp(20.0, 1000.0) - 20.0) / 980.0;
            let beats = sync_beats(t);
            let bpm = self.g(bpm_idx).clamp(20.0, 400.0);
            (beats * 60000.0 / bpm).clamp(20.0, 1200.0)
        } else {
            self.g(time_idx).clamp(20.0, 1200.0)
        }
    }

    #[inline]
    fn rate_hz(&self, rate_idx: usize, sync_idx: usize, bpm_idx: usize) -> f32 {
        let sync = self.g(sync_idx) >= 0.5;
        if sync {
            // Rate alto = periodo corto: la mappa è invertita rispetto al Time.
            let knob = self.g(rate_idx).clamp(0.05, 20.0);
            let t = (knob / 0.05_f32).ln() / (20.0_f32 / 0.05).ln();
            let beats = sync_beats(1.0 - t);
            let bpm = self.g(bpm_idx).clamp(20.0, 400.0);
            (bpm / 60.0 / beats).clamp(0.05, 20.0)
        } else {
            self.g(rate_idx).clamp(0.05, 20.0)
        }
    }

    /// Legge il buffer di delay per `d` campioni (interpolazione lineare).
    #[inline]
    fn dly_read(&self, d: f32) -> (f32, f32) {
        let n = self.dl.len();
        let mut rp = self.w as f32 - d;
        while rp < 0.0 {
            rp += n as f32;
        }
        while rp >= n as f32 {
            rp -= n as f32;
        }
        let i0 = rp as usize % n;
        let i1 = (i0 + 1) % n;
        let fr = rp - rp.floor();
        (
            self.dl[i0] * (1.0 - fr) + self.dl[i1] * fr,
            self.dr[i0] * (1.0 - fr) + self.dr[i1] * fr,
        )
    }

    #[inline]
    fn dly_write(&mut self, wl: f32, wr: f32) {
        let n = self.dl.len();
        self.dl[self.w] = wl;
        self.dr[self.w] = wr;
        self.w = (self.w + 1) % n;
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        match self.pedal {
            0 => self.delay_echo(l, r, n, false),
            2 => self.delay_tie_dye(l, r, n),
            3 => self.delay_tru_tape(l, r, n),
            1 => self.spring_box(l, r, n),
            _ if (4..=15).contains(&self.pedal) => {
                self.distortion(l, r, n);
                let a = 1.0 - TAU * 10.0 / self.sr.max(1.0);
                for (ch, buf) in [&mut *l, &mut *r].into_iter().enumerate() {
                    let st = &mut self.dcb[ch];
                    for x in buf[..n].iter_mut() {
                        let y = *x - st[0] + a * st[1];
                        st[0] = *x;
                        st[1] = y;
                        *x = y;
                    }
                }
            }
            16 => self.squash(l, r, n),
            17 => self.auto_funk(l, r, n),
            18 => self.classic_wah(l, r, n),
            19 => self.graphic_eq(l, r, n),
            20 => self.modern_wah(l, r, n),
            21 => self.flange_factory(l, r, n),
            22 => self.heavenly_chorus(l, r, n),
            23 => self.phase_tripper(l, r, n),
            24 => self.phaze2(l, r, n),
            25 => self.retro_chorus(l, r, n),
            26 => self.robo_flanger(l, r, n),
            27 => self.roswell_ringer(l, r, n),
            28 => self.roto_phase(l, r, n),
            29 => self.spin_box(l, r, n),
            30 => self.the_vibe(l, r, n),
            31 => self.total_tremolo(l, r, n),
            32 => self.trem_o_tone(l, r, n),
            33 => self.dr_octave(l, r, n),
            34 => self.wham(l, r, n),
            _ => {}
        }
    }

    // ── Delay ────────────────────────────────────────────────────────────────

    fn delay_echo(&mut self, l: &mut [f32], r: &mut [f32], n: usize, _tie: bool) {
        let ms = self.delay_ms(0, 5, 6);
        let fb = (self.g(1) * 0.01).clamp(0.0, 0.95);
        let mix = (self.g(2) * 0.01).clamp(0.0, 1.0);
        let mute = self.g(4) >= 0.5;
        let d = (ms * 0.001 * self.sr).clamp(1.0, self.dl.len() as f32 - 2.0);
        for i in 0..n {
            let (dl, dr) = self.dly_read(d);
            let (fl, fr) = (self.f[0].process(dl), self.fr[0].process(dr));
            self.dly_write(l[i] + fl * fb, r[i] + fr * fb);
            let dry = if mute { 0.0 } else { 1.0 };
            l[i] = l[i] * dry * (1.0 - mix) + fl * mix;
            r[i] = r[i] * dry * (1.0 - mix) + fr * mix;
        }
    }

    fn delay_tie_dye(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let ms = self.delay_ms(0, 6, 7);
        let fb = (self.g(1) * 0.01).clamp(0.0, 0.95);
        let mix = (self.g(4) * 0.01).clamp(0.0, 1.0);
        let listen = self.g(5) >= 0.5; // solo effetto (kill dry)
        let d = (ms * 0.001 * self.sr).clamp(1.0, self.dl.len() as f32 - 2.0);
        for i in 0..n {
            let (dl, dr) = self.dly_read(d);
            let (mut fl, mut fr) = (self.f[0].process(dl), self.fr[0].process(dr));
            if self.g(3) >= 0.5 {
                fl = self.f[1].process(fl);
                fr = self.fr[1].process(fr);
            }
            self.dly_write(l[i] + fl * fb, r[i] + fr * fb);
            let dry = if listen { 0.0 } else { 1.0 };
            l[i] = l[i] * dry * (1.0 - mix) + fl * mix;
            r[i] = r[i] * dry * (1.0 - mix) + fr * mix;
        }
    }

    fn delay_tru_tape(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let ms = self.delay_ms(6, 5, 9);
        let fb = (self.g(7) * 0.01).clamp(0.0, 0.95);
        let mix = (self.g(8) * 0.01).clamp(0.0, 1.0);
        let dirt = k10(self.g(3));
        let flutter = k10(self.g(4)) * 0.01;
        let rev = self.g(0) >= 0.5;
        let d = (ms * 0.001 * self.sr).clamp(1.0, self.dl.len() as f32 - 2.0);
        let inc = 0.7 / self.sr; // ~0.7 Hz di flutter
        for i in 0..n {
            let wob = (TAU * self.ph).sin() * flutter * d * 0.02;
            self.ph = (self.ph + inc).fract();
            let dd = (d + wob).clamp(1.0, self.dl.len() as f32 - 2.0);
            let mut xl = soft(l[i] * (1.0 + dirt * 0.8));
            let mut xr = soft(r[i] * (1.0 + dirt * 0.8));
            xl = self.f[0].process(xl);
            xr = self.fr[0].process(xr);
            let (dl, dr) = self.dly_read(dd);
            let (mut fl, mut fr) = (self.f[1].process(dl), self.fr[1].process(dr));
            if rev {
                // Riproduzione inversa: legge all'indietro dal punto di scrittura.
                let back = (self.sr * 0.3) as f32;
                let (bl, br) = self.dly_read(-(back - dd + 1.0));
                fl = 0.5 * (fl + bl);
                fr = 0.5 * (fr + br);
            }
            self.dly_write(xl + fl * fb, xr + fr * fb);
            l[i] = xl * (1.0 - mix) + fl * mix;
            r[i] = xr * (1.0 - mix) + fr * mix;
        }
    }

    fn spring_box(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let t = self.g(0); // lunghezza
        let tone = self.g(1);
        let style = self.g(2) as i32;
        let mix = (self.g(3) * 0.01).clamp(0.0, 1.0);
        let damping = [40.0, 65.0, 30.0, 20.0, 55.0][style.clamp(0, 4) as usize];
        let st = RvSettings {
            size: 25.0 + t * 4.0,
            decay: 0.8 + t * 0.35,
            density: 70.0,
            damping,
            high_cut: map_hz(tone, 3000.0, 12000.0),
            low_cut: 120.0,
            early: 30.0,
            late: 100.0,
            mod_depth: 1.5,
            ..RvSettings::default()
        };
        for i in 0..n {
            let (wl, wr) = self.core.process_sample(l[i], r[i], &st);
            l[i] = l[i] * (1.0 - mix) + wl * mix;
            r[i] = r[i] * (1.0 - mix) + wr * mix;
        }
    }

    // ── Distorsioni ──────────────────────────────────────────────────────────

    fn distortion(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        // (drive, level, mix, curve) per ciascun pedale.
        let (drive, level, mix, curve): (f32, f32, f32, u8) = match self.pedal {
            4 => (k10(self.g(0)), k10(self.g(1)), 1.0, 0),                 // Candy Fuzz
            5 => (
                k10(self.g(0)) * (1.0 + k10(self.g(3)) * 0.15),
                k10(self.g(2)),
                (self.g(7) * 0.01).clamp(0.0, 1.0),
                1,
            ), // Double Dragon
            6 => (k10(self.g(0)), k10(self.g(1)), 1.0, 2),                 // Fuzz Machine
            7 => (k10(self.g(0)), k10(self.g(2)), 1.0, 1),                 // Grinder
            8 => (k10(self.g(2)), k10(self.g(0)), 1.0, 1),                 // Grit
            9 => (k10(self.g(0)), k10(self.g(1)), 1.0, 2),                 // Happy Face
            10 => (5.0, k10(self.g(0)), 1.0, 1),                          // Hi-Drive
            11 => (k10(self.g(0)) + k10(self.g(1)), k10(self.g(5)), 1.0, 2), // Monster Fuzz
            12 => (k10(self.g(0)), k10(self.g(1)), 1.0, 2),                // Octafuzz
            13 => (k10(self.g(0)), k10(self.g(1)), 1.0, 1),                // Rawk!
            14 => (k10(self.g(8)), k10(self.g(9)), 1.0, 1),                // Tube Burner
            15 => (k10(self.g(1)), k10(self.g(2)), 1.0, 1),                // Vintage Drive
            _ => (5.0, 5.0, 1.0, 1),
        };
        let drive_g = db(drive * 3.6);
        let out_g = if self.pedal == 16 { 1.0 } else { db(level - 5.0) * 1.12 };
        let makeup = soft(drive_g).max(1e-3);
        let mix = mix.clamp(0.0, 1.0);
        // Squash: compressione a inviluppo sul wet (Double Dragon, Tube Burner).
        let squash = match self.pedal {
            5 => k10(self.g(4)) * 0.12,
            14 => k10(self.g(7)) * 0.25,
            _ => 0.0,
        };
        // Tube Burner Bias: sotto 5 zona morta (crossover), sopra 5 asimmetria.
        // Monster Fuzz Grain: asimmetria (armoniche pari); Texture: da morbido a ruvido.
        let (dead, off, rough) = match self.pedal {
            14 => ((5.0 - k10(self.g(6))).max(0.0) * 0.03, (k10(self.g(6)) - 5.0).max(0.0) * 0.08, 0.0),
            11 => (0.0, k10(self.g(4)) * 0.05, k10(self.g(3)) * 0.1),
            _ => (0.0, 0.0, 0.0),
        };
        let dc = shape(off, curve);
        let pre = |x: f32| -> f32 {
            let y = if dead > 0.0 { x.signum() * (x.abs() - dead).max(0.0) } else { x };
            y + off
        };
        for i in 0..n {
            let xl = l[i];
            let xr = r[i];
            let il = pre(self.pre[0].process(xl) * drive_g);
            let ir = pre(self.pre[1].process(xr) * drive_g);
            // Distorsione a 2×: shaping sovracampionato, poi tono a 1×.
            let (mut sl, mut sr) = if self.os_on {
                self.os.process(il, ir, curve, &shape)
            } else {
                (shape(il, curve), shape(ir, curve))
            };
            if rough > 0.0 {
                sl += (il.clamp(-1.0, 1.0) - sl) * rough;
                sr += (ir.clamp(-1.0, 1.0) - sr) * rough;
            }
            sl -= dc;
            sr -= dc;
            let mut wl = sl / makeup * out_g;
            let mut wr = sr / makeup * out_g;
            if squash > 0.0 {
                wl /= 1.0 + squash * wl.abs();
                wr /= 1.0 + squash * wr.abs();
            }
            for (f, g) in self.f.iter_mut().zip(self.fr.iter_mut()) {
                wl = f.process(wl);
                wr = g.process(wr);
            }
            l[i] = xl * (1.0 - mix) + wl * mix;
            r[i] = xr * (1.0 - mix) + wr * mix;
        }
    }

    // ── Dinamica ─────────────────────────────────────────────────────────────

    fn squash(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let sustain = k10(self.g(0));
        let level = db(k10(self.g(1)) - 5.0) * 1.12;
        let attack = if self.g(2) >= 0.5 { 0.02 } else { 0.002 };
        let rel = 0.0005;
        let thr = 0.28 * (1.0 + (1.0 - sustain * 0.1).max(0.05));
        let ratio = 4.0 + sustain * 1.5;
        for i in 0..n {
            let x = (l[i].abs()).max(r[i].abs());
            let c = if x > self.env { attack } else { rel };
            self.env += (x - self.env) * c;
            let g = if self.env > thr {
                db(-(ratio * (self.env / thr).log10() * 20.0).max(0.0)).clamp(0.05, 1.0)
            } else {
                1.0
            };
            l[i] *= g * level;
            r[i] *= g * level;
        }
    }

    // ── Filtri ───────────────────────────────────────────────────────────────

    fn auto_funk(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let sens = k10(self.g(0));
        let base = map_hz(self.g(1), 200.0, 3000.0);
        let lp = self.g(2) >= 0.5;
        let res = if self.g(3) >= 0.5 { 0.15 } else { 0.6 };
        let up = self.g(4) >= 0.5;
        let env_amt = sens * 0.09;
        for i in 0..n {
            let x = l[i].abs().max(r[i].abs());
            self.env += (x - self.env) * 0.002;
            let modf = if up {
                base * (1.0 + env_amt * 6.0 * self.env.min(1.0))
            } else {
                base / (1.0 + env_amt * 6.0 * self.env.min(1.0))
            };
            let f = svf_coef(modf, self.sr);
            let (ll, bl) = self.svf[0].process(l[i], f, res);
            let (lr, br) = self.svf[1].process(r[i], f, res);
            if lp {
                l[i] = ll;
                r[i] = lr;
            } else {
                l[i] = bl;
                r[i] = br;
            }
        }
    }

    fn classic_wah(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let pos = (self.g(0) * 0.01).clamp(0.0, 1.0);
        let hz = 300.0 * (12.0f32).powf(pos);
        let f = svf_coef(hz, self.sr);
        for i in 0..n {
            let (_, bl) = self.svf[0].process(l[i], f, 0.5);
            let (_, br) = self.svf[1].process(r[i], f, 0.5);
            l[i] = bl * 1.4;
            r[i] = br * 1.4;
        }
    }

    fn graphic_eq(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let level = db(self.g(7));
        for i in 0..n {
            let mut wl = l[i];
            let mut wr = r[i];
            for b in 0..7 {
                wl = self.f[b].process(wl);
                wr = self.fr[b].process(wr);
            }
            l[i] = wl * level;
            r[i] = wr * level;
        }
    }

    fn modern_wah(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let q = k10(self.g(0));
        let mode = self.g(1) as i32;
        let pos = (self.g(2) * 0.01).clamp(0.0, 1.0);
        if mode == 3 {
            // Modalità Volume.
            for i in 0..n {
                let g = pos;
                l[i] *= g;
                r[i] *= g;
            }
            return;
        }
        let span = [10.0f32, 14.0, 8.0][mode.clamp(0, 2) as usize];
        let hz = 250.0 * span.powf(pos);
        let f = svf_coef(hz, self.sr);
        let res = (1.0 - q * 0.08).clamp(0.15, 1.0);
        let amp = 1.2 + q * 0.12;
        for i in 0..n {
            let (_, bl) = self.svf[0].process(l[i], f, res);
            let (_, br) = self.svf[1].process(r[i], f, res);
            l[i] = bl * amp;
            r[i] = br * amp;
        }
    }

    // ── Modulazione ──────────────────────────────────────────────────────────

    fn mod_rate(&self, rate_idx: usize, sync_idx: usize, bpm_idx: usize) -> f32 {
        self.rate_hz(rate_idx, sync_idx, bpm_idx)
    }

    fn flange_factory(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let rate = self.mod_rate(0, 10, 11);
        let depth = (self.g(1) * 0.01).clamp(0.0, 1.0);
        let reso = (self.g(2) * 0.01).clamp(0.0, 0.9);
        let mix = (self.g(3) * 0.01).clamp(0.0, 1.0);
        let manual = k10(self.g(7)) * 0.1;
        let base = (0.5 + manual * 4.0) * 0.001 * self.sr;
        let sweep = depth * 5.0 * 0.001 * self.sr;
        let inc = rate / self.sr;
        let wave = self.g(4).round() as u8;
        let sym = (self.g(5) * 0.01).clamp(0.02, 0.98);
        let curve = (self.g(6) * 0.01).clamp(0.0, 1.0);
        for i in 0..n {
            let m = ff_lfo(self.ph, wave, sym, curve);
            self.ph = (self.ph + inc).fract();
            let d = (base + m * sweep).max(1.0);
            let (dl, dr) = self.dly_read(d);
            let (mut fl, mut fr) = (self.f[0].process(dl), self.fr[0].process(dr));
            fl = self.f[1].process(fl);
            fr = self.fr[1].process(fr);
            self.dly_write(l[i] + fl * reso, r[i] + fr * reso);
            l[i] = l[i] * (1.0 - mix) + fl * mix;
            r[i] = r[i] * (1.0 - mix) + fr * mix;
        }
    }

    fn chorus_core(&mut self, l: &mut [f32], r: &mut [f32], n: usize, rate: f32, depth: f32, fb: f32, density: f32) {
        let base = 0.008 * self.sr;
        let sweep = depth * 0.01 * 0.006 * self.sr;
        let inc = rate / self.sr;
        let dry = 1.0 - density.clamp(0.0, 1.0);
        let wet = density.clamp(0.0, 1.0);
        for i in 0..n {
            let m = 0.5 - 0.5 * (TAU * self.ph).cos();
            let m2 = 0.5 - 0.5 * (TAU * (self.ph + 0.25)).cos();
            self.ph = (self.ph + inc).fract();
            let (dl, _) = self.dly_read((base + m * sweep).max(1.0));
            let (_, dr) = self.dly_read((base + m2 * sweep).max(1.0));
            let mut fl = dl;
            let mut fr = dr;
            for (f, g) in self.f.iter_mut().zip(self.fr.iter_mut()) {
                fl = f.process(fl);
                fr = g.process(fr);
            }
            self.dly_write(l[i] + fl * fb, r[i] + fr * fb);
            l[i] = l[i] * dry + fl * wet;
            r[i] = r[i] * dry + fr * wet;
        }
    }

    fn heavenly_chorus(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let rate = self.mod_rate(0, 5, 6);
        let depth = self.g(1).clamp(0.0, 100.0);
        let fb = (self.g(3) * 0.01).clamp(0.0, 0.6);
        let density = (self.g(4) * 0.01).clamp(0.0, 1.0);
        self.chorus_core(l, r, n, rate, depth, fb, density);
    }

    fn retro_chorus(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let rate = self.mod_rate(0, 2, 3);
        let depth = self.g(1).clamp(0.0, 100.0);
        self.chorus_core(l, r, n, rate, depth, 0.0, 0.6);
    }

    /// Catena di `stages` passa-tutto del primo ordine a partire dalla cella `base`.
    fn ap_chain(&mut self, base: usize, stages: usize, x: f32, a: f32) -> f32 {
        let mut y = x;
        for k in 0..stages.min(8) {
            y = self.ap[base + k].process(y, a);
        }
        y
    }

    #[inline]
    fn ap_coef(&self, fc: f32) -> f32 {
        let t = (TAU * fc.clamp(20.0, self.sr * 0.45) / self.sr * 0.5).tan();
        ((1.0 - t) / (1.0 + t)).clamp(-0.99, 0.99)
    }

    fn phase_tripper(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let rate = self.mod_rate(0, 3, 4);
        let depth = (self.g(1) * 0.01).clamp(0.0, 1.0);
        let fb = (self.g(2) * 0.01).clamp(0.0, 0.9);
        let inc = rate / self.sr;
        for i in 0..n {
            let m = 0.5 - 0.5 * (TAU * self.ph).cos();
            self.ph = (self.ph + inc).fract();
            let a = self.ap_coef(200.0 * (1.0 + m * depth * 20.0));
            let yl = self.ap_chain(0, 4, l[i] + soft(self.st[0]) * fb, a);
            let yr = self.ap_chain(8, 4, r[i] + soft(self.st[1]) * fb, a);
            self.st[0] = yl;
            self.st[1] = yr;
            l[i] = l[i] * 0.5 + yl * 0.5;
            r[i] = r[i] * 0.5 + yr * 0.5;
        }
    }

    /// Phaze 2: due phaser indipendenti (LFO, Floor/Ceiling, Order, Feedback, Tone),
    /// Mix bilancia i due.
    fn phaze2(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        // Order 0–3 → 2, 3, 4, 6 celle: pari = phaser pieno, dispari = filtro a pettine leggero
        const ORD: [usize; 4] = [2, 3, 4, 6];
        let lfo = |b: usize| -> (f32, f32, usize, f32) {
            let lo = map_hz(self.g(b + 1), 100.0, 2000.0);
            let hi = map_hz(self.g(b + 2), 500.0, 8000.0).max(lo);
            let ord = ORD[(self.g(b + 3).round() as usize).min(3)];
            let fb = (self.g(b + 4) * 0.01).clamp(0.0, 0.9);
            (lo, hi, ord, fb)
        };
        let (lo1, hi1, o1, fb1) = lfo(0);
        let (lo2, hi2, o2, fb2) = lfo(6);
        let inc1 = self.mod_rate(0, 13, 14) / self.sr;
        let inc2 = self.mod_rate(6, 13, 14) / self.sr;
        let mix = (self.g(12) * 0.01).clamp(0.0, 1.0);
        for i in 0..n {
            let m1 = 0.5 - 0.5 * (TAU * self.ph).cos();
            let m2 = 0.5 - 0.5 * (TAU * self.ph2).cos();
            self.ph = (self.ph + inc1).fract();
            self.ph2 = (self.ph2 + inc2).fract();
            let a1 = self.ap_coef(lo1 * (hi1 / lo1).powf(m1));
            let a2 = self.ap_coef(lo2 * (hi2 / lo2).powf(m2));
            let (xl, xr) = (l[i], r[i]);
            let p1l = self.ap_chain(0, o1, xl + soft(self.st[0]) * fb1, a1);
            let p1r = self.ap_chain(8, o1, xr + soft(self.st[1]) * fb1, a1);
            let p2l = self.ap_chain(16, o2, xl + soft(self.st[2]) * fb2, a2);
            let p2r = self.ap_chain(24, o2, xr + soft(self.st[3]) * fb2, a2);
            self.st = [p1l, p1r, p2l, p2r];
            // Tone: filtro di ciascun phaser (f[0] = LFO 1, f[1] = LFO 2)
            let t1l = self.f[0].process(xl * 0.5 + p1l * 0.5);
            let t1r = self.fr[0].process(xr * 0.5 + p1r * 0.5);
            let t2l = self.f[1].process(xl * 0.5 + p2l * 0.5);
            let t2r = self.fr[1].process(xr * 0.5 + p2r * 0.5);
            l[i] = t1l * (1.0 - mix) + t2l * mix;
            r[i] = t1r * (1.0 - mix) + t2r * mix;
        }
    }

    fn robo_flanger(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let rate = self.mod_rate(0, 4, 5);
        let depth = (self.g(1) * 0.01).clamp(0.0, 1.0);
        let fb = (self.g(2) * 0.01).clamp(0.0, 0.9);
        let manual = k10(self.g(3)) * 0.1;
        let base = (0.3 + manual * 3.0) * 0.001 * self.sr;
        let sweep = depth * 3.0 * 0.001 * self.sr;
        let inc = rate / self.sr;
        for i in 0..n {
            let m = 0.5 - 0.5 * (TAU * self.ph).cos();
            self.ph = (self.ph + inc).fract();
            let d = (base + m * sweep).max(1.0);
            let (dl, dr) = self.dly_read(d);
            self.dly_write(l[i] + dl * fb, r[i] + dr * fb);
            l[i] = l[i] * 0.5 + dl * 0.5;
            r[i] = r[i] * 0.5 + dr * 0.5;
        }
    }

    fn roswell_ringer(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let lin = self.g(0) >= 0.5;
        // Lin/Exp è la curva della frequenza (manuale), non la forma d'onda:
        // la portante resta sinusoidale (la dente di sega dava un clic a periodo).
        // Lin: «12 note per ottava», frequenza quantizzata ai semitoni.
        let mut base = map_hz(self.g(1), 20.0, 3000.0);
        if lin {
            base = 440.0 * 2f32.powf((12.0 * (base / 440.0).log2()).round() / 12.0);
        }
        let freq = base * (1.0 + self.g(2) * 0.001);
        let fb = (self.g(3) * 0.01).clamp(0.0, 0.9);
        let mix = (self.g(4) * 0.01).clamp(0.0, 1.0);
        let inc = freq / self.sr;
        for i in 0..n {
            let osc = (TAU * self.ph).sin();
            self.ph = (self.ph + inc).fract();
            let wl = l[i] * osc + self.roto * fb;
            let wr = r[i] * osc;
            self.roto = wl;
            l[i] = l[i] * (1.0 - mix) + wl * mix;
            r[i] = r[i] * (1.0 - mix) + wr * mix;
        }
    }

    fn roto_phase(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let rate = self.mod_rate(0, 3, 4);
        let inten = (self.g(1) * 0.01).clamp(0.0, 1.0);
        let modern = self.g(2) >= 0.5;
        let inc = rate / self.sr;
        let stages = if modern { 6 } else { 4 };
        for i in 0..n {
            let m = 0.5 - 0.5 * (TAU * self.ph).cos();
            self.ph = (self.ph + inc).fract();
            let fc = 300.0 + m * inten * 3000.0;
            let t = (TAU * fc / self.sr * 0.5).tan();
            let a = ((1.0 - t) / (1.0 + t)).clamp(-0.99, 0.99);
            let mut yl = l[i];
            let mut yr = r[i];
            yl = self.ap_chain(0, stages, yl, a);
            yr = self.ap_chain(8, stages, yr, a);
            l[i] = l[i] * 0.5 + yl * 0.5;
            r[i] = r[i] * 0.5 + yr * 0.5;
        }
    }

    fn spin_box(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        // Slow / Brake / Fast: velocità di rotazione bersaglio
        let target = match self.g(5).round() as i32 {
            0 => 0.8,
            1 => 0.0,
            _ => map_hz(self.g(1), 2.0, 10.0),
        };
        // Response: tempo per raggiungere la velocità (0,2–5 s)
        let tau = map_hz(self.g(2), 0.2, 5.0);
        let k = 1.0 - (-1.0 / (tau * self.sr)).exp();
        let drive = 1.0 + k10(self.g(3)) * 0.4;
        let depth = 0.0015 * self.sr;
        for i in 0..n {
            // il rotore accelera/frena gradualmente (stato in `roto`)
            self.roto += (target - self.roto) * k;
            self.ph = (self.ph + self.roto / self.sr).fract();
            let s = (TAU * self.ph).sin();
            let c = (TAU * self.ph).cos();
            let xl = soft(l[i] * drive) / drive.sqrt();
            let xr = soft(r[i] * drive) / drive.sqrt();
            self.dly_write(xl, xr);
            // effetto Doppler: ritardo modulato, sfasato tra i due microfoni
            let dl = self.dly_read(0.002 * self.sr + depth * (1.0 + s)).0;
            let dr = self.dly_read(0.002 * self.sr + depth * (1.0 + c)).1;
            let mut wl = dl;
            let mut wr = dr;
            for (f, g) in self.f.iter_mut().zip(self.fr.iter_mut()).take(3) {
                wl = f.process(wl);
                wr = g.process(wr);
            }
            // modulazione d'ampiezza della tromba che gira
            l[i] = wl * (0.75 + 0.25 * s);
            r[i] = wr * (0.75 - 0.25 * s);
        }
    }

    fn the_vibe(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let rate = self.mod_rate(0, 3, 4);
        let depth = (self.g(1) * 0.01).clamp(0.0, 1.0);
        let ty = self.g(2) as i32; // 0 V1,1 V2,2 V3,3 C1,4 C2,5 C3
        let chorus = ty >= 3;
        let inc = rate / self.sr;
        for i in 0..n {
            let m = 0.5 - 0.5 * (TAU * self.ph).cos();
            self.ph = (self.ph + inc).fract();
            let fc = 400.0 + m * depth * 2000.0;
            let t = (TAU * fc / self.sr * 0.5).tan();
            let a = ((1.0 - t) / (1.0 + t)).clamp(-0.99, 0.99);
            let yl = self.ap_chain(0, 4, l[i] + self.st[0] * 0.3, a);
            let yr = self.ap_chain(8, 4, r[i] + self.st[1] * 0.3, a);
            self.st[0] = yl;
            self.st[1] = yr;
            if chorus {
                l[i] = l[i] * 0.5 + yl * 0.5;
                r[i] = r[i] * 0.5 + yr * 0.5;
            } else {
                l[i] = yl;
                r[i] = yr;
            }
        }
    }

    fn total_tremolo(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let mut rate = self.mod_rate(0, 5, 6);
        if self.g(7) >= 0.5 && self.g(8) < 0.5 {
            rate *= 0.5;
        }
        if self.g(8) >= 0.5 && self.g(7) < 0.5 {
            rate *= 2.0;
        }
        if self.g(9) >= 0.5 {
            rate = 20.0;
        }
        if self.g(10) >= 0.5 {
            rate = 0.05;
        }
        let depth = (self.g(1) * 0.01).clamp(0.0, 1.0);
        let wave = (self.g(2) * 0.01).clamp(0.0, 1.0);
        let smooth = (self.g(3) * 0.01).clamp(0.0, 1.0);
        let vol = db(k10(self.g(4)) - 5.0) * 1.12;
        let inc = rate / self.sr;
        for i in 0..n {
            let s = (TAU * self.ph).sin();
            self.ph = (self.ph + inc).fract();
            let tri = 2.0 * (2.0 * self.ph - 1.0).abs() - 1.0;
            let mix = wave;
            let w = s * (1.0 - mix) + tri * mix;
            let m = (1.0 - depth * (0.5 - 0.5 * w)).powf(1.0 - smooth * 0.7);
            l[i] *= m * vol;
            r[i] *= m * vol;
        }
    }

    fn trem_o_tone(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let rate = self.mod_rate(0, 3, 4);
        let depth = (self.g(1) * 0.01).clamp(0.0, 1.0);
        let level = db(k10(self.g(2)) - 5.0) * 1.12;
        let inc = rate / self.sr;
        for i in 0..n {
            let s = 0.5 - 0.5 * (TAU * self.ph).cos();
            self.ph = (self.ph + inc).fract();
            let m = 1.0 - depth * (1.0 - s);
            l[i] *= m * level;
            r[i] *= m * level;
        }
    }

    // ── Intonazione ──────────────────────────────────────────────────────────

    fn dr_octave(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let o1 = k10(self.g(0)) * 0.1;
        let o2 = k10(self.g(1)) * 0.1;
        let direct = k10(self.g(2)) * 0.1;
        let drive = 1.0 + k10(self.g(3)) * 0.3;
        for i in 0..n {
            let xl = l[i] * drive;
            let xr = r[i] * drive;
            let s1l = self.shl.process(xl, 0.5);
            let s1r = self.shr.process(xr, 0.5);
            let s2l = self.shl2.process(xl, 0.25);
            let s2r = self.shr2.process(xr, 0.25);
            l[i] = soft(xl * direct) + s1l * o1 + s2l * o2;
            r[i] = soft(xr * direct) + s1r * o1 + s2r * o2;
        }
    }

    fn wham(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        let pos = (self.g(0) * 0.01).clamp(0.0, 1.0);
        let semis = pos * 12.0 + (k10(self.g(1)) - 5.0) * 0.2;
        let ratio = 2f32.powf(semis / 12.0);
        let mix = (self.g(2) * 0.01).clamp(0.0, 1.0);
        for i in 0..n {
            let wl = self.shl.process(l[i], ratio);
            let wr = self.shr.process(r[i], ratio);
            l[i] = l[i] * (1.0 - mix) + wl * mix;
            r[i] = r[i] * (1.0 - mix) + wr * mix;
        }
    }
}

/// Curve di saturazione degli stompbox (0 fuzz duro, 1 overdrive, 2 fuzz a transistor).
#[inline]
/// LFO del Flange Factory (0–1): Wave sceglie la forma (seno, triangolo, quadra,
/// rampa), Symmetry sposta il punto di svolta, Curve arrotonda gli spigoli.
fn ff_lfo(ph: f32, wave: u8, sym: f32, curve: f32) -> f32 {
    // fase deformata dalla simmetria: la prima metà dura `sym` del periodo
    let q = if ph < sym { 0.5 * ph / sym } else { 0.5 + 0.5 * (ph - sym) / (1.0 - sym) };
    let raw = match wave {
        0 => 0.5 - 0.5 * (TAU * q).cos(),
        1 => 1.0 - (2.0 * q - 1.0).abs(),
        2 => {
            // quadra: Curve ne ammorbidisce i fronti
            let k = 1.0 + (1.0 - curve) * 30.0;
            return 0.5 + 0.5 * (k * (TAU * q).sin()).tanh() / k.tanh();
        }
        _ => q,
    };
    // Curve: arrotonda verso una forma morbida (smoothstep)
    let smooth = raw * raw * (3.0 - 2.0 * raw);
    raw + (smooth - raw) * curve
}

fn shape(x: f32, curve: u8) -> f32 {
    match curve {
        0 => (x * 1.4).clamp(-1.2, 1.2) * 0.9,
        1 => {
            if x >= 0.0 {
                soft(x * 1.2)
            } else {
                soft(x * 0.75) * 0.9
            }
        }
        _ => {
            let y = soft(x * 1.8);
            y * (1.0 - 0.3 * y * y)
        }
    }
}

/// Pedalboard: catena di stompbox con due bus (A/B), Splitter e Mixer.
pub const PEDALBOARD_SLOTS: usize = 6;
/// Identificatori delle utility nella Pedaliera.
pub const BOARD_SPLITTER: u8 = 100;
pub const BOARD_MIXER: u8 = 101;

/// Elemento della Pedaliera, nell'ordine in cui appare nella catena.
#[derive(Clone, Debug)]
pub enum BoardItem {
    Pedal { id: u8, params: Vec<f32>, bus: u8 },
    Splitter { mode: u8, freq: f32 },
    Mixer { mode: u8, mix: f32, pan_a: f32, pan_b: f32 },
}

#[derive(Clone, Copy)]
enum Step {
    Pedal(usize),
    Split,
    Mix,
}

#[derive(Clone)]
pub struct Pedalboard {
    sr: f32,
    engines: Vec<StompEngine>,
    ids: Vec<u8>,
    bus: Vec<u8>,
    flow: Vec<Step>,
    split_mode: u8,
    split_freq: f32,
    mixer_mode: u8,
    mixer_mix: f32,
    pan_a: f32,
    pan_b: f32,
    split_lp: [Bq; 2],
    split_hp: [Bq; 2],
    a_l: Vec<f32>,
    a_r: Vec<f32>,
    b_l: Vec<f32>,
    b_r: Vec<f32>,
}

#[inline]
fn pan_gains(p: f32) -> (f32, f32) {
    let t = p.clamp(0.0, 100.0) * 0.01 * std::f32::consts::FRAC_PI_2;
    (t.cos() * 1.414_213_6, t.sin() * 1.414_213_6)
}

impl Pedalboard {
    pub fn new(sr: f32) -> Self {
        Pedalboard {
            sr,
            engines: Vec::new(),
            ids: Vec::new(),
            bus: Vec::new(),
            flow: Vec::new(),
            split_mode: 0,
            split_freq: 800.0,
            mixer_mode: 1,
            mixer_mix: 0.5,
            pan_a: 50.0,
            pan_b: 50.0,
            split_lp: [Bq::default(); 2],
            split_hp: [Bq::default(); 2],
            a_l: Vec::new(),
            a_r: Vec::new(),
            b_l: Vec::new(),
            b_r: Vec::new(),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(1.0);
        for s in self.engines.iter_mut() {
            s.set_sample_rate(self.sr);
        }
        self.configure_split();
    }

    fn configure_split(&mut self) {
        let f = self.split_freq.clamp(20.0, self.sr * 0.45);
        self.split_lp[0].lowpass(f, 0.707, self.sr);
        self.split_lp[1].lowpass(f, 0.707, self.sr);
        self.split_hp[0].highpass(f, 0.707, self.sr);
        self.split_hp[1].highpass(f, 0.707, self.sr);
    }

    /// Configura la catena completa (pedali, Splitter e Mixer) nell'ordine dato.
    /// Se la sequenza di pedali e bus non cambia, aggiorna solo i valori.
    pub fn set_board(&mut self, items: &[BoardItem]) {
        let pedals: Vec<(u8, Vec<f32>, u8)> = items
            .iter()
            .filter_map(|it| match it {
                BoardItem::Pedal { id, params, bus } => Some((*id, params.clone(), *bus)),
                _ => None,
            })
            .collect();
        let ids: Vec<u8> = pedals.iter().map(|p| p.0).collect();
        let bus: Vec<u8> = pedals.iter().map(|p| p.2).collect();
        if ids != self.ids || bus != self.bus || self.engines.len() != ids.len() {
            self.ids = ids;
            self.bus = bus;
            self.engines.clear();
            for (id, p, _) in &pedals {
                let mut e = StompEngine::new(self.sr);
                e.set_pedal(*id, p);
                self.engines.push(e);
            }
        } else {
            for (e, (_, p, _)) in self.engines.iter_mut().zip(pedals.iter()) {
                e.set_params(p);
            }
        }
        self.flow.clear();
        let mut pi = 0usize;
        for it in items {
            match it {
                BoardItem::Pedal { .. } => {
                    self.flow.push(Step::Pedal(pi));
                    pi += 1;
                }
                BoardItem::Splitter { mode, freq } => {
                    self.split_mode = *mode;
                    self.split_freq = *freq;
                    self.flow.push(Step::Split);
                }
                BoardItem::Mixer { mode, mix, pan_a, pan_b } => {
                    self.mixer_mode = *mode;
                    self.mixer_mix = *mix;
                    self.pan_a = *pan_a;
                    self.pan_b = *pan_b;
                    self.flow.push(Step::Mix);
                }
            }
        }
        self.configure_split();
    }

    /// Compatibilità: catena in serie senza utility.
    pub fn set_chain(&mut self, chain: &[(u8, Vec<f32>)]) {
        let items: Vec<BoardItem> = chain
            .iter()
            .map(|(id, p)| BoardItem::Pedal { id: *id, params: p.clone(), bus: 0 })
            .collect();
        self.set_board(&items);
    }

    pub fn reset(&mut self) {
        for s in self.engines.iter_mut() {
            s.reset();
        }
        for v in self.a_l.iter_mut().chain(self.a_r.iter_mut()) {
            *v = 0.0;
        }
        for v in self.b_l.iter_mut().chain(self.b_r.iter_mut()) {
            *v = 0.0;
        }
        for f in self.split_lp.iter_mut().chain(self.split_hp.iter_mut()) {
            f.reset();
        }
    }

    fn ensure(&mut self, n: usize) {
        if self.a_l.len() < n {
            self.a_l.resize(n, 0.0);
            self.a_r.resize(n, 0.0);
            self.b_l.resize(n, 0.0);
            self.b_r.resize(n, 0.0);
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 || self.flow.is_empty() {
            return;
        }
        self.ensure(n);
        self.a_l[..n].copy_from_slice(&l[..n]);
        self.a_r[..n].copy_from_slice(&r[..n]);
        // Il bus B parte dallo stesso segnale (pedali B prima dello Splitter).
        self.b_l[..n].copy_from_slice(&l[..n]);
        self.b_r[..n].copy_from_slice(&r[..n]);
        let mut split_seen = false;
        let mut mixed = false;
        for step in self.flow.iter().copied() {
            match step {
                Step::Pedal(i) => {
                    if self.bus.get(i).copied().unwrap_or(0) == 1 {
                        self.engines[i].process(&mut self.b_l[..n], &mut self.b_r[..n]);
                    } else {
                        self.engines[i].process(&mut self.a_l[..n], &mut self.a_r[..n]);
                    }
                }
                Step::Split => {
                    self.b_l[..n].copy_from_slice(&self.a_l[..n]);
                    self.b_r[..n].copy_from_slice(&self.a_r[..n]);
                    if self.split_mode == 1 {
                        // Modalità Freq: bassi al bus A, alti al bus B.
                        for i in 0..n {
                            let xl = self.a_l[i];
                            let xr = self.a_r[i];
                            let lo_l = self.split_lp[0].process(xl);
                            let lo_r = self.split_lp[1].process(xr);
                            let hi_l = self.split_hp[0].process(xl);
                            let hi_r = self.split_hp[1].process(xr);
                            self.a_l[i] = lo_l;
                            self.a_r[i] = lo_r;
                            self.b_l[i] = hi_l;
                            self.b_r[i] = hi_r;
                        }
                    }
                    split_seen = true;
                }
                Step::Mix => {
                    let (gal, gar) = pan_gains(self.pan_a);
                    let (gbl, gbr) = pan_gains(self.pan_b);
                    let m = self.mixer_mix.clamp(0.0, 1.0);
                    for i in 0..n {
                        let al = self.a_l[i] * gal;
                        let ar = self.a_r[i] * gar;
                        let bl = self.b_l[i] * gbl;
                        let br = self.b_r[i] * gbr;
                        let (yl, yr) = match self.mixer_mode {
                            0 => (al, ar),
                            2 => (bl, br),
                            _ => (al * (1.0 - m) + bl * m, ar * (1.0 - m) + br * m),
                        };
                        self.a_l[i] = yl;
                        self.a_r[i] = yr;
                    }
                    mixed = true;
                }
            }
        }
        if split_seen && !mixed {
            for i in 0..n {
                self.a_l[i] = (self.a_l[i] + self.b_l[i]) * 0.5;
                self.a_r[i] = (self.a_r[i] + self.b_r[i]) * 0.5;
            }
        }
        l[..n].copy_from_slice(&self.a_l[..n]);
        r[..n].copy_from_slice(&self.a_r[..n]);
    }
}
