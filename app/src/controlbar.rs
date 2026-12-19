//! Barra di controllo come in Logic Pro 12: pulsanti di vista a sinistra, trasporto e LCD al
//! centro, modalità e funzioni a destra, pulsanti dei pannelli in fondo. Ogni pulsante si può
//! mostrare o nascondere da "Personalizza barra di controllo e schermo…" (Applica default,
//! Salva come default, Ripristina). Icone disegnate da zero.

use crate::app::{BottomTab, SonoraApp};
use crate::theme;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use engine::lang::tx;
use serde::{Deserialize, Serialize};

/// Elementi della barra di controllo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Ctl {
    // Vista
    Library,
    Inspector,
    QuickHelp,
    Toolbar,
    SmartControls,
    Mixer,
    Editors,
    LiveLoops,
    ListEditors,
    NotePads,
    LoopBrowser,
    Browsers,
    // Trasporto
    Rewind,
    Forward,
    Stop,
    Play,
    Pause,
    Record,
    FreeTempo,
    Flashback,
    GoToBeginning,
    GoToPosition,
    GoToLeftLocator,
    GoToRightLocator,
    GoToSelectionStart,
    PlayFromBeginning,
    PlayFromWindowEdge,
    PlayFromLeftLocator,
    PlayFromRightLocator,
    PlayFromSelection,
    Cycle,
    SkipCycle,
    MoveLocatorsBack,
    MoveLocatorsForward,
    SetLeftLocator,
    SetRightLocator,
    // Modalità e funzioni
    Sync,
    PunchInAtPlayhead,
    PunchOutAtPlayhead,
    SoftwareMonitoring,
    AutoInputMonitoring,
    PreFaderMetering,
    LeftLocatorNum,
    RightLocatorNum,
    Replace,
    Autopunch,
    Solo,
    Tuner,
    LowLatency,
    CountIn,
    Metronome,
    MasterVolume,
}

/// Viste della barra di controllo di Logic 13 (popover Personalizza, colonna «Viste»): Browser,
/// Inspector, Aiuto rapido, Barra strumenti, Editor, Smart Control, Mixer | Editor elenchi,
/// Blocco note, File di progetto. Live Loops e Browser Loop non ci sono più (Browser unico).
const VIEW: &[Ctl] = &[Ctl::Library, Ctl::Inspector, Ctl::QuickHelp, Ctl::Toolbar, Ctl::Editors, Ctl::SmartControls, Ctl::Mixer, Ctl::ListEditors, Ctl::NotePads, Ctl::Browsers];
/// Controlli di riproduzione, nell'ordine di Logic.
const TRANSPORT: &[Ctl] = &[
    Ctl::GoToBeginning,
    Ctl::GoToPosition,
    Ctl::GoToLeftLocator,
    Ctl::GoToRightLocator,
    Ctl::GoToSelectionStart,
    Ctl::PlayFromBeginning,
    Ctl::PlayFromWindowEdge,
    Ctl::PlayFromLeftLocator,
    Ctl::PlayFromRightLocator,
    Ctl::PlayFromSelection,
    Ctl::Rewind,
    Ctl::Forward,
    Ctl::Stop,
    Ctl::Play,
    Ctl::Pause,
    Ctl::Record,
    Ctl::FreeTempo,
    Ctl::Flashback,
    Ctl::SkipCycle,
    Ctl::Cycle,
];
/// Modalità e funzioni, nell'ordine di Logic.
const MODES: &[Ctl] = &[
    Ctl::Sync,
    Ctl::Replace,
    Ctl::Autopunch,
    Ctl::PunchInAtPlayhead,
    Ctl::PunchOutAtPlayhead,
    Ctl::SoftwareMonitoring,
    Ctl::AutoInputMonitoring,
    Ctl::PreFaderMetering,
    Ctl::LowLatency,
    Ctl::SetLeftLocator,
    Ctl::SetRightLocator,
    Ctl::LeftLocatorNum,
    Ctl::RightLocatorNum,
    Ctl::MoveLocatorsBack,
    Ctl::MoveLocatorsForward,
    Ctl::Tuner,
    Ctl::Solo,
    Ctl::CountIn,
    Ctl::Metronome,
];

/// Voci della finestra "Personalizza": alcune voci di Logic mostrano due pulsanti.
fn modes_entries() -> Vec<(&'static str, Vec<Ctl>)> {
    vec![
        (Ctl::Sync.label(), vec![Ctl::Sync]),
        (Ctl::Replace.label(), vec![Ctl::Replace]),
        (Ctl::Autopunch.label(), vec![Ctl::Autopunch]),
        (tx("Imposta localizzatore di inizio/fine punch sulla testina di riproduzione", "Set Punch In/Out Locator by Playhead"), vec![Ctl::PunchInAtPlayhead, Ctl::PunchOutAtPlayhead]),
        (Ctl::SoftwareMonitoring.label(), vec![Ctl::SoftwareMonitoring]),
        (Ctl::AutoInputMonitoring.label(), vec![Ctl::AutoInputMonitoring]),
        (Ctl::PreFaderMetering.label(), vec![Ctl::PreFaderMetering]),
        (Ctl::LowLatency.label(), vec![Ctl::LowLatency]),
        (tx("Imposta localizzatore sinistro/destro sulla posizione della testina di riproduzione", "Set Left/Right Locator by Playhead"), vec![Ctl::SetLeftLocator, Ctl::SetRightLocator]),
        (tx("Imposta localizzatore sinistro/destro numericamente", "Set Left/Right Locator Numerically"), vec![Ctl::LeftLocatorNum, Ctl::RightLocatorNum]),
        (tx("Sposta localizzatori per la lunghezza del ciclo", "Move Locators by Cycle Length"), vec![Ctl::MoveLocatorsBack, Ctl::MoveLocatorsForward]),
        ("-", vec![]),
        (Ctl::Tuner.label(), vec![Ctl::Tuner]),
        (Ctl::Solo.label(), vec![Ctl::Solo]),
        ("-", vec![]),
        (Ctl::CountIn.label(), vec![Ctl::CountIn]),
        (Ctl::Metronome.label(), vec![Ctl::Metronome]),
    ]
}

impl Ctl {
    pub fn label(self) -> &'static str {
        match self {
            Ctl::Library => tx("Browser", "Browser"),
            Ctl::Inspector => tx("Inspector", "Inspector"),
            Ctl::QuickHelp => tx("Aiuto rapido", "Quick Help"),
            Ctl::Toolbar => tx("Barra strumenti", "Toolbar"),
            Ctl::SmartControls => tx("Smart Control", "Smart Controls"),
            Ctl::Mixer => tx("Mixer", "Mixer"),
            Ctl::Editors => tx("Editor", "Editors"),
            Ctl::LiveLoops => "Live Loops",
            Ctl::ListEditors => tx("Editor elenchi", "List Editors"),
            Ctl::NotePads => tx("Blocco note", "Note Pad"),
            Ctl::LoopBrowser => tx("Apple Loop", "Apple Loops"),
            Ctl::Browsers => tx("File di progetto", "Project Files"),
            Ctl::Rewind => tx("Indietro/Indietro veloce", "Rewind/Fast Rewind"),
            Ctl::Forward => tx("Avanti/avanti veloce", "Forward/Fast Forward"),
            Ctl::Stop => tx("Interrompi", "Stop"),
            Ctl::Play => tx("Riproduci", "Play"),
            Ctl::Pause => tx("Pausa", "Pause"),
            Ctl::Record => tx("Registra", "Record"),
            Ctl::FreeTempo => tx("Registrazione ritmo libera", "Free Tempo Recording"),
            Ctl::Flashback => tx("Acquisizione flashback", "Flashback Capture"),
            Ctl::GoToBeginning => tx("Vai all'inizio", "Go to Beginning"),
            Ctl::GoToPosition => tx("Vai a posizione", "Go to Position"),
            Ctl::GoToLeftLocator => tx("Vai al localizzatore sinistro", "Go to Left Locator"),
            Ctl::GoToRightLocator => tx("Vai al localizzatore destro", "Go to Right Locator"),
            Ctl::GoToSelectionStart => tx("Vai a inizio selezione", "Go to Selection Start"),
            Ctl::PlayFromBeginning => tx("Riproduci dall'inizio", "Play from Beginning"),
            Ctl::PlayFromWindowEdge => tx("Riproduci dal bordo sinistro della finestra", "Play from Left Window Edge"),
            Ctl::PlayFromLeftLocator => tx("Riproduci dal localizzatore sinistro", "Play from Left Locator"),
            Ctl::PlayFromRightLocator => tx("Riproduci dal localizzatore destro", "Play from Right Locator"),
            Ctl::PlayFromSelection => tx("Riproduci dalla selezione", "Play from Selection"),
            Ctl::Cycle => tx("Ciclo", "Cycle"),
            Ctl::SkipCycle => tx("Salta ciclo", "Skip Cycle"),
            Ctl::MoveLocatorsBack => tx("Sposta indietro localizzatori della lunghezza del ciclo", "Move Locators Backwards by Cycle Length"),
            Ctl::MoveLocatorsForward => tx("Sposta avanti localizzatori della lunghezza del ciclo", "Move Locators Forward by Cycle Length"),
            Ctl::SetLeftLocator => tx("Imposta localizzatore sinistro sulla posizione della testina di riproduzione", "Set Left Locator by Playhead"),
            Ctl::SetRightLocator => tx("Imposta localizzatore destro sulla posizione della testina di riproduzione", "Set Right Locator by Playhead"),
            Ctl::Sync => tx("Sincronizza", "Sync"),
            Ctl::PunchInAtPlayhead => tx("Imposta localizzatore di inizio punch sulla testina di riproduzione", "Set Punch In Locator by Playhead"),
            Ctl::PunchOutAtPlayhead => tx("Imposta localizzatore di fine punch sulla testina di riproduzione", "Set Punch Out Locator by Playhead"),
            Ctl::SoftwareMonitoring => tx("Monitoraggio software", "Software Monitoring"),
            Ctl::AutoInputMonitoring => tx("Monitoraggio ingresso automatico", "Auto Input Monitoring"),
            Ctl::PreFaderMetering => tx("Misurazione pre-fader", "Pre-Fader Metering"),
            Ctl::LeftLocatorNum => tx("Imposta localizzatore sinistro numericamente", "Set Left Locator Numerically"),
            Ctl::RightLocatorNum => tx("Imposta localizzatore destro numericamente", "Set Right Locator Numerically"),
            Ctl::Replace => tx("Sostituisci", "Replace"),
            Ctl::Autopunch => tx("Punch automatico", "Autopunch"),
            Ctl::Solo => tx("Assolo", "Solo"),
            Ctl::Tuner => tx("Accordatore", "Tuner"),
            Ctl::LowLatency => tx("Modalità di monitoraggio a bassa latenza", "Low Latency Monitoring Mode"),
            Ctl::CountIn => tx("Precount", "Count In"),
            Ctl::Metronome => tx("Clic metronomo", "Metronome Click"),
            Ctl::MasterVolume => tx("Misuratore di uscita", "Output Meter"),
        }
    }

    /// Chiave dell'Aiuto rapido.
    fn qh(self) -> &'static str {
        match self {
            Ctl::Library => "library_btn",
            Ctl::Inspector => "inspector_btn",
            Ctl::Editors => "editor_btn",
            Ctl::LiveLoops => "live_loops_btn",
            Ctl::Mixer => "mixer_btn",
            Ctl::Stop => "stop",
            Ctl::Play => "play",
            Ctl::Record => "record",
            Ctl::Cycle => "cycle",
            Ctl::Metronome => "metronome",
            _ => "",
        }
    }
}

/// Visualizzazione a destra dei pulsanti di modalità.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MasterShow {
    Volume,
    /// Default di Logic: misuratore di uscita.
    #[default]
    Meter,
}

