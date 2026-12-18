//! Stem Splitter (Fase 26): separa una regione audio in voce, batteria, basso, chitarra, piano e
//! altro.
//!
//! Logic Pro usa un modello di apprendimento automatico (solo su Mac con Apple silicon); Sonora
//! usa un algoritmo DSP deterministico e fuori linea, basato su:
//!
//! 1. una **separazione armonica/percussiva** (HPSS) con filtri mediati sul tempo (percussivo) e
//!    sulla frequenza (armonico), come descritto da FitzGerald (2010) e nell'esempio HPSS di
//!    librosa;
//! 2. l'**estrazione del centro** (mid/side) per la voce, che nelle produzioni è di norma al centro
//!    della scena stereo;
//! 3. la **suddivisione in bande** per basso, chitarra e piano.
//!
//! Le maschere per bin sono normalizzate (somma = 1), quindi i sei stem ricostruiscono *esattamente*
//! il segnale originale: il submix si può ottenere per sottrazione. La qualità non è quella di un
//! modello neurale (Demucs, Spleeter, Open-Unmix o UVR/MDX-Net, tutti riusabili via ONNX Runtime);
//! il limite è documentato nella ROADMAP.
//!
//! **Opzione neurale**: se l'utente indica una cartella con i pesi pubblici di Spleeter
//! (`set_neural_model`), voce, batteria, basso (e piano col modello a 5 strumenti) vengono
//! dalla rete (`crate::spleeter`); chitarra, piano (col modello a 4) e altro si ricavano con il
//! metodo DSP dallo stem «other»/«accompaniment». La somma degli stem resta l'originale.

use crate::audiofile::AudioData;
use crate::audiofx::Fft;
use crate::lang::tx;

/// Numero di stem prodotti.
pub const STEM_COUNT: usize = 6;

/// Stem isolabili, nell'ordine del pannello di Logic.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stem {
    Vocals,
    Drums,
    Bass,
    Guitar,
    Piano,
    Other,
}

impl Stem {
    /// Tutti gli stem, nell'ordine del pannello.
    pub const ALL: [Stem; STEM_COUNT] = [Stem::Vocals, Stem::Drums, Stem::Bass, Stem::Guitar, Stem::Piano, Stem::Other];

    pub fn index(self) -> usize {
        match self {
            Stem::Vocals => 0,
            Stem::Drums => 1,
            Stem::Bass => 2,
            Stem::Guitar => 3,
            Stem::Piano => 4,
            Stem::Other => 5,
        }
    }

    /// Nome localizzato dello stem.
    pub fn label(self) -> String {
        match self {
            Stem::Vocals => tx("Voce", "Vocals"),
            Stem::Drums => tx("Batteria", "Drums"),
            Stem::Bass => tx("Basso", "Bass"),
            Stem::Guitar => tx("Chitarra", "Guitar"),
            Stem::Piano => tx("Piano", "Piano"),
            Stem::Other => tx("Altro", "Other"),
        }
        .to_string()
    }
}

/// Preset del pannello: nome e stem estratti individualmente (gli altri formano il submix).
pub struct StemPreset {
    pub it: &'static str,
    pub en: &'static str,
    pub include: [bool; STEM_COUNT],
    /// Submix degli stem non selezionati.
    pub submix: bool,
    /// Stem esclusi dal submix.
    pub skip: [bool; STEM_COUNT],
    /// Interruttore «Pezzi singoli del kit».
    pub kit: bool,
}

