//! Amplificatori della Fase 24: Amp Designer e Bass Amp Designer.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «Amps and pedals» (12–56). Il modulo
//! riusa i biquad (`Bq`/`OnePole`) di `distortion` e il motore `RvCore`
//! (reverb) per ricreare la catena amplificatore → diffusore → microfono.

use crate::effects::distortion::Bq;
use crate::effects::pedals::Os2;
use crate::effects::reverb::{RvCore, RvSettings};

#[inline]
fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

#[inline]
fn soft(x: f32) -> f32 {
    x.tanh()
}

// ── Amp Designer ────────────────────────────────────────────────────────────

pub const AMP_MODELS: usize = 26;
pub const AMP_CABS: usize = 26;
pub const AMP_EQS: usize = 5;
pub const AMP_MICS: usize = 7;
pub const AMP_REVERBS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AmpDesignerParams {
    pub model: u8,
    pub amp: u8,
    pub cabinet: u8,
    pub eq_type: u8,
    pub gain: f32,
    pub presence: f32,
    pub master: f32,
    pub bass: f32,
    pub mids: f32,
    pub treble: f32,
    pub output: f32,
    pub reverb_on: bool,
    pub reverb_type: u8,
    pub reverb_level: f32,
    pub trem_on: bool,
    /// `false` = tremolo (ampiezza), `true` = vibrato (intonazione).
    pub trem_vib: bool,
    pub depth: f32,
    pub speed: f32,
    pub sync: bool,
    pub mic_type: u8,
    pub mic_x: f32,
    pub mic_y: f32,
}

impl Default for AmpDesignerParams {
    fn default() -> Self {
        AmpDesignerParams {
            model: 0,
            amp: 0,
            cabinet: 0,
            eq_type: 0,
            gain: 5.0,
            presence: 5.0,
            master: 5.0,
            bass: 0.0,
            mids: 0.0,
            treble: 0.0,
            output: 0.0,
            reverb_on: false,
            reverb_type: 0,
            reverb_level: 30.0,
            trem_on: false,
            trem_vib: false,
            depth: 50.0,
            speed: 5.0,
            sync: false,
            mic_type: 0,
            mic_x: 0.0,
            mic_y: 0.0,
        }
    }
}

/// Carattere dell'amplificatore: (guadagno extra dB, bassi, medi, acuti).
fn amp_voice(amp: u8) -> (f32, f32, f32, f32) {
    match amp {
        0..=2 => (0.0, 1.5, 2.0, 0.0),    // Tweed: caldo
        3..=7 => (1.5, 0.5, -1.5, 1.0),   // Americani classici: puliti, medi scavati
        8..=10 => (10.0, 1.0, 2.5, 1.0),  // Stack britannici: molto gain
        11..=14 => (4.0, 0.5, 2.0, 1.5),  // Combo britannici: crunch
        15..=18 => (3.0, 0.0, 1.0, 3.0),  // Alternative: brillanti
        19..=21 => (14.0, 2.0, -2.0, 2.0), // Metal: gain estremo, medi scavati
        _ => (0.5, 0.0, 0.5, 0.5),        // Aggiuntivi
    }
}

/// Carattere del diffusore: (taglio bassi Hz, taglio alti Hz, risonanza bassi dB).
fn cab_voice(cab: u8) -> (f32, f32, f32) {
    if cab >= 25 {
        return (10.0, 20000.0, 0.0); // Direct
    }
    let low = 70.0 + (cab % 4) as f32 * 15.0;
    let high = 5200.0 - (cab % 6) as f32 * 350.0;
    let res = 1.5 + (cab % 3) as f32;
    (low, high, res)
}

/// Voce del tipo di EQ: (bassi, medi, acuti, freq centrale dei medi).
fn eq_voice(eq: u8) -> (f32, f32, f32, f32) {
    match eq {
        0 => (-1.0, 1.0, 3.0, 900.0),  // British Bright
        1 => (1.0, 2.0, 0.0, 700.0),   // Vintage
        2 => (1.0, -3.0, 1.0, 600.0),  // U.S. Classic
        3 => (0.0, 1.0, 2.0, 1000.0),  // Modern
        _ => (2.0, 1.0, 1.0, 800.0),   // Boutique
    }
}

