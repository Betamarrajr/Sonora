//! Vocoder della Fase 24: EVOC 20 Filterbank e EVOC 20 TrackOscillator.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «EVOC 20 Filterbank» (144–148) e
//! «EVOC 20 TrackOscillator» (149–159). I due effetti condividono il banco di
//! filtri a formanti (`band_freqs`, `Bq` di `distortion`) e gli LFO di
//! `filters`.

use crate::effects::distortion::Bq;
use crate::effects::filters::Lfo;

/// Numero massimo di bande dei banchi di formanti (il manuale ne prevede 20).
pub const MAX_BANDS: usize = 20;

#[inline]
fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

/// Frequenze centrali dei `bands` filtri, log-spaziate fra `lo` e `hi`.
fn band_freqs(lo: f32, hi: f32, bands: usize, sr: f32) -> [f32; MAX_BANDS] {
    let mut f = [1000.0f32; MAX_BANDS];
    let lo = lo.clamp(20.0, sr * 0.49);
    let hi = hi.clamp(20.0, sr * 0.49).max(lo * 1.0001);
    let n = bands.clamp(1, MAX_BANDS);
    if n == 1 {
        f[0] = (lo * hi).sqrt();
        return f;
    }
    let ratio = (hi / lo).powf(1.0 / (n - 1) as f32);
    let mut c = lo;
    for item in f.iter_mut().take(n) {
        *item = c;
        c *= ratio;
    }
    f
}

/// Modalità di una banda del banco di formanti.
#[derive(Clone, Copy, PartialEq)]
enum BandMode {
    Band,
    Low,
    High,
}

fn set_bq(b: &mut Bq, f: f32, q: f32, mode: BandMode, sr: f32) {
    match mode {
        BandMode::Low => b.lowpass(f, q, sr),
        BandMode::High => b.highpass(f, q, sr),
        BandMode::Band => b.bandpass(f, q, sr),
    }
}

fn set_band(b: &mut [Bq; 2], f: f32, q: f32, mode: BandMode, slope: u8, sr: f32) {
    set_bq(&mut b[0], f, q, mode, sr);
    if slope >= 2 {
        set_bq(&mut b[1], f, q, mode, sr);
    }
}

#[inline]
fn run_band(b: &mut [Bq; 2], x: f32, slope: u8) -> f32 {
    let y = b[0].process(x);
    if slope >= 2 {
        b[1].process(y)
    } else {
        y
    }
}

// ── EVOC 20 Filterbank ──────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EvocFilterbankParams {
    pub low_freq: f32,
    pub high_freq: f32,
    pub bands: u8,
    /// Spostamento dei formanti in semitoni.
    pub formant_shift: f32,
    /// 0 banda, 1 passa-alto (banda più bassa).
    pub lowest_mode: u8,
    /// 0 banda, 1 passa-basso (banda più alta).
    pub highest_mode: u8,
    pub resonance: f32,
    pub boost_a: f32,
    pub boost_b: f32,
    /// 1 = 6 dB/ottava, 2 = 12 dB/ottava.
    pub slope: u8,
    /// Crossfade A/B: 0 = solo A, 100 = solo B.
    pub fade_ab: f32,
    pub level_a: [f32; MAX_BANDS],
    pub level_b: [f32; MAX_BANDS],
    pub shift_lfo_int: f32,
    pub shift_lfo_rate: f32,
    pub shift_lfo_wave: u8,
    pub fade_lfo_int: f32,
    pub fade_lfo_rate: f32,
    pub fade_lfo_wave: u8,
    pub overdrive: bool,
    pub level: f32,
    /// 0 stereo input/stereo output, 1 mono input/stereo output.
    pub stereo_mode: u8,
    pub width: f32,
}

impl Default for EvocFilterbankParams {
    fn default() -> Self {
        EvocFilterbankParams {
            low_freq: 80.0,
            high_freq: 12000.0,
            bands: 10,
            formant_shift: 0.0,
            lowest_mode: 0,
            highest_mode: 0,
            resonance: 20.0,
            boost_a: 0.0,
            boost_b: 0.0,
            slope: 2,
            fade_ab: 50.0,
            level_a: [100.0; MAX_BANDS],
            level_b: [100.0; MAX_BANDS],
            shift_lfo_int: 0.0,
            shift_lfo_rate: 0.5,
            shift_lfo_wave: 0,
            fade_lfo_int: 0.0,
            fade_lfo_rate: 0.5,
            fade_lfo_wave: 0,
            overdrive: false,
            level: 0.0,
            stereo_mode: 0,
            width: 50.0,
        }
    }
}

