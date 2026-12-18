//! Fase 19: preferenze dell'app (Impostazioni ▸ Generali, Audio, MIDI, Vista, Partitura,
//! Automazione, Informazioni personali) aggiunte a quelle già esistenti. Si salvano in
//! settings.json (campo `prefs`); alcune valgono anche in funzioni senza accesso all'app e sono
//! pubblicate in variabili globali (es. il Do centrale).

use engine::lang::tx;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Generali ▸ Gestione progetto ▸ Azione all'avvio.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum StartupAction {
    DoNothing,
    OpenRecent,
    OpenExisting,
    #[default]
    SelectTemplate,
    NewEmpty,
    DefaultTemplate,
    Ask,
}

impl StartupAction {
    pub const ALL: [StartupAction; 7] = [StartupAction::DoNothing, StartupAction::OpenRecent, StartupAction::OpenExisting, StartupAction::SelectTemplate, StartupAction::NewEmpty, StartupAction::DefaultTemplate, StartupAction::Ask];
    pub fn label(self) -> &'static str {
        match self {
            StartupAction::DoNothing => tx("Non fare niente", "Do Nothing"),
            StartupAction::OpenRecent => tx("Apri il progetto più recente", "Open Most Recent Project"),
            StartupAction::OpenExisting => tx("Apri un progetto esistente", "Open Existing Project"),
            StartupAction::SelectTemplate => tx("Seleziona un modello", "Select a Template"),
            StartupAction::NewEmpty => tx("Crea un nuovo progetto vuoto", "Create New Empty Project"),
            StartupAction::DefaultTemplate => tx("Crea un nuovo progetto usando il modello predefinito", "Create New Project Using Default Template"),
            StartupAction::Ask => tx("Chiedi", "Ask"),
        }
    }
}