/// Voce del microfono: (scarto dei bassi medi dB, enfasi acuti dB).
fn mic_voice(mic: u8) -> (f32, f32) {
    match mic {
        0 => (0.0, 0.0),   // Condenser 87
        1 => (0.0, 1.0),   // Condenser 414
        2 => (-1.5, 2.0),  // Dynamic 20
        3 => (-1.5, 3.0),  // Dynamic 57
        4 => (-1.0, 2.0),  // Dynamic 421
        5 => (-1.5, 3.5),  // Dynamic 609
        _ => (1.0, -2.0),  // Ribbon 121
    }
}

#[derive(Clone)]
pub struct AmpDesigner {
    sr: f32,
    pre_hp: [Bq; 2],
    bass: [Bq; 2],
    mid: [Bq; 2],
    treble: [Bq; 2],
    presence: [Bq; 2],
    cab_hp: [Bq; 2],
    cab_lp: [Bq; 2],
    mic_hs: [Bq; 2],
    mic_bass: [Bq; 2],
    core: RvCore,
    os: Os2,
    vb_l: Vec<f32>,
    vb_r: Vec<f32>,
    vb_pos: usize,
    phase: f32,
    pub params: AmpDesignerParams,
}

impl AmpDesigner {
    pub fn new(sr: f32) -> Self {
        let mut a = AmpDesigner {
            sr: 0.0,
            pre_hp: [Bq::default(); 2],
            bass: [Bq::default(); 2],
            mid: [Bq::default(); 2],
            treble: [Bq::default(); 2],
            presence: [Bq::default(); 2],
            cab_hp: [Bq::default(); 2],
            cab_lp: [Bq::default(); 2],
            mic_hs: [Bq::default(); 2],
            mic_bass: [Bq::default(); 2],
            core: RvCore::new(sr),
            os: Os2::default(),
            vb_l: Vec::new(),
            vb_r: Vec::new(),
            vb_pos: 0,
            phase: 0.0,
            params: AmpDesignerParams::default(),
        };
        a.set_sample_rate(sr);
        a
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        let cap = (self.sr * 0.02) as usize + 8;
        self.vb_l = vec![0.0; cap];
        self.vb_r = vec![0.0; cap];
        self.vb_pos = 0;
        self.core = RvCore::new(self.sr);
        self.update();
    }
    pub fn set_params(&mut self, p: AmpDesignerParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        let (_, ab, am, at) = amp_voice(p.amp);
        let (_, _, _, eq_mid) = eq_voice(p.eq_type);
        let (eb, em, et, _) = eq_voice(p.eq_type);
        let (cl, ch, cres) = cab_voice(p.cabinet);
        let (ml, mt) = mic_voice(p.mic_type);
        // Posizione: al centro (0) più corpo; sul bordo (100) più brillante.
        let pos_bass = 3.0 - p.mic_x.clamp(0.0, 100.0) * 0.06;
        let pos_treb = p.mic_x.clamp(0.0, 100.0) * 0.02;
        // Distanza: vicino (0) più bassi, lontano (100) più sottile.
        let dist_bass = 2.0 - p.mic_y.clamp(0.0, 100.0) * 0.03;

        let bass_db = p.bass + ab + eb + cres + ml * 0.5 + pos_bass + dist_bass;
        let mid_db = p.mids + am + em;
        let treble_db = p.treble + at + et + mt + pos_treb;
        let pres_db = (p.presence - 5.0) * 3.0;

        for c in 0..2 {
            self.pre_hp[c].highpass(60.0, 0.707, self.sr);
            self.bass[c].low_shelf(100.0, bass_db, self.sr);
            self.mid[c].peak(eq_mid, 0.8, mid_db, self.sr);
            self.treble[c].high_shelf(3000.0, treble_db, self.sr);
            self.presence[c].high_shelf(4000.0, pres_db, self.sr);
            self.cab_hp[c].highpass(cl, 0.707, self.sr);
            self.cab_lp[c].lowpass(ch, 0.707, self.sr);
            self.mic_hs[c].high_shelf(4000.0, mt * 0.5, self.sr);
            self.mic_bass[c].low_shelf(150.0, ml + pos_bass, self.sr);
        }
    }
    pub fn reset(&mut self) {
        for c in 0..2 {
            self.pre_hp[c].reset();
            self.bass[c].reset();
            self.mid[c].reset();
            self.treble[c].reset();
            self.presence[c].reset();
            self.cab_hp[c].reset();
            self.cab_lp[c].reset();
            self.mic_hs[c].reset();
            self.mic_bass[c].reset();
        }
        for v in self.vb_l.iter_mut() {
            *v = 0.0;
        }
        for v in self.vb_r.iter_mut() {
            *v = 0.0;
        }
        self.vb_pos = 0;
        self.core = RvCore::new(self.sr);
        self.os.reset();
        self.phase = 0.0;
    }
    fn reverb_settings(&self) -> RvSettings {
        let t = self.params.reverb_type.min(9);
        let spring = t < 7;
        RvSettings {
            size: 30.0,
            decay: if spring { 1.2 } else { 2.4 },
            density: if spring { 70.0 } else { 50.0 },
            damping: [20.0, 45.0, 60.0, 25.0, 55.0, 35.0, 30.0, 40.0, 35.0, 50.0][t as usize],
            early: 25.0,
            late: 90.0,
            high_cut: if t == 3 || t == 0 { 9000.0 } else { 6000.0 },
            ..RvSettings::default()
        }
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.process_bpm(l, r, 120.0);
    }
    /// Come `process`, con il Ritmo del progetto per il tremolo/vibrato in Sync.
    pub fn process_bpm(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let (again, _, _, _) = amp_voice(p.amp);
        let (mg, _, _, _) = amp_voice(p.model);
        let drive = db(p.gain.clamp(0.0, 10.0) * 3.0 + again + mg * 0.5);
        // Il Master produce saturazione e compressione.
        let master = db((p.master.clamp(0.0, 10.0) * 1.5) - 7.5);
        let out = db(p.output);
        let rev = if p.reverb_on { p.reverb_level.clamp(0.0, 100.0) * 0.01 } else { 0.0 };
        let rs = self.reverb_settings();
        let depth = if p.trem_on { p.depth.clamp(0.0, 100.0) * 0.01 } else { 0.0 };
        let mut hz = p.speed.clamp(0.05, 20.0);
        if p.sync {
            // Sync: la velocità si aggancia alla divisione musicale più vicina al Ritmo
            let mut best = (f32::MAX, hz);
            for idx in 0..=20u8 {
                let h = crate::effects::modulation::sync_hz(idx, bpm);
                let d = (h / hz).ln().abs();
                if d < best.0 {
                    best = (d, h);
                }
            }
            hz = best.1;
        }
        let inc = hz / self.sr;
        let vib = p.trem_vib;
        let vb_len = self.vb_l.len();
        // Modulazione del ritardo per il vibrato (fino a ~3 ms).
        let vib_max = (self.sr * 0.003) as f32;
        for i in 0..n {
            let (xl, xr) = self.os.process(l[i] * drive, r[i] * drive, 0, &|x, _| soft(x));
            let mut xl = xl * master;
            let mut xr = xr * master;
            let mut xl = self.pre_hp[0].process(xl);
            let mut xr = self.pre_hp[1].process(xr);
            xl = self.bass[0].process(xl);
            xr = self.bass[1].process(xr);
            xl = self.mid[0].process(xl);
            xr = self.mid[1].process(xr);
            xl = self.treble[0].process(xl);
            xr = self.treble[1].process(xr);
            xl = self.presence[0].process(xl);
            xr = self.presence[1].process(xr);
            xl = self.cab_hp[0].process(xl);
            xr = self.cab_hp[1].process(xr);
            xl = self.cab_lp[0].process(xl);
            xr = self.cab_lp[1].process(xr);
            xl = self.mic_hs[0].process(xl);
            xr = self.mic_hs[1].process(xr);
            xl = self.mic_bass[0].process(xl);
            xr = self.mic_bass[1].process(xr);
            // Tremolo (ampiezza) o vibrato (intonazione).
            let osc = (std::f32::consts::TAU * self.phase).sin();
            self.phase = (self.phase + inc).fract();
            if depth > 0.0 {
                if vib {
                    let d = (0.5 - 0.5 * osc) * depth * vib_max;
                    self.vb_l[self.vb_pos] = xl;
                    self.vb_r[self.vb_pos] = xr;
                    let read = (self.vb_pos as f32 + vb_len as f32 - d) as usize % vb_len;
                    xl = self.vb_l[read];
                    xr = self.vb_r[read];
                } else {
                    let m = 1.0 - depth * 0.5 * (1.0 - osc);
                    xl *= m;
                    xr *= m;
                }
            }
            self.vb_pos = (self.vb_pos + 1) % vb_len;
            let (wl, wr) = self.core.process_sample(xl, xr, &rs);
            xl = xl * (1.0 - rev) + wl * rev;
            xr = xr * (1.0 - rev) + wr * rev;
            l[i] = (xl * out).clamp(-8.0, 8.0);
            r[i] = (xr * out).clamp(-8.0, 8.0);
        }
    }
}

