//! Echo, Sample Delay e Stereo Delay — modelli DSP ispirati agli omonimi effetti di Logic Pro.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, capitolo «Delay effects» (righe 3491–3635 del testo
//! estratto in `tool portable/manuale-effects.txt`).
//!
//! - **Echo**: delay sempre sincronizzato al tempo del progetto, Feedback, Color, Dry/Wet.
//! - **Sample Delay**: ritardo per canale in campioni o millisecondi, con Link L & R.
//! - **Stereo Delay**: due delay indipendenti con filtri, feedback, crossfeed, routing e mix L/R.

use std::f32::consts::PI;

use super::tape::{note_beats, note_label};

/// Filtro passa-basso a un polo.
#[derive(Clone, Copy, Debug)]
struct OnePole {
    y: f32,
    a: f32,
}

impl OnePole {
    fn new(freq: f32, sr: f32) -> Self {
        let mut f = OnePole { y: 0.0, a: 0.0 };
        f.set(freq, sr);
        f
    }

    fn set(&mut self, freq: f32, sr: f32) {
        let fc = freq.clamp(1.0, sr * 0.49);
        self.a = (-2.0 * PI * fc / sr.max(1.0)).exp().clamp(0.0, 0.9999);
    }

    fn reset(&mut self) {
        self.y = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        self.y = (1.0 - self.a) * x + self.a * self.y;
        self.y
    }
}

/// Passa-alto a un polo: x meno la parte passa-basso.
#[derive(Clone, Copy, Debug)]
struct HighPass {
    lp: OnePole,
}

impl HighPass {
    fn new(freq: f32, sr: f32) -> Self {
        HighPass { lp: OnePole::new(freq, sr) }
    }

    fn set(&mut self, freq: f32, sr: f32) {
        self.lp.set(freq, sr);
    }

    fn reset(&mut self) {
        self.lp.reset();
    }

    fn process(&mut self, x: f32) -> f32 {
        x - self.lp.process(x)
    }
}

/// Legge la linea ad anello con interpolazione lineare a `d` campioni dal punto di scrittura.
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

/// Saturazione morbida: identità fino a ±1, poi compressione graduale.
fn soft_limit(x: f32) -> f32 {
    const T: f32 = 1.0;
    if x.abs() <= T {
        x
    } else {
        x.signum() * (T + (x.abs() - T).tanh() * 0.6)
    }
}

/// Etichetta del menu Note (riesportata per comodità della UI).
pub fn echo_note_label(idx: u8) -> &'static str {
    note_label(idx)
}

// ── Echo ────────────────────────────────────────────────────────────────────

/// Parametri di Echo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EchoParams {
    /// Risoluzione della griglia (0…20, base × {diritta, puntata, terzina}).
    pub note: u8,
    /// Quantità di segnale reimmesso (0–100).
    pub feedback: f32,
    /// Contenuto armonico (0 = scuro, 100 = brillante).
    pub color: f32,
    /// Livello del segnale originale (0–100).
    pub dry: f32,
    /// Livello del segnale ritardato (0–100).
    pub wet: f32,
}

impl Default for EchoParams {
    fn default() -> Self {
        EchoParams { note: 12, feedback: 50.0, color: 50.0, dry: 100.0, wet: 50.0 }
    }
}

/// Echo sincronizzato al tempo del progetto.
#[derive(Clone)]
pub struct Echo {
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    pos: usize,
    sr: f32,
    lp: [OnePole; 2],
    pub params: EchoParams,
}

impl Echo {
    /// Lunghezza massima della linea (un 1/1 a tempi molto lenti).
    const MAX_SECONDS: f32 = 8.05;