/// Un avviso con «Non mostrare più» (Generali ▸ Notifiche).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Notice {
    pub key: String,
    pub text: String,
    /// Pulsanti del dialogo e quello scelto.
    pub buttons: Vec<String>,
    pub chosen: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Prefs {
    // ---- Generali ▸ Gestione progetto
    pub startup: StartupAction,
    pub default_template: Option<PathBuf>,
    /// All'apertura di un progetto: 0 chiudi il corrente, 1 mantienilo aperto (nuova finestra), 2 chiedi.
    pub when_opening: u8,
    pub save_undo_history: bool,
    /// Backup automatici conservati (0 = nessuno).
    pub auto_backup: u8,
    /// Elementi recenti in File ▸ Apri recenti (0 = predefinito di sistema, 10).
    pub recent_items: u8,
    // ---- Generali ▸ Modifica
    pub select_tracks_on_region: bool,
    /// Doppio clic su una regione MIDI: 0 Piano roll, 1 Partitura, 2 Lista eventi.
    pub dblclick_midi: u8,
    // ---- Generali ▸ Ciclo
    /// Pre-elaborazione del ciclo in ms (0 = Off).
    // ---- Generali ▸ Catch
    // ---- Generali ▸ Notifiche
    pub notices: Vec<Notice>,
    // ---- Generali ▸ Accessibilità
    pub announce_play: bool,
    pub announce_rec: bool,
    pub announce_scrub: bool,
    pub plugin_controls_view: bool,
    // ---- Generali ▸ Libreria suoni
    pub library_path: Option<PathBuf>,
    // ---- Audio ▸ Dispositivi
    pub audio_enabled: bool,
    /// Thread di elaborazione (0 = Automatico).
    /// Intervallo buffer di elaborazione: 0 Piccolo (512), 1 Medio (1024), 2 Grande (2048).
    /// Multithreading: 0 tracce in riproduzione, 1 riproduzione e tracce dal vivo.
    /// Assegnazioni I/O ▸ Estensioni bounce ▸ Stereo (Sinistro, Destro).
    pub stereo_ext: [String; 2],
    // ---- Audio ▸ Generali
    /// Automazione precisa al campione: 0 Off, 1 Volume/Pan/Mandate, 2 + parametri plug-in.
    /// Assegnazione automatica dei bus: dal bus n (0 = tutti).
    pub auto_bus_from: u8,
    pub engine: engine::psettings::EnginePrefs,
    // ---- Audio ▸ Campionatore
    // ---- Audio ▸ Modifica
    pub xfade_ms: f32,
    /// Curva della dissolvenza incrociata −1…1.
    pub xfade_curve: f32,
    /// Risposta scrub: 0 Lenta, 1 Normale, 2 Veloce, 3 Più veloce.
    // ---- Audio ▸ Editor file audio
    pub external_editor: Option<PathBuf>,
    // ---- MIDI ▸ Generali
    pub ext_stop_ends_rec: bool,
    // ---- MIDI ▸ Ingressi: porte spente
    pub midi_in_off: Vec<String>,
    // ---- Partitura
    /// Doppio clic su una nota: 0 Attributi nota, 1 Lista eventi, 2 Piano roll, 3 Editor passi.
    pub score_dblclick: u8,
    pub score_selection_color: [u8; 3],
    // ---- Automazione
    /// Sposta automazione traccia con regioni: 0 Mai, 1 Sempre, 2 Chiedi.
    pub move_auto: u8,
    /// Matita con Alt: false = a gradini, true = curva.
    pub snap_offset: i32,
    /// Modo dopo la scrittura: 0 Touch, 1 Latch, 2 Read.
    pub write_mode_after: u8,
    /// Scrivi automazione per: Volume, Pan, Mute, Mandata, Plug-in.
    pub write_for: [bool; 5],
    // ---- Vista ▸ Generali
    /// Aspetto: 0 Sistema, 1 Scuro, 2 Chiaro (impostazioni e dialoghi di sistema).
    pub appearance: u8,
    pub large_menus: bool,
    pub large_inspectors: bool,
    pub wide_playhead: bool,
    pub help_tags: bool,
    pub animations: bool,
    /// Do centrale: 0 = C3 (Yamaha), 1 = C4 (Roland).
    pub middle_c: u8,
    /// Tempo assoluto: 0 SMPTE con sottofotogrammi, 1 senza, 2 con spazi, 3 ore:min:s.ms.
    pub time_format: u8,
    pub zeros_as_spaces: bool,
    /// Ritmo: 0 BPM, 1 fotogrammi per clic con ottavi, 2 fotogrammi per clic con decimali.
    pub tempo_format: u8,
    /// Formato orologio: 0 Misure-Battiti-Divisioni-Tick, 1 Misure-Battiti-Tick, 2 Misure-Tick.
    pub clock_format: u8,
    /// Dati MIDI: 0 MIDI 1.0, 1 0.0–127.9, 2 percentuale.
    pub midi_display: u8,
    // ---- Vista ▸ Tracce
    /// Colore traccia: 0 Statico, 1 Automatico 24 colori, 2 Automatico 96 colori.
    pub track_color: u8,
    /// Colore regione: 0 Individuale, 1 Come la traccia.
    pub region_color: u8,
    pub marker_color: u8,
    /// Sfondo: 0 Scuro, 1 Chiaro, 2 Personalizzato.
    pub background: u8,
    pub background_gray: f32,
    pub grid_foreground: bool,
    pub grid_auto: bool,
    pub grid_h: f32,
    pub grid_h_black: bool,
    pub grid_v: f32,
    pub grid_v_black: bool,
    pub shaded_loops: bool,
    // ---- Vista ▸ Mixer
    pub open_plugin_on_insert: bool,
    pub recent_plugins: bool,
    /// Plug-in usati di recente («percorso|classe»), il più recente per primo.
    pub recent_plugin_ids: Vec<String>,
    /// Tempo di picco: 0 800 ms, 1 2 s, 2 4 s, 3 infinito.
    pub peak_hold: u8,
    /// Tempo di ritorno (indice in RETURN_TIMES).
    pub return_time: u8,
    // ---- Vista ▸ Editor
    pub pr_bright: bool,
    /// Gruppi ▸ Rendi impostazioni di default: proprietà dei gruppi nuovi.
    pub group_default: Option<engine::Group>,
    /// Finestra plug-in ▸ menu Impostazione: le modifiche ai parametri dei plug-in entrano
    /// nella cronologia degli annullamenti del progetto (spento di default, come in Logic).
    pub plugin_undo_in_project: bool,
    /// Modifica ▸ Includi passaggi di annullamento del mixer nella cronologia del progetto (mixer davanti).
    #[serde(default)]
    pub mixer_undo_in_project: bool,
    /// Finestra plug-in ▸ Vista ▸ Articolazione.
    pub plugin_articulation: bool,
    /// Separatore stem ▸ Pesi Spleeter…: cartella del modello scelta (ricaricata all'avvio del pannello).
    pub spleeter_dir: Option<PathBuf>,
    /// Scala dell'interfaccia (0 = automatica secondo il monitor; Ctrl+= / Ctrl+- la cambiano).
    pub ui_zoom: f32,
    // ---- Informazioni personali
    pub composer: String,
    pub artist: String,
    pub album: String,
    /// Le mie info ▸ Playlist.
    pub playlist: String,
    // ---- Aggiunte dall'audit S4 (s4_050–079)
    /// Modifiche: le modifiche ai modelli groove aggiornano subito le regioni associate.
    pub groove_update: bool,
    /// Modifiche: crea nuove regioni dopo aver suddiviso i loop.
    pub split_loop_regions: bool,
    /// Modifiche: gestione avanzata di suddivisione e selezione a cornice delle regioni MIDI.
    pub adv_midi_split: bool,
    /// Modifiche: zone di clic per scorrimento rapido e modifica registrazioni.
    pub swipe_zones: bool,
    /// Modifiche: limita il trascinamento a una direzione (editor / area Tracce).
    pub limit_drag_editors: bool,
    pub limit_drag_tracks: bool,
    /// Modifiche: Editor «Piano roll» ▸ Taglio bordo regione.
    pub pr_border_trim: bool,
    /// Ciclo: pre-elaborazione (0 = Non attiva) e algoritmo di armonizzazione.
    pub cycle_preproc: u8,
    pub cycle_smooth: bool,
    /// Segui: segui i contenuti in base alla posizione (Segui + Link).
    pub catch_by_position: bool,
    /// Audio ▸ Generali.
    pub overload_msg: bool,
    pub sample_accurate: u8,
    pub indep_monitor_level: bool,
    /// Audio ▸ Campionatore ▸ Altro / Memoria virtuale.
    pub smp_storage: u8,
    pub smp_search: u8,
    pub smp_root_from: u8,
    pub smp_root_pos: u8,
    pub smp_keep: bool,
    pub vm_on: bool,
    pub vm_buffer: u8,
    pub vm_disk: u8,
    /// Audio ▸ Modifica ▸ Scorrimento.
    pub scrub_audio: bool,
    pub scrub_speed: u8,
    pub scrub_resp: u8,
    /// Audio ▸ Editor file.
    pub afe_warn_kc: bool,
    pub afe_clear_undo: bool,
    pub afe_undo_sel: bool,
    pub afe_undo_norm: bool,
    pub afe_undo_steps: u8,
    /// MIDI ▸ Generali.
    pub midi2: bool,
    pub art_remote: u8,
    pub art_remote_set: u8,
    pub art_channel: u8,
    pub art_channel_set: u8,
    pub art_octave: i8,
    pub art_octave_set: u8,
    /// Automazione.
    pub auto_include_tails: bool,
    pub auto_node_on_trim: bool,
    pub pencil_mode: u8,
    pub auto_edit_ms: u16,
    pub quick_access: bool,
    /// Vista ▸ Generali / Tracce / Mixer.
    pub tags_beats_tempo: bool,
    pub tags_default_values: bool,
    pub scroll_info: bool,
    pub sp_plus_button: bool,
    pub mastering_button: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            startup: StartupAction::SelectTemplate,
            default_template: None,
            when_opening: 0,
            save_undo_history: false,
            auto_backup: 10,
            recent_items: 0,
            select_tracks_on_region: false,
            dblclick_midi: 0,
            notices: Vec::new(),
            announce_play: true,
            announce_rec: false,
            announce_scrub: true,
            plugin_controls_view: false,
            library_path: None,
            audio_enabled: true,
            stereo_ext: [".L".into(), ".R".into()],
            auto_bus_from: 0,
            engine: Default::default(),
            xfade_ms: 20.0,
            xfade_curve: 0.0,
            external_editor: None,
            ext_stop_ends_rec: true,
            midi_in_off: Vec::new(),
            score_dblclick: 0,
            score_selection_color: [0x3d, 0x8c, 0xff],
            move_auto: 2,
            snap_offset: -5,
            write_mode_after: 0,
            write_for: [true; 5],
            appearance: 0,
            large_menus: false,
            large_inspectors: false,
            wide_playhead: false,
            help_tags: true,
            animations: true,
            middle_c: 0,
            time_format: 0,
            zeros_as_spaces: false,
            tempo_format: 0,
            clock_format: 0,
            midi_display: 0,
            track_color: 0,
            region_color: 0,
            marker_color: 0,
            background: 0,
            background_gray: 0.18,
            grid_foreground: true,
            grid_auto: true,
            grid_h: 0.3,
            grid_h_black: false,
            grid_v: 0.3,
            grid_v_black: false,
            shaded_loops: false,
            open_plugin_on_insert: true,
            recent_plugins: true,
            recent_plugin_ids: Vec::new(),
            peak_hold: 0,
            return_time: 3,
            pr_bright: false,
            group_default: None,
            plugin_undo_in_project: false,
            mixer_undo_in_project: false,
            plugin_articulation: false,
            spleeter_dir: None,
            ui_zoom: 0.0,
            composer: String::new(),
            artist: String::new(),
            album: String::new(),
            playlist: String::new(),
            groove_update: true,
            split_loop_regions: true,
            adv_midi_split: true,
            swipe_zones: false,
            limit_drag_editors: false,
            limit_drag_tracks: false,
            pr_border_trim: true,
            cycle_preproc: 0,
            cycle_smooth: false,
            catch_by_position: false,
            overload_msg: true,
            sample_accurate: 2,
            indep_monitor_level: false,
            smp_storage: 0,
            smp_search: 0,
            smp_root_from: 0,
            smp_root_pos: 0,
            smp_keep: true,
            vm_on: true,
            vm_buffer: 1,
            vm_disk: 1,
            scrub_audio: false,
            scrub_speed: 0,
            scrub_resp: 0,
            afe_warn_kc: true,
            afe_clear_undo: false,
            afe_undo_sel: true,
            afe_undo_norm: false,
            afe_undo_steps: 5,
            midi2: false,
            art_remote: 0,
            art_remote_set: 0,
            art_channel: 0,
            art_channel_set: 0,
            art_octave: 0,
            art_octave_set: 1,
            auto_include_tails: true,
            auto_node_on_trim: true,
            pencil_mode: 0,
            auto_edit_ms: 200,
            quick_access: false,
            tags_beats_tempo: false,
            tags_default_values: false,
            scroll_info: false,
            sp_plus_button: true,
            mastering_button: true,
        }
    }
}

