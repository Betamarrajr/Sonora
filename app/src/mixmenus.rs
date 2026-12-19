//! Menu locali del mixer (Modifica · Opzioni · Vista), come in Logic Pro 12.3.

use eframe::egui::{self, Ui};
use engine::lang::tx;
use engine::{Instrument, StackKind};

use crate::app::SonoraApp;
use crate::keys::Action as A;

/// Canali selezionati nel mixer (le tracce selezionate).
fn selected(app: &SonoraApp) -> Vec<u64> {
    app.selected_tracks()
}

pub fn edit_menu(app: &mut SonoraApp, ui: &mut Ui) {
    crate::theme::mac_menu_visuals(ui.visuals_mut());
    // Logic 13: icone di Annulla, Ripristina, Taglia, Copia, Incolla, Elimina, Seleziona tutto
    // (PNG menu_aperti/mixer_area_editor_Modifica).
    let _icons = crate::theme::MenuIconsOn::new(true);
    let mut m = crate::menumodel::Mb::ui(ui);
    edit_mb(app, &mut m);
}

/// Modifica del mixer (area editor e finestra Mixer), Logic 13 a menu aperto
/// (`locale_IT_mixer_Modifica_aperto.json`, `locale_IT_finestra_mixer_Modifica_aperto.json`).
/// Cronologia annullamenti ⌃⌥⌘Z, Deseleziona tutto ⇧D e Inverti selezione ⇧I non sono più
/// mostrati nel menu ma restano fra i comandi da tastiera della 13: i tasti funzionano.
pub fn edit_mb(app: &mut SonoraApp, m: &mut crate::menumodel::Mb) {
    // Annulla/Ripristina con il nome del passo (come la barra dei menu).
    crate::menubar::undo_items_ex(app, m, true, true);
    m.sep();
    let mu = !app.mixer_undo.is_empty();
    let mr = !app.mixer_redo.is_empty();
    let ul = match app.mixer_undo.last().and_then(|s| s.describe(&app.project)) {
        Some(n) => engine::tf!("Annulla mixer {}", "Undo Mixer {}", n),
        None => tx("Annulla mixer", "Undo Mixer").to_string(),
    };
    if m.item(mu, &ul, "") {
        app.mixer_undo();
    }
    if m.item(mr, tx("Ripristina mixer", "Redo Mixer"), "") {
        app.mixer_redo();
    }
    let strips = app.selected_tracks();
    if m.item(mu && !strips.is_empty(), tx("Annulla channel strip selezionate", "Undo Selected Channel Strips"), "") {
        app.mixer_undo_strips(&strips);
    }
    if m.item(mr && !strips.is_empty(), tx("Ripristina channel strip selezionate", "Redo Selected Channel Strips"), "") {
        app.mixer_redo_strips(&strips);
    }
    if m.item(mu || mr, tx("Elimina cronologia annullamenti del mixer", "Delete Mixer Undo History"), "") {
        app.mixer_undo.clear();
        app.mixer_redo.clear();
    }
    let inc = app.prefs.mixer_undo_in_project;
    if m.check(true, inc, tx("Includi passaggi di annullamento del mixer nella cronologia degli annullamenti del progetto", "Include Mixer Undo Steps in Project Undo History"), "") {
        app.prefs.mixer_undo_in_project = !inc;
        crate::prefs::save(&app.prefs);
    }
    m.sep();
    let one = app.selected_track.is_some();
    // Logic 13: Taglia/Copia attivi con un plug-in o una strip scelta; Incolla con gli appunti.
    if m.item(one, tx("Taglia", "Cut"), "Ctrl+X") {
        copy_strip(app);
        reset_strip(app);
    }
    if m.item(one, tx("Copia", "Copy"), "Ctrl+C") {
        copy_strip(app);
    }
    if m.item(one && app.mixer_clip.is_some(), tx("Incolla", "Paste"), "Ctrl+V") {
        paste_strip(app);
    }
    if m.item(one, tx("Elimina", "Delete"), "") {
        reset_strip(app);
    }
    m.sep();
    if m.item(true, tx("Seleziona tutto", "Select All"), "Ctrl+A") {
        select_strips(app, |_| true);
    }
    if m.item_hidden_sc(true, tx("Deseleziona tutto", "Deselect All"), "Shift+D") {
        app.track_sel.clear();
    }
    if m.item_hidden_sc(true, tx("Inverti selezione", "Invert Selection"), "Shift+I") {
        let sel = selected(app);
        select_strips(app, |t| !sel.contains(&t.id));
    }
    for (k, label, sc) in crate::mixer::SELECT_STRIPS.iter().take(6) {
        if m.item(crate::mixer::select_strips_enabled(app, *k), label(), sc) {
            crate::mixer::select_strips(app, *k);
        }
    }
    m.sep();
    for (k, label, sc) in crate::mixer::SELECT_STRIPS.iter().skip(6) {
        if m.item(crate::mixer::select_strips_enabled(app, *k), label(), sc) {
            crate::mixer::select_strips(app, *k);
        }
    }
}