    /// Crea il processore al sample rate indicato.
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let n = (sr * Self::MAX_SECONDS) as usize + 4;
        let p = EchoParams::default();
        let mut e = Echo {
            buf_l: vec![0.0; n],
            buf_r: vec![0.0; n],
            pos: 0,
            sr,
            lp: [OnePole::new(10000.0, sr), OnePole::new(10000.0, sr)],
            params: p,
        };
        e.set_params(p);
        e
    }

    /// Aggiorna i parametri (il filtro Color è ricalcolato subito).
    pub fn set_params(&mut self, p: EchoParams) {
        self.params = p;
        let cutoff = color_hz(p.color);
        for c in 0..2 {
            self.lp[c].set(cutoff, self.sr);
        }
    }

    /// Cambia sample rate (rialloca le linee di ritardo).
    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(1.0);
        if (sr - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr;
        let n = (sr * Self::MAX_SECONDS) as usize + 4;
        self.buf_l = vec![0.0; n];
        self.buf_r = vec![0.0; n];
        let p = self.params;
        self.set_params(p);
        self.reset();
    }

    /// Azzera linee e filtri.
    pub fn reset(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.pos = 0;
        self.lp[0].reset();
        self.lp[1].reset();
    }

    /// Ritardo corrente in millisecondi per il tempo indicato.
    pub fn delay_ms(&self, bpm: f32) -> f32 {
        note_beats(self.params.note) * 60_000.0 / bpm.max(1.0)
    }

    /// Elabora un blocco stereo in place.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let fb = (p.feedback.clamp(0.0, 100.0) * 0.01).min(1.0);
        let dry = p.dry.clamp(0.0, 100.0) * 0.01;
        let wet = p.wet.clamp(0.0, 100.0) * 0.01;
        let len = self.buf_l.len();
        let d = (self.delay_ms(bpm) * 0.001 * self.sr).clamp(1.0, (len - 2) as f32);
        for i in 0..n {
            let in_l = l[i];
            let in_r = r[i];
            let dl = read_frac(&self.buf_l, self.pos, d);
            let dr = read_frac(&self.buf_r, self.pos, d);
            let fl = self.lp[0].process(dl);
            let fr = self.lp[1].process(dr);
            self.buf_l[self.pos] = soft_limit(in_l + fl * fb);
            self.buf_r[self.pos] = soft_limit(in_r + fr * fb);
            self.pos += 1;
            if self.pos >= len {
                self.pos = 0;
            }
            l[i] = in_l * dry + fl * wet;
            r[i] = in_r * dry + fr * wet;
        }
    }
}

/// Frequenza di taglio del filtro Color (0 → 300 Hz, 50 → ~2,4 kHz, 100 → 20 kHz).
fn color_hz(color: f32) -> f32 {
    300.0 * (20000.0f32 / 300.0).powf(color.clamp(0.0, 100.0) / 100.0)
}

// ── Sample Delay ────────────────────────────────────────────────────────────

/// Parametri di Sample Delay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleDelayParams {
    /// Unità: 0 campioni, 1 millisecondi.
    pub unit: u8,
    /// Link L & R: valori identici sui due canali.
    pub link: bool,
    /// Ritardo del canale sinistro (campioni o ms secondo `unit`).
    pub delay_l: f32,
    /// Ritardo del canale destro (campioni o ms secondo `unit`).
    pub delay_r: f32,
}

impl Default for SampleDelayParams {
    fn default() -> Self {
        SampleDelayParams { unit: 0, link: true, delay_l: 0.0, delay_r: 0.0 }
    }
}

/// Ritardo per canale in campioni interi.
#[derive(Clone)]
pub struct SampleDelay {
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    pos: usize,
    sr: f32,
    pub params: SampleDelayParams,
}