#[derive(Clone)]
pub struct EvocFilterbank {
    sr: f32,
    a: [[[Bq; 2]; MAX_BANDS]; 2],
    b: [[[Bq; 2]; MAX_BANDS]; 2],
    lfo_shift: [Lfo; 2],
    lfo_fade: [Lfo; 2],
    pub params: EvocFilterbankParams,
}

impl EvocFilterbank {
    pub fn new(sr: f32) -> Self {
        let mut e = EvocFilterbank {
            sr: 0.0,
            a: [[[Bq::default(); 2]; MAX_BANDS]; 2],
            b: [[[Bq::default(); 2]; MAX_BANDS]; 2],
            lfo_shift: [Lfo::default(); 2],
            lfo_fade: [Lfo::default(); 2],
            params: EvocFilterbankParams::default(),
        };
        e.set_sample_rate(sr);
        e
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.params = EvocFilterbankParams::default();
        self.update(0.0);
    }
    pub fn set_params(&mut self, p: EvocFilterbankParams) {
        self.params = p;
        self.update(p.formant_shift);
    }
    fn update(&mut self, shift_semi: f32) {
        let p = self.params;
        let n = self.params.bands.clamp(1, MAX_BANDS as u8) as usize;
        let freqs = band_freqs(p.low_freq, p.high_freq, n, self.sr);
        let shift = 2f32.powf(shift_semi / 12.0);
        let q = 0.7 + p.resonance.clamp(0.0, 100.0) * 0.15;
        for ch in 0..2 {
            for i in 0..n {
                let f = (freqs[i] * shift).clamp(20.0, self.sr * 0.49);
                let mode = if i == 0 && p.lowest_mode == 1 {
                    BandMode::High
                } else if i == n - 1 && p.highest_mode == 1 {
                    BandMode::Low
                } else {
                    BandMode::Band
                };
                set_band(&mut self.a[ch][i], f, q, mode, p.slope, self.sr);
                set_band(&mut self.b[ch][i], f, q, mode, p.slope, self.sr);
            }
        }
    }
    pub fn reset(&mut self) {
        for ch in 0..2 {
            for i in 0..MAX_BANDS {
                self.a[ch][i][0].reset();
                self.a[ch][i][1].reset();
                self.b[ch][i][0].reset();
                self.b[ch][i][1].reset();
            }
        }
    }
    #[inline]
    fn overdrive(x: f32) -> f32 {
        (x * 1.5).tanh()
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let sr = self.sr;
        let steps = n as f32 / sr;
        // Modulazione (una valutazione per blocco: sufficiente per LFO lenti).
        let shift_mod = if p.shift_lfo_int > 0.0 {
            self.lfo_shift[0].next(p.shift_lfo_rate.max(0.001) * steps, p.shift_lfo_wave, 0.5)
                * p.shift_lfo_int.clamp(0.0, 100.0)
                * 0.24
        } else {
            0.0
        };
        let fade_mod = if p.fade_lfo_int > 0.0 {
            self.lfo_fade[0].next(p.fade_lfo_rate.max(0.001) * steps, p.fade_lfo_wave, 0.5)
                * p.fade_lfo_int.clamp(0.0, 100.0)
                * 0.01
        } else {
            0.0
        };
        self.update(p.formant_shift + shift_mod);
        let fade = (p.fade_ab * 0.01 + fade_mod).clamp(0.0, 1.0);
        let ga = (1.0 - fade) * db(p.boost_a);
        let gb = fade * db(p.boost_b);
        let level = db(p.level);
        let nb = p.bands.clamp(1, MAX_BANDS as u8) as usize;
        let mono = p.stereo_mode == 1;
        for i in 0..n {
            let mut xl = l[i];
            let mut xr = r[i];
            if mono {
                let m = (xl + xr) * 0.5;
                xl = m;
                xr = m;
            }
            let mut o = [0.0f32; 2];
            for ch in 0..2 {
                let x = if ch == 0 { xl } else { xr };
                let mut acc_a = 0.0f32;
                let mut acc_b = 0.0f32;
                for b in 0..nb {
                    let la = (p.level_a[b] * 0.01).clamp(0.0, 1.0);
                    let lb = (p.level_b[b] * 0.01).clamp(0.0, 1.0);
                    if la > 0.0 {
                        acc_a += run_band(&mut self.a[ch][b], x, p.slope) * la;
                    }
                    if lb > 0.0 {
                        acc_b += run_band(&mut self.b[ch][b], x, p.slope) * lb;
                    }
                }
                let mut y = acc_a * ga + acc_b * gb;
                if p.overdrive {
                    y = Self::overdrive(y);
                }
                o[ch] = y;
            }
            // Larghezza stereo (mid/side): 0 = centrato, 100 = normale.
            let w = p.width.clamp(0.0, 100.0) * 0.02;
            let mid = (o[0] + o[1]) * 0.5;
            let side = (o[0] - o[1]) * 0.5 * w;
            l[i] = ((mid + side) * level).clamp(-8.0, 8.0);
            r[i] = ((mid - side) * level).clamp(-8.0, 8.0);
        }
    }
}

