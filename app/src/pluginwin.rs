//! Finestre dei plug-in come in Logic Pro.
//!
//! Una sola finestra alla volta (B-062): aprendo un altro plug-in la finestra precedente
//! si chiude e la nuova usa la stessa finestra di sistema, quindi la stessa posizione.
//! L'intestazione ha due righe:
//! - On/Off, menu preset, Catena laterale, icona che nasconde l'intestazione;
//! - ‹ ›, Confronta, Copia, Incolla, Annulla, Ripristina, menu Vista e Link.
//!
//! Ogni controllo ha un effetto reale: niente pulsanti finti.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Color32, RichText, Sense, Stroke, vec2};
use engine::chaneq::ChannelEq;
use engine::audiofx::AudioFx;
use engine::lang::tx;

/// Finestra di plug-in aperta. In Logic ce n'è una sola alla volta.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PluginWin {
    /// Channel EQ del canale (`ctlsurf::MASTER` per lo Stereo Out).
    Eq(u64),
    /// Effetti di Sonora nello slot.
    Fx(u64, u8),
    /// Strumento interno (Synth Sonora, Drum machine Sonora).
    Inst(u64),
    /// Plug-in esterno (VST3, VST2, CLAP), per `uid`.
    Ext(u64),
}

/// Vista della finestra: Editor (interfaccia del plug-in) o Controlli (elenco parametri).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Editor,
    Controls,
}

/// Storia di un parametro della finestra: annulla/ripristina e Confronta.
///
/// `snapshot` è l'impostazione com'era all'apertura della finestra (quella che Logic
/// richiama con Confronta), `last` l'ultimo stato visto per accumulare le modifiche.
pub struct Hist<T> {
    pub key: PluginWin,
    pub last: T,
    pub undo: Vec<T>,
    pub redo: Vec<T>,
    pub snapshot: T,
    /// Stato della modifica mentre si tiene premuto Confronta.
    pub saved: Option<T>,
    pub comparing: bool,
}

impl<T: Clone + PartialEq> Hist<T> {
    pub fn new(key: PluginWin, v: T) -> Self {
        Hist { key, last: v.clone(), undo: Vec::new(), redo: Vec::new(), snapshot: v, saved: None, comparing: false }
    }

    /// Registra la modifica fatta nel frame precedente (la spinge nell'elenco Annulla).
    pub fn track(&mut self, key: PluginWin, cur: &T) {
        if key != self.key {
            *self = Hist::new(key, cur.clone());
            return;
        }
        if *cur != self.last {
            self.undo.push(self.last.clone());
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.last = cur.clone();
            self.comparing = false;
            self.saved = None;
        }
    }

    pub fn dirty(&self) -> bool {
        self.last != self.snapshot
    }

    pub fn undo(&mut self, cur: &mut T) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(cur.clone());
            *cur = prev.clone();
            self.last = prev;
            self.comparing = false;
            self.saved = None;
        }
    }

    pub fn redo(&mut self, cur: &mut T) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(cur.clone());
            *cur = next.clone();
            self.last = next;
        }
    }

    /// Confronta: passa all'impostazione salvata e, al clic successivo, torna alla modifica.
    pub fn compare(&mut self, cur: &mut T) {
        if self.comparing {
            if let Some(s) = self.saved.take() {
                *cur = s;
            }
            self.comparing = false;
        } else {
            self.saved = Some(cur.clone());
            *cur = self.snapshot.clone();
            self.comparing = true;
        }
        self.last = cur.clone();
    }

    /// Sostituisce l'impostazione (Incolla, Inizializza, Ripristina default).
    pub fn replace(&mut self, v: T, cur: &mut T) {
        self.undo.push(cur.clone());
        self.redo.clear();
        *cur = v.clone();
        self.last = v;
        self.comparing = false;
        self.saved = None;
    }
}

/// Azioni del menu preset e delle frecce ‹ ›.
#[derive(Clone, PartialEq, Debug)]
pub enum PresetAct {
    Next,
    Prev,
    Load,
    Save,
    SaveAs,
    SaveCopyAs,
    SaveDefault,
    RestoreDefault,
    Delete,
    Pick(String),
}

/// Stato disegnato dall'intestazione.
pub struct HeaderState {
    /// On/Off del plug-in; `None` per gli strumenti interni (non hanno bypass).
    pub on: Option<bool>,
    /// Nome mostrato nel menu preset.
    pub preset: String,
    /// Il menu preset è utilizzabile (i plug-in esterni salvano lo stato solo nel progetto).
    pub preset_enabled: bool,
    /// Il preset corrente è un file dell'utente (Salva ed Elimina attivi).
    pub preset_named: bool,
    /// Preset dell'utente salvati per questo plug-in.
    pub presets: Vec<String>,
    /// Catena laterale corrente (solo per i plug-in che ce l'hanno).
    pub side_chain: Option<String>,
    /// Voci del menu Catena laterale (la prima è «Interno»).
    pub side_chain_opts: Vec<String>,
    pub dirty: bool,
    pub comparing: bool,
    pub can_compare: bool,
    pub can_copy: bool,
    pub can_paste: bool,
    pub can_undo: bool,
    /// «Includi passaggi di annullamento dei plugin nella cronologia degli annullamenti del progetto».
    pub undo_in_project: bool,
    /// Menu Vista ▸ Articolazione: `None` per i plug-in che non sono strumenti.
    pub articulation: Option<bool>,
    pub can_redo: bool,
    pub link: bool,
    /// Menu Vista; `None` se il plug-in ha una sola vista.
    pub view: Option<View>,
    /// Zoom dell'editor in percento (50–200).
    pub zoom: u16,
    /// Intestazione nascosta (icona in alto a destra).
    pub hidden: bool,
}

impl HeaderState {
    pub fn new() -> Self {
        HeaderState {
            on: None,
            preset: String::new(),
            preset_enabled: false,
            preset_named: false,
            presets: Vec::new(),
            side_chain: None,
            side_chain_opts: Vec::new(),
            dirty: false,
            comparing: false,
            can_compare: false,
            can_copy: false,
            can_paste: false,
            can_undo: false,
            undo_in_project: false,
            articulation: None,
            can_redo: false,
            link: false,
            view: None,
            zoom: 100,
            hidden: false,
        }
    }
}

/// Azioni richieste dall'utente nell'intestazione.
#[derive(Default)]
pub struct HeaderActions {
    pub on: Option<bool>,
    /// Nasconde o mostra l'intestazione.
    pub hide: bool,
    pub compare: bool,
    pub copy: bool,
    pub paste: bool,
    pub undo: bool,
    /// Cambia «Includi passaggi di annullamento dei plugin…».
    /// Vista ▸ Articolazione (mostra o nasconde la riga del Set di articolazioni).
    pub articulation: bool,
    pub undo_in_project: bool,
    pub redo: bool,
    pub reset: bool,
    pub preset: Option<PresetAct>,
    pub view: Option<View>,
    pub zoom: Option<u16>,
    pub link: bool,
    /// Voce scelta nel menu Catena laterale (indice in `side_chain_opts`).
    pub side_chain: Option<usize>,
}

const BAR: Color32 = Color32::from_rgb(0x2b, 0x2b, 0x2d);
const BTN: Color32 = Color32::from_rgb(0x4a, 0x4a, 0x4d);
const BTN_OFF: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3c);
const BTN_ON: Color32 = Color32::from_rgb(0x8a, 0x5a, 0xd0);
const POWER: Color32 = Color32::from_rgb(0x2f, 0x7c, 0xd6);
const COMPARE: Color32 = Color32::from_rgb(0x2f, 0x7c, 0xd6);
pub const ZOOMS: [u16; 7] = [50, 75, 100, 125, 150, 175, 200];

