//! Articulation Set (come in Logic): articolazioni con ID, interruttori (keyswitch in ingresso)
//! e trasformazioni in uscita (keyswitch o controller verso lo strumento, anche VST).

use crate::plugin::MidiMsg;
use serde::{Deserialize, Serialize};

/// Un'articolazione: nome, ID e canale MIDI.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Articulation {
    pub id: u8,
    pub name: String,
    /// Canale MIDI dell'articolazione (0 = "-", tutti).
    #[serde(default)]
    pub channel: u8,
    /// Simbolo per lo Score Editor (0 = nessuno).
    #[serde(default)]
    pub symbol: u8,
}

/// Tipo di messaggio di un interruttore o di un'uscita.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ArtMsgKind {
    #[default]
    NoteOn,
    NoteOff,
    PolyAftertouch,
    Controller,
    Program,
    Aftertouch,
    PitchBend,
    /// Solo per gli interruttori: la velocity della nota sceglie l'articolazione.
    Velocity,
}

impl ArtMsgKind {
    pub const SWITCH: [ArtMsgKind; 8] =
        [ArtMsgKind::NoteOn, ArtMsgKind::NoteOff, ArtMsgKind::PolyAftertouch, ArtMsgKind::Controller, ArtMsgKind::Program, ArtMsgKind::Aftertouch, ArtMsgKind::PitchBend, ArtMsgKind::Velocity];
    pub const OUTPUT: [ArtMsgKind; 7] = [ArtMsgKind::NoteOn, ArtMsgKind::NoteOff, ArtMsgKind::PolyAftertouch, ArtMsgKind::Controller, ArtMsgKind::Program, ArtMsgKind::Aftertouch, ArtMsgKind::PitchBend];
    pub fn label(self) -> &'static str {
        match self {
            ArtMsgKind::NoteOn => "Note On",
            ArtMsgKind::NoteOff => "Note Off",
            ArtMsgKind::PolyAftertouch => "Poly Aftertouch",
            ArtMsgKind::Controller => "Controller",
            ArtMsgKind::Program => "Program",
            ArtMsgKind::Aftertouch => "Aftertouch",
            ArtMsgKind::PitchBend => "Pitch Bend",
            ArtMsgKind::Velocity => "Velocity",
        }
    }
    /// Il tipo ha un selettore (nota o numero di controller)?
    pub fn has_selector(self) -> bool {
        matches!(self, ArtMsgKind::NoteOn | ArtMsgKind::NoteOff | ArtMsgKind::PolyAftertouch | ArtMsgKind::Controller)
    }
}

/// Modo di un interruttore.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum SwitchMode {
    #[default]
    Permanent,
    PermanentRetrigger,
    PermanentTrigger,
    Momentary,
    MomentaryRetrigger,
    MomentaryTrigger,
    Toggle,
    ToggleRetrigger,
    ToggleTrigger,
}

impl SwitchMode {
    pub const ALL: [SwitchMode; 9] = [
        SwitchMode::Permanent,
        SwitchMode::PermanentRetrigger,
        SwitchMode::PermanentTrigger,
        SwitchMode::Momentary,
        SwitchMode::MomentaryRetrigger,
        SwitchMode::MomentaryTrigger,
        SwitchMode::Toggle,
        SwitchMode::ToggleRetrigger,
        SwitchMode::ToggleTrigger,
    ];
    pub fn label(self) -> &'static str {
        match self {
            SwitchMode::Permanent => "Permanent",
            SwitchMode::PermanentRetrigger => "Permanent (Retrigger)",
            SwitchMode::PermanentTrigger => "Permanent (Trigger)",
            SwitchMode::Momentary => "Momentary",
            SwitchMode::MomentaryRetrigger => "Momentary (Retrigger)",
            SwitchMode::MomentaryTrigger => "Momentary (Trigger)",
            SwitchMode::Toggle => "Toggle",
            SwitchMode::ToggleRetrigger => "Toggle (Retrigger)",
            SwitchMode::ToggleTrigger => "Toggle (Trigger)",
        }
    }
    fn retrigger(self) -> bool {
        matches!(self, SwitchMode::PermanentRetrigger | SwitchMode::MomentaryRetrigger | SwitchMode::ToggleRetrigger)
    }
}

