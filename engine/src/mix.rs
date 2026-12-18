//! Mix: mandate, bus, uscite, gruppi, VCA, automazione, Smart Controls ed effetti MIDI.

use crate::lang::tx;
use crate::model::{FxSettings, Instrument};
use serde::{Deserialize, Serialize};

/// Numero di bus disponibili (Bus 1 … Bus 64).
pub const BUSES: usize = 64;

/// Uscita di un canale: il master (Stereo Out) o un bus (che alimenta un canale aux: sottogruppo).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum Output {
    #[default]
    Master,
    Bus(u8),
    /// Nessuna uscita (il canale non va da nessuna parte).
    None,
    /// Uscita surround (bus multicanale; in Spatial Audio: traccia letto).
    Surround,
    /// 3D Object Panner: traccia oggetto (Spatial Audio con Dolby Atmos).
    Object,
}

impl Output {
    pub fn label(self) -> String {
        match self {
            Output::Master => output_label_of(0).unwrap_or_else(|| tx("Uscita stereo", "Stereo Output").into()),
            Output::Bus(b) => bus_label(b),
            Output::None => tx("Nessuna uscita", "No Output").into(),
            Output::Surround => tx("Surround", "Surround").into(),
            Output::Object => tx("Oggetto", "Object").into(),
        }
    }
}

fn yes() -> bool {
    true
}

/// Mandata verso un bus (slot Sends del channel strip).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BusSend {
    pub bus: u8,
    pub level_db: f32,
    /// Pre-fader (altrimenti post-fader, come predefinito in Logic).
    #[serde(default)]
    pub pre: bool,
    /// Post panning: la mandata segue anche il pan del canale. Le mandate dei progetti
    /// precedenti si comportavano così, quindi il valore mancante vale "sì".
    #[serde(default = "yes")]
    pub post_pan: bool,
    #[serde(default = "yes")]
    pub on: bool,
    /// Panning indipendente (menu della mandata): la mandata usa un suo pan al posto di quello
    /// del canale (manuale: «adjust the pan type and position settings for the send
    /// independently»). Si regola con la manopola del pan in Mandate sui fader.
    #[serde(default)]
    pub indep: bool,
    /// Pan della mandata (−1…+1) e modo (Pan stereo con larghezza; altrimenti Pan/Bilanciamento
    /// secondo la sorgente, come il canale).
    #[serde(default)]
    pub pan: f32,
    #[serde(default)]
    pub pan_stereo: bool,
    #[serde(default = "one_f")]
    pub pan_spread: f32,
}

fn one_f() -> f32 {
    1.0
}

impl Default for BusSend {
    fn default() -> Self {
        BusSend { bus: 0, level_db: -60.0, pre: false, post_pan: false, on: true, indep: false, pan: 0.0, pan_stereo: false, pan_spread: 1.0 }
    }
}

/// Gruppo di canali (come i gruppi del mixer di Logic).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Group {
    pub id: u8,
    pub name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default = "yes")]
    pub volume: bool,
    #[serde(default)]
    pub pan: bool,
    #[serde(default = "yes")]
    pub mute: bool,
    #[serde(default = "yes")]
    pub solo: bool,
    #[serde(default)]
    pub record: bool,
    #[serde(default = "yes")]
    pub select: bool,
    #[serde(default)]
    pub sends: bool,
    #[serde(default)]
    pub automation: bool,
    /// Hide: nascondere una traccia del gruppo nasconde tutte le altre.
    #[serde(default)]
    pub hide: bool,
    /// Track Alternatives: cambiare alternativa vale per tutto il gruppo.
    #[serde(default)]
    pub alternatives: bool,
    /// Colore: cambiare il colore di un membro lo cambia a tutto il gruppo.
    #[serde(default)]
    pub color: bool,
    /// Stessa quantizzazione (automatica): la quantizzazione di una regione vale per le regioni
    /// dei membri che si sovrappongono.
    #[serde(default)]
    pub quantize_lock: bool,
    /// Ingresso: cambiare l'ingresso di un membro sposta allo stesso modo gli altri.
    #[serde(default)]
    pub input: bool,
    /// Zoom traccia: lo zoom verticale di un membro vale per tutti.
    #[serde(default)]
    pub zoom: bool,
}

impl Group {
    pub fn new(id: u8) -> Group {
        Group {
            id,
            name: crate::tf!("Gruppo {}", "Group {}", id as u32 + 1),
            enabled: true,
            volume: true,
            pan: false,
            mute: true,
            solo: true,
            record: false,
            select: true,
            sends: false,
            automation: false,
            hide: false,
            alternatives: false,
            color: false,
            quantize_lock: false,
            input: false,
            zoom: false,
        }
    }
}

// ------------------------------------------------------------------ automazione

/// Parametro automatizzabile di un canale.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AutoParam {
    Volume,
    Pan,
    Mute,
    /// Livello della mandata verso il bus indicato.
    Send(u8),
    /// Parametro dello strumento interno (indice in `builtin_params`).
    Builtin(u8),
    /// Effetti del canale (indice in `FX_PARAMS`).
    Fx(u8),
    /// Parametro di uno slot «Effetti di Sonora» (indice dello slot, indice in `AudioFx::params`).
    Sfx {
        slot: u8,
        param: u8,
    },
    /// Parametro del Surround Panner / 3D Object Panner (indice in `surround::SPATIAL_PARAMS`).
    Spatial(u8),
    /// Parametro di un plug-in (uid dell'istanza, id del parametro VST3).
    Plugin {
        uid: u64,
        id: u32,
    },
}

/// Modo di automazione della traccia.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum AutoMode {
    Off,
    #[default]
    Read,
    Touch,
    Latch,
    Write,
}

impl AutoMode {
    pub const ALL: [AutoMode; 5] = [AutoMode::Off, AutoMode::Read, AutoMode::Touch, AutoMode::Latch, AutoMode::Write];
    pub fn label(self) -> &'static str {
        match self {
            AutoMode::Off => tx("Off", "Off"),
            AutoMode::Read => tx("Read", "Read"),
            AutoMode::Touch => tx("Touch", "Touch"),
            AutoMode::Latch => tx("Latch", "Latch"),
            AutoMode::Write => tx("Write", "Write"),
        }
    }
    /// Il motore segue l'automazione (salvo i parametri toccati in questo momento).
    pub fn reads(self) -> bool {
        matches!(self, AutoMode::Read | AutoMode::Touch | AutoMode::Latch)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct AutoPoint {
    pub tick: u64,
    pub value: f32,
    /// Curvatura del tratto che parte da questo punto (strumento Automation Curve), −1…1.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub curve: f32,
    /// Tratto a gradino (Alt+clic con lo strumento Automation Curve).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub step: bool,
}

fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}

impl AutoPoint {
    pub fn new(tick: u64, value: f32) -> AutoPoint {
        AutoPoint { tick, value, curve: 0.0, step: false }
    }
}

/// Forma del tratto: 0…1 → 0…1, piegata secondo `curve`.
pub fn curve_shape(t: f32, curve: f32) -> f32 {
    let c = curve.clamp(-1.0, 1.0);
    if c.abs() < 1e-4 {
        t
    } else if c > 0.0 {
        t.powf(1.0 + 4.0 * c)
    } else {
        1.0 - (1.0 - t).powf(1.0 - 4.0 * c)
    }
}

/// Corsia di automazione: punti ordinati per tick, interpolati linearmente.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AutoLane {
    pub param: AutoParam,
    pub points: Vec<AutoPoint>,
}

impl AutoLane {
    /// Valore al tick indicato (prima del primo punto vale il primo, dopo l'ultimo l'ultimo).
    pub fn value_at(&self, tick: f64) -> Option<f32> {
        let p = &self.points;
        let first = p.first()?;
        if tick <= first.tick as f64 {
            return Some(first.value);
        }
        let i = p.partition_point(|x| (x.tick as f64) <= tick);
        if i >= p.len() {
            return Some(p[p.len() - 1].value);
        }
        let (a, b) = (p[i - 1], p[i]);
        // Il mute è a gradini, come i tratti a gradino.
        if self.param == AutoParam::Mute || b.tick == a.tick || a.step {
            return Some(a.value);
        }
        let t = ((tick - a.tick as f64) / (b.tick - a.tick) as f64) as f32;
        Some(a.value + (b.value - a.value) * curve_shape(t, a.curve))
    }

    pub fn sort(&mut self) {
        self.points.sort_by_key(|p| p.tick);
    }

    /// Scrive un valore (registrazione dell'automazione): sostituisce i punti in (`from`, `to`].
    pub fn write(&mut self, from: u64, to: u64, value: f32) {
        self.points.retain(|p| p.tick <= from || p.tick > to);
        let i = self.points.partition_point(|p| p.tick <= to);
        // Valore invariato: si allunga il tratto piatto invece di aggiungere punti.
        if i >= 2 && self.points[i - 1].value == value && self.points[i - 2].value == value && self.points[i - 1].tick >= from {
            self.points[i - 1].tick = to;
            return;
        }
        self.points.insert(i, AutoPoint::new(to, value));
    }

    /// Toglie i punti superflui (allineati su una retta, entro la tolleranza).
    pub fn thin(&mut self, tolerance: f32) {
        if self.points.len() < 3 {
            return;
        }
        let mut out = vec![self.points[0]];
        for k in 1..self.points.len() - 1 {
            let a = *out.last().unwrap();
            let b = self.points[k];
            let c = self.points[k + 1];
            let t = if c.tick == a.tick { 0.0 } else { (b.tick - a.tick) as f32 / (c.tick - a.tick) as f32 };
            let lin = a.value + (c.value - a.value) * t;
            if (lin - b.value).abs() > tolerance || self.param == AutoParam::Mute {
                out.push(b);
            }
        }
        out.push(*self.points.last().unwrap());
        self.points = out;
    }
}

