//! Browser unico di Logic 13 (sessione 24): sostituisce Libreria e Browser Loop.
//!
//! Misure dall'AX `browser_*_2560x1396_IT.json` (pannello 622 pt da x 0, barra laterale 200) e dai
//! PNG `browser_*`: titolo «Browser» centrato a y +12, Collega alla selezione e Sostituisci sulla
//! selezione (34×24 a +536/+578), campo Cerca 560×24 a (10, +49) con il pulsante dei filtri a +578,
//! barra laterale con Tutto, Loop e one-Shot, Strumenti, Effetti, Preset di plugin, Libreria suoni
//! (righe 184×24 a x 8), posizioni e ricerche smart, «+» in fondo; a destra i filtri applicati, i
//! pulsanti Loop/One-shot, l'elenco dei risultati (righe 24) e in fondo «Ordinati per», volume
//! dell'anteprima e menu Altro.
//!
//! Comportamento dal manuale 13 («Find and use sounds in the Browser»): ricerca per parole chiave
//! («Nome contiene») e per tag (finestra Tutti i filtri), Collega alla selezione (la vista segue la
//! traccia selezionata: strumento → Strumenti, audio → Effetti), Sostituisci (carica la patch sulla
//! traccia selezionata), doppio clic = carica, posizioni personalizzate e ricerche smart.
//! La ricerca in linguaggio naturale («Suona come») e i suoni Splice non sono replicabili: Sonora
//! cerca per parole chiave e tag.

use crate::app::SonoraApp;
use crate::library::Patch;
use crate::looplib::{LoopEntry, LoopKind};
use crate::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};
use engine::lang::tx;
use serde::{Deserialize, Serialize};

pub const WIDTH: f32 = 622.0;

/// Larghezza all'apertura: 622 pt su una finestra di 2560 (audit 13), cioè circa il 24 % della
/// finestra; su schermi più piccoli resta in proporzione, così il Browser non copre la finestra.
pub fn default_width(window_w: f32) -> f32 {
    (window_w * WIDTH / 2560.0).clamp(380.0, WIDTH).round()
}
pub const SIDEBAR_W: f32 = 200.0;
const ROW_H: f32 = 24.0;
const SEL_BG: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3a);
const ROW_ALT: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1a);

/// Viste della barra laterale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum View {
    All,
    #[default]
    Loops,
    Instruments,
    Effects,
    Presets,
    /// Posizione personalizzata (indice).
    Location(usize),
    /// Ricerca smart (indice).
    Smart(usize),
}

/// Ricerca smart salvata: testo, tag e vista.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct SmartSearch {
    pub name: String,
    pub query: String,
    pub tags: Vec<String>,
    pub view: Option<View>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserState {
    pub view: View,
    pub query: String,
    pub tags: Vec<String>,
    /// Collega alla selezione (acceso di default, manuale 13).
    pub link: bool,
    /// Sostituisci sulla selezione: carica la patch scelta sulla traccia selezionata.
    pub replace: bool,
    /// Loop e one-Shot: None = tutti, Some(false) = Loop, Some(true) = One-shot.
    pub one_shot: Option<bool>,
    /// Ordina per: 0 pertinenza, 1 nome, 2 tipo, 3 contenuti utente, 4 preferiti, 5 ritmo, 6 misure, 7 tonalità.
    pub sort: u8,
    pub show_filters: bool,
    pub compact: bool,
    pub preview_on_select: bool,
    pub locations: Vec<std::path::PathBuf>,
    pub smart: Vec<SmartSearch>,
    /// Vista colonne (comando «Attiva/disattiva vista colonne», Logic 13): colonne Misure, Ritmo
    /// e Tonalità nell'elenco dei risultati.
    pub columns: bool,
    #[serde(skip)]
    pub selected: Option<String>,
    /// Il campo Cerca prende il fuoco al prossimo disegno (Cerca nel browser ⌘F).
    #[serde(skip)]
    pub focus_search: bool,
    /// Rinomina in corso (chiave dell'elemento, testo).
    #[serde(skip)]
    pub renaming: Option<(String, String)>,
    /// Ultima traccia seguita da Collega alla selezione (la vista cambia solo quando cambia la
    /// traccia selezionata, non a ogni fotogramma).
    #[serde(skip)]
    pub followed: Option<u64>,
}

impl Default for BrowserState {
    fn default() -> Self {
        BrowserState { view: View::Loops, query: String::new(), tags: Vec::new(), link: true, replace: false, one_shot: None, sort: 0, show_filters: false, compact: false, preview_on_select: true, locations: Vec::new(), smart: Vec::new(), columns: false, selected: None, focus_search: false, renaming: None, followed: None }
    }
}

/// Elemento dei risultati.
#[derive(Clone, Debug)]
pub enum Item {
    Loop(LoopEntry),
    Patch { patch: Patch, user: bool, effect: bool },
    Preset { plugin: String, name: String },
}

impl Item {
    pub fn name(&self) -> String {
        match self {
            Item::Loop(e) => e.name.clone(),
            Item::Patch { patch, .. } => patch.name.clone(),
            Item::Preset { name, .. } => name.clone(),
        }
    }
    pub fn key(&self) -> String {
        match self {
            Item::Loop(e) => e.path.to_string_lossy().into_owned(),
            Item::Patch { patch, .. } => format!("patch:{}:{}", patch.category, patch.name),
            Item::Preset { plugin, name } => format!("preset:{plugin}:{name}"),
        }
    }
    /// Tag di tipo della finestra Tutti i filtri.
    pub fn type_tag(&self) -> &'static str {
        match self {
            Item::Loop(e) if e.one_shot => tx("One-shot", "One-Shot"),
            Item::Loop(e) => match e.kind {
                LoopKind::Audio => tx("Loop audio", "Audio Loop"),
                LoopKind::Midi => tx("Loop MIDI", "MIDI Loop"),
                LoopKind::Pattern => tx("Loop motivo", "Pattern Loop"),
                LoopKind::SessionPlayer => tx("Loop Session Player", "Session Player Loop"),
            },
            Item::Patch { effect: false, .. } => tx("Patch strumento", "Instrument Patch"),
            Item::Patch { .. } => tx("Patch audio", "Audio Patch"),
            Item::Preset { .. } => tx("Preset di plugin", "Plug-in Preset"),
        }
    }
    /// Tutti i tag (tipo, strumento, genere, descrittori) ricavati dai metadati.
    pub fn tags(&self) -> Vec<String> {
        let mut v = vec![self.type_tag().to_string()];
        let text = match self {
            Item::Loop(e) => format!("{} {} {} {}", e.name, e.instrument, e.genre, e.moods.join(" ")),
            Item::Patch { patch, .. } => format!("{} {}", patch.name, patch.category),
            Item::Preset { plugin, name } => format!("{plugin} {name}"),
        }
        .to_lowercase();
        for (tag, keys) in TAG_KEYS {
            if keys.iter().any(|k| text.contains(k)) {
                v.push(tx(tag.0, tag.1).to_string());
            }
        }
        if let Item::Loop(e) = self {
            if e.favorite {
                v.push(tx("Preferiti", "Favorites").into());
            }
            if e.untagged {
                v.push(tx("I tuoi suoni", "Your Sounds").into());
            }
        }
        if let Item::Patch { user: true, .. } = self {
            v.push(tx("I tuoi suoni", "Your Sounds").into());
        }
        v
    }
}

