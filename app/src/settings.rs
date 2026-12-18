//! Impostazioni generali dell'app (lingua), salvate in %APPDATA%\Sonora\settings.json.

use engine::lang::{self, Lang};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    /// "it" oppure "en"; assente = segue la lingua del sistema.
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    audio: crate::audio::AudioPrefs,
    #[serde(default)]
    browser_dir: Option<PathBuf>,
    #[serde(default)]
    loop_dirs: Vec<PathBuf>,
    #[serde(default)]
    editing: EditingPrefs,
    /// Progetti aperti di recente (il più recente per primo).
    #[serde(default)]
    recent: Vec<PathBuf>,
    /// Opzioni dei pulsanti della barra di controllo ("Salva come default").
    #[serde(default)]
    transport: Option<crate::transportopts::TransportOpts>,
    /// Intestazioni delle tracce: impostazioni di default dell'utente.
    #[serde(default)]
    header: Option<engine::HeaderConfig>,
    /// Impostazioni > Registrazione.
    #[serde(default)]
    recording: engine::RecordingPrefs,
    /// Browser Tutti i file: segnalibri e ricerche recenti.
    #[serde(default)]
    bookmarks: Vec<PathBuf>,
    #[serde(default)]
    file_searches: Vec<String>,
    /// Impostazioni > MIDI > Sincronizzazione.
    #[serde(default)]
    midi_sync: engine::sync::MidiSyncPrefs,
    /// Fase 19: tutte le altre impostazioni dell'app (prefs.rs).
    #[serde(default)]
    prefs: crate::prefs::Prefs,
}

/// Impostazioni → Generali → Modifica (come in Logic).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EditingPrefs {
    /// Selezionando una traccia si selezionano le sue regioni.
    pub select_regions_on_track: bool,
    /// Passi di annullamento (fino a 200).
    pub undo_steps: usize,
    /// Tasto destro: 0 = menu contestuale, 1 = menu Strumenti, 2 = terzo strumento.
    pub right_button: u8,
    /// Zone del puntatore per le dissolvenze (angoli superiori delle regioni).
    pub fade_zones: bool,
    /// Zone del puntatore per la selezione (metà inferiore delle regioni).
    pub marquee_zones: bool,
    /// Strumento con Ctrl+clic nell'area delle tracce e nel piano roll.
    pub cmd_tool: String,
    pub cmd_tool_piano: String,
    /// Terzo strumento (tasto destro).
    pub right_tool: String,
    /// Catch: attivo all'avvio della riproduzione e quando si sposta il cursore.
    pub catch_on_play: bool,
    pub catch_on_move: bool,
    /// Project Handling: l'export MIDI di una sola regione usa il formato 0.
    pub midi_format0: bool,
    /// Mix ▸ Seleziona automaticamente automazione in modalità Read.
    pub auto_select_read: bool,
    /// Pulsanti nascosti della barra strumenti (Vista ▸ Personalizza barra strumenti…).
    pub toolbar_hidden: Vec<u8>,
}

impl Default for EditingPrefs {
    fn default() -> Self {
        EditingPrefs {
            select_regions_on_track: true,
            undo_steps: 100,
            right_button: 0,
            fade_zones: false,
            marquee_zones: false,
            cmd_tool: "Marquee".into(),
            cmd_tool_piano: "Pencil".into(),
            right_tool: "Pointer".into(),
            catch_on_play: true,
            catch_on_move: true,
            midi_format0: true,
            // Logic 13: non spuntata di default (menubar_IT_base_1traccia_audio.json).
            auto_select_read: false,
            toolbar_hidden: vec![15],
        }
    }
}

fn save(s: &Settings) {
    if let Some(d) = file().parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(file(), serde_json::to_string_pretty(s).unwrap_or_default());
}

pub fn editing() -> EditingPrefs {
    load().editing
}

pub fn set_editing(e: &EditingPrefs) {
    let mut s = load();
    s.editing = e.clone();
    save(&s);
}

pub fn transport_opts() -> crate::transportopts::TransportOpts {
    load().transport.unwrap_or_default()
}

pub fn set_transport_opts(o: &crate::transportopts::TransportOpts) {
    let mut s = load();
    s.transport = Some(o.clone());
    save(&s);
}

pub fn header_default() -> engine::HeaderConfig {
    load().header.unwrap_or_default()
}

pub fn set_header_default(h: &engine::HeaderConfig) {
    let mut s = load();
    s.header = Some(h.clone());
    save(&s);
}

pub fn recent() -> Vec<PathBuf> {
    load().recent.into_iter().filter(|p| p.exists()).collect()
}