/// Pulsante dell'intestazione: testo 10 pt, raggio 4, grigio più scuro se disattivato.
fn small_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    let fill = if enabled { BTN } else { BTN_OFF };
    let color = if enabled { Color32::from_gray(0xe6) } else { Color32::from_gray(0x80) };
    ui.add_enabled(enabled, crate::theme::btnw(ui, RichText::new(text).size(10.0).color(color)).fill(fill).corner_radius(4.0).min_size(vec2(0.0, 17.0))).clicked()
}

/// Icona a catena del pulsante Link, disegnata col painter.
fn link_button(ui: &mut egui::Ui, on: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(24.0, 17.0), Sense::click());
    let fill = if on { BTN_ON } else if r.hovered() { BTN.gamma_multiply(1.2) } else { BTN };
    let p = ui.painter();
    p.rect_filled(rect, 4.0, fill);
    let c = rect.center();
    let st = Stroke::new(1.3, Color32::from_gray(0xe6));
    let a = egui::Rect::from_center_size(c + vec2(-3.0, 0.0), vec2(8.0, 5.0));
    let b = egui::Rect::from_center_size(c + vec2(3.0, 0.0), vec2(8.0, 5.0));
    p.rect_stroke(a, 2.5, st, egui::StrokeKind::Middle);
    p.rect_stroke(b, 2.5, st, egui::StrokeKind::Middle);
    r
}

/// Voci del menu preset (Impostazione), come in Logic.
fn preset_menu(ui: &mut egui::Ui, st: &HeaderState, a: &mut HeaderActions) {
    ui.label(RichText::new(tx("Impostazione", "Setting")).size(10.0).color(theme::TEXT_DIM));
    let mut item = |ui: &mut egui::Ui, on: bool, label: &str| -> bool {
        let c = ui.add_enabled(on, crate::theme::btnw(ui, label)).clicked();
        if c {
            ui.close();
        }
        c
    };
    if item(ui, st.can_undo, tx("Annulla", "Undo")) {
        a.undo = true;
    }
    if item(ui, st.can_redo, tx("Ripristina", "Redo")) {
        a.redo = true;
    }
    let mut on = st.undo_in_project;
    if crate::theme::check_box(ui, &mut on, tx("Includi passaggi di annullamento dei plugin nella cronologia degli annullamenti del progetto", "Include Plug-in Undo Steps in Project Undo History")).clicked() {
        a.undo_in_project = true;
        ui.close();
    }
    ui.separator();
    let many = st.presets.len() > 1 || (!st.presets.is_empty() && !st.preset_named);
    if item(ui, many, tx("Successivo", "Next")) {
        a.preset = Some(PresetAct::Next);
    }
    if item(ui, many, tx("Precedente", "Previous")) {
        a.preset = Some(PresetAct::Prev);
    }
    ui.separator();
    if item(ui, st.can_copy, tx("Copia", "Copy")) {
        a.copy = true;
    }
    if item(ui, st.can_paste, tx("Incolla", "Paste")) {
        a.paste = true;
    }
    ui.separator();
    if item(ui, true, tx("Carica…", "Load…")) {
        a.preset = Some(PresetAct::Load);
    }
    if item(ui, true, tx("Salva", "Save")) {
        a.preset = Some(PresetAct::Save);
    }
    if item(ui, true, tx("Salva come…", "Save As…")) {
        a.preset = Some(PresetAct::SaveAs);
    }
    if item(ui, true, tx("Salva una copia come…", "Save a Copy As…")) {
        a.preset = Some(PresetAct::SaveCopyAs);
    }
    if item(ui, true, tx("Salva come default", "Save As Default")) {
        a.preset = Some(PresetAct::SaveDefault);
    }
    if item(ui, true, tx("Ripristina default", "Recall Default")) {
        a.preset = Some(PresetAct::RestoreDefault);
    }
    if item(ui, true, tx("Inizializza impostazione", "Initialize Setting")) {
        a.reset = true;
    }
    if item(ui, st.preset_named, tx("Elimina", "Delete")) {
        a.preset = Some(PresetAct::Delete);
    }
    if !st.presets.is_empty() {
        ui.separator();
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for n in &st.presets {
                if crate::theme::sel_label(ui, st.preset_named && *n == st.preset, n).clicked() {
                    a.preset = Some(PresetAct::Pick(n.clone()));
                    ui.close();
                }
            }
        });
    }
}

