//! Environment MIDI (Fase 21, User Guide 1224–1295): oggetti, livelli, cavi e il grafo che
//! elabora gli eventi MIDI in tempo reale. Codice puro: il motore chiama `Runtime::input`,
//! `Runtime::from_object` e `Runtime::tick` e riceve un elenco di `Out` da instradare
//! (porte MIDI, Sequencer Input, channel strip delle tracce, comandi per l'interfaccia).

use crate::plugin::MidiMsg;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

pub type ObjId = u64;

/// Livello «Tutti gli oggetti» (vista di tutto l'Environment, protetto).
pub const LAYER_ALL: u32 = 0;
/// Livello «Oggetti globali»: visibili in tutti i livelli (protetto).
pub const LAYER_GLOBAL: u32 = 1;
/// Porta «Tutte» (uscita diretta verso tutte le porte); "" = Off.
pub const PORT_ALL: &str = "*";

// ───────────────────────────── eventi ─────────────────────────────

/// Tipo di evento (byte di stato dei fader e del Transformer).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
pub enum EvType {
    #[default]
    Note,
    PPress,
    Control,
    Program,
    CPress,
    PitchBend,
    SysEx,
    /// Meta (interni di Sonora, mai inviati alle porte) e Switch dei fader speciali.
    Meta,
    /// Eventi Fader (automazione dei channel strip: -1- = parametro, -2- = valore).
    Fader,
}

impl EvType {
    pub const ALL: [EvType; 9] = [EvType::Note, EvType::PPress, EvType::Control, EvType::Program, EvType::CPress, EvType::PitchBend, EvType::SysEx, EvType::Meta, EvType::Fader];
    pub fn name(self) -> &'static str {
        match self {
            EvType::Note => "Note",
            EvType::PPress => "P-Press",
            EvType::Control => "Control",
            EvType::Program => "Program",
            EvType::CPress => "C-Press",
            EvType::PitchBend => "PitchBd",
            EvType::SysEx => "SysEx",
            EvType::Meta => "Switch/Meta",
            EvType::Fader => "Fader",
        }
    }
    /// Eventi a due byte: il primo byte di dati viene scartato.
    pub fn two_bytes(self) -> bool {
        matches!(self, EvType::Program | EvType::CPress)
    }
}

/// Evento che scorre nei cavi. `ch` 0–15; nota spenta = Note con d2 = 0; pitch bend: d1 = LSB, d2 = MSB.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Ev {
    pub ty: EvType,
    pub ch: u8,
    pub d1: u8,
    pub d2: u8,
    pub sysex: Vec<u8>,
    /// Arrivato dal Physical Input (filtro Thru dei fader).
    pub from_phys: bool,
    /// Numero di serie (protezione dai cicli di feedback dei fader).
    pub serial: u32,
    /// Porta d'ingresso (Physical Input).
    pub port: Option<u8>,
}

impl Ev {
    pub fn new(ty: EvType, ch: u8, d1: u8, d2: u8) -> Ev {
        Ev { ty, ch: ch & 15, d1, d2, ..Default::default() }
    }
    pub fn note(ch: u8, pitch: u8, vel: u8) -> Ev {
        Ev::new(EvType::Note, ch, pitch, vel)
    }
    pub fn cc(ch: u8, cc: u8, v: u8) -> Ev {
        Ev::new(EvType::Control, ch, cc, v)
    }
    pub fn meta(n: u8, v: u8) -> Ev {
        Ev::new(EvType::Meta, 0, n, v)
    }
    pub fn is_on(&self) -> bool {
        self.ty == EvType::Note && self.d2 > 0
    }
    pub fn is_off(&self) -> bool {
        self.ty == EvType::Note && self.d2 == 0
    }
    pub fn from_msg(ch: u8, m: MidiMsg) -> Ev {
        match m {
            MidiMsg::NoteOn { pitch, velocity } => Ev::note(ch, pitch, velocity),
            MidiMsg::NoteOff { pitch, .. } => Ev::note(ch, pitch, 0),
            MidiMsg::Cc { cc, value } => Ev::cc(ch, cc, value),
            MidiMsg::PitchBend(v) => Ev::new(EvType::PitchBend, ch, (v & 127) as u8, (v >> 7) as u8 & 127),
            MidiMsg::Program(p) => Ev::new(EvType::Program, ch, 0, p),
            MidiMsg::Aftertouch(v) => Ev::new(EvType::CPress, ch, 0, v),
            MidiMsg::PolyAftertouch { pitch, value } => Ev::new(EvType::PPress, ch, pitch, value),
        }
    }
    /// Messaggio MIDI (None per SysEx, Meta e Fader).
    pub fn to_msg(&self) -> Option<(u8, MidiMsg)> {
        let m = match self.ty {
            EvType::Note if self.d2 > 0 => MidiMsg::NoteOn { pitch: self.d1 & 127, velocity: self.d2.min(127) },
            EvType::Note => MidiMsg::NoteOff { pitch: self.d1 & 127, velocity: crate::plugin::RELEASE_VELOCITY },
            EvType::PPress => MidiMsg::PolyAftertouch { pitch: self.d1 & 127, value: self.d2 & 127 },
            EvType::Control => MidiMsg::Cc { cc: self.d1 & 127, value: self.d2 & 127 },
            EvType::Program => MidiMsg::Program(self.d2 & 127),
            EvType::CPress => MidiMsg::Aftertouch(self.d2 & 127),
            EvType::PitchBend => MidiMsg::PitchBend(((self.d2 as u16 & 127) << 7) | (self.d1 as u16 & 127)),
            _ => return None,
        };
        Some((self.ch & 15, m))
    }
    /// Byte da inviare a una porta (SysEx compreso). Meta e Fader non escono mai.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        if self.ty == EvType::SysEx {
            return Some(self.sysex.clone());
        }
        let (c, m) = self.to_msg()?;
        let (b, n) = m.bytes(c);
        Some(b[..n.min(3)].to_vec())
    }
    /// Testo per il Monitor e l'elenco eventi.
    pub fn describe(&self) -> String {
        match self.ty {
            EvType::Note => format!("{} {:>2} {} {}", if self.d2 > 0 { "Note" } else { "NoteOff" }, self.ch + 1, note_name(self.d1), self.d2),
            EvType::SysEx => format!("SysEx {}", self.sysex.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")),
            EvType::Meta => format!("Meta {} {}", self.d1, self.d2),
            t if t.two_bytes() => format!("{} {:>2} {}", t.name(), self.ch + 1, self.d2),
            t => format!("{} {:>2} {} {}", t.name(), self.ch + 1, self.d1, self.d2),
        }
    }
}

/// Nome della nota con C3 = 60 (convenzione di Logic).
pub fn note_name(n: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", N[n as usize % 12], n as i32 / 12 - 2)
}

// ───────────────────────────── modello ─────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: u32,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cable {
    pub from: ObjId,
    /// Uscita della sorgente (indice del triangolo; per gli oggetti normali è l'ordine dei cavi).
    pub out: u16,
    pub to: ObjId,
    /// Sottocanale di destinazione di un multi-strumento (0 = oggetto intero).
    #[serde(default)]
    pub sub: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: ObjId,
    pub name: String,
    pub kind: Kind,
    pub layer: u32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default)]
    pub color: [u8; 3],
    /// Icona (indice nella tabella delle icone di Sonora).
    #[serde(default)]
    pub icon: u16,
    #[serde(default)]
    pub assignable: bool,
    /// Macro che contiene l'oggetto.
    #[serde(default)]
    pub parent: Option<ObjId>,
}

/// Parametri di uno strumento standard (anche di ogni sottocanale e base dello strumento mappato).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InstParams {
    /// Porta di uscita diretta ("" = Off, "*" = Tutte).
    pub port: String,
    /// Canale 1–16, 0 = Tutti (canale originale degli eventi).
    pub channel: u8,
    pub program_on: bool,
    pub program: u8,
    /// Banco 0–15 (−1 = nessuno).
    pub bank: i8,
    pub volume_on: bool,
    pub volume: u8,
    pub pan_on: bool,
    pub pan: u8,
    pub transpose: i8,
    pub velocity: i8,
    pub key_lo: u8,
    pub key_hi: u8,
    pub vel_lo: u8,
    pub vel_hi: u8,
    /// Ritardo in millisecondi (negativo = in anticipo).
    pub delay_ms: i16,
    pub no_transpose: bool,
    pub no_reset: bool,
    /// Stile pentagramma (0 = Automatico).
    pub staff_style: u8,
    /// Articulation Set assegnato (nome; vuoto = nessuno).
    #[serde(default)]
    pub articulation: String,
    /// Messaggi di banco personalizzati (banchi 0–15); vuoto = messaggio standard.
    #[serde(default)]
    pub custom_banks: Vec<BankMsg>,
    /// Formato dei messaggi di banco.
    #[serde(default)]
    pub bank_format: BankFormat,
}

impl Default for InstParams {
    fn default() -> Self {
        InstParams { port: String::new(), channel: 1, program_on: false, program: 0, bank: -1, volume_on: false, volume: 100, pan_on: false, pan: 64, transpose: 0, velocity: 0, key_lo: 0, key_hi: 127, vel_lo: 1, vel_hi: 127, delay_ms: 0, no_transpose: false, no_reset: false, staff_style: 0, articulation: String::new(), custom_banks: Vec::new(), bank_format: BankFormat::Cc32 }
    }
}

/// Evento di un messaggio di banco personalizzato (finestra simile all'Elenco eventi:
/// banco al posto della posizione, lettera = ordine di invio).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BankMsg {
    pub bank: u8,
    pub order: u8,
    pub ty: EvType,
    pub d1: u8,
    pub d2: u8,
    #[serde(default)]
    pub sysex: Vec<u8>,
}

/// Formati di Bank Select (menu Messaggio banco).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BankFormat {
    /// Controller #32 con il numero di banco.
    #[default]
    Cc32,
    /// Controller #0 con il numero di banco.
    Cc0,
    /// CC0 = 0 e CC32 = banco (moduli GS/XG).
    Cc0Cc32,
    /// Program change del banco poi del programma (vecchi expander).
    ProgramBank,
    /// Nessun messaggio.
    None,
    /// Messaggi personalizzati (Definisci messaggi di banco personalizzati).
    Custom,
}

impl BankFormat {
    pub const ALL: [BankFormat; 6] = [BankFormat::Cc32, BankFormat::Cc0, BankFormat::Cc0Cc32, BankFormat::ProgramBank, BankFormat::None, BankFormat::Custom];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubChannel {
    pub p: InstParams,
    pub assignable: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MultiParams {
    pub base: InstParams,
    pub device_name: String,
    pub short_name: String,
    pub subs: Vec<SubChannel>,
    /// Nomi dei programmi: banco 0 sempre inizializzato, gli altri (1–14) solo se inizializzati.
    pub banks: BTreeMap<u8, Vec<String>>,
    pub gm_drums_ch10: bool,
}

impl Default for MultiParams {
    fn default() -> Self {
        let subs = (1..=16).map(|c| SubChannel { p: InstParams { channel: c, ..Default::default() }, assignable: true }).collect();
        let mut banks = BTreeMap::new();
        banks.insert(0, (0..128).map(|i| format!("{:03}", i + 1)).collect());
        MultiParams { base: InstParams::default(), device_name: "Multi Instrument".into(), short_name: "Multi".into(), subs, banks, gm_drums_ch10: false }
    }
}

impl MultiParams {
    /// Nome del programma (i banchi non inizializzati usano i nomi del banco 0).
    pub fn program_name(&self, bank: i8, prog: u8, sub: u8) -> String {
        if self.gm_drums_ch10 && sub == 10 {
            if let Some(n) = GM_DRUM_KITS.iter().find(|(p, _)| *p == prog) {
                return n.1.to_string();
            }
        }
        let b = if bank < 0 { 0 } else { bank as u8 };
        self.banks.get(&b).or_else(|| self.banks.get(&0)).and_then(|v| v.get(prog as usize)).cloned().unwrap_or_else(|| format!("{:03}", prog + 1))
    }
}

/// Nota di uno strumento mappato.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapNote {
    pub name: String,
    pub out_note: u8,
    pub velocity: i8,
    /// Canale 1–16, 0 = Base (quello dell'inspector).
    pub channel: u8,
    /// Cavo di uscita 1–16.
    pub cable: u8,
    pub head: u8,
    pub rel_pos: i8,
    /// Gruppo di batteria (0 = nessuno).
    pub group: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MappedParams {
    pub base: InstParams,
    pub notes: Vec<MapNote>,
}

impl Default for MappedParams {
    fn default() -> Self {
        let notes = (0..128u8).map(|n| MapNote { name: gm_drum_name(n).map(str::to_string).unwrap_or_else(|| note_name(n)), out_note: n, velocity: 0, channel: 0, cable: 1, head: 0, rel_pos: 0, group: 0 }).collect();
        MappedParams { base: InstParams { channel: 10, ..Default::default() }, notes }
    }
}

/// Gruppi di batteria della colonna Gruppo.
pub const DRUM_GROUPS: [&str; 9] = ["—", "Kick", "Snare", "Toms", "Hi-Hat", "Cymbals", "Percussion", "Latin", "Effects"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TriggerMode {
    #[default]
    Multi,
    Single,
    Gate,
    GateLoop,
    Toggle,
    ToggleLoop,
}

impl TriggerMode {
    pub const ALL: [TriggerMode; 6] = [TriggerMode::Multi, TriggerMode::Single, TriggerMode::Gate, TriggerMode::GateLoop, TriggerMode::Toggle, TriggerMode::ToggleLoop];
    pub fn name(self) -> &'static str {
        match self {
            TriggerMode::Multi => "Multi",
            TriggerMode::Single => "Single",
            TriggerMode::Gate => "Gate",
            TriggerMode::GateLoop => "Gate Loop",
            TriggerMode::Toggle => "Toggle",
            TriggerMode::ToggleLoop => "Toggle Loop",
        }
    }
    fn looping(self) -> bool {
        matches!(self, TriggerMode::GateLoop | TriggerMode::ToggleLoop)
    }
}

/// Riga della finestra Touch Tracks (una per nota d'ingresso).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct TouchRow {
    /// Regione o cartella assegnata (None = riga vuota).
    pub region: Option<u64>,
    /// Gruppo 0 = Off.
    pub group: u8,
    pub transpose: i8,
    /// Sensibilità alla velocity: 0 = off, 50, 100 (%).
    pub velocity: u8,
    pub trigger: TriggerMode,
    /// Quantizzazione dell'avvio in tick (0 = Free, 240 = 1/16, 960 = 1/4, 3840 = 1/1).
    pub start: u32,
    /// Ritardo dell'avvio in tick.
    pub delay: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TouchParams {
    pub rows: Vec<TouchRow>,
}

impl Default for TouchParams {
    fn default() -> Self {
        TouchParams { rows: vec![TouchRow::default(); 128] }
    }
}

impl TouchParams {
    /// Assegna una regione a un intervallo di note: con un intervallo le trasposizioni crescono
    /// di un semitono per tasto, rispetto al tasto `root` (C3 = 60 quando si trascina nell'Environment).
    pub fn assign(&mut self, region: u64, lo: u8, hi: u8, root: u8) {
        for n in lo.min(hi)..=hi.max(lo) {
            let r = &mut self.rows[n as usize];
            r.region = Some(region);
            r.transpose = (n as i16 - root as i16).clamp(-96, 96) as i8;
        }
    }
}

/// Stile dei fader (aspetto e risposta al mouse).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FaderStyle {
    #[default]
    Auto,
    Vertical1,
    Vertical2,
    Vertical3,
    Vertical4,
    Vertical5,
    VerticalMute,
    Horizontal1,
    Horizontal2,
    Knob1,
    Knob2,
    Knob3,
    Knob4,
    Numerical1,
    Numerical2,
    Buttons1,
    Buttons2,
    Buttons3,
    Text,
    Vector,
}

impl FaderStyle {
    pub const ALL: [FaderStyle; 20] = [
        FaderStyle::Auto,
        FaderStyle::Vertical1,
        FaderStyle::Vertical2,
        FaderStyle::Vertical3,
        FaderStyle::Vertical4,
        FaderStyle::Vertical5,
        FaderStyle::VerticalMute,
        FaderStyle::Horizontal1,
        FaderStyle::Horizontal2,
        FaderStyle::Knob1,
        FaderStyle::Knob2,
        FaderStyle::Knob3,
        FaderStyle::Knob4,
        FaderStyle::Numerical1,
        FaderStyle::Numerical2,
        FaderStyle::Buttons1,
        FaderStyle::Buttons2,
        FaderStyle::Buttons3,
        FaderStyle::Text,
        FaderStyle::Vector,
    ];
    pub fn name(self) -> &'static str {
        match self {
            FaderStyle::Auto => "Auto",
            FaderStyle::Vertical1 => "Vertical 1",
            FaderStyle::Vertical2 => "Vertical 2",
            FaderStyle::Vertical3 => "Vertical 3",
            FaderStyle::Vertical4 => "Vertical 4",
            FaderStyle::Vertical5 => "Vertical 5",
            FaderStyle::VerticalMute => "Vertical/Mute",
            FaderStyle::Horizontal1 => "Horizontal 1",
            FaderStyle::Horizontal2 => "Horizontal 2",
            FaderStyle::Knob1 => "Knob 1",
            FaderStyle::Knob2 => "Knob 2",
            FaderStyle::Knob3 => "Knob 3",
            FaderStyle::Knob4 => "Knob 4",
            FaderStyle::Numerical1 => "Numerical 1",
            FaderStyle::Numerical2 => "Numerical 2",
            FaderStyle::Buttons1 => "Button 1",
            FaderStyle::Buttons2 => "Button 2",
            FaderStyle::Buttons3 => "Button 3",
            FaderStyle::Text => "Text",
            FaderStyle::Vector => "Vector",
        }
    }
    pub fn is_button(self) -> bool {
        matches!(self, FaderStyle::Buttons1 | FaderStyle::Buttons2 | FaderStyle::Buttons3)
    }
    pub fn is_knob(self) -> bool {
        matches!(self, FaderStyle::Knob1 | FaderStyle::Knob2 | FaderStyle::Knob3 | FaderStyle::Knob4)
    }
    pub fn is_numeric(self) -> bool {
        matches!(self, FaderStyle::Numerical1 | FaderStyle::Numerical2 | FaderStyle::Text)
    }
    pub fn is_horizontal(self) -> bool {
        matches!(self, FaderStyle::Horizontal1 | FaderStyle::Horizontal2)
    }
    /// Lo stile automatico cambia aspetto con forma e dimensioni.
    pub fn resolve(self, w: i32, h: i32) -> FaderStyle {
        if self != FaderStyle::Auto {
            return self;
        }
        if w > h * 2 && h <= 24 {
            FaderStyle::Numerical1
        } else if w > h {
            FaderStyle::Horizontal1
        } else if h < w + 12 {
            FaderStyle::Knob1
        } else {
            FaderStyle::Vertical1
        }
    }
}

/// Definizione d'ingresso o d'uscita: tipo, canale, primo byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Def {
    pub ty: EvType,
    /// 1–16.
    pub ch: u8,
    pub d1: u8,
}

impl Default for Def {
    fn default() -> Self {
        Def { ty: EvType::Control, ch: 1, d1: 7 }
    }
}