// ── Bass Amp Designer ───────────────────────────────────────────────────────

pub const BASS_AMPS: usize = 3;
pub const BASS_CABS: usize = 8;
pub const BASS_GRAPHIC_BANDS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BassAmpDesignerParams {
    pub amp: u8,
    pub cabinet: u8,
    /// 0 canale I (0 dB), 1 canale II (−15 dB).
    pub channel: u8,
    pub bright: bool,
    pub gain: f32,
    pub master: f32,
    pub output: f32,
    pub eq_on: bool,
    pub bass: f32,
    pub mids: f32,
    pub treble: f32,
    pub low_sw: u8,
    pub mid123: u8,
    pub high_sw: u8,
    pub di_boost: f32,
    pub di_hf_cut: bool,
    pub di_tone: u8,
    pub di_tone_on: bool,
    /// −100 = solo ampli, +100 = solo D.I.
    pub blend: f32,
    pub comp_on: bool,
    pub comp_hard: bool,
    pub comp_amount: f32,
    pub comp_gain: f32,
    pub add_eq_on: bool,
    /// 0 grafico, 1 parametrico.
    pub add_eq_type: u8,
    pub add_eq_post: bool,
    pub graphic: [f32; BASS_GRAPHIC_BANDS],
    pub hi_gain: f32,
    pub hi_freq: f32,
    pub hi_q: f32,
    pub lo_gain: f32,
    pub lo_freq: f32,
    pub lo_q: f32,
    /// 0 Condenser 87, 1 Dynamic 20, 2 Dynamic 421.
    pub mic_type: u8,
    /// Posizione sul cono: 0 centro (pieno), 100 bordo (sottile).
    pub mic_x: f32,
    /// Distanza: 0 vicino (più bassi), 100 lontano (più magro).
    pub mic_y: f32,
}