/// Preset nella numerazione dei comandi da tastiera di Logic 13 («Separatore stem preset 1…8»,
/// `audit13/ref/key_commands_IT.txt`): stem estratti singolarmente, submix degli altri, stem esclusi
/// dal submix e pezzi della batteria (manuale 13: «Extract stems for individual drum kit pieces»).
/// Nomi descrittivi di Sonora.
pub const STEM_PRESETS: [StemPreset; 8] = [
    StemPreset { it: "1 · A cappella", en: "1 · A Cappella", include: [true, false, false, false, false, false], submix: false, skip: [false; STEM_COUNT], kit: false },
    StemPreset { it: "2 · Strumentale", en: "2 · Instrumental", include: [false; STEM_COUNT], submix: true, skip: [true, false, false, false, false, false], kit: false },
    StemPreset { it: "3 · Voci + strumenti", en: "3 · Vocals + Instruments", include: [true, false, false, false, false, false], submix: true, skip: [false; STEM_COUNT], kit: false },
    StemPreset { it: "4 · Voci + strumenti + percussioni", en: "4 · Vocals + Instruments + Drums", include: [true, true, false, false, false, false], submix: true, skip: [false; STEM_COUNT], kit: false },
    StemPreset { it: "5 · Voci + strumenti + percussioni + basso", en: "5 · Vocals + Instruments + Drums + Bass", include: [true, true, true, false, false, false], submix: true, skip: [false; STEM_COUNT], kit: false },
    StemPreset { it: "6 · Percussioni", en: "6 · Drums", include: [false, true, false, false, false, false], submix: false, skip: [false; STEM_COUNT], kit: false },
    StemPreset { it: "7 · Separa tutti gli stem", en: "7 · Separate All Stems", include: [true; STEM_COUNT], submix: false, skip: [false; STEM_COUNT], kit: false },
    StemPreset { it: "8 · Percussioni, componenti individuali", en: "8 · Drums, Individual Kit Pieces", include: [false, true, false, false, false, false], submix: false, skip: [false; STEM_COUNT], kit: true },
];

/// Pezzi della batteria (Logic 13: cassa, rullante, tom, hi-hat, piatti, altre percussioni).
pub const KIT_COUNT: usize = 6;
pub const KIT_PIECES: [(&str, &str); KIT_COUNT] = [("Cassa", "Kick"), ("Rullante", "Snare"), ("Tom", "Toms"), ("Hi-hat", "Hi-Hat"), ("Piatti", "Cymbals"), ("Altre percussioni", "Other Percussion")];