/// Elementi visibili della barra di controllo (salvati), con il default dell'utente.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarPrefs {
    pub items: Vec<Ctl>,
    pub master: MasterShow,
    /// Default dell'utente ("Salva come default").
    pub user_default: Option<Vec<Ctl>>,
    /// LCD personalizzato: mostra il Varispeed.
    #[serde(default)]
    pub varispeed: bool,
    /// LCD personalizzato: gli altri elementi.
    #[serde(default)]
    pub lcd: LcdCustom,
    /// Migrazione: prima il default era il misuratore; nelle preferenze vecchie si passa allo
    /// slider Volume master, come in Logic.
    #[serde(default)]
    pub master_v2: bool,
    /// Seconda migrazione (0.26): le preferenze salvate prima dello slider ridisegnato tornano
    /// al Volume master, anche se erano rimaste sul vecchio misuratore a due righe.
    #[serde(default)]
    pub master_v3: bool,
    /// Terza migrazione (0.26.5, dati AX del 20/11): le preferenze salvate con il default vecchio
    /// (che aveva il pulsante Live Loops) passano al default di Logic, senza Live Loops.
    #[serde(default)]
    pub ax_v4: bool,
    /// Quarta migrazione (sessione 24, Logic 13): barra di default della 13 e misuratore di uscita.
    #[serde(default)]
    pub ax13: bool,
    #[serde(skip)]
    pub open: bool,
    #[serde(skip)]
    revert: Option<Vec<Ctl>>,
}

impl Default for BarPrefs {
    fn default() -> Self {
        BarPrefs { items: logic_default(), master: MasterShow::Meter, user_default: None, varispeed: false, lcd: LcdCustom::default(), master_v2: true, master_v3: true, ax_v4: true, ax13: true, open: false, revert: None }
    }
}

/// Elementi dell'LCD personalizzato (Personalizza barra di controllo e schermo ▸ Visualizzazione).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LcdCustom {
    /// Posizioni (tempo/battiti).
    pub positions: bool,
    /// Localizzatori o localizzatori del punch: 0 = no, 1 = Sinistra/Destra, 2 = Sinistra/Lunghezza.
    pub locators: u8,
    /// Frequenza di campionamento/dimensione del buffer.
    pub rate: bool,
    pub tempo: bool,
    /// Metro/divisione.
    pub signature: bool,
    /// Armatura/fine progetto.
    pub key: bool,
    /// Attività MIDI (ingresso/uscita).
    pub midi: bool,
    /// Indicatore prestazioni (CPU/HD).
    pub load: bool,
}

impl Default for LcdCustom {
    fn default() -> Self {
        LcdCustom { positions: true, locators: 1, rate: false, tempo: true, signature: true, key: true, midi: true, load: true }
    }
}

/// Configurazione di default di Logic Pro 12, letta dall'AX (base_principale_1440x900_IT.json):
/// Libreria, Inspector, Aiuto rapido, Barra strumenti | Smart Control, Mixer, Editor |
/// Interrompi, Riproduci, Registra, Registrazione ritmo libera, Acquisizione flashback, Ciclo |
/// LCD | Sostituisci, Accordatore, Assolo | Precount, Clic metronomo | volume master |
/// Editor elenchi, Blocchi note, Browser Loop, Browser. Niente Live Loops.
///
/// Logic 13 (AX barra_di_controllo_2560x1396_IT.json): Browser, Inspector, Aiuto rapido, Barra
/// strumenti | Editor, Smart Control, Mixer | Interrompi, Riproduci, Registra, Acquisizione
/// flashback, Ciclo | LCD | Precount, Clic metronomo | misuratore di uscita | Editor elenchi,
/// Blocchi note, File di progetto.
pub fn logic_default() -> Vec<Ctl> {
    vec![
        Ctl::Library,
        Ctl::Inspector,
        Ctl::QuickHelp,
        Ctl::Toolbar,
        Ctl::Editors,
        Ctl::SmartControls,
        Ctl::Mixer,
        Ctl::ListEditors,
        Ctl::NotePads,
        Ctl::Browsers,
        Ctl::Stop,
        Ctl::Play,
        Ctl::Record,
        Ctl::Flashback,
        Ctl::Cycle,
        Ctl::CountIn,
        Ctl::Metronome,
        Ctl::MasterVolume,
    ]
}

fn prefs_file() -> std::path::PathBuf {
    let base = std::env::var("APPDATA").or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config"))).unwrap_or_else(|_| ".".into());
    std::path::PathBuf::from(base).join("Sonora").join("controlbar2.json")
}