impl Default for BassAmpDesignerParams {
    fn default() -> Self {
        BassAmpDesignerParams {
            amp: 0,
            cabinet: 0,
            channel: 0,
            bright: false,
            gain: 5.0,
            master: 5.0,
            output: 0.0,
            eq_on: true,
            bass: 0.0,
            mids: 0.0,
            treble: 0.0,
            low_sw: 0,
            mid123: 0,
            high_sw: 0,
            di_boost: 5.0,
            di_hf_cut: false,
            di_tone: 0,
            di_tone_on: true,
            blend: 0.0,
            comp_on: false,
            comp_hard: false,
            comp_amount: 5.0,
            comp_gain: 0.0,
            add_eq_on: false,
            add_eq_type: 0,
            add_eq_post: false,
            graphic: [0.0; BASS_GRAPHIC_BANDS],
            hi_gain: 0.0,
            hi_freq: 2000.0,
            hi_q: 1.0,
            lo_gain: 0.0,
            lo_freq: 250.0,
            lo_q: 1.0,
            mic_type: 0,
            mic_x: 0.0,
            mic_y: 0.0,
        }
    }
}

/// Voce del microfono per basso: (bassi dB, medi-bassi dB, acuti dB).
fn bass_mic_voice(mic: u8) -> (f32, f32, f32) {
    match mic {
        0 => (0.0, 0.0, 0.0),    // Condenser 87: trasparente e bilanciato
        1 => (-1.0, -2.0, 2.5),  // Dynamic 20: più brillante e incisivo
        _ => (0.5, -1.0, 1.5),   // Dynamic 421: esteso, con leggero punch
    }
}