/// Separa lo stem della batteria nei pezzi del kit con maschere spettrali complementari (la somma
/// dei pezzi ricostruisce lo stem): componente percussiva/sostenuta con i filtri mediani nel tempo
/// e in frequenza, poi bande (cassa < 120 Hz, tom 80–400 Hz sostenuti, rullante 150 Hz–5 kHz
/// percussivo, hi-hat > 5 kHz percussivo, piatti > 3 kHz sostenuti, il resto «altre percussioni»).
/// Algoritmo deterministico di Sonora: è un'approssimazione, non la rete di Logic.
pub fn split_kit(drums: &AudioData) -> [AudioData; KIT_COUNT] {
    let len = drums.frames();
    let nch = drums.channels.len().max(1);
    let empty = || AudioData { sample_rate: drums.sample_rate, channels: (0..nch).map(|_| vec![0f32; len]).collect() };
    let mut outs: [AudioData; KIT_COUNT] = std::array::from_fn(|_| empty());
    if len < 256 || drums.channels.is_empty() {
        if let Some(o) = outs.get_mut(5) {
            *o = drums.clone();
        }
        return outs;
    }
    let sr = drums.sample_rate.max(1) as f32;
    let n = 2048usize;
    let hop = n / 4;
    let bins = n / 2 + 1;
    let win: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()).collect();
    let frames = if len <= n { 1 } else { (len - 1) / hop + 1 };
    let fft = Fft::new(n);
    // Spettrogramma mono.
    let mut mag = vec![0f32; bins * frames];
    let (mut re, mut im) = (vec![0f32; n], vec![0f32; n]);
    for t in 0..frames {
        let off = t * hop;
        for i in 0..n {
            let s = off + i;
            re[i] = if s < len { drums.channels.iter().map(|c| c[s]).sum::<f32>() / nch as f32 * win[i] } else { 0.0 };
            im[i] = 0.0;
        }
        fft.forward(&mut re, &mut im);
        for f in 0..bins {
            mag[f * frames + t] = (re[f] * re[f] + im[f] * im[f]).sqrt();
        }
    }
    // Maschere: percussivo (mediana in frequenza) contro sostenuto (mediana nel tempo).
    let mut masks = vec![[0f32; KIT_COUNT]; bins * frames];
    let mut buf: Vec<f32> = Vec::with_capacity(32);
    for f in 0..bins {
        let hz = f as f32 * sr / n as f32;
        for t in 0..frames {
            buf.clear();
            for k in t.saturating_sub(8)..(t + 9).min(frames) {
                buf.push(mag[f * frames + k]);
            }
            let h = median(&mut buf);
            buf.clear();
            for g in f.saturating_sub(8)..(f + 9).min(bins) {
                buf.push(mag[g * frames + t]);
            }
            let pc = median(&mut buf);
            let perc = (pc * pc) / (pc * pc + h * h + 1e-12);
            let sus = 1.0 - perc;
            let w = [
                1.0 - ramp(hz, 90.0, 140.0),
                band(hz, 150.0, 220.0, 4000.0, 6000.0) * (0.25 + perc),
                band(hz, 70.0, 110.0, 350.0, 500.0) * (0.25 + sus),
                ramp(hz, 4500.0, 6500.0) * (0.2 + perc),
                ramp(hz, 2500.0, 4000.0) * (0.2 + sus),
                0.08,
            ];
            let sum: f32 = w.iter().sum::<f32>().max(1e-9);
            let m = &mut masks[f * frames + t];
            for k in 0..KIT_COUNT {
                m[k] = w[k] / sum;
            }
        }
    }
    // Sintesi per canale.
    let mut wsum = vec![0f32; len];
    let mut acc: Vec<Vec<Vec<f32>>> = (0..KIT_COUNT).map(|_| (0..nch).map(|_| vec![0f32; len]).collect()).collect();
    let (mut sre, mut sim, mut or_, mut oi) = (vec![0f32; n], vec![0f32; n], vec![0f32; n], vec![0f32; n]);
    for t in 0..frames {
        let off = t * hop;
        for (c, ch) in drums.channels.iter().enumerate() {
            for i in 0..n {
                let s = off + i;
                sre[i] = if s < len { ch[s] * win[i] } else { 0.0 };
                sim[i] = 0.0;
            }
            fft.forward(&mut sre, &mut sim);
            for (k, piece) in acc.iter_mut().enumerate() {
                for f in 0..n {
                    let b = if f <= n / 2 { f } else { n - f };
                    let g = masks[b * frames + t][k];
                    or_[f] = sre[f] * g;
                    oi[f] = sim[f] * g;
                }
                fft.inverse(&mut or_, &mut oi);
                let dst = &mut piece[c];
                for i in 0..n {
                    let s2 = off + i;
                    if s2 < len {
                        dst[s2] += or_[i] * win[i];
                    }
                }
            }
        }
        for i in 0..n {
            let s2 = off + i;
            if s2 < len {
                wsum[s2] += win[i] * win[i];
            }
        }
    }
    for (k, piece) in acc.into_iter().enumerate() {
        let channels = piece
            .into_iter()
            .map(|mut c| {
                for (i, v) in c.iter_mut().enumerate() {
                    if wsum[i] > 1e-6 {
                        *v /= wsum[i];
                    }
                }
                c
            })
            .collect();
        outs[k] = AudioData { sample_rate: drums.sample_rate, channels };
    }
    outs
}

/// Nome localizzato del preset `i`.
pub fn preset_name(i: usize) -> String {
    let p = &STEM_PRESETS[i.min(STEM_PRESETS.len() - 1)];
    tx(p.it, p.en).to_string()
}

/// Opzioni dello Stem Splitter.
#[derive(Clone, Debug)]
pub struct StemOptions {
    /// Stem da ricostruire individualmente (gli altri si ottengono per sottrazione).
    pub want: [bool; STEM_COUNT],
    /// Preset selezionato (solo informativo; `want` è la verità).
    pub preset: usize,
    /// Dettaglio 0..1: sceglie la finestra dell'STFT (2048 sotto 0,6, 4096 sopra).
    pub detail: f32,
}

impl Default for StemOptions {
    fn default() -> Self {
        Self { want: [true; STEM_COUNT], preset: 0, detail: 0.5 }
    }
}