/// Intervallo e unità di un parametro automatizzabile (min, max, predefinito).
/// `sfx` serve alla variante `Sfx` (slot e tipo dell'effetto in quel canale).
pub fn param_range(p: AutoParam, inst: Option<&Instrument>, sfx: Option<&[crate::audiofx::AudioFx]>) -> (f32, f32, f32) {
    match p {
        AutoParam::Volume => (-60.0, 6.0, 0.0),
        AutoParam::Pan => (-1.0, 1.0, 0.0),
        AutoParam::Mute => (0.0, 1.0, 0.0),
        AutoParam::Send(_) => (-60.0, 6.0, 0.0),
        AutoParam::Builtin(i) => inst.and_then(|inst| builtin_params(inst).get(i as usize)).map(|b| (b.min, b.max, b.default)).unwrap_or((0.0, 1.0, 0.0)),
        AutoParam::Fx(i) => FX_PARAMS.get(i as usize).map(|b| (b.min, b.max, b.default)).unwrap_or((0.0, 1.0, 0.0)),
        AutoParam::Sfx { slot, param } => sfx
            .and_then(|s| s.get(slot as usize))
            .and_then(|f| crate::audiofx::AudioFx::params(f.kind()).get(param as usize))
            .map(|b| (b.min, b.max, b.default))
            .unwrap_or((0.0, 1.0, 0.0)),
        AutoParam::Spatial(i) => crate::surround::SPATIAL_PARAMS.get(i as usize).map(|b| (b.min, b.max, b.default)).unwrap_or((0.0, 1.0, 0.0)),
        AutoParam::Plugin { .. } => (0.0, 1.0, 0.0),
    }
}

/// Descrizione di un parametro interno (strumenti e effetti di Sonora).
#[derive(Clone, Copy, Debug)]
pub struct BuiltinParam {
    pub it: &'static str,
    pub en: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub unit: &'static str,
    pub log: bool,
}

impl BuiltinParam {
    pub fn name(&self) -> &'static str {
        tx(self.it, self.en)
    }
}

const fn bp(it: &'static str, en: &'static str, min: f32, max: f32, default: f32, unit: &'static str, log: bool) -> BuiltinParam {
    BuiltinParam { it, en, min, max, default, unit, log }
}

pub const SYNTH_PARAMS: [BuiltinParam; 9] = [
    bp("Taglio filtro", "Cutoff", 40.0, 16000.0, 1800.0, " Hz", true),
    bp("Risonanza", "Resonance", 0.0, 0.95, 0.25, "", false),
    bp("Inviluppo filtro", "Filter Envelope", 0.0, 5.0, 1.5, " oct", false),
    bp("Attacco", "Attack", 0.001, 3.0, 0.005, " s", true),
    bp("Decadimento", "Decay", 0.005, 3.0, 0.25, " s", true),
    bp("Sostegno", "Sustain", 0.0, 1.0, 0.6, "", false),
    bp("Rilascio", "Release", 0.005, 5.0, 0.15, " s", true),
    bp("Desintonia osc. 2", "Osc 2 Detune", 0.0, 50.0, 6.0, " ct", false),
    bp("Guadagno", "Gain", -36.0, 6.0, -6.0, " dB", false),
];

pub const DRUM_PARAMS: [BuiltinParam; 3] = [bp("Accordatura", "Tune", 0.5, 2.0, 1.0, "×", false), bp("Decadimento", "Decay", 0.25, 3.0, 1.0, "×", false), bp("Guadagno", "Gain", -36.0, 6.0, -3.0, " dB", false)];

pub const FX_PARAMS: [BuiltinParam; 6] = [
    bp("EQ bassi", "EQ Low", -18.0, 18.0, 0.0, " dB", false),
    bp("EQ medi", "EQ Mid", -18.0, 18.0, 0.0, " dB", false),
    bp("EQ alti", "EQ High", -18.0, 18.0, 0.0, " dB", false),
    bp("Soglia compressore", "Compressor Threshold", -60.0, 0.0, -18.0, " dB", false),
    bp("Rapporto compressore", "Compressor Ratio", 1.0, 20.0, 4.0, ":1", false),
    bp("Mandata riverbero", "Reverb Send", 0.0, 1.0, 0.0, "", false),
];

pub fn builtin_params(inst: &Instrument) -> &'static [BuiltinParam] {
    match inst {
        Instrument::Synth(_) => &SYNTH_PARAMS,
        Instrument::Drums(_) => &DRUM_PARAMS,
        _ => &[],
    }
}

pub fn get_builtin(inst: &Instrument, i: u8) -> Option<f32> {
    Some(match (inst, i) {
        (Instrument::Synth(p), 0) => p.cutoff,
        (Instrument::Synth(p), 1) => p.resonance,
        (Instrument::Synth(p), 2) => p.filter_env,
        (Instrument::Synth(p), 3) => p.attack,
        (Instrument::Synth(p), 4) => p.decay,
        (Instrument::Synth(p), 5) => p.sustain,
        (Instrument::Synth(p), 6) => p.release,
        (Instrument::Synth(p), 7) => p.detune_cents,
        (Instrument::Synth(p), 8) => p.gain_db,
        (Instrument::Drums(p), 0) => p.tune,
        (Instrument::Drums(p), 1) => p.decay,
        (Instrument::Drums(p), 2) => p.gain_db,
        _ => return None,
    })
}

pub fn set_builtin(inst: &mut Instrument, i: u8, v: f32) {
    match (inst, i) {
        (Instrument::Synth(p), 0) => p.cutoff = v,
        (Instrument::Synth(p), 1) => p.resonance = v,
        (Instrument::Synth(p), 2) => p.filter_env = v,
        (Instrument::Synth(p), 3) => p.attack = v,
        (Instrument::Synth(p), 4) => p.decay = v,
        (Instrument::Synth(p), 5) => p.sustain = v,
        (Instrument::Synth(p), 6) => p.release = v,
        (Instrument::Synth(p), 7) => p.detune_cents = v,
        (Instrument::Synth(p), 8) => p.gain_db = v,
        (Instrument::Drums(p), 0) => p.tune = v,
        (Instrument::Drums(p), 1) => p.decay = v,
        (Instrument::Drums(p), 2) => p.gain_db = v,
        _ => {}
    }
}

pub fn get_fx(fx: &FxSettings, i: u8) -> Option<f32> {
    Some(match i {
        0 => fx.eq_low_db,
        1 => fx.eq_mid_db,
        2 => fx.eq_high_db,
        3 => fx.comp_threshold_db,
        4 => fx.comp_ratio,
        5 => fx.reverb_send,
        _ => return None,
    })
}

pub fn set_fx(fx: &mut FxSettings, i: u8, v: f32) {
    match i {
        0 => fx.eq_low_db = v,
        1 => fx.eq_mid_db = v,
        2 => fx.eq_high_db = v,
        3 => fx.comp_threshold_db = v,
        4 => fx.comp_ratio = v,
        5 => fx.reverb_send = v,
        _ => {}
    }
}

// ------------------------------------------------------------------ Smart Controls

/// Manopola delle Smart Controls: collegata a un parametro, con intervallo (0..1 → min..max).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SmartControl {
    pub name: String,
    pub target: Option<AutoParam>,
    #[serde(default)]
    pub min: f32,
    #[serde(default = "one")]
    pub max: f32,
    /// CC MIDI assegnato (controller assignment, 0 = nessuno).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub midi_cc: u8,
    /// Mappatura: Inverti e Scala (0 Lineare, 1 Aperta, 2 Logaritmica, 3 Esponenziale).
    #[serde(default, skip_serializing_if = "is_false")]
    pub invert: bool,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub scaling: u8,
    /// Mappature aggiuntive (Aggiungi mappatura): seguono lo stesso valore del controllo, ognuna con
    /// il proprio intervallo, inversione e grafico; il valore mostrato è quello della mappatura in
    /// cima (`target`).
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "de_mappings")]
    pub more: Vec<SmartMapping>,
    /// Grafico di mappatura del parametro (punti ingresso → uscita, 0..1); vuoto = lineare.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curve: Vec<(f32, f32)>,
}

/// Una mappatura di un controllo Smart Control (manuale: "Edit Smart Control mapping parameters").
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SmartMapping {
    pub target: AutoParam,
    #[serde(default)]
    pub min: f32,
    #[serde(default = "one")]
    pub max: f32,
    #[serde(default)]
    pub invert: bool,
    #[serde(default)]
    pub curve: Vec<(f32, f32)>,
}

impl SmartMapping {
    pub fn new(target: AutoParam) -> Self {
        SmartMapping { target, min: 0.0, max: 1.0, invert: false, curve: Vec::new() }
    }

    /// Valore normalizzato del parametro per la posizione `f` (0..1) del controllo.
    pub fn apply(&self, f: f32) -> f32 {
        let g = eval_curve(&self.curve, f.clamp(0.0, 1.0));
        let g = if self.invert { 1.0 - g } else { g };
        self.min + g * (self.max - self.min)
    }

    /// Posizione del controllo che dà il valore `n` (la più vicina, il grafico può non essere monotono).
    pub fn unapply(&self, n: f32) -> f32 {
        let mut best = (f32::MAX, 0.0);
        for k in 0..=400 {
            let f = k as f32 / 400.0;
            let d = (self.apply(f) - n).abs();
            if d < best.0 {
                best = (d, f);
            }
        }
        best.1
    }
}