/// Vista ▸ Mixer ▸ Tempo di ritorno dei misuratori (dB/s).
pub const RETURN_TIMES: [(f32, &str, &str); 7] = [
    (4.0, "Molto lento (4 dB/s)", "Very Slow (4 dB/s)"),
    (6.3, "EBU lento (6,3 dB/s)", "EBU Slow (6.3 dB/s)"),
    (8.6, "IEC Type II/EBU normale (8,6 dB/s)", "IEC Type II/EBU Normal (8.6 dB/s)"),
    (11.8, "IEC Type I (11,8 dB/s) - Consigliato", "IEC Type I (11.8 dB/s)—Recommended"),
    (20.0, "Veloce (20 dB/s)", "Fast (20 dB/s)"),
    (30.0, "Più veloce (30 dB/s)", "Faster (30 dB/s)"),
    (50.0, "Molto veloce (50 dB/s)", "Very Fast (50 dB/s)"),
];

impl Prefs {
    /// Numero di progetti in File ▸ Apri recenti.
    pub fn recent_count(&self) -> usize {
        if self.recent_items == 0 { 10 } else { self.recent_items as usize }
    }
    /// Tempo di tenuta del picco (s; infinito = f32::INFINITY).
    pub fn peak_hold_secs(&self) -> f32 {
        match self.peak_hold {
            0 => 0.8,
            1 => 2.0,
            2 => 4.0,
            _ => f32::INFINITY,
        }
    }
    /// Velocità di ritorno dei misuratori in dB/s.
    pub fn return_db_s(&self) -> f32 {
        RETURN_TIMES[(self.return_time as usize).min(6)].0
    }
    /// Il dialogo `key` è stato silenziato con «Non mostrare più»? Restituisce il pulsante scelto.
    pub fn notice_choice(&self, key: &str) -> Option<usize> {
        self.notices.iter().find(|n| n.key == key).map(|n| n.chosen)
    }
    pub fn remember_notice(&mut self, key: &str, text: &str, buttons: &[&str], chosen: usize) {
        self.notices.retain(|n| n.key != key);
        self.notices.push(Notice { key: key.into(), text: text.into(), buttons: buttons.iter().map(|s| s.to_string()).collect(), chosen });
    }
    /// Pubblica le opzioni usate dalle funzioni globali (nomi delle note, cursore, ecc.).
    pub fn publish(&self) {
        OCT_BASE.store(if self.middle_c == 1 { 1 } else { 2 }, Ordering::Relaxed);
        WIDE_PLAYHEAD.store(self.wide_playhead, Ordering::Relaxed);
        MIDI_DISPLAY.store(self.midi_display, Ordering::Relaxed);
        ZEROS_SPACES.store(self.zeros_as_spaces, Ordering::Relaxed);
        TIME_FORMAT.store(self.time_format, Ordering::Relaxed);
        CLOCK_FORMAT.store(self.clock_format, Ordering::Relaxed);
        TEMPO_FORMAT.store(self.tempo_format, Ordering::Relaxed);
        SHADED_LOOPS.store(self.shaded_loops, Ordering::Relaxed);
        METER_HOLD.store(self.peak_hold, Ordering::Relaxed);
        METER_RETURN.store(self.return_time, Ordering::Relaxed);
        MASTERING_BUTTON.store(self.mastering_button, Ordering::Relaxed);
        if let Ok(mut l) = LIBRARY.write() {
            *l = self.library_path.clone();
        }
    }
}

