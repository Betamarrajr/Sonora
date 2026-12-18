//! Impostazioni di registrazione e del metronomo, come in Logic Pro:
//! - Impostazioni > Registrazione (globali): tipo di file, profondità, abilitazione automatica,
//!   registrazioni sovrapposte MIDI e audio, modo Sostituisci;
//! - Impostazioni progetto > Registrazione: conteggio o pre-roll, colorazione delle take,
//!   riduzione dati MIDI, cancellazione dei duplicati, percorso di registrazione;
//! - Impostazioni progetto > Metronomo: condizioni del clic, unità ritmiche, clic audio e MIDI.

use crate::lang::tx;
use serde::{Deserialize, Serialize};

/// Formato dei file audio registrati.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecFileType {
    Aiff,
    #[default]
    Wave,
    Caf,
}

impl RecFileType {
    pub const ALL: [RecFileType; 3] = [RecFileType::Aiff, RecFileType::Wave, RecFileType::Caf];
    pub fn label(self) -> &'static str {
        match self {
            RecFileType::Aiff => "AIFF",
            RecFileType::Wave => "WAVE (BWF)",
            RecFileType::Caf => "CAF",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            RecFileType::Aiff => "aif",
            RecFileType::Wave => "wav",
            RecFileType::Caf => "caf",
        }
    }
}

/// Profondità dei file registrati.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecBitDepth {
    B16,
    #[default]
    B24,
    F32,
}

impl RecBitDepth {
    pub const ALL: [RecBitDepth; 3] = [RecBitDepth::B16, RecBitDepth::B24, RecBitDepth::F32];
    pub fn label(self) -> &'static str {
        match self {
            RecBitDepth::B16 => "16 bit",
            RecBitDepth::B24 => "24 bit",
            RecBitDepth::F32 => tx("32 bit (virgola mobile)", "32-bit float"),
        }
    }
    pub fn bits(self) -> u16 {
        match self {
            RecBitDepth::B16 => 16,
            RecBitDepth::B24 => 24,
            RecBitDepth::F32 => 32,
        }
    }
}

/// Abilitazione automatica della registrazione sulle tracce di strumento.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutoRecEnable {
    #[default]
    Focused,
    AllSelected,
}

/// Registrazioni MIDI sovrapposte, ciclo non attivo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MidiCycleOff {
    TakeFolder,
    /// Default di Logic (menu Registra ▸ Registrazioni MIDI sovrapposte, dump AX).
    #[default]
    Merge,
    Overlap,
    OverlapMergeSelected,
    CreateTrack,
    CreateAlternative,
}

impl MidiCycleOff {
    pub const ALL: [MidiCycleOff; 6] = [MidiCycleOff::TakeFolder, MidiCycleOff::Merge, MidiCycleOff::Overlap, MidiCycleOff::OverlapMergeSelected, MidiCycleOff::CreateTrack, MidiCycleOff::CreateAlternative];
    pub fn label(self) -> &'static str {
        match self {
            MidiCycleOff::TakeFolder => tx("Crea cartella di registrazioni", "Create Take Folder"),
            MidiCycleOff::Merge => tx("Unisci", "Merge"),
            MidiCycleOff::Overlap => tx("Sovrapposizione", "Overlap"),
            MidiCycleOff::OverlapMergeSelected => tx("Sovrapponi/unisci regioni selezionate", "Overlap/Merge Selected Regions"),
            MidiCycleOff::CreateTrack => tx("Crea traccia", "Create Track"),
            MidiCycleOff::CreateAlternative => tx("Crea traccia alternativa", "Create Track Alternative"),
        }
    }
}

/// Registrazioni MIDI sovrapposte, ciclo attivo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MidiCycleOn {
    TakeFolder,
    /// Default di Logic (menu Registra ▸ Registrazioni MIDI sovrapposte, dump AX).
    #[default]
    Merge,
    MergeCurrentOnly,
    CreateTracks,
    CreateTracksMute,
    CreateAlternatives,
}

impl MidiCycleOn {
    pub const ALL: [MidiCycleOn; 6] = [MidiCycleOn::TakeFolder, MidiCycleOn::Merge, MidiCycleOn::MergeCurrentOnly, MidiCycleOn::CreateTracks, MidiCycleOn::CreateTracksMute, MidiCycleOn::CreateAlternatives];
    pub fn label(self) -> &'static str {
        match self {
            MidiCycleOn::TakeFolder => tx("Crea cartella di registrazioni", "Create Take Folder"),
            MidiCycleOn::Merge => tx("Unisci", "Merge"),
            MidiCycleOn::MergeCurrentOnly => tx("Unisci solo la registrazione attuale", "Merge Current Recording Only"),
            MidiCycleOn::CreateTracks => tx("Crea tracce", "Create Tracks"),
            MidiCycleOn::CreateTracksMute => tx("Crea tracce e silenzia", "Create Tracks and Mute"),
            MidiCycleOn::CreateAlternatives => tx("Crea tracce alternative", "Create Track Alternatives"),
        }
    }
}