/// Curva a punti (x crescente) con gli estremi impliciti (0,0) e (1,1) se mancano.
pub fn eval_curve(pts: &[(f32, f32)], x: f32) -> f32 {
    if pts.is_empty() {
        return x;
    }
    let mut v: Vec<(f32, f32)> = pts.to_vec();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    if v[0].0 > 0.0 {
        v.insert(0, (0.0, 0.0));
    }
    if v[v.len() - 1].0 < 1.0 {
        v.push((1.0, 1.0));
    }
    for w in v.windows(2) {
        if x <= w[1].0 {
            let t = if w[1].0 > w[0].0 { (x - w[0].0) / (w[1].0 - w[0].0) } else { 1.0 };
            return w[0].1 + (w[1].1 - w[0].1) * t;
        }
    }
    v[v.len() - 1].1
}

/// Curve predefinite del grafico (pulsanti in alto a sinistra): lineare, logaritmica,
/// esponenziale, a S, a gradini.
pub fn preset_curve(k: usize) -> Vec<(f32, f32)> {
    let f: fn(f32) -> f32 = match k {
        1 => |x| x.sqrt(),
        2 => |x| x * x,
        3 => |x| 0.5 - 0.5 * (std::f32::consts::PI * x).cos(),
        4 => |x| (x * 4.0).floor().min(3.0) / 3.0,
        _ => return Vec::new(),
    };
    (0..=16).map(|i| i as f32 / 16.0).map(|x| (x, f(x))).collect()
}

fn de_mappings<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<SmartMapping>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum M {
        Full(SmartMapping),
        Old(AutoParam),
    }
    let v: Vec<M> = Vec::deserialize(d)?;
    Ok(v.into_iter().map(|m| match m { M::Full(x) => x, M::Old(p) => SmartMapping::new(p) }).collect())
}

impl SmartControl {
    /// La mappatura in cima (dai campi del controllo).
    pub fn primary(&self) -> Option<SmartMapping> {
        let target = self.target?;
        let curve = if self.curve.is_empty() { match self.scaling { 2 => preset_curve(1), 3 => preset_curve(2), _ => Vec::new() } } else { self.curve.clone() };
        Some(SmartMapping { target, min: self.min, max: self.max, invert: self.invert, curve })
    }

    /// Tutte le mappature, in ordine (la prima determina il valore del controllo).
    pub fn mappings(&self) -> Vec<SmartMapping> {
        self.primary().into_iter().chain(self.more.iter().cloned()).collect()
    }

    /// Riscrive le mappature (la prima va nei campi del controllo).
    pub fn set_mappings(&mut self, v: Vec<SmartMapping>) {
        let mut it = v.into_iter();
        match it.next() {
            Some(m) => {
                self.target = Some(m.target);
                self.min = m.min;
                self.max = m.max;
                self.invert = m.invert;
                self.curve = m.curve;
                self.scaling = 0;
            }
            None => self.target = None,
        }
        self.more = it.collect();
    }
}

fn one() -> f32 {
    1.0
}

fn is_false(b: &bool) -> bool { !*b }
fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

/// Layout delle Smart Controls (disposizione delle 8 manopole).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum SmartLayout {
    /// 4 colonne × 2 righe (default, come in Logic).
    #[default]
    Grid4x2,
    /// 2 colonne × 4 righe.
    Grid2x4,
    /// 8 in fila orizzontale.
    Row8,
    /// 8 in colonna verticale.
    Col8,
}

impl SmartLayout {
    pub const ALL: [SmartLayout; 4] = [SmartLayout::Grid4x2, SmartLayout::Grid2x4, SmartLayout::Row8, SmartLayout::Col8];
    pub fn label(self) -> &'static str {
        match self {
            SmartLayout::Grid4x2 => "4 × 2",
            SmartLayout::Grid2x4 => "2 × 4",
            SmartLayout::Row8 => tx("8 in fila", "8 in row"),
            SmartLayout::Col8 => tx("8 in colonna", "8 in column"),
        }
    }
    pub fn cols(self) -> usize {
        match self {
            SmartLayout::Grid4x2 => 4,
            SmartLayout::Grid2x4 => 2,
            SmartLayout::Row8 => 8,
            SmartLayout::Col8 => 1,
        }
    }
}

/// Preset salvato delle Smart Controls di una traccia.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SmartPreset {
    pub name: String,
    pub controls: Vec<SmartControl>,
    pub layout: SmartLayout,
}

// ------------------------------------------------------------------ formato d'ingresso del channel strip

/// Formato d'ingresso del canale (pulsante Format del channel strip di Logic).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum InputFormat {
    /// Mono (un canale).
    #[default]
    Mono,
    /// Stereo (due canali).
    Stereo,
    /// Sinistra di un ingresso stereo.
    Left,
    /// Destra di un ingresso stereo.
    Right,
    /// Surround (formato surround del progetto).
    Surround,
}

impl InputFormat {
    pub const ALL: [InputFormat; 4] = [InputFormat::Mono, InputFormat::Stereo, InputFormat::Left, InputFormat::Right];
    pub fn label(self) -> &'static str {
        match self {
            InputFormat::Mono => tx("Mono", "Mono"),
            InputFormat::Stereo => tx("Stereo", "Stereo"),
            InputFormat::Left => tx("Sinistra", "Left"),
            InputFormat::Right => tx("Destra", "Right"),
            InputFormat::Surround => tx("Surround", "Surround"),
        }
    }
}

// ------------------------------------------------------------------ impostazioni channel strip (.cst)

/// Impostazione salvata di un channel strip (.cst): strumento, effetti, mandate.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChannelStripSetting {
    pub name: String,
    /// Categoria: "Dynamics", "Effects", "Utility", "Vocal Tools", "Guitar", "Custom"…
    #[serde(default)]
    pub category: String,
    /// Strumento (solo per tracce strumento).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instrument: Option<crate::model::Instrument>,
    /// Effetti in insert.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inserts: Vec<crate::model::PluginRef>,
    /// Mandate.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sends: Vec<BusSend>,
    /// EQ e compressore interni.
    #[serde(default)]
    pub fx: crate::model::FxSettings,
    /// Effetti MIDI (tracce strumento).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub midi_fx: Vec<MidiFx>,
    /// Formato d'ingresso del canale.
    #[serde(default)]
    pub input_format: InputFormat,
    /// Effetti di Sonora negli slot (come gli insert di Logic).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sfx: Vec<crate::audiofx::AudioFx>,
    /// Formato degli slot (Dual mono).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sfx_dual: Vec<bool>,
}

impl ChannelStripSetting {
    /// Cattura le impostazioni attuali di una traccia.
    pub fn from_track(name: &str, t: &crate::model::Track) -> ChannelStripSetting {
        ChannelStripSetting {
            name: name.to_string(),
            category: String::new(),
            instrument: if t.is_audio() { None } else { Some(t.instrument.clone()) },
            inserts: t.inserts.clone(),
            sends: t.sends.clone(),
            fx: t.fx.clone(),
            midi_fx: t.midi_fx.clone(),
            input_format: t.input_format,
            sfx: t.sfx.clone(),
            sfx_dual: t.sfx_dual.clone(),
        }
    }

    /// Applica le impostazioni a una traccia (sovrascrive strumento, effetti, mandate).
    pub fn apply_to(&self, t: &mut crate::model::Track) {
        if let Some(inst) = &self.instrument {
            if !t.is_audio() {
                t.instrument = inst.clone();
            }
        }
        t.inserts = self.inserts.clone();
        t.sends = self.sends.clone();
        t.fx = self.fx.clone();
        t.midi_fx = self.midi_fx.clone();
        t.input_format = self.input_format;
        t.sfx = self.sfx.clone();
        t.sfx_dual = self.sfx_dual.clone();
    }
}

// ------------------------------------------------------------------ I/O Labels

/// Etichette personalizzate per gli ingressi e le uscite audio (finestra I/O Labels di Logic).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct IoLabels {
    /// Etichette degli ingressi (indice → nome).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<(u8, String)>,
    /// Etichette delle uscite (indice → nome).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<(u8, String)>,
    /// Etichette dei bus (indice → nome).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buses: Vec<(u8, String)>,
}

/// Etichette I/O del progetto aperto, lette dai nomi di ingressi, uscite e bus.
static IO_LABELS: std::sync::RwLock<Option<IoLabels>> = std::sync::RwLock::new(None);

/// Imposta le etichette I/O usate dai nomi (chiamata dall'interfaccia quando cambiano).
pub fn set_io_labels(l: &IoLabels) {
    if let Ok(mut g) = IO_LABELS.write() {
        if g.as_ref() != Some(l) {
            *g = Some(l.clone());
        }
    }
}

fn with_labels<R>(f: impl FnOnce(&IoLabels) -> Option<R>) -> Option<R> {
    IO_LABELS.read().ok().and_then(|g| g.as_ref().and_then(f))
}

/// Nome dell'ingresso `i` (0 = Ingresso 1): l'etichetta utente se c'è.
pub fn input_label_of(i: u8) -> Option<String> {
    with_labels(|l| l.input_name(i).map(str::to_string))
}

/// Nome del bus `b` (0 = Bus 1): l'etichetta utente se c'è, altrimenti "Bus N".
pub fn bus_label(b: u8) -> String {
    with_labels(|l| l.bus_name(b).map(str::to_string)).unwrap_or_else(|| format!("Bus {}", b as u32 + 1))
}

/// Nome della coppia di uscite che parte da `i` (0 = Uscita 1-2), se etichettata.
pub fn output_label_of(i: u8) -> Option<String> {
    with_labels(|l| match (l.output_name(i), l.output_name(i + 1)) {
        (Some(a), Some(b)) if a != b => Some(format!("{a}/{b}")),
        (Some(a), _) | (None, Some(a)) => Some(a.to_string()),
        _ => None,
    })
}