/// Intestazione comune delle finestre plug-in (s4_007, s4_022): pulsante On/Off grande a
/// sinistra e due righe di controlli. Con l'intestazione nascosta resta solo l'icona che la
/// riapre.
pub fn header(ui: &mut egui::Ui, st: &mut HeaderState) -> HeaderActions {
    let mut a = HeaderActions::default();
    if st.hidden {
        egui::Frame::new().fill(BAR).inner_margin(egui::Margin::symmetric(4, 1)).show(ui, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(crate::theme::btnw(ui, RichText::new("▾").size(9.0)).fill(BTN).corner_radius(3.0)).on_hover_text(tx("Mostra intestazione", "Show header")).clicked() {
                    a.hide = true;
                }
            });
        });
        return a;
    }
    egui::Frame::new().fill(BAR).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
        // Finestra stretta: l'intestazione si compatta (restano ‹ ›, Confronta, Vista, Link).
        let narrow = ui.available_width() < 430.0;
        ui.horizontal(|ui| {
            // Pulsante On/Off (bypass): cerchio blu con il simbolo di accensione.
            let (rect, r) = ui.allocate_exact_size(vec2(30.0, 38.0), Sense::click());
            let c = rect.center();
            let enabled = st.on.is_some();
            let on = st.on.unwrap_or(true);
            let fill = if !enabled { Color32::from_gray(0x55) } else if on { POWER } else { Color32::from_gray(0x48) };
            let p = ui.painter();
            p.circle_filled(c, 13.0, if r.hovered() && enabled { fill.gamma_multiply(1.15) } else { fill });
            let ink = if on { Color32::WHITE } else { Color32::from_gray(0xa0) };
            p.circle_stroke(c, 5.5, Stroke::new(1.5, ink));
            p.line_segment([c + vec2(0.0, -8.0), c + vec2(0.0, -2.0)], Stroke::new(3.2, fill));
            p.line_segment([c + vec2(0.0, -8.0), c + vec2(0.0, -2.5)], Stroke::new(1.5, ink));
            if enabled {
                if r.clicked() {
                    a.on = Some(!on);
                }
                r.on_hover_text(tx("Ignora (On/Off)", "Bypass (On/Off)"));
            }
            ui.vertical(|ui| {
                // Riga 1: menu preset · catena laterale · nascondi intestazione.
                ui.horizontal(|ui| {
                    let w = if narrow { (ui.available_width() - 30.0).max(80.0) } else { 250.0 };
                    let color = if st.preset_enabled { Color32::from_gray(0xe6) } else { Color32::from_gray(0x80) };
                    let resp = ui.add_enabled(
                        st.preset_enabled,
                        crate::theme::btnw(ui, RichText::new(format!("{}  ▾", st.preset)).size(10.5).color(color)).fill(BTN_OFF).corner_radius(4.0).min_size(vec2(w, 17.0)),
                    );
                    egui::Popup::menu(&resp).show(|ui| preset_menu(ui, st, &mut a));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(crate::theme::btnw(ui, RichText::new("▴").size(9.0)).fill(BTN).corner_radius(3.0)).on_hover_text(tx("Nascondi intestazione", "Hide header")).clicked() {
                            a.hide = true;
                        }
                        if let (Some(sc), false) = (st.side_chain.clone(), narrow) {
                            // Menu Catena laterale: Interno o una traccia come chiave.
                            let r = ui.add(crate::theme::btnw(ui, RichText::new(format!("{sc}  ▾")).size(10.0)).fill(BTN_OFF).corner_radius(4.0).min_size(vec2(90.0, 17.0)));
                            egui::Popup::menu(&r).show(|ui| {
                                for (k, o) in st.side_chain_opts.iter().enumerate() {
                                    if crate::theme::sel_label(ui, *o == sc, o).clicked() {
                                        a.side_chain = Some(k);
                                    }
                                }
                            });
                            ui.label(RichText::new(tx("Catena laterale:", "Side Chain:")).size(10.0).color(theme::TEXT_DIM));
                        }
                    });
                });
                // Riga 2: ‹ › · Confronta · Copia · Incolla · Annulla · Ripristina · Vista · Link.
                ui.horizontal(|ui| {
                    let many = st.preset_enabled && (st.presets.len() > 1 || (!st.presets.is_empty() && !st.preset_named));
                    ui.spacing_mut().item_spacing.x = 1.0;
                    if small_button(ui, "‹", many) {
                        a.preset = Some(PresetAct::Prev);
                    }
                    if small_button(ui, "›", many) {
                        a.preset = Some(PresetAct::Next);
                    }
                    ui.add_space(6.0);
                    // Confronta: blu dopo la prima modifica (B-061).
                    let blue = st.dirty && !st.comparing;
                    let active = st.can_compare && (st.dirty || st.comparing);
                    let fill = if blue { COMPARE } else if active { BTN } else { BTN_OFF };
                    let color = if active { Color32::WHITE } else { Color32::from_gray(0x80) };
                    if ui.add_enabled(active, crate::theme::btnw(ui, RichText::new(tx("Confronta", "Compare")).size(10.0).color(color)).fill(fill).corner_radius(4.0).min_size(vec2(0.0, 17.0))).clicked() {
                        a.compare = true;
                    }
                    if !narrow {
                        ui.add_space(6.0);
                        if small_button(ui, tx("Copia", "Copy"), st.can_copy) {
                            a.copy = true;
                        }
                        if small_button(ui, tx("Incolla", "Paste"), st.can_paste) {
                            a.paste = true;
                        }
                        ui.add_space(6.0);
                        if small_button(ui, tx("Annulla", "Undo"), st.can_undo) {
                            a.undo = true;
                        }
                        if small_button(ui, tx("Ripristina", "Redo"), st.can_redo) {
                            a.redo = true;
                        }
                    }
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if link_button(ui, st.link).on_hover_text(tx("Link: il contenuto cambia nella stessa finestra", "Link: content changes in the same window")).clicked() {
                            a.link = true;
                        }
                        if st.view.is_some() || st.articulation.is_some() {
                            let view = st.view.unwrap_or(View::Editor);
                            // In vista Editor il menu mostra lo zoom, in vista Controlli «Controlli».
                            let text = if view == View::Controls { tx("Controlli", "Controls").to_string() } else { format!("{}%", st.zoom) };
                            let resp = ui.add(crate::theme::btnw(ui, RichText::new(format!("{text}  ▾")).size(10.0)).fill(BTN_OFF).corner_radius(4.0).min_size(vec2(58.0, 17.0)));
                            egui::Popup::menu(&resp).show(|ui| {
                                if st.view.is_some() {
                                    if crate::theme::sel_label(ui, view == View::Controls, tx("Controlli", "Controls")).clicked() {
                                        a.view = Some(View::Controls);
                                        ui.close();
                                    }
                                    if crate::theme::sel_label(ui, view == View::Editor, tx("Editor", "Editor")).clicked() {
                                        a.view = Some(View::Editor);
                                        ui.close();
                                    }
                                }
                                if let Some(on) = st.articulation {
                                    ui.separator();
                                    if crate::theme::sel_label(ui, on, tx("Articolazione", "Articulation")).clicked() {
                                        a.articulation = true;
                                        ui.close();
                                    }
                                }
                                if view == View::Editor {
                                    ui.separator();
                                    for z in ZOOMS {
                                        if crate::theme::sel_label(ui, st.zoom == z, format!("{z}%")).clicked() {
                                            a.zoom = Some(z);
                                            ui.close();
                                        }
                                    }
                                }
                            });
                            if !narrow {
                                ui.label(RichText::new(tx("Vista:", "View:")).size(10.0).color(theme::TEXT_DIM));
                            }
                        }
                    });
                });
            });
        });
    });
    a
}

/// Scala testo e controlli del contenuto (menu Vista ▸ 50–200 %).
pub fn scale_body(ui: &mut egui::Ui, zoom: u16) {
    if zoom == 100 {
        return;
    }
    let z = zoom as f32 / 100.0;
    let s = ui.style_mut();
    for f in s.text_styles.values_mut() {
        f.size *= z;
    }
    s.spacing.item_spacing *= z;
    s.spacing.interact_size *= z;
    s.spacing.slider_width *= z;
    s.spacing.icon_width *= z;
    s.spacing.combo_width *= z;
    s.spacing.button_padding *= z;
}

// ------------------------------------------------------------------ preset su file

/// Cartella dei preset dell'utente di un plug-in (nella libreria di Sonora).
pub fn preset_dir(app: &SonoraApp, plugin: &str) -> std::path::PathBuf {
    let safe: String = plugin.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
    app.prefs.library_path.clone().unwrap_or_else(crate::prefs::default_library).join("Plug-In Settings").join(safe.trim())
}

const DEFAULT_FILE: &str = "#default.json";

/// Nomi dei preset salvati in una cartella (senza il default), in ordine alfabetico.
pub fn list_presets(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") || p.file_name().and_then(|x| x.to_str()) == Some(DEFAULT_FILE) {
                return None;
            }
            p.file_stem().map(|s| s.to_string_lossy().into_owned())
        })
        .collect();
    v.sort_by_key(|s| s.to_lowercase());
    v
}

pub fn load_preset<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Option<T> {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok())
}

pub fn save_preset<T: serde::Serialize>(path: &std::path::Path, v: &T) -> bool {
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    serde_json::to_string_pretty(v).ok().is_some_and(|s| std::fs::write(path, s).is_ok())
}

/// Impostazione di default dell'utente per un plug-in («Salva come default»), se esiste.
pub fn user_default<T: serde::de::DeserializeOwned>(app: &SonoraApp, plugin: &str) -> Option<T> {
    load_preset(&preset_dir(app, plugin).join(DEFAULT_FILE))
}

