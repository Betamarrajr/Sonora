//! Finestra Comandi da tastiera (Sonora ▸ Comandi da tastiera ▸ Modifica assegnazioni…, Alt+K),
//! come in Logic: gruppi con triangoli, ricerca con le ricerche recenti, filtri (Tutti, Usati,
//! Tasto, Non usati, Personalizzati, Multi-uso, Conflitti, Premuti), apprendimento per etichetta
//! o per posizione del tasto con l'avviso Annulla/Sostituisci/OK, menu Azione con inizializzazione,
//! espandi/comprimi, preset, importa/unisci/salva dei set e copia dell'elenco negli appunti.

use crate::app::SonoraApp;
use crate::kcatalog::{self, Row};
use crate::keys::{self, Action, Binding};
use crate::theme;
use eframe::egui::{self, Key, RichText};
use engine::lang::tx;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Used,
    Key,
    Unused,
    Customized,
    MultiUsed,
    Conflicts,
    Pressed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Learn {
    Label,
    Position,
}

/// Tasto appreso già usato da un'altra azione: si chiede Annulla / Sostituisci / OK.
#[derive(Clone, Debug)]
pub struct Clash {
    pub action: Action,
    pub binding: Binding,
    pub others: Vec<Action>,
}

#[derive(Default)]
pub struct KeyWinState {
    pub filter: Filter,
    pub search: String,
    pub history: Vec<String>,
    /// Gruppi chiusi (per nome inglese).
    pub collapsed: BTreeSet<String>,
    pub selected: Vec<Action>,
    pub learn: Option<Learn>,
    /// Ultimo tasto premuto con il filtro «Premuti».
    pub pressed: Option<String>,
    pub clash: Option<Clash>,
    /// Nome del set caricato (vuoto = predefinito di Sonora).
    pub preset: String,
    pub scroll_to_sel: bool,
    pub tab: u8,
}

impl KeyWinState {
    pub fn capturing(&self) -> bool {
        self.learn.is_some() || self.filter == Filter::Pressed || self.clash.is_some()
    }
}

/// Cartella dei set di comandi da tastiera.
pub fn sets_dir() -> PathBuf {
    keys::config_dir().join("Key Commands")
}

/// Set salvati dall'utente (nomi senza estensione).
pub fn user_sets() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(sets_dir()).into_iter().flatten().flatten().filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().into_owned())).collect();
    v.sort();
    v
}

pub const PRESET_SONORA: &str = "";
pub const PRESET_LOGIC: &str = "@logic";

pub fn preset_label(p: &str) -> String {
    match p {
        PRESET_SONORA => tx("Sonora (predefinito per Windows)", "Sonora (Windows default)").into(),
        PRESET_LOGIC => tx("Logic Pro (tasti Mac convertiti)", "Logic Pro (converted Mac keys)").into(),
        s => s.into(),
    }
}

fn defaults_full() -> BTreeMap<Action, Option<Binding>> {
    let d = keys::defaults();
    Action::all().into_iter().map(|a| (a, d.get(&a).cloned())).collect()
}

/// Carica un preset o un set salvato.
pub fn load_preset(km: &mut keys::KeyMap, name: &str) -> Result<(), String> {
    km.map = match name {
        PRESET_SONORA => defaults_full(),
        PRESET_LOGIC => keys::logic_preset(),
        n => read_set(&sets_dir().join(format!("{n}.json")))?.into_iter().collect(),
    };
    for a in Action::all() {
        km.map.entry(a).or_insert(None);
    }
    km.ui.preset = name.into();
    km.save();
    Ok(())
}

pub fn read_set(p: &std::path::Path) -> Result<Vec<(Action, Option<Binding>)>, String> {
    let s = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
    serde_json::from_str::<keys::KeyFile>(&s).map(|f| f.bindings).map_err(|e| e.to_string())
}

pub fn write_set(p: &std::path::Path, bindings: Vec<(Action, Option<Binding>)>) -> Result<(), String> {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let f = keys::KeyFile { bindings, preset: String::new() };
    std::fs::write(p, serde_json::to_string_pretty(&f).unwrap_or_default()).map_err(|e| e.to_string())
}

/// Importa un set: tutto, solo la selezione, o unisci (solo le assegnazioni personalizzate del set).
pub fn import(map: &mut BTreeMap<Action, Option<Binding>>, set: &[(Action, Option<Binding>)], mode: u8, selection: &[Action]) {
    let d = defaults_full();
    for (a, b) in set {
        let take = match mode {
            1 => selection.contains(a),
            2 => d.get(a).cloned().flatten() != *b,
            _ => true,
        };
        if take {
            map.insert(*a, b.clone());
        }
    }
}

/// Assegnazioni diverse da quelle predefinite.
pub fn customized(map: &BTreeMap<Action, Option<Binding>>) -> Vec<(Action, Option<Binding>)> {
    let d = defaults_full();
    map.iter().filter(|(a, b)| d.get(a).cloned().flatten() != **b).map(|(a, b)| (*a, b.clone())).collect()
}