/// Tag della finestra Tutti i filtri (Strumenti, Proprietà, Genere, Descrittori) con le parole che
/// li fanno riconoscere nei nomi e nei metadati di Sonora.
const TAG_KEYS: &[((&str, &str), &[&str])] = &[
    (("Piano", "Piano"), &["piano"]),
    (("Basso", "Bass"), &["bass", "basso"]),
    (("Percussioni", "Drums"), &["drum", "kit", "perc", "batter", "kick", "snare", "hat"]),
    (("Synth", "Synth"), &["synth", "lead", "pad", "arp"]),
    (("Tastiera", "Keyboard"), &["keys", "organ", "organo", "e-piano", "tastier", "clav"]),
    (("Mallet", "Mallet"), &["mallet", "vibra", "marimba", "bell"]),
    (("Archi", "Strings"), &["string", "archi", "violin", "cello"]),
    (("Voce", "Vocals"), &["vox", "vocal", "voce", "choir", "coro"]),
    (("Effetti sonori", "Sound Effects"), &["fx", "riser", "impact", "sweep"]),
    (("Acustica", "Acoustic"), &["acoustic", "acustic"]),
    (("Elettrico", "Electric"), &["electric", "elettric"]),
    (("Elettronico", "Electronic"), &["electro", "elettron", "808", "edm"]),
    (("Musica elettronica", "Electronic"), &["electronic", "edm", "elettronica"]),
    (("House", "House"), &["house"]),
    (("Techno", "Techno"), &["techno"]),
    (("Hip Hop", "Hip Hop"), &["hip hop", "hiphop", "trap"]),
    (("R&B", "R&B"), &["r&b", "rnb", "soul"]),
    (("Rock", "Rock"), &["rock"]),
    (("Ambiente", "Ambient"), &["ambient", "ambiente"]),
    (("Blues", "Blues"), &["blues"]),
    (("Freddo", "Cool"), &["cold", "cool", "fredd"]),
    (("Caldo", "Warm"), &["warm", "cald"]),
    (("Chiaro", "Bright"), &["bright", "chiar"]),
    (("Scuro", "Dark"), &["dark", "scur"]),
];

/// Gruppi della finestra Tutti i filtri: (titolo, tag).
pub fn filter_groups() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        ("", vec![tx("Preferiti", "Favorites"), tx("I tuoi suoni", "Your Sounds")]),
        (tx("Tipo", "Type"), vec![tx("Loop audio", "Audio Loop"), tx("One-shot", "One-Shot"), tx("Loop MIDI", "MIDI Loop"), tx("Loop motivo", "Pattern Loop"), tx("Loop Session Player", "Session Player Loop"), tx("Patch strumento", "Instrument Patch"), tx("Patch audio", "Audio Patch"), tx("Patch aux", "Aux Patch")]),
        (tx("Strumenti", "Instruments"), vec![tx("Piano", "Piano"), tx("Basso", "Bass"), tx("Percussioni", "Drums"), tx("Synth", "Synth"), tx("Tastiera", "Keyboard"), tx("Mallet", "Mallet"), tx("Archi", "Strings"), tx("Voce", "Vocals"), tx("Effetti sonori", "Sound Effects")]),
        (tx("Proprietà", "Properties"), vec![tx("Acustica", "Acoustic"), tx("Elettrico", "Electric"), tx("Elettronico", "Electronic")]),
        (tx("Genere", "Genre"), vec![tx("Musica elettronica", "Electronic"), tx("House", "House"), tx("Techno", "Techno"), tx("Hip Hop", "Hip Hop"), tx("R&B", "R&B"), tx("Rock", "Rock"), tx("Ambiente", "Ambient"), tx("Blues", "Blues")]),
        (tx("Descrittori", "Descriptors"), vec![tx("Freddo", "Cool"), tx("Caldo", "Warm"), tx("Chiaro", "Bright"), tx("Scuro", "Dark")]),
    ]
}

/// Tutti gli elementi di una vista (prima della ricerca).
pub fn items(app: &SonoraApp, view: View) -> Vec<Item> {
    let mut v = Vec::new();
    let loops = || app.loops.loops.iter().cloned().map(Item::Loop);
    let patches = |effect: bool| {
        let mut out: Vec<Item> = crate::library::factory().into_iter().map(|p| (p, false)).chain(crate::library::user_patches().into_iter().map(|p| (p, true))).filter(|(p, _)| matches!(p.instrument, engine::Instrument::Audio(_)) == effect).map(|(patch, user)| Item::Patch { patch, user, effect }).collect();
        out.sort_by_key(|i| i.name().to_lowercase());
        out
    };
    match view {
        View::All => {
            v.extend(loops());
            v.extend(patches(false));
            v.extend(patches(true));
        }
        View::Loops => v.extend(loops()),
        View::Instruments => v.extend(patches(false)),
        View::Effects => v.extend(patches(true)),
        View::Presets => {
            // Preset del plug-in nel primo slot della traccia selezionata.
            if let Some(t) = app.selected_track.and_then(|t| app.project.track(t)) {
                if let Some(p) = t.inserts.first() {
                    let dir = crate::pluginwin::preset_dir(app, &p.name);
                    v.extend(crate::pluginwin::list_presets(&dir).into_iter().map(|name| Item::Preset { plugin: p.name.clone(), name }));
                }
            }
        }
        View::Location(i) => {
            if let Some(dir) = app.br13.locations.get(i) {
                v.extend(app.loops.loops.iter().filter(|l| l.path.starts_with(dir)).cloned().map(Item::Loop));
            }
        }
        View::Smart(i) => {
            if let Some(s) = app.br13.smart.get(i) {
                return search(items(app, s.view.unwrap_or(View::All)), &s.query, &s.tags, None);
            }
        }
    }
    v
}

/// Filtra per parole chiave («Nome contiene» e tag) e per tag scelti.
pub fn search(all: Vec<Item>, query: &str, tags: &[String], one_shot: Option<bool>) -> Vec<Item> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(|s| s.to_string()).collect();
    all.into_iter()
        .filter(|it| {
            if let (Some(os), Item::Loop(e)) = (one_shot, it) {
                if e.one_shot != os {
                    return false;
                }
            }
            let t = it.tags();
            let tl: Vec<String> = t.iter().map(|x| x.to_lowercase()).collect();
            let name = it.name().to_lowercase();
            tags.iter().all(|g| t.contains(g)) && words.iter().all(|w| name.contains(w.as_str()) || tl.iter().any(|x| x.contains(w.as_str())))
        })
        .collect()
}

/// Ordina i risultati (Altro ▸ Ordina per).
pub fn sort(v: &mut [Item], how: u8) {
    match how {
        1 => v.sort_by_key(|i| i.name().to_lowercase()),
        2 => v.sort_by_key(|i| i.type_tag()),
        3 => v.sort_by_key(|i| !i.tags().iter().any(|t| t == tx("I tuoi suoni", "Your Sounds"))),
        4 => v.sort_by_key(|i| !matches!(i, Item::Loop(e) if e.favorite)),
        5 => v.sort_by(|a, b| {
            let t = |i: &Item| if let Item::Loop(e) = i { e.tempo } else { 0.0 };
            t(a).partial_cmp(&t(b)).unwrap_or(std::cmp::Ordering::Equal)
        }),
        6 => v.sort_by_key(|i| if let Item::Loop(e) = i { e.beats } else { 0 }),
        7 => v.sort_by_key(|i| if let Item::Loop(e) = i { e.key.unwrap_or(99) } else { 99 }),
        _ => {}
    }
}

/// Collega alla selezione: con una traccia di strumento selezionata la vista diventa Strumenti, con
/// una traccia audio Effetti (manuale 13: «Link the Browser view to the selected track»).
pub fn follow_selection(app: &mut SonoraApp) {
    let sel = app.selected_track;
    if sel == app.br13.followed {
        return;
    }
    app.br13.followed = sel;
    if !app.br13.link || !matches!(app.br13.view, View::Instruments | View::Effects | View::All) {
        return;
    }
    if let Some(t) = sel.and_then(|t| app.project.track(t)) {
        app.br13.view = if t.is_audio() { View::Effects } else { View::Instruments };
    }
}