impl BarPrefs {
    pub fn load() -> BarPrefs {
        let p: BarPrefs = std::fs::read_to_string(prefs_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let mut p = BarPrefs { open: false, revert: None, ..p };
        p.migrate();
        p
    }
    /// Porta le preferenze vecchie allo slider Volume master.
    fn migrate(&mut self) {
        if !self.master_v2 || !self.master_v3 {
            self.master = MasterShow::Volume;
            self.master_v2 = true;
            self.master_v3 = true;
        }
        if !self.ax_v4 {
            // Il vecchio default aveva Live Loops: lo si toglie dalla barra e dal default salvato.
            self.items.retain(|c| *c != Ctl::LiveLoops);
            if let Some(d) = self.user_default.as_mut() {
                d.retain(|c| *c != Ctl::LiveLoops);
            }
            self.ax_v4 = true;
        }
        if !self.ax13 {
            // Logic 13: nuovo default (niente Browser Loop, Live Loops, Sostituisci, Accordatore,
            // Assolo, Registrazione ritmo libera) e misuratore di uscita al posto del volume.
            self.items = logic_default();
            self.master = MasterShow::Meter;
            if let Some(d) = self.user_default.as_mut() {
                d.retain(|c| !matches!(c, Ctl::LiveLoops | Ctl::LoopBrowser));
            }
            self.ax13 = true;
        }
    }
    pub fn save(&self) {
        if let Some(d) = prefs_file().parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(prefs_file(), serde_json::to_string_pretty(self).unwrap_or_default());
    }
    pub fn has(&self, c: Ctl) -> bool {
        self.items.contains(&c)
    }
    /// Applica default: quello dell'utente, se salvato, altrimenti quello di Logic.
    pub fn apply_default(&mut self) {
        if self.user_default.is_none() {
            self.master = MasterShow::Meter;
        }
        self.items = self.user_default.clone().unwrap_or_else(logic_default);
    }
    pub fn save_default(&mut self) {
        self.user_default = Some(self.items.clone());
        self.save();
    }
}

// ------------------------------------------------------------------ pulsanti

/// Colore del pulsante attivo, come in Logic.
#[derive(Clone, Copy, PartialEq)]
enum Lit {
    Off,
    /// Bianco/blu (pannelli aperti).
    View,
    Yellow,
    Red,
    Purple,
    /// Solo il contorno viola (metronomo che suona solo in registrazione).
    PurpleIcon,
}

/// Larghezza di un pulsante della barra di controllo (AX: 33 pt; Interrompi, Riproduci e
/// Registra 37). L'ultimo pulsante di ogni gruppo è largo 1 pt in più (Ciclo 38).
///
/// Logic 13 (PNG base_finestra_principale_2560x1396): pulsanti a passo di 40 pt dentro pillole
/// alte 36 (y 32…68 della finestra), icone centrate a +20 dal bordo della pillola.
pub fn btn_w(_c: Ctl) -> f32 {
    40.0
}
/// Altezza delle pillole (PNG: bordo a y 32 e 67).
pub const BTN_H: f32 = 36.0;
/// Colori misurati nel PNG della 13: fondo delle pillole #141414 con il bordo #292929 e l'ombra
/// #1d1d1d sotto, capsula del pulsante di vista acceso #434343 (32×28), icone bianche, viola di
/// Precount #7b29bc (icona del metronomo spento #7b3ba6), rosso di Registra #ff4245, giallo del
/// Ciclo #9e7f00.
pub const GROUP_BG: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
pub const PILL_RIM: Color32 = Color32::from_rgb(0x29, 0x29, 0x29);
pub const PILL_SHADOW: Color32 = Color32::from_rgb(0x1d, 0x1d, 0x1d);
pub const VIEW_ON_BG: Color32 = Color32::from_rgb(0x43, 0x43, 0x43);
pub const ICON_OFF: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
pub const PURPLE: Color32 = Color32::from_rgb(0x7b, 0x29, 0xbc);
pub const PURPLE_ICON: Color32 = Color32::from_rgb(0x7b, 0x3b, 0xa6);
pub const REC_RED: Color32 = Color32::from_rgb(0xff, 0x42, 0x45);
pub const CYCLE_YELLOW: Color32 = Color32::from_rgb(0x9e, 0x7f, 0x00);
/// Capsula del pulsante acceso (PNG: 32×28 centrata sull'icona).
pub const HILITE: Vec2 = Vec2::new(32.0, 28.0);

/// Larghezze dei pulsanti di un gruppo (40 pt ciascuno).
pub fn group_widths(list: &[Ctl]) -> Vec<f32> {
    list.iter().map(|&c| btn_w(c)).collect()
}
pub fn group_width(list: &[Ctl]) -> f32 {
    group_widths(list).iter().sum()
}

fn bar_button_at(ui: &mut Ui, rect: Rect, c: Ctl, lit: Lit, enabled: bool, tip: &str) -> Response {
    let resp = ui.interact(rect, ui.scope_id().with(("cb_btn", c)), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let (bg, fg) = match lit {
        Lit::View => (VIEW_ON_BG, Color32::WHITE),
        Lit::Yellow => (CYCLE_YELLOW, Color32::WHITE),
        Lit::Red => (REC_RED, Color32::WHITE),
        Lit::Purple => (PURPLE, Color32::WHITE),
        Lit::PurpleIcon | Lit::Off => (if resp.is_pointer_button_down_on() && enabled { Color32::from_rgb(0x2e, 0x2e, 0x2e) } else { Color32::TRANSPARENT }, if lit == Lit::PurpleIcon { PURPLE_ICON } else { ICON_OFF }),
    };
    // Disattivato (Acquisizione flashback senza dati): icona grigia #464646 come nel PNG.
    let fg = if enabled { fg } else { Color32::from_rgb(0x46, 0x46, 0x46) };
    // Capsula 32×28 centrata sull'icona (PNG della 13: Inspector, Ciclo, Precount).
    p.rect_filled(Rect::from_center_size(rect.center(), HILITE), CornerRadius::same(14), bg);
    paint_icon(p, rect, c, fg, lit != Lit::Off && lit != Lit::PurpleIcon);
    resp.on_hover_text(tip)
}

/// Icone disegnate (niente grafica di Apple).
fn paint_icon(p: &egui::Painter, rect: Rect, c: Ctl, col: Color32, on: bool) {
    let o = rect.center();
    let s = Stroke::new(1.4, col);
    let l = |a: (f32, f32), b: (f32, f32)| p.line_segment([o + vec2(a.0, a.1), o + vec2(b.0, b.1)], s);
    let rr = |x0: f32, y0: f32, x1: f32, y1: f32, r: u8| p.rect_stroke(Rect::from_min_max(o + vec2(x0, y0), o + vec2(x1, y1)), CornerRadius::same(r), s, egui::StrokeKind::Middle);
    let tri = |pts: &[(f32, f32)]| p.add(Shape::convex_polygon(pts.iter().map(|q| o + vec2(q.0, q.1)).collect(), col, Stroke::NONE));
    let red = REC_RED;
    match c {
        Ctl::Library => {
            // Due riquadri sovrapposti: dietro solo il contorno (PNG 20…34 × 43…55), davanti
            // pieno e più grande (24…40 × 47…59) con due crome unite in negativo.
            let bg = if on { VIEW_ON_BG } else { GROUP_BG };
            let o = o - vec2(1.0, 0.0);
            let back = Rect::from_min_max(o + vec2(-8.5, -9.0), o + vec2(5.5, 3.5));
            p.rect_stroke(back, CornerRadius::same(2), Stroke::new(1.5, col), egui::StrokeKind::Inside);
            let front = Rect::from_min_max(o + vec2(-4.0, -5.0), o + vec2(12.0, 7.5));
            p.rect_filled(front, CornerRadius::same(3), col);
            p.circle_filled(o + vec2(1.5, 4.2), 1.7, bg);
            p.circle_filled(o + vec2(5.5, 3.2), 1.7, bg);
            p.line_segment([o + vec2(3.0, 4.2), o + vec2(3.0, -3.0)], Stroke::new(1.1, bg));
            p.line_segment([o + vec2(7.0, 3.2), o + vec2(7.0, -4.0)], Stroke::new(1.1, bg));
            p.line_segment([o + vec2(3.0, -3.0), o + vec2(7.0, -4.0)], Stroke::new(1.8, bg));
        }
        Ctl::Inspector => {
            // Due interruttori 15×8: sopra a contorno con il pallino pieno a sinistra, sotto pieno
            // con il foro a destra (PNG: 55…70 × 44…60).
            let top = Rect::from_min_max(o + vec2(-7.5, -8.0), o + vec2(7.5, -0.5));
            p.rect_stroke(top, CornerRadius::same(4), Stroke::new(1.4, col), egui::StrokeKind::Inside);
            p.circle_filled(o + vec2(-2.0, -4.25), 3.0, col);
            let bot = Rect::from_min_max(o + vec2(-7.5, 1.0), o + vec2(7.5, 8.5));
            p.rect_filled(bot, CornerRadius::same(4), col);
            p.circle_filled(o + vec2(3.5, 4.75), 2.5, if on { VIEW_ON_BG } else { GROUP_BG });
        }
        Ctl::QuickHelp => {
            p.circle_stroke(o, 7.0, s);
            p.text(o, egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(11.0), col);
        }
        Ctl::Toolbar => {
            // Finestra 18×15 con la fascia del titolo e una freccia: in basso a barra chiusa, in
            // alto a barra aperta (PNG: 119…137 × 44…58, freccia 126…131 × 49…55).
            let st = Stroke::new(1.5, col);
            p.rect_stroke(Rect::from_min_max(o + vec2(-9.75, -7.75), o + vec2(9.75, 7.0)), CornerRadius::same(2), st, egui::StrokeKind::Inside);
            p.line_segment([o + vec2(-9.25, -4.5), o + vec2(9.25, -4.5)], Stroke::new(1.3, col));
            let a = Stroke::new(1.3, col);
            let (tip, wy) = if on { (-2.6, 0.5) } else { (3.6, 0.5) };
            p.line_segment([o + vec2(1.0, -2.6), o + vec2(1.0, 3.6)], a);
            p.line_segment([o + vec2(-2.0, wy), o + vec2(1.0, tip)], a);
            p.line_segment([o + vec2(4.0, wy), o + vec2(1.0, tip)], a);
        }
        Ctl::SmartControls => {
            // Manopola con l'indice verso l'alto e sette punti della scala (niente punto in
            // basso): PNG base_finestra_principale, cerchio 181…192 × 47…57, punti a r ≈ 9.
            let c = o + vec2(0.5, 0.5);
            p.circle_stroke(c, 5.3, s);
            p.line_segment([c, c + vec2(0.0, -4.0)], s);
            for deg in [-90.0f32, -135.0, -45.0, 180.0, 0.0, 135.0, 45.0] {
                let a = deg.to_radians();
                p.circle_filled(c + vec2(a.cos() * 9.0, a.sin() * 9.0), 1.0, col);
            }
        }
        Ctl::Mixer => {
            // Tre guide sottili con un anello per cursore (PNG: guide a 214,8 / 220,5 / 226,3,
            // anelli a y 54,5 / 50,5 / 54,5, diametro 5).
            let t = Stroke::new(1.1, col);
            for (x, y) in [(-4.6, 2.5), (1.0, -1.5), (6.8, 2.5)] {
                let r = 1.6;
                p.line_segment([o + vec2(x, -7.0), o + vec2(x, y - r)], t);
                p.line_segment([o + vec2(x, y + r), o + vec2(x, 7.5)], t);
                p.circle_stroke(o + vec2(x, y), r, Stroke::new(1.2, col));
            }
        }
        Ctl::Editors => {
            // Matita sottile in diagonale con il cappuccio staccato in alto a destra
            // (PNG: da 247,58 a 255,49; cappuccio 256…258 × 46…48).
            let w = Stroke::new(2.0, col);
            p.line_segment([o + vec2(-4.5, 6.0), o + vec2(3.5, -3.0)], w);
            p.line_segment([o + vec2(4.7, -4.3), o + vec2(6.0, -5.8)], w);
        }
        Ctl::LiveLoops => {
            for row in 0..3 {
                for col in 0..3 {
                    // Tre celle da 4 px distanziate di 5: la griglia va da −7 a +7 (centrata).
                    let x = -7.0 + col as f32 * 5.0;
                    let y = -7.0 + row as f32 * 5.0;
                    rr(x, y, x + 4.0, y + 4.0, 1);
                }
            }
        }
        Ctl::ListEditors => {
            for y in [-4.0, 0.0, 4.0] {
                p.circle_filled(o + vec2(-6.0, y), 1.1, col);
                l((-3.0, y), (7.0, y));
            }
        }
        Ctl::NotePads => {
            // Blocco note orizzontale 16×15 con la fascia superiore piena e tre righe di testo
            // (due lunghe e una corta), come nel PNG (1339…1354 × 44…58).
            let r = Rect::from_min_max(o + vec2(-5.5, -8.0), o + vec2(9.5, 6.0));
            p.rect_stroke(r, CornerRadius::same(2), Stroke::new(1.5, col), egui::StrokeKind::Inside);
            p.rect_filled(Rect::from_min_max(r.min, pos2(r.right(), r.top() + 3.5)), CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, col);
            let t = Stroke::new(1.0, col.gamma_multiply(0.75));
            for (y, x1) in [(-1.5, 6.5), (0.5, 6.5), (2.5, 2.5)] {
                p.line_segment([o + vec2(-2.5, y), o + vec2(x1, y)], t);
            }
        }
        Ctl::LoopBrowser => {
            // Anello aperto in basso, appoggiato su una linea (PNG: 1371…1388 × 43…60).
            let c0 = o + vec2(0.0, -1.5);
            let pts: Vec<Pos2> = (0..=28).map(|i| {
                let a = std::f32::consts::FRAC_PI_2 + 0.55 + i as f32 / 28.0 * (std::f32::consts::TAU - 1.1);
                c0 + vec2(a.cos() * 7.0, a.sin() * 7.0)
            }).collect();
            p.add(Shape::line(pts, s));
            l((-8.5, 7.5), (-3.0, 7.5));
            l((3.0, 7.5), (8.5, 7.5));
        }
        Ctl::Browsers => {
            // Cartella con un foglio e una nota (PNG: 1400…1424 × 43…61).
            rr(-9.0, -2.0, 1.0, 6.0, 1);
            l((-9.0, -2.0), (-9.0, -4.0));
            l((-9.0, -4.0), (-5.0, -4.0));
            l((-5.0, -4.0), (-4.0, -2.0));
            let pts = vec![o + vec2(-2.0, -2.0), o + vec2(-2.0, -8.0), o + vec2(3.0, -8.0), o + vec2(6.0, -5.0), o + vec2(6.0, -1.0)];
            p.add(Shape::line(pts, s));
            p.circle_filled(o + vec2(3.0, 7.0), 1.8, col);
            p.circle_filled(o + vec2(8.0, 6.0), 1.8, col);
            l((4.6, 7.0), (4.6, 1.0));
            l((9.6, 6.0), (9.6, 0.0));
            p.line_segment([o + vec2(4.6, 1.0), o + vec2(9.6, 0.0)], Stroke::new(1.8, col));
        }
        Ctl::Stop => {
            // Logic 13: quadrato bianco 12×12 con gli angoli arrotondati (PNG 943…954 × 44…55).
            p.rect_filled(Rect::from_center_size(o + vec2(-0.5, -0.5), vec2(12.0, 12.0)), CornerRadius::same(2), col);
        }
        Ctl::Play => {
            // Logic 13: triangolo 11×13 (PNG 983…993 × 44…56).
            tri(&[(-6.0, -6.5), (5.0, 0.0), (-6.0, 6.5)]);
        }
        Ctl::Pause => {
            p.rect_filled(Rect::from_center_size(o + vec2(-3.0, 0.0), vec2(3.5, 12.0)), 0.5, col);
            p.rect_filled(Rect::from_center_size(o + vec2(3.0, 0.0), vec2(3.5, 12.0)), 0.5, col);
        }
        Ctl::Record => {
            p.circle_filled(o, 7.5, if on { Color32::WHITE } else { red });
        }
        Ctl::FreeTempo => {
            // Punto rosso con anello tratteggiato.
            p.circle_filled(o, 3.5, red);
            for k in 0..12 {
                let a0 = k as f32 * std::f32::consts::TAU / 12.0;
                let a1 = a0 + 0.3;
                p.line_segment([o + vec2(a0.cos() * 7.0, a0.sin() * 7.0), o + vec2(a1.cos() * 7.0, a1.sin() * 7.0)], Stroke::new(1.4, red));
            }
        }
        Ctl::Flashback => {
            rr(-6.5, -6.5, 6.5, 6.5, 2);
            // Disattivato (Logic 13): contorno grigio #464646 e punto rosso scuro.
            p.circle_filled(o, 2.6, if col != Color32::from_rgb(0x46, 0x46, 0x46) { red } else { Color32::from_rgb(0x5c, 0x1c, 0x1e) });
        }
        Ctl::Rewind | Ctl::Forward => {
            let d = if c == Ctl::Rewind { -1.0 } else { 1.0 };
            tri(&[(-1.0 * d, -5.0), (6.0 * d, 0.0), (-1.0 * d, 5.0)]);
            tri(&[(-7.0 * d, -5.0), (0.0, 0.0), (-7.0 * d, 5.0)]);
        }
        Ctl::GoToBeginning | Ctl::PlayFromBeginning => {
            l((-6.0, -6.0), (-6.0, 6.0));
            if c == Ctl::GoToBeginning {
                tri(&[(6.0, -6.0), (-4.0, 0.0), (6.0, 6.0)]);
            } else {
                tri(&[(-3.0, -6.0), (7.0, 0.0), (-3.0, 6.0)]);
            }
        }
        Ctl::GoToPosition => {
            l((0.0, -7.0), (0.0, 7.0));
            tri(&[(-4.0, -7.0), (4.0, -7.0), (0.0, -3.0)]);
            l((-7.0, 3.0), (-2.0, 3.0));
            l((2.0, 3.0), (7.0, 3.0));
        }
        Ctl::GoToLeftLocator | Ctl::PlayFromLeftLocator | Ctl::SetLeftLocator => {
            tri(&[(-6.0, -6.0), (0.0, -6.0), (-6.0, 0.0)]);
            l((-6.0, -6.0), (-6.0, 6.0));
            if c == Ctl::PlayFromLeftLocator {
                tri(&[(0.0, -1.0), (7.0, 3.0), (0.0, 7.0)]);
            } else if c == Ctl::SetLeftLocator {
                l((2.0, 3.0), (7.0, 3.0));
                l((4.5, 0.5), (4.5, 5.5));
            } else {
                tri(&[(7.0, -1.0), (0.0, 3.0), (7.0, 7.0)]);
            }
        }
        Ctl::GoToRightLocator | Ctl::PlayFromRightLocator | Ctl::SetRightLocator => {
            tri(&[(6.0, -6.0), (0.0, -6.0), (6.0, 0.0)]);
            l((6.0, -6.0), (6.0, 6.0));
            if c == Ctl::PlayFromRightLocator {
                tri(&[(-7.0, -1.0), (0.0, 3.0), (-7.0, 7.0)]);
            } else if c == Ctl::SetRightLocator {
                l((-7.0, 3.0), (-2.0, 3.0));
                l((-4.5, 0.5), (-4.5, 5.5));
            } else {
                tri(&[(0.0, -1.0), (-7.0, 3.0), (0.0, 7.0)]);
            }
        }
        Ctl::GoToSelectionStart | Ctl::PlayFromSelection => {
            p.rect_filled(Rect::from_min_max(o + vec2(-7.0, -5.0), o + vec2(-1.0, 5.0)), CornerRadius::same(1), col.gamma_multiply(0.6));
            if c == Ctl::PlayFromSelection {
                tri(&[(0.0, -5.0), (7.0, 0.0), (0.0, 5.0)]);
            } else {
                l((-7.0, -7.0), (-7.0, 7.0));
                tri(&[(6.0, -5.0), (0.0, 0.0), (6.0, 5.0)]);
            }
        }
        Ctl::PlayFromWindowEdge => {
            rr(-7.0, -6.0, 7.0, 6.0, 1);
            tri(&[(-4.0, -4.0), (3.0, 0.0), (-4.0, 4.0)]);
        }
        Ctl::Cycle | Ctl::SkipCycle => {
            // Due frecce che girano.
            l((-6.0, -2.0), (-6.0, -4.0));
            l((-6.0, -4.0), (5.0, -4.0));
            tri(&[(4.0, -7.0), (8.0, -4.0), (4.0, -1.0)]);
            l((6.0, 2.0), (6.0, 4.0));
            l((6.0, 4.0), (-5.0, 4.0));
            tri(&[(-4.0, 1.0), (-8.0, 4.0), (-4.0, 7.0)]);
            if c == Ctl::SkipCycle {
                l((-3.0, -1.5), (3.0, 1.5));
            }
        }
        Ctl::MoveLocatorsBack | Ctl::MoveLocatorsForward => {
            let d = if c == Ctl::MoveLocatorsBack { -1.0 } else { 1.0 };
            rr(-6.0, -3.0, 6.0, 3.0, 1);
            tri(&[(4.0 * d, -7.0), (8.0 * d, -5.0), (4.0 * d, -3.5)]);
            l((-4.0 * d, -5.0), (5.0 * d, -5.0));
        }
        Ctl::Replace => {
            // Riquadro con il fondo arrotondato e la X (PNG: 874…889 × 44…60).
            let mut pts = vec![o + vec2(-7.0, -7.5), o + vec2(7.0, -7.5), o + vec2(7.0, 2.0)];
            for k in 0..=12 {
                let a = k as f32 / 12.0 * std::f32::consts::PI;
                pts.push(o + vec2(7.0 * a.cos(), 2.0 + 5.5 * a.sin()));
            }
            pts.push(o + vec2(-7.0, -7.5));
            p.add(Shape::line(pts, s));
            l((-2.5, -3.5), (2.5, 1.5));
            l((2.5, -3.5), (-2.5, 1.5));
        }
        Ctl::Autopunch => {
            p.circle_filled(o, 3.0, if on { Color32::WHITE } else { red });
            l((-7.0, -6.0), (-7.0, 6.0));
            l((-7.0, -6.0), (-5.0, -6.0));
            l((-7.0, 6.0), (-5.0, 6.0));
            l((7.0, -6.0), (7.0, 6.0));
            l((7.0, -6.0), (5.0, -6.0));
            l((7.0, 6.0), (5.0, 6.0));
        }
        Ctl::Solo => {
            rr(-6.5, -6.5, 6.5, 6.5, 2);
            p.text(o + vec2(0.0, 0.5), egui::Align2::CENTER_CENTER, "S", egui::FontId::proportional(11.0), col);
        }
        Ctl::Tuner => {
            // Diapason inclinato come in Logic: rebbi paralleli a U in alto a destra, gambo in basso a sinistra.
            let (sa, ca) = (0.70_f32.sin(), 0.70_f32.cos());
            let rot = |x: f32, y: f32| o + vec2(x * ca - y * sa, x * sa + y * ca) + vec2(0.5, 0.0);
            let mut u: Vec<Pos2> = vec![rot(-2.6, -8.0), rot(-2.6, -1.0)];
            for k in 1..8 {
                let a = std::f32::consts::PI * k as f32 / 8.0;
                u.push(rot(-2.6 * a.cos(), -1.0 + 2.6 * a.sin()));
            }
            u.push(rot(2.6, -1.0));
            u.push(rot(2.6, -8.0));
            p.add(Shape::line(u, s));
            p.line_segment([rot(0.0, 1.6), rot(0.0, 8.5)], s);
        }
        Ctl::LowLatency => {
            p.circle_stroke(o, 7.0, s);
            l((0.0, 0.0), (0.0, -5.0));
            l((0.0, 0.0), (4.0, 2.0));
        }
        Ctl::CountIn => {
            // «1234» in prospettiva lineare a un punto di fuga a sinistra (come in Logic): le cifre
            // sono tracciati vettoriali; l'altezza cresce linearmente con x, h(x) = 0,3·(x − xv)
            // con il punto di fuga a xv = −10,7 pt dal bordo sinistro del pulsante, e tutte sono
            // centrate sulla stessa riga. Anche lo spessore del tratto segue la prospettiva.
            // Misure dal PNG (pulsante 33 pt): 1 in 5–7, 2 in 9–13, 3 in 14–20, 4 in 22–30;
            // altezze 5 / 7 / 9 / 11 pt.
            let left = o.x - 16.5;
            let h = |x: f32| 0.3 * (x - left + 10.7);
            // Cifre come polilinee in coordinate locali: a ∈ [0,1] in larghezza, v ∈ [−0,5; 0,5]
            // dall'alto in basso.
            let one: &[&[(f32, f32)]] = &[&[(0.0, -0.22), (0.75, -0.5), (0.75, 0.5)]];
            let two: &[&[(f32, f32)]] = &[&[(0.04, -0.3), (0.2, -0.46), (0.5, -0.5), (0.8, -0.45), (0.95, -0.27), (0.92, -0.07), (0.7, 0.13), (0.0, 0.5), (1.0, 0.5)]];
            let three: &[&[(f32, f32)]] = &[
                &[(0.03, -0.36), (0.25, -0.5), (0.65, -0.5), (0.92, -0.36), (0.93, -0.15), (0.7, -0.02), (0.35, -0.01)],
                &[(0.7, -0.02), (0.96, 0.12), (1.0, 0.3), (0.86, 0.46), (0.5, 0.5), (0.16, 0.46), (0.0, 0.33)],
            ];
            let four: &[&[(f32, f32)]] = &[&[(0.72, 0.5), (0.72, -0.5), (0.0, 0.24), (1.0, 0.24)]];
            let digits: [(&[&[(f32, f32)]], f32, f32); 4] = [(one, 5.0, 7.2), (two, 9.0, 13.2), (three, 14.0, 19.8), (four, 22.0, 30.0)];
            for (paths, x0, x1) in digits {
                for path in paths.iter() {
                    let pts: Vec<Pos2> = path.iter().map(|&(a, v)| {
                        let x = left + x0 + 0.5 + a * (x1 - x0 - 1.0);
                        pos2(x, o.y + v * (h(x) - 1.0))
                    }).collect();
                    for w in pts.windows(2) {
                        let xm = (w[0].x + w[1].x) / 2.0;
                        let sw = (0.14 * h(xm)).max(0.9);
                        p.line_segment([w[0], w[1]], Stroke::new(sw, col));
                        p.circle_filled(w[1], sw / 2.0, col);
                    }
                    if let Some(f) = pts.first() {
                        p.circle_filled(*f, (0.14 * h(f.x)).max(0.9) / 2.0, col);
                    }
                }
            }
        }
        Ctl::Metronome => {
            // PNG: piramide con la punta arrotondata, base a vassoio con due righe, pendolo che
            // scende da in alto a sinistra verso il centro.
            let pts = vec![o + vec2(-5.5, 2.5), o + vec2(-1.0, -7.5), o + vec2(1.0, -7.5), o + vec2(5.5, 2.5)];
            p.add(Shape::line(pts, s));
            p.rect_stroke(Rect::from_min_max(o + vec2(-8.0, 2.5), o + vec2(8.0, 7.5)), CornerRadius { nw: 0, ne: 0, sw: 3, se: 3 }, s, egui::StrokeKind::Middle);
            l((-6.5, -6.0), (1.5, 2.5));
        }
        Ctl::Sync => {
            // Due frecce in cerchio con un punto al centro.
            let arc = |a0: f32, a1: f32| {
                let pts: Vec<Pos2> = (0..=10).map(|i| {
                    let a = a0 + (a1 - a0) * i as f32 / 10.0;
                    o + vec2(a.cos() * 6.5, a.sin() * 6.5)
                }).collect();
                p.add(Shape::line(pts, s));
            };
            arc(0.3, 2.8);
            arc(3.4, 5.9);
            tri(&[(-7.5, -0.5), (-4.5, -0.5), (-6.0, 2.5)]);
            tri(&[(7.5, 0.5), (4.5, 0.5), (6.0, -2.5)]);
            p.circle_filled(o, 1.6, col);
        }
        Ctl::PunchInAtPlayhead | Ctl::PunchOutAtPlayhead => {
            let d = if c == Ctl::PunchInAtPlayhead { -1.0 } else { 1.0 };
            l((6.0 * d, -6.0), (6.0 * d, 6.0));
            l((6.0 * d, -6.0), (3.0 * d, -6.0));
            l((6.0 * d, 6.0), (3.0 * d, 6.0));
            p.circle_filled(o + vec2(-1.5 * d, 0.0), 3.0, red);
            l((-6.0 * d, -7.0), (-6.0 * d, 7.0));
        }
        Ctl::SoftwareMonitoring => {
            // Altoparlante.
            p.add(Shape::convex_polygon(vec![o + vec2(-7.0, -2.5), o + vec2(-4.0, -2.5), o + vec2(0.0, -6.0), o + vec2(0.0, 6.0), o + vec2(-4.0, 2.5), o + vec2(-7.0, 2.5)], col, Stroke::NONE));
            for r in [3.5f32, 6.5] {
                let pts: Vec<Pos2> = (0..=8).map(|i| {
                    let a = -0.8 + 1.6 * i as f32 / 8.0;
                    o + vec2(1.0 + a.cos() * r, a.sin() * r)
                }).collect();
                p.add(Shape::line(pts, s));
            }
        }
        Ctl::AutoInputMonitoring => {
            rr(-7.0, -6.0, 7.0, 6.0, 2);
            p.text(o + vec2(0.0, 0.5), egui::Align2::CENTER_CENTER, "A", egui::FontId::proportional(10.0), col);
        }
        Ctl::PreFaderMetering => {
            for (x, h) in [(-4.0f32, 9.0f32), (0.0, 5.0), (4.0, 11.0)] {
                p.rect_filled(Rect::from_min_max(o + vec2(x - 1.3, 6.0 - h), o + vec2(x + 1.3, 6.0)), 0.5, col);
            }
            l((-7.0, 7.0), (7.0, 7.0));
        }
        Ctl::LeftLocatorNum | Ctl::RightLocatorNum => {
            let d = if c == Ctl::LeftLocatorNum { -1.0 } else { 1.0 };
            tri(&[(6.0 * d, -6.0), (0.0, -6.0), (6.0 * d, 0.0)]);
            l((6.0 * d, -6.0), (6.0 * d, 6.0));
            p.text(o + vec2(-2.5 * d, 3.0), egui::Align2::CENTER_CENTER, "#", egui::FontId::proportional(9.0), col);
        }
        Ctl::MasterVolume => {}
    }
}

// ------------------------------------------------------------------ barra

fn on_view(app: &SonoraApp, c: Ctl) -> bool {
    match c {
        Ctl::Library => app.show_library,
        Ctl::Inspector => app.show_inspector,
        Ctl::QuickHelp => app.qh.on,
        Ctl::Toolbar => app.show_toolbar,
        Ctl::SmartControls => app.bottom == Some(BottomTab::Smart),
        Ctl::Mixer => app.bottom == Some(BottomTab::Mixer),
        Ctl::Editors => app.bottom.is_some_and(|b| !matches!(b, BottomTab::Mixer | BottomTab::Smart)),
        Ctl::LiveLoops => app.show_live_loops,
        Ctl::ListEditors => app.win.list_editors,
        Ctl::NotePads => app.win.note_pad,
        Ctl::LoopBrowser => app.show_browser && app.browser.tab == 2,
        Ctl::Browsers => app.show_browser && app.browser.tab != 2,
        _ => false,
    }
}

fn press(app: &mut SonoraApp, ctx: &egui::Context, c: Ctl) {
    use crate::keys::Action as A;
    let act = |app: &mut SonoraApp, a: A| app.run_action(ctx, a);
    match c {
        Ctl::Library => app.show_library = !app.show_library,
        Ctl::Inspector => app.show_inspector = !app.show_inspector,
        Ctl::QuickHelp => app.qh.on = !app.qh.on,
        Ctl::Toolbar => app.show_toolbar = !app.show_toolbar,
        Ctl::SmartControls => act(app, A::SmartControls),
        Ctl::Mixer => app.bottom = if app.bottom == Some(BottomTab::Mixer) { None } else { Some(BottomTab::Mixer) },
        Ctl::Editors => act(app, A::EditorToggle),
        Ctl::LiveLoops => app.show_live_loops = !app.show_live_loops,
        Ctl::ListEditors => act(app, A::ListEditors),
        Ctl::NotePads => act(app, A::NotePad),
        Ctl::LoopBrowser => act(app, A::LoopBrowser),
        Ctl::Browsers => act(app, A::Browser),
        Ctl::Rewind => app.nudge(-1),
        Ctl::Forward => app.nudge(1),
        Ctl::Stop => app.stop_pressed(),
        Ctl::Play => app.play_pressed(),
        Ctl::Pause => app.pause(),
        Ctl::Record => app.toggle_record(),
        Ctl::FreeTempo => app.free_tempo_record(),
        Ctl::Flashback => app.flashback_capture(),
        Ctl::GoToBeginning => app.seek(0),
        Ctl::GoToPosition => app.run_action_ext(ctx, A::GoToPosition),
        Ctl::GoToLeftLocator => app.seek(app.project.loop_start),
        Ctl::GoToRightLocator => app.seek(app.project.loop_end),
        Ctl::GoToSelectionStart => {
            if let Some(t) = app.selected_region_ids().iter().filter_map(|&r| app.region_ref(r).map(|g| g.start)).min() {
                app.seek(t);
            }
        }
        Ctl::PlayFromBeginning | Ctl::PlayFromWindowEdge | Ctl::PlayFromLeftLocator | Ctl::PlayFromRightLocator | Ctl::PlayFromSelection => {
            let t = match c {
                Ctl::PlayFromBeginning => Some(0),
                Ctl::PlayFromWindowEdge => Some(app.view_left_tick()),
                Ctl::PlayFromLeftLocator => Some(app.project.loop_start),
                Ctl::PlayFromRightLocator => Some(app.project.loop_end),
                _ => app.selected_region_ids().iter().filter_map(|&r| app.region_ref(r).map(|g| g.start)).min(),
            };
            if let Some(t) = t {
                if app.playing() {
                    app.audio.send(engine::Command::Stop);
                }
                app.seek(t);
                app.toggle_play();
            }
        }
        Ctl::Cycle => app.project.loop_enabled = !app.project.loop_enabled,
        Ctl::SkipCycle => app.project.skip_cycle = !app.project.skip_cycle,
        Ctl::MoveLocatorsBack | Ctl::MoveLocatorsForward => {
            let len = app.project.loop_end.saturating_sub(app.project.loop_start);
            if c == Ctl::MoveLocatorsForward {
                app.project.loop_start += len;
                app.project.loop_end += len;
            } else if app.project.loop_start >= len {
                app.project.loop_start -= len;
                app.project.loop_end -= len;
            }
        }
        Ctl::SetLeftLocator => {
            let p = app.position().max(0.0) as u64;
            app.project.loop_start = p.min(app.project.loop_end.saturating_sub(1));
        }
        Ctl::SetRightLocator => {
            let p = app.position().max(0.0) as u64;
            app.project.loop_end = p.max(app.project.loop_start + 1);
        }
        Ctl::Sync => app.project.settings.sync_on = !app.project.settings.sync_on,
        Ctl::PunchInAtPlayhead => {
            let p = app.position().max(0.0) as u64;
            app.project.punch_start = p;
            if app.project.punch_end <= p {
                app.project.punch_end = p + app.project.ticks_per_bar();
            }
        }
        Ctl::PunchOutAtPlayhead => {
            let p = app.position().max(0.0) as u64;
            app.project.punch_end = p.max(app.project.punch_start + 1);
        }
        Ctl::SoftwareMonitoring => app.project.settings.software_monitoring = !app.project.settings.software_monitoring,
        Ctl::AutoInputMonitoring => app.project.auto_monitor = !app.project.auto_monitor,
        Ctl::PreFaderMetering => app.project.settings.pre_fader_metering = !app.project.settings.pre_fader_metering,
        Ctl::LeftLocatorNum | Ctl::RightLocatorNum => {
            let right = c == Ctl::RightLocatorNum;
            let t = if right { app.project.loop_end } else { app.project.loop_start };
            let pos = app.project.format_position(t);
            app.win.locator_num = Some((right, pos.split_whitespace().collect::<Vec<_>>().join(" ")));
        }
        Ctl::Replace => app.project.replace = !app.project.replace,
        Ctl::Autopunch => app.toggle_autopunch(),
        Ctl::Solo => app.toggle_solo_mode(),
        // Solo con una traccia audio selezionata (manuale); chiuderlo è sempre possibile.
        Ctl::Tuner if app.show_tuner || app.tuner_available() => app.show_tuner = !app.show_tuner,
        Ctl::Tuner => {}
        Ctl::LowLatency => app.project.low_latency = !app.project.low_latency,
        Ctl::CountIn => app.project.count_in_on = !app.project.count_in_on,
        Ctl::Metronome => crate::recwin::toggle_metronome(app),
        Ctl::MasterVolume => {}
    }
}

fn lit_of(app: &SonoraApp, c: Ctl) -> Lit {
    match c {
        c if VIEW.contains(&c) => {
            if on_view(app, c) {
                Lit::View
            } else {
                Lit::Off
            }
        }
        Ctl::Play if app.playing() => Lit::View,
        Ctl::Record if app.recording() => Lit::Red,
        Ctl::Cycle if app.project.loop_enabled => Lit::Yellow,
        Ctl::SkipCycle if app.project.skip_cycle => Lit::Yellow,
        Ctl::Replace if app.project.replace => Lit::Red,
        Ctl::Autopunch if app.project.punch_enabled => Lit::Red,
        Ctl::Solo if app.solo_mode => Lit::Yellow,
        Ctl::Tuner if app.show_tuner => Lit::View,
        Ctl::LowLatency if app.project.low_latency => Lit::Yellow,
        Ctl::Sync if crate::syncui::sync_lit(app) => Lit::View,
        Ctl::SoftwareMonitoring if app.project.settings.software_monitoring => Lit::View,
        Ctl::AutoInputMonitoring if app.project.auto_monitor => Lit::View,
        Ctl::PreFaderMetering if app.project.settings.pre_fader_metering => Lit::View,
        Ctl::CountIn if app.project.count_in_on => Lit::Purple,
        Ctl::Metronome => {
            // Logic 13: spento = icona viola (#7b3ba6) senza capsula; acceso = capsula viola.
            if app.project.metronome {
                Lit::Purple
            } else {
                Lit::PurpleIcon
            }
        }
        _ => Lit::Off,
    }
}

fn context_menu(app: &mut SonoraApp, ui: &mut Ui, c: Ctl) {
    use crate::transportopts as o;
    match c {
        Ctl::Stop => o::stop_menu(app, ui),
        Ctl::Play => o::play_menu(app, ui),
        Ctl::Record => o::record_menu(app, ui),
        Ctl::Cycle => o::cycle_menu(app, ui),
        Ctl::Flashback => o::flashback_menu(app, ui),
        Ctl::Autopunch => o::autopunch_menu(app, ui),
        Ctl::Replace => crate::recwin::replace_menu(app, ui),
        Ctl::Metronome => crate::recwin::metronome_menu(app, ui),
        Ctl::CountIn => crate::recwin::count_in_button_menu(app, ui),
        Ctl::Solo => {
            if crate::theme::sel_label(ui, app.solo_lock, tx("Blocco assolo", "Solo Lock")).clicked() {
                app.solo_lock = !app.solo_lock;
            }
            o::common_items(app, ui);
        }
        Ctl::QuickHelp => crate::quickhelp::mode_menu(app, ui),
        Ctl::Sync => {
            crate::syncui::sync_button_menu(app, ui);
            o::common_items(app, ui);
        }
        _ => o::common_items(app, ui),
    }
}

fn tooltip(c: Ctl) -> String {
    let key = match c {
        Ctl::Library => " (B)",
        Ctl::Inspector => " (I)",
        Ctl::SmartControls => " (Y)",
        Ctl::Mixer => " (X)",
        Ctl::Editors => " (E)",
        Ctl::LiveLoops => "",
        Ctl::ListEditors => " (D)",
        Ctl::LoopBrowser => "",
        Ctl::Browsers => " (O)",
        Ctl::Play | Ctl::Stop => " (Spazio)",
        Ctl::Record => " (R)",
        Ctl::Flashback => " (⇧R)",
        Ctl::Cycle => " (C)",
        Ctl::Metronome => " (K)",
        Ctl::CountIn => " (⇧K)",
        _ => "",
    };
    format!("{}{}", c.label(), key)
}

fn one_at(app: &mut SonoraApp, ui: &mut Ui, rect: Rect, c: Ctl) {
    let enabled = match c {
        Ctl::Flashback => app.flashback_available(),
        Ctl::Tuner => app.show_tuner || app.tuner_available(),
        _ => true,
    };
    let r = bar_button_at(ui, rect, c, lit_of(app, c), enabled, &tooltip(c));
    if !c.qh().is_empty() {
        app.qh_item(&r, c.qh());
    }
    if r.clicked() {
        press(app, &ui.ctx().clone(), c);
    }
    r.context_menu(|ui| context_menu(app, ui, c));
    if c == Ctl::QuickHelp {
        app.qh.button_rect = Some(r.rect);
    }
}

/// Gruppo di pulsanti con il fondo arrotondato (#9e9e9e, raggio 5) a partire da `x`.
/// Restituisce il rettangolo del gruppo.
fn group_at(app: &mut SonoraApp, ui: &mut Ui, x: f32, y: f32, list: &[Ctl]) -> Rect {
    let ws = group_widths(list);
    let r = Rect::from_min_size(pos2(x, y), vec2(ws.iter().sum(), BTN_H));
    paint_pill(ui.painter(), r);
    let mut x = x;
    for (&c, w) in list.iter().zip(ws) {
        one_at(app, ui, Rect::from_min_size(pos2(x, y), vec2(w, BTN_H)), c);
        x += w;
    }
    r
}

/// Pillola di Logic 13: ombra #1d1d1d per 6 pt sotto, fondo #141414 e bordo #292929 di 1 pt.
pub fn paint_pill(p: &egui::Painter, r: Rect) {
    let cr = CornerRadius::same((r.height() / 2.0).round() as u8);
    p.rect_filled(r.translate(vec2(0.0, 5.0)).expand2(vec2(0.0, 0.5)), cr, PILL_SHADOW);
    p.rect_filled(r, cr, GROUP_BG);
    p.rect_stroke(r, cr, Stroke::new(1.0, PILL_RIM), egui::StrokeKind::Inside);
}

/// Disposizione della barra di controllo (coordinate dalla sinistra della finestra), come in
/// Logic (AX base_principale_1440x900_IT.json, finestra larga 1440):
/// gruppi di vista a 12 pt dal bordo e a 24 pt fra loro; LCD centrato nella finestra;
/// trasporto a 12 pt a sinistra dell'LCD, modalità a 12 pt a destra, Precount/metronomo a 24
/// pt dopo; pulsanti di destra allineati a 12 pt dal bordo destro; volume master (142×20)
/// centrato fra il gruppo Precount/metronomo e i pulsanti di destra.
#[derive(Debug, Clone, PartialEq)]
pub struct BarLayout {
    pub left: Option<f32>,
    pub mid: Option<f32>,
    pub transport: Option<f32>,
    pub lcd: f32,
    pub modes: Option<f32>,
    pub click: Option<f32>,
    pub master: Option<f32>,
    pub right: Option<f32>,
}
pub const MASTER_W: f32 = 142.0;
/// Misuratore di uscita di Logic 13: pillola 142×20 (bordo #141414, fondo #0a0a0a) a y 40.
pub const MASTER_H: f32 = 20.0;
/// Margini della 13 (PNG 2560x1396): pillola sinistra a 10 pt dal bordo, 20 pt fra le pillole,
/// trasporto a 18 pt prima dell'LCD, primo gruppo a 16 pt dopo, pillola destra a 10 pt dal bordo.
pub const EDGE: f32 = 10.0;
pub const GAP: f32 = 20.0;
pub const GAP_BEFORE_LCD: f32 = 18.0;
pub const GAP_AFTER_LCD: f32 = 16.0;

pub fn layout(width: f32, lcd_w: f32, left: &[Ctl], mid: &[Ctl], transport: &[Ctl], modes: &[Ctl], click: &[Ctl], master: bool, right: &[Ctl]) -> BarLayout {
    let mut lcd = ((width - lcd_w) / 2.0).round();
    let mut x = EDGE;
    let left_x = (!left.is_empty()).then(|| {
        let v = x;
        x += group_width(left) + GAP;
        v
    });
    let mid_x = (!mid.is_empty()).then_some(x);
    // Finestra stretta: se il trasporto toccherebbe i pulsanti di sinistra, il blocco centrale
    // (trasporto, LCD, modalità) si sposta a destra invece di sparire.
    let left_end = mid_x.map(|m| m + group_width(mid)).or(left_x.map(|v| v + group_width(left))).unwrap_or(0.0);
    let tw = if transport.is_empty() { 0.0 } else { group_width(transport) + GAP_BEFORE_LCD };
    if lcd - tw < left_end + GAP {
        lcd = left_end + GAP + tw;
    }
    let transport_x = (!transport.is_empty()).then(|| lcd - GAP_BEFORE_LCD - group_width(transport));
    let mut x = lcd + lcd_w + GAP_AFTER_LCD;
    let modes_x = (!modes.is_empty()).then(|| {
        let v = x;
        x += group_width(modes) + GAP;
        v
    });
    let click_x = (!click.is_empty()).then(|| {
        let v = x;
        x += group_width(click) + GAP;
        v
    });
    let right_x = (!right.is_empty()).then(|| width - EDGE - group_width(right));
    let right_edge = right_x.unwrap_or(width - EDGE);
    let master_x = master.then(|| ((x - GAP + right_edge) / 2.0 - MASTER_W / 2.0).round());
    BarLayout { left: left_x, mid: mid_x, transport: transport_x, lcd, modes: modes_x, click: click_x, master: master_x, right: right_x }
}

/// La barra di controllo.
pub fn bar(app: &mut SonoraApp, ui: &mut Ui) {
    let bg = ui.interact(ui.max_rect(), egui::Id::unique("controlbar_bg"), Sense::click());
    bg.context_menu(|ui| {
        if crate::theme::btn(ui, tx("Personalizza barra di controllo e schermo…", "Customize Control Bar and Display…")).clicked() {
            app.bar_prefs.open = true;
            ui.close();
        }
    });
    let prefs = app.bar_prefs.clone();
    // La barra di controllo è chiara anche nel tema scuro: i controlli generici
    // (menu a comparsa, campi, cursori) devono seguire, con testo scuro.
    {
        let st = ui.style_mut();
        st.visuals.widgets.inactive.weak_bg_fill = theme::CONTROL_BTN;
        st.visuals.widgets.inactive.bg_fill = theme::CONTROL_BTN;
        st.visuals.widgets.hovered.weak_bg_fill = theme::CONTROL_BTN_HOVER;
        st.visuals.widgets.hovered.bg_fill = theme::CONTROL_BTN_HOVER;
        st.visuals.widgets.active.weak_bg_fill = Color32::from_rgb(0xc4, 0xc4, 0xc4);
        st.visuals.widgets.active.bg_fill = Color32::from_rgb(0xc4, 0xc4, 0xc4);
        st.visuals.override_text_color = Some(theme::CONTROL_FG);
        st.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme::CONTROL_FG);
        st.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, theme::CONTROL_FG);
        st.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, theme::CONTROL_FG);
        st.visuals.widgets.active.fg_stroke = Stroke::new(1.0, theme::CONTROL_FG);
    }
    let shown = |list: &[Ctl]| -> Vec<Ctl> { list.iter().copied().filter(|c| prefs.has(*c)).collect() };
    let view = shown(VIEW);
    let left_view: Vec<Ctl> = view.iter().copied().filter(|c| matches!(c, Ctl::Library | Ctl::Inspector | Ctl::QuickHelp | Ctl::Toolbar)).collect();
    let mid_view: Vec<Ctl> = view.iter().copied().filter(|c| matches!(c, Ctl::Editors | Ctl::SmartControls | Ctl::Mixer)).collect();
    let right_view: Vec<Ctl> = view.iter().copied().filter(|c| matches!(c, Ctl::ListEditors | Ctl::NotePads | Ctl::Browsers)).collect();
    let mut transport = shown(TRANSPORT);
    let mut modes: Vec<Ctl> = shown(MODES).into_iter().filter(|c| !matches!(c, Ctl::CountIn | Ctl::Metronome)).collect();
    let mut click: Vec<Ctl> = shown(&[Ctl::CountIn, Ctl::Metronome]);
    let (mut left_view, mut mid_view, mut right_view) = (left_view, mid_view, right_view);
    let _ = &mut left_view;
    // Barra adattiva, come in Logic: se la finestra è stretta, gli elementi che non ci stanno
    // spariscono (invece di sovrapporsi), nell'ordine: volume master, modalità, pannelli a
    // destra, pulsanti di vista centrali, conteggio/metronomo, trasporto secondario.
    let mut show_master = prefs.has(Ctl::MasterVolume);
    let lcd_w = match app.lcd_mode {
        0 => crate::transport::LCD_BASE_W,
        1 => 120.0 + 126.0,
        2 | 3 => 260.0 + 126.0,
        6 => crate::transport::custom_lcd_width(&prefs.lcd) + if prefs.varispeed { 130.0 } else { 0.0 } + 126.0,
        _ => 200.0 + 126.0,
    };
    let full = ui.max_rect();
    let (x0, y0, width) = (full.left(), full.top(), full.width());
    // Barra adattiva, come in Logic: se la finestra è stretta, gli elementi che non ci stanno
    // spariscono (invece di sovrapporsi), nell'ordine: volume master, modalità, pannelli a
    // destra, pulsanti di vista centrali, conteggio/metronomo, trasporto secondario.
    let mut step = 0;
    let lay = loop {
        let l = layout(width, lcd_w, &left_view, &mid_view, &transport, &modes, &click, show_master, &right_view);
        let left_end = l.mid.map(|x| x + group_width(&mid_view)).or(l.left.map(|x| x + group_width(&left_view))).unwrap_or(0.0);
        let mid_start = l.transport.unwrap_or(l.lcd);
        let after = l.click.map(|x| x + group_width(&click)).or(l.modes.map(|x| x + group_width(&modes))).unwrap_or(l.lcd + lcd_w);
        let master_end = l.master.map(|x| x + MASTER_W + 12.0).unwrap_or(after);
        let right_start = l.right.unwrap_or(width);
        let fits = left_end + 12.0 <= mid_start && master_end.max(after + 12.0) <= right_start && l.master.is_none_or(|m| m >= after + 12.0);
        if fits || step >= 8 {
            break l;
        }
        match step {
            0 => show_master = false,
            1 => modes.clear(),
            2 => right_view.clear(),
            3 => mid_view.clear(),
            4 => click.clear(),
            5 => transport.retain(|c| matches!(c, Ctl::Stop | Ctl::Play | Ctl::Record)),
            6 => left_view.retain(|c| matches!(c, Ctl::Library | Ctl::Inspector)),
            _ => left_view.clear(),
        }
        step += 1;
    };
    // Pillole a y 32 della finestra (4 pt sotto il bordo della barra, che inizia a 28).
    let by = y0 + 4.0;
    // Separatore nero di 2 pt in fondo alla barra (PNG: righe 85 e 86).
    ui.painter().rect_filled(Rect::from_min_max(pos2(full.left(), full.bottom() - 2.0), full.max), 0.0, theme::SEPARATOR);
    if let Some(x) = lay.left {
        group_at(app, ui, x0 + x, by, &left_view);
    }
    if let Some(x) = lay.mid {
        group_at(app, ui, x0 + x, by, &mid_view);
    }
    if let Some(x) = lay.transport {
        let r = group_at(app, ui, x0 + x, by, &transport);
        app.qh_area(r, "transport");
    }
    // LCD a y 26…74 della finestra: in Logic sale di 2 pt nella barra del titolo; in Sonora quella
    // fascia è la barra dei menu, quindi i 2 pt in alto restano tagliati (contenuto alle stesse y).
    let lcd_rect = Rect::from_min_size(pos2(x0 + lay.lcd, y0 - 2.0), vec2(lcd_w, crate::transport::LCD_BASE_H));
    ui.scope_builder(egui::UiBuilder::new().max_rect(lcd_rect).layout(egui::Layout::left_to_right(egui::Align::Min)), |ui| {
        crate::transport::lcd(app, ui);
    });
    if let Some(x) = lay.modes {
        group_at(app, ui, x0 + x, by, &modes);
    }
    if let Some(x) = lay.click {
        group_at(app, ui, x0 + x, by, &click);
    }
    if let Some(x) = lay.master {
        let r = Rect::from_min_size(pos2(x0 + x, y0 + 12.0), vec2(MASTER_W, MASTER_H));
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| master(app, ui, prefs.master));
    }
    if let Some(x) = lay.right {
        group_at(app, ui, x0 + x, by, &right_view);
    }
    ui.allocate_rect(full, Sense::hover());
}