impl IoLabels {
    pub fn input_name(&self, i: u8) -> Option<&str> {
        self.inputs.iter().find(|(k, _)| *k == i).map(|(_, n)| n.as_str())
    }
    pub fn output_name(&self, i: u8) -> Option<&str> {
        self.outputs.iter().find(|(k, _)| *k == i).map(|(_, n)| n.as_str())
    }
    pub fn bus_name(&self, i: u8) -> Option<&str> {
        self.buses.iter().find(|(k, _)| *k == i).map(|(_, n)| n.as_str())
    }
}

// ------------------------------------------------------------------ effetti MIDI

/// Modo dell'arpeggiatore (ordine delle note).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ArpMode {
    #[default]
    Up,
    Down,
    UpDown,
    OutsideIn,
    Random,
    AsPlayed,
}

impl ArpMode {
    pub const ALL: [ArpMode; 6] = [ArpMode::Up, ArpMode::Down, ArpMode::UpDown, ArpMode::OutsideIn, ArpMode::Random, ArpMode::AsPlayed];
    pub fn label(self) -> &'static str {
        match self {
            ArpMode::Up => tx("Su", "Up"),
            ArpMode::Down => tx("Giù", "Down"),
            ArpMode::UpDown => tx("Su e giù", "Up/Down"),
            ArpMode::OutsideIn => tx("Dall'esterno", "Outside In"),
            ArpMode::Random => tx("Casuale", "Random"),
            ArpMode::AsPlayed => tx("Come suonate", "As Played"),
        }
    }
}

/// Divisione ritmica in tick: quarti, ottavi, sedicesimi e trentaduesimi, con
/// terzine (T) e puntati (D). Usata da arpeggiatore, Note Repeater e modulo LFO.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ArpRate {
    Q4,
    Q4T,
    Q4D,
    Q8,
    Q8T,
    Q8D,
    #[default]
    Q16,
    Q16T,
    Q16D,
    Q32,
    Q32T,
    Q32D,
    Q64,
    Q64T,
    Q64D,
    Q128,
    Q128T,
    Q128D,
}

impl ArpRate {
    /// Divisioni del Rate dell'Arpeggiator (1/4 … 1/128 con terzine e puntate, s4_155).
    pub const ARP: [ArpRate; 18] = [
        ArpRate::Q4, ArpRate::Q4T, ArpRate::Q4D, ArpRate::Q8, ArpRate::Q8T, ArpRate::Q8D,
        ArpRate::Q16, ArpRate::Q16T, ArpRate::Q16D, ArpRate::Q32, ArpRate::Q32T, ArpRate::Q32D,
        ArpRate::Q64, ArpRate::Q64T, ArpRate::Q64D, ArpRate::Q128, ArpRate::Q128T, ArpRate::Q128D,
    ];
    pub const ALL: [ArpRate; 12] = [
        ArpRate::Q4,
        ArpRate::Q4T,
        ArpRate::Q4D,
        ArpRate::Q8,
        ArpRate::Q8T,
        ArpRate::Q8D,
        ArpRate::Q16,
        ArpRate::Q16T,
        ArpRate::Q16D,
        ArpRate::Q32,
        ArpRate::Q32T,
        ArpRate::Q32D,
    ];
    /// Durata in tick (PPQ = 960).
    pub fn ticks(self) -> u64 {
        use crate::model::PPQ;
        match self {
            ArpRate::Q4 => PPQ,
            ArpRate::Q4T => PPQ * 2 / 3,
            ArpRate::Q4D => PPQ * 3 / 2,
            ArpRate::Q8 => PPQ / 2,
            ArpRate::Q8T => PPQ / 3,
            ArpRate::Q8D => PPQ * 3 / 4,
            ArpRate::Q16 => PPQ / 4,
            ArpRate::Q16T => PPQ / 6,
            ArpRate::Q16D => PPQ * 3 / 8,
            ArpRate::Q32 => PPQ / 8,
            ArpRate::Q32T => PPQ / 12,
            ArpRate::Q32D => PPQ * 3 / 16,
            ArpRate::Q64 => PPQ / 16,
            ArpRate::Q64T => PPQ / 24,
            ArpRate::Q64D => PPQ * 3 / 32,
            ArpRate::Q128 => PPQ / 32,
            ArpRate::Q128T => PPQ / 48,
            ArpRate::Q128D => PPQ * 3 / 64,
        }
    }
    /// Frequenza in Hz a un tempo dato (per gli LFO non sincronizzati).
    pub fn hz(self, bpm: f64) -> f32 {
        let beats = self.ticks() as f64 / crate::model::PPQ as f64;
        if beats <= 0.0 {
            return 1.0;
        }
        (bpm / 60.0 / beats) as f32
    }
    pub fn label(self) -> &'static str {
        match self {
            ArpRate::Q4 => "1/4",
            ArpRate::Q4T => "1/4T",
            ArpRate::Q4D => "1/4D",
            ArpRate::Q8 => "1/8",
            ArpRate::Q8T => "1/8T",
            ArpRate::Q8D => "1/8D",
            ArpRate::Q16 => "1/16",
            ArpRate::Q16T => "1/16T",
            ArpRate::Q16D => "1/16D",
            ArpRate::Q32 => "1/32",
            ArpRate::Q32T => "1/32T",
            ArpRate::Q32D => "1/32D",
            ArpRate::Q64 => "1/64",
            ArpRate::Q64T => "1/64T",
            ArpRate::Q64D => "1/64D",
            ArpRate::Q128 => "1/128",
            ArpRate::Q128T => "1/128T",
            ArpRate::Q128D => "1/128D",
        }
    }
}

/// Modalità del latch dell'arpeggiatore.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum LatchMode {
    #[default]
    Reset,
    Transpose,
    GatedTranspose,
    Add,
    AddTemporarily,
    Through,
}

impl LatchMode {
    pub const ALL: [LatchMode; 6] = [
        LatchMode::Reset,
        LatchMode::Transpose,
        LatchMode::GatedTranspose,
        LatchMode::Add,
        LatchMode::AddTemporarily,
        LatchMode::Through,
    ];
    pub fn label(self) -> &'static str {
        match self {
            LatchMode::Reset => tx("Azzera", "Reset"),
            LatchMode::Transpose => tx("Trasponi", "Transpose"),
            LatchMode::GatedTranspose => tx("Trasponi a gate", "Gated Transpose"),
            LatchMode::Add => tx("Aggiungi", "Add"),
            LatchMode::AddTemporarily => tx("Aggiungi temporaneo", "Add Temporarily"),
            LatchMode::Through => tx("Passa", "Through"),
        }
    }
}

/// Modalità dell'intervallo di ottave dell'arpeggiatore.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ArpOctaveMode {
    #[default]
    Range,
    Inversions,
}

impl ArpOctaveMode {
    pub const ALL: [ArpOctaveMode; 2] = [ArpOctaveMode::Range, ArpOctaveMode::Inversions];
    pub fn label(self) -> &'static str {
        match self {
            ArpOctaveMode::Range => tx("Intervallo", "Range"),
            ArpOctaveMode::Inversions => tx("Inversioni", "Inversions"),
        }
    }
}

/// Snap del primo evento in ingresso (quantizza l'avvio dell'arpeggio).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ArpSnap {
    #[default]
    LinkRate,
    Off,
    Q4,
    Q8,
    Q16,
    Q32,
}

impl ArpSnap {
    pub const ALL: [ArpSnap; 6] = [ArpSnap::LinkRate, ArpSnap::Off, ArpSnap::Q4, ArpSnap::Q8, ArpSnap::Q16, ArpSnap::Q32];
    pub fn label(self) -> &'static str {
        match self {
            ArpSnap::LinkRate => tx("Collega al rate", "Link to Rate"),
            ArpSnap::Off => tx("Spento", "Off"),
            ArpSnap::Q4 => "1/4",
            ArpSnap::Q8 => "1/8",
            ArpSnap::Q16 => "1/16",
            ArpSnap::Q32 => "1/32",
        }
    }
    /// Durata dello snap in tick (0 = nessuno snap).
    pub fn ticks(self, rate: ArpRate) -> u64 {
        match self {
            ArpSnap::LinkRate => rate.ticks(),
            ArpSnap::Off => 0,
            ArpSnap::Q4 => ArpRate::Q4.ticks(),
            ArpSnap::Q8 => ArpRate::Q8.ticks(),
            ArpSnap::Q16 => ArpRate::Q16.ticks(),
            ArpSnap::Q32 => ArpRate::Q32.ticks(),
        }
    }
}

/// Modalità della manopola Crescendo/Random (velocity).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum CrescMode {
    #[default]
    Crescendo,
    Random,
}

impl CrescMode {
    pub const ALL: [CrescMode; 2] = [CrescMode::Crescendo, CrescMode::Random];
    pub fn label(self) -> &'static str {
        match self {
            CrescMode::Crescendo => "Crescendo",
            CrescMode::Random => tx("Casuale", "Random"),
        }
    }
}

/// Lunghezza del ciclo dell'arpeggiatore.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ArpCycle {
    #[default]
    ByGrid,
    Notes(u8),
    AsPlayed,
}

impl ArpCycle {
    pub fn label(self) -> String {
        match self {
            ArpCycle::ByGrid => tx("Come griglia", "By Grid").into(),
            ArpCycle::Notes(n) => n.to_string(),
            ArpCycle::AsPlayed => tx("Come suonate", "As Played").into(),
        }
    }
}

/// Nomi delle scale dell'arpeggiatore (17 voci, dalla cromatica).
pub const ARP_SCALE_NAMES: [&str; 17] = [
    "Cromatica",
    "Maggiore",
    "Pent. maggiore",
    "Blues maggiore",
    "Lidia",
    "Misolidia",
    "Klezmer",
    "Pent. minore",
    "Blues minore",
    "Giapponese",
    "Minore naturale",
    "Minore armonica",
    "Minore melodica",
    "Dorica",
    "Frigia",
    "Locria",
    "Sud-est asiatica",
];

