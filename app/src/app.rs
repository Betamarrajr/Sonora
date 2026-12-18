//! Stato dell'applicazione, layout principale, scorciatoie, file e annulla.

use crate::audio::Audio;
use crate::midi::MidiIn;
use crate::plugins::{PluginHost, plugin_ref_from};
use crate::recorder::Recorder;
use crate::{inspector, mixer, piano, timeline, transport};
use eframe::egui::{self, Key};
use engine::lang::tx;
use engine::{Command, Instrument, InstrumentKind, PPQ, Project, Region};
use std::path::PathBuf;
use std::sync::Arc;
use vst3host::PluginInfo;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BottomTab {
    PianoRoll,
    Mixer,
    /// Smart Controls (tasto B).
    Smart,
}

/// Trascina (Drag) dell'area tracce: cosa succede quando una regione ne copre un'altra.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum DragMode {
    Overlap,
    NoOverlap,
    XFade,
    ShuffleR,
    ShuffleL,
}

impl DragMode {
    pub const ALL: [DragMode; 5] = [DragMode::Overlap, DragMode::NoOverlap, DragMode::XFade, DragMode::ShuffleR, DragMode::ShuffleL];
    pub fn label(self) -> &'static str {
        match self {
            DragMode::Overlap => tx("Sovrapposizione", "Overlap"),
            DragMode::NoOverlap => tx("Nessuna sovrapposizione", "No Overlap"),
            DragMode::XFade => tx("Dissolvenza incrociata", "X-Fade"),
            DragMode::ShuffleR => tx("Ridistribuzione D", "Shuffle R"),
            DragMode::ShuffleL => tx("Ridistribuzione S", "Shuffle L"),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Grid {
    /// Aggancio disattivato (Ctrl+G).
    Off,
    Bar,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl Grid {
    pub const ALL: [Grid; 5] = [Grid::Bar, Grid::Quarter, Grid::Eighth, Grid::Sixteenth, Grid::ThirtySecond];
    pub fn ticks(self, ticks_per_bar: u64) -> u64 {
        match self {
            Grid::Off => 1,
            Grid::Bar => ticks_per_bar,
            Grid::Quarter => PPQ,
            Grid::Eighth => PPQ / 2,
            Grid::Sixteenth => PPQ / 4,
            Grid::ThirtySecond => PPQ / 8,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Grid::Off => tx("Non attivo", "Off"),
            Grid::Bar => tx("Misura", "Bar"),
            Grid::Quarter => "1/4",
            Grid::Eighth => "1/8",
            Grid::Sixteenth => "1/16",
            Grid::ThirtySecond => "1/32",
        }
    }
}

/// Strumenti di modifica (menu Strumenti di Logic, tasto T).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Pointer,
    Pencil,
    Eraser,
    Scissors,
    /// Strumento Join (unisci).
    Glue,
    Mute,
    Zoom,
    Velocity,
    Text,
    Fade,
    Marquee,
    Solo,
    AutoSelect,
    AutoCurve,
    Flex,
    Gain,
    Slip,
    Rotate,
    /// Dito (piano roll): cambia la durata delle note da qualsiasi punto.
    Finger,
    /// Quantizza (piano roll): quantizza la nota cliccata.
    Quantize,
    /// Pennello (piano roll): dipinge note trascinando.
    Brush,
}

impl Tool {
    /// Strumenti dell'area delle tracce, nell'ordine del menu di Logic.
    pub const TIMELINE: [Tool; 17] = [
        Tool::Pointer,
        Tool::Pencil,
        Tool::Eraser,
        Tool::Text,
        Tool::Scissors,
        Tool::Glue,
        Tool::Solo,
        Tool::Mute,
        Tool::Zoom,
        Tool::Fade,
        Tool::AutoSelect,
        Tool::AutoCurve,
        Tool::Marquee,
        Tool::Flex,
        Tool::Gain,
        Tool::Slip,
        Tool::Rotate,
    ];
    /// Strumenti del piano roll, nell'ordine del menu di Logic 12.3.
    pub const PIANO: [Tool; 13] = [
        Tool::Pointer,
        Tool::Pencil,
        Tool::Eraser,
        Tool::Finger,
        Tool::Scissors,
        Tool::Glue,
        Tool::Mute,
        Tool::Quantize,
        Tool::Velocity,
        Tool::Zoom,
        Tool::AutoSelect,
        Tool::AutoCurve,
        Tool::Brush,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Tool::Pointer => tx("Strumento Puntatore", "Pointer Tool"),
            Tool::Pencil => tx("Strumento Matita", "Pencil Tool"),
            Tool::Eraser => tx("Strumento Gomma", "Eraser Tool"),
            Tool::Scissors => tx("Strumento Forbici", "Scissors Tool"),
            Tool::Glue => tx("Strumento Unisci", "Join Tool"),
            Tool::Mute => tx("Strumento Muto", "Mute Tool"),
            Tool::Zoom => tx("Strumento Zoom", "Zoom Tool"),
            Tool::Velocity => tx("Strumento Velocity", "Velocity Tool"),
            Tool::Text => tx("Strumento Testo", "Text Tool"),
            Tool::Fade => tx("Strumento Dissolvenza", "Fade Tool"),
            Tool::Marquee => tx("Strumento “Selezione a cornice”", "Marquee Tool"),
            Tool::Solo => tx("Strumento Assolo", "Solo Tool"),
            Tool::AutoSelect => tx("Strumento “Selezione automazione”", "Automation Select Tool"),
            Tool::AutoCurve => tx("Strumento “Curva automazione”", "Automation Curve Tool"),
            Tool::Flex => tx("Strumento Flex", "Flex Tool"),
            Tool::Gain => tx("Strumento Guadagno", "Gain Tool"),
            Tool::Slip => tx("Strumento Scivolamento", "Slip Tool"),
            Tool::Rotate => tx("Strumento Ruota", "Rotate Tool"),
            Tool::Finger => tx("Strumento Dito", "Finger Tool"),
            Tool::Quantize => tx("Strumento Quantizza", "Quantize Tool"),
            Tool::Brush => tx("Strumento Pennello", "Brush Tool"),
        }
    }
    /// Tasto nel menu Strumenti (tabella dei comandi di Logic); `true` = con Shift.
    pub fn key(self) -> Option<(Key, bool)> {
        Some(match self {
            Tool::Pointer => (Key::T, false),
            Tool::Pencil => (Key::P, false),
            Tool::Eraser => (Key::E, false),
            Tool::Scissors => (Key::I, false),
            Tool::Glue => (Key::J, false),
            Tool::Mute => (Key::M, false),
            Tool::Zoom => (Key::Y, false),
            Tool::Velocity => (Key::V, false),
            Tool::Text => (Key::T, true),
            Tool::Fade => (Key::A, false),
            Tool::Marquee => (Key::R, false),
            Tool::Solo => (Key::S, false),
            Tool::AutoSelect => (Key::U, false),
            Tool::AutoCurve => (Key::W, false),
            Tool::Flex => (Key::X, false),
            Tool::Gain => (Key::G, false),
            Tool::Finger => (Key::F, false),
            Tool::Quantize => (Key::Q, false),
            Tool::Brush => (Key::B, false),
            Tool::Slip | Tool::Rotate => return None,
        })
    }
    pub fn key_label(self) -> &'static str {
        match self {
            Tool::Pointer => "T",
            Tool::Pencil => "P",
            Tool::Eraser => "E",
            Tool::Scissors => "I",
            Tool::Glue => "J",
            Tool::Mute => "M",
            Tool::Zoom => "Y",
            Tool::Velocity => "V",
            Tool::Text => "Shift+T",
            Tool::Fade => "A",
            Tool::Marquee => "R",
            Tool::Solo => "S",
            Tool::AutoSelect => "U",
            Tool::AutoCurve => "W",
            Tool::Flex => "X",
            Tool::Gain => "G",
            Tool::Finger => "F",
            Tool::Quantize => "Q",
            Tool::Brush => "B",
            Tool::Slip | Tool::Rotate => "",
        }
    }
    /// Nome stabile (per le impostazioni).
    pub fn id(self) -> &'static str {
        match self {
            Tool::Pointer => "Pointer",
            Tool::Pencil => "Pencil",
            Tool::Eraser => "Eraser",
            Tool::Scissors => "Scissors",
            Tool::Glue => "Join",
            Tool::Mute => "Mute",
            Tool::Zoom => "Zoom",
            Tool::Velocity => "Velocity",
            Tool::Text => "Text",
            Tool::Fade => "Fade",
            Tool::Marquee => "Marquee",
            Tool::Solo => "Solo",
            Tool::AutoSelect => "AutoSelect",
            Tool::AutoCurve => "AutoCurve",
            Tool::Flex => "Flex",
            Tool::Gain => "Gain",
            Tool::Slip => "Slip",
            Tool::Rotate => "Rotate",
            Tool::Finger => "Finger",
            Tool::Quantize => "Quantize",
            Tool::Brush => "Brush",
        }
    }
    pub fn from_id(s: &str) -> Option<Tool> {
        Tool::TIMELINE.iter().chain(Tool::PIANO.iter()).copied().find(|t| t.id() == s)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RenameTarget {
    Marker(u64),
    Section(u64),
    Track(u64),
    Region(u64),
}

/// Selezione dello strumento Selezione (Marquee): intervallo di tempo su alcune tracce.
#[derive(Clone, Debug, PartialEq)]
pub struct MarqueeSel {
    pub start: u64,
    pub end: u64,
    pub tracks: Vec<u64>,
}

pub use crate::newtrack::NewTracksDialog;

/// Trascinamento di un'intestazione (riordino; Alt = copia con lo stesso channel strip).
#[derive(Clone, Debug)]
pub struct HeaderDrag {
    pub track: u64,
    pub copy: bool,
}

/// Appunti di Sonora (Copia/Taglia/Incolla).
#[derive(Clone)]
pub enum Clipboard {
    /// Regioni con la traccia di provenienza.
    Regions(Vec<(u64, Region)>),
    /// Note con `start` relativo alla prima.
    Notes(Vec<engine::Note>),
    /// Accordi della traccia Accordi con `tick` relativo al primo.
    Chords(Vec<engine::ChordMark>),
}

/// Istantanea del mixer per l'annulla separato (mixer + plug-in, come in Logic).
#[derive(Clone)]
pub struct MixerSnapshot {
    pub tracks: Vec<MixerTrackSnap>,
    pub master_inserts: Vec<engine::PluginRef>,
    pub master_volume_db: f32,
}

#[derive(Clone)]
pub struct MixerTrackSnap {
    pub id: u64,
    pub volume_db: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    pub inserts: Vec<engine::PluginRef>,
    pub sends: Vec<engine::BusSend>,
    pub fx: engine::FxSettings,
    pub output: engine::Output,
    pub input_format: engine::InputFormat,
    pub auto_mode: engine::AutoMode,
}

impl MixerSnapshot {
    pub fn capture(p: &Project) -> MixerSnapshot {
        MixerSnapshot {
            tracks: p.tracks.iter().map(|t| MixerTrackSnap {
                id: t.id,
                volume_db: t.volume_db,
                pan: t.pan,
                mute: t.mute,
                solo: t.solo,
                inserts: t.inserts.clone(),
                sends: t.sends.clone(),
                fx: t.fx.clone(),
                output: t.output,
                input_format: t.input_format,
                auto_mode: t.auto_mode,
            }).collect(),
            master_inserts: p.master_inserts.clone(),
            master_volume_db: p.master_volume_db,
        }
    }

    /// Nome del passo (per «Annulla mixer Audio 1: Pan»): primo parametro diverso da `p`.
    pub fn describe(&self, p: &Project) -> Option<String> {
        for s in &self.tracks {
            let Some(t) = p.track(s.id) else { continue };
            let what = if (s.pan - t.pan).abs() > 1e-6 {
                "Pan"
            } else if (s.volume_db - t.volume_db).abs() > 1e-6 {
                tx("Volume", "Volume")
            } else if s.mute != t.mute {
                tx("Muto", "Mute")
            } else if s.solo != t.solo {
                tx("Assolo", "Solo")
            } else if s.inserts != t.inserts || s.fx != t.fx {
                tx("Plugin", "Plug-in")
            } else if s.sends != t.sends {
                tx("Mandata", "Send")
            } else if s.output != t.output {
                tx("Uscita", "Output")
            } else if s.input_format != t.input_format {
                tx("Formato ingresso", "Input Format")
            } else if s.auto_mode != t.auto_mode {
                tx("Automazione", "Automation")
            } else {
                continue;
            };
            return Some(format!("{}: {what}", t.name));
        }
        if self.master_inserts != p.master_inserts || (self.master_volume_db - p.master_volume_db).abs() > 1e-6 {
            return Some("Stereo Out".into());
        }
        None
    }

    /// Ripristina solo le tracce indicate.
    pub fn restore_tracks(&self, p: &mut Project, ids: &[u64]) {
        let only = MixerSnapshot { tracks: self.tracks.iter().filter(|t| ids.contains(&t.id)).cloned().collect(), master_inserts: p.master_inserts.clone(), master_volume_db: p.master_volume_db };
        only.restore(p);
    }

    pub fn restore(&self, p: &mut Project) {
        for snap in &self.tracks {
            if let Some(t) = p.track_mut(snap.id) {
                t.volume_db = snap.volume_db;
                t.pan = snap.pan;
                t.mute = snap.mute;
                t.solo = snap.solo;
                t.inserts = snap.inserts.clone();
                t.sends = snap.sends.clone();
                t.fx = snap.fx.clone();
                t.output = snap.output;
                t.input_format = snap.input_format;
                t.auto_mode = snap.auto_mode;
            }
        }
        p.master_inserts = self.master_inserts.clone();
        p.master_volume_db = self.master_volume_db;
    }
}

pub struct SonoraApp {
    pub project: Project,
    pub path: Option<PathBuf>,
    pub audio: Audio,
    pub plugins: PluginHost,
    pub midi: MidiIn,
    pub midi_out: crate::midi::MidiOut,
    /// Registrazioni MIDI in corso (una per traccia).
    pub recorders: Vec<Recorder>,
    pub audio_rec: Option<crate::audiorec::AudioRecorder>,
    /// Impostazioni > Registrazione.
    pub rec_prefs: engine::RecordingPrefs,
    /// Ingresso ascoltato in riproduzione (flashback, punch rapido).
    pub input_history: crate::audiorec::InputHistory,
    /// Registrazione in corso o appena fatta: punto di partenza, posizione a cui tornare,
    /// regioni preesistenti e stato precedente (per scartarla).
    pub rec_start: f64,
    pub rec_return: f64,
    pub rec_before: std::collections::HashSet<u64>,
    rec_undo: Option<Project>,
    /// Spot Erase attivo.
    pub spot_erase: bool,
    /// Passaggio del ciclo per l'acquisizione flashback.
    pub flash_cycle: usize,
    /// Eventi MIDI suonati a trasporto fermo (acquisizione flashback in modalità interrotta).
    pub flash_stop: Vec<(std::time::Instant, engine::RecordedEvent)>,
    /// Riproduzioni già acquisite (audio).
    pub flash_done: Vec<usize>,
    /// Registrazione ritmo libera in corso e finestra finale (regioni registrate).
    pub free_tempo: Option<crate::freetempo::FreeTempo>,
    pub free_tempo_dialog: Option<Vec<u64>>,
    /// Finestra Impostazioni > Registrazione.
    pub show_rec_settings: bool,
    /// Porte MIDI di uscita disponibili.
    pub midi_out_ports: Vec<String>,
    /// Tempo all'inizio della registrazione (per registrare le modifiche al tempo).
    rec_bpm: Option<f64>,
    /// Ultima selezione a cornice usata per il punch automatico.
    pub last_punch_marquee: Option<(u64, u64)>,
    /// Libreria loop, Browser Loop e finestra "Aggiungi alla libreria loop".
    pub loops: crate::looplib::LoopLibrary,
    pub loopb: crate::loopbrowser::LoopBrowserState,
    /// Browser unico di Logic 13 (sessione 24).
    pub br13: crate::browser13::BrowserState,
    pub add_loop_dialog: Option<crate::looplib::AddLoopDialog>,
    /// Take o comp da rinominare (finestra).
    pub take_rename: Option<(u64, engine::TakeItem, String)>,
    /// Pulsante Assolo della barra di controllo, Blocco assolo e regioni in assolo.
    pub solo_mode: bool,
    pub solo_lock: bool,
    pub solo_locked: Vec<u64>,
    pub sent_solo: Option<Vec<u64>>,
    /// Accordatore aperto e ingresso a trasporto fermo.
    pub show_tuner: bool,
    /// Accordatore (manuale degli effetti, «Tuner»): intonazione di riferimento del La (410…470 Hz,
    /// passi di 0,1; default 440), vista verticale, dimensione (0 piccola, 1 media, 2 grande) e
    /// Mute (silenzia il canale attivo).
    pub tuner: crate::modes::TunerState,
    pub show_project_audio: bool,
    pub pending_import: Option<crate::importers::PendingImport>,
    pub import_set_rate: bool,
    pub import_audio_mode: u8,
    pub import_target: (Option<u64>, u64),
    pub import_logic_opts: (bool, bool, bool),
    pub tuner_idle_sent: bool,
    /// Tastiera a schermo e tastiera di inserimento step.
    pub show_keyboard: bool,
    /// Finestra ▸ Nascondi/Mostra tutte le finestre dei plugin (V): stato globale nascosto.
    pub plugins_hidden: bool,
    pub show_step_keyboard: bool,
    pub kb: crate::keyboards::KeyboardState,
    /// Superficie sonora di Logic 13 (sessione 25).
    pub ps: crate::playsurface::PsState,
    /// Spot Erase: note tenute e ultima posizione controllata.
    pub spot_held: Vec<u8>,
    pub spot_last: Option<f64>,
    pub audio_prefs: crate::audio::AudioPrefs,
    pub show_audio_settings: bool,
    /// Editor dell'accordo aperto: (id, fondamentale, tipo, basso).
    pub chord_edit: Option<u64>,
    pub chord_text: String,
    /// Ingresso MIDI dell'editor degli accordi attivo e accordo appena suonato.
    pub chord_midi: bool,
    pub chord_from_midi: Option<engine::ChordSpec>,
    chord_held: Vec<u8>,
    /// Note da spegnere più tardi (anteprime).
    pub pending_note_offs: Vec<(std::time::Instant, u64, u8)>,
    /// Elementi selezionati nelle tracce globali (Canc li elimina).
    pub selected_section: Option<u64>,
    pub selected_marker: Option<u64>,
    pub selected_chord: Option<u64>,
    /// Accordi selezionati insieme (Shift+clic, gruppi).
    pub selected_chords: Vec<u64>,
    /// Accordo appena creato con Tab nella finestra Modifica accordo.
    pub chord_tab_new: Option<u64>,
    /// Apertura (Some(id)) o chiusura (None) di una cartella da eseguire al prossimo frame.
    pub folder_op: Option<Option<u64>>,
    /// Traccia da cui è partito il trascinamento delle regioni in corso.
    pub drag_origin_track: Option<u64>,
    /// Mostra Flex (Ctrl+F): pulsanti Flex nelle intestazioni e vista Flex sulle regioni.
    pub show_flex: bool,
    /// Regioni in attesa dell'analisi del tempo per applicare Smart Tempo.
    pub smart_tempo_pending: Vec<u64>,
    /// Regioni in attesa del rilevamento loop all'importazione (Fase 26).
    pub loop_pending: Vec<u64>,
    /// Stato del pannello Stem Splitter (Fase 26).
    pub stem: crate::stemwin::StemState,
    /// Stato dell'editor Traccia audio.
    pub ate: crate::ate::AteState,
    /// Menu contestuale Flex aperto: (regione, marcatore).
    pub flex_menu: Option<(u64, Option<u64>)>,
    /// Alt premuto all'inizio del trascinamento di una sezione: copia.
    pub section_copy: bool,
    pub sig_dialog: Option<crate::timeline::SigDialog>,
    pub show_browser: bool,
    pub browser: crate::browser::BrowserState,
    /// Tracce selezionate (Ctrl/Shift+clic sull'intestazione).
    pub track_sel: Vec<u64>,
    /// Freeze o bounce richiesti dall'interfaccia (eseguiti a inizio fotogramma).
    pub pending_freeze: Option<u64>,
    pub pending_bounce: Option<u64>,
    /// Editor audio in basso: 0 = Traccia, 1 = Flex Pitch, 2 = File.
    pub audio_editor_mode: u8,
    /// Nota selezionata nel Flex Pitch: (file, inizio).
    pub flex_note_sel: Option<(u64, u64)>,
    /// Selezione nell'editor del file audio: (file, inizio, fine) in campioni.
    pub file_sel: Option<(u64, usize, usize)>,
    /// Editor file audio: unità del righello (0 campioni, 1 min:sec:ms, 2 SMPTE, 3 misure/battiti),
    /// modalità transienti, ampiezza in valori, operazione scelta dai menu, backup.
    pub file_units: u8,
    pub file_transients: bool,
    pub file_amp_values: bool,
    pub file_op: Option<crate::wave::FileOp>,
    pub file_backup: Option<(u64, u64)>,
    /// Finestra di plug-in aperta (una sola alla volta, come in Logic).
    pub plugin_win: Option<crate::pluginwin::PluginWin>,
    /// Ultima posizione della finestra di plug-in, per riaprirla dov'era.
    pub plugin_win_rect: Option<egui::Rect>,
    /// La finestra di plug-in è appena stata aperta: applica la posizione memorizzata.
    pub plugin_win_fresh: bool,
    /// Posizione che ogni plug-in aveva l'ultima volta (B-062).
    pub plugin_win_places: std::collections::HashMap<crate::pluginwin::PluginWin, [f32; 2]>,
    /// Preset dell'utente caricato in ogni plug-in aperto in questa sessione.
    pub plugin_preset: std::collections::HashMap<crate::pluginwin::PluginWin, String>,
    /// Zoom dell'editor del plug-in (menu Vista, 50–200 %).
    pub plugin_zoom: u16,
    /// L'editor nativo del plug-in esterno è stato aperto dalla vista Editor.
    pub plugin_ext_editor: bool,
    /// Ultimo stato della finestra scritto nel progetto (percorso, stato) per riaprirla al caricamento.
    pub plugin_win_synced: (Option<PathBuf>, Option<engine::PluginWindowState>),
    pub plugin_win_synced_once: bool,
    /// Link della finestra del plug-in: il contenuto cambia nella stessa finestra.
    pub plugin_link: bool,
    /// Intestazione della finestra del plug-in nascosta.
    pub plugin_header_hidden: bool,
    /// Vista della finestra del plug-in (Editor o Controlli).
    pub plugin_view: crate::pluginwin::View,
    /// Appunti delle impostazioni dei plug-in (Copia/Incolla).
    pub clip_fx: Option<engine::audiofx::AudioFx>,
    pub clip_eq: Option<engine::chaneq::ChannelEq>,
    pub clip_inst: Option<engine::Instrument>,
    /// Storia per Annulla/Ripristina/Confronta della finestra di plug-in aperta.
    pub hist_fx: Option<crate::pluginwin::Hist<engine::audiofx::AudioFx>>,
    pub hist_eq: Option<crate::pluginwin::Hist<engine::chaneq::ChannelEq>>,
    pub hist_inst: Option<crate::pluginwin::Hist<engine::Instrument>>,
    was_playing: bool,
    pub(crate) capture_buf: Vec<engine::RecordedEvent>,
    pub note_repeat: bool,
    pub repeat_rate: u64,
    pub repeat_gate: f32,
    pub step_input: bool,
    step_pos: Option<u64>,
    step_held: usize,
    pub device_lists: Option<crate::audioprefs::DeviceLists>,
    pub pool: crate::audiopool::AudioPool,
    /// Traccia e posizione sotto il puntatore mentre si trascinano file sulla timeline.
    pub drop_target: Option<(Option<u64>, u64)>,
    pub show_plugin_manager: bool,
    rec_seen_playing: bool,
    /// Ultima versione inviata al motore.
    pub sent: Project,
    pub saved: Project,
    pub undo: Vec<Project>,
    /// Impronta delle regioni Session Player (lunghezza, accordi) per rigenerarle quando cambiano.
    pub sp_fingerprints: std::collections::HashMap<u64, u64>,
    /// Ultima regione selezionata vista dall'editor (per aprire l'editor Session Player).
    pub sp_last_sel: Option<u64>,
    /// Editor Session Player: scheda (Principale, Dettagli, Manuale), corsia accordi, appunti dei
    /// parametri e "Mantieni le impostazioni quando cambi stile".
    pub sp_tab: u8,
    pub sp_show_chords: bool,
    pub sp_clipboard: Option<engine::model::SessionPlayerParams>,
    pub sp_keep_settings: bool,
    /// Editor Session Player: strumenti «Clic sinistro»/«Comando-clic» (AX: Puntatore, Matita),
    /// Allinea (AX: Battito), zoom orizzontale automatico (AX: acceso) e cursore (AX 0,485),
    /// anteprima della regione, «Cambia patch», nome del preset da salvare, appunti degli accordi.
    pub sp_tools: (Tool, Tool),
    pub sp_snap: crate::snap::Snap,
    pub sp_auto_zoom: bool,
    pub sp_hzoom: f32,
    pub sp_preview: Option<crate::sessionplayer::SpPreview>,
    pub sp_change_patch: bool,
    pub sp_save_name: Option<String>,
    pub sp_chord_clip: Option<Vec<(u64, u64, String)>>,
    /// Scheda Manuale del Session Player: pagina e motivo copiati (menu Azione).
    pub sp_page_clip: Option<Vec<Vec<bool>>>,
    pub sp_pattern_clip: Option<(Vec<Vec<bool>>, u16)>,
    pub redo: Vec<Project>,
    /// Pila annulla separata per il mixer (annulla separato mixer e plug-in, come in Logic).
    pub mixer_undo: Vec<MixerSnapshot>,
    pub mixer_redo: Vec<MixerSnapshot>,
    /// Stato prima dell'interazione corrente (per raggruppare i trascinamenti).
    pending_undo: Option<Project>,

    pub selected_track: Option<u64>,
    pub selected_region: Option<(u64, u64)>,
    pub selected_notes: Vec<usize>,
    /// Regioni selezionate (id); `selected_region` è quella principale (piano roll, inspector).
    pub region_sel: Vec<u64>,
    pub tool: Tool,
    pub pr_tool: Tool,
    /// Strumento Comando-clic (Ctrl+clic).
    pub cmd_tool: Tool,
    /// Menu Strumenti aperto (con T) per la timeline o per il piano roll.
    pub tool_menu: Option<(egui::Pos2, bool)>,
    pub show_global: bool,
    pub ui_zoom_set: bool,
    pub ui_zoom_last: f32,
    /// Tracce globali visibili: arrangiamento, marker, accordi, trasposizione, tempo, metrica.
    pub global_rows: [bool; 7],
    /// Altezza delle righe delle tracce globali (0 = predefinita).
    pub global_heights: [f32; 7],
    pub rename: Option<(RenameTarget, String)>,
    pub lcd_mode: u8,
    /// Dopo uno spostamento del cursore, la vista lo rende visibile.
    pub reveal_playhead: bool,
    pub show_inspector: bool,
    pub show_library: bool,
    pub show_io_labels: bool,
    pub io_labels_tab: u8,
    pub show_auto_event_list: bool,
    /// Mostra la griglia Live Loops al posto dell'area tracce.
    pub show_live_loops: bool,
    /// Scena selezionata nell'UI Live Loops.
    pub ll_selected_scene: usize,
    /// Cella selezionata (scena, track_id).
    pub ll_selected_cell: Option<(usize, u64)>,
    /// Esecuzione Live Loops per traccia (non salvata, fuori dagli annullamenti).
    pub ll_play: crate::liveloops::LiveState,
    /// Trasporto appena avviato da una cella (il motore non segnala ancora la riproduzione).
    pub ll_starting: bool,
    /// Scena in corso di rinomina.
    pub ll_renaming: Option<usize>,
    /// Griglia Live Loops a tutta larghezza (altrimenti affiancata all'area tracce, come in Logic).
    pub ll_full_width: bool,
    /// Stato Live Loops già inviato al motore.
    ll_sent: Vec<(u64, crate::liveloops::LivePlay)>,
    /// Registrazione cella in corso.
    pub ll_cell_recording: bool,
    /// Registrazione in una cella: (scena, traccia, inizio quantizzato).
    pub ll_rec: Option<(usize, u64, u64)>,
    /// Celle disegnate in questo fotogramma (per il trascinamento delle regioni nelle celle).
    pub ll_cell_rects: Vec<(eframe::egui::Rect, usize, u64)>,
    /// Larghezza delle celle (pulsante ↔).
    pub ll_cell_w: f32,
    /// Live Loops: opzioni di vista, rinomina, appunti e registrazione continua.
    pub ll: crate::liveloops::LLView,
    /// Tracce con le celle attive (regioni dell'area Tracce inattive) e tracce che tornano alle
    /// regioni quando la cella si ferma.
    pub ll_cells_active: std::collections::HashSet<u64>,
    pub ll_regions_pending: std::collections::HashSet<u64>,
    /// Registrazione della performance Live Loops.
    pub ll_perf_enabled: bool,
    pub ll_perf_recording: bool,
    pub ll_perf_from: u64,
    pub ll_last_pos: u64,
    /// Celle selezionate con Maiusc (Invio le avvia insieme).
    pub ll_multi: Vec<(usize, u64)>,
    /// Cella copiata (Modifica ▸ Copia nella griglia).
    pub ll_clipboard: Option<engine::LiveCell>,
    /// Celle in coda (Alt+clic): partono all'avvio della riproduzione o con Invio.
    pub ll_queue: Vec<(usize, u64)>,
    /// Posizione d'interruzione di ogni cella (Riproduci da: Posizione di interruzione).
    pub ll_stop_pos: std::collections::HashMap<(usize, u64), u64>,
    pub ll_was_playing: bool,
    /// Scena selezionata con il clic sul nome (frecce, Canc, Invio agiscono sulle scene).
    pub ll_scene_focus: bool,
    pub ll_scene_multi: Vec<usize>,
    pub detached_mixer: bool,
    pub detached_piano: bool,
    pub keys: crate::keys::KeyMap,
    pub bar_prefs: crate::controlbar::BarPrefs,
    pub screensets: crate::keys::Screensets,
    /// Area del piano roll nell'ultimo fotogramma (per il menu Strumenti).
    pub piano_area: Option<egui::Rect>,
    pub bottom: Option<BottomTab>,
    /// Allinea dell'area tracce.
    pub snap: crate::snap::Snap,
    /// Allinea del piano roll (separato, con i valori di nota).
    pub pr_snap: crate::snap::Snap,
    /// Piano roll: Vista > Imposta colore nota (0 regione, 1 velocity, 2 canale MIDI, 3 articolazione).
    pub pr_note_color: u8,
    /// Inspector locale del piano roll: velocity delle note nuove (cursore Velocity, 80 come in Logic).
    pub pr_velocity: u8,
    /// Potenza e swing della quantizzazione del tempo (inspector locale).
    pub pr_strength: u8,
    pub pr_swing: u8,
    /// Quantizza scala: tonica e minore (None = non attivo).
    pub pr_scale: Option<(u8, bool)>,
    /// Vista ▸ Link: il piano roll segue la selezione nell'area tracce.
    pub pr_link: bool,
    /// Vista ▸ Una traccia: mostra solo le regioni della stessa traccia.
    pub pr_one_track: bool,
    /// Vista ▸ Nascondi inspector locale.
    pub pr_hide_inspector: bool,
    /// Nomi percussioni ed etichette delle note (Vista del piano roll).
    pub pr_note_labels: bool,
    /// Piano roll e Partitura (audit 20/11): stati dei menu locali e dei pulsanti della barra.
    pub ed: crate::editorparity::EdState,
    /// Inspector del piano roll ▸ «Allinea alla scala».
    pub pr_snap_scale: bool,
    /// Definisci come nota di default: durata delle note nuove (None = la griglia).
    pub pr_default_len: Option<u64>,
    /// Area di unione delle patch della Libreria (None = chiusa).
    pub patch_merge: Option<crate::library::MergeParts>,
    /// Articolazione delle note nuove (0 = nessuna).
    pub pr_art: u8,
    /// Trascina (modo di trascinamento delle regioni).
    pub drag_mode: DragMode,
    /// Modificatori della tastiera nel fotogramma corrente (per Allinea).
    pub mods: egui::Modifiers,
    /// Ultima posizione nota del puntatore (per capire su quale area agiscono i comandi).
    pub last_pointer: Option<egui::Pos2>,
    /// Guida di allineamento da disegnare in questo fotogramma (tick).
    pub align_guide: Option<u64>,
    /// Avvio: è aperta solo la finestra "Scegli un progetto".
    pub startup: bool,
    /// Aiuto rapido.
    pub qh: crate::quickhelp::QuickHelp,
    /// Barra strumenti (Vista > Mostra barra strumenti).
    pub show_toolbar: bool,
    /// Opzioni dei pulsanti Interrompi/Riproduci/Registra/Ciclo.
    pub topts: crate::transportopts::TransportOpts,
    /// Ultima posizione da cui è partita la riproduzione.
    pub last_locate: Option<u64>,
    /// Firma della selezione (per Imposta localizzatori automaticamente).
    pub sel_sig: u64,
    /// Regioni importate in attesa del tempo rilevato (Flex Time per l'audio importato).
    pub pending_flex_import: Vec<u64>,
    /// Sotto-scheda dell'editor MIDI: 0 = Piano Roll, 1 = Step Editor.
    pub pr_editor_tab: u8,
    /// Valore di quantizzazione del piano roll (Quantizza tempo dell'inspector locale).
    pub pr_grid: Grid,

    pub px_per_beat: f32,
    pub scroll_x: f32,
    pub track_height: f32,
    pub pr_px_per_beat: f32,
    pub pr_scroll_x: f32,
    pub pr_key_height: f32,

    pub musical_typing: bool,
    pub typing_octave: i32,
    typing_held: Vec<(Key, u64, u8)>,
    pub follow_playhead: bool,

    pub meters: Vec<(f32, f32)>,
    /// Fase 17: panner surround, misuratori multicanale, assegnazioni I/O.
    pub surpan: crate::surpan::SurPanState,
    /// Sincronizzazione esterna (MTC, MIDI Clock, MMC) — Fase 18.
    pub sync: crate::syncio::SyncState,
    /// Filmato (Fase 18): finestra, traccia, cache dei fotogrammi, Impostazioni ▸ Filmato.
    pub movie: crate::movie::MovieState,
    /// Fase 19: impostazioni dell'app, finestra Impostazioni, superfici di controllo (opzioni).
    pub prefs: crate::prefs::Prefs,
    pub prefswin: crate::prefswin::PrefsWin,
    pub cs: crate::csprefs::CsPrefs,
    /// Fase 20: superfici di controllo e assegnazioni dei controller (stato dell'interfaccia).
    pub ctl: crate::ctlsurf::CtlState,
    /// Finestre di messaggio interne (non bloccanti, confermabili dalla superficie).
    pub msgbox: crate::msgbox::MsgBoxes,
    /// Audio del filmato e marcatori di taglio scena (Fase 18, agente C).
    pub movie_audio: crate::movieaudio::MovieAudioState,
    pub master_meter: (f32, f32),
    pub status: String,
    pub timeline_drag: timeline::DragState,
    pub piano_drag: piano::DragState,
    pub audition: Option<(u64, u8)>,
    pub audition_at: std::time::Instant,
    pub history_jump: bool,
    pub pending_track_delete: Vec<u64>,
    pub clipboard: Option<Clipboard>,
    /// Automazione visibile nell'area delle tracce (tasto A).
    pub show_automation: bool,
    /// Traccia ▸ Mostra traccia uscita: righe Stereo Out e Master in fondo alle tracce.
    pub show_output_track: bool,
    /// Sonora ▸ Informazioni su Sonora.
    pub splash_about: bool,
    /// Impostazioni ▸ MIDI…
    pub show_midi_settings: bool,
    /// Editor Smart Tempo aperto.
    pub show_smart_tempo: bool,
    /// Finestra "Operazioni sul ritmo" aperta.
    pub show_tempo_ops: bool,
    /// Operazioni sul ritmo: valori correnti.
    pub tempo_op_mode: u8,
    pub tempo_ops: Option<crate::tempoops::TempoOps>,
    /// Set di trasformazioni creati dall'utente (finestra Trasforma).
    pub transform_sets: Vec<crate::midixform::TransformSet>,
    /// Editor step: set di corsie (0 = Automatico), corsia selezionata, set dell'utente, appunti.
    pub se_set: usize,
    /// Step Sequencer: Browser motivi e ascolto della riga.
    pub seq_browser: bool,
    pub seq_audition: Option<(u64, u8, std::time::Instant)>,
    /// Step sequencer: stato dell'editor (stepseq.rs).
    pub ss: crate::stepseq::SsState,
    /// Step sequencer: il motivo non sta tutto nella vista (Ampiezza dello step attiva).
    pub ss_can_page: bool,
    /// Smart Controls: inspector, Master, scheda, controllo selezionato, Confronta, percentuale,
    /// apprendimento del controller esterno, appunti della mappatura.
    pub smart_insp: bool,
    pub smart_master: bool,
    pub smart_tab: u8,
    pub smart_sel: usize,
    pub smart_compare: Option<Vec<(engine::AutoParam, f32)>>,
    pub smart_compare_on: bool,
    pub smart_pct: bool,
    pub smart_learn: Option<usize>,
    pub smart_param_learn: Option<usize>,
    pub smart_learn_add: bool,
    pub smart_clip_all: Option<Vec<engine::SmartControl>>,
    pub smart_clip: Option<engine::SmartControl>,
    /// Valore del controllo all'inizio di una scrittura in Taglia/Relativa.
    pub auto_trim_ref: Vec<((u64, engine::AutoParam), f32)>,
    /// Area Automazione/MIDI del piano roll.
    pub pr_auto_area: bool,
    pub pr_auto_param: crate::pianoauto::AreaParam,
    pub pr_auto_track: bool,
    pub se_lane: usize,
    pub se_sets: Vec<crate::stepeditor::LaneSet>,
    pub se_clip: Option<crate::stepeditor::Lane>,
    pub se_hide_inspector: bool,
    pub se_renaming: bool,
    /// Step Editor: Definizione automatica, Fissa valore (valore preimpostato) e tutte le corsie selezionate.
    pub se_auto_define: bool,
    pub se_fix: Option<f32>,
    pub se_all_lanes: bool,
    pub tempo_interp: Option<crate::tempoops::Interpreter>,
    interp_sent: Option<u64>,
    /// Smart Controls: mappatura selezionata nell'inspector, grafico aperto (traccia, controllo,
    /// mappatura) e grafico copiato.
    pub smart_map_sel: usize,
    pub copy_midi: Option<crate::copymidi::CopyMidi>,
    pub pr_include_ctrl: bool,
    /// Maniglie tempo del piano roll e intervallo (tick relativi alla regione).
    pub pr_time_handles: bool,
    pub pr_th: Option<(u64, u64)>,
    /// Partitura: Inserimento diatonico, intestazioni delle regioni, scorrimento in riproduzione.
    pub score_diatonic: bool,
    /// Simboli della partitura selezionati e trascinamento verticale (indice, dy iniziale, y del clic).
    pub score_mark_sel: Vec<usize>,
    pub score_mark_drag: Option<(Vec<(usize, f32)>, f32)>,
    pub score_region_headers: bool,
    pub score_scroll_play: bool,
    pub smart_graph: Option<(u64, usize, usize)>,
    pub smart_graph_clip: Option<Vec<(f32, f32)>>,
    pub tempo_op_bpm: f64,
    pub tempo_op_bpm_to: f64,
    pub tempo_op_scale: f64,
    /// Punto del tempo trascinato nell'editor Ritmo smart.
    pub st_drag: Option<usize>,
    /// Traccia Beat Mapping visibile.
    pub show_beat_map: bool,
    /// Score Editor: finestra staccata.
    pub show_score_editor: bool,
    /// Score Editor: modalità vista.
    pub score_view: engine::ScoreViewMode,
    /// Score Editor: Part Box aperta.
    pub score_part_box: bool,
    /// Inspector della partitura, filtro e scheda delle Impostazioni progetto ▸ Partitura.
    pub score_insp: bool,
    pub score_filter: u8,
    pub score_cfg_tab: u8,
    /// Score Editor: mostra automazione nel pentagramma.
    pub score_show_auto: bool,
    /// Partitura (vista lineare): punti (tick, x a schermo) delle misure disegnate, per tracce
    /// globali e corsia di automazione allineate alle misure della partitura.
    pub score_warp: Vec<(f64, f32)>,
    /// Score Editor: simbolo selezionato nella Part Box.
    pub score_tool: Option<engine::ScoreSymbol>,
    /// Simbolo trascinato dalla tavolozza del Riquadro parti e rilascio in attesa (simbolo,
    /// punto, fotogramma): lo consuma la partitura sotto il punto.
    pub score_drag_sym: Option<engine::ScoreSymbol>,
    pub score_drop: Option<(engine::ScoreSymbol, eframe::egui::Pos2, u64)>,
    /// Finestra della pausa di più misure (indice del simbolo).
    pub score_multirest_dlg: Option<usize>,
    /// Score Editor: indice del testo in modifica.
    pub score_editing_text: Option<usize>,
    /// Zoom della partitura.
    pub score_zoom: f32,
    /// Note selezionate nella partitura (anche di più regioni e tracce).
    pub score_sel: Vec<crate::notation::NoteRef>,
    /// Nota trascinata: riferimento, altezza e inizio originali, punto di partenza.
    pub score_drag: Option<(crate::notation::NoteRef, u8, u64, eframe::egui::Pos2)>,
    /// Libreria griglie di accordi.
    pub show_chord_grid_lib: bool,
    /// Griglia di accordi selezionata nella libreria.
    pub chord_grid_sel: Option<usize>,
    /// Impostazioni partitura del progetto.
    pub show_score_settings: bool,
    /// Finestra stili di rigo.
    pub show_staff_styles: bool,
    /// Stile di rigo selezionato.
    pub staff_style_sel: Option<usize>,
    /// Finestra Score Set.
    pub show_score_sets: bool,
    /// Score Set selezionato.
    pub score_set_sel: Option<usize>,
    /// Dialogo di stampa.
    pub show_print: bool,
    /// Finestra esportazione MusicXML.
    pub show_musicxml_export: bool,
    /// Export selezione come audio.
    pub show_export_sel_audio: bool,
    /// Export progetto come AAF.
    pub show_export_aaf: bool,
    /// Export progetto come FCPXML.
    pub show_export_fcpxml: bool,
    /// Import MusicXML.
    pub show_import_musicxml: bool,
    /// Condivisione: esporta su disco.
    pub show_share_disk: bool,
    /// Condivisione: formato (0=WAV, 1=AIFF, 2=MP3, 3=FLAC).
    pub share_format: u8,
    /// Condivisione: bit depth.
    pub share_bits: u16,
    /// Condivisione: nome del file.
    pub share_name: String,
    /// Condivisione: qualità MP3 (0=128, 1=192, 2=256, 3=320).
    pub share_mp3_quality: u8,
    /// Condivisione: normalizza.
    pub share_normalize: bool,
    /// Export: includi file audio.
    pub share_include_audio: bool,
    /// Export: includi automazione.
    pub share_include_auto: bool,
    /// Import MusicXML: percorso file.
    pub share_import_path: String,
    /// Import MusicXML: sostituisci contenuto.
    pub share_import_replace: bool,
    /// Traccia ▸ Tracce globali ▸ Configura tracce globali…
    pub global_config: bool,
    /// Traccia ▸ Tracce globali ▸ Mostra traccia globale singola.
    pub global_single: bool,
    /// Riga mostrata con la traccia globale singola (indice di `global_rows`).
    pub global_single_row: usize,
    /// Vista ▸ Personalizza barra strumenti…
    pub toolbar_custom: bool,
    /// Vista ▸ Mostra/Nascondi Barra di controllo.
    pub show_control_bar: bool,
    /// Mix ▸ Cerca e aggiungi plugin…: testo cercato.
    pub plugin_search: Option<String>,
    /// Posizioni delle regioni all'inizio di un trascinamento (automazione che segue le regioni).
    pub move_auto_snap: Option<crate::automenu::RegionPos>,
    /// Punti di automazione selezionati: (traccia, parametro, tick).
    pub auto_sel: Vec<(u64, engine::AutoParam, u64)>,
    pub auto_drag: Option<crate::automation::AutoDrag>,
    /// Parametri toccati adesso (Touch) e agganciati (Latch) durante la scrittura.
    pub auto_touch: Vec<(u64, engine::AutoParam)>,
    pub auto_latch: Vec<(u64, engine::AutoParam)>,
    /// Ultimo tick scritto per parametro.
    pub auto_last: Vec<((u64, engine::AutoParam), u64)>,
    pub auto_read_pos: f64,
    /// Curve prima del tocco (per tornare a seguirle al rilascio in Touch).
    pub auto_orig: Vec<((u64, engine::AutoParam), engine::AutoLane)>,
    auto_overrides_sent: Vec<(u64, engine::AutoParam)>,
    /// Parametri dei plug-in già letti (per i menu dell'automazione e le Smart Controls).
    pub param_cache: std::collections::HashMap<u64, Vec<vst3host::ParamInfo>>,
    /// Vista del mixer: 0 = Singolo, 1 = Tracce, 2 = Tutti.
    pub mixer_view: u8,
    /// Mandate sui fader: bus della mandata che i fader mostrano e regolano (None = spento) e
    /// ultimo bus scelto (per riaccendere con l'interruttore).
    pub sof: Option<u8>,
    pub sof_last: Option<u8>,
    /// Mixer con le channel strip larghe (default di Logic nell'audit: strette).
    pub mixer_wide: bool,
    /// Quote delle sezioni delle due strip dell'Inspector (allineate fra loro).
    pub inspector_sec: [f32; crate::mixer::SEC_COUNT],
    pub mixer_align: f32,
    pub inspector_align: f32,
    pub mixer_align_next: f32,
    /// Colonna etichette condivisa del mixer: quota verticale di ogni sezione rispetto
    /// all'inizio del channel strip (NaN = sezione assente), e lo stesso valore calcolato
    /// in questo fotogramma.
    pub mixer_sec_align: [f32; crate::mixer::SEC_COUNT],
    pub mixer_sec_next: [f32; crate::mixer::SEC_COUNT],
    /// Inizio (assoluto) del channel strip in disegno, per allineare le sezioni.
    pub mixer_strip_top: f32,
    /// Filtri del mixer: audio, strumenti, aux, VCA.
    /// Filtri del mixer: Audio, Strum., Aux, Bus, Ingresso, Uscita, Master/VCA, MIDI.
    pub mixer_filter: [bool; 8],
    /// Mixer ▸ Vista ▸ Nascondi legenda (etichette delle sezioni).
    pub mixer_legend_hidden: bool,
    /// Mixer ▸ Vista ▸ Scorri automaticamente fino alla selezione.
    pub mixer_autoscroll: bool,
    /// Mixer ▸ Vista: filtri della vista Tracce, Fader lunghi, componenti della channel strip.
    pub mixer_vopt: crate::mixmenus::MixView,
    /// Mixer ▸ Vista ▸ Scorri fino a: tipo di channel strip da portare in vista.
    pub mixer_scroll_kind: Option<usize>,
    /// Finestra Configura componenti channel strip (⌥X).
    pub mixer_components_win: bool,
    /// Mixer ▸ Modifica ▸ Copia: impostazioni del channel strip copiate.
    pub mixer_clip: Option<engine::Track>,
    /// Ultimo canale portato in vista nel mixer.
    pub mixer_scroll_to: Option<u64>,
    /// Analisi dei transienti in corso per attivare il Flex di una traccia.
    pub flex_analysis: Option<crate::flexview::FlexAnalysis>,
    /// Finestra delle impostazioni del gruppo aperta.
    pub group_settings: Option<u8>,
    /// Impostazione channel strip copiata (Copia/Incolla impostazione channel strip).
    pub cs_clip: Option<engine::ChannelStripSetting>,
    /// Impostazione channel strip caricata per traccia (per successiva/precedente ed Elimina).
    pub cs_loaded: std::collections::HashMap<u64, usize>,
    /// Finestra Gruppi aperta.
    pub groups_win: bool,
    /// Finestra Binaural Panner aperta (traccia).
    pub binaural_win: Option<u64>,
    /// Finestra di uno slot Dual mono: letture dell'istanza destra (altrimenti sinistra).
    pub dual_side_r: bool,
    /// Gruppi ▸ Copia impostazioni.
    pub group_clip: Option<engine::Group>,
    /// Finestra di un effetto MIDI aperta: (traccia, slot).
    pub midi_fx_window: Option<(u64, usize)>,
    /// Dopo una copia si scrive un testo negli appunti di sistema: senza testo Windows non genera l'evento Incolla.
    clip_sync: bool,
    pub new_tracks: Option<NewTracksDialog>,
    /// Ultime scelte della finestra Crea nuova traccia.
    pub new_tracks_last: Option<NewTracksDialog>,
    /// Strumento Zoom: zoom e scorrimento di prima dell'ingrandimento (clic sullo sfondo = ritorno).
    pub zoom_tool_prev: Option<(f32, f32)>,
    /// Strumento Zoom in verticale: altezza delle tracce e scorrimento di prima, scorrimento da
    /// applicare, area tracce (y in alto, altezza, scorrimento attuale).
    pub zoom_tool_prev_v: Option<(f32, f32)>,
    pub zoom_vscroll_set: Option<f32>,
    pub zoom_vbody: (f32, f32, f32),
    pub marquee: Option<MarqueeSel>,
    /// Strumento Solo premuto: regione che suona da sola.
    pub solo_tool: Option<u64>,
    /// Finestra «Crea stack di tracce» aperta con il tipo scelto.
    pub stack_dialog: Option<engine::StackKind>,
    last_title: String,
    /// Ultima traccia con il fuoco comunicata al motore.
    focus_sent: u64,
    /// Guadagno d'ingresso inviato al motore (None = da inviare).
    pub input_gain_sent: Option<Vec<f32>>,
    /// Toggle Hide View (H): le tracce nascoste sono visibili con il pulsante H.
    pub hide_view: bool,
    /// Tracce in solo da richiamare con Clear/Recall Solo.
    pub solo_recall: Vec<u64>,
    /// Scorrimento sui pulsanti delle intestazioni: (pulsante, stato, tracce già cambiate).
    pub header_swipe: Option<(crate::trackhdr::Btn, bool, Vec<u64>)>,
    pub header_drag: Option<HeaderDrag>,
    pub show_header_config: bool,
    pub rename_many: Option<String>,
    pub rename_alt: Option<(u64, String)>,
    pub track_search: Option<String>,
    /// Traccia da rendere visibile nell'area delle tracce.
    pub reveal_track: Option<u64>,
    /// Impostazioni → Modifica.
    pub editing: crate::settings::EditingPrefs,
    /// Messaggio "traccia protetta/congelata" da mostrare.
    pub locked_notice: Option<String>,
    /// Pulsante Duplica configurato per copiare anche il contenuto.
    pub dup_button_content: bool,
    /// Finestre e pannelli della fase 5.
    pub win: crate::windows::WindowState,
    /// Fase 21: finestre dell'Environment MIDI.
    pub env: crate::envui::EnvUi,
    pub pm: crate::projmgmt::ProjectWindows,
    /// Tocchi del Tap Tempo.
    pub taps: Vec<std::time::Instant>,
    /// Finestra dei colori (Alt+C).
    pub win_color: bool,
    /// Traccia ▸ Assegna icona traccia… (finestra con la tavolozza).
    pub win_icon: bool,
    /// Aiuto ▸ Aiuto di Sonora.
    pub show_help: bool,
    /// Area con il fuoco della tastiera per i menu (chiavi di qh_area: «tracks», «piano», «mixer»…).
    pub kfocus: &'static str,
    /// Aree dell'ultimo fotogramma (per il fuoco dei menu).
    pub kf_areas: Vec<(egui::Rect, &'static str)>,
    /// Griglia prima di disattivare l'aggancio (Ctrl+G).
    /// Articulation Set Editor aperto per la traccia.
    pub art_editor: Option<u64>,
    pub art_tab: u8,
    /// Finestra Selection-Based Processing.
    pub sbp: Option<crate::sbp::Sbp>,
    /// Stato dei comandi di arrangiamento (valore di spostamento, sezione copiata, finestre).
    pub arr: crate::arrcmds::ArrState,
    pub sbp_visible: bool,
    /// Ultime opzioni usate in ogni finestra Bounce/Export.
    pub bounce_last: Vec<crate::bounce::BounceDialog>,
    pub bounce_dialog: Option<crate::bounce::BounceDialog>,
    pub aaf_dialog: Option<crate::aafexport::AafDialog>,
    pub proj_bounce: Option<crate::bounceproj::ProjectBounce>,
    pub proj_bounce_last: Option<crate::bounceproj::ProjectBounce>,
    /// Fase 17 (agente C): plug-in Dolby Atmos, effetti multicanale, ADM BWF.
    pub spatialui: crate::spatialui::SpatialUi,
}

impl SonoraApp {
    pub fn new(open: Option<PathBuf>) -> Self {
        let mut b = crate::splash::Boot::new(open);
        while b.step().is_some() {}
        Self::from_boot(b)
    }

    /// Crea l'app con quanto preparato durante la finestra di avvio.
    pub fn from_boot(b: crate::splash::Boot) -> Self {
        let crate::splash::Boot { startup_chooser, project, path, status, audio, midi, midi_out, plugins, .. } = b;
        let audio = audio.unwrap_or_else(|| Audio::start(Arc::new(project.clone()), &crate::settings::audio_prefs()));
        let audio_prefs = crate::settings::audio_prefs();
        let first_track = project.tracks.first().map(|t| t.id);
        let midi = midi.unwrap_or_else(MidiIn::new);
        let midi_out = midi_out.unwrap_or_else(crate::midi::MidiOut::new);
        let midi_out_ports = midi_out.port_names.clone();
        let plugins = plugins.unwrap_or_else(PluginHost::new);
        let mut app = SonoraApp {
            plugins,
            midi,
            midi_out,
            recorders: Vec::new(),
            audio_rec: None,
            rec_prefs: crate::settings::recording_prefs(),
            input_history: crate::audiorec::InputHistory::new(48000),
            rec_start: 0.0,
            rec_return: 0.0,
            rec_before: Default::default(),
            rec_undo: None,
            spot_erase: false,
            flash_cycle: 0,
            flash_stop: Vec::new(),
            flash_done: Vec::new(),
            free_tempo: None,
            free_tempo_dialog: None,
            show_rec_settings: false,
            midi_out_ports,
            loops: Default::default(),
            loopb: Default::default(),
            br13: Default::default(),
            add_loop_dialog: None,
            take_rename: None,
            last_punch_marquee: None,
            rec_bpm: None,
            solo_mode: false,
            solo_lock: false,
            solo_locked: Vec::new(),
            sent_solo: None,
            show_tuner: false,
            tuner: Default::default(),
            show_project_audio: false,
            pending_import: None,
            import_set_rate: true,
            import_audio_mode: 0,
            import_target: (None, 0),
            import_logic_opts: (true, true, true),
            tuner_idle_sent: false,
            show_keyboard: false,
            plugins_hidden: false,
            show_step_keyboard: false,
            kb: Default::default(),
            ps: Default::default(),
            spot_held: Vec::new(),
            spot_last: None,
            audio_prefs,
            show_audio_settings: false,
            chord_edit: None,
            chord_text: String::new(),
            chord_midi: false,
            chord_from_midi: None,
            chord_held: Vec::new(),
            pending_note_offs: Vec::new(),
            selected_section: None,
            selected_marker: None,
            selected_chord: None,
            selected_chords: Vec::new(),
            chord_tab_new: None,
            folder_op: None,
            drag_origin_track: None,
            show_flex: false,
            smart_tempo_pending: Vec::new(),
            loop_pending: Vec::new(),
            stem: Default::default(),
            ate: Default::default(),
            flex_menu: None,
            section_copy: false,
            sig_dialog: None,
            show_browser: false,
            browser: Default::default(),
            track_sel: Vec::new(),
            pending_freeze: None,
            pending_bounce: None,
            audio_editor_mode: 0,
            file_units: 0,
            file_transients: false,
            file_amp_values: false,
            file_op: None,
            file_backup: None,
            flex_note_sel: None,
            file_sel: None,
            plugin_win: None,
            plugin_win_rect: None,
            plugin_win_fresh: false,
            plugin_win_places: Default::default(),
            plugin_preset: Default::default(),
            plugin_zoom: 100,
            plugin_ext_editor: false,
            plugin_win_synced: (None, None),
            plugin_win_synced_once: false,
            plugin_link: false,
            plugin_header_hidden: false,
            plugin_view: crate::pluginwin::View::Editor,
            clip_fx: None,
            clip_eq: None,
            clip_inst: None,
            hist_fx: None,
            hist_eq: None,
            hist_inst: None,
            was_playing: false,
            capture_buf: Vec::new(),
            note_repeat: false,
            repeat_rate: PPQ / 4,
            repeat_gate: 0.5,
            step_input: false,
            step_pos: None,
            step_held: 0,
            device_lists: None,
            pool: Default::default(),
            drop_target: None,
            show_plugin_manager: false,
            rec_seen_playing: false,
            sent: project.clone(),
            saved: project.clone(),
            project,
            path,
            audio,
            undo: Vec::new(),
            sp_fingerprints: Default::default(),
            sp_last_sel: None,
            sp_tab: 0,
            sp_show_chords: false,
            sp_clipboard: None,
            sp_keep_settings: false,
            sp_tools: (Tool::Pointer, Tool::Pencil),
            sp_snap: crate::snap::Snap { value: crate::snap::SnapValue::Beat, ..Default::default() },
            sp_auto_zoom: true,
            sp_hzoom: 0.485,
            sp_preview: None,
            sp_change_patch: true,
            sp_save_name: None,
            sp_chord_clip: None,
            sp_page_clip: None,
            sp_pattern_clip: None,
            redo: Vec::new(),
            mixer_undo: Vec::new(),
            mixer_redo: Vec::new(),
            pending_undo: None,
            selected_track: first_track,
            selected_region: None,
            selected_notes: Vec::new(),
            region_sel: Vec::new(),
            tool: Tool::Pointer,
            pr_tool: Tool::Pointer,
            cmd_tool: Tool::from_id(&crate::settings::editing().cmd_tool).unwrap_or(Tool::Marquee),
            tool_menu: None,
            show_global: false,
            ui_zoom_set: false,
            ui_zoom_last: 1.0,
            global_rows: [true, true, true, false, true, true, false],
            global_heights: [0.0; 7],
            rename: None,
            lcd_mode: 0,
            reveal_playhead: false,
            show_inspector: true,
            show_library: false,
            show_io_labels: false,
            io_labels_tab: 0,
            show_auto_event_list: false,
            show_live_loops: false,
            ll_selected_scene: 0,
            ll_selected_cell: None,
            ll_play: Default::default(),
            ll_starting: false,
            ll_renaming: None,
            ll_full_width: false,
            ll_sent: Vec::new(),
            ll_cell_recording: false,
            ll_rec: None,
            ll_cell_rects: Vec::new(),
            ll_cell_w: crate::liveloops::DEFAULT_CELL_W,
            ll: Default::default(),
            ll_cells_active: Default::default(),
            ll_regions_pending: Default::default(),
            ll_perf_enabled: false,
            ll_perf_recording: false,
            ll_perf_from: 0,
            ll_last_pos: 0,
            ll_multi: Vec::new(),
            ll_clipboard: None,
            ll_queue: Vec::new(),
            ll_stop_pos: Default::default(),
            ll_was_playing: false,
            ll_scene_focus: false,
            ll_scene_multi: Vec::new(),
            detached_mixer: false,
            detached_piano: false,
            keys: crate::keys::KeyMap::load(),
            bar_prefs: crate::controlbar::BarPrefs::load(),
            screensets: crate::keys::Screensets::load(),
            piano_area: None,
            bottom: None,
            snap: crate::snap::Snap::default(),
            pr_snap: crate::snap::Snap::default(),
            // Default di Logic 12.3: colori velocity.
            pr_note_color: 1,
            pr_velocity: 80,
            pr_strength: 100,
            pr_swing: 50,
            pr_scale: None,
            pr_link: true,
            pr_one_track: false,
            pr_hide_inspector: false,
            pr_note_labels: false,
            ed: Default::default(),
            pr_snap_scale: false,
            pr_default_len: None,
            patch_merge: None,
            pr_art: 0,
            drag_mode: DragMode::NoOverlap,
            mods: egui::Modifiers::NONE,
            last_pointer: None,
            align_guide: None,
            startup: startup_chooser,
            qh: Default::default(),
            show_toolbar: false,
            topts: crate::settings::transport_opts(),
            last_locate: None,
            sel_sig: 0,
            pending_flex_import: Vec::new(),
            pr_editor_tab: 0,
            pr_grid: Grid::Sixteenth,
            // PNG base: 48 pt per battuta. SONORA_PX_PER_BEAT: solo per le prove a schermo (lo zoom
            // orizzontale del progetto dell'audit 13 è 46,875 pt per battito).
            px_per_beat: std::env::var("SONORA_PX_PER_BEAT").ok().and_then(|v| v.parse().ok()).unwrap_or(12.0),
            scroll_x: 0.0,
            track_height: 65.0, // AX: traccia 162…227
            pr_px_per_beat: 90.0,
            pr_scroll_x: 0.0,
            pr_key_height: 13.0,
            musical_typing: false,
            typing_octave: 4,
            typing_held: Vec::new(),
            follow_playhead: false, // AX: «Segui testina di riproduzione» False
            meters: Vec::new(),
            surpan: Default::default(),
            sync: Default::default(),
            movie: Default::default(),
            prefs: crate::prefs::load(),
            prefswin: Default::default(),
            cs: crate::csprefs::CsPrefs::load(),
            ctl: Default::default(),
            msgbox: Default::default(),
            movie_audio: Default::default(),
            master_meter: (0.0, 0.0),
            status,
            timeline_drag: timeline::DragState::None,
            piano_drag: piano::DragState::None,
            audition: None,
            audition_at: std::time::Instant::now(),
            history_jump: false,
            pending_track_delete: Vec::new(),
            clipboard: None,
            show_automation: false,
            show_output_track: false,
            splash_about: false,
            show_midi_settings: false,
            show_smart_tempo: false,
            show_tempo_ops: false,
            tempo_op_mode: 0,
            tempo_ops: None,
            transform_sets: Vec::new(),
            se_set: 0,
            seq_browser: false,
            seq_audition: None,
            ss: Default::default(),
            ss_can_page: false,
            smart_insp: true,
            smart_master: false,
            smart_tab: 0,
            smart_sel: 0,
            smart_compare: None,
            smart_compare_on: false,
            smart_pct: false,
            smart_learn: None,
            smart_param_learn: None,
            smart_learn_add: false,
            smart_clip_all: None,
            smart_clip: None,
            auto_trim_ref: Vec::new(),
            pr_auto_area: false,
            pr_auto_param: crate::pianoauto::AreaParam::Velocity,
            pr_auto_track: false,
            se_lane: 0,
            se_sets: Vec::new(),
            se_clip: None,
            se_hide_inspector: false,
            se_renaming: false,
            se_auto_define: false,
            se_fix: None,
            se_all_lanes: false,
            tempo_interp: None,
            interp_sent: None,
            smart_map_sel: 0,
            copy_midi: None,
            pr_include_ctrl: false,
            pr_time_handles: false,
            pr_th: None,
            score_diatonic: false,
            score_mark_sel: Vec::new(),
            score_mark_drag: None,
            score_region_headers: false,
            score_scroll_play: false,
            smart_graph: None,
            smart_graph_clip: None,
            tempo_op_bpm: 120.0,
            tempo_op_bpm_to: 120.0,
            tempo_op_scale: 1.0,
            st_drag: None,
            show_beat_map: false,
            show_score_editor: false,
            score_view: engine::ScoreViewMode::default(),
            score_part_box: false,
            // Logic: «Mostra inspector locale» (l'inspector della partitura è nell'Inspector principale).
            score_insp: false,
            score_filter: 0,
            score_cfg_tab: 0,
            score_show_auto: false,
            score_warp: Vec::new(),
            score_tool: None,
            score_drag_sym: None,
            score_drop: None,
            score_multirest_dlg: None,
            score_editing_text: None,
            // Logic: spazio fra le linee del pentagramma 11 pt (7 × 11/7).
            score_zoom: 11.0 / 7.0,
            score_sel: Vec::new(),
            score_drag: None,
            show_chord_grid_lib: false,
            chord_grid_sel: None,
            show_score_settings: false,
            show_staff_styles: false,
            staff_style_sel: None,
            show_score_sets: false,
            score_set_sel: None,
            show_print: false,
            show_musicxml_export: false,
            show_export_sel_audio: false,
            show_export_aaf: false,
            show_export_fcpxml: false,
            show_import_musicxml: false,
            show_share_disk: false,
            share_format: 0,
            share_bits: 24,
            share_name: String::new(),
            share_mp3_quality: 3,
            share_normalize: false,
            share_include_audio: true,
            share_include_auto: true,
            share_import_path: String::new(),
            share_import_replace: false,
            global_config: false,
            global_single: false,
            global_single_row: 1,
            toolbar_custom: false,
            show_control_bar: true,
            plugin_search: None,
            move_auto_snap: None,
            auto_sel: Vec::new(),
            auto_drag: None,
            auto_touch: Vec::new(),
            auto_latch: Vec::new(),
            auto_last: Vec::new(),
            auto_read_pos: -1.0,
            auto_orig: Vec::new(),
            auto_overrides_sent: Vec::new(),
            param_cache: std::collections::HashMap::new(),
            mixer_view: 1,
            sof: None,
            sof_last: None,
            mixer_wide: false,
            inspector_sec: [f32::NAN; crate::mixer::SEC_COUNT],
            mixer_align: 0.0,
            inspector_align: 0.0,
            mixer_align_next: 0.0,
            mixer_sec_align: [f32::NAN; crate::mixer::SEC_COUNT],
            mixer_sec_next: [f32::NAN; crate::mixer::SEC_COUNT],
            mixer_strip_top: 0.0,
            mixer_filter: [true; 8],
            mixer_legend_hidden: false,
            mixer_autoscroll: true,
            mixer_vopt: Default::default(),
            mixer_scroll_kind: None,
            mixer_components_win: false,
            mixer_clip: None,
            mixer_scroll_to: None,
            flex_analysis: None,
            group_settings: None,
            cs_clip: None,
            cs_loaded: Default::default(),
            groups_win: false,
            binaural_win: None,
            dual_side_r: false,
            group_clip: None,
            midi_fx_window: None,
            clip_sync: false,
            new_tracks: None,
            new_tracks_last: None,
            zoom_tool_prev: None,
            zoom_tool_prev_v: None,
            zoom_vscroll_set: None,
            zoom_vbody: (0.0, 0.0, 0.0),
            marquee: None,
            solo_tool: None,
            stack_dialog: None,
            last_title: String::new(),
            focus_sent: 0,
            input_gain_sent: None,
            hide_view: false,
            solo_recall: Vec::new(),
            header_swipe: None,
            header_drag: None,
            show_header_config: false,
            rename_many: None,
            rename_alt: None,
            track_search: None,
            reveal_track: None,
            editing: crate::settings::editing(),
            locked_notice: None,
            dup_button_content: false,
            win: crate::windows::WindowState::default(),
            env: Default::default(),
            pm: crate::projmgmt::ProjectWindows { chooser: startup_chooser.then(crate::projmgmt::Chooser::default), ..Default::default() },
            taps: Vec::new(),
            win_color: false,
            win_icon: false,
            show_help: false,
            kfocus: "tracks",
            kf_areas: Vec::new(),
            art_editor: None,
            art_tab: 0,
            sbp: None,
            arr: Default::default(),
            sbp_visible: false,
            bounce_last: Vec::new(),
            bounce_dialog: None,
            aaf_dialog: None,
            proj_bounce: None,
            proj_bounce_last: None,
            spatialui: Default::default(),
        };
        // Impostazioni ▸ Generali ▸ Azione all'avvio (solo se non si apre un progetto preciso).
        if startup_chooser {
            crate::prefs::startup_action(&mut app);
        }
        app
    }

    // ---------------------------------------------------------------- trasporto

    pub fn position(&self) -> f64 {
        self.audio.shared.position()
    }

    /// Passo di Allinea dell'area tracce per lo zoom `ppt` (pixel per tick) e i modificatori.
    pub fn tstep(&self, ppt: f32) -> crate::snap::Step {
        self.snap.resolve(&self.project, ppt, self.position().max(0.0), crate::snap::Override::from_modifiers(self.mods))
    }

    /// Passo di Allinea del piano roll.
    pub fn pstep(&self, ppt: f32) -> crate::snap::Step {
        self.pr_snap.resolve(&self.project, ppt, self.position().max(0.0), crate::snap::Override::from_modifiers(self.mods))
    }

    pub fn playing(&self) -> bool {
        self.audio.shared.playing()
    }

    pub fn toggle_play(&mut self) {
        self.sync_engine();
        if self.playing() {
            self.stop_recording();
            self.audio.send(Command::Stop);
        } else {
            if self.editing.catch_on_play {
                self.follow_playhead = true;
            }
            self.audio.send(Command::Play);
        }
    }

    pub fn stop(&mut self) {
        self.stop_recording();
        if self.playing() {
            self.audio.send(Command::Stop);
        } else {
            // Secondo stop: torna all'inizio (o all'inizio del ciclo).
            crate::syncio::double_stop(self);
            let to = if self.project.loop_enabled { self.project.loop_start } else { 0 };
            self.seek(to);
        }
    }

    pub fn recording(&self) -> bool {
        !self.recorders.is_empty() || self.audio_rec.is_some()
    }

    /// Pulsante Registra (tasto R): avvia la registrazione; durante la registrazione dipende dalle
    /// Opzioni pulsante Registra (Registra / Registra/Disattiva registrazione / Registra/Ripeti).
    pub fn toggle_record(&mut self) {
        // Live Loops con Abilita registrazione performance: R registra le celle nell'area Tracce.
        if self.show_live_loops && self.ll_perf_enabled && self.ll_rec.is_none() {
            if self.ll_perf_recording {
                let pos = self.position().max(0.0) as u64;
                crate::liveloops::finish_performance_recording(self, pos);
            } else {
                crate::liveloops::start_performance_recording(self);
            }
            return;
        }
        if self.recording() {
            match self.topts.record_mode {
                1 => self.stop_recording(),
                2 => self.record_repeat(),
                _ => {}
            }
            return;
        }
        self.start_recording();
    }

    /// Durata del conteggio o del pre-roll prima di `start`, in tick.
    pub fn count_in_ticks(&self, start: f64) -> f64 {
        let p = &self.project;
        let rs = &p.settings.recording;
        if !p.count_in_on {
            return 0.0;
        }
        if rs.use_pre_roll {
            let secs = rs.pre_roll_secs.clamp(0.0, 60.0) as f64;
            let s = p.tick_to_seconds(start.max(0.0)) - secs;
            return if s >= 0.0 { start - p.seconds_to_tick(s) } else { start + (-s) * p.bpm_at(0) * PPQ as f64 / 60.0 };
        }
        match rs.count_in {
            engine::CountIn::None => 0.0,
            engine::CountIn::Bars(n) => p.bar_at(start.max(0.0) as u64).len as f64 * n as f64,
            engine::CountIn::Beats(n) => (PPQ * n as u64) as f64,
        }
    }

    /// Tracce di strumento che registrano: quelle con R attivo, quella con il fuoco e (con
    /// "Tutte le tracce selezionate") le tracce selezionate. Le tracce protette non registrano.
    fn midi_record_targets(&self) -> Vec<u64> {
        let ok = |t: &engine::Track| !t.is_audio() && !t.protect && !t.channel_only && !matches!(t.instrument, Instrument::Aux);
        let mut v: Vec<u64> = self.project.tracks.iter().filter(|t| t.rec_armed && ok(t)).map(|t| t.id).collect();
        let mut add = |id: u64| {
            if !v.contains(&id) {
                v.push(id);
            }
        };
        if let Some(f) = self.selected_track.and_then(|t| self.project.track(t)).filter(|t| ok(t)) {
            add(f.id);
        }
        if self.rec_prefs.auto_rec_enable == engine::AutoRecEnable::AllSelected {
            for id in self.selected_tracks() {
                if self.project.track(id).is_some_and(ok) {
                    add(id);
                }
            }
        }
        v
    }

    /// Avvia la registrazione (con conteggio da fermo, al volo durante la riproduzione).
    pub fn start_recording(&mut self) {
        // Traccia audio selezionata senza tracce abilitate: viene abilitata lei, come in Logic.
        let selected = self.selected_track.filter(|t| self.project.track(*t).is_some());
        if let Some(t) = selected {
            if self.project.track(t).is_some_and(|x| x.is_audio() && !x.protect) && crate::audiorec::armed_tracks(&self.project).is_empty() {
                if let Some(Instrument::Audio(p)) = self.project.track_mut(t).map(|x| &mut x.instrument) {
                    p.armed = true;
                }
            }
        }
        let audio_armed = !crate::audiorec::armed_tracks(&self.project).is_empty();
        let mut midi = self.midi_record_targets();
        if midi.is_empty() && !audio_armed {
            if self.project.tracks.iter().any(|t| !t.channel_only) {
                self.status = tx("Nessuna traccia abilitata alla registrazione", "No track enabled for recording").into();
                return;
            }
            let t = self.project.add_track(InstrumentKind::Synth);
            self.selected_track = Some(t);
            midi.push(t);
        }
        if audio_armed && self.audio.input_channels == 0 {
            self.status = match &self.audio.input_error {
                Some(e) => engine::tf!("Ingresso audio non disponibile ({e}): Sonora → Impostazioni → Audio", "Audio input not available ({e}): Sonora → Settings → Audio"),
                None => tx("Nessun ingresso audio: scegline uno in Sonora → Impostazioni → Audio", "No audio input: choose one in Sonora → Settings → Audio").into(),
            };
            if midi.is_empty() {
                return;
            }
        }
        let playing = self.playing();
        // Da fermo si registra dalla posizione (o dall'inizio del ciclo); in riproduzione da subito.
        let start = if playing {
            self.position()
        } else if self.project.loop_enabled && self.project.loop_end > self.project.loop_start {
            self.project.loop_start as f64
        } else {
            self.position().max(0.0)
        };
        self.rec_before = self.project.tracks.iter().flat_map(|t| t.regions.iter().map(|r| r.id)).collect();
        self.rec_undo = Some(self.project.clone());
        self.rec_return = self.position();
        self.rec_start = start;
        let prefs = self.rec_prefs.clone();
        for &t in &midi {
            let r = Recorder::start(&mut self.project, t, start, &prefs);
            self.recorders.push(r);
        }
        if audio_armed && self.audio.input_channels > 0 {
            self.audio.shared.capture_overflow.store(false, std::sync::atomic::Ordering::Relaxed);
            let history = (playing && self.project.quick_punch).then_some(&self.input_history);
            self.audio_rec = crate::audiorec::AudioRecorder::new(&self.project, self.audio.sample_rate, start, history);
        }
        self.rec_seen_playing = playing;
        self.sync_engine();
        self.audio.send(Command::SetRecording(true));
        if !playing {
            let pre = self.count_in_ticks(start);
            if self.editing.catch_on_play {
                self.follow_playhead = true;
            }
            self.audio.send(Command::PlayFrom { start: start - pre, count_until: start });
        }
        self.status = tx("Registrazione in corso…", "Recording…").into();
    }

    /// Ferma la registrazione e applica il risultato (la riproduzione continua se era in corso).
    pub fn stop_recording(&mut self) {
        if !self.recording() {
            return;
        }
        self.audio.send(Command::SetRecording(false));
        let prefs = self.rec_prefs.clone();
        let selected = self.selected_region_ids();
        let mut made: Vec<(u64, u64)> = Vec::new();
        let mut msgs: Vec<String> = Vec::new();
        if let Some(mut ar) = self.audio_rec.take() {
            while let Ok(c) = self.audio.capture.pop() {
                self.input_history.push(&c);
                ar.push(&c);
            }
            let secs = ar.seconds();
            let dir = crate::audiopool::record_dir(self.path.as_deref());
            let latency = (self.audio.latency_frames as i64 + self.audio_prefs.rec_delay as i64).max(0) as usize;
            match ar.finish(&mut self.project, &mut self.pool, &dir, latency, &prefs) {
                Ok(m) if !m.is_empty() => {
                    let tracks: std::collections::HashSet<u64> = m.iter().map(|x| x.0).collect();
                    let mut msg = crate::audiorec::summary(tracks.len(), secs);
                    if self.audio.shared.capture_overflow.swap(false, std::sync::atomic::Ordering::Relaxed) {
                        msg += tx(" — attenzione: parte dell'audio è andata persa", " — warning: some audio was lost");
                    }
                    msgs.push(msg);
                    made.extend(m);
                }
                Ok(_) => msgs.push(tx("Registrazione audio annullata: troppo breve", "Audio recording discarded: too short").into()),
                Err(e) => msgs.push(engine::tf!("Registrazione audio non salvata: {e}", "Audio recording not saved: {e}")),
            }
        }
        if !self.recorders.is_empty() {
            let mut recs = std::mem::take(&mut self.recorders);
            while let Ok(ev) = self.audio.recorded.try_recv() {
                if ev.playing {
                    for r in &mut recs {
                        r.handle(&mut self.project, ev.clone());
                    }
                }
            }
            let pos = self.position();
            let mut notes = 0;
            for r in recs {
                let t = r.track;
                notes += r.count();
                made.extend(r.stop(&mut self.project, pos, &prefs, &selected).into_iter().map(|id| (t, id)));
            }
            msgs.push(if notes == 0 { tx("Registrazione MIDI annullata: nessuna nota ricevuta", "MIDI recording discarded: no notes received").into() } else { engine::tf!("Registrate {notes} note", "Recorded {notes} notes") });
        }
        if let Some(&(t, r)) = made.last() {
            if self.project.track(t).is_some_and(|x| x.regions.iter().any(|g| g.id == r)) {
                self.select_region(t, r);
            }
        }
        self.fix_selection();
        self.status = msgs.join(" · ");
        self.finish_free_tempo(&made);
    }

    /// Registra/Ripeti registrazione: scarta la registrazione e ricomincia dallo stesso punto.
    pub fn record_repeat(&mut self) {
        let start = self.rec_start;
        self.discard_recording();
        self.audio.send(Command::Stop);
        self.seek(start.max(0.0) as u64);
        self.rec_seen_playing = false;
        self.start_recording();
    }

    /// Scarta la registrazione in corso (o appena fatta) e torna all'ultima posizione di riproduzione
    /// (Ctrl+punto, "Discard Recording and Return to Last Play Position").
    pub fn discard_recording(&mut self) {
        let was = self.recording();
        self.audio.send(Command::SetRecording(false));
        self.audio_rec = None;
        self.recorders.clear();
        if let Some(p) = self.rec_undo.take() {
            if was {
                self.project = p;
            } else {
                // Registrazione già conclusa: si tolgono le regioni nuove.
                let before = std::mem::take(&mut self.rec_before);
                for t in &mut self.project.tracks {
                    t.regions.retain(|r| before.contains(&r.id));
                }
            }
        }
        self.fix_selection();
    }

    /// Scarta la registrazione e torna alla posizione da cui era partita la riproduzione.
    pub fn discard_and_return(&mut self) {
        let back = self.rec_return;
        self.discard_recording();
        self.audio.send(Command::Stop);
        self.seek(back.max(0.0) as u64);
        self.status = tx("Registrazione scartata", "Recording discarded").into();
    }

    fn poll_recording(&mut self) {
        let playing = self.playing();
        if self.input_history.sample_rate() != self.audio.sample_rate {
            self.input_history = crate::audiorec::InputHistory::new(self.audio.sample_rate);
            self.flash_done.clear();
        }
        self.spot_erase_tick();
        if self.show_tuner != self.tuner_idle_sent {
            self.tuner_idle_sent = self.show_tuner;
            self.audio.send(Command::SetCaptureIdle(self.show_tuner));
        }
        while let Ok(c) = self.audio.capture.pop() {
            if !playing && self.audio_rec.is_none() {
                // Ingresso a trasporto fermo: solo per l'Accordatore.
                self.input_history.push_idle(&c);
                continue;
            }
            self.input_history.push(&c);
            if let Some(ar) = self.audio_rec.as_mut() {
                ar.push(&c);
            }
        }
        if !playing && self.was_playing {
            self.input_history.stopped();
        }
        // Nuova riproduzione: l'acquisizione flashback ricomincia a raccogliere.
        if playing && !self.was_playing && self.recorders.is_empty() {
            self.capture_buf.clear();
            self.flash_cycle = 0;
        }
        self.was_playing = playing;
        let events: Vec<engine::RecordedEvent> = self.audio.recorded.try_iter().collect();
        let mut recs = std::mem::take(&mut self.recorders);
        for ev in events {
            // Smart Controls: Assegnazione esterna ▸ Apprendi e controller già assegnati.
            if let engine::MidiMsg::Cc { cc, value } = ev.msg {
                self.smart_midi_cc(cc, value);
            }
            if ev.playing {
                if !recs.is_empty() {
                    for r in &mut recs {
                        r.handle(&mut self.project, ev.clone());
                    }
                } else if self.audio_rec.is_none() && self.capture_buf.len() < 200_000 {
                    self.capture_buf.push(ev);
                }
                if self.spot_erase {
                    self.spot_erase_event(&ev);
                }
            } else {
                // A trasporto fermo: tutto va all'acquisizione flashback in modalità interrotta.
                self.flash_stop_event(&ev);
                if self.chord_midi {
                    // Editor degli accordi: l'accordo suonato diventa l'accordo selezionato.
                    match ev.msg {
                        engine::MidiMsg::NoteOn { pitch, velocity } if velocity > 0 => {
                            if !self.chord_held.contains(&pitch) {
                                self.chord_held.push(pitch);
                            }
                            let notes: Vec<(u8, u64)> = self.chord_held.iter().map(|p| (*p, 1)).collect();
                            if let Some(name) = engine::detect_chord(&notes) {
                                if let Some(mut sp) = engine::parse_chord_spec(&name) {
                                    let low = *self.chord_held.iter().min().unwrap_or(&0) % 12;
                                    if low != sp.root % 12 {
                                        sp.bass = Some(low);
                                    }
                                    self.chord_from_midi = Some(sp);
                                }
                            }
                        }
                        engine::MidiMsg::NoteOn { pitch, .. } | engine::MidiMsg::NoteOff { pitch, .. } => self.chord_held.retain(|p| *p != pitch),
                        _ => {}
                    }
                } else if self.step_input {
                    self.step_event(ev);
                }
            }
        }
        if !recs.is_empty() {
            let pos = self.position();
            for r in &mut recs {
                r.follow(&mut self.project, pos);
            }
        }
        // "Consenti la registrazione delle modifiche al tempo": durante la registrazione un cambio
        // del tempo diventa un cambio di tempo alla posizione corrente.
        if self.recording() && self.project.settings.recording.allow_tempo_rec {
            match self.rec_bpm {
                Some(b) if (b - self.project.bpm).abs() > 1e-9 => {
                    let new = self.project.bpm;
                    self.project.bpm = b;
                    let at = self.position().max(0.0) as u64;
                    self.project.tempo_changes.retain(|c| c.tick != at);
                    self.project.tempo_changes.push(engine::TempoChange { tick: at, bpm: new });
                    self.project.normalize_tempo();
                }
                None => self.rec_bpm = Some(self.project.bpm),
                _ => {}
            }
        } else {
            self.rec_bpm = None;
        }
        self.recorders = recs;
        if self.recording() {
            // Il motore conferma la riproduzione con un po' di ritardo: si ferma solo
            // dopo averla vista partire.
            if playing {
                self.rec_seen_playing = true;
            } else if self.rec_seen_playing {
                self.stop_recording();
            }
        }
    }

    /// Note Repeat: invia al motore lo stato attuale.
    pub fn send_note_repeat(&mut self) {
        let v = self.note_repeat.then_some((self.repeat_rate, self.repeat_gate, self.kb.repeat_vel));
        self.audio.send(Command::SetNoteRepeat(v));
    }

    /// Inserimento a passi (pulsante "MIDI In" del piano roll): le note suonate a trasporto fermo
    /// entrano alla posizione del cursore con la durata della griglia; poi il cursore avanza.
    fn step_event(&mut self, ev: engine::RecordedEvent) {
        let step = self.pr_grid.ticks(self.project.ticks_per_bar());
        match ev.msg {
            engine::MidiMsg::NoteOn { pitch, velocity } if velocity > 0 => {
                let pos = self.step_pos.unwrap_or(self.position().max(0.0) as u64);
                self.step_pos = Some(pos);
                let track = self.selected_track.filter(|t| self.project.track(*t).is_some_and(|x| !x.is_audio()));
                let Some(track) = track else { return };
                // Regione selezionata sulla traccia, altrimenti una nuova dalla battuta del cursore.
                let rid = match self.selected_region.filter(|(t, _)| *t == track).map(|(_, r)| r).filter(|r| self.region_ref(*r).is_some_and(|g| g.start <= pos && g.audio.is_none())) {
                    Some(r) => r,
                    None => {
                        let b = self.project.bar_at(pos);
                        let id = self.project.alloc_id();
                        let name = self.project.track(track).map(|t| t.name.clone()).unwrap_or_default();
                        if let Some(t) = self.project.track_mut(track) {
                            t.regions.push(Region::new(id, name, b.start, b.len, Vec::new()));
                        }
                        self.select_region(track, id);
                        id
                    }
                };
                if let Some(r) = self.region_mut(rid) {
                    let rel = pos - r.start;
                    r.notes.push(engine::Note { pitch, start: rel, length: step, velocity, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
                    r.notes.sort_by_key(|n| (n.start, n.pitch));
                    if rel + step > r.length {
                        r.length = rel + step;
                    }
                }
                self.step_held += 1;
            }
            engine::MidiMsg::NoteOn { .. } | engine::MidiMsg::NoteOff { .. } => {
                self.step_held = self.step_held.saturating_sub(1);
                // Accordo finito: il cursore avanza di un passo.
                if self.step_held == 0 {
                    if let Some(p) = self.step_pos.take() {
                        self.seek(p + step);
                        self.status = engine::tf!("Inserimento a passi: {}", "Step input: {}", self.project.format_position(p + step));
                    }
                }
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- plug-in

    /// Sostituisce lo strumento della traccia.
    pub fn set_instrument(&mut self, track: u64, inst: Instrument) {
        let uid = self.project.alloc_id();
        if let Some(t) = self.project.track_mut(track) {
            t.instrument = match inst {
                Instrument::Plugin(mut p) => {
                    p.uid = uid;
                    if t.name.starts_with("Synth") || t.name.starts_with(tx("Batteria", "Drums")) || t.name.is_empty() {
                        t.name = p.name.clone();
                    }
                    Instrument::Plugin(p)
                }
                other => other,
            };
        }
    }

    pub fn add_plugin_track(&mut self, info: &PluginInfo) {
        let id = self.project.add_plugin_track(plugin_ref_from(info));
        crate::surpan::new_track_hook(self, id);
        self.place_below_selected(id);
        self.selected_track = Some(id);
        self.status = engine::tf!("Nuova traccia con {}", "New track with {}", info.name);
    }

    pub fn add_insert(&mut self, track: u64, info: &PluginInfo) {
        let mut r = plugin_ref_from(info);
        r.uid = self.project.alloc_id();
        // Vista ▸ Mixer ▸ Apri la finestra del plug-in all'inserimento (appena l'istanza è pronta).
        if self.prefs.open_plugin_on_insert {
            self.prefswin.pending_editors.push(r.uid);
        }
        if let Some(t) = self.project.track_mut(track) {
            t.inserts.push(r);
        }
    }

    pub fn remove_plugin(&mut self, uid: u64) {
        for t in &mut self.project.tracks {
            t.inserts.retain(|p| p.uid != uid);
            if matches!(&t.instrument, Instrument::Plugin(p) if p.uid == uid) {
                t.instrument = Instrument::Synth(Default::default());
            }
        }
    }

    /// Apre o chiude la finestra del plug-in esterno: intestazione di Logic con vista
    /// Controlli o Editor (una sola finestra di plug-in alla volta).
    pub fn toggle_plugin_editor(&mut self, uid: u64) {
        crate::pluginwin::open(self, crate::pluginwin::PluginWin::Ext(uid));
    }

    /// La finestra del plug-in esterno è aperta (per evidenziare lo slot).
    pub fn plugin_editor_shown(&self, uid: u64) -> bool {
        self.plugin_win == Some(crate::pluginwin::PluginWin::Ext(uid)) || self.plugins.editor_open(uid)
    }

    /// Chiude le finestre native dei plug-in VST3 (una sola finestra di plug-in alla volta).
    pub fn close_native_plugin_windows(&mut self) {
        self.plugins.close_all_editors();
    }

    /// Posizione per riaprire la finestra del plug-in dov'era (solo al primo disegno).
    pub fn plugin_win_pos(&self) -> Option<[f32; 2]> {
        if self.plugin_win_fresh {
            self.plugin_win_rect.map(|r| [r.left(), r.top()])
        } else {
            None
        }
    }

    pub fn seek(&mut self, tick: u64) {
        self.audio.send(Command::Seek(tick));
        self.reveal_playhead = true;
        if self.prefs.announce_scrub {
            self.status = engine::tf!("Posizione: {}", "Position: {}", self.project.format_position(tick));
        }
        if self.editing.catch_on_move {
            self.follow_playhead = true;
        }
    }

    pub fn nudge(&mut self, bars: i64) {
        let cur = self.project.bar_at(self.position().max(0.0) as u64).index as i64;
        let target = self.project.bar_start((cur + bars).max(0) as u64);
        self.seek(target);
    }

    /// Riavvia l'audio con i dispositivi scelti (i plug-in vengono ricaricati alla nuova frequenza).
    /// Apri nell'editor di campioni esterno (Impostazioni ▸ Audio ▸ Editor file audio).
    pub fn open_external_editor(&mut self) {
        let Some(exe) = self.prefs.external_editor.clone() else {
            self.status = tx("Nessun editor di campioni esterno: Impostazioni ▸ Audio ▸ Editor file audio.", "No external sample editor: Settings ▸ Audio ▸ Audio File Editor.").into();
            return;
        };
        let Some(file) = self.selected_region_ref().and_then(|r| r.audio.as_ref()).map(|c| c.file) else {
            self.status = tx("Seleziona una regione audio", "Select an audio region").into();
            return;
        };
        let Some(f) = self.project.audio_files.iter().find(|f| f.id == file) else { return };
        let path = crate::audiopool::resolve(&f.path, self.path.as_deref());
        self.status = match std::process::Command::new(&exe).arg(&path).spawn() {
            Ok(_) => engine::tf!("Aperto in {}", "Opened in {}", exe.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()),
            Err(e) => e.to_string(),
        };
    }

    pub fn restart_audio(&mut self) {
        self.stop_recording();
        let pos = self.position();
        self.plugins.store_states(&mut self.project);
        self.history_jump = true;
        self.plugins.close_all_editors();
        crate::settings::set_audio_prefs(&self.audio_prefs);
        // Il motore vecchio (con i suoi processori) va chiuso prima di distruggere le istanze dei plug-in.
        let dummy = Audio::start_silent();
        let old = std::mem::replace(&mut self.audio, dummy);
        drop(old);
        self.plugins.unload_all();
        // Impostazioni ▸ Audio ▸ Dispositivi ▸ «Audio attivo» spento: nessun dispositivo audio.
        self.audio = if self.prefs.audio_enabled { Audio::start(Arc::new(self.project.clone()), &self.audio_prefs) } else { Audio::start_silent() };
        self.prefswin.engine_sent = None;
        self.sent = self.project.clone();
        self.pool.engine_restarted();
        self.midi.connect(self.audio.tx.clone());
        self.midi_out.connect(self.audio.tx.clone());
        self.midi_out_ports = self.midi_out.port_names.clone();
        self.focus_sent = 0;
        self.input_gain_sent = None;
        self.audio.send(Command::Seek(pos.max(0.0) as u64));
        self.status = match (&self.audio.error, &self.audio.input_error) {
            (Some(e), _) => engine::tf!("Audio non disponibile: {e}", "Audio unavailable: {e}"),
            (None, Some(e)) if !self.audio_prefs.input_off => engine::tf!("Uscita: {} · ingresso non disponibile: {e}", "Output: {} · input not available: {e}", self.audio.device_name),
            _ => engine::tf!("Audio: {} · {} Hz", "Audio: {} · {} Hz", self.audio.device_name, self.audio.sample_rate),
        };
    }

    /// Sincronizza il motore (per i moduli fuori da `app`).
    pub fn sync_engine_pub(&mut self) {
        self.sync_engine();
    }

    pub(crate) fn sync_engine(&mut self) {
        crate::surpan::sync(self);
        let live = crate::liveloops::signature(self);
        // Interprete ritmo aperto: suona solo la traccia di strumento software selezionata (manuale).
        let interp = self.tempo_interp.as_ref().map(|_| self.selected_track.unwrap_or(0));
        if self.project != self.sent || live != self.ll_sent || interp != self.interp_sent {
            self.sent = self.project.clone();
            self.ll_sent = live;
            self.interp_sent = interp;
            // Con celle Live Loops attive il motore suona il progetto con le celle al posto delle regioni.
            let mut p = crate::liveloops::performance(self).unwrap_or_else(|| self.sent.clone());
            if let Some(sel) = interp {
                for t in p.tracks.iter_mut() {
                    if t.id != sel || t.is_audio() {
                        t.mute = true;
                    }
                }
            }
            self.audio.send(Command::SetProject(Arc::new(p)));
        }
    }

    pub fn note_on(&mut self, track: u64, pitch: u8, velocity: u8) {
        self.sync_engine();
        self.audio.send(Command::NoteOn { track, pitch, velocity });
    }

    pub fn note_off(&mut self, track: u64, pitch: u8) {
        self.audio.send(Command::NoteOff { track, pitch });
    }

    // ---------------------------------------------------------------- annulla

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            let mut prev = prev.at_folder_level(&self.project);
            if !self.prefs.plugin_undo_in_project {
                prev = with_plugin_state(prev, &self.project);
            }
            self.redo.push(std::mem::replace(&mut self.project, prev));
            self.history_jump = true;
            self.fix_selection();
            self.status = tx("Annullato", "Undo").into();
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            let mut next = next.at_folder_level(&self.project);
            if !self.prefs.plugin_undo_in_project {
                next = with_plugin_state(next, &self.project);
            }
            self.undo.push(std::mem::replace(&mut self.project, next));
            self.history_jump = true;
            self.fix_selection();
            self.status = tx("Ripristinato", "Redo").into();
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Salva lo stato attuale del mixer nella pila mixer_undo.
    pub fn push_mixer_undo(&mut self) {
        self.mixer_undo.push(MixerSnapshot::capture(&self.project));
        if self.mixer_undo.len() > 50 {
            self.mixer_undo.remove(0);
        }
        self.mixer_redo.clear();
    }

    pub fn mixer_undo(&mut self) {
        if let Some(prev) = self.mixer_undo.pop() {
            let current = MixerSnapshot::capture(&self.project);
            self.mixer_redo.push(current);
            prev.restore(&mut self.project);
            self.status = tx("Annullato mixer", "Mixer Undo").into();
        }
    }

    /// Ticks della griglia di aggancio corrente (per l'Automation Event List).
    pub fn snap_grid(&self) -> u64 {
        self.pr_grid.ticks(self.project.ticks_per_bar())
    }

    /// Modifica ▸ Annulla channel strip selezionate: ripristina solo le strip indicate.
    pub fn mixer_undo_strips(&mut self, ids: &[u64]) {
        if let Some(prev) = self.mixer_undo.pop() {
            self.mixer_redo.push(MixerSnapshot::capture(&self.project));
            prev.restore_tracks(&mut self.project, ids);
        }
    }

    pub fn mixer_redo_strips(&mut self, ids: &[u64]) {
        if let Some(next) = self.mixer_redo.pop() {
            self.mixer_undo.push(MixerSnapshot::capture(&self.project));
            next.restore_tracks(&mut self.project, ids);
        }
    }

    pub fn mixer_redo(&mut self) {
        if let Some(next) = self.mixer_redo.pop() {
            let current = MixerSnapshot::capture(&self.project);
            self.mixer_undo.push(current);
            next.restore(&mut self.project);
            self.status = tx("Ripristinato mixer", "Mixer Redo").into();
        }
    }

    fn fix_selection(&mut self) {
        if let Some(t) = self.selected_track {
            if self.project.track(t).is_none() {
                self.selected_track = self.project.tracks.first().map(|t| t.id);
            }
        }
        // La regione può essere stata spostata su un'altra traccia: cercala per id.
        if let Some((_, rid)) = self.selected_region {
            if let Some(t) = self.project.tracks.iter().find(|t| t.regions.iter().any(|r| r.id == rid)) {
                self.selected_region = Some((t.id, rid));
            }
        }
        if self.selected_region_ref().is_none() {
            self.selected_region = None;
            self.selected_notes.clear();
        } else if let Some(r) = self.selected_region_ref() {
            let n = r.notes.len();
            self.selected_notes.retain(|&i| i < n);
        }
    }

    // ---------------------------------------------------------------- selezione

    /// Regione selezionata da modificare: per un alias è la regione originale (come in Logic, le
    /// modifiche alle note di un alias cambiano l'originale e tutti i suoi alias).
    pub fn selected_region_ref(&self) -> Option<&Region> {
        let (t, r) = self.selected_region?;
        let Some(reg) = self.project.track(t)?.regions.iter().find(|x| x.id == r) else { return self.project.cell_region(r) };
        match reg.p.alias_of {
            Some(src) => self.project.region_by_id(src).or(Some(reg)),
            None => Some(reg),
        }
    }

    pub fn selected_region_mut(&mut self) -> Option<&mut Region> {
        let (t, r) = self.selected_region?;
        if !self.project.track(t)?.regions.iter().any(|x| x.id == r) {
            return self.project.cell_region_mut(r);
        }
        let src = self.project.track(t)?.regions.iter().find(|x| x.id == r)?.p.alias_of.filter(|s| self.project.region_by_id(*s).is_some());
        match src {
            Some(s) => self.project.region_mut_by_id(s),
            None => self.project.track_mut(t)?.regions.iter_mut().find(|x| x.id == r),
        }
    }

    /// Regione selezionata così com'è (anche se è un alias).
    pub fn selected_region_raw(&self) -> Option<&Region> {
        let (_, r) = self.selected_region?;
        self.region_ref(r)
    }

    pub fn select_region(&mut self, track: u64, region: u64) {
        self.selected_section = None;
        self.selected_marker = None;
        self.selected_chord = None;
        if self.selected_region != Some((track, region)) {
            self.selected_notes.clear();
        }
        self.selected_region = Some((track, region));
        // Generali ▸ Modifiche ▸ Seleziona le tracce quando si selezionano le regioni.
        if self.prefs.select_tracks_on_region || self.selected_track.is_none() {
            self.selected_track = Some(track);
        }
        self.region_sel = vec![region];
    }

    /// Aggiunge o toglie una regione dalla selezione (Shift+clic).
    pub fn toggle_region_selection(&mut self, track: u64, region: u64) {
        if let Some(i) = self.region_sel.iter().position(|&r| r == region) {
            self.region_sel.remove(i);
            if self.selected_region.map(|(_, r)| r) == Some(region) {
                self.selected_region = self.region_sel.last().and_then(|&r| self.track_of_region(r).map(|t| (t, r)));
            }
        } else {
            self.region_sel.push(region);
            self.selected_region = Some((track, region));
            self.selected_track = Some(track);
        }
        self.selected_notes.clear();
    }

    pub fn is_region_selected(&self, region: u64) -> bool {
        self.region_sel.contains(&region) || self.selected_region.map(|(_, r)| r) == Some(region)
    }

    pub fn clear_region_selection(&mut self) {
        self.region_sel.clear();
        self.selected_region = None;
        self.selected_notes.clear();
    }

    /// Id delle regioni selezionate ancora esistenti.
    pub fn selected_region_ids(&self) -> Vec<u64> {
        let mut v: Vec<u64> = self.region_sel.clone();
        if let Some((_, r)) = self.selected_region {
            if !v.contains(&r) {
                v.push(r);
            }
        }
        v.retain(|&r| self.track_of_region(r).is_some());
        v
    }

    pub fn track_of_region(&self, region: u64) -> Option<u64> {
        self.project.tracks.iter().find(|t| t.regions.iter().any(|r| r.id == region)).map(|t| t.id)
    }

    pub fn region_mut(&mut self, region: u64) -> Option<&mut Region> {
        self.project.tracks.iter_mut().flat_map(|t| t.regions.iter_mut()).find(|r| r.id == region)
    }

    pub fn region_ref(&self, region: u64) -> Option<&Region> {
        self.project.tracks.iter().flat_map(|t| t.regions.iter()).find(|r| r.id == region)
    }

    /// Strumento Forbici: divide la regione al tick indicato.
    pub fn split_region(&mut self, region: u64, at: u64) {
        if self.split_with_loops(region, at).is_some() {
            self.status = tx("Regione divisa", "Region split").into();
        }
    }

    /// Divide una regione anche nella parte in loop, come in Logic con "Crea nuove regioni dopo
    /// aver diviso i loop": le ripetizioni diventano regioni vere (il suono non cambia) e si taglia
    /// quella che contiene il punto. Restituisce l'id della parte destra.
    /// Con "Aggancia le modifiche agli zero crossing" il punto di taglio di una regione audio va
    /// al passaggio per lo zero più vicino (entro 10 ms), per evitare clic.
    pub fn zero_cross_at(&self, region: u64, at: u64) -> u64 {
        if !self.snap.zero {
            return at;
        }
        let Some(r) = self.region_ref(region) else { return at };
        let Some(c) = r.audio.as_ref() else { return at };
        let Some(l) = self.pool.files.get(&c.file) else { return at };
        let sr = l.data.sample_rate.max(1) as f64;
        let secs = self.project.tick_to_seconds(at as f64) - self.project.tick_to_seconds(r.start as f64);
        let f = (c.offset as f64 + secs * sr / c.stretch.max(1e-6)) as usize;
        let ch = &l.data.channels[0];
        let lim = (sr * 0.01) as usize;
        for off in 0..lim {
            for k in [f.saturating_sub(off), f + off] {
                if k + 1 < ch.len() && (ch[k] <= 0.0) != (ch[k + 1] <= 0.0) {
                    let d = (k as f64 - f as f64) / sr * c.stretch;
                    return self.project.seconds_to_tick(self.project.tick_to_seconds(at as f64) + d).max(0.0).round() as u64;
                }
            }
        }
        at
    }

    pub fn split_with_loops(&mut self, region: u64, at: u64) -> Option<u64> {
        let at = self.zero_cross_at(region, at);
        let tid = self.track_of_region(region)?;
        let r = self.region_ref(region)?.clone();
        if r.looped {
            let end = self.project.track(tid).map(|t| self.project.region_play_end(t, &r)).unwrap_or(r.end());
            if at > r.start && at < end {
                let ids = self.project.loops_to_regions(region);
                let target = std::iter::once(region).chain(ids).find(|&id| self.region_ref(id).is_some_and(|g| g.start < at && g.end() > at));
                return target.and_then(|t| self.project.split_region(t, at));
            }
        }
        self.project.split_region(region, at)
    }

    /// Regione in loop della traccia la cui parte ripetuta contiene `at`.
    pub fn looped_region_at(&self, track: u64, at: u64) -> Option<u64> {
        let t = self.project.track(track)?;
        t.regions.iter().find(|r| r.looped && at >= r.end() && at < self.project.region_play_end(t, r)).map(|r| r.id)
    }

    pub fn flatten_takes(&mut self, rid: u64) {
        let Some(track) = self.track_of_region(rid) else {
            return;
        };
        let ids = self.project.flatten_take_folder(rid);
        if let Some(&first) = ids.first() {
            self.select_region(track, first);
        }
        self.status = tx("Cartella take appiattita", "Take folder flattened").into();
    }

    /// Appiattisci e unisci: le parti del comp diventano un unico file audio.
    pub fn flatten_and_merge(&mut self, rid: u64) {
        let Some(track) = self.track_of_region(rid) else { return };
        let ids = self.project.flatten_take_folder(rid);
        if ids.len() > 1 {
            self.glue_audio(track, ids);
        } else if let Some(&first) = ids.first() {
            self.select_region(track, first);
        }
        self.status = tx("Cartella take appiattita e unita", "Take folder flattened and merged").into();
    }

    pub fn unpack_takes(&mut self, rid: u64) {
        let n = self.project.unpack_take_folder(rid).len();
        self.fix_selection();
        self.status = engine::tf!("{n} take spostate su nuove tracce", "{n} takes moved to new tracks");
    }

    /// Unisce regioni audio: le parti vengono mixate in un nuovo file (come "Unisci" di Logic).
    fn glue_audio(&mut self, track: u64, ids: Vec<u64>) {
        let Some(t) = self.project.track(track).cloned() else { return };
        let parts: Vec<Region> = t.regions.iter().filter(|r| ids.contains(&r.id) && r.audio.is_some()).cloned().collect();
        if parts.len() < 2 {
            self.status = tx("Seleziona almeno due regioni audio della stessa traccia", "Select at least two audio regions on the same track").into();
            return;
        }
        let start = parts.iter().map(|r| r.start).min().unwrap_or(0);
        let end = parts.iter().map(|r| r.end()).max().unwrap_or(0);
        // Progetto temporaneo: solo queste regioni, senza effetti né mix.
        let mut tmp = self.project.clone();
        tmp.tracks.retain(|x| x.id == track);
        if let Some(x) = tmp.tracks.first_mut() {
            x.regions = parts.clone();
            x.fx = Default::default();
            x.inserts.clear();
            x.frozen = None;
            x.volume_db = 0.0;
            x.pan = 0.0;
        }
        let sr = self.audio.sample_rate;
        let audio = self.pool.render_list(&self.project);
        let Some(mut data) = engine::render::render_track(&tmp, track, sr, 0.0, Vec::new(), audio, true) else { return };
        let a = (self.project.tick_to_seconds(start as f64) * sr as f64).round() as usize;
        let b = ((self.project.tick_to_seconds(end as f64) * sr as f64).round() as usize).min(data.frames());
        for c in &mut data.channels {
            *c = c[a.min(c.len())..b.max(a).min(c.len())].to_vec();
        }
        let frames = data.frames() as u64;
        let name = parts[0].name.clone();
        let fid = match self.store_rendered(data, &format!("{name} unita")) {
            Ok(f) => f,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let gid = parts.iter().min_by_key(|r| r.start).map(|r| r.id).unwrap_or(0);
        let mut g = Region::new(gid, name, start, end - start, Vec::new());
        g.audio = Some(engine::AudioClip { file: fid, frames, ..Default::default() });
        if let Some(x) = self.project.track_mut(track) {
            x.regions.retain(|r| !ids.contains(&r.id));
            x.regions.push(g);
        }
        self.project.refresh_audio_lengths();
        self.select_region(track, gid);
        self.status = tx("Regioni audio unite in un nuovo file", "Audio regions joined into a new file").into();
    }

    /// Dissolvenza incrociata tra una regione audio e quella adiacente sulla stessa traccia.
    pub fn crossfade(&mut self, rid: u64) {
        const XF_MS: f64 = 30.0;
        let Some(track) = self.track_of_region(rid) else { return };
        let Some(t) = self.project.track(track).cloned() else { return };
        let Some(r) = t.regions.iter().find(|r| r.id == rid).cloned() else { return };
        // La regione adiacente: quella che inizia dove finisce questa, o che finisce dove inizia.
        let tol = PPQ / 8;
        let next = t.regions.iter().filter(|o| o.id != rid && o.audio.is_some()).find(|o| o.start.abs_diff(r.end()) <= tol).cloned();
        let prev = t.regions.iter().filter(|o| o.id != rid && o.audio.is_some()).find(|o| o.end().abs_diff(r.start) <= tol).cloned();
        let (a, b) = match (prev, next) {
            (_, Some(n)) => (r, n),
            (Some(p), None) => (p, r),
            _ => {
                self.status = tx("Nessuna regione audio adiacente su questa traccia", "No adjacent audio region on this track").into();
                return;
            }
        };
        let (Some(ca), Some(fa)) = (a.audio.clone(), a.audio.as_ref().and_then(|c| self.project.audio_file(c.file)).cloned()) else { return };
        // A si allunga sotto B (se il file ha materiale), B entra con una dissolvenza.
        let extra = ((XF_MS / 1000.0) * fa.sample_rate as f64 / ca.stretch).round() as u64;
        let avail = fa.frames.saturating_sub(ca.offset + ca.frames);
        let ext = extra.min(avail);
        if let Some(x) = self.project.track_mut(track) {
            if let Some(ra) = x.regions.iter_mut().find(|g| g.id == a.id) {
                if let Some(c) = ra.audio.as_mut() {
                    c.frames += ext;
                    c.fade_out_ms = 0.0;
                }
            }
            if let Some(rb) = x.regions.iter_mut().find(|g| g.id == b.id) {
                if let Some(c) = rb.audio.as_mut() {
                    c.fade_in_ms = XF_MS as f32;
                }
            }
            // B deve stare sopra A.
            let ia = x.regions.iter().position(|g| g.id == a.id);
            let ib = x.regions.iter().position(|g| g.id == b.id);
            if let (Some(ia), Some(ib)) = (ia, ib) {
                if ib < ia {
                    let rb = x.regions.remove(ib);
                    x.regions.push(rb);
                }
            }
        }
        self.project.refresh_audio_lengths();
        self.status = if ext < extra {
            tx("Dissolvenza incrociata creata (corta: il file finisce prima)", "Crossfade created (short: the file ends earlier)").into()
        } else {
            tx("Dissolvenza incrociata creata", "Crossfade created").into()
        };
    }

    /// Clic sull'intestazione di una traccia; con `add` la aggiunge/toglie dalla selezione.
    pub fn click_track(&mut self, id: u64, add: bool) {
        if add {
            if let Some(p) = self.track_sel.iter().position(|t| *t == id) {
                if self.track_sel.len() > 1 {
                    self.track_sel.remove(p);
                }
            } else {
                if self.track_sel.is_empty() {
                    if let Some(s) = self.selected_track {
                        self.track_sel.push(s);
                    }
                }
                self.track_sel.push(id);
            }
        } else {
            self.track_sel = vec![id];
            // Gruppo con la selezione collegata: si selezionano tutti i membri, come in Logic.
            let g = self.project.track(id).and_then(|t| t.group).and_then(|g| self.project.groups.iter().find(|x| x.id == g)).filter(|g| g.enabled && g.select && self.project.settings.groups_active).map(|g| g.id);
            if let Some(g) = g {
                self.track_sel = self.project.tracks.iter().filter(|t| t.group == Some(g)).map(|t| t.id).collect();
            }
        }
        self.selected_track = Some(id);
    }

    /// Parametri che l'utente sta scrivendo (il motore usa il controllo invece della curva).
    pub fn auto_active(&self) -> Vec<(u64, engine::AutoParam)> {
        let mut v = self.auto_touch.clone();
        v.extend(self.auto_latch.iter().copied());
        v
    }

    pub fn sync_overrides(&mut self) {
        let a = self.auto_active();
        if a != self.auto_overrides_sent {
            self.audio.send(Command::AutoOverride(a.clone()));
            self.auto_overrides_sent = a;
        }
    }

    /// Valore di un parametro nella copia del progetto già inviata al motore.
    pub fn sent_param(&self, track: u64, p: engine::AutoParam) -> Option<f32> {
        self.sent.track(track).and_then(|t| t.param_value(p))
    }

    pub fn set_sent_param(&mut self, track: u64, p: engine::AutoParam, v: f32) {
        if let Some(t) = self.sent.track_mut(track) {
            t.set_param_value(p, v);
        }
    }

    pub fn set_sent_master(&mut self, v: f32) {
        self.sent.master_volume_db = v;
    }

    /// Nuovo gruppo del mixer (con le tracce selezionate, se ce ne sono più di una).
    pub fn new_group(&mut self) -> u8 {
        let id = (0..=255u8).find(|g| !self.project.groups.iter().any(|x| x.id == *g)).unwrap_or(0);
        // Proprietà da Gruppi ▸ Rendi impostazioni di default.
        let g = match &self.prefs.group_default {
            Some(d) => engine::Group { id, name: engine::Group::new(id).name, ..d.clone() },
            None => engine::Group::new(id),
        };
        self.project.groups.push(g);
        if self.track_sel.len() > 1 {
            for t in self.track_sel.clone() {
                if let Some(t) = self.project.track_mut(t) {
                    t.group = Some(id);
                }
            }
        }
        id
    }

    /// Canale aux per una coppia di uscite supplementari di uno strumento multi-uscita.
    pub fn add_output_aux(&mut self, track: u64, pair: u8) {
        let name = self.project.track(track).map(|t| t.name.clone()).unwrap_or_default();
        let id = self.project.add_track(InstrumentKind::Aux);
        if let Some(t) = self.project.track_mut(id) {
            t.name = format!("{name} {}-{}", pair as u32 * 2 + 1, pair as u32 * 2 + 2);
            t.plugin_out = Some(engine::PluginOut { track, pair });
            t.channel_only = true;
        }
    }

    pub fn remove_output_aux(&mut self, track: u64) {
        let last = self.project.tracks.iter().filter(|t| t.plugin_out.is_some_and(|p| p.track == track)).max_by_key(|t| t.plugin_out.map(|p| p.pair)).map(|t| t.id);
        if let Some(id) = last {
            self.pending_track_delete.push(id);
        }
    }

    /// Gruppi: le modifiche fatte a un membro valgono per gli altri (volume e pan in modo relativo).
    fn propagate_groups(&mut self, before: &Project) {
        if self.project.groups.is_empty() || !self.project.settings.groups_active {
            return;
        }
        let groups = self.project.groups.clone();
        out_groups(&mut self.project, before, &groups);
        let groups = self.project.groups.clone();
        for g in groups.iter().filter(|g| g.enabled) {
            let members: Vec<usize> = self.project.tracks.iter().enumerate().filter(|(_, t)| t.group == Some(g.id)).map(|(i, _)| i).collect();
            if members.len() < 2 {
                continue;
            }
            let old = |i: usize| before.tracks.iter().find(|t| t.id == self.project.tracks[i].id).cloned();
            // Un solo membro modificato guida gli altri.
            let changed: Vec<(usize, engine::Track)> = members
                .iter()
                .filter_map(|&i| old(i).map(|o| (i, o)))
                .filter(|(i, o)| {
                    let t = &self.project.tracks[*i];
                    t.volume_db != o.volume_db
                        || t.pan != o.pan
                        || t.mute != o.mute
                        || t.solo != o.solo
                        || t.auto_mode != o.auto_mode
                        || t.color != o.color
                        || t.zoom != o.zoom
                        || t.alt_active != o.alt_active
                        || audio_input(t) != audio_input(o)
                        || t.regions.iter().any(|r| o.regions.iter().any(|q| q.id == r.id && q.quantize != r.quantize))
                        || matches!((&t.instrument, &o.instrument), (Instrument::Audio(a), Instrument::Audio(b)) if a.armed != b.armed)
                        || t.sends.iter().zip(o.sends.iter()).any(|(a, b)| a.level_db != b.level_db)
                })
                .collect();
            if changed.len() != 1 {
                continue;
            }
            let (src, o) = &changed[0];
            let t = self.project.tracks[*src].clone();
            let mut alt_switch: Vec<(u64, usize)> = Vec::new();
            for &m in members.iter().filter(|m| **m != *src) {
                let d = &mut self.project.tracks[m];
                if g.volume && t.volume_db != o.volume_db {
                    d.volume_db = (d.volume_db + t.volume_db - o.volume_db).clamp(-60.0, 6.0);
                }
                if g.pan && t.pan != o.pan {
                    d.pan = (d.pan + t.pan - o.pan).clamp(-1.0, 1.0);
                }
                if g.mute && t.mute != o.mute {
                    d.mute = t.mute;
                }
                if g.solo && t.solo != o.solo {
                    d.solo = t.solo;
                }
                if g.automation && t.auto_mode != o.auto_mode {
                    d.auto_mode = t.auto_mode;
                }
                if g.color && t.color != o.color {
                    d.color = t.color;
                }
                if g.zoom && t.zoom != o.zoom {
                    d.zoom = t.zoom;
                }
                if g.input && audio_input(&t) != audio_input(o) {
                    let delta = audio_input(&t).unwrap_or(0) as i32 - audio_input(o).unwrap_or(0) as i32;
                    if let Instrument::Audio(x) = &mut d.instrument {
                        x.input = (x.input as i32 + delta).clamp(0, 63) as u8;
                    }
                }
                if g.quantize_lock {
                    // Stessa quantizzazione: le regioni dei membri sovrapposte a quella cambiata.
                    for r in t.regions.iter().filter(|r| o.regions.iter().any(|q| q.id == r.id && q.quantize != r.quantize)) {
                        for x in d.regions.iter_mut().filter(|x| x.start < r.start + r.length.max(1) && r.start < x.start + x.length.max(1)) {
                            x.quantize = r.quantize;
                        }
                    }
                }
                if g.alternatives && t.alt_active != o.alt_active {
                    alt_switch.push((d.id, t.alt_active));
                }
                if g.record {
                    if let (Instrument::Audio(a), Instrument::Audio(b)) = (&t.instrument, &o.instrument) {
                        if a.armed != b.armed {
                            if let Instrument::Audio(x) = &mut d.instrument {
                                x.armed = a.armed;
                            }
                        }
                    }
                }
                if g.sends {
                    for (a, b) in t.sends.iter().zip(o.sends.iter()) {
                        if a.level_db != b.level_db {
                            if let Some(x) = d.sends.iter_mut().find(|x| x.bus == a.bus) {
                                x.level_db = (x.level_db + a.level_db - b.level_db).clamp(-60.0, 6.0);
                            }
                        }
                    }
                }
            }
            // Tracce alternative: i membri passano all'alternativa con lo stesso indice.
            for (id, k) in alt_switch {
                self.project.select_track_alternative(id, k);
            }
        }
    }

    /// Crea uno stack con le tracce selezionate.
    pub fn create_stack(&mut self, kind: engine::StackKind) {
        let mut sel = self.track_sel.clone();
        if sel.is_empty() {
            sel.extend(self.selected_track);
        }
        match self.project.create_stack(&sel, kind) {
            Some(main) => {
                self.selected_track = Some(main);
                self.track_sel = vec![main];
                self.status = tx("Stack di tracce creato", "Track stack created").into();
            }
            None => self.status = tx("Seleziona tracce che non fanno già parte di uno stack", "Select tracks that are not already in a stack").into(),
        }
    }

    pub fn fix_selection_pub(&mut self) {
        self.fix_selection();
    }

    /// Congela (o scongela) una traccia: strumento ed effetti diventano un file audio.
    pub fn toggle_freeze(&mut self, id: u64) {
        let Some(t) = self.project.track(id) else { return };
        if t.frozen.is_some() {
            if let Some(t) = self.project.track_mut(id) {
                t.frozen = None;
            }
            self.status = tx("Traccia scongelata", "Track unfrozen").into();
            return;
        }
        let name = t.name.clone();
        let sr = self.audio.sample_rate;
        self.plugins.store_states(&mut self.project);
        let (procs, _keep) = self.plugins.offline_processors(&self.project, sr);
        let audio = self.pool.render_list(&self.project);
        let Some(data) = engine::render::render_track(&self.project, id, sr, 2.0, procs, audio, true) else { return };
        match self.store_rendered(data, &format!("{name} Freeze")) {
            Ok(fid) => {
                if let Some(t) = self.project.track_mut(id) {
                    t.frozen = Some(fid);
                }
                self.status = engine::tf!("«{name}» congelata: le regioni non si possono modificare finché non la scongeli", "“{name}” frozen: regions can't be edited until you unfreeze it");
            }
            Err(e) => self.status = e,
        }
    }

    /// Bounce in place: la traccia diventa una nuova traccia audio; l'originale viene silenziata.
    pub fn bounce_in_place(&mut self, id: u64) {
        let Some(t) = self.project.track(id).cloned() else { return };
        let Some(first) = t.regions.iter().map(|r| r.start).min() else { return };
        let sr = self.audio.sample_rate;
        self.plugins.store_states(&mut self.project);
        let (procs, _keep) = self.plugins.offline_processors(&self.project, sr);
        let audio = self.pool.render_list(&self.project);
        let Some(data) = engine::render::render_track(&self.project, id, sr, 2.0, procs, audio, false) else { return };
        let total = data.frames() as u64;
        let fid = match self.store_rendered(data, &format!("{} Bounce", t.name)) {
            Ok(f) => f,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let start = self.project.snap_bar_floor(first);
        let offset = ((self.project.tick_to_seconds(start as f64)) * sr as f64).round() as u64;
        let frames = total.saturating_sub(offset);
        let new_track = self.project.add_track(InstrumentKind::Audio);
        // La nuova traccia va subito sotto l'originale.
        if let Some(pos) = self.project.tracks.iter().position(|x| x.id == id) {
            let nt = self.project.tracks.pop().unwrap();
            self.project.tracks.insert(pos + 1, nt);
        }
        let rid = self.project.alloc_id();
        let clip = engine::AudioClip { file: fid, offset, frames, ..Default::default() };
        let len = self.project.clip_len_ticks(start, &clip).unwrap_or(PPQ);
        let mut r = Region::new(rid, format!("{} Bounce", t.name), start, len, Vec::new());
        r.audio = Some(clip);
        if let Some(nt) = self.project.track_mut(new_track) {
            nt.name = format!("{} Bounce", t.name);
            nt.color = t.color;
            nt.parent = t.parent;
            nt.regions.push(r);
        }
        if let Some(o) = self.project.track_mut(id) {
            o.mute = true;
        }
        self.select_region(new_track, rid);
        self.status = engine::tf!("Bounce di «{}» su una nuova traccia (l'originale è in mute)", "Bounced “{}” to a new track (the original is muted)", t.name);
    }

    /// Scrive un audio calcolato nella cartella del progetto e lo aggiunge ai file del progetto.
    pub fn store_rendered(&mut self, data: engine::AudioData, name: &str) -> Result<u64, String> {
        let dir = crate::audiopool::record_dir(self.path.as_deref());
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let safe: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
        let mut k = 1;
        let (path, stem) = loop {
            let stem = if k == 1 { safe.clone() } else { format!("{safe} {k}") };
            let p = dir.join(format!("{stem}.wav"));
            if !p.exists() {
                break (p, stem);
            }
            k += 1;
        };
        engine::audiofile::write_wav_f32(&path, &data)?;
        let id = self.project.alloc_id();
        self.project.audio_files.push(engine::AudioFileRef {
            id,
            path: path.to_string_lossy().into_owned(),
            name: stem,
            sample_rate: data.sample_rate,
            channels: data.channels.len() as u16,
            frames: data.frames() as u64,
        });
        self.pool.insert(id, data);
        Ok(id)
    }

    /// Strumento Colla: unisce le regioni selezionate della stessa traccia (più quella cliccata).
    pub fn glue_regions(&mut self, clicked: u64) {
        let Some(track) = self.track_of_region(clicked) else {
            return;
        };
        let mut ids = self.selected_region_ids();
        if !ids.contains(&clicked) {
            ids.push(clicked);
        }
        let Some(t) = self.project.track_mut(track) else {
            return;
        };
        let parts: Vec<Region> = t.regions.iter().filter(|r| ids.contains(&r.id)).cloned().collect();
        if parts.iter().any(|r| r.audio.is_some()) {
            self.glue_audio(track, ids);
            return;
        }
        if parts.len() < 2 {
            self.status = tx("Seleziona almeno due regioni della stessa traccia da unire", "Select at least two regions on the same track to join").into();
            return;
        }
        let Some(g) = engine::glue_regions(parts) else {
            return;
        };
        t.regions.retain(|r| !ids.contains(&r.id) || r.id == g.id);
        if let Some(r) = t.regions.iter_mut().find(|r| r.id == g.id) {
            *r = g.clone();
        } else {
            t.regions.push(g.clone());
        }
        self.select_region(track, g.id);
        self.status = tx("Regioni unite", "Regions joined").into();
    }

    // ---------------------------------------------------------------- modifica

    pub fn add_track(&mut self, kind: InstrumentKind) {
        let id = self.project.add_track(kind);
        crate::surpan::new_track_hook(self, id);
        self.place_below_selected(id);
        self.selected_track = Some(id);
        self.status = tx("Traccia aggiunta", "Track created").into();
    }

    /// Come in Logic, una traccia nuova va subito sotto la traccia selezionata (dopo le sue
    /// secondarie, se è uno stack) invece che in fondo.
    pub fn place_below_selected(&mut self, id: u64) {
        let Some(sel) = self.selected_track.filter(|s| *s != id) else { return };
        let Some(from) = self.project.tracks.iter().position(|x| x.id == id) else { return };
        if self.project.track(sel).is_none() {
            return;
        }
        let mut t = self.project.tracks.remove(from);
        let Some(si) = self.project.tracks.iter().position(|x| x.id == sel) else {
            self.project.tracks.insert(from.min(self.project.tracks.len()), t);
            return;
        };
        // Dopo le secondarie (anche annidate) della traccia selezionata.
        let mut at = si + 1;
        let mut owners = vec![sel];
        while at < self.project.tracks.len() && self.project.tracks[at].parent.is_some_and(|p| owners.contains(&p)) {
            owners.push(self.project.tracks[at].id);
            at += 1;
        }
        t.parent = self.project.tracks[si].parent;
        self.project.tracks.insert(at, t);
    }

    /// L'eliminazione è differita all'inizio del fotogramma successivo: durante il
    /// disegno gli indici delle tracce devono restare validi.
    ///
    /// Logic 13: se le tracce hanno regioni compare l'avviso «Vuoi eliminare la traccia e le
    /// regioni?» (dialogo_elimina_traccia_e_regioni: Annulla / Elimina, predefinito Elimina).
    pub fn delete_selected_track(&mut self) {
        let sel = self.selected_tracks();
        let with_regions = sel.iter().filter_map(|t| self.project.track(*t)).any(|t| !t.regions.is_empty());
        if !with_regions {
            self.pending_track_delete.extend(sel);
            return;
        }
        let text = format!("{}\n\n{}", tx("Vuoi eliminare la traccia e le regioni?", "Do you want to delete the track and its regions?"), tx("Se procedi, verranno eliminate anche le regioni sulla traccia.", "If you continue, the regions on the track will also be deleted."));
        crate::msgbox::ask(self, &text, &[tx("Annulla", "Cancel"), tx("Elimina", "Delete")], 1, Some(0), move |a, k| {
            if k == 1 {
                a.pending_track_delete.extend(sel);
            }
        });
    }

    /// Nuova traccia sotto quella selezionata (menu dell'intestazione).
    pub fn new_track_below(&mut self, kind: InstrumentKind) {
        let id = self.project.add_track(kind);
        self.place_below_selected(id);
        self.selected_track = Some(id);
        self.track_sel = vec![id];
    }

    #[cfg(test)]
    pub fn apply_pending_delete_for_test(&mut self) {
        self.apply_pending_delete();
    }

    fn apply_pending_delete(&mut self) {
        let ids = std::mem::take(&mut self.pending_track_delete);
        if !ids.is_empty() {
            self.plugins.store_states(&mut self.project);
        }
        for id in ids {
            self.project.remove_track(id);
            self.track_sel.retain(|t| *t != id);
            if self.selected_track == Some(id) {
                self.selected_track = None;
            }
            self.fix_selection();
            if self.selected_track.is_none() {
                self.selected_track = self.project.tracks.first().map(|t| t.id);
            }
            self.status = tx("Traccia eliminata", "Track deleted").into();
            // B-101: un progetto non resta mai senza tracce: si riapre «Crea nuova traccia» con
            // Annulla disattivato.
            if self.project.tracks.is_empty() && self.new_tracks.is_none() {
                self.open_new_tracks();
                if let Some(d) = &mut self.new_tracks {
                    d.no_cancel = true;
                }
            }
        }
    }

    pub fn delete_selection(&mut self) {
        if crate::automation::delete_selected(self) {
            return;
        }
        if self.marquee.is_some() {
            let inner = self.marquee_split();
            for t in &mut self.project.tracks {
                t.regions.retain(|x| !inner.contains(&x.id));
            }
            self.marquee = None;
            self.clear_region_selection();
            return;
        }
        // Elementi delle tracce globali selezionati (come in Logic: la sezione prima perde il contenuto).
        if let Some(id) = self.selected_section.take() {
            if self.project.section_has_content(id) {
                self.project.delete_section(id, true);
                self.selected_section = Some(id);
            } else {
                self.project.delete_section(id, false);
            }
            return;
        }
        if let Some(id) = self.selected_marker.take() {
            self.project.markers.retain(|m| m.id != id);
            return;
        }
        if self.selected_chord.is_some() {
            let sel = self.chord_selection();
            self.delete_chords(&sel);
            return;
        }
        if !self.selected_notes.is_empty() && self.bottom == Some(BottomTab::PianoRoll) {
            let sel = std::mem::take(&mut self.selected_notes);
            if let Some(r) = self.selected_region_mut() {
                let mut i = 0;
                r.notes.retain(|_| {
                    let keep = !sel.contains(&i);
                    i += 1;
                    keep
                });
            }
            return;
        }
        let ids = self.selected_region_ids();
        if ids.is_empty() {
            return;
        }
        crate::dragmode::before_delete(self, &ids);
        // Gli alias delle regioni eliminate diventano copie (le note restano).
        self.project.detach_aliases_of(&ids);
        for t in &mut self.project.tracks {
            t.regions.retain(|x| !ids.contains(&x.id));
        }
        self.clear_region_selection();
    }

    pub fn duplicate_selection(&mut self) {
        let ids = self.selected_region_ids();
        if ids.is_empty() {
            return;
        }
        // Il blocco selezionato viene copiato subito dopo la sua fine.
        let regions: Vec<(u64, Region)> = ids.iter().filter_map(|&r| Some((self.track_of_region(r)?, self.region_ref(r)?.clone()))).collect();
        let start = regions.iter().map(|(_, r)| r.start).min().unwrap_or(0);
        let end = regions.iter().map(|(_, r)| r.end()).max().unwrap_or(0);
        let shift = end - start;
        let mut new_ids = Vec::new();
        for (t, r) in regions {
            let id = self.project.alloc_id();
            if let Some(tr) = self.project.track_mut(t) {
                tr.regions.push(Region { id, start: r.start + shift, ..r });
            }
            new_ids.push((t, id));
        }
        if let Some(&(t, id)) = new_ids.first() {
            self.select_region(t, id);
            self.region_sel = new_ids.iter().map(|(_, r)| *r).collect();
        }
    }

    /// Crea una regione vuota di una battuta sulla traccia selezionata, alla posizione del cursore.
    pub fn new_region_at_playhead(&mut self) {
        let Some(t) = self.selected_track else { return };
        let b = self.project.bar_at(self.position().max(0.0) as u64);
        self.create_region(t, b.start, b.len);
    }

    pub fn create_region(&mut self, track: u64, start: u64, length: u64) {
        if self.project.track(track).is_some_and(|t| t.stack.is_some() || t.frozen.is_some() || t.is_aux_channel() || t.vca) {
            return; // niente regioni sulle principali degli stack e sulle tracce congelate
        }
        if self.project.track(track).is_some_and(|t| t.is_audio()) {
            // Su una traccia audio la matita apre l'importazione di un file, come in Logic.
            self.selected_track = Some(track);
            self.import_audio_at(Some(track), start);
            return;
        }
        let id = self.project.alloc_id();
        let name = self.project.track(track).map(|t| t.name.clone()).unwrap_or_default();
        // Su una traccia Session Player la matita crea una regione Session Player, come in Logic.
        let sp = self.project.track(track).and_then(|t| t.session_player().cloned());
        let mut r = Region::new(id, name, start, length, Vec::new());
        // Valori di default per la regione della traccia (Inspector, Logic 13).
        if let Some(d) = self.project.region_defaults.get(&track) {
            d.apply(&mut r);
        }
        if let Some(tr) = self.project.track_mut(track) {
            tr.regions.push(r);
        }
        self.select_region(track, id);
        if let Some(sp) = sp {
            crate::sessionplayer::generate_region(self, id, &sp);
        }
    }

    pub fn quantize_selected(&mut self) {
        let grid = self.pr_grid.ticks(self.project.ticks_per_bar());
        let sel = self.selected_notes.clone();
        if let Some(r) = self.selected_region_mut() {
            let s = if sel.is_empty() { None } else { Some(sel.as_slice()) };
            engine::quantize_notes(&mut r.notes, grid, s);
            self.status = tx("Note quantizzate", "Notes quantized").into();
        }
    }

    // ---------------------------------------------------------------- audio

    /// File → Importa → File audio: alla posizione del cursore, sulla traccia audio selezionata.
    pub fn import_audio_dialog(&mut self) {
        let at = self.project.snap_bar_floor(self.position().max(0.0) as u64);
        let track = self.selected_track.filter(|t| self.project.track(*t).is_some_and(|t| t.is_audio()));
        self.import_audio_at(track, at);
    }

    /// Applica il tempo rilevato alle regioni importate con "Usa Flex Time per l'audio importato".
    fn flex_import_tick(&mut self) {
        let pending = std::mem::take(&mut self.pending_flex_import);
        for rid in pending {
            let Some(file) = self.region_ref(rid).and_then(|r| r.audio.as_ref()).map(|c| c.file) else { continue };
            match self.pool.request_tempo(file) {
                None => self.pending_flex_import.push(rid),
                Some(est) => {
                    let Some(bpm) = est.map(|t| t.bpm) else { continue };
                    let start = self.region_ref(rid).map(|r| r.start).unwrap_or(0);
                    let pb = self.project.bpm_at(start);
                    if let Some(r) = self.region_mut(rid) {
                        if let Some(c) = r.audio.as_mut() {
                            c.follow_tempo = Some(bpm);
                            c.stretch = bpm / pb;
                        }
                    }
                    if let Some(c) = self.region_ref(rid).and_then(|r| r.audio.clone()) {
                        if let Some(len) = self.project.clip_len_ticks(start, &c) {
                            if let Some(r) = self.region_mut(rid) {
                                r.length = len;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Fase 26: applica il rilevamento loop a una regione importata. Se il file è riconosciuto
    /// come loop, il suo ritmo diventa un valore costante (Smart Tempo On) e la regione segue il
    /// tempo del progetto. Restituisce `false` finché l'analisi in background non è pronta.
    pub fn apply_loop_detection(&mut self, rid: u64) -> bool {
        let Some(file) = self.region_ref(rid).and_then(|r| r.audio.as_ref()).map(|c| c.file) else { return true };
        let Some(res) = self.pool.request_loop(file) else { return false };
        let Some(est) = res else { return true };
        if !est.is_loop {
            return true;
        }
        let start = self.region_ref(rid).map(|r| r.start).unwrap_or(0);
        let pb = self.project.bpm_at(start).max(1.0);
        if let Some(r) = self.region_mut(rid) {
            if let Some(c) = r.audio.as_mut() {
                c.follow_tempo = Some(est.bpm);
                c.stretch = est.bpm / pb;
                c.smart_tempo = engine::SmartTempo::On;
            }
        }
        if let Some(c) = self.region_ref(rid).and_then(|r| r.audio.clone()) {
            if let Some(len) = self.project.clip_len_ticks(start, &c) {
                if let Some(r) = self.region_mut(rid) {
                    r.length = len;
                }
            }
        }
        self.status = engine::tf!("Loop rilevato: {:.2} BPM ({} battute)", "Loop detected: {:.2} BPM ({} bars)", est.bpm, est.bars);
        true
    }

    pub fn import_audio_at(&mut self, track: Option<u64>, at: u64) {        let Some(files) = crate::ctlsurf::file_dialog().add_filter(tx("File audio", "Audio Files"), crate::audiopool::EXTENSIONS).pick_files() else {
            return;
        };
        if files.len() > 1 {
            // Più file: finestra "Aggiungi file selezionati" (nuove tracce, tracce esistenti, una traccia).
            self.import_target = (track, at);
            self.pending_import = Some(crate::importers::PendingImport::AudioFiles(files));
            return;
        }
        self.import_audio_files(&files, track, at);
    }

    /// Importa uno o più file: il primo va sulla traccia indicata (se audio), gli altri su tracce nuove.
    pub fn import_audio_files(&mut self, files: &[PathBuf], track: Option<u64>, at: u64) {
        self.import_audio_files_ext(files, track, at, None);
    }

    /// Come `import_audio_files`; con `follow` (tempo originale in BPM) le regioni seguono il
    /// tempo del progetto con il Flex Time, come i loop.
    pub fn import_audio_files_ext(&mut self, files: &[PathBuf], track: Option<u64>, at: u64, follow: Option<f64>) {
        let mut track = track.filter(|t| self.project.track(*t).is_some_and(|t| t.is_audio()));
        let mut ok = 0;
        let mut last_err = None;
        let mut last = None;
        for path in files {
            if !crate::audiopool::is_audio_path(path) {
                last_err = Some(engine::tf!("{}: formato non supportato", "{}: unsupported format", path.display()));
                continue;
            }
            match self.pool.import(&mut self.project, path) {
                Ok(f) => {
                    let tid = match track.take() {
                        Some(t) => {
                            // Traccia audio vuota: prende il nome del file, come in Logic.
                            if let Some(tr) = self.project.track_mut(t) {
                                if tr.regions.is_empty() && tr.name.starts_with("Audio ") {
                                    tr.name = f.name.clone();
                                }
                            }
                            t
                        }
                        None => {
                            let t = self.project.add_track(InstrumentKind::Audio);
                            if let Some(tr) = self.project.track_mut(t) {
                                tr.name = f.name.clone();
                            }
                            t
                        }
                    };
                    let rid = self.project.alloc_id();
                    let mut clip = engine::AudioClip { file: f.id, offset: 0, frames: f.frames, follow_tempo: follow, ..Default::default() };
                    if let Some(src) = follow {
                        clip.stretch = src / self.project.bpm_at(at);
                    }
                    let len = self.project.clip_len_ticks(at, &clip).unwrap_or(PPQ);
                    let mut r = Region::new(rid, f.name.clone(), at, len, Vec::new());
                    r.audio = Some(clip);
                    // Valori di default per la regione della traccia (Inspector, Logic 13).
                    if let Some(d) = self.project.region_defaults.get(&tid) {
                        d.apply(&mut r);
                    }
                    if let Some(t) = self.project.track_mut(tid) {
                        t.regions.push(r);
                    }
                    // "Usa Flex Time per l'audio importato": il tempo del file viene rilevato e la
                    // regione segue il tempo del progetto appena il rilevamento è pronto.
                    if follow.is_none() && self.project.settings.flex_imported {
                        self.pending_flex_import.push(rid);
                        let _ = self.pool.request_tempo(f.id);
                    }
                    // Fase 26: rilevamento loop all'importazione.
                    if self.project.settings.ext.loop_detection {
                        self.loop_pending.push(rid);
                        let _ = self.pool.request_loop(f.id);
                    }
                    last = Some((tid, rid));
                    ok += 1;
                }
                Err(e) => last_err = Some(format!("{}: {e}", path.display())),
            }
        }
        if let Some((t, r)) = last {
            self.select_region(t, r);
            self.selected_track = Some(t);
        }
        self.status = match (ok, last_err) {
            (0, Some(e)) => engine::tf!("Importazione non riuscita — {e}", "Import failed — {e}"),
            (n, Some(e)) => engine::tf!("Importati {n} file; errore — {e}", "Imported {n} files; error — {e}"),
            (1, None) => tx("File audio importato", "Audio file imported").into(),
            (n, None) => engine::tf!("Importati {n} file audio", "Imported {n} audio files"),
        };
    }

    /// Modifica distruttiva di un file audio: si scrive una copia modificata e tutte le regioni
    /// che usano il file passano alla copia (l'annulla torna al file originale).
    pub fn edit_audio_file(&mut self, file: u64, op: crate::wave::FileOp, range: (usize, usize)) -> Result<(), String> {
        let src = self.pool.files.get(&file).map(|l| l.data.clone()).ok_or_else(|| tx("file non caricato", "file not loaded").to_string())?;
        let fref = self.project.audio_file(file).cloned().ok_or_else(|| tx("file sconosciuto", "unknown file").to_string())?;
        let mut data = (*src).clone();
        crate::wave::apply_file_op(&mut data, op, range.0, range.1);
        let dir = crate::audiopool::record_dir(self.path.as_deref());
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let base: String = fref.name.split(" mod").next().unwrap_or(&fref.name).to_string();
        let mut k = 1;
        let (path, name) = loop {
            let name = format!("{base} mod{k}");
            let p = dir.join(format!("{name}.wav"));
            if !p.exists() {
                break (p, name);
            }
            k += 1;
        };
        engine::audiofile::write_wav_f32(&path, &data)?;
        let id = self.project.alloc_id();
        self.project.audio_files.push(engine::AudioFileRef { id, path: path.to_string_lossy().into_owned(), name, sample_rate: data.sample_rate, channels: data.channels.len() as u16, frames: data.frames() as u64 });
        self.pool.insert(id, data);
        for t in &mut self.project.tracks {
            for r in t.regions.iter_mut().chain(t.alternatives.iter_mut().flat_map(|a| a.regions.iter_mut())) {
                for c in r.clips_mut() {
                    if c.file == file {
                        c.file = id;
                    }
                }
            }
        }
        if let Some(s) = self.file_sel.as_mut() {
            s.0 = id;
        }
        Ok(())
    }

    // ---------------------------------------------------------------- file

    /// Come in Logic: "Desideri salvare il documento …?" con Non salvare / Annulla / Salva
    /// (finestra interna, confermabile anche dalla superficie). `then` si esegue se l'utente non annulla
    /// (e se il salvataggio riesce).
    pub fn confirm_discard_then(&mut self, then: impl FnOnce(&mut SonoraApp) + 'static) {
        if self.project == self.saved {
            then(self);
            return;
        }
        let text = engine::tf!("Desideri salvare il documento “{}”?", "Do you want to save the document “{}”?", self.project.name);
        crate::msgbox::ask(self, &text, &[tx("Non salvare", "Don't Save"), tx("Annulla", "Cancel"), tx("Salva", "Save")], 2, Some(1), move |a, k| match k {
            2 => {
                a.file_save(false);
                if a.project == a.saved {
                    then(a);
                }
            }
            0 => then(a),
            _ => {}
        });
    }

    pub fn file_new(&mut self) {
        self.confirm_discard_then(|a| {
            let mut p = Project::default();
            p.add_track(InstrumentKind::Drums);
            p.add_track(InstrumentKind::Synth);
            a.replace_project(p, None);
            a.status = tx("Nuovo progetto", "New Project").into();
        });
    }

    pub fn file_open(&mut self) {
        self.confirm_discard_then(|a| {
            let Some(path) = crate::ctlsurf::file_dialog().add_filter(tx("Progetto Sonora", "Sonora Project"), &["sonora"]).pick_file() else {
                return;
            };
            a.open_path(&path);
        });
    }

    /// Apre un progetto (con il recupero del salvataggio automatico, come in Logic).
    pub fn open_path(&mut self, path: &std::path::Path) {
        let path = path.to_path_buf();
        // Impostazioni ▸ Generali ▸ All'apertura di un progetto: chiudi il corrente o mantienilo
        // aperto (il nuovo progetto si apre in un'altra finestra di Sonora).
        if self.path.as_ref().is_some_and(|p| *p != path) {
            match crate::prefs::keep_current_open(self.prefs.when_opening) {
                Some(true) => return self.open_in_new_window(&path),
                Some(false) => {}
                None => {
                    let b = [tx("Chiudi il progetto corrente", "Close Current Project"), tx("Mantieni aperto", "Keep Open")];
                    crate::msgbox::ask(self, tx("Vuoi chiudere il progetto corrente o tenerlo aperto?", "Do you want to close the current project or keep it open?"), &b, 0, None, move |a, k| {
                        if k == 1 {
                            a.open_in_new_window(&path)
                        } else {
                            a.open_path_here(path)
                        }
                    });
                    return;
                }
            }
        }
        self.open_path_here(path);
    }

    fn open_in_new_window(&mut self, path: &std::path::Path) {
        self.status = match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg(path).spawn()) {
            Ok(_) => engine::tf!("Apertura di {} in una nuova finestra", "Opening {} in a new window", path.display()),
            Err(e) => e.to_string(),
        };
    }

    fn open_path_here(&mut self, path: std::path::PathBuf) {
        if let Some(auto) = crate::projmgmt::newer_autosave(&path) {
            let q = tx("Esiste una versione salvata automaticamente più recente di questo progetto. Vuoi usarla?", "There is a more recent autosaved version of this project. Do you want to use it?");
            crate::msgbox::yes_no(self, q, move |a, yes| {
                let src = if yes { auto } else { path.clone() };
                a.load_project_file(path, src)
            });
            return;
        }
        self.load_project_file(path.clone(), path);
    }

    /// Carica `source` (il progetto o il suo salvataggio automatico) come progetto `path`.
    fn load_project_file(&mut self, path: std::path::PathBuf, source: std::path::PathBuf) {
        match std::fs::read_to_string(&source) {
            Ok(s) => match Project::from_json(&s) {
                Ok(p) => {
                    let from_auto = source != path;
                    let mut p = p;
                    // Impostazioni progetto ▸ Generali ▸ Ripristina l'abilitazione alla registrazione.
                    if p.settings.ext.reset_rec_enable_inst {
                        for t in p.tracks.iter_mut().filter(|t| !t.is_audio()) {
                            t.rec_armed = false;
                        }
                    }
                    self.replace_project(p, Some(path.clone()));
                    if let Some(u) = crate::prefs::load_undo(&path) {
                        self.undo = u;
                    }
                    if from_auto {
                        // Versione recuperata: risulta modificata finché non si salva.
                        self.saved = Project::default();
                    }
                    crate::settings::add_recent(&path);
                    self.status = engine::tf!("Aperto {}", "Opened {}", path.display());
                }
                Err(e) => self.status = engine::tf!("File non valido: {e}", "Invalid file: {e}"),
            },
            Err(e) => self.status = engine::tf!("Errore di lettura: {e}", "Read error: {e}"),
        }
    }

    pub fn replace_project(&mut self, p: Project, path: Option<PathBuf>) {
        self.stop_recording();
        self.plugins.close_all_editors();
        self.audio.send(Command::Stop);
        self.audio.send(Command::Seek(0));
        self.pool.clear(&self.audio);
        self.project = p;
        self.ll_play.clear();
        crate::liveloops::migrate(self);
        self.saved = self.project.clone();
        self.path = path;
        self.undo.clear();
        self.redo.clear();
        self.pending_undo = None;
        self.history_jump = true;
        self.selected_track = self.project.tracks.first().map(|t| t.id);
        self.selected_region = None;
        self.selected_notes.clear();
        self.scroll_x = 0.0;
    }

    pub fn file_save(&mut self, save_as: bool) {
        let path = match (&self.path, save_as) {
            (Some(p), false) => p.clone(),
            _ => {
                let Some(mut p) = crate::ctlsurf::file_dialog().add_filter(tx("Progetto Sonora", "Sonora Project"), &["sonora"]).set_file_name(format!("{}.sonora", self.project.name)).save_file() else {
                    return;
                };
                if p.extension().is_none() {
                    p.set_extension("sonora");
                }
                p
            }
        };
        self.plugins.store_states(&mut self.project);
        self.history_jump = true;
        let copy_err = if self.project.settings.copy_audio { crate::audiopool::consolidate(&mut self.project, self.path.as_deref(), &path).err() } else { None };
        let copy_err = copy_err.or(crate::movie::on_save(&mut self.project, self.path.as_deref(), &path));
        match crate::projmgmt::write_project(&path, &self.project) {
            Ok(()) => {
                crate::settings::add_recent(&path);
                // «Salva la cronologia annullamenti con il progetto».
                crate::prefs::save_undo(&path, if self.prefs.save_undo_history { Some(&self.undo) } else { None });
                self.saved = self.project.clone();
                self.status = match copy_err {
                    Some(e) => engine::tf!("Salvato {}, ma alcuni file audio non sono stati copiati: {e}", "Saved {}, but some audio files weren't copied: {e}", path.display()),
                    None => engine::tf!("Salvato {}", "Saved {}", path.display()),
                };
                self.path = Some(path);
            }
            Err(e) => self.status = engine::tf!("Errore di salvataggio: {e}", "Save error: {e}"),
        }
    }

    pub fn export_wav(&mut self) {
        let Some(mut path) = crate::ctlsurf::file_dialog().add_filter(tx("Audio WAV", "WAV Audio"), &["wav"]).set_file_name(format!("{}.wav", self.project.name)).save_file() else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("wav");
        }
        self.plugins.store_states(&mut self.project);
        self.history_jump = true;
        let (procs, _keep) = self.plugins.offline_processors(&self.project, 44100);
        let audio = self.pool.render_list(&self.project);
        match engine::render::export_wav_full(&self.project, &path, 44100, procs, audio) {
            Ok(frames) => self.status = engine::tf!("Esportati {:.1} s in {}", "Bounced {:.1} s to {}", frames as f32 / 44100.0, path.display()),
            Err(e) => self.status = engine::tf!("Esportazione fallita: {e}", "Bounce failed: {e}"),
        }
    }

    /// Tracce da esportare: quelle dell'area delle tracce con regioni (non le principali degli stack).
    fn exportable_tracks(&self) -> Vec<u64> {
        self.project.tracks.iter().filter(|t| !t.channel_only && t.stack.is_none() && !t.regions.is_empty()).map(|t| t.id).collect()
    }

    fn safe_name(s: &str) -> String {
        s.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect::<String>().trim().to_string()
    }

    /// Scrive le tracce indicate come WAV nella cartella, una per file, tutte lunghe quanto il progetto.
    fn export_stems(&mut self, tracks: &[u64], dir: &std::path::Path) {
        self.plugins.store_states(&mut self.project);
        self.history_jump = true;
        let audio = self.pool.render_list(&self.project);
        let mut ok = 0;
        let mut last_err = None;
        for &id in tracks {
            let Some(name) = self.project.track(id).map(|t| t.name.clone()) else { continue };
            let (procs, _keep) = self.plugins.offline_processors(&self.project, 44100);
            let data = engine::render::render_stem(&self.project, id, 44100, 2.0, procs, audio.clone());
            let path = dir.join(format!("{} - {}.wav", Self::safe_name(&self.project.name), Self::safe_name(&name)));
            match engine::render::write_wav(&path, &data, 44100) {
                Ok(()) => ok += 1,
                Err(e) => last_err = Some(e.to_string()),
            }
        }
        self.status = match last_err {
            None => engine::tf!("Esportate {ok} tracce in {}", "Exported {ok} tracks to {}", dir.display()),
            Some(e) => engine::tf!("Esportate {ok} tracce; errore: {e}", "Exported {ok} tracks; error: {e}"),
        };
    }

    /// File → Esporta → Traccia come file audio (la traccia selezionata).
    pub fn export_track_audio(&mut self) {
        let Some(id) = self.selected_track else {
            self.status = tx("Seleziona una traccia da esportare", "Select a track to export").into();
            return;
        };
        let name = self.project.track(id).map(|t| t.name.clone()).unwrap_or_default();
        let Some(mut path) = crate::ctlsurf::file_dialog().add_filter(tx("Audio WAV", "WAV Audio"), &["wav"]).set_file_name(format!("{} - {}.wav", Self::safe_name(&self.project.name), Self::safe_name(&name))).save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("wav");
        }
        self.plugins.store_states(&mut self.project);
        self.history_jump = true;
        let audio = self.pool.render_list(&self.project);
        let (procs, _keep) = self.plugins.offline_processors(&self.project, 44100);
        let data = engine::render::render_stem(&self.project, id, 44100, 2.0, procs, audio);
        self.status = match engine::render::write_wav(&path, &data, 44100) {
            Ok(()) => engine::tf!("«{name}» esportata in {}", "“{name}” exported to {}", path.display()),
            Err(e) => engine::tf!("Esportazione fallita: {e}", "Export failed: {e}"),
        };
    }

    /// File → Esporta → Tutte le tracce come file audio (multitraccia per altri programmi).
    pub fn export_all_tracks(&mut self) {
        let tracks = self.exportable_tracks();
        if tracks.is_empty() {
            self.status = tx("Nessuna traccia con regioni da esportare", "No tracks with regions to export").into();
            return;
        }
        let Some(dir) = crate::ctlsurf::file_dialog().set_title(tx("Cartella per le tracce esportate", "Folder for the exported tracks")).pick_folder() else {
            return;
        };
        self.export_stems(&tracks, &dir);
    }

    /// Lo strumento clic sinistro dell'area tracce non è il Puntatore.
    pub fn tool_is_not_pointer(&self) -> bool {
        self.tool != Tool::Pointer
    }

    pub fn dirty(&self) -> bool {
        if self.project.folder_stack.is_empty() && self.saved.folder_stack.is_empty() {
            return self.project != self.saved;
        }
        // Aprire o chiudere una cartella non è una modifica.
        self.project != self.saved && self.project.collapsed() != self.saved.collapsed()
    }

    // ---------------------------------------------------------------- tastiera

    fn shortcuts(&mut self, ctx: &egui::Context) {
        // Finestra dei comandi in ascolto di un nuovo tasto: nessuna scorciatoia.
        if self.keys.capturing.is_some() {
            return;
        }
        // Fase 21: comandi da tastiera della finestra Environment attiva.
        if crate::envui::keys(self, ctx) {
            return;
        }
        // Menu Strumenti aperto: le lettere scelgono lo strumento.
        if let Some((_, piano)) = self.tool_menu {
            let tools: &[Tool] = if piano { &Tool::PIANO } else { &Tool::TIMELINE };
            let (chosen, esc) = ctx.input(|i| (tools.iter().copied().find(|t| t.key().is_some_and(|(k, sh)| i.key_pressed(k) && i.modifiers.shift == sh)), i.key_pressed(Key::Escape)));
            if let Some(t) = chosen {
                if piano {
                    self.pr_tool = t;
                } else {
                    self.tool = t;
                }
                self.tool_menu = None;
            } else if esc {
                self.tool_menu = None;
            }
            return;
        }
        let text_focus = ctx.text_edit_focused();
        if !text_focus && self.musical_typing {
            self.musical_typing_keys(ctx);
        }
        if !text_focus {
            crate::menubar::mixer_keys(self, ctx);
            crate::editorparity::local_menu_keys(self, ctx);
        }
        if !text_focus {
            crate::browser13::local_keys(self, ctx);
        }
        let fired = if text_focus {
            // Mentre si scrive valgono solo le combinazioni con Ctrl, e solo quelle si consumano
            // (prima si consumavano anche Invio e i tasti senza Ctrl, che non arrivavano al campo:
            // es. il Ritmo scritto nell'LCD non si applicava con Invio).
            self.keys.fired_where(ctx, true, true)
        } else {
            self.keys.fired(ctx, self.musical_typing)
        };
        if !text_focus && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.marquee = None;
            self.auto_sel.clear();
            self.tool = Tool::Pointer;
            self.pr_tool = Tool::Pointer;
        }
        // Live Loops: con scene o celle selezionate, Invio/Alt+Invio, frecce e Canc agiscono sulla griglia.
        let ll_keys = self.show_live_loops && (self.ll_scene_focus || !self.ll_queue.is_empty() || crate::liveloops::grid_focus(self));
        if !text_focus && !ll_keys && ctx.input(|i| i.key_pressed(Key::Backspace) && i.modifiers.is_none()) {
            self.delete_selection();
        }
        for a in fired {
            if ll_keys && crate::liveloops::grid_owns(self, a) && !matches!(a, crate::keys::Action::Delete) {
                continue;
            }
            if ll_keys && matches!(a, crate::keys::Action::ToStart | crate::keys::Action::GoToLastRegionEnd) {
                continue;
            }
            if ll_keys && self.ll_scene_focus && matches!(a, crate::keys::Action::Delete | crate::keys::Action::PrevRegion | crate::keys::Action::NextRegion | crate::keys::Action::NudgeLeft | crate::keys::Action::NudgeRight) {
                continue;
            }
            self.run_action(ctx, a);
        }
    }

    pub fn run_action(&mut self, ctx: &egui::Context, a: crate::keys::Action) {
        use crate::keys::Action as A;
        // Comandi aggiunti con la barra dei menu (menubar.rs).
        if crate::menubar::run_action(self, ctx, a) {
            return;
        }
        // Live Loops: con la griglia attiva i comandi di modifica agiscono sulle celle.
        if crate::liveloops::grid_action(self, a) {
            return;
        }
        match a {
            A::LiveLoops(n) => crate::liveloops::run_cmd(self, n),
            // Logic 13 (sessione 25).
            A::Browser13(n) => crate::browser13::run_cmd(self, n),
            A::SearchBrowser => {
                self.show_library = true;
                self.br13.focus_search = true;
                self.kfocus = "browser";
            }
            A::BrowserInstruments | A::BrowserEffects => {
                self.show_library = true;
                self.br13.view = if a == A::BrowserEffects { crate::browser13::View::Effects } else { crate::browser13::View::Instruments };
            }
            A::RemoveBypassedSends => {
                let before = self.project.clone();
                let ids: Vec<u64> = if self.track_sel.is_empty() { self.selected_track.into_iter().collect() } else { self.track_sel.clone() };
                let mut n = 0;
                for id in ids {
                    if let Some(t) = self.project.track_mut(id) {
                        let k = t.sends.len();
                        t.sends.retain(|s| s.on);
                        n += k - t.sends.len();
                    }
                }
                if n > 0 {
                    self.undo.push(before);
                    self.redo.clear();
                }
                self.status = engine::tf!("Mandate ignorate rimosse: {}", "Bypassed sends removed: {}", n);
            }
            A::StemSplitter => crate::stemwin::open_selected(self),
            A::StemPreset(n) => {
                if !crate::stemwin::apply_preset(self, n as usize) {
                    self.status = tx("Separatore stem: seleziona una sola regione audio", "Stem Splitter: select a single audio region").into();
                }
            }
            A::NarrowStrips => self.mixer_wide = !self.mixer_wide,
            A::StepRandomSteps => crate::stepseq::randomize_selected_steps(self),
            A::StepRandomRows => crate::stepseq::randomize_selected_rows(self),
            A::StepRandomAll => crate::stepseq::randomize_all_rows(self),
            A::SaveAsPatch => crate::browser13::run_cmd(self, 4),
            A::UseAsDefaultPatch => crate::browser13::use_as_default_patch(self),
            a if crate::arrcmds::handles(a) => self.run_arrange(a),
            a if crate::folderui::handles(a) => self.run_folder(a),
            a if crate::syncio::handles(a) => crate::syncio::run_action(self, a),
            a if crate::ctlsurf::handles(a) => crate::ctlsurf::run_action(self, a),
            A::PlayStop => self.toggle_play(),
            A::ToStart => {
                self.stop();
                if !self.playing() {
                    self.seek(0);
                }
            }
            A::Record => self.toggle_record(),
            A::Cycle => self.project.loop_enabled = !self.project.loop_enabled,
            A::Metronome => crate::recwin::toggle_metronome(self),
            A::FreeTempoRecording => self.free_tempo_record(),
            A::DiscardRecording => self.discard_and_return(),
            A::ReplaceToggle => self.project.replace = !self.project.replace,
            A::SpotErase => self.spot_erase = !self.spot_erase,
            A::PrevTakeOrComp | A::NextTakeOrComp => {
                let dir = if matches!(a, A::NextTakeOrComp) { 1 } else { -1 };
                for id in self.selected_region_ids() {
                    if let Some(r) = self.region_mut(id) {
                        r.step_take_or_comp(dir);
                    }
                }
            }
            A::LowLatency => self.project.low_latency = !self.project.low_latency,
            A::QuickSwipe => {
                for id in self.selected_region_ids() {
                    if let Some(r) = self.region_mut(id) {
                        r.quick_swipe = !r.quick_swipe;
                    }
                }
            }
            A::OnscreenKeyboard => self.show_keyboard = !self.show_keyboard,
            A::StepInputKeyboard => self.show_step_keyboard = !self.show_step_keyboard,
            A::AddToLoopLibrary => self.add_to_loop_library_dialog(),
            A::ImportOther => self.import_other(),
            A::OpenTakeFolder => {
                for id in self.selected_region_ids() {
                    if let Some(r) = self.region_mut(id) {
                        if r.is_take_folder() {
                            r.take_open = !r.take_open;
                        }
                    }
                }
            }
            A::CountIn => self.project.count_in_on = !self.project.count_in_on,
            A::Punch => self.project.punch_enabled = !self.project.punch_enabled,
            A::PrevBar => self.nudge(-1),
            A::NextBar => self.nudge(1),
            A::Delete => self.delete_selection(),
            A::Duplicate => self.duplicate_selection(),
            A::Quantize => self.quantize_selected(),
            A::PianoRoll => {
                self.bottom = if self.bottom == Some(BottomTab::PianoRoll) { None } else { Some(BottomTab::PianoRoll) };
            }
            A::Mixer => {
                self.bottom = if self.bottom == Some(BottomTab::Mixer) { None } else { Some(BottomTab::Mixer) };
            }
            A::ToolMenu => {
                let pos = ctx.pointer_latest_pos().unwrap_or(egui::pos2(400.0, 300.0));
                let piano = self.piano_area.is_some_and(|r| r.contains(pos));
                self.tool_menu = Some((pos, piano));
            }
            A::GlobalTracks => self.show_global = !self.show_global,
            A::Inspector => self.show_inspector = !self.show_inspector,
            A::Library => self.show_library = !self.show_library,
            A::Undo => self.undo(),
            A::Redo => self.redo(),
            A::Save => self.file_save(false),
            A::SaveAs => self.file_save(true),
            A::Open => self.file_open(),
            A::New => self.open_chooser(),
            A::Export => self.open_bounce_dialog(crate::bounce::BounceKind::Project),
            A::LoopRegion => {
                let ids = self.selected_region_ids();
                let to = ids.first().and_then(|&r| self.region_ref(r)).map(|r| !r.looped).unwrap_or(true);
                for id in ids {
                    if let Some(r) = self.region_mut(id).filter(|r| r.audio.is_none()) {
                        r.looped = to;
                    }
                }
            }
            A::MuteRegion => {
                let ids = self.selected_region_ids();
                let to = ids.first().and_then(|&r| self.region_ref(r)).map(|r| !r.muted).unwrap_or(true);
                for id in ids {
                    if let Some(r) = self.region_mut(id) {
                        r.muted = to;
                    }
                }
            }
            A::SplitAtPlayhead if self.marquee.is_some() => {
                let inner = self.marquee_split();
                if let Some(&f) = inner.first() {
                    if let Some(t) = self.track_of_region(f) {
                        self.select_region(t, f);
                    }
                    self.region_sel = inner;
                }
                self.marquee = None;
            }
            A::SplitAtPlayhead => {
                let at = self.position() as u64;
                let ids = self.selected_region_ids();
                let ids = if ids.is_empty() { self.project.tracks.iter().flat_map(|t| t.regions.iter()).filter(|r| r.start < at && r.end() > at).map(|r| r.id).collect() } else { ids };
                for id in ids {
                    self.split_region(id, at);
                }
            }
            A::AddMarker => {
                let id = self.project.alloc_id();
                let n = self.project.markers.len() + 1;
                // Come in Logic, "Crea marcatore" arrotonda alla misura più vicina.
                let tick = self.project.snap_bar_round(self.position().max(0.0) as u64);
                self.project.markers.retain(|m| m.tick != tick);
                self.project.markers.push(engine::Marker { id, tick, name: engine::tf!("Marker {n}", "Marker {n}"), length: 0, text: String::new(), color: None });
                self.project.markers.sort_by_key(|m| m.tick);
                self.show_global = true;
            }
            A::ZoomIn => self.px_per_beat = (self.px_per_beat * 1.4).min(crate::timeline::MAX_PX_PER_BEAT),
            A::ZoomOut => self.px_per_beat = (self.px_per_beat / 1.4).max(4.0),
            A::MusicalTyping => self.musical_typing = !self.musical_typing,
            A::ImportAudio => self.import_audio_dialog(),
            A::CaptureRecording => self.flashback_capture(),
            A::NoteRepeat => {
                // Come il pulsante Ripetizione nota di Logic: apre la finestra e attiva la funzione.
                self.kb.repeat_win = !self.kb.repeat_win;
                self.note_repeat = self.kb.repeat_win;
                self.send_note_repeat();
            }
            A::StepInput => self.step_input = !self.step_input,
            A::Browser => {
                // Dal Browser Loop si passa ai Browser (come in Logic), altrimenti si apre/chiude.
                if self.show_browser && self.browser.tab == 2 {
                    self.browser.tab = 1;
                } else {
                    self.show_browser = !self.show_browser;
                    if self.browser.tab == 2 {
                        self.browser.tab = 1;
                    }
                }
            }
            // Logic 13: il Browser Loop è confluito nel Browser unico (vista Loop e one-Shot).
            A::LoopBrowser => {
                let on = self.show_library && self.br13.view == crate::browser13::View::Loops;
                self.show_library = !on;
                self.br13.view = crate::browser13::View::Loops;
            }
            A::NewAudioTrack => self.add_track(InstrumentKind::Audio),
            A::Copy => self.copy_selection(false),
            A::Cut => self.copy_selection(true),
            A::Paste => self.paste(),
            A::SelectAll => {
                if self.bottom == Some(BottomTab::PianoRoll) && self.piano_area.is_some_and(|r| ctx.pointer_latest_pos().is_some_and(|p| r.contains(p))) {
                    let n = self.selected_region_ref().map(|r| r.notes.len()).unwrap_or(0);
                    self.selected_notes = (0..n).collect();
                } else {
                    self.region_sel = self.project.tracks.iter().filter(|t| !self.project.track_hidden(t)).flat_map(|t| t.regions.iter().map(|r| r.id)).collect();
                    if self.selected_region.is_none() {
                        self.selected_region = self.region_sel.first().and_then(|&r| Some((self.track_of_region(r)?, r)));
                    }
                }
            }
            A::Join => {
                if let Some(&first) = self.selected_region_ids().first() {
                    self.glue_regions(first);
                }
            }
            A::NewInstrumentTrack => self.add_track(InstrumentKind::Synth),
            A::NewExternalMidiTrack => {
                // Con i comandi da tastiera valgono le impostazioni correnti del riquadro Dettagli.
                let mut d = self.new_tracks_last.clone().unwrap_or_else(|| NewTracksDialog::new(crate::newtrack::MIDI));
                d.kind = crate::newtrack::MIDI;
                d.sub[0] = 1;
                d.count = 1;
                let inst: Vec<vst3host::PluginInfo> = self.plugins.instruments().into_iter().cloned().collect();
                self.create_tracks(&d, &inst);
            }
            A::DeleteTrack => self.delete_selected_track(),
            A::CreateStack => self.stack_dialog = Some(engine::StackKind::Folder),
            A::BounceInPlace => self.open_bounce_dialog(crate::bounce::BounceKind::RegionsInPlace),
            A::EditorToggle => {
                self.bottom = if self.bottom.is_some_and(|b| b != BottomTab::Mixer) { None } else { Some(BottomTab::PianoRoll) };
            }
            A::TrackMute | A::TrackSolo | A::RecordEnable | A::InputMonitor => {
                use crate::trackhdr::Btn;
                let btn = match a {
                    A::TrackMute => Btn::Mute,
                    A::TrackSolo => Btn::Solo,
                    A::RecordEnable => Btn::Record,
                    _ => Btn::Input,
                };
                let ids = self.selected_tracks();
                let idx: Vec<usize> = ids.iter().filter_map(|id| self.project.tracks.iter().position(|t| t.id == *id)).collect();
                if let Some(&f) = idx.first() {
                    let to = !crate::trackhdr::state(self, f, btn);
                    for i in idx {
                        crate::trackhdr::set(self, i, btn, to, false);
                    }
                }
            }
            A::PrevTrack | A::NextTrack => {
                let vis: Vec<u64> = self.project.tracks.iter().filter(|t| self.track_visible(t)).map(|t| t.id).collect();
                if !vis.is_empty() {
                    let cur = self.selected_track.and_then(|t| vis.iter().position(|&v| v == t));
                    let i = match (cur, a == A::NextTrack) {
                        (None, _) => 0,
                        (Some(i), true) => (i + 1).min(vis.len() - 1),
                        (Some(i), false) => i.saturating_sub(1),
                    };
                    self.click_track(vis[i], false);
                }
            }
            A::PrevRegion | A::NextRegion => {
                if self.bottom == Some(BottomTab::PianoRoll) && !self.selected_notes.is_empty() {
                    self.step_note_selection(a == A::NextRegion);
                } else {
                    self.step_region_selection(a == A::NextRegion);
                }
            }
            A::TransposeUp | A::TransposeDown => {
                let d: i32 = if a == A::TransposeUp { 1 } else { -1 };
                if self.bottom == Some(BottomTab::PianoRoll) && !self.selected_notes.is_empty() {
                    let sel = self.selected_notes.clone();
                    if let Some(r) = self.selected_region_mut() {
                        for i in sel {
                            if let Some(n) = r.notes.get_mut(i) {
                                n.pitch = (n.pitch as i32 + d).clamp(0, 127) as u8;
                            }
                        }
                    }
                } else {
                    for id in self.selected_region_ids() {
                        if let Some(r) = self.region_mut(id) {
                            if let Some(c) = &mut r.audio {
                                c.pitch_cents += d as f32 * 100.0;
                            } else {
                                r.transpose = (r.transpose as i32 + d).clamp(-48, 48) as i8;
                            }
                        }
                    }
                }
            }
            A::NudgeLeft | A::NudgeRight => {
                let step = engine::PPQ / 4; // valore di spostamento predefinito di Logic: 1/16
                let right = a == A::NudgeRight;
                if self.bottom == Some(BottomTab::PianoRoll) && !self.selected_notes.is_empty() {
                    let sel = self.selected_notes.clone();
                    if let Some(r) = self.selected_region_mut() {
                        for i in sel {
                            if let Some(n) = r.notes.get_mut(i) {
                                n.start = if right { n.start + step } else { n.start.saturating_sub(step) };
                            }
                        }
                    }
                } else {
                    for id in self.selected_region_ids() {
                        if let Some(r) = self.region_mut(id) {
                            r.start = if right { r.start + step } else { r.start.saturating_sub(step) };
                        }
                    }
                }
            }
            A::ZoomVIn => self.track_height = (self.track_height * 1.25).min(240.0),
            A::ZoomVOut => self.track_height = (self.track_height / 1.25).max(28.0),
            A::RenameTrack => {
                if let Some(t) = self.selected_track.and_then(|t| self.project.track(t)) {
                    self.rename = Some((RenameTarget::Track(t.id), t.name.clone()));
                }
            }
            A::FlattenTakes => {
                for id in self.selected_region_ids() {
                    if self.region_ref(id).is_some_and(|r| r.is_take_folder()) {
                        self.flatten_takes(id);
                    }
                }
            }
            A::NewAlternative => {
                if let Some(t) = self.selected_track {
                    self.project.new_track_alternative(t, false);
                }
            }
            A::RenameMarker => {
                if let Some(m) = self.marker_for_command() {
                    self.rename = Some((RenameTarget::Marker(m), self.project.markers.iter().find(|x| x.id == m).map(|x| x.name.clone()).unwrap_or_default()));
                }
            }
            A::DeleteMarker => {
                if let Some(m) = self.marker_for_command() {
                    self.project.markers.retain(|x| x.id != m);
                    self.selected_marker = None;
                }
            }
            A::PrevMarker | A::NextMarker => {
                let pos = self.position().max(0.0) as u64;
                let t = if a == A::NextMarker { self.project.markers.iter().map(|m| m.tick).filter(|&t| t > pos).min() } else { self.project.markers.iter().map(|m| m.tick).filter(|&t| t < pos).max() };
                if let Some(t) = t {
                    self.seek(t);
                }
            }
            A::LocatorsByRegions => self.set_locators_by_selection(true),
            A::Settings => self.prefswin.open = true,
            A::OpenAutomationSettings => self.prefswin.open_at(crate::prefswin::Tab::Automation, 0),
            A::ResetControllers => self.audio.send(Command::ResetControllers),
            A::ScoreSettings(n) => {
                self.score_cfg_tab = n;
                self.show_score_settings = true;
            }
            A::OpenExternalEditor => self.open_external_editor(),
            A::KeyCommands => self.keys.open = true,
            A::NewTracks => self.open_new_tracks(),
            A::ExportTrack => self.open_bounce_dialog(crate::bounce::BounceKind::ExportTracks),
            A::ExportAllTracks => self.open_bounce_dialog(crate::bounce::BounceKind::ExportAllTracks),
            A::ShowAutomation => self.show_automation = !self.show_automation,
            A::ShowOutputTrack => self.show_output_track = !self.show_output_track,
            A::ConfigureGlobalTracks => self.global_config = true,
            A::ShowArrangementTrack => self.toggle_global_row(0),
            A::ShowMarkerTrack => self.toggle_global_row(1),
            A::ShowChordTrack => self.toggle_global_row(2),
            A::ShowTempoTrack => self.toggle_global_row(4),
            A::ShowSignatureTrack => self.toggle_global_row(5),
            A::ShowVolumeTrack => self.toggle_global_row(6),
            A::OpenMovie => crate::movie::open_movie(self),
            A::RemoveMovie => crate::movie::remove_movie(self),
            A::ShowMovieTrack => crate::movie::toggle_track(self),
            A::ShowMovieWindow => crate::movie::toggle_window(self),
            A::ImportMovieAudio => crate::movieaudio::open_import(self),
            A::ExportMovieAudio => crate::movieaudio::open_export(self),
            A::CreateSceneMarkersAuto => crate::movieaudio::create_scene_markers(self, crate::movieaudio::Range::Auto),
            A::RemoveSceneMarkersAuto => crate::movieaudio::remove_scene_markers(self, crate::movieaudio::Range::Auto),
            A::OpenSmartTempo => self.show_smart_tempo = !self.show_smart_tempo,
            A::TempoOperations => {
                self.show_tempo_ops = true;
                self.tempo_op_bpm = self.project.bpm;
                self.tempo_op_bpm_to = self.project.bpm;
            }
            A::OpenScoreEditor => {
                self.show_score_editor = !self.show_score_editor;
            }
            A::ShowFlex => self.show_flex = !self.show_flex,
            A::ToggleLiveLoops => self.show_live_loops = !self.show_live_loops,
            A::SmartControls => {
                self.bottom = if self.bottom == Some(BottomTab::Smart) { None } else { Some(BottomTab::Smart) };
            }
            A::DuplicateTrack => self.duplicate_tracks(0),
            A::Screenset(n) => crate::keys::switch_screenset(self, n),
            other => self.run_action_ext(ctx, other),
        }
    }

    /// Tastiera del computer come tastiera musicale (riga A–K = tasti bianchi).
    /// Note tenute con la tastiera musicale.
    pub fn typing_held_pitches(&self) -> Vec<u8> {
        self.typing_held.iter().map(|h| h.2).collect()
    }

    fn musical_typing_keys(&mut self, ctx: &egui::Context) {
        const MAP: [(Key, i32); 13] = [(Key::A, 0), (Key::W, 1), (Key::S, 2), (Key::E, 3), (Key::D, 4), (Key::F, 5), (Key::T, 6), (Key::G, 7), (Key::Y, 8), (Key::H, 9), (Key::U, 10), (Key::J, 11), (Key::K, 12)];
        let Some(track) = self.selected_track else {
            return;
        };
        let (pressed, released, oct_down, oct_up) = ctx.input(|i| {
            let pressed: Vec<(Key, i32)> = MAP.iter().copied().filter(|(k, _)| i.key_pressed(*k) && !i.modifiers.command).collect();
            let released: Vec<Key> = MAP.iter().map(|(k, _)| *k).filter(|k| i.key_released(*k)).collect();
            (pressed, released, i.key_pressed(Key::Z), i.key_pressed(Key::X))
        });
        if oct_down {
            self.typing_octave = (self.typing_octave - 1).max(0);
        }
        if oct_up {
            self.typing_octave = (self.typing_octave + 1).min(8);
        }
        for (k, semi) in pressed {
            if self.typing_held.iter().any(|(hk, _, _)| *hk == k) {
                continue; // ripetizione automatica del tasto
            }
            let pitch = ((self.typing_octave + 1) * 12 + semi).clamp(0, 127) as u8;
            // Passa dal percorso MIDI dal vivo, così la tastiera musicale si può registrare.
            self.sync_engine();
            let velocity = self.kb.typing_vel;
            self.audio.send(Command::MidiIn { port: None, channel: 0, msg: engine::MidiMsg::NoteOn { pitch, velocity } });
            if let (true, Ok(mut v)) = (self.midi.ss_listen.load(std::sync::atomic::Ordering::Relaxed), self.midi.ss_tap.lock()) {
                v.push((0x90, pitch, velocity));
            }
            self.typing_held.push((k, track, pitch));
        }
        for k in released {
            if let Some(i) = self.typing_held.iter().position(|(hk, _, _)| *hk == k) {
                let (_, _t, p) = self.typing_held.remove(i);
                self.audio.send(Command::MidiIn { port: None, channel: 0, msg: engine::MidiMsg::NoteOff { pitch: p, velocity: engine::RELEASE_VELOCITY } });
                if let (true, Ok(mut v)) = (self.midi.ss_listen.load(std::sync::atomic::Ordering::Relaxed), self.midi.ss_tap.lock()) {
                    v.push((0x80, p, 0));
                }
            }
        }
    }

    /// Mixer e piano roll in finestre separate (più monitor).
    fn detached_windows(&mut self, ctx: &egui::Context) {
        if self.detached_mixer {
            let mut close = false;
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("mixer_window"),
                egui::ViewportBuilder::default().with_icon(crate::splash::window_icon()).with_title(tx("Mixer — Sonora", "Mixer — Sonora")).with_inner_size([900.0, 520.0]),
                |ui, _| {
                    if ui.input(|i| i.pointer.primary_pressed()) {
                        self.kfocus = "mixer_win";
                    }
                    egui::CentralPanel::default().frame(egui::Frame::new().fill(crate::theme::PANEL)).show(ui, |ui| mixer::show(self, ui));
                    if ui.input(|i| i.viewport().close_requested()) {
                        close = true;
                    }
                },
            );
            if close {
                self.detached_mixer = false;
            }
        }
        if self.detached_piano {
            let mut close = false;
            let pr_title = {
                let name = self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| self.project.name.clone());
                engine::tf!("{} - Piano roll", "{} - Piano Roll", name)
            };
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("piano_window"),
                egui::ViewportBuilder::default().with_icon(crate::splash::window_icon()).with_title(pr_title).with_inner_size([1024.0, 718.0]).with_position([20.0, 50.0]),
                |ui, _| {
                    if ui.input(|i| i.pointer.primary_pressed()) {
                        self.kfocus = "piano";
                    }
                    egui::CentralPanel::default().frame(egui::Frame::new().fill(crate::theme::PANEL)).show(ui, |ui| piano::show(self, ui));
                    if ui.input(|i| i.viewport().close_requested()) {
                        close = true;
                    }
                },
            );
            if close {
                self.detached_piano = false;
            }
        }
    }

    fn tool_menu_ui(&mut self, ctx: &egui::Context) {
        let Some((pos, piano)) = self.tool_menu else {
            return;
        };
        let tools: &[Tool] = if piano { &Tool::PIANO } else { &Tool::TIMELINE };
        let current = if piano { self.pr_tool } else { self.tool };
        let mut chosen = None;
        let r = egui::Area::new(egui::Id::unique("tool_menu")).fixed_pos(pos).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new(if piano { tx("Strumenti piano roll", "Piano Roll Tools") } else { tx("Strumenti", "Tools") }).strong());
                for &t in tools {
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(210.0, 22.0), egui::Sense::click());
                    if t == current || resp.hovered() {
                        ui.painter().rect_filled(rect, 3.0, crate::theme::ACCENT.gamma_multiply(if t == current { 0.6 } else { 0.3 }));
                    }
                    let icon = egui::Rect::from_min_size(rect.min, egui::vec2(24.0, 22.0));
                    crate::timeline::paint_tool_icon(ui.painter(), icon, t, crate::theme::TEXT);
                    ui.painter().text(rect.left_center() + egui::vec2(30.0, 0.0), egui::Align2::LEFT_CENTER, t.label(), egui::FontId::proportional(13.0), crate::theme::TEXT);
                    ui.painter().text(rect.right_center() - egui::vec2(6.0, 0.0), egui::Align2::RIGHT_CENTER, t.key_label(), egui::FontId::monospace(12.0), crate::theme::TEXT_DIM);
                    if resp.clicked() {
                        chosen = Some(t);
                    }
                }
            });
        });
        if let Some(t) = chosen {
            if piano {
                self.pr_tool = t;
            } else {
                self.tool = t;
            }
            self.tool_menu = None;
        } else if ctx.input(|i| i.pointer.any_pressed()) && !r.response.contains_pointer() {
            self.tool_menu = None;
        }
    }

    /// Divide le regioni ai bordi della selezione dello strumento Selezione e restituisce quelle interne.
    pub fn marquee_split(&mut self) -> Vec<u64> {
        let Some(m) = self.marquee.clone() else { return Vec::new() };
        for at in [m.start, m.end] {
            let ids: Vec<u64> = self.project.tracks.iter().filter(|t| m.tracks.contains(&t.id)).flat_map(|t| t.regions.iter()).filter(|r| r.start < at && r.end() > at).map(|r| r.id).collect();
            for id in ids {
                self.split_region(id, at);
            }
        }
        self.project.tracks.iter().filter(|t| m.tracks.contains(&t.id)).flat_map(|t| t.regions.iter()).filter(|r| r.start >= m.start && r.end() <= m.end).map(|r| r.id).collect()
    }

    /// "Nuova traccia Session Player…": la finestra Nuove tracce sulla scheda Session Player.
    pub fn open_new_session_player(&mut self) {
        let mut d = self.new_tracks_last.clone().unwrap_or_else(|| NewTracksDialog::new(crate::newtrack::SESSION));
        d.kind = crate::newtrack::SESSION;
        self.new_tracks = Some(d);
    }

    /// Traccia Session Player: strumento interno adatto (sostituibile con qualsiasi strumento,
    /// anche VST) e una regione Session Player di 8 battute all'inizio del progetto, come in Logic.
    pub fn add_session_player_track(&mut self, kind: engine::model::SessionPlayerKind, style: Option<&str>, default_chords: bool) -> u64 {
        use engine::model::SessionPlayerKind as K;
        // Il primo Session Player del progetto porta il ritmo del suo stile (come in Logic).
        let first = self.project.tracks.iter().all(|t| t.regions.is_empty());
        let id = self.project.add_track(if kind == K::Drummer { InstrumentKind::Drums } else { InstrumentKind::Synth });
        crate::surpan::new_track_hook(self, id);
        self.place_below_selected(id);
        self.selected_track = Some(id);
        self.track_sel = vec![id];
        let mut sp = engine::model::SessionPlayerParams { kind, ..Default::default() };
        sp.style = style.unwrap_or(crate::sessionplayer::default_style(kind)).into();
        sp.pieces = crate::sessionplayer::default_pieces(&sp);
        crate::sessionplayer::apply_group(&mut sp);
        let preset = crate::sessionplayer::presets_for(kind, &sp.style)[0];
        crate::sessionplayer::apply_preset(&mut sp, preset);
        if first {
            if let Some(st) = crate::sessionplayer::style_of(kind, &sp.style) {
                self.project.bpm = st.bpm;
                self.project.refresh_audio_lengths();
            }
        }
        if kind != K::Drummer && default_chords {
            crate::sessionplayer::add_default_progression(self);
        }
        if let Some(t) = self.project.track_mut(id) {
            t.name = crate::sessionplayer::instrument_name(kind, &sp.style).into();
            // Le tracce Session Player sono gialle, come le loro regioni in Logic.
            t.color = [0xf2, 0xc2, 0x1e];
            t.no_transpose = kind == K::Drummer;
            // Channel strip di partenza come in Logic: batteria con EQ, basso con compressore,
            // tastiere con compressore e riverbero (con gli effetti interni di Sonora).
            // B-030: la batteria ha Channel EQ + Limiter in insert.
            if kind == K::Drummer {
                t.sfx = vec![engine::audiofx::AudioFx::default_of(engine::audiofx::K_CHANNEL_EQ), engine::audiofx::AudioFx::default_of(engine::audiofx::K_LIMITER)];
            } else {
                t.fx.eq_on = true;
            }
            t.fx.comp_enabled = kind != K::Drummer;
            if kind == K::KeyboardPlayer {
                t.fx.reverb_send = 0.2;
            }
        }
        let rid = self.project.alloc_id();
        let len = self.project.ticks_per_bar() * 8;
        let player = match kind {
            K::Drummer => "Drummer",
            K::BassPlayer => "Bass Player",
            K::KeyboardPlayer => "Keyboard Player",
        };
        let name = format!("{player} - {}", crate::sessionplayer::style_label(kind, &sp.style));
        if let Some(t) = self.project.track_mut(id) {
            t.regions.push(Region::new(rid, name, 0, len, Vec::new()));
        }
        crate::sessionplayer::generate_region(self, rid, &sp);
        self.select_region(id, rid);
        id
    }

    pub fn open_new_tracks(&mut self) {
        // Come in Logic la finestra ricorda l'ultimo tipo scelto.
        let last = self.new_tracks_last.clone();
        self.new_tracks = Some(last.unwrap_or_else(|| NewTracksDialog::new(crate::newtrack::MIDI)));
    }

    /// Nuova traccia con impostazioni duplicate: stesso strumento ed effetti, senza regioni.
    pub fn duplicate_track(&mut self) {
        let Some(src) = self.selected_track.and_then(|t| self.project.track(t)).cloned() else { return };
        if src.stack.is_some() {
            return;
        }
        self.plugins.store_states(&mut self.project);
        let src = self.project.track(src.id).cloned().unwrap_or(src);
        let id = self.project.alloc_id();
        let mut t = src.clone();
        t.id = id;
        t.regions.clear();
        t.frozen = None;
        t.alternatives.clear();
        t.alt_active = 0;
        t.solo = false;
        if let engine::Instrument::Plugin(p) = &mut t.instrument {
            p.uid = self.project.alloc_id();
        }
        for p in &mut t.inserts {
            p.uid = self.project.alloc_id();
        }
        if let engine::Instrument::Audio(p) = &mut t.instrument {
            p.armed = false;
        }
        t.name = next_copy_name(&src.name, &self.project);
        let at = self.project.tracks.iter().position(|x| x.id == src.id).map(|i| i + 1).unwrap_or(self.project.tracks.len());
        self.project.tracks.insert(at, t);
        self.selected_track = Some(id);
        self.track_sel = vec![id];
    }

    /// Fine della pressione con lo strumento Solo: ferma e ripristina i solo.
    fn solo_tool_release(&mut self, ctx: &egui::Context) {
        if self.solo_tool.is_some() && !ctx.input(|i| i.pointer.primary_down()) {
            self.solo_tool = None;
            if self.playing() {
                self.toggle_play();
            }
            self.audio.send(Command::SoloRegions(Vec::new()));
        }
    }

    /// Marker per «Rinomina/Elimina marker»: quello selezionato, altrimenti quello alla posizione del cursore.
    pub fn marker_for_command(&self) -> Option<u64> {
        if let Some(m) = self.selected_marker {
            return Some(m);
        }
        let pos = self.position().max(0.0) as u64;
        self.project.markers.iter().enumerate().filter(|(i, m)| m.tick <= pos && self.project.marker_end(*i) > pos).map(|(_, m)| (m.tick, m.id)).max().map(|x| x.1)
    }

    /// Copia (o taglia) le note selezionate nel piano roll, altrimenti le regioni selezionate.
    pub fn copy_selection(&mut self, cut: bool) {
        if self.selected_chord.is_some() && self.selected_region_ids().is_empty() {
            self.copy_chords(cut);
            return;
        }
        if self.marquee.is_some() && !(self.bottom == Some(BottomTab::PianoRoll) && !self.selected_notes.is_empty()) {
            // Selezione: si copiano solo le parti dentro l'intervallo.
            let snapshot = self.project.clone();
            let inner = self.marquee_split();
            let regions: Vec<(u64, Region)> = inner.iter().filter_map(|&r| Some((self.track_of_region(r)?, self.region_ref(r)?.clone()))).collect();
            self.clipboard = Some(Clipboard::Regions(regions));
            self.clip_sync = true;
            if cut {
                for t in &mut self.project.tracks {
                    t.regions.retain(|x| !inner.contains(&x.id));
                }
                self.marquee = None;
                self.clear_region_selection();
            } else {
                // Copia: le regioni restano intere.
                self.project = snapshot;
                self.fix_selection();
            }
            return;
        }
        if self.bottom == Some(BottomTab::PianoRoll) && !self.selected_notes.is_empty() {
            let sel = self.selected_notes.clone();
            let Some(r) = self.selected_region_ref() else { return };
            let mut notes: Vec<engine::Note> = sel.iter().filter_map(|&i| r.notes.get(i).cloned()).collect();
            let first = notes.iter().map(|n| n.start).min().unwrap_or(0);
            for n in &mut notes {
                n.start -= first;
            }
            self.clipboard = Some(Clipboard::Notes(notes));
            self.clip_sync = true;
            if cut {
                self.delete_selection();
            }
            return;
        }
        let ids = self.selected_region_ids();
        let regions: Vec<(u64, Region)> = ids.iter().filter_map(|&r| Some((self.track_of_region(r)?, self.region_ref(r)?.clone()))).collect();
        if regions.is_empty() {
            return;
        }
        self.clipboard = Some(Clipboard::Regions(regions));
        self.clip_sync = true;
        if cut {
            self.delete_selection();
        }
    }

    /// Incolla alla posizione del cursore: le note nella regione aperta, le regioni sulla traccia selezionata.
    pub fn paste(&mut self) {
        let Some(clip) = self.clipboard.clone() else { return };
        let pos = self.position().max(0.0) as u64;
        match clip {
            Clipboard::Chords(v) => self.paste_chords(&v),
            Clipboard::Notes(notes) => {
                let Some(r) = self.selected_region_mut() else { return };
                let at = pos.saturating_sub(r.start);
                let base = r.notes.len();
                r.notes.extend(notes.iter().map(|n| engine::Note { start: n.start + at, ..n.clone() }));
                let len = r.notes.len();
                self.selected_notes = (base..len).collect();
            }
            Clipboard::Regions(regions) => {
                let first = regions.iter().map(|(_, r)| r.start).min().unwrap_or(0);
                // Le regioni di una sola traccia vanno sulla traccia selezionata (se compatibile), come in Logic.
                let single = regions.iter().all(|(t, _)| *t == regions[0].0);
                let target = self.selected_track.filter(|&t| single && self.project.track(t).is_some_and(|tr| tr.stack.is_none() && tr.frozen.is_none() && tr.is_audio() == regions[0].1.audio.is_some()));
                let mut new_ids = Vec::new();
                for (t, r) in regions {
                    let t = target.unwrap_or(t);
                    let id = self.project.alloc_id();
                    if let Some(tr) = self.project.track_mut(t) {
                        tr.regions.push(Region { id, start: r.start - first + pos, ..r });
                        new_ids.push((t, id));
                    }
                }
                if let Some(&(t, id)) = new_ids.first() {
                    self.select_region(t, id);
                    self.region_sel = new_ids.iter().map(|(_, r)| *r).collect();
                }
            }
        }
    }

    /// Frecce sinistra/destra: seleziona la regione precedente o successiva della traccia.
    fn step_region_selection(&mut self, next: bool) {
        let Some(tid) = self.selected_track else { return };
        let Some(t) = self.project.track(tid) else { return };
        let mut regs: Vec<(u64, u64)> = t.regions.iter().map(|r| (r.start, r.id)).collect();
        regs.sort();
        let cur = self.selected_region.filter(|(t, _)| *t == tid).and_then(|(_, r)| regs.iter().position(|x| x.1 == r));
        let pick = match cur {
            Some(i) if next => regs.get(i + 1),
            Some(i) => i.checked_sub(1).and_then(|i| regs.get(i)),
            None => {
                let pos = self.position().max(0.0) as u64;
                if next { regs.iter().find(|x| x.0 >= pos) } else { regs.iter().rev().find(|x| x.0 < pos) }
            }
        };
        if let Some(&(_, id)) = pick {
            self.select_region(tid, id);
        }
    }

    /// Frecce sinistra/destra nel piano roll: seleziona la nota precedente o successiva.
    fn step_note_selection(&mut self, next: bool) {
        let Some(r) = self.selected_region_ref() else { return };
        let mut order: Vec<usize> = (0..r.notes.len()).collect();
        order.sort_by_key(|&i| (r.notes[i].start, r.notes[i].pitch));
        let cur = self.selected_notes.last().and_then(|c| order.iter().position(|i| i == c));
        let pick = match cur {
            Some(i) if next => order.get(i + 1),
            Some(i) => i.checked_sub(1).and_then(|i| order.get(i)),
            None => order.first(),
        };
        if let Some(&i) = pick {
            self.selected_notes = vec![i];
        }
    }

    /// Finestra «Crea stack di tracce» (Ctrl+Maiusc+D), come in Logic.
    fn stack_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(mut kind) = self.stack_dialog else { return };
        let mut done = None;
        egui::Window::new(tx("Crea pila di tracce", "Create Track Stack")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.radio_value(&mut kind, engine::StackKind::Folder, tx("Stack cartella", "Folder Stack"));
            ui.label(egui::RichText::new(tx("Raggruppa le tracce: volume, mute e solo della principale valgono per tutte.", "Groups the tracks: the main track's volume, mute and solo control them all.")).small());
            ui.radio_value(&mut kind, engine::StackKind::Summing, tx("Stack di somma", "Summing Stack"));
            ui.label(egui::RichText::new(tx("Le uscite delle secondarie vanno in un bus: la principale funziona come un canale aux.", "Subtracks are routed to a bus: the main track works like an aux channel.")).small());
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    done = Some(false);
                }
                if crate::theme::btn(ui, tx("Crea", "Create")).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                    done = Some(true);
                }
            });
        });
        // Anche sull'LCD delle superfici (pulsanti e radio sotto il display).
        if done.is_none() {
            match crate::ctlsurf::modal(self, "stack", tx("Crea pila di tracce", "Create Track Stack"), &[tx("Cartel.", "Folder"), tx("Somma", "Summing"), tx("Annulla", "Cancel"), tx("Crea", "Create")], 3, Some(2)) {
                Some(0) => kind = engine::StackKind::Folder,
                Some(1) => kind = engine::StackKind::Summing,
                Some(2) => done = Some(false),
                Some(3) => done = Some(true),
                _ => {}
            }
        }
        match done {
            Some(true) => {
                self.stack_dialog = None;
                self.create_stack(kind);
            }
            Some(false) => self.stack_dialog = None,
            None => self.stack_dialog = Some(kind),
        }
    }

    fn rename_ui(&mut self, ctx: &egui::Context) {
        let Some((target, mut text)) = self.rename.clone() else {
            return;
        };
        let mut done = None;
        egui::Window::new(tx("Rinomina", "Rename")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            let r = ui.text_edit_singleline(&mut text);
            r.request_focus();
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, "OK").clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                    done = Some(true);
                }
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    done = Some(false);
                }
            });
        });
        match done {
            Some(true) => {
                match target {
                    RenameTarget::Marker(id) => {
                        if let Some(m) = self.project.markers.iter_mut().find(|m| m.id == id) {
                            m.name = text;
                        }
                    }
                    RenameTarget::Section(id) => {
                        if let Some(s) = self.project.sections.iter_mut().find(|s| s.id == id) {
                            s.name = text;
                        }
                    }
                    RenameTarget::Region(id) => {
                        if let Some(r) = self.region_mut(id) {
                            r.name = text;
                        }
                    }
                    RenameTarget::Track(id) => {
                        if let Some(t) = self.project.track_mut(id) {
                            if !text.trim().is_empty() {
                                t.name = text;
                            }
                        }
                    }
                }
                self.rename = None;
            }
            Some(false) => self.rename = None,
            None => self.rename = Some((target, text)),
        }
    }

    /// Scala adattiva dell'interfaccia (niente zoom manuale, come in Logic): le misure sono in punti
    /// Mac; su Windows la scala segue l'altezza del monitor (in punti logici), così l'interfaccia ha
    /// la stessa proporzione rispetto allo schermo che ha Logic su Mac.
    fn apply_ui_zoom(&mut self, ctx: &egui::Context) {
        if !self.ui_zoom_set {
            ctx.options_mut(|o| o.zoom_with_keyboard = false);
        }
        // L'altezza del monitor si legge solo a zoom 1 (all'avvio) e quando cambia il fattore DPI
        // nativo (finestra spostata su un altro monitor): leggerla a ogni fotogramma con lo zoom già
        // applicato faceva oscillare la scala.
        let native = ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0);
        let key = egui::Id::new("sonora_ui_zoom_native");
        let prev: Option<f32> = ctx.data(|d| d.get_temp(key));
        if self.ui_zoom_set && prev.is_some_and(|p| (p - native).abs() < 0.001) {
            return;
        }
        if (ctx.zoom_factor() - 1.0).abs() > 0.001 {
            // Torna a zoom 1 e misura al fotogramma successivo.
            ctx.set_zoom_factor(1.0);
            ctx.request_repaint();
            return;
        }
        let Some(m) = ctx.input(|i| i.viewport().monitor_size) else { return };
        // Audit 20/11 (ax/finestre): Logic gira a 2560×1440 a scala 1×, quindi 1 punto di Logic =
        // 1 punto di Sonora a 1440 righe. Le misure del codice sono i punti esatti dell'AX.
        let z = ui_zoom_for_height(m.y);
        ctx.set_zoom_factor(z);
        self.ui_zoom_last = z;
        self.ui_zoom_set = true;
        ctx.data_mut(|d| d.insert_temp(key, native));
    }

    fn update_meters(&mut self) {
        let n = self.project.tracks.len();
        self.meters.resize(n, (0.0, 0.0));
        let fall = 0.88;
        for i in 0..n {
            let (l, r) = self.audio.shared.track_meter(i);
            let m = &mut self.meters[i];
            m.0 = l.max(m.0 * fall);
            m.1 = r.max(m.1 * fall);
        }
        let (l, r) = self.audio.shared.master_meter();
        self.master_meter = (l.max(self.master_meter.0 * fall), r.max(self.master_meter.1 * fall));
        crate::surpan::update_meters(self);
    }

    fn title(&self) -> String {
        // Logic: «Senza nome - Tracce» (nome del progetto senza estensione, trattino, finestra).
        let name = self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| self.project.name.clone());
        // Dentro una cartella: "Progetto: Cartella", come in Logic.
        let mut name = name;
        for f in self.project.folder_path() {
            name = format!("{name}: {f}");
        }
        format!("{} - {}", name, tx("Tracce", "Tracks"))
    }
}

