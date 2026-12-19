//! Catalogo completo dei comandi da tastiera di Logic Pro (tabelle del manuale) con i nomi
//! italiani, il tasto Mac originale e il collegamento all'azione di Sonora.
//!
//! Conversione dei tasti Mac → Windows (documentata anche nella finestra Comandi da tastiera):
//! - ⌘ Comando → Ctrl, ⌥ Opzione → Alt, ⇧ Maiusc → Maiusc;
//! - ⌃ Control → Ctrl+Alt (Windows non ha un quarto modificatore utilizzabile: il tasto Windows è
//!   riservato al sistema). Combinazioni che diventano uguali (es. ⌃X e ⌥⌘X) si risolvono in
//!   ordine di tabella: il primo comando tiene il tasto, gli altri restano senza tasto predefinito;
//! - 𝍖 (tastierino numerico): Windows/egui non distingue i tasti del tastierino, quindi valgono
//!   come i tasti normali (in caso di doppione il comando del tastierino resta senza tasto);
//! - Ritorno e Invio → Invio, ⌫ Elimina → Backspace, ⌦ → Canc, ↖/↘ → Home/Fine, ⇞/⇟ → Pag↑/Pag↓.

use crate::keys::{Action, Binding};
use engine::lang::tx;
use std::sync::OnceLock;

pub struct Row {
    pub group: &'static str,
    pub en: &'static str,
    pub it: &'static str,
    pub mac: &'static str,
    pub action: Option<Action>,
    /// Tasto fisso gestito direttamente dalla finestra (es. menu Strumenti).
    pub fixed: bool,
}

impl Row {
    pub fn name(&self) -> &'static str {
        // Righe aggiunte dall'elenco di Logic 12.3 (IT) senza ancora il nome inglese: si mostra l'italiano.
        if self.en.is_empty() {
            return self.it;
        }
        tx(self.it, self.en)
    }
    /// Tasto di Windows corrispondente a quello di Logic.
    pub fn windows_key(&self) -> Option<Binding> {
        mac_to_binding(self.mac)
    }
}

pub fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        include_str!("kc_catalog.tsv")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .filter_map(|l| {
                let f: Vec<&'static str> = l.split('\t').collect();
                if f.len() < 5 {
                    return None;
                }
                Some(Row { group: f[0], en: f[1], it: f[2], mac: f[3], action: Action::from_name(f[4]), fixed: f[4] == "@" })
            })
            .collect()
    })
}

#[cfg(test)]
/// Gruppi nell'ordine del manuale.
pub fn groups() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for r in rows() {
        if !v.contains(&r.group) {
            v.push(r.group);
        }
    }
    v
}

pub fn group_label(g: &str) -> &'static str {
    match g {
        "Global Commands" => tx("Comandi globali", "Global Commands"),
        "Global Control Surfaces Commands" => tx("Comandi globali superfici di controllo", "Global Control Surfaces Commands"),
        "Various Windows" => tx("Varie finestre", "Various Windows"),
        "Windows Showing Audio Files" => tx("Finestre con file audio", "Windows Showing Audio Files"),
        "Main Window Tracks and Various Editors" => tx("Tracce finestra principale e vari editor", "Main Window Tracks and Various Editors"),
        "Various Editors" => tx("Vari editor", "Various Editors"),
        "Views Showing Time Ruler" => tx("Viste con righello temporale", "Views Showing Time Ruler"),
        "Views Showing Automation" => tx("Viste con automazione", "Views Showing Automation"),
        "Main Window Tracks" => tx("Tracce finestra principale", "Main Window Tracks"),
        "Live Loops Grid" => tx("Griglia Live Loops", "Live Loops Grid"),
        "Mixer" => "Mixer",
        "MIDI Environment" => tx("Ambiente MIDI", "MIDI Environment"),
        "Piano Roll" => tx("Piano roll", "Piano Roll"),
        "Score Editor" => tx("Editor Partitura", "Score Editor"),
        "Event Editor" => tx("Editor eventi", "Event Editor"),
        "Step Editor" => tx("Editor degli step", "Step Editor"),
        "Step Sequencer" => tx("Step sequencer", "Step Sequencer"),
        "Project Audio" => tx("Audio progetto", "Project Audio"),
        "Audio File Editor" => tx("Editor file audio", "Audio File Editor"),
        "Smart Tempo Editor" => tx("Editor “Ritmo smart”", "Smart Tempo Editor"),
        "Library" => tx("Libreria", "Library"),
        "Sampler" => tx("Campionatore", "Sampler"),
        "Drum Machine Designer" => tx("Designer drum machine", "Drum Machine Designer"),
        "Step Input Keyboard" => tx("Tastiera di inserimento step", "Step Input Keyboard"),
        "Smart Controls" => tx("Smart Control", "Smart Controls"),
        "Tool Menu" => tx("Menu Strumenti", "Tool Menu"),
        "Control Surface Install Window" => tx("Finestra di installazione superficie di controllo", "Control Surface Install Window"),
        _ => tx("Altri comandi di Sonora", "Other Sonora Commands"),
    }
}