/// Maschere delle scale dell'arpeggiatore (semitone 0 = fondamentale).
pub const ARP_SCALE_MASKS: [[bool; 12]; 17] = [
    [true; 12],
    [true, false, true, false, true, true, false, true, false, true, false, true],
    [true, false, true, false, true, false, false, true, false, true, false, false],
    [true, false, true, true, false, true, false, true, false, false, true, false],
    [true, false, true, false, true, false, true, true, false, true, false, true],
    [true, false, true, false, true, false, true, true, false, true, false, false],
    [true, false, true, true, false, false, true, true, false, true, false, false],
    [true, false, false, true, false, true, false, true, false, false, true, false],
    [true, false, false, true, false, true, true, true, false, false, true, false],
    [true, true, false, false, true, true, false, true, false, false, false, false],
    [true, false, true, true, false, true, false, true, true, false, true, false],
    [true, false, true, true, false, true, false, true, true, true, false, true],
    [true, false, true, true, false, true, false, true, true, false, true, true],
    [true, false, true, true, false, true, false, true, false, true, false, true],
    [true, true, false, true, false, true, false, true, true, false, true, false],
    [true, true, false, true, false, true, true, false, true, false, true, false],
    [true, false, true, false, true, false, true, true, false, true, false, true],
];

/// Destinazione di un controller MIDI dell'arpeggiatore (scheda CONTROLLER).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ArpDest {
    #[default]
    None,
    Latch,
    NoteLength,
    NoteLengthRandom,
    VelocityRange,
    VelocityBase,
    Crescendo,
}

impl ArpDest {
    pub const ALL: [ArpDest; 7] = [
        ArpDest::None,
        ArpDest::Latch,
        ArpDest::NoteLength,
        ArpDest::NoteLengthRandom,
        ArpDest::VelocityRange,
        ArpDest::VelocityBase,
        ArpDest::Crescendo,
    ];
    /// Nomi in inglese anche in italiano, come nella finestra di Logic.
    pub fn label(self) -> &'static str {
        match self {
            ArpDest::None => "None",
            ArpDest::Latch => "Latch",
            ArpDest::NoteLength => "Note Length",
            ArpDest::NoteLengthRandom => "Note Length Random",
            ArpDest::VelocityRange => "Velocity Range",
            ArpDest::VelocityBase => "Velocity Base",
            ArpDest::Crescendo => "(De-)Crescendo",
        }
    }
}

/// Assegnazione controller MIDI → parametro dell'arpeggiatore (`cc` = None: Off).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArpCtl {
    pub cc: Option<u8>,
    pub dest: ArpDest,
}

fn arp_ctl_default() -> [ArpCtl; 4] {
    [ArpCtl { cc: Some(64), dest: ArpDest::Latch }, ArpCtl::default(), ArpCtl::default(), ArpCtl::default()]
}

fn arp_grid_len_default() -> u8 {
    16
}

/// Un passo della griglia dell'arpeggiatore (16 passi).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct ArpStep {
    /// Passo attivo.
    pub on: bool,
    /// Velocity in percento di quella suonata.
    pub velocity: u8,
    /// Lunghezza in percento del passo.
    pub length: u8,
    /// Pausa.
    pub rest: bool,
    /// Legatura con il passo successivo.
    pub tie: bool,
    /// Accordo: suona tutte le note tenute sul passo.
    pub chord: bool,
}

impl Default for ArpStep {
    fn default() -> Self {
        ArpStep { on: true, velocity: 100, length: 100, rest: false, tie: false, chord: false }
    }
}

/// Parametri dell'arpeggiatore.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ArpeggiatorParams {
    pub play: bool,
    pub latch: bool,
    pub latch_mode: LatchMode,
    pub rate: ArpRate,
    pub direction: ArpMode,
    /// Blocca la direzione: le note nuove non riordinano il pattern.
    pub direction_lock: bool,
    /// Variazione del pattern (1–4).
    pub variation: u8,
    pub octave_mode: ArpOctaveMode,
    /// Intervallo di ottave (1–4) in modalità Range.
    pub octaves: u8,
    /// Inversioni (1–4) in modalità Inversions.
    pub inversions: u8,
    /// Griglia a 16 passi attiva.
    pub grid_on: bool,
    pub steps: [ArpStep; 16],
    /// Crescendo: differenza di velocity fra primo e ultimo passo.
    pub crescendo: f32,
    /// Lunghezza delle note in percento del passo.
    pub note_length: f32,
    /// Velocity in percento di quella suonata.
    pub velocity: f32,
    /// Cattura silenziosa: le note suonate non passano allo strumento.
    pub silent_capture: bool,
    pub split_on: bool,
    /// Nota di split per latch e controllo remoto.
    pub split_note: u8,
    /// Variazione casuale della lunghezza delle note (0–100 %).
    pub random_len: f32,
    /// Velocity minima usata per crescendo/casuale (1–127).
    pub velocity_base: u8,
    /// Modalità Crescendo/Casuale della manopola `crescendo`.
    pub cresc_mode: CrescMode,
    /// Swing (0–100 %).
    pub swing: f32,
    /// Lunghezza del ciclo.
    pub cycle: ArpCycle,
    /// Snap dell'avvio.
    pub input_snap: ArpSnap,
    /// Fondamentale della scala (0 = C).
    pub scale_root: u8,
    /// Scala (indice in `ARP_SCALE_NAMES`).
    pub scale: u8,
    /// Split della tastiera in zone (remota / arpeggio / passante).
    pub key_split: bool,
    pub remote_lo: u8,
    pub remote_hi: u8,
    pub arp_lo: u8,
    pub arp_hi: u8,
    /// Lunghezza della griglia in passi (1–16, barra «Cycle length» della griglia).
    #[serde(default = "arp_grid_len_default")]
    pub grid_len: u8,
    /// Scheda CONTROLLER: quattro coppie controller MIDI → destinazione.
    #[serde(default = "arp_ctl_default")]
    pub ctl: [ArpCtl; 4],
    /// Contatore del pulsante Clear: ogni incremento svuota la memoria del latch.
    #[serde(skip)]
    pub clear_n: u32,
    /// Contatore del pulsante Delete Last: ogni incremento toglie l'ultima nota aggiunta.
    #[serde(skip)]
    pub delete_last_n: u32,
}

impl Default for ArpeggiatorParams {
    fn default() -> Self {
        ArpeggiatorParams {
            play: true,
            latch: false,
            latch_mode: LatchMode::Transpose,
            rate: ArpRate::Q16,
            direction: ArpMode::Up,
            direction_lock: false,
            variation: 1,
            octave_mode: ArpOctaveMode::Range,
            octaves: 1,
            inversions: 1,
            grid_on: false,
            steps: [ArpStep::default(); 16],
            crescendo: 0.0,
            note_length: 90.0,
            velocity: 100.0,
            silent_capture: false,
            split_on: false,
            split_note: 60,
            random_len: 0.0,
            velocity_base: 80,
            cresc_mode: CrescMode::Random,
            swing: 0.0,
            cycle: ArpCycle::AsPlayed,
            input_snap: ArpSnap::LinkRate,
            scale_root: 0,
            scale: 0,
            key_split: false,
            remote_lo: 108,
            remote_hi: 127,
            arp_lo: 0,
            arp_hi: 107,
            grid_len: 16,
            ctl: arp_ctl_default(),
            clear_n: 0,
            delete_last_n: 0,
        }
    }
}

impl ArpeggiatorParams {
    /// Maschera della scala scelta, trasposta sulla fondamentale.
    pub fn scale_mask(&self) -> [bool; 12] {
        let base = ARP_SCALE_MASKS[(self.scale as usize).min(ARP_SCALE_MASKS.len() - 1)];
        let root = (self.scale_root % 12) as usize;
        let mut out = [false; 12];
        for i in 0..12 {
            out[(i + root) % 12] = base[i];
        }
        out
    }
    /// Corregge un'altezza alla nota più vicina della scala scelta.
    pub fn snap_to_scale(&self, pitch: u8) -> u8 {
        if self.scale == 0 {
            return pitch;
        }
        let mask = self.scale_mask();
        let pc = (pitch % 12) as usize;
        if mask[pc] {
            return pitch;
        }
        for d in 1..=6 {
            let lo = (pc + 12 - d) % 12;
            let hi = (pc + d) % 12;
            if mask[hi] {
                return ((pitch as i16 + d as i16).clamp(0, 127)) as u8;
            }
            if mask[lo] {
                return ((pitch as i16 - d as i16).clamp(0, 127)) as u8;
            }
        }
        pitch
    }
}

/// Modalità del Chord Trigger.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum CtMode {
    #[default]
    Single,
    Multi,
}

impl CtMode {
    pub const ALL: [CtMode; 2] = [CtMode::Single, CtMode::Multi];
    pub fn label(self) -> &'static str {
        match self {
            CtMode::Single => tx("Singolo", "Single"),
            CtMode::Multi => tx("Multiplo", "Multi"),
        }
    }
}

/// Parametri del Chord Trigger (memorizzatore di accordi).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChordTriggerParams {
    pub mode: CtMode,
    pub range_lo: u8,
    pub range_hi: u8,
    /// Trasposizione dell'intera mappa di accordi.
    pub transpose: i8,
    /// Apprendimento: la prossima nota premuta assegna l'accordo.
    pub learn: bool,
    /// Accordo della modalità Single (intervalli rispetto alla nota trigger).
    pub single: Vec<i8>,
    /// Accordi della modalità Multi: coppie (nota trigger, intervalli).
    pub chords: Vec<(u8, Vec<i8>)>,
}

