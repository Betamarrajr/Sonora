//! Modello dati del progetto: tutto ciò che viene salvato su disco.
//!
//! Il tempo musicale è espresso in "tick" con risoluzione `PPQ` tick per
//! semiminima (quarto). La conversione in campioni avviene solo nel motore.

use crate::lang::tx;
use crate::mix::*;
use serde::{Deserialize, Serialize};
pub use crate::regparams::RegionParams;

/// Tick per semiminima.
pub const PPQ: u64 = 960;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Project {
    /// Inspector ▸ «Valori di default per la regione» (Logic 13) per traccia: parametri dati alle
    /// regioni nuove (registrate, importate o create) di quella traccia.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub region_defaults: std::collections::BTreeMap<u64, RegionDefaults>,
    pub name: String,
    pub bpm: f64,
    /// Numeratore del tempo (battiti per battuta). Il denominatore è sempre 4.
    pub beats_per_bar: u32,
    pub tracks: Vec<Track>,
    pub loop_enabled: bool,
    pub loop_start: u64,
    pub loop_end: u64,
    pub metronome: bool,
    pub master_volume_db: f32,
    /// Pulsante M del canale Stereo Out.
    #[serde(default, skip_serializing_if = "is_false")]
    pub stereo_mute: bool,
    /// Channel EQ del canale Stereo Out (miniatura EQ in cima al canale).
    #[serde(default = "master_fx_off")]
    pub master_fx: FxSettings,
    /// Bilanciamento del canale Stereo Out (−1…1).
    #[serde(default, skip_serializing_if = "is_zero_f32m")]
    pub master_pan: f32,
    /// Modalità automazione del canale Stereo Out: true = Read, false = Off.
    #[serde(default = "yes")]
    pub master_auto_read: bool,
    /// Slot «Effetti di Sonora» del canale Stereo Out, fino a 8.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub master_sfx: Vec<crate::audiofx::AudioFx>,
    /// Canale Preview del mixer (anteprima del browser e dei loop).
    #[serde(default, skip_serializing_if = "is_zero_f32m")]
    pub preview_db: f32,
    /// Canale Master del mixer (dopo Stereo Out): volume finale, mute e Dim.
    #[serde(default, skip_serializing_if = "is_zero_f32m")]
    pub final_db: f32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub final_mute: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub final_dim: bool,
    /// Automazione del volume del canale Master (Read/Off come il pulsante della strip).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_automation: Option<AutoLane>,
    /// Modalità automazione del canale Master: true = Read, false = Off.
    #[serde(default = "yes")]
    pub final_auto_read: bool,
    /// Gruppo del canale Master e del canale Stereo Out (slot Gruppo delle strip).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_group: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stereo_group: Option<u8>,
    /// Prossimo id libero per tracce e regioni.
    pub next_id: u64,
    /// Marker (punti con nome) sulla traccia marker.
    #[serde(default)]
    pub markers: Vec<Marker>,
    /// Marcatori di scena del filmato, set di marcatori, audio del filmato (fase 18).
    #[serde(default, skip_serializing_if = "crate::model::is_default_cut")]
    pub movie_cut: crate::moviecut::MovieCutState,
    /// Sezioni di arrangiamento (Intro, Strofa, Ritornello…).
    #[serde(default)]
    pub sections: Vec<Section>,
    /// Cambi di tempo dopo l'inizio (il tempo iniziale è `bpm`).
    #[serde(default)]
    pub tempo_changes: Vec<TempoChange>,
    /// Divisione del progetto (denominatore: 16 = 1/16), mostrata nell'LCD e usata da Allinea.
    #[serde(default = "default_division")]
    pub division: u32,
    /// Frequenza fotogrammi SMPTE (Impostazioni progetto > Sincronizzazione).
    #[serde(default = "default_frame_rate")]
    pub frame_rate: f32,
    /// Fine del brano (le regioni in loop si ripetono fin qui).
    #[serde(default = "default_song_end")]
    pub song_end: u64,
    #[serde(default)]
    pub punch_enabled: bool,
    #[serde(default)]
    pub punch_start: u64,
    #[serde(default = "default_punch_end")]
    pub punch_end: u64,
    /// Battute di pre-conteggio prima della registrazione (0 = nessuno).
    #[serde(default = "default_count_in")]
    pub count_in_bars: u32,
    /// Registrazione MIDI in ciclo: take, unione o sostituzione.
    #[serde(default)]
    pub cycle_mode: CycleMode,
    /// Denominatore del tempo in chiave iniziale (4 = semiminima, 8 = croma, 2 = minima).
    #[serde(default = "default_beat_unit")]
    pub beat_unit: u32,
    /// Simbolo del tempo in chiave iniziale nella partitura (come `SignatureChange::sym`).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub sig_sym0: u8,
    /// Cambi di tempo in chiave (sempre all'inizio di una battuta).
    #[serde(default)]
    pub signature_changes: Vec<SignatureChange>,
    /// Trasposizione globale (traccia Trasposizione): semitoni da un punto in poi.
    #[serde(default)]
    pub transpose_points: Vec<TransposePoint>,
    /// Accordi (traccia Accordi).
    #[serde(default)]
    pub chords: Vec<ChordMark>,
    /// Gruppi di accordi in loop (id del gruppo, durata del loop dall'inizio del gruppo).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chord_loops: Vec<(u64, u64)>,
    /// Livelli di cartella aperti (vuoto = livello principale del progetto).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folder_stack: Vec<crate::folders::FolderFrame>,
    /// Varispeed (pulsante e schermo nell'LCD personalizzato).
    #[serde(default, skip_serializing_if = "crate::varispeed::Varispeed::is_default")]
    pub varispeed: crate::varispeed::Varispeed,
    /// Groove template (Quantizza > Crea template groove).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grooves: Vec<crate::regparams::GrooveTemplate>,
    /// Armature di chiave (vuoto = Do maggiore).
    #[serde(default)]
    pub key_changes: Vec<KeyChange>,
    /// File audio usati dalle regioni audio.
    #[serde(default)]
    pub audio_files: Vec<AudioFileRef>,
    /// Gruppi del mixer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
    /// Date delle regioni (secondi dal 1970): id → (creazione, ultima modifica).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub region_dates: std::collections::BTreeMap<u64, (u64, u64)>,
    /// Effetti in insert sul canale Stereo Out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub master_inserts: Vec<PluginRef>,
    /// Automazione del volume del master.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master_automation: Option<AutoLane>,
    /// Traccia groove (il tempo delle tracce "Match Groove Track" la segue).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groove_track: Option<u64>,
    /// Note del progetto (Note Pad).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Alternativa del progetto attiva.
    #[serde(default = "default_alternative")]
    pub alternative: String,
    /// Impostazioni di progetto (Chase, Assets, frequenza…).
    #[serde(default)]
    pub settings: ProjectSettings,
    /// Skip Cycle: il ciclo salta la parte tra i locatori invece di ripeterla.
    #[serde(default, skip_serializing_if = "is_false")]
    pub skip_cycle: bool,
    /// Pulsante Conteggio della barra di controllo (la durata è nelle impostazioni di registrazione).
    #[serde(default)]
    pub count_in_on: bool,
    /// Pulsante Sostituisci della barra di controllo.
    #[serde(default, skip_serializing_if = "is_false")]
    pub replace: bool,
    /// Registra > Consenti punch rapido.
    #[serde(default = "yes")]
    pub quick_punch: bool,
    /// Registra > Monitoraggio ingresso automatico.
    #[serde(default = "yes")]
    pub auto_monitor: bool,
    /// Registra > Modalità di monitoraggio a bassa latenza: i plug-in con latenza sulle tracce
    /// abilitate o monitorate vengono esclusi.
    #[serde(default, skip_serializing_if = "is_false")]
    pub low_latency: bool,
    /// Impostazioni progetto > Metronomo.
    #[serde(default)]
    pub click: crate::recording::MetronomeSettings,
    /// Browser Audio del progetto: regioni aggiunte ai file (anche non usate) e gruppi di file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pool_regions: Vec<PoolRegion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio_groups: Vec<AudioGroup>,
    /// Etichette personalizzate degli I/O (finestra I/O Labels).
    #[serde(default, skip_serializing_if = "is_io_labels_empty")]
    pub io_labels: crate::mix::IoLabels,
    /// Impostazioni di channel strip salvate dall'utente.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channel_strip_presets: Vec<crate::mix::ChannelStripSetting>,
    /// Preset Smart Controls salvati dall'utente.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub smart_presets: Vec<crate::mix::SmartPreset>,
    /// Punti di beat mapping (associano tick musicali a secondi reali).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beat_map: Vec<BeatMapPoint>,
    /// Modalità Smart Tempo del progetto.
    #[serde(default)]
    pub smart_tempo_mode: SmartTempoMode,
    /// Testi e annotazioni della partitura.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub score_texts: Vec<ScoreText>,
    /// Griglie di accordi per chitarra.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chord_grids: Vec<ChordGrid>,
    /// Stili di rigo personalizzati.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub staff_styles: Vec<StaffStyleDef>,
    /// Environment MIDI (Fase 21); assente nei vecchi progetti = Environment predefinito.
    #[serde(default)]
    pub environment: crate::environment::Environment,
    /// Score Set (sottoinsiemi di tracce per la partitura).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub score_sets: Vec<ScoreSet>,
    /// Impostazioni della partitura.
    #[serde(default)]
    pub score_settings: ScoreSettings,
    /// Preset del Session Player salvati dall'utente (stile, nome, parametri).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sp_presets: Vec<(String, String, SessionPlayerParams)>,
    /// Simboli della partitura inseriti dalla Part Box.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub score_marks: Vec<ScoreMark>,
    /// Griglia Live Loops.
    #[serde(default, skip_serializing_if = "crate::mix::LiveGrid::is_empty")]
    pub live_grid: crate::mix::LiveGrid,
    /// Versione del formato (per le conversioni all'apertura).
    #[serde(default)]
    pub format: u32,
    /// Registra automazione con regioni MIDI (menu della modalità di automazione).
    #[serde(default = "default_true_p")]
    pub auto_rec_midi: bool,
    /// Motivi salvati (Step Sequencer ▸ Salva motivo / Salva modello): (nome, modello?, motivo).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saved_patterns: Vec<(String, bool, crate::mix::StepPattern)>,
    /// Surround e Spatial Audio (formato, Dolby Atmos, canale surround master).
    #[serde(default, skip_serializing_if = "crate::surround::ProjectSurround::is_default")]
    pub surround: crate::surround::ProjectSurround,
    /// Filmato del progetto (Fase 18).
    #[serde(default, skip_serializing_if = "crate::movie::MovieSettings::is_default")]
    pub movie: crate::movie::MovieSettings,
    /// Impostazioni progetto ▸ Sincronizzazione (scarto SMPTE, MTC, MIDI Clock, MMC).
    #[serde(default, skip_serializing_if = "crate::sync::SyncSettings::is_default")]
    pub sync: crate::sync::SyncSettings,
    /// Assegnazioni dei controller fisse alla traccia (Fase 20): salvate con il progetto.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ctl_pinned: Vec<crate::ctlsurf::Assignment>,
    /// Strisce d'ingresso del mixer (una per coppia di ingressi dell'interfaccia).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input_strips: Vec<crate::inputs::InputStrip>,
    /// Finestra di plug-in aperta al salvataggio: Logic la riapre nella stessa posizione.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin_window: Option<PluginWindowState>,
}

/// Finestra di plug-in aperta (tipo, canale, slot, posizione, vista).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct PluginWindowState {
    /// 0 Channel EQ, 1 effetto interno, 2 strumento interno, 3 plug-in esterno.
    pub kind: u8,
    /// Id della traccia (o `uid` del plug-in esterno).
    pub track: u64,
    #[serde(default)]
    pub slot: u8,
    #[serde(default)]
    pub pos: Option<[f32; 2]>,
    /// Vista Controlli (altrimenti Editor).
    #[serde(default)]
    pub controls: bool,
    #[serde(default)]
    pub link: bool,
    #[serde(default)]
    pub header_hidden: bool,
}

/// Versione attuale del formato del progetto.
pub const FORMAT: u32 = 1;

fn is_io_labels_empty(l: &crate::mix::IoLabels) -> bool {
    l.inputs.is_empty() && l.outputs.is_empty() && l.buses.is_empty()
}

fn is_zero(v: &u64) -> bool {
    *v == 0
}

fn default_division() -> u32 {
    16
}

fn default_frame_rate() -> f32 {
    25.0
}

fn default_alternative() -> String {
    "Main".into()
}

/// Impostazioni di progetto (File → Impostazioni progetto).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProjectSettings {
    /// Chase: note iniziate prima del punto di partenza.
    pub chase_notes: bool,
    /// Chase anche negli strumenti con "No Transpose".
    pub chase_no_transpose: bool,
    /// Assets: copia i file audio nel progetto.
    pub copy_audio: bool,
    /// Converte la frequenza dei file importati.
    pub convert_rate: bool,
    /// Frequenza di campionamento del progetto (0 = quella del dispositivo).
    pub sample_rate: u32,
    /// Tonalità (armatura) iniziale e tempo in chiave sono nel progetto; qui la griglia musicale.
    pub musical_grid: bool,
    /// Mix ▸ Sposta automazione traccia con regioni.
    pub move_automation_with_regions: bool,
    /// Mix ▸ Attivi gruppi: senza, i gruppi del mixer non collegano i canali.
    pub groups_active: bool,
    /// Mix ▸ Misurazione pre-fader.
    pub pre_fader_metering: bool,
    /// Pulsante Sincronizza della barra di controllo (sincronizzazione esterna).
    pub sync_on: bool,
    /// Pulsante Monitoraggio software: l'ingresso passa dal programma (spento: monitoraggio
    /// diretto dell'interfaccia).
    pub software_monitoring: bool,
    /// Carica solo i plug-in necessari alla riproduzione.
    pub dynamic_plugins: bool,
    /// Configurazione delle intestazioni delle tracce (Configure Track Header).
    pub header: HeaderConfig,
    /// "Usa Flex Time per l'audio importato" (Smart Tempo: i file importati seguono il tempo).
    pub flex_imported: bool,
    /// Impostazioni progetto > Registrazione.
    pub recording: crate::recording::RecordingSettings,
    /// Fase 19: altre impostazioni del progetto (legge pan, MIDI, accordatura, risorse…).
    pub ext: crate::psettings::ProjExt,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        ProjectSettings { chase_notes: true, chase_no_transpose: true, copy_audio: true, convert_rate: true, sample_rate: 0, musical_grid: true, move_automation_with_regions: false, groups_active: true, pre_fader_metering: false, sync_on: false, software_monitoring: true, dynamic_plugins: false, header: HeaderConfig::default(), flex_imported: false, recording: Default::default(), ext: Default::default() }
    }
}

/// Elementi delle intestazioni delle tracce (Track > Configure Track Header, Option-T).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HeaderConfig {
    pub on_off: bool,
    pub mute: bool,
    pub solo: bool,
    pub record: bool,
    pub input_monitor: bool,
    pub freeze: bool,
    pub protect: bool,
    pub alternatives: bool,
    pub volume: bool,
    pub pan: bool,
    /// La manopola Pan controlla una mandata (bus) invece del pan.
    pub pan_send: Option<u8>,
    pub numbers: bool,
    pub color_bars: bool,
    pub groove: bool,
    pub icons: bool,
    /// Larghezza delle intestazioni (trascinabile).
    pub width: f32,
}

impl Default for HeaderConfig {
    fn default() -> Self {
        HeaderConfig {
            on_off: false,
            mute: true,
            solo: true,
            record: true,
            input_monitor: true,
            freeze: false,
            protect: false,
            alternatives: false,
            volume: true,
            pan: true,
            pan_send: None,
            numbers: true,
            color_bars: false,
            groove: false,
            icons: true,
            width: 325.0,
        }
    }
}

fn default_beat_unit() -> u32 {
    4
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct SignatureChange {
    pub tick: u64,
    pub beats: u32,
    pub unit: u32,
    /// Simbolo in partitura (Riquadro parti): 0 numeri, 1 C (tempo ordinario), 2 C tagliato.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub sym: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct TransposePoint {
    pub tick: u64,
    pub semitones: i8,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChordMark {
    pub id: u64,
    pub tick: u64,
    pub name: String,
    /// Durata in tick (0 = una battuta, o fino all'accordo successivo se più vicino).
    #[serde(default)]
    pub length: u64,
    /// Gruppo di accordi (0 = nessuno): i gruppi si spostano, copiano e mettono in loop insieme.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub group: u64,
    /// Scala associata all'accordo (indice in `CHORD_SCALES`, 0 = di default).
    #[serde(default, skip_serializing_if = "is_zero_u8m")]
    pub scale: u8,
    /// Loop dell'accordo singolo (0 = nessuno, u64::MAX = fino all'accordo successivo).
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub loop_len: u64,
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

fn is_zero_u8m(v: &u8) -> bool {
    *v == 0
}

impl ChordMark {
    pub fn new(id: u64, tick: u64, name: &str, length: u64) -> ChordMark {
        ChordMark { id, tick, name: name.to_string(), length, group: 0, scale: 0, loop_len: 0 }
    }
}

/// Armatura di chiave sulla traccia Tempo in chiave (vale fino alla successiva).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct KeyChange {
    pub tick: u64,
    /// Tonica 0–11 (0 = Do).
    pub root: u8,
    pub minor: bool,
}

impl KeyChange {
    pub fn name(&self) -> String {
        if self.minor { crate::tf!("{} minore", "{} minor", NOTE_NAMES[(self.root % 12) as usize]) } else { crate::tf!("{} maggiore", "{} major", NOTE_NAMES[(self.root % 12) as usize]) }
    }
}

/// Una battuta: indice (0 = prima), inizio, durata e tempo in chiave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    pub index: u64,
    pub start: u64,
    pub len: u64,
    pub beats: u32,
    pub unit: u32,
}

impl Bar {
    pub fn beat_len(&self) -> u64 {
        PPQ * 4 / self.unit.max(1) as u64
    }
    pub fn end(&self) -> u64 {
        self.start + self.len
    }
}

fn bar_len(beats: u32, unit: u32) -> u64 {
    (PPQ * 4 / unit.clamp(1, 32) as u64) * beats.max(1) as u64
}

fn default_song_end() -> u64 {
    PPQ * 4 * 64
}
fn default_punch_end() -> u64 {
    PPQ * 4 * 4
}
fn default_count_in() -> u32 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Marker {
    pub id: u64,
    pub tick: u64,
    pub name: String,
    /// Durata in tick (0 = fino al marker successivo, come in Logic).
    #[serde(default)]
    pub length: u64,
    /// Testo del marker (Marker List → Marker Text).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Colore del marker (come in Logic); nessuno = colore predefinito.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Section {
    pub id: u64,
    pub start: u64,
    pub length: u64,
    pub name: String,
    pub color: [u8; 3],
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct TempoChange {
    pub tick: u64,
    pub bpm: f64,
}

/// Punto di beat mapping: associa un tick musicale a un tempo reale (secondi).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct BeatMapPoint {
    pub tick: u64,
    pub seconds: f64,
}

/// Operazione sul tempo applicabile con la finestra "Operazioni sul ritmo".
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TempoOperation {
    Constant(f64),
    LinearAccel { from: f64, to: f64 },
    LinearDecel { from: f64, to: f64 },
    Scale(f64),
}

/// Modalità Smart Tempo del progetto.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Default)]
pub enum SmartTempoMode {
    #[default]
    KeepProject,
    AdaptProject,
    AdaptAll,
}

impl SmartTempoMode {
    pub const ALL: [SmartTempoMode; 3] = [SmartTempoMode::KeepProject, SmartTempoMode::AdaptProject, SmartTempoMode::AdaptAll];
    pub fn label(self) -> &'static str {
        match self {
            SmartTempoMode::KeepProject => crate::lang::tx("Mantieni il ritmo del progetto", "Keep Project Tempo"),
            SmartTempoMode::AdaptProject => crate::lang::tx("Adatta il ritmo del progetto", "Adapt Project Tempo"),
            SmartTempoMode::AdaptAll => crate::lang::tx("Adatta tutto", "Adapt All"),
        }
    }
}

/// Sorgente del pitch per regioni audio (Region Inspector → Pitch Source).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Default)]
pub enum PitchSource {
    #[default]
    Track,
    Region,
    Manual,
}

impl PitchSource {
    pub const ALL: [PitchSource; 3] = [PitchSource::Track, PitchSource::Region, PitchSource::Manual];
    pub fn is_track(&self) -> bool {
        *self == PitchSource::Track
    }
    pub fn label(self) -> &'static str {
        match self {
            PitchSource::Track => crate::lang::tx("Traccia", "Track"),
            PitchSource::Region => crate::lang::tx("Regione", "Region"),
            PitchSource::Manual => crate::lang::tx("Manuale", "Manual"),
        }
    }
}

// ------------------------------------------------------------------ Score Editor

/// Elemento della Part Box della partitura.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoreSymbol {
    Note,
    /// Pausa di semiminima (le altre pause hanno la loro voce).
    Rest,
    Slur,
    Crescendo,
    Decrescendo,
    Accent,
    Staccato,
    Tenuto,
    Fermata,
    Trill,
    Mordent,
    Turn,
    PedalDown,
    PedalUp,
    Ottava8va,
    Ottava8vb,
    RepeatStart,
    RepeatEnd,
    Coda,
    Segno,
    Breath,
    Text,
    // Alterazioni: trascinate su una nota ne cambiano l'altezza e la grafia.
    AccSharp,
    AccFlat,
    AccNatural,
    AccDoubleSharp,
    AccDoubleFlat,
    // Indicazioni di metro (cambio di metro globale all'inizio della misura).
    TimeC,
    TimeCut,
    Time24,
    Time34,
    Time44,
    Time54,
    Time68,
    Time128,
    /// Metro non definito (A/B): apre la finestra Metro.
    TimeAB,
    // Abbellimenti (note indipendenti che suonano).
    GraceSlash,
    Grace8,
    Grace16,
    // Teste delle note (solo grafiche).
    HeadNormal,
    HeadX,
    HeadDiamond,
    HeadSlash,
    HeadTriangle,
    HeadSquare,
    HeadCircleX,
    HeadGray,
    HeadParen,
    // Chiavi (cambio di chiave sul rigo da quel punto in poi).
    ClefTreble,
    ClefBass,
    ClefAlto,
    ClefTenor,
    ClefPerc,
    ClefTreble8vb,
    ClefTreble8va,
    ClefBass8vb,
    // Pause inserite a mano (valore nel simbolo; la pausa multipla conta le misure).
    RestWhole,
    RestHalf,
    RestEighth,
    RestSixteenth,
    Rest32,
    RestMulti,
}