impl SonoraApp {
    /// Applica alla mappa degli accordi gli accordi appresi dal Chord Trigger (dal motore).
    fn apply_learnt_chords(&mut self) {
        let learnt = engine::midifx::take_learnt_chords();
        for lc in learnt {
            for t in self.project.tracks.iter_mut() {
                let mut done = false;
                for fx in t.midi_fx.iter_mut() {
                    if let engine::MidiFx::ChordTrigger(p) = fx {
                        if p.learn {
                            if lc.multi {
                                p.chords.retain(|(k, _)| *k != lc.key);
                                p.chords.push((lc.key, lc.intervals.clone()));
                            } else {
                                p.single = lc.intervals.clone();
                            }
                            done = true;
                            break;
                        }
                    }
                }
                if done {
                    break;
                }
            }
        }
    }
}

impl eframe::App for SonoraApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.mods = ctx.input(|i| i.modifiers);
        engine::set_io_labels(&self.project.io_labels);
        self.apply_ui_zoom(&ctx);
        self.apply_folder_op();
        // Smart Tempo: si applica appena l'analisi del tempo del file è pronta.
        if !self.smart_tempo_pending.is_empty() {
            let ids = std::mem::take(&mut self.smart_tempo_pending);
            for id in ids {
                if !crate::flexview::apply_smart_tempo(self, id) {
                    self.smart_tempo_pending.push(id);
                }
            }
            if !self.smart_tempo_pending.is_empty() {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        // Fase 26: rilevamento loop all'importazione (in background).
        crate::stemwin::poll(self);
        if !self.loop_pending.is_empty() {
            let ids = std::mem::take(&mut self.loop_pending);
            for id in ids {
                if !self.apply_loop_detection(id) {
                    self.loop_pending.push(id);
                }
            }
            if !self.loop_pending.is_empty() {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        self.last_pointer = ctx.pointer_latest_pos().or(self.last_pointer);
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(h) = frame.window_handle() {
                if let RawWindowHandle::Win32(w) = h.as_raw() {
                    vst3host::editor::set_owner_window(w.hwnd.get());
                }
            }
        }
        let _ = &frame;
        // All'avvio, come in Logic, c'è solo la finestra "Scegli un progetto": la finestra
        // principale si apre dopo la scelta (con "Crea nuova traccia" per un progetto vuoto).
        if self.startup {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(crate::theme::PANEL)).show(ui, |ui| crate::projmgmt::chooser_window(self, ui, &ctx));
            crate::projmgmt::show(self, &ctx);
            crate::prefs::startup_dialog(self, &ctx);
            if self.pm.chooser.is_none() {
                self.startup = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Title("Sonora".into()));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1400.0, 860.0)));
                if let Some(cmd) = egui::ViewportCommand::center_on_screen(&ctx) {
                    ctx.send_viewport_cmd(cmd);
                }
            }
            return;
        }
        // Automazione in lettura: i controlli seguono le curve (prima dell'istantanea per l'annulla).
        crate::automation::apply_read(self);
        let before = self.project.clone();
        self.apply_pending_delete();
        // Note di anteprima da spegnere.
        let now = std::time::Instant::now();
        let offs: Vec<(u64, u8)> = self.pending_note_offs.iter().filter(|o| o.0 <= now).map(|o| (o.1, o.2)).collect();
        self.pending_note_offs.retain(|o| o.0 > now);
        for (t, p) in offs {
            self.note_off(t, p);
        }
        if let Some(id) = self.pending_freeze.take() {
            self.toggle_freeze(id);
        }
        if let Some(id) = self.pending_bounce.take() {
            self.bounce_in_place(id);
        }

        if self.bottom != Some(BottomTab::PianoRoll) {
            self.piano_area = None;
        }
        self.shortcuts(&ctx);
        // Il driver ASIO ha cambiato buffer o frequenza dal suo pannello: si riavvia l'audio.
        if asiohost::reset_requested() {
            self.restart_audio();
        }
        self.update_meters();
        self.poll_recording();
        self.flex_import_tick();
        // Come in Logic, togliendo il Loop si azzera la durata del loop impostata a mano.
        for t in &mut self.project.tracks {
            for r in &mut t.regions {
                if !r.looped && r.loop_len > 0 {
                    r.loop_len = 0;
                }
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            crate::quickhelp::open_guide();
        }
        {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            self.selected_region_ids().hash(&mut h);
            self.marquee.as_ref().map(|m| (m.start, m.end)).hash(&mut h);
            self.selected_notes.hash(&mut h);
            self.selected_marker.hash(&mut h);
            let sig = h.finish();
            if sig != self.sel_sig {
                self.sel_sig = sig;
                self.auto_set_locators();
            }
        }
        self.midi.target.store(self.selected_track.unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
        // Traccia con il fuoco per il MIDI dal vivo (le tracce che condividono un channel strip
        // suonano sul loro canale).
        let focus = self.selected_track.unwrap_or(0);
        if focus != self.focus_sent {
            self.focus_sent = focus;
            self.audio.send(Command::Focus(focus));
        }
        let g = self.audio_prefs.input_gain_db();
        if self.input_gain_sent.as_ref() != Some(&g) {
            self.audio.send(Command::SetInputGain(g.clone()));
            self.input_gain_sent = Some(g);
        }

        // Barra dei menu alta 24 pt nella fascia che in Logic è la barra del titolo (0…24 della
        // finestra, stesso grigio della barra di controllo): così tutto il resto ha le stesse
        // coordinate dell'AX di Logic (barra di controllo 24…87, Inspector e area tracce da 87).
        // Colore della fascia di Logic 13 (base_finestra_principale_2560x1396.png, righe 0…27):
        // fondo #1e1e1e, riga 0 #5d5d5d, testo chiaro.
        egui::Panel::top("menu").resizable(false).show_separator_line(false).exact_size(MENU_BAR_H).frame(egui::Frame::new().fill(crate::theme::MENU_BAR_BG).inner_margin(egui::Margin { left: 8, right: 8, top: 0, bottom: 0 })).show(ui, |ui| {
            let r = ui.max_rect();
            let top = egui::Rect::from_min_max(egui::pos2(r.left() - 8.0, r.top()), egui::pos2(r.right() + 8.0, r.top() + 1.0));
            ui.painter().rect_filled(top, 0.0, crate::theme::MENU_BAR_TOP);
            let fg = crate::theme::MENU_BAR_FG;
            // Testo scuro; nessuna evidenziazione al passaggio del mouse, pillola grigio chiaro
            // sul titolo aperto (`menumodel::bar_title_style`, BUG_04-12).
            ui.visuals_mut().override_text_color = None;
            ui.visuals_mut().widgets.inactive.fg_stroke.color = fg;
            ui.visuals_mut().widgets.noninteractive.fg_stroke.color = fg;
            crate::theme::mac_menu_visuals(ui.visuals_mut());
            transport::menu_bar(self, ui);
        });
        if self.show_control_bar {
            // Barra di controllo di Logic 13: da y 28 (sotto la fascia del titolo) a 85, poi 2 pt neri
            // fino a 87 (PNG base_finestra_principale_2560x1396); coordinate assolute dentro.
            egui::Panel::top("transport").resizable(false).show_separator_line(false).exact_size(CONTROL_BAR_H).frame(egui::Frame::new().fill(crate::theme::CONTROL_BAR).inner_margin(egui::Margin::same(0))).show(ui, |ui| {
                crate::controlbar::bar(self, ui);
            });
        }
        if self.show_toolbar {
            egui::Panel::top("toolbar").frame(egui::Frame::new().fill(crate::theme::PANEL).inner_margin(egui::Margin::symmetric(8, 2))).show(ui, |ui| {
                crate::toolbar::show(self, ui);
            });
        }
        // Logic non ha una barra di stato: i messaggi compaiono per qualche secondo in un
        // riquadro sopra l'area tracce, senza togliere spazio alla finestra.
        transport::status_toast(self, ui.ctx());
        if self.show_library {
            // Logic 13: Browser unico 0…622 pt (AX browser_*_2560x1396_IT.json), poi 2 pt neri.
            let r = egui::Panel::left("browser13").resizable(true).show_separator_line(false).default_size(crate::browser13::default_width(ui.ctx().content_rect().width())).size_range(380.0..=900.0).frame(egui::Frame::new().fill(crate::theme::PANEL).inner_margin(egui::Margin { left: 0, right: 2, top: 0, bottom: 0 })).show(ui, |ui| {
                // Contenuto in un figlio staccato: la larghezza cambia solo trascinando il bordo.
                let rect = ui.available_rect_before_wrap();
                ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(rect.right(), rect.top()), egui::pos2(rect.right() + 2.0, rect.bottom())), 0.0, egui::Color32::BLACK);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                child.set_clip_rect(rect.intersect(ui.clip_rect()));
                crate::browser13::show(self, &mut child);
                ui.allocate_rect(rect, egui::Sense::hover());
            });
            self.qh_area(r.response.rect, "library");
        }
        crate::browser::poll(self);
        if self.show_browser {
            let r = egui::Panel::right("browser").resizable(true).default_size(280.0).size_range(200.0..=480.0).frame(egui::Frame::new().fill(crate::theme::PANEL).inner_margin(egui::Margin::same(8))).show(ui, |ui| {
                crate::browser::show(self, ui);
            });
            self.qh_area(r.response.rect, "browser");
        }
        if self.show_inspector {
            // Logic: Inspector 234–368 pt, cioè 134 pt di larghezza (§7). È stretto di
            // proposito: le due channel strip in fondo all'inspector stanno affiancate.
            // AX: Inspector 0…235 pt, poi 2 pt di divisorio nero (235…237); larghezza fissa.
            let r = egui::Panel::left("inspector").resizable(false).show_separator_line(false).exact_size(237.0).frame(egui::Frame::new().fill(inspector::INSP_HEAD_BG).inner_margin(egui::Margin { left: 0, right: 2, top: 0, bottom: 0 })).show(ui, |ui| {
                let full = ui.max_rect();
                ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(full.right(), full.top()), egui::pos2(full.right() + 2.0, full.bottom())), 0.0, egui::Color32::BLACK);
                // Tipografia e controlli compatti dell'Inspector di Logic (testo ≈ 9 pt, menu stretti).
                inspector::compact_style(ui);
                crate::quickhelp::inspector_section(self, ui);
                inspector::show(self, ui);
            });
            self.qh_area(r.response.rect, "inspector");
        }
        if let Some(tab) = self.bottom.filter(|t| match t {
            BottomTab::PianoRoll => !self.detached_piano,
            BottomTab::Mixer => !self.detached_mixer,
            BottomTab::Smart => true,
        }) {
            // Altezze di default dell'AX (finestra 1440×900): mixer da y 237 (663 pt), Piano roll e
            // Partitura da y 571 (329 pt); ogni editor ricorda la sua altezza.
            // Editor Session Player: da y 447 (453 pt, AX 3tracce_editor_SessionPlayer_1440x900).
            let (pid, frac) = if tab == BottomTab::PianoRoll && self.pr_editor_tab == 2 {
                ("editor_sp", 453.0 / 813.0)
            } else if tab == BottomTab::PianoRoll {
                ("editor_pr", 329.0 / 813.0)
            } else {
                ("editor", 663.0 / 813.0)
            };
            // Logic 13: il mixer nell'area editor è alto 669 pt (AX base_principale_mixer_2560x1396:
            // da y 727 con la finestra alta 1396); gli altri editor restano in proporzione.
            let def_h = if pid == "editor" { 669.0f32.min(ui.available_height() - 120.0).max(200.0) } else { (ui.available_height() * frac).round() };
            egui::Panel::bottom(pid).resizable(true).default_size(def_h).size_range(120.0..=(ui.available_height() - 120.0).max(200.0)).frame(egui::Frame::new().fill(crate::theme::MIXER_BG).inner_margin(egui::Margin::same(0))).show(ui, |ui| {
                // Il pannello mantiene l'altezza scelta dall'utente anche se il contenuto è più piccolo.
                ui.set_min_height(ui.available_height());
                let r = ui.max_rect();
                self.qh_area(r, match tab {
                    BottomTab::PianoRoll => "piano",
                    BottomTab::Mixer => "mixer",
                    BottomTab::Smart => "smart",
                });
                match tab {
                    BottomTab::PianoRoll => {
                        self.piano_area = Some(r);
                        piano::show(self, ui)
                    }
                    BottomTab::Mixer => {
                        self.piano_area = None;
                        mixer::show(self, ui)
                    }
                    BottomTab::Smart => {
                        self.piano_area = None;
                        crate::smart::show(self, ui)
                    }
                }
            });
        }
        if self.win.list_editors {
            let r = egui::Panel::right("list_editors").resizable(true).default_size(360.0).size_range(260.0..=640.0).frame(egui::Frame::new().fill(crate::theme::PANEL_DARK).inner_margin(egui::Margin::same(8))).show(ui, |ui| {
                crate::windows::list_editors(self, ui);
            });
            self.qh_area(r.response.rect, "list_editors");
        }
        if self.win.note_pad {
            let r = egui::Panel::right("note_pad").resizable(true).default_size(280.0).size_range(200.0..=520.0).frame(egui::Frame::new().fill(crate::theme::PANEL_DARK).inner_margin(egui::Margin::same(8))).show(ui, |ui| {
                crate::windows::note_pad(self, ui);
            });
            self.qh_area(r.response.rect, "note_pad");
        }
        let r = egui::CentralPanel::default().frame(egui::Frame::new().fill(crate::theme::BG)).show(ui, |ui| {
            // Griglia a tutta larghezza: stessa area Tracce con le corsie nascoste (Logic).
            timeline::show(self, ui);
        });
        self.qh_area(r.response.rect, if self.show_live_loops && self.ll.focus { "live_loops" } else { "tracks" });
        // Finestre della fase 5.
        crate::windows::show(self, &ctx);
        crate::projmgmt::show(self, &ctx);
        crate::bounce::dialog(self, &ctx);
        crate::llbounce::dialog(self, &ctx);
        crate::llops::take_rename_dialog(self, &ctx);
        crate::mixmenus::components_window(self, &ctx);
        crate::aafexport::dialog(self, &ctx);
        crate::spatialui::show(self, &ctx);
        crate::bounceproj::dialog(self, &ctx);
        crate::midixform::window(self, &ctx);
        crate::windows::transport_float(self, &ctx);
        crate::windows::event_float(self, &ctx);
        crate::snap::auto_offset_window(self, &ctx);
        crate::sbp::window(self, &ctx);
        crate::artedit::window(self, &ctx);
        if self.header_swipe.is_some() && ctx.input(|i| !i.pointer.primary_down()) {
            self.header_swipe = None;
        }
        self.check_untitled_recovery();
        crate::msgbox::show(self, &ctx);
        crate::menubar::update_focus(self, &ctx);
        self.qh_finish(&ctx);

        // File trascinati sulla finestra.
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            let (track, at) = self.drop_target.take().unwrap_or((None, self.project.snap_bar_floor(self.position().max(0.0) as u64)));
            self.import_audio_files(&dropped, track, at);
        }
        // Note con la posizione SMPTE bloccata: dopo un cambio di ritmo restano allo stesso tempo assoluto.
        engine::keep_locked_notes(&before, &mut self.project);
        // Le regioni audio durano un tempo fisso: dopo cambi di tempo o spostamenti si ricalcola la lunghezza in tick.
        self.project.refresh_audio_lengths();
        self.propagate_groups(&before);
        crate::automenu::follow(self, &ctx, &before);
        crate::arrmenus::stamp_region_dates(self, &before);
        crate::automation::record(self, &ctx, &before);
        crate::smart::learn_param(self, &before);
        crate::ctlsurf::after_frame(self, &ctx, &before);
        crate::sessionplayer::refresh(self);
        crate::stepeditor::refresh(self);
        crate::liveloops::tick(self);
        crate::liveloops::keys(self, &ctx);
        // Tracce protette o congelate: le loro regioni non si possono cambiare (come in Logic).
        self.enforce_locked_tracks(&before);

        // Raggruppa le modifiche di un'intera interazione in un solo passo di annulla.
        if self.history_jump {
            self.history_jump = false;
            self.pending_undo = None;
        } else if self.project != before && self.pending_undo.is_none() {
            // Solo parametri dei plug-in cambiati: fuori dalla cronologia del progetto se
            // «Includi passaggi di annullamento dei plugin…» è spento.
            let plugin_only = !self.prefs.plugin_undo_in_project && with_plugin_state(before.clone(), &self.project) == self.project;
            if !plugin_only {
                self.pending_undo = Some(before);
            }
        }
        // Registrazione MIDI o dell'automazione in corso: tutto diventa un solo passo di annulla allo stop.
        let pointer_down = ctx.input(|i| i.pointer.any_down()) || !self.recorders.is_empty() || !self.auto_touch.is_empty() || !self.auto_latch.is_empty();
        if !pointer_down {
            if let Some(prev) = self.pending_undo.take() {
                if prev != self.project {
                    // Passi del mixer (Modifica ▸ Annulla mixer…): pila separata; con il mixer
                    // davanti entrano nella cronologia del progetto solo con «Includi passaggi…».
                    let ms = MixerSnapshot::capture(&prev);
                    let mixer_changed = ms.describe(&self.project).is_some();
                    if mixer_changed {
                        self.mixer_undo.push(ms);
                        if self.mixer_undo.len() > 50 {
                            self.mixer_undo.remove(0);
                        }
                        self.mixer_redo.clear();
                    }
                    let mixer_only = mixer_changed && {
                        let mut p2 = prev.clone();
                        MixerSnapshot::capture(&self.project).restore(&mut p2);
                        p2 == self.project
                    };
                    let skip = mixer_only && self.menu_focus() == crate::menubar::Focus::Mixer && !self.prefs.mixer_undo_in_project;
                    if skip {
                        // fuori dalla cronologia del progetto
                    } else {
                    self.undo.push(prev);
                    let max = self.editing.undo_steps.clamp(1, 200);
                    while self.undo.len() > max {
                        self.undo.remove(0);
                    }
                    self.redo.clear();
                    }
                }
            }
        }

        crate::syncio::tick(self, &ctx);
        self.sync_engine();
        if let Some(msg) = self.pool.sync(&self.project, self.path.as_deref(), &self.audio) {
            self.status = msg;
        }
        if let Some(msg) = self.plugins.sync(&self.project, &self.audio) {
            self.status = msg;
        }
        if self.show_plugin_manager {
            crate::pluginmgr::window(self, &ctx);
        }
        crate::iolabels::window(self, &ctx);
        crate::automation::event_list(self, &ctx);
        self.tool_menu_ui(&ctx);
        self.rename_ui(&ctx);
        if std::mem::take(&mut self.clip_sync) {
            ctx.copy_text("Sonora".into());
        }
        self.solo_tool_release(&ctx);
        self.new_tracks_ui(&ctx);
        self.stack_dialog_ui(&ctx);
        crate::mixwin::group_settings(self, &ctx);
        crate::mixer::binaural_window(self, &ctx);
        self.apply_learnt_chords();
        crate::surpan::windows(self, &ctx);
        crate::movie::windows(self, &ctx);
        crate::movieaudio::windows(self, &ctx);
        crate::plugui::debug_open(self);
        crate::mixwin::midi_fx_window(self, &ctx);
        crate::stemwin::window(self, &ctx);
        crate::keys::window(self, &ctx);
        crate::timeline::chord_editor(self, &ctx);
        crate::timeline::signature_dialog(self, &ctx);
        crate::pluginwin::show(self, &ctx);
        crate::prefswin::window(self, &ctx);
        self.free_tempo_window(&ctx);
        crate::controlbar::customize_window(self, &ctx);
        crate::menubar::windows(self, &ctx);
        crate::flexview::analysis_window(self, &ctx);
        crate::takes_ui::rename_window(self, &ctx);
        self.add_loop_window(&ctx);
        self.solo_mode_tick();
        self.autopunch_tick();
        self.tuner_window(&ctx);
        self.import_window(&ctx);
        crate::arrcmds::windows(self, &ctx);
        crate::inspector::region_float_window(self, &ctx);
        crate::browser::project_audio_window(self, &ctx);
        crate::envui::frame(self, &ctx);
        crate::keyboards::windows(self, &ctx);
        self.detached_windows(&ctx);
        let title = self.title();
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        // Aggiorna playhead e meter in modo fluido.
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}