fn select_strips(app: &mut SonoraApp, f: impl Fn(&engine::Track) -> bool) {
    let ids: Vec<u64> = app.project.tracks.iter().filter(|t| !t.folder && t.channel_of.is_none() && f(t)).map(|t| t.id).collect();
    if let Some(&first) = ids.first() {
        app.selected_track = Some(first);
    }
    app.track_sel = ids;
}

/// Modifica ▸ Copia: le impostazioni del channel strip (strumento, effetti, mandate, uscita…).
fn copy_strip(app: &mut SonoraApp) {
    app.mixer_clip = app.selected_track.and_then(|t| app.project.track(t)).cloned();
}

/// Modifica ▸ Incolla: le impostazioni copiate vanno sui canali selezionati (nome, regioni e
/// colore restano).
fn paste_strip(app: &mut SonoraApp) {
    let Some(src) = app.mixer_clip.clone() else { return };
    for id in selected(app) {
        if let Some(t) = app.project.track_mut(id) {
            if t.is_audio() != src.is_audio() {
                continue;
            }
            t.fx = src.fx.clone();
            t.inserts = src.inserts.clone();
            t.sends = src.sends.clone();
            t.output = src.output;
            t.volume_db = src.volume_db;
            t.pan = src.pan;
            t.midi_fx = src.midi_fx.clone();
            if !t.is_audio() {
                t.instrument = src.instrument.clone();
            }
        }
        // I plug-in incollati sono istanze nuove.
        let n = app.project.track(id).map(|t| t.inserts.len()).unwrap_or(0);
        for k in 0..n {
            let u = app.project.alloc_id();
            if let Some(t) = app.project.track_mut(id) {
                t.inserts[k].uid = u;
            }
        }
        let u = app.project.alloc_id();
        if let Some(Instrument::Plugin(p)) = app.project.track_mut(id).map(|t| &mut t.instrument) {
            p.uid = u;
        }
    }
}

/// Modifica ▸ Elimina: il channel strip torna alle impostazioni iniziali.
fn reset_strip(app: &mut SonoraApp) {
    for id in selected(app) {
        if let Some(t) = app.project.track_mut(id) {
            t.inserts.clear();
            t.sends.clear();
            t.midi_fx.clear();
            t.fx = Default::default();
            t.volume_db = 0.0;
            t.pan = 0.0;
        }
    }
}

/// Opzioni di Mixer ▸ Vista (dump 13 `locale_IT_mixer_Vista`, uguale alla finestra Mixer e alla
/// 12.3): filtri della vista Tracce, Fader lunghi e componenti della channel strip.
#[derive(Clone, Debug)]
pub struct MixView {
    pub signal_flow: bool,
    pub sends_only: bool,
    pub folders: bool,
    pub other: bool,
    pub same_strip: bool,
    pub follow_stack: bool,
    pub follow_hide: bool,
    pub tall: bool,
    /// Componenti della channel strip, nell'ordine di `COMPONENTS`.
    pub comp: [bool; 21],
    /// Componenti channel strip MIDI, nell'ordine di `MIDI_COMPONENTS`.
    pub midi_comp: [bool; 8],
}