impl ScoreSymbol {
    pub const ALL: [ScoreSymbol; 62] = {
        use ScoreSymbol::*;
        [
            Note, Rest, Slur, Crescendo, Decrescendo, Accent, Staccato, Tenuto, Fermata, Trill, Mordent, Turn, PedalDown, PedalUp, Ottava8va, Ottava8vb, RepeatStart, RepeatEnd, Coda, Segno, Breath, Text,
            AccSharp, AccFlat, AccNatural, AccDoubleSharp, AccDoubleFlat,
            TimeC, TimeCut, Time24, Time34, Time44, Time54, Time68, Time128, TimeAB,
            GraceSlash, Grace8, Grace16,
            HeadNormal, HeadX, HeadDiamond, HeadSlash, HeadTriangle, HeadSquare, HeadCircleX, HeadGray, HeadParen,
            ClefTreble, ClefBass, ClefAlto, ClefTenor, ClefPerc, ClefTreble8vb, ClefTreble8va, ClefBass8vb,
            RestWhole, RestHalf, RestEighth, RestSixteenth, Rest32, RestMulti,
        ]
    };
    /// Gruppi del Riquadro parti aggiunti in questa versione, nell'ordine della tavolozza.
    pub const ACCIDENTALS: [ScoreSymbol; 5] = [ScoreSymbol::AccSharp, ScoreSymbol::AccFlat, ScoreSymbol::AccNatural, ScoreSymbol::AccDoubleSharp, ScoreSymbol::AccDoubleFlat];
    pub const TIMES: [ScoreSymbol; 9] = [ScoreSymbol::TimeC, ScoreSymbol::TimeCut, ScoreSymbol::Time24, ScoreSymbol::Time34, ScoreSymbol::Time44, ScoreSymbol::Time54, ScoreSymbol::Time68, ScoreSymbol::Time128, ScoreSymbol::TimeAB];
    pub const GRACES: [ScoreSymbol; 3] = [ScoreSymbol::GraceSlash, ScoreSymbol::Grace8, ScoreSymbol::Grace16];
    pub const HEADS: [ScoreSymbol; 9] = [ScoreSymbol::HeadNormal, ScoreSymbol::HeadX, ScoreSymbol::HeadDiamond, ScoreSymbol::HeadSlash, ScoreSymbol::HeadTriangle, ScoreSymbol::HeadSquare, ScoreSymbol::HeadCircleX, ScoreSymbol::HeadGray, ScoreSymbol::HeadParen];
    pub const CLEFS: [ScoreSymbol; 8] = [ScoreSymbol::ClefTreble, ScoreSymbol::ClefBass, ScoreSymbol::ClefAlto, ScoreSymbol::ClefTenor, ScoreSymbol::ClefPerc, ScoreSymbol::ClefTreble8vb, ScoreSymbol::ClefTreble8va, ScoreSymbol::ClefBass8vb];
    pub const RESTS: [ScoreSymbol; 7] = [ScoreSymbol::RestWhole, ScoreSymbol::RestHalf, ScoreSymbol::Rest, ScoreSymbol::RestEighth, ScoreSymbol::RestSixteenth, ScoreSymbol::Rest32, ScoreSymbol::RestMulti];

    /// Alterazione (−2…+2) dei simboli del gruppo Alterazioni.
    pub fn accidental(self) -> Option<i8> {
        match self {
            ScoreSymbol::AccSharp => Some(1),
            ScoreSymbol::AccFlat => Some(-1),
            ScoreSymbol::AccNatural => Some(0),
            ScoreSymbol::AccDoubleSharp => Some(2),
            ScoreSymbol::AccDoubleFlat => Some(-2),
            _ => None,
        }
    }
    /// Metro (battiti, unità, simbolo 0 numeri/1 C/2 C tagliato); A/B = (0, 0, 0).
    pub fn time_sig(self) -> Option<(u32, u32, u8)> {
        match self {
            ScoreSymbol::TimeC => Some((4, 4, 1)),
            ScoreSymbol::TimeCut => Some((2, 2, 2)),
            ScoreSymbol::Time24 => Some((2, 4, 0)),
            ScoreSymbol::Time34 => Some((3, 4, 0)),
            ScoreSymbol::Time44 => Some((4, 4, 0)),
            ScoreSymbol::Time54 => Some((5, 4, 0)),
            ScoreSymbol::Time68 => Some((6, 8, 0)),
            ScoreSymbol::Time128 => Some((12, 8, 0)),
            ScoreSymbol::TimeAB => Some((0, 0, 0)),
            _ => None,
        }
    }
    /// Tipo di abbellimento (campo `sattr::GRACE`).
    pub fn grace(self) -> Option<u32> {
        match self {
            ScoreSymbol::GraceSlash => Some(0),
            ScoreSymbol::Grace8 => Some(1),
            ScoreSymbol::Grace16 => Some(2),
            _ => None,
        }
    }
    /// Testa della nota (campo `sattr::HEAD`).
    pub fn head(self) -> Option<u32> {
        Self::HEADS.iter().position(|h| *h == self).map(|k| k as u32)
    }
    /// Chiave (0 violino, 1 basso, 2 contralto, 3 tenore, 4 percussioni, 5 violino 8 sotto,
    /// 6 violino 8 sopra, 7 basso 8 sotto).
    pub fn clef(self) -> Option<u8> {
        Self::CLEFS.iter().position(|h| *h == self).map(|k| k as u8)
    }
    /// Valore in tick delle pause inserite a mano (0 = pausa multipla).
    pub fn rest_len(self) -> Option<u64> {
        match self {
            ScoreSymbol::RestWhole => Some(PPQ * 4),
            ScoreSymbol::RestHalf => Some(PPQ * 2),
            ScoreSymbol::Rest => Some(PPQ),
            ScoreSymbol::RestEighth => Some(PPQ / 2),
            ScoreSymbol::RestSixteenth => Some(PPQ / 4),
            ScoreSymbol::Rest32 => Some(PPQ / 8),
            ScoreSymbol::RestMulti => Some(0),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        use crate::lang::tx;
        match self {
            ScoreSymbol::Note => tx("Nota", "Note"),
            ScoreSymbol::Rest => tx("Pausa di semiminima", "Quarter Rest"),
            ScoreSymbol::Slur => tx("Legatura", "Slur"),
            ScoreSymbol::Crescendo => "Crescendo",
            ScoreSymbol::Decrescendo => "Decrescendo",
            ScoreSymbol::Accent => tx("Accento", "Accent"),
            ScoreSymbol::Staccato => "Staccato",
            ScoreSymbol::Tenuto => "Tenuto",
            ScoreSymbol::Fermata => tx("Corona", "Fermata"),
            ScoreSymbol::Trill => tx("Trillo", "Trill"),
            ScoreSymbol::Mordent => tx("Mordente", "Mordent"),
            ScoreSymbol::Turn => tx("Gruppetto", "Turn"),
            ScoreSymbol::PedalDown => tx("Pedale giù", "Pedal Down"),
            ScoreSymbol::PedalUp => tx("Pedale su", "Pedal Up"),
            ScoreSymbol::Ottava8va => "8va",
            ScoreSymbol::Ottava8vb => "8vb",
            ScoreSymbol::RepeatStart => tx("Inizio ritornello", "Repeat Start"),
            ScoreSymbol::RepeatEnd => tx("Fine ritornello", "Repeat End"),
            ScoreSymbol::Coda => "Coda",
            ScoreSymbol::Segno => "Segno",
            ScoreSymbol::Breath => tx("Respiro", "Breath"),
            ScoreSymbol::Text => tx("Testo", "Text"),
            ScoreSymbol::AccSharp => tx("Diesis", "Sharp"),
            ScoreSymbol::AccFlat => tx("Bemolle", "Flat"),
            ScoreSymbol::AccNatural => tx("Bequadro", "Natural"),
            ScoreSymbol::AccDoubleSharp => tx("Doppio diesis", "Double Sharp"),
            ScoreSymbol::AccDoubleFlat => tx("Doppio bemolle", "Double Flat"),
            ScoreSymbol::TimeC => tx("Tempo ordinario (4/4)", "Common Time (4/4)"),
            ScoreSymbol::TimeCut => tx("Tempo tagliato (2/2)", "Cut Time (2/2)"),
            ScoreSymbol::Time24 => "2/4",
            ScoreSymbol::Time34 => "3/4",
            ScoreSymbol::Time44 => "4/4",
            ScoreSymbol::Time54 => "5/4",
            ScoreSymbol::Time68 => "6/8",
            ScoreSymbol::Time128 => "12/8",
            ScoreSymbol::TimeAB => tx("Metro (A/B)…", "Time Signature (A/B)…"),
            ScoreSymbol::GraceSlash => tx("Acciaccatura", "Grace Note (Slashed)"),
            ScoreSymbol::Grace8 => tx("Abbellimento di croma", "Eighth Grace Note"),
            ScoreSymbol::Grace16 => tx("Abbellimento di semicroma", "Sixteenth Grace Note"),
            ScoreSymbol::HeadNormal => tx("Testa normale", "Normal Note Head"),
            ScoreSymbol::HeadX => tx("Testa a croce", "Cross Note Head"),
            ScoreSymbol::HeadDiamond => tx("Testa a rombo", "Diamond Note Head"),
            ScoreSymbol::HeadSlash => tx("Testa a barra", "Slash Note Head"),
            ScoreSymbol::HeadTriangle => tx("Testa a triangolo", "Triangle Note Head"),
            ScoreSymbol::HeadSquare => tx("Testa quadrata", "Square Note Head"),
            ScoreSymbol::HeadCircleX => tx("Testa cerchiata con croce", "Circled Cross Note Head"),
            ScoreSymbol::HeadGray => tx("Testa grigia (non stampata)", "Gray Note Head (Not Printed)"),
            ScoreSymbol::HeadParen => tx("Testa tra parentesi", "Parenthesized Note Head"),
            ScoreSymbol::ClefTreble => tx("Chiave di violino", "Treble Clef"),
            ScoreSymbol::ClefBass => tx("Chiave di basso", "Bass Clef"),
            ScoreSymbol::ClefAlto => tx("Chiave di contralto", "Alto Clef"),
            ScoreSymbol::ClefTenor => tx("Chiave di tenore", "Tenor Clef"),
            ScoreSymbol::ClefPerc => tx("Chiave per percussioni", "Percussion Clef"),
            ScoreSymbol::ClefTreble8vb => tx("Chiave di violino 8 sotto", "Treble Clef 8vb"),
            ScoreSymbol::ClefTreble8va => tx("Chiave di violino 8 sopra", "Treble Clef 8va"),
            ScoreSymbol::ClefBass8vb => tx("Chiave di basso 8 sotto", "Bass Clef 8vb"),
            ScoreSymbol::RestWhole => tx("Pausa di semibreve", "Whole Rest"),
            ScoreSymbol::RestHalf => tx("Pausa di minima", "Half Rest"),
            ScoreSymbol::RestEighth => tx("Pausa di croma", "Eighth Rest"),
            ScoreSymbol::RestSixteenth => tx("Pausa di semicroma", "Sixteenth Rest"),
            ScoreSymbol::Rest32 => tx("Pausa di biscroma", "32nd Rest"),
            ScoreSymbol::RestMulti => tx("Pausa di più misure", "Multiple Bar Rest"),
        }
    }
}

/// Annotazione testuale nella partitura (lyrics, espressioni, indicazioni).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScoreText {
    pub tick: u64,
    pub pitch: u8,
    pub text: String,
    #[serde(default)]
    pub is_lyric: bool,
}

/// Simbolo inserito dalla Part Box (articolazioni, dinamiche, segni di ripetizione…).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScoreMark {
    pub track: u64,
    pub tick: u64,
    pub symbol: ScoreSymbol,
    /// Durata dei simboli estesi (legatura, crescendo, ottava); 0 = un movimento.
    #[serde(default)]
    pub length: u64,
    /// Spostamento verticale grafico (spazi del rigo, positivo = in alto).
    #[serde(default, skip_serializing_if = "is_zero_f32_m")]
    pub dy: f32,
    /// Rigo della parte (0 = superiore; chiavi e pause del doppio rigo).
    #[serde(default, skip_serializing_if = "is_zero_u8m")]
    pub staff: u8,
    /// Pausa di più misure: 0 moderna, 1 «da chiesa».
    #[serde(default, skip_serializing_if = "is_zero_u8m")]
    pub var: u8,
}

fn is_zero_f32_m(v: &f32) -> bool {
    *v == 0.0
}

/// Vista del pentagramma: pagina intera o partitura lineare (scroll).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ScoreViewMode {
    #[default]
    Linear,
    Page,
    /// Vecchie versioni: ora è lo Stile "Lead sheet" dell'inspector; si mostra come A più righe.
    LeadSheet,
    /// Vista a più righe (Wrapped): righi a capo senza impaginazione.
    Wrapped,
}

impl ScoreViewMode {
    /// Modalità di visualizzazione di Logic: lineare, a più righe, pagine.
    pub const ALL: [ScoreViewMode; 3] = [ScoreViewMode::Linear, ScoreViewMode::Wrapped, ScoreViewMode::Page];
    pub fn label(self) -> &'static str {
        match self {
            ScoreViewMode::Linear => crate::lang::tx("Vista lineare", "Linear View"),
            ScoreViewMode::Page => crate::lang::tx("Vista pagine", "Page View"),
            ScoreViewMode::LeadSheet | ScoreViewMode::Wrapped => crate::lang::tx("Vista a più righe", "Wrapped View"),
        }
    }
}

/// Griglia di accordi per chitarra (diagramma finger-board).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChordGrid {
    pub name: String,
    pub strings: u8,
    pub frets: u8,
    /// Posizione delle dita: per ogni corda, None = muta/aperta, Some(fret) = tasto premuto.
    pub fingers: Vec<Option<u8>>,
    /// Barrè: (da_corda, a_corda, fret). Vuoto se nessun barrè.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub barres: Vec<(u8, u8, u8)>,
}

impl ChordGrid {
    pub fn new_guitar(name: &str) -> Self {
        ChordGrid {
            name: name.into(),
            strings: 6,
            frets: 5,
            fingers: vec![None; 6],
            barres: Vec::new(),
        }
    }
}

/// Stile di rigo personalizzato.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StaffStyleDef {
    pub id: u64,
    pub name: String,
    pub clef: u8,
    pub transpose: i8,
    pub line_count: u8,
    pub small: bool,
}

impl Default for StaffStyleDef {
    fn default() -> Self {
        StaffStyleDef { id: 0, name: String::new(), clef: 0, transpose: 0, line_count: 5, small: false }
    }
}

/// Score Set: sottoinsieme di tracce visibili nella partitura.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScoreSet {
    pub id: u64,
    pub name: String,
    pub track_ids: Vec<u64>,
}

/// Impostazioni della partitura a livello di progetto.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ScoreSettings {
    pub default_clef: u8,
    pub show_bar_numbers: bool,
    pub show_page_numbers: bool,
    pub show_key_signature: bool,
    pub show_time_signature: bool,
    pub font_size: u8,
    pub title: String,
    pub composer: String,
    pub copyright: String,
    pub page_margin_mm: f32,
    /// Inspector della partitura, Regione: Stile (0 Automatico, 1 Violino, 2 Basso, 3 Pianoforte,
    /// 4 Lead sheet), Quantizza (griglia binaria e ternaria in tick, 0 = Default), Interpretazione,
    /// Sincope, Nessuna sovrapposizione, Punti max.
    pub style: u8,
    pub quant: u64,
    pub quant_tri: u64,
    pub interpretation: bool,
    pub syncopation: bool,
    pub no_overlap: bool,
    pub max_dots: u8,
    /// Evento: valori di default per l'inserimento.
    pub ins_channel: u8,
    pub ins_velocity: u8,
    pub ins_text_style: u8,
    pub ins_lyric: bool,
    /// Impostazioni progetto ▸ Partitura ▸ Globali (cm e valori come in Logic).
    pub margins_cm: [f32; 4],
    pub header_cm: f32,
    pub line_distance_cm: f32,
    pub max_bars_line: u32,
    pub spacing_const: u32,
    pub spacing_prop: u32,
    pub spacing_bars: u32,
    pub beam_slant: u32,
    pub slant_min: u32,
    pub slant_max: u32,
    pub slur_space: bool,
    pub alt_margins: bool,
    pub pedal_pos: u32,
    pub open_single: bool,
    pub justify_last: bool,
    pub alt_repeats: bool,
    pub hide_muted_notes: bool,
    pub hide_muted_regions: bool,
    pub hide_muted_tracks: bool,
    pub allow_alias_edit: bool,
    pub fill_gaps: bool,
    /// Numeri e nomi, Accordi e griglie, Chiavi/metri/armature, Colori.
    pub bar_number_every: u32,
    pub show_instrument_names: bool,
    pub chord_language: u8,
    pub chord_scaling: u8,
    pub grid_scaling: u8,
    pub show_fingering: bool,
    pub min_frets: u8,
    pub left_handed: bool,
    pub clef_every_line: bool,
    pub courtesy_accidentals: bool,
    pub color_mode: u8,
    pub tab_strings: u8,
    pub midi_meaning_velocity: bool,
}

impl Default for ScoreSettings {
    fn default() -> Self {
        ScoreSettings {
            default_clef: 0,
            show_bar_numbers: true,
            show_page_numbers: true,
            show_key_signature: true,
            show_time_signature: true,
            font_size: 12,
            title: String::new(),
            composer: String::new(),
            copyright: String::new(),
            page_margin_mm: 15.0,
            style: 0,
            quant: 0,
            quant_tri: 0,
            interpretation: true,
            syncopation: false,
            no_overlap: true,
            max_dots: 1,
            ins_channel: 1,
            ins_velocity: 80,
            ins_text_style: 0,
            ins_lyric: false,
            margins_cm: [0.5, 0.5, 0.5, 0.5],
            header_cm: 1.0,
            line_distance_cm: 0.0,
            max_bars_line: 0,
            spacing_const: 16,
            spacing_prop: 16,
            spacing_bars: 16,
            beam_slant: 4,
            slant_min: 1,
            slant_max: 4,
            slur_space: true,
            alt_margins: false,
            pedal_pos: 144,
            open_single: false,
            justify_last: true,
            alt_repeats: false,
            hide_muted_notes: false,
            hide_muted_regions: true,
            hide_muted_tracks: false,
            allow_alias_edit: false,
            fill_gaps: true,
            bar_number_every: 1,
            show_instrument_names: false,
            chord_language: 0,
            chord_scaling: 1,
            grid_scaling: 1,
            show_fingering: false,
            min_frets: 5,
            left_handed: false,
            clef_every_line: true,
            courtesy_accidentals: true,
            color_mode: 0,
            tab_strings: 6,
            midi_meaning_velocity: false,
        }
    }
}

impl Default for Project {
    fn default() -> Self {
        Project {
            region_defaults: Default::default(),
            name: tx("Senza nome", "Untitled").into(),
            bpm: 120.0,
            beats_per_bar: 4,
            tracks: Vec::new(),
            division: 16,
            frame_rate: 25.0,
            loop_enabled: false,
            loop_start: 0,
            loop_end: PPQ * 4 * 4,
            metronome: false,
            master_volume_db: 0.0,
            final_db: 0.0,
            preview_db: 0.0,
            stereo_mute: false,
            master_fx: FxSettings { eq_on: false, comp_enabled: false, reverb_send: 0.0, ..FxSettings::default() },
            master_pan: 0.0,
            master_auto_read: true,
            final_automation: None,
            final_auto_read: true,
            final_group: None,
            stereo_group: None,
            master_sfx: Vec::new(),
            final_mute: false,
            final_dim: false,
            next_id: 1,
            markers: Vec::new(),
            movie_cut: Default::default(),
            sections: Vec::new(),
            tempo_changes: Vec::new(),
            song_end: default_song_end(),
            punch_enabled: false,
            punch_start: 0,
            punch_end: default_punch_end(),
            count_in_bars: default_count_in(),
            cycle_mode: CycleMode::default(),
            beat_unit: 4,
            sig_sym0: 0,
            signature_changes: Vec::new(),
            transpose_points: Vec::new(),
            chords: Vec::new(),
            auto_rec_midi: true,
            saved_patterns: Vec::new(),
            surround: Default::default(),
            movie: Default::default(),
            sync: Default::default(),
            chord_loops: Vec::new(),
            folder_stack: Vec::new(),
            grooves: Vec::new(),
            varispeed: Default::default(),
            key_changes: Vec::new(),
            groups: Vec::new(),
            region_dates: Default::default(),
            master_inserts: Vec::new(),
            master_automation: None,
            beat_map: Vec::new(),
            smart_tempo_mode: SmartTempoMode::default(),
            score_texts: Vec::new(),
            chord_grids: Vec::new(),
            staff_styles: Vec::new(),
            environment: Default::default(),
            score_sets: Vec::new(),
            score_settings: ScoreSettings::default(),
            groove_track: None,
            notes: String::new(),
            alternative: default_alternative(),
            settings: ProjectSettings::default(),
            skip_cycle: false,
            audio_files: Vec::new(),
            count_in_on: false,
            replace: false,
            quick_punch: true,
            auto_monitor: true,
            low_latency: false,
            click: Default::default(),
            pool_regions: Vec::new(),
            audio_groups: Vec::new(),
            io_labels: Default::default(),
            channel_strip_presets: Vec::new(),
            live_grid: Default::default(),
            smart_presets: Default::default(),
            score_marks: Vec::new(),
            sp_presets: Vec::new(),
            format: FORMAT,
            ctl_pinned: Vec::new(),
            input_strips: Vec::new(),
            plugin_window: None,
        }
    }
}