/// Azioni con la stessa combinazione di un'altra (conflitti).
pub fn conflicts(map: &BTreeMap<Action, Option<Binding>>) -> BTreeSet<Action> {
    let mut out = BTreeSet::new();
    let list: Vec<(Action, &Binding)> = map.iter().filter_map(|(a, b)| b.as_ref().map(|b| (*a, b))).collect();
    for (i, (a, b)) in list.iter().enumerate() {
        for (c, d) in &list[i + 1..] {
            if b.same(d) {
                out.insert(*a);
                out.insert(*c);
            }
        }
    }
    out
}

/// Inizializza: 0 tutti, 1 selezione, 2 non usati (default tolti dall'utente).
pub fn initialize(map: &mut BTreeMap<Action, Option<Binding>>, mode: u8, selection: &[Action]) {
    let d = defaults_full();
    for (a, def) in d {
        let cur = map.get(&a).cloned().flatten();
        let doit = match mode {
            1 => selection.contains(&a),
            2 => cur.is_none() && def.is_some(),
            _ => true,
        };
        if doit {
            map.insert(a, def);
        }
    }
}

/// Elenco in testo (righe separate da tabulazioni) per «Copia comandi da tastiera negli appunti».
pub fn clipboard_text(map: &BTreeMap<Action, Option<Binding>>, items: &[(&'static str, Item)]) -> String {
    let mut s = format!("{}\t{}\t{}\t{}\n", tx("Gruppo", "Group"), tx("Comando", "Command"), tx("Tasto", "Key"), tx("Tasto Logic (Mac)", "Logic Key (Mac)"));
    for (g, it) in items {
        let (name, key, mac) = match it {
            Item::Row(r) => (r.name().to_string(), r.action.and_then(|a| map.get(&a).cloned().flatten()).or_else(|| if r.fixed { r.windows_key() } else { None }).map(|b| b.text()).unwrap_or_default(), r.mac),
            Item::Extra(a) => (a.label(), map.get(a).cloned().flatten().map(|b| b.text()).unwrap_or_default(), ""),
        };
        s += &format!("{}\t{name}\t{key}\t{mac}\n", kcatalog::group_label(g));
    }
    s
}

#[derive(Clone, Copy)]
pub enum Item {
    Row(&'static Row),
    Extra(Action),
}

impl Item {
    fn action(&self) -> Option<Action> {
        match self {
            Item::Row(r) => r.action,
            Item::Extra(a) => Some(*a),
        }
    }
    fn name(&self) -> String {
        match self {
            Item::Row(r) => r.name().to_string(),
            Item::Extra(a) => a.label(),
        }
    }
}

/// Tutte le voci, gruppo per gruppo; le azioni di Sonora che non stanno nelle tabelle di Logic
/// finiscono in «Altri comandi di Sonora».
pub fn all_items() -> Vec<(&'static str, Item)> {
    let mut v: Vec<(&'static str, Item)> = kcatalog::rows().iter().map(|r| (r.group, Item::Row(r))).collect();
    let linked: BTreeSet<Action> = kcatalog::rows().iter().filter_map(|r| r.action).collect();
    for a in Action::all() {
        if !linked.contains(&a) {
            v.push(("Sonora", Item::Extra(a)));
        }
    }
    v
}

fn binding_of(map: &BTreeMap<Action, Option<Binding>>, it: &Item) -> Option<Binding> {
    match it {
        Item::Row(r) if r.fixed => r.windows_key(),
        _ => it.action().and_then(|a| map.get(&a).cloned().flatten()),
    }
}

/// La voce passa il filtro?
pub fn passes(map: &BTreeMap<Action, Option<Binding>>, it: &Item, f: Filter, conf: &BTreeSet<Action>, multi: &BTreeSet<String>, pressed: Option<&str>, defaults: &BTreeMap<Action, Option<Binding>>) -> bool {
    let b = binding_of(map, it);
    match f {
        Filter::All => true,
        Filter::Used | Filter::Key => b.is_some(),
        Filter::Unused => b.is_none(),
        Filter::Customized => it.action().is_some_and(|a| defaults.get(&a).cloned().flatten() != map.get(&a).cloned().flatten()),
        Filter::MultiUsed => b.is_some_and(|b| multi.contains(&b.text())),
        Filter::Conflicts => it.action().is_some_and(|a| conf.contains(&a)),
        Filter::Pressed => match (pressed, b) {
            (Some(k), Some(b)) => b.key == k,
            _ => false,
        },
    }
}

/// Combinazioni usate in più gruppi (finestre) del catalogo: tasti attuali delle azioni e tasti
/// di Logic dei comandi non ancora disponibili.
fn multi_used(map: &BTreeMap<Action, Option<Binding>>, items: &[(&'static str, Item)]) -> BTreeSet<String> {
    let mut by: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for (g, it) in items {
        let b = match it {
            Item::Row(r) if r.action.is_none() && !r.fixed => r.windows_key(),
            _ => binding_of(map, it),
        };
        if let Some(b) = b {
            by.entry(b.text()).or_default().insert(g);
        }
    }
    by.into_iter().filter(|(_, g)| g.len() > 1).map(|(k, _)| k).collect()
}

/// Assegna il tasto appreso: se è già usato si chiede cosa fare.
fn learned(app: &mut SonoraApp, b: Binding) {
    let Some(&a) = app.keys.ui.selected.first() else { return };
    let others: Vec<Action> = app.keys.map.iter().filter(|(x, v)| **x != a && v.as_ref().is_some_and(|v| v.same(&b))).map(|(x, _)| *x).collect();
    if others.is_empty() {
        app.keys.map.insert(a, Some(b));
        app.keys.save();
    } else {
        app.keys.ui.clash = Some(Clash { action: a, binding: b, others });
    }
}

/// Richiesta dai menu (Ctrl+Alt+clic su una voce): apri la finestra con il comando selezionato.
pub fn request_select(ctx: &egui::Context, a: Action) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("kw_menu_pick"), Some(a)));
}

pub fn window(app: &mut SonoraApp, ctx: &egui::Context) {
    if let Some(a) = ctx.data_mut(|d| d.remove_temp::<Option<Action>>(egui::Id::unique("kw_menu_pick"))).flatten() {
        app.keys.open = true;
        app.keys.ui.tab = 0;
        app.keys.ui.selected = vec![a];
        app.keys.ui.search.clear();
        app.keys.ui.filter = Filter::All;
        for r in kcatalog::rows().iter().filter(|r| r.action == Some(a)) {
            app.keys.ui.collapsed.remove(r.group);
        }
        app.keys.ui.collapsed.remove("Sonora");
        app.keys.ui.scroll_to_sel = true;
    }
    if !app.keys.open {
        app.keys.ui.learn = None;
        return;
    }
    // Tasti premuti: apprendimento o filtro «Premuti».
    if app.keys.ui.clash.is_none() && (app.keys.ui.learn.is_some() || app.keys.ui.filter == Filter::Pressed) && !ctx.text_edit_focused() {
        let ev = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => Some((*key, *physical_key, *modifiers)),
                _ => None,
            })
        });
        if let Some((key, phys, m)) = ev {
            if key == Key::Escape {
                app.keys.ui.learn = None;
            } else if let Some(l) = app.keys.ui.learn {
                let k = if l == Learn::Position { phys.unwrap_or(key) } else { key };
                learned(app, Binding { key: k.name().to_string(), ctrl: m.command || m.ctrl, shift: m.shift, alt: m.alt, pos: l == Learn::Position });
            } else {
                app.keys.ui.pressed = Some(key.name().to_string());
            }
        }
    }
    let items = all_items();
    let defaults = defaults_full();
    let conf = conflicts(&app.keys.map);
    let multi = multi_used(&app.keys.map, &items);
    let mut open = true;
    egui::Window::new(format!("{} – {}", tx("Assegnazioni comandi da tastiera", "Key Command Assignments"), preset_label(&app.keys.ui.preset))).id(egui::Id::unique("kw_window")).open(&mut open).default_size([1248.0, 717.0]).collapsible(false).show(ctx, |ui| {
        ui.horizontal(|ui| {
            for (k, l) in [(0u8, tx("Comandi da tastiera", "Key Commands")), (1, tx("Scorciatoie del puntatore", "Pointer Shortcuts"))] {
                if crate::theme::sel_label(ui, app.keys.ui.tab == k, RichText::new(l).strong()).clicked() {
                    app.keys.ui.tab = k;
                }
            }
        });
        ui.separator();
        if app.keys.ui.tab == 1 {
            pointer_tab(ui, &mut app.keys.ui.search);
            return;
        }
        toolbar(app, ui, &items, conf.len());
        ui.separator();
        let q = app.keys.ui.search.to_lowercase();
        let f = app.keys.ui.filter;
        let pressed = app.keys.ui.pressed.clone();
        let visible: Vec<(&'static str, Item)> = items
            .iter()
            .copied()
            .filter(|(_, it)| q.is_empty() || it.name().to_lowercase().contains(&q) || matches!(it, Item::Row(r) if r.en.to_lowercase().contains(&q)))
            .filter(|(_, it)| passes(&app.keys.map, it, f, &conf, &multi, pressed.as_deref(), &defaults))
            .collect();
        let scroll = std::mem::take(&mut app.keys.ui.scroll_to_sel);
        egui::Panel::right("kw_side").resizable(false).default_size(250.0).show(ui, |ui| side_panel(app, ui));
        // Intestazioni delle colonne (Comando · Tonalità · tasto di Logic).
        ui.horizontal(|ui| {
            // Logic 13: colonne Comando · Tonalità · Touch Bar · Superficie di controllo. Su Windows
            // non c'è la Touch Bar: al suo posto il tasto di Logic per il Mac.
            let w = (ui.available_width() - 416.0).max(160.0);
            ui.add_sized([w, 16.0], egui::Label::new(RichText::new(tx("Comando", "Command")).size(11.0)));
            ui.add_sized([150.0, 16.0], egui::Label::new(RichText::new(tx("Tonalità", "Key")).size(11.0)));
            ui.add_sized([120.0, 16.0], egui::Label::new(RichText::new(tx("Tasto Logic (Mac)", "Logic Key (Mac)")).size(11.0)));
            ui.add_sized([140.0, 16.0], egui::Label::new(RichText::new(tx("Superficie di controllo", "Control Surface")).size(11.0)));
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut group: Option<&str> = None;
            let mut shown_header = false;
            for (g, it) in &visible {
                if group != Some(*g) {
                    group = Some(*g);
                    shown_header = true;
                    let closed = app.keys.ui.collapsed.contains(*g);
                    let r = ui.add(crate::theme::btnw(ui, RichText::new(format!("{} {}", if closed { "▸" } else { "▾" }, kcatalog::group_label(g))).strong()).frame(false));
                    if r.clicked() {
                        // Alt+clic: apre o chiude tutti i gruppi.
                        if ui.input(|i| i.modifiers.alt) {
                            if closed {
                                app.keys.ui.collapsed.clear();
                            } else {
                                app.keys.ui.collapsed = items.iter().map(|(g, _)| g.to_string()).collect();
                            }
                        } else if closed {
                            app.keys.ui.collapsed.remove(*g);
                        } else {
                            app.keys.ui.collapsed.insert(g.to_string());
                        }
                    }
                }
                let _ = shown_header;
                if app.keys.ui.collapsed.contains(*g) {
                    continue;
                }
                row_ui(app, ui, it, &conf, scroll);
            }
            if visible.is_empty() {
                ui.label(RichText::new(tx("Nessun comando", "No commands")).color(theme::TEXT_DIM));
            }
        });
    });
    clash_dialog(app, ctx);
    if !open {
        app.keys.ui.learn = None;
        if app.keys.ui.filter == Filter::Pressed {
            app.keys.ui.filter = Filter::All;
        }
    }
    app.keys.open = open;
}