impl SampleDelay {
    /// Crea il processore al sample rate indicato (copre 1000 ms).
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let n = (sr * 1.05) as usize + 4;
        SampleDelay { buf_l: vec![0.0; n], buf_r: vec![0.0; n], pos: 0, sr, params: SampleDelayParams::default() }
    }

    /// Aggiorna i parametri.
    pub fn set_params(&mut self, p: SampleDelayParams) {
        self.params = p;
    }

    /// Cambia sample rate (rialloca le linee).
    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(1.0);
        if (sr - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr;
        let n = (sr * 1.05) as usize + 4;
        self.buf_l = vec![0.0; n];
        self.buf_r = vec![0.0; n];
        self.reset();
    }

    /// Azzera le linee.
    pub fn reset(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.pos = 0;
    }

    /// Ritardi in campioni interi per i due canali.
    pub fn frames(&self) -> (usize, usize) {
        let p = self.params;
        let conv = |v: f32| -> usize {
            if p.unit == 0 {
                v.max(0.0).min(10000.0).round() as usize
            } else {
                (v.max(0.0).min(1000.0) * 0.001 * self.sr).round() as usize
            }
        };
        let dl = conv(p.delay_l);
        let dr = if p.link { dl } else { conv(p.delay_r) };
        let max = self.buf_l.len().saturating_sub(1);
        (dl.min(max), dr.min(max))
    }

    /// Elabora un blocco stereo in place (solo segnale ritardato, nessun dry/wet).
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let (dl, dr) = self.frames();
        let len = self.buf_l.len();
        for i in 0..n {
            let in_l = l[i];
            let in_r = r[i];
            let out_l = if dl == 0 { in_l } else { self.buf_l[(self.pos + len - dl) % len] };
            let out_r = if dr == 0 { in_r } else { self.buf_r[(self.pos + len - dr) % len] };
            self.buf_l[self.pos] = in_l;
            self.buf_r[self.pos] = in_r;
            self.pos += 1;
            if self.pos >= len {
                self.pos = 0;
            }
            l[i] = out_l;
            r[i] = out_r;
        }
    }
}

// ── Stereo Delay ────────────────────────────────────────────────────────────

/// Parametri di Stereo Delay (i campi `_l`/`_r` sono per i due lati stereo).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoDelayParams {
    /// Ingresso: 0 Off, 1 Left, 2 Right, 3 L + R, 4 L − R.
    pub input: u8,
    /// Tempo Sync.
    pub tempo_sync: bool,
    /// Routing: 0 Customized, 1 Straight, 2 Crossfeed, 3 90/10, 4 10/90,
    /// 5 Ping Pong L/R, 6 Pan L/R, 7 Rotate L/R.
    pub routing: u8,
    /// Stereo Link.
    pub stereo_link: bool,
    pub note_l: u8,
    pub note_r: u8,
    /// Tempo in ms (senza Tempo Sync).
    pub delay_l_ms: f32,
    pub delay_r_ms: f32,
    /// Deviazione dalla griglia in % (con Tempo Sync).
    pub deviation_l: f32,
    pub deviation_r: f32,
    pub low_cut_l: f32,
    pub low_cut_r: f32,
    pub high_cut_l: f32,
    pub high_cut_r: f32,
    pub feedback_l: f32,
    pub feedback_r: f32,
    pub feedback_phase_l: bool,
    pub feedback_phase_r: bool,
    /// Crossfeed Left → Right e Right → Left (0–100 %).
    pub crossfeed_lr: f32,
    pub crossfeed_rl: f32,
    pub crossfeed_phase: bool,
    /// Livello del segnale effetto per lato (0–100).
    pub out_l: f32,
    pub out_r: f32,
}

impl Default for StereoDelayParams {
    fn default() -> Self {
        StereoDelayParams {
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
        }
    }
}

/// Stereo Delay: due linee indipendenti con feedback incrociato e routing.
#[derive(Clone)]
pub struct StereoDelay {
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    pos: usize,
    sr: f32,
    delay_l: f32,
    delay_r: f32,
    primed: bool,
    lp: [OnePole; 2],
    hp: [HighPass; 2],
    pub params: StereoDelayParams,
}

impl StereoDelay {
    /// Lunghezza massima della linea (un 1/1 a tempi molto lenti).
    const MAX_SECONDS: f32 = 8.05;
    /// Coefficiente di smussamento del tempo (circa 10 ms a 48 kHz).
    const SMOOTH: f32 = 0.002;