/// Carica un elemento: patch sulla traccia selezionata, loop sulla traccia selezionata alla testina.
pub fn load(app: &mut SonoraApp, it: &Item) {
    match it {
        Item::Patch { patch, .. } => {
            if let Some(t) = app.selected_track {
                crate::library::apply_patch(app, t, patch);
                app.status = engine::tf!("Patch «{}» caricata", "Patch “{}” loaded", patch.name);
            }
        }
        Item::Loop(e) => {
            let at = app.position().max(0.0) as u64;
            let track = app.selected_track;
            let key = app.loopb.play_key;
            let lvl = app.loopb.auto_level;
            app.add_loop(e, track, at, key, lvl);
        }
        Item::Preset { plugin, name } => {
            app.status = engine::tf!("Preset «{}» di {}: aprilo dalla finestra del plug-in", "Preset “{}” of {}: load it from the plug-in window", name, plugin);
        }
    }
}

fn icon_for(p: &egui::Painter, c: egui::Pos2, view: View, col: Color32) {
    let s = Stroke::new(1.3, col);
    match view {
        View::All => {
            for (dx, dy) in [(-3.5, -3.5), (3.5, -3.5), (-3.5, 3.5), (3.5, 3.5)] {
                p.rect_stroke(Rect::from_center_size(c + vec2(dx, dy), vec2(5.0, 5.0)), 1.0, s, egui::StrokeKind::Middle);
            }
        }
        View::Loops => {
            p.circle_stroke(c, 6.0, s);
            p.line_segment([c + vec2(-2.0, 0.0), c + vec2(2.0, 0.0)], s);
        }
        View::Instruments => {
            p.rect_stroke(Rect::from_center_size(c, vec2(14.0, 9.0)), 1.5, s, egui::StrokeKind::Middle);
            for x in [-3.5f32, 0.0, 3.5] {
                p.line_segment([c + vec2(x, -4.5), c + vec2(x, 1.0)], s);
            }
        }
        View::Effects => {
            p.circle_filled(c, 6.0, col);
            p.circle_filled(c + vec2(2.0, -2.0), 2.0, theme::PANEL);
        }
        View::Presets => {
            for y in [-4.0f32, 0.0, 4.0] {
                p.line_segment([c + vec2(-6.0, y), c + vec2(6.0, y)], s);
            }
        }
        View::Location(_) => {
            p.rect_stroke(Rect::from_center_size(c + vec2(0.0, 1.0), vec2(14.0, 10.0)), 2.0, s, egui::StrokeKind::Middle);
            p.line_segment([c + vec2(-7.0, -4.0), c + vec2(-2.0, -4.0)], s);
        }
        View::Smart(_) => {
            p.circle_stroke(c, 5.0, s);
            p.circle_filled(c, 1.5, col);
        }
    }
}

/// Pulsante quadrato 34×24 della barra del Browser (blu se acceso).
fn square_btn(ui: &mut Ui, r: Rect, on: bool, enabled: bool, id: &str, paint: impl FnOnce(&egui::Painter, egui::Pos2, Color32)) -> egui::Response {
    let resp = ui.interact(r, egui::Id::unique(id), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(7), if on { theme::BLUE_ON } else { theme::WIDGET_BG });
    paint(p, r.center(), if enabled { Color32::WHITE } else { Color32::from_gray(0x60) });
    resp
}