// ── EVOC 20 TrackOscillator ─────────────────────────────────────────────────

/// Sezioni Analysis In e U/V Detection dell'EVOC 20 TrackOscillator (manuale).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EvocAnalysis {
    /// Attack/Release degli inseguitori d'inviluppo delle bande (ms).
    pub attack: f32,
    pub release: f32,
    /// Freeze: tiene lo spettro d'analisi corrente.
    pub freeze: bool,
    /// Analysis In: 0 Track, 1 Side Chain.
    pub analysis_in: u8,
    /// U/V Detection: sensibilità 0–100.
    pub uv_sens: f32,
    /// 0 Noise, 1 N + Syn, 2 Blend.
    pub uv_mode: u8,
    /// Livello del segnale che sostituisce le parti non vocalizzate (0–100 %).
    pub uv_level: f32,
}

impl Default for EvocAnalysis {
    fn default() -> Self {
        EvocAnalysis { attack: 2.0, release: 10.0, freeze: false, analysis_in: 0, uv_sens: 0.0, uv_mode: 0, uv_level: 50.0 }
    }
}

impl EvocAnalysis {
    pub fn get(&self, i: usize) -> Option<f32> {
        Some(match i {
            0 => self.attack,
            1 => self.release,
            2 => self.freeze as u8 as f32,
            3 => self.analysis_in as f32,
            4 => self.uv_sens,
            5 => self.uv_mode as f32,
            6 => self.uv_level,
            _ => return None,
        })
    }
    pub fn set(&mut self, i: usize, v: f32) {
        match i {
            0 => self.attack = v.clamp(0.5, 500.0),
            1 => self.release = v.clamp(1.0, 2000.0),
            2 => self.freeze = v >= 0.5,
            3 => self.analysis_in = v.round().clamp(0.0, 1.0) as u8,
            4 => self.uv_sens = v.clamp(0.0, 100.0),
            5 => self.uv_mode = v.round().clamp(0.0, 2.0) as u8,
            6 => self.uv_level = v.clamp(0.0, 100.0),
            _ => {}
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EvocTrackOscParams {
    #[serde(default)]
    pub ana: EvocAnalysis,
    /// 0 Track, 1 Side Chain, 2 Oscillator.
    pub synthesis_in: u8,
    pub bands: u8,
    pub fm_ratio: f32,
    pub fm_int: f32,
    pub coarse_tune: f32,
    pub fine_tune: f32,
    pub pitch_quantize: f32,
    pub quantize_glide: f32,
    pub root: u8,
    pub scale: u8,
    pub max_track: f32,
    pub low_freq: f32,
    pub high_freq: f32,
    pub lowest_mode: u8,
    pub highest_mode: u8,
    pub formant_stretch: f32,
    pub formant_shift: f32,
    pub resonance: f32,
    pub shift_int: f32,
    pub pitch_int: f32,
    pub lfo_rate: f32,
    pub lfo_wave: u8,
    /// 0 Vocoder, 1 Synthesis, 2 Analysis.
    pub signal: u8,
    pub level: f32,
    pub stereo_mode: u8,
    pub width: f32,
    /// 0 Old, 1 Cepstrum, 2 AKF.
    pub track_mode: u8,
    /// 0..100: seno → dente di sega → quadra.
    pub osc_wave: f32,
    /// 0 = segue l'intonazione, altrimenti frequenza fissa in Hz.
    pub fixed_note: f32,
}

impl Default for EvocTrackOscParams {
    fn default() -> Self {
        EvocTrackOscParams {
            ana: EvocAnalysis::default(),
            synthesis_in: 2,
            bands: 10,
            fm_ratio: 1.0,
            fm_int: 0.0,
            coarse_tune: 0.0,
            fine_tune: 0.0,
            pitch_quantize: 0.0,
            quantize_glide: 0.0,
            root: 0,
            scale: 0,
            max_track: 2000.0,
            low_freq: 80.0,
            high_freq: 12000.0,
            lowest_mode: 0,
            highest_mode: 0,
            formant_stretch: 1.0,
            formant_shift: 0.0,
            resonance: 20.0,
            shift_int: 0.0,
            pitch_int: 0.0,
            lfo_rate: 5.0,
            lfo_wave: 0,
            signal: 0,
            level: 0.0,
            stereo_mode: 0,
            width: 50.0,
            track_mode: 2,
            osc_wave: 0.0,
            fixed_note: 0.0,
        }
    }
}

#[derive(Clone)]
pub struct EvocTrackOsc {
    sr: f32,
    // Banchi per canale: analisi (b0) e sintesi (b1).
    ana: [[Bq; MAX_BANDS]; 2],
    syn: [[Bq; MAX_BANDS]; 2],
    env: [[f32; MAX_BANDS]; 2],
    hist: Vec<f32>,
    hist_len: usize,
    phase: [f32; 2],
    lfo: Lfo,
    pitch: f32,
    // U/V: passa-alto dell'analisi, inviluppi alto/totale, rumore
    uv_hp: [Bq; 2],
    uv_hi: f32,
    uv_all: f32,
    seed: u32,
    pub params: EvocTrackOscParams,
}

impl EvocTrackOsc {
    pub fn new(sr: f32) -> Self {
        let mut v = EvocTrackOsc {
            sr: 0.0,
            ana: [[Bq::default(); MAX_BANDS]; 2],
            syn: [[Bq::default(); MAX_BANDS]; 2],
            env: [[0.0; MAX_BANDS]; 2],
            hist: vec![0.0; 4096],
            hist_len: 0,
            phase: [0.0; 2],
            lfo: Lfo::default(),
            pitch: 0.0,
            uv_hp: [Bq::default(); 2],
            uv_hi: 0.0,
            uv_all: 0.0,
            seed: 0x1357_9bdf,
            params: EvocTrackOscParams::default(),
        };
        v.set_sample_rate(sr);
        v
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.update();
    }
    pub fn set_params(&mut self, p: EvocTrackOscParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        let n = p.bands.clamp(1, MAX_BANDS as u8) as usize;
        let freqs = band_freqs(p.low_freq, p.high_freq, n, self.sr);
        let q = 0.7 + p.resonance.clamp(0.0, 100.0) * 0.15;
        let stretch = p.formant_stretch.max(0.25);
        for ch in 0..2 {
            for i in 0..n {
                let f = (freqs[i] * stretch).clamp(20.0, self.sr * 0.49);
                let mode = if i == 0 && p.lowest_mode == 1 {
                    BandMode::High
                } else if i == n - 1 && p.highest_mode == 1 {
                    BandMode::Low
                } else {
                    BandMode::Band
                };
                set_band(&mut [self.ana[ch][i], Bq::default()], f, q, mode, 1, self.sr);
                set_band(&mut [self.syn[ch][i], Bq::default()], f, q, mode, 1, self.sr);
            }
        }
    }
    pub fn reset(&mut self) {
        for ch in 0..2 {
            for i in 0..MAX_BANDS {
                self.ana[ch][i].reset();
                self.syn[ch][i].reset();
                self.env[ch][i] = 0.0;
            }
        }
        self.hist_len = 0;
        self.phase = [0.0; 2];
        self.pitch = 0.0;
    }
    /// Stima l'intonazione tramite autocorrelazione normalizzata sul canale mono.
    fn detect_pitch(&self) -> f32 {
        let take = 1024.min(self.hist_len);
        if take < 256 {
            return 0.0;
        }
        let start = self.hist_len - take;
        // Decimazione ×2 per velocizzare l'autocorrelazione.
        let d: Vec<f32> = self.hist[start..self.hist_len].iter().step_by(2).copied().collect();
        let dsr = self.sr * 0.5;
        let mean = d.iter().sum::<f32>() / d.len() as f32;
        let min_lag = (dsr / self.params.max_track.max(50.0)).max(2.0) as usize;
        let max_lag = (dsr / 60.0).min(d.len() as f32 * 0.5) as usize;
        if max_lag <= min_lag {
            return 0.0;
        }
        let mut corr = vec![0.0f32; max_lag + 1];
        let mut best = 0.0f32;
        let mut best_lag = 0usize;
        // Track Mode «Old»: risoluzione più grossolana (un ritardo su due)
        let step = if self.params.track_mode == 0 { 2 } else { 1 };
        for lag in (min_lag..max_lag).step_by(step) {
            let mut s = 0.0f32;
            let mut e1 = 0.0f32;
            let mut e2 = 0.0f32;
            for j in 0..(d.len() - lag) {
                let a = d[j] - mean;
                let b = d[j + lag] - mean;
                s += a * b;
                e1 += a * a;
                e2 += b * b;
            }
            let c = s / (e1 * e2).sqrt().max(1e-9);
            corr[lag] = c;
            if c > best {
                best = c;
                best_lag = lag;
            }
        }
        // Cepstrum: privilegia il primo picco quasi massimo (spaziatura delle armoniche),
        // così evita gli errori d'ottava verso il basso; AKF tiene il massimo assoluto.
        if self.params.track_mode == 1 && best_lag > 0 {
            for lag in min_lag + 1..best_lag {
                if corr[lag] >= best * 0.9 && corr[lag] >= corr[lag - 1] && corr[lag] >= corr[lag + 1] {
                    best_lag = lag;
                    break;
                }
            }
        }
        if best < 0.5 || best_lag == 0 {
            0.0
        } else {
            dsr / best_lag as f32
        }
    }
    /// Quantizza la frequenza sulla scala (Root + Scale) con la forza Pitch Quantize.
    fn quantize(&self, hz: f32) -> f32 {
        let strength = self.params.pitch_quantize.clamp(0.0, 100.0) * 0.01;
        if hz <= 0.0 || strength <= 0.0 {
            return hz;
        }
        let midi = crate::effects::pitch::hz_to_midi(hz);
        let root = (self.params.root % 12) as i32;
        let degs = crate::effects::pitch::scale_intervals(self.params.scale);
        // grado della scala più vicino (in qualsiasi ottava)
        let mut target = midi.round();
        let mut best = f32::MAX;
        let base = (midi - root as f32).div_euclid(12.0) * 12.0 + root as f32;
        for oct in [-12.0f32, 0.0, 12.0] {
            for &d in degs {
                let c = base + oct + d as f32;
                if (c - midi).abs() < best {
                    best = (c - midi).abs();
                    target = c;
                }
            }
        }
        let q = midi + (target - midi) * strength;
        440.0 * 2f32.powf((q - 69.0) / 12.0)
    }
    #[inline]
    fn osc_sample(&self, phase: f32) -> f32 {
        // 0 seno → 50 dente di sega → 100 quadra.
        let w = self.params.osc_wave.clamp(0.0, 100.0) * 0.01;
        let s = (std::f32::consts::TAU * phase).sin();
        let saw = 2.0 * phase - 1.0;
        let sq = if phase < 0.5 { 1.0 } else { -1.0 };
        if w < 0.5 {
            let t = w * 2.0;
            s * (1.0 - t) + saw * t
        } else {
            let t = (w - 0.5) * 2.0;
            saw * (1.0 - t) + sq * t
        }
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], key: Option<(&[f32], &[f32])>) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let sr = self.sr;
        // Cronologia mono per il rilevamento d'intonazione.
        // Buffer lineare scorrevole (i più recenti in fondo). Prima, pieno il
        // buffer, si scriveva sempre all'inizio e il rilevatore leggeva una
        // finestra ferma: intonazione bloccata dopo ~85 ms.
        let cap = self.hist.len();
        let take = n.min(cap);
        if self.hist_len + take > cap {
            let drop = self.hist_len + take - cap;
            self.hist.copy_within(drop..self.hist_len, 0);
            self.hist_len -= drop;
        }
        for i in n - take..n {
            self.hist[self.hist_len] = (l[i] + r[i]) * 0.5;
            self.hist_len += 1;
        }
        // Rilevamento d'intonazione (una volta per blocco).
        let mut hz = if p.fixed_note > 0.0 {
            p.fixed_note
        } else {
            self.detect_pitch()
        };
        hz = self.quantize(hz);
        if hz > 0.0 {
            hz *= 2f32.powf(p.coarse_tune / 12.0);
            hz += p.fine_tune;
        }
        let steps = n as f32 / sr;
        // Pitch Quantize Glide: tempo di scorrimento verso l'altezza corretta (0–1 s)
        let glide = p.quantize_glide.clamp(0.0, 100.0) * 0.01;
        let k = if glide <= 0.0 { 1.0 } else { 1.0 - (-steps / glide).exp() };
        if self.pitch <= 0.0 || hz <= 0.0 {
            self.pitch = hz;
        } else {
            self.pitch += (hz - self.pitch) * k;
        }
        // LFO: sposta i formanti e l'intonazione.
        let lfo_v = self.lfo.next(p.lfo_rate.max(0.001) * steps, p.lfo_wave, 0.5);
        let shift_mod = lfo_v * p.shift_int.clamp(0.0, 100.0) * 0.24;
        let pitch_mod = lfo_v * p.pitch_int.clamp(0.0, 100.0) * 0.5;
        let shift = p.formant_shift + shift_mod;
        // Aggiorna i banchi con lo spostamento corrente.
        {
            let nbands = p.bands.clamp(1, MAX_BANDS as u8) as usize;
            let freqs = band_freqs(p.low_freq, p.high_freq, nbands, sr);
            let s2 = 2f32.powf(shift / 12.0);
            let q = 0.7 + p.resonance.clamp(0.0, 100.0) * 0.15;
            for ch in 0..2 {
                for i in 0..nbands {
                    let f = (freqs[i] * p.formant_stretch.max(0.25) * s2).clamp(20.0, sr * 0.49);
                    let mode = if i == 0 && p.lowest_mode == 1 {
                        BandMode::High
                    } else if i == nbands - 1 && p.highest_mode == 1 {
                        BandMode::Low
                    } else {
                        BandMode::Band
                    };
                    let a1 = self.ana[ch][i];
                    self.ana[ch][i] = a1;
                    set_bq(&mut self.ana[ch][i], f, q, mode, sr);
                    set_bq(&mut self.syn[ch][i], f, q, mode, sr);
                }
            }
        }
        let nb = p.bands.clamp(1, MAX_BANDS as u8) as usize;
        let level = db(p.level);
        // Analysis In: Attack/Release degli inviluppi delle bande (ms)
        let an = p.ana;
        let atk = 1.0 - (-1.0 / (an.attack.clamp(0.5, 500.0) * 0.001 * sr)).exp();
        let rel = 1.0 - (-1.0 / (an.release.clamp(1.0, 2000.0) * 0.001 * sr)).exp();
        for h in self.uv_hp.iter_mut() {
            h.highpass(3500.0, 0.707, sr);
        }
        // U/V: soglia sul rapporto tra energia acuta e totale (più sensibile = soglia più bassa)
        let uv_thr = 0.9 - an.uv_sens.clamp(0.0, 100.0) * 0.008;
        let uv_lvl = an.uv_level.clamp(0.0, 100.0) * 0.01;
        let uv_k = 1.0 - (-1.0 / (0.005 * sr)).exp();
        // Stereo Mode: s/s = due banchi separati, m/s = ingresso sommato in mono
        let mono_in = p.stereo_mode == 1;
        for i in 0..n {
            // Analysis In: Track = ingresso del canale, Side Chain = segnale chiave (se c'è)
            let (sl0, sr0) = match (an.analysis_in, key) {
                (1, Some((kl, kr))) => (kl.get(i).copied().unwrap_or(0.0), kr.get(i).copied().unwrap_or(0.0)),
                _ => (l[i], r[i]),
            };
            let (inl, inr) = if mono_in { let m = (sl0 + sr0) * 0.5; (m, m) } else { (sl0, sr0) };
            // Sorgente di sintesi.
            let (mut synl, mut synr) = match p.synthesis_in {
                2 => {
                    // Oscillatore che segue l'intonazione.
                    let f = (self.pitch.max(0.0) * 2f32.powf(pitch_mod / 12.0)).clamp(20.0, 12000.0);
                    let inc = f / sr;
                    let mut o = [0.0f32; 2];
                    for ch in 0..2 {
                        let ph = self.phase[ch];
                        let fm = if p.fm_int > 0.0 {
                            (std::f32::consts::TAU * ph * p.fm_ratio).sin() * p.fm_int * 0.1
                        } else {
                            0.0
                        };
                        o[ch] = self.osc_sample((ph + fm).rem_euclid(1.0));
                        self.phase[ch] = (ph + inc).fract();
                    }
                    (o[0], o[1])
                }
                1 => match key {
                    Some((kl, kr)) => (
                        kl.get(i).copied().unwrap_or(0.0),
                        kr.get(i).copied().unwrap_or(0.0),
                    ),
                    None => (l[i], r[i]),
                },
                _ => (l[i], r[i]),
            };
            // U/V Detection: le parti non vocalizzate (sibilanti, rumore) si
            // sostituiscono con rumore, rumore + sintesi o l'analisi filtrata (Blend).
            let hl = self.uv_hp[0].process(inl);
            let hr = self.uv_hp[1].process(inr);
            if an.uv_sens > 0.0 || an.uv_mode == 2 {
                let mono = (inl + inr) * 0.5;
                let hm = (hl + hr) * 0.5;
                self.uv_hi += (hm * hm - self.uv_hi) * uv_k;
                self.uv_all += (mono * mono - self.uv_all) * uv_k;
                let unvoiced = an.uv_sens > 0.0 && self.uv_all > 1e-7 && self.uv_hi / self.uv_all > uv_thr;
                self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let nz = ((self.seed >> 8) as f32 / 8388608.0 - 1.0) * 0.5;
                match an.uv_mode {
                    2 => {
                        synl += hl * uv_lvl;
                        synr += hr * uv_lvl;
                    }
                    1 if unvoiced => {
                        synl = synl * 0.5 + nz * uv_lvl;
                        synr = synr * 0.5 + nz * uv_lvl;
                    }
                    0 if unvoiced => {
                        synl = nz * uv_lvl;
                        synr = nz * uv_lvl;
                    }
                    _ => {}
                }
            }
            // Analisi: inviluppi per banda del segnale d'ingresso.
            let a_in = [inl, inr];
            let mut ana_out = [0.0f32; 2];
            let mut syn_out = [0.0f32; 2];
            for ch in 0..2 {
                let xa = a_in[ch];
                let xs = if ch == 0 { synl } else { synr };
                let mut acc = 0.0f32;
                for b in 0..nb {
                    let eb = self.ana[ch][b].process(xa).abs();
                    // Freeze: lo spettro d'analisi resta quello corrente
                    if !an.freeze {
                        let c = if eb > self.env[ch][b] { atk } else { rel };
                        self.env[ch][b] += (eb - self.env[ch][b]) * c;
                    }
                    acc += self.syn[ch][b].process(xs) * self.env[ch][b] * 4.0;
                }
                ana_out[ch] = xa;
                syn_out[ch] = acc;
            }
            let _ = (&mut synl, &mut synr);
            let o = match p.signal {
                1 => syn_out,
                2 => ana_out,
                _ => [(syn_out[0] * 0.8 + ana_out[0] * 0.2), (syn_out[1] * 0.8 + ana_out[1] * 0.2)],
            };
            let w = p.width.clamp(0.0, 100.0) * 0.02;
            let mid = (o[0] + o[1]) * 0.5;
            let side = (o[0] - o[1]) * 0.5 * w;
            l[i] = ((mid + side) * level).clamp(-8.0, 8.0);
            r[i] = ((mid - side) * level).clamp(-8.0, 8.0);
        }
    }
}

/// Un vocoder contiene 20 fader per banco: due array di livelli.
pub fn default_band_levels() -> [f32; MAX_BANDS] {
    [100.0; MAX_BANDS]
}