impl Default for ChordTriggerParams {
    fn default() -> Self {
        ChordTriggerParams {
            mode: CtMode::Single,
            range_lo: 0,
            range_hi: 127,
            transpose: 0,
            learn: false,
            single: vec![0, 4, 7],
            chords: Vec::new(),
        }
    }
}

impl ChordTriggerParams {
    /// Accordo assegnato a una nota (modalità Multi), se presente.
    pub fn chord_for(&self, pitch: u8) -> Option<&Vec<i8>> {
        self.chords.iter().find(|(k, _)| *k == pitch).map(|(_, v)| v)
    }
    /// Accordo del trigger: applica la trasposizione dell'intero blocco.
    pub fn chord_at(&self, pitch: u8) -> Option<Vec<i8>> {
        match self.mode {
            CtMode::Single => {
                // L'accordo è relativo al tasto suonato: ogni tasto lo traspone
                // mantenendo la stessa forma (come la modalità Single di Logic).
                Some(self.single.clone())
            }
            CtMode::Multi => self.chord_for(pitch).map(|v| v.clone()),
        }
    }
}

/// Forma d'onda del modulo LFO.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ModWave {
    #[default]
    Triangle,
    Sine,
    Square,
    Random,
}

impl ModWave {
    pub const ALL: [ModWave; 4] = [ModWave::Triangle, ModWave::Sine, ModWave::Square, ModWave::Random];
    pub fn label(self) -> &'static str {
        match self {
            ModWave::Triangle => tx("Triangolo", "Triangle"),
            ModWave::Sine => tx("Seno", "Sine"),
            ModWave::Square => tx("Quadra", "Square"),
            ModWave::Random => tx("Casuale", "Random"),
        }
    }
}

/// Innesco del modulo LFO o dell'inviluppo.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ModTrigger {
    #[default]
    Free,
    Single,
    Multi,
}

impl ModTrigger {
    pub const ALL: [ModTrigger; 3] = [ModTrigger::Free, ModTrigger::Single, ModTrigger::Multi];
    pub fn label(self) -> &'static str {
        match self {
            ModTrigger::Free => tx("Libero", "Free"),
            ModTrigger::Single => tx("Singolo", "Single"),
            ModTrigger::Multi => tx("Multiplo", "Multi"),
        }
    }
}

/// Innesco dell'inviluppo del Modulator (dal manuale: LFO, Singolo, Multiplo).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum EnvTrigger {
    #[default]
    Single,
    Lfo,
    Multi,
}

impl EnvTrigger {
    pub const ALL: [EnvTrigger; 3] = [EnvTrigger::Single, EnvTrigger::Lfo, EnvTrigger::Multi];
    pub fn label(self) -> &'static str {
        match self {
            EnvTrigger::Single => tx("Singolo", "Single"),
            EnvTrigger::Lfo => "LFO",
            EnvTrigger::Multi => tx("Multiplo", "Multi"),
        }
    }
}

/// Destinazione di un'uscita del modulatore.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ModOut {
    #[default]
    Cc,
    Aftertouch,
    PitchBend,
}

impl ModOut {
    pub const ALL: [ModOut; 3] = [ModOut::Cc, ModOut::Aftertouch, ModOut::PitchBend];
    pub fn label(self) -> &'static str {
        match self {
            ModOut::Cc => tx("Controllore", "Controller"),
            ModOut::Aftertouch => "Aftertouch",
            ModOut::PitchBend => "Pitch Bend",
        }
    }
}

/// LFO del Modulator.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModulatorLfo {
    pub on: bool,
    pub wave: ModWave,
    /// Simmetria: deforma l'onda (0 = simmetrica).
    pub symmetry: f32,
    pub trigger: ModTrigger,
    /// Fase iniziale in percento del periodo.
    pub phase: f32,
    /// Somiglianza fra valori casuali consecutivi (0–100 %, onda casuale).
    pub similarity: f32,
    /// Modulazione della velocità dell'LFO da parte dell'inviluppo (percento).
    pub env_to_rate: f32,
    /// Modulazione dell'ampiezza dell'LFO da parte dell'inviluppo (percento).
    pub env_to_amp: f32,
    pub sync: bool,
    pub hz: f32,
    pub div: ArpRate,
    /// Lisciatura dell'uscita (passo del campionamento e tenuta).
    pub smoothing: f32,
    pub target: ModOut,
    pub cc: u8,
    /// Quantizzazione dell'uscita in passi (1 = nessuna).
    pub step: u8,
    /// Livello di uscita in percento.
    pub level: f32,
    /// Offset dell'uscita in percento.
    pub offset: f32,
    pub channel: u8,
}

impl Default for ModulatorLfo {
    fn default() -> Self {
        ModulatorLfo {
            on: true,
            wave: ModWave::Triangle,
            symmetry: 0.0,
            trigger: ModTrigger::Free,
            phase: 0.0,
            similarity: 0.0,
            env_to_rate: 0.0,
            env_to_amp: 0.0,
            sync: true,
            hz: 1.0,
            div: ArpRate::Q8,
            smoothing: 0.0,
            target: ModOut::Cc,
            cc: 1,
            step: 1,
            level: 50.0,
            offset: 0.0,
            channel: 0,
        }
    }
}

/// Inviluppo D/A/H/R del Modulator.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModulatorEnv {
    pub on: bool,
    pub trigger: EnvTrigger,
    pub delay: f32,
    pub attack: f32,
    /// Tempo e livello di tenuta (un solo controllo, come in Logic).
    pub hold: f32,
    pub release: f32,
    pub step: u8,
    pub target: ModOut,
    pub cc: u8,
    pub level: f32,
    pub offset: f32,
    pub channel: u8,
}

impl Default for ModulatorEnv {
    fn default() -> Self {
        ModulatorEnv {
            on: false,
            trigger: EnvTrigger::Single,
            delay: 0.0,
            attack: 10.0,
            hold: 50.0,
            release: 30.0,
            step: 1,
            target: ModOut::Cc,
            cc: 11,
            level: 100.0,
            offset: 0.0,
            channel: 0,
        }
    }
}

/// Parametri del Modulator (LFO + inviluppo).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModulatorParams {
    pub lfo: ModulatorLfo,
    pub env: ModulatorEnv,
}

impl Default for ModulatorParams {
    fn default() -> Self {
        ModulatorParams { lfo: ModulatorLfo::default(), env: ModulatorEnv::default() }
    }
}

/// Tipo di evento MIDI per il Modifier e il Randomizer.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ModEvent {
    #[default]
    Off,
    Note,
    Cc,
    Aftertouch,
    PolyAftertouch,
    PitchBend,
    Program,
}

impl ModEvent {
    /// Tipi riassegnabili dal Modifier (senza «Spento»).
    pub const ALL: [ModEvent; 7] = [
        ModEvent::Off,
        ModEvent::Note,
        ModEvent::Cc,
        ModEvent::Aftertouch,
        ModEvent::PolyAftertouch,
        ModEvent::PitchBend,
        ModEvent::Program,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ModEvent::Off => tx("Spento", "Off"),
            ModEvent::Note => tx("Nota", "Note"),
            ModEvent::Cc => tx("Controllore", "Controller"),
            ModEvent::Aftertouch => "Aftertouch",
            ModEvent::PolyAftertouch => tx("Aftertouch polifonico", "Poly Pressure"),
            ModEvent::PitchBend => "Pitch Bend",
            ModEvent::Program => "Program Change",
        }
    }
    /// Valore medio dell'evento (per il confronto con gli intervalli).
    pub fn value_of(self, m: &crate::plugin::MidiMsg) -> Option<i16> {
        use crate::plugin::MidiMsg as M;
        match (self, m) {
            (ModEvent::Note, M::NoteOn { pitch, .. }) | (ModEvent::Note, M::NoteOff { pitch, .. }) => Some(*pitch as i16),
            (ModEvent::Cc, M::Cc { value, .. }) => Some(*value as i16),
            (ModEvent::Aftertouch, M::Aftertouch(v)) => Some(*v as i16),
            (ModEvent::PolyAftertouch, M::PolyAftertouch { value, .. }) => Some(*value as i16),
            (ModEvent::PitchBend, M::PitchBend(v)) => Some((*v >> 7) as i16),
            (ModEvent::Program, M::Program(v)) => Some(*v as i16),
            _ => None,
        }
    }
    /// Il numero (CC, nota polifonica) coincide?
    pub fn matches_num(self, m: &crate::plugin::MidiMsg, num: u8) -> bool {
        use crate::plugin::MidiMsg as M;
        match (self, m) {
            (ModEvent::Cc, M::Cc { cc, .. }) => *cc == num,
            (ModEvent::PolyAftertouch, M::PolyAftertouch { pitch, .. }) => *pitch == num,
            _ => true,
        }
    }
}

/// Parametri del Modifier (riassegnazione di un evento).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModifierParams {
    /// L'evento in ingresso passa all'uscita oltre alla riassegnazione.
    pub input_thru: bool,
    pub input: ModEvent,
    pub input_num: u8,
    /// «Spento» filtra l'evento.
    pub output: ModEvent,
    pub output_num: u8,
    /// Scala dell'uscita in percento (0–200).
    pub scale: f32,
    /// Offset dell'uscita (−127–127).
    pub add: i32,
}

impl Default for ModifierParams {
    fn default() -> Self {
        ModifierParams { input_thru: false, input: ModEvent::Cc, input_num: 1, output: ModEvent::Cc, output_num: 74, scale: 100.0, add: 0 }
    }
}

/// Parametri del Note Repeater.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct NoteRepeaterParams {
    /// Le note in ingresso passano all'uscita oltre alle ripetizioni.
    pub input_thru: bool,
    pub sync: bool,
    pub delay_ms: f32,
    pub div: ArpRate,
    pub repeats: u8,
    /// Trasposizione a ogni ripetizione.
    pub transpose: i8,
    /// Scala della velocity a ogni ripetizione (0–200 %).
    pub vel_ramp: f32,
    pub range_lo: u8,
    pub range_hi: u8,
}