/// Interruttore: un messaggio in ingresso che sceglie un'articolazione.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ArtSwitch {
    pub art: u8,
    pub kind: ArtMsgKind,
    /// Nota o numero di controller.
    pub selector: u8,
    pub lo: u8,
    pub hi: u8,
    pub mode: SwitchMode,
}

/// Messaggio mandato allo strumento quando si suona un'articolazione.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ArtOutputMsg {
    pub kind: ArtMsgKind,
    /// Canale 1–16 (0 = "-": quello della traccia).
    pub channel: u8,
    pub selector: u8,
    /// Valore (velocity del keyswitch, valore del controller…).
    pub value: u8,
}

/// Uscita di un'articolazione (fino a tre messaggi con "Activate Multiple Outputs").
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ArtOutput {
    pub art: u8,
    pub msgs: Vec<ArtOutputMsg>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ArticulationSet {
    pub name: String,
    pub articulations: Vec<Articulation>,
    #[serde(default)]
    pub switches: Vec<ArtSwitch>,
    /// MIDI Remote: gli interruttori rispondono ai messaggi in ingresso.
    #[serde(default = "yes")]
    pub switch_remote: bool,
    /// Canale degli interruttori (0 = tutti).
    #[serde(default)]
    pub switch_channel: u8,
    /// Spostamento di ottava dei keyswitch.
    #[serde(default)]
    pub octave_offset: i8,
    #[serde(default)]
    pub outputs: Vec<ArtOutput>,
}

fn yes() -> bool {
    true
}

impl Default for ArticulationSet {
    fn default() -> Self {
        ArticulationSet { name: crate::lang::tx("Nuovo set", "New Set").into(), articulations: Vec::new(), switches: Vec::new(), switch_remote: true, switch_channel: 0, octave_offset: 0, outputs: Vec::new() }
    }
}

impl ArticulationSet {
    pub fn name_of(&self, id: u8) -> Option<&str> {
        self.articulations.iter().find(|a| a.id == id).map(|a| a.name.as_str())
    }

    /// Prossimo ID libero (da 1).
    pub fn next_id(&self) -> u8 {
        (1..=254u8).find(|i| !self.articulations.iter().any(|a| a.id == *i)).unwrap_or(255)
    }

    /// Messaggi da mandare allo strumento prima di una nota con l'articolazione `art`:
    /// (canale 0–15 o None = quello della traccia, messaggio).
    pub fn output_for(&self, art: u8) -> Vec<(Option<u8>, MidiMsg)> {
        let Some(o) = self.outputs.iter().find(|o| o.art == art) else { return Vec::new() };
        o.msgs
            .iter()
            .filter_map(|m| {
                let ch = (m.channel > 0).then(|| m.channel.clamp(1, 16) - 1);
                let msg = match m.kind {
                    ArtMsgKind::NoteOn => MidiMsg::NoteOn { pitch: m.selector & 127, velocity: m.value.clamp(1, 127) },
                    ArtMsgKind::NoteOff => MidiMsg::NoteOff { pitch: m.selector & 127, velocity: m.value.clamp(1, 127) },
                    ArtMsgKind::PolyAftertouch => MidiMsg::PolyAftertouch { pitch: m.selector & 127, value: m.value & 127 },
                    ArtMsgKind::Controller => MidiMsg::Cc { cc: m.selector & 127, value: m.value & 127 },
                    ArtMsgKind::Program => MidiMsg::Program(m.value & 127),
                    ArtMsgKind::Aftertouch => MidiMsg::Aftertouch(m.value & 127),
                    ArtMsgKind::PitchBend => MidiMsg::PitchBend((m.value as u16 & 127) << 7),
                    ArtMsgKind::Velocity => return None,
                };
                Some((ch, msg))
            })
            .collect()
    }

    /// Canale di uscita di un'articolazione (0–15), se ne ha uno.
    pub fn channel_for(&self, art: u8) -> Option<u8> {
        self.articulations.iter().find(|a| a.id == art).and_then(|a| (a.channel > 0).then(|| a.channel.clamp(1, 16) - 1))
    }

    /// Interruttore che corrisponde a un messaggio in ingresso (sul canale `ch`, 0–15).
    pub fn switch_for(&self, msg: &MidiMsg, ch: u8) -> Option<&ArtSwitch> {
        if !self.switch_remote || (self.switch_channel > 0 && self.switch_channel != ch + 1) {
            return None;
        }
        let shift = self.octave_offset as i16 * 12;
        let note = |sel: u8, pitch: u8| (sel as i16 + shift) == pitch as i16;
        self.switches.iter().find(|s| match (s.kind, msg) {
            (ArtMsgKind::NoteOn, MidiMsg::NoteOn { pitch, velocity }) => note(s.selector, *pitch) && (s.lo..=s.hi).contains(velocity),
            (ArtMsgKind::NoteOff, MidiMsg::NoteOff { pitch, .. }) => note(s.selector, *pitch),
            (ArtMsgKind::PolyAftertouch, MidiMsg::PolyAftertouch { pitch, value }) => note(s.selector, *pitch) && (s.lo..=s.hi).contains(value),
            (ArtMsgKind::Controller, MidiMsg::Cc { cc, value }) => *cc == s.selector && (s.lo..=s.hi).contains(value),
            (ArtMsgKind::Program, MidiMsg::Program(v)) => (s.lo..=s.hi).contains(v),
            (ArtMsgKind::Aftertouch, MidiMsg::Aftertouch(v)) => (s.lo..=s.hi).contains(v),
            (ArtMsgKind::PitchBend, MidiMsg::PitchBend(v)) => (s.lo..=s.hi).contains(&((*v >> 7) as u8)),
            _ => false,
        })
    }

    /// Keyswitch (note) usati dagli interruttori, per non farli suonare.
    pub fn is_keyswitch_note(&self, pitch: u8) -> bool {
        let shift = self.octave_offset as i16 * 12;
        self.switch_remote && self.switches.iter().any(|s| matches!(s.kind, ArtMsgKind::NoteOn | ArtMsgKind::NoteOff) && s.selector as i16 + shift == pitch as i16)
    }
}

/// Stato degli interruttori di una traccia durante l'esecuzione dal vivo.
#[derive(Clone, Debug, Default)]
pub struct ArtState {
    /// Articolazione corrente (0 = nessuna).
    pub current: u8,
    /// Articolazione prima di un interruttore momentaneo o toggle.
    previous: u8,
    /// Interruttore momentaneo tenuto (nota o controller) che va rilasciato.
    momentary: Option<(ArtMsgKind, u8)>,
}

/// Risultato dell'elaborazione di un messaggio dal vivo.
#[derive(Debug, PartialEq)]
pub enum ArtInput {
    /// Il messaggio passa allo strumento.
    Pass,
    /// Messaggio consumato da un interruttore; `retrigger` = risuonare le note tenute.
    Switched { retrigger: bool },
    /// Messaggio consumato senza cambiare articolazione (rilascio di un keyswitch).
    Consumed,
}

impl ArtState {
    pub fn input(&mut self, set: &ArticulationSet, msg: &MidiMsg, ch: u8) -> ArtInput {
        // Rilascio di un interruttore momentaneo.
        if let Some((kind, sel)) = self.momentary {
            let released = match (kind, msg) {
                (ArtMsgKind::NoteOn, MidiMsg::NoteOff { pitch, .. }) | (ArtMsgKind::NoteOn, MidiMsg::NoteOn { pitch, velocity: 0 }) => *pitch == sel,
                (ArtMsgKind::Controller, MidiMsg::Cc { cc, .. }) => *cc == sel && set.switch_for(msg, ch).is_none(),
                _ => false,
            };
            if released {
                self.current = self.previous;
                self.momentary = None;
                return ArtInput::Switched { retrigger: false };
            }
        }
        if let MidiMsg::NoteOff { pitch, .. } = msg {
            if set.is_keyswitch_note(*pitch) && set.switch_for(msg, ch).is_none() {
                return ArtInput::Consumed;
            }
        }
        let Some(sw) = set.switch_for(msg, ch) else {
            // Switch "Velocity": la velocity della nota sceglie l'articolazione (la nota suona).
            if let MidiMsg::NoteOn { velocity, .. } = msg {
                if let Some(sw) = set.switches.iter().find(|s| s.kind == ArtMsgKind::Velocity && (s.lo..=s.hi).contains(velocity)) {
                    self.current = sw.art;
                }
            }
            return ArtInput::Pass;
        };
        let (art, mode) = (sw.art, sw.mode);
        match mode {
            SwitchMode::Permanent | SwitchMode::PermanentRetrigger | SwitchMode::PermanentTrigger => {
                self.current = art;
            }
            SwitchMode::Momentary | SwitchMode::MomentaryRetrigger | SwitchMode::MomentaryTrigger => {
                if self.momentary.is_none() {
                    self.previous = self.current;
                }
                self.current = art;
                let sel = match msg {
                    MidiMsg::NoteOn { pitch, .. } => Some((ArtMsgKind::NoteOn, *pitch)),
                    MidiMsg::Cc { cc, .. } => Some((ArtMsgKind::Controller, *cc)),
                    _ => None,
                };
                self.momentary = sel;
            }
            SwitchMode::Toggle | SwitchMode::ToggleRetrigger | SwitchMode::ToggleTrigger => {
                if self.current == art {
                    self.current = self.previous;
                } else {
                    self.previous = self.current;
                    self.current = art;
                }
            }
        }
        ArtInput::Switched { retrigger: mode.retrigger() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set() -> ArticulationSet {
        ArticulationSet {
            name: "Strings".into(),
            articulations: vec![
                Articulation { id: 1, name: "Sustain".into(), channel: 0, symbol: 0 },
                Articulation { id: 2, name: "Staccato".into(), channel: 0, symbol: 0 },
                Articulation { id: 3, name: "Trill".into(), channel: 0, symbol: 0 },
            ],
            switches: vec![
                ArtSwitch { art: 1, kind: ArtMsgKind::NoteOn, selector: 24, lo: 1, hi: 127, mode: SwitchMode::Permanent },
                ArtSwitch { art: 2, kind: ArtMsgKind::NoteOn, selector: 25, lo: 1, hi: 127, mode: SwitchMode::Permanent },
                ArtSwitch { art: 3, kind: ArtMsgKind::NoteOn, selector: 26, lo: 1, hi: 127, mode: SwitchMode::Momentary },
            ],
            switch_remote: true,
            switch_channel: 0,
            octave_offset: 0,
            outputs: vec![ArtOutput { art: 2, msgs: vec![ArtOutputMsg { kind: ArtMsgKind::NoteOn, channel: 0, selector: 12, value: 100 }] }],
        }
    }

    #[test]
    fn keyswitches_choose_articulation() {
        let s = set();
        let mut st = ArtState::default();
        assert_eq!(st.input(&s, &MidiMsg::NoteOn { pitch: 60, velocity: 90 }, 0), ArtInput::Pass);
        assert_eq!(st.input(&s, &MidiMsg::NoteOn { pitch: 25, velocity: 90 }, 0), ArtInput::Switched { retrigger: false });
        assert_eq!(st.current, 2);
        assert_eq!(st.input(&s, &MidiMsg::NoteOff { pitch: 25, velocity: 64 }, 0), ArtInput::Consumed);
        // Momentaneo: torna allo staccato al rilascio.
        st.input(&s, &MidiMsg::NoteOn { pitch: 26, velocity: 90 }, 0);
        assert_eq!(st.current, 3);
        st.input(&s, &MidiMsg::NoteOff { pitch: 26, velocity: 64 }, 0);
        assert_eq!(st.current, 2);
    }

    #[test]
    fn octave_offset_moves_keyswitches() {
        let mut s = set();
        s.octave_offset = 2;
        let mut st = ArtState::default();
        assert_eq!(st.input(&s, &MidiMsg::NoteOn { pitch: 25, velocity: 90 }, 0), ArtInput::Pass);
        assert!(matches!(st.input(&s, &MidiMsg::NoteOn { pitch: 49, velocity: 90 }, 0), ArtInput::Switched { .. }));
        assert_eq!(st.current, 2);
    }

    #[test]
    fn output_transforms_to_keyswitch() {
        let s = set();
        assert_eq!(s.output_for(2), vec![(None, MidiMsg::NoteOn { pitch: 12, velocity: 100 })]);
        assert!(s.output_for(1).is_empty());
    }
}
