//! Interfaccia tra il motore e i processori audio esterni (plug-in).
//!
//! Il motore non sa nulla di VST3: riceve oggetti che implementano
//! `PluginProcessor` e li chiama dal thread audio.

/// Messaggio MIDI di canale (il canale è in `MidiEvent`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiMsg {
    NoteOn {
        pitch: u8,
        velocity: u8,
    },
    NoteOff {
        pitch: u8,
        /// Release velocity (1–127). Il valore predefinito per gli eventi
        /// generati dal sequencer è `RELEASE_VELOCITY`.
        velocity: u8,
    },
    /// Control change (es. 64 = pedale sustain, 1 = modulazione).
    Cc {
        cc: u8,
        value: u8,
    },
    /// Pitch bend, 0..=16383 (8192 = centro).
    PitchBend(u16),
    /// Program change.
    Program(u8),
    /// Aftertouch di canale.
    Aftertouch(u8),
    /// Aftertouch polifonico.
    PolyAftertouch {
        pitch: u8,
        value: u8,
    },
}

/// Release velocity predefinita per le note-off generate dal sequencer e dai
/// comandi interni (i controllori esterni possono inviare un valore diverso).
pub const RELEASE_VELOCITY: u8 = 64;

impl MidiMsg {
    /// Decodifica un messaggio MIDI grezzo (qualsiasi canale).
    pub fn parse(bytes: &[u8]) -> Option<MidiMsg> {
        Self::parse_ch(bytes).map(|(_, m)| m)
    }

    /// Decodifica un messaggio MIDI grezzo con il suo canale (0 = canale 1).
    pub fn parse_ch(bytes: &[u8]) -> Option<(u8, MidiMsg)> {
        let status = *bytes.first()?;
        if status >= 0xf0 {
            return None;
        }
        let ch = status & 0x0f;
        let d1 = bytes.get(1).copied().unwrap_or(0) & 0x7f;
        let d2 = bytes.get(2).copied().unwrap_or(0) & 0x7f;
        match status & 0xf0 {
            0x90 if d2 > 0 => Some((ch, MidiMsg::NoteOn { pitch: d1, velocity: d2 })),
            0x90 | 0x80 => Some((ch, MidiMsg::NoteOff { pitch: d1, velocity: d2 })),
            0xa0 => Some((ch, MidiMsg::PolyAftertouch { pitch: d1, value: d2 })),
            0xb0 => Some((ch, MidiMsg::Cc { cc: d1, value: d2 })),
            0xc0 => Some((ch, MidiMsg::Program(d1))),
            0xd0 => Some((ch, MidiMsg::Aftertouch(d1))),
            0xe0 => Some((ch, MidiMsg::PitchBend(((d2 as u16) << 7) | d1 as u16))),
            _ => None,
        }
    }

    /// Byte MIDI del messaggio sul canale `ch` (0–15).
    pub fn bytes(&self, ch: u8) -> ([u8; 3], usize) {
        let c = ch & 15;
        match *self {
            MidiMsg::NoteOn { pitch, velocity } => ([0x90 | c, pitch & 127, velocity & 127], 3),
            MidiMsg::NoteOff { pitch, velocity } => ([0x80 | c, pitch & 127, velocity & 127], 3),
            MidiMsg::PolyAftertouch { pitch, value } => ([0xa0 | c, pitch & 127, value & 127], 3),
            MidiMsg::Cc { cc, value } => ([0xb0 | c, cc & 127, value & 127], 3),
            MidiMsg::Program(p) => ([0xc0 | c, p & 127, 0], 2),
            MidiMsg::Aftertouch(v) => ([0xd0 | c, v & 127, 0], 2),
            MidiMsg::PitchBend(v) => ([0xe0 | c, (v & 127) as u8, ((v >> 7) & 127) as u8], 3),
        }
    }
}

/// Evento MIDI con posizione (campione) all'interno del blocco.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiEvent {
    pub frame: u32,
    pub msg: MidiMsg,
    /// Canale MIDI 0–15 (canale 1 = 0).
    pub channel: u8,
}

/// Informazioni di trasporto passate ai plug-in (per arpeggiatori, LFO a tempo…).
#[derive(Clone, Copy, Debug, Default)]
pub struct Transport {
    pub playing: bool,
    pub bpm: f64,
    /// Posizione in semiminime dall'inizio.
    pub ppq_position: f64,
    pub beats_per_bar: u32,
    /// Denominatore del tempo in chiave (4, 8…).
    pub beat_unit: u32,
    /// Inizio della battuta corrente, in semiminime.
    pub bar_start_ppq: f64,
    pub sample_rate: f64,
    pub cycle: Option<(f64, f64)>,
}

/// Processore audio eseguito nel thread audio.
pub trait PluginProcessor: Send {
    /// Elabora un blocco stereo **sul posto**: in ingresso c'è l'audio della traccia
    /// (silenzio per gli strumenti), in uscita deve esserci il risultato.
    fn process(&mut self, events: &[MidiEvent], transport: &Transport, left: &mut [f32], right: &mut [f32]);

    /// Imposta un parametro (valore normalizzato 0..1) dal thread audio: automazione.
    /// Vale dal prossimo `process`.
    fn set_param(&mut self, _id: u32, _value: f64) {}

    /// Latenza introdotta dal plug-in, in campioni (per la compensazione).
    fn latency(&self) -> u32 {
        0
    }

    /// Coppie stereo di uscita supplementari (strumenti multi-uscita: uscite 3-4, 5-6…).
    fn aux_outputs(&self) -> usize {
        0
    }

    /// Uscita supplementare `pair` (0 = uscite 3-4) dell'ultimo blocco elaborato.
    fn aux_output(&self, _pair: usize) -> Option<(&[f32], &[f32])> {
        None
    }
}

/// Evento registrato dal motore durante la registrazione.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordedEvent {
    pub track: u64,
    /// Posizione in tick al momento in cui il motore ha ricevuto il messaggio.
    pub tick: f64,
    pub msg: MidiMsg,
    /// Il trasporto era in riproduzione (fuori dal pre-conteggio): l'evento si può registrare.
    pub playing: bool,
    /// Articolazione corrente della traccia (0 = nessuna).
    pub art: u8,
}