/// Comportamento del modo Sostituisci (registrazioni MIDI).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReplaceMode {
    #[default]
    RegionErase,
    RegionPunch,
    ContentErase,
    ContentPunch,
}

impl ReplaceMode {
    pub const ALL: [ReplaceMode; 4] = [ReplaceMode::RegionErase, ReplaceMode::RegionPunch, ReplaceMode::ContentErase, ReplaceMode::ContentPunch];
    pub fn label(self) -> &'static str {
        match self {
            ReplaceMode::RegionErase => tx("Cancellazione regione", "Region Erase"),
            ReplaceMode::RegionPunch => tx("Punch regione", "Region Punch"),
            ReplaceMode::ContentErase => tx("Cancellazione contenuti", "Content Erase"),
            ReplaceMode::ContentPunch => tx("Punch contenuto", "Content Punch"),
        }
    }
    /// Si cancella solo dove arrivano nuovi dati.
    pub fn punch(self) -> bool {
        matches!(self, ReplaceMode::RegionPunch | ReplaceMode::ContentPunch)
    }
    /// Si cancella il contenuto (le note) invece delle regioni.
    pub fn content(self) -> bool {
        matches!(self, ReplaceMode::ContentErase | ReplaceMode::ContentPunch)
    }
}

/// Registrazioni audio sovrapposte, ciclo non attivo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioCycleOff {
    #[default]
    TakeFolder,
    CreateTrack,
    CreateAlternative,
}

impl AudioCycleOff {
    pub const ALL: [AudioCycleOff; 3] = [AudioCycleOff::TakeFolder, AudioCycleOff::CreateTrack, AudioCycleOff::CreateAlternative];
    pub fn label(self) -> &'static str {
        match self {
            AudioCycleOff::TakeFolder => tx("Crea cartella di registrazioni", "Create Take Folder"),
            AudioCycleOff::CreateTrack => tx("Crea nuova traccia", "Create New Track"),
            AudioCycleOff::CreateAlternative => tx("Crea traccia alternativa", "Create Track Alternative"),
        }
    }
}

/// Registrazioni audio sovrapposte, ciclo attivo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioCycleOn {
    #[default]
    TakeFolder,
    CreateTracksMute,
    CreateAlternatives,
}

impl AudioCycleOn {
    pub const ALL: [AudioCycleOn; 3] = [AudioCycleOn::TakeFolder, AudioCycleOn::CreateTracksMute, AudioCycleOn::CreateAlternatives];
    pub fn label(self) -> &'static str {
        match self {
            AudioCycleOn::TakeFolder => tx("Crea cartella di registrazioni", "Create Take Folder"),
            AudioCycleOn::CreateTracksMute => tx("Crea tracce e silenzia", "Create Tracks and Mute"),
            AudioCycleOn::CreateAlternatives => tx("Crea tracce alternative", "Create Track Alternatives"),
        }
    }
}

/// Impostazioni > Registrazione (valgono per tutti i progetti).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordingPrefs {
    pub file_type: RecFileType,
    pub bit_depth: RecBitDepth,
    pub auto_rec_enable: AutoRecEnable,
    pub midi_cycle_off: MidiCycleOff,
    pub midi_cycle_on: MidiCycleOn,
    pub replace: ReplaceMode,
    pub audio_cycle_off: AudioCycleOff,
    pub audio_cycle_on: AudioCycleOn,
}

/// Durata del conteggio (Impostazioni progetto > Registrazione).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountIn {
    None,
    /// 1–6 battute.
    Bars(u8),
    /// Numero di semiminime (x/4).
    Beats(u8),
}

impl Default for CountIn {
    fn default() -> Self {
        CountIn::Bars(1)
    }
}

impl CountIn {
    pub fn all() -> Vec<CountIn> {
        let mut v = vec![CountIn::None];
        v.extend((1..=6).map(CountIn::Bars));
        // Logic: da 1/4 a 9/4 (menu Registra ▸ Conteggio).
        v.extend((1..=9).map(CountIn::Beats));
        v
    }
    pub fn label(self) -> String {
        match self {
            CountIn::None => tx("Nessuno", "None").into(),
            CountIn::Bars(1) => tx("1 misura", "1 Bar").into(),
            CountIn::Bars(n) => crate::tf!("{} misure", "{} Bars", n),
            CountIn::Beats(n) => format!("{n}/4"),
        }
    }
}

/// Impostazioni progetto > Registrazione.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordingSettings {
    pub count_in: CountIn,
    /// Pulsante Pre-roll al posto del conteggio, con la durata in secondi (fino a 60).
    pub use_pre_roll: bool,
    pub pre_roll_secs: f32,
    pub allow_tempo_rec: bool,
    pub colorize_takes: bool,
    pub midi_reduction: bool,
    pub erase_duplicates: bool,
    /// Cartella di registrazione esterna (None = nel progetto).
    pub path: Option<String>,
}