/// Nome della traccia duplicata: «Basso» → «Basso 2», «Basso 2» → «Basso 3» (come in Logic).
fn next_copy_name(name: &str, p: &Project) -> String {
    let base = match name.rsplit_once(' ') {
        Some((b, n)) if n.parse::<u32>().is_ok() => b.to_string(),
        _ => name.to_string(),
    };
    (2..).map(|n| format!("{base} {n}")).find(|c| !p.tracks.iter().any(|t| &t.name == c)).unwrap_or_else(|| name.to_string())
}

/// Copia in `p` i parametri degli effetti di Sonora presi da `cur`, dove gli slot contengono gli
/// stessi effetti: annulla/ripristina del progetto non tocca allora i parametri dei plug-in.
pub fn with_plugin_state(mut p: Project, cur: &Project) -> Project {
    fn same(a: &[engine::audiofx::AudioFx], b: &[engine::audiofx::AudioFx]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.kind() == y.kind())
    }
    if same(&p.master_sfx, &cur.master_sfx) {
        p.master_sfx = cur.master_sfx.clone();
    }
    for t in p.tracks.iter_mut() {
        if let Some(c) = cur.tracks.iter().find(|c| c.id == t.id) {
            if same(&t.sfx, &c.sfx) {
                t.sfx = c.sfx.clone();
            }
        }
    }
    p
}