fn row_ui(app: &mut SonoraApp, ui: &mut egui::Ui, it: &Item, conf: &BTreeSet<Action>, scroll: bool) {
    let a = it.action();
    let sel = a.is_some_and(|a| app.keys.ui.selected.contains(&a));
    let available = a.is_some() || matches!(it, Item::Row(r) if r.fixed);
    let b = binding_of(&app.keys.map, it);
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        let col = if available { theme::TEXT } else { theme::TEXT_DIM };
        let w = (ui.available_width() - 430.0).max(160.0);
        let r = ui.add_sized([w, 18.0], crate::theme::selb(ui, sel, RichText::new(it.name()).color(col)).truncate());
        if scroll && sel {
            r.scroll_to_me(Some(egui::Align::Center));
        }
        if r.clicked() {
            if let Some(a) = a {
                let m = ui.input(|i| i.modifiers);
                if m.command || m.shift {
                    if sel {
                        app.keys.ui.selected.retain(|x| *x != a);
                    } else {
                        app.keys.ui.selected.push(a);
                    }
                } else {
                    app.keys.ui.selected = vec![a];
                }
            }
        }
        if !available {
            r.on_hover_text(tx("Comando di Logic non ancora disponibile in Sonora: il tasto mostrato è quello di Logic convertito.", "Logic command not yet available in Sonora: the key shown is the converted Logic key."));
        }
        let key = match (&b, it) {
            (Some(b), _) => b.text(),
            (None, Item::Row(r)) if !available => r.windows_key().map(|b| format!("({})", b.text())).unwrap_or_default(),
            _ => String::new(),
        };
        let kc = if a.is_some_and(|a| conf.contains(&a)) { theme::METER_RED } else if available { theme::ACCENT } else { theme::TEXT_DIM };
        ui.add_sized([150.0, 18.0], egui::Label::new(RichText::new(key).monospace().color(kc)).truncate());
        let mac = if let Item::Row(r) = it { r.mac } else { "" };
        ui.add_sized([130.0, 18.0], egui::Label::new(RichText::new(mac).size(10.0).color(theme::TEXT_DIM)).truncate());
        let cs = a.map(|a| crate::ctlsurf::key_assignment_label(app, a)).unwrap_or_default();
        ui.add_sized([140.0, 18.0], egui::Label::new(RichText::new(cs).size(10.5).color(theme::TEXT)).truncate());
    });
}