impl Project {
    /// Volume del canale Master al tick `t`: in riproduzione con Read segue l'automazione,
    /// altrimenti è il valore del fader.
    pub fn final_db_at(&self, t: f64, playing: bool) -> f32 {
        self.final_automation.as_ref().filter(|_| playing && self.final_auto_read).and_then(|l| l.value_at(t)).unwrap_or(self.final_db)
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Durata della prima battuta (tempo in chiave iniziale).
    pub fn ticks_per_bar(&self) -> u64 {
        bar_len(self.beats_per_bar, self.beat_unit)
    }

    /// Tempo in chiave in vigore al tick: (battiti, unità).
    pub fn sig_at(&self, tick: u64) -> (u32, u32) {
        let mut sig = (self.beats_per_bar.max(1), self.beat_unit.max(1));
        for c in &self.signature_changes {
            if c.tick <= tick {
                sig = (c.beats.max(1), c.unit.max(1));
            } else {
                break;
            }
        }
        sig
    }

    /// Battuta che contiene il tick.
    pub fn bar_at(&self, tick: u64) -> Bar {
        let (mut beats, mut unit) = (self.beats_per_bar.max(1), self.beat_unit.max(1));
        let mut start = 0u64;
        let mut index = 0u64;
        for c in &self.signature_changes {
            if c.tick > tick {
                break;
            }
            let len = bar_len(beats, unit);
            index += (c.tick - start) / len;
            start = c.tick;
            beats = c.beats.max(1);
            unit = c.unit.max(1);
        }
        let len = bar_len(beats, unit);
        let k = (tick - start) / len;
        Bar { index: index + k, start: start + k * len, len, beats, unit }
    }

    /// Simbolo del tempo in chiave in vigore al tick (0 numeri, 1 C, 2 C tagliato).
    pub fn sig_sym_at(&self, tick: u64) -> u8 {
        self.signature_changes.iter().rev().find(|c| c.tick <= tick).map(|c| c.sym).unwrap_or(self.sig_sym0)
    }

    /// Inizio della battuta numero `index` (0 = prima).
    pub fn bar_start(&self, index: u64) -> u64 {
        let (mut beats, mut unit) = (self.beats_per_bar.max(1), self.beat_unit.max(1));
        let mut start = 0u64;
        let mut idx = 0u64;
        for c in &self.signature_changes {
            let len = bar_len(beats, unit);
            let bars_here = (c.tick - start) / len;
            if idx + bars_here > index {
                break;
            }
            idx += bars_here;
            start = c.tick;
            beats = c.beats.max(1);
            unit = c.unit.max(1);
        }
        start + (index - idx) * bar_len(beats, unit)
    }

    /// Battute che toccano l'intervallo [from, to).
    pub fn bars_between(&self, from: u64, to: u64) -> Vec<Bar> {
        let mut out = Vec::new();
        let mut b = self.bar_at(from);
        while b.start < to && out.len() < 100_000 {
            out.push(b);
            b = self.bar_at(b.end());
        }
        out
    }

    pub fn snap_bar_floor(&self, tick: u64) -> u64 {
        self.bar_at(tick).start
    }

    pub fn snap_bar_round(&self, tick: u64) -> u64 {
        let b = self.bar_at(tick);
        if tick - b.start >= b.len / 2 { b.end() } else { b.start }
    }

    /// Posizione battuta.battito.sedicesimo.tick (1-based), con la metrica variabile.
    pub fn format_position(&self, tick: u64) -> String {
        let b = self.bar_at(tick);
        let bl = b.beat_len();
        let in_bar = tick - b.start;
        let beat = in_bar / bl;
        let in_beat = in_bar % bl;
        // Terzo campo: la divisione del progetto (1/16 di default), come nell'LCD di Logic.
        let div = (PPQ * 4 / self.division.max(1) as u64).clamp(1, bl);
        let six = in_beat / div;
        let t = in_beat % div;
        format!("{} {} {} {:>3}", b.index + 1, beat + 1, six + 1, t)
    }

    /// Inverso di `format_length`: «battute battiti divisioni tick» (campi mancanti = 0) → tick.
    /// Serve al campo Durata dell'inspector della regione (Logic 13).
    pub fn parse_length(&self, start: u64, text: &str) -> Option<u64> {
        let v: Vec<u64> = text.split(|c: char| c.is_whitespace() || c == '.').filter(|x| !x.is_empty()).map(|x| x.parse().ok()).collect::<Option<Vec<_>>>()?;
        if v.is_empty() || v.len() > 4 {
            return None;
        }
        let b = self.bar_at(start);
        let bl = b.beat_len().max(1);
        let div = (PPQ * 4 / self.division.max(1) as u64).clamp(1, bl);
        let g = |i: usize| v.get(i).copied().unwrap_or(0);
        Some(g(0) * b.len.max(1) + g(1) * bl + g(2) * div + g(3))
    }

    /// Durata come nell'LCD di Logic: battute battiti divisioni tick (0-based), dal tick `start`.
    pub fn format_length(&self, start: u64, len: u64) -> String {
        let b = self.bar_at(start);
        let bl = b.beat_len().max(1);
        let bar = b.len.max(1);
        let div = (PPQ * 4 / self.division.max(1) as u64).clamp(1, bl);
        let (bars, r) = (len / bar, len % bar);
        let (beats, r) = (r / bl, r % bl);
        format!("{} {} {} {:>3}", bars, beats, r / div, r % div)
    }

    /// Ordina i cambi di metrica e li porta all'inizio della battuta più vicina.
    pub fn normalize_signatures(&mut self) {
        let mut changes = std::mem::take(&mut self.signature_changes);
        changes.sort_by_key(|c| c.tick);
        for c in changes {
            let t = self.snap_bar_round(c.tick);
            if t == 0 {
                self.beats_per_bar = c.beats.max(1);
                self.beat_unit = c.unit.max(1);
                self.sig_sym0 = c.sym;
                continue;
            }
            self.signature_changes.retain(|x| x.tick != t);
            self.signature_changes.push(SignatureChange { tick: t, ..c });
            self.signature_changes.sort_by_key(|c| c.tick);
        }
        // Elimina i cambi che non cambiano nulla.
        let mut prev = (self.beats_per_bar, self.beat_unit, self.sig_sym0);
        self.signature_changes.retain(|c| {
            let keep = (c.beats, c.unit, c.sym) != prev;
            prev = (c.beats, c.unit, c.sym);
            keep
        });
    }

    /// Trasposizione globale (semitoni) in vigore al tick.
    pub fn transpose_at(&self, tick: u64) -> i8 {
        let mut t = 0;
        for p in &self.transpose_points {
            if p.tick <= tick {
                t = p.semitones;
            } else {
                break;
            }
        }
        t
    }

    /// Fine dell'ultima regione (comprese le ripetizioni dei loop), in tick.
    pub fn end_tick(&self) -> u64 {
        self.tracks.iter().flat_map(|t| t.regions.iter().map(move |r| self.region_play_end(t, r))).max().unwrap_or(0)
    }

    /// Fine effettiva di una regione: per le regioni in loop è l'inizio della
    /// regione successiva sulla stessa traccia, o la fine del brano.
    /// Regione con l'id indicato, in qualsiasi traccia.
    pub fn region(&self, id: u64) -> Option<&Region> {
        self.tracks.iter().flat_map(|t| t.regions.iter()).find(|r| r.id == id)
    }

    /// Regione con l'id indicato, in qualsiasi traccia (modificabile).
    pub fn region_mut(&mut self, id: u64) -> Option<&mut Region> {
        self.region_mut_by_id(id)
    }

    pub fn region_play_end(&self, track: &Track, r: &Region) -> u64 {
        if !r.looped {
            return r.end();
        }
        let next = track.regions.iter().filter(|o| o.id != r.id && o.start > r.start).map(|o| o.start).min();
        // Un loop trascinato a una durata precisa non è limitato dalla fine del progetto.
        let end = if r.loop_len > r.length { next.unwrap_or(u64::MAX).min(r.start + r.loop_len) } else { next.unwrap_or(self.song_end) };
        end.max(r.end())
    }

    /// Tempo in vigore al tick indicato.
    pub fn bpm_at(&self, tick: u64) -> f64 {
        let mut bpm = self.bpm;
        for c in &self.tempo_changes {
            if c.tick <= tick {
                bpm = c.bpm;
            } else {
                break;
            }
        }
        bpm.clamp(5.0, 999.0)
    }

    /// Primo cambio di tempo strettamente dopo `tick`.
    pub fn next_tempo_change(&self, tick: f64) -> Option<u64> {
        self.tempo_changes.iter().map(|c| c.tick).find(|&t| t as f64 > tick)
    }

    /// Aggiunge un marcatore con nome (es. dai segnalibri di un file audio).
    pub fn add_marker_named(&mut self, tick: u64, name: &str) {
        let id = self.alloc_id();
        self.markers.push(Marker { id, tick, name: name.to_string(), length: 0, text: String::new(), color: None });
        self.markers.sort_by_key(|m| m.tick);
    }

    /// Secondi dall'inizio del brano, tenendo conto dei cambi di tempo.
    pub fn tick_to_seconds(&self, tick: f64) -> f64 {
        let mut secs = 0.0;
        let mut pos = 0.0;
        let mut bpm = self.bpm;
        for c in &self.tempo_changes {
            let t = c.tick as f64;
            if t >= tick {
                break;
            }
            secs += (t - pos) / PPQ as f64 * 60.0 / bpm;
            pos = t;
            bpm = c.bpm;
        }
        secs + (tick - pos).max(0.0) / PPQ as f64 * 60.0 / bpm.clamp(5.0, 999.0)
    }

    /// Tick corrispondente a un tempo in secondi (inverso di `tick_to_seconds`).
    pub fn seconds_to_tick(&self, secs: f64) -> f64 {
        let mut pos = 0.0f64;
        let mut t = 0.0f64;
        let mut bpm = self.bpm.clamp(5.0, 999.0);
        for c in &self.tempo_changes {
            let seg = (c.tick as f64 - pos) / PPQ as f64 * 60.0 / bpm;
            if t + seg >= secs {
                break;
            }
            t += seg;
            pos = c.tick as f64;
            bpm = c.bpm.clamp(5.0, 999.0);
        }
        pos + (secs - t).max(0.0) * bpm / 60.0 * PPQ as f64
    }

    pub fn audio_file(&self, id: u64) -> Option<&AudioFileRef> {
        self.audio_files.iter().find(|f| f.id == id)
    }

    /// Durata in tick di una porzione audio che inizia a `start` (dipende dal tempo).
    /// Durata in tick di un clip (tiene conto del Flex Time).
    pub fn clip_len_ticks(&self, start: u64, clip: &AudioClip) -> Option<u64> {
        let f = self.audio_file(clip.file)?;
        Some(self.audio_len_ticks(start, clip.play_frames(), f.sample_rate))
    }

    pub fn audio_len_ticks(&self, start: u64, frames: u64, sample_rate: u32) -> u64 {
        let s = self.tick_to_seconds(start as f64);
        let e = s + frames as f64 / sample_rate.max(1) as f64;
        (self.seconds_to_tick(e).round() as u64).saturating_sub(start).max(1)
    }

    /// Ricalcola la durata in tick delle regioni audio (dopo cambi di tempo o spostamenti).
    /// Restituisce true se qualcosa è cambiato.
    pub fn refresh_audio_lengths(&mut self) -> bool {
        let mut updates = Vec::new();
        for (ti, t) in self.tracks.iter().enumerate() {
            for (ri, r) in t.regions.iter().enumerate() {
                if let Some(c) = &r.audio {
                    // Flex "segui il tempo": la durata si adatta al tempo all'inizio della regione.
                    let stretch = match c.follow_tempo {
                        Some(src) if src > 0.0 => src / self.bpm_at(r.start),
                        _ => c.stretch,
                    };
                    let mut c2 = c.clone();
                    c2.set_stretch(stretch);
                    if let Some(len) = self.clip_len_ticks(r.start, &c2) {
                        if len != r.length || (stretch - c.stretch).abs() > 1e-9 {
                            updates.push((ti, ri, len, stretch));
                        }
                    }
                }
            }
        }
        let changed = !updates.is_empty();
        for (ti, ri, len, stretch) in updates {
            let r = &mut self.tracks[ti].regions[ri];
            r.length = len;
            let follow = r.audio.as_ref().and_then(|c| c.follow_tempo);
            if let Some(c) = r.audio.as_mut() {
                c.set_stretch(stretch);
            }
            // Le take di una cartella seguono la stessa elaborazione.
            for t in r.takes.iter_mut() {
                if let Some(c) = t.audio.as_mut() {
                    c.set_stretch(stretch);
                    c.follow_tempo = follow;
                }
            }
        }
        changed
    }

    /// Divide un clip audio che inizia a `start` al tick `at`.
    pub(crate) fn split_clip(&self, c: &AudioClip, start: u64, at: u64) -> Option<(AudioClip, AudioClip)> {
        let sr = self.audio_file(c.file)?.sample_rate as f64;
        // Fotogrammi del file originale: con il Flex Time un secondo riprodotto vale 1/stretch secondi di file.
        let secs = self.tick_to_seconds(at as f64) - self.tick_to_seconds(start as f64);
        let cut = (c.to_src(c.to_play(c.offset as f64) + secs * sr) - c.offset as f64).round().max(0.0) as u64;
        let cut = cut.min(c.frames);
        let mut lc = c.clone();
        lc.frames = cut;
        lc.fade_out_ms = 0.0;
        let mut rc = c.clone();
        rc.offset += cut;
        rc.frames = c.frames - cut;
        rc.fade_in_ms = 0.0;
        Some((lc, rc))
    }

    /// Divide una regione (MIDI o audio, anche cartella take) al tick `at`. Restituisce l'id della parte destra.
    /// Converte le ripetizioni del loop di una regione in regioni vere (Modifica > Converti >
    /// Loop in regioni). Il suono non cambia; la regione originale perde il loop. Restituisce gli
    /// id delle nuove regioni, nell'ordine.
    pub fn loops_to_regions(&mut self, region: u64) -> Vec<u64> {
        let Some(ti) = self.tracks.iter().position(|t| t.regions.iter().any(|r| r.id == region)) else { return Vec::new() };
        let Some(r) = self.tracks[ti].regions.iter().find(|r| r.id == region).cloned() else { return Vec::new() };
        if !r.looped || r.length == 0 {
            return Vec::new();
        }
        let play_end = self.region_play_end(&self.tracks[ti], &r);
        let mut ids = Vec::new();
        let mut s = r.end();
        while s < play_end {
            let id = self.alloc_id();
            let mut c = r.clone();
            c.id = id;
            c.start = s;
            c.looped = false;
            c.loop_len = 0;
            self.tracks[ti].regions.push(c);
            ids.push(id);
            if s + r.length > play_end {
                // Ultima ripetizione incompleta: si taglia alla fine del loop.
                if let Some(rest) = self.split_region(id, play_end) {
                    for t in &mut self.tracks {
                        t.regions.retain(|x| x.id != rest);
                    }
                }
            }
            s += r.length;
        }
        if let Some(o) = self.tracks[ti].regions.iter_mut().find(|x| x.id == region) {
            o.looped = false;
            o.loop_len = 0;
        }
        ids
    }

    pub fn split_region(&mut self, region: u64, at: u64) -> Option<u64> {
        let new_id = self.next_id;
        let (ti, ri) = self.tracks.iter().enumerate().find_map(|(ti, t)| t.regions.iter().position(|r| r.id == region).map(|ri| (ti, ri)))?;
        let mut r = self.tracks[ti].regions[ri].clone();
        if at <= r.start || at >= r.end() {
            return None;
        }
        r.store_active_take();
        let mut left = r.clone();
        let mut right = left.split_at(at, new_id)?;
        if let Some(c) = &r.audio {
            let (lc, rc) = self.split_clip(c, r.start, at)?;
            left.audio = Some(lc);
            right.audio = Some(rc);
        }
        if r.is_take_folder() {
            let (l, rr) = self.split_take_folder(region, at, new_id)?;
            left = l;
            right = rr;
        }
        self.next_id += 1;
        self.tracks[ti].regions[ri] = left;
        self.tracks[ti].regions.push(right);
        Some(new_id)
    }


    /// Ordina i cambi di tempo ed elimina i duplicati.
    pub fn normalize_tempo(&mut self) {
        self.tempo_changes.retain(|c| c.tick > 0);
        self.tempo_changes.sort_by_key(|c| c.tick);
        self.tempo_changes.dedup_by_key(|c| c.tick);
    }

    /// Applica un'operazione sul tempo tra due tick (Operazioni sul ritmo).
    /// Mappatura dei battiti: ogni punto fissa il momento (secondi) in cui cade la sua posizione
    /// musicale; il tempo fra un punto e il successivo si ricalcola di conseguenza, come in Logic.
    /// Dopo l'ultimo punto resta il tempo che c'era.
    pub fn apply_beat_map(&mut self) {
        let mut pts: Vec<BeatMapPoint> = self.beat_map.iter().filter(|b| b.tick > 0 && b.seconds > 0.0).cloned().collect();
        pts.sort_by_key(|b| b.tick);
        pts.dedup_by_key(|b| b.tick);
        if pts.is_empty() {
            return;
        }
        let last = pts.last().unwrap().tick;
        let tail_bpm = self.bpm_at(last);
        let mut prev = (0u64, 0.0f64);
        let mut segs: Vec<(u64, f64)> = Vec::new();
        for b in &pts {
            let dt = (b.tick - prev.0) as f64 / PPQ as f64;
            let ds = b.seconds - prev.1;
            if ds <= 1e-6 {
                continue;
            }
            segs.push((prev.0, (dt * 60.0 / ds).clamp(5.0, 999.0)));
            prev = (b.tick, b.seconds);
        }
        if segs.is_empty() {
            return;
        }
        self.tempo_changes.retain(|c| c.tick > last);
        for (tick, bpm) in segs {
            if tick == 0 {
                self.bpm = bpm;
            } else {
                self.tempo_changes.push(TempoChange { tick, bpm });
            }
        }
        if !self.tempo_changes.iter().any(|c| c.tick == last) {
            self.tempo_changes.push(TempoChange { tick: last, bpm: tail_bpm });
        }
        self.tempo_changes.sort_by_key(|c| c.tick);
        self.beat_map = pts;
    }

    pub fn apply_tempo_operation(&mut self, from: u64, to: u64, op: TempoOperation) {
        let (from, to) = (from.min(to), from.max(to));
        self.tempo_changes.retain(|c| c.tick < from || c.tick > to);
        let step = (PPQ / 4).max(1);
        match op {
            TempoOperation::Constant(bpm) => {
                if from == 0 {
                    self.bpm = bpm.clamp(5.0, 999.0);
                } else {
                    self.tempo_changes.push(TempoChange { tick: from, bpm: bpm.clamp(5.0, 999.0) });
                }
            }
            TempoOperation::LinearAccel { from: v0, to: v1 } | TempoOperation::LinearDecel { from: v0, to: v1 } => {
                let range = to - from;
                if range == 0 { return; }
                let mut t = from;
                while t <= to {
                    let f = (t - from) as f64 / range as f64;
                    let bpm = (v0 + (v1 - v0) * f).clamp(5.0, 999.0);
                    if t == 0 {
                        self.bpm = bpm;
                    } else {
                        self.tempo_changes.push(TempoChange { tick: t, bpm });
                    }
                    t += step;
                }
            }
            TempoOperation::Scale(factor) => {
                let f = factor.clamp(0.1, 10.0);
                if from == 0 {
                    self.bpm = (self.bpm * f).clamp(5.0, 999.0);
                }
                for c in &mut self.tempo_changes {
                    if c.tick >= from && c.tick <= to {
                        c.bpm = (c.bpm * f).clamp(5.0, 999.0);
                    }
                }
            }
        }
        self.normalize_tempo();
    }

    pub fn region_by_id(&self, id: u64) -> Option<&Region> {
        self.tracks.iter().flat_map(|t| t.regions.iter()).find(|r| r.id == id).or_else(|| self.cell_region(id))
    }

    pub fn region_mut_by_id(&mut self, id: u64) -> Option<&mut Region> {
        if self.tracks.iter().any(|t| t.regions.iter().any(|r| r.id == id)) {
            return self.tracks.iter_mut().flat_map(|t| t.regions.iter_mut()).find(|r| r.id == id);
        }
        self.cell_region_mut(id)
    }

    /// Contenuto di una cella Live Loops (le celle si modificano negli editor come le regioni).
    pub fn cell_region(&self, id: u64) -> Option<&Region> {
        self.live_grid.scenes.iter().flat_map(|s| s.cells.values()).filter_map(|c| c.content.as_deref()).find(|r| r.id == id)
    }

    pub fn cell_region_mut(&mut self, id: u64) -> Option<&mut Region> {
        self.live_grid.scenes.iter_mut().flat_map(|s| s.cells.values_mut()).filter_map(|c| c.content.as_deref_mut()).find(|r| r.id == id)
    }

    pub fn track(&self, id: u64) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    pub fn track_mut(&mut self, id: u64) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.id == id)
    }

    pub fn any_solo(&self) -> bool {
        self.tracks.iter().any(|t| t.solo)
    }

    /// Aggiunge una traccia e ne restituisce l'id.
    pub fn add_track(&mut self, kind: InstrumentKind) -> u64 {
        let id = self.alloc_id();
        let n = self.tracks.len();
        // Nomi come in Logic: la traccia strumento prende il nome della patch (qui lo strumento
        // di Sonora), la traccia audio "Audio 1"…, numerata per tipo. Il canale resta "Inst N".
        let audios = self.tracks.iter().filter(|t| matches!(t.instrument, Instrument::Audio(_))).count();
        let (name, instrument) = match kind {
            InstrumentKind::Synth | InstrumentKind::Plugin => (crate::lang::tx("Synth Sonora", "Sonora Synth").to_string(), Instrument::Synth(SynthParams::default())),
            InstrumentKind::Drums => (crate::lang::tx("Drum machine Sonora", "Sonora Drum Machine").to_string(), Instrument::Drums(DrumParams::default())),
            InstrumentKind::Audio => (format!("Audio {}", audios + 1), Instrument::Audio(AudioTrackParams::default())),
            InstrumentKind::Aux => (crate::tf!("Stack {}", "Stack {}", n + 1), Instrument::Aux),
            // Il Session Player è un tipo di regione: la traccia suona con uno strumento normale
            // (qui la batteria di Sonora, sostituibile con qualsiasi strumento, anche VST).
            InstrumentKind::SessionPlayer => ("Drummer".to_string(), Instrument::Drums(DrumParams::default())),
        };
        self.tracks.push(Track {
            id,
            name,
            color: TRACK_COLORS[n % TRACK_COLORS.len()],
            instrument,
            regions: Vec::new(),
            volume_db: 0.0,
            pan: 0.0,
            pan_stereo: false,
            pan_spread: 1.0,
            binaural: None,
            mute: false,
            solo: false,
            fx: FxSettings::default(),
            sfx: Vec::new(),
            sfx_dual: Vec::new(),
            inserts: Vec::new(),
            no_transpose: false,
            frozen: None,
            stack: None,
            parent: None,
            collapsed: false,
            alternatives: Vec::new(),
            alt_active: 0,
            sends: Vec::new(),
            output: Output::Master,
            aux_input: None,
            plugin_out: None,
            channel_only: false,
            vca: false,
            vca_assign: None,
            group: None,
            automation: Vec::new(),
            auto_mode: AutoMode::Read,
            auto_trim: false,
            auto_relative: false,
            auto_region: false,
            auto_muted: Vec::new(),
            auto_rel: Vec::new(),
            auto_show: None,
            midi_fx: Vec::new(),
            smart: Vec::new(),
            params: TrackParams::default(),
            off: false,
            off_keep: false,
            protect: false,
            hidden: false,
            icon: 0,
            channel_of: None,
            folder: false,
            groove_match: false,
            notes: String::new(),
            zoom: 1.0,
            rec_armed: false,
            input_monitor: false,
            articulation: None,
            ext_midi: None,
            input_format: Default::default(),
            sidechain_key: None,
            smart_layout: Default::default(),
            smart_style: 0,
            surround: Default::default(),
        });
        id
    }

    // ------------------------------------------------------------ marker, accordi, arrangiamento

    /// Armatura di chiave in vigore al tick indicato (Do maggiore se non ce ne sono).
    pub fn key_at(&self, tick: u64) -> KeyChange {
        self.key_changes.iter().filter(|k| k.tick <= tick).max_by_key(|k| k.tick).copied().unwrap_or(KeyChange { tick: 0, root: 0, minor: false })
    }

    /// Fine del marker `i` (ordinati): la sua durata, o fino al successivo / alla fine del brano.
    pub fn marker_end(&self, i: usize) -> u64 {
        let m = &self.markers[i];
        let next = self.markers.get(i + 1).map(|n| n.tick).unwrap_or(self.song_end.max(m.tick + self.bar_at(m.tick).len));
        if m.length > 0 { (m.tick + m.length).min(next) } else { next }
    }

    /// Fine dell'accordo `i` (ordinati): la durata salvata (al massimo fino al successivo).
    pub fn chord_end(&self, i: usize) -> u64 {
        let c = &self.chords[i];
        let next = self.chords.get(i + 1).map(|n| n.tick).unwrap_or(u64::MAX);
        let len = if c.length > 0 { c.length } else { self.bar_at(c.tick).len };
        (c.tick + len).min(next).max(c.tick + 1)
    }

    /// Dà una durata esplicita a tutti gli accordi (i progetti vecchi non l'avevano).
    pub fn normalize_chords(&mut self) {
        self.chords.sort_by_key(|c| c.tick);
        let ends: Vec<u64> = (0..self.chords.len()).map(|i| self.chord_end(i)).collect();
        for (c, e) in self.chords.iter_mut().zip(ends) {
            if c.length == 0 {
                c.length = e - c.tick;
            }
        }
    }

    /// Come in Logic: l'accordo `id` sovrascrive le parti degli altri che copre; se cade dentro
    /// un altro accordo, quello viene diviso in due.
    pub fn place_chord(&mut self, id: u64) {
        self.normalize_chords();
        let Some(c) = self.chords.iter().find(|c| c.id == id).cloned() else { return };
        let (s, e) = (c.tick, c.tick + c.length.max(1));
        let mut extra = Vec::new();
        let mut next_id = self.next_id;
        self.chords.retain_mut(|o| {
            if o.id == id {
                return true;
            }
            let (os, oe) = (o.tick, o.tick + o.length);
            if oe <= s || os >= e {
                return true;
            }
            if os >= s && oe <= e {
                return false; // coperto del tutto: sovrascritto
            }
            if os < s && oe > e {
                // Diviso in due.
                extra.push(ChordMark { id: next_id, tick: e, length: oe - e, ..o.clone() });
                next_id += 1;
                o.length = s - os;
                return true;
            }
            if os < s {
                o.length = s - os;
            } else {
                o.tick = e;
                o.length = oe - e;
            }
            true
        });
        self.next_id = next_id;
        self.chords.extend(extra);
        self.chords.sort_by_key(|c| c.tick);
    }

    /// Nuovo accordo al tick indicato: una battuta, o fino all'accordo successivo.
    pub fn add_chord(&mut self, tick: u64, name: &str) -> u64 {
        self.normalize_chords();
        let bar = self.bar_at(tick).len;
        let next = self.chords.iter().map(|c| c.tick).filter(|&t| t > tick).min().unwrap_or(u64::MAX);
        let id = self.alloc_id();
        self.chords.push(ChordMark::new(id, tick, name, bar.min(next - tick).max(1)));
        self.place_chord(id);
        id
    }

    /// Ordina i marker; un marker con durata non può sovrapporsi al successivo.
    pub fn normalize_markers(&mut self) {
        self.markers.sort_by_key(|m| m.tick);
        for i in 0..self.markers.len().saturating_sub(1) {
            let next = self.markers[i + 1].tick;
            let m = &mut self.markers[i];
            if m.length > 0 && m.tick + m.length > next {
                m.length = next.saturating_sub(m.tick);
            }
        }
    }

    /// Contenuto di una sezione: regioni che iniziano nella sezione (id, traccia).
    fn section_content(&self, start: u64, end: u64) -> Vec<u64> {
        self.tracks.iter().flat_map(|t| t.regions.iter()).filter(|r| r.start >= start && r.start < end).map(|r| r.id).collect()
    }

    /// Riordina l'arrangiamento: la sezione `id` va in posizione `to` (0 = prima) con il suo
    /// contenuto; le altre si spostano per farle posto. Con `copy` se ne inserisce una copia.
    pub fn rearrange_section(&mut self, id: u64, to: usize, copy: bool) {
        self.sections.sort_by_key(|s| s.start);
        let Some(from) = self.sections.iter().position(|s| s.id == id) else { return };
        let origin = self.sections[0].start;
        let old: Vec<Section> = self.sections.clone();
        let arr_end = old.iter().map(|s| s.start + s.length).max().unwrap_or(origin);
        // Contenuto di ogni sezione e dei marker.
        let content: Vec<Vec<u64>> = old.iter().map(|s| self.section_content(s.start, s.start + s.length)).collect();
        let mark: Vec<Vec<u64>> = old.iter().map(|s| self.markers.iter().filter(|m| m.tick >= s.start && m.tick < s.start + s.length).map(|m| m.id).collect()).collect();
        // Nuovo ordine (indici delle sezioni originali; con la copia l'indice compare due volte).
        let mut order: Vec<(usize, bool)> = (0..old.len()).map(|i| (i, false)).collect();
        let to = to.min(old.len());
        if copy {
            order.insert(to, (from, true));
        } else {
            let item = order.remove(from);
            let to = if to > from { to - 1 } else { to };
            order.insert(to.min(order.len()), item);
        }
        let mut pos = origin;
        let mut sections = Vec::new();
        let mut moves: Vec<(u64, i64)> = Vec::new(); // (id regione, spostamento)
        let mut mmoves: Vec<(u64, i64)> = Vec::new();
        let mut copies: Vec<(u64, i64)> = Vec::new();
        let mut mcopies: Vec<(u64, i64)> = Vec::new();
        for (i, is_copy) in order {
            let s = &old[i];
            let delta = pos as i64 - s.start as i64;
            let mut ns = s.clone();
            ns.start = pos;
            if is_copy {
                ns.id = self.alloc_id();
                copies.extend(content[i].iter().map(|r| (*r, delta)));
                mcopies.extend(mark[i].iter().map(|m| (*m, delta)));
            } else {
                moves.extend(content[i].iter().map(|r| (*r, delta)));
                mmoves.extend(mark[i].iter().map(|m| (*m, delta)));
            }
            pos += s.length;
            sections.push(ns);
        }
        // Ciò che viene dopo l'arrangiamento scorre della differenza di lunghezza.
        let tail = pos as i64 - arr_end as i64;
        let inside: std::collections::HashSet<u64> = content.iter().flatten().copied().collect();
        for t in &mut self.tracks {
            let mut add = Vec::new();
            for r in &mut t.regions {
                if let Some((_, d)) = moves.iter().find(|(id, _)| *id == r.id) {
                    r.start = (r.start as i64 + d).max(0) as u64;
                } else if !inside.contains(&r.id) && r.start >= arr_end {
                    r.start = (r.start as i64 + tail).max(0) as u64;
                }
            }
            for (rid, d) in &copies {
                if let Some(r) = t.regions.iter().find(|r| r.id == *rid) {
                    let mut c = r.clone();
                    c.start = (r.start as i64 + d - moves.iter().find(|(id, _)| id == rid).map(|x| x.1).unwrap_or(0)).max(0) as u64;
                    add.push(c);
                }
            }
            for mut c in add {
                c.id = self.next_id;
                self.next_id += 1;
                t.regions.push(c);
            }
        }
        let mut new_markers = Vec::new();
        for m in &mut self.markers {
            if let Some((_, d)) = mmoves.iter().find(|(id, _)| *id == m.id) {
                let orig = m.tick;
                m.tick = (m.tick as i64 + d).max(0) as u64;
                if let Some((_, cd)) = mcopies.iter().find(|(id, _)| *id == m.id) {
                    new_markers.push(Marker { id: 0, tick: (orig as i64 + cd).max(0) as u64, name: m.name.clone(), length: m.length, text: m.text.clone(), color: m.color });
                }
            } else if let Some((_, cd)) = mcopies.iter().find(|(id, _)| *id == m.id) {
                new_markers.push(Marker { id: 0, tick: (m.tick as i64 + cd).max(0) as u64, name: m.name.clone(), length: m.length, text: m.text.clone(), color: m.color });
            }
        }
        for mut m in new_markers {
            m.id = self.alloc_id();
            self.markers.push(m);
        }
        self.normalize_markers();
        self.sections = sections;
    }

    /// Elimina una sezione: prima il contenuto (se `content`), poi la sezione stessa, e le
    /// sezioni successive scorrono a sinistra per chiudere il vuoto (come in Logic).
    pub fn delete_section(&mut self, id: u64, content: bool) {
        let Some(s) = self.sections.iter().find(|s| s.id == id).cloned() else { return };
        let (a, b) = (s.start, s.start + s.length);
        if content {
            for t in &mut self.tracks {
                t.regions.retain(|r| !(r.start >= a && r.start < b));
            }
            self.markers.retain(|m| !(m.tick >= a && m.tick < b));
            return;
        }
        self.sections.retain(|x| x.id != id);
        let len = s.length;
        for x in &mut self.sections {
            if x.start >= b {
                x.start -= len;
            }
        }
        for t in &mut self.tracks {
            for r in &mut t.regions {
                if r.start >= b {
                    r.start -= len;
                }
            }
        }
        for m in &mut self.markers {
            if m.tick >= b {
                m.tick -= len;
            }
        }
    }

    /// La sezione contiene ancora regioni?
    pub fn section_has_content(&self, id: u64) -> bool {
        self.sections.iter().find(|s| s.id == id).is_some_and(|s| !self.section_content(s.start, s.start + s.length).is_empty())
    }

    /// Nuova sezione di 8 battute dopo l'ultima (o all'inizio del brano).
    pub fn add_section(&mut self, name: &str, color: [u8; 3]) -> u64 {
        let start = self.sections.iter().map(|s| s.start + s.length).max().unwrap_or(0);
        let idx = self.bar_at(start).index;
        let length = self.bar_start(idx + 8) - start;
        let id = self.alloc_id();
        self.sections.push(Section { id, start, length, name: name.into(), color });
        id
    }

    /// Crea uno stack di tracce (come "Crea stack di tracce" di Logic): la traccia principale
    /// viene inserita sopra la prima traccia indicata. Restituisce l'id della principale.
    pub fn create_stack(&mut self, members: &[u64], kind: StackKind) -> Option<u64> {
        let members: Vec<u64> = members.iter().copied().filter(|m| self.track(*m).is_some_and(|t| t.stack.is_none() && t.parent.is_none())).collect();
        let first = self.tracks.iter().position(|t| members.contains(&t.id))?;
        let id = self.add_track(InstrumentKind::Aux);
        let mut main = self.tracks.pop()?;
        main.stack = Some(kind);
        if kind == StackKind::Folder {
            main.name = crate::tf!("Cartella {}", "Folder {}", self.tracks.iter().filter(|t| t.stack.is_some()).count() + 1);
        } else {
            main.name = crate::tf!("Somma {}", "Sum {}", self.tracks.iter().filter(|t| t.stack.is_some()).count() + 1);
        }
        // Le secondarie vengono raccolte subito sotto la principale.
        let mut moved: Vec<Track> = Vec::new();
        self.tracks.retain(|t| {
            if members.contains(&t.id) {
                moved.push(t.clone());
                false
            } else {
                true
            }
        });
        let at = first.min(self.tracks.len());
        for t in &mut moved {
            t.parent = Some(id);
        }
        self.tracks.insert(at, main);
        for (k, t) in moved.into_iter().enumerate() {
            self.tracks.insert(at + 1 + k, t);
        }
        Some(id)
    }

    /// Converte uno stack cartella in stack di somma (come Track > Convert Folder Stack to Summing Stack).
    pub fn convert_to_summing(&mut self, main: u64) {
        if let Some(t) = self.track_mut(main) {
            if t.stack == Some(StackKind::Folder) {
                t.stack = Some(StackKind::Summing);
            }
        }
    }

    /// Tracce che usano il channel strip di `owner` (New Track With Same Channel).
    pub fn channel_users(&self, owner: u64) -> Vec<u64> {
        self.tracks.iter().filter(|t| t.channel_of == Some(owner)).map(|t| t.id).collect()
    }

    /// Traccia che possiede il channel strip usato da `id`.
    pub fn channel_owner(&self, id: u64) -> u64 {
        self.track(id).and_then(|t| t.channel_of).unwrap_or(id)
    }

    /// Elimina una traccia. Se altre tracce usano il suo channel strip, la prima lo eredita
    /// (in Logic il channel strip resta finché una traccia lo usa); le secondarie di uno stack
    /// eliminato tornano tracce normali.
    pub fn remove_track(&mut self, id: u64) {
        let users = self.channel_users(id);
        if let (Some(&heir), Some(src)) = (users.first(), self.track(id).cloned()) {
            if let Some(h) = self.track_mut(heir) {
                let (hid, name, regions, alts, alt, color, params, notes, icon, zoom, off, protect, hidden, art, gm) = (
                    h.id,
                    h.name.clone(),
                    std::mem::take(&mut h.regions),
                    std::mem::take(&mut h.alternatives),
                    h.alt_active,
                    h.color,
                    h.params.clone(),
                    std::mem::take(&mut h.notes),
                    h.icon,
                    h.zoom,
                    h.off,
                    h.protect,
                    h.hidden,
                    h.articulation.take(),
                    h.groove_match,
                );
                *h = src.clone();
                h.id = hid;
                h.name = name;
                h.regions = regions;
                h.alternatives = alts;
                h.alt_active = alt;
                h.color = color;
                h.params = params;
                h.notes = notes;
                h.icon = icon;
                h.zoom = zoom;
                h.off = off;
                h.protect = protect;
                h.hidden = hidden;
                h.articulation = art;
                h.groove_match = gm;
                h.channel_of = None;
                h.parent = src.parent;
            }
            for t in self.tracks.iter_mut().filter(|t| t.channel_of == Some(id)) {
                t.channel_of = Some(heir);
            }
            if let Some(h) = self.track_mut(heir) {
                h.channel_of = None;
            }
        }
        self.tracks.retain(|t| t.id != id);
        for t in &mut self.tracks {
            if t.parent == Some(id) {
                t.parent = None;
            }
            if t.vca_assign == Some(id) {
                t.vca_assign = None;
            }
        }
        if self.groove_track == Some(id) {
            self.groove_track = None;
        }
    }

    /// Scioglie uno stack: le secondarie tornano tracce normali e la principale viene eliminata.
    pub fn flatten_stack(&mut self, main: u64) {
        for t in &mut self.tracks {
            if t.parent == Some(main) {
                t.parent = None;
            }
        }
        self.tracks.retain(|t| t.id != main);
    }

    /// Tracce secondarie di uno stack.
    pub fn stack_members(&self, main: u64) -> Vec<u64> {
        self.tracks.iter().filter(|t| t.parent == Some(main)).map(|t| t.id).collect()
    }

    /// La traccia (o il suo stack) è nascosta perché lo stack è chiuso?
    /// Canale aux che riceve il bus `bus`.
    pub fn aux_for_bus(&self, bus: u8) -> Option<&Track> {
        self.tracks.iter().find(|t| t.aux_input == Some(bus))
    }

    /// Primo bus non usato da mandate, uscite o canali aux.
    pub fn free_bus(&self) -> u8 {
        (0..crate::mix::BUSES as u8).find(|b| self.aux_for_bus(*b).is_none() && !self.tracks.iter().any(|t| t.output == Output::Bus(*b) || t.sends.iter().any(|s| s.bus == *b))).unwrap_or(0)
    }

    /// Crea (se manca) il canale aux che riceve il bus, come fa Logic scegliendo un bus in una mandata.
    pub fn ensure_aux(&mut self, bus: u8) -> u64 {
        if let Some(t) = self.aux_for_bus(bus) {
            return t.id;
        }
        let n = self.tracks.iter().filter(|t| t.is_aux_channel()).count() + 1;
        let id = self.add_track(InstrumentKind::Aux);
        let t = self.track_mut(id).unwrap();
        t.name = format!("Aux {n}");
        t.aux_input = Some(bus);
        t.channel_only = true;
        id
    }

    /// Nuovo fader VCA.
    pub fn add_vca(&mut self) -> u64 {
        let n = self.tracks.iter().filter(|t| t.vca).count() + 1;
        let id = self.add_track(InstrumentKind::Aux);
        let t = self.track_mut(id).unwrap();
        t.name = format!("VCA {n}");
        t.vca = true;
        t.channel_only = true;
        id
    }

    /// Canali che mandano audio nel bus (uscita o mandata).
    pub fn bus_sources(&self, bus: u8) -> Vec<u64> {
        self.tracks.iter().filter(|t| t.output == Output::Bus(bus) || t.sends.iter().any(|s| s.bus == bus && s.on)).map(|t| t.id).collect()
    }

    pub fn track_hidden(&self, t: &Track) -> bool {
        t.channel_only || t.parent.and_then(|p| self.track(p)).is_some_and(|m| m.collapsed)
    }

    /// Nuova alternativa di traccia (copia delle regioni attuali, come "Nuova alternativa" di Logic).
    pub fn new_track_alternative(&mut self, track: u64, duplicate: bool) {
        let mut next = self.next_id;
        let Some(t) = self.track_mut(track) else { return };
        if t.alternatives.is_empty() {
            t.alternatives.push(TrackAlternative { name: "A".into(), regions: Vec::new() });
            t.alt_active = 0;
        }
        let a = t.alt_active.min(t.alternatives.len() - 1);
        t.alternatives[a].regions = t.regions.clone();
        let name = ((b'A' + (t.alternatives.len() % 26) as u8) as char).to_string();
        let regions = if duplicate {
            t.regions
                .iter()
                .map(|r| {
                    let mut r = r.clone();
                    r.id = next;
                    next += 1;
                    r
                })
                .collect()
        } else {
            Vec::new()
        };
        t.alternatives.push(TrackAlternative { name, regions: regions.clone() });
        t.alt_active = t.alternatives.len() - 1;
        t.regions = regions;
        self.next_id = next;
    }

    /// Rende attiva l'alternativa `i` della traccia.
    pub fn select_track_alternative(&mut self, track: u64, i: usize) {
        let Some(t) = self.track_mut(track) else { return };
        if i >= t.alternatives.len() || i == t.alt_active {
            return;
        }
        let a = t.alt_active.min(t.alternatives.len() - 1);
        t.alternatives[a].regions = std::mem::take(&mut t.regions);
        t.regions = t.alternatives[i].regions.clone();
        t.alt_active = i;
    }

    /// Elimina l'alternativa attiva (ne resta sempre almeno una).
    pub fn delete_track_alternative(&mut self, track: u64) {
        let Some(t) = self.track_mut(track) else { return };
        if t.alternatives.len() <= 1 {
            return;
        }
        let a = t.alt_active.min(t.alternatives.len() - 1);
        t.alternatives.remove(a);
        t.alt_active = a.min(t.alternatives.len() - 1);
        t.regions = t.alternatives[t.alt_active].regions.clone();
        if t.alternatives.len() == 1 {
            t.alternatives.clear();
            t.alt_active = 0;
        }
    }

    /// Aggiunge una traccia con uno strumento plug-in esterno.
    pub fn add_plugin_track(&mut self, mut plugin: PluginRef) -> u64 {
        let id = self.add_track(InstrumentKind::Synth);
        plugin.uid = self.alloc_id();
        let t = self.track_mut(id).unwrap();
        t.name = plugin.name.clone();
        t.instrument = Instrument::Plugin(plugin);
        id
    }

    /// Tutti i riferimenti a plug-in del progetto: (traccia, plug-in).
    pub fn plugin_refs(&self) -> Vec<(u64, &PluginRef)> {
        let mut v = Vec::new();
        // Le tracce che usano il channel strip di un'altra non hanno plug-in propri.
        for t in self.tracks.iter().filter(|t| t.channel_of.is_none()) {
            if let Instrument::Plugin(p) = &t.instrument {
                v.push((t.id, p));
            }
            for p in &t.inserts {
                v.push((t.id, p));
            }
        }
        for p in &self.master_inserts {
            v.push((0, p));
        }
        v
    }

    pub fn plugin_ref_mut(&mut self, uid: u64) -> Option<&mut PluginRef> {
        for t in &mut self.tracks {
            if let Instrument::Plugin(p) = &mut t.instrument {
                if p.uid == uid {
                    return Some(p);
                }
            }
            if let Some(p) = t.inserts.iter_mut().find(|p| p.uid == uid) {
                return Some(p);
            }
        }
        self.master_inserts.iter_mut().find(|p| p.uid == uid)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("serializzazione progetto")
    }

    pub fn from_json(s: &str) -> Result<Project, serde_json::Error> {
        let mut p: Project = serde_json::from_str(s)?;
        p.migrate();
        Ok(p)
    }

    /// Le prime versioni salvavano il Session Player come strumento della traccia: i parametri
    /// passano alle regioni MIDI della traccia, che riceve lo strumento interno corrispondente.
    pub fn migrate_session_players(&mut self) {
        for t in &mut self.tracks {
            let Instrument::SessionPlayer(sp) = &t.instrument else { continue };
            let sp = sp.clone();
            for r in t.regions.iter_mut().filter(|r| r.audio.is_none() && r.session_player.is_none()) {
                r.session_player = Some(sp.clone());
            }
            t.instrument = match sp.kind {
                SessionPlayerKind::Drummer => Instrument::Drums(DrumParams::default()),
                _ => Instrument::Synth(SynthParams::default()),
            };
        }
    }

    /// Aggiorna i progetti salvati con versioni precedenti.
    pub fn migrate(&mut self) {
        if self.format < 1 {
            // Prima della 0.13 il conteggio era solo un numero di battute (0 = spento).
            self.count_in_on = self.count_in_bars > 0;
            self.settings.recording.count_in = crate::recording::CountIn::Bars(self.count_in_bars.clamp(1, 6) as u8);
        }
        self.format = FORMAT;
        self.migrate_takes();
        self.migrate_session_players();
        // Flex per traccia (0.14): le tracce con modifiche Flex le mantengono attive.
        for t in &mut self.tracks {
            let flexed = t.regions.iter().flat_map(|r| r.clips()).find(|c| !c.flex_markers.is_empty() || c.flex_notes.iter().any(|n| !n.is_neutral()) || c.pitch_correction > 1e-3).map(|c| c.flex_mode);
            if let (Instrument::Audio(ap), Some(m)) = (&mut t.instrument, flexed) {
                if !ap.flex {
                    ap.flex = true;
                    ap.flex_mode = m;
                }
            }
        }
        for t in &mut self.tracks {
            let alts = t.alternatives.iter_mut().flat_map(|a| a.regions.iter_mut());
            for r in t.regions.iter_mut().chain(alts) {
                if r.loop_end > 0 {
                    if r.loop_len == 0 && r.loop_end > r.end() {
                        r.loop_len = r.loop_end - r.start;
                    }
                    r.loop_end = 0;
                }
            }
        }
    }

    /// Progetto dimostrativo usato all'avvio.
    pub fn demo() -> Project {
        let mut p = Project { name: "Demo".into(), ..Default::default() };
        let bar = p.ticks_per_bar();

        // Batteria: cassa sui 1 e 3, rullante su 2 e 4, charleston in ottavi.
        let d = p.add_track(InstrumentKind::Drums);
        p.track_mut(d).unwrap().name = tx("Batteria", "Drums").into();
        let rid = p.alloc_id();
        let mut notes = Vec::new();
        for b in 0..4u64 {
            let base = b * bar;
            for beat in 0..4u64 {
                let t = base + beat * PPQ;
                if beat % 2 == 0 {
                    notes.push(Note { pitch: drum::KICK, start: t, length: PPQ / 4, velocity: 110, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
                } else {
                    notes.push(Note { pitch: drum::SNARE, start: t, length: PPQ / 4, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
                }
                for e in 0..2u64 {
                    notes.push(Note { pitch: drum::HAT_CLOSED, start: t + e * PPQ / 2, length: PPQ / 8, velocity: if e == 0 { 90 } else { 65 }, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
                }
            }
        }
        p.track_mut(d).unwrap().regions.push(Region::new(rid, "Groove", 0, 4 * bar, notes));

        // Basso/synth: progressione Am - F - C - G.
        let s = p.add_track(InstrumentKind::Synth);
        let rid = p.alloc_id();
        let roots = [57u8, 53, 48, 55];
        let mut notes = Vec::new();
        for (b, &root) in roots.iter().enumerate() {
            let base = b as u64 * bar;
            for (i, iv) in [0u8, 7, 12, 7].iter().enumerate() {
                notes.push(Note { pitch: root - 12 + iv, start: base + i as u64 * PPQ, length: PPQ * 3 / 4, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
            }
        }
        let t = p.track_mut(s).unwrap();
        t.name = tx("Basso", "Bass").into();
        t.volume_db = -4.0;
        t.regions.push(Region::new(rid, tx("Linea di basso", "Bass Line"), 0, 4 * bar, notes));

        // Pad: accordi tenuti.
        let pad = p.add_track(InstrumentKind::Synth);
        let rid = p.alloc_id();
        let chords: [[u8; 3]; 4] = [[69, 72, 76], [65, 69, 72], [67, 72, 76], [67, 71, 74]];
        let mut notes = Vec::new();
        for (b, ch) in chords.iter().enumerate() {
            for &n in ch {
                notes.push(Note { pitch: n, start: b as u64 * bar, length: bar - PPQ / 8, velocity: 70, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
            }
        }
        let t = p.track_mut(pad).unwrap();
        t.name = "Pad".into();
        t.volume_db = -10.0;
        t.fx.reverb_send = 0.45;
        if let Instrument::Synth(sp) = &mut t.instrument {
            sp.waveform = Waveform::Square;
            sp.attack = 0.25;
            sp.release = 0.6;
            sp.cutoff = 2200.0;
            sp.detune_cents = 12.0;
        }
        t.regions.push(Region::new(rid, tx("Accordi", "Chords"), 0, 4 * bar, notes));
        p
    }
}

pub const TRACK_COLORS: [[u8; 3]; 8] = [[74, 158, 255], [92, 201, 120], [240, 176, 64], [232, 96, 96], [176, 120, 230], [70, 200, 200], [230, 120, 180], [160, 170, 90]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstrumentKind {
    Synth,
    Drums,
    Plugin,
    Audio,
    Aux,
    SessionPlayer,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Track {
    pub id: u64,
    pub name: String,
    pub color: [u8; 3],
    pub instrument: Instrument,
    pub regions: Vec<Region>,
    pub volume_db: f32,
    /// -1 = tutto a sinistra, +1 = tutto a destra.
    pub pan: f32,
    /// Clic destro sul pan ▸ Pan stereo (invece di Bilanciamento): i due canali si posizionano
    /// separatamente attorno a `pan`, larghi `pan_spread` (1 = L e R agli estremi).
    #[serde(default, skip_serializing_if = "is_false")]
    pub pan_stereo: bool,
    #[serde(default = "one_f32", skip_serializing_if = "is_one_f32")]
    pub pan_spread: f32,
    /// Clic destro sul pan ▸ Panning binaurale: parametri del Binaural Panner (None = pan normale).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binaural: Option<crate::binpan::BinPan>,
    pub mute: bool,
    pub solo: bool,
    pub fx: FxSettings,
    /// Effetti plug-in in insert, elaborati in ordine dopo lo strumento.
    #[serde(default)]
    pub inserts: Vec<PluginRef>,
    /// Formato d'ingresso del canale (Mono, Stereo, Left, Right).
    #[serde(default)]
    pub input_format: crate::mix::InputFormat,
    /// Chiave del sidechain esterno: id di un'altra traccia il cui segnale (post insert, pre fader)
    /// pilota i compressori, i gate e gli expander di questa traccia. Nessuna = segnale interno.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidechain_key: Option<u64>,
    /// Esclude la traccia dalla trasposizione globale (le batterie sono sempre escluse).
    #[serde(default)]
    pub no_transpose: bool,
    /// Traccia MIDI esterna: le note vanno a una porta MIDI (sintetizzatore hardware o altro
    /// programma) invece che allo strumento interno.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext_midi: Option<ExtMidi>,
    /// Traccia congelata (Freeze): file audio con il suono di strumento ed effetti.
    #[serde(default)]
    pub frozen: Option<u64>,
    /// Traccia principale di uno stack (cartella o somma).
    #[serde(default)]
    pub stack: Option<StackKind>,
    /// Traccia secondaria di uno stack: id della traccia principale.
    #[serde(default)]
    pub parent: Option<u64>,
    /// Stack chiuso (tracce secondarie nascoste).
    #[serde(default)]
    pub collapsed: bool,
    /// Alternative di traccia: versioni diverse delle regioni (la attiva è in `regions`).
    #[serde(default)]
    pub alternatives: Vec<TrackAlternative>,
    #[serde(default)]
    pub alt_active: usize,
    /// Mandate verso i bus (slot Sends).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sends: Vec<BusSend>,
    /// Slot «Effetti di Sonora» (EQ, dinamica, misura e utility), fino a 8.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sfx: Vec<crate::audiofx::AudioFx>,
    /// Formato di ogni slot di `sfx`: true = Dual mono (due istanze mono su L e R).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sfx_dual: Vec<bool>,
    /// Uscita del canale (Stereo Out o un bus).
    #[serde(default)]
    pub output: Output,
    /// Canale aux: riceve il bus indicato.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aux_input: Option<u8>,
    /// Canale aux alimentato da un'uscita supplementare di un plug-in strumento (multi-output).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin_out: Option<PluginOut>,
    /// Canale presente solo nel mixer (aux, VCA), come in Logic: non compare nell'area delle tracce.
    #[serde(default)]
    pub channel_only: bool,
    /// Fader VCA: non ha audio, controlla volume e mute dei canali assegnati.
    #[serde(default)]
    pub vca: bool,
    /// VCA a cui è assegnato il canale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vca_assign: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub automation: Vec<AutoLane>,
    #[serde(default)]
    pub auto_mode: AutoMode,
    /// Modalità Taglia (Trim) e Relativa del menu della modalità di automazione: la scrittura
    /// sposta la curva esistente invece di sostituirla.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_trim: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_relative: bool,
    /// Corsia di automazione dell'intestazione: false = Traccia, true = Regione.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_region: bool,
    /// Curve di automazione silenziate con il pulsante On/Off del menu Parametro di automazione
    /// dell'intestazione: restano visibili (grigie) ma non vengono lette.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto_muted: Vec<AutoParam>,
    /// Curve secondarie della modalità Relativa (scostamenti che si sommano alla curva primaria
    /// di volume, pan e mandate).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto_rel: Vec<AutoLane>,
    /// Parametro mostrato nella corsia di automazione della traccia.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_show: Option<AutoParam>,
    /// Effetti MIDI prima dello strumento.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub midi_fx: Vec<MidiFx>,
    /// Smart Controls (8 manopole).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub smart: Vec<SmartControl>,
    /// Layout delle Smart Controls.
    #[serde(default)]
    pub smart_layout: crate::mix::SmartLayout,
    /// Layout Smart Controls scelto dal menu (0 = Smart Controls automatici).
    #[serde(default, skip_serializing_if = "is_zero_u8_m")]
    pub smart_style: u8,
    /// Parametri del Track inspector (MIDI, trasposizione, limiti, ritardo…).
    #[serde(default)]
    pub params: TrackParams,
    /// Pulsante On/Off: traccia spenta (le regioni non suonano).
    #[serde(default, skip_serializing_if = "is_false")]
    pub off: bool,
    /// Spenta con Alt+clic: i plug-in restano caricati.
    #[serde(default, skip_serializing_if = "is_false")]
    pub off_keep: bool,
    /// Pulsante Protect: niente modifiche né registrazioni sulla traccia.
    #[serde(default, skip_serializing_if = "is_false")]
    pub protect: bool,
    /// Pulsante Hide: traccia nascosta quando la vista Nascondi è attiva.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Icona della traccia (0 = automatica secondo il tipo).
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub icon: u16,
    /// Traccia che usa il channel strip di un'altra traccia (New Track With Same Channel).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_of: Option<u64>,
    /// Traccia cartella (contiene regioni cartella, senza channel strip).
    #[serde(default, skip_serializing_if = "is_false")]
    pub folder: bool,
    /// Segue il tempo della traccia groove (Match Groove Track).
    #[serde(default, skip_serializing_if = "is_false")]
    pub groove_match: bool,
    /// Note della traccia (Note Pad).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Zoom verticale individuale (1 = come la finestra).
    #[serde(default = "one_f32", skip_serializing_if = "is_one_f32")]
    pub zoom: f32,
    /// Pulsanti R e I delle tracce strumento (le tracce audio li hanno nei parametri audio).
    #[serde(default, skip_serializing_if = "is_false")]
    pub rec_armed: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub input_monitor: bool,
    /// Articulation Set della traccia.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub articulation: Option<crate::artic::ArticulationSet>,
    /// Surround Panner / 3D Object Panner.
    #[serde(default, skip_serializing_if = "is_default_surround")]
    pub surround: crate::surround::TrackSurround,
}

fn is_default_surround(s: &crate::surround::TrackSurround) -> bool {
    *s == crate::surround::TrackSurround::default()
}

fn is_true(b: &bool) -> bool {
    *b
}

fn master_fx_off() -> FxSettings {
    FxSettings { eq_on: false, comp_enabled: false, reverb_send: 0.0, ..FxSettings::default() }
}

fn yes() -> bool {
    true
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero_u16(v: &u16) -> bool {
    *v == 0
}

fn is_one_f32(v: &f32) -> bool {
    (*v - 1.0).abs() < 1e-6
}

/// Ingresso MIDI della traccia (Track inspector → MIDI Input).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum MidiInputSel {
    /// Qualsiasi porta (predefinito).
    #[default]
    All,
    Off,
    /// Tastiera musicale del computer.
    MusicalTyping,
    /// Una sola porta, per nome.
    Port(String),
}

/// Freeze Mode del Track inspector.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum FreezeMode {
    /// Solo la sorgente (strumento o regioni), senza effetti.
    SourceOnly,
    /// Sorgente ed effetti (prima del fader).
    #[default]
    PreFader,
}

/// Parametri della traccia nel Track inspector di Logic.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TrackParams {
    pub midi_in: MidiInputSel,
    /// Canale MIDI di ingresso (0 = tutti, 1–16).
    pub midi_in_channel: u8,
    /// Canale MIDI di uscita verso lo strumento (1–16, 0 = All: canale 1).
    pub midi_out_channel: u8,
    /// Trasposizione in ottave.
    pub transpose_oct: i8,
    pub velocity_offset: i8,
    pub key_lo: u8,
    pub key_hi: u8,
    pub vel_lo: u8,
    pub vel_hi: u8,
    /// Ritardo in tick (può essere negativo: anticipo).
    pub delay_ticks: i32,
    /// Ritardo in millisecondi.
    pub delay_ms: f32,
    /// Quale dei due ritardi è attivo.
    pub delay_in_ms: bool,
    /// No Reset: nessun messaggio di reset allo strumento.
    pub no_reset: bool,
    pub freeze_mode: FreezeMode,
    /// Ingresso MIDI interno: la traccia suona anche le note della traccia indicata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub internal_in: Option<u64>,
    /// Tipo di regione di default: regione motivo invece di regione MIDI.
    pub default_pattern: bool,
    /// Stile pentagramma (0 = Automatico; la partitura arriva con una fase successiva).
    pub staff_style: u8,
    /// Riferimento Q (tracce audio): la traccia fa da riferimento per la quantizzazione Flex
    /// del gruppo.
    pub q_reference: bool,
}

impl Default for TrackParams {
    fn default() -> Self {
        TrackParams {
            midi_in: MidiInputSel::All,
            midi_in_channel: 0,
            // "Tutto", come in Logic (le note vanno sul canale 1).
            midi_out_channel: 0,
            transpose_oct: 0,
            velocity_offset: 0,
            key_lo: 0,
            key_hi: 127,
            vel_lo: 1,
            vel_hi: 127,
            delay_ticks: 0,
            delay_ms: 0.0,
            delay_in_ms: false,
            no_reset: false,
            freeze_mode: FreezeMode::PreFader,
            internal_in: None,
            default_pattern: false,
            staff_style: 0,
            q_reference: true,
        }
    }
}

impl TrackParams {
    /// La nota passa i filtri Key Limit e Velocity Limit?
    pub fn accepts(&self, pitch: u8, velocity: u8) -> bool {
        pitch >= self.key_lo && pitch <= self.key_hi && velocity >= self.vel_lo && velocity <= self.vel_hi
    }

    /// Canale di uscita 0–15.
    pub fn out_channel(&self) -> u8 {
        self.midi_out_channel.clamp(1, 16) - 1
    }

    /// Ritardo in tick al tempo indicato (bpm).
    pub fn delay_at(&self, bpm: f64) -> i64 {
        if self.delay_in_ms { (self.delay_ms as f64 / 1000.0 * bpm / 60.0 * PPQ as f64).round() as i64 } else { self.delay_ticks as i64 }
    }

    /// Ingresso dalla porta `port` sul canale `ch` (0–15) accettato?
    pub fn accepts_input(&self, port: Option<&str>, ch: u8) -> bool {
        let port_ok = match &self.midi_in {
            MidiInputSel::All => true,
            MidiInputSel::Off => false,
            MidiInputSel::MusicalTyping => port.is_none(),
            MidiInputSel::Port(p) => port == Some(p.as_str()),
        };
        port_ok && (self.midi_in_channel == 0 || self.midi_in_channel == ch + 1)
    }
}

/// Tipo di stack di tracce.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum StackKind {
    /// Stack cartella: la traccia principale controlla volume, mute e solo delle secondarie.
    Folder,
    /// Stack di somma: le secondarie vengono mixate nella principale, che ha i suoi effetti.
    Summing,
}

/// Una versione alternativa delle regioni di una traccia.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TrackAlternative {
    pub name: String,
    #[serde(default)]
    pub regions: Vec<Region>,
}

impl Track {
    /// Lo slot `k` degli Effetti di Sonora è in formato Dual mono?
    pub fn sfx_is_dual(&self, k: usize) -> bool {
        self.sfx_dual.get(k).copied().unwrap_or(false)
    }
    /// Imposta il formato dello slot `k` (Stereo o Dual mono).
    pub fn set_sfx_dual(&mut self, k: usize, on: bool) {
        if self.sfx_dual.len() <= k {
            self.sfx_dual.resize(k + 1, false);
        }
        self.sfx_dual[k] = on;
        while self.sfx_dual.last() == Some(&false) {
            self.sfx_dual.pop();
        }
    }
    /// Toglie lo slot `k` (effetto e formato insieme).
    pub fn remove_sfx(&mut self, k: usize) {
        if k < self.sfx.len() {
            self.sfx.remove(k);
        }
        if k < self.sfx_dual.len() {
            self.sfx_dual.remove(k);
        }
    }
    /// Tiene solo gli slot per cui `keep` è vero (effetto e formato insieme).
    pub fn retain_sfx(&mut self, keep: impl Fn(&crate::audiofx::AudioFx) -> bool) {
        let flags: Vec<bool> = (0..self.sfx.len()).map(|k| self.sfx_is_dual(k)).collect();
        let (mut fx, mut du) = (Vec::new(), Vec::new());
        for (f, d) in std::mem::take(&mut self.sfx).into_iter().zip(flags) {
            if keep(&f) {
                fx.push(f);
                du.push(d);
            }
        }
        self.sfx = fx;
        self.sfx_dual = du;
        while self.sfx_dual.last() == Some(&false) {
            self.sfx_dual.pop();
        }
    }

    pub fn kind(&self) -> InstrumentKind {
        match self.instrument {
            Instrument::Synth(_) => InstrumentKind::Synth,
            Instrument::Drums(_) => InstrumentKind::Drums,
            Instrument::Plugin(_) => InstrumentKind::Plugin,
            Instrument::Audio(_) => InstrumentKind::Audio,
            Instrument::Aux => InstrumentKind::Aux,
            Instrument::SessionPlayer(_) => InstrumentKind::SessionPlayer,
        }
    }

    pub fn is_audio(&self) -> bool {
        matches!(self.instrument, Instrument::Audio(_))
    }

    /// La trasposizione globale si applica a questa traccia?
    pub fn lane(&self, p: AutoParam) -> Option<&AutoLane> {
        self.automation.iter().find(|l| l.param == p)
    }

    pub fn lane_mut(&mut self, p: AutoParam) -> &mut AutoLane {
        if let Some(i) = self.automation.iter().position(|l| l.param == p) {
            return &mut self.automation[i];
        }
        self.automation.push(AutoLane { param: p, points: Vec::new() });
        self.automation.last_mut().unwrap()
    }

    /// Valore dell'automazione al tick indicato, se la traccia la sta leggendo.
    pub fn auto_at(&self, p: AutoParam, tick: f64) -> Option<f32> {
        if !self.auto_mode.reads() || self.auto_muted.contains(&p) {
            return None;
        }
        // Automazione di regione: dentro una regione che ha una corsia per il parametro vale
        // quella (tick relativi all'inizio della regione), come in Logic.
        if let Some((r, l)) = self.regions.iter().filter(|r| !r.muted && tick >= r.start as f64 && tick < (r.start + r.length) as f64).find_map(|r| r.automation.iter().find(|l| l.param == p && !l.points.is_empty()).map(|l| (r, l))) {
            return l.value_at(tick - r.start as f64);
        }
        let v = self.lane(p)?.value_at(tick)?;
        // Relativa: la curva secondaria si somma alla primaria.
        let off = self.auto_rel.iter().find(|l| l.param == p).and_then(|l| l.value_at(tick)).unwrap_or(0.0);
        Some(v + off)
    }

    /// Parametri con automazione sulla traccia o in una sua regione.
    pub fn auto_params(&self) -> Vec<AutoParam> {
        let mut v: Vec<AutoParam> = self.automation.iter().map(|l| l.param).collect();
        for r in &self.regions {
            for l in &r.automation {
                if !v.contains(&l.param) {
                    v.push(l.param);
                }
            }
        }
        v
    }

    /// Sposta l'automazione della traccia compresa nella regione `rid` dentro la regione
    /// (Mix > Converti automazione > Sposta dati della traccia attuale sulla regione).
    pub fn move_track_automation_to_region(&mut self, rid: u64) -> bool {
        let Some(ri) = self.regions.iter().position(|r| r.id == rid) else { return false };
        let (start, end) = (self.regions[ri].start, self.regions[ri].start + self.regions[ri].length);
        let mut moved = false;
        for lane in &mut self.automation {
            // Valore ai bordi, così la curva dentro la regione resta identica.
            let v0 = lane.value_at(start as f64);
            let v1 = lane.value_at(end.saturating_sub(1) as f64);
            let inside: Vec<crate::mix::AutoPoint> = lane.points.iter().filter(|p| p.tick >= start && p.tick < end).cloned().collect();
            if inside.is_empty() && v0.is_none() {
                continue;
            }
            let mut pts: Vec<crate::mix::AutoPoint> = Vec::new();
            if let Some(v) = v0 {
                if inside.first().is_none_or(|p| p.tick != start) {
                    pts.push(crate::mix::AutoPoint { tick: 0, value: v, curve: 0.0, step: false });
                }
            }
            pts.extend(inside.iter().map(|p| crate::mix::AutoPoint { tick: p.tick - start, ..p.clone() }));
            if let Some(v) = v1 {
                if pts.last().is_none_or(|p| p.tick + start + 1 < end) {
                    pts.push(crate::mix::AutoPoint { tick: end - start - 1, value: v, curve: 0.0, step: false });
                }
            }
            lane.points.retain(|p| p.tick < start || p.tick >= end);
            let r = &mut self.regions[ri];
            r.automation.retain(|l| l.param != lane.param);
            r.automation.push(crate::mix::AutoLane { param: lane.param, points: pts });
            moved = true;
        }
        moved
    }

    /// Riporta sulla traccia l'automazione della regione `rid`
    /// (Mix > Converti automazione > Sposta dati della regione attuale sulla traccia).
    pub fn move_region_automation_to_track(&mut self, rid: u64) -> bool {
        let Some(ri) = self.regions.iter().position(|r| r.id == rid) else { return false };
        let start = self.regions[ri].start;
        let end = start + self.regions[ri].length;
        let lanes = std::mem::take(&mut self.regions[ri].automation);
        let moved = !lanes.is_empty();
        for rl in lanes {
            let lane = match self.automation.iter_mut().position(|l| l.param == rl.param) {
                Some(k) => &mut self.automation[k],
                None => {
                    self.automation.push(crate::mix::AutoLane { param: rl.param, points: Vec::new() });
                    self.automation.last_mut().unwrap()
                }
            };
            lane.points.retain(|p| p.tick < start || p.tick >= end);
            lane.points.extend(rl.points.iter().map(|p| crate::mix::AutoPoint { tick: p.tick + start, ..p.clone() }));
            lane.points.sort_by_key(|p| p.tick);
        }
        moved
    }

    /// Valore statico (fader, manopola) di un parametro del canale.
    pub fn param_value(&self, p: AutoParam) -> Option<f32> {
        match p {
            AutoParam::Volume => Some(self.volume_db),
            AutoParam::Pan => Some(self.pan),
            AutoParam::Mute => Some(self.mute as u8 as f32),
            AutoParam::Send(b) => self.sends.iter().find(|s| s.bus == b).map(|s| s.level_db),
            AutoParam::Builtin(i) => crate::mix::get_builtin(&self.instrument, i),
            AutoParam::Fx(i) => crate::mix::get_fx(&self.fx, i),
            AutoParam::Sfx { slot, param } => self.sfx.get(slot as usize).and_then(|f| f.get_param(param)),
            AutoParam::Spatial(i) => Some(self.surround.get(i)),
            AutoParam::Plugin { .. } => None,
        }
    }

    pub fn set_param_value(&mut self, p: AutoParam, v: f32) {
        match p {
            AutoParam::Volume => self.volume_db = v,
            AutoParam::Pan => self.pan = v,
            AutoParam::Mute => self.mute = v > 0.5,
            AutoParam::Send(b) => {
                if let Some(s) = self.sends.iter_mut().find(|s| s.bus == b) {
                    s.level_db = v;
                }
            }
            AutoParam::Builtin(i) => crate::mix::set_builtin(&mut self.instrument, i, v),
            AutoParam::Fx(i) => crate::mix::set_fx(&mut self.fx, i, v),
            AutoParam::Sfx { slot, param } => {
                if let Some(f) = self.sfx.get_mut(slot as usize) {
                    f.set_param(param, v);
                }
            }
            AutoParam::Spatial(i) => self.surround.set(i, v),
            AutoParam::Plugin { .. } => {}
        }
    }

    /// Canale aux (riceve un bus o un'uscita di un plug-in).
    pub fn is_aux_channel(&self) -> bool {
        self.aux_input.is_some() || self.plugin_out.is_some()
    }

    /// Parametri del Session Player della traccia: quelli dell'ultima regione Session Player.
    pub fn session_player(&self) -> Option<&SessionPlayerParams> {
        if let Instrument::SessionPlayer(sp) = &self.instrument {
            return Some(sp);
        }
        self.regions.iter().filter_map(|r| r.session_player.as_ref().map(|sp| (r.start, sp))).max_by_key(|(s, _)| *s).map(|(_, sp)| sp)
    }

    /// Parametri del Session Player attivi in `tick` (regione che lo contiene).
    pub fn session_player_at(&self, tick: u64) -> Option<&SessionPlayerParams> {
        self.regions.iter().find(|r| r.start <= tick && tick < r.start + r.length).and_then(|r| r.session_player.as_ref()).or_else(|| self.session_player())
    }

    pub fn follows_transpose(&self) -> bool {
        !self.no_transpose && !matches!(self.instrument, Instrument::Drums(_) | Instrument::Audio(_) | Instrument::Aux)
    }

    /// Una traccia suona se non è in mute e, quando esiste un solo, è in solo.
    pub fn audible(&self, any_solo: bool) -> bool {
        !self.mute && (!any_solo || self.solo)
    }
}

// ───────────────────────────────── Session Player ─────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionPlayerKind {
    Drummer,
    BassPlayer,
    KeyboardPlayer,
}

impl Default for SessionPlayerKind {
    fn default() -> Self { Self::Drummer }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrummerType { Acoustic, Electronic, Percussion }
impl Default for DrummerType { fn default() -> Self { Self::Acoustic } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BassType { Electric, Acoustic, Synth }
impl Default for BassType { fn default() -> Self { Self::Electric } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyboardType { Piano, Synth }
impl Default for KeyboardType { fn default() -> Self { Self::Piano } }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SessionPlayerParams {
    pub kind: SessionPlayerKind,
    pub genre: String,
    pub style: String,
    pub preset: String,
    #[serde(default)]
    pub drummer_type: DrummerType,
    #[serde(default)]
    pub bass_type: BassType,
    #[serde(default)]
    pub keyboard_type: KeyboardType,
    /// Asse X del pad: 0.0 = semplice, 1.0 = complesso.
    pub complexity: f32,
    /// Asse Y del pad: 0.0 = piano, 1.0 = forte.
    pub loudness: f32,
    /// Frequenza dei fill (0.0–1.0).
    pub fills: f32,
    /// Swing (0.0 = dritto, 1.0 = massimo shuffle).
    pub swing: f32,
    /// Pezzi del kit attivi (Drummer) o pattern attivi (Bass/Keyboard).
    /// Chiave = nome del pezzo ("Kick", "Snare", "HiHat", "Tom1"… o "Root", "Fifth"…),
    /// valore = attivo.
    #[serde(default)]
    pub pieces: Vec<(String, bool)>,
    /// Segui gli accordi del progetto.
    #[serde(default = "yes")]
    pub follow_chords: bool,
    /// Segui il ritmo della traccia drummer di riferimento.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_track: Option<u64>,
    /// Seed casuale per la rigenerazione (cambio = nuovo pattern).
    #[serde(default)]
    pub seed: u64,
    /// Parametri delle schede Principale, Dettagli e Manuale dell'editor.
    #[serde(default)]
    pub d: SpDetails,
    /// Mappatura delle note per i kit di batteria VST: coppie (nota General MIDI, nota del kit).
    /// Vuota = General MIDI. Si applica alle sole regioni Drummer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drum_map: Vec<(u8, u8)>,
}

/// Parametri di dettaglio del Session Player (schede Principale, Dettagli, Manuale).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SpDetails {
    pub fill_complexity: f32,
    pub fill_lock: bool,
    pub swing_lock: bool,
    /// Swing sui sedicesimi (altrimenti sugli ottavi).
    pub swing_16: bool,
    /// Variante del pattern dei piatti e di cassa/rullante (Drummer) o del ritmo (Bass, Keyboard).
    /// Ritmo (`tempo_mode`): 0 Normale, 1 Metà, 2 Doppio, 3 Automatico.
    pub cym_pattern: u8,
    pub kick_pattern: u8,
    /// Segui il ritmo degli accordi (attacchi sui cambi di accordo).
    pub follow_chords_rhythm: bool,
    /// Piatti attivi: charleston, ride, crash.
    pub cymbals: [bool; 3],
    // Drummer
    pub ghost: f32,
    /// 0 Automatico, 1 Centro, 2 Rimshot, 3 Cross stick.
    pub snare: u8,
    /// 0 Non attivo, 1 Shaker, 2 Tamburello, 3 Battimani, 4 Campanaccio.
    pub percussion: u8,
    /// 0 Chiuso, 1 Semichiuso, 2 Aperto, 3 Ride.
    pub hihat: u8,
    // Comuni
    /// −1 Tira … +1 Spingi.
    pub feel: f32,
    pub dynamics: f32,
    pub humanize: f32,
    /// 0 Standard, 1 Metà, 2 Doppio.
    pub tempo_mode: u8,
    // Bass
    /// 0 Solo fondamentale, 1 Fondamentale e quinta, 2 Note dell'accordo, 3 Melodica.
    pub melody: u8,
    /// 0 Nessuna, 1 Alcune, 2 Molte.
    pub octaves: u8,
    /// 0 Breve, 1 Intermedio, 2 Lungo.
    pub phrasing: u8,
    pub lowest_note: u8,
    pub dead_notes: f32,
    pub slides: f32,
    pub pickup_hits: bool,
    pub dynamic_mute: bool,
    pub align_root: bool,
    pub double_stops: u8,
    pub mute_offset: u8,
    // Keyboard
    pub left_hand: bool,
    pub right_hand: bool,
    /// 0 Solo fondamentale, 1 Fondamentale e quinta, 2 Fondamentale e ottava,
    /// 3 Fondamentale, quinta e ottava, 4 Spezzato (solo Accordi ritmici).
    pub lh_voicing: u8,
    /// 0 Solo sostenuto, 1 Semplice, 2 Moderato, 3 Complesso, 4 Segui mano destra,
    /// 5 Quarti costanti, 6 Ottavi costanti.
    pub lh_style: u8,
    /// 0 Accordo completo, 1 2 voci, 2 2 voci (intervallo fisso), 3 2 voci (nota comune),
    /// 4 3 voci (nota comune), 5 Accordo completo (rivolto fisso), 6 4+ voci, 7 4+ voci (rivolto
    /// fisso); solo Synth: 8 1 voce, 9 3 voci larghe, 10 Sovrapposto, 11 Sovrapposto (rivolto
    /// fisso), 12–14 Forma 1–3, 15 Solo fondamentale, 16 Fondamentale e quinta, 17 Fondamentale,
    /// quinta e ottava.
    pub rh_voicing: u8,
    /// 0 Basso, 1 Intermedio, 2 Alto.
    pub rh_movement: u8,
    pub grace_notes: f32,
    /// Motivo manuale: righe × 16 step (vuoto = motivo generato).
    pub manual: Vec<Vec<bool>>,
    /// Scheda Manuale: pezzi del kit silenziati (pulsante a inizio riga, manuale p. 431).
    pub manual_muted: Vec<bool>,
    /// Scheda Manuale: pagina mostrata quando il motivo è più lungo di 16 step.
    pub manual_page: u8,
    /// Scheda Manuale: lunghezza del motivo in step (menu Lunghezza, manuale p. 431).
    pub manual_len: u16,
    /// Impostazioni dei singoli stili (Dettagli, LFO, Slide, Inviluppo, XY pad…).
    pub x: SpExtra,
}

/// Impostazioni del Session Player legate allo stile (manuale pp. 413–429). Valori 0…1 salvo
/// dove indicato; i menu sono indici nell'ordine del manuale.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SpExtra {
    // --- Drummer
    /// Pop Brush / Roots Brush: interruttore Brush Sweep (Roots) o Brush Taps (Pop).
    pub brush: bool,
    /// Menu Tom: 0 Automatico, 1 Tom alti, 2 Tom bassi, 3 Tutti i tom.
    pub toms: u8,
    /// Menu Piatti: 0 Automatico, 1 Crash, 2 Ride, 3 Crash e ride, 4 China.
    pub cymbal_sound: u8,
    /// Drummer elettronico: gamma di complessità dei pezzi (cassa, rullante, charleston, percussioni).
    pub el_pieces: [f32; 4],
    /// Variazione della frase (Drummer elettronico e Pad modulato).
    pub phrase_var: f32,
    // --- Bass Player
    pub buzz_trills: f32,
    pub laid_back: f32,
    pub blue_notes: f32,
    pub slaps: bool,
    /// Modalità slide: 0 Pitch bend, 1 Studio Bass, 2 Sovrapposizione; 255 = default del tipo.
    pub slide_mode: u8,
    /// XY pad dei Synth Bass: x = note oltre la fondamentale, y = salti d'ottava.
    pub xy: (f32, f32),
    /// Estensione delle note dei Synth Bass (nota più bassa e più alta).
    pub range: (u8, u8),
    /// Lunghezza della frase: 0 1/2 battuta, 1 1 battuta, 2 2 battute, 3 4 battute, 4 Accordi.
    pub phrase_len: u8,
    pub var_rhythm: f32,
    pub var_octave: f32,
    pub var_melody: f32,
    pub repeats: f32,
    pub triplets: f32,
    pub pump_amount: f32,
    pub pump_shape: f32,
    // Slide (Synth Bass)
    pub sl_amount: f32,
    pub sl_time: f32,
    pub sl_auto: bool,
    pub sl_legato: f32,
    /// Inizio: 0 Prima della nota, 1 Sulla nota, 2 Fine della nota precedente.
    pub sl_start: u8,
    /// Curva −1…1.
    pub sl_curve: f32,
    pub sl_scurve: bool,
    /// Modo MIDI Mono: 0 Non attivo, 1 Attivo (canale base 1), 2 Attivo (canale base 16).
    pub mono_mode: u8,
    pub pb_range: u8,
    // Sequenced Bass
    /// Aggiungi note: 0 Non attivo, 1 Ottavi, 2 Sedicesimi.
    pub add_notes: u8,
    pub acc_velocity: f32,
    pub acc_length: f32,
    pub acc_cc: f32,
    pub acc_cc_target: u8,
    /// Risposta agli accordi: 0 Tutte, 1 Sposta note basse, 2 Sposta prima nota dell'accordo,
    /// 3 Sposta a inizio frase, 4 Nessuna.
    pub chord_response: u8,
    // --- LFO (stili Synth tranne Pad semplice)
    pub lfo_amount: f32,
    /// 0 Triangolo, 1 Sinusoide, 2 Quadra, 3 Casuale.
    pub lfo_wave: u8,
    pub lfo_phase: f32,
    /// Simmetria −1…1.
    pub lfo_sym: f32,
    /// Curva −1…1.
    pub lfo_curve: f32,
    pub lfo_scurve: bool,
    /// Offset −1…1.
    pub lfo_offset: f32,
    pub lfo_rate: f32,
    /// Sincronizzazione: 0 Regione, 1 Accordo, 2 Battiti, 3 Libero, 4 Casuale.
    pub lfo_sync: u8,
    pub lfo_to_vel: f32,
    pub lfo_to_len: f32,
    pub lfo_cc: u8,
    // --- Keyboard Player
    /// Posizioni delle mani (nota centrale di ciascuna mano).
    pub lh_pos: u8,
    pub rh_pos: u8,
    /// Fraseggio (Accordi di blocco, Accordi ritmici): 0 Staccato, 1 Lunghe e brevi, 2 Lunghe col pedale.
    pub k_phrasing: u8,
    pub steady_8ths: bool,
    /// Modo arpeggio: 0 Su, 1 Giù, 2 Su e giù, 3 Su con accordi, 4 Giù con accordi.
    pub arp_mode: u8,
    /// Lega le note: 0 Non attivo, 1 Note comuni, 2 Note comuni e voce superiore.
    pub tie_notes: u8,
    /// Inizio nota −1…1 e lunghezza delle note.
    pub note_start: f32,
    pub note_length: f32,
    /// Strum −1…1 (positivo dal basso verso l'alto).
    pub strum: f32,
    pub k_velocity: f32,
    pub k_rhythm_var: f32,
    pub k_fills_var: f32,
    // Inviluppo (Pad modulato)
    pub env_attack: f32,
    pub env_hold: f32,
    pub env_decay: f32,
    pub env_acurve: f32,
    pub env_dcurve: f32,
    pub env_shift: f32,
    /// Allinea: 0 Inizio sullo step, 1 Picco sullo step.
    pub env_align: u8,
    pub env_invert: bool,
    /// Lunghezza: 0 Relativa, 1 Assoluta scalata, 2 Assoluta tagliata, 3 Assoluta / AD fisso.
    pub env_len_mode: u8,
    pub env_cc: u8,
    pub env_offset: f32,
}

impl Default for SpExtra {
    fn default() -> Self {
        SpExtra {
            brush: false,
            toms: 0,
            cymbal_sound: 0,
            el_pieces: [0.5; 4],
            phrase_var: 0.3,
            buzz_trills: 0.0,
            laid_back: 0.0,
            blue_notes: 0.0,
            slaps: false,
            slide_mode: 255,
            xy: (0.3, 0.3),
            range: (28, 52),
            phrase_len: 1,
            var_rhythm: 0.2,
            var_octave: 0.2,
            var_melody: 0.2,
            repeats: 0.0,
            triplets: 0.0,
            pump_amount: 0.6,
            pump_shape: 0.5,
            sl_amount: 0.3,
            sl_time: 0.3,
            sl_auto: false,
            sl_legato: 0.5,
            sl_start: 0,
            sl_curve: 0.0,
            sl_scurve: false,
            mono_mode: 0,
            pb_range: 12,
            add_notes: 0,
            acc_velocity: 0.5,
            acc_length: 0.3,
            acc_cc: 0.0,
            acc_cc_target: 74,
            chord_response: 0,
            lfo_amount: 0.0,
            lfo_wave: 0,
            lfo_phase: 0.0,
            lfo_sym: 0.0,
            lfo_curve: 0.0,
            lfo_scurve: false,
            lfo_offset: 0.0,
            lfo_rate: 0.5,
            lfo_sync: 2,
            lfo_to_vel: 0.0,
            lfo_to_len: 0.0,
            lfo_cc: 74,
            lh_pos: 43,
            rh_pos: 67,
            k_phrasing: 1,
            steady_8ths: false,
            arp_mode: 0,
            tie_notes: 0,
            note_start: 0.0,
            note_length: 0.8,
            strum: 0.0,
            k_velocity: 0.7,
            k_rhythm_var: 0.2,
            k_fills_var: 0.2,
            env_attack: 0.2,
            env_hold: 0.3,
            env_decay: 0.4,
            env_acurve: 0.0,
            env_dcurve: 0.0,
            env_shift: 0.0,
            env_align: 0,
            env_invert: false,
            env_len_mode: 0,
            env_cc: 11,
            env_offset: 0.0,
        }
    }
}

impl SpExtra {
    /// Modalità slide effettiva: Pitch bend per i Synth Bass, Studio Bass per gli altri.
    pub fn slide_mode_for(&self, synth: bool) -> u8 {
        if self.slide_mode <= 2 { self.slide_mode } else if synth { 0 } else { 1 }
    }
}

impl Default for SpDetails {
    fn default() -> Self {
        SpDetails {
            fill_complexity: 0.5,
            fill_lock: false,
            swing_lock: false,
            swing_16: false,
            cym_pattern: 2,
            kick_pattern: 5,
            follow_chords_rhythm: true,
            cymbals: [true, false, false],
            ghost: 0.3,
            snare: 0,
            percussion: 0,
            hihat: 1,
            feel: 0.0,
            dynamics: 0.5,
            humanize: 0.3,
            tempo_mode: 0,
            melody: 0,
            octaves: 0,
            phrasing: 1,
            lowest_note: 28,
            dead_notes: 0.2,
            slides: 0.2,
            pickup_hits: false,
            dynamic_mute: true,
            align_root: true,
            double_stops: 0,
            mute_offset: 0,
            left_hand: true,
            right_hand: true,
            lh_voicing: 0,
            lh_style: 1,
            rh_voicing: 0,
            rh_movement: 1,
            grace_notes: 0.2,
            manual: Vec::new(),
            manual_muted: Vec::new(),
            manual_page: 0,
            manual_len: 16,
            x: SpExtra::default(),
        }
    }
}

impl Default for SessionPlayerParams {
    fn default() -> Self {
        Self {
            kind: SessionPlayerKind::Drummer,
            genre: "Rock".into(),
            style: "Pop Rock".into(),
            preset: "Backbeat".into(),
            drummer_type: DrummerType::default(),
            bass_type: BassType::default(),
            keyboard_type: KeyboardType::default(),
            complexity: 0.5,
            loudness: 0.5,
            fills: 0.3,
            swing: 0.0,
            pieces: vec![
                ("Kick".into(), true),
                ("Snare".into(), true),
                ("HiHat".into(), true),
                ("Ride".into(), false),
                ("Tom1".into(), false),
                ("Tom2".into(), false),
                ("Crash".into(), false),
            ],
            follow_chords: true,
            follow_track: None,
            seed: 0,
            d: SpDetails::default(),
            drum_map: Vec::new(),
        }
    }
}

/// Pezzi di batteria che il Drummer può suonare: nota General MIDI, nome italiano, nome inglese.
/// Servono all'editor per la mappatura dei kit VST (`SessionPlayerParams::drum_map`).
pub const DRUM_PIECES: [(u8, &str, &str); 17] = [
    (36, "Cassa", "Kick"),
    (37, "Cross stick", "Cross Stick"),
    (38, "Rullante", "Snare"),
    (39, "Battimani", "Clap"),
    (40, "Rimshot", "Rimshot"),
    (42, "Charleston chiuso", "Hi-Hat Closed"),
    (43, "Tom 4", "Tom 4"),
    (45, "Tom 3", "Tom 3"),
    (46, "Charleston aperto", "Hi-Hat Open"),
    (47, "Tom 2", "Tom 2"),
    (48, "Tom 1", "Tom 1"),
    (49, "Crash", "Crash"),
    (50, "Tom acuto", "High Tom"),
    (51, "Ride", "Ride"),
    (54, "Tamburello", "Tambourine"),
    (56, "Campanaccio", "Cowbell"),
    (70, "Shaker", "Shaker"),
];

impl SessionPlayerParams {
    /// Nota di destinazione per una nota General MIDI secondo la mappatura del kit VST.
    pub fn map_drum(&self, pitch: u8) -> u8 {
        self.drum_map
            .iter()
            .find(|(from, _)| *from == pitch)
            .map(|(_, to)| *to)
            .unwrap_or(pitch)
    }

    /// Nota di destinazione per un pezzo (`DRUM_PIECES`), oppure la nota General MIDI.
    pub fn drum_target(&self, gm: u8) -> u8 {
        self.map_drum(gm)
    }

    /// Imposta la nota di destinazione di un pezzo General MIDI (rimuove la voce se torna uguale).
    pub fn set_drum_target(&mut self, gm: u8, to: u8) {
        let to = to.min(127);
        match self.drum_map.iter_mut().find(|(from, _)| *from == gm) {
            Some(e) => e.1 = to,
            None => self.drum_map.push((gm, to)),
        }
        self.drum_map.retain(|(from, to)| *from != *to);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Instrument {
    Synth(SynthParams),
    Drums(DrumParams),
    Plugin(PluginRef),
    /// Traccia audio (nessuno strumento: riproduce regioni audio e registra dall'ingresso).
    Audio(AudioTrackParams),
    /// Canale aux senza strumento (traccia principale di uno stack).
    Aux,
    /// Session Player: musicista virtuale (batteria, basso, tastiere).
    SessionPlayer(SessionPlayerParams),
}

/// Destinazione e parametri di una traccia MIDI esterna (Inspector della traccia di Logic:
/// Porta, Canale, Programma con banco, Volume, Pan).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ExtMidi {
    /// Nome della porta di uscita ("" = nessuna).
    pub port: String,
    /// Canale 1–16 (0 = "Tutti": si mantiene il canale degli eventi).
    pub channel: u8,
    /// Programma 0–127 e banco (CC 0/32), inviati all'avvio e quando cambiano.
    #[serde(default)]
    pub program: Option<u8>,
    #[serde(default)]
    pub bank: Option<u16>,
    /// Volume (CC 7) e pan (CC 10, 64 = centro).
    #[serde(default)]
    pub volume: Option<u8>,
    #[serde(default)]
    pub pan: Option<u8>,
    /// Manopole Rev (CC 91) e Chor (CC 93) del channel strip MIDI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverb: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chorus: Option<u8>,
    /// Plug-in External Instrument: ingresso audio da cui torna il suono dello strumento
    /// (primo canale, stereo). None = traccia MIDI esterna senza audio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_in: Option<(u8, bool)>,
}

impl ExtMidi {
    pub fn new(port: &str, channel: u8) -> ExtMidi {
        ExtMidi { port: port.to_string(), channel, program: None, bank: None, volume: Some(90), pan: Some(64), reverb: None, chorus: None, audio_in: None }
    }
    /// Messaggi di impostazione del canale (banco, programma, volume, pan).
    pub fn setup_messages(&self) -> Vec<[u8; 3]> {
        let ch = self.channel.clamp(1, 16) - 1;
        let mut v = Vec::new();
        if let Some(b) = self.bank {
            v.push([0xB0 | ch, 0, ((b >> 7) & 0x7f) as u8]);
            v.push([0xB0 | ch, 32, (b & 0x7f) as u8]);
        }
        if let Some(p) = self.program {
            v.push([0xC0 | ch, p & 0x7f, 0]);
        }
        if let Some(x) = self.volume {
            v.push([0xB0 | ch, 7, x & 0x7f]);
        }
        if let Some(x) = self.pan {
            v.push([0xB0 | ch, 10, x & 0x7f]);
        }
        if let Some(x) = self.reverb {
            v.push([0xB0 | ch, 91, x & 0x7f]);
        }
        if let Some(x) = self.chorus {
            v.push([0xB0 | ch, 93, x & 0x7f]);
        }
        v
    }
}

/// Formato di un plug-in esterno.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PluginFormat {
    #[default]
    Vst3,
    Vst2,
    Clap,
}

impl PluginFormat {
    pub fn label(self) -> &'static str {
        match self {
            PluginFormat::Vst3 => "VST3",
            PluginFormat::Vst2 => "VST2",
            PluginFormat::Clap => "CLAP",
        }
    }
}

/// Riferimento a un plug-in esterno (VST3, VST2 o CLAP) salvato nel progetto.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PluginRef {
    /// Identificativo univoco nel progetto (usato per collegare l'istanza in esecuzione).
    pub uid: u64,
    pub name: String,
    #[serde(default)]
    pub vendor: String,
    /// Percorso del file .vst3.
    pub path: String,
    /// Class ID VST3 in esadecimale (32 caratteri).
    pub class_id: String,
    #[serde(default)]
    pub is_instrument: bool,
    /// Stato del componente (base64), aggiornato al salvataggio.
    #[serde(default)]
    pub state: Option<String>,
    /// Stato del controller (base64).
    #[serde(default)]
    pub controller_state: Option<String>,
    #[serde(default)]
    pub bypass: bool,
    #[serde(default)]
    pub format: PluginFormat,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Waveform {
    Saw,
    Square,
    Triangle,
    Sine,
}

impl Waveform {
    pub const ALL: [Waveform; 4] = [Waveform::Saw, Waveform::Square, Waveform::Triangle, Waveform::Sine];
    pub fn label(self) -> &'static str {
        match self {
            Waveform::Saw => tx("Dente di sega", "Saw"),
            Waveform::Square => tx("Quadra", "Square"),
            Waveform::Triangle => tx("Triangolo", "Triangle"),
            Waveform::Sine => tx("Sinusoide", "Sine"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SynthParams {
    pub waveform: Waveform,
    /// Secondi.
    pub attack: f32,
    pub decay: f32,
    /// 0..1
    pub sustain: f32,
    pub release: f32,
    /// Frequenza di taglio del filtro passa-basso, Hz.
    pub cutoff: f32,
    /// 0..1
    pub resonance: f32,
    /// Quanto l'inviluppo apre il filtro, in ottave.
    pub filter_env: f32,
    /// Desintonia del secondo oscillatore, in cent.
    pub detune_cents: f32,
    pub gain_db: f32,
}

impl Default for SynthParams {
    fn default() -> Self {
        SynthParams { waveform: Waveform::Saw, attack: 0.005, decay: 0.25, sustain: 0.6, release: 0.15, cutoff: 1800.0, resonance: 0.25, filter_env: 1.5, detune_cents: 6.0, gain_db: -6.0 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DrumParams {
    pub gain_db: f32,
    /// Moltiplicatore di accordatura (1 = normale).
    pub tune: f32,
    /// Moltiplicatore di decadimento (1 = normale).
    pub decay: f32,
}

impl Default for DrumParams {
    fn default() -> Self {
        DrumParams { gain_db: -3.0, tune: 1.0, decay: 1.0 }
    }
}

/// Mappa delle note di batteria (convenzione General MIDI).
pub mod drum {
    use crate::lang::tx;
    pub const KICK: u8 = 36;
    pub const RIM: u8 = 37;
    pub const SNARE: u8 = 38;
    pub const CLAP: u8 = 39;
    pub const HAT_CLOSED: u8 = 42;
    pub const TOM_LOW: u8 = 45;
    pub const HAT_OPEN: u8 = 46;
    pub const TOM_MID: u8 = 47;
    pub const CRASH: u8 = 49;
    pub const TOM_HIGH: u8 = 50;
    pub const RIDE: u8 = 51;

    pub fn name(pitch: u8) -> Option<&'static str> {
        Some(match pitch {
            KICK => tx("Cassa", "Kick"),
            RIM => "Rim",
            SNARE => tx("Rullante", "Snare"),
            CLAP => "Clap",
            HAT_CLOSED => tx("Charleston chiuso", "Closed Hi-Hat"),
            TOM_LOW => tx("Tom basso", "Low Tom"),
            HAT_OPEN => tx("Charleston aperto", "Open Hi-Hat"),
            TOM_MID => tx("Tom medio", "Mid Tom"),
            CRASH => "Crash",
            TOM_HIGH => tx("Tom alto", "High Tom"),
            RIDE => "Ride",
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Region {
    pub id: u64,
    pub name: String,
    /// Inizio nella timeline, tick.
    pub start: u64,
    pub length: u64,
    /// Note con `start` relativo all'inizio della regione.
    pub notes: Vec<Note>,
    /// Regione silenziata (strumento Mute).
    #[serde(default)]
    pub muted: bool,
    /// Posizione SMPTE bloccata: l'inizio resta allo stesso tempo assoluto se cambia il ritmo.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub smpte_locked: bool,
    /// La regione si ripete fino alla regione successiva della traccia (o alla fine del brano).
    #[serde(default)]
    pub looped: bool,
    /// Vecchio formato: fine assoluta del loop (convertita in `loop_len` all'apertura).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub loop_end: u64,
    /// Durata totale del loop dall'inizio della regione (0 = fino alla regione successiva o alla
    /// fine del brano). È relativa, quindi segue la regione quando la si sposta, come in Logic.
    #[serde(default)]
    pub loop_len: u64,
    /// Trasposizione in semitoni, applicata in riproduzione.
    #[serde(default)]
    pub transpose: i8,
    /// Variazione di velocity applicata in riproduzione.
    #[serde(default)]
    pub velocity_offset: i8,
    /// Quantizzazione non distruttiva in tick (0 = disattivata).
    #[serde(default)]
    pub quantize: u64,
    /// Regione audio: riferimento a un file del progetto (None = regione MIDI).
    #[serde(default)]
    pub audio: Option<AudioClip>,
    /// Cartella take: registrazioni alternative (vuota = regione normale).
    /// Il contenuto della regione (note/audio) è quello della take attiva.
    #[serde(default)]
    pub takes: Vec<Take>,
    #[serde(default)]
    pub active_take: usize,
    /// Comp audio corrente: parti di take diverse (tick relativi all'inizio della regione). Le zone
    /// non coperte sono silenzio. Vuoto = suona tutta la take attiva.
    #[serde(default)]
    pub comp: Vec<CompSegment>,
    /// Comp salvati e quello attivo (il comp corrente ne è la versione in uso).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comps: Vec<Comp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_comp: Option<usize>,
    /// Loop della libreria da cui viene la regione (per la famiglia di loop).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_src: Option<String>,
    /// Cartella take aperta nell'area tracce (corsie visibili).
    #[serde(default, skip_serializing_if = "is_false")]
    pub take_open: bool,
    /// Composizione rapida con scorrimento (Quick Swipe Comping) attiva.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub quick_swipe: bool,
    /// Note nascoste prima dell'inizio della regione (inizio spostato in avanti col bordo sinistro):
    /// `start` è la distanza in tick prima dell'inizio. Non suonano ma tornano se il bordo torna indietro.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pre_notes: Vec<Note>,
    /// Parametri aggiuntivi dell'Inspector (colore, ritardo, dinamica, gate, quantizzazione avanzata…).
    #[serde(default, skip_serializing_if = "RegionParams::is_neutral")]
    pub p: RegionParams,
    /// Cartella: la regione contiene altre tracce con le loro regioni (vedi `folders.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<Box<crate::folders::FolderContent>>,
    /// Parametri Session Player che hanno generato le note di questa regione.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_player: Option<SessionPlayerParams>,
    /// Automazione della regione (Region Automation): corsie indipendenti dall'automazione
    /// della traccia, attive solo per la durata della regione.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub automation: Vec<crate::mix::AutoLane>,
    /// Pattern dello Step Sequencer (regione motivo).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<Box<crate::mix::StepPattern>>,
    /// Accordi incorporati nella regione (tick relativi, nome), come quelli che una regione
    /// Session Player convertita in MIDI porta con sé.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chords: Vec<(u64, String)>,
    /// Ritmo smart della regione MIDI (analisi e modifiche dell'editor «Ritmo smart»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart_tempo: Option<crate::stmidi::MidiSmartTempo>,
    /// Eventi MIDI che non sono note (controller, pitch bend, aftertouch, program change),
    /// in tick relativi all'inizio della regione, come nell'Elenco eventi di Logic.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ctrl: Vec<CtrlEvent>,
}

/// Tipo di evento MIDI non nota.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CtrlKind {
    /// Controller (Num = numero del controller).
    Control,
    PitchBend,
    Aftertouch,
    PolyAftertouch,
    Program,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct CtrlEvent {
    pub tick: u64,
    pub kind: CtrlKind,
    /// Numero del controller o nota (aftertouch polifonico).
    pub num: u8,
    /// Valore 0–127 (pitch bend: −8192…8191).
    pub value: i32,
    /// Canale MIDI 1–16 (0 = quello della traccia).
    #[serde(default)]
    pub channel: u8,
}

impl CtrlEvent {
    pub fn to_msg(&self) -> crate::plugin::MidiMsg {
        use crate::plugin::MidiMsg;
        match self.kind {
            CtrlKind::Control => MidiMsg::Cc { cc: self.num & 127, value: self.value.clamp(0, 127) as u8 },
            CtrlKind::PitchBend => MidiMsg::PitchBend((self.value + 8192).clamp(0, 16383) as u16),
            CtrlKind::Aftertouch => MidiMsg::Aftertouch(self.value.clamp(0, 127) as u8),
            CtrlKind::PolyAftertouch => MidiMsg::PolyAftertouch { pitch: self.num & 127, value: self.value.clamp(0, 127) as u8 },
            CtrlKind::Program => MidiMsg::Program(self.value.clamp(0, 127) as u8),
        }
    }
}

/// Nome dei controller MIDI più comuni (colonna Lunghezza/Informazioni dell'Elenco eventi).
pub fn cc_name(n: u8) -> &'static str {
    match n {
        0 => "Bank MSB",
        1 => "Modulation",
        2 => "Breath",
        4 => "Foot Control",
        5 => "Portamento Time",
        7 => "Volume",
        8 => "Balance",
        10 => "Pan",
        11 => "Expression",
        32 => "Bank LSB",
        64 => "Sustain",
        65 => "Portamento",
        66 => "Sostenuto",
        67 => "Soft Pedal",
        71 => "Resonance",
        72 => "Release Time",
        73 => "Attack Time",
        74 => "Brightness",
        91 => "Reverb",
        93 => "Chorus",
        _ => "",
    }
}

/// Porzione di un file audio riprodotta da una regione.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AudioClip {
    /// Id del file in `Project::audio_files`.
    pub file: u64,
    /// Primo fotogramma del file riprodotto.
    pub offset: u64,
    /// Numero di fotogrammi riprodotti.
    pub frames: u64,
    #[serde(default)]
    pub gain_db: f32,
    #[serde(default)]
    pub fade_in_ms: f32,
    #[serde(default)]
    pub fade_out_ms: f32,
    /// Flex Time: rapporto di durata (1 = originale, 2 = due volte più lento).
    #[serde(default = "one_f64")]
    pub stretch: f64,
    /// Flex Time "segui il tempo del progetto": tempo originale del materiale (BPM).
    #[serde(default)]
    pub follow_tempo: Option<f64>,
    /// Trasposizione dell'audio in centesimi (Flex Pitch dell'intera regione).
    #[serde(default)]
    pub pitch_cents: f32,
    /// Flex Pitch per nota: modifiche di altezza su porzioni del file.
    #[serde(default)]
    pub flex_notes: Vec<FlexNoteEdit>,
    /// Modalità Flex Time (come in Logic).
    #[serde(default)]
    pub flex_mode: crate::flex::FlexMode,
    /// Marcatori Flex: punto del file (campione) e posizione riprodotta (campioni dall'inizio del file).
    #[serde(default)]
    pub flex_markers: Vec<FlexMarker>,
    /// Correzione dell'intonazione (0–1): porta ogni nota verso il semitono più vicino.
    #[serde(default)]
    pub pitch_correction: f32,
    /// Scale Quantize della correzione: (tonica, minore). `None` = cromatica.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_scale: Option<(u8, bool)>,
    /// Flex Pitch: tagli di nota (Forbici) e unioni (Colla), in campioni del file: un'unione è
    /// l'inizio della nota che si fonde con la precedente.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pitch_cuts: Vec<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pitch_merges: Vec<u64>,
    /// Parametri dell'algoritmo Flex della traccia (copiati qui per l'elaborazione).
    #[serde(default, skip_serializing_if = "crate::flex::FlexParams::is_default")]
    pub flex_params: crate::flex::FlexParams,
    /// Al contrario (Reverse dell'Inspector): la porzione del file suona dalla fine all'inizio.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reverse: bool,
    /// Curva delle dissolvenze (−1…1, 0 = lineare).
    #[serde(default, skip_serializing_if = "is_zero_f32m")]
    pub fade_in_curve: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32m")]
    pub fade_out_curve: f32,
    /// Accelera (Speed Up) al posto della dissolvenza in entrata, Rallenta (Slow Down) in uscita.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fade_in_speed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fade_out_speed: bool,
    /// Tipo della dissolvenza in uscita: Out, o dissolvenza incrociata con la regione successiva
    /// (X lineare, EqP a potenza costante, X S a curva a S).
    #[serde(default, skip_serializing_if = "FadeType::is_out")]
    pub fade_out_type: FadeType,
    /// Smart Tempo della regione (Off, On, On + allinea battute, On + allinea battute e battiti).
    #[serde(default, skip_serializing_if = "SmartTempo::is_off")]
    pub smart_tempo: SmartTempo,
    /// Sorgente del pitch (Traccia, Regione, Manuale).
    #[serde(default, skip_serializing_if = "PitchSource::is_track")]
    pub pitch_source: PitchSource,
}

/// Impostazione Smart Tempo della regione audio (Inspector di Logic 12).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum SmartTempo {
    #[default]
    Off,
    On,
    AlignBars,
    AlignBarsBeats,
}

impl SmartTempo {
    pub const ALL: [SmartTempo; 4] = [SmartTempo::Off, SmartTempo::On, SmartTempo::AlignBars, SmartTempo::AlignBarsBeats];
    pub fn is_off(&self) -> bool {
        *self == SmartTempo::Off
    }
}

pub fn smart_tempo_label(m: SmartTempo) -> &'static str {
    match m {
        SmartTempo::Off => crate::lang::tx("Non attivo", "Off"),
        SmartTempo::On => crate::lang::tx("Attivo", "On"),
        SmartTempo::AlignBars => crate::lang::tx("Attivo + Allinea misure", "On + Align Bars"),
        SmartTempo::AlignBarsBeats => crate::lang::tx("Attivo + Allinea misure e battiti", "On + Align Bars and Beats"),
    }
}

fn is_zero_f32m(v: &f32) -> bool {
    *v == 0.0
}

/// Tipo di dissolvenza (menu Tipo dello strumento Dissolvenza di Logic).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum FadeType {
    #[default]
    Out,
    X,
    EqP,
    XS,
}

impl FadeType {
    pub const ALL: [FadeType; 4] = [FadeType::Out, FadeType::X, FadeType::EqP, FadeType::XS];
    pub fn is_out(&self) -> bool {
        *self == FadeType::Out
    }
    pub fn is_cross(self) -> bool {
        self != FadeType::Out
    }
    /// Etichetta breve come nell'inspector di Logic (italiano: In uscita, X, PC, X S).
    pub fn label(self) -> &'static str {
        match self {
            FadeType::Out => crate::lang::tx("In uscita", "Out"),
            FadeType::X => "X",
            FadeType::EqP => crate::lang::tx("PC", "EqP"),
            FadeType::XS => "X S",
        }
    }
    /// Nome completo nel menu Tipo.
    pub fn long_label(self) -> &'static str {
        match self {
            FadeType::Out => crate::lang::tx("In uscita", "Out"),
            FadeType::X => crate::lang::tx("X (Dissolvenza incrociata)", "X (Crossfade)"),
            FadeType::EqP => crate::lang::tx("PC (Dissolvenza incrociata con potenza costante)", "EqP (Equal Power Crossfade)"),
            FadeType::XS => crate::lang::tx("X S (Dissolvenza incrociata con curva a S)", "X S (S-Curve Crossfade)"),
        }
    }
    /// Guadagno della dissolvenza a `u` (0…1) di avanzamento; `rising` = entrata.
    pub fn gain(self, u: f64, curve: f32, rising: bool) -> f32 {
        let u = u.clamp(0.0, 1.0);
        let x = if rising { u } else { 1.0 - u };
        (match self {
            FadeType::Out => crate::mix::curve_shape(x as f32, if rising { curve } else { -curve }) as f64,
            FadeType::X => x,
            FadeType::EqP => (x * std::f64::consts::FRAC_PI_2).sin(),
            FadeType::XS => x * x * (3.0 - 2.0 * x),
        }) as f32
    }
}

fn one_f64() -> f64 {
    1.0
}

fn one_f32() -> f32 {
    1.0
}

impl Default for AudioClip {
    fn default() -> Self {
        AudioClip {
            file: 0,
            offset: 0,
            frames: 0,
            gain_db: 0.0,
            fade_in_ms: 0.0,
            fade_out_ms: 0.0,
            stretch: 1.0,
            follow_tempo: None,
            pitch_cents: 0.0,
            flex_notes: Vec::new(),
            flex_mode: Default::default(),
            flex_markers: Vec::new(),
            pitch_correction: 0.0,
            pitch_scale: None,
            pitch_cuts: Vec::new(),
            pitch_merges: Vec::new(),
            flex_params: Default::default(),
            reverse: false,
            fade_in_curve: 0.0,
            fade_out_curve: 0.0,
            fade_in_speed: false,
            fade_out_speed: false,
            fade_out_type: FadeType::Out,
            smart_tempo: SmartTempo::Off,
            pitch_source: PitchSource::Track,
        }
    }
}

/// Marcatore Flex Time.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct FlexMarker {
    pub src: u64,
    pub dst: f64,
    /// Creato automaticamente (quantizzazione audio): "Reimposta modifiche Flex manuali" lo tiene.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
}

impl FlexMarker {
    pub fn new(src: u64, dst: f64) -> FlexMarker {
        FlexMarker { src, dst, auto: false }
    }
}

/// Modifica Flex Pitch di una nota (fotogrammi [start, end) del file originale), con i controlli
/// della nota di Logic: altezza, deriva, vibrato, guadagno, formanti.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FlexNoteEdit {
    pub start: u64,
    pub end: u64,
    pub cents: f32,
    /// Correzione della deriva (0 = originale, 1 = piatta).
    #[serde(default)]
    pub drift: f32,
    /// Vibrato (1 = originale, 0 = assente).
    #[serde(default = "one_f32")]
    pub vibrato: f32,
    #[serde(default)]
    pub gain_db: f32,
    /// Spostamento delle formanti in centesimi.
    #[serde(default)]
    pub formant: f32,
    /// Deriva alla fine della nota (hotspot in alto a destra); `None` = come `drift` (inizio).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drift_end: Option<f32>,
}

impl FlexNoteEdit {
    pub fn new(start: u64, end: u64) -> Self {
        FlexNoteEdit { start, end, cents: 0.0, drift: 0.0, vibrato: 1.0, gain_db: 0.0, formant: 0.0, drift_end: None }
    }

    pub fn end_drift(&self) -> f32 {
        self.drift_end.unwrap_or(self.drift)
    }

    pub fn is_neutral(&self) -> bool {
        self.cents.abs() < 0.5 && self.drift.abs() < 1e-3 && self.end_drift().abs() < 1e-3 && (self.vibrato - 1.0).abs() < 1e-3 && self.gain_db.abs() < 0.05 && self.formant.abs() < 0.5
    }
}

impl AudioClip {
    /// Il clip richiede audio elaborato (Flex Time o Flex Pitch)?
    pub fn is_flexed(&self) -> bool {
        self.reverse || (self.stretch - 1.0).abs() > 1e-6 || !self.flex_markers.is_empty() || self.pitch_cents.abs() > 0.5 || self.pitch_correction > 1e-3 || self.flex_notes.iter().any(|n| !n.is_neutral())
            || (self.flex_mode == crate::flex::FlexMode::Pitch && (self.flex_params.formant_shift.abs() > 0.5 || self.flex_params.formant_track > 0.0))
    }

    /// Chiave dei dati audio da riprodurre: il file, oppure la sua versione elaborata.
    pub fn render_key(&self) -> u64 {
        if !self.is_flexed() {
            return self.file;
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.file.hash(&mut h);
        self.stretch.to_bits().hash(&mut h);
        self.pitch_cents.to_bits().hash(&mut h);
        self.pitch_correction.to_bits().hash(&mut h);
        (self.flex_mode as u8).hash(&mut h);
        format!("{:?}{:?}{:?}{:?}", self.flex_params, self.pitch_scale, self.pitch_cuts, self.pitch_merges).hash(&mut h);
        if self.reverse {
            (self.offset, self.frames, 0xEEu8).hash(&mut h);
        }
        for m in &self.flex_markers {
            (m.src, m.dst.to_bits()).hash(&mut h);
        }
        for n in self.flex_notes.iter().filter(|n| !n.is_neutral()) {
            (n.start, n.end, n.cents.to_bits(), n.drift.to_bits(), n.end_drift().to_bits(), n.vibrato.to_bits(), n.gain_db.to_bits(), n.formant.to_bits()).hash(&mut h);
        }
        h.finish() | (1 << 63)
    }

    /// Ancoraggi della mappa temporale (campione del file → campione riprodotto), da (0, 0).
    pub fn anchors(&self) -> Vec<(f64, f64)> {
        let mut v: Vec<(f64, f64)> = vec![(0.0, 0.0)];
        let mut ms = self.flex_markers.clone();
        ms.sort_by_key(|m| m.src);
        v.extend(ms.iter().filter(|m| m.src > 0).map(|m| (m.src as f64, m.dst)));
        v
    }

    /// Posizione riprodotta (campioni dall'inizio del file) di un campione del file.
    pub fn to_play(&self, src: f64) -> f64 {
        let a = self.anchors();
        for w in a.windows(2) {
            if src <= w[1].0 {
                let f = (src - w[0].0) / (w[1].0 - w[0].0).max(1e-9);
                return w[0].1 + f * (w[1].1 - w[0].1);
            }
        }
        let l = a[a.len() - 1];
        l.1 + (src - l.0) * self.stretch
    }

    /// Campione del file corrispondente a una posizione riprodotta (inverso di `to_play`).
    pub fn to_src(&self, play: f64) -> f64 {
        let a = self.anchors();
        for w in a.windows(2) {
            if play <= w[1].1 {
                let f = (play - w[0].1) / (w[1].1 - w[0].1).max(1e-9);
                return w[0].0 + f * (w[1].0 - w[0].0);
            }
        }
        let l = a[a.len() - 1];
        l.0 + (play - l.1) / self.stretch.max(1e-9)
    }

    /// Cambia il Flex Time complessivo, scalando i marcatori.
    pub fn set_stretch(&mut self, s: f64) {
        let r = s / self.stretch.max(1e-9);
        for m in &mut self.flex_markers {
            m.dst *= r;
        }
        self.stretch = s;
    }

    /// Fotogrammi effettivamente riprodotti (dopo il Flex Time).
    pub fn play_frames(&self) -> u64 {
        (self.to_play((self.offset + self.frames) as f64) - self.to_play(self.offset as f64)).round().max(0.0) as u64
    }
}

/// Regione del Browser Audio del progetto (parte di un file, anche non usata nelle tracce).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PoolRegion {
    pub file: u64,
    pub name: String,
    pub offset: u64,
    pub frames: u64,
}

/// Gruppo di file nel Browser Audio del progetto.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AudioGroup {
    pub name: String,
    pub files: Vec<u64>,
}

/// File audio usato dal progetto.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AudioFileRef {
    pub id: u64,
    /// Percorso assoluto, o relativo alla cartella del progetto.
    pub path: String,
    pub name: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub frames: u64,
}

/// Una take di una cartella take: note (MIDI) oppure audio.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Take {
    pub name: String,
    /// Vecchio formato (una sola parte che copre la cartella): convertito in `parts` all'apertura.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioClip>,
    /// Regioni take della corsia (tick relativi all'inizio della cartella).
    #[serde(default)]
    pub parts: Vec<TakePart>,
    /// Colore della take (None = colore della cartella).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

/// Regione take dentro una corsia della cartella.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TakePart {
    /// Inizio relativo all'inizio della cartella (tick).
    pub start: u64,
    pub length: u64,
    /// Note relative all'inizio della parte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    /// Audio: il primo fotogramma del clip suona all'inizio della parte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioClip>,
}

impl TakePart {
    pub fn end(&self) -> u64 {
        self.start + self.length
    }
}

/// Comp salvato (menu della cartella take).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Comp {
    pub name: String,
    pub segs: Vec<CompSegment>,
}

/// Parte di un comp: tick relativi all'inizio della regione.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompSegment {
    pub start: u64,
    pub end: u64,
    pub take: usize,
}

/// Registrazione MIDI in ciclo: cosa fare dei passaggi successivi.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum CycleMode {
    /// Crea cartelle take (un passaggio = una take).
    #[default]
    Takes,
    /// Unisce tutti i passaggi nella stessa regione.
    Merge,
    /// Ogni passaggio con note sostituisce i precedenti.
    Replace,
}