/// Il Browser (pannello a sinistra, 622 pt).
pub fn show(app: &mut SonoraApp, ui: &mut Ui) {
    follow_selection(app);
    if !app.loops.loaded {
        let dirs = app.br13.locations.clone();
        app.loops.reload(&dirs);
    }
    crate::loopbrowser::poll(app);
    let full = ui.max_rect();
    // Un clic nel Browser gli dà il fuoco della tastiera (↩ / ⌘↩ del gruppo Browser).
    if ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| full.contains(p))) {
        app.kfocus = "browser";
    }
    // Il layout interno segue la larghezza (all'apertura ~24 % della finestra, 380…622 pt):
    // barra laterale in proporzione (200 pt a 622), controlli dei risultati centrati o ancorati
    // a destra, niente che esca dal bordo del pannello.
    let side_w = layout_side_w(full.width());
    let p = ui.painter().clone();
    p.rect_filled(full, 0.0, theme::PANEL);
    let (l, t) = (full.left(), full.top());
    // Titolo e pulsanti Collega/Sostituisci.
    p.text(pos2(full.center().x, t + 20.0), Align2::CENTER_CENTER, "Browser", FontId::new(13.0, egui::FontFamily::Name("bold".into())), Color32::WHITE);
    let link_r = Rect::from_min_size(pos2(full.right() - 86.0, t + 8.0), vec2(34.0, 24.0));
    let rep_r = Rect::from_min_size(pos2(full.right() - 44.0, t + 8.0), vec2(34.0, 24.0));
    let link = app.br13.link;
    if square_btn(ui, link_r, link, true, "br13_link", |p, c, col| {
        p.circle_stroke(c + vec2(-3.0, 2.0), 3.5, Stroke::new(1.4, col));
        p.circle_stroke(c + vec2(3.0, -2.0), 3.5, Stroke::new(1.4, col));
    })
    .on_hover_text(tx("Collegamento alla selezione", "Link to Selection"))
    .clicked()
    {
        app.br13.link = !app.br13.link;
    }
    let can_replace = app.selected_track.is_some() && matches!(app.br13.view, View::Instruments | View::Effects | View::All);
    if square_btn(ui, rep_r, app.br13.replace, can_replace, "br13_replace", |p, c, col| {
        p.rect_stroke(Rect::from_center_size(c + vec2(-2.0, -1.5), vec2(9.0, 7.0)), 1.5, Stroke::new(1.3, col), egui::StrokeKind::Middle);
        p.rect_filled(Rect::from_center_size(c + vec2(2.0, 2.0), vec2(9.0, 7.0)), 1.5, col);
    })
    .on_hover_text(tx("Sostituisci sulla selezione", "Replace on Selection"))
    .clicked()
    {
        app.br13.replace = !app.br13.replace;
    }
    // Campo Cerca (560×24 a +10, +49) e pulsante dei filtri.
    let sr = Rect::from_min_size(pos2(l + 10.0, t + 49.0), vec2(full.width() - 62.0, 24.0));
    p.rect_filled(sr, CornerRadius::same(7), theme::WIDGET_BG);
    p.circle_stroke(sr.left_center() + vec2(12.0, -1.0), 4.0, Stroke::new(1.2, Color32::from_gray(0xb0)));
    p.line_segment([sr.left_center() + vec2(15.0, 2.0), sr.left_center() + vec2(18.0, 5.0)], Stroke::new(1.2, Color32::from_gray(0xb0)));
    // Linea scura sotto la riga di ricerca (PNG: y +82) e testo «Cerca» a +24.
    p.line_segment([pos2(l, t + 82.5), pos2(full.right(), t + 82.5)], Stroke::new(1.0, Color32::from_rgb(0x1a, 0x1a, 0x1a)));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(sr.min + vec2(22.0, 3.0), sr.max - vec2(8.0, 3.0))));
    let te = child.add(egui::TextEdit::singleline(&mut app.br13.query).id(egui::Id::unique("br13_search")).frame(egui::Frame::NONE).hint_text(tx("Cerca", "Search")).desired_width(sr.width() - 40.0));
    if std::mem::take(&mut app.br13.focus_search) {
        te.request_focus();
    }
    if te.lost_focus() && child.input(|i| i.key_pressed(egui::Key::Enter)) {
        // Invio = «Nome contiene» (la ricerca «Suona come» non è replicabile).
    }
    let fr = Rect::from_min_size(pos2(full.right() - 44.0, t + 49.0), vec2(34.0, 24.0));
    if square_btn(ui, fr, app.br13.show_filters || !app.br13.tags.is_empty(), true, "br13_filters", |p, c, col| {
        for (k, w) in [10.0f32, 7.0, 4.0].iter().enumerate() {
            let y = c.y - 3.5 + k as f32 * 3.5;
            p.line_segment([pos2(c.x - w / 2.0, y), pos2(c.x + w / 2.0, y)], Stroke::new(1.3, col));
        }
    })
    .on_hover_text(tx("Mostra tutti i filtri", "Show All Filters"))
    .clicked()
    {
        app.br13.show_filters = !app.br13.show_filters;
    }
    // Barra laterale.
    let side = Rect::from_min_max(pos2(l, t + 82.0), pos2(l + side_w, full.bottom()));
    let row_w = side_w - 16.0;
    p.line_segment([pos2(side.right() + 0.5, side.top()), pos2(side.right() + 0.5, side.bottom())], Stroke::new(1.0, Color32::BLACK));
    let entries: [(View, &str, f32); 5] = [(View::All, tx("Tutto", "All"), 8.0), (View::Loops, tx("Loop e one-Shot", "Loops & One-Shots"), 44.0), (View::Instruments, tx("Strumenti", "Instruments"), 70.0), (View::Effects, tx("Effetti", "Effects"), 96.0), (View::Presets, tx("Preset di plugin", "Plug-in Presets"), 141.0)];
    for (v, label, dy) in entries {
        let r = Rect::from_min_size(pos2(l + 8.0, side.top() + dy), vec2(row_w, 24.0));
        let resp = ui.interact(r, egui::Id::unique(("br13_side", label)), Sense::click());
        if app.br13.view == v {
            p.rect_filled(r, CornerRadius::same(7), SEL_BG);
        }
        icon_for(&p, r.left_center() + vec2(14.0, 0.0), v, Color32::from_gray(0xe0));
        p.with_clip_rect(r).text(r.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(13.0), Color32::from_gray(0xe0));
        if resp.clicked() {
            app.br13.view = v;
            if matches!(v, View::Loops | View::Presets) {
                app.br13.replace = false;
            }
        }
    }
    for y in [side.top() + 36.0, side.top() + 131.0, side.top() + 176.0] {
        p.line_segment([pos2(l + 12.0, y), pos2(l + side_w - 12.0, y)], Stroke::new(1.0, Color32::from_gray(0x3a)));
    }
    let lib_r = Rect::from_min_size(pos2(l + 8.0, side.top() + 186.0), vec2(row_w, 24.0));
    p.rect_stroke(Rect::from_center_size(lib_r.left_center() + vec2(14.0, 0.0), vec2(12.0, 12.0)), 2.0, Stroke::new(1.3, Color32::from_gray(0xe0)), egui::StrokeKind::Middle);
    p.with_clip_rect(lib_r).text(lib_r.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER, tx("Libreria suoni", "Sound Library"), FontId::proportional(13.0), Color32::from_gray(0xe0));
    if ui.interact(lib_r, egui::Id::unique("br13_soundlib"), Sense::click()).clicked() {
        app.status = tx("Sonora non scarica pacchetti di suoni: aggiungi le tue cartelle con «+» ▸ Aggiungi posizione", "Sonora does not download sound packs: add your folders with “+” ▸ Add Location").into();
    }
    // Posizioni e ricerche smart dell'utente.
    let mut y = side.top() + 222.0;
    let locs: Vec<String> = app.br13.locations.iter().map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).collect();
    let smarts: Vec<String> = app.br13.smart.iter().map(|s| s.name.clone()).collect();
    for (k, name) in locs.iter().enumerate().map(|(k, n)| (View::Location(k), n)).chain(smarts.iter().enumerate().map(|(k, n)| (View::Smart(k), n))) {
        let r = Rect::from_min_size(pos2(l + 8.0, y), vec2(row_w, 24.0));
        let resp = ui.interact(r, egui::Id::unique(("br13_user", name.as_str(), y as i32)), Sense::click());
        if app.br13.view == k {
            p.rect_filled(r, CornerRadius::same(7), SEL_BG);
        }
        icon_for(&p, r.left_center() + vec2(14.0, 0.0), k, Color32::from_gray(0xe0));
        p.with_clip_rect(r).text(r.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(13.0), Color32::from_gray(0xe0));
        if resp.clicked() {
            app.br13.view = k;
        }
        resp.context_menu(|ui| {
            if crate::theme::btn(ui, tx("Rimuovi", "Remove")).clicked() {
                match k {
                    View::Location(i) => {
                        app.br13.locations.remove(i);
                    }
                    View::Smart(i) => {
                        app.br13.smart.remove(i);
                    }
                    _ => {}
                }
                app.br13.view = View::All;
                ui.close();
            }
        });
        y += 26.0;
    }
    // «+»: Aggiungi posizione / Aggiungi ricerca smart (locale_IT_browser_piu.json).
    let plus = Rect::from_min_size(pos2(l + 8.0, full.bottom() - 32.0), vec2(34.0, 24.0));
    let pr = square_btn(ui, plus, false, true, "br13_plus", |p, c, col| {
        p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], Stroke::new(1.4, col));
        p.line_segment([c + vec2(0.0, -5.0), c + vec2(0.0, 5.0)], Stroke::new(1.4, col));
    });
    egui::Popup::menu(&pr).show(|ui| {
        if crate::theme::btn(ui, tx("Aggiungi posizione", "Add Location")).clicked() {
            if let Some(d) = crate::ctlsurf::file_dialog().pick_folder() {
                add_location(app, d);
            }
            ui.close();
        }
        if crate::theme::btn(ui, tx("Aggiungi ricerca smart", "Add Smart Search")).clicked() {
            add_smart(app);
            ui.close();
        }
    });
    // Risultati.
    let res = Rect::from_min_max(pos2(side.right() + 1.0, side.top()), full.max);
    let mut list = search(items(app, app.br13.view), &app.br13.query, &app.br13.tags, if app.br13.view == View::Loops { app.br13.one_shot } else { None });
    sort(&mut list, app.br13.sort);
    // Filtri applicati (riga a +8) con la x per toglierli.
    let mut cx = res.left() + 10.0;
    let mut remove: Option<usize> = None;
    let chips: Vec<String> = (!app.br13.query.is_empty()).then(|| app.br13.query.clone()).into_iter().chain(app.br13.tags.iter().cloned()).collect();
    let chips_right = res.right() - 34.0;
    for (k, c) in chips.iter().enumerate() {
        let w = (p.layout_no_wrap(c.clone(), FontId::proportional(12.0), Color32::WHITE).size().x + 26.0).min(chips_right - cx);
        if w < 40.0 {
            // Non c'è più spazio: «+N» per i filtri restanti.
            p.text(pos2(cx, res.top() + 20.0), Align2::LEFT_CENTER, format!("+{}", chips.len() - k), FontId::proportional(12.0), Color32::from_gray(0xb0));
            break;
        }
        let r = Rect::from_min_size(pos2(cx, res.top() + 8.0), vec2(w, 24.0));
        p.rect_filled(r, CornerRadius::same(7), theme::WIDGET_BG);
        p.with_clip_rect(r.shrink(2.0)).text(r.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, c, FontId::proportional(12.0), Color32::WHITE);
        p.circle_stroke(r.left_center() + vec2(9.0, -1.0), 3.5, Stroke::new(1.1, Color32::from_gray(0xc0)));
        if ui.interact(r, egui::Id::unique(("br13_chip", k)), Sense::click()).on_hover_text(tx("Rimuove il filtro", "Removes the filter")).clicked() {
            remove = Some(k);
        }
        cx += w + 6.0;
    }
    if !chips.is_empty() {
        let xr = Rect::from_center_size(pos2(res.right() - 18.0, res.top() + 20.0), vec2(14.0, 14.0));
        p.circle_filled(xr.center(), 7.0, Color32::from_gray(0xa0));
        p.line_segment([xr.center() + vec2(-3.0, -3.0), xr.center() + vec2(3.0, 3.0)], Stroke::new(1.4, theme::PANEL));
        p.line_segment([xr.center() + vec2(3.0, -3.0), xr.center() + vec2(-3.0, 3.0)], Stroke::new(1.4, theme::PANEL));
        if ui.interact(xr, egui::Id::unique("br13_clear"), Sense::click()).clicked() {
            app.br13.query.clear();
            app.br13.tags.clear();
        }
    }
    if let Some(k) = remove {
        if !app.br13.query.is_empty() && k == 0 {
            app.br13.query.clear();
        } else {
            let i = if app.br13.query.is_empty() { k } else { k - 1 };
            if i < app.br13.tags.len() {
                app.br13.tags.remove(i);
            }
        }
    }
    let mut list_top = res.top() + 82.0 - 82.0 + 41.0;
    if app.br13.view == View::Loops {
        // Pulsanti Loop / One-shot (51 e 79 a +145/+197 dalla colonna, y +49): un'unica pillola
        // segmentata (AX 346…477) centrata nella colonna dei risultati (421 pt a 622: 145 + 131/2
        // = 210,5 ≈ 421/2), così resta dentro il pannello anche quando il Browser è stretto.
        let px = pill_x(res.left(), res.width());
        p.rect_filled(Rect::from_min_size(pos2(px, res.top() + 49.0), vec2(131.0, 24.0)), CornerRadius::same(7), theme::WIDGET_BG);
        for (k, (label, w, x)) in [(tx("Loop", "Loops"), 51.0, 0.0), (tx("One-shot", "One-Shots"), 79.0, 52.0)].into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(px + x, res.top() + 49.0), vec2(w, 24.0));
            let on = app.br13.one_shot == Some(k == 1);
            if on {
                p.rect_filled(r, CornerRadius::same(7), theme::BLUE_ON);
            }
            p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.0), Color32::WHITE);
            if ui.interact(r, egui::Id::unique(("br13_ls", k)), Sense::click()).clicked() {
                app.br13.one_shot = if on { None } else { Some(k == 1) };
            }
        }
        list_top = res.top() + 82.0;
    }
    let list_r = Rect::from_min_max(pos2(res.left(), list_top), pos2(res.right(), res.bottom() - 41.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list_r));
    child.set_clip_rect(list_r.intersect(ui.clip_rect()));
    let mut load_now: Option<Item> = None;
    let mut preview_now: Option<LoopEntry> = None;
    egui::ScrollArea::vertical().id_salt("br13_list").auto_shrink([false, false]).show_rows(&mut child, ROW_H, list.len().max(1), |ui, range| {
        if list.is_empty() {
            let (r, _) = ui.allocate_exact_size(vec2(list_r.width(), ROW_H), Sense::hover());
            ui.painter().text(r.left_center() + vec2(32.0, 0.0), Align2::LEFT_CENTER, tx("Nessun risultato", "No results"), FontId::proportional(12.0), Color32::from_gray(0x90));
            // Righe alternate anche senza risultati (PNG browser_*).
            let mut y = r.bottom();
            let mut k = 1;
            while y < list_r.bottom() {
                if k % 2 == 1 {
                    ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), ROW_H)), 0.0, ROW_ALT);
                }
                y += ROW_H;
                k += 1;
            }
            return;
        }
        for i in range {
            let it = &list[i];
            let (r, resp) = ui.allocate_exact_size(vec2(list_r.width(), ROW_H), Sense::click_and_drag());
            let key = it.key();
            let sel = app.br13.selected.as_deref() == Some(key.as_str());
            ui.painter().rect_filled(r, 0.0, if sel { theme::BLUE_ON } else if i % 2 == 1 { ROW_ALT } else { theme::PANEL });
            let col = match it {
                Item::Loop(e) => e.kind.color(),
                Item::Patch { effect: false, .. } => Color32::from_rgb(0x5c, 0xc0, 0x5c),
                Item::Patch { .. } => Color32::from_rgb(0x4a, 0x90, 0xe2),
                Item::Preset { .. } => Color32::from_gray(0xa0),
            };
            ui.painter().rect_filled(Rect::from_center_size(r.left_center() + vec2(18.0, 0.0), vec2(13.0, 13.0)), 3.0, col);
            let renaming = app.br13.renaming.as_ref().is_some_and(|(k, _)| *k == key);
            if renaming {
                let mut txt = app.br13.renaming.as_ref().map(|x| x.1.clone()).unwrap_or_default();
                let er = Rect::from_min_max(r.left_top() + vec2(29.0, 2.0), r.right_bottom() - vec2(8.0, 2.0));
                let te = ui.put(er, egui::TextEdit::singleline(&mut txt).id(egui::Id::unique("br13_rename")));
                te.request_focus();
                if let Some(x) = app.br13.renaming.as_mut() {
                    x.1 = txt.clone();
                }
                if te.lost_focus() {
                    let ok = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ok {
                        rename_item(app, it, &txt);
                    }
                    app.br13.renaming = None;
                }
            } else {
                ui.painter().with_clip_rect(r).text(r.left_center() + vec2(31.0, 0.0), Align2::LEFT_CENTER, it.name(), FontId::proportional(12.0), Color32::WHITE);
            }
            if let (true, Item::Loop(e)) = (app.br13.columns, it) {
                // Vista colonne: Misure · Ritmo · Tonalità a destra.
                let key_s = e.key.map(|k| crate::piano::note_name(60 + k).trim_end_matches(char::is_numeric).to_string()).unwrap_or_default();
                for (dx, t) in [(150.0, format!("{}", e.beats)), (100.0, format!("{:.0}", e.tempo)), (60.0, key_s)] {
                    if r.width() > 260.0 {
                        ui.painter().text(r.right_center() - vec2(dx, 0.0), Align2::RIGHT_CENTER, t, FontId::proportional(11.0), Color32::from_gray(0x90));
                    }
                }
            }
            if let Item::Loop(e) = it {
                if e.beats > 0 && !app.br13.columns {
                    ui.painter().text(r.right_center() - vec2(40.0, 0.0), Align2::RIGHT_CENTER, format!("{}", e.beats), FontId::proportional(11.0), Color32::from_gray(0x90));
                }
                if e.favorite {
                    ui.painter().text(r.right_center() - vec2(14.0, 0.0), Align2::CENTER_CENTER, "♥", FontId::proportional(11.0), Color32::from_gray(0xc0));
                }
            }
            if resp.clicked() {
                app.br13.selected = Some(key.clone());
                if let (true, Item::Loop(e)) = (app.br13.preview_on_select, it) {
                    preview_now = Some(e.clone());
                }
                // Sostituisci acceso: la patch scelta va subito sulla traccia selezionata.
                if app.br13.replace && matches!(it, Item::Patch { .. }) {
                    load_now = Some(it.clone());
                }
            }
            if resp.double_clicked() {
                load_now = Some(it.clone());
            }
        }
    });
    if let Some(it) = load_now {
        load(app, &it);
    }
    if let Some(e) = preview_now {
        crate::loopbrowser::play(app, &e);
    }
    // In fondo: «Ordinati per», volume dell'anteprima, Altro.
    let sorts = [tx("Pertinenza", "Relevance"), tx("Nome", "Name"), tx("Tipo", "Type"), tx("Contenuti utente", "User Content"), tx("Preferiti", "Favorites"), tx("Ritmo", "Tempo"), tx("Misure", "Bars"), tx("Tonalità", "Key")];
    let by = res.bottom() - 34.0;
    let sg = p.layout_no_wrap(tx("Ordinati per: ", "Sorted by: ").to_string(), FontId::proportional(11.0), Color32::from_gray(0x90));
    let sw = sg.size().x;
    // Il testo non passa sotto i pulsanti volume/Altro (a −86 dal bordo destro).
    let pf = p.with_clip_rect(Rect::from_min_max(pos2(res.left(), by - 2.0), pos2(res.right() - 90.0, res.bottom())));
    pf.galley(pos2(res.left() + 10.0, by), sg, Color32::from_gray(0x90));
    pf.text(pos2(res.left() + 10.0 + sw, by), Align2::LEFT_TOP, sorts[app.br13.sort.min(7) as usize], FontId::new(11.0, egui::FontFamily::Name("bold".into())), Color32::WHITE);
    pf.text(pos2(res.left() + 10.0, by + 14.0), Align2::LEFT_TOP, engine::tf!("{} elementi", "{} items", list.len()), FontId::proportional(11.0), Color32::from_gray(0x90));
    let more = Rect::from_min_size(pos2(res.right() - 44.0, res.bottom() - 32.0), vec2(34.0, 24.0));
    let mr = square_btn(ui, more, false, true, "br13_more", |p, c, col| {
        for dx in [-5.0f32, 0.0, 5.0] {
            p.circle_filled(c + vec2(dx, 0.0), 1.4, col);
        }
    });
    egui::Popup::menu(&mr).show(|ui| more_menu(app, ui, &sorts));
    let vol = Rect::from_min_size(pos2(res.right() - 86.0, res.bottom() - 32.0), vec2(34.0, 24.0));
    let v = app.loopb.volume;
    let vr = square_btn(ui, vol, false, true, "br13_vol", |p, c, col| {
        p.add(egui::Shape::convex_polygon(vec![c + vec2(-6.0, -2.0), c + vec2(-3.0, -2.0), c + vec2(1.0, -5.0), c + vec2(1.0, 5.0), c + vec2(-3.0, 2.0), c + vec2(-6.0, 2.0)], col, Stroke::NONE));
        p.circle_stroke(c + vec2(1.0, 0.0), 5.0 * v.clamp(0.2, 1.0), Stroke::new(1.0, col));
    });
    egui::Popup::menu(&vr).show(|ui| {
        ui.add(egui::Slider::new(&mut app.loopb.volume, 0.0..=1.0).show_value(false));
    });
    if app.br13.show_filters {
        filters_popover(app, ui.ctx(), pos2(full.right() - 10.0, t + 8.0));
    }
}