fn side_panel(app: &mut SonoraApp, ui: &mut egui::Ui) {
    let sel = app.keys.ui.selected.clone();
    ui.label(RichText::new(tx("Tastiera", "Keyboard")).strong());
    match sel.first() {
        Some(a) => {
            ui.label(a.label());
            let cur = app.keys.map.get(a).cloned().flatten();
            ui.horizontal(|ui| {
                ui.label(tx("Tonalità:", "Key:"));
                ui.label(RichText::new(cur.as_ref().map(|b| b.text()).unwrap_or_default()).monospace().color(theme::ACCENT));
            });
        }
        None => {
            ui.label(RichText::new(tx("Seleziona un comando", "Select a command")).color(theme::TEXT_DIM));
        }
    }
    ui.add_space(6.0);
    for (l, mode) in [(tx("Apprendi da etichetta tasto", "Learn by Key Label"), Learn::Label), (tx("Scopri da posizione tasto", "Learn by Key Position"), Learn::Position)] {
        let on = app.keys.ui.learn == Some(mode);
        if ui.add_enabled(!sel.is_empty() || on, crate::theme::selb(ui, on, l)).clicked() {
            app.keys.ui.learn = if on { None } else { Some(mode) };
        }
    }
    if app.keys.ui.learn.is_some() {
        ui.label(RichText::new(tx("Premi la combinazione (Esc per terminare).", "Press the key combination (Esc to stop).")).size(10.5).color(theme::ACCENT));
    }
    if ui.add_enabled(!sel.is_empty(), crate::theme::btnw(ui, tx("Elimina", "Delete"))).clicked() {
        for a in &sel {
            app.keys.map.insert(*a, None);
        }
        app.keys.save();
    }
    ui.add_space(10.0);
    ui.label(RichText::new(tx("Superficie di controllo", "Control Surface")).strong());
    crate::ctlsurf::keywin_section(app, ui, &sel);
    ui.add_space(10.0);
    ui.label(RichText::new(tx("Su Windows: ⌘ → Ctrl, ⌥ → Alt, ⌃ → Ctrl+Alt. I tasti del tastierino valgono come quelli normali. ⌖ = per posizione.", "On Windows: ⌘ → Ctrl, ⌥ → Alt, ⌃ → Ctrl+Alt. Keypad keys act as the normal keys. ⌖ = by position.")).size(10.0).color(theme::TEXT_DIM));
}