/// Applica le azioni dell'intestazione a un'impostazione. `same` dice se un preset letto da
/// file è dello stesso tipo di plug-in. Restituisce un messaggio per la barra di stato.
pub fn apply_actions<T: Clone + PartialEq + serde::Serialize + serde::de::DeserializeOwned>(
    a: &HeaderActions,
    hist: &mut Hist<T>,
    cur: &mut T,
    clip: &mut Option<T>,
    name: &mut Option<String>,
    dir: &std::path::Path,
    factory: T,
    same: impl Fn(&T, &T) -> bool,
) -> Option<String> {
    if a.compare {
        hist.compare(cur);
    }
    if a.copy {
        *clip = Some(cur.clone());
    }
    if a.paste {
        if let Some(c) = clip.clone() {
            if same(&c, cur) {
                hist.replace(c, cur);
            }
        }
    }
    if a.undo {
        hist.undo(cur);
    }
    if a.redo {
        hist.redo(cur);
    }
    if a.reset {
        hist.replace(factory.clone(), cur);
        *name = None;
    }
    let Some(act) = &a.preset else { return None };
    // Carica un preset per nome: diventa anche l'impostazione salvata di Confronta.
    let mut recall = |n: &str, hist: &mut Hist<T>, cur: &mut T, name: &mut Option<String>| -> bool {
        match load_preset::<T>(&dir.join(format!("{n}.json"))) {
            Some(v) if same(&v, cur) => {
                hist.replace(v.clone(), cur);
                hist.snapshot = v;
                *name = Some(n.to_string());
                true
            }
            _ => false,
        }
    };
    let bad = || Some(tx("Impostazione non valida per questo plugin", "Setting not valid for this plug-in").to_string());
    match act {
        PresetAct::Next | PresetAct::Prev => {
            let list = list_presets(dir);
            if list.is_empty() {
                return None;
            }
            let i = name.as_ref().and_then(|n| list.iter().position(|x| x == n));
            let k = match (i, act) {
                (Some(i), PresetAct::Next) => (i + 1) % list.len(),
                (Some(i), _) => (i + list.len() - 1) % list.len(),
                (None, PresetAct::Next) => 0,
                (None, _) => list.len() - 1,
            };
            if !recall(&list[k], hist, cur, name) {
                return bad();
            }
        }
        PresetAct::Pick(n) => {
            if !recall(n, hist, cur, name) {
                return bad();
            }
        }
        PresetAct::Load => {
            let _ = std::fs::create_dir_all(dir);
            if let Some(f) = crate::ctlsurf::file_dialog().set_directory(dir).add_filter(tx("Impostazione plugin", "Plug-in Setting"), &["json"]).pick_file() {
                match load_preset::<T>(&f) {
                    Some(v) if same(&v, cur) => {
                        hist.replace(v.clone(), cur);
                        hist.snapshot = v;
                        *name = f.file_stem().map(|s| s.to_string_lossy().into_owned()).filter(|n| dir.join(format!("{n}.json")) == f);
                    }
                    _ => return bad(),
                }
            }
        }
        PresetAct::Save | PresetAct::SaveAs | PresetAct::SaveCopyAs => {
            let path = match (act, name.as_ref()) {
                (PresetAct::Save, Some(n)) => Some(dir.join(format!("{n}.json"))),
                _ => {
                    let _ = std::fs::create_dir_all(dir);
                    crate::ctlsurf::file_dialog().set_directory(dir).add_filter(tx("Impostazione plugin", "Plug-in Setting"), &["json"]).save_file().map(|f| f.with_extension("json"))
                }
            };
            if let Some(f) = path {
                if !save_preset(&f, cur) {
                    return Some(tx("Impossibile salvare l'impostazione", "Could not save the setting").to_string());
                }
                if *act != PresetAct::SaveCopyAs {
                    hist.snapshot = cur.clone();
                    if f.parent() == Some(dir) {
                        *name = f.file_stem().map(|s| s.to_string_lossy().into_owned());
                    }
                }
            }
        }
        PresetAct::SaveDefault => {
            if !save_preset(&dir.join(DEFAULT_FILE), cur) {
                return Some(tx("Impossibile salvare l'impostazione", "Could not save the setting").to_string());
            }
        }
        PresetAct::RestoreDefault => {
            let v = load_preset::<T>(&dir.join(DEFAULT_FILE)).filter(|v| same(v, cur)).unwrap_or(factory);
            hist.replace(v, cur);
            *name = None;
        }
        PresetAct::Delete => {
            if let Some(n) = name.take() {
                let _ = std::fs::remove_file(dir.join(format!("{n}.json")));
            }
        }
    }
    None
}

// ------------------------------------------------------------------ finestra

/// Nome della traccia a cui appartiene il plug-in (titolo della finestra, come in Logic).
fn track_name(app: &SonoraApp, w: PluginWin) -> String {
    let tid = match w {
        PluginWin::Eq(t) | PluginWin::Fx(t, _) | PluginWin::Inst(t) => Some(t),
        PluginWin::Ext(uid) => app.project.plugin_refs().into_iter().find(|(_, p)| p.uid == uid).map(|(t, _)| t),
    };
    match tid {
        Some(t) if t != crate::ctlsurf::MASTER => app.project.track(t).map(|t| t.name.clone()).unwrap_or_default(),
        _ => "Stereo Out".to_string(),
    }
}

/// Nome del plug-in mostrato nella finestra (anche cartella dei suoi preset).
pub fn plugin_name(app: &SonoraApp, w: PluginWin) -> String {
    match w {
        PluginWin::Eq(_) => "Channel EQ".to_string(),
        PluginWin::Fx(tid, slot) => {
            let fx = if tid == crate::ctlsurf::MASTER { app.project.master_sfx.get(slot as usize) } else { app.project.track(tid).and_then(|t| t.sfx.get(slot as usize)) };
            fx.map(|f| f.label()).unwrap_or_default()
        }
        PluginWin::Inst(tid) => app
            .project
            .track(tid)
            .map(|t| match &t.instrument {
                engine::Instrument::Synth(_) => tx("Synth Sonora", "Sonora Synth"),
                engine::Instrument::Drums(_) => tx("Drum machine Sonora", "Sonora Drum Machine"),
                _ => tx("Strumento", "Instrument"),
            })
            .unwrap_or("")
            .to_string(),
        PluginWin::Ext(uid) => ext_ref(app, uid).map(|p| p.name.clone()).unwrap_or_default(),
    }
}

/// Titolo della finestra: il nome della traccia; con l'intestazione nascosta
/// «traccia: preset» (s4_024).
pub fn title(app: &SonoraApp, w: PluginWin) -> String {
    let t = track_name(app, w);
    if app.plugin_header_hidden {
        format!("{t}: {}", preset_label(app, w))
    } else {
        t
    }
}

/// Nome mostrato nel menu preset: il preset dell'utente oppure quello iniziale di Logic.
fn preset_label(app: &SonoraApp, w: PluginWin) -> String {
    match app.plugin_preset.get(&w) {
        Some(n) => n.clone(),
        None => match w {
            PluginWin::Inst(_) | PluginWin::Ext(_) => tx("Personalizzato", "Manual").to_string(),
            _ => tx("Preset di default", "Factory Default").to_string(),
        },
    }
}

/// Dimensione iniziale della finestra.
pub fn size(w: PluginWin) -> [f32; 2] {
    match w {
        PluginWin::Eq(_) => [720.0, 480.0],
        PluginWin::Fx(..) => [620.0, 460.0],
        PluginWin::Inst(_) => [360.0, 560.0],
        PluginWin::Ext(_) => [420.0, 520.0],
    }
}

fn ext_ref(app: &SonoraApp, uid: u64) -> Option<&engine::PluginRef> {
    app.project.plugin_refs().into_iter().map(|(_, p)| p).chain(app.project.master_inserts.iter()).find(|p| p.uid == uid)
}

/// Apre (o sostituisce) la finestra del plug-in: una sola alla volta (B-062).
pub fn open(app: &mut SonoraApp, w: PluginWin) {
    if app.plugin_win == Some(w) {
        close(app);
        return;
    }
    // Una sola finestra di plug-in alla volta, comprese quelle native dei plug-in esterni.
    app.close_native_plugin_windows();
    // Senza Link la finestra torna dove quel plug-in era l'ultima volta; con Link resta lì.
    app.plugin_win_fresh = app.plugin_win.is_none() || !app.plugin_link;
    app.plugin_win = Some(w);
    app.plugin_zoom = 100;
    // La vista iniziale segue «Apri le finestre dei plugin nella vista Controlli di default».
    app.plugin_view = if app.prefs.plugin_controls_view { View::Controls } else { View::Editor };
    app.plugin_ext_editor = false;
}