impl Default for RecordingSettings {
    fn default() -> Self {
        RecordingSettings { count_in: CountIn::Bars(1), use_pre_roll: false, pre_roll_secs: 0.0, allow_tempo_rec: false, colorize_takes: false, midi_reduction: true, erase_duplicates: true, path: None }
    }
}

/// Unità ritmiche del metronomo.
pub const CLICK_BAR: usize = 0;
pub const CLICK_GROUP: usize = 1;
pub const CLICK_BEAT: usize = 2;
pub const CLICK_DIV: usize = 3;

/// Impostazioni progetto > Metronomo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MetronomeSettings {
    /// Modo semplice: il pulsante accende e spegne il clic ovunque.
    pub simple: bool,
    pub click_rec: bool,
    pub only_count_in: bool,
    pub polyphonic: bool,
    /// Barra, Gruppo, Battito, Divisione attivi.
    pub units: [bool; 4],
    pub audio_click: bool,
    pub notes: [u8; 4],
    pub velocities: [u8; 4],
    /// Tono: da clic secco (0) a legnetto intonato (1).
    pub tone: f32,
    pub volume_db: f32,
    /// Uscita del clic: coppia di uscite dell'interfaccia (0 = 1–2).
    pub output: u8,
    pub midi_click: bool,
    pub midi_channels: [u8; 4],
    pub midi_notes: [u8; 4],
    pub midi_velocities: [u8; 4],
    pub midi_port: String,
}

impl Default for MetronomeSettings {
    fn default() -> Self {
        MetronomeSettings {
            simple: true,
            click_rec: true,
            only_count_in: false,
            polyphonic: true,
            units: [true, true, true, false],
            audio_click: true,
            // Valori di Logic (Do centrale = C3): G5, D#5, C5, C2.
            notes: [91, 87, 84, 48],
            velocities: [127, 119, 112, 60],
            tone: 0.35,
            volume_db: -6.0,
            output: 0,
            midi_click: false,
            midi_channels: [10, 10, 10, 10],
            midi_notes: [37, 37, 37, 37],
            midi_velocities: [112, 88, 68, 52],
            midi_port: String::new(),
        }
    }
}

impl MetronomeSettings {
    /// Il clic suona in questo stato del trasporto?
    /// `button` = pulsante Metronomo (Clic durante la riproduzione).
    pub fn audible(&self, button: bool, counting_in: bool, recording: bool) -> bool {
        if self.simple {
            // Modalità semplice: il pulsante accende il clic ovunque; il conteggio suona sempre.
            return button || counting_in;
        }
        if counting_in {
            self.click_rec || button
        } else if recording {
            self.click_rec && !self.only_count_in
        } else {
            button
        }
    }
}

/// Gruppi di un tempo in chiave (in battiti dell'unità del metro): 6/8 = 3+3, 7/8 = 2+2+3,
/// 5/8 = 3+2; nei metri semplici ogni battito è un gruppo.
pub fn beat_groups(beats: u32, unit: u32) -> Vec<u32> {
    if unit >= 8 && beats > 3 {
        if beats % 3 == 0 {
            return vec![3; (beats / 3) as usize];
        }
        // 7 = 2+2+3, 10 = 2+2+3+3; 5 = 3+2, 8 = 3+3+2.
        return if beats % 3 == 1 {
            let mut v = vec![2, 2];
            v.extend(std::iter::repeat_n(3, ((beats - 4) / 3) as usize));
            v
        } else {
            let mut v = vec![3; (beats / 3) as usize];
            v.push(2);
            v
        };
    }
    vec![1; beats.max(1) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups() {
        assert_eq!(beat_groups(4, 4), vec![1, 1, 1, 1]);
        assert_eq!(beat_groups(6, 8), vec![3, 3]);
        assert_eq!(beat_groups(7, 8), vec![2, 2, 3]);
        assert_eq!(beat_groups(5, 8), vec![3, 2]);
        assert_eq!(beat_groups(12, 8), vec![3, 3, 3, 3]);
    }

    #[test]
    fn click_conditions() {
        // Default di Logic: modalità semplice.
        let d = MetronomeSettings::default();
        assert!(d.simple && d.polyphonic);
        assert!(d.audible(false, true, false));
        assert!(!d.audible(false, false, true));
        let m = MetronomeSettings { simple: false, ..Default::default() };
        assert!(m.audible(false, true, false));
        assert!(m.audible(false, false, true));
        assert!(!m.audible(false, false, false));
        assert!(m.audible(true, false, false));
        let only = MetronomeSettings { only_count_in: true, simple: false, ..Default::default() };
        assert!(!only.audible(true, false, true));
        assert!(only.audible(false, true, false));
        let simple = MetronomeSettings { simple: true, ..Default::default() };
        assert!(!simple.audible(false, false, true));
    }
}