/// Parametri di una traccia audio.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct AudioTrackParams {
    /// Abilitata alla registrazione (pulsante R).
    #[serde(default)]
    pub armed: bool,
    /// Monitoraggio dell'ingresso (pulsante I).
    #[serde(default)]
    pub monitor: bool,
    /// Primo canale d'ingresso (0 = Ingresso 1).
    #[serde(default)]
    pub input: u8,
    /// Ingresso stereo: canali `input` e `input + 1`.
    #[serde(default)]
    pub stereo: bool,
    /// Pulsante Flex della traccia: con Flex spento i marcatori e le modifiche Flex Pitch non
    /// vengono applicati (restano salvati).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flex: bool,
    /// Modalità Flex della traccia (algoritmo) e suoi parametri (Inspector traccia).
    #[serde(default)]
    pub flex_mode: crate::flex::FlexMode,
    #[serde(default, skip_serializing_if = "crate::flex::FlexParams::is_default")]
    pub flex_params: crate::flex::FlexParams,
    /// Modalità scelta da "Flex Time - Automatico" (l'intestazione mostra "(automatico)").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flex_auto: bool,
}

impl AudioTrackParams {
    /// Nome dell'ingresso come nei canali di Logic: "Ingresso 1" o "Ingresso 1-2".
    pub fn input_label(&self) -> String {
        let a = self.input as u32 + 1;
        // Etichette I/O dell'utente (Mix > Etichette I/O), come in Logic.
        let la = crate::mix::input_label_of(self.input);
        if self.stereo {
            let lb = crate::mix::input_label_of(self.input.saturating_add(1));
            match (la, lb) {
                (Some(x), Some(y)) if x != y => format!("{x}/{y}"),
                (Some(x), _) | (None, Some(x)) => x,
                _ => crate::tf!("Ingresso {}-{}", "Input {}-{}", a, a + 1),
            }
        } else {
            la.unwrap_or_else(|| crate::tf!("Ingresso {}", "Input {}", a))
        }
    }
}