/// Menu Azione (pulsante ⊖ della barra, s4_083): stesse voci e stesso ordine di Logic.
fn action_menu(app: &mut SonoraApp, ui: &mut egui::Ui, items: &[(&'static str, Item)]) {
    let sel = app.keys.ui.selected.clone();
    crate::theme::menu_btn(ui, tx("Preset", "Presets"), |ui| presets_menu(app, ui));
    ui.separator();
    for (l, mode) in [(tx("Importa comandi da tastiera…", "Import Key Commands…"), 0u8), (tx("Importa comandi da tastiera nella selezione…", "Import Key Commands to Selection…"), 1), (tx("Unisci comandi da tastiera…", "Merge Key Commands…"), 2)] {
        if crate::theme::btn(ui, l).clicked() {
            ui.close();
            if let Some(p) = crate::ctlsurf::file_dialog().set_directory(sets_dir()).add_filter(tx("Comandi da tastiera", "Key Commands"), &["json"]).pick_file() {
                match read_set(&p) {
                    Ok(set) => {
                        import(&mut app.keys.map, &set, mode, &sel);
                        app.keys.save();
                    }
                    Err(e) => app.status = e,
                }
            }
        }
    }
    // Salva: solo per un set dell'utente già salvato (disattivato con i preset, come in Logic).
    let user = !app.keys.ui.preset.is_empty() && !app.keys.ui.preset.starts_with('@');
    if ui.add_enabled(user, crate::theme::btnw(ui, tx("Salva", "Save"))).clicked() {
        ui.close();
        let p = sets_dir().join(format!("{}.json", app.keys.ui.preset));
        if let Err(e) = write_set(&p, app.keys.map.iter().map(|(a, b)| (*a, b.clone())).collect()) {
            app.status = e;
        }
    }
    if crate::theme::btn(ui, tx("Salva come…", "Save As…")).clicked() {
        ui.close();
        save_as(app, false);
    }
    if crate::theme::btn(ui, tx("Salva comandi da tastiera personalizzati come…", "Save Customized Key Commands As…")).clicked() {
        ui.close();
        save_as(app, true);
    }
    if crate::theme::btn(ui, tx("Copia comandi da tastiera negli appunti", "Copy Key Commands to Clipboard")).clicked() {
        // Si copiano le voci visibili con la ricerca attuale.
        let q = app.keys.ui.search.to_lowercase();
        let vis: Vec<(&'static str, Item)> = items.iter().copied().filter(|(_, it)| q.is_empty() || it.name().to_lowercase().contains(&q)).collect();
        ui.ctx().copy_text(clipboard_text(&app.keys.map, &vis));
        app.status = tx("Elenco dei comandi copiato negli appunti", "Key command list copied to the clipboard").into();
        ui.close();
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Espandi tutto", "Expand All")).clicked() {
        app.keys.ui.collapsed.clear();
        ui.close();
    }
    if crate::theme::btn(ui, tx("Contrai tutto", "Collapse All")).clicked() {
        app.keys.ui.collapsed = items.iter().map(|(g, _)| g.to_string()).collect();
        ui.close();
    }
    if ui.add_enabled(!sel.is_empty(), crate::theme::btnw(ui, tx("Scorri fino alla selezione", "Scroll to Selection"))).clicked() {
        for (g, it) in items {
            if it.action().is_some_and(|a| sel.contains(&a)) {
                app.keys.ui.collapsed.remove(*g);
            }
        }
        app.keys.ui.scroll_to_sel = true;
        ui.close();
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Inizializza tutti i comandi da tastiera", "Initialize All Key Commands")).clicked() {
        initialize(&mut app.keys.map, 0, &sel);
        app.keys.save();
        ui.close();
    }
    if ui.add_enabled(!sel.is_empty(), crate::theme::btnw(ui, tx("Inizializza selezione", "Initialize Selection"))).clicked() {
        initialize(&mut app.keys.map, 1, &sel);
        app.keys.save();
        ui.close();
    }
    if crate::theme::btn(ui, tx("Inizializza non usati", "Initialize Unused")).clicked() {
        initialize(&mut app.keys.map, 2, &sel);
        app.keys.save();
        ui.close();
    }
}

/// Barra superiore (s4_082): ⊖▾ · Tutto|Usati|Tonalità|Non usato · Personalizzato · Usato più volte ·
/// Conflitti (n) · Premuto · campo di ricerca a destra.
fn toolbar(app: &mut SonoraApp, ui: &mut egui::Ui, items: &[(&'static str, Item)], n_conf: usize) {
    use crate::prefsui as pu;
    ui.horizontal(|ui| {
        // Pulsante del menu Azione: cerchio con trattino + freccia, disegnati.
        let (r, resp) = ui.allocate_exact_size(egui::vec2(34.0, 20.0), egui::Sense::click());
        let col = ui.visuals().text_color();
        let c = r.left_center() + egui::vec2(9.0, 0.0);
        ui.painter().circle_stroke(c, 6.0, egui::Stroke::new(1.2, col));
        ui.painter().line_segment([c - egui::vec2(3.0, 0.0), c + egui::vec2(3.0, 0.0)], egui::Stroke::new(1.2, col));
        let a = egui::Rect::from_center_size(r.left_center() + egui::vec2(25.0, 0.0), egui::vec2(13.0, 13.0));
        ui.painter().rect_filled(a, 3, theme::ACCENT);
        ui.painter().add(egui::Shape::line(vec![a.center() + egui::vec2(-3.0, -1.5), a.center() + egui::vec2(0.0, 1.5), a.center() + egui::vec2(3.0, -1.5)], egui::Stroke::new(1.3, egui::Color32::WHITE)));
        egui::Popup::menu(&resp).show(|ui| action_menu(app, ui, items));
        // Filtri principali (controllo segmentato).
        let seg = [(Filter::All, tx("Tutto", "All")), (Filter::Used, tx("Usati", "Used")), (Filter::Key, tx("Tonalità", "Key")), (Filter::Unused, tx("Non usato", "Unused"))];
        let labels: Vec<&str> = seg.iter().map(|x| x.1).collect();
        let selk = seg.iter().position(|x| x.0 == app.keys.ui.filter).unwrap_or(usize::MAX);
        let w: f32 = labels.iter().map(|l| ui.fonts_mut(|f| f.layout_no_wrap(l.to_string(), egui::FontId::proportional(12.5), col).size().x) + 22.0).sum::<f32>() + 4.0;
        let (sr, _) = ui.allocate_exact_size(egui::vec2(w, 22.0), egui::Sense::hover());
        if let Some(i) = pu::segmented_at(ui, sr, &labels, selk, "kw_seg") {
            app.keys.ui.filter = seg[i].0;
            app.keys.ui.pressed = None;
        }
        ui.add_space(6.0);
        for (f, l) in [(Filter::Customized, tx("Personalizzato", "Customized").to_string()), (Filter::MultiUsed, tx("Usato più volte", "Multi-Used").to_string()), (Filter::Conflicts, engine::tf!("Conflitti ({})", "Conflicts ({})", n_conf)), (Filter::Pressed, tx("Premuto", "Pressed").to_string())] {
            if ui.add(crate::theme::selb(ui, app.keys.ui.filter == f, l)).clicked() {
                app.keys.ui.filter = if app.keys.ui.filter == f { Filter::All } else { f };
                app.keys.ui.pressed = None;
            }
        }
        if app.keys.ui.filter == Filter::Pressed {
            ui.label(RichText::new(app.keys.ui.pressed.clone().unwrap_or_else(|| tx("Premi un tasto…", "Press a key…").into())).color(theme::ACCENT));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !app.keys.ui.search.is_empty() && ui.small_button("×").clicked() {
                app.keys.ui.search.clear();
            }
            let r = ui.add(egui::TextEdit::singleline(&mut app.keys.ui.search).hint_text(tx("Cerca comando da tastiera", "Search Key Commands")).desired_width(190.0));
            if r.lost_focus() && !app.keys.ui.search.trim().is_empty() {
                let s = app.keys.ui.search.trim().to_string();
                app.keys.ui.history.retain(|x| *x != s);
                app.keys.ui.history.push(s);
                app.keys.ui.history.truncate(20);
            }
            // Ricerche recenti (lente con freccia).
            crate::theme::menu_btn(ui, RichText::new("▾").size(10.0), |ui| {
                let h = app.keys.ui.history.clone();
                for s in h.iter().rev() {
                    if crate::theme::btn(ui, s).clicked() {
                        app.keys.ui.search = s.clone();
                        ui.close();
                    }
                }
                if h.is_empty() {
                    ui.label(RichText::new(tx("Nessuna ricerca recente", "No recent searches")).color(theme::TEXT_DIM));
                }
                ui.separator();
                if crate::theme::btn(ui, tx("Cancella", "Clear")).clicked() {
                    app.keys.ui.history.clear();
                    ui.close();
                }
            });
        });
    });
}

pub fn presets_menu(app: &mut SonoraApp, ui: &mut egui::Ui) {
    let mut sets = vec![PRESET_SONORA.to_string(), PRESET_LOGIC.to_string()];
    sets.extend(user_sets());
    for (i, s) in sets.iter().enumerate() {
        if i == 2 {
            ui.separator();
        }
        if ui.add(crate::theme::selb(ui, app.keys.ui.preset == *s, preset_label(s))).clicked() {
            if let Err(e) = load_preset(&mut app.keys, s) {
                app.status = e;
            }
            ui.close();
        }
    }
}

fn save_as(app: &mut SonoraApp, only_custom: bool) {
    let _ = std::fs::create_dir_all(sets_dir());
    let Some(p) = crate::ctlsurf::file_dialog().set_directory(sets_dir()).set_file_name(tx("Comandi personali.json", "My Key Commands.json")).add_filter(tx("Comandi da tastiera", "Key Commands"), &["json"]).save_file() else { return };
    let set = if only_custom { customized(&app.keys.map) } else { app.keys.map.iter().map(|(a, b)| (*a, b.clone())).collect() };
    match write_set(&p, set) {
        Ok(()) => {
            if !only_custom && p.parent() == Some(sets_dir().as_path()) {
                app.keys.ui.preset = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                app.keys.save();
            }
            app.status = tx("Set di comandi da tastiera salvato", "Key command set saved").into();
        }
        Err(e) => app.status = e,
    }
}

fn clash_dialog(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(c) = app.keys.ui.clash.clone() else { return };
    let mut done: Option<u8> = None;
    egui::Window::new(tx("Comando da tastiera già usato", "Key Command Already Used")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        let names: Vec<String> = c.others.iter().map(|a| a.label()).collect();
        ui.label(engine::tf!("«{}» è già assegnato a: {}.", "“{}” is already assigned to: {}.", c.binding.text(), names.join(", ")));
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                done = Some(0);
            }
            if crate::theme::btn(ui, tx("Sostituisci", "Replace")).clicked() {
                done = Some(1);
            }
            if crate::theme::btn(ui, "OK").clicked() {
                done = Some(2);
            }
        });
    });
    match done {
        Some(1) => {
            for a in &c.others {
                app.keys.map.insert(*a, None);
            }
            app.keys.map.insert(c.action, Some(c.binding));
            app.keys.save();
            app.keys.ui.clash = None;
        }
        Some(2) => {
            // Tiene anche l'assegnazione esistente (diventa un conflitto visibile nel filtro).
            app.keys.map.insert(c.action, Some(c.binding));
            app.keys.save();
            app.keys.ui.clash = None;
        }
        Some(_) => app.keys.ui.clash = None,
        None => {}
    }
}