impl Default for NoteRepeaterParams {
    fn default() -> Self {
        NoteRepeaterParams { input_thru: true, sync: true, delay_ms: 250.0, div: ArpRate::Q8, repeats: 3, transpose: 0, vel_ramp: 70.0, range_lo: 1, range_hi: 127 }
    }
}

/// Tipo di evento casualizzato dal Randomizer.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum RandEvent {
    #[default]
    NotePitch,
    NoteVelocity,
    Cc,
    Aftertouch,
    PolyAftertouch,
    PitchBend,
}

impl RandEvent {
    pub const ALL: [RandEvent; 6] = [
        RandEvent::NotePitch,
        RandEvent::NoteVelocity,
        RandEvent::Cc,
        RandEvent::Aftertouch,
        RandEvent::PolyAftertouch,
        RandEvent::PitchBend,
    ];
    pub fn label(self) -> &'static str {
        match self {
            RandEvent::NotePitch => tx("Altezza nota", "Note Pitch"),
            RandEvent::NoteVelocity => tx("Velocity nota", "Note Velocity"),
            RandEvent::Cc => tx("Controllore", "Controller"),
            RandEvent::Aftertouch => "Aftertouch",
            RandEvent::PolyAftertouch => tx("Aftertouch polifonico", "Poly Pressure"),
            RandEvent::PitchBend => "Pitch Bend",
        }
    }
}

/// Parametri del Randomizer.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct RandomizerParams {
    pub event: RandEvent,
    /// Intervallo di ingresso (0–127): solo i valori nell'intervallo sono processati.
    pub in_lo: u8,
    pub in_hi: u8,
    /// Intensità della casualizzazione (0–127).
    pub amount: f32,
    /// Offset applicato dopo la casualizzazione.
    pub offset: i32,
    /// Probabilità di valori bassi (0) o alti (100).
    pub weight: f32,
    pub seed: u32,
}

impl Default for RandomizerParams {
    fn default() -> Self {
        RandomizerParams { event: RandEvent::NoteVelocity, in_lo: 0, in_hi: 127, amount: 20.0, offset: 0, weight: 50.0, seed: 1 }
    }
}

/// Nomi delle scale del Transposer (l'ultima è la scala utente).
pub const SCALE_NAMES: [&str; 15] = [
    "Cromatica",
    "Maggiore",
    "Minore",
    "Armonica",
    "Melodica",
    "Pentatonica",
    "Pent. minore",
    "Blues",
    "Toni interi",
    "Diminuita",
    "Doria",
    "Frigia",
    "Lidia",
    "Misolidia",
    "Utente",
];

/// Maschere delle scale (12 gradi, 1 = incluso). L'ultima è la utente.
pub const SCALE_MASKS: [[u8; 12]; 15] = [
    [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    [1, 0, 1, 0, 1, 1, 0, 1, 0, 1, 0, 1],
    [1, 0, 1, 1, 0, 1, 0, 1, 1, 0, 1, 0],
    [1, 0, 1, 1, 0, 1, 0, 1, 0, 1, 1, 0],
    [1, 0, 1, 1, 0, 1, 0, 1, 1, 0, 1, 1],
    [1, 0, 1, 0, 1, 0, 0, 1, 0, 1, 0, 0],
    [1, 0, 0, 1, 0, 1, 0, 1, 0, 0, 1, 0],
    [1, 0, 0, 1, 0, 1, 1, 1, 0, 0, 1, 0],
    [1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0],
    [1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 0],
    [1, 0, 1, 1, 0, 1, 0, 1, 0, 1, 0, 1],
    [1, 1, 0, 1, 0, 1, 0, 1, 1, 0, 1, 0],
    [1, 0, 1, 0, 1, 0, 1, 1, 0, 1, 0, 1],
    [1, 0, 1, 0, 1, 0, 1, 1, 0, 1, 0, 0],
    [1, 0, 1, 0, 1, 1, 0, 1, 0, 1, 0, 1],
];

/// Indice della scala utente.
pub const SCALE_USER: u8 = 14;

/// Parametri del Transposer (trasposizione e correzione di scala).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct TransposerParams {
    /// Trasposizione in semitoni (−24–24).
    pub semitones: i8,
    /// Fondamentale della scala (0 = C).
    pub root: u8,
    pub scale: u8,
    /// Scala utente (12 gradi).
    pub custom: [bool; 12],
}

impl Default for TransposerParams {
    fn default() -> Self {
        TransposerParams { semitones: 0, root: 0, scale: 0, custom: [true; 12] }
    }
}

impl TransposerParams {
    /// Maschera attiva della scala scelta.
    pub fn mask(&self) -> [bool; 12] {
        if self.scale as usize == SCALE_USER as usize {
            return self.custom;
        }
        let m = SCALE_MASKS[(self.scale as usize).min(SCALE_MASKS.len() - 2)];
        let mut out = [false; 12];
        for i in 0..12 {
            out[i] = m[i] != 0;
        }
        out
    }
    /// Corregge una nota alla scala scelta (l'altezza più vicina consentita).
    pub fn correct(&self, pitch: i16) -> i16 {
        let mask = self.mask();
        if mask.iter().all(|x| *x) {
            return pitch;
        }
        let root = self.root as i16 % 12;
        for d in 0..=6i16 {
            for s in [pitch - d, pitch + d] {
                if s < 0 || s > 127 {
                    continue;
                }
                let deg = ((s - root).rem_euclid(12)) as usize;
                if mask[deg] {
                    return s;
                }
            }
        }
        pitch
    }
}

/// Modalità di elaborazione del Velocity Processor.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum VpMode {
    #[default]
    CompressExpand,
    ValueRange,
    AddScale,
}

impl VpMode {
    pub const ALL: [VpMode; 3] = [VpMode::CompressExpand, VpMode::ValueRange, VpMode::AddScale];
    pub fn label(self) -> &'static str {
        match self {
            VpMode::CompressExpand => tx("Comprimi/Espandi", "Compress/Expand"),
            VpMode::ValueRange => tx("Valore/Intervallo", "Value/Range"),
            VpMode::AddScale => tx("Aggiungi/Scala", "Add/Scale"),
        }
    }
}

/// Parametri del Velocity Processor.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct VelocityProcessorParams {
    /// Elabora la velocity delle note premute.
    pub on_note_on: bool,
    /// Elabora la velocity delle note rilasciate.
    pub on_note_off: bool,
    pub mode: VpMode,
    pub threshold: u8,
    /// Rapporto: > 1 comprime, < 1 espande (sopra la soglia).
    pub ratio: f32,
    pub makeup: i32,
    /// Auto (gain): il make-up imposta il livello massimo di riferimento.
    pub auto: bool,
    pub value: u8,
    /// Interruttore Value/Range: `false` = velocity fissa (Value), `true` = limita all'intervallo (Range).
    #[serde(default)]
    pub range_mode: bool,
    pub range_lo: u8,
    pub range_hi: u8,
    pub scale: f32,
    pub add: i32,
    pub note_lo: u8,
    pub note_hi: u8,
}

impl Default for VelocityProcessorParams {
    fn default() -> Self {
        VelocityProcessorParams {
            on_note_on: true,
            on_note_off: false,
            mode: VpMode::CompressExpand,
            threshold: 64,
            ratio: 3.0,
            makeup: 0,
            auto: false,
            value: 64,
            range_mode: false,
            range_lo: 0,
            range_hi: 127,
            scale: 100.0,
            add: 0,
            note_lo: 1,
            note_hi: 127,
        }
    }
}

/// Parametri dello Scripter (script JavaScript e valori dei parametri).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScripterParams {
    pub script: String,
    /// Valori dei parametri dichiarati dallo script (in ordine di dichiarazione).
    pub values: Vec<f32>,
}

impl Default for ScripterParams {
    fn default() -> Self {
        ScripterParams { script: default_scripter_script(), values: Vec::new() }
    }
}

/// Script di esempio dello Scripter (trasposizione di una ottava).
pub fn default_scripter_script() -> String {
    r#"/* Esempio: trasposizione di una ottava verso l'alto. */
var PluginParameters = [];

function HandleMIDI(event) {
    if (event instanceof NoteOn || event instanceof NoteOff) {
        event.pitch += 12;
    }
    event.send();
}
"#
    .to_string()
}

/// Effetto MIDI in uno slot MIDI FX (prima dello strumento, come in Logic).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum MidiFx {
    Arpeggiator(ArpeggiatorParams),
    Transposer(TransposerParams),
    ChordTrigger(ChordTriggerParams),
    VelocityProcessor(VelocityProcessorParams),
    Randomizer(RandomizerParams),
    NoteRepeater(NoteRepeaterParams),
    Modifier(ModifierParams),
    Modulator(ModulatorParams),
    Scripter(ScripterParams),
    /// Segnaposto: registra l'uscita degli effetti MIDI su una regione.
    RecordMidi,
}