impl Default for MixView {
    fn default() -> Self {
        let mut comp = [true; 21];
        for k in [C_TYPE_NUM, C_VCA, C_NUMBER, C_NOTES] {
            comp[k] = false;
        }
        MixView { signal_flow: true, sends_only: false, folders: true, other: false, same_strip: false, follow_stack: true, follow_hide: true, tall: false, comp, midi_comp: [false, false, false, true, true, false, false, false] }
    }
}

/// Componenti della channel strip (dump): (IT, EN, tasto ⌃⇧, separatore prima).
pub const COMPONENTS: [(&str, &str, Option<egui::Key>, bool); 21] = [
    ("Controlli dispositivo audio", "Audio Device Controls", None, false),
    ("Etichetta tipo e numero", "Type & Number Label", None, false),
    ("Menu impostazioni", "Setting Menu", None, false),
    ("Misuratore riduzione guadagno", "Gain Reduction Meter", None, false),
    ("Miniatura EQ", "EQ Thumbnail", None, false),
    ("Effetti MIDI", "MIDI Effects", None, true),
    ("Ingresso/strumento", "Input/Instrument", None, false),
    ("Effetti audio", "Audio Effects", None, false),
    ("Mandate", "Sends", None, false),
    ("Uscita", "Output", None, false),
    ("Gruppo", "Group", Some(egui::Key::G), true),
    ("Automazione", "Automation", None, false),
    ("Icona traccia", "Track Icon", Some(egui::Key::I), false),
    ("Manopola panning", "Pan Control", None, false),
    ("VCA", "VCA", Some(egui::Key::V), false),
    ("Colore traccia", "Track Color", None, true),
    ("Pile di tracce", "Track Stacks", None, false),
    ("Nome traccia", "Track Name", None, false),
    ("Numero traccia", "Track Number", Some(egui::Key::X), false),
    ("Barre delle superfici di controllo", "Control Surface Bars", None, false),
    ("Note", "Notes", Some(egui::Key::N), false),
];
pub const C_TYPE_NUM: usize = 1;
pub const C_SETTING: usize = 2;
pub const C_GR: usize = 3;
pub const C_EQ: usize = 4;
pub const C_MIDI_FX: usize = 5;
pub const C_INPUT: usize = 6;
pub const C_AUDIO_FX: usize = 7;
pub const C_SENDS: usize = 8;
pub const C_OUTPUT: usize = 9;
pub const C_GROUP: usize = 10;
pub const C_AUTO: usize = 11;
pub const C_ICON: usize = 12;
pub const C_PAN: usize = 13;
pub const C_VCA: usize = 14;
pub const C_NUMBER: usize = 18;
pub const C_BARS: usize = 19;
pub const C_NOTES: usize = 20;

pub const MIDI_COMPONENTS: [(&str, &str); 8] = [("Nome strumento", "Instrument Name"), ("Programma", "Program"), ("Banco", "Bank"), ("Assegna 1", "Assign 1"), ("Assegna 2", "Assign 2"), ("Assegna 3", "Assign 3"), ("Assegna 4", "Assign 4"), ("Assegna 5", "Assign 5")];

/// Tipi di Vista ▸ Scorri fino a (indici dei filtri del mixer).
pub const SCROLL_TO: [(&str, &str); 8] = [("Audio", "Audio"), ("Strumenti", "Instruments"), ("Ausiliari", "Auxes"), ("Bus", "Buses"), ("Ingressi", "Inputs"), ("Uscite", "Outputs"), ("Master/VCA", "Master/VCA"), ("Strumenti MIDI", "MIDI Instruments")];

fn sc(key: egui::Key, cmd: bool, shift: bool, alt: bool) -> String {
    crate::keys::Binding::new(key, cmd, shift, alt).text()
}

/// Componente visibile nella channel strip del mixer (le strip dell'Inspector li mostrano tutti).
pub fn comp_on(app: &SonoraApp, k: usize) -> bool {
    if k == C_BARS {
        return app.cs.show_bars;
    }
    app.mixer_vopt.comp[k]
}

/// Componenti della channel strip come di default (le quote delle sezioni sono quelle di Logic).
pub fn default_components(app: &SonoraApp) -> bool {
    let d = MixView::default().comp;
    (0..COMPONENTS.len()).filter(|k| *k != C_BARS && *k != C_VCA && *k != C_TYPE_NUM && *k != C_NUMBER && *k != C_NOTES).all(|k| app.mixer_vopt.comp[k] == d[k])
}