fn pointer_tab(ui: &mut egui::Ui, search: &mut String) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(search).hint_text(tx("Cerca", "Search")).desired_width(220.0));
    });
    let q = search.to_lowercase();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let mut group = "";
        for p in crate::kcatalog::pointer_rows() {
            let name = tx(p.it, p.en);
            let how = tx(p.how_it, p.how_en);
            if !q.is_empty() && !name.to_lowercase().contains(&q) && !how.to_lowercase().contains(&q) {
                continue;
            }
            if p.group != group {
                group = p.group;
                ui.add_space(4.0);
                ui.label(RichText::new(crate::kcatalog::pointer_group_label(group)).strong());
            }
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                ui.add_sized([(ui.available_width() * 0.5).max(200.0), 18.0], egui::Label::new(name).truncate());
                ui.label(RichText::new(how).color(theme::ACCENT));
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_key_commands_have_no_conflicts() {
        let d = defaults_full();
        let c = conflicts(&d);
        assert!(c.is_empty(), "conflitti: {c:?}");
        // Il preset Logic convertito è a sua volta senza conflitti.
        assert!(conflicts(&keys::logic_preset()).is_empty());
        // Le azioni collegate al catalogo hanno quasi tutte un tasto.
        // Solo i comandi che in Logic 13 hanno un tasto (i comandi senza tasto in Logic, come i preset
        // dello Stem Splitter o gran parte del gruppo Browser, restano senza anche in Sonora).
        let linked: Vec<Action> = kcatalog::rows().iter().filter(|r| !r.mac.trim().is_empty()).filter_map(|r| r.action).collect();
        let with_key = linked.iter().filter(|a| d.get(a).cloned().flatten().is_some()).count();
        // Soglia euristica dell'80 % (sessione 25: catalogo della 13 con i tasti nuovi — Browser B,
        // Cerca nel browser ⌘F, Superficie sonora ⌘K, File di progetto O, Smart Control Y, Step
        // sequencer ⌘3, comandi del gruppo Browser e dello Step sequencer).
        eprintln!("copertura tasti: {with_key}/{}", linked.len());
        if with_key * 100 < linked.len() * 80 {
            for r in kcatalog::rows().iter().filter(|r| !r.mac.trim().is_empty() && r.action.is_some_and(|a| d.get(&a).cloned().flatten().is_none())) {
                eprintln!("SENZA TASTO\t{}\t{}\t{}\t{:?}", r.group, r.it, r.mac, r.action);
            }
        }
        assert!(with_key * 100 >= linked.len() * 80, "{with_key}/{}", linked.len());
    }

    #[test]
    fn initialize_import_and_filters() {
        let mut m = defaults_full();
        let k = Binding::new(Key::F5, false, false, false);
        m.insert(Action::Record, Some(k.clone()));
        m.insert(Action::Save, None);
        assert_eq!(customized(&m).len(), 2);
        // Inizializza non usati: torna solo Salva (il tasto tolto), Registra resta personalizzato.
        initialize(&mut m, 2, &[]);
        assert!(m[&Action::Save].is_some());
        assert_eq!(m[&Action::Record], Some(k.clone()));
        initialize(&mut m, 1, &[Action::Record]);
        assert_eq!(m, defaults_full());
        // Conflitto: stesso tasto su due azioni.
        m.insert(Action::Undo, m[&Action::Redo].clone());
        let c = conflicts(&m);
        assert!(c.contains(&Action::Undo) && c.contains(&Action::Redo));
        // Unisci: solo le assegnazioni personalizzate del set.
        let mut m = defaults_full();
        let set = vec![(Action::Record, Some(k.clone())), (Action::Save, keys::defaults().get(&Action::Save).cloned())];
        m.insert(Action::Save, None);
        import(&mut m, &set, 2, &[]);
        assert_eq!(m[&Action::Record], Some(k.clone()));
        assert!(m[&Action::Save].is_none(), "il tasto predefinito del set non sovrascrive");
        // Importa nella selezione.
        let mut m = defaults_full();
        import(&mut m, &[(Action::Record, Some(k.clone())), (Action::Save, None)], 1, &[Action::Save]);
        assert!(m[&Action::Save].is_none() && m[&Action::Record] != Some(k.clone()));
        // Filtri.
        let items = all_items();
        let conf = BTreeSet::new();
        let multi = multi_used(&m, &items);
        let n = |f| items.iter().filter(|(_, it)| passes(&m, it, f, &conf, &multi, Some("R"), &defaults_full())).count();
        assert_eq!(n(Filter::All), items.len());
        assert_eq!(n(Filter::Used) + n(Filter::Unused), items.len());
        assert!(n(Filter::Pressed) >= 1);
        assert!(n(Filter::MultiUsed) >= 1);
        // Elenco per gli appunti con intestazione e una riga per voce.
        let txt = clipboard_text(&m, &items[..5]);
        assert_eq!(txt.lines().count(), 6);
    }

    #[test]
    fn sets_roundtrip() {
        let dir = std::env::temp_dir().join(format!("sonora_kc_{}", std::process::id()));
        let p = dir.join("x.json");
        let set = vec![(Action::Record, Some(Binding::new(Key::F6, true, false, false)))];
        write_set(&p, set.clone()).unwrap();
        assert_eq!(read_set(&p).unwrap(), set);
        let _ = std::fs::remove_dir_all(dir);
    }
}