/// Menu Altro (locale_IT_browser_Altro.json).
fn more_menu(app: &mut SonoraApp, ui: &mut Ui, sorts: &[&str; 8]) {
    let _ = crate::theme::btn(ui, tx("Mostra attributi", "Show Attributes"));
    crate::theme::check_box(ui, &mut app.br13.preview_on_select, tx("Riproduci anteprima con selezione", "Preview on Selection"));
    crate::theme::menu_btn(ui, tx("Ordina per", "Sort By"), |ui| {
        for (k, s) in sorts.iter().enumerate() {
            if k == 1 {
                ui.separator();
            }
            crate::theme::sel_value(ui, &mut app.br13.sort, k as u8, *s);
        }
        ui.separator();
        ui.add_enabled(false, crate::theme::btnw(ui, tx("Crescente", "Ascending")));
        ui.add_enabled(false, crate::theme::btnw(ui, tx("Decrescente", "Descending")));
    });
    ui.separator();
    ui.add_enabled(false, crate::theme::btnw(ui, tx("Loop e one-Shot", "Loops & One-Shots")));
    crate::theme::check_box(ui, &mut app.loopb.show_waveform, tx("Mostra forma d’onda", "Show Waveform"));
    crate::theme::menu_btn(ui, tx("Impostazioni ripetizione", "Playback Settings"), |ui| {
        let mut pk = app.loopb.play_key == crate::looplib::PlayKey::Project;
        if crate::theme::check_box(ui, &mut pk, tx("Usa tonalità del progetto", "Use Project Key")).changed() {
            app.loopb.play_key = if pk { crate::looplib::PlayKey::Project } else { crate::looplib::PlayKey::Original };
        }
        crate::theme::check_box(ui, &mut app.loopb.untagged_project_tempo, tx("Usa ritmo del progetto", "Use Project Tempo"));
        crate::theme::check_box(ui, &mut app.loopb.auto_level, tx("Regola automaticamente", "Auto Level"));
    });
    crate::theme::menu_btn(ui, tx("Ripeti accordi", "Chord Playback"), |ui| {
        for (k, l) in [tx("Mantieni accordi regione durante l’importazione", "Keep Region Chords on Import"), tx("Sostituisci gli accordi globali con gli accordi della regione", "Replace Global Chords with Region Chords"), tx("Automatico", "Automatic")].into_iter().enumerate() {
            crate::theme::sel_value(ui, &mut app.loopb.chords_mode, k as u8, l);
        }
    });
    ui.separator();
    crate::theme::check_box(ui, &mut app.br13.compact, tx("Usa navigazione compatta", "Use Compact Navigation"));
}