/// Nuovo valore dello slider Volume master: con Alt alla pressione (clic o trascinamento) 0 dB,
/// altrimenti la posizione del puntatore (`f` 0…1 lungo la guida, −60…+6 dB, passo 0,1 dB).
pub fn master_slider_db(cur: f32, pressed: bool, alt: bool, f: Option<f32>) -> f32 {
    if !pressed {
        return cur;
    }
    if alt {
        return 0.0;
    }
    match f {
        Some(f) => ((f.clamp(0.0, 1.0) * 66.0 - 60.0).clamp(-60.0, 6.0) * 10.0).round() / 10.0,
        None => cur,
    }
}

/// Volume master o misuratore d'uscita.
fn master(app: &mut SonoraApp, ui: &mut Ui, show: MasterShow) {
    match show {
        MasterShow::Volume => {
            // Volume master come in Logic: pillola scura 142×20 pt (#3a3a3a, PNG 1104…1246 ×
            // 44…64) senza cursore; il livello d'uscita scorre dentro. Si trascina in
            // orizzontale; Alt+clic riporta a 0 dB.
            let rect = ui.max_rect();
            let resp = ui.interact(rect, ui.scope_id().with("master_pill"), Sense::click_and_drag());
            let alt = ui.input(|i| i.modifiers.alt);
            let pressed = resp.clicked() || resp.drag_started() || resp.dragged();
            let f = resp.interact_pointer_pos().map(|p| ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0));
            let db = master_slider_db(app.project.master_volume_db, pressed, alt, f);
            if db != app.project.master_volume_db {
                app.project.master_volume_db = db;
            }
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(10), Color32::from_rgb(0x14, 0x14, 0x14));
            p.rect_filled(rect.shrink(1.0), CornerRadius::same(9), Color32::from_rgb(0x0a, 0x0a, 0x0a));
            let (l, r) = app.audio.shared.master_meter();
            let m = 20.0 * l.max(r).max(1e-6).log10();
            let frac = |db: f32| ((db + 60.0) / 66.0).clamp(0.0, 1.0);
            let w = frac(m) * (rect.width() - 8.0);
            if m > -59.9 && w > 0.5 {
                let col = if m > -0.1 { theme::METER_RED } else if m > -6.0 { theme::METER_YELLOW } else { theme::METER_GREEN };
                p.rect_filled(Rect::from_min_size(rect.min + vec2(4.0, 7.0), vec2(w, 6.0)), 2.0, col);
            }
            resp.on_hover_text(engine::tf!("Volume master: {:.1} dB · Alt+clic: 0 dB", "Master Volume: {:.1} dB · Option-click: 0 dB", app.project.master_volume_db));
        }
        MasterShow::Meter => {
            // Logic 13: pillola nera 142×20 (bordo #141414, fondo #0a0a0a) con le due righe del
            // livello dentro; senza segnale resta nera (PNG base).
            let (l, r) = app.audio.shared.master_meter();
            let pill = ui.max_rect();
            ui.painter().rect_filled(pill, CornerRadius::same(10), Color32::from_rgb(0x14, 0x14, 0x14));
            ui.painter().rect_filled(pill.shrink(1.0), CornerRadius::same(9), Color32::from_rgb(0x0a, 0x0a, 0x0a));
            let rect = Rect::from_center_size(pill.center(), vec2(MASTER_W - 16.0, 11.0));
            let p = ui.painter();
            for (k, v) in [l, r].into_iter().enumerate() {
                let y0 = rect.top() + k as f32 * 6.0;
                let row = Rect::from_min_size(pos2(rect.left(), y0), vec2(rect.width(), 5.0));
                p.rect_filled(row, 1.0, Color32::from_rgb(0x0a, 0x0a, 0x0a));
                let db = 20.0 * v.max(1e-6).log10();
                let w = ((db + 60.0) / 66.0).clamp(0.0, 1.0) * rect.width();
                let col = if db > -0.1 { theme::METER_RED } else if db > -6.0 { Color32::from_rgb(0xe8, 0xc5, 0x2a) } else { theme::METER_GREEN };
                p.rect_filled(Rect::from_min_size(row.min, vec2(w, 5.0)), 1.0, col);
            }
        }
    }
}