impl Region {
    pub fn new(id: u64, name: impl Into<String>, start: u64, length: u64, notes: Vec<Note>) -> Region {
        Region {
            id,
            name: name.into(),
            start,
            length,
            notes,
            muted: false,
            looped: false,
            loop_end: 0,
            loop_len: 0,
            transpose: 0,
            velocity_offset: 0,
            quantize: 0,
            audio: None,
            takes: Vec::new(),
            active_take: 0,
            comp: Vec::new(),
            comps: Vec::new(),
            active_comp: None,
            loop_src: None,
            take_open: false,
            quick_swipe: true,
            pre_notes: Vec::new(),
            p: RegionParams::default(),
            folder: None,
            session_player: None,
            automation: Vec::new(),
            pattern: None,
            chords: Vec::new(),
            smart_tempo: None,
            ctrl: Vec::new(),
            smpte_locked: false,
        }
    }

    pub fn is_take_folder(&self) -> bool {
        !self.takes.is_empty()
    }

    pub fn end(&self) -> u64 {
        self.start + self.length
    }

    /// Nota come viene suonata: con trasposizione, velocity e quantizzazione della regione.
    pub fn playback_note(&self, n: &Note) -> Note {
        let start = if self.quantize > 0 { quantize(n.start, self.quantize).min(self.length.saturating_sub(1)) } else { n.start };
        Note { pitch: (n.pitch as i16 + self.transpose as i16).clamp(0, 127) as u8, start, length: n.length, velocity: (n.velocity as i16 + self.velocity_offset as i16).clamp(1, 127) as u8, art: n.art, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }
    }