/// Carattere dell'amplificatore per basso: (gain extra dB, bassi, medi, acuti).
fn bass_amp_voice(amp: u8) -> (f32, f32, f32, f32) {
    match amp {
        0 => (3.0, 2.0, 1.0, 0.0),  // Classic Amp: fondamentale piena
        1 => (2.0, 1.0, 1.5, 0.5),  // Flip Top: caldo
        _ => (4.0, 1.5, 0.0, 1.5),  // Modern Amp: articolato
    }
}

/// Carattere del cabinet per basso: (bassi Hz, alti Hz, enfasi bassi dB).
fn bass_cab_voice(cab: u8) -> (f32, f32, f32) {
    match cab {
        0 => (40.0, 4500.0, 3.0),   // 1x15" profondo
        1 => (60.0, 6000.0, 1.0),   // 1x10" punchy
        2 => (90.0, 7000.0, 0.0),   // 1x6"
        3 => (45.0, 5000.0, 2.5),   // 8x10"
        4 => (40.0, 4500.0, 3.0),   // Flip Top 1x15"
        5 => (45.0, 5500.0, 2.0),   // 3 vie
        6 => (10.0, 20000.0, 0.0),  // Direct PowerAmp
        _ => (10.0, 20000.0, 0.0),  // Direct PreAmp
    }
}

/// Curva di tono del D.I. box (0 = piatto, 1–6 = preset del manuale).
fn di_tone_eq(tone: u8) -> (f32, f32, f32) {
    // (freq Hz, guadagno dB, Q)
    match tone {
        1 => (800.0, -6.0, 1.0),
        2 => (800.0, -15.0, 1.5),
        3 => (1000.0, -3.0, 0.8),
        4 => (8000.0, -3.0, 1.0),
        5 => (900.0, 4.0, 0.6),
        6 => (900.0, 4.0, 0.6),
        _ => (800.0, 0.0, 1.0),
    }
}

#[derive(Clone)]
pub struct BassAmpDesigner {
    sr: f32,
    bass: [Bq; 2],
    mid: [Bq; 2],
    treble: [Bq; 2],
    bright: [Bq; 2],
    cab_hp: [Bq; 2],
    cab_lp: [Bq; 2],
    di_lp: [Bq; 2],
    di_hf: [Bq; 2],
    di_tone: [Bq; 2],
    graphic: [[Bq; 2]; BASS_GRAPHIC_BANDS],
    hi: [Bq; 2],
    lo: [Bq; 2],
    mic_hs: [Bq; 2],
    mic_bass: [Bq; 2],
    mic_lm: [Bq; 2],
    comp_env: f32,
    os: Os2,
    pub params: BassAmpDesignerParams,
}

const BASS_GRAPHIC_FREQS: [f32; BASS_GRAPHIC_BANDS] = [80.0, 200.0, 600.0, 1600.0, 5000.0];