/// Dimensioni del popover «Personalizza barra di controllo» di Logic 13 (PNG
/// barra_di_controllo_personalizza_popover.png: 1510×645, quattro colonne a x 22/329/641/982 con i
/// divisori #373737 a 308/620/961 e a y 574, righe a passo 26 dalla prima a y 53).
pub const CUST_W: f32 = 1510.0;
pub const CUST_H: f32 = 645.0;
pub const CUST_COLS: [f32; 4] = [22.0, 329.0, 641.0, 982.0];
pub const CUST_ROW0: f32 = 53.0;
pub const CUST_ROW: f32 = 26.0;

/// Casella del popover: 15×15 blu #0882ff con il segno bianco se attiva, #373737 se spenta;
/// testo #e7e7e7 (#555555 se disattivata). Restituisce vero al clic.
fn cust_check(ui: &mut Ui, id: egui::Id, x: f32, y: f32, on: bool, enabled: bool, label: &str) -> bool {
    let font = egui::FontId::proportional(13.0);
    let tw = ui.painter().layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE).size().x;
    let hit = Rect::from_min_size(pos2(x, y - 9.0), vec2(22.0 + tw, 18.0));
    let r = ui.interact(hit, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let bx = Rect::from_min_size(pos2(x + 0.5, y - 7.5), vec2(15.0, 15.0));
    let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
    if on {
        p.rect_filled(bx, CornerRadius::same(4), dim(Color32::from_rgb(0x08, 0x82, 0xff)));
        theme::paint_check(p, bx.center() + vec2(0.0, 0.5), dim(Color32::WHITE));
    } else {
        p.rect_filled(bx, CornerRadius::same(4), Color32::from_rgb(0x37, 0x37, 0x37));
    }
    if !label.is_empty() {
        p.text(pos2(x + 22.0, y), egui::Align2::LEFT_CENTER, label, font, if enabled { Color32::from_rgb(0xe7, 0xe7, 0xe7) } else { Color32::from_rgb(0x55, 0x55, 0x55) });
    }
    enabled && r.clicked()
}