    /// Divide la regione al tick assoluto `at`; restituisce la parte destra (con id da assegnare).
    /// Sposta l'inizio di una regione MIDI a `new_start` lasciando le note al loro posto, come il
    /// bordo sinistro in Logic: le note che restano prima dell'inizio vengono nascoste, non eliminate.
    pub fn trim_start(&mut self, new_start: u64) {
        let end = self.end();
        let new_start = new_start.min(end.saturating_sub(1));
        let old = self.start as i64;
        let abs: Vec<(i64, Note)> = self.notes.iter().map(|n| (old + n.start as i64, *n)).chain(self.pre_notes.iter().map(|n| (old - n.start as i64, *n))).collect();
        let ns = new_start as i64;
        self.notes = abs.iter().filter(|(a, _)| *a >= ns).map(|(a, n)| Note { start: (a - ns) as u64, ..*n }).collect();
        self.pre_notes = abs.iter().filter(|(a, _)| *a < ns).map(|(a, n)| Note { start: (ns - a) as u64, ..*n }).collect();
        self.notes.sort_by_key(|n| (n.start, n.pitch));
        self.start = new_start;
        self.length = end - new_start;
    }

    pub fn split_at(&mut self, at: u64, new_id: u64) -> Option<Region> {
        if at <= self.start || at >= self.end() {
            return None;
        }
        let cut = at - self.start;
        let mut right = self.clone();
        right.id = new_id;
        right.start = at;
        right.length = self.length - cut;
        right.notes = self.notes.iter().filter(|n| n.start >= cut).map(|n| Note { start: n.start - cut, ..*n }).collect();
        right.pre_notes.clear();
        // Cartella: le regioni contenute vanno nella parte in cui iniziano.
        if let (Some(l), Some(r)) = (self.folder.as_mut(), right.folder.as_mut()) {
            for (ll, rl) in l.lanes.iter_mut().zip(r.lanes.iter_mut()) {
                rl.regions = ll.regions.iter().filter(|x| x.start >= cut).cloned().map(|mut x| {
                    x.start -= cut;
                    x
                }).collect();
                ll.regions.retain(|x| x.start < cut);
            }
        }
        self.length = cut;
        // Le note che attraversano il taglio vengono accorciate.
        self.notes.retain(|n| n.start < cut);
        for n in &mut self.notes {
            if n.start + n.length > cut {
                n.length = cut - n.start;
            }
        }
        Some(right)
    }
}