#[inline]
fn ramp(x: f32, a: f32, b: f32) -> f32 {
    ((x - a) / (b - a)).clamp(0.0, 1.0)
}

/// Banda trapezoidale: sale tra `a`..`b`, piena fino a `c`, scende tra `c`..`d`.
#[inline]
fn band(x: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    ramp(x, a, b) * (1.0 - ramp(x, c, d))
}

/// Mediana di una fetta (la ordina parzialmente in loco).
fn median(buf: &mut [f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let m = buf.len() / 2;
    buf.select_nth_unstable_by(m, |a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    buf[m]
}

/// Separa `data` negli stem richiesti. Restituisce, per ogni stem, i dati solo se `want` è vero.
///
/// I sei stem (anche quelli non ricostruiti) formano una partizione esatta del segnale: la somma
/// dei sei è il segnale originale (a meno dell'errore numerico dell'STFT).
// ── Motori di separazione ───────────────────────────────────────────────────

/// Interfaccia comune dei motori di separazione: il DSP integrato, Spleeter e, in futuro,
/// un modello proprio. Un motore riceve la regione e restituisce i sei stem di Logic
/// (Voce, Batteria, Basso, Chitarra, Piano, Altro) richiesti in `opts.want`; la somma di
/// tutti gli stem deve ricostruire l'originale (il submix si calcola per sottrazione).
pub trait SeparationEngine: Send + Sync {
    /// Identificatore stabile (preferenze, log).
    fn id(&self) -> &'static str;
    /// Nome mostrato nel pannello.
    fn name(&self) -> String;
    /// Stem che il motore separa da sé (gli altri vengono dal DSP sul resto).
    fn native_stems(&self) -> Vec<Stem>;
    fn split(&self, data: &AudioData, opts: &StemOptions) -> [Option<AudioData>; STEM_COUNT];
}

/// Motore DSP integrato (HPSS + centro + bande), sempre disponibile.
pub struct DspEngine;

impl SeparationEngine for DspEngine {
    fn id(&self) -> &'static str {
        "dsp"
    }
    fn name(&self) -> String {
        tx("DSP integrato", "Built-in DSP").to_string()
    }
    fn native_stems(&self) -> Vec<Stem> {
        Stem::ALL.to_vec()
    }
    fn split(&self, data: &AudioData, opts: &StemOptions) -> [Option<AudioData>; STEM_COUNT] {
        split_dsp(data, opts)
    }
}

/// Motore Spleeter (pesi pubblici MIT, scaricati o scelti dall'utente).
pub struct SpleeterEngine(pub crate::spleeter::SpleeterModel);

impl SeparationEngine for SpleeterEngine {
    fn id(&self) -> &'static str {
        "spleeter"
    }
    fn name(&self) -> String {
        format!("Spleeter ({} stem)", self.0.stems())
    }
    fn native_stems(&self) -> Vec<Stem> {
        let mut v = vec![Stem::Vocals];
        if self.0.stems() >= 4 {
            v.extend([Stem::Drums, Stem::Bass]);
        }
        if self.0.stems() == 5 {
            v.push(Stem::Piano);
        }
        v
    }
    fn split(&self, data: &AudioData, opts: &StemOptions) -> [Option<AudioData>; STEM_COUNT] {
        split_neural(&self.0, data, opts)
    }
}

static ACTIVE: std::sync::Mutex<Option<std::sync::Arc<dyn SeparationEngine>>> = std::sync::Mutex::new(None);

/// Imposta il motore attivo (`None` = DSP integrato).
pub fn set_engine(e: Option<std::sync::Arc<dyn SeparationEngine>>) {
    *ACTIVE.lock().unwrap() = e;
}

/// Motore attivo (il DSP se non ne è stato scelto un altro).
pub fn engine() -> std::sync::Arc<dyn SeparationEngine> {
    ACTIVE.lock().unwrap().clone().unwrap_or_else(|| std::sync::Arc::new(DspEngine))
}