/// Nome del tasto di egui per una parola del manuale.
fn key_name(k: &str) -> Option<&'static str> {
    let k = k.split(" (").next().unwrap_or(k).trim();
    Some(match k {
        "Space bar" => "Space",
        "Return" | "Enter" => "Enter",
        "Delete" => "Backspace",
        "Forward delete" | "Forward Delete" => "Delete",
        "Tab" => "Tab",
        "Escape" => "Escape",
        "Home" => "Home",
        "End" => "End",
        "Page Up" => "PageUp",
        "Page Down" => "PageDown",
        "Up Arrow" => "ArrowUp",
        "Down Arrow" => "ArrowDown",
        "Left Arrow" => "ArrowLeft",
        "Right Arrow" => "ArrowRight",
        "Comma" => "Comma",
        "Period" => "Period",
        "Slash" => "Slash",
        "Backslash" => "Backslash",
        "Semicolon" => "Semicolon",
        "Apostrophe" => "Quote",
        "Grave Accent" => "Backtick",
        "Left Bracket" => "OpenBracket",
        "Right Bracket" => "CloseBracket",
        "Hyphen" => "Minus",
        "Equal Sign" => "Equals",
        "Asterisk" => return None,
        _ => {
            let c = k.chars().next()?;
            if k.len() == 1 && c.is_ascii_alphabetic() {
                return Some(LETTERS[(c.to_ascii_uppercase() as u8 - b'A') as usize]);
            }
            if k.len() == 1 && c.is_ascii_digit() {
                return Some(DIGITS[(c as u8 - b'0') as usize]);
            }
            if let Some(n) = k.strip_prefix('F').and_then(|n| n.parse::<usize>().ok()) {
                return FKEYS.get(n.wrapping_sub(1)).copied();
            }
            return None;
        }
    })
}

const LETTERS: [&str; 26] = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z"];
const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
const FKEYS: [&str; 12] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];