pub fn options_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let mut m = crate::menumodel::Mb::ui(ui);
    options_mb(app, &mut m);
}

pub fn view_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let mut m = crate::menumodel::Mb::ui(ui);
    view_mb(app, &mut m);
}

/// Mixer ▸ Opzioni (dump 13 `locale_IT_mixer_Opzioni`).
pub fn options_mb(app: &mut SonoraApp, m: &mut crate::menumodel::Mb) {
    use egui::Key;
    let sel = selected(app);
    if m.item(true, tx("Crea nuova channel strip ausiliaria", "Create New Auxiliary Channel Strip"), &sc(Key::N, true, false, true)) {
        let b = crate::prefs::auto_bus(&app.project, app.prefs.auto_bus_from);
        let id = app.project.ensure_aux(b);
        app.selected_track = Some(id);
    }
    if m.item(!sel.is_empty(), tx("Crea nuovo VCA per le channel strip selezionate", "Create New VCA for Selected Channel Strips"), "") {
        let v = app.project.add_vca();
        for id in &sel {
            if let Some(t) = app.project.track_mut(*id) {
                if !t.vca {
                    t.vca_assign = Some(v);
                }
            }
        }
        app.selected_track = Some(v);
    }
    let only = sel.iter().any(|id| app.project.track(*id).is_some_and(|t| t.channel_only && !t.vca));
    if m.item(only, tx("Crea tracce per le channel strip selezionate", "Create Tracks for Selected Channel Strips"), &sc(Key::T, true, false, true)) {
        for id in &sel {
            if let Some(t) = app.project.track_mut(*id) {
                if !t.vca {
                    t.channel_only = false;
                }
            }
        }
    }
    if m.item(!sel.is_empty(), tx("Crea pile di tracce per le channel strip selezionate", "Create Track Stacks for Selected Channel Strips"), "") {
        app.stack_dialog = Some(StackKind::Folder);
    }
    let flat = app.selected_track.and_then(|t| app.project.track(t)).is_some_and(|t| t.stack.is_some() || t.parent.is_some());
    if m.item(flat, tx("Compatta pila", "Flatten Stack"), "") {
        let ctx = m.ctx();
        app.run_action(&ctx, A::FlattenStack);
    }
    if m.item(true, tx("Invia tutti i dati del mixer MIDI", "Send All MIDI Mixer Data"), "") {
        app.audio.send(engine::Command::SetMidiOutPorts(app.midi_out_ports.clone()));
    }
    m.sep();
    let ga = app.project.settings.groups_active;
    // Logic 13: ⇧G non è più mostrato nel menu ma resta il comando «Abilita/disabilita gruppi».
    if m.check_hidden_sc(true, ga, tx("Abilita gruppi", "Enable Groups"), "Shift+G") {
        app.project.settings.groups_active = !ga;
    }
    if m.item(true, tx("Etichette I/O…", "I/O Labels…"), "") {
        app.show_io_labels = true;
    }
}