/// Chiude la finestra del plug-in (e l'editor nativo collegato).
pub fn close(app: &mut SonoraApp) {
    app.plugin_win = None;
    app.close_native_plugin_windows();
    app.hist_eq = None;
    app.hist_fx = None;
    app.hist_inst = None;
}

/// Il plug-in aperto esiste ancora nel progetto?
fn alive(app: &SonoraApp, w: PluginWin) -> bool {
    match w {
        PluginWin::Eq(tid) => tid == crate::ctlsurf::MASTER || app.project.track(tid).is_some(),
        PluginWin::Fx(tid, slot) => {
            if tid == crate::ctlsurf::MASTER {
                app.project.master_sfx.get(slot as usize).is_some()
            } else {
                app.project.track(tid).is_some_and(|t| t.sfx.get(slot as usize).is_some())
            }
        }
        PluginWin::Inst(tid) => app.project.track(tid).is_some_and(|t| matches!(t.instrument, engine::Instrument::Synth(_) | engine::Instrument::Drums(_))),
        PluginWin::Ext(uid) => ext_ref(app, uid).is_some(),
    }
}

/// Stato della finestra da salvare nel progetto (M-049).
fn to_state(app: &SonoraApp) -> Option<engine::PluginWindowState> {
    let w = app.plugin_win?;
    let (kind, track, slot) = match w {
        PluginWin::Eq(t) => (0, t, 0),
        PluginWin::Fx(t, s) => (1, t, s),
        PluginWin::Inst(t) => (2, t, 0),
        PluginWin::Ext(u) => (3, u, 0),
    };
    Some(engine::PluginWindowState {
        kind,
        track,
        slot,
        pos: app.plugin_win_places.get(&w).copied(),
        controls: app.plugin_view == View::Controls,
        link: app.plugin_link,
        header_hidden: app.plugin_header_hidden,
    })
}

/// Tiene allineato lo stato salvato nel progetto e riapre la finestra dopo il caricamento.
fn sync_project(app: &mut SonoraApp) {
    let loaded = app.plugin_win_synced.0 != app.path || !app.plugin_win_synced_once;
    if loaded && app.project.plugin_window != app.plugin_win_synced.1 {
        // Progetto appena aperto: riapre la finestra che era aperta al salvataggio.
        close(app);
        if let Some(s) = app.project.plugin_window.clone() {
            let w = match s.kind {
                0 => PluginWin::Eq(s.track),
                1 => PluginWin::Fx(s.track, s.slot),
                2 => PluginWin::Inst(s.track),
                _ => PluginWin::Ext(s.track),
            };
            if alive(app, w) {
                if let Some(p) = s.pos {
                    app.plugin_win_places.insert(w, p);
                }
                app.plugin_link = s.link;
                app.plugin_header_hidden = s.header_hidden;
                app.plugin_win = Some(w);
                app.plugin_win_fresh = true;
                app.plugin_zoom = 100;
                app.plugin_view = if s.controls { View::Controls } else { View::Editor };
                app.plugin_ext_editor = false;
            }
        }
    } else {
        let cur = to_state(app);
        if app.project.plugin_window != cur {
            app.project.plugin_window = cur;
        }
    }
    app.plugin_win_synced = (app.path.clone(), app.project.plugin_window.clone());
    app.plugin_win_synced_once = true;
}

/// Disegna la finestra del plug-in aperta.
pub fn show(app: &mut SonoraApp, ctx: &egui::Context) {
    sync_project(app);
    let Some(mut w) = app.plugin_win else { return };
    // Link attivo: la finestra segue la traccia selezionata (stesso slot, se esiste).
    if app.plugin_link {
        if let Some(sel) = app.selected_track {
            let next = match w {
                PluginWin::Eq(tid) if tid != sel && tid != crate::ctlsurf::MASTER && app.project.track(sel).is_some() => Some(PluginWin::Eq(sel)),
                PluginWin::Fx(tid, slot) if tid != sel && tid != crate::ctlsurf::MASTER => Some(PluginWin::Fx(sel, slot)),
                PluginWin::Inst(tid) if tid != sel => Some(PluginWin::Inst(sel)),
                _ => None,
            };
            if let Some(n) = next.filter(|n| alive(app, *n)) {
                app.plugin_win = Some(n);
                w = n;
            }
        }
    }
    // Il plug-in non esiste più (traccia o slot rimossi): chiudi.
    if !alive(app, w) {
        close(app);
        return;
    }
    match w {
        PluginWin::Eq(tid) => eq_window(app, ctx, tid),
        PluginWin::Fx(tid, slot) => fx_window(app, ctx, tid, slot),
        PluginWin::Inst(tid) => inst_window(app, ctx, tid),
        PluginWin::Ext(uid) => ext_window(app, ctx, uid),
    }
    app.plugin_win_fresh = false;
}

/// Stato dell'intestazione comune a tutte le finestre.
fn base_state(app: &SonoraApp, w: PluginWin) -> HeaderState {
    let mut st = HeaderState::new();
    st.preset = preset_label(app, w);
    st.preset_named = app.plugin_preset.contains_key(&w);
    st.link = app.plugin_link;
    st.hidden = app.plugin_header_hidden;
    st.zoom = app.plugin_zoom;
    st.undo_in_project = app.prefs.plugin_undo_in_project;
    if inst_track(app, w).is_some() {
        st.articulation = Some(app.prefs.plugin_articulation);
    }
    st
}

/// Traccia di cui la finestra mostra lo strumento (interno o plug-in esterno).
fn inst_track(app: &SonoraApp, w: PluginWin) -> Option<u64> {
    match w {
        PluginWin::Inst(t) => Some(t),
        PluginWin::Ext(u) => app.project.tracks.iter().find(|t| matches!(&t.instrument, engine::Instrument::Plugin(p) if p.uid == u)).map(|t| t.id),
        _ => None,
    }
}

/// Riga Vista ▸ Articolazione: Set di articolazioni della traccia, sotto l'intestazione.
fn artic_row(app: &mut SonoraApp, ui: &mut egui::Ui, w: PluginWin) {
    let Some(tid) = inst_track(app, w).filter(|_| app.prefs.plugin_articulation) else { return };
    ui.horizontal(|ui| {
        ui.label(RichText::new(tx("Set di articolazioni", "Articulation Set")).size(10.5).color(theme::TEXT_DIM));
        crate::artedit::inspector_menu(app, ui, tid);
    });
    ui.separator();
}

/// Riempie lo stato che dipende dalla storia delle modifiche.
fn hist_state<T: Clone + PartialEq>(st: &mut HeaderState, h: &Hist<T>, clip: bool) {
    st.preset_enabled = true;
    st.dirty = h.dirty();
    st.comparing = h.comparing;
    st.can_compare = true;
    st.can_copy = true;
    st.can_paste = clip;
    st.can_undo = !h.undo.is_empty();
    st.can_redo = !h.redo.is_empty();
}

/// Posizione della finestra al primo disegno: quella che il plug-in aveva l'ultima volta.
fn place(app: &SonoraApp, w: PluginWin) -> Option<[f32; 2]> {
    if app.plugin_win_fresh { app.plugin_win_places.get(&w).copied() } else { None }
}

/// Slot di lettura dell'analizzatore per l'EQ della channel strip (nessuna lettura: ultimo slot della traccia 127).
const MAX_FX_SLOTS_LAST: usize = engine::audiofx::MAX_FX_SLOTS - 1;

/// Altezza dell'intestazione comune di Sonora sopra il contenuto (intestazione 54 + 4).
pub const HEADER_H: f32 = 58.0;