/// Converte un tasto del manuale («Option-Shift-Command-D», «𝍖 Enter (⌅)») nel tasto di Windows.
pub fn mac_to_binding(mac: &str) -> Option<Binding> {
    let s = mac.trim().trim_start_matches('𝍖').trim();
    if s.is_empty() || s.contains("when ") {
        return None;
    }
    let (mut cmd, mut opt, mut ctl, mut shift) = (false, false, false, false);
    let mut rest = s;
    loop {
        if let Some(r) = rest.strip_prefix("Command-") {
            cmd = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("Option-") {
            opt = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("Control-") {
            ctl = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("Shift-") {
            shift = true;
            rest = r;
        } else {
            break;
        }
    }
    // Nome canonico di egui (come i tasti salvati dalla finestra).
    let key = eframe::egui::Key::from_name(key_name(rest)?)?.name();
    Some(Binding { key: key.to_string(), ctrl: cmd || ctl, shift, alt: opt || ctl, pos: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_loads_and_converts() {
        let r = rows();
        assert!(r.len() >= 2176, "{}", r.len());
        assert!(groups().len() >= 25);
        // Ogni riga ha un nome italiano e le azioni collegate esistono.
        assert!(r.iter().all(|x| !x.it.is_empty()));
        assert!(r.iter().filter(|x| x.action.is_some()).count() > 250);
        // Un'azione compare una sola volta.
        let mut seen = std::collections::BTreeSet::new();
        for x in r.iter().filter_map(|x| x.action) {
            assert!(seen.insert(x), "{x:?} due volte");
        }
        let b = mac_to_binding("Option-Shift-Command-D").unwrap();
        assert_eq!((b.key.as_str(), b.ctrl, b.shift, b.alt), ("D", true, true, true));
        let b = mac_to_binding("Control-Comma (,)").unwrap();
        assert_eq!((b.key.as_str(), b.ctrl, b.alt), ("Comma", true, true));
        use eframe::egui::Key;
        assert_eq!(mac_to_binding("𝍖 Enter (⌅)").unwrap().key, Key::Enter.name());
        assert_eq!(mac_to_binding("Space bar").unwrap().key, Key::Space.name());
        assert_eq!(mac_to_binding("Option-Delete (⌫)").unwrap().key, Key::Backspace.name());
        assert_eq!(mac_to_binding("Command-Page Up (⇞)").unwrap().key, Key::PageUp.name());
        assert_eq!(mac_to_binding("Down Arrow (↓)").unwrap().key, Key::ArrowDown.name());
        assert!(mac_to_binding("Tab (when Edit Chord dialog is open)").is_none());
        // Tutti i tasti del manuale si convertono (tranne l'asterisco del tastierino e le righe senza tasto).
        for x in r.iter().filter(|x| !x.mac.is_empty() && !x.mac.contains("Asterisk") && !x.mac.contains("when ")) {
            let b = mac_to_binding(x.mac).unwrap_or_else(|| panic!("{}: {}", x.en, x.mac));
            assert!(b.shortcut().is_some(), "{}: {}", x.en, b.key);
        }
    }
}

/// Scorciatoie del puntatore (riferimento, modificatori per Windows).
pub struct PointerRow {
    pub group: &'static str,
    pub en: &'static str,
    pub how_en: &'static str,
    pub it: &'static str,
    pub how_it: &'static str,
}

pub fn pointer_rows() -> &'static [PointerRow] {
    static ROWS: OnceLock<Vec<PointerRow>> = OnceLock::new();
    ROWS.get_or_init(|| {
        include_str!("kc_pointer.tsv")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .filter_map(|l| {
                let f: Vec<&'static str> = l.split('\t').collect();
                (f.len() >= 5).then(|| PointerRow { group: f[0], en: f[1], how_en: f[2], it: f[3], how_it: f[4] })
            })
            .collect()
    })
}

pub fn pointer_group_label(g: &str) -> &'static str {
    match g {
        "Startup" => tx("Apertura di Sonora e dei progetti", "Opening Sonora and Projects"),
        "Windows" => tx("Finestre varie", "Various Windows"),
        "ControlBar" => tx("Barra di controllo", "Control Bar"),
        "Tracks" => tx("Area Tracce", "Tracks Area"),
        "Global" => tx("Tracce globali", "Global Tracks"),
        "Automation" => tx("Automazione", "Automation"),
        "LiveLoops" => tx("Griglia Live Loops", "Live Loops Grid"),
        "Mixer" => "Mixer",
        "Environment" => tx("Ambiente MIDI", "MIDI Environment"),
        "PianoRoll" => tx("Editor piano roll", "Piano Roll Editor"),
        "Score" => tx("Editor partitura", "Score Editor"),
        "EventList" => tx("Elenco eventi", "Event List"),
        "StepEditor" => tx("Editor step", "Step Editor"),
        "StepSequencer" => "Step Sequencer",
        "Flex" => "Flex Time",
        "AudioFileEditor" => tx("Editor file audio", "Audio File Editor"),
        "SmartTempo" => tx("Editor Ritmo smart", "Smart Tempo Editor"),
        "SurroundPanner" => tx("Panner surround", "Surround Panner"),
        "ChannelEQ" => "Channel EQ",
        "Reverb" => tx("Riverbero a convoluzione", "Convolution Reverb"),
        "Sampler" => tx("Campionatore", "Sampler"),
        _ => "",
    }
}