/// Larghezza della barra laterale per un Browser largo `w` (200 pt a 622, minimo 150).
pub fn layout_side_w(w: f32) -> f32 {
    (w * SIDEBAR_W / WIDTH).clamp(150.0, SIDEBAR_W).round()
}

/// x della pillola Loop/One-shot (131 pt) nella colonna dei risultati: centrata; se la colonna è
/// più stretta della pillola resta a 6 pt dal bordo sinistro.
pub fn pill_x(left: f32, width: f32) -> f32 {
    (left + ((width - 131.0) / 2.0).round()).max(left + 6.0)
}

/// Rinomina: patch dell'utente (file) o ricerca smart attiva.
fn rename_item(app: &mut SonoraApp, it: &Item, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    match it {
        Item::Patch { patch, user: true, .. } => {
            if let Some(f) = crate::library::user_patch_file(&patch.name) {
                let mut p = patch.clone();
                p.name = name.to_string();
                if crate::library::save_user_patch(&p).is_ok() {
                    let _ = std::fs::remove_file(f);
                    app.br13.selected = Some(Item::Patch { patch: p, user: true, effect: false }.key());
                }
            }
        }
        _ => {
            if let View::Smart(i) = app.br13.view {
                if let Some(s) = app.br13.smart.get_mut(i) {
                    s.name = name.to_string();
                }
            } else {
                app.status = tx("Si possono rinominare le patch dell'utente e le ricerche smart", "User patches and smart searches can be renamed").into();
            }
        }
    }
}

/// Comandi da tastiera del gruppo Browser di Logic 13 (`ref/key_commands_IT.txt`, gruppo «Browser»),
/// nello stesso ordine.
pub const CMDS: [(&str, &str); 16] = [
    ("Visualizza informazioni", "Get Info"),
    ("Riproduci/Interrompi anteprima", "Play/Stop Preview"),
    ("Cancella tag applicati", "Clear Applied Tags"),
    ("Attiva/disattiva tutti i filtri", "Toggle All Filters"),
    ("Salva patch per la traccia selezionata…", "Save Patch for Selected Track…"),
    ("Abilita unione patch", "Enable Patch Merging"),
    ("Aggiungi posizione", "Add Location"),
    ("Aggiungi ricerca smart", "Add Smart Search"),
    ("Nuova traccia con elemento selezionato", "New Track with Selected Item"),
    ("Sostituisci patch", "Replace Patch"),
    ("Trova simile", "Find Similar"),
    ("Aggiungi ai preferiti", "Add to Favorites"),
    ("Rinomina", "Rename"),
    ("Elimina", "Delete"),
    ("Mostra nel Finder", "Show in Finder"),
    ("Attiva/disattiva vista colonne", "Toggle Column View"),
];