static OCT_BASE: AtomicU8 = AtomicU8::new(2);
static WIDE_PLAYHEAD: AtomicBool = AtomicBool::new(false);
static MIDI_DISPLAY: AtomicU8 = AtomicU8::new(0);
static ZEROS_SPACES: AtomicBool = AtomicBool::new(false);
static TIME_FORMAT: AtomicU8 = AtomicU8::new(0);
static CLOCK_FORMAT: AtomicU8 = AtomicU8::new(0);
static TEMPO_FORMAT: AtomicU8 = AtomicU8::new(0);
static SHADED_LOOPS: AtomicBool = AtomicBool::new(false);
static METER_HOLD: AtomicU8 = AtomicU8::new(0);
static MASTERING_BUTTON: AtomicBool = AtomicBool::new(true);
/// Vista ▸ Mixer ▸ Mostra il pulsante «Assistente di masterizzazione» nell'uscita stereo.
pub fn mastering_button() -> bool {
    MASTERING_BUTTON.load(Ordering::Relaxed)
}
static LIBRARY: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);

/// Cartella della libreria suoni attuale.
pub fn library_dir() -> PathBuf {
    LIBRARY.read().ok().and_then(|l| l.clone()).unwrap_or_else(default_library)
}
static METER_RETURN: AtomicU8 = AtomicU8::new(3);