impl Def {
    pub fn matches(&self, e: &Ev) -> bool {
        if e.ty != self.ty || e.ch != self.ch.clamp(1, 16) - 1 {
            return false;
        }
        match self.ty {
            EvType::Note | EvType::PPress | EvType::Control | EvType::Meta | EvType::Fader => e.d1 == self.d1,
            _ => true,
        }
    }
    /// Evento con il valore `v` (pitch bend: -1- = LSB, valore = MSB).
    pub fn make(&self, v: i32) -> Ev {
        let v = v.clamp(0, 127) as u8;
        let c = self.ch.clamp(1, 16) - 1;
        match self.ty {
            EvType::Program | EvType::CPress => Ev::new(self.ty, c, 0, v),
            t => Ev::new(t, c, self.d1, v),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FaderFilter {
    #[default]
    Off,
    Other,
    Match,
    All,
    Thru,
    Shot,
    Bit14,
}

impl FaderFilter {
    pub const ALL: [FaderFilter; 7] = [FaderFilter::Off, FaderFilter::Other, FaderFilter::Match, FaderFilter::All, FaderFilter::Thru, FaderFilter::Shot, FaderFilter::Bit14];
    pub fn name(self) -> &'static str {
        match self {
            FaderFilter::Off => "Off",
            FaderFilter::Other => "Other",
            FaderFilter::Match => "Match",
            FaderFilter::All => "All",
            FaderFilter::Thru => "Thru",
            FaderFilter::Shot => "Shot",
            FaderFilter::Bit14 => "14 Bit",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ValueAs {
    #[default]
    Number,
    Pan,
    Hz,
    Octave,
    Db,
    Ms,
    Bpm,
}

impl ValueAs {
    pub const ALL: [ValueAs; 7] = [ValueAs::Number, ValueAs::Pan, ValueAs::Hz, ValueAs::Octave, ValueAs::Db, ValueAs::Ms, ValueAs::Bpm];
    pub fn name(self) -> &'static str {
        match self {
            ValueAs::Number => "Number",
            ValueAs::Pan => "Pan",
            ValueAs::Hz => "Hz",
            ValueAs::Octave => "Octave",
            ValueAs::Db => "dB",
            ValueAs::Ms => "ms",
            ValueAs::Bpm => "bpm",
        }
    }
    /// Valore come lo mostra il fader.
    pub fn format(self, v: i32) -> String {
        match self {
            ValueAs::Number => v.to_string(),
            ValueAs::Pan => (v - 64).to_string(),
            ValueAs::Hz => {
                let hz = 20.0 * 1000f64.powf(v as f64 / 127.0);
                if hz >= 1000.0 { format!("{:.1}k", hz / 1000.0) } else { format!("{hz:.0}") }
            }
            ValueAs::Octave => format!("{:+}", (v - 64) / 12),
            ValueAs::Db => {
                if v <= 0 {
                    "-∞".into()
                } else {
                    format!("{:.1}", 40.0 * (v as f64 / 100.0).log10())
                }
            }
            ValueAs::Ms => format!("{:.0}", (v as f64 / 127.0).powi(2) * 2000.0),
            ValueAs::Bpm => (v + 50).to_string(),
        }
    }
}

/// Messaggio della finestra SysEx Fader.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SysexMsg {
    pub ty: EvType,
    pub ch: u8,
    pub d1: u8,
    pub d2: u8,
    /// Byte del SysEx senza F0/F7 (il primo è l'ID del produttore).
    pub data: Vec<u8>,
    /// Solo gli eventi selezionati prendono il valore del fader.
    pub selected: bool,
    pub checksum: Checksum,
    /// Posizione del byte di valore: 0 = Auto, 1 = Last, 2 = Last-1, …
    pub value_pos: u8,
    pub value_fmt: ValueFmt,
}

impl Default for SysexMsg {
    fn default() -> Self {
        SysexMsg { ty: EvType::SysEx, ch: 1, d1: 0, d2: 0, data: vec![0x41, 0x10, 0x42, 0x12, 0x40, 0x00, 0x00, 0x00], selected: true, checksum: Checksum::Off, value_pos: 0, value_fmt: ValueFmt::Auto }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Checksum {
    #[default]
    Off,
    Roland,
    Yamaha,
    Regular,
    TwosComplement,
    OnesComplement,
}

impl Checksum {
    pub const ALL: [Checksum; 6] = [Checksum::Off, Checksum::Roland, Checksum::Yamaha, Checksum::Regular, Checksum::TwosComplement, Checksum::OnesComplement];
    pub fn name(self) -> &'static str {
        match self {
            Checksum::Off => "off",
            Checksum::Roland => "Roland",
            Checksum::Yamaha => "Yamaha",
            Checksum::Regular => "Regular Checksum",
            Checksum::TwosComplement => "2's complement",
            Checksum::OnesComplement => "1's complement",
        }
    }
    /// Calcolo sui byte (Roland: dall'indirizzo, dopo i 4 byte d'intestazione; gli altri su tutti i dati).
    pub fn compute(self, data: &[u8]) -> Option<u8> {
        let sum = |b: &[u8]| b.iter().fold(0u32, |a, x| a + *x as u32);
        match self {
            Checksum::Off => None,
            Checksum::Roland => {
                let s = sum(data.get(4..).unwrap_or(&[]));
                Some(((128 - (s % 128)) % 128) as u8)
            }
            Checksum::Yamaha | Checksum::TwosComplement => Some(((!(sum(data) as u8)).wrapping_add(1)) & 0x7f),
            Checksum::Regular => Some((sum(data) & 0x7f) as u8),
            Checksum::OnesComplement => Some(!(sum(data) as u8) & 0x7f),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ValueFmt {
    #[default]
    Auto,
    OneByte,
    MsbLsb,
    LsbMsb,
    Bcd4Lsb,
    Bcd4Msb,
    Nib2L,
    Nib3L,
    Nib4L,
    Nib2M,
    Nib3M,
    Nib4M,
    Ascii2M,
    Ascii3M,
    Ascii4M,
}

impl ValueFmt {
    pub const ALL: [ValueFmt; 15] = [
        ValueFmt::Auto,
        ValueFmt::OneByte,
        ValueFmt::MsbLsb,
        ValueFmt::LsbMsb,
        ValueFmt::Bcd4Lsb,
        ValueFmt::Bcd4Msb,
        ValueFmt::Nib2L,
        ValueFmt::Nib3L,
        ValueFmt::Nib4L,
        ValueFmt::Nib2M,
        ValueFmt::Nib3M,
        ValueFmt::Nib4M,
        ValueFmt::Ascii2M,
        ValueFmt::Ascii3M,
        ValueFmt::Ascii4M,
    ];
    pub fn name(self) -> &'static str {
        match self {
            ValueFmt::Auto => "Auto",
            ValueFmt::OneByte => "One Byte",
            ValueFmt::MsbLsb => "MSB/LSB",
            ValueFmt::LsbMsb => "LSB/MSB",
            ValueFmt::Bcd4Lsb => "BCD 4 LSB",
            ValueFmt::Bcd4Msb => "BCD 4 MSB",
            ValueFmt::Nib2L => "2 Nibbles L",
            ValueFmt::Nib3L => "3 Nibbles L",
            ValueFmt::Nib4L => "4 Nibbles L",
            ValueFmt::Nib2M => "2 Nibbles M",
            ValueFmt::Nib3M => "3 Nibbles M",
            ValueFmt::Nib4M => "4 Nibbles M",
            ValueFmt::Ascii2M => "2 ASCII M",
            ValueFmt::Ascii3M => "3 ASCII M",
            ValueFmt::Ascii4M => "4 ASCII M",
        }
    }
    /// Byte del valore secondo il formato (tabella del manuale).
    pub fn encode(self, v: i32, range_max: i32) -> Vec<u8> {
        let v = v.max(0) as u32;
        let nib = |n: usize, msb: bool| -> Vec<u8> {
            let mut b: Vec<u8> = (0..n).map(|i| ((v >> (4 * i)) & 15) as u8).collect();
            if msb {
                b.reverse();
            }
            b
        };
        let ascii = |n: usize| -> Vec<u8> { nib(n, true).into_iter().map(|d| b"0123456789ABCDEF"[d as usize]).collect() };
        match self {
            ValueFmt::Auto if range_max > 127 => vec![((v >> 7) & 127) as u8, (v & 127) as u8],
            ValueFmt::Auto | ValueFmt::OneByte => vec![(v & 127) as u8],
            ValueFmt::MsbLsb => vec![((v >> 7) & 127) as u8, (v & 127) as u8],
            ValueFmt::LsbMsb => vec![(v & 127) as u8, ((v >> 7) & 127) as u8],
            ValueFmt::Bcd4Lsb => vec![(v % 10) as u8, (v / 10 % 10) as u8, (v / 100 % 10) as u8, (v / 1000 % 10) as u8],
            ValueFmt::Bcd4Msb => vec![(v / 1000 % 10) as u8, (v / 100 % 10) as u8, (v / 10 % 10) as u8, (v % 10) as u8],
            ValueFmt::Nib2L => nib(2, false),
            ValueFmt::Nib3L => nib(3, false),
            ValueFmt::Nib4L => nib(4, false),
            ValueFmt::Nib2M => nib(2, true),
            ValueFmt::Nib3M => nib(3, true),
            ValueFmt::Nib4M => nib(4, true),
            ValueFmt::Ascii2M => ascii(2),
            ValueFmt::Ascii3M => ascii(3),
            ValueFmt::Ascii4M => ascii(4),
        }
    }
}

impl SysexMsg {
    /// Messaggio completo (F0 … F7) con il valore (se selezionato) e la checksum.
    pub fn build(&self, value: i32, range_max: i32) -> Ev {
        if self.ty != EvType::SysEx {
            let mut e = Ev::new(self.ty, self.ch.clamp(1, 16) - 1, self.d1, self.d2);
            if self.selected {
                if self.ty.two_bytes() || self.ty == EvType::PitchBend || self.ty == EvType::Note || self.ty == EvType::Control || self.ty == EvType::PPress || self.ty == EvType::Meta {
                    e.d2 = value.clamp(0, 127) as u8;
                }
            }
            return e;
        }
        let mut body = self.data.clone();
        if self.selected {
            let val = self.value_fmt.encode(value, range_max);
            // Posizione contata dalla fine: Auto = ultimo (o penultimo con la checksum).
            // Auto: ultimo byte prima di EOX (o prima della checksum, che si aggiunge dopo).
            let from_end = if self.value_pos == 0 { 0 } else { self.value_pos as usize - 1 };
            let at = body.len().saturating_sub(from_end + val.len());
            for (i, b) in val.iter().enumerate() {
                if at + i < body.len() {
                    body[at + i] = *b & 0x7f;
                } else {
                    body.push(*b & 0x7f);
                }
            }
        }
        let mut out = vec![0xF0];
        out.extend_from_slice(&body);
        if let Some(cs) = self.checksum.compute(&body) {
            out.push(cs);
        }
        out.push(0xF7);
        Ev { ty: EvType::SysEx, sysex: out, ..Default::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaderParams {
    pub style: FaderStyle,
    pub input: Def,
    pub output: Def,
    pub range: (i32, i32),
    pub value_as: ValueAs,
    pub filter: FaderFilter,
    pub feedback: bool,
    pub value: i32,
    /// Fader vettoriale: secondo valore (orizzontale); `input` = Vert, `output` = Horz.
    #[serde(default)]
    pub value2: i32,
    /// Testi del fader di testo (uno per valore dell'intervallo).
    #[serde(default)]
    pub texts: Vec<String>,
    #[serde(default)]
    pub behave_as_menu: bool,
    /// Messaggi del fader SysEx (tipo d'uscita SysEx).
    #[serde(default)]
    pub sysex: Vec<SysexMsg>,
    /// Stato del pulsante Mute (stile Vertical/Mute).
    #[serde(default)]
    pub muted: bool,
}

impl Default for FaderParams {
    fn default() -> Self {
        FaderParams { style: FaderStyle::Auto, input: Def::default(), output: Def::default(), range: (0, 127), value_as: ValueAs::Number, filter: FaderFilter::Off, feedback: false, value: 0, value2: 0, texts: Vec::new(), behave_as_menu: false, sysex: Vec::new(), muted: false }
    }
}

/// Meta event dei fader speciali (tabella del manuale).
pub mod meta {
    pub const ASSIGN_ALIAS: u8 = 46;
    pub const CABLE_SWITCH: u8 = 48;
    pub const SCREENSET: u8 = 49;
    pub const PROJECT: u8 = 50;
    pub const MARKER: u8 = 51;
    pub const STOP: u8 = 52;
    pub const RANGE_MIN: u8 = 96;
    pub const RANGE_MAX: u8 = 97;
    pub const SET_VALUE: u8 = 98;
    pub const BANG: u8 = 99;
    pub const TEMPO: u8 = 100;
    pub const MAP_VALUE: u8 = 122;
    pub const MAP_POS: u8 = 123;
    pub const COND_MAX: u8 = 124;
    pub const COND_MIN: u8 = 125;
    pub const OP_MAX: u8 = 126;
    pub const OP_MIN: u8 = 127;
}

impl FaderParams {
    pub fn is_switcher(&self) -> bool {
        self.output.ty == EvType::Meta && self.output.d1 == meta::CABLE_SWITCH
    }
    pub fn is_alias_assigner(&self) -> bool {
        self.output.ty == EvType::Meta && self.output.d1 == meta::ASSIGN_ALIAS
    }
    pub fn bit14(&self) -> bool {
        self.filter == FaderFilter::Bit14 && self.input == self.output
    }
    /// Testo mostrato da un fader di testo ("---"/"+++" fuori intervallo).
    pub fn text_for(&self, v: i32) -> String {
        let (lo, hi) = self.range;
        if lo == 0 && hi == 1 && v > 1 {
            return self.texts.get(1).cloned().unwrap_or_else(|| "1".into());
        }
        if v < lo {
            return "---".into();
        }
        if v > hi {
            return "+++".into();
        }
        self.texts.get((v - lo) as usize).cloned().unwrap_or_else(|| v.to_string())
    }
    pub fn display(&self, v: i32) -> String {
        if self.style == FaderStyle::Text {
            self.text_for(v)
        } else {
            self.value_as.format(v)
        }
    }
    /// Valori dei 4 canali del fader vettoriale con Vert = Horz (vicinanza agli angoli).
    pub fn vector_quad(&self, x: i32, y: i32) -> [i32; 4] {
        let (lo, hi) = self.range;
        let span = (hi - lo).max(1) as f64;
        let fx = ((x - lo) as f64 / span).clamp(0.0, 1.0);
        // y alto = valore alto = parte superiore.
        let fy = ((y - lo) as f64 / span).clamp(0.0, 1.0);
        let w = [(1.0 - fx) * fy, fx * fy, (1.0 - fx) * (1.0 - fy), fx * (1.0 - fy)];
        let top = if hi - lo >= 127 { 127.0 } else { (hi - lo) as f64 };
        w.map(|k| lo + (k * top).round() as i32)
    }
}

/// Modalità del Transformer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum XfMode {
    #[default]
    ApplyPass,
    ApplyFilter,
    FilterMatching,
    CopyApply,
    CopyApplyReverse,
    ConditionSplitter,
    AlternatingSplit,
    SysexMapper,
    TrackAutomationSplitter,
}

impl XfMode {
    pub const ALL: [XfMode; 9] = [XfMode::ApplyPass, XfMode::ApplyFilter, XfMode::FilterMatching, XfMode::CopyApply, XfMode::CopyApplyReverse, XfMode::ConditionSplitter, XfMode::AlternatingSplit, XfMode::SysexMapper, XfMode::TrackAutomationSplitter];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CondOp {
    #[default]
    All,
    Equal,
    Unequal,
    Smaller,
    Greater,
    Inside,
    Outside,
}

impl CondOp {
    pub const ALL: [CondOp; 7] = [CondOp::All, CondOp::Equal, CondOp::Unequal, CondOp::Smaller, CondOp::Greater, CondOp::Inside, CondOp::Outside];
    pub fn name(self) -> &'static str {
        match self {
            CondOp::All => "All",
            CondOp::Equal => "=",
            CondOp::Unequal => "Unequal",
            CondOp::Smaller => "Smaller",
            CondOp::Greater => "Greater",
            CondOp::Inside => "Inside",
            CondOp::Outside => "Outside",
        }
    }
    pub fn two(self) -> bool {
        matches!(self, CondOp::Inside | CondOp::Outside)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Cond {
    pub op: CondOp,
    pub a: i32,
    pub b: i32,
}

impl Cond {
    pub fn test(&self, v: i32) -> bool {
        let (lo, hi) = (self.a.min(self.b), self.a.max(self.b));
        match self.op {
            CondOp::All => true,
            CondOp::Equal => v == self.a,
            CondOp::Unequal => v != self.a,
            CondOp::Smaller => v < self.a,
            CondOp::Greater => v > self.a,
            CondOp::Inside => (lo..=hi).contains(&v),
            CondOp::Outside => !(lo..=hi).contains(&v),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OpKind {
    #[default]
    Thru,
    Fix,
    Add,
    Sub,
    Min,
    Max,
    Flip,
    Mul,
    Div,
    Scale,
    Range,
    Random,
    PlusMinusRand,
    Reverse,
    Quantize,
    QFlip,
    Exponent,
    Crescendo,
    RelCres,
    UseMap,
    /// Solo stato: Map Set (crea i meta 122/123).
    MapSet,
}

impl OpKind {
    pub const VALUE: [OpKind; 20] = [
        OpKind::Thru,
        OpKind::Fix,
        OpKind::Add,
        OpKind::Sub,
        OpKind::Min,
        OpKind::Max,
        OpKind::Flip,
        OpKind::Mul,
        OpKind::Div,
        OpKind::Scale,
        OpKind::Range,
        OpKind::Random,
        OpKind::PlusMinusRand,
        OpKind::Reverse,
        OpKind::Quantize,
        OpKind::QFlip,
        OpKind::Exponent,
        OpKind::Crescendo,
        OpKind::RelCres,
        OpKind::UseMap,
    ];
    pub fn name(self) -> &'static str {
        match self {
            OpKind::Thru => "Thru",
            OpKind::Fix => "Fix",
            OpKind::Add => "Add",
            OpKind::Sub => "Sub",
            OpKind::Min => "Min",
            OpKind::Max => "Max",
            OpKind::Flip => "Flip",
            OpKind::Mul => "Mul",
            OpKind::Div => "Div",
            OpKind::Scale => "Scale",
            OpKind::Range => "Range",
            OpKind::Random => "Random",
            OpKind::PlusMinusRand => "+- Rand",
            OpKind::Reverse => "Reverse",
            OpKind::Quantize => "Quantize",
            OpKind::QFlip => "Q-Flip",
            OpKind::Exponent => "Exponent",
            OpKind::Crescendo => "Crescendo",
            OpKind::RelCres => "Rel. Cres",
            OpKind::UseMap => "Use Map",
            OpKind::MapSet => "Map Set",
        }
    }
    pub fn two(self) -> bool {
        matches!(self, OpKind::Scale | OpKind::Range | OpKind::Random | OpKind::Crescendo | OpKind::RelCres)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Op {
    pub kind: OpKind,
    pub a: i32,
    pub b: i32,
}

impl Op {
    /// Operazione su un valore (Crescendo/Rel. Cres. lavorano sulla posizione: in tempo reale non
    /// hanno significato e lasciano il valore invariato, come dice il manuale).
    pub fn apply(&self, v: i32, map: &[u8], rng: &mut u64) -> i32 {
        let mut rnd = |lo: i32, hi: i32| -> i32 {
            *rng ^= *rng << 13;
            *rng ^= *rng >> 7;
            *rng ^= *rng << 17;
            let (lo, hi) = (lo.min(hi), lo.max(hi));
            lo + (*rng % ((hi - lo + 1) as u64)) as i32
        };
        let (a, b) = (self.a, self.b);
        match self.kind {
            OpKind::Thru | OpKind::Crescendo | OpKind::RelCres | OpKind::MapSet => v,
            OpKind::Fix => a,
            OpKind::Add => v + a,
            OpKind::Sub => v - a,
            OpKind::Min => v.min(a),
            OpKind::Max => v.max(a),
            OpKind::Flip => 2 * a - v,
            OpKind::Mul => (v as f64 * a as f64 / 100.0).round() as i32,
            OpKind::Div => if a == 0 { v } else { (v as f64 * 100.0 / a as f64).round() as i32 },
            OpKind::Scale => (v as f64 * a as f64 / 100.0).round() as i32 + b,
            OpKind::Range => v.clamp(a.min(b), a.max(b)),
            OpKind::Random => rnd(a, b),
            OpKind::PlusMinusRand => v + rnd(-a.abs(), a.abs()),
            OpKind::Reverse => 127 - v,
            OpKind::Quantize => if a <= 0 { v } else { ((v as f64 / a as f64).round() as i32) * a },
            OpKind::QFlip => if a <= 0 { v } else { let q = ((v as f64 / a as f64).round() as i32) * a; 2 * q - v },
            OpKind::Exponent => {
                let x = (v.clamp(0, 127) as f64 / 127.0).powf(2f64.powf(a as f64 / 50.0));
                (x * 127.0).round() as i32
            }
            OpKind::UseMap => map.get(v.clamp(0, 127) as usize).copied().unwrap_or(v as u8) as i32,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct XfParams {
    pub mode: XfMode,
    /// Condizione di stato (Equal/Unequal o All) e tipo.
    pub cond_status: CondOp,
    pub cond_type: EvType,
    pub cond_ch: Cond,
    pub cond_d1: Cond,
    pub cond_d2: Cond,
    /// Operazione di stato: Thru, Fix (nuovo tipo) o Map Set.
    pub op_status: OpKind,
    pub op_type: EvType,
    pub op_ch: Op,
    pub op_d1: Op,
    pub op_d2: Op,
    /// Mappa a 128 valori (Use Map).
    pub map: Vec<u8>,
    #[serde(default)]
    pub map_pos: u8,
    /// Modalità SysEx mapper: lunghezza, checksum, byte fissi e «Filtra non corrispondenti».
    #[serde(default)]
    pub sysex: Vec<u8>,
    #[serde(default)]
    pub sysex_checksum: Checksum,
    #[serde(default)]
    pub filter_non_matching: bool,
}

impl Default for XfParams {
    fn default() -> Self {
        XfParams {
            mode: XfMode::ApplyPass,
            cond_status: CondOp::All,
            cond_type: EvType::Note,
            cond_ch: Cond::default(),
            cond_d1: Cond::default(),
            cond_d2: Cond::default(),
            op_status: OpKind::Thru,
            op_type: EvType::Note,
            op_ch: Op::default(),
            op_d1: Op::default(),
            op_d2: Op::default(),
            map: (0..128).collect(),
            map_pos: 0,
            sysex: vec![0x41, 0x10, 0x42, 0x12, 0x00, 0x00, 0x00],
            sysex_checksum: Checksum::Off,
            filter_non_matching: true,
        }
    }
}

impl XfParams {
    pub fn matches(&self, e: &Ev) -> bool {
        let st = match self.cond_status {
            CondOp::Equal => e.ty == self.cond_type,
            CondOp::Unequal => e.ty != self.cond_type,
            _ => true,
        };
        st && self.cond_ch.test(e.ch as i32 + 1) && (e.ty.two_bytes() || self.cond_d1.test(e.d1 as i32)) && self.cond_d2.test(e.d2 as i32)
    }
    /// Applica le operazioni (pitch bend a 14 bit: -1- cambia anche il secondo byte).
    pub fn apply(&self, e: &Ev, rng: &mut u64) -> Ev {
        let mut o = e.clone();
        if self.op_status == OpKind::Fix {
            o.ty = self.op_type;
        }
        o.ch = (self.op_ch.apply(e.ch as i32 + 1, &self.map, rng).clamp(1, 16) - 1) as u8;
        if e.ty == EvType::PitchBend && self.op_d1.kind != OpKind::Thru && self.op_d2.kind == OpKind::Thru {
            let v14 = (e.d2 as i32) << 7 | e.d1 as i32;
            let r = self.op_d1.apply(v14 >> 7, &self.map, rng);
            let full = ((r << 7) | (v14 & 127)).clamp(0, 16383);
            o.d1 = (full & 127) as u8;
            o.d2 = (full >> 7) as u8;
        } else {
            o.d1 = self.op_d1.apply(e.d1 as i32, &self.map, rng).clamp(0, 127) as u8;
            o.d2 = self.op_d2.apply(e.d2 as i32, &self.map, rng).clamp(0, 127) as u8;
        }
        if o.ty == EvType::Note && e.d2 > 0 && o.d2 == 0 {
            o.d2 = 1; // una nota accesa resta accesa
        }
        o
    }
    /// Meta 124–127: valori superiori/inferiori di tutte le condizioni non «All» e operazioni non «Thru».
    pub fn apply_meta(&mut self, n: u8, v: u8) {
        let v = v as i32;
        match n {
            meta::OP_MIN | meta::OP_MAX => {
                for op in [&mut self.op_ch, &mut self.op_d1, &mut self.op_d2] {
                    if op.kind != OpKind::Thru {
                        if n == meta::OP_MIN { op.a = v } else if op.kind.two() { op.b = v }
                    }
                }
            }
            meta::COND_MIN | meta::COND_MAX => {
                for c in [&mut self.cond_ch, &mut self.cond_d1, &mut self.cond_d2] {
                    if c.op != CondOp::All {
                        if n == meta::COND_MIN { c.a = v } else if c.op.two() { c.b = v }
                    }
                }
            }
            meta::MAP_POS => self.map_pos = v.clamp(0, 127) as u8,
            meta::MAP_VALUE => {
                let p = self.map_pos as usize;
                if p < self.map.len() {
                    self.map[p] = v.clamp(0, 127) as u8;
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ArpDir {
    #[default]
    Up,
    Down,
    UpDown,
    Auto,
    UpDown2,
    Random,
    All,
}

impl ArpDir {
    pub const ALL: [ArpDir; 7] = [ArpDir::Up, ArpDir::Down, ArpDir::UpDown, ArpDir::Auto, ArpDir::UpDown2, ArpDir::Random, ArpDir::All];
    pub fn name(self) -> &'static str {
        match self {
            ArpDir::Up => "Up",
            ArpDir::Down => "Down",
            ArpDir::UpDown => "Up/Down",
            ArpDir::Auto => "Auto",
            ArpDir::UpDown2 => "Up/Down2",
            ArpDir::Random => "Random",
            ArpDir::All => "All",
        }
    }
}

/// Divisioni ritmiche dei menu (tick), dalla semibreve al 768°.
pub const DIVISIONS: [(u32, &str); 16] = [
    (3840, "1/1"),
    (1920, "1/2"),
    (1280, "1/3"),
    (960, "1/4"),
    (640, "1/6"),
    (480, "1/8"),
    (320, "1/12"),
    (240, "1/16"),
    (160, "1/24"),
    (120, "1/32"),
    (80, "1/48"),
    (60, "1/64"),
    (40, "1/96"),
    (20, "1/192"),
    (10, "1/384"),
    (5, "1/768"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArpParams {
    pub direction: ArpDir,
    /// 1–127 fisso, 0 = Original, 128 = Random.
    pub velocity: u8,
    pub key_lo: u8,
    pub key_hi: u8,
    /// Tick per passo (0 = None: arpeggiatore disattivato).
    pub resolution: u32,
    /// Durata delle note (0 = Original).
    pub length: u32,
    /// Attesa della divisione successiva (0 = None).
    pub snap: u32,
    pub repeat: bool,
    pub octaves: u8,
    pub crescendo: i8,
    /// Numero di controller del primo parametro (None = Off).
    pub ctrl_base: Option<u8>,
}

impl Default for ArpParams {
    fn default() -> Self {
        ArpParams { direction: ArpDir::Up, velocity: 0, key_lo: 0, key_hi: 127, resolution: 240, length: 0, snap: 0, repeat: true, octaves: 1, crescendo: 0, ctrl_base: None }
    }
}

impl ArpParams {
    /// Parametro `i` (0 Direzione … 9 Crescendo) dal valore di un controller.
    pub fn set_by_cc(&mut self, i: u8, v: u8) {
        match i {
            0 => self.direction = ArpDir::ALL[(v as usize).min(6)],
            1 => self.velocity = v,
            2 => self.key_lo = v,
            3 => self.key_hi = v,
            4 => self.resolution = if v == 0 { 0 } else { DIVISIONS[((v - 1) as usize).min(15)].0 },
            5 => self.length = if v == 0 { 0 } else { DIVISIONS[((v - 1) as usize).min(15)].0 },
            6 => self.snap = if v == 0 { 0 } else { DIVISIONS[((v - 1) as usize).min(15)].0 },
            7 => self.repeat = v >= 64,
            8 => self.octaves = v.clamp(1, 10),
            9 => self.crescendo = (v as i16 - 64) as i8,
            _ => {}
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DelayParams {
    pub thru_original: bool,
    pub repeats: u8,
    /// Ritardo tra le ripetizioni in tick (1 tick … 256 semibrevi).
    pub delay: u32,
    pub transpose: i8,
    pub velocity: i8,
}

impl Default for DelayParams {
    fn default() -> Self {
        DelayParams { thru_original: true, repeats: 3, delay: 480, transpose: 0, velocity: -10 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Priority {
    #[default]
    Last,
    Top,
    Bottom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimiterParams {
    pub voices: u8,
    pub priority: Priority,
    pub vel_min: u8,
}

impl Default for LimiterParams {
    fn default() -> Self {
        LimiterParams { voices: 4, priority: Priority::Last, vel_min: 1 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChordParams {
    /// Canale 1–16, 0 = quello originale.
    pub channel: u8,
    pub key_lo: u8,
    pub key_hi: u8,
    pub transpose: i8,
    pub key: i8,
    pub cable_split: bool,
    /// Un accordo (intervalli dalla nota d'ingresso, 0–12 note) per classe di altezza.
    pub chords: Vec<Vec<i8>>,
}

impl Default for ChordParams {
    fn default() -> Self {
        ChordParams { channel: 0, key_lo: 0, key_hi: 127, transpose: 0, key: 0, cable_split: false, chords: vec![vec![0]; 12] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GmStandard {
    #[default]
    Gm,
    Gs,
    Xg,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GmModule {
    pub volume: u8,
    pub mute: bool,
    pub program: u8,
    pub bank_msb: u8,
    pub bank_lsb: u8,
    pub knobs: [(u8, u8); 4],
}

impl Default for GmModule {
    fn default() -> Self {
        GmModule { volume: 100, mute: false, program: 0, bank_msb: 0, bank_lsb: 0, knobs: [(10, 64), (91, 40), (93, 0), (94, 0)] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GmMixerParams {
    pub port: String,
    pub channel: u8,
    pub legend: bool,
    pub bank: bool,
    pub modules: Vec<GmModule>,
    /// Controlli effetti GS/XG mostrati.
    pub fx_controls: bool,
    pub standard: GmStandard,
    pub reverb_type: u8,
    pub chorus_type: u8,
    pub reverb_time: u8,
    pub chorus_time: u8,
}

impl Default for GmMixerParams {
    fn default() -> Self {
        GmMixerParams { port: String::new(), channel: 1, legend: true, bank: true, modules: vec![GmModule::default(); 16], fx_controls: false, standard: GmStandard::Gm, reverb_type: 4, chorus_type: 2, reverb_time: 64, chorus_time: 64 }
    }
}

/// Tipi di channel strip (menu Canale dell'oggetto channel strip).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
pub enum StripType {
    #[default]
    Audio,
    Input,
    Aux,
    Instrument,
    Output,
    Bus,
    Master,
    Preview,
}

impl StripType {
    pub const ALL: [StripType; 8] = [StripType::Audio, StripType::Input, StripType::Aux, StripType::Instrument, StripType::Output, StripType::Bus, StripType::Master, StripType::Preview];
    pub fn name(self) -> &'static str {
        match self {
            StripType::Audio => "Audio",
            StripType::Input => "Input",
            StripType::Aux => "Aux",
            StripType::Instrument => "Instrument",
            StripType::Output => "Output",
            StripType::Bus => "Bus",
            StripType::Master => "Master",
            StripType::Preview => "Preview",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct StripParams {
    /// Traccia (channel strip) rappresentata.
    pub track: Option<u64>,
    pub ty: StripType,
    /// Numero del canale del tipo (Audio 1, Aux 2, Output 1-2…).
    pub number: u16,
    pub device: String,
    /// Canale MIDI che controlla il channel strip (0 = nessuno).
    pub midi_channel: u8,
    pub q_reference: bool,
    pub flex_mode: u8,
    pub show_eq: bool,
    pub show_inserts: bool,
    pub show_sends: bool,
    pub show_io: bool,
}

/// Channel strip senza traccia (Ingresso, Bus, Preview, Uscita/Master): id di riferimento usati
/// nei comandi verso il mixer (`UiCmd::StripCtl`).
pub const STRIP_REF: u64 = u64::MAX - 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripRef {
    Track(u64),
    /// Striscia d'ingresso (coppia, da 0).
    Input(usize),
    /// Canale aux che riceve il bus (da 0).
    Bus(u8),
    Preview,
    Master,
}

/// Id del channel strip dell'oggetto: la traccia, oppure il riferimento per tipo e numero (da 1).
pub fn strip_ref_id(s: &StripParams) -> Option<u64> {
    if let Some(t) = s.track {
        return Some(t);
    }
    let n = s.number.max(1) as u64 - 1;
    match s.ty {
        StripType::Input => Some(STRIP_REF + n.min(255)),
        StripType::Bus => Some(STRIP_REF + 256 + n.min(255)),
        StripType::Preview => Some(STRIP_REF + 600),
        StripType::Output | StripType::Master => Some(STRIP_REF + 601),
        _ => None,
    }
}

pub fn strip_ref(id: u64) -> StripRef {
    match id.checked_sub(STRIP_REF) {
        Some(k @ 0..=255) => StripRef::Input(k as usize),
        Some(k @ 256..=511) => StripRef::Bus((k - 256) as u8),
        Some(600) => StripRef::Preview,
        Some(601) => StripRef::Master,
        _ => StripRef::Track(id),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Instrument(InstParams),
    Multi(Box<MultiParams>),
    Mapped(Box<MappedParams>),
    TouchTracks(Box<TouchParams>),
    Fader(Box<FaderParams>),
    Alias { reference: ObjId, channel: u8, share_name: bool, share_size: bool },
    Ornament,
    GmMixer(Box<GmMixerParams>),
    MmcRecord { extra: bool, buttons: u8, armed: Vec<bool> },
    Keyboard { channel: u8, velocity: u8, lowest: u8 },
    Monitor,
    Macro { auto_fader: bool, show_all: bool, no_reset: bool, protected: bool },
    Arpeggiator(ArpParams),
    Transformer(Box<XfParams>),
    DelayLine(DelayParams),
    VoiceLimiter(LimiterParams),
    ChannelSplitter,
    ChordMemorizer(ChordParams),
    PhysicalInput,
    SequencerInput { channelize: bool },
    MidiClick,
    ChannelStrip(StripParams),
}

/// Tipi del menu Nuovo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewKind {
    Instrument,
    Multi,
    Mapped,
    TouchTracks,
    Fader(FaderStyle),
    Special(u8),
    Alias,
    Ornament,
    GmMixer,
    MmcRecord,
    Keyboard,
    Monitor,
    Macro,
    Arpeggiator,
    Transformer,
    DelayLine,
    VoiceLimiter,
    ChannelSplitter,
    ChordMemorizer,
    PhysicalInput,
    SequencerInput,
    MidiClick,
    ChannelStrip,
}

/// Fader speciali del menu Nuovo ▸ Fader ▸ Speciali (valore -1- del Meta).
pub const SPECIALS: [(u8, &str, &str); 15] = [
    (meta::CABLE_SWITCH, "Cable Switcher", "Selettore cavi"),
    (meta::ASSIGN_ALIAS, "Alias Assigner", "Assegnatore alias"),
    (meta::SCREENSET, "Go to Screenset", "Vai a screenset"),
    (meta::PROJECT, "Go to Project", "Vai a progetto"),
    (meta::MARKER, "Go to Marker", "Vai a marker"),
    (meta::STOP, "Stop Playback", "Ferma riproduzione"),
    (meta::RANGE_MIN, "Set Fader Range Minimum", "Imposta minimo intervallo fader"),
    (meta::RANGE_MAX, "Set Fader Range Maximum", "Imposta massimo intervallo fader"),
    (meta::SET_VALUE, "Set Fader Value", "Imposta valore fader (senza invio)"),
    (meta::BANG, "Bang!", "Bang!"),
    (meta::TEMPO, "Tempo Control", "Controllo tempo"),
    (meta::MAP_VALUE, "Transformer Map Value", "Valore mappa Transformer"),
    (meta::MAP_POS, "Transformer Map Position", "Posizione mappa Transformer"),
    (meta::COND_MIN, "Transformer Condition Min/Max", "Condizione Transformer min/max"),
    (meta::OP_MIN, "Transformer Operation Min/Max", "Operazione Transformer min/max"),
];

impl Kind {
    pub fn new(k: NewKind) -> Kind {
        match k {
            NewKind::Instrument => Kind::Instrument(InstParams::default()),
            NewKind::Multi => Kind::Multi(Box::default()),
            NewKind::Mapped => Kind::Mapped(Box::default()),
            NewKind::TouchTracks => Kind::TouchTracks(Box::default()),
            NewKind::Fader(s) => {
                let mut f = FaderParams { style: s, ..Default::default() };
                if s.is_button() {
                    f.range = (0, 127);
                }
                if s == FaderStyle::Text {
                    f.texts = (0..128).map(|i| i.to_string()).collect();
                }
                if s == FaderStyle::Vector {
                    f.input = Def { ty: EvType::Control, ch: 1, d1: 16 };
                    f.output = Def { ty: EvType::Control, ch: 1, d1: 17 };
                }
                Kind::Fader(Box::new(f))
            }
            NewKind::Special(n) => {
                let mut f = FaderParams { output: Def { ty: EvType::Meta, ch: 1, d1: n }, ..Default::default() };
                match n {
                    meta::CABLE_SWITCH => {
                        f.style = FaderStyle::Auto;
                        f.input = Def { ty: EvType::Control, ch: 1, d1: 0 };
                    }
                    meta::ASSIGN_ALIAS => f.range = (1, 1),
                    meta::TEMPO => {
                        f.value_as = ValueAs::Bpm;
                        f.value = 70;
                    }
                    meta::STOP | meta::BANG => {
                        f.style = FaderStyle::Buttons1;
                    }
                    _ => {}
                }
                Kind::Fader(Box::new(f))
            }
            NewKind::Alias => Kind::Alias { reference: 0, channel: 0, share_name: true, share_size: true },
            NewKind::Ornament => Kind::Ornament,
            NewKind::GmMixer => Kind::GmMixer(Box::default()),
            NewKind::MmcRecord => Kind::MmcRecord { extra: false, buttons: 8, armed: vec![false; 52] },
            NewKind::Keyboard => Kind::Keyboard { channel: 1, velocity: 100, lowest: 3 },
            NewKind::Monitor => Kind::Monitor,
            NewKind::Macro => Kind::Macro { auto_fader: false, show_all: true, no_reset: false, protected: false },
            NewKind::Arpeggiator => Kind::Arpeggiator(ArpParams::default()),
            NewKind::Transformer => Kind::Transformer(Box::default()),
            NewKind::DelayLine => Kind::DelayLine(DelayParams::default()),
            NewKind::VoiceLimiter => Kind::VoiceLimiter(LimiterParams::default()),
            NewKind::ChannelSplitter => Kind::ChannelSplitter,
            NewKind::ChordMemorizer => Kind::ChordMemorizer(ChordParams::default()),
            NewKind::PhysicalInput => Kind::PhysicalInput,
            NewKind::SequencerInput => Kind::SequencerInput { channelize: false },
            NewKind::MidiClick => Kind::MidiClick,
            NewKind::ChannelStrip => Kind::ChannelStrip(StripParams::default()),
        }
    }
    /// Nome del tipo (inglese, italiano).
    pub fn type_name(&self) -> (&'static str, &'static str) {
        match self {
            Kind::Instrument(_) => ("Instrument", "Strumento"),
            Kind::Multi(_) => ("Multi Instrument", "Multi-strumento"),
            Kind::Mapped(_) => ("Mapped Instrument", "Strumento mappato"),
            Kind::TouchTracks(_) => ("Touch Tracks", "Touch Tracks"),
            Kind::Fader(f) if f.is_switcher() => ("Cable Switcher", "Selettore cavi"),
            Kind::Fader(f) if f.is_alias_assigner() => ("Alias Assigner", "Assegnatore alias"),
            Kind::Fader(_) => ("Fader", "Fader"),
            Kind::Alias { .. } => ("Alias", "Alias"),
            Kind::Ornament => ("Ornament", "Ornamento"),
            Kind::GmMixer(_) => ("GM Mixer", "Mixer GM"),
            Kind::MmcRecord { .. } => ("MMC Record Buttons", "Pulsanti di registrazione MMC"),
            Kind::Keyboard { .. } => ("Keyboard", "Tastiera"),
            Kind::Monitor => ("Monitor", "Monitor"),
            Kind::Macro { .. } => ("Macro", "Macro"),
            Kind::Arpeggiator(_) => ("Arpeggiator", "Arpeggiatore"),
            Kind::Transformer(_) => ("Trasformatore", "Transformer"),
            Kind::DelayLine(_) => ("Delay Line", "Linea di ritardo"),
            Kind::VoiceLimiter(_) => ("Voice Limiter", "Limitatore di voci"),
            Kind::ChannelSplitter => ("Channel Splitter", "Divisore di canali"),
            Kind::ChordMemorizer(_) => ("Chord Memorizer", "Memorizzatore di accordi"),
            Kind::PhysicalInput => ("Physical Input", "Ingresso fisico"),
            Kind::SequencerInput { .. } => ("Sequencer Input", "Ingresso sequencer"),
            Kind::MidiClick => ("MIDI Click", "Clic MIDI"),
            Kind::ChannelStrip(_) => ("Channel Strip", "Channel strip"),
        }
    }
    /// Uscite speciali: ogni uscita ha un significato e si usa una sola volta.
    pub fn special_outputs(&self) -> bool {
        matches!(self, Kind::ChannelSplitter | Kind::PhysicalInput) || matches!(self, Kind::Fader(f) if f.is_switcher() || f.is_alias_assigner())
    }
    /// Oggetti con l'assegnazione diretta di uscita (menu Porta).
    pub fn port(&self) -> Option<&str> {
        match self {
            Kind::Instrument(p) => Some(&p.port),
            Kind::Multi(m) => Some(&m.base.port),
            Kind::Mapped(m) => Some(&m.base.port),
            Kind::GmMixer(g) => Some(&g.port),
            _ => None,
        }
    }
    pub fn port_mut(&mut self) -> Option<&mut String> {
        match self {
            Kind::Instrument(p) => Some(&mut p.port),
            Kind::Multi(m) => Some(&mut m.base.port),
            Kind::Mapped(m) => Some(&mut m.base.port),
            Kind::GmMixer(g) => Some(&mut g.port),
            _ => None,
        }
    }
    /// Canale MIDI (per Sostituisci per porta/canale e il Channelize del Sequencer Input).
    pub fn channel(&self) -> u8 {
        match self {
            Kind::Instrument(p) => p.channel,
            Kind::Multi(m) => m.base.channel,
            Kind::Mapped(m) => m.base.channel,
            Kind::GmMixer(g) => g.channel,
            Kind::Keyboard { channel, .. } => *channel,
            Kind::ChordMemorizer(c) => c.channel,
            Kind::Fader(f) => f.output.ch,
            _ => 0,
        }
    }
    /// Dimensioni predefinite (Ripulisci ▸ Dimensioni predefinite).
    pub fn default_size(&self) -> (i32, i32) {
        match self {
            Kind::Multi(_) => (128, 92),
            Kind::Fader(f) => match f.style {
                s if s.is_knob() => (36, 44),
                s if s.is_button() => (36, 22),
                s if s.is_numeric() => (64, 18),
                s if s.is_horizontal() => (96, 22),
                FaderStyle::Vector => (80, 80),
                _ => (24, 96),
            },
            Kind::GmMixer(_) => (520, 300),
            Kind::MmcRecord { .. } => (200, 24),
            Kind::Keyboard { .. } => (210, 48),
            Kind::Monitor => (110, 120),
            Kind::Ornament => (160, 100),
            Kind::Macro { .. } => (160, 100),
            Kind::PhysicalInput => (80, 160),
            Kind::ChannelSplitter => (64, 150),
            Kind::ChannelStrip(_) => (64, 220),
            _ => (64, 40),
        }
    }
    pub fn is_fader_like(&self) -> bool {
        matches!(self, Kind::Fader(_) | Kind::Monitor | Kind::Ornament | Kind::Keyboard { .. })
    }
}

/// Assegnazione di una traccia a un oggetto dell'Environment (menu Riassegna traccia).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Assign {
    pub track: u64,
    pub obj: ObjId,
    /// Sottocanale di un multi-strumento (0 = nessuno).
    #[serde(default)]
    pub sub: u8,
}

/// L'Environment del progetto.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Environment {
    pub layers: Vec<Layer>,
    pub objects: Vec<Object>,
    pub cables: Vec<Cable>,
    #[serde(default)]
    pub assign: Vec<Assign>,
    pub next_id: ObjId,
    #[serde(default)]
    pub next_layer: u32,
    /// Opzioni di vista globali.
    #[serde(default = "yes")]
    pub snap_positions: bool,
    #[serde(default = "yes")]
    pub show_cables: bool,
    #[serde(default = "yes")]
    pub colored_cables: bool,
    #[serde(default)]
    pub protect: bool,
}

fn yes() -> bool {
    true
}

impl Default for Environment {
    /// Environment predefinito: Physical Input → Sequencer Input (comportamento di sempre) e Clic MIDI.
    fn default() -> Self {
        let mut e = Environment {
            layers: vec![Layer { id: LAYER_ALL, name: "All Objects".into() }, Layer { id: LAYER_GLOBAL, name: "Global Objects".into() }, Layer { id: 2, name: "Clicks & Ports".into() }, Layer { id: 3, name: "Mixer".into() }, Layer { id: 4, name: "MIDI Instr.".into() }],
            objects: Vec::new(),
            cables: Vec::new(),
            assign: Vec::new(),
            next_id: 1,
            next_layer: 5,
            snap_positions: true,
            show_cables: true,
            colored_cables: true,
            protect: false,
        };
        let pi = e.add(Kind::PhysicalInput, 2, 30, 40);
        let si = e.add(Kind::SequencerInput { channelize: false }, 2, 260, 60);
        let mon = e.add(Kind::Monitor, 2, 140, 60);
        e.obj_mut(pi).unwrap().name = "Physical Input".into();
        e.obj_mut(si).unwrap().name = "Sequencer Input".into();
        e.obj_mut(mon).unwrap().name = "Input View".into();
        e.connect(pi, mon, 0, 0);
        e.connect(mon, si, 0, 0);
        let c = e.add(Kind::MidiClick, 2, 260, 160);
        e.obj_mut(c).unwrap().name = "MIDI Click".into();
        e
    }
}

impl Environment {
    pub fn obj(&self, id: ObjId) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }
    pub fn obj_mut(&mut self, id: ObjId) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id == id)
    }
    pub fn layer_name(&self, id: u32) -> String {
        self.layers.iter().find(|l| l.id == id).map(|l| l.name.clone()).unwrap_or_default()
    }
    /// Nuovo oggetto nel livello (nome = tipo).
    pub fn add(&mut self, kind: Kind, layer: u32, x: i32, y: i32) -> ObjId {
        let id = self.next_id;
        self.next_id += 1;
        let (w, h) = kind.default_size();
        let name = kind.type_name().0.to_string();
        let assignable = matches!(kind, Kind::Instrument(_) | Kind::Multi(_) | Kind::Mapped(_) | Kind::TouchTracks(_) | Kind::ChordMemorizer(_) | Kind::Arpeggiator(_) | Kind::ChannelStrip(_));
        let color = default_color(&kind);
        self.objects.push(Object { id, name, kind, layer, x, y, w, h, color, icon: 0, assignable, parent: None });
        id
    }
    /// Collega `from` (uscita `out`) a `to`. Per gli oggetti normali l'uscita è la prima libera.
    pub fn connect(&mut self, from: ObjId, to: ObjId, out: u16, sub: u8) {
        if from == to {
            return;
        }
        let special = self.obj(from).is_some_and(|o| o.kind.special_outputs());
        let out = if special {
            // Ogni uscita speciale si usa una sola volta: il nuovo cavo sostituisce il vecchio.
            self.cables.retain(|c| !(c.from == from && c.out == out));
            out
        } else {
            self.cables.iter().filter(|c| c.from == from).map(|c| c.out + 1).max().unwrap_or(0)
        };
        self.cables.push(Cable { from, out, to, sub });
    }
    /// Cavi in uscita in ordine di uscita.
    pub fn outs(&self, from: ObjId) -> Vec<&Cable> {
        let mut v: Vec<&Cable> = self.cables.iter().filter(|c| c.from == from).collect();
        v.sort_by_key(|c| c.out);
        v
    }
    /// Rinumera le uscite degli oggetti normali dopo la rimozione di un cavo.
    pub fn compact_outs(&mut self, from: ObjId) {
        if self.obj(from).is_some_and(|o| o.kind.special_outputs()) {
            return;
        }
        let mut idx: Vec<usize> = (0..self.cables.len()).filter(|&i| self.cables[i].from == from).collect();
        idx.sort_by_key(|&i| self.cables[i].out);
        for (k, i) in idx.into_iter().enumerate() {
            self.cables[i].out = k as u16;
        }
    }
    pub fn remove_cable(&mut self, i: usize) {
        if i < self.cables.len() {
            let f = self.cables.remove(i).from;
            self.compact_outs(f);
        }
    }
    /// Elimina oggetti (e i loro cavi; le macro con il contenuto).
    pub fn delete(&mut self, ids: &[ObjId]) {
        let mut all: Vec<ObjId> = ids.to_vec();
        let mut i = 0;
        while i < all.len() {
            let id = all[i];
            for o in &self.objects {
                if o.parent == Some(id) && !all.contains(&o.id) {
                    all.push(o.id);
                }
            }
            i += 1;
        }
        self.objects.retain(|o| !all.contains(&o.id));
        let froms: Vec<ObjId> = self.cables.iter().filter(|c| all.contains(&c.to)).map(|c| c.from).collect();
        self.cables.retain(|c| !all.contains(&c.from) && !all.contains(&c.to));
        for f in froms {
            self.compact_outs(f);
        }
        self.assign.retain(|a| !all.contains(&a.obj));
    }
    /// Oggetti visibili in un livello (globali compresi; nel livello Tutti tutti).
    pub fn in_layer(&self, layer: u32) -> Vec<ObjId> {
        self.objects.iter().filter(|o| layer == LAYER_ALL || o.layer == layer || o.layer == LAYER_GLOBAL).map(|o| o.id).collect()
    }
    /// Crea un livello «(senza nome)» sopra quello indicato.
    pub fn create_layer(&mut self, above: u32) -> u32 {
        let id = self.next_layer.max(2);
        self.next_layer = id + 1;
        let pos = self.layers.iter().position(|l| l.id == above).map(|p| (p + 1).max(2)).unwrap_or(self.layers.len());
        self.layers.insert(pos.min(self.layers.len()), Layer { id, name: "(unnamed)".into() });
        id
    }
    /// Elimina un livello con tutti i suoi oggetti (Tutti e Globali sono protetti).
    pub fn delete_layer(&mut self, id: u32) -> bool {
        if id <= LAYER_GLOBAL {
            return false;
        }
        let objs: Vec<ObjId> = self.objects.iter().filter(|o| o.layer == id).map(|o| o.id).collect();
        self.delete(&objs);
        self.layers.retain(|l| l.id != id);
        true
    }
    pub fn assigned(&self, track: u64) -> Option<&Assign> {
        self.assign.iter().find(|a| a.track == track)
    }
    /// Anticipo (ms, ≥ 0) degli eventi della traccia: ritardo negativo dello strumento a cui è assegnata
    /// (il motore legge le regioni in anticipo di questo tempo).
    pub fn advance_ms(&self, track: u64) -> f64 {
        let Some(a) = self.assigned(track) else { return 0.0 };
        let d = match self.obj(a.obj).map(|o| &o.kind) {
            Some(Kind::Instrument(p)) => p.delay_ms,
            Some(Kind::Multi(m)) => m.subs.get((a.sub as usize).wrapping_sub(1)).map(|s| s.p.delay_ms).filter(|d| *d != 0).unwrap_or(m.base.delay_ms),
            Some(Kind::Mapped(m)) => m.base.delay_ms,
            _ => 0,
        };
        (-(d as f64)).max(0.0)
    }
    pub fn set_assign(&mut self, track: u64, obj: Option<(ObjId, u8)>) {
        self.assign.retain(|a| a.track != track);
        if let Some((obj, sub)) = obj {
            // Il proprio channel strip è il comportamento predefinito.
            if !self.obj(obj).is_some_and(|o| matches!(&o.kind, Kind::ChannelStrip(s) if s.track == Some(track))) {
                self.assign.push(Assign { track, obj, sub });
            }
        }
    }
    /// Unico oggetto di un tipo (Physical Input, Sequencer Input, Clic MIDI).
    pub fn find_kind(&self, f: impl Fn(&Kind) -> bool) -> Option<ObjId> {
        self.objects.iter().find(|o| f(&o.kind)).map(|o| o.id)
    }
    /// Il Clic MIDI ha cavi in uscita: il clic passa dall'Environment.
    pub fn click_cabled(&self) -> Option<ObjId> {
        let c = self.find_kind(|k| matches!(k, Kind::MidiClick))?;
        self.cables.iter().any(|c2| c2.from == c).then_some(c)
    }
    /// Gestione automatica degli oggetti channel strip: un oggetto per traccia nel livello Mixer.
    pub fn sync_strips(&mut self, tracks: &[(u64, String, StripType)]) -> bool {
        let mut changed = false;
        let mixer = self.layers.iter().find(|l| l.name == "Mixer").map(|l| l.id).unwrap_or(LAYER_GLOBAL + 1);
        let before = self.objects.len();
        let mut gone = Vec::new();
        for o in &self.objects {
            if let Kind::ChannelStrip(s) = &o.kind {
                if let Some(t) = s.track {
                    if !tracks.iter().any(|x| x.0 == t) {
                        gone.push(o.id);
                    }
                }
            }
        }
        if !gone.is_empty() {
            self.delete(&gone);
            changed = true;
        }
        let mut counters: HashMap<StripType, u16> = HashMap::new();
        for (i, (id, name, ty)) in tracks.iter().enumerate() {
            let n = counters.entry(*ty).or_insert(0);
            *n += 1;
            let num = *n;
            if let Some(o) = self.objects.iter_mut().find(|o| matches!(&o.kind, Kind::ChannelStrip(s) if s.track == Some(*id))) {
                if let Kind::ChannelStrip(s) = &mut o.kind {
                    if s.ty != *ty || s.number != num {
                        s.ty = *ty;
                        s.number = num;
                        changed = true;
                    }
                }
                if o.name != *name {
                    o.name = name.clone();
                    changed = true;
                }
            } else {
                let oid = self.add(Kind::ChannelStrip(StripParams { track: Some(*id), ty: *ty, number: num, device: "Audio".into(), show_eq: true, show_inserts: true, show_sends: true, show_io: true, ..Default::default() }), mixer, 20 + i as i32 * 70, 20);
                self.obj_mut(oid).unwrap().name = name.clone();
                changed = true;
            }
        }
        changed || before != self.objects.len()
    }
    /// Oggetti della macro.
    pub fn children(&self, m: ObjId) -> Vec<ObjId> {
        self.objects.iter().filter(|o| o.parent == Some(m)).map(|o| o.id).collect()
    }
    /// Ingresso e uscita di una macro: oggetti «Macro-In»/«Macro-Out», altrimenti quello più in alto
    /// a sinistra e quello più in basso a destra.
    pub fn macro_io(&self, m: ObjId) -> (Option<ObjId>, Option<ObjId>) {
        let ch: Vec<&Object> = self.objects.iter().filter(|o| o.parent == Some(m)).collect();
        let inp = ch.iter().find(|o| o.name == "Macro-In").or_else(|| ch.iter().min_by_key(|o| (o.y + o.x, o.y))).map(|o| o.id);
        let out = ch.iter().find(|o| o.name == "Macro-Out").or_else(|| ch.iter().max_by_key(|o| (o.y + o.x, o.y))).map(|o| o.id);
        (inp, out)
    }
    /// Collega in serie gli oggetti, partendo da quello in alto a sinistra.
    pub fn cable_serially(&mut self, ids: &[ObjId]) {
        let mut v: Vec<&Object> = ids.iter().filter_map(|i| self.obj(*i)).collect();
        v.sort_by_key(|o| (o.y / 8, o.x));
        let ord: Vec<ObjId> = v.iter().map(|o| o.id).collect();
        for w in ord.windows(2) {
            if !self.cables.iter().any(|c| c.from == w[0] && c.to == w[1]) {
                self.connect(w[0], w[1], 0, 0);
            }
        }
    }
    /// Allinea gli oggetti: in riga se il secondo è a destra del primo, altrimenti in colonna.
    pub fn align(&mut self, ids: &[ObjId]) {
        let mut v: Vec<(ObjId, i32, i32, i32, i32)> = ids.iter().filter_map(|i| self.obj(*i)).map(|o| (o.id, o.x, o.y, o.w, o.h)).collect();
        if v.len() < 2 {
            return;
        }
        v.sort_by_key(|o| (o.2 + o.1, o.2));
        let first = v[0];
        let row = (v[1].1 - first.1).abs() > (v[1].2 - first.2).abs();
        if row {
            v[1..].sort_by_key(|o| o.1);
        } else {
            v[1..].sort_by_key(|o| o.2);
        }
        let (mut x, mut y) = (first.1 + first.3 + 8, first.2 + first.4 + 8);
        for o in &v[1..] {
            if let Some(ob) = self.obj_mut(o.0) {
                if row {
                    ob.x = x;
                    ob.y = first.2;
                    x += o.3 + 8;
                } else {
                    ob.y = y;
                    ob.x = first.1;
                    y += o.4 + 8;
                }
            }
        }
    }
    /// Posiziona sulla griglia invisibile.
    pub fn snap_to_grid(&mut self, ids: &[ObjId]) {
        for id in ids {
            if let Some(o) = self.obj_mut(*id) {
                o.x = snap(o.x);
                o.y = snap(o.y);
            }
        }
    }
    /// Nome con numeri: rinominando un oggetto con un nome che finisce in cifra, gli altri
    /// oggetti selezionati prendono i numeri successivi (in ordine dall'alto a sinistra).
    pub fn rename_numbered(&mut self, ids: &[ObjId], first: ObjId, name: &str) {
        let digits: String = name.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
        if let Some(o) = self.obj_mut(first) {
            o.name = name.to_string();
        }
        if digits.is_empty() || ids.len() < 2 {
            return;
        }
        let stem = &name[..name.len() - digits.len()];
        let mut n: u64 = digits.parse().unwrap_or(1);
        let mut v: Vec<(ObjId, i32, i32)> = ids.iter().filter(|i| **i != first).filter_map(|i| self.obj(*i)).map(|o| (o.id, o.y / 8, o.x)).collect();
        v.sort_by_key(|o| (o.1, o.2));
        for (id, _, _) in v {
            n += 1;
            if let Some(o) = self.obj_mut(id) {
                o.name = format!("{stem}{n}");
            }
        }
    }
    /// Oggetti usati: assegnati a tracce o collegati con cavi a quelli assegnati.
    pub fn used(&self, tracks: &[u64]) -> Vec<ObjId> {
        let mut used: Vec<ObjId> = self.assign.iter().filter(|a| tracks.contains(&a.track)).map(|a| a.obj).collect();
        for o in &self.objects {
            if let Kind::ChannelStrip(s) = &o.kind {
                if s.track.is_some_and(|t| tracks.contains(&t)) && !self.assign.iter().any(|a| Some(a.track) == s.track) {
                    used.push(o.id);
                }
            }
        }
        let mut i = 0;
        while i < used.len() {
            let id = used[i];
            for c in &self.cables {
                for (a, b) in [(c.from, c.to), (c.to, c.from)] {
                    if a == id && !used.contains(&b) {
                        used.push(b);
                    }
                }
            }
            i += 1;
        }
        used
    }
}

/// Griglia invisibile delle posizioni (Aggancia posizioni).
pub const GRID: i32 = 8;
pub fn snap(v: i32) -> i32 {
    ((v as f32 / GRID as f32).round() as i32) * GRID
}

fn default_color(k: &Kind) -> [u8; 3] {
    match k {
        Kind::Instrument(_) | Kind::Multi(_) | Kind::Mapped(_) => [120, 170, 230],
        Kind::Fader(_) => [200, 200, 200],
        Kind::Transformer(_) | Kind::Arpeggiator(_) | Kind::DelayLine(_) | Kind::VoiceLimiter(_) | Kind::ChordMemorizer(_) => [230, 170, 90],
        Kind::PhysicalInput | Kind::SequencerInput { .. } | Kind::MidiClick => [140, 200, 140],
        Kind::Ornament => [90, 90, 110],
        Kind::ChannelStrip(_) => [150, 150, 170],
        _ => [180, 180, 200],
    }
}

// ───────────────────────────── nomi GM ─────────────────────────────

/// Nomi dei 128 programmi General MIDI (standard pubblico).
pub const GM_PROGRAMS: [&str; 128] = [
    "Acoustic Grand Piano", "Bright Acoustic Piano", "Electric Grand Piano", "Honky-tonk Piano", "Electric Piano 1", "Electric Piano 2", "Harpsichord", "Clavinet",
    "Celesta", "Glockenspiel", "Music Box", "Vibraphone", "Marimba", "Xylophone", "Tubular Bells", "Dulcimer",
    "Drawbar Organ", "Percussive Organ", "Rock Organ", "Church Organ", "Reed Organ", "Accordion", "Harmonica", "Tango Accordion",
    "Acoustic Guitar (nylon)", "Acoustic Guitar (steel)", "Electric Guitar (jazz)", "Electric Guitar (clean)", "Electric Guitar (muted)", "Overdriven Guitar", "Distortion Guitar", "Guitar Harmonics",
    "Acoustic Bass", "Electric Bass (finger)", "Electric Bass (pick)", "Fretless Bass", "Slap Bass 1", "Slap Bass 2", "Synth Bass 1", "Synth Bass 2",
    "Violin", "Viola", "Cello", "Contrabass", "Tremolo Strings", "Pizzicato Strings", "Orchestral Harp", "Timpani",
    "String Ensemble 1", "String Ensemble 2", "Synth Strings 1", "Synth Strings 2", "Choir Aahs", "Voice Oohs", "Synth Voice", "Orchestra Hit",
    "Trumpet", "Trombone", "Tuba", "Muted Trumpet", "French Horn", "Brass Section", "Synth Brass 1", "Synth Brass 2",
    "Soprano Sax", "Alto Sax", "Tenor Sax", "Baritone Sax", "Oboe", "English Horn", "Bassoon", "Clarinet",
    "Piccolo", "Flute", "Recorder", "Pan Flute", "Blown Bottle", "Shakuhachi", "Whistle", "Ocarina",
    "Lead 1 (square)", "Lead 2 (sawtooth)", "Lead 3 (calliope)", "Lead 4 (chiff)", "Lead 5 (charang)", "Lead 6 (voice)", "Lead 7 (fifths)", "Lead 8 (bass + lead)",
    "Pad 1 (new age)", "Pad 2 (warm)", "Pad 3 (polysynth)", "Pad 4 (choir)", "Pad 5 (bowed)", "Pad 6 (metallic)", "Pad 7 (halo)", "Pad 8 (sweep)",
    "FX 1 (rain)", "FX 2 (soundtrack)", "FX 3 (crystal)", "FX 4 (atmosphere)", "FX 5 (brightness)", "FX 6 (goblins)", "FX 7 (echoes)", "FX 8 (sci-fi)",
    "Sitar", "Banjo", "Shamisen", "Koto", "Kalimba", "Bagpipe", "Fiddle", "Shanai",
    "Tinkle Bell", "Agogo", "Steel Drums", "Woodblock", "Taiko Drum", "Melodic Tom", "Synth Drum", "Reverse Cymbal",
    "Guitar Fret Noise", "Breath Noise", "Seashore", "Bird Tweet", "Telephone Ring", "Helicopter", "Applause", "Gunshot",
];

/// Set di batteria GM/GS sul canale 10 (programma, nome).
pub const GM_DRUM_KITS: [(u8, &str); 9] = [(0, "Standard"), (8, "Room"), (16, "Power"), (24, "Electronic"), (25, "TR-808"), (32, "Jazz"), (40, "Brush"), (48, "Orchestra"), (56, "SFX")];

/// Nomi GM delle note di batteria (35–81).
pub fn gm_drum_name(n: u8) -> Option<&'static str> {
    const D: [&str; 47] = [
        "Acoustic BD", "Bass Drum 1", "Side Stick", "Acoustic SD", "Hand Clap", "Electric SD", "Low Floor Tom", "Closed HH", "High Floor Tom", "Pedal HH", "Low Tom", "Open HH",
        "Low-Mid Tom", "Hi-Mid Tom", "Crash Cym 1", "High Tom", "Ride Cym 1", "Chinese Cym", "Ride Bell", "Tambourine", "Splash Cym", "Cowbell", "Crash Cym 2", "Vibraslap",
        "Ride Cym 2", "Hi Bongo", "Low Bongo", "Mute Hi Conga", "Open Hi Conga", "Low Conga", "High Timbale", "Low Timbale", "High Agogo", "Low Agogo", "Cabasa", "Maracas",
        "Short Whistle", "Long Whistle", "Short Guiro", "Long Guiro", "Claves", "Hi Wood Block", "Low Wood Block", "Mute Cuica", "Open Cuica", "Mute Triangle", "Open Triangle",
    ];
    (35..=81).contains(&n).then(|| D[(n - 35) as usize])
}

// ───────────────────────────── messaggi di banco ─────────────────────────────

/// Messaggi inviati al cambio di banco (formato scelto o elenco personalizzato).
pub fn bank_events(p: &InstParams, bank: u8, ch: u8) -> Vec<Ev> {
    let c = if ch == 0 { 0 } else { ch.clamp(1, 16) - 1 };
    let std = vec![Ev::cc(c, 32, bank & 127)];
    match p.bank_format {
        BankFormat::Cc32 => std,
        BankFormat::Cc0 => vec![Ev::cc(c, 0, bank & 127)],
        BankFormat::Cc0Cc32 => vec![Ev::cc(c, 0, 0), Ev::cc(c, 32, bank & 127)],
        BankFormat::ProgramBank => vec![Ev::new(EvType::Program, c, 0, bank & 127)],
        BankFormat::None => Vec::new(),
        BankFormat::Custom => {
            let mut v: Vec<&BankMsg> = p.custom_banks.iter().filter(|m| m.bank == bank).collect();
            if v.is_empty() {
                return std;
            }
            v.sort_by_key(|m| m.order);
            v.into_iter()
                .map(|m| if m.ty == EvType::SysEx { Ev { ty: EvType::SysEx, sysex: m.sysex.clone(), ..Default::default() } } else { Ev::new(m.ty, c, m.d1, m.d2) })
                .collect()
        }
    }
}

/// Banchi predefiniti dei messaggi personalizzati: CC #0 con il numero di banco (0–15).
pub fn default_custom_banks() -> Vec<BankMsg> {
    (0..16).map(|b| BankMsg { bank: b, order: 0, ty: EvType::Control, d1: 0, d2: b, sysex: Vec::new() }).collect()
}

/// Eventi di Programma/Volume/Pan attivi (inviati alla selezione della traccia con Alt e
/// subito quando cambiano i valori con la casella attiva).
pub fn inst_setup(p: &InstParams, ch: u8) -> Vec<Ev> {
    let c = if ch == 0 { 0 } else { ch.clamp(1, 16) - 1 };
    let mut v = Vec::new();
    if p.program_on {
        if p.bank >= 0 {
            v.extend(bank_events(p, p.bank as u8, ch));
        }
        v.push(Ev::new(EvType::Program, c, 0, p.program & 127));
    }
    if p.volume_on {
        v.push(Ev::cc(c, 7, p.volume & 127));
    }
    if p.pan_on {
        v.push(Ev::cc(c, 10, p.pan & 127));
    }
    v
}

/// Messaggi del mixer GM: volume (CC7, 0 se muto), programma con banco MSB/LSB, manopole.
pub fn gm_module_events(g: &GmMixerParams, i: usize) -> Vec<Ev> {
    let Some(m) = g.modules.get(i) else { return Vec::new() };
    let c = ((g.channel.clamp(1, 16) - 1) as usize + i).min(15) as u8;
    let mut v = vec![Ev::cc(c, 0, m.bank_msb), Ev::cc(c, 32, m.bank_lsb), Ev::new(EvType::Program, c, 0, m.program), Ev::cc(c, 7, if m.mute { 0 } else { m.volume })];
    for (cc, val) in m.knobs {
        v.push(Ev::cc(c, cc, val));
    }
    v
}

fn sysex(b: &[u8]) -> Ev {
    Ev { ty: EvType::SysEx, sysex: b.to_vec(), ..Default::default() }
}

/// Pulsante Reset del mixer GM: GM/GS/XG On e controller a riposo su tutti i canali.
pub fn gm_reset(g: &GmMixerParams) -> Vec<Ev> {
    let mut v = vec![match g.standard {
        GmStandard::Gm => sysex(&[0xF0, 0x7E, 0x7F, 0x09, 0x01, 0xF7]),
        GmStandard::Gs => sysex(&[0xF0, 0x41, 0x10, 0x42, 0x12, 0x40, 0x00, 0x7F, 0x00, 0x41, 0xF7]),
        GmStandard::Xg => sysex(&[0xF0, 0x43, 0x10, 0x4C, 0x00, 0x00, 0x7E, 0x00, 0xF7]),
    }];
    for c in 0..16 {
        v.push(Ev::cc(c, 121, 0));
    }
    v
}

/// Effetti GS/XG: tipo di riverbero e chorus e tempo.
pub fn gm_fx(g: &GmMixerParams) -> Vec<Ev> {
    let roland = |addr: [u8; 3], val: u8| {
        let mut d = vec![0x41, 0x10, 0x42, 0x12, addr[0], addr[1], addr[2], val];
        let cs = Checksum::Roland.compute(&d).unwrap_or(0);
        d.insert(0, 0xF0);
        d.push(cs);
        d.push(0xF7);
        sysex(&d)
    };
    match g.standard {
        GmStandard::Gm => Vec::new(),
        GmStandard::Gs => vec![roland([0x40, 0x01, 0x30], g.reverb_type & 7), roland([0x40, 0x01, 0x34], g.reverb_time & 127), roland([0x40, 0x01, 0x38], g.chorus_type & 7), roland([0x40, 0x01, 0x3D], g.chorus_time & 127)],
        GmStandard::Xg => vec![
            sysex(&[0xF0, 0x43, 0x10, 0x4C, 0x02, 0x01, 0x00, g.reverb_type & 127, 0x00, 0xF7]),
            sysex(&[0xF0, 0x43, 0x10, 0x4C, 0x02, 0x01, 0x02, g.reverb_time & 127, 0xF7]),
            sysex(&[0xF0, 0x43, 0x10, 0x4C, 0x02, 0x01, 0x20, g.chorus_type & 127, 0x00, 0xF7]),
            sysex(&[0xF0, 0x43, 0x10, 0x4C, 0x02, 0x01, 0x22, g.chorus_time & 127, 0xF7]),
        ],
    }
}

/// MMC «Track Record Ready»: bitmap V, (riservato), TC, A1, A2, tracce 1… (7 bit per byte).
pub fn mmc_record(extra: bool, armed: &[bool], buttons: usize) -> Ev {
    let total = buttons + 5;
    let mut bits = vec![false; total];
    if extra {
        for (i, b) in [0usize, 2, 3, 4].iter().enumerate() {
            bits[*b] = armed.get(buttons + i).copied().unwrap_or(false);
        }
    }
    for t in 0..buttons {
        bits[5 + t] = armed.get(t).copied().unwrap_or(false);
    }
    let bytes: Vec<u8> = bits.chunks(7).map(|c| c.iter().enumerate().fold(0u8, |a, (i, b)| a | ((*b as u8) << i))).collect();
    let mut d = vec![0xF0, 0x7F, 0x7F, 0x06, 0x40, (bytes.len() + 2) as u8, 0x4F, bytes.len() as u8];
    d.extend(bytes);
    d.push(0xF7);
    sysex(&d)
}

// ───────────────────────────── elaborazione ─────────────────────────────

/// Comandi per l'interfaccia generati dai meta event (o dai channel strip controllati via MIDI).
#[derive(Clone, Debug, PartialEq)]
pub enum UiCmd {
    Screenset(u8),
    Project(u8),
    Marker(u8),
    Stop,
    /// Tempo in bpm (fader Controllo tempo: valore + 50).
    Tempo(f64),
    /// Volume (CC7), pan (CC10) o parametro di automazione (evento Fader) del channel strip.
    StripCtl { track: u64, param: u8, value: u8, fader: bool },
}

/// Uscita del grafo. `at` = istante (tick dell'orologio dell'Environment).
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// Alla porta MIDI ("*" = tutte).
    Port { port: String, ev: Ev, at: f64 },
    /// Al Sequencer Input: va alla traccia selezionata (e si registra).
    Seq { ev: Ev, channelize: bool, at: f64 },
    /// Al channel strip (strumento) di una traccia.
    Strip { track: u64, ev: Ev, at: f64 },
    /// Regione suonata da Touch Tracks: va alla traccia della regione come in riproduzione.
    TrackPlay { track: u64, ev: Ev, at: f64 },
    /// Dati dei fader da registrare sulla traccia selezionata.
    Record { ev: Ev, at: f64 },
    Ui(UiCmd),
}

/// Contesto di una chiamata: Environment, progetto (regioni dei Touch Tracks) e tempi.
pub struct Ctx<'a> {
    pub env: &'a Environment,
    pub regions: &'a dyn Fn(u64) -> Option<RegionData>,
    /// Orologio dell'Environment (tick, sempre crescente).
    pub now: f64,
    /// Posizione del brano (tick) corrispondente a `now`.
    pub song: f64,
    pub playing: bool,
    /// Canale (1–16) dell'oggetto della traccia selezionata (Channelize).
    pub focus_channel: u8,
}

/// Note di una regione (o cartella) per Touch Tracks: (traccia, inizio, durata, nota, velocity).
#[derive(Clone, Debug, Default)]
pub struct RegionData {
    pub notes: Vec<(u64, u64, u64, u8, u8)>,
    pub length: u64,
}

fn no_regions(_: u64) -> Option<RegionData> {
    None
}
pub static NO_REGIONS: fn(u64) -> Option<RegionData> = no_regions;

#[derive(Clone, Debug, Default)]
struct ArpState {
    held: Vec<(u8, u8, u8, u64)>,
    order: u64,
    step: usize,
    pass: u32,
    next_at: Option<f64>,
    done: bool,
    seed: u64,
}

#[derive(Clone, Debug)]
struct Player {
    obj: ObjId,
    key: u8,
    group: u8,
    start_at: f64,
    looping: bool,
    gate: bool,
    transpose: i8,
    vel_scale: f64,
    data: RegionData,
    cursor: usize,
    lap: u64,
    sounding: Vec<(u64, u8, f64)>,
    stop_at: Option<f64>,
}

#[derive(Clone, Debug)]
struct Pending {
    at: f64,
    from: ObjId,
    outlet: Option<u16>,
    ev: Ev,
}

/// Stato in tempo reale dell'Environment (valori dei fader, arpeggiatori, ritardi, Monitor…).
#[derive(Default)]
pub struct Runtime {
    pub values: HashMap<ObjId, i32>,
    pub values2: HashMap<ObjId, i32>,
    /// Oggetti modificati dai meta event e dai controller (riportati nel progetto dall'interfaccia).
    pub patched: HashMap<ObjId, Kind>,
    pub switch_pos: HashMap<ObjId, u16>,
    pub monitors: HashMap<ObjId, VecDeque<Ev>>,
    /// Note tenute (oggetti Tastiera e ingresso del Chord Memorizer per «Ascolta»).
    pub keys: HashMap<ObjId, [u8; 128]>,
    pub out: Vec<Out>,
    pending: Vec<Pending>,
    arps: HashMap<ObjId, ArpState>,
    limiters: HashMap<ObjId, Vec<(u8, u8)>>,
    chords: HashMap<(ObjId, u8, u8), Vec<(u8, u8, Option<u16>)>>,
    players: Vec<Player>,
    alt: HashMap<ObjId, bool>,
    last_serial: HashMap<ObjId, u32>,
    msb14: HashMap<ObjId, u8>,
    serial: u32,
    rng: u64,
    at: f64,
    pub dirty: bool,
}

const MAX_DEPTH: u32 = 48;

impl Runtime {
    pub fn new() -> Runtime {
        Runtime { rng: 0x2545F4914F6CDD1D, ..Default::default() }
    }
    fn rnd(&mut self) -> u64 {
        if self.rng == 0 {
            self.rng = 0x2545F4914F6CDD1D;
        }
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }
    fn next_serial(&mut self) -> u32 {
        self.serial = self.serial.wrapping_add(1).max(1);
        self.serial
    }
    /// Tipo efficace (eventuali modifiche in tempo reale).
    fn kind<'a>(&'a self, env: &'a Environment, id: ObjId) -> Option<&'a Kind> {
        self.patched.get(&id).or_else(|| env.obj(id).map(|o| &o.kind))
    }
    pub fn value(&self, env: &Environment, id: ObjId) -> i32 {
        if let Some(v) = self.values.get(&id) {
            return *v;
        }
        match self.kind(env, id) {
            Some(Kind::Fader(f)) => f.value,
            _ => 0,
        }
    }
    fn patch(&mut self, env: &Environment, id: ObjId, f: impl FnOnce(&mut Kind)) {
        let mut k = match self.kind(env, id) {
            Some(k) => k.clone(),
            None => return,
        };
        f(&mut k);
        self.patched.insert(id, k);
        self.dirty = true;
    }
    /// Nuovo progetto: le modifiche in tempo reale già riportate (o sovrascritte dall'utente) si scartano.
    pub fn on_project(&mut self, old: &Environment, new: &Environment) {
        self.patched.retain(|id, k| {
            let (o, n) = (old.obj(*id).map(|o| &o.kind), new.obj(*id).map(|o| &o.kind));
            n.is_some() && n != Some(k) && o == n
        });
        for o in &new.objects {
            if let Kind::Fader(f) = &o.kind {
                let changed = match old.obj(o.id).map(|x| &x.kind) {
                    Some(Kind::Fader(of)) => of.value != f.value,
                    _ => true,
                };
                if changed {
                    self.values.insert(o.id, f.value);
                }
            }
        }
        let alive: Vec<ObjId> = new.objects.iter().map(|o| o.id).collect();
        self.values.retain(|id, _| alive.contains(id));
        self.monitors.retain(|id, _| alive.contains(id));
        self.arps.retain(|id, _| alive.contains(id));
    }

    // ── ingressi ──

    /// Evento dalle porte MIDI: entra dal Physical Input (uscita della porta se collegata, altrimenti SUM).
    pub fn input(&mut self, ctx: &Ctx, port: Option<u8>, mut ev: Ev) {
        self.at = ctx.now;
        let Some(pi) = ctx.env.find_kind(|k| matches!(k, Kind::PhysicalInput)) else { return };
        ev.from_phys = true;
        ev.port = port;
        ev.serial = self.next_serial();
        let out = port.map(|p| p as u16 + 1).filter(|o| ctx.env.cables.iter().any(|c| c.from == pi && c.out == *o)).unwrap_or(0);
        self.emit(ctx, pi, Some(out), ev, 0);
    }
    /// Eventi di una traccia assegnata a un oggetto (dal vivo e dalle regioni).
    pub fn track_event(&mut self, ctx: &Ctx, track: u64, mut ev: Ev) -> bool {
        let Some(a) = ctx.env.assigned(track).cloned() else { return false };
        self.at = ctx.now;
        ev.serial = self.next_serial();
        self.send_to(ctx, a.obj, a.sub, ev, 0);
        true
    }
    /// Evento generato dall'oggetto stesso (mouse, Clic MIDI, invio dei valori…).
    pub fn from_object(&mut self, ctx: &Ctx, obj: ObjId, mut ev: Ev) {
        self.at = ctx.now;
        ev.serial = self.next_serial();
        self.emit(ctx, obj, None, ev, 0);
    }
    /// Evento consegnato all'ingresso di un oggetto.
    pub fn deliver(&mut self, ctx: &Ctx, obj: ObjId, mut ev: Ev) {
        self.at = ctx.now;
        ev.serial = self.next_serial();
        self.send_to(ctx, obj, 0, ev, 0);
    }

    /// Fader mosso con il mouse (`release` = rilascio: unico invio con il filtro Shot).
    pub fn ui_fader(&mut self, ctx: &Ctx, obj: ObjId, v: i32, v2: Option<i32>, release: bool) {
        self.at = ctx.now;
        let Some(Kind::Fader(f)) = self.kind(ctx.env, obj).cloned() else { return };
        let f = self.alias_fader(ctx.env, obj, *f);
        self.values.insert(obj, v);
        if let Some(v2) = v2 {
            self.values2.insert(obj, v2);
        }
        self.dirty = true;
        if f.filter == FaderFilter::Shot && !release {
            return;
        }
        if f.muted && f.style == FaderStyle::VerticalMute {
            return;
        }
        if f.is_switcher() {
            let n = self.positions(ctx.env, obj);
            let p = self.switch_pos.get(&obj).copied().unwrap_or(0);
            self.switch_pos.insert(obj, (p + 1) % n.max(1));
            return;
        }
        if f.is_alias_assigner() {
            self.assign_alias(ctx, obj, &f, v);
            return;
        }
        let serial = self.next_serial();
        let evs = if f.style == FaderStyle::Vector {
            let h = v2.unwrap_or_else(|| self.values2.get(&obj).copied().unwrap_or(0));
            if f.input == f.output {
                let q = f.vector_quad(h, v);
                (0..4).map(|i| { let mut e = f.input.make(q[i]); e.ch = (e.ch + i as u8).min(15); e }).collect()
            } else {
                vec![f.input.make(v), f.output.make(h)]
            }
        } else {
            self.fader_out(&f, v)
        };
        for mut e in evs {
            e.serial = serial;
            self.last_serial.insert(obj, serial);
            self.meta_ui(&e);
            if e.ty != EvType::Meta && e.ty != EvType::SysEx {
                self.out.push(Out::Record { ev: e.clone(), at: self.at });
            }
            self.emit(ctx, obj, None, e, 0);
        }
    }
    /// Pulsante Mute dello stile Vertical/Mute: muto invia 0, togliendolo invia il valore attuale.
    pub fn ui_mute(&mut self, ctx: &Ctx, obj: ObjId, mute: bool) {
        self.at = ctx.now;
        let env = ctx.env;
        self.patch(env, obj, |k| {
            if let Kind::Fader(f) = k {
                f.muted = mute;
            }
        });
        let Some(Kind::Fader(f)) = self.kind(env, obj).cloned() else { return };
        let v = if mute { 0 } else { self.value(env, obj) };
        for e in self.fader_out(&f, v) {
            self.from_object(ctx, obj, e);
        }
    }
    /// Invia i valori attuali dei fader (tutti o quelli indicati).
    pub fn send_faders(&mut self, ctx: &Ctx, ids: Option<&[ObjId]>) {
        let list: Vec<ObjId> = ctx.env.objects.iter().filter(|o| matches!(o.kind, Kind::Fader(_)) && ids.is_none_or(|v| v.contains(&o.id))).map(|o| o.id).collect();
        for id in list {
            if let Some(Kind::Fader(f)) = self.kind(ctx.env, id) {
                if f.is_switcher() || f.is_alias_assigner() || f.output.ty == EvType::Meta {
                    continue;
                }
            }
            let v = self.value(ctx.env, id);
            self.ui_fader(ctx, id, v, None, true);
        }
    }
    /// Reimposta i fader selezionati a zero e trasmette il valore.
    pub fn reset_faders(&mut self, ctx: &Ctx, ids: &[ObjId]) {
        for id in ids {
            if matches!(self.kind(ctx.env, *id), Some(Kind::Fader(_))) {
                self.ui_fader(ctx, *id, 0, Some(0), true);
            }
        }
    }
    /// Nota dalla tastiera su schermo (oggetto Tastiera): canale e velocity dell'oggetto.
    pub fn ui_note(&mut self, ctx: &Ctx, obj: ObjId, pitch: u8, on: bool) {
        let Some(Kind::Keyboard { channel, velocity, .. }) = self.kind(ctx.env, obj).cloned() else { return };
        let k = self.keys.entry(obj).or_insert([0; 128]);
        k[pitch as usize & 127] = if on { velocity } else { 0 };
        self.dirty = true;
        let e = Ev::note(channel.clamp(1, 16) - 1, pitch, if on { velocity.max(1) } else { 0 });
        self.out.push(Out::Record { ev: e.clone(), at: ctx.now });
        self.from_object(ctx, obj, e);
    }

    // ── tempo ──

    /// Eventi programmati fino a `until` (ripetizioni, arpeggi, regioni dei Touch Tracks).
    pub fn tick(&mut self, ctx: &Ctx, until: f64) {
        // Arpeggiatori.
        let ids: Vec<ObjId> = self.arps.keys().copied().collect();
        for id in ids {
            self.arp_run(ctx, id, until);
        }
        self.players_run(ctx, until);
        loop {
            let Some(i) = (0..self.pending.len()).filter(|&i| self.pending[i].at < until).min_by(|a, b| self.pending[*a].at.total_cmp(&self.pending[*b].at)) else { break };
            let p = self.pending.swap_remove(i);
            self.at = p.at;
            self.emit(ctx, p.from, p.outlet, p.ev, 0);
        }
    }
    /// Tutte le note sospese si spengono (stop / Panico).
    pub fn reset(&mut self) {
        self.pending.clear();
        self.arps.clear();
        self.limiters.clear();
        self.chords.clear();
        self.players.clear();
    }
    pub fn has_work(&self) -> bool {
        !self.pending.is_empty() || !self.arps.is_empty() || !self.players.is_empty()
    }

    // ── grafo ──

    fn later(&mut self, from: ObjId, outlet: Option<u16>, ev: Ev, delay: f64) {
        self.pending.push(Pending { at: self.at + delay.max(0.0), from, outlet, ev });
    }

    /// Uscita di un oggetto: ai cavi dell'uscita (None = tutti) e alla porta diretta.
    fn emit(&mut self, ctx: &Ctx, from: ObjId, outlet: Option<u16>, ev: Ev, depth: u32) {
        if depth > MAX_DEPTH {
            return;
        }
        let env = ctx.env;
        let Some(obj) = env.obj(from) else { return };
        let cables: Vec<(ObjId, u8)> = env.cables.iter().filter(|c| c.from == from && outlet.is_none_or(|o| c.out == o)).map(|c| (c.to, c.sub)).collect();
        for (to, sub) in &cables {
            self.send_to(ctx, *to, *sub, ev.clone(), depth + 1);
        }
        // Uscita diretta (triangolo pieno): con o senza cavi.
        if outlet.is_none_or(|o| o == 0) {
            if let Some(port) = self.kind(env, from).and_then(|k| k.port()) {
                if !port.is_empty() && ev.ty != EvType::Meta && ev.ty != EvType::Fader {
                    self.out.push(Out::Port { port: port.to_string(), ev: ev.clone(), at: self.at });
                }
            }
        }
        // Uscita della macro e fader collegati automaticamente (Auto Fader).
        if let Some(m) = obj.parent {
            if env.macro_io(m).1 == Some(from) {
                self.emit(ctx, m, outlet, ev.clone(), depth + 1);
            }
            if let Some(Kind::Macro { auto_fader: true, .. }) = env.obj(m).map(|o| &o.kind) {
                if matches!(obj.kind, Kind::Fader(_)) {
                    let mut f: Vec<&Object> = env.objects.iter().filter(|o| o.parent == Some(m) && matches!(o.kind, Kind::Fader(_))).collect();
                    f.sort_by_key(|o| (o.y / 8, o.x));
                    if let Some(p) = f.iter().position(|o| o.id == from) {
                        if let Some(n) = f.get(p + 1) {
                            let n = n.id;
                            self.send_to(ctx, n, 0, ev, depth + 1);
                        }
                    }
                }
            }
        }
    }

    fn positions(&self, env: &Environment, obj: ObjId) -> u16 {
        env.cables.iter().filter(|c| c.from == obj).map(|c| c.out + 1).max().unwrap_or(0) + 1
    }

    fn alias_fader(&self, env: &Environment, obj: ObjId, mut f: FaderParams) -> FaderParams {
        if let Some(Kind::Alias { channel, .. }) = env.obj(obj).map(|o| &o.kind) {
            if *channel > 0 {
                f.input.ch = *channel;
                f.output.ch = *channel;
            }
        }
        f
    }

    fn meta_ui(&mut self, e: &Ev) {
        if e.ty != EvType::Meta {
            return;
        }
        let c = match e.d1 {
            meta::SCREENSET => UiCmd::Screenset(e.d2),
            meta::PROJECT => UiCmd::Project(e.d2),
            meta::MARKER => UiCmd::Marker(e.d2),
            meta::STOP => UiCmd::Stop,
            meta::TEMPO => UiCmd::Tempo(e.d2 as f64 + 50.0),
            _ => return,
        };
        self.out.push(Out::Ui(c));
    }

    /// Eventi d'uscita di un fader con il valore `v`.
    fn fader_out(&self, f: &FaderParams, v: i32) -> Vec<Ev> {
        let d = f.output;
        match d.ty {
            EvType::SysEx => f.sysex.iter().map(|m| m.build(v, f.range.1)).collect(),
            EvType::Note => {
                let on = d.make(v.max(1));
                let mut off = on.clone();
                off.d2 = 0;
                vec![on, off]
            }
            EvType::Control if f.bit14() => {
                let v = v.clamp(0, 16383);
                let c = d.ch.clamp(1, 16) - 1;
                vec![Ev::cc(c, d.d1, (v >> 7) as u8), Ev::cc(c, (d.d1 + 32).min(127), (v & 127) as u8)]
            }
            EvType::PitchBend if f.bit14() => {
                let v = v.clamp(0, 16383);
                vec![Ev::new(EvType::PitchBend, d.ch.clamp(1, 16) - 1, (v & 127) as u8, (v >> 7) as u8)]
            }
            _ => vec![d.make(v)],
        }
    }

    fn assign_alias(&mut self, ctx: &Ctx, obj: ObjId, f: &FaderParams, v: i32) {
        let outs: Vec<ObjId> = ctx.env.outs(obj).iter().map(|c| c.to).collect();
        let n = (f.range.1 - f.range.0 + 2).max(2) as usize;
        let idx = (v - f.range.0 + 1).max(1) as usize;
        for chunk in outs.chunks(n) {
            let alias = chunk[0];
            if let Some(&orig) = chunk.get(idx) {
                if matches!(ctx.env.obj(alias).map(|o| &o.kind), Some(Kind::Alias { .. })) {
                    self.patch(ctx.env, alias, |k| {
                        if let Kind::Alias { reference, .. } = k {
                            *reference = orig;
                        }
                    });
                }
            }
        }
    }

    /// Ingresso di un oggetto.
    fn send_to(&mut self, ctx: &Ctx, to: ObjId, sub: u8, ev: Ev, depth: u32) {
        if depth > MAX_DEPTH {
            return;
        }
        let env = ctx.env;
        let Some(obj) = env.obj(to) else { return };
        // Alias: si comporta come l'originale, con il canale proprio (eventi non fader).
        let (kid, mut ev) = match self.kind(env, to) {
            Some(Kind::Alias { reference, channel, .. }) => {
                let mut e = ev;
                if *channel > 0 && !matches!(self.kind(env, *reference), Some(Kind::Fader(_))) && e.ty != EvType::SysEx && e.ty != EvType::Meta {
                    e.ch = channel - 1;
                }
                (*reference, e)
            }
            _ => (to, ev),
        };
        let Some(kind) = self.kind(env, kid).cloned() else { return };
        let at = self.at;
        match kind {
            Kind::Macro { .. } => {
                if let (Some(i), _) = env.macro_io(to) {
                    self.send_to(ctx, i, sub, ev, depth + 1);
                }
            }
            Kind::Instrument(p) => {
                if let Some((e, d)) = inst_process(&p, ev) {
                    self.out_delayed(ctx, to, None, e, d, depth);
                }
            }
            Kind::Multi(m) => {
                let s = if sub > 0 { sub } else { ev.ch + 1 };
                if let Some(sc) = m.subs.get(s as usize - 1) {
                    let mut p = sc.p.clone();
                    p.channel = s;
                    p.port = m.base.port.clone();
                    if let Some((e, d)) = inst_process(&p, ev) {
                        self.out_delayed(ctx, to, None, e, d, depth);
                    }
                }
            }
            Kind::Mapped(m) => {
                let base = if m.base.channel == 0 { None } else { Some(m.base.channel - 1) };
                if ev.ty == EvType::Note {
                    let n = &m.notes[ev.d1 as usize & 127];
                    ev.d1 = n.out_note & 127;
                    if ev.d2 > 0 {
                        ev.d2 = (ev.d2 as i16 + n.velocity as i16 + m.base.velocity as i16).clamp(1, 127) as u8;
                    }
                    ev.ch = if n.channel > 0 { n.channel - 1 } else { base.unwrap_or(ev.ch) };
                    let cable = n.cable.max(1) as u16 - 1;
                    let ncab = env.cables.iter().filter(|c| c.from == to).count() as u16;
                    if cable > 0 && cable >= ncab {
                        return; // cavo inesistente: la nota non esce
                    }
                    let d = m.base.delay_ms.max(0) as f64;
                    self.out_delayed(ctx, to, Some(cable), ev, d, depth);
                } else {
                    if let Some(b) = base {
                        if ev.ty != EvType::SysEx && ev.ty != EvType::Meta {
                            ev.ch = b;
                        }
                    }
                    self.emit(ctx, to, Some(0), ev, depth);
                }
            }
            Kind::TouchTracks(t) => {
                if ev.ty == EvType::Note {
                    self.touch(ctx, to, &t, ev.d1, ev.d2);
                }
            }
            Kind::Fader(f) => {
                let f = self.alias_fader(env, to, *f);
                self.fader_in(ctx, to, &f, ev, depth);
            }
            Kind::Monitor => {
                let q = self.monitors.entry(to).or_default();
                q.push_back(ev.clone());
                while q.len() > 32 {
                    q.pop_front();
                }
                self.dirty = true;
                self.emit(ctx, to, None, ev, depth);
            }
            Kind::Keyboard { .. } => {
                if ev.ty == EvType::Note {
                    self.keys.entry(to).or_insert([0; 128])[ev.d1 as usize & 127] = ev.d2;
                    self.dirty = true;
                }
                self.emit(ctx, to, None, ev, depth);
            }
            Kind::Arpeggiator(p) => self.arp_in(ctx, to, p, ev, depth),
            Kind::Transformer(x) => self.xf_in(ctx, to, *x, ev, depth),
            Kind::DelayLine(d) => {
                let n = env.cables.iter().filter(|c| c.from == to).count() as u16;
                let outlet = |i: u16| if n <= 1 { None } else { Some(i % n) };
                if d.repeats == 0 {
                    self.emit(ctx, to, None, ev, depth);
                    return;
                }
                if d.thru_original {
                    self.emit(ctx, to, outlet(0), ev.clone(), depth);
                }
                for i in 1..=d.repeats as i32 {
                    let mut e = ev.clone();
                    if e.ty == EvType::Note {
                        e.d1 = (e.d1 as i32 + i * d.transpose as i32).clamp(0, 127) as u8;
                        if e.d2 > 0 {
                            e.d2 = (e.d2 as i32 + i * d.velocity as i32).clamp(1, 127) as u8;
                        }
                    }
                    self.later(to, outlet(i as u16), e, (i as u32 * d.delay.max(1)) as f64);
                }
            }
            Kind::VoiceLimiter(l) => {
                let held = self.limiters.entry(to).or_default();
                let mut outs: Vec<Ev> = Vec::new();
                if ev.is_on() {
                    while held.len() >= l.voices.clamp(1, 32) as usize {
                        let victim = match l.priority {
                            Priority::Last => 0,
                            Priority::Top => (0..held.len()).min_by_key(|&i| held[i].0).unwrap(),
                            Priority::Bottom => (0..held.len()).max_by_key(|&i| held[i].0).unwrap(),
                        };
                        let (p, c) = held.remove(victim);
                        outs.push(Ev::note(c, p, 0));
                    }
                    held.push((ev.d1, ev.ch));
                    ev.d2 = ev.d2.max(l.vel_min.clamp(1, 127));
                    outs.push(ev);
                } else if ev.is_off() {
                    if let Some(i) = held.iter().position(|h| *h == (ev.d1, ev.ch)) {
                        held.remove(i);
                        outs.push(ev);
                    }
                } else {
                    outs.push(ev);
                }
                for e in outs {
                    self.emit(ctx, to, None, e, depth);
                }
            }
            Kind::ChannelSplitter => {
                let o = if matches!(ev.ty, EvType::SysEx | EvType::Meta) { 0 } else { ev.ch as u16 + 1 };
                let o = if env.cables.iter().any(|c| c.from == to && c.out == o) { o } else { 0 };
                self.emit(ctx, to, Some(o), ev, depth);
            }
            Kind::ChordMemorizer(c) => {
                if ev.ty == EvType::Note {
                    let k = self.keys.entry(to).or_insert([0; 128]);
                    k[ev.d1 as usize & 127] = ev.d2;
                    self.dirty = true;
                }
                if ev.ty != EvType::Note || ev.d1 < c.key_lo || ev.d1 > c.key_hi {
                    self.emit(ctx, to, None, ev, depth);
                    return;
                }
                let ch = if c.channel > 0 { c.channel - 1 } else { ev.ch };
                let key = (to, ev.d1, ev.ch);
                if ev.d2 > 0 {
                    let class = (ev.d1 as i32 - c.key as i32).rem_euclid(12) as usize;
                    let chord = c.chords.get(class).cloned().unwrap_or_default();
                    let mut made = Vec::new();
                    for (i, iv) in chord.iter().enumerate() {
                        let p = ev.d1 as i32 + *iv as i32 + c.transpose as i32;
                        if (0..=127).contains(&p) {
                            made.push((p as u8, ch, c.cable_split.then_some(i as u16)));
                        }
                    }
                    for (p, ch, o) in &made {
                        let mut e = ev.clone();
                        e.d1 = *p;
                        e.ch = *ch;
                        self.emit(ctx, to, *o, e, depth);
                    }
                    self.chords.insert(key, made);
                } else if let Some(made) = self.chords.remove(&key) {
                    for (p, ch, o) in made {
                        let mut e = ev.clone();
                        e.d1 = p;
                        e.ch = ch;
                        self.emit(ctx, to, o, e, depth);
                    }
                }
            }
            Kind::PhysicalInput => {}
            Kind::SequencerInput { channelize } => self.out.push(Out::Seq { ev, channelize, at }),
            Kind::ChannelStrip(s) => {
                let Some(track) = strip_ref_id(&s) else { return };
                if ev.ty == EvType::Fader {
                    self.out.push(Out::Ui(UiCmd::StripCtl { track, param: ev.d1, value: ev.d2, fader: true }));
                } else if ev.ty == EvType::Control && s.midi_channel > 0 && ev.ch + 1 == s.midi_channel && (ev.d1 == 7 || ev.d1 == 10) && s.ty != StripType::Instrument {
                    self.out.push(Out::Ui(UiCmd::StripCtl { track, param: ev.d1, value: ev.d2, fader: false }));
                } else if ev.ty != EvType::Meta && ev.ty != EvType::SysEx {
                    self.out.push(Out::Strip { track, ev, at });
                }
            }
            Kind::MidiClick | Kind::GmMixer(_) | Kind::MmcRecord { .. } => self.emit(ctx, to, None, ev, depth),
            Kind::Ornament | Kind::Alias { .. } => {}
        }
        let _ = obj;
    }

    fn out_delayed(&mut self, ctx: &Ctx, from: ObjId, outlet: Option<u16>, ev: Ev, delay_ms: f64, depth: u32) {
        if delay_ms > 0.0 {
            // ms → tick al tempo di riferimento (120 bpm se sconosciuto: 1920 tick/s).
            let tps = 1920.0;
            self.later(from, outlet, ev, delay_ms / 1000.0 * tps);
        } else {
            self.emit(ctx, from, outlet, ev, depth);
        }
    }

    fn fader_in(&mut self, ctx: &Ctx, id: ObjId, f: &FaderParams, ev: Ev, depth: u32) {
        let env = ctx.env;
        // Feedback spento: lo stesso evento non ripassa dallo stesso fader.
        if !f.feedback && ev.serial != 0 {
            if self.last_serial.get(&id) == Some(&ev.serial) {
                return;
            }
            self.last_serial.insert(id, ev.serial);
        }
        if f.filter == FaderFilter::Thru && ev.from_phys {
            return;
        }
        let matching = f.input.matches(&ev) || (f.bit14() && f.input.ty == EvType::Control && ev.ty == EvType::Control && ev.ch + 1 == f.input.ch && ev.d1 == f.input.d1 + 32);
        // Meta che comandano il fader (96–99), se non sono il suo ingresso.
        if ev.ty == EvType::Meta && !matching && (meta::RANGE_MIN..=meta::BANG).contains(&ev.d1) && !f.is_switcher() {
            let v = ev.d2 as i32;
            match ev.d1 {
                meta::RANGE_MIN => self.patch(env, id, |k| if let Kind::Fader(f) = k { f.range.0 = v }),
                meta::RANGE_MAX => self.patch(env, id, |k| if let Kind::Fader(f) = k { f.range.1 = v }),
                meta::SET_VALUE => {
                    self.values.insert(id, v);
                    self.dirty = true;
                }
                _ => {
                    let cur = self.value(env, id);
                    let (lo, hi) = f.range;
                    let pass = matches!(ev.d2, 126 | 124 | 122 | 120);
                    let code = if pass { ev.d2 + 1 } else { ev.d2 };
                    let nv = match code {
                        127 => (cur + 1).min(hi),
                        125 => (cur - 1).max(lo),
                        123 => if cur >= hi { lo } else { cur + 1 },
                        121 => if cur <= lo { hi } else { cur - 1 },
                        _ => cur,
                    };
                    self.values.insert(id, nv);
                    self.dirty = true;
                    for e in self.fader_out(f, nv) {
                        self.meta_ui(&e);
                        self.emit(ctx, id, None, e, depth);
                    }
                    if pass {
                        let outs: Vec<ObjId> = env.cables.iter().filter(|c| c.from == id).map(|c| c.to).collect();
                        for o in outs {
                            if matches!(self.kind(env, o), Some(Kind::Fader(_))) {
                                self.send_to(ctx, o, 0, ev.clone(), depth + 1);
                            }
                        }
                    }
                }
            }
            return;
        }
        if f.is_switcher() {
            let n = self.positions(env, id);
            if matching {
                let p = self.switch_pos.get(&id).copied().unwrap_or(0);
                let np = match ev.d2 {
                    127 => (p + 1) % n,
                    126 => if p == 0 { n - 1 } else { p - 1 },
                    v => (v as u16).min(n - 1),
                };
                self.switch_pos.insert(id, np);
                self.values.insert(id, np as i32);
                self.dirty = true;
            } else {
                let p = self.switch_pos.get(&id).copied().unwrap_or(0);
                self.emit(ctx, id, Some(p), ev, depth);
            }
            return;
        }
        if matching {
            let v = match ev.ty {
                EvType::PitchBend if f.bit14() => ((ev.d2 as i32) << 7) | ev.d1 as i32,
                EvType::Control if f.bit14() => {
                    if ev.d1 == f.input.d1 {
                        self.msb14.insert(id, ev.d2);
                        (ev.d2 as i32) << 7
                    } else {
                        ((self.msb14.get(&id).copied().unwrap_or(0) as i32) << 7) | ev.d2 as i32
                    }
                }
                _ => ev.d2 as i32,
            };
            self.values.insert(id, v);
            self.dirty = true;
            if f.is_alias_assigner() {
                self.assign_alias(ctx, id, f, v);
                return;
            }
            if matches!(f.filter, FaderFilter::Match | FaderFilter::All) || (f.muted && f.style == FaderStyle::VerticalMute) {
                return;
            }
            for mut e in self.fader_out(f, v) {
                e.serial = ev.serial;
                e.from_phys = ev.from_phys;
                self.meta_ui(&e);
                self.emit(ctx, id, None, e, depth);
            }
        } else if !matches!(f.filter, FaderFilter::Other | FaderFilter::All) {
            self.emit(ctx, id, None, ev, depth);
        }
    }

    fn xf_in(&mut self, ctx: &Ctx, id: ObjId, x: XfParams, ev: Ev, depth: u32) {
        if ev.ty == EvType::Meta && (meta::MAP_VALUE..=meta::OP_MIN).contains(&ev.d1) {
            let (n, v) = (ev.d1, ev.d2);
            self.patch(ctx.env, id, |k| if let Kind::Transformer(x) = k { x.apply_meta(n, v) });
            return;
        }
        let m = x.mode != XfMode::AlternatingSplit && x.matches(&ev);
        let mut rng = self.rnd();
        let tr = |e: &Ev, rng: &mut u64| -> Vec<Ev> {
            if x.op_status == OpKind::MapSet {
                let t = x.apply(e, rng);
                vec![Ev::meta(meta::MAP_POS, t.d1), Ev::meta(meta::MAP_VALUE, t.d2)]
            } else {
                vec![x.apply(e, rng)]
            }
        };
        match x.mode {
            XfMode::ApplyPass | XfMode::ApplyFilter => {
                if m {
                    for e in tr(&ev, &mut rng) {
                        self.emit(ctx, id, None, e, depth);
                    }
                } else if x.mode == XfMode::ApplyPass {
                    self.emit(ctx, id, None, ev, depth);
                }
            }
            XfMode::FilterMatching => {
                if !m {
                    self.emit(ctx, id, None, ev, depth);
                }
            }
            XfMode::CopyApply | XfMode::CopyApplyReverse => {
                if m {
                    let t = tr(&ev, &mut rng);
                    if x.mode == XfMode::CopyApply {
                        self.emit(ctx, id, None, ev.clone(), depth);
                    }
                    for e in t {
                        self.emit(ctx, id, None, e, depth);
                    }
                    if x.mode == XfMode::CopyApplyReverse {
                        self.emit(ctx, id, None, ev, depth);
                    }
                } else {
                    self.emit(ctx, id, None, ev, depth);
                }
            }
            XfMode::ConditionSplitter | XfMode::TrackAutomationSplitter => {
                if m {
                    for e in tr(&ev, &mut rng) {
                        self.emit(ctx, id, Some(0), e, depth);
                    }
                } else {
                    self.emit(ctx, id, Some(1), ev, depth);
                }
            }
            XfMode::AlternatingSplit => {
                let a = self.alt.entry(id).or_insert(false);
                let o = if *a { 1 } else { 0 };
                *a = !*a;
                self.emit(ctx, id, Some(o), ev, depth);
            }
            XfMode::SysexMapper => {
                if x.matches(&ev) {
                    let pos = ev.d1 as usize;
                    let val = ev.d2 & 127;
                    let set = ev.ch == 0 || ev.ch == 1;
                    let send = ev.ch == 0 || ev.ch == 2;
                    if set {
                        self.patch(ctx.env, id, |k| {
                            if let Kind::Transformer(x) = k {
                                if pos < x.sysex.len() {
                                    x.sysex[pos] = val;
                                }
                            }
                        });
                    }
                    if send {
                        let Some(Kind::Transformer(x2)) = self.kind(ctx.env, id).cloned() else { return };
                        let mut d = vec![0xF0];
                        d.extend(x2.sysex.iter().map(|b| b & 127));
                        if let Some(cs) = x2.sysex_checksum.compute(&x2.sysex) {
                            d.push(cs);
                        }
                        d.push(0xF7);
                        self.emit(ctx, id, None, sysex(&d), depth);
                    }
                } else if !x.filter_non_matching {
                    self.emit(ctx, id, None, ev, depth);
                }
            }
        }
        self.rng = rng.max(1);
    }

    // ── arpeggiatore ──

    fn arp_in(&mut self, ctx: &Ctx, id: ObjId, p: ArpParams, ev: Ev, depth: u32) {
        if let (Some(b), EvType::Control) = (p.ctrl_base, ev.ty) {
            if ev.d1 >= b && ev.d1 < b.saturating_add(10) {
                let (i, v) = (ev.d1 - b, ev.d2);
                self.patch(ctx.env, id, |k| if let Kind::Arpeggiator(a) = k { a.set_by_cc(i, v) });
                return;
            }
        }
        if p.resolution == 0 || ev.ty != EvType::Note || ev.d1 < p.key_lo || ev.d1 > p.key_hi {
            self.emit(ctx, id, None, ev, depth);
            return;
        }
        let at = self.at;
        let seed = self.rnd();
        let st = self.arps.entry(id).or_default();
        if st.seed == 0 {
            st.seed = seed | 1;
        }
        if ev.d2 > 0 {
            st.order += 1;
            let o = st.order;
            st.held.retain(|h| h.0 != ev.d1);
            st.held.push((ev.d1, ev.d2, ev.ch, o));
            if st.next_at.is_none() || st.done {
                st.done = false;
                st.step = 0;
                st.pass = 0;
                // Snap: attende la divisione successiva del brano.
                let start = if p.snap > 0 {
                    let s = p.snap as f64;
                    let next = (ctx.song / s).ceil() * s;
                    at + (next - ctx.song).max(0.0)
                } else {
                    at
                };
                st.next_at = Some(start);
            }
        } else {
            st.held.retain(|h| h.0 != ev.d1);
            if st.held.is_empty() {
                self.arps.remove(&id);
            }
        }
    }

    /// Sequenza delle note dell'arpeggio (con le ottave).
    fn arp_seq(p: &ArpParams, held: &[(u8, u8, u8, u64)]) -> Vec<(u8, u8, u8)> {
        let mut base: Vec<(u8, u8, u8)> = held.iter().map(|h| (h.0, h.1, h.2)).collect();
        base.sort_by_key(|h| h.0);
        let mut up = Vec::new();
        for o in 0..p.octaves.clamp(1, 10) as i32 {
            for h in &base {
                let n = h.0 as i32 + 12 * o;
                if n <= 127 {
                    up.push((n as u8, h.1, h.2));
                }
            }
        }
        let auto_up = {
            let mut by_time: Vec<&(u8, u8, u8, u64)> = held.iter().collect();
            by_time.sort_by_key(|h| h.3);
            by_time.len() < 2 || by_time[1].0 >= by_time[0].0
        };
        match p.direction {
            ArpDir::Up | ArpDir::Random | ArpDir::All => up,
            ArpDir::Down => up.into_iter().rev().collect(),
            ArpDir::Auto => if auto_up { up } else { up.into_iter().rev().collect() },
            ArpDir::UpDown => {
                let mut v = up.clone();
                v.extend(up.into_iter().rev());
                v
            }
            ArpDir::UpDown2 => {
                let mut v = up.clone();
                if up.len() > 2 {
                    v.extend(up[1..up.len() - 1].iter().rev().copied());
                }
                v
            }
        }
    }

    fn arp_run(&mut self, ctx: &Ctx, id: ObjId, until: f64) {
        let Some(Kind::Arpeggiator(p)) = self.kind(ctx.env, id).cloned() else {
            self.arps.remove(&id);
            return;
        };
        loop {
            let Some(st) = self.arps.get_mut(&id) else { return };
            let Some(t) = st.next_at else { return };
            if t >= until || st.done || st.held.is_empty() {
                return;
            }
            let seq = Self::arp_seq(&p, &st.held);
            if seq.is_empty() {
                return;
            }
            let res = p.resolution.max(1) as f64;
            let mut notes: Vec<(u8, u8, u8)> = Vec::new();
            if p.direction == ArpDir::All {
                notes = seq.clone();
                st.step = seq.len();
            } else if p.direction == ArpDir::Random {
                st.seed ^= st.seed << 13;
                st.seed ^= st.seed >> 7;
                st.seed ^= st.seed << 17;
                notes.push(seq[(st.seed % seq.len() as u64) as usize]);
                st.step += 1;
            } else {
                notes.push(seq[st.step % seq.len()]);
                st.step += 1;
            }
            let pass = st.pass;
            if st.step >= seq.len() {
                st.step = 0;
                st.pass += 1;
                if !p.repeat {
                    st.done = true;
                }
            }
            st.next_at = Some(t + res);
            let seed = st.seed;
            let len = if p.length == 0 { (res - 1.0).max(1.0) } else { p.length as f64 };
            self.at = t;
            for (k, (n, v, c)) in notes.into_iter().enumerate() {
                let base = match p.velocity {
                    0 => v,
                    128..=255 => (1 + ((seed >> (k * 3)) % v.max(1) as u64)) as u8,
                    f => f,
                };
                let vel = (base as i32 + pass as i32 * p.crescendo as i32).clamp(1, 127) as u8;
                self.emit(ctx, id, None, Ev::note(c, n, vel), 0);
                self.later(id, None, Ev::note(c, n, 0), len);
            }
        }
    }

    // ── Touch Tracks ──

    fn touch(&mut self, ctx: &Ctx, id: ObjId, t: &TouchParams, key: u8, vel: u8) {
        let row = &t.rows[key as usize & 127];
        let Some(reg) = row.region else { return };
        let at = self.at;
        let q = |ctx: &Ctx, at: f64| -> f64 {
            if row.start == 0 {
                return at + row.delay as f64;
            }
            let s = row.start as f64;
            let next = (ctx.song / s).ceil() * s;
            at + (next - ctx.song).max(0.0) + row.delay as f64
        };
        if vel == 0 {
            // Rilascio: Gate e Gate Loop si fermano.
            if matches!(row.trigger, TriggerMode::Gate | TriggerMode::GateLoop) {
                for p in self.players.iter_mut().filter(|p| p.obj == id && p.key == key) {
                    p.stop_at = Some(at);
                }
            }
            return;
        }
        let playing = self.players.iter().any(|p| p.obj == id && p.key == key && p.stop_at.is_none());
        match row.trigger {
            TriggerMode::Toggle | TriggerMode::ToggleLoop if playing => {
                let s = q(ctx, at);
                for p in self.players.iter_mut().filter(|p| p.obj == id && p.key == key) {
                    p.stop_at = Some(s);
                }
                return;
            }
            TriggerMode::Single => {
                for p in self.players.iter_mut().filter(|p| p.obj == id && p.key == key) {
                    p.stop_at = Some(at);
                }
            }
            _ => {}
        }
        let Some(data) = (ctx.regions)(reg) else { return };
        let start = q(ctx, at);
        if row.group > 0 {
            for p in self.players.iter_mut().filter(|p| p.obj == id && p.group == row.group && p.key != key) {
                p.stop_at = Some(start);
            }
        }
        let sens = row.velocity.min(100) as f64 / 100.0;
        let vel_scale = 1.0 - sens + sens * vel as f64 / 127.0;
        let mut data = data;
        data.notes.sort_by_key(|n| n.1);
        self.players.push(Player { obj: id, key, group: row.group, start_at: start, looping: row.trigger.looping(), gate: matches!(row.trigger, TriggerMode::Gate | TriggerMode::GateLoop), transpose: row.transpose, vel_scale, data, cursor: 0, lap: 0, sounding: Vec::new(), stop_at: None });
    }

    fn players_run(&mut self, _ctx: &Ctx, until: f64) {
        let mut outs: Vec<Out> = Vec::new();
        self.players.retain_mut(|p| {
            let len = p.data.length.max(1) as f64;
            loop {
                // Note da spegnere.
                p.sounding.sort_by(|a, b| a.2.total_cmp(&b.2));
                while let Some(&(tr, pitch, off)) = p.sounding.first() {
                    if off >= until || p.stop_at.is_some_and(|s| s <= off) {
                        break;
                    }
                    outs.push(Out::TrackPlay { track: tr, ev: Ev::note(0, pitch, 0), at: off });
                    p.sounding.remove(0);
                }
                if let Some(s) = p.stop_at {
                    if s < until {
                        for (tr, pitch, _) in p.sounding.drain(..) {
                            outs.push(Out::TrackPlay { track: tr, ev: Ev::note(0, pitch, 0), at: s });
                        }
                        return false;
                    }
                }
                let lap0 = p.start_at + p.lap as f64 * len;
                if let Some(&(tr, st, nl, pitch, v)) = p.data.notes.get(p.cursor) {
                    let on = lap0 + st as f64;
                    if on >= until || p.stop_at.is_some_and(|s| s <= on) {
                        return true;
                    }
                    let pitch = (pitch as i16 + p.transpose as i16).clamp(0, 127) as u8;
                    let vel = ((v as f64 * p.vel_scale).round() as i32).clamp(1, 127) as u8;
                    outs.push(Out::TrackPlay { track: tr, ev: Ev::note(0, pitch, vel), at: on });
                    p.sounding.push((tr, pitch, on + nl.max(1) as f64));
                    p.cursor += 1;
                } else if p.looping {
                    p.lap += 1;
                    p.cursor = 0;
                    if p.data.notes.is_empty() {
                        return false;
                    }
                } else if p.sounding.is_empty() {
                    return false;
                } else {
                    let last = p.sounding.iter().map(|s| s.2).fold(0.0, f64::max);
                    if last >= until {
                        return true;
                    }
                }
                let _ = p.gate;
            }
        });
        self.out.extend(outs);
    }

    /// Istantanea per l'interfaccia (senza bloccare il thread audio).
    pub fn publish(&mut self) {
        if !self.dirty && self.out.iter().all(|o| !matches!(o, Out::Ui(_))) {
            return;
        }
        if let Ok(mut fb) = feedback().try_lock() {
            fb.values.extend(self.values.iter().map(|(k, v)| (*k, *v)));
            fb.values2.extend(self.values2.iter().map(|(k, v)| (*k, *v)));
            for (k, v) in &self.patched {
                fb.patched.insert(*k, v.clone());
            }
            for (k, q) in &self.monitors {
                fb.monitors.insert(*k, q.iter().cloned().collect());
            }
            for (k, v) in &self.keys {
                fb.keys.insert(*k, *v);
            }
            for (k, v) in &self.switch_pos {
                fb.switch_pos.insert(*k, *v);
            }
            fb.version += 1;
            self.dirty = false;
        }
    }
}

/// Elaborazione di uno strumento standard: limiti, trasposizione, velocity, canale, ritardo.
pub fn inst_process(p: &InstParams, mut ev: Ev) -> Option<(Ev, f64)> {
    if ev.ty == EvType::Note {
        if ev.d1 < p.key_lo || ev.d1 > p.key_hi {
            return None;
        }
        if ev.d2 > 0 && (ev.d2 < p.vel_lo || ev.d2 > p.vel_hi) {
            return None;
        }
        ev.d1 = (ev.d1 as i16 + p.transpose as i16).clamp(0, 127) as u8;
        if ev.d2 > 0 {
            ev.d2 = (ev.d2 as i16 + p.velocity as i16).clamp(1, 127) as u8;
        }
    }
    if ev.ty == EvType::PPress {
        ev.d1 = (ev.d1 as i16 + p.transpose as i16).clamp(0, 127) as u8;
    }
    if p.channel > 0 && !matches!(ev.ty, EvType::SysEx | EvType::Meta) {
        ev.ch = p.channel.clamp(1, 16) - 1;
    }
    Some((ev, p.delay_ms.max(0) as f64))
}

/// Stato condiviso con l'interfaccia.
#[derive(Default)]
pub struct Feedback {
    pub values: HashMap<ObjId, i32>,
    pub values2: HashMap<ObjId, i32>,
    pub patched: HashMap<ObjId, Kind>,
    pub monitors: HashMap<ObjId, Vec<Ev>>,
    pub keys: HashMap<ObjId, [u8; 128]>,
    pub switch_pos: HashMap<ObjId, u16>,
    pub ui: Vec<UiCmd>,
    /// SysEx da inviare alle porte (nome porta, byte).
    pub sysex: Vec<(String, Vec<u8>)>,
    pub version: u64,
}

pub fn feedback() -> &'static Mutex<Feedback> {
    static F: OnceLock<Mutex<Feedback>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(Feedback::default()))
}

// ───────────────────────────── appunti, macro, modelli ─────────────────────────────

/// Oggetti copiati negli appunti (con i cavi).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clip {
    pub objects: Vec<Object>,
    pub cables: Vec<Cable>,
}

impl Environment {
    /// Copia: i cavi tra gli oggetti si conservano; con un solo oggetto solo i suoi cavi in uscita.
    pub fn copy(&self, ids: &[ObjId]) -> Clip {
        let mut all: Vec<ObjId> = ids.to_vec();
        for id in ids {
            all.extend(self.children(*id));
        }
        let objects: Vec<Object> = self.objects.iter().filter(|o| all.contains(&o.id)).cloned().collect();
        let single = ids.len() == 1;
        let cables = self.cables.iter().filter(|c| all.contains(&c.from) && (all.contains(&c.to) || single)).cloned().collect();
        Clip { objects, cables }
    }
    /// Incolla nel livello (nuovi id; alias e cavi rimappati). Restituisce i nuovi oggetti di primo livello.
    pub fn paste(&mut self, clip: &Clip, layer: u32, dx: i32, dy: i32) -> Vec<ObjId> {
        let mut map: HashMap<ObjId, ObjId> = HashMap::new();
        for o in &clip.objects {
            map.insert(o.id, self.next_id);
            self.next_id += 1;
        }
        let mut top = Vec::new();
        for o in &clip.objects {
            let mut n = o.clone();
            n.id = map[&o.id];
            n.parent = o.parent.and_then(|p| map.get(&p).copied());
            if n.parent.is_none() {
                n.layer = if o.layer == LAYER_GLOBAL { LAYER_GLOBAL } else { layer };
                n.x += dx;
                n.y += dy;
                top.push(n.id);
            }
            // Alias copiato con l'originale: nuovo originale con il suo alias.
            if let Kind::Alias { reference, .. } = &mut n.kind {
                if let Some(r) = map.get(reference) {
                    *reference = *r;
                }
            }
            // Oggetti unici: non si duplicano.
            if matches!(n.kind, Kind::PhysicalInput | Kind::SequencerInput { .. } | Kind::MidiClick) && self.objects.iter().any(|x| std::mem::discriminant(&x.kind) == std::mem::discriminant(&n.kind)) {
                continue;
            }
            self.objects.push(n);
        }
        for c in &clip.cables {
            let (Some(f), to) = (map.get(&c.from), map.get(&c.to).copied().unwrap_or(c.to)) else { continue };
            if self.obj(to).is_some() && self.obj(*f).is_some() {
                self.cables.push(Cable { from: *f, out: c.out, to, sub: c.sub });
            }
        }
        top
    }
    /// Incolla sostituendo la selezione: gli oggetti selezionati prendono tipo e nome degli appunti,
    /// i cavi esistenti restano.
    pub fn paste_replace(&mut self, clip: &Clip, sel: &[ObjId]) {
        let src: Vec<&Object> = clip.objects.iter().filter(|o| o.parent.is_none()).collect();
        for (i, id) in sel.iter().enumerate() {
            if let (Some(s), Some(o)) = (src.get(i), self.objects.iter_mut().find(|o| o.id == *id)) {
                o.kind = s.kind.clone();
                o.name = s.name.clone();
                o.w = s.w;
                o.h = s.h;
                o.color = s.color;
            }
        }
    }
    /// Nuovo alias di un oggetto (l'alias di un alias si riferisce allo stesso originale).
    pub fn make_alias(&mut self, of: ObjId) -> Option<ObjId> {
        let o = self.obj(of)?.clone();
        let orig = match o.kind {
            Kind::Alias { reference, .. } => reference,
            _ => of,
        };
        let id = self.add(Kind::Alias { reference: orig, channel: 0, share_name: true, share_size: true }, o.layer, o.x + 16, o.y + 16);
        let ob = self.obj_mut(id)?;
        ob.name = o.name.clone();
        ob.w = o.w;
        ob.h = o.h;
        Some(id)
    }
    /// Crea una macro con gli oggetti selezionati. Se ci sono cavi verso oggetti non selezionati,
    /// la macro si fa da una copia (gli originali restano) e quei cavi non entrano: restituisce
    /// (macro, avviso).
    pub fn make_macro(&mut self, ids: &[ObjId], layer: u32) -> Option<(ObjId, bool)> {
        if ids.is_empty() {
            return None;
        }
        let ext = self.cables.iter().any(|c| ids.contains(&c.from) != ids.contains(&c.to));
        let members: Vec<ObjId> = if ext {
            let mut clip = self.copy(ids);
            clip.cables.retain(|c| clip.objects.iter().any(|o| o.id == c.to));
            self.paste(&clip, layer, 24, 24)
        } else {
            ids.to_vec()
        };
        let objs: Vec<&Object> = members.iter().filter_map(|i| self.obj(*i)).collect();
        let x0 = objs.iter().map(|o| o.x).min()? - 8;
        let y0 = objs.iter().map(|o| o.y).min()? - 8;
        let x1 = objs.iter().map(|o| o.x + o.w).max()? + 8;
        let y1 = objs.iter().map(|o| o.y + o.h).max()? + 8;
        let m = self.add(Kind::new(NewKind::Macro), layer, x0, y0);
        if let Some(o) = self.obj_mut(m) {
            o.w = x1 - x0;
            o.h = y1 - y0;
        }
        for id in members {
            if let Some(o) = self.obj_mut(id) {
                o.parent = Some(m);
                o.layer = layer;
            }
        }
        Some((m, ext))
    }
    /// Scompone una macro (non protetta) nei suoi oggetti e cavi.
    pub fn unpack_macro(&mut self, m: ObjId) -> bool {
        let Some(o) = self.obj(m) else { return false };
        if matches!(o.kind, Kind::Macro { protected: true, .. }) || !matches!(o.kind, Kind::Macro { .. }) {
            return false;
        }
        let layer = o.layer;
        for c in self.objects.iter_mut().filter(|c| c.parent == Some(m)) {
            c.parent = None;
            c.layer = layer;
        }
        self.cables.retain(|c| c.from != m && c.to != m);
        self.objects.retain(|o| o.id != m);
        true
    }
    /// Applica il modello degli appunti (Applica modello buffer a…).
    pub fn apply_template(&mut self, clip: &Clip, sel: &[ObjId], what: TemplateWhat) {
        let tpl: Vec<&Object> = clip.objects.iter().filter(|o| o.parent.is_none()).collect();
        if tpl.is_empty() {
            return;
        }
        let mut targets: Vec<ObjId> = sel.to_vec();
        targets.sort_by_key(|id| self.obj(*id).map(|o| (o.y / 8, o.x)).unwrap_or_default());
        match what {
            TemplateWhat::Size | TemplateWhat::Position | TemplateWhat::PositionSize => {
                // Disposizione del modello ripetuta dall'angolo in alto a sinistra del livello.
                let ox = tpl.iter().map(|o| o.x).min().unwrap_or(0);
                let oy = tpl.iter().map(|o| o.y).min().unwrap_or(0);
                let span_x = tpl.iter().map(|o| o.x + o.w).max().unwrap_or(0) - ox + 8;
                for (i, id) in targets.iter().enumerate() {
                    let t = tpl[i % tpl.len()];
                    let rep = (i / tpl.len()) as i32;
                    if let Some(o) = self.obj_mut(*id) {
                        if what != TemplateWhat::Position {
                            o.w = t.w;
                            o.h = t.h;
                        }
                        if what != TemplateWhat::Size {
                            o.x = 16 + (t.x - ox) + rep * span_x;
                            o.y = 16 + (t.y - oy);
                        }
                    }
                }
            }
            TemplateWhat::Definition | TemplateWhat::DefChannelInc | TemplateWhat::DefNumberInc => {
                for (i, id) in targets.iter().enumerate() {
                    let Some(o) = self.obj(*id) else { continue };
                    let area = o.w * o.h;
                    let same: Vec<&&Object> = tpl.iter().filter(|t| std::mem::discriminant(&t.kind) == std::mem::discriminant(&o.kind)).collect();
                    let Some(t) = same.iter().min_by_key(|t| (t.w * t.h - area).abs()) else { continue };
                    let mut k = t.kind.clone();
                    if let Kind::Fader(f) = &mut k {
                        let inc = i as i32;
                        match what {
                            TemplateWhat::DefChannelInc => {
                                f.input.ch = ((f.input.ch as i32 - 1 + inc) % 16 + 1) as u8;
                                f.output.ch = ((f.output.ch as i32 - 1 + inc) % 16 + 1) as u8;
                            }
                            TemplateWhat::DefNumberInc => {
                                f.input.d1 = (f.input.d1 as i32 + inc).min(127) as u8;
                                f.output.d1 = (f.output.d1 as i32 + inc).min(127) as u8;
                            }
                            _ => {}
                        }
                        // Il valore resta quello dell'oggetto.
                        if let Kind::Fader(of) = &o.kind {
                            f.value = of.value;
                        }
                    } else if what == TemplateWhat::DefChannelInc {
                        if let Kind::Instrument(p) = &mut k {
                            p.channel = ((p.channel.max(1) as i32 - 1 + i as i32) % 16 + 1) as u8;
                        }
                    }
                    let id = *id;
                    if let Some(o) = self.obj_mut(id) {
                        o.kind = k;
                    }
                }
            }
            TemplateWhat::Cables => {
                // Cablaggio del modello: ogni oggetto dello stesso tipo prende gli stessi cavi in uscita.
                for id in &targets {
                    let Some(o) = self.obj(*id) else { continue };
                    let Some(t) = tpl.iter().find(|t| std::mem::discriminant(&t.kind) == std::mem::discriminant(&o.kind)) else { continue };
                    let outs: Vec<(ObjId, u8)> = clip.cables.iter().filter(|c| c.from == t.id).map(|c| (c.to, c.sub)).collect();
                    for (to, sub) in outs {
                        if self.obj(to).is_some() && !self.cables.iter().any(|c| c.from == *id && c.to == to) {
                            self.connect(*id, to, 0, sub);
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateWhat {
    Size,
    Position,
    PositionSize,
    Definition,
    DefChannelInc,
    DefNumberInc,
    Cables,
}

// ───────────────────────────── scambio di Environment ─────────────────────────────

/// Azione per un oggetto (Importa Environment ▸ Personalizzato).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomAction {
    Keep,
    Delete,
    Replace(ObjId),
}

/// Criteri automatici del menu Importa della finestra Personalizzato.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignBy {
    Keep,
    Delete,
    Identical,
    UniqueId,
    PortChannel,
    Name,
    IconName,
}

/// Somiglianza dei nomi (1 = uguali), dalla distanza di modifica.
pub fn name_similarity(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
    let n = a.len().max(b.len());
    if n == 0 {
        return 1.0;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + (a[i - 1] != b[j - 1]) as usize);
        }
        prev = cur;
    }
    1.0 - prev[b.len()] as f64 / n as f64
}

fn port_of(k: &Kind) -> String {
    k.port().unwrap_or("").to_string()
}

impl Environment {
    fn layer_index(&self, id: u32) -> usize {
        self.layers.iter().position(|l| l.id == id).unwrap_or(self.layers.len())
    }
    /// Copia oggetti (con i cavi tra loro) da un altro Environment. `layer_of` decide il livello.
    fn import_objs(&mut self, src: &Environment, ids: &[ObjId], layer_of: &dyn Fn(&Object) -> u32) -> HashMap<ObjId, ObjId> {
        let mut all: Vec<ObjId> = ids.to_vec();
        for id in ids {
            all.extend(src.children(*id));
        }
        let mut map = HashMap::new();
        for o in src.objects.iter().filter(|o| all.contains(&o.id)) {
            map.insert(o.id, self.next_id);
            self.next_id += 1;
        }
        for o in src.objects.iter().filter(|o| all.contains(&o.id)) {
            let mut n = o.clone();
            n.id = map[&o.id];
            n.parent = o.parent.and_then(|p| map.get(&p).copied());
            n.layer = layer_of(o);
            if let Kind::Alias { reference, .. } = &mut n.kind {
                *reference = map.get(reference).copied().unwrap_or(*reference);
            }
            self.objects.push(n);
        }
        for c in &src.cables {
            if let (Some(f), Some(t)) = (map.get(&c.from), map.get(&c.to)) {
                self.cables.push(Cable { from: *f, out: c.out, to: *t, sub: c.sub });
            }
        }
        map
    }
    /// Livello di destinazione con la stessa posizione nel menu Livello (creato se manca).
    fn layer_at(&mut self, src: &Environment, src_layer: u32) -> u32 {
        if src_layer <= LAYER_GLOBAL {
            return src_layer;
        }
        let idx = src.layer_index(src_layer);
        if let Some(l) = self.layers.get(idx) {
            return l.id;
        }
        let id = self.next_layer.max(2);
        self.next_layer = id + 1;
        self.layers.push(Layer { id, name: src.layer_name(src_layer) });
        id
    }
    /// Importa ▸ Livello: il livello con i suoi oggetti va alla stessa posizione (gli altri si spostano).
    pub fn import_layer(&mut self, src: &Environment, layer: u32) -> Option<u32> {
        if layer <= LAYER_GLOBAL {
            return None;
        }
        let idx = src.layer_index(layer).min(self.layers.len()).max(2);
        let id = self.next_layer.max(2);
        self.next_layer = id + 1;
        self.layers.insert(idx, Layer { id, name: src.layer_name(layer) });
        let ids: Vec<ObjId> = src.objects.iter().filter(|o| o.layer == layer && o.parent.is_none() && !is_unique(&o.kind)).map(|o| o.id).collect();
        self.import_objs(src, &ids, &|_| id);
        Some(id)
    }
    /// Importa ▸ Unisci: tutti gli oggetti nei livelli alla stessa posizione; gli oggetti unici
    /// (Physical Input, Sequencer Input) sostituiscono i propri e i cavi verso di loro si perdono.
    pub fn import_merge(&mut self, src: &Environment) {
        let mut lmap: HashMap<u32, u32> = HashMap::new();
        for l in &src.layers {
            let d = self.layer_at(src, l.id);
            lmap.insert(l.id, d);
        }
        for o in src.objects.iter().filter(|o| is_unique(&o.kind)) {
            let d = std::mem::discriminant(&o.kind);
            let old: Vec<ObjId> = self.objects.iter().filter(|x| std::mem::discriminant(&x.kind) == d).map(|x| x.id).collect();
            self.delete(&old);
        }
        let ids: Vec<ObjId> = src.objects.iter().filter(|o| o.parent.is_none()).map(|o| o.id).collect();
        self.import_objs(src, &ids, &|o| lmap.get(&o.layer).copied().unwrap_or(LAYER_GLOBAL + 1));
    }
    /// Importa ▸ Aggiorna: solo gli oggetti nuovi (ID univoco assente); i vecchi con cavi e
    /// assegnazioni restano.
    pub fn import_update(&mut self, src: &Environment) -> usize {
        let new: Vec<ObjId> = src.objects.iter().filter(|o| self.obj(o.id).is_none() && o.parent.is_none()).map(|o| o.id).collect();
        let mut lmap: HashMap<u32, u32> = HashMap::new();
        for l in &src.layers {
            let d = self.layer_at(src, l.id);
            lmap.insert(l.id, d);
        }
        // Si conservano gli ID univoci, così un aggiornamento successivo li riconosce.
        let mut all = new.clone();
        for id in &new {
            all.extend(src.children(*id));
        }
        for o in src.objects.iter().filter(|o| all.contains(&o.id)) {
            let mut n = o.clone();
            if n.parent.is_none() {
                n.layer = lmap.get(&o.layer).copied().unwrap_or(LAYER_GLOBAL + 1);
            }
            self.objects.push(n);
        }
        for c in &src.cables {
            if (all.contains(&c.from) || all.contains(&c.to)) && self.obj(c.from).is_some() && self.obj(c.to).is_some() && !self.cables.contains(c) {
                self.cables.push(c.clone());
            }
        }
        self.next_id = self.next_id.max(src.next_id);
        new.len()
    }
    /// Sostituisce tipo e nome mantenendo l'oggetto (cavi e assegnazioni delle tracce restano).
    fn replace_with(&mut self, id: ObjId, s: &Object) {
        if let Some(o) = self.obj_mut(id) {
            o.kind = s.kind.clone();
            o.name = s.name.clone();
            o.icon = s.icon;
            o.color = s.color;
        }
    }
    /// Sostituisci per porta/canale MIDI.
    pub fn replace_by_port(&mut self, src: &Environment) -> usize {
        let mut n = 0;
        let ids: Vec<ObjId> = self.objects.iter().filter(|o| o.kind.port().is_some()).map(|o| o.id).collect();
        for id in ids {
            let k = self.obj(id).unwrap().kind.clone();
            if let Some(s) = src.objects.iter().find(|s| s.kind.port().is_some() && port_of(&s.kind) == port_of(&k) && s.kind.channel() == k.channel()) {
                self.replace_with(id, s);
                n += 1;
            }
        }
        n
    }
    /// Sostituisci per nome.
    pub fn replace_by_name(&mut self, src: &Environment) -> usize {
        let mut n = 0;
        let ids: Vec<ObjId> = self.objects.iter().map(|o| o.id).collect();
        for id in ids {
            let name = self.obj(id).unwrap().name.clone();
            if let Some(s) = src.objects.iter().find(|s| s.name == name) {
                self.replace_with(id, s);
                n += 1;
            }
        }
        n
    }
    /// Sostituzione totale: l'Environment diventa quello sorgente (le tracce vanno riassegnate).
    pub fn total_replace(&mut self, src: &Environment) {
        let assign: Vec<Assign> = self.assign.clone();
        *self = src.clone();
        self.assign = assign.into_iter().filter(|a| self.obj(a.obj).is_some()).collect();
    }
    /// Proposta automatica della finestra Personalizzato per ogni oggetto di destinazione.
    pub fn auto_custom(&self, src: &Environment, by: AssignBy) -> Vec<(ObjId, CustomAction)> {
        self.objects
            .iter()
            .filter(|o| o.parent.is_none())
            .map(|o| {
                let pick = |f: &dyn Fn(&Object) -> bool| src.objects.iter().filter(|s| s.parent.is_none()).find(|s| f(s)).map(|s| CustomAction::Replace(s.id));
                let same_type = |s: &Object| std::mem::discriminant(&s.kind) == std::mem::discriminant(&o.kind);
                let a = match by {
                    AssignBy::Keep => Some(CustomAction::Keep),
                    AssignBy::Delete => Some(CustomAction::Delete),
                    AssignBy::UniqueId => pick(&|s| s.id == o.id),
                    AssignBy::Identical => pick(&|s| s.id == o.id && same_type(s) && s.name == o.name).or_else(|| pick(&|s| same_type(s) && s.icon == o.icon && s.name == o.name && port_of(&s.kind) == port_of(&o.kind) && s.kind.channel() == o.kind.channel())),
                    AssignBy::PortChannel => {
                        let ch = o.kind.channel();
                        pick(&|s| s.kind.port().is_some() && port_of(&s.kind) == port_of(&o.kind) && s.kind.channel() == ch && o.kind.port().is_some())
                            .or_else(|| pick(&|s| s.kind.port().is_some() && port_of(&s.kind).is_empty() && s.kind.channel() == ch && o.kind.port().is_some()))
                            .or_else(|| pick(&|s| s.kind.port().is_some() && s.kind.channel() == ch && o.kind.port().is_some()))
                    }
                    AssignBy::Name | AssignBy::IconName => {
                        let best = src.objects.iter().filter(|s| s.parent.is_none() && (by == AssignBy::Name || s.icon == o.icon)).map(|s| (s.id, name_similarity(&s.name, &o.name))).filter(|x| x.1 >= 0.8).max_by(|a, b| a.1.total_cmp(&b.1));
                        best.map(|b| CustomAction::Replace(b.0))
                    }
                };
                (o.id, a.unwrap_or(CustomAction::Keep))
            })
            .collect()
    }
    /// Applica le scelte della finestra Personalizzato.
    pub fn apply_custom(&mut self, src: &Environment, actions: &[(ObjId, CustomAction)]) {
        let mut del = Vec::new();
        for (id, a) in actions {
            match a {
                CustomAction::Keep => {}
                CustomAction::Delete => del.push(*id),
                CustomAction::Replace(s) => {
                    if let Some(so) = src.obj(*s).cloned() {
                        self.replace_with(*id, &so);
                    }
                }
            }
        }
        self.delete(&del);
    }
}

fn is_unique(k: &Kind) -> bool {
    matches!(k, Kind::PhysicalInput | Kind::SequencerInput { .. } | Kind::MidiClick)
}

/// Comandi dall'interfaccia al motore.
#[derive(Clone, Debug)]
pub enum EnvCmd {
    Fader { obj: ObjId, v: i32, v2: Option<i32>, release: bool },
    Mute { obj: ObjId, on: bool },
    Note { obj: ObjId, pitch: u8, on: bool },
    /// Eventi in uscita da un oggetto (programma/volume/pan, mixer GM, pulsanti MMC…).
    Emit { obj: ObjId, evs: Vec<Ev> },
    /// Evento all'ingresso di un oggetto (nota suonata nelle finestre Strumento mappato/Touch Tracks).
    Deliver { obj: ObjId, ev: Ev },
    SendFaders(Option<Vec<ObjId>>),
    ResetFaders(Vec<ObjId>),
    ClearMonitor(ObjId),
    Reset,
}

impl Runtime {
    pub fn command(&mut self, ctx: &Ctx, c: EnvCmd) {
        match c {
            EnvCmd::Fader { obj, v, v2, release } => self.ui_fader(ctx, obj, v, v2, release),
            EnvCmd::Mute { obj, on } => self.ui_mute(ctx, obj, on),
            EnvCmd::Note { obj, pitch, on } => self.ui_note(ctx, obj, pitch, on),
            EnvCmd::Emit { obj, evs } => {
                for e in evs {
                    self.from_object(ctx, obj, e);
                }
            }
            EnvCmd::Deliver { obj, ev } => self.deliver(ctx, obj, ev),
            EnvCmd::SendFaders(ids) => self.send_faders(ctx, ids.as_deref()),
            EnvCmd::ResetFaders(ids) => self.reset_faders(ctx, &ids),
            EnvCmd::ClearMonitor(id) => {
                self.monitors.remove(&id);
                if let Ok(mut f) = feedback().lock() {
                    f.monitors.remove(&id);
                }
                self.dirty = true;
            }
            EnvCmd::Reset => self.reset(),
        }
    }
}

/// Note di una regione MIDI o di una cartella (per Touch Tracks).
pub fn region_data(p: &crate::model::Project, id: u64) -> Option<RegionData> {
    for t in &p.tracks {
        for r in &t.regions {
            if r.id != id {
                continue;
            }
            let mut d = RegionData { notes: Vec::new(), length: r.length };
            if let Some(f) = &r.folder {
                for lane in &f.lanes {
                    for lr in &lane.regions {
                        for n in lr.notes.iter().filter(|n| !n.muted && !lr.muted) {
                            d.notes.push((lane.track, lr.start + n.start, n.length, (n.pitch as i16 + lr.transpose as i16).clamp(0, 127) as u8, n.velocity));
                        }
                    }
                }
            } else if r.audio.is_none() {
                for n in r.notes.iter().filter(|n| !n.muted) {
                    d.notes.push((t.id, n.start, n.length, (n.pitch as i16 + r.transpose as i16).clamp(0, 127) as u8, n.velocity));
                }
            } else {
                return None; // Touch Tracks non suona l'audio
            }
            return Some(d);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(env: &Environment) -> Ctx<'_> {
        Ctx { env, regions: &NO_REGIONS, now: 0.0, song: 0.0, playing: false, focus_channel: 1 }
    }
    fn seq(rt: &mut Runtime) -> Vec<Ev> {
        rt.out.drain(..).filter_map(|o| if let Out::Seq { ev, .. } = o { Some(ev) } else { None }).collect()
    }
    fn ports(rt: &mut Runtime) -> Vec<(String, Ev, f64)> {
        rt.out.drain(..).filter_map(|o| if let Out::Port { port, ev, at } = o { Some((port, ev, at)) } else { None }).collect()
    }
    /// Physical Input → oggetto → strumento con porta "P".
    fn chain(kind: Kind) -> (Environment, ObjId) {
        let mut e = Environment::default();
        e.cables.clear();
        let pi = e.find_kind(|k| matches!(k, Kind::PhysicalInput)).unwrap();
        let o = e.add(kind, 2, 100, 100);
        let i = e.add(Kind::Instrument(InstParams { port: "P".into(), channel: 0, ..Default::default() }), 2, 200, 100);
        e.connect(pi, o, 0, 0);
        e.connect(o, i, 0, 0);
        (e, o)
    }

    #[test]
    fn default_routes_input_to_sequencer() {
        let e = Environment::default();
        let mut rt = Runtime::new();
        rt.input(&ctx(&e), Some(0), Ev::note(2, 60, 100));
        let s = seq(&mut rt);
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].ch, s[0].d1, s[0].d2), (2, 60, 100));
        // Monitor dell'ingresso.
        let mon = e.objects.iter().find(|o| matches!(o.kind, Kind::Monitor)).unwrap().id;
        assert_eq!(rt.monitors[&mon].len(), 1);
        // Senza cavi verso il Sequencer Input non si registra nulla.
        let mut e2 = e.clone();
        e2.cables.clear();
        rt.input(&ctx(&e2), Some(0), Ev::note(0, 60, 100));
        assert!(seq(&mut rt).is_empty());
        // Vecchio progetto senza campo: Environment predefinito.
        let p: Environment = serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
        assert_eq!(p, e);
    }

    #[test]
    fn physical_input_port_outputs_and_sum() {
        let mut e = Environment::default();
        e.cables.clear();
        let pi = e.find_kind(|k| matches!(k, Kind::PhysicalInput)).unwrap();
        let si = e.find_kind(|k| matches!(k, Kind::SequencerInput { .. })).unwrap();
        let m = e.add(Kind::Monitor, 2, 0, 0);
        e.connect(pi, si, 0, 0);
        e.connect(pi, m, 2, 0); // porta 1
        let mut rt = Runtime::new();
        rt.input(&ctx(&e), Some(1), Ev::note(0, 60, 1));
        assert!(seq(&mut rt).is_empty());
        assert_eq!(rt.monitors[&m].len(), 1);
        rt.input(&ctx(&e), Some(0), Ev::note(0, 60, 1));
        assert_eq!(seq(&mut rt).len(), 1);
    }

    #[test]
    fn instrument_params() {
        let p = InstParams { channel: 5, transpose: 12, velocity: -20, key_lo: 36, key_hi: 96, vel_lo: 10, vel_hi: 120, ..Default::default() };
        let (e, _) = inst_process(&p, Ev::note(0, 60, 100)).unwrap();
        assert_eq!((e.ch, e.d1, e.d2), (4, 72, 80));
        assert!(inst_process(&p, Ev::note(0, 30, 100)).is_none());
        assert!(inst_process(&p, Ev::note(0, 60, 125)).is_none());
        let all = InstParams { channel: 0, ..Default::default() };
        assert_eq!(inst_process(&all, Ev::note(7, 60, 100)).unwrap().0.ch, 7);
        // Programma, volume, pan solo con la casella attiva; banco con il formato scelto.
        let mut q = InstParams { channel: 3, ..Default::default() };
        assert!(inst_setup(&q, 3).is_empty());
        q.program_on = true;
        q.program = 5;
        q.bank = 2;
        q.volume_on = true;
        let v = inst_setup(&q, 3);
        assert_eq!(v[0], Ev::cc(2, 32, 2));
        assert_eq!(v[1], Ev::new(EvType::Program, 2, 0, 5));
        assert_eq!(v[2], Ev::cc(2, 7, 100));
        q.bank_format = BankFormat::Custom;
        q.custom_banks = vec![BankMsg { bank: 2, order: 1, ty: EvType::Control, d1: 32, d2: 9, sysex: vec![] }, BankMsg { bank: 2, order: 0, ty: EvType::Control, d1: 0, d2: 1, sysex: vec![] }];
        let b = bank_events(&q, 2, 3);
        assert_eq!(b, vec![Ev::cc(2, 0, 1), Ev::cc(2, 32, 9)]);
        // Banco senza eventi: messaggio standard; canale Tutti → canale 1.
        assert_eq!(bank_events(&q, 4, 0), vec![Ev::cc(0, 32, 4)]);
    }

    #[test]
    fn direct_port_and_cables() {
        let (e, _) = chain(Kind::Monitor);
        let mut rt = Runtime::new();
        rt.input(&ctx(&e), None, Ev::note(0, 60, 90));
        let p = ports(&mut rt);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].0, "P");
        assert_eq!(p[0].1.bytes().unwrap(), vec![0x90, 60, 90]);
    }

    #[test]
    fn multi_instrument_subchannels() {
        let mut e = Environment::default();
        let m = e.add(Kind::Multi(Box::default()), 2, 0, 0);
        if let Kind::Multi(mp) = &mut e.obj_mut(m).unwrap().kind {
            mp.base.port = "P".into();
            mp.subs[2].p.transpose = 2;
        }
        let mut rt = Runtime::new();
        let c = ctx(&e);
        rt.send_to(&c, m, 3, Ev::note(0, 60, 100), 0);
        let p = ports(&mut rt);
        assert_eq!((p[0].1.ch, p[0].1.d1), (2, 62));
        // Oggetto intero: sottocanale dal canale dell'evento.
        rt.send_to(&c, m, 0, Ev::note(5, 60, 100), 0);
        assert_eq!(ports(&mut rt)[0].1.ch, 5);
        if let Kind::Multi(mp) = &e.obj(m).unwrap().kind {
            assert_eq!(mp.program_name(3, 0, 1), "001");
        }
    }

    #[test]
    fn mapped_instrument() {
        let mut mp = MappedParams::default();
        mp.base.port = "P".into();
        mp.notes[36].out_note = 40;
        mp.notes[36].velocity = 10;
        mp.notes[36].channel = 2;
        mp.notes[38].cable = 3; // cavo inesistente
        let mut e = Environment::default();
        let m = e.add(Kind::Mapped(Box::new(mp)), 2, 0, 0);
        let mut rt = Runtime::new();
        let c = ctx(&e);
        rt.send_to(&c, m, 0, Ev::note(0, 36, 100), 0);
        let p = ports(&mut rt);
        assert_eq!((p[0].1.ch, p[0].1.d1, p[0].1.d2), (1, 40, 110));
        rt.send_to(&c, m, 0, Ev::note(0, 38, 100), 0);
        assert!(ports(&mut rt).is_empty());
        rt.send_to(&c, m, 0, Ev::note(0, 42, 100), 0);
        assert_eq!(ports(&mut rt)[0].1.ch, 9); // canale base 10
        assert_eq!(gm_drum_name(38), Some("Acoustic SD"));
    }

    #[test]
    fn fader_conversion_and_filters() {
        let f = FaderParams { input: Def { ty: EvType::Control, ch: 1, d1: 1 }, output: Def { ty: EvType::Control, ch: 2, d1: 7 }, ..Default::default() };
        let (mut e, o) = chain(Kind::Fader(Box::new(f)));
        let mut rt = Runtime::new();
        rt.input(&ctx(&e), None, Ev::cc(0, 1, 77));
        let p = ports(&mut rt);
        assert_eq!(p[0].1, Ev { from_phys: true, serial: p[0].1.serial, port: None, ..Ev::cc(1, 7, 77) });
        assert_eq!(rt.value(&e, o), 77);
        // Non corrispondenti: passano con Off, filtrati con Other.
        rt.input(&ctx(&e), None, Ev::note(0, 60, 1));
        assert_eq!(ports(&mut rt).len(), 1);
        let set = |e: &mut Environment, fl: FaderFilter| if let Kind::Fader(f) = &mut e.obj_mut(o).unwrap().kind { f.filter = fl };
        set(&mut e, FaderFilter::Other);
        rt.input(&ctx(&e), None, Ev::note(0, 60, 1));
        assert!(ports(&mut rt).is_empty());
        set(&mut e, FaderFilter::Match);
        rt.input(&ctx(&e), None, Ev::cc(0, 1, 10));
        assert!(ports(&mut rt).is_empty());
        assert_eq!(rt.value(&e, o), 10);
        rt.input(&ctx(&e), None, Ev::note(0, 60, 1));
        assert_eq!(ports(&mut rt).len(), 1);
        set(&mut e, FaderFilter::All);
        rt.input(&ctx(&e), None, Ev::note(0, 60, 1));
        assert!(ports(&mut rt).is_empty());
        set(&mut e, FaderFilter::Thru);
        rt.input(&ctx(&e), None, Ev::note(0, 60, 1));
        assert!(ports(&mut rt).is_empty());
        rt.deliver(&ctx(&e), o, Ev::note(0, 60, 1));
        assert_eq!(ports(&mut rt).len(), 1);
        // Shot: col mouse solo il valore al rilascio.
        set(&mut e, FaderFilter::Shot);
        rt.ui_fader(&ctx(&e), o, 50, None, false);
        assert!(ports(&mut rt).is_empty());
        rt.ui_fader(&ctx(&e), o, 51, None, true);
        assert_eq!(ports(&mut rt)[0].1.d2, 51);
        // Il fader mosso registra sulla traccia selezionata.
        rt.ui_fader(&ctx(&e), o, 52, None, true);
        assert!(rt.out.iter().any(|x| matches!(x, Out::Record { .. })));
    }

    #[test]
    fn fader_14bit_note_and_feedback() {
        let d = Def { ty: EvType::Control, ch: 1, d1: 1 };
        let f = FaderParams { input: d, output: d, filter: FaderFilter::Bit14, range: (0, 16383), ..Default::default() };
        let (e, o) = chain(Kind::Fader(Box::new(f)));
        let mut rt = Runtime::new();
        rt.ui_fader(&ctx(&e), o, 8192 + 5, None, true);
        let p = ports(&mut rt);
        assert_eq!(p.iter().map(|x| (x.1.d1, x.1.d2)).collect::<Vec<_>>(), vec![(1, 64), (33, 5)]);
        // Uscita Note: nota spenta subito dopo.
        let f2 = FaderParams { output: Def { ty: EvType::Note, ch: 1, d1: 36 }, ..Default::default() };
        let (e2, o2) = chain(Kind::Fader(Box::new(f2)));
        rt.ui_fader(&ctx(&e2), o2, 90, None, true);
        let p = ports(&mut rt);
        assert_eq!(p.len(), 2);
        assert!(p[1].1.is_off());
        // Ciclo fader → fader: senza Feedback l'evento non ripassa.
        let mut e3 = Environment::default();
        let a = e3.add(Kind::Fader(Box::default()), 2, 0, 0);
        let b = e3.add(Kind::Fader(Box::default()), 2, 0, 0);
        let m = e3.add(Kind::Monitor, 2, 0, 0);
        e3.connect(a, b, 0, 0);
        e3.connect(b, a, 0, 0);
        e3.connect(b, m, 0, 0);
        rt.deliver(&ctx(&e3), a, Ev::cc(0, 7, 3));
        assert!(rt.monitors[&m].len() <= 2);
    }

    #[test]
    fn text_value_as_and_vector() {
        let f = FaderParams { style: FaderStyle::Text, range: (10, 12), texts: vec!["a".into(), "b".into(), "c".into()], ..Default::default() };
        assert_eq!(f.text_for(11), "b");
        assert_eq!(f.text_for(9), "---");
        assert_eq!(f.text_for(13), "+++");
        let g = FaderParams { range: (0, 1), texts: vec!["off".into(), "on".into()], ..Default::default() };
        assert_eq!(g.text_for(90), "on");
        assert_eq!(ValueAs::Pan.format(64), "0");
        assert_eq!(ValueAs::Bpm.format(70), "120");
        let v = FaderParams { range: (0, 127), ..Default::default() };
        assert_eq!(v.vector_quad(0, 127), [127, 0, 0, 0]);
        assert_eq!(v.vector_quad(127, 0), [0, 0, 0, 127]);
        let c = v.vector_quad(64, 64);
        assert!(c.iter().all(|x| (31..=33).contains(x)));
        // Vettoriale con Vert = Horz: stesso evento su 4 canali consecutivi.
        let d = Def { ty: EvType::Control, ch: 3, d1: 16 };
        let f = FaderParams { style: FaderStyle::Vector, input: d, output: d, ..Default::default() };
        let (e, o) = chain(Kind::Fader(Box::new(f)));
        let mut rt = Runtime::new();
        rt.ui_fader(&ctx(&e), o, 127, Some(0), true);
        let p = ports(&mut rt);
        assert_eq!(p.iter().map(|x| (x.1.ch, x.1.d2)).collect::<Vec<_>>(), vec![(2, 127), (3, 0), (4, 0), (5, 0)]);
    }

    #[test]
    fn vertical_mute_button() {
        let f = FaderParams { style: FaderStyle::VerticalMute, value: 90, ..Default::default() };
        let (e, o) = chain(Kind::Fader(Box::new(f)));
        let mut rt = Runtime::new();
        rt.ui_mute(&ctx(&e), o, true);
        assert_eq!(ports(&mut rt)[0].1.d2, 0);
        let e2 = { let mut e2 = e.clone(); e2.obj_mut(o).unwrap().kind = rt.patched[&o].clone(); e2 };
        rt.ui_fader(&ctx(&e2), o, 50, None, true);
        assert!(ports(&mut rt).is_empty());
        rt.ui_mute(&ctx(&e2), o, false);
        assert_eq!(ports(&mut rt)[0].1.d2, 50);
    }

    #[test]
    fn sysex_fader_formats_and_checksums() {
        assert_eq!(ValueFmt::MsbLsb.encode(300, 16383), vec![2, 44]);
        assert_eq!(ValueFmt::LsbMsb.encode(300, 16383), vec![44, 2]);
        assert_eq!(ValueFmt::Bcd4Lsb.encode(1234, 9999), vec![4, 3, 2, 1]);
        assert_eq!(ValueFmt::Bcd4Msb.encode(1234, 9999), vec![1, 2, 3, 4]);
        assert_eq!(ValueFmt::Nib2L.encode(0x7F, 127), vec![0xF, 0x7]);
        assert_eq!(ValueFmt::Nib2M.encode(0x7F, 127), vec![0x7, 0xF]);
        assert_eq!(ValueFmt::Ascii2M.encode(0x7F, 127), vec![b'7', b'F']);
        assert_eq!(ValueFmt::Auto.encode(200, 300), vec![1, 72]);
        // Roland: 41 10 42 12 40 00 7F 00 → checksum 41 (GS Reset).
        assert_eq!(Checksum::Roland.compute(&[0x41, 0x10, 0x42, 0x12, 0x40, 0x00, 0x7F, 0x00]), Some(0x41));
        assert_eq!(Checksum::TwosComplement.compute(&[1, 2]), Some(0x7D));
        let m = SysexMsg { data: vec![0x41, 0x10, 0x42, 0x12, 0x40, 0x01, 0x30, 0x00], checksum: Checksum::Roland, ..Default::default() };
        let e = m.build(4, 127);
        assert_eq!(e.sysex, vec![0xF0, 0x41, 0x10, 0x42, 0x12, 0x40, 0x01, 0x30, 0x04, 0x0B, 0xF7]);
        let un = SysexMsg { selected: false, ..m.clone() };
        assert_eq!(un.build(4, 127).sysex[8], 0);
        let f = FaderParams { output: Def { ty: EvType::SysEx, ch: 1, d1: 0 }, sysex: vec![m], ..Default::default() };
        let (e, o) = chain(Kind::Fader(Box::new(f)));
        let mut rt = Runtime::new();
        rt.ui_fader(&ctx(&e), o, 4, None, true);
        assert_eq!(ports(&mut rt)[0].1.ty, EvType::SysEx);
    }

    #[test]
    fn cable_switcher() {
        let mut e = Environment::default();
        let s = e.add(Kind::new(NewKind::Special(meta::CABLE_SWITCH)), 2, 0, 0);
        let a = e.add(Kind::Monitor, 2, 0, 0);
        let b = e.add(Kind::Monitor, 2, 0, 0);
        e.connect(s, a, 0, 0);
        e.connect(s, b, 1, 0);
        let mut rt = Runtime::new();
        let c = ctx(&e);
        rt.deliver(&c, s, Ev::note(0, 60, 100));
        assert_eq!(rt.monitors[&a].len(), 1);
        rt.deliver(&c, s, Ev::cc(0, 0, 1)); // posizione 1
        rt.deliver(&c, s, Ev::note(0, 61, 100));
        assert_eq!(rt.monitors[&b].len(), 1);
        rt.deliver(&c, s, Ev::cc(0, 0, 127)); // avanti: l'ultima uscita libera
        rt.deliver(&c, s, Ev::note(0, 62, 100));
        assert_eq!(rt.monitors[&a].len() + rt.monitors[&b].len(), 2);
        rt.deliver(&c, s, Ev::cc(0, 0, 127)); // giro: torna alla prima
        rt.deliver(&c, s, Ev::note(0, 63, 100));
        assert_eq!(rt.monitors[&a].len(), 2);
        rt.deliver(&c, s, Ev::cc(0, 0, 126)); // indietro dalla prima → ultima
        assert_eq!(rt.switch_pos[&s], 2);
        // Clic sul selettore: passo successivo.
        rt.ui_fader(&c, s, 0, None, true);
        assert_eq!(rt.switch_pos[&s], 0);
    }

    #[test]
    fn alias_and_assigner() {
        let mut e = Environment::default();
        let d1 = e.add(Kind::DelayLine(DelayParams { delay: 100, repeats: 1, ..Default::default() }), 2, 0, 0);
        let d2 = e.add(Kind::DelayLine(DelayParams { delay: 200, repeats: 1, ..Default::default() }), 2, 0, 0);
        let al = e.make_alias(d1).unwrap();
        let m = e.add(Kind::Monitor, 2, 0, 0);
        e.connect(al, m, 0, 0);
        let asg = e.add(Kind::new(NewKind::Special(meta::ASSIGN_ALIAS)), 2, 0, 0);
        if let Kind::Fader(f) = &mut e.obj_mut(asg).unwrap().kind {
            f.range = (1, 2);
        }
        e.connect(asg, al, 0, 0);
        e.connect(asg, d1, 1, 0);
        e.connect(asg, d2, 2, 0);
        let mut rt = Runtime::new();
        rt.ui_fader(&ctx(&e), asg, 2, None, true);
        assert!(matches!(rt.patched[&al], Kind::Alias { reference, .. } if reference == d2));
        let mut e2 = e.clone();
        e2.obj_mut(al).unwrap().kind = rt.patched[&al].clone();
        rt.deliver(&ctx(&e2), al, Ev::note(0, 60, 100));
        rt.tick(&ctx(&e2), 150.0);
        assert_eq!(rt.monitors[&m].len(), 1);
        rt.tick(&ctx(&e2), 250.0);
        assert_eq!(rt.monitors[&m].len(), 2);
        // Copia: alias da solo = nuovo alias dello stesso originale; con l'originale = nuova coppia.
        let clip = e.copy(&[al]);
        let n = e.paste(&clip, 2, 10, 10);
        assert!(matches!(e.obj(n[0]).unwrap().kind, Kind::Alias { reference, .. } if reference == d1));
        let clip = e.copy(&[d1, al]);
        let n = e.paste(&clip, 2, 10, 10);
        assert!(matches!(e.obj(n[1]).unwrap().kind, Kind::Alias { reference, .. } if reference == n[0]));
    }

    #[test]
    fn meta_events() {
        let mut e = Environment::default();
        let mf = e.add(Kind::new(NewKind::Special(meta::RANGE_MAX)), 2, 0, 0);
        let f = e.add(Kind::Fader(Box::default()), 2, 0, 0);
        e.connect(mf, f, 0, 0);
        let mut rt = Runtime::new();
        rt.ui_fader(&ctx(&e), mf, 99, None, true);
        assert!(matches!(&rt.patched[&f], Kind::Fader(p) if p.range.1 == 99));
        // Bang con incremento senza giro.
        let b = e.add(Kind::new(NewKind::Special(meta::BANG)), 2, 0, 0);
        e.connect(b, f, 0, 0);
        rt.patched.clear();
        rt.values.insert(f, 126);
        rt.ui_fader(&ctx(&e), b, 127, None, true);
        rt.ui_fader(&ctx(&e), b, 127, None, true);
        assert_eq!(rt.value(&e, f), 127);
        rt.ui_fader(&ctx(&e), b, 123, None, true);
        assert_eq!(rt.value(&e, f), 0);
        // Meta che non serve cablare: Stop, Screenset, Tempo.
        let st = e.add(Kind::new(NewKind::Special(meta::TEMPO)), 2, 0, 0);
        rt.out.clear();
        rt.ui_fader(&ctx(&e), st, 70, None, true);
        assert!(rt.out.iter().any(|o| *o == Out::Ui(UiCmd::Tempo(120.0))));
        // Meta al Transformer.
        let x = e.add(Kind::Transformer(Box::new(XfParams { op_d2: Op { kind: OpKind::Add, a: 0, b: 0 }, ..Default::default() })), 2, 0, 0);
        rt.deliver(&ctx(&e), x, Ev::meta(meta::OP_MIN, 9));
        assert!(matches!(&rt.patched[&x], Kind::Transformer(t) if t.op_d2.a == 9 && t.op_d1.a == 0));
        rt.deliver(&ctx(&e), x, Ev::meta(meta::MAP_POS, 5));
        let mut e2 = e.clone();
        e2.obj_mut(x).unwrap().kind = rt.patched[&x].clone();
        rt.deliver(&ctx(&e2), x, Ev::meta(meta::MAP_VALUE, 77));
        assert!(matches!(&rt.patched[&x], Kind::Transformer(t) if t.map[5] == 77));
    }

    #[test]
    fn transformer_modes() {
        let mk = |mode| XfParams { mode, cond_status: CondOp::Equal, cond_type: EvType::Note, op_d1: Op { kind: OpKind::Add, a: 12, b: 0 }, ..Default::default() };
        let run = |x: XfParams, ev: Ev| -> (Vec<Ev>, Vec<Ev>) {
            let mut e = Environment::default();
            let t = e.add(Kind::Transformer(Box::new(x)), 2, 0, 0);
            let a = e.add(Kind::Monitor, 2, 0, 0);
            let b = e.add(Kind::Monitor, 2, 0, 0);
            e.connect(t, a, 0, 0);
            e.connect(t, b, 0, 0);
            let mut rt = Runtime::new();
            rt.deliver(&ctx(&e), t, ev);
            let g = |m| rt.monitors.get(&m).map(|q| q.iter().cloned().collect()).unwrap_or_default();
            (g(a), g(b))
        };
        let n = Ev::note(0, 60, 100);
        let c = Ev::cc(0, 1, 5);
        assert_eq!(run(mk(XfMode::ApplyPass), n.clone()).0[0].d1, 72);
        assert_eq!(run(mk(XfMode::ApplyPass), c.clone()).0.len(), 1);
        assert!(run(mk(XfMode::ApplyFilter), c.clone()).0.is_empty());
        assert!(run(mk(XfMode::FilterMatching), n.clone()).0.is_empty());
        let cp = run(mk(XfMode::CopyApply), n.clone()).0;
        assert_eq!(cp.iter().map(|e| e.d1).collect::<Vec<_>>(), vec![60, 72]);
        let cr = run(mk(XfMode::CopyApplyReverse), n.clone()).0;
        assert_eq!(cr.iter().map(|e| e.d1).collect::<Vec<_>>(), vec![72, 60]);
        let (a, b) = run(mk(XfMode::ConditionSplitter), n.clone());
        assert_eq!((a.len(), b.len()), (1, 0));
        let (a, b) = run(mk(XfMode::ConditionSplitter), c.clone());
        assert_eq!((a.len(), b.len()), (0, 1));
        // Alternanza tra le due uscite superiori.
        let mut e = Environment::default();
        let t = e.add(Kind::Transformer(Box::new(mk(XfMode::AlternatingSplit))), 2, 0, 0);
        let a = e.add(Kind::Monitor, 2, 0, 0);
        let b = e.add(Kind::Monitor, 2, 0, 0);
        e.connect(t, a, 0, 0);
        e.connect(t, b, 0, 0);
        let mut rt = Runtime::new();
        for _ in 0..3 {
            rt.deliver(&ctx(&e), t, n.clone());
        }
        assert_eq!((rt.monitors[&a].len(), rt.monitors[&b].len()), (2, 1));
        // SysEx mapper: byte 1 = posizione, byte 2 = valore, canale 1 = invia.
        let x = XfParams { mode: XfMode::SysexMapper, cond_status: CondOp::Equal, cond_type: EvType::Control, sysex: vec![0x43, 0, 0], ..Default::default() };
        let (a, _) = run(x.clone(), Ev::cc(0, 2, 9));
        assert_eq!(a[0].sysex, vec![0xF0, 0x43, 0, 9, 0xF7]);
        assert!(run(x.clone(), Ev::cc(1, 2, 9)).0.is_empty());
        assert!(run(x, Ev::note(0, 1, 9)).0.is_empty());
        // Pitch bend a 14 bit: -1- sposta anche il secondo byte.
        let pb = XfParams { op_d1: Op { kind: OpKind::Add, a: 1, b: 0 }, ..Default::default() };
        let mut r = 1;
        let o = pb.apply(&Ev::new(EvType::PitchBend, 0, 5, 64), &mut r);
        assert_eq!((o.d1, o.d2), (5, 65));
        // Operazioni.
        let mut r = 7;
        assert_eq!(Op { kind: OpKind::Scale, a: 50, b: 10 }.apply(100, &[], &mut r), 60);
        assert_eq!(Op { kind: OpKind::Flip, a: 64, b: 0 }.apply(70, &[], &mut r), 58);
        assert_eq!(Op { kind: OpKind::Quantize, a: 10, b: 0 }.apply(23, &[], &mut r), 20);
        assert_eq!(Op { kind: OpKind::Reverse, a: 0, b: 0 }.apply(27, &[], &mut r), 100);
        let rv = Op { kind: OpKind::Random, a: 10, b: 20 }.apply(0, &[], &mut r);
        assert!((10..=20).contains(&rv));
        assert!(Cond { op: CondOp::Inside, a: 10, b: 20 }.test(15));
        assert!(Cond { op: CondOp::Outside, a: 10, b: 20 }.test(25));
    }

    #[test]
    fn arpeggiator() {
        let mut e = Environment::default();
        let a = e.add(Kind::Arpeggiator(ArpParams { resolution: 240, octaves: 2, ..Default::default() }), 2, 0, 0);
        let m = e.add(Kind::Monitor, 2, 0, 0);
        e.connect(a, m, 0, 0);
        let mut rt = Runtime::new();
        let c = ctx(&e);
        rt.deliver(&c, a, Ev::note(0, 64, 100));
        rt.deliver(&c, a, Ev::note(0, 60, 90));
        rt.tick(&c, 240.0 * 4.0 - 1.0);
        let ons: Vec<u8> = rt.monitors[&m].iter().filter(|e| e.is_on()).map(|e| e.d1).collect();
        assert_eq!(ons, vec![60, 64, 72, 76]);
        // Key Limit: le note fuori passano dirette.
        let mut e2 = e.clone();
        if let Kind::Arpeggiator(p) = &mut e2.obj_mut(a).unwrap().kind {
            p.key_lo = 50;
            p.direction = ArpDir::Down;
            p.octaves = 1;
            p.ctrl_base = Some(20);
        }
        let mut rt = Runtime::new();
        rt.deliver(&ctx(&e2), a, Ev::note(0, 40, 100));
        assert_eq!(rt.monitors[&m].len(), 1);
        rt.deliver(&ctx(&e2), a, Ev::note(0, 60, 100));
        rt.deliver(&ctx(&e2), a, Ev::note(0, 67, 100));
        rt.tick(&ctx(&e2), 479.0);
        let ons: Vec<u8> = rt.monitors[&m].iter().filter(|e| e.is_on()).map(|e| e.d1).skip(1).collect();
        assert_eq!(ons, vec![67, 60]);
        // Controller Base: CC 20 = Direzione.
        rt.deliver(&ctx(&e2), a, Ev::cc(0, 20, 0));
        assert!(matches!(&rt.patched[&a], Kind::Arpeggiator(p) if p.direction == ArpDir::Up));
        // Resolution None: arpeggiatore spento.
        let mut e3 = e.clone();
        if let Kind::Arpeggiator(p) = &mut e3.obj_mut(a).unwrap().kind {
            p.resolution = 0;
        }
        let mut rt = Runtime::new();
        rt.deliver(&ctx(&e3), a, Ev::note(0, 60, 1));
        assert_eq!(rt.monitors[&m].len(), 1);
        // Sequenze Up/Down e Up/Down2.
        let held = [(60, 1, 0, 1), (64, 1, 0, 2), (67, 1, 0, 3)];
        let ud = Runtime::arp_seq(&ArpParams { direction: ArpDir::UpDown, ..Default::default() }, &held);
        assert_eq!(ud.iter().map(|x| x.0).collect::<Vec<_>>(), vec![60, 64, 67, 67, 64, 60]);
        let ud2 = Runtime::arp_seq(&ArpParams { direction: ArpDir::UpDown2, ..Default::default() }, &held);
        assert_eq!(ud2.iter().map(|x| x.0).collect::<Vec<_>>(), vec![60, 64, 67, 64]);
        let auto = Runtime::arp_seq(&ArpParams { direction: ArpDir::Auto, ..Default::default() }, &[(67, 1, 0, 1), (60, 1, 0, 2)]);
        assert_eq!(auto[0].0, 67);
    }

    #[test]
    fn delay_line_and_voice_limiter() {
        let mut e = Environment::default();
        let d = e.add(Kind::DelayLine(DelayParams { thru_original: false, repeats: 2, delay: 100, transpose: 12, velocity: -10 }), 2, 0, 0);
        let a = e.add(Kind::Monitor, 2, 0, 0);
        let b = e.add(Kind::Monitor, 2, 0, 0);
        e.connect(d, a, 0, 0);
        e.connect(d, b, 0, 0);
        let mut rt = Runtime::new();
        rt.deliver(&ctx(&e), d, Ev::note(0, 60, 100));
        assert!(rt.monitors.get(&a).is_none());
        rt.tick(&ctx(&e), 1000.0);
        assert_eq!(rt.monitors[&b][0].d1, 72); // eco 1 → cavo 2
        assert_eq!(rt.monitors[&a][0].d1, 84); // eco 2 → cavo 1
        assert_eq!(rt.monitors[&a][0].d2, 80);
        let l = e.add(Kind::VoiceLimiter(LimiterParams { voices: 2, priority: Priority::Top, vel_min: 30 }), 2, 0, 0);
        let m = e.add(Kind::Monitor, 2, 0, 0);
        e.connect(l, m, 0, 0);
        for p in [60, 50, 70] {
            rt.deliver(&ctx(&e), l, Ev::note(0, p, 10));
        }
        let q: Vec<(u8, u8)> = rt.monitors[&m].iter().map(|e| (e.d1, e.d2)).collect();
        assert_eq!(q, vec![(60, 30), (50, 30), (50, 0), (70, 30)]);
        rt.deliver(&ctx(&e), l, Ev::note(0, 50, 0)); // già rubata: ignorata
        assert_eq!(rt.monitors[&m].len(), 4);
    }

    #[test]
    fn splitter_and_chord_memorizer() {
        let mut e = Environment::default();
        let s = e.add(Kind::ChannelSplitter, 2, 0, 0);
        let sum = e.add(Kind::Monitor, 2, 0, 0);
        let c3 = e.add(Kind::Monitor, 2, 0, 0);
        e.connect(s, sum, 0, 0);
        e.connect(s, c3, 3, 0);
        let mut rt = Runtime::new();
        rt.deliver(&ctx(&e), s, Ev::note(2, 60, 1));
        rt.deliver(&ctx(&e), s, Ev::note(5, 60, 1));
        assert_eq!((rt.monitors[&c3].len(), rt.monitors[&sum].len()), (1, 1));
        let mut cp = ChordParams { transpose: 1, key_lo: 48, ..Default::default() };
        cp.chords[0] = vec![0, 4, 7];
        let cm = e.add(Kind::ChordMemorizer(cp), 2, 0, 0);
        let m = e.add(Kind::Monitor, 2, 0, 0);
        e.connect(cm, m, 0, 0);
        rt.deliver(&ctx(&e), cm, Ev::note(0, 60, 100));
        let ons: Vec<u8> = rt.monitors[&m].iter().map(|e| e.d1).collect();
        assert_eq!(ons, vec![61, 65, 68]); // C → C# F G#
        rt.deliver(&ctx(&e), cm, Ev::note(0, 60, 0));
        assert_eq!(rt.monitors[&m].iter().filter(|e| e.is_off()).count(), 3);
        rt.deliver(&ctx(&e), cm, Ev::note(0, 30, 100)); // fuori limite: invariata
        assert_eq!(rt.monitors[&m].back().unwrap().d1, 30);
        // Key = 1: C# → C# F G# (senza trasposizione).
        if let Kind::ChordMemorizer(p) = &mut e.obj_mut(cm).unwrap().kind {
            p.key = 1;
            p.transpose = 0;
        }
        rt.deliver(&ctx(&e), cm, Ev::note(0, 61, 100));
        let last: Vec<u8> = rt.monitors[&m].iter().rev().take(3).map(|e| e.d1).collect();
        assert_eq!(last, vec![68, 65, 61]);
    }

    #[test]
    fn sequencer_channelize_strip_and_keyboard() {
        let mut e = Environment::default();
        let si = e.find_kind(|k| matches!(k, Kind::SequencerInput { .. })).unwrap();
        e.obj_mut(si).unwrap().kind = Kind::SequencerInput { channelize: true };
        let mut rt = Runtime::new();
        rt.input(&ctx(&e), None, Ev::note(6, 60, 1));
        assert!(matches!(rt.out[0], Out::Seq { channelize: true, .. }));
        let st = e.add(Kind::ChannelStrip(StripParams { track: Some(9), ty: StripType::Instrument, ..Default::default() }), 3, 0, 0);
        let k = e.add(Kind::new(NewKind::Keyboard), 2, 0, 0);
        e.connect(k, st, 0, 0);
        rt.out.clear();
        rt.ui_note(&ctx(&e), k, 60, true);
        assert!(rt.out.iter().any(|o| matches!(o, Out::Strip { track: 9, ev, .. } if ev.d2 == 100)));
        assert_eq!(rt.keys[&k][60], 100);
        // Traccia assegnata a un oggetto: gli eventi entrano nel grafo.
        e.set_assign(5, Some((k, 0)));
        rt.out.clear();
        assert!(rt.track_event(&ctx(&e), 5, Ev::note(0, 62, 90)));
        assert!(rt.out.iter().any(|o| matches!(o, Out::Strip { track: 9, .. })));
        assert!(!rt.track_event(&ctx(&e), 6, Ev::note(0, 62, 90)));
        // Assegnare il proprio channel strip = nessuna assegnazione.
        e.set_assign(9, Some((st, 0)));
        assert!(e.assigned(9).is_none());
    }

    #[test]
    fn anticipo_ritardo_negativo() {
        let mut e = Environment::default();
        let i = e.add(Kind::Instrument(InstParams { delay_ms: -40, ..Default::default() }), 2, 0, 0);
        e.set_assign(3, Some((i, 0)));
        assert_eq!(e.advance_ms(3), 40.0);
        assert_eq!(e.advance_ms(4), 0.0);
        // Il ritardo negativo non si applica più come ritardo nel grafo.
        assert_eq!(inst_process(&InstParams { delay_ms: -40, ..Default::default() }, Ev::note(0, 60, 100)).unwrap().1, 0.0);
    }

    #[test]
    fn channel_strip_senza_traccia() {
        let sp = |ty, number| StripParams { ty, number, ..Default::default() };
        assert_eq!(strip_ref(strip_ref_id(&sp(StripType::Input, 2)).unwrap()), StripRef::Input(1));
        assert_eq!(strip_ref(strip_ref_id(&sp(StripType::Bus, 3)).unwrap()), StripRef::Bus(2));
        assert_eq!(strip_ref(strip_ref_id(&sp(StripType::Preview, 0)).unwrap()), StripRef::Preview);
        assert_eq!(strip_ref(strip_ref_id(&sp(StripType::Master, 0)).unwrap()), StripRef::Master);
        assert_eq!(strip_ref_id(&sp(StripType::Audio, 1)), None);
        assert_eq!(strip_ref(7), StripRef::Track(7));
        // Fader → channel strip d'ingresso: comando verso il mixer con il riferimento.
        let mut e = Environment::default();
        let st = e.add(Kind::ChannelStrip(sp(StripType::Input, 1)), 3, 0, 0);
        e.set_assign(5, Some((st, 0)));
        let mut rt = Runtime::new();
        let mut ev = Ev::note(0, 0, 0);
        (ev.ty, ev.d1, ev.d2) = (EvType::Fader, 7, 90);
        assert!(rt.track_event(&ctx(&e), 5, ev));
        assert!(rt.out.iter().any(|o| matches!(o, Out::Ui(UiCmd::StripCtl { track, param: 7, value: 90, .. }) if strip_ref(*track) == StripRef::Input(0))));
    }

    #[test]
    fn touch_tracks() {
        let data = |_id: u64| Some(RegionData { notes: vec![(4, 0, 100, 60, 100), (4, 480, 100, 62, 100)], length: 960 });
        let mut tp = TouchParams::default();
        tp.assign(77, 48, 72, 60);
        tp.rows[60].trigger = TriggerMode::Toggle;
        tp.rows[62].trigger = TriggerMode::GateLoop;
        tp.rows[64].velocity = 100;
        let mut e = Environment::default();
        let t = e.add(Kind::TouchTracks(Box::new(tp)), 2, 0, 0);
        let mut rt = Runtime::new();
        let c = Ctx { env: &e, regions: &data, now: 0.0, song: 0.0, playing: true, focus_channel: 1 };
        rt.deliver(&c, t, Ev::note(0, 60, 100));
        rt.tick(&c, 300.0);
        let ons: Vec<(u64, u8)> = rt.out.iter().filter_map(|o| if let Out::TrackPlay { track, ev, .. } = o { ev.is_on().then_some((*track, ev.d1)) } else { None }).collect();
        assert_eq!(ons, vec![(4, 60)]);
        // Toggle: secondo colpo ferma.
        rt.out.clear();
        rt.deliver(&c, t, Ev::note(0, 60, 100));
        rt.tick(&c, 5000.0);
        assert!(!rt.out.iter().any(|o| matches!(o, Out::TrackPlay { ev, .. } if ev.is_on())));
        // Gate Loop: ripete finché il tasto è tenuto; trasposizione relativa a C3.
        rt.out.clear();
        rt.deliver(&c, t, Ev::note(0, 62, 100));
        let c2 = Ctx { now: 0.0, ..c };
        rt.tick(&c2, 2000.0);
        let n = rt.out.iter().filter(|o| matches!(o, Out::TrackPlay { ev, .. } if ev.is_on() && ev.d1 == 62)).count();
        assert!(n >= 2);
        let c3 = Ctx { now: 2000.0, ..c };
        rt.deliver(&c3, t, Ev::note(0, 62, 0));
        rt.out.clear();
        rt.tick(&c3, 9000.0);
        assert!(!rt.out.iter().any(|o| matches!(o, Out::TrackPlay { ev, .. } if ev.is_on())));
        // Velocity 100%: la velocity del tasto scala quella della regione.
        rt.deliver(&c, t, Ev::note(0, 64, 64));
        rt.tick(&c, 10.0);
        assert!(rt.out.iter().any(|o| matches!(o, Out::TrackPlay { ev, .. } if ev.is_on() && ev.d2 == 50 && ev.d1 == 64)));
    }

    #[test]
    fn macro_layers_and_editing() {
        let mut e = Environment::default();
        let a = e.add(Kind::Monitor, 4, 0, 0);
        let b = e.add(Kind::Monitor, 4, 100, 50);
        e.connect(a, b, 0, 0);
        let (m, warn) = e.make_macro(&[a, b], 4).unwrap();
        assert!(!warn);
        assert_eq!(e.macro_io(m), (Some(a), Some(b)));
        let out = e.add(Kind::Monitor, 4, 300, 0);
        e.connect(m, out, 0, 0);
        let mut rt = Runtime::new();
        rt.deliver(&ctx(&e), m, Ev::note(0, 1, 1));
        assert_eq!(rt.monitors[&out].len(), 1);
        assert!(e.unpack_macro(m));
        assert!(e.obj(a).unwrap().parent.is_none());
        // Livelli: crea sopra il corrente, elimina con gli oggetti; Tutti e Globali protetti.
        let l = e.create_layer(4);
        assert_eq!(e.layers[e.layers.iter().position(|x| x.id == 4).unwrap() + 1].id, l);
        assert_eq!(e.layer_name(l), "(unnamed)");
        let x = e.add(Kind::Monitor, l, 0, 0);
        assert!(e.delete_layer(l));
        assert!(e.obj(x).is_none());
        assert!(!e.delete_layer(LAYER_GLOBAL));
        let g = e.add(Kind::Monitor, LAYER_GLOBAL, 0, 0);
        assert!(e.in_layer(4).contains(&g));
        // Collega in serie, allinea, nomi con numeri.
        let f: Vec<ObjId> = (0..3).map(|i| e.add(Kind::Fader(Box::default()), 4, 10 + i * 40, 200 + i)).collect();
        e.cable_serially(&f);
        assert!(e.cables.iter().any(|c| c.from == f[0] && c.to == f[1]) && e.cables.iter().any(|c| c.from == f[1] && c.to == f[2]));
        e.align(&f);
        assert!(f.iter().all(|i| e.obj(*i).unwrap().y == 200));
        e.rename_numbered(&f, f[0], "Fader 1");
        assert_eq!(e.obj(f[2]).unwrap().name, "Fader 3");
        e.obj_mut(f[0]).unwrap().x = 13;
        e.snap_to_grid(&f);
        assert_eq!(e.obj(f[0]).unwrap().x, 16);
        // Uscite multiple: nuovo triangolo a ogni cavo; uscite speciali usate una sola volta.
        let s = e.add(Kind::ChannelSplitter, 4, 0, 0);
        e.connect(s, a, 2, 0);
        e.connect(s, b, 2, 0);
        assert_eq!(e.cables.iter().filter(|c| c.from == s).count(), 1);
        // Modello buffer: definizione con incremento di canale.
        let clip = e.copy(&[f[0]]);
        e.apply_template(&clip, &f, TemplateWhat::DefChannelInc);
        assert!(matches!(&e.obj(f[2]).unwrap().kind, Kind::Fader(p) if p.output.ch == 3));
        e.apply_template(&clip, &[f[1], f[2]], TemplateWhat::Size);
        // Elimina: via anche i cavi e le assegnazioni.
        e.set_assign(1, Some((f[1], 0)));
        e.delete(&[f[1]]);
        assert!(e.assigned(1).is_none() && !e.cables.iter().any(|c| c.to == f[1] || c.from == f[1]));
        let used = e.used(&[]);
        assert!(used.is_empty());
    }

    #[test]
    fn exchange_environments() {
        let mut src = Environment::default();
        let l = src.create_layer(4);
        src.layers.iter_mut().find(|x| x.id == l).unwrap().name = "Synths".into();
        let i = src.add(Kind::Instrument(InstParams { port: "A".into(), channel: 3, ..Default::default() }), l, 0, 0);
        src.obj_mut(i).unwrap().name = "JX Synth".into();
        let mon = src.add(Kind::Monitor, l, 0, 0);
        src.connect(i, mon, 0, 0);
        let mut dst = Environment::default();
        let li = dst.import_layer(&src, l).unwrap();
        assert_eq!(dst.layer_name(li), "Synths");
        assert_eq!(dst.in_layer(li).iter().filter(|o| dst.obj(**o).unwrap().layer == li).count(), 2);
        assert_eq!(dst.cables.iter().filter(|c| dst.obj(c.from).unwrap().layer == li).count(), 1);
        // Unisci: gli oggetti unici sostituiscono i propri.
        let mut d2 = Environment::default();
        d2.import_merge(&src);
        assert_eq!(d2.objects.iter().filter(|o| matches!(o.kind, Kind::PhysicalInput)).count(), 1);
        assert!(d2.objects.iter().any(|o| o.name == "JX Synth"));
        // Aggiorna: solo gli oggetti nuovi.
        let mut d3 = src.clone();
        let mut s2 = src.clone();
        let nn = s2.add(Kind::Monitor, l, 0, 0);
        assert_eq!(d3.import_update(&s2), 1);
        assert!(d3.obj(nn).is_some());
        assert_eq!(d3.import_update(&s2), 0);
        // Sostituisci per porta/canale e per nome, conservando l'oggetto (e le assegnazioni).
        let mut d4 = Environment::default();
        let x = d4.add(Kind::Instrument(InstParams { port: "A".into(), channel: 3, ..Default::default() }), 4, 0, 0);
        d4.set_assign(1, Some((x, 0)));
        assert_eq!(d4.replace_by_port(&src), 1);
        assert_eq!(d4.obj(x).unwrap().name, "JX Synth");
        assert_eq!(d4.assigned(1).unwrap().obj, x);
        d4.obj_mut(x).unwrap().name = "JX Synth".into();
        assert!(d4.replace_by_name(&src) >= 1);
        // Personalizzato: per nome (≥ 80 %), per porta/canale con le regole di ripiego.
        d4.obj_mut(x).unwrap().name = "JX Synt".into();
        let acts = d4.auto_custom(&src, AssignBy::Name);
        assert!(acts.iter().any(|(id, a)| *id == x && *a == CustomAction::Replace(i)));
        d4.obj_mut(x).unwrap().name = "Totally other".into();
        assert!(d4.auto_custom(&src, AssignBy::Name).iter().any(|(id, a)| *id == x && *a == CustomAction::Keep));
        if let Kind::Instrument(p) = &mut d4.obj_mut(x).unwrap().kind {
            p.port = "Z".into();
        }
        assert!(d4.auto_custom(&src, AssignBy::PortChannel).iter().any(|(id, a)| *id == x && *a == CustomAction::Replace(i)));
        let del = d4.auto_custom(&src, AssignBy::Delete);
        d4.apply_custom(&src, &del);
        assert!(d4.objects.is_empty());
        let mut d5 = Environment::default();
        d5.total_replace(&src);
        assert_eq!(d5, src);
        assert!(name_similarity("Fader 10", "Fader 1") >= 0.8);
    }

    #[test]
    fn gm_mixer_and_mmc() {
        let g = GmMixerParams { channel: 3, ..Default::default() };
        let v = gm_module_events(&g, 1);
        assert!(v.iter().all(|e| e.ch == 3));
        assert!(v.contains(&Ev::cc(3, 7, 100)));
        let mut g2 = g.clone();
        g2.modules[1].mute = true;
        assert!(gm_module_events(&g2, 1).contains(&Ev::cc(3, 7, 0)));
        g2.standard = GmStandard::Gs;
        assert_eq!(gm_reset(&g2)[0].sysex, vec![0xF0, 0x41, 0x10, 0x42, 0x12, 0x40, 0x00, 0x7F, 0x00, 0x41, 0xF7]);
        assert_eq!(gm_fx(&g2).len(), 4);
        let mut armed = vec![false; 12];
        armed[0] = true;
        armed[8] = true; // V (extra)
        let m = mmc_record(true, &armed, 8);
        assert_eq!(&m.sysex[..7], &[0xF0, 0x7F, 0x7F, 0x06, 0x40, 4, 0x4F]);
        assert_eq!(m.sysex[8], 0b0010_0001);
    }
}