/// Pulsante di scelta del popover (#2f2f2f, raggio 5, frecce su/giù a destra).
fn cust_popup(ui: &mut Ui, id: egui::Id, r: Rect, text: &str) -> Response {
    let resp = ui.interact(r, id, Sense::click());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(5), Color32::from_rgb(0x2f, 0x2f, 0x2f));
    p.text(pos2(r.left() + 12.0, r.center().y), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(13.0), Color32::from_rgb(0xea, 0xea, 0xea));
    crate::widgets::paint_glyph(p, pos2(r.right() - 12.0, r.center().y), crate::widgets::Glyph::UpDown, Color32::from_rgb(0xea, 0xea, 0xea));
    resp
}

/// Pulsante in basso del popover (#2f2f2f, alto 23).
fn cust_button(ui: &mut Ui, id: egui::Id, x: f32, y: f32, w: f32, text: &str) -> bool {
    let r = Rect::from_min_size(pos2(x, y), vec2(w, 23.0));
    let resp = ui.interact(r, id, Sense::click());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(5), if resp.is_pointer_button_down_on() { Color32::from_rgb(0x45, 0x45, 0x45) } else { Color32::from_rgb(0x2f, 0x2f, 0x2f) });
    p.text(r.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(13.0), Color32::from_rgb(0xea, 0xea, 0xea));
    resp.clicked()
}