#[cfg(test)]
mod verifica_fase_27 {
    use super::*;
    use engine::audiofx::AudioFx;

    /// «Includi passaggi di annullamento dei plugin…» spento: annulla non riporta indietro i
    /// parametri dei plug-in, ma riporta indietro l'aggiunta di uno slot.
    #[test]
    fn annulla_senza_passi_dei_plugin() {
        let mut old = Project::default();
        let id = old.add_track(InstrumentKind::Audio);
        old.track_mut(id).unwrap().sfx.push(AudioFx::default_of(0));
        let mut cur = old.clone();
        cur.track_mut(id).unwrap().sfx[0].set_enabled(false);
        // Solo parametri cambiati: lo stato precedente con i parametri attuali coincide.
        assert!(with_plugin_state(old.clone(), &cur) == cur);
        // Uno slot in più non è un parametro: resta nella cronologia.
        let mut more = cur.clone();
        more.track_mut(id).unwrap().sfx.push(AudioFx::default_of(0));
        assert!(with_plugin_state(old, &more) != more);
    }

    /// Superfici di controllo ▸ Mostra unità di misura: il valore perde l'unità quando è spento.
    #[test]
    fn unita_dei_valori() {
        assert_eq!(crate::ctlsurf::with_units("-6.0 dB", false), "-6.0");
        assert_eq!(crate::ctlsurf::with_units("-6.0 dB", true), "-6.0 dB");
        assert_eq!(crate::ctlsurf::with_units("Bus 3", false), "Bus 3");
    }
}