    /// Crea il processore al sample rate indicato.
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let n = (sr * Self::MAX_SECONDS) as usize + 4;
        let p = StereoDelayParams::default();
        let mut d = StereoDelay {
            buf_l: vec![0.0; n],
            buf_r: vec![0.0; n],
            pos: 0,
            sr,
            delay_l: 0.0,
            delay_r: 0.0,
            primed: false,
            lp: [OnePole::new(p.high_cut_l, sr), OnePole::new(p.high_cut_r, sr)],
            hp: [HighPass::new(p.low_cut_l, sr), HighPass::new(p.low_cut_r, sr)],
            params: p,
        };
        d.set_params(p);
        d
    }

    /// Aggiorna i parametri (filtri ricalcolati subito).
    pub fn set_params(&mut self, p: StereoDelayParams) {
        self.params = p;
        self.lp[0].set(p.high_cut_l, self.sr);
        self.lp[1].set(p.high_cut_r, self.sr);
        self.hp[0].set(p.low_cut_l, self.sr);
        self.hp[1].set(p.low_cut_r, self.sr);
    }

    /// Cambia sample rate (rialloca le linee).
    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(1.0);
        if (sr - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = sr;
        let n = (sr * Self::MAX_SECONDS) as usize + 4;
        self.buf_l = vec![0.0; n];
        self.buf_r = vec![0.0; n];
        let p = self.params;
        self.set_params(p);
        self.reset();
    }

    /// Azzera linee, filtri e smussamento.
    pub fn reset(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.pos = 0;
        self.delay_l = 0.0;
        self.delay_r = 0.0;
        self.primed = false;
        self.lp[0].reset();
        self.lp[1].reset();
        self.hp[0].reset();
        self.hp[1].reset();
    }

    /// Ritardo del canale in millisecondi (free o sincronizzato).
    fn channel_ms(sync: bool, note: u8, ms: f32, dev: f32, bpm: f32) -> f32 {
        if sync {
            let beats = note_beats(note);
            let k = 1.0 + dev.clamp(-50.0, 50.0) * 0.01;
            beats * 60_000.0 / bpm.max(1.0) * k
        } else {
            ms.clamp(1.0, 2000.0)
        }
    }

    /// Elabora un blocco stereo in place.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        let len = self.buf_l.len();
        let ms_l = Self::channel_ms(p.tempo_sync, p.note_l, p.delay_l_ms, p.deviation_l, bpm);
        let ms_r = Self::channel_ms(p.tempo_sync, p.note_r, p.delay_r_ms, p.deviation_r, bpm);
        let tgt_l = (ms_l * 0.001 * self.sr).clamp(1.0, (len - 2) as f32);
        let tgt_r = (ms_r * 0.001 * self.sr).clamp(1.0, (len - 2) as f32);
        if !self.primed {
            self.delay_l = tgt_l;
            self.delay_r = tgt_r;
            self.primed = true;
        }
        let fb_l = p.feedback_l.clamp(0.0, 100.0) * 0.01;
        let fb_r = p.feedback_r.clamp(0.0, 100.0) * 0.01;
        let out_l = p.out_l.clamp(0.0, 100.0) * 0.01;
        let out_r = p.out_r.clamp(0.0, 100.0) * 0.01;
        let (cross_lr, cross_rl, swap) = match p.routing {
            1 => (0.0, 0.0, false),   // Straight
            2 => (1.0, 1.0, false),   // Crossfeed
            3 => (0.1, 0.1, false),   // 90/10
            4 => (0.9, 0.9, false),   // 10/90
            5 => (1.0, 1.0, false),   // Ping Pong L/R
            6 => (0.0, 0.0, true),    // Pan L/R
            7 => (1.0, 1.0, true),    // Rotate L/R
            _ => (p.crossfeed_lr.clamp(0.0, 100.0) * 0.01, p.crossfeed_rl.clamp(0.0, 100.0) * 0.01, false),
        };
        let smooth = (1.0 - (-1.0 / (0.010 * self.sr)).exp()).max(Self::SMOOTH);
        for i in 0..n {
            self.delay_l += (tgt_l - self.delay_l) * smooth;
            self.delay_r += (tgt_r - self.delay_r) * smooth;
            let dl = read_frac(&self.buf_l, self.pos, self.delay_l.clamp(1.0, (len - 2) as f32));
            let dr = read_frac(&self.buf_r, self.pos, self.delay_r.clamp(1.0, (len - 2) as f32));
            let fl = self.hp[0].process(self.lp[0].process(dl));
            let fr = self.hp[1].process(self.lp[1].process(dr));
            let dry_l = l[i];
            let dry_r = r[i];
            // Ingresso selezionato per i due lati stereo.
            let (sel_l, sel_r) = match p.input {
                0 => (0.0, 0.0),
                1 => (dry_l, dry_l),
                2 => (dry_r, dry_r),
                3 => (dry_l, dry_r),
                _ => {
                    let d = dry_l - dry_r;
                    (d, d)
                }
            };
            // Ping Pong e Rotate partono da una sola linea: i repeat si alternano.
            let (in_l, in_r) = if p.routing == 5 || p.routing == 7 {
                ((sel_l + sel_r) * 0.5, 0.0)
            } else {
                (sel_l, sel_r)
            };
            let sl = if p.feedback_phase_l { -fl } else { fl };
            let sr_ = if p.feedback_phase_r { -fr } else { fr };
            // Feedback proprio più la quota incrociata proveniente dall'altro lato.
            let fbl = sl * fb_l * (1.0 - cross_rl)
                + (if p.crossfeed_phase { -sr_ } else { sr_ }) * fb_r * cross_rl;
            let fbr = sr_ * fb_r * (1.0 - cross_lr)
                + (if p.crossfeed_phase { -sl } else { sl }) * fb_l * cross_lr;
            self.buf_l[self.pos] = in_l + soft_limit(fbl);
            self.buf_r[self.pos] = in_r + soft_limit(fbr);
            self.pos += 1;
            if self.pos >= len {
                self.pos = 0;
            }
            let (wl, wr) = if swap { (dr, dl) } else { (dl, dr) };
            l[i] = dry_l + wl * out_l;
            r[i] = dry_r + wr * out_r;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48000.0;
    const BPM: f32 = 120.0;

    // ── Echo ──

    fn echo_base() -> EchoParams {
        EchoParams { note: 12, feedback: 0.0, color: 100.0, dry: 0.0, wet: 100.0 }
    }

    #[test]
    fn echo_sincronizzato_al_tempo() {
        let mut e = Echo::new(SR);
        e.set_params(echo_base());
        let n = (0.6 * SR) as usize;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        e.process(&mut l, &mut r, BPM);
        let at = (0.5 * SR) as usize; // 1/4 a 120 BPM
        assert!(l[at].abs() > 0.5, "echo assente al campione {}: {}", at, l[at]);
        assert!(r[at].abs() > 0.5, "echo assente a destra");
    }

    #[test]
    fn echo_feedback_ripete() {
        let mut e = Echo::new(SR);
        e.set_params(EchoParams { feedback: 50.0, ..echo_base() });
        let n = (1.6 * SR) as usize;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        e.process(&mut l, &mut r, BPM);
        let d = (0.5 * SR) as usize;
        let e1 = l[d].abs();
        let e2 = l[2 * d].abs();
        assert!(e1 > 0.5, "primo echo debole: {}", e1);
        assert!(e2 > 0.1 && e2 < e1, "secondo echo inatteso: {}", e2);
    }

    #[test]
    fn echo_dry_wet_zero_e_silenzio() {
        let mut e = Echo::new(SR);
        e.set_params(EchoParams { dry: 0.0, wet: 0.0, ..echo_base() });
        let mut l = vec![0.5f32; 512];
        let mut r = vec![-0.25f32; 512];
        e.process(&mut l, &mut r, BPM);
        assert!(l.iter().chain(r.iter()).all(|v| v.abs() < 1e-6));
    }

    #[test]
    fn echo_color_scuro_attenua_gli_acuti() {
        let src = {
            let mut l = vec![0.0f32; (1.0 * SR) as usize];
            for (i, v) in l.iter_mut().enumerate().take(2400) {
                *v = if (i / 12) % 2 == 0 { 1.0 } else { -1.0 };
            }
            l
        };
        let mut dark = Echo::new(SR);
        dark.set_params(EchoParams { color: 0.0, ..echo_base() });
        let mut bright = Echo::new(SR);
        bright.set_params(EchoParams { color: 100.0, ..echo_base() });
        let (mut dl, mut dr) = (src.clone(), src.clone());
        let (mut bl, mut br) = (src.clone(), src.clone());
        dark.process(&mut dl, &mut dr, BPM);
        bright.process(&mut bl, &mut br, BPM);
        let tail = |v: &[f32]| -> f32 { v[(0.5 * SR) as usize..].iter().map(|x| x.abs()).sum() };
        let (td, tb) = (tail(&dl), tail(&bl));
        assert!(td < tb * 0.5, "Color a 0 non attenua gli acuti: scuro {} vs brillante {}", td, tb);
    }

    // ── Sample Delay ──

    #[test]
    fn sample_delay_ritarda_di_campioni() {
        let mut d = SampleDelay::new(SR);
        d.set_params(SampleDelayParams { unit: 0, link: true, delay_l: 13.0, delay_r: 13.0 });
        let n = 100;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        d.process(&mut l, &mut r);
        assert!((l[13] - 1.0).abs() < 1e-6, "ritardo di 13 campioni errato: {}", l[13]);
        assert!(l[12].abs() < 1e-6);
        assert!((r[13] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn sample_delay_zero_passa_il_segnale() {
        let mut d = SampleDelay::new(SR);
        d.set_params(SampleDelayParams::default());
        let mut l = vec![0.3f32; 64];
        let mut r = vec![-0.7f32; 64];
        d.process(&mut l, &mut r);
        assert!(l.iter().all(|v| (*v - 0.3).abs() < 1e-6));
        assert!(r.iter().all(|v| (*v + 0.7).abs() < 1e-6));
    }

    #[test]
    fn sample_delay_unita_millisecondi() {
        let mut d = SampleDelay::new(SR);
        d.set_params(SampleDelayParams { unit: 1, link: true, delay_l: 10.0, delay_r: 10.0 });
        let n = 2000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        d.process(&mut l, &mut r);
        let at = (0.010 * SR) as usize;
        assert!((l[at] - 1.0).abs() < 1e-6, "10 ms non rispettati: {}", l[at]);
    }

    #[test]
    fn sample_delay_link_eguaglia_i_canali() {
        let mut d = SampleDelay::new(SR);
        d.set_params(SampleDelayParams { unit: 0, link: true, delay_l: 7.0, delay_r: 99.0 });
        assert_eq!(d.frames(), (7, 7));
        d.set_params(SampleDelayParams { unit: 0, link: false, delay_l: 7.0, delay_r: 99.0 });
        assert_eq!(d.frames(), (7, 99));
    }

    // ── Stereo Delay ──

    fn stereo_base() -> StereoDelayParams {
        StereoDelayParams {
            input: 3,
            routing: 1, // Straight
            feedback_l: 0.0,
            feedback_r: 0.0,
            out_l: 100.0,
            out_r: 100.0,
            ..Default::default()
        }
    }

    #[test]
    fn stereo_delay_tempi_indipendenti() {
        let mut d = StereoDelay::new(SR);
        d.set_params(StereoDelayParams { delay_l_ms: 10.0, delay_r_ms: 30.0, ..stereo_base() });
        let n = 3000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        d.process(&mut l, &mut r, BPM);
        assert!(l[480].abs() > 0.9, "ritardo sinistro errato: {}", l[480]);
        assert!(r[1440].abs() > 0.9, "ritardo destro errato: {}", r[1440]);
        assert!(l[1440].abs() < 0.1, "il sinistro non deve avere il tempo del destro");
    }

    #[test]
    fn stereo_delay_crossfeed_trasferisce_il_feedback() {
        let mut d = StereoDelay::new(SR);
        d.set_params(StereoDelayParams {
            delay_l_ms: 10.0,
            delay_r_ms: 10.0,
            feedback_l: 100.0,
            feedback_r: 0.0,
            routing: 0,
            crossfeed_lr: 100.0,
            ..stereo_base()
        });
        let n = 3000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        d.process(&mut l, &mut r, BPM);
        // Il primo eco è a sinistra; il feedback incrociato deve alimentare il destro.
        let d1 = 480;
        assert!(r[2 * d1].abs() > 0.3, "il crossfeed non alimenta il canale destro: {}", r[2 * d1]);
    }

    #[test]
    fn stereo_delay_input_left_alimenta_entrambi() {
        let mut d = StereoDelay::new(SR);
        d.set_params(StereoDelayParams { input: 1, delay_l_ms: 10.0, delay_r_ms: 20.0, ..stereo_base() });
        let n = 2000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        d.process(&mut l, &mut r, BPM);
        assert!(l[480].abs() > 0.9, "ingresso Left assente a sinistra");
        assert!(r[960].abs() > 0.9, "ingresso Left assente a destra");
    }

    #[test]
    fn stereo_delay_off_esclude_l_ingresso() {
        let mut d = StereoDelay::new(SR);
        d.set_params(StereoDelayParams { input: 0, ..stereo_base() });
        let mut l = vec![0.5f32; 512];
        let mut r = vec![0.5f32; 512];
        d.process(&mut l, &mut r, BPM);
        // Con input Off il secco passa ma non viene ritardato: nessun eco.
        assert!(l.iter().chain(r.iter()).all(|v| (*v - 0.5).abs() < 1e-6));
    }

    #[test]
    fn stereo_delay_ping_pong_alterna_i_canali() {
        let mut d = StereoDelay::new(SR);
        d.set_params(StereoDelayParams {
            delay_l_ms: 10.0,
            delay_r_ms: 10.0,
            feedback_l: 80.0,
            feedback_r: 80.0,
            routing: 5,
            ..stereo_base()
        });
        let n = 3000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        d.process(&mut l, &mut r, BPM);
        let d1 = 480;
        assert!(l[d1].abs() > 0.5, "primo repeat non a sinistra: {}", l[d1]);
        assert!(r[d1].abs() < 0.1, "il primo repeat non deve stare a destra: {}", r[d1]);
        assert!(r[2 * d1].abs() > 0.1, "ping pong non alterna: {}", r[2 * d1]);
        assert!(l[2 * d1].abs() < 0.1, "il secondo repeat resta a sinistra: {}", l[2 * d1]);
    }

    #[test]
    fn stereo_delay_sync_usa_il_bpm() {
        let mut d = StereoDelay::new(SR);
        d.set_params(StereoDelayParams {
            tempo_sync: true,
            note_l: 12,
            note_r: 12,
            ..stereo_base()
        });
        let n = (0.6 * SR) as usize;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        d.process(&mut l, &mut r, BPM);
        let at = (0.5 * SR) as usize;
        assert!(l[at].abs() > 0.9, "sync 1/4 errato: {}", l[at]);
    }

    #[test]
    fn stereo_delay_phase_inverte_il_feedback() {
        let mut d = StereoDelay::new(SR);
        d.set_params(StereoDelayParams {
            delay_l_ms: 10.0,
            delay_r_ms: 10.0,
            feedback_l: 50.0,
            feedback_phase_l: true,
            ..stereo_base()
        });
        let n = 2000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        d.process(&mut l, &mut r, BPM);
        let d1 = 480;
        assert!(l[d1] > 0.9, "primo eco errato");
        assert!(l[2 * d1] < -0.1, "la fase del feedback non è invertita: {}", l[2 * d1]);
    }
}