pub fn split_stems(data: &AudioData, opts: &StemOptions) -> [Option<AudioData>; STEM_COUNT] {
    if data.frames() < 1024 || data.channels.is_empty() {
        return split_dsp(data, opts);
    }
    engine().split(data, opts)
}

/// Carica (o, con `None`, toglie) il modello Spleeter da una cartella con `model.index` e
/// `model.data-00000-of-00001` e lo rende il motore attivo. Restituisce il numero di strumenti.
pub fn set_neural_model(dir: Option<&std::path::Path>) -> Result<usize, String> {
    match dir {
        Some(d) => {
            let m = crate::spleeter::SpleeterModel::load(d)?;
            let n = m.stems();
            set_engine(Some(std::sync::Arc::new(SpleeterEngine(m))));
            Ok(n)
        }
        None => {
            set_engine(None);
            Ok(0)
        }
    }
}

/// Strumenti del modello neurale attivo (0 = solo DSP).
pub fn neural_stems() -> usize {
    let e = engine();
    if e.id() == "dsp" { 0 } else { e.native_stems().len().max(1) }
}

/// Separazione con la rete: gli strumenti del modello più il DSP sul resto
/// (other / accompaniment) per chitarra, piano (modelli a 2 e 4) e altro.
pub fn split_neural(m: &crate::spleeter::SpleeterModel, data: &AudioData, opts: &StemOptions) -> [Option<AudioData>; STEM_COUNT] {
    let parts = m.separate(data);
    let names = crate::spleeter::stem_names(parts.len());
    let get = |n: &str| names.iter().position(|x| *x == n).map(|i| parts[i].clone());
    let rest = get("other").or_else(|| get("accompaniment")).unwrap_or_else(|| data.clone());
    let dsp = split_dsp(&rest, &StemOptions { want: [true; STEM_COUNT], ..opts.clone() });
    let zero = || AudioData { sample_rate: data.sample_rate, channels: vec![vec![0.0; data.frames()]; data.channels.len()] };
    let mut all: [Option<AudioData>; STEM_COUNT] = Default::default();
    for st in Stem::ALL {
        let i = st.index();
        let nn = match st {
            Stem::Vocals => get("vocals"),
            Stem::Drums => get("drums"),
            Stem::Bass => get("bass"),
            Stem::Piano => get("piano"),
            _ => None,
        };
        // stem della rete; altrimenti la parte DSP del resto. Le parti DSP del resto che
        // la rete ha già coperto finiscono in «altro», calcolato come residuo.
        all[i] = Some(nn.unwrap_or_else(|| dsp[i].clone().unwrap_or_else(zero)));
    }
    let mut other = data.clone();
    for st in Stem::ALL {
        if st != Stem::Other {
            if let Some(a) = &all[st.index()] {
                subtract(&mut other, a);
            }
        }
    }
    all[Stem::Other.index()] = Some(other);
    let mut out: [Option<AudioData>; STEM_COUNT] = Default::default();
    for i in 0..STEM_COUNT {
        if opts.want[i] {
            out[i] = all[i].take();
        }
    }
    out
}