impl BassAmpDesigner {
    pub fn new(sr: f32) -> Self {
        let mut b = BassAmpDesigner {
            sr: 0.0,
            bass: [Bq::default(); 2],
            mid: [Bq::default(); 2],
            treble: [Bq::default(); 2],
            bright: [Bq::default(); 2],
            cab_hp: [Bq::default(); 2],
            cab_lp: [Bq::default(); 2],
            di_lp: [Bq::default(); 2],
            di_hf: [Bq::default(); 2],
            di_tone: [Bq::default(); 2],
            graphic: [[Bq::default(); 2]; BASS_GRAPHIC_BANDS],
            hi: [Bq::default(); 2],
            lo: [Bq::default(); 2],
            mic_hs: [Bq::default(); 2],
            mic_bass: [Bq::default(); 2],
            mic_lm: [Bq::default(); 2],
            comp_env: 0.0,
            os: Os2::default(),
            params: BassAmpDesignerParams::default(),
        };
        b.set_sample_rate(sr);
        b
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr.max(1.0) - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr.max(1.0);
        self.update();
    }
    pub fn set_params(&mut self, p: BassAmpDesignerParams) {
        self.params = p;
        self.update();
    }
    fn update(&mut self) {
        let p = self.params;
        let (_, aa, am, at) = bass_amp_voice(p.amp);
        let (cl, ch, cres) = bass_cab_voice(p.cabinet);
        // Gli interruttori Low/Mid/High modificano la risposta dei controlli EQ.
        let low_bias = if p.low_sw == 0 { 0.0 } else { -3.0 };
        let mid_bias = match p.mid123 {
            0 => 0.0,
            1 => -2.0,
            _ => 1.5,
        };
        let high_bias = if p.high_sw == 0 { 0.0 } else { 2.5 };
        let bright_db = if p.bright { 4.0 } else { 0.0 };
        let bass_db = p.bass + aa + cres + low_bias;
        let mid_db = p.mids + am + mid_bias;
        let treble_db = p.treble + at + high_bias;
        // Microfono: tipo + posizione sul cono + distanza.
        let (mb, mlm, mt) = bass_mic_voice(p.mic_type);
        let pos_bass = 3.0 - p.mic_x.clamp(0.0, 100.0) * 0.06;
        let pos_treb = p.mic_x.clamp(0.0, 100.0) * 0.02;
        let dist_bass = 2.0 - p.mic_y.clamp(0.0, 100.0) * 0.03;
        let mic_bass_db = mb + pos_bass + dist_bass;
        let mic_lm_db = mlm;
        let mic_hs_db = mt + pos_treb;
        for c in 0..2 {
            self.bass[c].low_shelf(100.0, bass_db, self.sr);
            self.mid[c].peak(700.0, 0.8, mid_db, self.sr);
            self.treble[c].high_shelf(3000.0, treble_db, self.sr);
            self.bright[c].high_shelf(2500.0, bright_db, self.sr);
            self.cab_hp[c].highpass(cl, 0.707, self.sr);
            self.cab_lp[c].lowpass(ch, 0.707, self.sr);
            // D.I.: taglio alti (HF Cut) e filtro di presenza.
            self.di_hf[c].highpass(120.0, 0.707, self.sr);
            self.di_lp[c].lowpass(12000.0, 0.707, self.sr);
            let (tf, tg, tq) = di_tone_eq(if p.di_tone_on { p.di_tone } else { 0 });
            self.di_tone[c].peak(tf, tq, tg, self.sr);
            for b in 0..BASS_GRAPHIC_BANDS {
                self.graphic[b][c].peak(BASS_GRAPHIC_FREQS[b], 1.0, p.graphic[b], self.sr);
            }
            self.hi[c].peak(p.hi_freq.clamp(200.0, 12000.0), p.hi_q.max(0.1), p.hi_gain, self.sr);
            self.lo[c].peak(p.lo_freq.clamp(30.0, 2000.0), p.lo_q.max(0.1), p.lo_gain, self.sr);
            self.mic_bass[c].low_shelf(120.0, mic_bass_db, self.sr);
            self.mic_lm[c].peak(350.0, 0.9, mic_lm_db, self.sr);
            self.mic_hs[c].high_shelf(3000.0, mic_hs_db, self.sr);
        }
    }
    pub fn reset(&mut self) {
        for c in 0..2 {
            self.bass[c].reset();
            self.mid[c].reset();
            self.treble[c].reset();
            self.bright[c].reset();
            self.cab_hp[c].reset();
            self.cab_lp[c].reset();
            self.di_lp[c].reset();
            self.di_hf[c].reset();
            self.di_tone[c].reset();
            self.hi[c].reset();
            self.lo[c].reset();
            self.mic_bass[c].reset();
            self.mic_lm[c].reset();
            self.mic_hs[c].reset();
            for b in 0..BASS_GRAPHIC_BANDS {
                self.graphic[b][c].reset();
            }
        }
        self.comp_env = 0.0;
        self.os.reset();
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let (again, _, _, _) = bass_amp_voice(p.amp);
        let chan = if p.channel == 0 { 0.0 } else { -15.0 };
        let drive = db(p.gain.clamp(0.0, 10.0) * 3.0 + again + chan);
        let master = db(p.master.clamp(0.0, 10.0) * 1.5 - 7.5);
        let di_boost = db(p.di_boost.clamp(0.0, 10.0) * 2.0 - 6.0);
        let out = db(p.output);
        // Blend: −100 solo ampli, +100 solo D.I.
        let (amp_gain, di_gain) = {
            let b = p.blend.clamp(-100.0, 100.0) * 0.01;
            (((1.0 - b) * 0.5).clamp(0.0, 1.0), ((1.0 + b) * 0.5).clamp(0.0, 1.0))
        };
        let comp_on = p.comp_on;
        let comp_amt = p.comp_amount.clamp(0.0, 10.0) * 0.1;
        let comp_gain = db(p.comp_gain);
        // Attacco/rilascio: Hard = veloce, Soft = lento.
        let (atk, rel) = if p.comp_hard { (0.005, 0.02) } else { (0.001, 0.0005) };
        for i in 0..n {
            let xl = l[i];
            let xr = r[i];
            // Percorso amplificatore.
            let (sl, sr) = self.os.process(xl * drive, xr * drive, 0, &|x, _| soft(x));
            let mut al = sl * master;
            let mut ar = sr * master;
            if p.eq_on {
                al = self.bass[0].process(al);
                ar = self.bass[1].process(ar);
                al = self.mid[0].process(al);
                ar = self.mid[1].process(ar);
                al = self.treble[0].process(al);
                ar = self.treble[1].process(ar);
            }
            // Pre-amp (manuale, «signal flow»): EQ → [EQ aggiuntivo Pre] → compressore →
            // [EQ aggiuntivo Post]. Pre/Post conta solo con il compressore acceso.
            let add_eq = |s: &mut Self, x: f32, c: usize| {
                if p.add_eq_type == 0 {
                    let mut y = x;
                    for b in 0..BASS_GRAPHIC_BANDS {
                        y = s.graphic[b][c].process(y);
                    }
                    y
                } else {
                    let y = s.hi[c].process(x);
                    s.lo[c].process(y)
                }
            };
            let eq_post = comp_on && p.add_eq_post;
            if p.add_eq_on && !eq_post {
                al = add_eq(self, al, 0);
                ar = add_eq(self, ar, 1);
            }
            if comp_on {
                let x = al.abs().max(ar.abs());
                let c = if x > self.comp_env { atk } else { rel };
                self.comp_env += (x - self.comp_env) * c;
                let thr = 0.1;
                let g = if self.comp_env > thr {
                    db(-comp_amt * 24.0 * ((self.comp_env / thr).log2().max(0.0))).clamp(0.05, 1.0)
                } else {
                    1.0
                };
                al *= g * comp_gain;
                ar *= g * comp_gain;
            } else {
                self.comp_env = 0.0;
            }
            if p.add_eq_on && eq_post {
                al = add_eq(self, al, 0);
                ar = add_eq(self, ar, 1);
            }
            al = self.bright[0].process(al);
            ar = self.bright[1].process(ar);
            al = self.cab_hp[0].process(al);
            ar = self.cab_hp[1].process(ar);
            al = self.cab_lp[0].process(al);
            ar = self.cab_lp[1].process(ar);
            // Microfono sul cabinet (solo percorso amplificatore).
            al = self.mic_bass[0].process(al);
            ar = self.mic_bass[1].process(ar);
            al = self.mic_lm[0].process(al);
            ar = self.mic_lm[1].process(ar);
            al = self.mic_hs[0].process(al);
            ar = self.mic_hs[1].process(ar);
            // Percorso D.I.
            let mut dl = xl * di_boost;
            let mut dr = xr * di_boost;
            if p.di_hf_cut {
                dl = self.di_hf[0].process(dl);
                dr = self.di_hf[1].process(dr);
            }
            dl = self.di_lp[0].process(dl);
            dr = self.di_lp[1].process(dr);
            dl = self.di_tone[0].process(dl);
            dr = self.di_tone[1].process(dr);
            let yl = (al * amp_gain + dl * di_gain) * out;
            let yr = (ar * amp_gain + dr * di_gain) * out;
            l[i] = yl.clamp(-8.0, 8.0);
            r[i] = yr.clamp(-8.0, 8.0);
        }
    }
}