/// Riga del popover per gli elementi della barra (casella che aggiunge/toglie i controlli).
fn cust_items(ui: &mut Ui, p: &mut BarPrefs, x: f32, y: f32, ctls: &[Ctl], label: &str) {
    let on = ctls.iter().all(|c| p.has(*c));
    if cust_check(ui, ui.scope_id().with(("cust", ctls.first().copied())), x, y, on, true, label) {
        for &c in ctls {
            p.items.retain(|x| *x != c);
            if !on {
                p.items.push(c);
            }
        }
    }
}

/// Popover «Personalizza barra di controllo e schermo» di Logic 13: quattro colonne (Viste,
/// Controlli di riproduzione, Visualizzazione, Modalità e funzioni) e i pulsanti Applica default,
/// Salva come default e Ripristina. Si apre centrato sotto la barra di controllo (posizione
/// orizzontale **ipotesi**: il PNG è un ritaglio); Esc o un clic fuori lo chiude.
pub fn customize_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.bar_prefs.open {
        return;
    }
    if app.bar_prefs.revert.is_none() {
        app.bar_prefs.revert = Some(app.bar_prefs.items.clone());
    }
    let before = app.bar_prefs.clone();
    let screen = ctx.content_rect();
    let origin = pos2((screen.center().x - CUST_W / 2.0).round().max(screen.left()), screen.top() + crate::app::MENU_BAR_H + crate::app::CONTROL_BAR_H);
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let area = egui::Area::new(egui::Id::unique("cb_customize")).order(egui::Order::Foreground).fixed_pos(origin).show(ctx, |ui| {
        let full = Rect::from_min_size(origin, vec2(CUST_W, CUST_H));
        ui.allocate_rect(full, Sense::click());
        let pt = ui.painter().clone();
        pt.rect_filled(full, CornerRadius::same(12), theme::MENU_BG);
        pt.rect_stroke(full, CornerRadius::same(12), Stroke::new(1.0, Color32::from_rgb(0x24, 0x24, 0x24)), egui::StrokeKind::Inside);
        let sep = Stroke::new(1.0, Color32::from_rgb(0x37, 0x37, 0x37));
        for x in [308.0, 620.0, 961.0] {
            pt.line_segment([origin + vec2(x + 0.5, 0.0), origin + vec2(x + 0.5, 574.0)], sep);
        }
        pt.line_segment([origin + vec2(0.0, 574.5), origin + vec2(CUST_W, 574.5)], sep);
        let bold = egui::FontId::new(13.0, egui::FontFamily::Name("bold".into()));
        let titles = [tx("Viste", "Views"), tx("Controlli di riproduzione", "Transport"), tx("Visualizzazione", "Display"), tx("Modalità e funzioni", "Modes and Functions")];
        for (k, t) in titles.iter().enumerate() {
            pt.text(origin + vec2(CUST_COLS[k], 25.0), egui::Align2::LEFT_CENTER, *t, bold.clone(), Color32::from_rgb(0xe7, 0xe7, 0xe7));
        }
        let row = |n: usize| origin.y + CUST_ROW0 + n as f32 * CUST_ROW;
        let colx = |k: usize| origin.x + CUST_COLS[k] + 1.0;
        let p = &mut app.bar_prefs;
        // Viste: 7 righe, una vuota, 3 righe.
        let views: [(usize, Ctl); 10] = [(0, Ctl::Library), (1, Ctl::Inspector), (2, Ctl::QuickHelp), (3, Ctl::Toolbar), (4, Ctl::Editors), (5, Ctl::SmartControls), (6, Ctl::Mixer), (8, Ctl::ListEditors), (9, Ctl::NotePads), (10, Ctl::Browsers)];
        for (n, c) in views {
            cust_items(ui, p, colx(0), row(n), &[c], c.label());
        }
        // Controlli di riproduzione (20 voci, Indietro/Avanti come un'unica voce ciascuno).
        let tr: [(&str, Ctl); 20] = [
            (Ctl::GoToBeginning.label(), Ctl::GoToBeginning), (Ctl::GoToPosition.label(), Ctl::GoToPosition), (Ctl::GoToLeftLocator.label(), Ctl::GoToLeftLocator),
            (Ctl::GoToRightLocator.label(), Ctl::GoToRightLocator), (Ctl::GoToSelectionStart.label(), Ctl::GoToSelectionStart), (Ctl::PlayFromBeginning.label(), Ctl::PlayFromBeginning),
            (Ctl::PlayFromWindowEdge.label(), Ctl::PlayFromWindowEdge), (Ctl::PlayFromLeftLocator.label(), Ctl::PlayFromLeftLocator), (Ctl::PlayFromRightLocator.label(), Ctl::PlayFromRightLocator),
            (Ctl::PlayFromSelection.label(), Ctl::PlayFromSelection), (Ctl::Rewind.label(), Ctl::Rewind), (Ctl::Forward.label(), Ctl::Forward), (Ctl::Stop.label(), Ctl::Stop),
            (Ctl::Play.label(), Ctl::Play), (Ctl::Pause.label(), Ctl::Pause), (Ctl::Record.label(), Ctl::Record), (Ctl::FreeTempo.label(), Ctl::FreeTempo),
            (Ctl::Flashback.label(), Ctl::Flashback), (Ctl::SkipCycle.label(), Ctl::SkipCycle), (Ctl::Cycle.label(), Ctl::Cycle),
        ];
        for (n, (l, c)) in tr.iter().enumerate() {
            cust_items(ui, p, colx(1), row(n), &[*c], l);
        }
        // Visualizzazione: menu del tipo di LCD e gli elementi dell'LCD personalizzato
        // (attivi solo con «Personalizzato», come nel PNG).
        let modes = [tx("Battute e progetto", "Beats & Project"), tx("Battute e progetto (grande)", "Beats & Project (Large)"), tx("Battute e tempo", "Beats & Time"), tx("Battute e tempo (grande)", "Beats & Time (Large)"), tx("Battiti", "Beats"), tx("Tempo", "Time"), tx("Personalizzato", "Custom")];
        let pr = Rect::from_min_size(origin + vec2(641.0, 41.0), vec2(300.0, 24.0));
        let r = cust_popup(ui, ui.scope_id().with("cust_lcd"), pr, modes[(app.lcd_mode as usize).min(6)]);
        egui::Popup::menu(&r).show(|ui| {
            for (k, m) in modes.iter().enumerate() {
                crate::theme::sel_value(ui, &mut app.lcd_mode, k as u8, *m);
            }
        });
        let p = &mut app.bar_prefs;
        let en = app.lcd_mode == 6;
        let x2 = colx(2);
        let id = ui.scope_id();
        let l = &mut p.lcd;
        if cust_check(ui, id.with("lc0"), x2, row(1), l.positions, en, tx("Posizioni (tempo/battiti)", "Positions (Time/Beats)")) {
            l.positions = !l.positions;
        }
        if cust_check(ui, id.with("lc1"), x2, row(2), l.locators > 0, en, tx("Localizzatori o localizzatori del punch", "Locators or Punch Locators")) {
            l.locators = if l.locators > 0 { 0 } else { 1 };
        }
        for (k, (lab, v)) in [(tx("Sinistra / Destra", "Left / Right"), 1u8), (tx("Sinistra / Lunghezza", "Left / Length"), 2)].into_iter().enumerate() {
            let y = row(3 + k);
            let ren = en && l.locators > 0;
            let rr = ui.interact(Rect::from_min_size(pos2(x2 + 20.0, y - 9.0), vec2(160.0, 18.0)), id.with(("lcr", k)), if ren { Sense::click() } else { Sense::hover() });
            let sel = l.locators == v || (v == 1 && l.locators == 0);
            let c = pos2(x2 + 28.0, y);
            let pnt = ui.painter();
            pnt.circle_filled(c, 7.0, if sel { Color32::from_rgb(0x12, 0x46, 0x7f) } else { Color32::from_rgb(0x37, 0x37, 0x37) });
            if sel {
                pnt.circle_filled(c, 3.0, Color32::from_rgb(0x89, 0xa3, 0xbf));
            }
            pnt.text(pos2(x2 + 42.0, y), egui::Align2::LEFT_CENTER, lab, egui::FontId::proportional(13.0), if ren { Color32::from_rgb(0xe7, 0xe7, 0xe7) } else { Color32::from_rgb(0x55, 0x55, 0x55) });
            if ren && rr.clicked() {
                l.locators = v;
            }
        }
        if cust_check(ui, id.with("lc5"), x2, row(5), l.rate, en, tx("Frequenza campionamento/dimensione buffer", "Sample Rate/Buffer Size")) {
            l.rate = !l.rate;
        }
        if cust_check(ui, id.with("lc6"), x2, row(6), p.varispeed, en, tx("Cambio velocità e tono", "Varispeed")) {
            p.varispeed = !p.varispeed;
        }
        let l = &mut p.lcd;
        let rows: [(usize, &str, &mut bool); 5] = [
            (7, tx("Ritmo", "Tempo"), &mut l.tempo),
            (8, tx("Metro/divisione", "Time Signature/Division"), &mut l.signature),
            (9, tx("Armatura/fine progetto", "Key Signature/Project End"), &mut l.key),
            (10, tx("Attività MIDI (ingresso/uscita)", "MIDI Activity (In/Out)"), &mut l.midi),
            (11, tx("Indicatore prestazioni (CPU/HD)", "Load Meters (CPU/HD)"), &mut l.load),
        ];
        for (n, lab, v) in rows {
            if cust_check(ui, id.with(("lcx", n)), x2, row(n), *v, en, lab) {
                *v = !*v;
            }
        }
        // Modalità e funzioni.
        let mut n = 0usize;
        for (label, ctls) in modes_entries() {
            if ctls.is_empty() {
                n += 1;
                continue;
            }
            cust_items(ui, p, colx(3), row(n), &ctls, label);
            n += 1;
        }
        // Misuratore di uscita / Volume master (in basso, y 547).
        let y = origin.y + 547.0;
        let on = p.has(Ctl::MasterVolume);
        if cust_check(ui, id.with("cust_master"), colx(3), y, on, true, "") {
            if on {
                p.items.retain(|x| *x != Ctl::MasterVolume);
            } else {
                p.items.push(Ctl::MasterVolume);
            }
        }
        let ml = |m: MasterShow| match m {
            MasterShow::Volume => tx("Volume master", "Master Volume"),
            MasterShow::Meter => tx("Misuratore di uscita", "Output Meter"),
        };
        let mr = Rect::from_min_size(origin + vec2(1006.0, 535.0), vec2(482.0, 24.0));
        let r = cust_popup(ui, id.with("cust_mpop"), mr, ml(p.master));
        egui::Popup::menu(&r).show(|ui| {
            for m in [MasterShow::Meter, MasterShow::Volume] {
                crate::theme::sel_value(ui, &mut p.master, m, ml(m));
            }
        });
        if cust_button(ui, id.with("cust_apply"), origin.x + 22.0, origin.y + 595.0, 115.0, tx("Applica default", "Apply Defaults")) {
            p.apply_default();
        }
        if cust_button(ui, id.with("cust_save"), origin.x + 149.0, origin.y + 595.0, 140.0, tx("Salva come default", "Save As Defaults")) {
            p.save_default();
        }
        if cust_button(ui, id.with("cust_revert"), origin.x + 1406.0, origin.y + 595.0, 82.0, tx("Ripristina", "Revert")) {
            if let Some(r) = p.revert.clone() {
                p.items = r;
            }
        }
    });
    // Clic fuori dal popover (e fuori dai menu che apre): si chiude.
    if ctx.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer() && !egui::Popup::is_any_open(ctx) && ctx.input(|i| i.time) > 0.0 {
        let id = egui::Id::unique("cb_customize_opened");
        let opened_now = ctx.data(|d| d.get_temp::<bool>(id)).is_none();
        if !opened_now {
            close = true;
        }
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("cb_customize_opened"), true));
    if close {
        app.bar_prefs.open = false;
        app.bar_prefs.revert = None;
        ctx.data_mut(|d| d.remove::<bool>(egui::Id::unique("cb_customize_opened")));
    }
    if app.bar_prefs.items != before.items || app.bar_prefs.master != before.master || app.bar_prefs.lcd != before.lcd || app.bar_prefs.varispeed != before.varispeed {
        app.bar_prefs.save();
    }
}