pub fn cmd_label(n: u8) -> &'static str {
    CMDS.get(n as usize).map(|c| if c.1 == "Show in Finder" { tx("Mostra in Esplora file", "Show in File Explorer") } else { tx(c.0, c.1) }).unwrap_or("Browser")
}

/// Elemento selezionato nell'elenco della vista attuale.
pub fn selected_item(app: &SonoraApp) -> Option<Item> {
    let key = app.br13.selected.clone()?;
    let mut all = items(app, app.br13.view);
    if !matches!(app.br13.view, View::All) {
        all.extend(items(app, View::All));
    }
    all.into_iter().find(|i| i.key() == key)
}

/// Tag che descrivono un elemento per «Trova simile»: tipo e strumento (senza Preferiti e I tuoi suoni).
pub fn similar_tags(it: &Item) -> Vec<String> {
    let skip = [tx("Preferiti", "Favorites"), tx("I tuoi suoni", "Your Sounds")];
    let inst: Vec<&str> = filter_groups()[2].1.clone();
    it.tags().into_iter().filter(|t| !skip.contains(&t.as_str())).filter(|t| t == it.type_tag() || inst.contains(&t.as_str())).collect()
}

/// Esegue un comando del gruppo Browser. Il Browser si apre se è chiuso (come in Logic, dove i
/// comandi agiscono sulla selezione del Browser).
pub fn run_cmd(app: &mut SonoraApp, n: u8) {
    let sel = selected_item(app);
    match n {
        0 => {
            app.status = match &sel {
                Some(it) => {
                    let mut s = format!("{} — {}", it.name(), it.tags().join(", "));
                    if let Item::Loop(e) = it {
                        s += &engine::tf!(" — {} battiti, ritmo {:.0}", " — {} beats, tempo {:.0}", e.beats, e.tempo);
                    }
                    s
                }
                None => tx("Nessun elemento selezionato nel Browser", "No item selected in the Browser").into(),
            }
        }
        1 => {
            if let Some(Item::Loop(e)) = &sel {
                crate::loopbrowser::play(app, e);
            } else if app.loopb.playing.take().is_some() {
                app.audio.send(engine::Command::Preview(None));
            }
        }
        2 => {
            app.br13.tags.clear();
            app.br13.query.clear();
        }
        3 => app.br13.show_filters = !app.br13.show_filters,
        4 => {
            if let Some(t) = app.selected_track {
                let name = app.project.track(t).map(|t| t.name.clone()).unwrap_or_default();
                if let Some(p) = crate::library::patch_from_track(app, t, &name) {
                    app.status = match crate::library::save_user_patch(&p) {
                        Ok(_) => engine::tf!("Patch «{}» salvata", "Patch “{}” saved", name),
                        Err(e) => e.to_string(),
                    };
                }
            }
        }
        5 => app.patch_merge = if app.patch_merge.is_some() { None } else { Some(crate::library::MergeParts::ALL) },
        6 => {
            if let Some(d) = crate::ctlsurf::file_dialog().pick_folder() {
                add_location(app, d);
            }
        }
        7 => add_smart(app),
        8 => {
            if let Some(it) = sel {
                new_track_with(app, &it);
            }
        }
        9 => {
            if let Some(it) = sel {
                load(app, &it);
            }
        }
        10 => {
            if let Some(it) = sel {
                app.br13.query.clear();
                app.br13.tags = similar_tags(&it);
                app.br13.view = View::All;
            }
        }
        11 => {
            if let Some(Item::Loop(e)) = &sel {
                if let Some(l) = app.loops.loops.iter_mut().find(|l| l.path == e.path) {
                    l.favorite = !l.favorite;
                }
                app.loops.save();
            }
        }
        12 => {
            if let Some(it) = &sel {
                app.br13.renaming = Some((it.key(), it.name()));
            }
        }
        13 => {
            match (&sel, app.br13.view) {
                (Some(Item::Patch { patch, user: true, .. }), _) => {
                    if let Some(f) = crate::library::user_patch_file(&patch.name) {
                        let _ = std::fs::remove_file(f);
                    }
                    app.br13.selected = None;
                }
                (_, View::Location(i)) if i < app.br13.locations.len() => {
                    app.br13.locations.remove(i);
                    app.br13.view = View::All;
                }
                (_, View::Smart(i)) if i < app.br13.smart.len() => {
                    app.br13.smart.remove(i);
                    app.br13.view = View::All;
                }
                _ => app.status = tx("Si possono eliminare solo le patch dell'utente, le posizioni e le ricerche smart", "Only user patches, locations and smart searches can be deleted").into(),
            }
        }
        14 => {
            let path = match &sel {
                Some(Item::Loop(e)) => e.path.parent().map(|p| p.to_path_buf()),
                Some(Item::Patch { patch, user: true, .. }) => crate::library::user_patch_file(&patch.name).and_then(|f| f.parent().map(|p| p.to_path_buf())),
                _ => None,
            };
            if let Some(p) = path {
                crate::prefs::reveal(&p);
            }
        }
        15 => app.br13.columns = !app.br13.columns,
        _ => {}
    }
}

fn default_patch_file(audio: bool) -> std::path::PathBuf {
    crate::settings::dir().join(if audio { "patch_di_default_audio.json" } else { "patch_di_default_strumento.json" })
}

/// Patch di default per il tipo di traccia (audio o strumento software), se impostata con «Usa
/// come patch di default» (manuale 13: «Set the default patch for a track type»).
pub fn default_patch(audio: bool) -> Option<Patch> {
    if cfg!(test) {
        return None;
    }
    std::fs::read_to_string(default_patch_file(audio)).ok().and_then(|s| serde_json::from_str(&s).ok())
}

/// «Usa come patch di default»: la patch della traccia selezionata diventa quella delle nuove
/// tracce dello stesso tipo. Non vale per le tracce Session Player (manuale 13).
pub fn use_as_default_patch(app: &mut SonoraApp) {
    let Some(t) = app.selected_track else { return };
    let Some(tr) = app.project.track(t) else { return };
    if matches!(tr.instrument, engine::Instrument::SessionPlayer(_)) {
        app.status = tx("Le tracce Session Player non possono avere una patch di default", "Session Player tracks cannot have a default patch").into();
        return;
    }
    let audio = tr.is_audio();
    let name = tr.name.clone();
    if let Some(p) = crate::library::patch_from_track(app, t, &name) {
        let f = default_patch_file(audio);
        let _ = std::fs::create_dir_all(f.parent().unwrap_or(std::path::Path::new(".")));
        app.status = match std::fs::write(&f, serde_json::to_string_pretty(&p).unwrap_or_default()) {
            Ok(()) => engine::tf!("«{}» è la patch di default delle nuove tracce", "“{}” is now the default patch for new tracks", name),
            Err(e) => e.to_string(),
        };
    }
}

/// Aggiunge una posizione personalizzata e ricarica l'indice dei loop.
pub fn add_location(app: &mut SonoraApp, d: std::path::PathBuf) {
    if !app.br13.locations.contains(&d) {
        app.br13.locations.push(d);
    }
    let dirs = app.br13.locations.clone();
    app.loops.reload(&dirs);
}

/// «Nuova traccia con elemento selezionato» (↩): patch → nuova traccia del tipo giusto con la
/// patch; loop → nuova traccia con il loop alla testina.
pub fn new_track_with(app: &mut SonoraApp, it: &Item) {
    let before = app.project.clone();
    match it {
        Item::Patch { patch, .. } => {
            let kind = match &patch.instrument {
                engine::Instrument::Audio(_) => engine::InstrumentKind::Audio,
                engine::Instrument::Drums(_) => engine::InstrumentKind::Drums,
                _ => engine::InstrumentKind::Synth,
            };
            app.new_track_below(kind);
            if let Some(t) = app.selected_track {
                crate::library::apply_patch(app, t, patch);
            }
        }
        Item::Loop(e) => {
            let at = app.position().max(0.0) as u64;
            let key = app.loopb.play_key;
            let lvl = app.loopb.auto_level;
            app.add_loop(e, None, at, key, lvl);
        }
        Item::Preset { .. } => return,
    }
    app.undo.push(before);
    app.redo.clear();
}