/// Dimensione iniziale scalata con lo zoom del menu Vista.
fn zoomed(app: &SonoraApp, w: PluginWin) -> [f32; 2] {
    let z = if app.plugin_view == View::Editor { app.plugin_zoom as f32 / 100.0 } else { 1.0 };
    let mut s = size(w);
    // Plug-in rifatti sui PNG dell'audit: finestra delle stesse misure di Logic in punti
    // (Editor e Controlli; l'intestazione di Sonora è alta HEADER_H).
    if let PluginWin::Eq(_) = w {
        if app.plugin_view == View::Controls {
            let h = crate::plugui::controls::content_height(&engine::logicpar::CHANNEL_EQ).min(822.0 - 90.0);
            return [430.0, HEADER_H + h];
        }
        return [crate::plugui::chaneq::W * z, HEADER_H + crate::plugui::chaneq::height() * z];
    }
    if let PluginWin::Fx(tid, slot) = w {
        let f = if tid == crate::ctlsurf::MASTER { app.project.master_sfx.get(slot as usize) } else { app.project.track(tid).and_then(|t| t.sfx.get(slot as usize)) };
        if let Some(k) = f.map(|f| f.kind()) {
            if app.plugin_view == View::Controls {
                if let Some(t) = engine::logicpar::table(k) {
                    // Logic: 430 × 822 con 90 pt di barra del titolo e intestazione.
                    let h = crate::plugui::controls::content_height(t).min(crate::plugui::controls::max_height(k));
                    return [430.0, HEADER_H + h];
                }
            } else if k == engine::audiofx::K_COMPRESSOR {
                s = [crate::plugui::comp::W, crate::plugui::comp::H + HEADER_H];
                return [s[0] * z, HEADER_H + (s[1] - HEADER_H) * z];
            } else if k == engine::audiofx::K_CHANNEL_EQ {
                s = [crate::plugui::chaneq::W, crate::plugui::chaneq::height() + HEADER_H];
                return [s[0] * z, HEADER_H + (s[1] - HEADER_H) * z];
            } else if k == engine::audiofx::K_TAPE_DELAY {
                // Misure di Logic alla vista 100 % (il PNG dell'audit è alla vista 75 %).
                return [crate::plugui::tapedelay::W100 * z, HEADER_H + crate::plugui::tapedelay::H100 * z];
            } else if k == engine::audiofx::K_CHROMAVERB {
                s = [crate::plugui::chromaverb::W, crate::plugui::chromaverb::H + HEADER_H];
                return [s[0] * z, HEADER_H + (s[1] - HEADER_H) * z];
            }
        }
    }
    [s[0] * z, 82.0 + (s[1] - 82.0) * z]
}

/// Parte comune dopo il disegno: posizione, vista, zoom, Link, intestazione, chiusura.
fn after(app: &mut SonoraApp, w: PluginWin, out: &crate::oswin::Output) {
    if let Some(r) = out.rect {
        app.plugin_win_rect = Some(r);
        app.plugin_win_places.insert(w, [r.left(), r.top()]);
    }
    if let Some(a) = &out.header {
        if a.hide {
            app.plugin_header_hidden = !app.plugin_header_hidden;
        }
        if let Some(v) = a.view {
            app.plugin_view = v;
        }
        if let Some(z) = a.zoom {
            app.plugin_zoom = z;
        }
        if a.link {
            app.plugin_link = !app.plugin_link;
        }
        if a.articulation {
            app.prefs.plugin_articulation = !app.prefs.plugin_articulation;
            crate::prefs::save(&app.prefs);
        }
        if a.undo_in_project {
            app.prefs.plugin_undo_in_project = !app.prefs.plugin_undo_in_project;
            crate::prefs::save(&app.prefs);
        }
    }
    if out.close {
        close(app);
    }
}

fn eq_window(app: &mut SonoraApp, ctx: &egui::Context, tid: u64) {
    let w = PluginWin::Eq(tid);
    let master = tid == crate::ctlsurf::MASTER;
    let mut fx = if master { app.project.master_fx.clone() } else { match app.project.track(tid) { Some(t) => t.fx.clone(), None => return } };
    let mut eq = fx.eq();
    let mut on = fx.eq_on;
    let mut hist = app.hist_eq.take().unwrap_or_else(|| Hist::new(w, eq.clone()));
    hist.track(w, &eq);
    let dir = preset_dir(app, "Channel EQ");
    let mut st = base_state(app, w);
    st.on = Some(on);
    st.presets = list_presets(&dir);
    st.view = Some(app.plugin_view);
    hist_state(&mut st, &hist, app.clip_eq.is_some());
    let (view, zoom) = (app.plugin_view, app.plugin_zoom);
    let out = crate::oswin::plugin_window(ctx, window_id(), &title(app, w), zoomed(app, w), place(app, w), true, Some(&mut st), |ui| {
        // Stessa vista Controlli ed Editor del Channel EQ inserito (parametri e passi di Logic).
        let mut afx = AudioFx::ChannelEq { enabled: on, eq: eq.clone() };
        if view == View::Controls {
            crate::plugui::controls::body(ui, engine::audiofx::K_CHANNEL_EQ, &mut afx, "Channel EQ", 0.0);
        } else {
            scale_body(ui, zoom);
            crate::plugui::chaneq::body(ui, &mut afx, 127, MAX_FX_SLOTS_LAST, egui::Id::new(("ceq_strip", tid)));
        }
        if let AudioFx::ChannelEq { eq: e, .. } = afx {
            eq = e;
        }
        false
    });
    if let Some(a) = &out.header {
        if let Some(v) = a.on {
            on = v;
        }
        let mut name = app.plugin_preset.remove(&w);
        let msg = apply_actions(a, &mut hist, &mut eq, &mut app.clip_eq, &mut name, &dir, ChannelEq::default(), |_, _| true);
        if let Some(n) = name {
            app.plugin_preset.insert(w, n);
        }
        if let Some(m) = msg {
            app.status = m;
        }
    }
    app.hist_eq = Some(hist);
    after(app, w, &out);
    if eq != fx.eq() || on != fx.eq_on {
        fx.eq_on = on;
        fx.set_eq(eq);
        if master {
            app.project.master_fx = fx;
        } else if let Some(t) = app.project.track_mut(tid) {
            t.fx = fx;
        }
    }
}