impl MidiFx {
    pub fn all_defaults() -> Vec<MidiFx> {
        vec![
            MidiFx::Arpeggiator(ArpeggiatorParams::default()),
            MidiFx::ChordTrigger(ChordTriggerParams::default()),
            MidiFx::Modifier(ModifierParams::default()),
            MidiFx::Modulator(ModulatorParams::default()),
            MidiFx::NoteRepeater(NoteRepeaterParams::default()),
            MidiFx::Randomizer(RandomizerParams::default()),
            MidiFx::Scripter(ScripterParams::default()),
            MidiFx::Transposer(TransposerParams::default()),
            MidiFx::VelocityProcessor(VelocityProcessorParams::default()),
            MidiFx::RecordMidi,
        ]
    }
    pub fn name(&self) -> &'static str {
        match self {
            MidiFx::Arpeggiator(_) => "Arpeggiator",
            MidiFx::Transposer(_) => "Transposer",
            MidiFx::ChordTrigger(_) => "Chord Trigger",
            MidiFx::VelocityProcessor(_) => "Velocity Processor",
            MidiFx::Randomizer(_) => "Randomizer",
            MidiFx::NoteRepeater(_) => "Note Repeater",
            MidiFx::Modifier(_) => "Modifier",
            MidiFx::Modulator(_) => "Modulator",
            MidiFx::Scripter(_) => "Scripter",
            MidiFx::RecordMidi => "Record MIDI to Track",
        }
    }
    /// Gli effetti MIDI che elaborano gli eventi (tutti tranne il segnaposto).
    pub fn processes(&self) -> bool {
        !matches!(self, MidiFx::RecordMidi)
    }
}

/// Uscita supplementare di un plug-in strumento (multi-output): coppia stereo `pair` (1 = uscite 3-4…).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PluginOut {
    pub track: u64,
    pub pair: u8,
}

// ── Live Loops ──────────────────────────────────────────────────────────────

/// Tipo di cella della griglia Live Loops.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CellType {
    Audio,
    Midi,
    Pattern,
    Drummer,
    SessionPlayer,
}

impl CellType {
    pub const ALL: &'static [CellType] = &[
        CellType::Audio, CellType::Midi, CellType::Pattern,
        CellType::Drummer, CellType::SessionPlayer,
    ];
    pub fn label(&self) -> &'static str {
        match self {
            CellType::Audio => "Audio",
            CellType::Midi => "MIDI",
            CellType::Pattern => "Pattern",
            CellType::Drummer => "Drummer",
            CellType::SessionPlayer => "Session Player",
        }
    }
}

/// Cella della griglia Live Loops: un clip associato a una traccia e a una scena (colonna).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LiveCell {
    pub cell_type: CellType,
    pub region_id: Option<u64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub queued: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub playing: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub recording: bool,
    /// Contenuto della cella: una regione propria (MIDI, audio, Motivo o Session Player),
    /// suonata in loop quando la cella è attiva. Tick relativi all'inizio della cella.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<Box<crate::model::Region>>,
    /// Parametri della cella (inspector della cella).
    #[serde(default)]
    pub opts: CellOpts,
    /// Riprese registrate nella cella (Modalità Riprese): le precedenti, la più vecchia per prima.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<crate::model::Region>,
}

/// Parametri di una cella Live Loops, come nell'inspector della cella di Logic.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CellOpts {
    /// Modalità attivazione: 0 Avvia/Interrompi, 1 Riattiva, 2 Avvia/Interrompi momentaneo, 3 Riattiva momentaneo.
    pub trigger: u8,
    /// Riproduci da: 0 Inizio, 1 Posizione di interruzione, 2 Posizione della cella in riproduzione,
    /// 3 Posizione della testina (manuale di Logic, "Avviare e interrompere le celle").
    pub play_from: u8,
    /// Inizio quantizzazione della cella (codice di `liveloops::QUANT`, 255 = Globale).
    pub q_start: u8,
    /// Quantizza inizio loop: 0 Non attivo, 1 Attivo, 2 Attivo, mantieni inizio.
    pub q_loop_start: u8,
    /// Inizio e inizio del loop (tick dall'inizio della cella).
    pub start: u64,
    pub loop_start: u64,
    /// Lunghezza del loop e della cella (0 = lunghezza del contenuto).
    pub loop_len: u64,
    pub cell_len: u64,
    pub mute: bool,
    pub looped: bool,
    pub velocity: i32,
    pub transpose: i32,
    /// Quantizza (griglia in tick, 0 = Non attivo).
    pub quantize: u64,
    /// Registrazione: Unisci, lunghezza (0 = automatica, altrimenti battute) e azione alla fine
    /// (0 Riproduci, 1 Interrompi).
    pub rec_merge: bool,
    pub rec_len: u32,
    pub at_rec_end: u8,
    /// Velocità (Riproduzione ▸ Velocità): 0 Normale, 1 ×2, 2 ×4, -1 ÷2, -2 ÷4.
    pub speed: i8,
    /// Inverti (Riproduzione ▸ Inverti).
    pub reverse: bool,
    /// Registrazione ▸ Modalità: 0 Registrazioni (riprese, predefinita come nel menu della cella
    /// vuota di Logic), 1 Unisci, 2 Sostituisci.
    pub rec_mode: u8,
    /// Registrazione ▸ Lunghezza registrazione: 0 Automatico (misure), 1 Automatico (battiti),
    /// 2 Lunghezza cella.
    pub rec_len_mode: u8,
    /// Flex (celle audio): la cella segue il tempo del progetto. Spento, l'audio suona al tempo
    /// originale e Velocità/Inverti diventano disponibili (manuale, «ignore project tempo»).
    pub flex: bool,
    /// Estrai loop ▸ Limita i punti del loop ai tempi forti (attivo come in Logic).
    pub downbeats_only: bool,
}

impl Default for CellOpts {
    fn default() -> Self {
        CellOpts { trigger: 0, play_from: 0, q_start: 255, q_loop_start: 0, start: 0, loop_start: 0, loop_len: 0, cell_len: 0, mute: false, looped: true, velocity: 0, transpose: 0, quantize: 0, rec_merge: false, rec_len: 0, at_rec_end: 0, speed: 0, reverse: false, rec_mode: 0, rec_len_mode: 0, flex: true, downbeats_only: true }
    }
}

/// Scena (colonna) della griglia Live Loops.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LiveScene {
    pub name: String,
    /// Celle indicizzate per track id.
    #[serde(default)]
    pub cells: std::collections::BTreeMap<u64, LiveCell>,
    /// Tracce la cui cella vuota in questa scena non ferma la riproduzione
    /// (Interrompi riproduzione cella disattivato).
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub no_stop: std::collections::BTreeSet<u64>,
    /// Inizio quantizzazione della scena (255 = Globale) e modalità di attivazione del pulsante scena.
    #[serde(default = "global_q")]
    pub quantize: u8,
    #[serde(default)]
    pub trigger: u8,
}

fn global_q() -> u8 { 255 }

impl LiveScene {
    pub fn new(name: impl Into<String>) -> Self {
        LiveScene { name: name.into(), cells: Default::default(), no_stop: Default::default(), quantize: 255, trigger: 1 }
    }
}

/// Griglia completa Live Loops di un progetto.
#[derive(Clone, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct LiveGrid {
    #[serde(default)]
    pub scenes: Vec<LiveScene>,
    #[serde(default)]
    pub active_scene: usize,
    /// Inizio quantizzazione (codice: 0 = 1 battuta, vedi `liveloops::QUANT`).
    #[serde(default)]
    pub quantize: u8,
    /// Trasduttore smart (voce con spunta del menu Inizio quantizzazione): le celle attivate in
    /// ritardo partono subito alla posizione giusta.
    #[serde(default, skip_serializing_if = "is_false")]
    pub smart_pickup: bool,
    /// Valori di default delle celle per tipo (Inspector «Cella: Valori di default audio/MIDI»,
    /// manuale «Set recording defaults for cells by type»): lunghezza della cella, opzioni di
    /// registrazione e quantizzazione MIDI per le celle nuove.
    #[serde(default)]
    pub audio_defaults: CellOpts,
    #[serde(default)]
    pub midi_defaults: CellOpts,
}

impl LiveGrid {
    pub fn is_empty(&self) -> bool { self.scenes.is_empty() }

    /// Opzioni di una cella nuova su una traccia audio o di strumento: quelle di default con i
    /// valori impostati nell'Inspector (lunghezza cella, registrazione, quantizzazione).
    pub fn new_cell_opts(&self, audio: bool) -> CellOpts {
        let d = if audio { &self.audio_defaults } else { &self.midi_defaults };
        CellOpts { cell_len: d.cell_len, rec_mode: d.rec_mode, rec_len_mode: d.rec_len_mode, at_rec_end: d.at_rec_end, quantize: if audio { 0 } else { d.quantize }, ..Default::default() }
    }
}

// ── Step Sequencer ──────────────────────────────────────────────────────────

/// Tipo di automazione di una riga del Step Sequencer.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RowAutoType {
    Note,
    Velocity,
    Gate,
    NoteRepeat,
    Chance,
    Offset,
    Octave,
    Transpose,
    Skip,
    Tie,
    Loop,
    FlipFlop,
}

impl RowAutoType {
    pub const ALL: &'static [RowAutoType] = &[
        RowAutoType::Note, RowAutoType::Velocity, RowAutoType::Gate,
        RowAutoType::NoteRepeat, RowAutoType::Chance, RowAutoType::Offset,
        RowAutoType::Octave, RowAutoType::Transpose, RowAutoType::Skip,
        RowAutoType::Tie, RowAutoType::Loop, RowAutoType::FlipFlop,
    ];
    pub fn label(&self) -> &'static str {
        match self {
            RowAutoType::Note => "Note",
            RowAutoType::Velocity => "Velocity",
            RowAutoType::Gate => "Gate",
            RowAutoType::NoteRepeat => "Note Repeat",
            RowAutoType::Chance => "Chance",
            RowAutoType::Offset => "Offset",
            RowAutoType::Octave => "Octave",
            RowAutoType::Transpose => "Transpose",
            RowAutoType::Skip => "Skip",
            RowAutoType::Tie => "Tie",
            RowAutoType::Loop => "Loop",
            RowAutoType::FlipFlop => "Flip/Flop",
        }
    }
}


// Modello dello Step Sequencer: engine/src/stepseq.rs.
pub use crate::stepseq::*;