/// Mixer ▸ Vista (dump 13 `locale_IT_mixer_Vista`).
pub fn view_mb(app: &mut SonoraApp, m: &mut crate::menumodel::Mb) {
    use egui::Key;
    let ctl_sh = |k: Key| sc(k, true, true, true);
    // «Nascondi legenda» diventa «Mostra legenda» con la legenda nascosta (manuale).
    if m.item(true, if app.mixer_legend_hidden { tx("Mostra legenda", "Show Legend") } else { tx("Nascondi legenda", "Hide Legend") }, &sc(Key::I, false, true, true)) {
        app.mixer_legend_hidden = !app.mixer_legend_hidden;
    }
    if m.check(true, app.ctl.link_mixer, tx("Collega superfici di controllo", "Link Control Surfaces"), "") {
        app.ctl.link_mixer = !app.ctl.link_mixer;
    }
    if m.check(true, app.mixer_autoscroll, tx("Scorri automaticamente fino alla selezione", "Auto Scroll to Selection"), "") {
        app.mixer_autoscroll = !app.mixer_autoscroll;
        app.mixer_scroll_to = None;
    }
    m.sub(true, tx("Scorri fino a", "Scroll To"), |m| {
        for (k, (it, en)) in SCROLL_TO.iter().enumerate() {
            if m.item(true, tx(it, en), "") {
                app.mixer_scroll_kind = Some(k);
            }
        }
    });
    m.sep();
    let v = &mut app.mixer_vopt;
    // Sessione 28: «Altre tracce» e «Tutte le tracce con la stessa channel strip/strumento» sono
    // disattivate. Sonora non ha oggetti dell'ambiente diversi dalle channel strip (le «altre
    // tracce» di Logic) e le tracce che condividono un canale (`Track::channel_of`) usano
    // letteralmente la stessa strip: mostrarne una copia per traccia richiederebbe strip con
    // un'identità propria. I valori restano memorizzati (spenti, come nel default di Logic).
    let rows: [(&mut bool, &str, &str, bool); 7] = [
        (&mut v.signal_flow, "Channel strip flusso segnale", "Signal Flow Channel Strips", true),
        (&mut v.sends_only, "Canali con solo mandate", "Channels with Sends Only", true),
        (&mut v.folders, "Tracce cartella", "Folder Tracks", true),
        (&mut v.other, "Altre tracce", "Other Tracks", false),
        (&mut v.same_strip, "Tutte le tracce con la stessa channel strip/strumento", "All Tracks with Same Channel Strip/Instrument", false),
        (&mut v.follow_stack, "Segui pila di tracce", "Follow Track Stacks", true),
        (&mut v.follow_hide, "Segui opzione Nascondi", "Follow Hide", true),
    ];
    for (b, it, en, enabled) in rows {
        if m.check(enabled, *b, tx(it, en), "") {
            *b = !*b;
        }
    }
    m.sep();
    if m.check(true, app.mixer_vopt.tall, tx("Fader lunghi", "Long Faders"), &ctl_sh(Key::L)) {
        app.mixer_vopt.tall = !app.mixer_vopt.tall;
    }
    m.sub(true, tx("Componenti della channel strip", "Channel Strip Components"), |m| {
        for (k, (it, en, key, sep)) in COMPONENTS.iter().enumerate() {
            if *sep {
                m.sep();
            }
            let on = comp_on(app, k);
            if m.check(true, on, tx(it, en), &key.map(ctl_sh).unwrap_or_default()) {
                if k == C_BARS {
                    app.cs.show_bars = !on;
                    app.cs.save();
                } else {
                    app.mixer_vopt.comp[k] = !on;
                }
            }
        }
    });
    m.sub(true, tx("Componenti channel strip MIDI", "MIDI Channel Strip Components"), |m| {
        // Assegna 3…5: nessun controllo nel modello della strip MIDI di Sonora (solo Rev = Assegna
        // 1 e Chor = Assegna 2): disattivati.
        for (k, (it, en)) in MIDI_COMPONENTS.iter().enumerate() {
            let on = app.mixer_vopt.midi_comp[k];
            if m.check(k < 5, on, tx(it, en), "") {
                app.mixer_vopt.midi_comp[k] = !on;
            }
        }
    });
    if m.item(true, tx("Configura componenti channel strip…", "Configure Channel Strip Components…"), &sc(Key::X, false, false, true)) {
        app.mixer_components_win = true;
    }
}

/// Tipo di una channel strip per Vista ▸ Scorri fino a (indici dei filtri del mixer).
pub fn strip_kind(app: &SonoraApp, s: crate::mixer::Strip) -> usize {
    use crate::mixer::Strip;
    match s {
        Strip::Track(i) => app.project.tracks.get(i).map(crate::mixer::kind).unwrap_or(0),
        Strip::Preview => 0,
        Strip::Click => 1,
        Strip::Input(_) => 4,
        Strip::Master => 5,
        Strip::Final => 6,
    }
}