fn fx_window(app: &mut SonoraApp, ctx: &egui::Context, tid: u64, slot: u8) {
    let w = PluginWin::Fx(tid, slot);
    let master = tid == crate::ctlsurf::MASTER;
    let si = slot as usize;
    let old = if master { app.project.master_sfx.get(si).cloned() } else { app.project.track(tid).and_then(|t| t.sfx.get(si).cloned()) };
    let Some(old) = old else { return };
    let mut fx = old.clone();
    let kind = fx.kind();
    let mut hist = app.hist_fx.take().unwrap_or_else(|| Hist::new(w, fx.clone()));
    hist.track(w, &fx);
    let dir = preset_dir(app, &AudioFx::label_of(kind));
    let mut st = base_state(app, w);
    st.on = Some(fx.enabled());
    st.presets = list_presets(&dir);
    st.view = Some(app.plugin_view);
    hist_state(&mut st, &hist, app.clip_fx.as_ref().is_some_and(|c| c.kind() == kind));
    let (view, zoom) = (app.plugin_view, app.plugin_zoom);
    let ti = crate::sfxwin::read_ti(app, tid);
    // Slot Dual mono: L e R sono due istanze; la finestra mostra le letture dal vivo del lato scelto.
    let dual = app.project.track(tid).is_some_and(|t| t.sfx_is_dual(si));
    // Catena laterale nell'intestazione, solo per gli effetti di dinamica con chiave esterna.
    let sc_others: Vec<(u64, String)> = app.project.tracks.iter().filter(|t| t.id != tid).map(|t| (t.id, t.name.clone())).collect();
    if !master && matches!(kind, engine::audiofx::K_COMPRESSOR | engine::audiofx::K_NOISE_GATE | engine::audiofx::K_EXPANDER) {
        let key = app.project.track(tid).and_then(|t| t.sidechain_key);
        st.side_chain_opts = std::iter::once(tx("Interno", "Internal").to_string()).chain(sc_others.iter().map(|o| o.1.clone())).collect();
        st.side_chain = Some(key.and_then(|k| sc_others.iter().find(|o| o.0 == k)).map(|o| o.1.clone()).unwrap_or_else(|| tx("Interno", "Internal").to_string()));
    }
    let mut side_r = app.dual_side_r;
    // Istanza mono (traccia audio con ingresso mono, come «Audio 1» nei PNG di Logic): Width e
    // Mono Maker di ChromaVerb disattivi.
    let mono = !master && app.project.track(tid).is_some_and(|t| matches!(&t.instrument, engine::Instrument::Audio(a) if !a.stereo));
    crate::plugui::chromaverb::MONO.store(mono, std::sync::atomic::Ordering::Relaxed);
    crate::plugui::tapedelay::BPM.store((app.project.bpm as f32).to_bits(), std::sync::atomic::Ordering::Relaxed);
    let out = crate::oswin::plugin_window(ctx, window_id(), &title(app, w), zoomed(app, w), place(app, w), true, Some(&mut st), |ui| {
        if dual {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tx("Dual mono:", "Dual Mono:")).size(10.5).color(theme::TEXT_DIM));
                crate::theme::sel_value(ui, &mut side_r, false, "L").on_hover_text(tx("Istanza sinistra", "Left instance"));
                crate::theme::sel_value(ui, &mut side_r, true, "R").on_hover_text(tx("Istanza destra", "Right instance"));
            });
        }
        let ti = if dual && side_r { ti + engine::audiofx::TI_DUAL_R } else { ti };
        if view == View::Controls && engine::logicpar::table(kind).is_some() {
            let gr = engine::audiofx::fx_read(ti, si, engine::audiofx::R_GR);
            crate::plugui::controls::body(ui, kind, &mut fx, &AudioFx::label_of(kind), gr);
        } else if view == View::Controls {
            crate::sfxwin::controls_body(ui, kind, &mut fx);
        } else {
            scale_body(ui, zoom);
            crate::sfxwin::editor_body(ui, &mut fx, tid, si, ti);
        }
        false
    });
    app.dual_side_r = side_r;
    if let Some(a) = &out.header {
        if let Some(v) = a.on {
            fx.set_enabled(v);
        }
        if let (Some(k), Some(t)) = (a.side_chain, app.project.track_mut(tid)) {
            t.sidechain_key = if k == 0 { None } else { sc_others.get(k - 1).map(|o| o.0) };
        }
        let mut name = app.plugin_preset.remove(&w);
        let msg = apply_actions(a, &mut hist, &mut fx, &mut app.clip_fx, &mut name, &dir, AudioFx::default_of(kind), |a, b| a.kind() == b.kind());
        if let Some(n) = name {
            app.plugin_preset.insert(w, n);
        }
        if let Some(m) = msg {
            app.status = m;
        }
    }
    app.hist_fx = Some(hist);
    after(app, w, &out);
    if fx != old {
        if master {
            if let Some(f) = app.project.master_sfx.get_mut(si) {
                *f = fx;
            }
        } else if let Some(t) = app.project.track_mut(tid) {
            if let Some(f) = t.sfx.get_mut(si) {
                *f = fx;
            }
        }
    }
}

fn inst_window(app: &mut SonoraApp, ctx: &egui::Context, tid: u64) {
    let w = PluginWin::Inst(tid);
    let Some(orig) = app.project.track(tid).map(|t| t.instrument.clone()) else { return };
    let mut inst = orig.clone();
    let mut hist = app.hist_inst.take().unwrap_or_else(|| Hist::new(w, inst.clone()));
    hist.track(w, &inst);
    let pname = plugin_name(app, w);
    let dir = preset_dir(app, &pname);
    let mut st = base_state(app, w);
    st.presets = list_presets(&dir);
    hist_state(&mut st, &hist, app.clip_inst.as_ref().is_some_and(|c| std::mem::discriminant(c) == std::mem::discriminant(&inst)));
    let out = crate::oswin::plugin_window(ctx, window_id(), &title(app, w), size(w), place(app, w), true, Some(&mut st), |ui| {
        artic_row(app, ui, w);
        ui.vertical_centered(|ui| ui.label(RichText::new(&pname).size(16.0).color(theme::TEXT)));
        ui.add_space(4.0);
        ui.spacing_mut().slider_width = 200.0;
        crate::inspector::builtin_params(ui, &mut inst);
        false
    });
    if let Some(a) = &out.header {
        let factory = match &inst {
            engine::Instrument::Synth(_) => engine::Instrument::Synth(Default::default()),
            engine::Instrument::Drums(_) => engine::Instrument::Drums(Default::default()),
            other => other.clone(),
        };
        let mut name = app.plugin_preset.remove(&w);
        let msg = apply_actions(a, &mut hist, &mut inst, &mut app.clip_inst, &mut name, &dir, factory, |a, b| std::mem::discriminant(a) == std::mem::discriminant(b));
        if let Some(n) = name {
            app.plugin_preset.insert(w, n);
        }
        if let Some(m) = msg {
            app.status = m;
        }
    }
    app.hist_inst = Some(hist);
    after(app, w, &out);
    if inst != orig {
        if let Some(t) = app.project.track_mut(tid) {
            t.instrument = inst;
        }
    }
}

/// Finestra di un plug-in esterno (VST3, VST2, CLAP): intestazione di Logic e vista
/// Controlli generica (s4_010). La vista Editor apre l'interfaccia nativa del plug-in.
fn ext_window(app: &mut SonoraApp, ctx: &egui::Context, uid: u64) {
    let w = PluginWin::Ext(uid);
    let Some(p) = ext_ref(app, uid) else { return };
    let (pname, bypass) = (p.name.clone(), p.bypass);
    // Vista Editor: l'interfaccia nativa sta in una finestra propria accanto all'intestazione.
    if app.plugin_view == View::Editor && !app.plugin_ext_editor {
        app.plugin_ext_editor = true;
        if app.plugins.is_loaded(uid) && !app.plugins.editor_open(uid) {
            let t = format!("{} — {}", pname, track_name(app, w));
            if let Err(e) = app.plugins.toggle_editor(uid, &t) {
                // Editor non disponibile: resta la vista Controlli.
                app.status = e;
                app.plugin_view = View::Controls;
            }
        } else if !app.plugins.is_loaded(uid) {
            app.plugin_view = View::Controls;
        }
    }
    if app.plugin_view == View::Controls && app.plugin_ext_editor {
        app.plugin_ext_editor = false;
        app.close_native_plugin_windows();
    }
    let mut st = base_state(app, w);
    st.on = Some(!bypass);
    st.view = Some(app.plugin_view);
    let view = app.plugin_view;
    let params = if view == View::Controls { app.plugins.params(uid) } else { Vec::new() };
    let mut edits: Vec<(u32, f64)> = Vec::new();
    let mut sz = if view == View::Controls { size(w) } else { [420.0, 62.0] };
    if app.prefs.plugin_articulation && inst_track(app, w).is_some() {
        sz[1] += 28.0;
    }
    let out = crate::oswin::plugin_window(ctx, window_id(), &title(app, w), sz, place(app, w), true, Some(&mut st), |ui| {
        artic_row(app, ui, w);
        if view == View::Controls {
            controls_view(ui, &pname, &params, |id| app.plugins.param_value(uid, id), |id, v| app.plugins.param_text(uid, id, v), &mut edits);
        }
        false
    });
    for (id, v) in edits {
        app.plugins.set_parameter(uid, id, v);
    }
    if let Some(v) = out.header.as_ref().and_then(|a| a.on) {
        if let Some(p) = app.project.plugin_ref_mut(uid) {
            p.bypass = !v;
        } else if let Some(p) = app.project.master_inserts.iter_mut().find(|p| p.uid == uid) {
            p.bypass = !v;
        }
    }
    after(app, w, &out);
}

