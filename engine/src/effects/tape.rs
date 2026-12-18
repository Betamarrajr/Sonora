//! Tape Delay — modello DSP ispirato a Tape Delay di Logic Pro (Effects 76–77).
//!
//! Riproduce un eco a nastro vintage: Delay Time libero o sincronizzato al tempo del progetto
//! (con Note, Deviation e ÷2/×2), feedback filtrato (Low Cut/High Cut), saturazione del nastro
//! (Clip Threshold), LFO e Flutter, Spread stereo, Tape Head Clean/Diffuse, Freeze e livelli
//! Dry/Wet indipendenti.
//!
//! Riferimenti: *Logic Pro Effects* 12.3, «Tape Delay in Logic Pro for Mac» (righe 3638–3718
//! del testo estratto in `tool portable/manuale-effects.txt`).

use std::f32::consts::PI;

use crate::effects::pedals::Os2;

/// Valori di nota del menu Note (base, senza punto o terzina).
pub const NOTE_BASE: [f32; 7] = [0.0625, 0.125, 0.25, 0.5, 1.0, 2.0, 4.0];
/// Etichette delle note di base (1/64 … 1/1).
pub const NOTE_NAMES: [&str; 7] = ["1/64", "1/32", "1/16", "1/8", "1/4", "1/2", "1/1"];

/// Durata in beat di un valore del menu Note (0…20: base × {diritta, puntata, terzina}).
pub fn note_beats(idx: u8) -> f32 {
    let i = (idx as usize).min(20);
    let base = NOTE_BASE[i / 3];
    match i % 3 {
        1 => base * 1.5,       // puntata
        2 => base * (2.0 / 3.0), // terzina
        _ => base,
    }
}

/// Etichette del menu Note: base × {diritta, puntata, terzina}.
pub const NOTE_LABELS: [&str; 21] = [
    "1/64", "1/64.", "1/64T", "1/32", "1/32.", "1/32T", "1/16", "1/16.", "1/16T", "1/8", "1/8.",
    "1/8T", "1/4", "1/4.", "1/4T", "1/2", "1/2.", "1/2T", "1/1", "1/1.", "1/1T",
];

/// Etichetta di un valore del menu Note («1/4», «1/4.», «1/4T»).
pub fn note_label(idx: u8) -> &'static str {
    NOTE_LABELS[(idx as usize).min(20)]
}

/// Durate del menu Note di Logic in frazioni di intero (1/16 terzina … 1/1 puntata).
pub const NOTE_FRACS: [f32; 17] = [
    1.0 / 24.0, 3.0 / 64.0, 1.0 / 16.0, 1.0 / 12.0, 3.0 / 32.0, 1.0 / 8.0, 1.0 / 6.0, 3.0 / 16.0, 0.25,
    1.0 / 3.0, 3.0 / 8.0, 0.5, 2.0 / 3.0, 0.75, 1.0, 4.0 / 3.0, 1.5,
];

/// Parametri di Tape Delay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapeDelayParams {
    /// Sync Time di Logic: durata del repeat in frazioni di intero (con Tempo Sync).
    pub sync_time: f32,
    /// Menu Note di Logic (indice in `NOTE_FRACS`).
    pub note_l: u8,
    /// Tempo Sync: sincronizza i repeat al tempo del progetto.
    pub sync: bool,
    /// Valore del menu Note (0…20), usato con Tempo Sync.
    pub note: u8,
    /// Tempo di delay in millisecondi (1–2000), usato senza Tempo Sync.
    pub delay_ms: f32,
    /// Deviazione dalla griglia in % (−50…50), usata con Tempo Sync.
    pub deviation: f32,
    /// Smussamento di LFO e flutter (0–100 %).
    pub smoothing: f32,
    /// Clip Threshold in dB (−24…0): più basso = saturazione più aggressiva.
    pub clip_db: f32,
    /// Ampiezza del segnale effetto in stereo (0–100 %).
    pub spread: f32,
    /// Testina: 0 Clean, 1 Diffuse.
    pub tape_head: u8,
    /// Low Cut: passa-alto nel loop di feedback (Hz, 20–20000).
    pub low_cut: f32,
    /// High Cut: passa-basso nel loop di feedback (Hz, 20–20000).
    pub high_cut: f32,
    /// Velocità dell'LFO (Hz, 0.05–10).
    pub lfo_rate: f32,
    /// Intensità dell'LFO (0–100 %).
    pub lfo_intensity: f32,
    /// Velocità del flutter (Hz, 0.1–20).
    pub flutter_rate: f32,
    /// Intensità del flutter (0–100 %).
    pub flutter_intensity: f32,
    /// Quantità di segnale reimmesso nel loop (0–100).
    pub feedback: f32,
    /// Freeze: cattura i repeat e li sostiene finché è attivo.
    pub freeze: bool,
    /// Livello del segnale originale (0–100).
    pub dry: f32,
    /// Livello del segnale ritardato (0–100).
    pub wet: f32,
}