/// Separazione DSP (HPSS + centro + bande).
pub fn split_dsp(data: &AudioData, opts: &StemOptions) -> [Option<AudioData>; STEM_COUNT] {
    let mut out: [Option<AudioData>; STEM_COUNT] = Default::default();
    let len = data.frames();
    let nch = data.channels.len().max(1);
    if len < 1024 || data.channels.is_empty() {
        return out;
    }
    let sr = data.sample_rate.max(1) as f32;
    let n = if opts.detail >= 0.6 { 4096usize } else { 2048usize };
    let hop = n / 4;
    let bins = n / 2 + 1;
    let win: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()).collect();
    let frames = if len <= n { 1 } else { (len - 1) / hop + 1 };
    let fft = Fft::new(n);

    // ---- Passata 1: spettrogramma di ampiezza del segnale mono (layout per frequenza). ----
    let mut mag = vec![0f32; bins * frames];
    {
        let mut re = vec![0f32; n];
        let mut im = vec![0f32; n];
        for t in 0..frames {
            let off = t * hop;
            for v in re.iter_mut() {
                *v = 0.0;
            }
            for v in im.iter_mut() {
                *v = 0.0;
            }
            for i in 0..n {
                let s = off + i;
                if s < len {
                    let mut v = 0.0;
                    for c in &data.channels {
                        v += c[s];
                    }
                    re[i] = v / nch as f32 * win[i];
                }
            }
            fft.forward(&mut re, &mut im);
            for f in 0..bins {
                mag[f * frames + t] = (re[f] * re[f] + im[f] * im[f]).sqrt();
            }
        }
    }

    // ---- Uscite richieste. ----
    let mut outs: [Option<Vec<Vec<f32>>>; STEM_COUNT] = Default::default();
    for (i, o) in outs.iter_mut().enumerate() {
        if opts.want[i] {
            *o = Some((0..nch).map(|_| vec![0f32; len]).collect());
        }
    }
    let mut wsum = vec![0f32; len];

    // ---- Passata 2: maschere per bin e ricostruzione. ----
    let df = 12usize; // semiampiezza della finestra di mediana sulla frequenza
    let dt = 12usize; // semiampiezza della finestra di mediana sul tempo
    let mut scratch = vec![0f32; (2 * df + 1).max(2 * dt + 1)];
    let mut w = [0f32; STEM_COUNT];
    let mut re = vec![0f32; n];
    let mut im = vec![0f32; n];
    let mut or_ = vec![0f32; n];
    let mut oi = vec![0f32; n];

    for t in 0..frames {
        let off = t * hop;

        // Spettri di ogni canale (servono per il centro e per la ricostruzione).
        let mut spec: Vec<(Vec<f32>, Vec<f32>)> = Vec::with_capacity(nch);
        for c in 0..nch {
            for v in re.iter_mut() {
                *v = 0.0;
            }
            for v in im.iter_mut() {
                *v = 0.0;
            }
            let ch = &data.channels[c];
            for i in 0..n {
                let s = off + i;
                if s < len {
                    re[i] = ch[s] * win[i];
                }
            }
            fft.forward(&mut re, &mut im);
            spec.push((re.clone(), im.clone()));
        }

        // Maschere per bin.
        let mut masks: Vec<[f32; STEM_COUNT]> = vec![[0f32; STEM_COUNT]; bins];
        for f in 0..bins {
            // Mediana sulla frequenza (componente percussiva).
            let f0 = f.saturating_sub(df);
            let f1 = (f + df + 1).min(bins);
            scratch.clear();
            for ff in f0..f1 {
                scratch.push(mag[ff * frames + t]);
            }
            let p_med = median(&mut scratch[..]);
            // Mediana sul tempo (componente armonica).
            let t0 = t.saturating_sub(dt);
            let t1 = (t + dt + 1).min(frames);
            scratch.clear();
            for tt in t0..t1 {
                scratch.push(mag[f * frames + tt]);
            }
            let h_med = median(&mut scratch[..]);
            let (hp, pp) = (h_med * h_med, p_med * p_med);
            let mh = hp / (hp + pp + 1e-12);
            let p = 1.0 - mh;
            let h = mh;

            // Centro (mid/side) dai canali reali.
            let c = if nch >= 2 {
                let (lre, lim) = (&spec[0].0[f], &spec[0].1[f]);
                let (rre, rim) = (&spec[1].0[f], &spec[1].1[f]);
                let mid = (((lre + rre).powi(2) + (lim + rim).powi(2)).sqrt()) * 0.5;
                let side = (((lre - rre).powi(2) + (lim - rim).powi(2)).sqrt()) * 0.5;
                mid / (mid + side + 1e-9)
            } else {
                1.0
            };
            let cen = c * c;

            let freq = f as f32 * sr / n as f32;
            let low = 1.0 - ramp(freq, 160.0, 320.0);
            let guit = band(freq, 180.0, 320.0, 1400.0, 2600.0);
            let pia = band(freq, 120.0, 220.0, 3500.0, 6000.0);
            let voc = band(freq, 140.0, 300.0, 6500.0, 11000.0);

            let floor = 0.01 * (h + p) + 1e-6;
            w[Stem::Vocals.index()] = h * cen * voc;
            w[Stem::Drums.index()] = p;
            w[Stem::Bass.index()] = h * low * (1.0 - 0.3 * cen);
            w[Stem::Guitar.index()] = h * guit * (1.0 - cen);
            w[Stem::Piano.index()] = h * pia * (1.0 - cen) * (1.0 - 0.5 * guit);
            w[Stem::Other.index()] = h * (0.15 + 0.15 * (1.0 - low)) * (1.0 - cen) + 0.02 * p;
            let mut sum = 0.0;
            for k in 0..STEM_COUNT {
                w[k] += floor;
                sum += w[k];
            }
            let inv = 1.0 / sum;
            for k in 0..STEM_COUNT {
                masks[f][k] = w[k] * inv;
            }
        }

        // Ricostruzione per stem e canale.
        for c in 0..nch {
            let (sre, sim) = &spec[c];
            for (s, o) in outs.iter_mut().enumerate() {
                let Some(chans) = o.as_mut() else { continue };
                for f in 0..n {
                    let b = if f <= n / 2 { f } else { n - f };
                    let g = masks[b][s];
                    or_[f] = sre[f] * g;
                    oi[f] = sim[f] * g;
                }
                fft.inverse(&mut or_, &mut oi);
                let dst = &mut chans[c];
                for i in 0..n {
                    let s2 = off + i;
                    if s2 < len {
                        dst[s2] += or_[i] * win[i];
                    }
                }
            }
        }

        // Somma delle finestre (una sola volta per fotogramma).
        for i in 0..n {
            let s2 = off + i;
            if s2 < len {
                wsum[s2] += win[i] * win[i];
            }
        }
    }

    // Normalizza la sovrapposizione e impacchetta.
    for (s, o) in outs.into_iter().enumerate() {
        if let Some(chans) = o {
            let mut channels = Vec::with_capacity(nch);
            for mut c in chans {
                for (i, v) in c.iter_mut().enumerate() {
                    let w = wsum[i];
                    if w > 1e-6 {
                        *v /= w;
                    }
                }
                channels.push(c);
            }
            out[s] = Some(AudioData { sample_rate: data.sample_rate, channels });
        }
    }
    out
}