/// Primo canale d'ingresso di una traccia audio.
fn audio_input(t: &engine::Track) -> Option<u8> {
    match &t.instrument {
        Instrument::Audio(a) => Some(a.input),
        _ => None,
    }
}

/// Gruppi con i canali Stereo Out e Master (slot Gruppo delle loro strip): volume (in dB relativi)
/// e mute seguono il membro che è cambiato. Se cambia una traccia si aggiornano solo i due canali
/// (le altre tracce le aggiorna `propagate_groups`); se cambia un canale si aggiorna tutto.
pub(crate) fn out_groups(p: &mut Project, before: &Project, groups: &[engine::Group]) {
    for g in groups.iter().filter(|g| g.enabled) {
        let fin = p.final_group == Some(g.id);
        let st = p.stereo_group == Some(g.id);
        if !fin && !st {
            continue;
        }
        let tr: Vec<usize> = p.tracks.iter().enumerate().filter(|(_, t)| t.group == Some(g.id)).map(|(i, _)| i).collect();
        let old = |t: &engine::Track| before.tracks.iter().find(|o| o.id == t.id).map(|o| (o.volume_db, o.mute));
        // (volume prima, volume dopo, mute prima, mute dopo, è una traccia)
        let mut ch: Vec<(f32, f32, bool, bool, bool)> = tr.iter().filter_map(|&i| {
            let t = &p.tracks[i];
            old(t).filter(|o| o.0 != t.volume_db || o.1 != t.mute).map(|o| (o.0, t.volume_db, o.1, t.mute, true))
        }).collect();
        if fin && (p.final_db != before.final_db || p.final_mute != before.final_mute) {
            ch.push((before.final_db, p.final_db, before.final_mute, p.final_mute, false));
        }
        if st && (p.master_volume_db != before.master_volume_db || p.stereo_mute != before.stereo_mute) {
            ch.push((before.master_volume_db, p.master_volume_db, before.stereo_mute, p.stereo_mute, false));
        }
        if ch.len() != 1 {
            continue;
        }
        let (a, b, m0, mute, is_track) = ch[0];
        let d = b - a;
        let src_final = !is_track && fin && (p.final_db != before.final_db || p.final_mute != before.final_mute);
        let src_stereo = !is_track && !src_final;
        let g_mute = g.mute && m0 != mute;
        if fin && !src_final {
            if g.volume && d != 0.0 {
                p.final_db = (p.final_db + d).clamp(-60.0, 6.0);
            }
            if g_mute {
                p.final_mute = mute;
            }
        }
        if st && !src_stereo {
            if g.volume && d != 0.0 {
                p.master_volume_db = (p.master_volume_db + d).clamp(-60.0, 6.0);
            }
            if g_mute {
                p.stereo_mute = mute;
            }
        }
        if !is_track {
            for &i in &tr {
                if g.volume && d != 0.0 {
                    p.tracks[i].volume_db = (p.tracks[i].volume_db + d).clamp(-60.0, 6.0);
                }
                if g_mute {
                    p.tracks[i].mute = mute;
                }
            }
        }
    }
}