impl Default for TapeDelayParams {
    fn default() -> Self {
        // Preset di default di Logic (plugin_params/TapeDelay_default.json).
        TapeDelayParams {
            sync_time: 0.25, // passo 900 «0.25»
            note_l: 8,              // 1/4
            sync: true,
            note: 12, // 1/4 (menu di prima)
            delay_ms: 666.6,
            deviation: 0.0,
            smoothing: 40.0,
            clip_db: -5.4,
            spread: 0.0,
            tape_head: 0,
            low_cut: 20.0 * 1000f32.powf(56.0 / 119.0),
            high_cut: 20.0 * 1000f32.powf(74.0 / 119.0),
            lfo_rate: 0.38,
            lfo_intensity: 50.0,
            flutter_rate: 1.6,
            flutter_intensity: 13.0,
            feedback: 61.0,
            freeze: false,
            dry: 90.0,
            wet: 30.0,
        }
    }
}

/// Filtro passa-basso a un polo (usato anche per ricavare il passa-alto).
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

/// Saturazione morbida del nastro a una soglia lineare.
fn soft_clip(x: f32, thr: f32) -> f32 {
    let t = thr.max(1e-4);
    (x / t).tanh() * t
}

/// Tape Delay: due linee di ritardo (L/R) con feedback filtrato e modulazione.
#[derive(Clone)]
pub struct TapeDelay {
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    pos: usize,
    sr: f32,
    /// Ritardi correnti in campioni (smussati verso i target modulati, per canale).
    delay_l: f32,
    delay_r: f32,
    smooth: f32,
    primed: bool,
    lfo_phase: f32,
    flutter_phase: f32,
    lp: [OnePole; 2],
    hp: [HighPass; 2],
    /// Filtro aggiuntivo della testina Diffuse.
    diffuse: [OnePole; 2],
    os: Os2,
    pub params: TapeDelayParams,
}

impl TapeDelay {
    /// Lunghezza massima della linea: 2 s più margine.
    /// Con Tempo Sync il repeat arriva a 1/1 puntata (1,5 battute: 9 s a 40 BPM).
    const MAX_SECONDS: f32 = 9.05;