/// Finestra Configura componenti channel strip (⌥X): le stesse spunte del sottomenu.
pub fn components_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.mixer_components_win {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Configura componenti channel strip", "Configure Channel Strip Components")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.columns(2, |cols| {
            for (k, (it, en, _, _)) in COMPONENTS.iter().enumerate() {
                let mut on = comp_on(app, k);
                if crate::theme::check_box(&mut cols[0], &mut on, tx(it, en)).changed() {
                    if k == C_BARS {
                        app.cs.show_bars = on;
                        app.cs.save();
                    } else {
                        app.mixer_vopt.comp[k] = on;
                    }
                }
            }
            cols[1].label(egui::RichText::new(tx("MIDI", "MIDI")).strong());
            for (k, (it, en)) in MIDI_COMPONENTS.iter().enumerate() {
                crate::theme::check_box(&mut cols[1], &mut app.mixer_vopt.midi_comp[k], tx(it, en));
            }
        });
    });
    if !open {
        app.mixer_components_win = false;
    }
}

#[cfg(test)]
mod tests {
    use crate::menumodel::parity::{base_app, diff_local, none, Exc};
    use crate::menumodel::Mb;

    fn check(name: &str, d: Vec<String>) {
        for l in &d {
            eprintln!("{name}: {l}");
        }
        assert!(d.is_empty(), "{name}: {} differenze", d.len());
    }

    /// Menu locali Vista e Opzioni del mixer contro i dump della 13 (uguali per l'area editor e la
    /// finestra Mixer). Condizione del dump: progetto con tracce selezionate, nessuna pila.
    #[test]
    fn menu_vista_e_opzioni_del_mixer_come_logic() {
        let mut app = base_app();
        // Sessione 27: letture della 13 a menu aperto (18/12), uguali per area editor e finestra.
        for name in ["mixer_Vista_aperto", "finestra_mixer_Vista_aperto"] {
            let mut m = Mb::rec();
            super::view_mb(&mut app, &mut m);
            // «Collega superfici di controllo» e «Barre delle superfici di controllo»: sul Mac
            // dell'audit erano accesi (impostazioni delle superfici di controllo di quel Mac); in
            // Sonora sono impostazioni delle superfici, spente finché non se ne configura una.
            let mut ex = Exc { mark: vec![" > Collega superfici di controllo", " > Componenti della channel strip > Barre delle superfici di controllo"], ..none() };
            // Sessione 28: voci senza effetto possibile in Sonora, disattivate (vedi view_mb).
            ex.en.extend([" > Altre tracce", " > Tutte le tracce con la stessa channel strip/strumento", " > Componenti channel strip MIDI > Assegna 3", " > Componenti channel strip MIDI > Assegna 4", " > Componenti channel strip MIDI > Assegna 5"]);
            check(name, diff_local(name, &m.rec, &ex));
        }
        for name in ["mixer_Opzioni_aperto", "finestra_mixer_Opzioni_aperto"] {
            let mut m = Mb::rec();
            super::options_mb(&mut app, &mut m);
            check(name, diff_local(name, &m.rec, &none()));
        }
        // Modifica (riscritto con `Mb` nella sessione 27). Il progetto dell'audit aveva passi da
        // annullare/ripristinare e Basic Vocals selezionata; in Sonora Taglia/Copia agiscono sulla
        // channel strip selezionata (Logic: sul plug-in selezionato, nessuno nel dump).
        let mut app2 = base_app();
        app2.selected_track = None;
        for name in ["mixer_Modifica_aperto", "finestra_mixer_Modifica_aperto"] {
            let mut m = Mb::rec();
            super::edit_mb(&mut app2, &mut m);
            let mut ex = none();
            ex.en.extend([" > Annulla …", " > Ripristina …", " > Elimina cronologia annullamenti", " > Elimina"]);
            // Audio 1 è l'unica strip: «Seleziona channel strip audio» la selezionerebbe già.
            ex.en.extend([" > Seleziona channel strip audio"]);
            check(name, diff_local(name, &m.rec, &ex));
        }
        // Tasti che la 13 non mostra più nel menu ma ha fra i comandi da tastiera: ⇧D, ⇧I, ⇧G.
        let ctx = eframe::egui::Context::default();
        let mut a3 = base_app();
        a3.new_track_below(engine::InstrumentKind::Synth);
        let ids: Vec<u64> = a3.project.tracks.iter().map(|t| t.id).collect();
        a3.track_sel = vec![ids[0]];
        let mut m = Mb::key("Shift+I".into(), ctx.clone());
        super::edit_mb(&mut a3, &mut m);
        assert!(m.hit);
        assert_eq!(a3.track_sel, vec![ids[1]]);
        let mut m = Mb::key("Shift+D".into(), ctx.clone());
        super::edit_mb(&mut a3, &mut m);
        assert!(m.hit && a3.track_sel.is_empty());
        let ga = a3.project.settings.groups_active;
        let mut m = Mb::key("Shift+G".into(), ctx);
        super::options_mb(&mut a3, &mut m);
        assert!(m.hit);
        assert_ne!(a3.project.settings.groups_active, ga);
        // Comportamento: componenti, Fader lunghi e Scorri fino a.
        let pick = |app: &mut crate::app::SonoraApp, path: &[&str]| {
            let mut m = Mb::pick(path);
            super::view_mb(app, &mut m);
            assert!(m.hit, "{path:?}");
        };
        pick(&mut app, &["Componenti della channel strip", "Miniatura EQ"]);
        assert!(!super::comp_on(&app, super::C_EQ));
        pick(&mut app, &["Fader lunghi"]);
        assert!(app.mixer_vopt.tall);
        pick(&mut app, &["Scorri fino a", "Ausiliari"]);
        assert_eq!(app.mixer_scroll_kind, Some(2));
        pick(&mut app, &["Nascondi legenda"]);
        assert!(app.mixer_legend_hidden);
        // Canali con solo mandate: solo i canali con mandate o con ingresso da bus.
        let n = crate::mixer::visible_strips(&app).len();
        pick(&mut app, &["Canali con solo mandate"]);
        assert!(crate::mixer::visible_strips(&app).len() < n);
    }