#[cfg(test)]
mod test_out_groups {
    /// Master e Stereo Out nello stesso gruppo di una traccia: muovere il Master sposta traccia e
    /// Stereo Out dello stesso numero di dB; muovere la traccia sposta i due canali.
    #[test]
    fn gruppo_con_master_e_stereo_out() {
        let mut p = engine::Project::default();
        p.tracks.clear();
        p.add_track(engine::InstrumentKind::Audio);
        p.tracks[0].group = Some(0);
        p.tracks[0].volume_db = -6.0;
        let g = engine::Group::new(0);
        p.groups.push(g.clone());
        p.final_group = Some(0);
        p.stereo_group = Some(0);
        let before = p.clone();
        p.final_db = -3.0;
        super::out_groups(&mut p, &before, std::slice::from_ref(&g));
        assert_eq!(p.tracks[0].volume_db, -9.0);
        assert_eq!(p.master_volume_db, -3.0);
        let before = p.clone();
        p.tracks[0].volume_db = -7.0;
        super::out_groups(&mut p, &before, std::slice::from_ref(&g));
        assert_eq!((p.final_db, p.master_volume_db), (-1.0, -1.0));
    }
}

/// Zoom dell'interfaccia: altezza del monitor in punti / 1440, limitato fra 1 e 2
/// (audit 20/11: 1 punto di Logic a 2560×1440 scala 1× = 1 punto di Sonora).
pub fn ui_zoom_for_height(h: f32) -> f32 {
    (h / 1440.0).clamp(1.0, 2.0)
}

#[cfg(test)]
mod ui_zoom_tests {
    #[test]
    fn ui_zoom_1440_is_1() {
        assert_eq!(super::ui_zoom_for_height(1440.0), 1.0);
        assert_eq!(super::ui_zoom_for_height(1080.0), 1.0);
        assert_eq!(super::ui_zoom_for_height(2160.0), 1.5);
        assert_eq!(super::ui_zoom_for_height(5000.0), 2.0);
    }
}

/// Altezza della barra dei menu: la fascia del titolo di Logic (AX: barra di controllo da y 24).
pub const MENU_BAR_H: f32 = 28.0;
/// Altezza della barra di controllo (AX: 24…87).
pub const CONTROL_BAR_H: f32 = 59.0;