/// Balistica dei misuratori (Vista ▸ Mixer ▸ Tempo di tenuta del picco / Tempo di ritorno):
/// stato (livello mostrato dB, picco dB, istante del picco) aggiornato con il livello `in_db`.
pub fn meter_step(state: (f32, f32, f64), in_db: f32, now: f64, dt: f32) -> (f32, f32, f64) {
    meter_step_with(state, in_db, now, dt, METER_HOLD.load(Ordering::Relaxed), METER_RETURN.load(Ordering::Relaxed))
}

pub fn meter_step_with(state: (f32, f32, f64), in_db: f32, now: f64, dt: f32, hold: u8, ret: u8) -> (f32, f32, f64) {
    let rate = RETURN_TIMES[(ret as usize).min(6)].0;
    let hold_s = match hold {
        0 => 0.8,
        1 => 2.0,
        2 => 4.0,
        _ => f64::INFINITY,
    };
    let (disp, peak, at) = state;
    let disp = in_db.max(disp - rate * dt.max(0.0));
    let (peak, at) = if in_db >= peak || now - at > hold_s { (in_db.max(disp), now) } else { (peak, at) };
    (disp, peak, at)
}

/// Ottava sottratta al numero di nota/12 per il nome: 2 → Do centrale = C3, 1 → C4.
pub fn oct_base() -> i32 {
    OCT_BASE.load(Ordering::Relaxed) as i32
}

/// Nome di una nota MIDI secondo «Mostra il Do centrale come».
pub fn note_name(p: i32) -> String {
    note_name_with(p, oct_base())
}

pub fn note_name_with(p: i32, base: i32) -> String {
    format!("{}{}", engine::NOTE_NAMES[p.rem_euclid(12) as usize], p.div_euclid(12) - base)
}

/// Spessore del cursore di riproduzione («Cursore largo»).
pub fn playhead_width(base: f32) -> f32 {
    if WIDE_PLAYHEAD.load(Ordering::Relaxed) { base * 2.5 } else { base }
}

pub fn shaded_loops() -> bool {
    SHADED_LOOPS.load(Ordering::Relaxed)
}

/// Valore MIDI a 7 bit mostrato secondo «Mostra i dati MIDI come».
pub fn midi_value(v: i32) -> String {
    midi_value_with(v, MIDI_DISPLAY.load(Ordering::Relaxed))
}

pub fn midi_value_with(v: i32, mode: u8) -> String {
    match mode {
        1 => format!("{v}.0"),
        2 => format!("{:.1}%", v.clamp(0, 127) as f32 / 127.0 * 100.0),
        _ => v.to_string(),
    }
}

/// Zeri iniziali di un campo numerico mostrati come spazi («Zeri come spazi»).
pub fn zeros(s: String) -> String {
    zeros_with(s, ZEROS_SPACES.load(Ordering::Relaxed))
}

fn zeros_with(s: String, on: bool) -> String {
    if !on {
        return s;
    }
    let mut out = String::with_capacity(s.len());
    let mut lead = true;
    for (i, c) in s.chars().enumerate() {
        let next_digit = s.chars().nth(i + 1).is_some_and(|n| n.is_ascii_digit());
        if lead && c == '0' && next_digit {
            out.push(' ');
        } else {
            lead = !c.is_ascii_digit();
            out.push(c);
        }
    }
    out
}

/// Tempo assoluto (secondi) secondo «Mostra il tempo come»; `smpte` è il testo SMPTE completo
/// con i sottofotogrammi (hh:mm:ss:ff.sf).
pub fn time_text(secs: f64, smpte: &str) -> String {
    time_text_with(secs, smpte, TIME_FORMAT.load(Ordering::Relaxed), ZEROS_SPACES.load(Ordering::Relaxed))
}