    /// Sessione 28: Vista ▸ Tracce cartella mostra la strip della cartella nella vista Tracce; senza
    /// l'opzione la cartella non ha strip. Muto della cartella = muto del contenuto (motore).
    #[test]
    fn strip_delle_cartelle_nel_mixer() {
        let mut app = base_app();
        // Due tracce di strumento con una regione MIDI ciascuna: la cartella ne contiene due
        // (con una sola corsia `pack_folder` non crea una traccia cartella).
        app.new_track_below(engine::InstrumentKind::Synth);
        let a = app.selected_track.unwrap();
        app.new_track_below(engine::InstrumentKind::Synth);
        let b = app.selected_track.unwrap();
        let tpb = app.project.ticks_per_bar();
        app.create_region(a, 0, tpb);
        app.create_region(b, 0, tpb);
        let regs: Vec<u64> = app.project.tracks.iter().filter(|t| t.id == a || t.id == b).flat_map(|t| t.regions.iter().map(|r| r.id)).collect();
        assert_eq!(regs.len(), 2);
        let (host, _) = app.project.pack_folder(&regs).unwrap();
        app.mixer_view = 1;
        let fi = app.project.tracks.iter().position(|t| t.id == host).unwrap();
        assert!(app.project.tracks[fi].folder);
        assert!(crate::mixer::visible_strips(&app).contains(&crate::mixer::Strip::Track(fi)));
        app.mixer_vopt.folders = false;
        assert!(!crate::mixer::visible_strips(&app).contains(&crate::mixer::Strip::Track(fi)));
        // Il muto della strip della cartella spegne le corsie virtuali del contenuto.
        app.project.tracks[fi].mute = true;
        let pv = app.project.playback_view();
        let virt: Vec<&engine::Track> = pv.tracks.iter().filter(|t| t.id >= 1 << 62).collect();
        assert!(!virt.is_empty() && virt.iter().all(|t| t.mute));
        // Le voci senza effetto sono disattivate.
        let mut m = Mb::rec();
        super::view_mb(&mut app, &mut m);
        fn off(n: &[crate::menumodel::Node], out: &mut Vec<String>) {
            for e in n {
                if !e.enabled {
                    out.push(e.title.clone());
                }
                if let Some(s) = &e.sub {
                    off(s, out);
                }
            }
        }
        let mut dis = Vec::new();
        off(&m.rec, &mut dis);
        assert!(dis.iter().any(|t| t == "Altre tracce"), "{dis:?}");
        assert!(dis.iter().any(|t| t == "Assegna 3"), "{dis:?}");
    }
}