/// Aggiunge un progetto in cima ai recenti (massimo 20).
pub fn add_recent(p: &std::path::Path) {
    let mut s = load();
    s.recent.retain(|x| x != p);
    s.recent.insert(0, p.to_path_buf());
    s.recent.truncate(20);
    save(&s);
}

pub fn clear_recent() {
    let mut s = load();
    s.recent.clear();
    save(&s);
}

/// Cartella delle impostazioni di Sonora (%APPDATA%\\Sonora su Windows).
pub fn dir() -> PathBuf {
    file().parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."))
}

fn file() -> PathBuf {
    let base = std::env::var("APPDATA").or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config"))).unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Sonora").join("settings.json")
}

fn load() -> Settings {
    std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Lingua del sistema operativo (italiano se inizia con "it", altrimenti inglese).
fn system_language() -> Lang {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
        let mut buf = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if n > 0 {
            let name = String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)]);
            return if name.to_lowercase().starts_with("it") { Lang::Italian } else { Lang::English };
        }
        Lang::English
    }
    #[cfg(not(windows))]
    {
        let l = std::env::var("LC_ALL").or_else(|_| std::env::var("LANG")).unwrap_or_default();
        if l.to_lowercase().starts_with("it") { Lang::Italian } else { Lang::English }
    }
}

/// Imposta la lingua all'avvio: quella scelta dall'utente o quella del sistema.
pub fn init_language() {
    let lang = match load().language.as_deref() {
        Some("it") => Lang::Italian,
        Some("en") => Lang::English,
        _ => system_language(),
    };
    lang::set(lang);
}

pub fn set_language(l: Lang) {
    lang::set(l);
    let mut s = load();
    s.language = Some(if l == Lang::English { "en" } else { "it" }.into());
    if let Some(d) = file().parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(file(), serde_json::to_string_pretty(&s).unwrap_or_default());
}

pub fn audio_prefs() -> crate::audio::AudioPrefs {
    load().audio
}

pub fn set_audio_prefs(p: &crate::audio::AudioPrefs) {
    let mut s = load();
    s.audio = p.clone();
    if let Some(d) = file().parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(file(), serde_json::to_string_pretty(&s).unwrap_or_default());
}

pub fn browser_prefs() -> (Option<PathBuf>, Vec<PathBuf>) {
    let s = load();
    (s.browser_dir, s.loop_dirs)
}

pub fn set_browser_prefs(dir: Option<PathBuf>, loops: Vec<PathBuf>) {
    let mut s = load();
    s.browser_dir = dir;
    s.loop_dirs = loops;
    if let Some(d) = file().parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(file(), serde_json::to_string_pretty(&s).unwrap_or_default());
}

/// Impostazioni > Registrazione.
pub fn recording_prefs() -> engine::RecordingPrefs {
    load().recording
}

pub fn set_recording_prefs(p: &engine::RecordingPrefs) {
    let mut s = load();
    s.recording = p.clone();
    save(&s);
}

/// Segnalibri e ricerche recenti del Browser Tutti i file.
pub fn file_browser_prefs() -> (Vec<PathBuf>, Vec<String>) {
    let s = load();
    (s.bookmarks, s.file_searches)
}

pub fn set_file_browser_prefs(bookmarks: &[PathBuf], searches: &[String]) {
    let mut s = load();
    s.bookmarks = bookmarks.to_vec();
    s.file_searches = searches.to_vec();
    save(&s);
}

/// Impostazioni ▸ Ripristina tutte le impostazioni, eccetto le assegnazioni dei comandi da
/// tastiera: si torna ai valori iniziali (restano la lingua e i progetti recenti).
pub fn reset_all_but_keys() {
    let old = load();
    let s = Settings { language: old.language, recent: old.recent, ..Default::default() };
    save(&s);
}

/// Impostazioni > MIDI > Sincronizzazione.
pub fn midi_sync_prefs() -> engine::sync::MidiSyncPrefs {
    load().midi_sync
}

pub fn set_midi_sync_prefs(p: &engine::sync::MidiSyncPrefs) {
    let mut s = load();
    s.midi_sync = p.clone();
    if let Some(d) = file().parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(file(), serde_json::to_string_pretty(&s).unwrap_or_default());
}

/// Fase 19: impostazioni dell'app in prefs.rs.
pub fn prefs() -> crate::prefs::Prefs {
    load().prefs
}

pub fn set_prefs(p: &crate::prefs::Prefs) {
    let mut s = load();
    s.prefs = p.clone();
    save(&s);
}