/// Unisce regioni (ordinate per inizio) in una sola, che parte dalla prima.
pub fn glue_regions(mut regions: Vec<Region>) -> Option<Region> {
    regions.sort_by_key(|r| r.start);
    let first = regions.first()?.clone();
    let start = first.start;
    let end = regions.iter().map(|r| r.end()).max()?;
    let mut notes = Vec::new();
    for r in &regions {
        for n in &r.notes {
            if n.start < r.length {
                // Le proprietà di riproduzione vengono "applicate" prima di unire.
                let pn = r.playback_note(n);
                notes.push(Note { start: pn.start + r.start - start, length: pn.length.min(r.length - pn.start.min(r.length)), ..pn });
            }
        }
    }
    notes.sort_by_key(|n| (n.start, n.pitch));
    let mut g = Region::new(first.id, first.name, start, end - start, notes);
    g.muted = first.muted;
    Some(g)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Note {
    pub pitch: u8,
    pub start: u64,
    pub length: u64,
    pub velocity: u8,
    /// Articulation ID (0 = nessuna), come in Logic.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub art: u8,
    /// Nota silenziata (strumento Muto del piano roll): resta visibile ma non suona.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub muted: bool,
    /// Posizione prima della quantizzazione (Dequantizza la ripristina).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orig: Option<u64>,
    /// Posizione SMPTE bloccata: la nota resta allo stesso tempo assoluto se cambia il ritmo.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// Attributi nota della partitura: bit 0–1 alterazione (0 auto, 1 diesis, 2 bemolle),
    /// bit 2–3 gambo (0 auto, 1 su, 2 giù, 3 nascosto), bit 4 nota nascosta; gli altri campi
    /// (Funzioni ▸ Attributi note di Logic) sono in `engine::sattr`.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub sattr: u64,
    /// Canale MIDI della nota, 1–16 (0 = quello della traccia).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub channel: u8,
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

/// Campi degli attributi nota della partitura in `Note::sattr` (bit, larghezza).
pub mod sattr {
    pub const ACC: (u32, u32) = (0, 2);
    pub const STEM: (u32, u32) = (2, 2);
    pub const HIDDEN: (u32, u32) = (4, 1);
    /// Alterazione: 0 normale, 1 forzata, 2 nascosta, 3 di cortesia.
    pub const ACC_SHOW: (u32, u32) = (5, 2);
    /// Posizione gambo: 0 default, 1 al centro, 2 laterale, 3 automatica.
    pub const STEM_POS: (u32, u32) = (7, 2);
    /// Fine gambo: spostamento con segno (−8…7 passi).
    pub const STEM_END: (u32, u32) = (9, 4);
    /// Tratti d'unione: 0 default, 1 tra selezionate, 2 rimossi.
    pub const BEAM: (u32, u32) = (13, 2);
    /// Legature di valore: 0 default, 1 sopra, 2 sotto, 3 nascoste; bit seguente linea punteggiata.
    pub const TIE: (u32, u32) = (15, 2);
    pub const TIE_DOTTED: (u32, u32) = (17, 1);
    /// Sincope / Interpretazione: 0 default, 1 forza, 2 rifiuta.
    pub const SYNC: (u32, u32) = (18, 2);
    pub const INTERP: (u32, u32) = (20, 2);
    /// Indipendente: 0 non indipendente (default), 1 abbellimento indipendente, 2 indipendente.
    pub const INDEP: (u32, u32) = (22, 2);
    /// Pentagramma: 0 default, 1 sopra voce, 2 sotto voce.
    pub const STAFF: (u32, u32) = (24, 2);
    /// Colore: 0 default, 1 tono, 2 velocity, 3+k colore k (0…15).
    pub const COLOR: (u32, u32) = (26, 5);
    /// Testa della nota (Riquadro parti ▸ Teste delle note): 0 normale, 1 croce, 2 rombo,
    /// 3 barra, 4 triangolo, 5 quadrato, 6 cerchio con croce, 7 grigia (non stampata),
    /// 8 tra parentesi.
    pub const HEAD: (u32, u32) = (31, 4);
    /// Abbellimento (con `INDEP` = 1): 0 croma con barra (acciaccatura), 1 croma, 2 semicroma.
    pub const GRACE: (u32, u32) = (35, 2);
    /// Alterazione scritta dal Riquadro parti: 0 nessuna, altrimenti alterazione + 3
    /// (1 doppio bemolle … 5 doppio diesis). L'altezza della nota la rispetta.
    pub const ALT: (u32, u32) = (37, 3);

    pub fn get(a: u64, f: (u32, u32)) -> u32 {
        ((a >> f.0) & ((1u64 << f.1) - 1)) as u32
    }

    pub fn set(a: u64, f: (u32, u32), v: u32) -> u64 {
        let m = ((1u64 << f.1) - 1) << f.0;
        (a & !m) | (((v as u64) << f.0) & m)
    }
}

impl Note {
    /// Sposta la nota sulla posizione quantizzata ricordando quella originale (per Dequantizza).
    pub fn quantize_to(&mut self, t: u64) {
        if self.orig.is_none() && t != self.start {
            self.orig = Some(self.start);
        }
        self.start = t;
    }

    /// Dequantizza: torna alla posizione prima della quantizzazione.
    pub fn dequantize(&mut self) {
        if let Some(o) = self.orig.take() {
            self.start = o;
        }
    }

    pub fn new(pitch: u8, start: u64, length: u64, velocity: u8) -> Note {
        Note { pitch, start, length, velocity, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FxSettings {
    /// Channel EQ attivo (scheda EQ delle Smart Controls).
    #[serde(default = "default_true_p")]
    pub eq_on: bool,
    pub eq_low_db: f32,
    pub eq_mid_db: f32,
    pub eq_high_db: f32,
    pub comp_enabled: bool,
    pub comp_threshold_db: f32,
    pub comp_ratio: f32,
    /// Invio al riverbero master, 0..1.
    pub reverb_send: f32,
    /// Channel EQ a 8 bande (Fase 20); assente nei progetti vecchi = bande predefinite.
    /// I guadagni delle bande 2, 4 e 7 sono sempre `eq_low_db`, `eq_mid_db`, `eq_high_db`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceq: Option<crate::chaneq::ChannelEq>,
}

impl Default for FxSettings {
    fn default() -> Self {
        FxSettings { eq_on: true, eq_low_db: 0.0, eq_mid_db: 0.0, eq_high_db: 0.0, comp_enabled: false, comp_threshold_db: -18.0, comp_ratio: 4.0, reverb_send: 0.0, ceq: None }
    }
}

impl FxSettings {
    /// Channel EQ effettivo (le bande 2/4/7 prendono i guadagni dell'EQ a 3 bande).
    pub fn eq(&self) -> crate::chaneq::ChannelEq {
        use crate::chaneq::{HIGH, LOW, MID};
        let mut e = self.ceq.clone().unwrap_or_else(|| {
            let mut d = crate::chaneq::ChannelEq::default();
            // Progetti dell'EQ a 3 bande (solo i guadagni salvati): bande alle frequenze di allora
            // (bassi 120 Hz, medi 1 kHz Q 0,71, alti 7 kHz), così suonano come prima.
            if self.eq_low_db != 0.0 || self.eq_mid_db != 0.0 || self.eq_high_db != 0.0 {
                d.bands[LOW].freq = 120.0;
                d.bands[LOW].q = 0.71 / crate::chaneq::SHELF_Q;
                d.bands[MID].freq = 1000.0;
                d.bands[MID].q = 0.71;
                d.bands[HIGH].freq = 7000.0;
                d.bands[HIGH].q = 0.71 / crate::chaneq::SHELF_Q;
                d.q_couple = false;
            }
            d
        });
        e.bands.resize(8, Default::default());
        e.bands[LOW].gain = self.eq_low_db;
        e.bands[MID].gain = self.eq_mid_db;
        e.bands[HIGH].gain = self.eq_high_db;
        e
    }
    /// Salva un Channel EQ modificato (i guadagni delle bande 2/4/7 tornano nei campi a 3 bande).
    pub fn set_eq(&mut self, e: crate::chaneq::ChannelEq) {
        use crate::chaneq::{HIGH, LOW, MID};
        self.eq_low_db = e.bands.get(LOW).map(|b| b.gain).unwrap_or(0.0);
        self.eq_mid_db = e.bands.get(MID).map(|b| b.gain).unwrap_or(0.0);
        self.eq_high_db = e.bands.get(HIGH).map(|b| b.gain).unwrap_or(0.0);
        self.ceq = if e == crate::chaneq::ChannelEq::default() { None } else { Some(e) };
    }
}

/// Blocca posizione SMPTE: se il ritmo cambia, le note bloccate tornano allo stesso tempo assoluto.
pub fn keep_locked_notes(before: &Project, now: &mut Project) {
    crate::moviecut::keep_scene_markers(before, now);
    if before.bpm == now.bpm && before.tempo_changes == now.tempo_changes {
        return;
    }
    let (tc, bpm) = (now.tempo_changes.clone(), now.bpm);
    for t in now.tracks.iter_mut() {
        for r in t.regions.iter_mut() {
            if r.smpte_locked {
                let secs = before.tick_to_seconds(r.start as f64);
                r.start = now_tick(&tc, bpm, before, secs).round().max(0.0) as u64;
            }
            if !r.notes.iter().any(|n| n.locked) {
                continue;
            }
            for n in r.notes.iter_mut().filter(|n| n.locked) {
                let secs = before.tick_to_seconds((r.start + n.start) as f64);
                let abs = now_tick(&tc, bpm, before, secs);
                n.start = (abs.round().max(0.0) as u64).saturating_sub(r.start);
            }
        }
    }
}

fn now_tick(changes: &[TempoChange], bpm: f64, _before: &Project, secs: f64) -> f64 {
    let p = Project { tempo_changes: changes.to_vec(), bpm, ..Project::default() };
    p.seconds_to_tick(secs)
}

/// Quantizza un valore in tick alla griglia più vicina.
pub fn quantize(tick: u64, grid: u64) -> u64 {
    if grid == 0 {
        return tick;
    }
    ((tick + grid / 2) / grid) * grid
}

/// Quantizza l'inizio delle note selezionate (o tutte, se `selected` è None).
pub fn quantize_notes(notes: &mut [Note], grid: u64, selected: Option<&[usize]>) {
    for (i, n) in notes.iter_mut().enumerate() {
        if selected.map_or(true, |s| s.contains(&i)) {
            n.quantize_to(quantize(n.start, grid));
        }
    }
}

pub fn db_to_gain(db: f32) -> f32 {
    if db <= -96.0 { 0.0 } else { 10f32.powf(db / 20.0) }
}

/// Guadagno di una mandata. In Logic il minimo della mandata è −∞ (silenzio), non −60 dB:
/// la scala del cursore arriva a −60 e lì il segnale deve sparire davvero.
pub fn send_gain(db: f32) -> f32 {
    if db <= -60.0 { 0.0 } else { db_to_gain(db) }
}

/// Formatta una posizione come battuta.battito.sedicesimo.tick (1-based).
pub fn format_bbt(tick: u64, beats_per_bar: u32) -> String {
    let bpb = beats_per_bar.max(1) as u64;
    let bar = tick / (PPQ * bpb);
    let beat = (tick / PPQ) % bpb;
    let six = (tick % PPQ) / (PPQ / 4);
    let t = tick % (PPQ / 4);
    format!("{} {} {} {:>3}", bar + 1, beat + 1, six + 1, t)
}

/// Converte tick in secondi a tempo costante.
pub fn ticks_to_seconds(tick: u64, bpm: f64) -> f64 {
    tick as f64 / PPQ as f64 * 60.0 / bpm
}

// ------------------------------------------------------------------ accordi

pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

/// Nome di una nota MIDI con l'ottava di Logic (Do centrale 60 = C3).
pub fn note_label(p: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", N[p as usize % 12], p as i32 / 12 - 2)
}

/// Tipi di accordo della traccia Accordi: suffisso e intervalli dalla fondamentale.
pub const CHORD_QUALITIES: [(&str, &[u8]); 20] = [
    ("", &[0, 4, 7]),
    ("m", &[0, 3, 7]),
    ("7", &[0, 4, 7, 10]),
    ("maj7", &[0, 4, 7, 11]),
    ("m7", &[0, 3, 7, 10]),
    ("mMaj7", &[0, 3, 7, 11]),
    ("6", &[0, 4, 7, 9]),
    ("m6", &[0, 3, 7, 9]),
    ("9", &[0, 4, 7, 10, 14]),
    ("maj9", &[0, 4, 7, 11, 14]),
    ("m9", &[0, 3, 7, 10, 14]),
    ("add9", &[0, 4, 7, 14]),
    ("11", &[0, 4, 7, 10, 14, 17]),
    ("13", &[0, 4, 7, 10, 14, 21]),
    ("sus2", &[0, 2, 7]),
    ("sus4", &[0, 5, 7]),
    ("7sus4", &[0, 5, 7, 10]),
    ("dim", &[0, 3, 6]),
    ("dim7", &[0, 3, 6, 9]),
    ("m7b5", &[0, 3, 6, 10]),
];

/// Triade (tipo) dell'accordo, come i pulsanti "Chord Type" di Logic.
pub const CHORD_TYPES: [(&str, &[u8]); 6] = [("", &[0, 4, 7]), ("m", &[0, 3, 7]), ("aug", &[0, 4, 8]), ("dim", &[0, 3, 6]), ("sus2", &[0, 2, 7]), ("sus4", &[0, 5, 7])];

/// Estensioni dell'accordo (pulsanti "Chord Extension"): simbolo e intervallo.
pub const CHORD_EXTENSIONS: [(&str, u8); 13] = [("6", 9), ("7", 10), ("maj7", 11), ("9", 14), ("add9", 14), ("11", 17), ("13", 21), ("b5", 6), ("#5", 8), ("b9", 13), ("#9", 15), ("#11", 18), ("b13", 20)];

/// Accordo scomposto: fondamentale, tipo, estensioni (indici in CHORD_EXTENSIONS), basso.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ChordSpec {
    pub root: u8,
    pub kind: usize,
    pub ext: Vec<usize>,
    pub bass: Option<u8>,
}

impl ChordSpec {
    pub fn name(&self) -> String {
        let mut s = NOTE_NAMES[(self.root % 12) as usize].to_string();
        let mut ext = self.ext.clone();
        ext.sort();
        ext.dedup();
        // "m7b5" e "dim7" si scrivono nella forma abituale.
        let kind = CHORD_TYPES.get(self.kind).map(|k| k.0).unwrap_or("");
        let has = |e: &str| ext.iter().any(|&i| CHORD_EXTENSIONS[i].0 == e);
        if kind == "dim" && has("7") {
            s.push_str("dim7");
            ext.retain(|&i| CHORD_EXTENSIONS[i].0 != "7");
        } else {
            s.push_str(kind);
            // L'ordine dei simboli segue quello della tabella (6, 7, maj7, 9, …).
        }
        for i in ext {
            s.push_str(CHORD_EXTENSIONS[i].0);
        }
        if let Some(b) = self.bass.filter(|b| b % 12 != self.root % 12) {
            s.push('/');
            s.push_str(NOTE_NAMES[(b % 12) as usize]);
        }
        s
    }

    /// Note dell'accordo (MIDI) a partire dall'ottava di `base`, con il basso un'ottava sotto.
    pub fn notes(&self, base: u8) -> Vec<u8> {
        let r = base + self.root % 12;
        let kind = CHORD_TYPES.get(self.kind).map(|k| k.1).unwrap_or(&[0, 4, 7]);
        let mut v: Vec<u8> = kind.iter().map(|i| r + i).collect();
        for &e in &self.ext {
            let mut iv = CHORD_EXTENSIONS[e].1;
            // dim7: settima diminuita.
            if CHORD_TYPES.get(self.kind).map(|k| k.0) == Some("dim") && CHORD_EXTENSIONS[e].0 == "7" {
                iv = 9;
            }
            if CHORD_EXTENSIONS[e].0 == "b5" || CHORD_EXTENSIONS[e].0 == "#5" {
                v.retain(|n| *n != r + 7);
            }
            v.push(r + iv);
        }
        if let Some(b) = self.bass {
            v.push(base - 12 + b % 12);
        }
        v.sort();
        v.dedup();
        v
    }
}

/// Nome dell'accordo da fondamentale, tipo (indice in CHORD_QUALITIES) e basso.
pub fn chord_name(root: u8, quality: usize, bass: Option<u8>) -> String {
    let mut s = format!("{}{}", NOTE_NAMES[(root % 12) as usize], CHORD_QUALITIES.get(quality).map(|q| q.0).unwrap_or(""));
    if let Some(b) = bass.filter(|b| b % 12 != root % 12) {
        s.push('/');
        s.push_str(NOTE_NAMES[(b % 12) as usize]);
    }
    s
}

fn parse_note(s: &str) -> Option<(u8, usize)> {
    let mut ch = s.chars();
    let base = match ch.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    match ch.next() {
        Some('#') | Some('♯') => Some(((base + 1) % 12, 2)),
        Some('b') | Some('♭') => Some(((base + 11) % 12, 2)),
        _ => Some((base, 1)),
    }
}

/// Interpreta un simbolo d'accordo scritto (es. "Am7", "F#m7b5", "Csus4/G", "Bbmaj9").
pub fn parse_chord_spec(name: &str) -> Option<ChordSpec> {
    let name: String = name.chars().filter(|c| !c.is_whitespace() && *c != '(' && *c != ')').collect();
    let (main, bass) = match name.split_once('/') {
        Some((a, b)) => (a.to_string(), Some(parse_note(b)?.0)),
        None => (name.clone(), None),
    };
    let (root, used) = parse_note(&main)?;
    let mut rest = &main[main.char_indices().nth(used).map(|(i, _)| i).unwrap_or(main.len())..];
    let mut kind = 0;
    let mut ext = Vec::new();
    // Tipo (attenzione: "maj" è un'estensione, non "m").
    let kinds: [(&str, usize); 9] = [("min", 1), ("sus2", 4), ("sus4", 5), ("sus", 5), ("aug", 2), ("+", 2), ("dim", 3), ("°", 3), ("m", 1)];
    if !rest.starts_with("maj") {
        for (t, k) in kinds {
            if let Some(r) = rest.strip_prefix(t) {
                kind = k;
                rest = r;
                break;
            }
        }
    }
    if kind == 1 {
        if let Some(r) = rest.strip_prefix("7b5") {
            ext.push(1);
            ext.push(7);
            rest = r;
        }
    }
    while !rest.is_empty() {
        let mut matched = false;
        // I simboli più lunghi prima ("maj7" prima di "7", "#11" prima di "11").
        let mut opts: Vec<(usize, &str)> = CHORD_EXTENSIONS.iter().enumerate().map(|(i, e)| (i, e.0)).collect();
        opts.push((2, "M7"));
        opts.push((2, "Δ"));
        opts.sort_by_key(|o| std::cmp::Reverse(o.1.len()));
        for (i, sym) in opts {
            if let Some(r) = rest.strip_prefix(sym) {
                ext.push(i);
                rest = r;
                matched = true;
                break;
            }
        }
        if !matched {
            // "maj9" = maj7 + 9.
            if let Some(r) = rest.strip_prefix("maj9") {
                ext.extend([2, 3]);
                rest = r;
                continue;
            }
            return None;
        }
    }
    Some(ChordSpec { root, kind, ext, bass })
}

/// Interpreta un nome di accordo nel formato semplice: (fondamentale, tipo, basso).
pub fn parse_chord(name: &str) -> Option<(u8, usize, Option<u8>)> {
    let (main, bass) = match name.split_once('/') {
        Some((a, b)) => (a, parse_note(b.trim()).map(|x| x.0)),
        None => (name, None),
    };
    let main = main.trim();
    let (root, used) = parse_note(main)?;
    let suffix = &main[used..];
    let q = CHORD_QUALITIES.iter().position(|q| q.0 == suffix)?;
    Some((root, q, bass))
}

/// Riconosce l'accordo da un insieme di altezze pesate (durata). Restituisce es. "Am", "G7", "Cmaj7".
pub fn detect_chord(notes: &[(u8, u64)]) -> Option<String> {
    let mut w = [0u64; 12];
    let mut lowest: Option<u8> = None;
    for &(p, d) in notes {
        w[(p % 12) as usize] += d.max(1);
        lowest = Some(lowest.map_or(p, |l| l.min(p)));
    }
    let total: u64 = w.iter().sum();
    if total == 0 {
        return None;
    }
    // (suffisso, intervalli)
    const SHAPES: [(&str, &[usize]); 9] =
        [("maj7", &[0, 4, 7, 11]), ("7", &[0, 4, 7, 10]), ("m7", &[0, 3, 7, 10]), ("", &[0, 4, 7]), ("m", &[0, 3, 7]), ("dim", &[0, 3, 6]), ("aug", &[0, 4, 8]), ("sus4", &[0, 5, 7]), ("sus2", &[0, 2, 7])];
    let mut best: Option<(i64, usize, &str)> = None;
    for root in 0..12 {
        for (name, ints) in SHAPES {
            let inside: u64 = ints.iter().map(|i| w[(root + i) % 12]).sum();
            let outside = total - inside;
            // Tutte le note dell'accordo devono essere presenti (tranne la quinta).
            let missing = ints.iter().filter(|&&i| i != 7 && w[(root + i) % 12] == 0).count();
            if missing > 0 || w[root] == 0 {
                continue;
            }
            let mut score = inside as i64 * 4 - outside as i64 * 6 - ints.len() as i64;
            // Preferenza per la fondamentale al basso.
            if lowest.is_some_and(|l| (l % 12) as usize == root) {
                score += total as i64 / 2;
            }
            if best.is_none_or(|b| score > b.0) {
                best = Some((score, root, name));
            }
        }
    }
    let (_, root, name) = best?;
    Some(format!("{}{}", NOTE_NAMES[root], name))
}

fn default_true_p() -> bool {
    true
}

fn is_zero_u8_m(v: &u8) -> bool {
    *v == 0
}

fn is_default_cut(c: &crate::moviecut::MovieCutState) -> bool {
    *c == crate::moviecut::MovieCutState::default()
}


/// Valori di default per la regione (Inspector di Logic 13, regione non selezionata): Generali
/// (Ripeti, Flex), Altro (Ritmo smart), Quantizza (valore, Swing Q), Dissolvenze (entrata/uscita).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RegionDefaults {
    pub looped: bool,
    pub flex: bool,
    pub smart_tempo: SmartTempo,
    pub quantize: u64,
    pub swing: u8,
    pub fade_in_ms: f32,
    pub fade_out_ms: f32,
}

impl Default for RegionDefaults {
    fn default() -> Self {
        // Logic 13 (PNG base): Ripeti e Flex spenti, Ritmo smart «Attivo», Quantizza «Non attivo»,
        // Swing Q 50 %.
        RegionDefaults { looped: false, flex: false, smart_tempo: SmartTempo::On, quantize: 0, swing: 50, fade_in_ms: 0.0, fade_out_ms: 0.0 }
    }
}

impl RegionDefaults {
    /// Applica i valori a una regione nuova.
    pub fn apply(&self, r: &mut Region) {
        r.looped = self.looped;
        r.quantize = self.quantize;
        r.p.q_swing = (self.swing != 50).then_some(self.swing);
        if let Some(c) = r.audio.as_mut() {
            c.smart_tempo = self.smart_tempo;
            c.fade_in_ms = self.fade_in_ms;
            c.fade_out_ms = self.fade_out_ms;
        }
    }
}