    /// Crea il processore al sample rate indicato.
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let n = (sr * Self::MAX_SECONDS) as usize + 4;
        let p = TapeDelayParams::default();
        let mut td = TapeDelay {
            buf_l: vec![0.0; n],
            buf_r: vec![0.0; n],
            pos: 0,
            sr,
            delay_l: 0.0,
            delay_r: 0.0,
            smooth: 1.0,
            primed: false,
            lfo_phase: 0.0,
            flutter_phase: 0.0,
            lp: [OnePole::new(p.high_cut, sr), OnePole::new(p.high_cut, sr)],
            hp: [HighPass::new(p.low_cut, sr), HighPass::new(p.low_cut, sr)],
            diffuse: [OnePole::new(5000.0, sr), OnePole::new(5000.0, sr)],
            os: Os2::default(),
            params: p,
        };
        td.set_params(p);
        td.reset();
        td
    }

    /// Aggiorna i parametri (filtri e smussamento sono ricalcolati subito).
    pub fn set_params(&mut self, p: TapeDelayParams) {
        self.params = p;
        for c in 0..2 {
            self.lp[c].set(p.high_cut, self.sr);
            self.hp[c].set(p.low_cut, self.sr);
        }
        // Smoothing (ms, manuale p. 77): costante di tempo che leviga LFO e flutter.
        let tau_ms = p.smoothing.clamp(0.0, 1000.0).max(0.5);
        self.smooth = 1.0 - (-1.0 / (tau_ms * 0.001 * self.sr)).exp();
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

    /// Azzera linee di ritardo, filtri e stato di smussamento.
    pub fn reset(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.pos = 0;
        self.delay_l = 0.0;
        self.delay_r = 0.0;
        self.primed = false;
        self.lfo_phase = 0.0;
        self.flutter_phase = 0.0;
        for c in 0..2 {
            self.lp[c].reset();
            self.hp[c].reset();
            self.diffuse[c].reset();
        }
        self.os.reset();
    }

    /// Ritardo di base in millisecondi (free o sincronizzato al BPM).
    pub fn base_delay_ms(&self, bpm: f32) -> f32 {
        let p = &self.params;
        if p.sync {
            // Sync Time in frazioni di intero (4 beat), spostato da Deviation.
            let beats = p.sync_time.clamp(0.02, 2.25) * 4.0;
            let dev = 1.0 + p.deviation.clamp(-50.0, 50.0) * 0.01;
            (beats * 60_000.0 / bpm.max(1.0)) * dev
        } else {
            p.delay_ms.clamp(0.1, 2000.0)
        }
    }

    /// Elabora un blocco stereo in place. `bpm` è il tempo del progetto (per Tempo Sync).
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bpm: f32) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let p = self.params;
        // Feedback fino al 600 %: oltre il 100 % la saturazione del nastro limita i repeat.
        let fb = p.feedback.clamp(0.0, 600.0) * 0.01;
        let dry = p.dry.clamp(0.0, 100.0) * 0.01;
        let wet = p.wet.clamp(0.0, 100.0) * 0.01;
        let len = self.buf_l.len();
        let base_frames = (self.base_delay_ms(bpm) * 0.001 * self.sr).clamp(1.0, (len - 2) as f32);
        // Profondità di modulazione in campioni.
        let lfo_depth = (p.lfo_intensity.clamp(0.0, 100.0) * 0.01 * 0.010 * self.sr).max(0.0);
        let diffuse = p.tape_head == 1;
        // Testina Diffuse: flutter più marcato (manuale: la posizione della testina cambia Flutter e Feedback).
        let flut_depth = (p.flutter_intensity.clamp(0.0, 100.0) * 0.01 * 0.0015 * self.sr * if diffuse { 1.6 } else { 1.0 }).max(0.0);
        // Spread −100…+100: ampiezza stereo dell'effetto; i valori negativi scambiano i lati.
        let width = p.spread.abs().min(100.0) * 0.01;
        let swap = p.spread < 0.0;
        let spread_phase = width * 0.25;
        // Clip Threshold −20…+20 dB: soglia della saturazione del nastro nel loop.
        let clip_thr = 10f32.powf(p.clip_db.clamp(-20.0, 20.0) / 20.0);
        let lfo_inc = p.lfo_rate.clamp(0.0, 10.0) / self.sr;
        let flut_inc = p.flutter_rate.clamp(0.0, 10.0) / self.sr;
        if !self.primed {
            self.delay_l = base_frames;
            self.delay_r = base_frames;
            self.primed = true;
        }
        for i in 0..n {
            let lfo_l = (self.lfo_phase * 2.0 * PI).sin();
            let lfo_r = ((self.lfo_phase + spread_phase) * 2.0 * PI).sin();
            let flut_l = (self.flutter_phase * 2.0 * PI).sin();
            let flut_r = ((self.flutter_phase + spread_phase * 2.0) * 2.0 * PI).sin();
            let mod_l = lfo_l * lfo_depth + flut_l * flut_depth;
            let mod_r = lfo_r * lfo_depth + flut_r * flut_depth;
            self.lfo_phase += lfo_inc;
            if self.lfo_phase >= 1.0 {
                self.lfo_phase -= 1.0;
            }
            self.flutter_phase += flut_inc;
            if self.flutter_phase >= 1.0 {
                self.flutter_phase -= 1.0;
            }
            let tgt_l = (base_frames + mod_l).clamp(1.0, (len - 2) as f32);
            let tgt_r = (base_frames + mod_r).clamp(1.0, (len - 2) as f32);
            self.delay_l += (tgt_l - self.delay_l) * self.smooth;
            self.delay_r += (tgt_r - self.delay_r) * self.smooth;
            let dl = read_frac(&self.buf_l, self.pos, self.delay_l.clamp(1.0, (len - 2) as f32));
            let dr = read_frac(&self.buf_r, self.pos, self.delay_r.clamp(1.0, (len - 2) as f32));
            let in_l = l[i];
            let in_r = r[i];
            if p.freeze {
                // Loop unitario senza ingressi né filtri: il contenuto resta sospeso.
                self.buf_l[self.pos] = dl;
                self.buf_r[self.pos] = dr;
            } else {
                let mut fl = self.hp[0].process(self.lp[0].process(dl));
                let mut fr = self.hp[1].process(self.lp[1].process(dr));
                if diffuse {
                    fl = self.diffuse[0].process(fl);
                    fr = self.diffuse[1].process(fr);
                }
                let (sl, sr) = self.os.process(fl * fb, fr * fb, 0, &|x, _| soft_clip(x, clip_thr));
                fl = sl;
                fr = sr;
                self.buf_l[self.pos] = in_l + fl;
                self.buf_r[self.pos] = in_r + fr;
            }
            self.pos += 1;
            if self.pos >= len {
                self.pos = 0;
            }
            // Spread: allarga il segnale effetto in mid/side (0 % = invariato).
            let (mut wl, mut wr) = (dl, dr);
            if width > 0.0 {
                let mid = (wl + wr) * 0.5;
                let side = (wl - wr) * 0.5 * (1.0 + width);
                wl = mid + side;
                wr = mid - side;
            }
            if swap {
                std::mem::swap(&mut wl, &mut wr);
            }
            l[i] = in_l * dry + wl * wet;
            r[i] = in_r * dry + wr * wet;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48000.0;
    const BPM: f32 = 120.0;

    fn base() -> TapeDelayParams {
        TapeDelayParams {
            feedback: 0.0,
            high_cut: 20000.0,
            low_cut: 20.0,
            dry: 0.0,
            wet: 100.0,
            spread: 0.0,
            smoothing: 0.0,
            sync: false,
            lfo_intensity: 0.0,
            flutter_intensity: 0.0,
            clip_db: 20.0,
            ..Default::default()
        }
    }

    fn run(pd: &mut TapeDelay, l: &mut [f32], r: &mut [f32]) {
        pd.process(l, r, BPM);
    }

    #[test]
    fn note_menu_valori() {
        assert!((note_beats(12) - 1.0).abs() < 1e-6, "1/4 = 1 beat");
        assert!((note_beats(13) - 1.5).abs() < 1e-6, "1/4 puntata");
        assert!((note_beats(14) - 2.0 / 3.0).abs() < 1e-6, "1/4 terzina");
        assert_eq!(note_label(12), "1/4");
        assert_eq!(note_label(13), "1/4.");
        assert_eq!(note_label(14), "1/4T");
    }

    #[test]
    fn ritardo_al_tempo_impostato() {
        let mut pd = TapeDelay::new(SR);
        pd.set_params(TapeDelayParams { delay_ms: 50.0, ..base() });
        let n = 4000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        run(&mut pd, &mut l, &mut r);
        let at = (0.050 * SR) as usize;
        assert!(l[at].abs() > 0.9, "echo assente al campione {}: {}", at, l[at]);
        assert!(l[at - 10].abs() < 1e-4, "echo in anticipo: {}", l[at - 10]);
        assert!(r[at].abs() > 0.9, "echo assente a destra");
    }

    #[test]
    fn tempo_sync_usa_il_bpm() {
        let mut pd = TapeDelay::new(SR);
        pd.set_params(TapeDelayParams { sync: true, sync_time: 0.25, ..base() }); // 1/4 a 120 BPM = 0.5 s
        let n = (0.6 * SR) as usize;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        run(&mut pd, &mut l, &mut r);
        let at = (0.5 * SR) as usize;
        assert!(l[at].abs() > 0.9, "sync 1/4 a 120 BPM errato: {}", l[at]);
    }

    #[test]
    fn tempo_sync_deviation_sposta_la_griglia() {
        let mut pd = TapeDelay::new(SR);
        pd.set_params(TapeDelayParams { sync: true, sync_time: 0.25, deviation: 50.0, ..base() });
        let n = (0.8 * SR) as usize;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        run(&mut pd, &mut l, &mut r);
        let at = (0.75 * SR) as usize; // 0.5 s + 50 %
        assert!(l[at].abs() > 0.9, "deviation non applicata: {}", l[at]);
    }

    #[test]
    fn dry_zero_wet_zero_e_silenzio() {
        let mut pd = TapeDelay::new(SR);
        pd.set_params(TapeDelayParams { dry: 0.0, wet: 0.0, ..base() });
        let mut l = vec![0.5f32; 512];
        let mut r = vec![-0.25f32; 512];
        run(&mut pd, &mut l, &mut r);
        assert!(l.iter().chain(r.iter()).all(|v| v.abs() < 1e-6), "dry/wet 0 deve essere silenzio");
    }

    #[test]
    fn feedback_produce_ripetizioni_decrescenti() {
        let mut pd = TapeDelay::new(SR);
        pd.set_params(TapeDelayParams { delay_ms: 10.0, feedback: 50.0, ..base() });
        let n = 4000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        run(&mut pd, &mut l, &mut r);
        let d = (0.010 * SR) as usize;
        // Il sovracampionamento del clip introduce alcuni campioni di latenza
        // nel loop: si misura il picco locale attorno al ritardo nominale.
        let win = |v: &[f32], c: usize| {
            v[c.saturating_sub(16)..(c + 16).min(v.len())]
                .iter()
                .fold(0.0f32, |m, x| m.max(x.abs()))
        };
        let e1 = win(&l, d);
        let e2 = win(&l, 2 * d);
        let e3 = win(&l, 3 * d);
        assert!(e1 > 0.9, "primo echo troppo basso: {}", e1);
        assert!(e2 > 0.3 && e2 < 0.7, "secondo echo inatteso: {}", e2);
        assert!(e3 < e2, "i repeat non decrescono: {} / {}", e3, e2);
    }

    #[test]
    fn low_cut_elimina_la_continua_nel_loop() {
        let mut pd = TapeDelay::new(SR);
        pd.set_params(TapeDelayParams { delay_ms: 10.0, feedback: 100.0, low_cut: 500.0, ..base() });
        let n = 9600;
        let mut l = vec![1.0f32; n];
        let mut r = vec![1.0f32; n];
        for i in 2400..n {
            l[i] = 0.0;
            r[i] = 0.0;
        }
        run(&mut pd, &mut l, &mut r);
        let tail = l[n - 100..].iter().map(|v| v.abs()).fold(0.0, f32::max);
        assert!(tail < 0.01, "la continua non si esaurisce nel loop: {}", tail);
    }

    #[test]
    fn canali_indipendenti() {
        let mut pd = TapeDelay::new(SR);
        pd.set_params(TapeDelayParams { delay_ms: 20.0, ..base() });
        let n = 2000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        run(&mut pd, &mut l, &mut r);
        let d = (0.020 * SR) as usize;
        assert!(l[d].abs() > 0.9, "echo assente a sinistra");
        assert!(r[d].abs() < 1e-6, "il canale destro non deve ricevere l'eco sinistro");
    }

    #[test]
    fn silenzio_resta_silenzio() {
        let mut pd = TapeDelay::new(44100.0);
        let mut l = vec![0.0f32; 4096];
        let mut r = vec![0.0f32; 4096];
        pd.process(&mut l, &mut r, BPM);
        assert!(l.iter().chain(r.iter()).all(|v| v.abs() < 1e-9));
    }

    #[test]
    fn ritardo_lungo_2000ms_entra_nel_buffer() {
        let mut pd = TapeDelay::new(SR);
        pd.set_params(TapeDelayParams { delay_ms: 2000.0, ..base() });
        let n = (2.05 * SR) as usize;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        run(&mut pd, &mut l, &mut r);
        let at = (2.0 * SR) as usize;
        assert!(l[at].abs() > 0.9, "ritardo da 2 s perso: {}", l[at]);
    }

    #[test]
    fn cambio_sample_rate_rialloca() {
        let mut pd = TapeDelay::new(44100.0);
        pd.set_params(TapeDelayParams { delay_ms: 100.0, ..base() });
        pd.set_sample_rate(96000.0);
        let mut l = vec![0.0f32; 20000];
        let mut r = vec![0.0f32; 20000];
        l[0] = 1.0;
        r[0] = 1.0;
        pd.process(&mut l, &mut r, BPM);
        let at = (0.100 * 96000.0) as usize;
        assert!(l[at].abs() > 0.9, "ritardo errato dopo il cambio di sample rate: {}", l[at]);
    }

    #[test]
    fn freeze_sostiene_i_repeat() {
        let mut pd = TapeDelay::new(SR);
        pd.set_params(TapeDelayParams { delay_ms: 10.0, feedback: 50.0, ..base() });
        let n = 2000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        run(&mut pd, &mut l, &mut r);
        // Attiva Freeze e manda solo silenzio: il loop deve continuare.
        pd.set_params(TapeDelayParams { delay_ms: 10.0, feedback: 50.0, freeze: true, ..base() });
        let mut silence_l = vec![0.0f32; 4800];
        let mut silence_r = vec![0.0f32; 4800];
        run(&mut pd, &mut silence_l, &mut silence_r);
        let energy: f32 = silence_l.iter().map(|v| v.abs()).sum();
        assert!(energy > 0.1, "Freeze non sostiene il contenuto: {}", energy);
    }

    #[test]
    fn clip_threshold_limita_il_feedback() {
        let mut pd = TapeDelay::new(SR);
        pd.set_params(TapeDelayParams { delay_ms: 5.0, feedback: 100.0, clip_db: -20.0, ..base() });
        let n = 20000;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        l[0] = 1.0;
        r[0] = 1.0;
        run(&mut pd, &mut l, &mut r);
        let peak = l.iter().map(|v| v.abs()).fold(0.0, f32::max);
        assert!(peak < 1.5, "il clip threshold non limita il feedback: {}", peak);
        assert!(l.iter().all(|v| v.is_finite()), "segnale non finito");
    }

    #[test]
    fn spread_diversifica_i_canali_con_lfo() {
        let mut pd = TapeDelay::new(SR);
        pd.set_params(TapeDelayParams {
            delay_ms: 20.0,
            lfo_rate: 2.0,
            lfo_intensity: 100.0,
            spread: 100.0,
            ..base()
        });
        let mut l = vec![0.5f32; 4800];
        let mut r = vec![0.5f32; 4800];
        run(&mut pd, &mut l, &mut r);
        let diff: f32 = l.iter().zip(r.iter()).map(|(a, b)| (a - b).abs()).sum();
        assert!(diff > 1.0, "Spread non separa i canali: {}", diff);
    }
}