/// Sottrae `b` da `a` campione per campione (usato per il submix: originale − stem estratti).
pub fn subtract(a: &mut AudioData, b: &AudioData) {
    for (ca, cb) in a.channels.iter_mut().zip(b.channels.iter()) {
        for (x, y) in ca.iter_mut().zip(cb.iter()) {
            *x -= *y;
        }
    }
}

/// Somma `b` dentro `a` (per costruire un submix da più stem).
pub fn add(a: &mut AudioData, b: &AudioData) {
    for (ca, cb) in a.channels.iter_mut().zip(b.channels.iter()) {
        for (x, y) in ca.iter_mut().zip(cb.iter()) {
            *x += *y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(freq: f32, secs: f32, sr: u32, amp: f32) -> Vec<f32> {
        let n = (secs * sr as f32) as usize;
        (0..n).map(|i| (i as f32 / sr as f32 * freq * std::f32::consts::TAU).sin() * amp).collect()
    }

    fn rms(x: &[f32]) -> f32 {
        if x.is_empty() {
            return 0.0;
        }
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn gli_stem_ricostruiscono_l_originale() {
        let sr = 22050;
        let l = tone(220.0, 1.0, sr, 0.3);
        let r = tone(330.0, 1.0, sr, 0.3);
        let data = AudioData { sample_rate: sr, channels: vec![l.clone(), r.clone()] };
        let stems = split_stems(&data, &StemOptions::default());
        let n = data.frames();
        // Confronto nel tratto interno: ai bordi la finestra di Hann non copre i primi/ultimi campioni.
        let (a, b) = (4096.min(n / 4), n - 4096.min(n / 4));
        for ch in 0..2 {
            let mut sum = vec![0f32; n];
            for s in 0..STEM_COUNT {
                let st = stems[s].as_ref().unwrap();
                for i in 0..n {
                    sum[i] += st.channels[ch][i];
                }
            }
            let err = rms(&(a..b).map(|i| sum[i] - data.channels[ch][i]).collect::<Vec<_>>());
            let refr = rms(&data.channels[ch][a..b]);
            assert!(err < 0.01 * refr.max(1e-6), "errore ricostruzione {err} vs {refr}");
        }
    }

    #[test]
    fn il_basso_finisce_nello_stem_basso() {
        let sr = 22050;
        let l = tone(60.0, 1.0, sr, 0.5);
        let data = AudioData { sample_rate: sr, channels: vec![l.clone(), l.clone()] };
        let stems = split_stems(&data, &StemOptions::default());
        let bass = rms(&stems[Stem::Bass.index()].as_ref().unwrap().channels[0]);
        let voc = rms(&stems[Stem::Vocals.index()].as_ref().unwrap().channels[0]);
        assert!(bass > 0.3, "basso debole: {bass}");
        assert!(bass > voc * 3.0, "il basso deve dominare sulla voce: {bass} vs {voc}");
    }

    #[test]
    fn il_centro_va_alla_voce() {
        let sr = 22050;
        let l = tone(440.0, 1.0, sr, 0.4);
        // Contenuto centrale: stesso segnale nei due canali.
        let data = AudioData { sample_rate: sr, channels: vec![l.clone(), l.clone()] };
        let stems = split_stems(&data, &StemOptions::default());
        let voc = rms(&stems[Stem::Vocals.index()].as_ref().unwrap().channels[0]);
        let guit = rms(&stems[Stem::Guitar.index()].as_ref().unwrap().channels[0]);
        assert!(voc > guit * 3.0, "il segnale centrale deve andare alla voce: {voc} vs {guit}");
    }

    /// Logic 13: i pezzi del kit si sommano allo stem della batteria; la cassa prende il basso,
    /// gli hi-hat gli acuti brevi.
    #[test]
    fn pezzi_del_kit_ricostruiscono_la_batteria() {
        let sr = 22050;
        let n = sr as usize;
        let mut kick = tone(55.0, 1.0, sr, 0.5);
        let mut hat = vec![0f32; n];
        let mut seed = 1u32;
        for (i, k) in kick.iter_mut().enumerate() {
            *k *= (-(((i % 5512) as f32) / 800.0)).exp();
        }
        for i in 0..n {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (seed >> 9) as f32 / (1u32 << 23) as f32 - 1.0;
            // rumore acuto a colpi brevi
            let env = (-(((i + 2756) % 5512) as f32 / 150.0)).exp();
            hat[i] = noise * env * 0.3;
        }
        let mix: Vec<f32> = (0..n).map(|i| kick[i] + hat[i]).collect();
        let d = AudioData { sample_rate: sr, channels: vec![mix.clone()] };
        let p = split_kit(&d);
        let (a, b) = (4096, n - 4096);
        let sum: Vec<f32> = (0..n).map(|i| p.iter().map(|x| x.channels[0][i]).sum()).collect();
        let err = rms(&(a..b).map(|i| sum[i] - mix[i]).collect::<Vec<_>>());
        assert!(err < 0.01 * rms(&mix[a..b]), "ricostruzione {err}");
        let k = rms(&p[0].channels[0][a..b]);
        let h = rms(&p[3].channels[0][a..b]);
        assert!(k > rms(&p[3].channels[0][a..b]) && k > 0.05, "cassa {k}");
        // Il rumore acuto a colpi brevi va soprattutto agli hi-hat, non alla cassa.
        let hr = rms(&hat[a..b]);
        assert!(h > 0.2 * hr, "hi-hat {h} su {hr}");
        // La cassa resta quasi tutta nel pezzo «Cassa».
        assert!(k > 0.5 * rms(&kick[a..b]), "cassa {k}");
        assert_eq!(STEM_PRESETS.len(), 8);
        assert!(STEM_PRESETS[7].kit && STEM_PRESETS[5].include == [false, true, false, false, false, false]);
    }
}