#[cfg(test)]
mod tests_master {
    use super::*;

    /// Preferenze salvate da versioni precedenti (misuratore a due righe): tornano allo slider.
    #[test]
    fn preferenze_vecchie_tornano_al_volume_master() {
        // Preferenze di prima della 13: tutte passano al default della 13 (misuratore di uscita).
        for old in [r#"{"master":"Meter"}"#, r#"{"master":"Meter","master_v2":true}"#, r#"{"items":["Library","LiveLoops","Stop"],"master_v2":true,"master_v3":true}"#] {
            let mut p: BarPrefs = serde_json::from_str(old).unwrap();
            p.migrate();
            assert_eq!(p.master, MasterShow::Meter);
            assert!(p.master_v3 && p.ax13);
            assert_eq!(p.items, logic_default());
        }
        assert!(!logic_default().contains(&Ctl::LiveLoops));
        // Scelta fatta con la versione nuova: resta.
        let mut p: BarPrefs = serde_json::from_str(r#"{"master":"Volume","master_v2":true,"master_v3":true,"ax_v4":true,"ax13":true}"#).unwrap();
        p.migrate();
        assert_eq!(p.master, MasterShow::Volume);
    }
}

#[cfg(test)]
mod master_slider_tests {
    use super::master_slider_db as f;
    #[test]
    fn alt_clic_riporta_a_zero_db() {
        assert_eq!(f(-12.0, false, true, Some(0.2)), -12.0);
        assert_eq!(f(-12.0, true, true, Some(0.2)), 0.0);
        assert_eq!(f(-12.0, true, false, Some(0.0)), -60.0);
        assert_eq!(f(-12.0, true, false, Some(1.0)), 6.0);
        assert_eq!(f(-12.0, true, false, Some(60.0 / 66.0)), 0.0);
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    /// Posizioni della barra di Logic a 1440 pt (AX base_principale_1440x900_IT.json e PNG).
    #[test]
    /// Logic 13 (AX barra_di_controllo_2560x1396_IT.json e PNG): pillole 10…170, 190…310,
    /// trasporto 929…1129, LCD 1148…1412, Precount/metronomo 1428…1508, misuratore 1899…2041,
    /// destra 2430…2550.
    fn barra_come_logic_13_a_2560() {
        let items = logic_default();
        let pick = |l: &[Ctl]| -> Vec<Ctl> { l.iter().copied().filter(|c| items.contains(c)).collect() };
        let left = pick(&[Ctl::Library, Ctl::Inspector, Ctl::QuickHelp, Ctl::Toolbar]);
        let mid = pick(&[Ctl::Editors, Ctl::SmartControls, Ctl::Mixer]);
        let right = pick(&[Ctl::ListEditors, Ctl::NotePads, Ctl::Browsers]);
        let transport = pick(TRANSPORT);
        let modes: Vec<Ctl> = pick(MODES).into_iter().filter(|c| !matches!(c, Ctl::CountIn | Ctl::Metronome)).collect();
        let click = pick(&[Ctl::CountIn, Ctl::Metronome]);
        assert_eq!(transport, vec![Ctl::Stop, Ctl::Play, Ctl::Record, Ctl::Flashback, Ctl::Cycle]);
        assert!(modes.is_empty());
        assert_eq!(BarPrefs::default().master, MasterShow::Meter);
        let l = layout(2560.0, 264.0, &left, &mid, &transport, &modes, &click, true, &right);
        assert_eq!(l.left, Some(10.0));
        assert_eq!(group_width(&left), 160.0);
        assert_eq!(l.mid, Some(190.0));
        assert_eq!(group_width(&mid), 120.0);
        assert_eq!(l.transport, Some(930.0));
        assert_eq!(group_width(&transport), 200.0);
        assert_eq!(l.lcd, 1148.0);
        assert_eq!(l.click, Some(1428.0));
        assert_eq!(group_width(&click), 80.0);
        assert_eq!(l.right, Some(2430.0));
        assert_eq!(l.master, Some(1898.0));
        // Gli elementi a destra seguono la larghezza della finestra; LCD sempre centrato.
        let n = layout(1800.0, 264.0, &left, &mid, &transport, &modes, &click, true, &right);
        assert_eq!(n.right, Some(1800.0 - 10.0 - 120.0));
        assert_eq!(n.lcd, 768.0);
        assert_eq!(n.master, Some((((768.0 + 264.0 + 16.0 + 80.0) + 1670.0) / 2.0 - 71.0f32).round()));
        // Etichette della 13.
        assert_eq!(Ctl::Library.label(), "Browser");
        assert_eq!(Ctl::Browsers.label(), "File di progetto");
        assert!(!VIEW.contains(&Ctl::LoopBrowser) && !VIEW.contains(&Ctl::LiveLoops));
    }

    /// Preferenze salvate prima della 13: passano al default della 13 con il misuratore.
    #[test]
    fn migrazione_alla_barra_della_13() {
        let mut p = BarPrefs { items: vec![Ctl::Library, Ctl::LoopBrowser, Ctl::Replace], master: MasterShow::Volume, ax13: false, user_default: Some(vec![Ctl::LiveLoops, Ctl::Stop]), ..BarPrefs::default() };
        p.migrate();
        assert_eq!(p.items, logic_default());
        assert_eq!(p.master, MasterShow::Meter);
        assert_eq!(p.user_default, Some(vec![Ctl::Stop]));
    }
}