/// Tasti locali del Browser con il fuoco sul Browser: ↩ nuova traccia, ⌘↩ sostituisci patch
/// (in Logic sono tasti del gruppo Browser; Invio da solo in Sonora è anche «Vai all'inizio»).
pub fn local_keys(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_library || app.kfocus != "browser" || app.br13.selected.is_none() || ctx.text_edit_focused() {
        return;
    }
    let (ret, cmd_ret) = ctx.input_mut(|i| {
        let c = i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter);
        let r = !c && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
        (r, c)
    });
    if ret {
        run_cmd(app, 8);
    } else if cmd_ret {
        run_cmd(app, 9);
    }
}

/// Salva la ricerca attuale come ricerca smart.
pub fn add_smart(app: &mut SonoraApp) {
    let n = app.br13.smart.len() + 1;
    let name = if app.br13.query.is_empty() { engine::tf!("Ricerca smart {}", "Smart Search {}", n) } else { app.br13.query.clone() };
    let view = (!matches!(app.br13.view, View::Smart(_) | View::Location(_))).then_some(app.br13.view);
    app.br13.smart.push(SmartSearch { name, query: app.br13.query.clone(), tags: app.br13.tags.clone(), view });
    app.br13.view = View::Smart(n - 1);
}

/// Finestra «Tutti i filtri» (popover 526 pt, gruppi di tag a pillola colorati).
fn filters_popover(app: &mut SonoraApp, ctx: &egui::Context, at: egui::Pos2) {
    let colors = [Color32::WHITE, Color32::from_rgb(0x7a, 0x8c, 0xff), Color32::from_rgb(0xe0, 0x4c, 0xe8), Color32::from_rgb(0xe0, 0x4c, 0xe8), Color32::from_rgb(0xff, 0x8a, 0x1c), Color32::from_rgb(0x2c, 0xc4, 0xe8)];
    let mut open = true;
    egui::Area::new(egui::Id::unique("br13_filters_pop")).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
        egui::Frame::new().fill(Color32::from_rgb(0x2a, 0x2a, 0x2a)).stroke(Stroke::new(1.0, theme::MENU_BORDER)).corner_radius(14).inner_margin(12).show(ui, |ui| {
            ui.set_width(500.0);
            ui.horizontal(|ui| {
                ui.add_space(190.0);
                ui.label(egui::RichText::new(tx("Tutti i filtri", "All Filters")).strong().color(Color32::WHITE));
                ui.add_space(150.0);
                if ui.button("✕").clicked() {
                    open = false;
                }
            });
            for (gi, (title, tags)) in filter_groups().into_iter().enumerate() {
                egui::Frame::new().fill(Color32::from_rgb(0x34, 0x34, 0x34)).corner_radius(10).inner_margin(10).show(ui, |ui| {
                    ui.set_width(480.0);
                    if !title.is_empty() {
                        ui.label(egui::RichText::new(title).strong().color(Color32::WHITE));
                    }
                    ui.horizontal_wrapped(|ui| {
                        for tg in tags {
                            let on = app.br13.tags.iter().any(|x| x == tg);
                            let b = egui::Button::new(egui::RichText::new(tg).color(if on { Color32::WHITE } else { colors[gi] })).fill(if on { colors[gi].gamma_multiply(0.6) } else { Color32::from_rgb(0x22, 0x22, 0x22) }).corner_radius(6);
                            if ui.add(b).clicked() {
                                if on {
                                    app.br13.tags.retain(|x| x != tg);
                                } else {
                                    app.br13.tags.push(tg.to_string());
                                }
                            }
                        }
                    });
                });
                ui.add_space(6.0);
            }
        });
    });
    if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.br13.show_filters = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lp(name: &str, inst: &str, one_shot: bool) -> LoopEntry {
        LoopEntry { path: std::path::PathBuf::from(format!("/x/{name}.wav")), name: name.into(), kind: LoopKind::Audio, one_shot, beats: 8, tempo: 120.0, key: None, scale: Default::default(), sig: (4, 4), genre: "Rock".into(), instrument: inst.into(), moods: vec![], favorite: false, untagged: false, secs: 4.0, pack: String::new() }
    }

    /// Ricerca per parole chiave e tag (manuale 13: «Search by keyword», «Use tag filters»).
    #[test]
    fn ricerca_per_parole_e_tag() {
        let all = vec![Item::Loop(lp("Piano Groove", "Piano", false)), Item::Loop(lp("Bass Line", "Bass", false)), Item::Loop(lp("Kick Hit", "Drums", true))];
        assert_eq!(search(all.clone(), "piano", &[], None).len(), 1);
        assert_eq!(search(all.clone(), "", &[tx("Basso", "Bass").to_string()], None).len(), 1);
        assert_eq!(search(all.clone(), "", &[tx("Rock", "Rock").to_string()], None).len(), 3);
        // Loop / One-shot.
        assert_eq!(search(all.clone(), "", &[], Some(true)).len(), 1);
        assert_eq!(search(all.clone(), "", &[], Some(false)).len(), 2);
        assert_eq!(search(all, "", &[tx("One-shot", "One-Shot").to_string()], None).len(), 1);
    }

    /// Collega alla selezione: traccia audio → Effetti, strumento → Strumenti.
    #[test]
    fn collega_alla_selezione() {
        let mut app = crate::menumodel::parity::base_app();
        app.br13.view = View::All;
        follow_selection(&mut app);
        assert_eq!(app.br13.view, View::Effects);
        app.new_track_below(engine::InstrumentKind::Synth);
        follow_selection(&mut app);
        assert_eq!(app.br13.view, View::Instruments);
        // La vista scelta a mano resta finché non cambia la traccia selezionata.
        app.br13.view = View::Loops;
        follow_selection(&mut app);
        assert_eq!(app.br13.view, View::Loops);
        app.br13.link = false;
        app.br13.view = View::All;
        app.new_track_below(engine::InstrumentKind::Audio);
        follow_selection(&mut app);
        assert_eq!(app.br13.view, View::All);
    }

    /// Sostituisci/doppio clic: la patch va sulla traccia selezionata; viste Strumenti ed Effetti.
    #[test]
    fn carica_patch_e_viste() {
        let mut app = crate::menumodel::parity::base_app();
        app.new_track_below(engine::InstrumentKind::Synth);
        let inst = items(&app, View::Instruments);
        let fx = items(&app, View::Effects);
        assert!(!inst.is_empty());
        assert!(inst.iter().all(|i| matches!(i, Item::Patch { effect: false, .. })));
        assert!(fx.iter().all(|i| matches!(i, Item::Patch { effect: true, .. })));
        let t = app.selected_track.unwrap();
        let it = inst.iter().find(|i| i.name() != app.project.track(t).unwrap().name).unwrap().clone();
        load(&mut app, &it);
        if let Item::Patch { patch, .. } = &it {
            assert_eq!(app.project.track(t).unwrap().instrument, patch.instrument);
        }
    }

    /// Ricerche smart: salvano testo e tag e li richiamano.
    #[test]
    fn ricerca_smart() {
        let mut app = crate::menumodel::parity::base_app();
        app.br13.query = "piano".into();
        add_smart(&mut app);
        assert_eq!(app.br13.smart.len(), 1);
        assert_eq!(app.br13.view, View::Smart(0));
        assert_eq!(app.br13.smart[0].query, "piano");
    }
}