/// Vista Controlli generica: nome del plug-in e una riga per parametro con etichetta a
/// destra, campo valore con le frecce e cursore orizzontale.
pub fn controls_view(
    ui: &mut egui::Ui,
    name: &str,
    params: &[plughost::ParamInfo],
    value: impl Fn(u32) -> Option<f64>,
    text: impl Fn(u32, f64) -> String,
    edits: &mut Vec<(u32, f64)>,
) {
    ui.vertical_centered(|ui| ui.label(RichText::new(name).size(16.0).color(theme::TEXT)));
    ui.add_space(6.0);
    if params.is_empty() {
        ui.vertical_centered(|ui| ui.label(RichText::new(tx("Nessun parametro", "No parameters")).color(theme::TEXT_DIM)));
        return;
    }
    let label_w = (ui.available_width() * 0.36).clamp(90.0, 220.0);
    for p in params {
        let Some(cur) = value(p.id) else { continue };
        let step = if p.steps > 0 { 1.0 / p.steps as f64 } else { 0.01 };
        let mut v = cur;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.allocate_ui_with_layout(vec2(label_w, 18.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(format!("{}:", p.title)).size(10.5).color(theme::TEXT_DIM)).truncate());
            });
            if ui.add(crate::theme::btnw(ui, RichText::new("▾").size(8.0)).fill(BTN_OFF).corner_radius(3.0).min_size(vec2(14.0, 16.0))).clicked() {
                v = (v - step).max(0.0);
            }
            let mut t = text(p.id, cur);
            if !p.units.is_empty() && !t.ends_with(&p.units) {
                t = format!("{t} {}", p.units);
            }
            let (r, _) = ui.allocate_exact_size(vec2(64.0, 16.0), Sense::hover());
            ui.painter().rect_filled(r, 3.0, BTN_OFF);
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, t, egui::FontId::proportional(10.5), Color32::from_gray(0xe6));
            if ui.add(crate::theme::btnw(ui, RichText::new("▴").size(8.0)).fill(BTN_OFF).corner_radius(3.0).min_size(vec2(14.0, 16.0))).clicked() {
                v = (v + step).min(1.0);
            }
            ui.add_space(6.0);
            ui.spacing_mut().slider_width = (ui.available_width() - 12.0).clamp(60.0, 240.0);
            let mut s = egui::Slider::new(&mut v, 0.0..=1.0).show_value(false);
            if p.steps > 0 {
                s = s.step_by(step);
            }
            let resp = ui.add(s);
            // Doppio clic: valore di default del parametro.
            if resp.double_clicked() {
                v = p.default;
            }
        });
        if (v - cur).abs() > 1e-9 {
            edits.push((p.id, v));
        }
    }
}

/// Identificatore stabile della finestra: una sola finestra di plug-in, quindi il
/// contenuto cambia nella stessa finestra quando Link è attivo (B-062).
pub fn window_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("sonora_plugin_window")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sonora_pw_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// B-061: alla prima modifica Confronta si attiva; un clic richiama l'impostazione
    /// salvata, il secondo torna alla modifica.
    #[test]
    fn confronta_passa_tra_salvata_e_modificata() {
        let w = PluginWin::Eq(1);
        let mut h = Hist::new(w, 10i32);
        let mut cur = 10;
        assert!(!h.dirty());
        cur = 25;
        h.track(w, &cur);
        assert!(h.dirty() && !h.undo.is_empty());
        h.compare(&mut cur);
        assert_eq!(cur, 10);
        assert!(h.comparing);
        h.compare(&mut cur);
        assert_eq!(cur, 25);
        assert!(!h.comparing);
    }

    /// Menu preset: Salva come default / Ripristina default, preset per nome, ‹ ›, Elimina.
    #[test]
    fn preset_su_file() {
        let dir = tmp("preset");
        let w = PluginWin::Fx(1, 0);
        let mut h = Hist::new(w, 1i32);
        let (mut cur, mut clip, mut name) = (1i32, None, None);
        let same = |_: &i32, _: &i32| true;
        assert!(save_preset(&dir.join("A.json"), &5));
        assert!(save_preset(&dir.join("B.json"), &7));
        assert_eq!(list_presets(&dir), vec!["A".to_string(), "B".to_string()]);
        let act = |p: PresetAct| HeaderActions { preset: Some(p), ..Default::default() };
        apply_actions(&act(PresetAct::Next), &mut h, &mut cur, &mut clip, &mut name, &dir, 0, same);
        assert_eq!((cur, name.as_deref()), (5, Some("A")));
        apply_actions(&act(PresetAct::Next), &mut h, &mut cur, &mut clip, &mut name, &dir, 0, same);
        assert_eq!((cur, name.as_deref()), (7, Some("B")));
        apply_actions(&act(PresetAct::Prev), &mut h, &mut cur, &mut clip, &mut name, &dir, 0, same);
        assert_eq!(cur, 5);
        // Il preset caricato è l'impostazione salvata: non c'è niente da confrontare.
        assert!(!h.dirty());
        cur = 9;
        h.track(w, &cur);
        apply_actions(&act(PresetAct::Save), &mut h, &mut cur, &mut clip, &mut name, &dir, 0, same);
        assert_eq!(load_preset::<i32>(&dir.join("A.json")), Some(9));
        apply_actions(&act(PresetAct::SaveDefault), &mut h, &mut cur, &mut clip, &mut name, &dir, 0, same);
        assert_eq!(list_presets(&dir).len(), 2);
        let init = HeaderActions { reset: true, ..Default::default() };
        apply_actions(&init, &mut h, &mut cur, &mut clip, &mut name, &dir, 0, same);
        assert_eq!((cur, name.clone()), (0, None));
        apply_actions(&act(PresetAct::RestoreDefault), &mut h, &mut cur, &mut clip, &mut name, &dir, 0, same);
        assert_eq!(cur, 9);
        apply_actions(&act(PresetAct::Pick("B".into())), &mut h, &mut cur, &mut clip, &mut name, &dir, 0, same);
        apply_actions(&act(PresetAct::Delete), &mut h, &mut cur, &mut clip, &mut name, &dir, 0, same);
        assert_eq!(list_presets(&dir), vec!["A".to_string()]);
        assert!(name.is_none());
        // Copia / Incolla / Annulla.
        apply_actions(&HeaderActions { copy: true, ..Default::default() }, &mut h, &mut cur, &mut clip, &mut name, &dir, 0, same);
        cur = 3;
        h.track(w, &cur);
        apply_actions(&HeaderActions { paste: true, ..Default::default() }, &mut h, &mut cur, &mut clip, &mut name, &dir, 0, same);
        assert_eq!(cur, 7);
        apply_actions(&HeaderActions { undo: true, ..Default::default() }, &mut h, &mut cur, &mut clip, &mut name, &dir, 0, same);
        assert_eq!(cur, 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