pub fn time_text_with(secs: f64, smpte: &str, fmt: u8, zs: bool) -> String {
    let t = match fmt {
        1 => smpte.split('.').next().unwrap_or(smpte).to_string(),
        2 => smpte.replace([':', ';', '.'], " "),
        3 => {
            let ms = (secs.max(0.0) * 1000.0).round() as u64;
            format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
        }
        _ => smpte.to_string(),
    };
    zeros_with(t, zs)
}

/// Posizione musicale secondo «Formato orologio» (battuta, battito, divisione, tick 1-based).
pub fn clock_text(bar: i64, beat: u32, div: u32, tick: u32, divs: u32, ticks_per_div: u32) -> String {
    clock_text_with(bar, beat, div, tick, divs, ticks_per_div, CLOCK_FORMAT.load(Ordering::Relaxed), ZEROS_SPACES.load(Ordering::Relaxed))
}

#[allow(clippy::too_many_arguments)]
pub fn clock_text_with(bar: i64, beat: u32, div: u32, tick: u32, divs: u32, ticks_per_div: u32, fmt: u8, zs: bool) -> String {
    let t = match fmt {
        1 => format!("{bar} {beat} {:3}", (div.saturating_sub(1)) * ticks_per_div + tick),
        2 => format!("{bar} {:4}", ((beat.saturating_sub(1)) * divs + div.saturating_sub(1)) * ticks_per_div + tick),
        _ => format!("{bar} {beat} {div} {tick:3}"),
    };
    zeros_with(t, zs)
}

/// Ritmo secondo «Mostra il ritmo come» (fotogrammi per clic a 24 fps come riferimento musicale).
pub fn tempo_text(bpm: f64, fps: f64) -> String {
    tempo_text_with(bpm, fps, TEMPO_FORMAT.load(Ordering::Relaxed))
}

pub fn tempo_text_with(bpm: f64, fps: f64, fmt: u8) -> String {
    match fmt {
        1 => {
            let fpc = fps * 60.0 / bpm.max(1.0);
            let eighths = ((fpc.fract()) * 8.0).round() as u32;
            format!("{}-{}/8", fpc.trunc() as u32, eighths.min(7))
        }
        2 => format!("{:.2}", fps * 60.0 / bpm.max(1.0)),
        _ => format!("{bpm:.4}"),
    }
}

/// Salvataggio e lettura (in settings.json).
pub fn load() -> Prefs {
    let p = crate::settings::prefs();
    p.publish();
    p
}

pub fn save(p: &Prefs) {
    p.publish();
    crate::settings::set_prefs(p);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn middle_c_and_formats() {
        assert_eq!(note_name_with(60, 2), "C3");
        assert_eq!(note_name_with(0, 2), "C-2");
        assert_eq!(note_name_with(60, 1), "C4");
        assert_eq!(note_name_with(0, 1), "C-1");
        assert_eq!(midi_value_with(127, 2), "100.0%");
        assert_eq!(midi_value_with(64, 1), "64.0");
        assert_eq!(time_text_with(61.5, "00:01:01:12.40", 3, true), " 0: 1: 1.500");
        assert_eq!(time_text_with(0.0, "01:00:00:00.00", 1, false), "01:00:00:00");
        assert_eq!(time_text_with(0.0, "01:00:00:00.00", 2, false), "01 00 00 00 00");
        assert_eq!(tempo_text_with(120.0, 24.0, 2), "12.00");
        assert_eq!(tempo_text_with(120.0, 24.0, 1), "12-0/8");
        assert_eq!(clock_text_with(3, 2, 1, 1, 4, 240, 1, false), "3 2   1");
        assert_eq!(clock_text_with(3, 2, 1, 1, 4, 240, 0, false), "3 2 1   1");
        let p = Prefs::default();
        assert_eq!(p.recent_count(), 10);
        assert_eq!(p.peak_hold_secs(), 0.8); // audit S4: 800 ms
        assert!((p.return_db_s() - 11.8).abs() < 1e-6);
    }

    #[test]
    fn meter_ballistics() {
        // IEC tipo I: 11,8 dB/s di ritorno; picco tenuto 2 s.
        let s = meter_step_with((-60.0, -60.0, 0.0), 0.0, 0.0, 0.016, 1, 3);
        assert_eq!(s.0, 0.0);
        let s = meter_step_with(s, -60.0, 1.0, 1.0, 1, 3);
        assert!((s.0 - -11.8).abs() < 1e-3, "{}", s.0);
        assert_eq!(s.1, 0.0, "picco tenuto");
        let s = meter_step_with(s, -60.0, 2.5, 0.1, 1, 3);
        assert!(s.1 < 0.0, "picco rilasciato dopo 2 s");
        // Infinito: il picco resta.
        let s = meter_step_with((0.0, 0.0, 0.0), -60.0, 100.0, 1.0, 3, 6);
        assert_eq!(s.1, 0.0);
        assert!((s.0 - -50.0).abs() < 1e-3);
    }

    #[test]
    fn notices_remembered() {
        let mut p = Prefs::default();
        assert_eq!(p.notice_choice("x"), None);
        p.remember_notice("x", "Testo", &["Annulla", "OK"], 1);
        assert_eq!(p.notice_choice("x"), Some(1));
        p.remember_notice("x", "Testo", &["Annulla", "OK"], 0);
        assert_eq!(p.notices.len(), 1);
    }
}

/// Cartella predefinita della libreria suoni (Generali ▸ Libreria suoni).
pub fn default_library() -> PathBuf {
    crate::settings::dir()
}

/// Mostra un file o una cartella in Esplora risorse.
pub fn reveal(p: &std::path::Path) {
    let _ = std::fs::create_dir_all(if p.extension().is_some() { p.parent().unwrap_or(p) } else { p });
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

/// Vista ▸ Generali: animazioni, etichette di aiuto, menu e inspector grandi (stile di egui).
pub fn apply_view(app: &mut crate::app::SonoraApp, ctx: &eframe::egui::Context) {
    use eframe::egui::{FontId, TextStyle};
    let p = &app.prefs;
    let key = (p.animations, p.help_tags, p.large_menus, p.large_inspectors);
    if app.prefswin.view_applied == Some(key) {
        return;
    }
    app.prefswin.view_applied = Some(key);
    let base = app.prefswin.base_style.get_or_insert_with(|| (*ctx.global_style()).clone()).clone();
    let mut s = base;
    if !p.animations {
        s.animation_time = 0.0;
    }
    // Senza etichette di aiuto i suggerimenti non compaiono (attesa infinita).
    if !p.help_tags {
        s.interaction.tooltip_delay = f32::MAX;
    }
    let grow = |s: &mut eframe::egui::Style, t: TextStyle, by: f32| {
        if let Some(f) = s.text_styles.get_mut(&t) {
            *f = FontId::new(f.size + by, f.family.clone());
        }
    };
    if p.large_menus {
        grow(&mut s, TextStyle::Button, 2.0);
    }
    if p.large_inspectors {
        grow(&mut s, TextStyle::Body, 1.5);
        grow(&mut s, TextStyle::Small, 1.5);
    }
    ctx.set_global_style(s);
}

/// «All'apertura di un progetto»: Some(true) = mantieni aperto il corrente, None = chiedi
/// (0 chiudi, 1 mantieni, 2 chiedi).
pub fn keep_current_open(mode: u8) -> Option<bool> {
    match mode {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

fn undo_file(project: &std::path::Path) -> PathBuf {
    crate::projmgmt::data_dir(project).join("UndoHistory.json")
}

/// Salva (o elimina) la cronologia annullamenti accanto al progetto.
pub fn save_undo(project: &std::path::Path, undo: Option<&Vec<engine::Project>>) {
    let f = undo_file(project);
    match undo {
        Some(u) => {
            if let Some(d) = f.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(&f, serde_json::to_string(u).unwrap_or_default());
        }
        None => {
            let _ = std::fs::remove_file(&f);
        }
    }
}

pub fn load_undo(project: &std::path::Path) -> Option<Vec<engine::Project>> {
    std::fs::read_to_string(undo_file(project)).ok().and_then(|s| serde_json::from_str(&s).ok())
}

/// Esegue l'azione all'avvio scelta in Generali ▸ Gestione progetti (Alt premuto: nessun progetto).
pub fn startup_action(app: &mut crate::app::SonoraApp) {
    let alt = alt_held();
    let action = if alt { StartupAction::DoNothing } else { app.prefs.startup };
    match action {
        StartupAction::SelectTemplate => {}
        StartupAction::DoNothing => leave_chooser(app),
        StartupAction::OpenRecent => match crate::settings::recent().into_iter().next() {
            Some(p) => {
                leave_chooser(app);
                app.open_path(&p);
            }
            None => {}
        },
        StartupAction::OpenExisting => {
            if let Some(p) = crate::ctlsurf::file_dialog().add_filter(tx("Progetto Sonora", "Sonora Project"), &["sonora"]).pick_file() {
                leave_chooser(app);
                app.open_path(&p);
            }
        }
        StartupAction::NewEmpty => {
            leave_chooser(app);
            app.choose(None);
        }
        StartupAction::DefaultTemplate => {
            if let Some(t) = app.prefs.default_template.clone().filter(|t| t.exists()) {
                leave_chooser(app);
                app.choose(Some(t));
                app.new_tracks = None;
                // Come in Logic: subito il dialogo Salva con nome.
                app.file_save(true);
            }
        }
        StartupAction::Ask => app.prefswin.startup_ask = true,
    }
}

fn leave_chooser(app: &mut crate::app::SonoraApp) {
    app.pm.chooser = None;
}

/// Alt tenuto premuto all'avvio (Windows).
fn alt_held() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_MENU};
        (unsafe { GetAsyncKeyState(VK_MENU as i32) } as u16 & 0x8000) != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Dialogo «Chiedi» dell'azione all'avvio: le altre sei azioni.
pub fn startup_dialog(app: &mut crate::app::SonoraApp, ctx: &eframe::egui::Context) {
    if !app.prefswin.startup_ask {
        return;
    }
    let mut pick = None;
    eframe::egui::Window::new(tx("Avvio", "Startup")).collapsible(false).resizable(false).anchor(eframe::egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.label(tx("Cosa vuoi fare?", "What do you want to do?"));
        for a in StartupAction::ALL.iter().filter(|a| **a != StartupAction::Ask) {
            if crate::theme::btn(ui, a.label()).clicked() {
                pick = Some(*a);
            }
        }
    });
    if let Some(a) = pick {
        app.prefswin.startup_ask = false;
        let saved = app.prefs.startup;
        app.prefs.startup = a;
        startup_action(app);
        app.prefs.startup = saved;
    }
}

/// Ricorda un plug-in scelto dal menu (al massimo 10).
pub fn note_recent_plugin(p: &mut Prefs, key: &str) {
    p.recent_plugin_ids.retain(|k| k != key);
    p.recent_plugin_ids.insert(0, key.to_string());
    p.recent_plugin_ids.truncate(10);
    save(p);
}

/// Colore di una traccia nuova: Statico = colore del tipo di traccia (None: resta quello dato alla
/// creazione); Automatico 24/96 = colori successivi della tavolozza (una riga o tutta).
pub fn new_track_color(mode: u8, inst: &engine::Instrument, ext_midi: bool, n: usize) -> Option<[u8; 3]> {
    use crate::trackmenu::PALETTE;
    match mode {
        1 => Some(PALETTE[n % 16]),
        2 => Some(PALETTE[n % PALETTE.len()]),
        _ => Some(match inst {
            _ if ext_midi => PALETTE[0],
            engine::Instrument::Audio(_) => PALETTE[8],
            engine::Instrument::Drums(_) | engine::Instrument::SessionPlayer(_) => PALETTE[2],
            engine::Instrument::Aux => PALETTE[31],
            _ => PALETTE[5],
        }),
    }
}

/// Sfondo chiaro del piano roll (Vista ▸ Editor), letto a ogni disegno.
static PR_BRIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_pr_bright(on: bool) {
    PR_BRIGHT.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Colori delle righe del piano roll (tasti bianchi, tasti neri).
pub fn pr_rows() -> (eframe::egui::Color32, eframe::egui::Color32) {
    use eframe::egui::Color32;
    if PR_BRIGHT.load(std::sync::atomic::Ordering::Relaxed) {
        (Color32::from_rgb(0xb9, 0xb9, 0xb9), Color32::from_rgb(0xa8, 0xa8, 0xa8))
    } else {
        (crate::theme::PR_ROW, crate::theme::PR_ROW_ALT)
    }
}

/// Righe di default (sfondo scuro): `pr_rows()` uguale a questo = colori misurati di Logic.
pub fn pr_rows_default() -> (eframe::egui::Color32, eframe::egui::Color32) {
    (crate::theme::PR_ROW, crate::theme::PR_ROW_ALT)
}

/// Colore di un marcatore nuovo (Vista ▸ Tracce ▸ Colore marcatori): None = statico.
pub fn new_marker_color(mode: u8, n: usize) -> Option<[u8; 3]> {
    use crate::trackmenu::PALETTE;
    match mode {
        1 => Some(PALETTE[n % 24.min(PALETTE.len())]),
        2 => Some(PALETTE[n % PALETTE.len()]),
        _ => None,
    }
}

/// Primo bus libero per l'assegnazione automatica (Audio ▸ Generali): parte da `from`.
pub fn auto_bus(p: &engine::Project, from: u8) -> u8 {
    let used = |b: u8| p.aux_for_bus(b).is_some() || p.tracks.iter().any(|t| t.output == engine::Output::Bus(b) || t.sends.iter().any(|s| s.bus == b));
    (from..engine::mix::BUSES as u8).find(|b| !used(*b)).unwrap_or_else(|| p.free_bus())
}
