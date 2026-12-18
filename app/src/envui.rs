//! Finestra Environment MIDI (Fase 21, User Guide 1224–1295): livelli, oggetti, cavi, inspector,
//! menu Nuovo/Modifica/Opzioni/Vista/Funzioni, finestre degli oggetti e scambio di Environment.
//! Il modello e l'elaborazione sono in `engine::environment`.

use crate::app::SonoraApp;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Ui};
use engine::environment::{self as env, Cable, EnvCmd, Environment, Ev, EvType, Kind, NewKind, ObjId, LAYER_ALL, LAYER_GLOBAL};
use engine::lang::tx;
use engine::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Pointer,
    Pencil,
    Eraser,
    Text,
    MidiThru,
}

impl Tool {
    const ALL: [Tool; 5] = [Tool::Pointer, Tool::Pencil, Tool::Eraser, Tool::Text, Tool::MidiThru];
    fn name(self) -> &'static str {
        match self {
            Tool::Pointer => tx("Puntatore", "Pointer"),
            Tool::Pencil => tx("Matita", "Pencil"),
            Tool::Eraser => tx("Gomma", "Eraser"),
            Tool::Text => tx("Testo", "Text"),
            Tool::MidiThru => tx("MIDI Thru", "MIDI Thru"),
        }
    }
}

#[derive(Clone, Debug)]
enum Drag {
    Move { start: Pos2, origin: Vec<(ObjId, i32, i32)>, copy: bool },
    Resize { obj: ObjId, w0: i32, h0: i32, start: Pos2 },
    Cable { from: ObjId, out: u16 },
    /// Cavo esistente trascinato verso una nuova destinazione (o sul triangolo per toglierlo).
    Recable { cables: Vec<usize> },
    Rubber { start: Pos2 },
    Fader { obj: ObjId, start: Pos2, v0: i32, v20: i32, others: Vec<(ObjId, i32)> },
}

pub struct EnvWin {
    pub id: u64,
    pub layer: u32,
    pub prev_layer: u32,
    pub inspector: bool,
    pub by_text: bool,
    pub frameless: bool,
    pub tool: Tool,
    pub sel: Vec<ObjId>,
    pub sel_cables: Vec<usize>,
    /// Sottocanale selezionato di un multi-strumento (inspector).
    pub sub: Option<(ObjId, u8)>,
    drag: Option<Drag>,
    canvas: Rect,
    origin: Pos2,
    rename: Option<(ObjId, String)>,
    /// Menu di collegamento (Alt-clic sul triangolo d'uscita).
    cmenu: Option<(ObjId, u16, Pos2)>,
    /// Nota tenuta sulla tastiera su schermo.
    kb: Option<(ObjId, u8)>,
    /// Inserimento numerico (doppio clic su un fader numerico).
    edit_val: Option<(ObjId, String)>,
    /// Menu del fader di testo che si comporta come menu.
    tmenu: Option<(ObjId, Pos2)>,
    pub open: bool,
}

impl EnvWin {
    fn new(id: u64, layer: u32) -> EnvWin {
        EnvWin { id, layer, prev_layer: layer, inspector: true, by_text: false, frameless: false, tool: Tool::Pointer, sel: Vec::new(), sel_cables: Vec::new(), sub: None, drag: None, canvas: Rect::NOTHING, origin: Pos2::ZERO, rename: None, cmenu: None, kb: None, edit_val: None, tmenu: None, open: true }
    }
}

/// Finestre degli oggetti (doppio clic).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdKind {
    Multi,
    Mapped,
    Touch,
    Transformer,
    Chord,
    TextFader,
    SysexFader,
    CustomBanks,
    GmMixer,
}

#[derive(Default)]
pub struct EnvUi {
    pub wins: Vec<EnvWin>,
    next_win: u64,
    pub clip: Option<env::Clip>,
    pub editors: Vec<(ObjId, EdKind)>,
    /// Valori dei fader dal motore (per la visualizzazione).
    pub values: std::collections::HashMap<ObjId, i32>,
    pub values2: std::collections::HashMap<ObjId, i32>,
    pub monitors: std::collections::HashMap<ObjId, Vec<Ev>>,
    pub keys: std::collections::HashMap<ObjId, [u8; 128]>,
    pub switch_pos: std::collections::HashMap<ObjId, u16>,
    version: u64,
    frames: u64,
    dirty_values: bool,
    last_merge: f64,
    focused: Option<u64>,
    // Dialoghi.
    ask_delete_layer: Option<(u64, u32)>,
    rename_layer: Option<(u64, u32, String)>,
    ask_paste_replace: Option<u64>,
    ask_direct: Option<(ObjId, ObjId, u16, u8)>,
    ask_connect_all: Option<(Vec<usize>, ObjId)>,
    ask_multi_ch: bool,
    ask_init_bank: Option<(ObjId, u8)>,
    macro_warn: bool,
    custom: Option<CustomState>,
    import_layer: Option<(Environment, Option<u32>)>,
    /// Chord Memorizer: nota d'ingresso selezionata e modalità Ascolta.
    chord_sel: std::collections::HashMap<ObjId, (u8, bool)>,
    /// Righe selezionate delle finestre Strumento mappato/Touch Tracks.
    rows_sel: std::collections::HashMap<ObjId, (u8, u8)>,
    sysex_learn: Option<ObjId>,
    sysex_hex: bool,
    pub status: String,
    /// Progetto per cui si sono già inviati i valori dei fader all'apertura.
    loaded: Option<Option<std::path::PathBuf>>,
}

struct CustomState {
    src: Environment,
    actions: Vec<(ObjId, env::CustomAction)>,
    sel: Vec<usize>,
}

// ───────────────────────────── apertura ─────────────────────────────

/// Finestra ▸ Apri Environment MIDI (Ctrl+0); con Alt (o se già aperta e richiesto) un'altra finestra.
pub fn open(app: &mut SonoraApp, another: bool) {
    let layer = app.env.wins.last().map(|w| w.layer).unwrap_or(4.min(app.project.environment.layers.last().map(|l| l.id).unwrap_or(2)));
    if another || app.env.wins.is_empty() {
        let id = app.env.next_win;
        app.env.next_win += 1;
        app.env.wins.push(EnvWin::new(id, layer));
        app.env.focused = Some(id);
    } else if let Some(w) = app.env.wins.last_mut() {
        w.open = true;
        app.env.focused = Some(w.id);
    }
}

/// Mostra/nascondi Environment: apre, porta davanti o chiude.
pub fn toggle(app: &mut SonoraApp) {
    if app.env.wins.is_empty() {
        open(app, false);
    } else if app.env.focused.is_some() {
        app.env.wins.clear();
        app.env.focused = None;
    } else {
        app.env.focused = app.env.wins.last().map(|w| w.id);
    }
}

/// Comando all'Environment del motore: prima si invia il progetto modificato in questo fotogramma,
/// così il comando agisce già sull'Environment aggiornato (senza aspettare il blocco successivo).
fn send(app: &mut SonoraApp, c: EnvCmd) {
    app.sync_engine();
    app.audio.send(Command::Env(c));
}

/// CC7/10 (e mute) dagli oggetti channel strip: tracce, strisce d'ingresso, canali aux che ricevono
/// il bus, canale Preview e Stereo Out.
fn strip_ctl(app: &mut SonoraApp, track: u64, param: u8, value: u8) {
    let pan = (value as f32 - 64.0) / 63.0;
    let id = match env::strip_ref(track) {
        env::StripRef::Track(t) => t,
        env::StripRef::Bus(b) => match app.project.tracks.iter().find(|t| t.aux_input == Some(b)) {
            Some(t) => t.id,
            None => return,
        },
        env::StripRef::Input(k) => {
            if k < crate::ctlsurf::input_pairs(app) {
                let s = crate::ctlsurf::input_strip_mut(app, k);
                match param {
                    7 => s.volume_db = vol_db(value),
                    10 => s.pan = pan,
                    9 => s.mute = value >= 64,
                    _ => {}
                }
            }
            return;
        }
        env::StripRef::Preview => {
            if param == 7 {
                app.project.preview_db = vol_db(value).min(6.0);
            }
            return;
        }
        env::StripRef::Master => {
            match param {
                7 => app.project.master_volume_db = vol_db(value),
                9 => app.project.stereo_mute = value >= 64,
                _ => {}
            }
            return;
        }
    };
    if let Some(t) = app.project.track_mut(id) {
        match param {
            7 => t.volume_db = vol_db(value),
            10 => t.pan = pan,
            9 => t.mute = value >= 64,
            _ => {}
        }
    }
}

fn vol_db(v: u8) -> f32 {
    if v == 0 { -96.0 } else { 40.0 * (v as f32 / 100.0).log10() }
}

// ───────────────────────────── ciclo per fotogramma ─────────────────────────────

/// Ogni fotogramma: risultati del motore, sincronizzazioni e finestre.
pub fn frame(app: &mut SonoraApp, ctx: &egui::Context) {
    app.env.frames += 1;
    // Stato dal motore.
    let (ui, sx, patched) = {
        let Ok(mut fb) = env::feedback().lock() else { return };
        let ui = std::mem::take(&mut fb.ui);
        let sx = std::mem::take(&mut fb.sysex);
        let patched: Vec<(ObjId, Kind)> = fb.patched.drain().collect();
        if fb.version != app.env.version {
            app.env.version = fb.version;
            for (k, v) in &fb.values {
                if app.env.values.get(k) != Some(v) {
                    app.env.values.insert(*k, *v);
                    app.env.dirty_values = true;
                }
            }
            app.env.values2.extend(fb.values2.iter().map(|(k, v)| (*k, *v)));
            app.env.monitors = fb.monitors.clone();
            app.env.keys = fb.keys.clone();
            app.env.switch_pos = fb.switch_pos.clone();
            ctx.request_repaint();
        }
        (ui, sx, patched)
    };
    // Modifiche fatte dai meta event e dai controller: si riportano nel progetto.
    for (id, k) in patched {
        if let Some(o) = app.project.environment.obj_mut(id) {
            if o.kind != k {
                o.kind = k;
            }
        }
    }
    // Valori dei fader nel progetto (al massimo una volta al secondo).
    let now = ctx.input(|i| i.time);
    if app.env.dirty_values && now - app.env.last_merge > 1.0 {
        app.env.last_merge = now;
        app.env.dirty_values = false;
        let vals = app.env.values.clone();
        for o in app.project.environment.objects.iter_mut() {
            if let (Kind::Fader(f), Some(v)) = (&mut o.kind, vals.get(&o.id)) {
                if f.value != *v {
                    f.value = *v;
                }
            }
        }
    }
    for (port, bytes) in sx {
        let idx: Vec<usize> = if port == env::PORT_ALL { (0..app.midi_out.port_names.len()).collect() } else { app.midi_out.port_names.iter().position(|p| *p == port).into_iter().collect() };
        for i in idx {
            app.midi_out.send_sysex(i as u16, bytes.clone());
        }
    }
    for c in ui {
        match c {
            env::UiCmd::Screenset(n) => crate::keys::switch_screenset(app, n.clamp(1, 99)),
            env::UiCmd::Project(n) => {
                if let Some(p) = crate::settings::recent().get(n as usize).cloned() {
                    app.open_path(&p);
                }
            }
            env::UiCmd::Marker(n) => {
                let mut m: Vec<u64> = app.project.markers.iter().map(|m| m.tick).collect();
                m.sort();
                if let Some(t) = m.get(n.saturating_sub(1) as usize) {
                    app.seek(*t);
                }
            }
            env::UiCmd::Stop => app.stop(),
            env::UiCmd::Tempo(b) => app.project.bpm = b.clamp(5.0, 990.0),
            env::UiCmd::StripCtl { track, param, value, .. } => strip_ctl(app, track, param, value),
        }
    }
    // Gestione automatica degli oggetti channel strip.
    if app.env.frames % 30 == 1 && app.project.settings.ext.auto_channel_strips {
        let tracks: Vec<(u64, String, env::StripType)> = app
            .project
            .tracks
            .iter()
            .filter(|t| t.channel_of.is_none() && !t.vca)
            .map(|t| (t.id, t.name.clone(), if t.is_aux_channel() { env::StripType::Aux } else if t.is_audio() { env::StripType::Audio } else { env::StripType::Instrument }))
            .collect();
        let mut e = app.project.environment.clone();
        if e.sync_strips(&tracks) {
            app.project.environment = e;
        }
    }
    // Impostazioni progetto ▸ MIDI ▸ Invia dopo il caricamento: tutti i valori dei fader.
    if app.env.loaded.as_ref() != Some(&app.path) {
        app.env.loaded = Some(app.path.clone());
        if app.project.settings.ext.send_faders_on_load {
            send(app, EnvCmd::SendFaders(None));
        }
    }
    sync_tracks(app);
    windows(app, ctx);
    editors(app, ctx);
    dialogs(app, ctx);
}

/// No Transpose, stile pentagramma e Articulation Set dello strumento valgono per le sue tracce.
fn sync_tracks(app: &mut SonoraApp) {
    let assigns = app.project.environment.assign.clone();
    for a in assigns {
        let p = match app.project.environment.obj(a.obj).map(|o| &o.kind) {
            Some(Kind::Instrument(p)) => p.clone(),
            Some(Kind::Mapped(m)) => m.base.clone(),
            Some(Kind::Multi(m)) => m.subs.get(a.sub.max(1) as usize - 1).map(|s| s.p.clone()).unwrap_or_default(),
            _ => continue,
        };
        let set = (!p.articulation.is_empty()).then(|| app.project.tracks.iter().filter_map(|t| t.articulation.clone()).find(|s| s.name == p.articulation)).flatten();
        if let Some(t) = app.project.track_mut(a.track) {
            if t.no_transpose != p.no_transpose {
                t.no_transpose = p.no_transpose;
            }
            if t.params.staff_style != p.staff_style && p.staff_style > 0 {
                t.params.staff_style = p.staff_style;
            }
            if let Some(s) = set {
                if t.articulation.as_ref() != Some(&s) {
                    t.articulation = Some(s);
                }
            }
        }
    }
}

// ───────────────────────────── tasti ─────────────────────────────

/// Comandi da tastiera dell'Environment (gruppo «MIDI Environment» del catalogo) con la finestra
/// attiva. Restituisce true se il tasto è stato usato (le scorciatoie globali non lo vedono).
pub fn keys(app: &mut SonoraApp, ctx: &egui::Context) -> bool {
    let Some(wid) = app.env.focused else { return false };
    if ctx.text_edit_focused() || !app.env.wins.iter().any(|w| w.id == wid) {
        return false;
    }
    let over = ctx.pointer_latest_pos().is_some_and(|p| app.env.wins.iter().any(|w| w.id == wid && w.canvas.expand(260.0).contains(p)));
    if !over {
        return false;
    }
    let mut hit: Option<&'static str> = None;
    for r in crate::kcatalog::rows().iter().filter(|r| r.group == "MIDI Environment") {
        if let Some(sc) = r.windows_key().and_then(|b| b.shortcut()) {
            if ctx.input_mut(|i| i.consume_shortcut(&sc)) {
                hit = Some(r.en);
                break;
            }
        }
    }
    let plain = |k: egui::Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
    if hit.is_none() {
        if plain(egui::Key::Delete) || plain(egui::Key::Backspace) {
            hit = Some("Delete");
        } else if plain(egui::Key::I) {
            hit = Some("Inspector");
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::X)) {
            hit = Some("Cut");
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::C)) {
            hit = Some("Copy");
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::V)) {
            hit = Some("Paste");
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::A)) {
            hit = Some("Select All");
        }
    }
    let Some(cmd) = hit else { return false };
    run(app, wid, cmd);
    true
}

/// Esegue un comando dell'Environment (menu e tasti) nella finestra `wid`.
pub fn run(app: &mut SonoraApp, wid: u64, cmd: &str) {
    let Some(wi) = app.env.wins.iter().position(|w| w.id == wid) else { return };
    let sel = app.env.wins[wi].sel.clone();
    let layer = app.env.wins[wi].layer;
    let protect = app.project.environment.protect;
    let e = &mut app.project.environment;
    let mv = |e: &mut Environment, dx: i32, dy: i32, dw: i32, dh: i32| {
        for id in &sel {
            if let Some(o) = e.obj_mut(*id) {
                o.x += dx;
                o.y += dy;
                o.w = (o.w + dw).max(8);
                o.h = (o.h + dh).max(8);
            }
        }
    };
    match cmd {
        "Clear Cables only" => {
            let w = &app.env.wins[wi];
            let mut idx: Vec<usize> = w.sel_cables.clone();
            for (i, c) in e.cables.iter().enumerate() {
                if sel.contains(&c.from) || sel.contains(&c.to) {
                    idx.push(i);
                }
            }
            idx.sort();
            idx.dedup();
            for i in idx.into_iter().rev() {
                e.remove_cable(i);
            }
            app.env.wins[wi].sel_cables.clear();
        }
        "Object move left" if !protect => mv(e, -1, 0, 0, 0),
        "Object move right" if !protect => mv(e, 1, 0, 0, 0),
        "Object move up" if !protect => mv(e, 0, -1, 0, 0),
        "Object move down" if !protect => mv(e, 0, 1, 0, 0),
        "Object Width -1 Pixel" if !protect => mv(e, 0, 0, -1, 0),
        "Object Width +1 Pixel" if !protect => mv(e, 0, 0, 1, 0),
        "Object Height -1 Pixel" if !protect => mv(e, 0, 0, 0, -1),
        "Object Height +1 Pixel" if !protect => mv(e, 0, 0, 0, 1),
        "Show/Hide Cables" => e.show_cables = !e.show_cables,
        "Protect Cabling/Positions" => e.protect = !e.protect,
        "Colored Cables" => e.colored_cables = !e.colored_cables,
        "Snap Positions" => e.snap_positions = !e.snap_positions,
        "Define Custom Bank Messages" => {
            if let Some(id) = sel.first() {
                if let Some(p) = inst_params_mut(e, *id, None) {
                    if p.custom_banks.is_empty() {
                        p.custom_banks = env::default_custom_banks();
                    }
                    p.bank_format = env::BankFormat::Custom;
                    app.env.editors.retain(|x| x.1 != EdKind::CustomBanks);
                    app.env.editors.push((*id, EdKind::CustomBanks));
                }
            }
        }
        "Select Used Instruments" | "Select Unused Instruments" => {
            let tracks: Vec<u64> = match app.selected_track {
                Some(t) if cmd == "Select Used Instruments" => vec![t],
                _ => app.project.tracks.iter().map(|t| t.id).collect(),
            };
            let used = app.project.environment.used(&tracks);
            let vis = app.project.environment.in_layer(layer);
            app.env.wins[wi].sel = vis.into_iter().filter(|id| used.contains(id) == (cmd == "Select Used Instruments")).collect();
        }
        "Select Cable Destination" | "Select Cable Origin" => {
            let w = &app.env.wins[wi];
            let c = w.sel_cables.first().copied().or_else(|| e.cables.iter().enumerate().filter(|(_, c)| sel.contains(&c.from) || sel.contains(&c.to)).min_by_key(|(_, c)| c.out).map(|(i, _)| i));
            if let Some(c) = c.and_then(|i| e.cables.get(i)).cloned() {
                let t = if cmd == "Select Cable Destination" { c.to } else { c.from };
                let tl = e.obj(t).map(|o| o.layer).unwrap_or(layer);
                let w = &mut app.env.wins[wi];
                if tl != w.layer && w.layer != LAYER_ALL && tl != LAYER_GLOBAL {
                    w.prev_layer = w.layer;
                    w.layer = tl;
                }
                w.sel = vec![t];
                w.sel_cables.clear();
            }
        }
        "Select Next Object Above" | "Select Next Object Below" | "Select Next Object Left" | "Select Next Object Right" => {
            let vis = e.in_layer(layer);
            let cur = sel.first().and_then(|i| e.obj(*i)).map(|o| (o.x, o.y)).unwrap_or((0, 0));
            let best = vis
                .iter()
                .filter_map(|i| e.obj(*i))
                .filter(|o| o.parent.is_none() && !sel.contains(&o.id))
                .filter(|o| match cmd {
                    "Select Next Object Above" => o.y < cur.1,
                    "Select Next Object Below" => o.y > cur.1,
                    "Select Next Object Left" => o.x < cur.0,
                    _ => o.x > cur.0,
                })
                .min_by_key(|o| (o.x - cur.0).abs() + (o.y - cur.1).abs())
                .map(|o| o.id);
            if let Some(b) = best {
                app.env.wins[wi].sel = vec![b];
            }
        }
        "Send Selected Fader Values" => send(app, EnvCmd::SendFaders(Some(sel))),
        "Send All Fader Values" => send(app, EnvCmd::SendFaders(None)),
        "Reset Selected Faders" => send(app, EnvCmd::ResetFaders(sel)),
        "Delete Layer" => {
            if layer > LAYER_GLOBAL {
                app.env.ask_delete_layer = Some((wid, layer));
            }
        }
        "Create Layer" => {
            let l = e.create_layer(layer);
            let w = &mut app.env.wins[wi];
            w.prev_layer = w.layer;
            w.layer = l;
        }
        "Rename Layer" => {
            if layer > LAYER_GLOBAL {
                app.env.rename_layer = Some((wid, layer, e.layer_name(layer)));
            }
        }
        "Cable serially" => e.cable_serially(&sel),
        "Align Objects" if !protect => e.align(&sel),
        "Positions by Grid" if !protect => e.snap_to_grid(&sel),
        "Size by Default" if !protect => {
            for id in &sel {
                if let Some(o) = e.obj_mut(*id) {
                    let (w, h) = o.kind.default_size();
                    o.w = w;
                    o.h = h;
                }
            }
        }
        "Go to Layer of Object" => {
            if let Some(l) = sel.first().and_then(|i| e.obj(*i)).map(|o| o.layer) {
                let w = &mut app.env.wins[wi];
                w.prev_layer = w.layer;
                w.layer = l;
            }
        }
        "Go to Previous Layer" => {
            let w = &mut app.env.wins[wi];
            std::mem::swap(&mut w.layer, &mut w.prev_layer);
        }
        "Delete" => {
            let w = &app.env.wins[wi];
            if !w.sel_cables.is_empty() && !protect {
                let mut idx = w.sel_cables.clone();
                idx.sort();
                for i in idx.into_iter().rev() {
                    e.remove_cable(i);
                }
                app.env.wins[wi].sel_cables.clear();
            }
            e.delete(&sel);
            app.env.wins[wi].sel.clear();
        }
        "Cut" | "Copy" => {
            app.env.clip = Some(e.copy(&sel));
            if cmd == "Cut" {
                e.delete(&sel);
                app.env.wins[wi].sel.clear();
            }
        }
        "Paste" => {
            if app.env.clip.is_some() {
                if sel.is_empty() {
                    paste(app, wi);
                } else {
                    app.env.ask_paste_replace = Some(wid);
                }
            }
        }
        "Select All" => app.env.wins[wi].sel = e.in_layer(layer).into_iter().filter(|i| e.obj(*i).is_some_and(|o| o.parent.is_none())).collect(),
        "Invert Selection" => app.env.wins[wi].sel = e.in_layer(layer).into_iter().filter(|i| !sel.contains(i) && e.obj(*i).is_some_and(|o| o.parent.is_none())).collect(),
        "Inspector" => app.env.wins[wi].inspector = !app.env.wins[wi].inspector,
        "By Text" => app.env.wins[wi].by_text = !app.env.wins[wi].by_text,
        "Frameless" => app.env.wins[wi].frameless = !app.env.wins[wi].frameless,
        "MIDI Thru" => {
            if let (Some(t), Some(o)) = (app.selected_track, sel.first()) {
                let sub = app.env.wins[wi].sub.filter(|s| s.0 == *o).map(|s| s.1).unwrap_or(0);
                e.set_assign(t, Some((*o, sub)));
            }
        }
        "Panic" => send(app, EnvCmd::Reset),
        "Clear Monitors" => {
            let ids: Vec<ObjId> = e.objects.iter().filter(|o| matches!(o.kind, Kind::Monitor)).map(|o| o.id).collect();
            for id in ids {
                send(app, EnvCmd::ClearMonitor(id));
            }
        }
        _ => {}
    }
}

fn paste(app: &mut SonoraApp, wi: usize) {
    let Some(clip) = app.env.clip.clone() else { return };
    let layer = app.env.wins[wi].layer;
    let layer = if layer == LAYER_ALL { 2 } else { layer };
    let new = app.project.environment.paste(&clip, layer, 16, 16);
    app.env.wins[wi].sel = new;
}

/// Parametri dello strumento (anche del sottocanale) per l'inspector e i banchi personalizzati.
fn inst_params_mut(e: &mut Environment, id: ObjId, sub: Option<u8>) -> Option<&mut env::InstParams> {
    match &mut e.obj_mut(id)?.kind {
        Kind::Instrument(p) => Some(p),
        Kind::Mapped(m) => Some(&mut m.base),
        Kind::Multi(m) => match sub {
            Some(s) if s > 0 => m.subs.get_mut(s as usize - 1).map(|x| &mut x.p),
            _ => Some(&mut m.base),
        },
        _ => None,
    }
}

// ───────────────────────────── finestre ─────────────────────────────

fn windows(app: &mut SonoraApp, ctx: &egui::Context) {
    let ids: Vec<u64> = app.env.wins.iter().map(|w| w.id).collect();
    for id in ids {
        win(app, ctx, id);
    }
    app.env.wins.retain(|w| w.open);
    if app.env.focused.is_some_and(|f| !app.env.wins.iter().any(|w| w.id == f)) {
        app.env.focused = None;
    }
}

fn wi(app: &SonoraApp, id: u64) -> Option<usize> {
    app.env.wins.iter().position(|w| w.id == id)
}

fn win(app: &mut SonoraApp, ctx: &egui::Context, id: u64) {
    let Some(i) = wi(app, id) else { return };
    let w = &app.env.wins[i];
    let frameless = w.frameless;
    let title = engine::tf!("Environment MIDI: {}", "MIDI Environment: {}", layer_label(&app.project.environment, w.layer));
    let mut open = true;
    let mut win = egui::Window::new(title).id(Id::new(("environment", id))).default_size([920.0, 580.0]).resizable(true);
    if frameless {
        // Finestra mobile senza bordi: solo il livello, sopra le altre finestre.
        win = win.title_bar(false).frame(egui::Frame::NONE.fill(ctx.global_style().visuals.window_fill)).order(egui::Order::Foreground);
    } else {
        win = win.open(&mut open);
    }
    let r = win.show(ctx, |ui| {
        if !frameless {
            menubar(app, ui, id);
            toolbar(app, ui, id);
            ui.separator();
        }
        let show_insp = !frameless && wi(app, id).is_some_and(|i| app.env.wins[i].inspector);
        ui.horizontal_top(|ui| {
            if show_insp {
                ui.vertical(|ui| {
                    ui.set_width(220.0);
                    egui::ScrollArea::vertical().id_salt(("env_insp", id)).max_height(ui.available_height()).show(ui, |ui| inspector(app, ui, id));
                });
                ui.separator();
            }
            ui.vertical(|ui| {
                if wi(app, id).is_some_and(|i| app.env.wins[i].by_text) {
                    list_view(app, ui, id);
                } else {
                    canvas(app, ui, id);
                }
            });
        });
        if frameless && ui.input(|i| i.pointer.secondary_clicked()) && ui.rect_contains_pointer(ui.max_rect()) {
            if let Some(i) = wi(app, id) {
                app.env.wins[i].frameless = false;
            }
        }
    });
    if let Some(r) = r {
        if r.response.contains_pointer() && ctx.input(|i| i.pointer.any_pressed()) {
            app.env.focused = Some(id);
        }
    }
    if !open {
        if let Some(i) = wi(app, id) {
            app.env.wins[i].open = false;
        }
    }
}

fn layer_label(e: &Environment, l: u32) -> String {
    match l {
        LAYER_ALL => tx("Tutti gli oggetti", "All Objects").into(),
        LAYER_GLOBAL => tx("Oggetti globali", "Global Objects").into(),
        _ => e.layer_name(l),
    }
}

fn key_text(en: &str) -> String {
    crate::kcatalog::rows().iter().find(|r| r.group == "MIDI Environment" && r.en == en).and_then(|r| r.windows_key()).map(|b| b.text()).unwrap_or_default()
}

fn mi(ui: &mut Ui, label: &str, sc: &str) -> bool {
    let c = ui.add(crate::theme::btnw(ui, label).shortcut_text(sc)).clicked();
    if c {
        ui.close();
    }
    c
}

fn mi_en(ui: &mut Ui, on: bool, label: &str, sc: &str) -> bool {
    let c = ui.add_enabled(on, crate::theme::btnw(ui, label).shortcut_text(sc)).clicked();
    if c {
        ui.close();
    }
    c
}

fn check(ui: &mut Ui, on: bool, label: &str, sc: &str) -> bool {
    mi(ui, &format!("{} {label}", if on { "✔" } else { "  " }), sc)
}

/// Menu Nuovo: crea l'oggetto nel livello attuale.
fn new_object(app: &mut SonoraApp, id: u64, k: NewKind, at: Option<(i32, i32)>) {
    let Some(i) = wi(app, id) else { return };
    let layer = match app.env.wins[i].layer {
        LAYER_ALL => 2,
        l => l,
    };
    let e = &mut app.project.environment;
    // Oggetti unici: se esistono già si spostano nel livello.
    if matches!(k, NewKind::PhysicalInput | NewKind::SequencerInput | NewKind::MidiClick) {
        let want = Kind::new(k);
        if let Some(o) = e.objects.iter_mut().find(|o| std::mem::discriminant(&o.kind) == std::mem::discriminant(&want)) {
            // L'oggetto esiste già: lo si porta nel livello (cavi invariati).
            o.layer = layer;
            app.env.status = tx("L'oggetto esiste già: spostato nel livello", "Object already exists: moved to the layer").into();
            let oid = o.id;
            app.env.wins[i].sel = vec![oid];
            return;
        }
    }
    let sel = app.env.wins[i].sel.clone();
    let (x, y) = at.unwrap_or_else(|| {
        let n = e.in_layer(layer).len() as i32;
        (24 + (n % 8) * 90, 24 + (n / 8) * 80)
    });
    let new = match k {
        NewKind::Alias => match sel.first() {
            Some(o) => e.make_alias(*o),
            None => {
                app.env.status = tx("Seleziona l'oggetto di cui creare l'alias", "Select the object to alias").into();
                None
            }
        },
        NewKind::Macro => match e.make_macro(&sel, layer) {
            Some((m, warn)) => {
                app.env.macro_warn = warn;
                Some(m)
            }
            None => None,
        },
        _ => {
            let kind = Kind::new(k);
            let n = e.add(kind, layer, if e.snap_positions { env::snap(x) } else { x }, if e.snap_positions { env::snap(y) } else { y });
            if let NewKind::Special(m) = k {
                if let Some((_, en, it)) = env::SPECIALS.iter().find(|s| s.0 == m) {
                    e.obj_mut(n).unwrap().name = tx(it, en).to_string();
                }
            }
            Some(n)
        }
    };
    if let Some(n) = new {
        app.env.wins[i].sel = vec![n];
        // Lo strumento mappato apre subito la sua finestra.
        if k == NewKind::Mapped {
            app.env.editors.push((n, EdKind::Mapped));
        }
    }
}

fn menubar(app: &mut SonoraApp, ui: &mut Ui, id: u64) {
    let auto = app.project.settings.ext.auto_channel_strips;
    let has_sel = wi(app, id).is_some_and(|i| !app.env.wins[i].sel.is_empty());
    egui::MenuBar::new().ui(ui, |ui| {
        crate::theme::menu_btn(ui, tx("Modifica", "Edit"), |ui| {
            if mi_en(ui, has_sel, tx("Taglia", "Cut"), "Ctrl+X") {
                run(app, id, "Cut");
            }
            if mi_en(ui, has_sel, tx("Copia", "Copy"), "Ctrl+C") {
                run(app, id, "Copy");
            }
            if mi_en(ui, app.env.clip.is_some(), tx("Incolla", "Paste"), "Ctrl+V") {
                run(app, id, "Paste");
            }
            if mi(ui, tx("Elimina", "Delete"), "Canc") {
                run(app, id, "Delete");
            }
            if mi(ui, tx("Cancella solo i cavi", "Clear Cables only"), &key_text("Clear Cables only")) {
                run(app, id, "Clear Cables only");
            }
            ui.separator();
            if mi(ui, tx("Seleziona tutto", "Select All"), "Ctrl+A") {
                run(app, id, "Select All");
            }
            if mi(ui, tx("Seleziona gli strumenti utilizzati", "Select Used Instruments"), "") {
                run(app, id, "Select Used Instruments");
            }
            if mi(ui, tx("Seleziona gli strumenti non utilizzati", "Select Unused Instruments"), &key_text("Select Unused Instruments")) {
                run(app, id, "Select Unused Instruments");
            }
            if mi(ui, tx("Seleziona la destinazione del cavo", "Select Cable Destination"), &key_text("Select Cable Destination")) {
                run(app, id, "Select Cable Destination");
            }
            if mi(ui, tx("Seleziona l'origine del cavo", "Select Cable Origin"), &key_text("Select Cable Origin")) {
                run(app, id, "Select Cable Origin");
            }
            if mi(ui, tx("Inverti selezione", "Invert Selection"), "") {
                run(app, id, "Invert Selection");
            }
        });
        crate::theme::menu_btn(ui, tx("Nuovo", "New"), |ui| {
            let items: [(NewKind, &str, &str); 7] = [
                (NewKind::Instrument, "Strumento", "Instrument"),
                (NewKind::Multi, "Multi-strumento", "Multi-Instrument"),
                (NewKind::Mapped, "Strumento mappato", "Mapped Instrument"),
                (NewKind::TouchTracks, "Touch Tracks", "Touch Tracks"),
                (NewKind::GmMixer, "Mixer GM", "GM Mixer"),
                (NewKind::MmcRecord, "Pulsanti di registrazione MMC", "MMC Record Buttons"),
                (NewKind::Keyboard, "Tastiera", "Keyboard"),
            ];
            for (k, it, en) in &items[..4] {
                if mi(ui, tx(it, en), "") {
                    new_object(app, id, *k, None);
                }
            }
            crate::theme::menu_btn(ui, tx("Fader", "Fader"), |ui| {
                for s in env::FaderStyle::ALL {
                    if mi(ui, s.name(), "") {
                        new_object(app, id, NewKind::Fader(s), None);
                    }
                }
                ui.separator();
                crate::theme::menu_btn(ui, tx("Speciali", "Specials"), |ui| {
                    for (m, en, it) in env::SPECIALS {
                        if mi(ui, tx(it, en), "") {
                            new_object(app, id, NewKind::Special(m), None);
                        }
                    }
                });
            });
            if mi_en(ui, has_sel, tx("Alias", "Alias"), "") {
                new_object(app, id, NewKind::Alias, None);
            }
            if mi(ui, tx("Ornamento", "Ornament"), "") {
                new_object(app, id, NewKind::Ornament, None);
            }
            for (k, it, en) in &items[4..] {
                if mi(ui, tx(it, en), "") {
                    new_object(app, id, *k, None);
                }
            }
            if mi(ui, tx("Monitor", "Monitor"), "") {
                new_object(app, id, NewKind::Monitor, None);
            }
            if mi_en(ui, has_sel, tx("Macro", "Macro"), "") {
                new_object(app, id, NewKind::Macro, None);
            }
            ui.separator();
            let more: [(NewKind, &str, &str); 9] = [
                (NewKind::Arpeggiator, "Arpeggiatore", "Arpeggiator"),
                (NewKind::Transformer, "Trasformatore", "Transformer"),
                (NewKind::DelayLine, "Linea di ritardo", "Delay Line"),
                (NewKind::VoiceLimiter, "Limitatore di voci", "Voice Limiter"),
                (NewKind::ChannelSplitter, "Divisore di canali", "Channel Splitter"),
                (NewKind::ChordMemorizer, "Memorizzatore accordi", "Chord Memorizer"),
                (NewKind::PhysicalInput, "Ingresso fisico", "Physical Input"),
                (NewKind::SequencerInput, "Ingresso sequencer", "Sequencer Input"),
                (NewKind::MidiClick, "Clic metronomo MIDI", "MIDI Metronome Click"),
            ];
            for (k, it, en) in more {
                if mi(ui, tx(it, en), "") {
                    new_object(app, id, k, None);
                }
            }
            // Con la gestione automatica attiva i channel strip non si creano nell'Environment.
            if mi_en(ui, !auto, tx("Channel strip", "Channel Strip"), "") {
                new_object(app, id, NewKind::ChannelStrip, None);
            }
        });
        crate::theme::menu_btn(ui, tx("Opzioni", "Options"), |ui| {
            crate::theme::menu_btn(ui, tx("Livello", "Layer"), |ui| {
                if mi(ui, tx("Crea livello", "Create Layer"), "") {
                    run(app, id, "Create Layer");
                }
                if mi(ui, tx("Elimina livello", "Delete Layer"), &key_text("Delete Layer")) {
                    run(app, id, "Delete Layer");
                }
            });
            if mi_en(ui, has_sel, tx("Vai al livello dell'oggetto", "Go to Layer of Object"), "") {
                run(app, id, "Go to Layer of Object");
            }
            if mi(ui, tx("Vai al livello precedente", "Go to Previous Layer"), "") {
                run(app, id, "Go to Previous Layer");
            }
            ui.separator();
            crate::theme::menu_btn(ui, tx("Ripulisci", "Clean up"), |ui| {
                if mi(ui, tx("Allinea oggetti", "Align Objects"), "") {
                    run(app, id, "Align Objects");
                }
                if mi(ui, tx("Posizioni secondo la griglia", "Positions by Grid"), "") {
                    run(app, id, "Positions by Grid");
                }
                if mi(ui, tx("Dimensioni predefinite", "Size by Default"), "") {
                    run(app, id, "Size by Default");
                }
            });
            if mi(ui, tx("Collega in serie", "Cable serially"), &key_text("Cable serially")) {
                run(app, id, "Cable serially");
            }
            ui.add_enabled_ui(app.env.clip.is_some() && has_sel, |ui| {
                crate::theme::menu_btn(ui, tx("Applica modello buffer a", "Apply Buffer Template to"), |ui| {
                    use env::TemplateWhat as T;
                    for (w, it, en) in [
                        (T::Size, "Dimensioni", "Size"),
                        (T::Position, "Posizione", "Position"),
                        (T::PositionSize, "Posizione e dimensioni", "Position and Size"),
                        (T::Definition, "Definizione", "Definition"),
                        (T::DefChannelInc, "Definizione, incremento canale", "Definition, channel increment"),
                        (T::DefNumberInc, "Definizione, incremento numero", "Definition, number increment"),
                        (T::Cables, "Cavi", "Cable(s)"),
                    ] {
                        if mi(ui, tx(it, en), "") {
                            if let (Some(clip), Some(i)) = (app.env.clip.clone(), wi(app, id)) {
                                let sel = app.env.wins[i].sel.clone();
                                app.project.environment.apply_template(&clip, &sel, w);
                            }
                        }
                    }
                });
            });
            if mi_en(ui, has_sel, tx("Definisci messaggi di banco personalizzati…", "Define Custom Bank Messages…"), &key_text("Define Custom Bank Messages")) {
                run(app, id, "Define Custom Bank Messages");
            }
            ui.separator();
            import_menu(app, ui, id);
            ui.separator();
            if mi(ui, tx("Invia tutti i valori dei fader", "Send All Fader Values"), "") {
                run(app, id, "Send All Fader Values");
            }
            if mi_en(ui, has_sel, tx("Invia i valori dei fader selezionati", "Send Selected Fader Values"), &key_text("Send Selected Fader Values")) {
                run(app, id, "Send Selected Fader Values");
            }
            if mi_en(ui, has_sel, tx("Reimposta i fader selezionati", "Reset Selected Faders"), "") {
                run(app, id, "Reset Selected Faders");
            }
        });
        crate::theme::menu_btn(ui, tx("Vista", "View"), |ui| {
            let (insp, text, fl) = wi(app, id).map(|i| (app.env.wins[i].inspector, app.env.wins[i].by_text, app.env.wins[i].frameless)).unwrap_or_default();
            let e = &app.project.environment;
            let (cab, col, prot, snap) = (e.show_cables, e.colored_cables, e.protect, e.snap_positions);
            if check(ui, insp, tx("Mostra inspector", "Show Inspector"), "I") {
                run(app, id, "Inspector");
            }
            if check(ui, text, tx("Per testo", "By Text"), "") {
                run(app, id, "By Text");
            }
            if check(ui, cab, tx("Cavi", "Cables"), &key_text("Show/Hide Cables")) {
                run(app, id, "Show/Hide Cables");
            }
            if check(ui, col, tx("Cavi colorati", "Colored Cables"), "") {
                run(app, id, "Colored Cables");
            }
            if check(ui, prot, tx("Proteggi cavi/posizioni", "Protect Cabling/Positions"), &key_text("Protect Cabling/Positions")) {
                run(app, id, "Protect Cabling/Positions");
            }
            if check(ui, snap, tx("Aggancia posizioni", "Snap Positions"), "") {
                run(app, id, "Snap Positions");
            }
            ui.separator();
            if check(ui, fl, tx("Finestra mobile senza bordi", "Frameless Floating Window"), "") {
                run(app, id, "Frameless");
            }
        });
        crate::theme::menu_btn(ui, tx("Funzioni", "Functions"), |ui| {
            if mi_en(ui, has_sel && app.selected_track.is_some(), tx("Assegna l'oggetto alla traccia selezionata", "Assign Object to Selected Track"), "") {
                run(app, id, "MIDI Thru");
            }
            if mi(ui, tx("Svuota tutti i Monitor", "Clear All Monitors"), "") {
                run(app, id, "Clear Monitors");
            }
            if mi(ui, tx("Ripristina l'Ambiente (note sospese, arpeggi, ritardi)", "Reset Environment (hanging notes, arpeggios, delays)"), "") {
                run(app, id, "Panic");
            }
            if mi(ui, tx("Ambiente predefinito…", "Default Environment…"), "") {
                // Ripristina gli oggetti di base mantenendo quelli dell'utente.
                let d = Environment::default();
                let e = &mut app.project.environment;
                for o in d.objects.iter().filter(|o| matches!(o.kind, Kind::PhysicalInput | Kind::SequencerInput { .. } | Kind::MidiClick)) {
                    if !e.objects.iter().any(|x| std::mem::discriminant(&x.kind) == std::mem::discriminant(&o.kind)) {
                        let mut n = o.clone();
                        n.id = e.next_id;
                        e.next_id += 1;
                        e.objects.push(n);
                    }
                }
                let pi = e.find_kind(|k| matches!(k, Kind::PhysicalInput));
                let si = e.find_kind(|k| matches!(k, Kind::SequencerInput { .. }));
                if let (Some(pi), Some(si)) = (pi, si) {
                    if !e.cables.iter().any(|c| c.from == pi) {
                        e.connect(pi, si, 0, 0);
                    }
                }
            }
        });
    });
}

/// Opzioni ▸ Importa Environment.
fn import_menu(app: &mut SonoraApp, ui: &mut Ui, id: u64) {
    crate::theme::menu_btn(ui, tx("Importa Ambiente", "Import Environment"), |ui| {
        let items: [(&str, &str, u8); 7] = [
            ("Livello…", "Layer…", 0),
            ("Unisci", "Merge", 1),
            ("Aggiorna", "Update", 2),
            ("Sostituisci per porta/canale MIDI", "Replace by Port/MIDI Channel", 3),
            ("Sostituisci per nome", "Replace by Name", 4),
            ("Sostituzione totale", "Total Replace", 5),
            ("Personalizzato…", "Custom…", 6),
        ];
        for (it, en, k) in items {
            if mi(ui, tx(it, en), "") {
                // Un solo progetto in memoria: si sceglie il progetto sorgente con la finestra Apri.
                let Some(path) = rfd::FileDialog::new().add_filter("Sonora", &["sonora", "json"]).set_title(tx("Progetto sorgente dell'Ambiente", "Source project for the Environment")).pick_file() else { return };
                let src = match std::fs::read_to_string(&path).ok().and_then(|s| engine::Project::from_json(&s).ok()) {
                    Some(p) => p.environment,
                    None => {
                        app.env.status = tx("Impossibile leggere il progetto", "Cannot read the project").into();
                        return;
                    }
                };
                let e = &mut app.project.environment;
                match k {
                    0 => app.env.import_layer = Some((src, None)),
                    1 => e.import_merge(&src),
                    2 => {
                        let n = e.import_update(&src);
                        app.env.status = engine::tf!("Importati {} oggetti nuovi", "Imported {} new objects", n);
                    }
                    3 => {
                        let n = e.replace_by_port(&src);
                        app.env.status = engine::tf!("Sostituiti {} oggetti", "Replaced {} objects", n);
                    }
                    4 => {
                        let n = e.replace_by_name(&src);
                        app.env.status = engine::tf!("Sostituiti {} oggetti", "Replaced {} objects", n);
                    }
                    5 => {
                        e.total_replace(&src);
                        app.env.status = tx("Ambiente sostituito: riassegna le tracce agli oggetti", "Environment replaced: reassign tracks to objects").into();
                    }
                    _ => {
                        let actions = e.auto_custom(&src, env::AssignBy::Keep);
                        app.env.custom = Some(CustomState { src, actions, sel: Vec::new() });
                    }
                }
                let _ = id;
            }
        }
    });
}

fn toolbar(app: &mut SonoraApp, ui: &mut Ui, id: u64) {
    let Some(i) = wi(app, id) else { return };
    ui.horizontal(|ui| {
        layer_menu(app, ui, id);
        ui.separator();
        let cur = app.env.wins[i].tool;
        for t in Tool::ALL {
            if crate::theme::sel_label(ui, cur == t, t.name()).clicked() {
                app.env.wins[i].tool = t;
            }
        }
        if !app.env.status.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new(&app.env.status).weak());
        }
    });
}

/// Menu a comparsa Livello (con Alt sposta gli oggetti selezionati nel livello scelto).
fn layer_menu(app: &mut SonoraApp, ui: &mut Ui, id: u64) {
    let Some(i) = wi(app, id) else { return };
    let cur = app.env.wins[i].layer;
    let layers: Vec<(u32, String)> = app.project.environment.layers.iter().map(|l| (l.id, layer_label(&app.project.environment, l.id))).collect();
    egui::ComboBox::from_id_salt(("env_layer", id)).selected_text(layer_label(&app.project.environment, cur)).width(170.0).show_ui(ui, |ui| {
        for (lid, name) in layers {
            if crate::theme::sel_label(ui, lid == cur, name).clicked() {
                let alt = ui.input(|i| i.modifiers.alt);
                if alt && lid != LAYER_ALL {
                    let sel = app.env.wins[i].sel.clone();
                    for s in sel {
                        if let Some(o) = app.project.environment.obj_mut(s) {
                            o.layer = lid;
                        }
                    }
                } else {
                    app.env.wins[i].sel.clear();
                }
                let w = &mut app.env.wins[i];
                if w.layer != lid {
                    w.prev_layer = w.layer;
                    w.layer = lid;
                }
            }
        }
        ui.separator();
        if crate::theme::btn(ui, tx("Crea livello", "Create Layer")).clicked() {
            run(app, id, "Create Layer");
        }
        if crate::theme::btn(ui, tx("Rinomina livello", "Rename Layer")).clicked() {
            run(app, id, "Rename Layer");
        }
        if crate::theme::btn(ui, tx("Elimina livello", "Delete Layer")).clicked() {
            run(app, id, "Delete Layer");
        }
    });
}

// ───────────────────────────── inspector ─────────────────────────────

/// Icone degli oggetti (etichette disegnate, nessun glifo esterno).
pub const ICONS: [&str; 12] = ["MIDI", "Synth", "Keys", "Drums", "Bass", "Guitar", "Strings", "Brass", "Voice", "FX", "Mixer", "Tape"];

fn ports_list(app: &SonoraApp) -> Vec<String> {
    app.midi_out.port_names.clone()
}

fn port_combo(ui: &mut Ui, salt: impl std::hash::Hash + std::fmt::Debug, port: &mut String, ports: &[String]) -> bool {
    let label = match port.as_str() {
        "" => tx("Off", "Off").to_string(),
        env::PORT_ALL => tx("Tutte", "All").to_string(),
        p => p.to_string(),
    };
    let before = port.clone();
    egui::ComboBox::from_id_salt(salt).selected_text(label).width(130.0).show_ui(ui, |ui| {
        crate::theme::sel_value(ui, port, String::new(), tx("Off", "Off"));
        crate::theme::sel_value(ui, port, env::PORT_ALL.to_string(), tx("Tutte", "All"));
        for p in ports {
            crate::theme::sel_value(ui, port, p.clone(), p);
        }
    });
    *port != before
}

fn chan(ui: &mut Ui, salt: impl std::hash::Hash + std::fmt::Debug, ch: &mut u8, all: bool) -> bool {
    let before = *ch;
    let t = if *ch == 0 { tx("Tutti", "All").to_string() } else { ch.to_string() };
    egui::ComboBox::from_id_salt(salt).selected_text(t).width(60.0).show_ui(ui, |ui| {
        if all {
            crate::theme::sel_value(ui, ch, 0, tx("Tutti", "All"));
        }
        for c in 1..=16u8 {
            crate::theme::sel_value(ui, ch, c, c.to_string());
        }
    });
    *ch != before
}

fn note_drag(ui: &mut Ui, v: &mut u8) -> bool {
    ui.add(egui::DragValue::new(v).range(0..=127).custom_formatter(|n, _| env::note_name(n as u8))).changed()
}

fn div_combo(ui: &mut Ui, salt: impl std::hash::Hash + std::fmt::Debug, v: &mut u32, none: &str) -> bool {
    let before = *v;
    let t = if *v == 0 { none.to_string() } else { env::DIVISIONS.iter().find(|d| d.0 == *v).map(|d| d.1.to_string()).unwrap_or_else(|| format!("{} tick", v)) };
    egui::ComboBox::from_id_salt(salt).selected_text(t).width(80.0).show_ui(ui, |ui| {
        crate::theme::sel_value(ui, v, 0, none);
        for (t, n) in env::DIVISIONS {
            crate::theme::sel_value(ui, v, t, n);
        }
    });
    *v != before
}

fn row(ui: &mut Ui, label: &str, f: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized([90.0, 18.0], egui::Label::new(label));
        f(ui);
    });
}

fn inspector(app: &mut SonoraApp, ui: &mut Ui, id: u64) {
    let Some(i) = wi(app, id) else { return };
    ui.horizontal(|ui| {
        if ui.small_button("▾").on_hover_text(tx("Nascondi inspector", "Hide Inspector")).clicked() {
            app.env.wins[i].inspector = false;
        }
        ui.strong(tx("Livello", "Layer"));
    });
    layer_menu(app, ui, id);
    ui.separator();
    let sel = app.env.wins[i].sel.clone();
    let sub = app.env.wins[i].sub.filter(|s| sel.first() == Some(&s.0)).map(|s| s.1);
    let Some(&oid) = sel.first() else {
        ui.label(egui::RichText::new(tx("Nessun oggetto selezionato", "No object selected")).weak());
        return;
    };
    let ports = ports_list(app);
    let selected_track = app.selected_track;
    let mut send_setup: Option<Vec<Ev>> = None;
    let mut open_ed: Option<EdKind> = None;
    let mut ask_multi = false;
    let tracks_art: Vec<String> = {
        let mut v: Vec<String> = app.project.tracks.iter().filter_map(|t| t.articulation.as_ref().map(|a| a.name.clone())).collect();
        v.sort();
        v.dedup();
        v
    };
    let styles: Vec<(u8, String)> = std::iter::once((0u8, tx("Automatico", "Auto").to_string())).chain(app.project.staff_styles.iter().enumerate().map(|(k, s)| ((k + 1).min(255) as u8, s.name.clone()))).collect();
    let fader_val = app.env.values.get(&oid).copied();
    let mut fader_cmd: Option<EnvCmd> = None;
    let e = &mut app.project.environment;
    let layers: Vec<(u32, String)> = e.layers.iter().filter(|l| l.id != LAYER_ALL).map(|l| (l.id, l.name.clone())).collect();
    let Some(o) = e.obj_mut(oid) else { return };
    let (ten, tit) = o.kind.type_name();
    ui.label(egui::RichText::new(tx(tit, ten)).weak());
    row(ui, tx("Nome", "Name"), |ui| {
        ui.text_edit_singleline(&mut o.name);
    });
    row(ui, tx("Icona", "Icon"), |ui| {
        egui::ComboBox::from_id_salt(("icon", oid)).selected_text(ICONS[o.icon as usize % ICONS.len()]).width(90.0).show_ui(ui, |ui| {
            for (k, n) in ICONS.iter().enumerate() {
                crate::theme::sel_value(ui, &mut o.icon, k as u16, *n);
            }
        });
    });
    crate::theme::check_box(ui, &mut o.assignable, tx("Assegnabile", "Assignable"));
    crate::theme::menu_btn(ui, tx("Colore…", "Color…"), |ui| {
        if let Some(c) = crate::trackmenu::color_palette(ui, o.color) {
            o.color = c;
            ui.close();
        }
    });
    row(ui, tx("Livello", "Layer"), |ui| {
        egui::ComboBox::from_id_salt(("objlayer", oid)).selected_text(layers.iter().find(|l| l.0 == o.layer).map(|l| l.1.clone()).unwrap_or_default()).width(110.0).show_ui(ui, |ui| {
            for (l, n) in &layers {
                crate::theme::sel_value(ui, &mut o.layer, *l, n);
            }
        });
    });
    row(ui, "X/Y", |ui| {
        ui.add(egui::DragValue::new(&mut o.x));
        ui.add(egui::DragValue::new(&mut o.y));
    });
    row(ui, tx("Dimensioni", "Size"), |ui| {
        ui.add(egui::DragValue::new(&mut o.w).range(8..=4000));
        ui.add(egui::DragValue::new(&mut o.h).range(8..=4000));
    });
    ui.separator();
    match &mut o.kind {
        Kind::Instrument(p) => {
            if inst_ui(ui, oid, p, &ports, true, &tracks_art, &styles, &mut open_ed) {
                send_setup = Some(env::inst_setup(p, p.channel));
            }
        }
        Kind::Multi(m) => {
            ui.horizontal(|ui| {
                ui.label(tx("Sottocanale:", "Subchannel:"));
                ui.label(sub.map(|s| s.to_string()).unwrap_or_else(|| tx("oggetto intero", "whole object").into()));
            });
            match sub {
                Some(s) if s > 0 => {
                    let port = m.base.port.clone();
                    let sc = &mut m.subs[s as usize - 1];
                    crate::theme::check_box(ui, &mut sc.assignable, tx("Assegnabile (menu Riassegna traccia)", "Assignable (Reassign Track menu)"));
                    let mut ch = s;
                    row(ui, tx("Canale", "Channel"), |ui| {
                        if chan(ui, ("subch", oid), &mut ch, false) {
                            ask_multi = true;
                        }
                    });
                    if inst_ui(ui, oid, &mut sc.p, &ports, false, &tracks_art, &styles, &mut open_ed) {
                        let mut p = sc.p.clone();
                        p.port = port;
                        send_setup = Some(env::inst_setup(&p, s));
                    }
                }
                _ => {
                    row(ui, tx("Porta", "Port"), |ui| {
                        port_combo(ui, ("mport", oid), &mut m.base.port, &ports);
                    });
                    ui.label(egui::RichText::new(tx("Doppio clic sull'oggetto: finestra Multi-strumento", "Double-click the object: Multi-Instrument window")).weak());
                    if crate::theme::btn(ui, tx("Apri finestra Multi-strumento…", "Open Multi-Instrument Window…")).clicked() {
                        open_ed = Some(EdKind::Multi);
                    }
                }
            }
        }
        Kind::Mapped(m) => {
            row(ui, tx("Porta", "Port"), |ui| {
                port_combo(ui, ("mpport", oid), &mut m.base.port, &ports);
            });
            row(ui, tx("Canale", "Channel"), |ui| {
                chan(ui, ("mpch", oid), &mut m.base.channel, true);
            });
            let p = &mut m.base;
            ui.horizontal(|ui| {
                crate::theme::check_box(ui, &mut p.program_on, tx("Programma", "Program"));
                ui.add(egui::DragValue::new(&mut p.program).range(0..=127));
            });
            row(ui, tx("Velocity", "Velocity"), |ui| {
                ui.add(egui::DragValue::new(&mut p.velocity).range(-99..=99));
            });
            row(ui, tx("Ritardo (ms)", "Delay (ms)"), |ui| {
                ui.add(egui::DragValue::new(&mut p.delay_ms).range(0..=500));
            });
            crate::theme::check_box(ui, &mut p.no_reset, tx("Nessuna reimpostazione", "No Reset"));
            if crate::theme::btn(ui, tx("Apri finestra Strumento mappato…", "Open Mapped Instrument Window…")).clicked() {
                open_ed = Some(EdKind::Mapped);
            }
        }
        Kind::TouchTracks(_) => {
            if crate::theme::btn(ui, tx("Apri finestra Touch Tracks…", "Open Touch Tracks Window…")).clicked() {
                open_ed = Some(EdKind::Touch);
            }
        }
        Kind::Fader(f) => {
            let v = fader_val.unwrap_or(f.value);
            fader_ui(ui, oid, f, v, &mut open_ed, &mut fader_cmd);
        }
        Kind::Alias { reference, channel, share_name, share_size } => {
            let r = *reference;
            row(ui, tx("Riferimento", "Reference"), |ui| {
                ui.label(format!("#{r}"));
            });
            row(ui, tx("Canale", "Channel"), |ui| {
                chan(ui, ("alch", oid), channel, true);
            });
            crate::theme::check_box(ui, share_name, tx("Condividi nome", "Share Name"));
            crate::theme::check_box(ui, share_size, tx("Condividi dimensioni", "Share Size"));
        }
        Kind::GmMixer(g) => {
            row(ui, tx("Porta", "Port"), |ui| {
                port_combo(ui, ("gmport", oid), &mut g.port, &ports);
            });
            row(ui, tx("Canale", "Channel"), |ui| {
                chan(ui, ("gmch", oid), &mut g.channel, false);
            });
            crate::theme::check_box(ui, &mut g.legend, tx("Legenda", "Legend"));
            crate::theme::check_box(ui, &mut g.bank, tx("Banco", "Bank"));
            crate::theme::check_box(ui, &mut g.fx_controls, tx("Controlli effetti GS/XG", "GS/XG Effect Controls"));
        }
        Kind::MmcRecord { extra, buttons, .. } => {
            crate::theme::check_box(ui, extra, tx("Extra (V TC A1 A2)", "Extra (V TC A1 A2)"));
            row(ui, tx("Tracce", "Tracks"), |ui| {
                ui.add(egui::DragValue::new(buttons).range(1..=48));
            });
        }
        Kind::Keyboard { channel, velocity, lowest } => {
            row(ui, tx("Canale", "Channel"), |ui| {
                chan(ui, ("kbch", oid), channel, false);
            });
            row(ui, tx("Velocity", "Velocity"), |ui| {
                ui.add(egui::DragValue::new(velocity).range(1..=127));
            });
            row(ui, tx("Più bassa", "Lowest"), |ui| {
                ui.add(egui::DragValue::new(lowest).range(0..=9).custom_formatter(|n, _| format!("C{}", n as i32 - 2)));
            });
        }
        Kind::Macro { auto_fader, show_all, no_reset, protected } => {
            crate::theme::check_box(ui, auto_fader, tx("Fader automatici", "Auto Fader"));
            crate::theme::check_box(ui, show_all, tx("Mostra tutto", "Show All"));
            crate::theme::check_box(ui, no_reset, tx("Nessuna reimpostazione", "No Reset"));
            crate::theme::check_box(ui, protected, tx("Protetta", "Protected"));
            ui.label(egui::RichText::new(tx("Doppio clic su una parte vuota: scomponi la macro", "Double-click an empty part: unpack the macro")).weak());
        }
        Kind::Arpeggiator(a) => arp_ui(ui, oid, a),
        Kind::Transformer(_) => {
            if crate::theme::btn(ui, tx("Apri finestra Transformer…", "Open Transformer Window…")).clicked() {
                open_ed = Some(EdKind::Transformer);
            }
        }
        Kind::DelayLine(d) => {
            crate::theme::check_box(ui, &mut d.thru_original, tx("Originale passante", "Thru Original"));
            row(ui, tx("Ripetizioni", "Repeats"), |ui| {
                ui.add(egui::DragValue::new(&mut d.repeats).range(0..=99));
            });
            row(ui, tx("Ritardo", "Delay"), |ui| {
                div_combo(ui, ("dldiv", oid), &mut d.delay, "—");
                ui.add(egui::DragValue::new(&mut d.delay).range(1..=983040).suffix(" t"));
            });
            row(ui, tx("Trasposizione", "Transposition"), |ui| {
                ui.add(egui::DragValue::new(&mut d.transpose).range(-96..=96));
            });
            row(ui, tx("Velocity", "Velocity"), |ui| {
                ui.add(egui::DragValue::new(&mut d.velocity).range(-99..=99));
            });
        }
        Kind::VoiceLimiter(l) => {
            row(ui, tx("Voci", "Voices"), |ui| {
                ui.add(egui::DragValue::new(&mut l.voices).range(1..=32));
            });
            row(ui, tx("Priorità", "Priority"), |ui| {
                egui::ComboBox::from_id_salt(("vlp", oid)).selected_text(format!("{:?}", l.priority)).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut l.priority, env::Priority::Last, "Last");
                    crate::theme::sel_value(ui, &mut l.priority, env::Priority::Top, "Top");
                    crate::theme::sel_value(ui, &mut l.priority, env::Priority::Bottom, "Bottom");
                });
            });
            row(ui, "VelOn-Min", |ui| {
                ui.add(egui::DragValue::new(&mut l.vel_min).range(1..=127));
            });
        }
        Kind::ChordMemorizer(c) => {
            row(ui, tx("Canale", "Channel"), |ui| {
                chan(ui, ("cmch", oid), &mut c.channel, true);
            });
            row(ui, tx("Limite tonalità", "Key Limit"), |ui| {
                note_drag(ui, &mut c.key_lo);
                note_drag(ui, &mut c.key_hi);
            });
            row(ui, tx("Trasposizione", "Transposition"), |ui| {
                ui.add(egui::DragValue::new(&mut c.transpose).range(-48..=48));
            });
            row(ui, tx("Tonalità", "Key"), |ui| {
                ui.add(egui::DragValue::new(&mut c.key).range(-11..=11));
            });
            crate::theme::check_box(ui, &mut c.cable_split, tx("Divisione cavi", "Cable Split"));
            if crate::theme::btn(ui, tx("Apri finestra Memorizzatore accordi…", "Open Chord Memorizer Window…")).clicked() {
                open_ed = Some(EdKind::Chord);
            }
        }
        Kind::SequencerInput { channelize } => {
            crate::theme::check_box(ui, channelize, tx("Channelize (canale dell'oggetto della traccia selezionata)", "Channelize (channel of the selected track's object)"));
        }
        Kind::PhysicalInput => {
            ui.label(egui::RichText::new(tx("Uscita superiore SUM: eventi delle porte non collegate separatamente; poi un'uscita per porta.", "Top output SUM: events of ports not cabled separately; then one output per port.")).weak());
        }
        Kind::MidiClick => {
            let c = &mut app.project.click;
            crate::theme::check_box(ui, &mut c.midi_click, tx("Clic MIDI attivo", "MIDI Click on"));
            let units = [tx("Battuta", "Bar"), tx("Movimento", "Beat"), tx("Suddivisione", "Division")];
            for (k, u) in units.iter().enumerate() {
                ui.horizontal(|ui| {
                    crate::theme::check_box(ui, &mut c.units[k], *u);
                    ui.add(egui::DragValue::new(&mut c.midi_channels[k]).range(1..=16).prefix("Ch "));
                    note_drag(ui, &mut c.midi_notes[k]);
                    ui.add(egui::DragValue::new(&mut c.midi_velocities[k]).range(1..=127).prefix("V "));
                });
            }
            row(ui, tx("Porta MIDI", "MIDI Port"), |ui| {
                port_combo(ui, ("clkport", oid), &mut c.midi_port, &ports);
            });
            return;
        }
        Kind::ChannelStrip(s) => {
            row(ui, tx("Dispositivo", "Device"), |ui| {
                ui.text_edit_singleline(&mut s.device);
            });
            row(ui, tx("Canale", "Channel"), |ui| {
                egui::ComboBox::from_id_salt(("csty", oid)).selected_text(format!("{} {}", s.ty.name(), s.number)).show_ui(ui, |ui| {
                    for t in env::StripType::ALL {
                        crate::theme::sel_value(ui, &mut s.ty, t, t.name());
                    }
                });
                ui.add(egui::DragValue::new(&mut s.number).range(1..=256));
            });
            row(ui, tx("Canale MIDI", "MIDI Channel"), |ui| {
                chan(ui, ("csmidi", oid), &mut s.midi_channel, true);
            });
            crate::theme::check_box(ui, &mut s.q_reference, tx("Riferimento Q", "Q-Reference"));
            row(ui, tx("Modo Flex", "Flex Mode"), |ui| {
                egui::ComboBox::from_id_salt(("csflex", oid)).selected_text(FLEX[s.flex_mode as usize % FLEX.len()]).show_ui(ui, |ui| {
                    for (k, n) in FLEX.iter().enumerate() {
                        crate::theme::sel_value(ui, &mut s.flex_mode, k as u8, *n);
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(tx("Mostra:", "Show:"));
                crate::theme::check_box(ui, &mut s.show_eq, "EQ");
                crate::theme::check_box(ui, &mut s.show_inserts, "Inserts");
                crate::theme::check_box(ui, &mut s.show_sends, "Sends");
                crate::theme::check_box(ui, &mut s.show_io, "I/O");
            });
        }
        Kind::Monitor | Kind::Ornament | Kind::ChannelSplitter => {}
    }
    if ask_multi {
        app.env.ask_multi_ch = true;
    }
    if let Some(k) = open_ed {
        if !app.env.editors.contains(&(oid, k)) {
            app.env.editors.push((oid, k));
        }
    }
    if let Some(evs) = send_setup {
        send(app, EnvCmd::Emit { obj: oid, evs });
    }
    if let Some(c) = fader_cmd {
        send(app, c);
    }
    let _ = selected_track;
}

const FLEX: [&str; 7] = ["Off", "Slicing", "Rhythmic", "Monophonic", "Polyphonic", "Speed (FX)", "Tempophone (FX)"];

/// Parametri dello strumento standard (anche sottocanale). true = valori da inviare.
#[allow(clippy::too_many_arguments)]
fn inst_ui(ui: &mut Ui, oid: ObjId, p: &mut env::InstParams, ports: &[String], with_port: bool, arts: &[String], styles: &[(u8, String)], open_ed: &mut Option<EdKind>) -> bool {
    let before = (p.program_on, p.program, p.bank, p.volume_on, p.volume, p.pan_on, p.pan);
    if with_port {
        row(ui, tx("Porta", "Port"), |ui| {
            port_combo(ui, ("iport", oid), &mut p.port, ports);
        });
        row(ui, tx("Canale", "Channel"), |ui| {
            chan(ui, ("ich", oid), &mut p.channel, true);
        });
    }
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, &mut p.program_on, tx("Programma", "Program"));
        ui.add(egui::DragValue::new(&mut p.program).range(0..=127));
    });
    row(ui, tx("Banco", "Bank"), |ui| {
        ui.add(egui::DragValue::new(&mut p.bank).range(-1..=15).custom_formatter(|v, _| if v < 0.0 { "—".into() } else { format!("{v}") }));
        egui::ComboBox::from_id_salt(("bfmt", oid)).selected_text(bank_fmt_name(p.bank_format)).width(90.0).show_ui(ui, |ui| {
            for f in env::BankFormat::ALL {
                crate::theme::sel_value(ui, &mut p.bank_format, f, bank_fmt_name(f));
            }
        });
    });
    if p.bank_format == env::BankFormat::Custom && ui.small_button(tx("Messaggi personalizzati…", "Custom Messages…")).clicked() {
        if p.custom_banks.is_empty() {
            p.custom_banks = env::default_custom_banks();
        }
        *open_ed = Some(EdKind::CustomBanks);
    }
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, &mut p.volume_on, tx("Volume", "Volume"));
        ui.add(egui::DragValue::new(&mut p.volume).range(0..=127));
    });
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, &mut p.pan_on, tx("Panning", "Pan"));
        ui.add(egui::DragValue::new(&mut p.pan).range(0..=127).custom_formatter(|v, _| format!("{}", v as i32 - 64)));
    });
    row(ui, tx("Trasposizione", "Transposition"), |ui| {
        ui.add(egui::DragValue::new(&mut p.transpose).range(-96..=96));
    });
    row(ui, tx("Velocity", "Velocity"), |ui| {
        ui.add(egui::DragValue::new(&mut p.velocity).range(-99..=99));
    });
    row(ui, tx("Limite tonalità", "Key Limit"), |ui| {
        note_drag(ui, &mut p.key_lo);
        note_drag(ui, &mut p.key_hi);
    });
    row(ui, tx("Limite vel.", "Vel Limit"), |ui| {
        ui.add(egui::DragValue::new(&mut p.vel_lo).range(1..=127));
        ui.add(egui::DragValue::new(&mut p.vel_hi).range(1..=127));
    });
    row(ui, tx("Ritardo (ms)", "Delay (ms)"), |ui| {
        ui.add(egui::DragValue::new(&mut p.delay_ms).range(0..=500));
    });
    crate::theme::check_box(ui, &mut p.no_transpose, tx("Non trasporre", "No Transpose"));
    crate::theme::check_box(ui, &mut p.no_reset, tx("Nessuna reimpostazione", "No Reset"));
    row(ui, tx("Stile pentagramma", "Staff Style"), |ui| {
        egui::ComboBox::from_id_salt(("sst", oid)).selected_text(styles.iter().find(|s| s.0 == p.staff_style).map(|s| s.1.clone()).unwrap_or_default()).show_ui(ui, |ui| {
            for (k, n) in styles {
                crate::theme::sel_value(ui, &mut p.staff_style, *k, n);
            }
        });
    });
    row(ui, tx("Set di articolazioni", "Articulation Set"), |ui| {
        egui::ComboBox::from_id_salt(("art", oid)).selected_text(if p.articulation.is_empty() { tx("Nessuno", "None").to_string() } else { p.articulation.clone() }).show_ui(ui, |ui| {
            crate::theme::sel_value(ui, &mut p.articulation, String::new(), tx("Nessuno", "None"));
            for a in arts {
                crate::theme::sel_value(ui, &mut p.articulation, a.clone(), a);
            }
        });
    });
    let after = (p.program_on, p.program, p.bank, p.volume_on, p.volume, p.pan_on, p.pan);
    // Con la casella attiva le modifiche si inviano subito.
    after != before && (p.program_on || p.volume_on || p.pan_on)
}

fn bank_fmt_name(f: env::BankFormat) -> &'static str {
    match f {
        env::BankFormat::Cc32 => "Control 32",
        env::BankFormat::Cc0 => "Control 0",
        env::BankFormat::Cc0Cc32 => "Ctrl 0 + 32",
        env::BankFormat::ProgramBank => "Program",
        env::BankFormat::None => "—",
        env::BankFormat::Custom => tx("Personalizzato", "Custom"),
    }
}

fn def_ui(ui: &mut Ui, salt: impl std::hash::Hash + Copy + std::fmt::Debug, label: &str, d: &mut env::Def) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_sized([50.0, 18.0], egui::Label::new(label));
        egui::ComboBox::from_id_salt((salt, "ty")).selected_text(d.ty.name()).width(80.0).show_ui(ui, |ui| {
            for t in EvType::ALL {
                changed |= crate::theme::sel_value(ui, &mut d.ty, t, t.name()).changed();
            }
        });
    });
    ui.horizontal(|ui| {
        ui.add_sized([50.0, 18.0], egui::Label::new(""));
        changed |= ui.add(egui::DragValue::new(&mut d.ch).range(1..=16).prefix("Ch ")).changed();
        changed |= ui.add(egui::DragValue::new(&mut d.d1).range(0..=127).prefix("-1- ")).changed();
        if d.ty == EvType::Control {
            crate::theme::menu_btn(ui, "▾", |ui| {
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for n in 0..128u8 {
                        if crate::theme::btn(ui, format!("{n} {}", engine::model::cc_name(n))).clicked() {
                            d.d1 = n;
                            changed = true;
                            ui.close();
                        }
                    }
                });
            });
        }
    });
    changed
}

fn fader_ui(ui: &mut Ui, oid: ObjId, f: &mut env::FaderParams, v: i32, open_ed: &mut Option<EdKind>, cmd: &mut Option<EnvCmd>) {
    row(ui, tx("Stile", "Style"), |ui| {
        egui::ComboBox::from_id_salt(("fst", oid)).selected_text(f.style.name()).show_ui(ui, |ui| {
            for s in env::FaderStyle::ALL {
                if crate::theme::sel_value(ui, &mut f.style, s, s.name()).changed() && s == env::FaderStyle::Text && f.texts.is_empty() {
                    f.texts = (f.range.0..=f.range.1).map(|i| i.to_string()).collect();
                }
            }
        });
    });
    let vector = f.style == env::FaderStyle::Vector;
    let was_sysex = f.output.ty == EvType::SysEx || f.input.ty == EvType::SysEx;
    def_ui(ui, ("fin", oid), if vector { "Vert" } else { tx("Ingresso", "Input") }, &mut f.input);
    def_ui(ui, ("fout", oid), if vector { "Horz" } else { tx("Uscita", "Output") }, &mut f.output);
    // Scegliendo SysEx si apre la finestra SysEx Fader.
    if !was_sysex && (f.output.ty == EvType::SysEx || f.input.ty == EvType::SysEx) {
        if f.sysex.is_empty() {
            f.sysex.push(env::SysexMsg::default());
        }
        *open_ed = Some(EdKind::SysexFader);
    }
    row(ui, tx("Intervallo", "Range"), |ui| {
        let max = if f.filter == env::FaderFilter::Bit14 { 16383 } else { 127 };
        ui.add(egui::DragValue::new(&mut f.range.0).range(0..=max));
        ui.add(egui::DragValue::new(&mut f.range.1).range(0..=max));
    });
    row(ui, tx("Valore come", "Value as"), |ui| {
        egui::ComboBox::from_id_salt(("fva", oid)).selected_text(f.value_as.name()).show_ui(ui, |ui| {
            for a in env::ValueAs::ALL {
                crate::theme::sel_value(ui, &mut f.value_as, a, a.name());
            }
        });
    });
    row(ui, tx("Filtro", "Filter"), |ui| {
        egui::ComboBox::from_id_salt(("ffl", oid)).selected_text(f.filter.name()).show_ui(ui, |ui| {
            for a in env::FaderFilter::ALL {
                crate::theme::sel_value(ui, &mut f.filter, a, a.name());
            }
        });
    });
    crate::theme::check_box(ui, &mut f.feedback, tx("Feedback", "Feedback"));
    row(ui, tx("Valore", "Value"), |ui| {
        let mut nv = v;
        if ui.add(egui::DragValue::new(&mut nv).range(f.range.0.min(f.range.1)..=f.range.1.max(f.range.0))).changed() {
            f.value = nv;
            *cmd = Some(EnvCmd::Fader { obj: oid, v: nv, v2: None, release: true });
        }
        ui.label(f.display(nv));
    });
    if f.style == env::FaderStyle::Text {
        crate::theme::check_box(ui, &mut f.behave_as_menu, tx("Comportati come menu", "Behave as Menu"));
        if crate::theme::btn(ui, tx("Finestra Text Fader…", "Text Fader Window…")).clicked() {
            *open_ed = Some(EdKind::TextFader);
        }
    }
    if f.output.ty == EvType::SysEx && crate::theme::btn(ui, tx("Finestra SysEx Fader…", "SysEx Fader Window…")).clicked() {
        *open_ed = Some(EdKind::SysexFader);
    }
}

fn arp_ui(ui: &mut Ui, oid: ObjId, a: &mut env::ArpParams) {
    row(ui, tx("Direzione", "Direction"), |ui| {
        egui::ComboBox::from_id_salt(("adir", oid)).selected_text(a.direction.name()).show_ui(ui, |ui| {
            for d in env::ArpDir::ALL {
                crate::theme::sel_value(ui, &mut a.direction, d, d.name());
            }
        });
    });
    row(ui, tx("Velocity", "Velocity"), |ui| {
        ui.add(egui::DragValue::new(&mut a.velocity).range(0..=128).custom_formatter(|v, _| match v as u8 {
            0 => "Original".into(),
            128 => "Random".into(),
            n => n.to_string(),
        }));
    });
    row(ui, tx("Limite tonalità", "Key Limit"), |ui| {
        note_drag(ui, &mut a.key_lo);
        note_drag(ui, &mut a.key_hi);
    });
    row(ui, tx("Risoluzione", "Resolution"), |ui| {
        div_combo(ui, ("ares", oid), &mut a.resolution, "None");
    });
    row(ui, tx("Durata", "Length"), |ui| {
        div_combo(ui, ("alen", oid), &mut a.length, "Original");
    });
    row(ui, tx("Aggancia a", "Snap to"), |ui| {
        div_combo(ui, ("asnap", oid), &mut a.snap, "None");
    });
    crate::theme::check_box(ui, &mut a.repeat, tx("Ripeti", "Repeat"));
    row(ui, tx("Ottave", "Octaves"), |ui| {
        ui.add(egui::DragValue::new(&mut a.octaves).range(1..=10));
    });
    row(ui, "Crescendo", |ui| {
        ui.add(egui::DragValue::new(&mut a.crescendo).range(-99..=99));
    });
    row(ui, tx("Controller base", "Controller Base"), |ui| {
        let mut on = a.ctrl_base.is_some();
        if crate::theme::check_box(ui, &mut on, "").changed() {
            a.ctrl_base = on.then_some(20);
        }
        if let Some(b) = &mut a.ctrl_base {
            ui.add(egui::DragValue::new(b).range(0..=118));
        } else {
            ui.label("Off");
        }
    });
}

// ───────────────────────────── area grafica ─────────────────────────────

fn col(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Numero di triangoli d'uscita dell'oggetto.
fn n_outs(e: &Environment, o: &env::Object, nports: usize) -> u16 {
    let used = e.cables.iter().filter(|c| c.from == o.id).map(|c| c.out + 1).max().unwrap_or(0);
    match &o.kind {
        Kind::ChannelSplitter => 17,
        Kind::PhysicalInput => 1 + nports.max(4) as u16,
        Kind::Ornament | Kind::ChannelStrip(_) | Kind::SequencerInput { .. } => 0,
        _ => used + 1,
    }
}

fn out_pos(o: &env::Object, k: u16, origin: Pos2) -> Pos2 {
    pos2(origin.x + (o.x + o.w) as f32 + 4.0, origin.y + o.y as f32 + 7.0 + k as f32 * 9.0)
}

fn obj_rect(o: &env::Object, origin: Pos2) -> Rect {
    Rect::from_min_size(origin + vec2(o.x as f32, o.y as f32), vec2(o.w as f32, o.h as f32))
}

fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-3)).clamp(0.0, 1.0);
    (a + ab * t - p).length()
}

/// Oggetti visibili nella finestra: del livello e globali; le macro mostrano il contenuto
/// (tutto con «Mostra tutto», altrimenti fader, monitor, ornamenti e tastiere).
fn visible(e: &Environment, layer: u32) -> Vec<ObjId> {
    let mut v: Vec<&env::Object> = e
        .objects
        .iter()
        .filter(|o| layer == LAYER_ALL || o.layer == layer || o.layer == LAYER_GLOBAL)
        .filter(|o| match o.parent.and_then(|p| e.obj(p)) {
            Some(m) => matches!(m.kind, Kind::Macro { show_all: true, .. }) || o.kind.is_fader_like(),
            None => o.parent.is_none(),
        })
        .collect();
    // Ornamenti dietro, poi macro, poi il resto.
    v.sort_by_key(|o| match o.kind {
        Kind::Ornament => 0,
        Kind::Macro { .. } => 1,
        _ => 2,
    });
    v.into_iter().map(|o| o.id).collect()
}

fn canvas(app: &mut SonoraApp, ui: &mut Ui, id: u64) {
    let Some(i) = wi(app, id) else { return };
    let layer = app.env.wins[i].layer;
    let e = &app.project.environment;
    let vis = visible(e, layer);
    let ext = vis.iter().filter_map(|v| e.obj(*v)).fold(vec2(600.0, 400.0), |a, o| vec2(a.x.max((o.x + o.w) as f32 + 200.0), a.y.max((o.y + o.h) as f32 + 200.0)));
    let bg = if e.protect && !e.show_cables { Color32::from_rgb(52, 56, 66) } else { ui.visuals().extreme_bg_color };
    egui::ScrollArea::both().id_salt(("env_canvas", id)).auto_shrink([false, false]).show(ui, |ui| {
        let (rect, resp) = ui.allocate_exact_size(ext.max(ui.available_size()), Sense::click_and_drag());
        ui.painter().rect_filled(rect, 0.0, bg);
        if let Some(i) = wi(app, id) {
            app.env.wins[i].canvas = ui.clip_rect().intersect(rect);
            app.env.wins[i].origin = rect.min;
        }
        draw(app, ui, id, rect.min, &vis);
        interact(app, ui, id, rect.min, &vis, &resp);
    });
}

fn draw(app: &SonoraApp, ui: &Ui, id: u64, origin: Pos2, vis: &[ObjId]) {
    let Some(i) = wi(app, id) else { return };
    let w = &app.env.wins[i];
    let e = &app.project.environment;
    let p = ui.painter();
    let nports = app.midi.port_names.len();
    let font = FontId::proportional(11.0);
    let small = FontId::monospace(9.5);
    let text = ui.visuals().text_color();
    let sel_c = ui.visuals().selection.stroke.color;
    // Cavi.
    if e.show_cables {
        for (ci, c) in e.cables.iter().enumerate() {
            let (Some(f), Some(t)) = (e.obj(c.from), e.obj(c.to)) else { continue };
            if !vis.contains(&f.id) {
                continue;
            }
            let a = out_pos(f, c.out, origin);
            let color = if w.sel_cables.contains(&ci) || w.sel.contains(&f.id) || w.sel.contains(&t.id) { sel_c } else if e.colored_cables { col(f.color) } else { Color32::GRAY };
            if vis.contains(&t.id) {
                let r = obj_rect(t, origin);
                let b = pos2(r.left() - 2.0, r.top() + 8.0);
                p.line_segment([a, b], Stroke::new(1.5, color));
            } else {
                // Cavo verso un altro livello.
                let b = a + vec2(26.0, 0.0);
                p.line_segment([a, b], Stroke::new(1.5, color));
                p.text(b + vec2(3.0, 0.0), Align2::LEFT_CENTER, format!("→ {}: {}", layer_label(e, t.layer), t.name), small.clone(), color);
            }
        }
    }
    for oid in vis {
        let Some(o) = e.obj(*oid) else { continue };
        let r = obj_rect(o, origin);
        let selected = w.sel.contains(oid);
        let c = col(o.color);
        let frame = Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { sel_c } else { c.gamma_multiply(0.8) });
        match &o.kind {
            Kind::Ornament => {
                p.rect_filled(r, 3.0, c.gamma_multiply(0.35));
                p.rect_stroke(r, 3.0, frame, egui::StrokeKind::Inside);
            }
            Kind::Macro { .. } => {
                p.rect_filled(r, 2.0, Color32::from_gray(70).gamma_multiply(0.5));
                p.rect_stroke(r, 2.0, frame, egui::StrokeKind::Inside);
                p.text(r.left_top() + vec2(3.0, -1.0), Align2::LEFT_BOTTOM, &o.name, font.clone(), text);
            }
            Kind::Fader(f) => {
                let v = app.env.values.get(oid).copied().unwrap_or(f.value);
                draw_fader(p, r, f, v, app.env.values2.get(oid).copied().unwrap_or(f.value2), c, frame, &small, text, app.env.switch_pos.get(oid).copied().unwrap_or(0), e.cables.iter().filter(|x| x.from == *oid).count());
                p.text(r.center_bottom() + vec2(0.0, 1.0), Align2::CENTER_TOP, &o.name, small.clone(), text);
            }
            Kind::Keyboard { lowest, .. } => {
                let held = app.env.keys.get(oid);
                let kw = 7.0;
                let n = ((r.width() / kw) as i32).max(7);
                let mut white = 0;
                let base = *lowest as i32 * 12;
                for k in 0..n * 12 / 7 + 1 {
                    let pitch = base + k;
                    if pitch > 127 {
                        break;
                    }
                    let black = matches!(pitch % 12, 1 | 3 | 6 | 8 | 10);
                    if black {
                        continue;
                    }
                    let x = r.left() + white as f32 * kw;
                    if x + kw > r.right() {
                        break;
                    }
                    let on = held.is_some_and(|h| h[pitch as usize] > 0);
                    p.rect_filled(Rect::from_min_size(pos2(x, r.top()), vec2(kw - 1.0, r.height())), 0.0, if on { sel_c } else { Color32::WHITE });
                    white += 1;
                }
                white = 0;
                for k in 0..n * 12 / 7 + 1 {
                    let pitch = base + k;
                    if pitch > 127 {
                        break;
                    }
                    let black = matches!(pitch % 12, 1 | 3 | 6 | 8 | 10);
                    if !black {
                        white += 1;
                        continue;
                    }
                    let x = r.left() + white as f32 * kw - 2.5;
                    if x + 5.0 > r.right() {
                        break;
                    }
                    let on = held.is_some_and(|h| h[pitch as usize] > 0);
                    p.rect_filled(Rect::from_min_size(pos2(x, r.top()), vec2(5.0, r.height() * 0.6)), 0.0, if on { sel_c } else { Color32::BLACK });
                }
                p.rect_stroke(r, 0.0, frame, egui::StrokeKind::Inside);
            }
            Kind::Monitor => {
                p.rect_filled(r, 2.0, Color32::from_gray(20));
                p.rect_stroke(r, 2.0, frame, egui::StrokeKind::Inside);
                let lines = ((r.height() - 14.0) / 11.0).max(1.0) as usize;
                if let Some(q) = app.env.monitors.get(oid) {
                    for (k, ev) in q.iter().rev().take(lines.min(32)).rev().enumerate() {
                        p.text(r.left_top() + vec2(3.0, 13.0 + k as f32 * 11.0), Align2::LEFT_TOP, ev.describe(), small.clone(), Color32::from_rgb(140, 230, 140));
                    }
                }
                p.text(r.left_top() + vec2(3.0, 1.0), Align2::LEFT_TOP, &o.name, small.clone(), text);
            }
            Kind::Multi(m) => {
                p.rect_filled(r, 3.0, c.gamma_multiply(0.3));
                p.rect_stroke(r, 3.0, frame, egui::StrokeKind::Inside);
                p.text(r.left_top() + vec2(4.0, 2.0), Align2::LEFT_TOP, format!("{} {}", ICONS[o.icon as usize % ICONS.len()], o.name), font.clone(), text);
                let cell = ((r.width() - 8.0) / 8.0).min((r.height() - 20.0) / 2.0);
                for k in 0..16 {
                    let cr = Rect::from_min_size(r.left_top() + vec2(4.0 + (k % 8) as f32 * cell, 18.0 + (k / 8) as f32 * cell), vec2(cell - 2.0, cell - 2.0));
                    let ssel = w.sub == Some((*oid, k as u8 + 1));
                    p.rect_filled(cr, 1.0, if ssel { sel_c } else { Color32::from_gray(50) });
                    p.text(cr.center(), Align2::CENTER_CENTER, (k + 1).to_string(), small.clone(), text);
                    if !m.subs[k].assignable {
                        p.line_segment([cr.left_bottom(), cr.right_top()], Stroke::new(1.0, Color32::RED));
                    }
                }
            }
            Kind::GmMixer(g) => {
                p.rect_filled(r, 2.0, Color32::from_gray(35));
                p.rect_stroke(r, 2.0, frame, egui::StrokeKind::Inside);
                let lx = if g.legend { 46.0 } else { 0.0 };
                if g.legend {
                    for (k, l) in ["Prog", "K1", "K2", "K3", "K4", "Vol", "Mute"].iter().enumerate() {
                        p.text(r.left_top() + vec2(3.0, 16.0 + k as f32 * 18.0), Align2::LEFT_TOP, *l, small.clone(), text);
                    }
                }
                let mw = 30.0;
                let n = (((r.width() - lx) / mw) as usize).min(16);
                for k in 0..n {
                    let m = &g.modules[k];
                    let x = r.left() + lx + k as f32 * mw;
                    p.text(pos2(x + mw / 2.0, r.top() + 3.0), Align2::CENTER_TOP, (g.channel as usize + k).min(16).to_string(), small.clone(), text);
                    p.text(pos2(x + mw / 2.0, r.top() + 16.0), Align2::CENTER_TOP, (m.program + 1).to_string(), small.clone(), text);
                    for (j, kn) in m.knobs.iter().enumerate() {
                        let cy = r.top() + 40.0 + j as f32 * 18.0;
                        p.circle_stroke(pos2(x + mw / 2.0, cy), 6.0, Stroke::new(1.0, Color32::GRAY));
                        let a = (kn.1 as f32 / 127.0 * 270.0 - 225.0).to_radians();
                        p.line_segment([pos2(x + mw / 2.0, cy), pos2(x + mw / 2.0 + a.cos() * 6.0, cy + a.sin() * 6.0)], Stroke::new(1.5, text));
                    }
                    let vr = Rect::from_min_max(pos2(x + 10.0, r.top() + 116.0), pos2(x + 20.0, r.bottom() - 34.0));
                    p.rect_filled(vr, 1.0, Color32::from_gray(15));
                    let fh = vr.height() * m.volume as f32 / 127.0;
                    p.rect_filled(Rect::from_min_max(pos2(vr.left(), vr.bottom() - fh), vr.right_bottom()), 1.0, c);
                    let mr = Rect::from_min_size(pos2(x + 4.0, r.bottom() - 30.0), vec2(mw - 8.0, 12.0));
                    p.rect_filled(mr, 2.0, if m.mute { Color32::from_rgb(60, 120, 220) } else { Color32::from_gray(60) });
                    p.text(mr.center(), Align2::CENTER_CENTER, "M", small.clone(), text);
                    if g.bank {
                        p.text(pos2(x + mw / 2.0, r.bottom() - 14.0), Align2::CENTER_TOP, format!("{}/{}", m.bank_msb, m.bank_lsb), small.clone(), text);
                    }
                }
            }
            Kind::MmcRecord { extra, buttons, armed } => {
                let labels: Vec<String> = (1..=*buttons as usize).map(|n| n.to_string()).chain(if *extra { vec!["V".into(), "TC".into(), "A1".into(), "A2".into()] } else { vec![] }).collect();
                let bw = r.width() / labels.len().max(1) as f32;
                for (k, l) in labels.iter().enumerate() {
                    let br = Rect::from_min_size(pos2(r.left() + k as f32 * bw, r.top()), vec2(bw - 1.0, r.height()));
                    let on = armed.get(k).copied().unwrap_or(false);
                    p.rect_filled(br, 2.0, if on { Color32::from_rgb(200, 40, 40) } else { Color32::from_gray(55) });
                    p.text(br.center(), Align2::CENTER_CENTER, l, small.clone(), text);
                }
                p.rect_stroke(r, 2.0, frame, egui::StrokeKind::Inside);
            }
            Kind::ChannelStrip(s) => {
                p.rect_filled(r, 2.0, Color32::from_gray(45));
                p.rect_stroke(r, 2.0, frame, egui::StrokeKind::Inside);
                p.text(r.center_top() + vec2(0.0, 3.0), Align2::CENTER_TOP, format!("{} {}", s.ty.name(), s.number), small.clone(), text);
                p.text(r.center_bottom() - vec2(0.0, 3.0), Align2::CENTER_BOTTOM, &o.name, small.clone(), text);
                if let Some(t) = s.track.and_then(|t| app.project.track(t)) {
                    let vr = Rect::from_min_max(pos2(r.center().x - 4.0, r.top() + 20.0), pos2(r.center().x + 4.0, r.bottom() - 20.0));
                    p.rect_filled(vr, 1.0, Color32::from_gray(15));
                    let f = ((t.volume_db + 60.0) / 66.0).clamp(0.0, 1.0);
                    p.rect_filled(Rect::from_min_max(pos2(vr.left(), vr.bottom() - vr.height() * f), vr.right_bottom()), 1.0, col(t.color));
                }
            }
            _ => {
                p.rect_filled(r, 4.0, c.gamma_multiply(0.3));
                p.rect_stroke(r, 4.0, frame, egui::StrokeKind::Inside);
                let (ten, tit) = o.kind.type_name();
                p.text(r.left_top() + vec2(4.0, 3.0), Align2::LEFT_TOP, ICONS[o.icon as usize % ICONS.len()], small.clone(), c);
                p.text(r.center() + vec2(0.0, 2.0), Align2::CENTER_CENTER, &o.name, font.clone(), text);
                let extra = match &o.kind {
                    Kind::Instrument(ip) => if ip.channel == 0 { "All".to_string() } else { format!("Ch {}", ip.channel) },
                    Kind::Mapped(m) => format!("Ch {}", m.base.channel),
                    Kind::Alias { .. } => format!("alias · {}", e.obj(match o.kind { Kind::Alias { reference, .. } => reference, _ => 0 }).map(|x| x.name.clone()).unwrap_or_default()),
                    _ => tx(tit, ten).to_string(),
                };
                p.text(r.center_bottom() - vec2(0.0, 2.0), Align2::CENTER_BOTTOM, extra, small.clone(), text.gamma_multiply(0.7));
            }
        }
        // Triangoli d'uscita (il primo pieno con l'uscita diretta alla porta).
        if e.show_cables {
            let has_port = o.kind.port().is_some_and(|p| !p.is_empty());
            for k in 0..n_outs(e, o, nports) {
                let t = out_pos(o, k, origin);
                let tri = vec![t + vec2(-3.0, -3.5), t + vec2(3.0, 0.0), t + vec2(-3.0, 3.5)];
                if k == 0 && has_port {
                    p.add(egui::Shape::convex_polygon(tri, Color32::WHITE, Stroke::NONE));
                } else {
                    p.add(egui::Shape::closed_line(tri, Stroke::new(1.0, Color32::from_gray(170))));
                }
                if matches!(o.kind, Kind::ChannelSplitter | Kind::PhysicalInput) {
                    let l = if k == 0 { "SUM".to_string() } else { k.to_string() };
                    p.text(t - vec2(6.0, 0.0), Align2::RIGHT_CENTER, l, FontId::monospace(7.5), text.gamma_multiply(0.7));
                }
            }
        }
        // Maniglia di ridimensionamento.
        if selected && !e.protect {
            p.rect_filled(Rect::from_min_size(r.right_bottom() - vec2(5.0, 5.0), vec2(5.0, 5.0)), 0.0, sel_c);
        }
    }
    // Trascinamento di un cavo.
    if let (Some(Drag::Cable { from, out }), Some(pp)) = (&w.drag, ui.ctx().pointer_latest_pos()) {
        if let Some(f) = e.obj(*from) {
            p.line_segment([out_pos(f, *out, origin), pp], Stroke::new(1.5, col(f.color)));
        }
    }
    if let (Some(Drag::Rubber { start }), Some(pp)) = (&w.drag, ui.ctx().pointer_latest_pos()) {
        p.rect_stroke(Rect::from_two_pos(*start, pp), 0.0, Stroke::new(1.0, sel_c), egui::StrokeKind::Inside);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_fader(p: &egui::Painter, r: Rect, f: &env::FaderParams, v: i32, v2: i32, c: Color32, frame: Stroke, font: &FontId, text: Color32, pos: u16, ncab: usize) {
    let (lo, hi) = (f.range.0.min(f.range.1), f.range.0.max(f.range.1));
    let t = if hi > lo { (v - lo) as f32 / (hi - lo) as f32 } else { 0.0 }.clamp(0.0, 1.0);
    let style = f.style.resolve(r.width() as i32, r.height() as i32);
    p.rect_filled(r, 2.0, Color32::from_gray(30));
    if f.is_switcher() && f.style == env::FaderStyle::Auto {
        // Selettore cavi in stile automatico: mostra l'instradamento.
        let a = pos2(r.left() + 4.0, r.center().y);
        let n = ncab + 1;
        let b = pos2(r.right() - 2.0, r.top() + 7.0 + (pos as usize).min(n - 1) as f32 * 9.0);
        p.line_segment([a, b], Stroke::new(2.0, c));
        p.circle_filled(a, 2.5, c);
    } else if style.is_button() {
        let on = v >= hi && hi != lo;
        p.rect_filled(r.shrink(2.0), 3.0, if on { c } else { Color32::from_gray(60) });
        p.text(r.center(), Align2::CENTER_CENTER, f.display(v), font.clone(), text);
    } else if style.is_knob() {
        let cen = r.center();
        let rad = r.width().min(r.height()) * 0.38;
        p.circle_stroke(cen, rad, Stroke::new(1.5, Color32::GRAY));
        let a = (t * 270.0 - 225.0).to_radians();
        p.line_segment([cen, cen + vec2(a.cos(), a.sin()) * rad], Stroke::new(2.0, c));
        p.text(r.center_bottom() - vec2(0.0, 1.0), Align2::CENTER_BOTTOM, f.display(v), font.clone(), text);
    } else if style.is_numeric() {
        p.text(r.center(), Align2::CENTER_CENTER, f.display(v), FontId::monospace(12.0), text);
    } else if style == env::FaderStyle::Vector {
        let (lo2, hi2) = (lo, hi);
        let tx2 = if hi2 > lo2 { (v2 - lo2) as f32 / (hi2 - lo2) as f32 } else { 0.0 };
        let pt = pos2(r.left() + tx2.clamp(0.0, 1.0) * r.width(), r.bottom() - t * r.height());
        p.line_segment([pos2(pt.x, r.top()), pos2(pt.x, r.bottom())], Stroke::new(1.0, c));
        p.line_segment([pos2(r.left(), pt.y), pos2(r.right(), pt.y)], Stroke::new(1.0, c));
    } else if style.is_horizontal() {
        let tr = Rect::from_min_max(pos2(r.left() + 3.0, r.center().y - 2.0), pos2(r.right() - 3.0, r.center().y + 2.0));
        p.rect_filled(tr, 1.0, Color32::from_gray(15));
        p.rect_filled(Rect::from_center_size(pos2(tr.left() + t * tr.width(), r.center().y), vec2(6.0, r.height() - 4.0)), 1.0, c);
    } else {
        let mute_h = if style == env::FaderStyle::VerticalMute { 14.0 } else { 0.0 };
        let tr = Rect::from_min_max(pos2(r.center().x - 2.0, r.top() + 4.0), pos2(r.center().x + 2.0, r.bottom() - 14.0 - mute_h));
        p.rect_filled(tr, 1.0, Color32::from_gray(15));
        p.rect_filled(Rect::from_center_size(pos2(r.center().x, tr.bottom() - t * tr.height()), vec2(r.width() - 6.0, 6.0)), 1.0, c);
        p.text(pos2(r.center().x, r.bottom() - 2.0 - mute_h), Align2::CENTER_BOTTOM, f.display(v), font.clone(), text);
        if mute_h > 0.0 {
            let mr = Rect::from_min_max(pos2(r.left() + 2.0, r.bottom() - mute_h), r.right_bottom() - vec2(2.0, 1.0));
            p.rect_filled(mr, 2.0, if f.muted { Color32::from_rgb(60, 120, 220) } else { Color32::from_gray(60) });
            p.text(mr.center(), Align2::CENTER_CENTER, "M", font.clone(), text);
        }
    }
    p.rect_stroke(r, 2.0, frame, egui::StrokeKind::Inside);
}

fn hit_obj(e: &Environment, vis: &[ObjId], origin: Pos2, p: Pos2) -> Option<ObjId> {
    vis.iter().rev().copied().find(|id| e.obj(*id).is_some_and(|o| obj_rect(o, origin).expand(1.0).contains(p)))
}

fn hit_out(e: &Environment, vis: &[ObjId], origin: Pos2, p: Pos2, nports: usize) -> Option<(ObjId, u16)> {
    if !e.show_cables {
        return None;
    }
    for id in vis.iter().rev() {
        let Some(o) = e.obj(*id) else { continue };
        for k in 0..n_outs(e, o, nports) {
            if (out_pos(o, k, origin) - p).length() < 5.0 {
                return Some((*id, k));
            }
        }
    }
    None
}

fn hit_cable(e: &Environment, vis: &[ObjId], origin: Pos2, p: Pos2) -> Option<usize> {
    if !e.show_cables {
        return None;
    }
    e.cables.iter().enumerate().find_map(|(i, c)| {
        let (f, t) = (e.obj(c.from)?, e.obj(c.to)?);
        if !vis.contains(&f.id) {
            return None;
        }
        let a = out_pos(f, c.out, origin);
        let b = if vis.contains(&t.id) { let r = obj_rect(t, origin); pos2(r.left() - 2.0, r.top() + 8.0) } else { a + vec2(26.0, 0.0) };
        (seg_dist(p, a, b) < 3.5).then_some(i)
    })
}

/// Valore del fader dalla posizione del puntatore (stili a trascinamento).
fn fader_value_at(f: &env::FaderParams, r: Rect, p: Pos2) -> (i32, i32) {
    let (lo, hi) = (f.range.0.min(f.range.1), f.range.0.max(f.range.1));
    let span = (hi - lo) as f32;
    let fy = ((r.bottom() - 14.0 - p.y) / (r.height() - 18.0).max(1.0)).clamp(0.0, 1.0);
    let fx = ((p.x - r.left()) / r.width().max(1.0)).clamp(0.0, 1.0);
    let style = f.style.resolve(r.width() as i32, r.height() as i32);
    if style == env::FaderStyle::Vector {
        let fy = ((r.bottom() - p.y) / r.height().max(1.0)).clamp(0.0, 1.0);
        return (lo + (fy * span).round() as i32, lo + (fx * span).round() as i32);
    }
    let t = if style.is_horizontal() { fx } else { fy };
    (lo + (t * span).round() as i32, 0)
}

fn interact(app: &mut SonoraApp, ui: &mut Ui, id: u64, origin: Pos2, vis: &[ObjId], resp: &egui::Response) {
    let Some(i) = wi(app, id) else { return };
    let ctx = ui.ctx().clone();
    let nports = app.midi.port_names.len();
    let (mods, pressed, released, ptr, dbl) = ctx.input(|i| (i.modifiers, i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.interact_pos(), i.pointer.button_double_clicked(egui::PointerButton::Primary)));
    let tool = app.env.wins[i].tool;
    let protect = app.project.environment.protect;
    let hovered = resp.hovered() || resp.dragged() || app.env.wins[i].drag.is_some();
    // Regione MIDI trascinata dalla timeline nell'Environment: nuovo oggetto Touch Tracks.
    if released && resp.hovered() {
        if let crate::timeline::DragState::Move { region, orig_start, .. } = &app.timeline_drag {
            let (region, start) = (*region, *orig_start);
            let pos = ptr.map(|p| p - origin).unwrap_or_default();
            let layer = match app.env.wins[i].layer {
                LAYER_ALL => 2,
                l => l,
            };
            let mut tp = env::TouchParams::default();
            tp.assign(region, 0, 127, 60);
            let name = app.project.tracks.iter().flat_map(|t| t.regions.iter()).find(|r| r.id == region).map(|r| r.name.clone()).unwrap_or_default();
            let e = &mut app.project.environment;
            let n = e.add(Kind::TouchTracks(Box::new(tp)), layer, pos.x as i32, pos.y as i32);
            e.obj_mut(n).unwrap().name = name;
            // La regione resta al suo posto.
            for t in app.project.tracks.iter_mut() {
                if let Some(r) = t.regions.iter_mut().find(|r| r.id == region) {
                    r.start = start;
                }
            }
            app.timeline_drag = crate::timeline::DragState::None;
            return;
        }
    }
    if !hovered {
        return;
    }
    let Some(pp) = ptr else { return };
    // Alt-clic sul triangolo: menu di collegamento per livelli.
    if let Some((from, out, at)) = app.env.wins[i].cmenu {
        let mut close = false;
        let area = egui::Area::new(Id::new(("env_cmenu", id))).order(egui::Order::Foreground).fixed_pos(at).show(&ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let e = &app.project.environment;
                let layers: Vec<(u32, String)> = e.layers.iter().filter(|l| l.id != LAYER_ALL).map(|l| (l.id, l.name.clone())).collect();
                let mut pick: Option<(ObjId, u8)> = None;
                for (lid, ln) in layers {
                    crate::theme::menu_btn(ui, ln, |ui| {
                        for o in e.objects.iter().filter(|o| o.layer == lid && o.id != from && o.parent.is_none()) {
                            if let Kind::Multi(_) = o.kind {
                                crate::theme::menu_btn(ui, &o.name, |ui| {
                                    if crate::theme::btn(ui, tx("Oggetto intero", "Whole object")).clicked() {
                                        pick = Some((o.id, 0));
                                    }
                                    for s in 1..=16u8 {
                                        if crate::theme::btn(ui, format!("{} {s}", o.name)).clicked() {
                                            pick = Some((o.id, s));
                                        }
                                    }
                                });
                            } else if crate::theme::btn(ui, &o.name).clicked() {
                                pick = Some((o.id, 0));
                            }
                        }
                    });
                }
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    close = true;
                }
                if let Some((to, sub)) = pick {
                    try_connect(app, from, to, out, sub);
                    close = true;
                }
            });
        });
        if close || (pressed && !area.response.rect.contains(pp) && !ctx.is_pointer_over_egui()) {
            app.env.wins[i].cmenu = None;
        }
        return;
    }
    // Menu del fader di testo.
    if let Some((fid, at)) = app.env.wins[i].tmenu {
        let mut close = false;
        let mut pick = None;
        let area = egui::Area::new(Id::new(("env_tmenu", id))).order(egui::Order::Foreground).fixed_pos(at).show(&ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    if let Some(Kind::Fader(f)) = app.project.environment.obj(fid).map(|o| &o.kind) {
                        for v in f.range.0..=f.range.1 {
                            if crate::theme::btn(ui, f.text_for(v)).clicked() {
                                pick = Some(v);
                            }
                        }
                    }
                });
            });
        });
        if let Some(v) = pick {
            app.env.values.insert(fid, v);
            send(app, EnvCmd::Fader { obj: fid, v, v2: None, release: true });
            close = true;
        }
        if close || (pressed && !area.response.rect.contains(pp)) {
            app.env.wins[i].tmenu = None;
        }
        return;
    }
    if pressed && resp.hovered() {
        let e = &app.project.environment;
        let on_out = hit_out(e, vis, origin, pp, nports);
        let on_obj = hit_obj(e, vis, origin, pp);
        let on_cable = if on_obj.is_none() && on_out.is_none() { hit_cable(e, vis, origin, pp) } else { None };
        let w = &mut app.env.wins[i];
        match tool {
            Tool::Eraser => {
                if let Some(c) = on_cable {
                    app.project.environment.remove_cable(c);
                } else if let Some(o) = on_obj {
                    app.project.environment.delete(&[o]);
                    w.sel.retain(|x| *x != o);
                }
                return;
            }
            Tool::Text => {
                if let Some(o) = on_obj {
                    let name = e.obj(o).map(|x| x.name.clone()).unwrap_or_default();
                    w.rename = Some((o, name));
                }
                return;
            }
            Tool::MidiThru => {
                if let (Some(o), Some(t)) = (on_obj, app.selected_track) {
                    app.project.environment.set_assign(t, Some((o, 0)));
                    app.env.status = tx("Oggetto assegnato alla traccia selezionata", "Object assigned to the selected track").into();
                }
                return;
            }
            Tool::Pencil if on_obj.is_none() && on_out.is_none() => {
                let pos = pp - origin;
                new_object(app, id, NewKind::Instrument, Some((pos.x as i32, pos.y as i32)));
                return;
            }
            _ => {}
        }
        if let Some((from, out)) = on_out {
            if mods.alt {
                w.cmenu = Some((from, out, pp));
            } else if !protect {
                w.drag = Some(Drag::Cable { from, out });
            }
            return;
        }
        if let Some(c) = on_cable {
            if !(mods.shift || mods.command) {
                w.sel_cables.clear();
                w.sel.clear();
            }
            if !w.sel_cables.contains(&c) {
                w.sel_cables.push(c);
            }
            if !protect {
                w.drag = Some(Drag::Recable { cables: w.sel_cables.clone() });
            }
            return;
        }
        let Some(oid) = on_obj else {
            if !(mods.shift || mods.command) {
                w.sel.clear();
                w.sel_cables.clear();
            }
            w.drag = Some(Drag::Rubber { start: pp });
            return;
        };
        let o = e.obj(oid).cloned().unwrap();
        let r = obj_rect(&o, origin);
        // Selezione.
        if mods.shift && !w.sel.contains(&oid) || mods.command {
            if w.sel.contains(&oid) && mods.command {
                w.sel.retain(|x| *x != oid);
            } else if !w.sel.contains(&oid) {
                w.sel.push(oid);
            }
        } else if !w.sel.contains(&oid) {
            w.sel = vec![oid];
            w.sel_cables.clear();
        }
        // Angolo in basso a destra: ridimensiona.
        if !protect && (pp - r.right_bottom()).length() < 7.0 {
            w.drag = Some(Drag::Resize { obj: oid, w0: o.w, h0: o.h, start: pp });
            return;
        }
        let in_body = pp.y > r.top() + 10.0;
        // Controlli degli oggetti (senza Maiusc: Maiusc+trascina sposta sempre).
        if !mods.shift && in_body {
            match &o.kind {
                Kind::Fader(f) => {
                    let style = f.style.resolve(o.w, o.h);
                    let v = app.env.values.get(&oid).copied().unwrap_or(f.value);
                    if style == env::FaderStyle::VerticalMute && pp.y > r.bottom() - 15.0 {
                        send(app, EnvCmd::Mute { obj: oid, on: !f.muted });
                        if let Some(Kind::Fader(f)) = app.project.environment.obj_mut(oid).map(|o| &mut o.kind) {
                            f.muted = !f.muted;
                        }
                        return;
                    }
                    if f.is_switcher() {
                        send(app, EnvCmd::Fader { obj: oid, v, v2: None, release: true });
                        return;
                    }
                    if style.is_button() {
                        let (lo, hi) = f.range;
                        let nv = if lo == hi { hi } else if v >= hi { lo } else { hi };
                        app.env.values.insert(oid, nv);
                        send(app, EnvCmd::Fader { obj: oid, v: nv, v2: None, release: true });
                        return;
                    }
                    if style == env::FaderStyle::Text && f.behave_as_menu {
                        app.env.wins[i].tmenu = Some((oid, pp));
                        return;
                    }
                    let others: Vec<(ObjId, i32)> = app.env.wins[i].sel.iter().filter(|s| **s != oid).filter_map(|s| match app.project.environment.obj(*s).map(|o| &o.kind) {
                        Some(Kind::Fader(of)) => Some((*s, app.env.values.get(s).copied().unwrap_or(of.value))),
                        _ => None,
                    }).collect();
                    let v2 = app.env.values2.get(&oid).copied().unwrap_or(f.value2);
                    app.env.wins[i].drag = Some(Drag::Fader { obj: oid, start: pp, v0: v, v20: v2, others });
                    // Fader a trascinamento diretto: il valore segue il puntatore.
                    if !(style.is_knob() || style.is_numeric()) {
                        let (nv, nh) = fader_value_at(f, r, pp);
                        app.env.values.insert(oid, nv);
                        send(app, EnvCmd::Fader { obj: oid, v: nv, v2: (style == env::FaderStyle::Vector).then_some(nh), release: false });
                    }
                    return;
                }
                Kind::Keyboard { lowest, .. } => {
                    let kw = 7.0;
                    let rel = (pp.x - r.left()) / kw;
                    let white = rel as i32;
                    let steps = [0, 2, 4, 5, 7, 9, 11];
                    let mut pitch = *lowest as i32 * 12 + (white / 7) * 12 + steps[(white % 7) as usize];
                    // Tasti neri (metà superiore).
                    if pp.y < r.top() + r.height() * 0.6 {
                        let frac = rel - white as f32;
                        if frac > 0.65 && ![4, 11].contains(&(pitch % 12)) {
                            pitch += 1;
                        } else if frac < 0.35 && ![0, 5].contains(&(pitch % 12)) {
                            pitch -= 1;
                        }
                    }
                    let pitch = pitch.clamp(0, 127) as u8;
                    app.env.wins[i].kb = Some((oid, pitch));
                    send(app, EnvCmd::Note { obj: oid, pitch, on: true });
                    return;
                }
                Kind::Monitor => {
                    send(app, EnvCmd::ClearMonitor(oid));
                    app.env.monitors.remove(&oid);
                    return;
                }
                Kind::Multi(_) => {
                    let cell = ((r.width() - 8.0) / 8.0).min((r.height() - 20.0) / 2.0);
                    let rel = pp - (r.left_top() + vec2(4.0, 18.0));
                    if rel.y >= 0.0 && rel.x >= 0.0 {
                        let k = (rel.x / cell) as u8 + 8 * (rel.y / cell) as u8;
                        if k < 16 {
                            app.env.wins[i].sub = Some((oid, k + 1));
                            return;
                        }
                    }
                    app.env.wins[i].sub = None;
                }
                Kind::MmcRecord { extra, buttons, armed } => {
                    let n = *buttons as usize + if *extra { 4 } else { 0 };
                    let k = (((pp.x - r.left()) / (r.width() / n.max(1) as f32)) as usize).min(n.saturating_sub(1));
                    let mut a = armed.clone();
                    a.resize(52, false);
                    a[k] = !a[k];
                    let ev = env::mmc_record(*extra, &a, *buttons as usize);
                    if let Some(Kind::MmcRecord { armed, .. }) = app.project.environment.obj_mut(oid).map(|o| &mut o.kind) {
                        *armed = a;
                    }
                    send(app, EnvCmd::Emit { obj: oid, evs: vec![ev] });
                    return;
                }
                Kind::GmMixer(g) => {
                    let lx = if g.legend { 46.0 } else { 0.0 };
                    let k = ((pp.x - r.left() - lx) / 30.0) as usize;
                    if k < 16 && pp.x > r.left() + lx {
                        let mut g2 = (**g).clone();
                        if pp.y > r.bottom() - 30.0 && pp.y < r.bottom() - 18.0 {
                            g2.modules[k].mute = !g2.modules[k].mute;
                        } else if pp.y > r.top() + 116.0 {
                            let vr_top = r.top() + 116.0;
                            let vr_bot = r.bottom() - 34.0;
                            g2.modules[k].volume = (((vr_bot - pp.y) / (vr_bot - vr_top).max(1.0)).clamp(0.0, 1.0) * 127.0) as u8;
                        } else {
                            app.env.editors.push((oid, EdKind::GmMixer));
                            return;
                        }
                        let c = ((g2.channel.clamp(1, 16) - 1) as usize + k).min(15) as u8;
                        let m = &g2.modules[k];
                        let ev = Ev::cc(c, 7, if m.mute { 0 } else { m.volume });
                        if let Some(o) = app.project.environment.obj_mut(oid) {
                            o.kind = Kind::GmMixer(Box::new(g2));
                        }
                        send(app, EnvCmd::Emit { obj: oid, evs: vec![ev] });
                        return;
                    }
                }
                _ => {}
            }
        }
        if !protect {
            let w = &mut app.env.wins[i];
            let ids = w.sel.clone();
            let origin_pos: Vec<(ObjId, i32, i32)> = ids.iter().filter_map(|s| app.project.environment.obj(*s)).flat_map(|o| {
                let mut v = vec![(o.id, o.x, o.y)];
                // La macro si porta dietro il contenuto.
                for c in app.project.environment.objects.iter().filter(|c| c.parent == Some(o.id)) {
                    v.push((c.id, c.x, c.y));
                }
                v
            }).collect();
            app.env.wins[i].drag = Some(Drag::Move { start: pp, origin: origin_pos, copy: mods.alt });
        }
    }
    // Doppio clic: finestre degli oggetti.
    if dbl && resp.hovered() && tool == Tool::Pointer {
        let e = &app.project.environment;
        if let Some(oid) = hit_obj(e, vis, origin, pp) {
            let o = e.obj(oid).cloned().unwrap();
            let k = match &o.kind {
                Kind::Multi(_) => Some(EdKind::Multi),
                Kind::Mapped(_) => Some(EdKind::Mapped),
                Kind::TouchTracks(_) => Some(EdKind::Touch),
                Kind::Transformer(_) => Some(EdKind::Transformer),
                Kind::ChordMemorizer(_) => Some(EdKind::Chord),
                Kind::GmMixer(_) => Some(EdKind::GmMixer),
                Kind::Fader(f) if f.output.ty == EvType::SysEx => Some(EdKind::SysexFader),
                Kind::Fader(f) if f.style == env::FaderStyle::Text => Some(EdKind::TextFader),
                Kind::Fader(f) if f.style.resolve(o.w, o.h).is_numeric() => {
                    let v = app.env.values.get(&oid).copied().unwrap_or(f.value);
                    app.env.wins[i].edit_val = Some((oid, v.to_string()));
                    app.env.wins[i].drag = None;
                    None
                }
                Kind::Macro { .. } => {
                    // Parte vuota della macro: scomponi.
                    let inner = e.objects.iter().filter(|c| c.parent == Some(oid)).any(|c| obj_rect(c, origin).contains(pp));
                    if !inner && !app.project.environment.unpack_macro(oid) {
                        app.env.status = tx("Macro protetta: non si può scomporre", "Protected macro: cannot be unpacked").into();
                    }
                    app.env.wins[i].drag = None;
                    None
                }
                _ => None,
            };
            if let Some(k) = k {
                app.env.wins[i].drag = None;
                if !app.env.editors.contains(&(oid, k)) {
                    app.env.editors.push((oid, k));
                }
            }
        }
    }
    // Trascinamenti in corso.
    let drag = app.env.wins[i].drag.clone();
    let snap = app.project.environment.snap_positions;
    match drag {
        Some(Drag::Move { start, origin: org, .. }) => {
            let d = pp - start;
            for (oid, x, y) in &org {
                if let Some(o) = app.project.environment.obj_mut(*oid) {
                    let nx = x + d.x as i32;
                    let ny = y + d.y as i32;
                    o.x = if snap { env::snap(nx) } else { nx };
                    o.y = if snap { env::snap(ny) } else { ny };
                }
            }
        }
        Some(Drag::Resize { obj, w0, h0, start }) => {
            let d = pp - start;
            if let Some(o) = app.project.environment.obj_mut(obj) {
                o.w = (w0 + d.x as i32).max(8);
                o.h = (h0 + d.y as i32).max(8);
            }
        }
        Some(Drag::Fader { obj, start, v0, v20: _, ref others }) => {
            let Some(o) = app.project.environment.obj(obj).cloned() else { return };
            let Kind::Fader(f) = &o.kind else { return };
            let r = obj_rect(&o, origin);
            let style = f.style.resolve(o.w, o.h);
            let (lo, hi) = (f.range.0.min(f.range.1), f.range.0.max(f.range.1));
            let (nv, nh) = if style.is_knob() || style.is_numeric() {
                // Manopole e campi numerici: trascinamento verticale o orizzontale; Ctrl = passi singoli.
                let d = (start.y - pp.y) + (pp.x - start.x);
                let step = if mods.ctrl { 0.25 } else { (hi - lo).max(1) as f32 / 100.0 };
                ((v0 as f32 + d * step).round() as i32, 0)
            } else if mods.ctrl {
                ((v0 as f32 + (start.y - pp.y + pp.x - start.x) * 0.25).round() as i32, 0)
            } else {
                fader_value_at(f, r, pp)
            };
            let nv = nv.clamp(lo, hi);
            if app.env.values.get(&obj) != Some(&nv) || style == env::FaderStyle::Vector {
                app.env.values.insert(obj, nv);
                send(app, EnvCmd::Fader { obj, v: nv, v2: (style == env::FaderStyle::Vector).then_some(nh), release: false });
                if style == env::FaderStyle::Vector {
                    app.env.values2.insert(obj, nh);
                }
                // Gruppo temporaneo: proporzionale; Alt = lineare; Alt+Maiusc = stesso valore.
                for (oid, ov) in others {
                    let target = if mods.alt && mods.shift {
                        nv
                    } else if mods.alt {
                        ov + (nv - v0)
                    } else if v0 > 0 {
                        (*ov as f32 * nv as f32 / v0 as f32).round() as i32
                    } else {
                        ov + (nv - v0)
                    };
                    let target = target.clamp(0, 16383);
                    app.env.values.insert(*oid, target);
                    send(app, EnvCmd::Fader { obj: *oid, v: target, v2: None, release: false });
                }
            }
        }
        _ => {}
    }
    if released {
        let drag = app.env.wins[i].drag.take();
        let e = &app.project.environment;
        match drag {
            Some(Drag::Cable { from, out }) => {
                if let Some(to) = hit_obj(e, vis, origin, pp) {
                    try_connect(app, from, to, out, 0);
                } else if let Some((tw, to)) = other_window_target(app, id, pp) {
                    let _ = tw;
                    try_connect(app, from, to, out, 0);
                }
            }
            Some(Drag::Recable { cables }) => {
                // Sul triangolo della sorgente: il cavo si toglie; su un oggetto: nuova destinazione.
                if let Some((src, _)) = hit_out(e, vis, origin, pp, nports) {
                    let mut idx: Vec<usize> = cables.iter().copied().filter(|c| e.cables.get(*c).is_some_and(|x| x.from == src)).collect();
                    idx.sort();
                    for c in idx.into_iter().rev() {
                        app.project.environment.remove_cable(c);
                    }
                    app.env.wins[i].sel_cables.clear();
                } else if let Some(to) = hit_obj(e, vis, origin, pp) {
                    if cables.len() > 1 {
                        app.env.ask_connect_all = Some((cables, to));
                    } else if let Some(c) = cables.first().and_then(|c| app.project.environment.cables.get_mut(*c)) {
                        if c.from != to {
                            c.to = to;
                            c.sub = 0;
                        }
                    }
                }
            }
            Some(Drag::Rubber { start }) => {
                let rr = Rect::from_two_pos(start, pp);
                let w = &mut app.env.wins[i];
                for oid in vis {
                    // L'ornamento non si seleziona con il riquadro.
                    if let Some(o) = e.obj(*oid) {
                        if !matches!(o.kind, Kind::Ornament) && o.parent.is_none() && rr.intersects(obj_rect(o, origin)) && !w.sel.contains(oid) {
                            w.sel.push(*oid);
                        }
                    }
                }
            }
            Some(Drag::Move { origin: org, copy, start }) => {
                // Rilascio sopra un'altra finestra Environment: sposta (Alt = copia) nel suo livello.
                if let Some(other) = other_window(app, id, pp) {
                    let layer = app.env.wins[other].layer;
                    let layer = if layer == LAYER_ALL { 2 } else { layer };
                    for (oid, x, y) in &org {
                        if let Some(o) = app.project.environment.obj_mut(*oid) {
                            o.x = *x;
                            o.y = *y;
                        }
                    }
                    let ids: Vec<ObjId> = org.iter().map(|o| o.0).filter(|o| app.project.environment.obj(*o).is_some_and(|x| x.parent.is_none())).collect();
                    let off = app.env.wins[other].origin;
                    let d = pp - start;
                    let _ = off;
                    if copy {
                        let clip = app.project.environment.copy(&ids);
                        let new = app.project.environment.paste(&clip, layer, d.x as i32, d.y as i32);
                        app.env.wins[other].sel = new;
                    } else {
                        for oid in &ids {
                            if let Some(o) = app.project.environment.obj_mut(*oid) {
                                o.layer = layer;
                            }
                        }
                        app.env.wins[other].sel = ids;
                    }
                } else if copy && (pp - start).length() > 3.0 {
                    // Alt+trascina: copia (gli originali tornano al loro posto).
                    let ids: Vec<ObjId> = org.iter().map(|o| o.0).filter(|o| app.project.environment.obj(*o).is_some_and(|x| x.parent.is_none())).collect();
                    let clip = app.project.environment.copy(&ids);
                    for (oid, x, y) in &org {
                        if let Some(o) = app.project.environment.obj_mut(*oid) {
                            o.x = *x;
                            o.y = *y;
                        }
                    }
                    let layer = app.env.wins[i].layer;
                    let layer = if layer == LAYER_ALL { 2 } else { layer };
                    let d = pp - start;
                    let new = app.project.environment.paste(&clip, layer, d.x as i32, d.y as i32);
                    app.env.wins[i].sel = new;
                }
            }
            Some(Drag::Fader { obj, .. }) => {
                let v = app.env.values.get(&obj).copied().unwrap_or(0);
                let v2 = app.env.values2.get(&obj).copied();
                send(app, EnvCmd::Fader { obj, v, v2, release: true });
            }
            _ => {}
        }
        if let Some((oid, pitch)) = app.env.wins[i].kb.take() {
            send(app, EnvCmd::Note { obj: oid, pitch, on: false });
        }
    }
    // Rinomina (strumento Testo) e inserimento numerico.
    if let Some((oid, mut name)) = app.env.wins[i].rename.clone() {
        if let Some(o) = app.project.environment.obj(oid) {
            let r = obj_rect(o, origin);
            let te = ui.put(Rect::from_min_size(r.left_top(), vec2(r.width().max(90.0), 18.0)), egui::TextEdit::singleline(&mut name));
            te.request_focus();
            app.env.wins[i].rename = Some((oid, name.clone()));
            if te.lost_focus() {
                let sel = app.env.wins[i].sel.clone();
                app.project.environment.rename_numbered(&sel, oid, &name);
                app.env.wins[i].rename = None;
            }
        }
    }
    if let Some((oid, mut s)) = app.env.wins[i].edit_val.clone() {
        if let Some(o) = app.project.environment.obj(oid) {
            let r = obj_rect(o, origin);
            let te = ui.put(Rect::from_min_size(r.left_top(), vec2(r.width().max(50.0), 18.0)), egui::TextEdit::singleline(&mut s));
            te.request_focus();
            app.env.wins[i].edit_val = Some((oid, s.clone()));
            if te.lost_focus() {
                if let Ok(v) = s.trim().parse::<i32>() {
                    app.env.values.insert(oid, v);
                    send(app, EnvCmd::Fader { obj: oid, v, v2: None, release: true });
                }
                app.env.wins[i].edit_val = None;
            }
        }
    }
}

fn other_window(app: &SonoraApp, id: u64, p: Pos2) -> Option<usize> {
    app.env.wins.iter().position(|w| w.id != id && w.canvas.contains(p) && !w.by_text)
}

fn other_window_target(app: &SonoraApp, id: u64, p: Pos2) -> Option<(usize, ObjId)> {
    let k = other_window(app, id, p)?;
    let w = &app.env.wins[k];
    let vis = visible(&app.project.environment, w.layer);
    hit_obj(&app.project.environment, &vis, w.origin, p).map(|o| (k, o))
}

/// Collega due oggetti; con l'uscita diretta della sorgente chiede se rimuoverla.
fn try_connect(app: &mut SonoraApp, from: ObjId, to: ObjId, out: u16, sub: u8) {
    if from == to {
        return;
    }
    let e = &app.project.environment;
    let has_port = e.obj(from).and_then(|o| o.kind.port()).is_some_and(|p| !p.is_empty());
    if has_port {
        app.env.ask_direct = Some((from, to, out, sub));
    } else {
        app.project.environment.connect(from, to, out, sub);
    }
}

/// Vista per testo: elenco degli oggetti del livello (i cavi non si mostrano).
fn list_view(app: &mut SonoraApp, ui: &mut Ui, id: u64) {
    let Some(i) = wi(app, id) else { return };
    let layer = app.env.wins[i].layer;
    let e = &app.project.environment;
    let ids: Vec<ObjId> = e.in_layer(layer);
    let mut click: Option<(ObjId, bool)> = None;
    egui::ScrollArea::vertical().id_salt(("env_list", id)).auto_shrink([false, false]).show(ui, |ui| {
        egui::Grid::new(("env_list_g", id)).striped(true).num_columns(5).show(ui, |ui| {
            ui.strong(tx("Nome", "Name"));
            ui.strong(tx("Tipo", "Type"));
            ui.strong(tx("Canale", "Channel"));
            ui.strong(tx("Porta", "Port"));
            ui.strong(tx("Livello", "Layer"));
            ui.end_row();
            for oid in ids {
                let Some(o) = e.obj(oid) else { continue };
                let (en, it) = o.kind.type_name();
                let sel = app.env.wins[i].sel.contains(&oid);
                if crate::theme::sel_label(ui, sel, &o.name).clicked() {
                    click = Some((oid, ui.input(|i| i.modifiers.shift)));
                }
                ui.label(tx(it, en));
                let ch = o.kind.channel();
                ui.label(if ch == 0 { "—".to_string() } else { ch.to_string() });
                ui.label(o.kind.port().unwrap_or("—"));
                ui.label(layer_label(e, o.layer));
                ui.end_row();
            }
        });
    });
    if let Some((oid, add)) = click {
        let w = &mut app.env.wins[i];
        if add {
            w.sel.push(oid);
        } else {
            w.sel = vec![oid];
        }
        // Selezionando l'oggetto si selezionano anche i suoi cavi (Seleziona destinazione cavo).
        w.sel_cables = app.project.environment.cables.iter().enumerate().filter(|(_, c)| c.from == oid).map(|(k, _)| k).collect();
    }
}

// ───────────────────────────── finestre degli oggetti ─────────────────────────────

fn editors(app: &mut SonoraApp, ctx: &egui::Context) {
    let list = app.env.editors.clone();
    let mut keep = Vec::new();
    for (oid, k) in list {
        if app.project.environment.obj(oid).is_none() {
            continue;
        }
        let name = app.project.environment.obj(oid).map(|o| o.name.clone()).unwrap_or_default();
        let title = match k {
            EdKind::Multi => tx("Multi-strumento", "Multi Instrument"),
            EdKind::Mapped => tx("Strumento mappato", "Mapped Instrument"),
            EdKind::Touch => tx("Touch Tracks", "Touch Tracks"),
            EdKind::Transformer => tx("Trasformatore", "Transformer"),
            EdKind::Chord => tx("Memorizzatore accordi", "Chord Memorizer"),
            EdKind::TextFader => tx("Text Fader", "Text Fader"),
            EdKind::SysexFader => tx("Editor SysEx Fader", "SysEx Fader Editor"),
            EdKind::CustomBanks => tx("Messaggi di banco personalizzati", "Custom Bank Messages"),
            EdKind::GmMixer => tx("Mixer GM", "GM Mixer"),
        };
        let mut open = true;
        egui::Window::new(format!("{title}: {name}")).id(Id::new(("env_ed", oid, k as u8))).open(&mut open).default_size([560.0, 420.0]).show(ctx, |ui| match k {
            EdKind::Multi => multi_win(app, ui, oid),
            EdKind::Mapped => mapped_win(app, ui, oid),
            EdKind::Touch => touch_win(app, ui, oid),
            EdKind::Transformer => xf_win(app, ui, oid),
            EdKind::Chord => chord_win(app, ui, oid),
            EdKind::TextFader => text_win(app, ui, oid),
            EdKind::SysexFader => sysex_win(app, ui, oid),
            EdKind::CustomBanks => banks_win(app, ui, oid),
            EdKind::GmMixer => gm_win(app, ui, oid),
        });
        if open {
            keep.push((oid, k));
        }
    }
    app.env.editors = keep;
}

fn multi_win(app: &mut SonoraApp, ui: &mut Ui, oid: ObjId) {
    let sub = app.env.wins.iter().find_map(|w| w.sub.filter(|s| s.0 == oid).map(|s| s.1)).unwrap_or(1);
    let mut send_pc: Option<Ev> = None;
    let mut ask_bank: Option<u8> = None;
    let clip_text = ui.ctx().input(|_| ());
    let _ = clip_text;
    let Some(Kind::Multi(m)) = app.project.environment.obj_mut(oid).map(|o| &mut o.kind) else { return };
    ui.horizontal(|ui| {
        ui.label(tx("Nome dispositivo", "Device Name"));
        ui.text_edit_singleline(&mut m.device_name);
        ui.label(tx("Nome breve", "Short Device Name"));
        ui.add(egui::TextEdit::singleline(&mut m.short_name).desired_width(80.0));
    });
    let cur_bank = m.subs[sub as usize - 1].p.bank;
    ui.horizontal(|ui| {
        ui.label(tx("Banco", "Bank"));
        let label = if cur_bank < 0 { tx("Nessun banco specificato. Nomi del banco 0", "No Bank specified. Names of Bank 0 used").to_string() } else { format!("Bank {cur_bank}") };
        egui::ComboBox::from_id_salt(("mbank", oid)).selected_text(label).show_ui(ui, |ui| {
            if crate::theme::sel_label(ui, cur_bank < 0, tx("Nessun banco specificato. Nomi del banco 0", "No Bank specified. Names of Bank 0 used")).clicked() {
                m.subs[sub as usize - 1].p.bank = -1;
            }
            for b in 0..15i8 {
                if crate::theme::sel_label(ui, cur_bank == b, format!("Bank {b}")).clicked() {
                    if b > 0 && !m.banks.contains_key(&(b as u8)) {
                        ask_bank = Some(b as u8);
                    }
                    m.subs[sub as usize - 1].p.bank = b;
                }
            }
        });
        ui.label(tx("Messaggio banco", "Bank Message"));
        let f = &mut m.subs[sub as usize - 1].p.bank_format;
        egui::ComboBox::from_id_salt(("mbmsg", oid)).selected_text(bank_fmt_name(*f)).show_ui(ui, |ui| {
            for x in env::BankFormat::ALL {
                crate::theme::sel_value(ui, f, x, bank_fmt_name(x));
            }
        });
        let bk = if cur_bank < 0 { 0u8 } else { cur_bank as u8 };
        crate::theme::menu_btn(ui, tx("Opzioni", "Options"), |ui| {
            if crate::theme::btn(ui, tx("Inizializza nomi come numeri", "Init Names as Numbers")).clicked() {
                m.banks.insert(bk, (0..128).map(|i| format!("{:03}", i + 1)).collect());
                ui.close();
            }
            if crate::theme::btn(ui, tx("Inizializza nomi General MIDI", "Init General MIDI Names")).clicked() {
                m.banks.insert(bk, env::GM_PROGRAMS.iter().map(|s| s.to_string()).collect());
                ui.close();
            }
            if crate::theme::btn(ui, tx("Copia nomi del banco", "Copy Bank Names")).clicked() {
                let t = m.banks.get(&bk).or_else(|| m.banks.get(&0)).map(|v| v.join("\n")).unwrap_or_default();
                ui.ctx().copy_text(t);
                ui.close();
            }
            if crate::theme::btn(ui, tx("Incolla nomi del banco", "Paste Bank Names")).clicked() {
                ui.close();
                if let Ok(mut cb) = arboard_text() {
                    cb.truncate(128 * 64);
                    let names: Vec<String> = cb.lines().filter(|l| !l.trim().is_empty()).take(128).map(|l| l.chars().take(32).collect()).collect();
                    let mut v = m.banks.get(&bk).cloned().unwrap_or_else(|| (0..128).map(|i| format!("{:03}", i + 1)).collect());
                    for (k, n) in names.into_iter().enumerate() {
                        v[k] = n;
                    }
                    m.banks.insert(bk, v);
                }
            }
        });
    });
    // Nomi dei programmi: clic = programma (se la casella Programma del sottocanale è attiva),
    // doppio clic = modifica.
    let bk = if cur_bank < 0 { 0u8 } else { cur_bank as u8 };
    let names: Vec<String> = (0..128u8).map(|p| m.program_name(cur_bank, p, sub)).collect();
    let prog = m.subs[sub as usize - 1].p.program;
    let pon = m.subs[sub as usize - 1].p.program_on;
    let mut edit: Option<(u8, String)> = ui.data(|d| d.get_temp(Id::new(("mpedit", oid))));
    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
        egui::Grid::new(("mprog", oid)).num_columns(4).show(ui, |ui| {
            for p in 0..128u8 {
                if edit.as_ref().is_some_and(|e| e.0 == p) {
                    let mut s = edit.as_ref().unwrap().1.clone();
                    let r = ui.add(egui::TextEdit::singleline(&mut s).desired_width(120.0));
                    r.request_focus();
                    edit = Some((p, s.clone()));
                    if r.lost_focus() {
                        let v = m.banks.entry(bk).or_insert_with(|| (0..128).map(|i| format!("{:03}", i + 1)).collect());
                        v[p as usize] = s;
                        edit = None;
                    }
                } else {
                    let r = crate::theme::sel_label(ui, prog == p && pon, format!("{:3} {}", p + 1, names[p as usize]));
                    if r.double_clicked() {
                        edit = Some((p, names[p as usize].clone()));
                    } else if r.clicked() {
                        m.subs[sub as usize - 1].p.program = p;
                        if pon {
                            send_pc = Some(Ev::new(EvType::Program, sub - 1, 0, p));
                        }
                    }
                }
                if p % 4 == 3 {
                    ui.end_row();
                }
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(Id::new(("mpedit", oid)), edit));
    crate::theme::check_box(ui, &mut m.gm_drums_ch10, tx("Usa i nomi dei programmi di batteria GM per il canale 10", "Use GM Drum Program Names for Channel 10"));
    if let Some(b) = ask_bank {
        app.env.ask_init_bank = Some((oid, b));
    }
    if let Some(e) = send_pc {
        let bank = cur_bank;
        let mut evs = Vec::new();
        if let Some(Kind::Multi(m)) = app.project.environment.obj(oid).map(|o| &o.kind) {
            if bank >= 0 {
                evs.extend(env::bank_events(&m.subs[sub as usize - 1].p, bank as u8, sub));
            }
        }
        evs.push(e);
        send(app, EnvCmd::Emit { obj: oid, evs });
    }
}

/// Testo degli appunti di sistema (per incollare liste di nomi da un elaboratore di testi).
fn arboard_text() -> Result<String, ()> {
    arboard::Clipboard::new().and_then(|mut c| c.get_text()).map_err(|_| ())
}

fn mapped_win(app: &mut SonoraApp, ui: &mut Ui, oid: ObjId) {
    let (mut lo, mut hi) = app.env.rows_sel.get(&oid).copied().unwrap_or((36, 36));
    let mut play: Option<u8> = None;
    let Some(Kind::Mapped(m)) = app.project.environment.obj_mut(oid).map(|o| &mut o.kind) else { return };
    ui.horizontal(|ui| {
        crate::theme::menu_btn(ui, tx("Inizializza", "Initialize"), |ui| {
            let range = lo.min(hi)..=hi.max(lo);
            if crate::theme::btn(ui, tx("Nomi come note", "Names as Notes")).clicked() {
                for n in range.clone() {
                    m.notes[n as usize].name = env::note_name(n);
                }
                ui.close();
            }
            if crate::theme::btn(ui, tx("Nomi General MIDI", "Names as General MIDI")).clicked() {
                for n in range.clone() {
                    m.notes[n as usize].name = env::gm_drum_name(n).map(str::to_string).unwrap_or_else(|| env::note_name(n));
                }
                ui.close();
            }
            if crate::theme::btn(ui, tx("Note d'uscita", "Output Notes")).clicked() {
                for n in range.clone() {
                    m.notes[n as usize].out_note = n;
                }
                ui.close();
            }
            if crate::theme::btn(ui, tx("Velocity d'uscita", "Output Velocities")).clicked() {
                for n in range.clone() {
                    m.notes[n as usize].velocity = 0;
                }
                ui.close();
            }
            if crate::theme::btn(ui, tx("Canali d'uscita", "Output Channels")).clicked() {
                for n in range.clone() {
                    m.notes[n as usize].channel = 0;
                }
                ui.close();
            }
            if crate::theme::btn(ui, tx("Cavi d'uscita", "Output Cables")).clicked() {
                for n in range.clone() {
                    m.notes[n as usize].cable = 1;
                }
                ui.close();
            }
            if crate::theme::btn(ui, tx("Parametri partitura", "Score Parameters")).clicked() {
                for n in range.clone() {
                    let x = &mut m.notes[n as usize];
                    x.head = 0;
                    x.rel_pos = 0;
                    x.group = 0;
                }
                ui.close();
            }
        });
        ui.label(engine::tf!("Selezione: {} – {}", "Selection: {} – {}", env::note_name(lo.min(hi)), env::note_name(hi.max(lo))));
    });
    // Le modifiche valgono per tutte le note selezionate.
    let mut apply: Option<Box<dyn Fn(&mut env::MapNote)>> = None;
    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
        egui::Grid::new(("mapgrid", oid)).striped(true).num_columns(9).show(ui, |ui| {
            for h in ["", tx("Nome ingresso", "Input Name"), tx("Nota uscita", "Output Note"), "Velocity", tx("Canale", "Channel"), tx("Cavo", "Cable"), tx("Testa", "Head"), "Rel. Pos.", tx("Gruppo", "Group")] {
                ui.strong(h);
            }
            ui.end_row();
            for n in (0..128u8).rev() {
                let sel = (lo.min(hi)..=hi.max(lo)).contains(&n);
                let key = crate::theme::sel_label(ui, sel, env::note_name(n));
                if key.clicked() {
                    if ui.input(|i| i.modifiers.shift) {
                        hi = n;
                    } else {
                        lo = n;
                        hi = n;
                    }
                    play = Some(n);
                }
                let x = m.notes[n as usize].clone();
                let mut name = x.name.clone();
                if ui.add(egui::TextEdit::singleline(&mut name).char_limit(12).desired_width(90.0)).changed() {
                    m.notes[n as usize].name = name;
                }
                let mut v = x.out_note;
                if note_drag(ui, &mut v) {
                    apply = Some(Box::new(move |m: &mut env::MapNote| m.out_note = v));
                    lo = lo.min(n).max(if sel { 0 } else { n });
                    if !sel {
                        lo = n;
                        hi = n;
                    }
                    play = Some(n);
                }
                let mut vel = x.velocity;
                if ui.add(egui::DragValue::new(&mut vel).range(-99..=99)).changed() {
                    apply = Some(Box::new(move |m: &mut env::MapNote| m.velocity = vel));
                    if !sel {
                        lo = n;
                        hi = n;
                    }
                }
                let mut ch = x.channel;
                if ui.add(egui::DragValue::new(&mut ch).range(0..=16).custom_formatter(|v, _| if v == 0.0 { "Base".into() } else { format!("{v}") })).changed() {
                    apply = Some(Box::new(move |m: &mut env::MapNote| m.channel = ch));
                    if !sel {
                        lo = n;
                        hi = n;
                    }
                }
                let mut cab = x.cable;
                if ui.add(egui::DragValue::new(&mut cab).range(1..=16)).changed() {
                    apply = Some(Box::new(move |m: &mut env::MapNote| m.cable = cab));
                    if !sel {
                        lo = n;
                        hi = n;
                    }
                }
                let mut head = x.head;
                if ui.add(egui::DragValue::new(&mut head).range(0..=7)).changed() {
                    apply = Some(Box::new(move |m: &mut env::MapNote| m.head = head));
                }
                let mut rp = x.rel_pos;
                if ui.add(egui::DragValue::new(&mut rp).range(-24..=24)).changed() {
                    apply = Some(Box::new(move |m: &mut env::MapNote| m.rel_pos = rp));
                }
                let mut g = x.group;
                egui::ComboBox::from_id_salt(("mgrp", oid, n)).selected_text(env::DRUM_GROUPS[g as usize % env::DRUM_GROUPS.len()]).width(80.0).show_ui(ui, |ui| {
                    for (k, gn) in env::DRUM_GROUPS.iter().enumerate() {
                        if crate::theme::sel_value(ui, &mut g, k as u8, *gn).changed() {
                            apply = Some(Box::new(move |m: &mut env::MapNote| m.group = k as u8));
                        }
                    }
                });
                ui.end_row();
            }
        });
    });
    if let Some(f) = apply {
        for n in lo.min(hi)..=hi.max(lo) {
            f(&mut m.notes[n as usize]);
        }
    }
    app.env.rows_sel.insert(oid, (lo, hi));
    // Le note si sentono mentre si cambia il valore o si clicca sul tasto.
    if let Some(n) = play {
        send(app, EnvCmd::Deliver { obj: oid, ev: Ev::note(0, n, 100) });
        send(app, EnvCmd::Deliver { obj: oid, ev: Ev::note(0, n, 0) });
    }
}

fn touch_win(app: &mut SonoraApp, ui: &mut Ui, oid: ObjId) {
    let (mut lo, mut hi) = app.env.rows_sel.get(&oid).copied().unwrap_or((60, 60));
    let sel_region = app.selected_region_ids().first().copied();
    let regions: Vec<(u64, String)> = app.project.tracks.iter().flat_map(|t| t.regions.iter().filter(|r| r.audio.is_none()).map(|r| (r.id, r.name.clone()))).collect();
    let Some(Kind::TouchTracks(t)) = app.project.environment.obj_mut(oid).map(|o| &mut o.kind) else { return };
    ui.horizontal(|ui| {
        // Trascinare una regione nella finestra = assegnarla ai tasti selezionati.
        if ui.add_enabled(sel_region.is_some(), crate::theme::btnw(ui, tx("Assegna la regione selezionata ai tasti selezionati", "Assign Selected Region to Selected Keys"))).clicked() {
            if let Some(r) = sel_region {
                let (a, b) = (lo.min(hi), hi.max(lo));
                t.assign(r, a, b, a);
            }
        }
        ui.label(engine::tf!("Tasti: {} – {}", "Keys: {} – {}", env::note_name(lo.min(hi)), env::note_name(hi.max(lo))));
    });
    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
        egui::Grid::new(("ttgrid", oid)).striped(true).num_columns(8).show(ui, |ui| {
            for h in [tx("Nome ingresso", "Input Name"), tx("Regione/cartella", "Region/Folder"), tx("Gruppo", "Group"), "Transpos", "Velocity", "Trigger", "Start", "Delay"] {
                ui.strong(h);
            }
            ui.end_row();
            for n in (0..128u8).rev() {
                let sel = (lo.min(hi)..=hi.max(lo)).contains(&n);
                if crate::theme::sel_label(ui, sel, env::note_name(n)).clicked() {
                    if ui.input(|i| i.modifiers.shift) {
                        hi = n;
                    } else {
                        lo = n;
                        hi = n;
                    }
                }
                let same = n < 127 && t.rows[n as usize] == t.rows[n as usize + 1];
                let row = &mut t.rows[n as usize];
                if same && row.region.is_some() {
                    // Linea grigia verticale: uguale alla riga sopra.
                    ui.label("│");
                } else {
                    let rn = row.region.and_then(|r| regions.iter().find(|x| x.0 == r)).map(|x| x.1.clone()).unwrap_or_else(|| "—".into());
                    egui::ComboBox::from_id_salt(("ttr", oid, n)).selected_text(rn).width(110.0).show_ui(ui, |ui| {
                        crate::theme::sel_value(ui, &mut row.region, None, "—");
                        for (rid, nm) in &regions {
                            crate::theme::sel_value(ui, &mut row.region, Some(*rid), nm);
                        }
                    });
                }
                ui.add(egui::DragValue::new(&mut row.group).range(0..=32).custom_formatter(|v, _| if v == 0.0 { "Off".into() } else { format!("{v}") }));
                ui.add(egui::DragValue::new(&mut row.transpose).range(-96..=96));
                egui::ComboBox::from_id_salt(("ttv", oid, n)).selected_text(if row.velocity == 0 { "off".to_string() } else { format!("{}%", row.velocity) }).width(56.0).show_ui(ui, |ui| {
                    for v in [0u8, 50, 100] {
                        crate::theme::sel_value(ui, &mut row.velocity, v, if v == 0 { "off".to_string() } else { format!("{v}%") });
                    }
                });
                egui::ComboBox::from_id_salt(("ttt", oid, n)).selected_text(row.trigger.name()).width(84.0).show_ui(ui, |ui| {
                    for m in env::TriggerMode::ALL {
                        crate::theme::sel_value(ui, &mut row.trigger, m, m.name());
                    }
                });
                egui::ComboBox::from_id_salt(("tts", oid, n)).selected_text(match row.start { 0 => "Free", 240 => "Next 1/16", 960 => "Next 1/4", _ => "Next 1/1" }).width(80.0).show_ui(ui, |ui| {
                    for (v, l) in [(0u32, "Free"), (240, "Next 1/16"), (960, "Next 1/4"), (3840, "Next 1/1")] {
                        crate::theme::sel_value(ui, &mut row.start, v, l);
                    }
                });
                ui.add(egui::DragValue::new(&mut row.delay).range(0..=15360).suffix(" t"));
                ui.end_row();
            }
        });
    });
    app.env.rows_sel.insert(oid, (lo, hi));
}

fn cond_ui(ui: &mut Ui, salt: impl std::hash::Hash + Copy + std::fmt::Debug, c: &mut env::Cond) {
    egui::ComboBox::from_id_salt((salt, "op")).selected_text(c.op.name()).width(70.0).show_ui(ui, |ui| {
        for o in env::CondOp::ALL {
            crate::theme::sel_value(ui, &mut c.op, o, o.name());
        }
    });
    if c.op != env::CondOp::All {
        ui.add(egui::DragValue::new(&mut c.a).range(0..=127));
        if c.op.two() {
            ui.add(egui::DragValue::new(&mut c.b).range(0..=127));
        }
    }
}

fn op_ui(ui: &mut Ui, salt: impl std::hash::Hash + Copy + std::fmt::Debug, o: &mut env::Op) {
    egui::ComboBox::from_id_salt((salt, "op")).selected_text(o.kind.name()).width(80.0).show_ui(ui, |ui| {
        for k in env::OpKind::VALUE {
            crate::theme::sel_value(ui, &mut o.kind, k, k.name());
        }
    });
    if !matches!(o.kind, env::OpKind::Thru | env::OpKind::Reverse | env::OpKind::UseMap) {
        ui.add(egui::DragValue::new(&mut o.a).range(-16383..=16383));
        if o.kind.two() {
            ui.add(egui::DragValue::new(&mut o.b).range(-16383..=16383));
        }
    }
}

fn xf_win(app: &mut SonoraApp, ui: &mut Ui, oid: ObjId) {
    let Some(Kind::Transformer(x)) = app.project.environment.obj_mut(oid).map(|o| &mut o.kind) else { return };
    let mode_name = |m: env::XfMode| match m {
        env::XfMode::ApplyPass => tx("Applica operazione e lascia passare gli eventi non corrispondenti", "Apply operation and let non-matching events pass thru"),
        env::XfMode::ApplyFilter => tx("Applica operazione e filtra gli eventi non corrispondenti", "Apply operation and filter non-matching events"),
        env::XfMode::FilterMatching => tx("Filtra gli eventi corrispondenti", "Filter matching events"),
        env::XfMode::CopyApply => tx("Copia gli eventi corrispondenti e applica operazione", "Copy matching events and apply operation"),
        env::XfMode::CopyApplyReverse => tx("Copia gli eventi corrispondenti e applica operazione (ordine inverso)", "Copy matching events and apply operation (reverse order)"),
        env::XfMode::ConditionSplitter => tx("Divisore per condizione (vero → cavo superiore)", "Condition splitter (true → top cable)"),
        env::XfMode::AlternatingSplit => tx("Divisione alternata", "Alternating split"),
        env::XfMode::SysexMapper => tx("SysEx mapper (byte 1 → posizione, byte 2 → valore)", "SysEx mapper (data byte 1 → position, data byte 2 → value)"),
        env::XfMode::TrackAutomationSplitter => tx("Divisore automazione traccia (vero → cavo superiore)", "Track automation splitter (true → top cable)"),
    };
    egui::ComboBox::from_id_salt(("xfmode", oid)).selected_text(mode_name(x.mode)).width(420.0).show_ui(ui, |ui| {
        for m in env::XfMode::ALL {
            crate::theme::sel_value(ui, &mut x.mode, m, mode_name(m));
        }
    });
    ui.separator();
    ui.strong(tx("Condizioni", "Conditions"));
    egui::Grid::new(("xfc", oid)).num_columns(2).show(ui, |ui| {
        ui.label(tx("Stato", "Status"));
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt(("xfcs", oid)).selected_text(x.cond_status.name()).width(70.0).show_ui(ui, |ui| {
                for o in [env::CondOp::All, env::CondOp::Equal, env::CondOp::Unequal] {
                    crate::theme::sel_value(ui, &mut x.cond_status, o, o.name());
                }
            });
            if x.cond_status != env::CondOp::All {
                egui::ComboBox::from_id_salt(("xfct", oid)).selected_text(x.cond_type.name()).width(80.0).show_ui(ui, |ui| {
                    for t in EvType::ALL {
                        crate::theme::sel_value(ui, &mut x.cond_type, t, t.name());
                    }
                });
            }
        });
        ui.end_row();
        ui.label(tx("Canale", "Channel"));
        ui.horizontal(|ui| cond_ui(ui, ("xfcc", oid), &mut x.cond_ch));
        ui.end_row();
        ui.label("-1-");
        ui.horizontal(|ui| cond_ui(ui, ("xfc1", oid), &mut x.cond_d1));
        ui.end_row();
        ui.label("-2-");
        ui.horizontal(|ui| cond_ui(ui, ("xfc2", oid), &mut x.cond_d2));
        ui.end_row();
    });
    ui.separator();
    if x.mode == env::XfMode::SysexMapper {
        ui.strong(tx("Messaggio SysEx", "SysEx Message"));
        ui.horizontal(|ui| {
            ui.label(tx("Lunghezza", "Length"));
            let mut n = x.sysex.len();
            if ui.add(egui::DragValue::new(&mut n).range(1..=64)).changed() {
                x.sysex.resize(n, 0);
            }
            ui.label(tx("Checksum", "Checksum"));
            egui::ComboBox::from_id_salt(("xfcs2", oid)).selected_text(x.sysex_checksum.name()).show_ui(ui, |ui| {
                for c in env::Checksum::ALL {
                    crate::theme::sel_value(ui, &mut x.sysex_checksum, c, c.name());
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("F0");
            for b in x.sysex.iter_mut() {
                ui.add(egui::DragValue::new(b).range(0..=127).hexadecimal(2, false, true));
            }
            ui.label("F7");
        });
        crate::theme::check_box(ui, &mut x.filter_non_matching, tx("Filtra non corrispondenti", "Filter non-matching"));
        ui.label(egui::RichText::new(tx("Canale 1: invia il messaggio modificato · 2: modifica senza inviare · 3: invia il messaggio invariato", "Channel 1: send changed message · 2: change without sending · 3: send unchanged message")).weak());
        return;
    }
    if x.mode == env::XfMode::AlternatingSplit {
        ui.label(egui::RichText::new(tx("Nessuna condizione od operazione: gli eventi si alternano tra le due uscite superiori.", "No conditions or operations: events alternate between the top two outlets.")).weak());
        return;
    }
    ui.strong(tx("Operazioni", "Operations"));
    egui::Grid::new(("xfo", oid)).num_columns(2).show(ui, |ui| {
        ui.label(tx("Stato", "Status"));
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt(("xfos", oid)).selected_text(x.op_status.name()).width(80.0).show_ui(ui, |ui| {
                for o in [env::OpKind::Thru, env::OpKind::Fix, env::OpKind::MapSet] {
                    crate::theme::sel_value(ui, &mut x.op_status, o, o.name());
                }
            });
            if x.op_status == env::OpKind::Fix {
                egui::ComboBox::from_id_salt(("xfot", oid)).selected_text(x.op_type.name()).width(80.0).show_ui(ui, |ui| {
                    for t in EvType::ALL {
                        crate::theme::sel_value(ui, &mut x.op_type, t, t.name());
                    }
                });
            }
        });
        ui.end_row();
        ui.label(tx("Canale", "Channel"));
        ui.horizontal(|ui| op_ui(ui, ("xfoc", oid), &mut x.op_ch));
        ui.end_row();
        ui.label("-1-");
        ui.horizontal(|ui| op_ui(ui, ("xfo1", oid), &mut x.op_d1));
        ui.end_row();
        ui.label("-2-");
        ui.horizontal(|ui| op_ui(ui, ("xfo2", oid), &mut x.op_d2));
        ui.end_row();
    });
    if x.op_d1.kind == env::OpKind::UseMap || x.op_d2.kind == env::OpKind::UseMap {
        ui.separator();
        ui.strong(tx("Mappa", "Map"));
        let (rect, resp) = ui.allocate_exact_size(vec2(384.0, 128.0), Sense::click_and_drag());
        let p = ui.painter();
        p.rect_filled(rect, 0.0, Color32::from_gray(25));
        for (k, v) in x.map.iter().enumerate() {
            let xx = rect.left() + k as f32 * 3.0;
            p.line_segment([pos2(xx, rect.bottom()), pos2(xx, rect.bottom() - *v as f32)], Stroke::new(2.0, Color32::from_rgb(230, 170, 90)));
        }
        if let Some(pp) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() {
                let k = (((pp.x - rect.left()) / 3.0) as usize).min(127);
                x.map[k] = (rect.bottom() - pp.y).clamp(0.0, 127.0) as u8;
                x.map_pos = k as u8;
            }
        }
        if crate::theme::btn(ui, tx("Mappa lineare", "Linear Map")).clicked() {
            x.map = (0..128).collect();
        }
    }
}

fn kbd(ui: &mut Ui, salt: impl std::hash::Hash + std::fmt::Debug, lit: &[bool; 128], lo: u8, oct: u8) -> Option<u8> {
    let kw = 9.0;
    let whites: Vec<u8> = (lo..(lo + oct * 12).min(128)).filter(|n| !matches!(n % 12, 1 | 3 | 6 | 8 | 10)).collect();
    let (rect, resp) = ui.allocate_exact_size(vec2(whites.len() as f32 * kw, 40.0), Sense::click());
    let _ = salt;
    let p = ui.painter();
    let sel = ui.visuals().selection.bg_fill;
    let mut rects = Vec::new();
    for (k, n) in whites.iter().enumerate() {
        let r = Rect::from_min_size(rect.left_top() + vec2(k as f32 * kw, 0.0), vec2(kw - 1.0, 40.0));
        p.rect_filled(r, 0.0, if lit[*n as usize] { sel } else { Color32::WHITE });
        rects.push((*n, r, false));
    }
    for (k, n) in whites.iter().enumerate() {
        let b = n + 1;
        if b < 128 && matches!(b % 12, 1 | 3 | 6 | 8 | 10) {
            let r = Rect::from_min_size(rect.left_top() + vec2(k as f32 * kw + kw * 0.6, 0.0), vec2(kw * 0.8, 24.0));
            p.rect_filled(r, 0.0, if lit[b as usize] { sel } else { Color32::BLACK });
            rects.push((b, r, true));
        }
    }
    let pp = resp.interact_pointer_pos()?;
    if !resp.clicked() {
        return None;
    }
    rects.iter().rev().find(|(_, r, black)| *black && r.contains(pp)).or_else(|| rects.iter().find(|(_, r, _)| r.contains(pp))).map(|x| x.0)
}

fn chord_win(app: &mut SonoraApp, ui: &mut Ui, oid: ObjId) {
    let (mut input, mut listen) = app.env.chord_sel.get(&oid).copied().unwrap_or((60, false));
    let held = app.env.keys.get(&oid).copied().unwrap_or([0; 128]);
    let Some(Kind::ChordMemorizer(c)) = app.project.environment.obj_mut(oid).map(|o| &mut o.kind) else { return };
    // Nota suonata dalla tastiera MIDI: diventa la nota d'ingresso (o, con Ascolta, entra nell'accordo).
    let playing: Vec<u8> = (0..128u8).filter(|n| held[*n as usize] > 0).collect();
    let class = |n: u8, key: i8| (n as i32 - key as i32).rem_euclid(12) as usize;
    if listen {
        let cl = class(input, c.key);
        for n in &playing {
            let iv = (*n as i32 - input as i32).clamp(-48, 48) as i8;
            if !c.chords[cl].contains(&iv) && c.chords[cl].len() < 12 {
                c.chords[cl].push(iv);
                c.chords[cl].sort();
            }
        }
    } else if let Some(n) = playing.first() {
        input = *n;
    }
    ui.label(tx("Nota d'ingresso", "Input note"));
    let mut top = [false; 128];
    top[input as usize] = true;
    if let Some(n) = kbd(ui, ("cmtop", oid), &top, 36, 4) {
        input = n;
    }
    ui.horizontal(|ui| {
        if crate::theme::check_box(ui, &mut listen, tx("Ascolta", "Listen")).changed() && listen {
            // Ricomincia l'accordo dalla tastiera MIDI.
            let cl = class(input, c.key);
            c.chords[cl].clear();
        }
        ui.label(engine::tf!("{} · {} note", "{} · {} notes", env::note_name(input), c.chords[class(input, c.key)].len()));
    });
    ui.label(tx("Accordo (le note dell'accordo sono invertite)", "Chord (chord notes are inverted)"));
    let cl = class(input, c.key);
    let mut bottom = [false; 128];
    for iv in &c.chords[cl] {
        let n = input as i32 + *iv as i32;
        if (0..128).contains(&n) {
            bottom[n as usize] = true;
        }
    }
    if let Some(n) = kbd(ui, ("cmbot", oid), &bottom, 24, 6) {
        let iv = (n as i32 - input as i32).clamp(-48, 48) as i8;
        if let Some(p) = c.chords[cl].iter().position(|x| *x == iv) {
            c.chords[cl].remove(p);
        } else if c.chords[cl].len() < 12 {
            c.chords[cl].push(iv);
            c.chords[cl].sort();
        }
    }
    app.env.chord_sel.insert(oid, (input, listen));
}

fn text_win(app: &mut SonoraApp, ui: &mut Ui, oid: ObjId) {
    let mut send_v: Option<i32> = None;
    let Some(Kind::Fader(f)) = app.project.environment.obj_mut(oid).map(|o| &mut o.kind) else { return };
    let n = (f.range.1 - f.range.0 + 1).max(1) as usize;
    f.texts.resize(n, String::new());
    ui.horizontal(|ui| {
        crate::theme::menu_btn(ui, tx("Opzioni", "Options"), |ui| {
            if crate::theme::btn(ui, tx("Taglia", "Cut")).clicked() {
                ui.ctx().copy_text(f.texts.join("\n"));
                f.texts.iter_mut().for_each(|t| t.clear());
                ui.close();
            }
            if crate::theme::btn(ui, tx("Copia", "Copy")).clicked() {
                ui.ctx().copy_text(f.texts.join("\n"));
                ui.close();
            }
            if crate::theme::btn(ui, tx("Incolla", "Paste")).clicked() {
                if let Ok(t) = arboard_text() {
                    // Le righe vuote (o di soli spazi) si ignorano; Alt+Spazio (spazio non separabile) = posizione vuota.
                    let lines: Vec<String> = t.lines().filter(|l| !l.trim().is_empty()).map(|l| l.replace('\u{a0}', " ").trim_end().to_string()).collect();
                    for (k, l) in lines.into_iter().take(n).enumerate() {
                        f.texts[k] = if l.trim().is_empty() { String::new() } else { l };
                    }
                }
                ui.close();
            }
        });
        crate::theme::check_box(ui, &mut f.behave_as_menu, tx("Comportati come menu", "Behave as Menu"));
        ui.label(tx("Intervallo", "Text Fader Range"));
        ui.add(egui::DragValue::new(&mut f.range.0).range(0..=127));
        ui.add(egui::DragValue::new(&mut f.range.1).range(0..=127));
    });
    let mut edit: Option<(usize, String)> = ui.data(|d| d.get_temp(Id::new(("tfedit", oid))));
    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
        egui::Grid::new(("tfgrid", oid)).num_columns(4).show(ui, |ui| {
            for k in 0..n {
                let v = f.range.0 + k as i32;
                if edit.as_ref().is_some_and(|e| e.0 == k) {
                    let mut s = edit.as_ref().unwrap().1.clone();
                    let r = ui.add(egui::TextEdit::singleline(&mut s).desired_width(110.0));
                    r.request_focus();
                    edit = Some((k, s.clone()));
                    if r.lost_focus() {
                        f.texts[k] = s;
                        edit = None;
                    }
                } else {
                    let r = crate::theme::sel_label(ui, false, format!("{v}: {}", f.texts[k]));
                    if r.double_clicked() {
                        edit = Some((k, f.texts[k].clone()));
                    } else if r.clicked() {
                        send_v = Some(v);
                    }
                }
                if k % 4 == 3 {
                    ui.end_row();
                }
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(Id::new(("tfedit", oid)), edit));
    if let Some(v) = send_v {
        app.env.values.insert(oid, v);
        send(app, EnvCmd::Fader { obj: oid, v, v2: None, release: true });
    }
}

fn parse_bytes(s: &str) -> Vec<u8> {
    s.split_whitespace().filter_map(|t| if let Some(h) = t.strip_prefix('$') { u8::from_str_radix(h, 16).ok() } else { t.parse::<u8>().ok() }).map(|b| b & 127).collect()
}

fn sysex_win(app: &mut SonoraApp, ui: &mut Ui, oid: ObjId) {
    let hex = app.env.sysex_hex;
    let learning = app.env.sysex_learn == Some(oid);
    // MIDI In: impara il SysEx dal dispositivo (ultimo SysEx ricevuto dalle porte).
    let learned = if learning { last_sysex(&app.midi.sys_in) } else { None };
    let Some(Kind::Fader(f)) = app.project.environment.obj_mut(oid).map(|o| &mut o.kind) else { return };
    let range_max = f.range.1;
    ui.horizontal(|ui| {
        let mut l = learning;
        if ui.toggle_value(&mut l, "MIDI In").changed() {
            app.env.sysex_learn = if l { Some(oid) } else { None };
        }
        let mut h = hex;
        if crate::theme::check_box(ui, &mut h, tx("SysEx in formato esadecimale", "SysEx in Hex Format")).changed() {
            app.env.sysex_hex = h;
        }
        // Clic sui pulsanti dei tipi: nuovo evento di quel tipo.
        for (t, l) in [(EvType::Note, "Note"), (EvType::Program, "Prg"), (EvType::PitchBend, "PB"), (EvType::Control, "Ctrl"), (EvType::CPress, "CP"), (EvType::PPress, "PP"), (EvType::SysEx, "SysEx"), (EvType::Meta, "0101")] {
            if ui.small_button(l).on_hover_text(tx("Aggiungi evento", "Add Event")).clicked() {
                f.sysex.push(env::SysexMsg { ty: t, data: if t == EvType::SysEx { vec![0x41, 0, 0] } else { Vec::new() }, ..Default::default() });
            }
        }
    });
    if let Some(b) = learned {
        if b.len() >= 2 {
            f.sysex.push(env::SysexMsg { data: b[1..b.len() - 1].iter().map(|x| x & 127).collect(), ..Default::default() });
            app.env.sysex_learn = None;
        }
    }
    let mut del = None;
    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
        for (k, m) in f.sysex.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                crate::theme::check_box(ui, &mut m.selected, "");
                ui.label(m.ty.name());
                if m.ty == EvType::SysEx {
                    let shown = m.data.iter().map(|b| if hex { format!("${b:02X}") } else { b.to_string() }).collect::<Vec<_>>().join(" ");
                    let mut s = shown.clone();
                    if ui.add(egui::TextEdit::singleline(&mut s).desired_width(260.0)).changed() {
                        m.data = parse_bytes(&s);
                    }
                    if ui.small_button("−").clicked() && m.data.len() > 1 {
                        m.data.pop();
                    }
                    ui.label("EOX");
                    if ui.small_button("+").clicked() {
                        m.data.push(0);
                    }
                } else {
                    ui.add(egui::DragValue::new(&mut m.ch).range(1..=16).prefix("Ch "));
                    ui.add(egui::DragValue::new(&mut m.d1).range(0..=127));
                    ui.add(egui::DragValue::new(&mut m.d2).range(0..=127));
                }
                // SUM e VAL nella stringa.
                let built = m.build(64, range_max);
                if m.ty == EvType::SysEx {
                    ui.label(egui::RichText::new(format!("{}{}", if m.selected { "VAL " } else { "" }, if m.checksum != env::Checksum::Off { "SUM" } else { "" })).weak());
                }
                let _ = built;
                if ui.small_button("✕").clicked() {
                    del = Some(k);
                }
            });
        }
    });
    if let Some(k) = del {
        f.sysex.remove(k);
    }
    // Checksum, posizione e formato del valore per gli eventi selezionati.
    let first = f.sysex.iter().find(|m| m.selected).cloned().unwrap_or_default();
    let (mut cs, mut pos, mut fmt) = (first.checksum, first.value_pos, first.value_fmt);
    ui.horizontal(|ui| {
        ui.label(tx("Checksum", "Checksum"));
        egui::ComboBox::from_id_salt(("sxcs", oid)).selected_text(cs.name()).show_ui(ui, |ui| {
            for c in env::Checksum::ALL {
                crate::theme::sel_value(ui, &mut cs, c, c.name());
            }
        });
        ui.label(tx("Posizione", "Position"));
        egui::ComboBox::from_id_salt(("sxpos", oid)).selected_text(match pos { 0 => "Auto".to_string(), 1 => "Last".to_string(), n => format!("Last-{}", n - 1) }).show_ui(ui, |ui| {
            for n in 0..12u8 {
                crate::theme::sel_value(ui, &mut pos, n, match n { 0 => "Auto".to_string(), 1 => "Last".to_string(), n => format!("Last-{}", n - 1) });
            }
        });
        ui.label(tx("Valore", "Value"));
        egui::ComboBox::from_id_salt(("sxfmt", oid)).selected_text(fmt.name()).show_ui(ui, |ui| {
            for v in env::ValueFmt::ALL {
                crate::theme::sel_value(ui, &mut fmt, v, v.name());
            }
        });
    });
    for m in f.sysex.iter_mut().filter(|m| m.selected) {
        m.checksum = cs;
        m.value_pos = pos;
        m.value_fmt = fmt;
    }
}

fn banks_win(app: &mut SonoraApp, ui: &mut Ui, oid: ObjId) {
    let sub = app.env.wins.iter().find_map(|w| w.sub.filter(|s| s.0 == oid).map(|s| s.1));
    let Some(p) = inst_params_mut(&mut app.project.environment, oid, sub) else { return };
    ui.label(egui::RichText::new(tx("Banco (lettera = ordine di invio), tipo e byte. Senza eventi per un banco si invia il messaggio standard; i messaggi di canale usano il canale dello strumento (Tutti → 1).", "Bank (letter = transmission order), type and bytes. With no events for a bank the standard message is sent; channel messages use the instrument channel (All → 1).")).weak());
    let mut del = None;
    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
        egui::Grid::new(("cbank", oid)).striped(true).num_columns(5).show(ui, |ui| {
            for (k, m) in p.custom_banks.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut m.bank).range(0..=15));
                    ui.add(egui::DragValue::new(&mut m.order).range(0..=25).custom_formatter(|v, _| format!("({})", (b'a' + v as u8) as char)));
                });
                egui::ComboBox::from_id_salt(("cbt", oid, k)).selected_text(m.ty.name()).width(80.0).show_ui(ui, |ui| {
                    for t in [EvType::Control, EvType::Program, EvType::PitchBend, EvType::CPress, EvType::SysEx] {
                        crate::theme::sel_value(ui, &mut m.ty, t, t.name());
                    }
                });
                if m.ty == EvType::SysEx {
                    let mut s = m.sysex.iter().map(|b| format!("${b:02X}")).collect::<Vec<_>>().join(" ");
                    if ui.add(egui::TextEdit::singleline(&mut s).desired_width(200.0)).changed() {
                        let mut b = parse_bytes(&s);
                        b.insert(0, 0xF0);
                        b.push(0xF7);
                        m.sysex = b.into_iter().map(|x| x).collect();
                        // F0/F7 restano fuori dal mascheramento.
                        if let Some(f) = m.sysex.first_mut() {
                            *f = 0xF0;
                        }
                    }
                    ui.label("");
                } else {
                    ui.add(egui::DragValue::new(&mut m.d1).range(0..=127));
                    ui.add(egui::DragValue::new(&mut m.d2).range(0..=127));
                }
                if ui.small_button("✕").clicked() {
                    del = Some(k);
                }
                ui.end_row();
            }
        });
    });
    if let Some(k) = del {
        p.custom_banks.remove(k);
    }
    ui.horizontal(|ui| {
        if crate::theme::btn(ui, tx("Inserisci evento", "Insert Event")).clicked() {
            let b = p.custom_banks.last().map(|m| m.bank).unwrap_or(0);
            p.custom_banks.push(env::BankMsg { bank: b, order: 1, ty: EvType::Control, d1: 32, d2: b, sysex: Vec::new() });
        }
        if crate::theme::btn(ui, tx("Ripristina predefiniti (CC #0)", "Reset to Defaults (CC #0)")).clicked() {
            p.custom_banks = env::default_custom_banks();
        }
    });
}

fn gm_win(app: &mut SonoraApp, ui: &mut Ui, oid: ObjId) {
    let mut evs: Vec<Ev> = Vec::new();
    let Some(Kind::GmMixer(g)) = app.project.environment.obj_mut(oid).map(|o| &mut o.kind) else { return };
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, &mut g.fx_controls, tx("Controlli effetti GS/XG", "GS/XG Effect Controls"));
        if crate::theme::btn(ui, tx("Reset", "Reset")).clicked() {
            evs.extend(env::gm_reset(g));
        }
    });
    if g.fx_controls {
        ui.horizontal(|ui| {
            let before = (g.standard, g.reverb_type, g.chorus_type, g.reverb_time, g.chorus_time);
            egui::ComboBox::from_id_salt(("gmstd", oid)).selected_text(match g.standard { env::GmStandard::Gm => "GM", env::GmStandard::Gs => "GS", env::GmStandard::Xg => "XG" }).show_ui(ui, |ui| {
                crate::theme::sel_value(ui, &mut g.standard, env::GmStandard::Gm, "GM");
                crate::theme::sel_value(ui, &mut g.standard, env::GmStandard::Gs, "GS");
                crate::theme::sel_value(ui, &mut g.standard, env::GmStandard::Xg, "XG");
            });
            if g.standard != env::GmStandard::Gm {
                const REV: [&str; 8] = ["Room 1", "Room 2", "Room 3", "Hall 1", "Hall 2", "Plate", "Delay", "Panning Delay"];
                const CHO: [&str; 8] = ["Chorus 1", "Chorus 2", "Chorus 3", "Chorus 4", "Feedback Chorus", "Flanger", "Short Delay", "Short Delay FB"];
                egui::ComboBox::from_id_salt(("gmrev", oid)).selected_text(REV[g.reverb_type as usize % 8]).show_ui(ui, |ui| {
                    for (k, n) in REV.iter().enumerate() {
                        crate::theme::sel_value(ui, &mut g.reverb_type, k as u8, *n);
                    }
                });
                ui.add(egui::DragValue::new(&mut g.reverb_time).range(0..=127).prefix("Time "));
                egui::ComboBox::from_id_salt(("gmcho", oid)).selected_text(CHO[g.chorus_type as usize % 8]).show_ui(ui, |ui| {
                    for (k, n) in CHO.iter().enumerate() {
                        crate::theme::sel_value(ui, &mut g.chorus_type, k as u8, *n);
                    }
                });
                ui.add(egui::DragValue::new(&mut g.chorus_time).range(0..=127).prefix("Time "));
            }
            if (g.standard, g.reverb_type, g.chorus_type, g.reverb_time, g.chorus_time) != before {
                evs.extend(env::gm_fx(g));
            }
        });
    }
    egui::ScrollArea::horizontal().show(ui, |ui| {
        ui.horizontal_top(|ui| {
            if g.legend {
                ui.vertical(|ui| {
                    ui.label(tx("Programma", "Program"));
                    for k in 0..4 {
                        // Etichetta della manopola: sceglie il controller per tutti i moduli.
                        let cur = g.modules[0].knobs[k].0;
                        crate::theme::menu_btn(ui, format!("{} ▾", engine::model::cc_name(cur)), |ui| {
                            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                                for n in 0..128u8 {
                                    if crate::theme::btn(ui, format!("{n} {}", engine::model::cc_name(n))).clicked() {
                                        for m in g.modules.iter_mut() {
                                            m.knobs[k].0 = n;
                                        }
                                        ui.close();
                                    }
                                }
                            });
                        });
                    }
                    ui.label(tx("Volume", "Volume"));
                });
            }
            for i in 0..16 {
                let c = ((g.channel.clamp(1, 16) - 1) as usize + i).min(15) as u8;
                ui.vertical(|ui| {
                    ui.set_width(70.0);
                    ui.label(format!("Ch {}", c + 1));
                    let m = &mut g.modules[i];
                    let pname = if c == 9 { env::GM_DRUM_KITS.iter().find(|k| k.0 == m.program).map(|k| k.1).unwrap_or("Standard") } else { env::GM_PROGRAMS[m.program as usize] };
                    crate::theme::menu_btn(ui, egui::RichText::new(pname).small(), |ui| {
                        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                            for (k, n) in env::GM_PROGRAMS.iter().enumerate() {
                                if crate::theme::btn(ui, format!("{} {n}", k + 1)).clicked() {
                                    m.program = k as u8;
                                    evs.extend([Ev::cc(c, 0, m.bank_msb), Ev::cc(c, 32, m.bank_lsb), Ev::new(EvType::Program, c, 0, k as u8)]);
                                    ui.close();
                                }
                            }
                        });
                    });
                    for k in 0..4 {
                        if ui.add(egui::DragValue::new(&mut m.knobs[k].1).range(0..=127)).changed() {
                            evs.push(Ev::cc(c, m.knobs[k].0, m.knobs[k].1));
                        }
                    }
                    if ui.add(egui::Slider::new(&mut m.volume, 0..=127).vertical()).changed() && !m.mute {
                        evs.push(Ev::cc(c, 7, m.volume));
                    }
                    if ui.toggle_value(&mut m.mute, "Mute").changed() {
                        evs.push(Ev::cc(c, 7, if m.mute { 0 } else { m.volume }));
                    }
                    if g.bank {
                        ui.horizontal(|ui| {
                            let a = ui.add(egui::DragValue::new(&mut m.bank_msb).range(0..=127)).changed();
                            let b = ui.add(egui::DragValue::new(&mut m.bank_lsb).range(0..=127)).changed();
                            if a || b {
                                evs.extend([Ev::cc(c, 0, m.bank_msb), Ev::cc(c, 32, m.bank_lsb), Ev::new(EvType::Program, c, 0, m.program)]);
                            }
                        });
                    }
                });
            }
        });
    });
    if !evs.is_empty() {
        send(app, EnvCmd::Emit { obj: oid, evs });
    }
}

/// Ultimo SysEx arrivato dalle porte MIDI (pulsante MIDI In dell'editor SysEx Fader).
fn last_sysex(q: &crate::syncio::SysInbox) -> Option<Vec<u8>> {
    let v = q.lock().ok()?;
    v.iter().rev().find(|(_, b)| b.first() == Some(&0xF0) && b.len() > 4 && b.get(1) != Some(&0x7F)).map(|(_, b)| b.clone())
}

// ───────────────────────────── dialoghi ─────────────────────────────

fn modal(ctx: &egui::Context, id: &str, f: impl FnOnce(&mut Ui)) {
    egui::Window::new(tx("Ambiente", "Environment")).id(Id::new(("env_modal", id))).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).order(egui::Order::Foreground).show(ctx, f);
}

fn dialogs(app: &mut SonoraApp, ctx: &egui::Context) {
    let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
    if let Some((wid, layer)) = app.env.ask_delete_layer {
        let mut done = false;
        modal(ctx, "dellayer", |ui| {
            ui.label(engine::tf!("Eliminare il livello «{}» e tutti i suoi oggetti?", "Delete layer “{}” and all its objects?", app.project.environment.layer_name(layer)));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    done = true;
                }
                if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() || enter {
                    app.project.environment.delete_layer(layer);
                    if let Some(i) = wi(app, wid) {
                        let w = &mut app.env.wins[i];
                        w.layer = if w.prev_layer != layer { w.prev_layer } else { 2 };
                        if app.project.environment.layers.iter().all(|l| l.id != w.layer) {
                            w.layer = LAYER_ALL;
                        }
                        w.sel.clear();
                    }
                    done = true;
                }
            });
        });
        if done {
            app.env.ask_delete_layer = None;
        }
    }
    if let Some((_, layer, mut name)) = app.env.rename_layer.clone() {
        let mut done = false;
        modal(ctx, "renlayer", |ui| {
            ui.label(tx("Nome del livello", "Layer name"));
            let r = ui.text_edit_singleline(&mut name);
            r.request_focus();
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    done = true;
                }
                if crate::theme::btn(ui, "OK").clicked() || enter {
                    if let Some(l) = app.project.environment.layers.iter_mut().find(|l| l.id == layer) {
                        l.name = name.clone();
                    }
                    done = true;
                }
            });
        });
        if let Some(r) = app.env.rename_layer.as_mut() {
            r.2 = name;
        }
        if done {
            app.env.rename_layer = None;
        }
    }
    if let Some(wid) = app.env.ask_paste_replace {
        let mut done = false;
        modal(ctx, "pastereplace", |ui| {
            ui.label(tx("Sostituire gli oggetti selezionati con quelli degli appunti? I cavi esistenti restano.", "Replace the selected objects with the Clipboard objects? Existing cabling remains intact."));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    done = true;
                }
                if crate::theme::btn(ui, tx("Sostituisci", "Replace")).clicked() || enter {
                    if let (Some(i), Some(clip)) = (wi(app, wid), app.env.clip.clone()) {
                        let sel = app.env.wins[i].sel.clone();
                        app.project.environment.paste_replace(&clip, &sel);
                    }
                    done = true;
                }
            });
        });
        if done {
            app.env.ask_paste_replace = None;
        }
    }
    if let Some((from, to, out, sub)) = app.env.ask_direct {
        let mut done = false;
        modal(ctx, "direct", |ui| {
            ui.label(tx("L'oggetto ha un'assegnazione diretta a una porta MIDI. Rimuoverla?", "The object has a direct assignment to a MIDI port. Remove it?"));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    done = true;
                }
                if crate::theme::btn(ui, tx("No", "No")).clicked() {
                    app.project.environment.connect(from, to, out, sub);
                    done = true;
                }
                if crate::theme::btn(ui, tx("Rimuovi", "Remove")).clicked() || enter {
                    app.project.environment.connect(from, to, out, sub);
                    if let Some(p) = app.project.environment.obj_mut(from).and_then(|o| o.kind.port_mut()) {
                        p.clear();
                    }
                    done = true;
                }
            });
        });
        if done {
            app.env.ask_direct = None;
        }
    }
    if let Some((cables, to)) = app.env.ask_connect_all.clone() {
        let mut done = false;
        modal(ctx, "connectall", |ui| {
            ui.label(tx("Collegare tutti i cavi selezionati alla nuova destinazione?", "Connect all selected cables to the new destination?"));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    done = true;
                }
                if crate::theme::btn(ui, tx("Collega", "Connect")).clicked() || enter {
                    for c in &cables {
                        if let Some(c) = app.project.environment.cables.get_mut(*c) {
                            if c.from != to {
                                c.to = to;
                                c.sub = 0;
                            }
                        }
                    }
                    done = true;
                }
            });
        });
        if done {
            app.env.ask_connect_all = None;
        }
    }
    if app.env.ask_multi_ch {
        modal(ctx, "multich", |ui| {
            ui.label(tx("Il canale di un sottocanale non si può cambiare: seleziona un altro sottocanale, oppure il multi-strumento per cambiare la destinazione comune.", "A subchannel's channel can't be changed: select another subchannel, or the multi-instrument itself to change the common destination."));
            if crate::theme::btn(ui, "OK").clicked() || enter {
                app.env.ask_multi_ch = false;
            }
        });
    }
    if let Some((oid, b)) = app.env.ask_init_bank {
        let mut done = false;
        modal(ctx, "initbank", |ui| {
            ui.label(engine::tf!("Inizializzare il banco {}?", "Initialize bank {}?", b));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("No", "No")).clicked() {
                    done = true;
                }
                if crate::theme::btn(ui, tx("Inizializza", "Initialize")).clicked() || enter {
                    if let Some(Kind::Multi(m)) = app.project.environment.obj_mut(oid).map(|o| &mut o.kind) {
                        let base = m.banks.get(&0).cloned().unwrap_or_default();
                        m.banks.insert(b, base);
                    }
                    done = true;
                }
            });
        });
        if done {
            app.env.ask_init_bank = None;
        }
    }
    if app.env.macro_warn {
        modal(ctx, "macrowarn", |ui| {
            ui.label(tx("Alcuni oggetti avevano cavi verso oggetti non selezionati: la macro è stata creata da una copia senza quei cavi; gli originali restano invariati.", "Some objects had cables to unselected objects: the macro was made from a copy without those cables; the originals remain unchanged."));
            if crate::theme::btn(ui, "OK").clicked() || enter {
                app.env.macro_warn = false;
            }
        });
    }
    if let Some((src, mut pick)) = app.env.import_layer.take() {
        let mut keep = true;
        modal(ctx, "importlayer", |ui| {
            ui.label(tx("Livello da importare", "Layer to import"));
            for l in src.layers.iter().filter(|l| l.id > LAYER_GLOBAL) {
                if crate::theme::sel_label(ui, pick == Some(l.id), &l.name).clicked() {
                    pick = Some(l.id);
                }
            }
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    keep = false;
                }
                if ui.add_enabled(pick.is_some(), crate::theme::btnw(ui, tx("Importa", "Import"))).clicked() {
                    if let Some(l) = pick {
                        app.project.environment.import_layer(&src, l);
                    }
                    keep = false;
                }
            });
        });
        if keep {
            app.env.import_layer = Some((src, pick));
        }
    }
    custom_window(app, ctx);
}

/// Importa Environment ▸ Personalizzato: oggetti di destinazione a sinistra, azione a destra.
fn custom_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut st) = app.env.custom.take() else { return };
    let mut open = true;
    let mut apply = false;
    egui::Window::new(tx("Importa Ambiente: personalizzato", "Import Environment: Custom")).id(Id::new("env_custom")).open(&mut open).default_size([620.0, 460.0]).show(ctx, |ui| {
        egui::MenuBar::new().ui(ui, |ui| {
            crate::theme::menu_btn(ui, tx("Importa", "Import"), |ui| {
                crate::theme::menu_btn(ui, tx("Importa Ambiente con l'assegnazione corrente", "Import Environment using current Assignment"), |ui| {
                    if crate::theme::btn(ui, tx("Applica", "Apply")).clicked() {
                        apply = true;
                        ui.close();
                    }
                });
                ui.separator();
                use env::AssignBy as B;
                for (b, it, en) in [
                    (B::Keep, "Assegna come «Mantieni»", "Assign as ‘Keep’"),
                    (B::Delete, "Assegna come «Elimina»", "Assign as ‘Delete’"),
                    (B::Identical, "Assegna per identici", "Assign by Identical"),
                    (B::UniqueId, "Assegna per ID univoco", "Assign by Unique ID"),
                    (B::PortChannel, "Assegna per porta/canale MIDI", "Assign by Port/MIDI Channel"),
                    (B::Name, "Assegna per nome", "Assign by Name"),
                    (B::IconName, "Assegna per icona/nome", "Assign by Icon/Name"),
                ] {
                    if crate::theme::btn(ui, tx(it, en)).clicked() {
                        let auto = app.project.environment.auto_custom(&st.src, b);
                        // Si applica agli elementi selezionati (o a tutti se nessuno è selezionato).
                        for (k, a) in st.actions.iter_mut().enumerate() {
                            if st.sel.is_empty() || st.sel.contains(&k) {
                                if let Some(n) = auto.iter().find(|x| x.0 == a.0) {
                                    a.1 = n.1;
                                }
                            }
                        }
                        ui.close();
                    }
                }
            });
        });
        let srcs: Vec<(ObjId, String)> = st.src.objects.iter().filter(|o| o.parent.is_none()).map(|o| (o.id, o.name.clone())).collect();
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            egui::Grid::new("env_custom_g").striped(true).num_columns(2).show(ui, |ui| {
                ui.strong(tx("Destinazione", "Destination"));
                ui.strong(tx("Azione", "Action"));
                ui.end_row();
                for k in 0..st.actions.len() {
                    let (oid, a) = st.actions[k];
                    let name = app.project.environment.obj(oid).map(|o| o.name.clone()).unwrap_or_default();
                    if crate::theme::sel_label(ui, st.sel.contains(&k), name).clicked() {
                        if ui.input(|i| i.modifiers.shift || i.modifiers.command) {
                            if let Some(p) = st.sel.iter().position(|x| *x == k) {
                                st.sel.remove(p);
                            } else {
                                st.sel.push(k);
                            }
                        } else {
                            st.sel = vec![k];
                        }
                    }
                    let label = match a {
                        env::CustomAction::Keep => tx("Mantieni", "Keep").to_string(),
                        env::CustomAction::Delete => tx("Elimina", "Delete").to_string(),
                        env::CustomAction::Replace(s) => format!("→ {}", srcs.iter().find(|x| x.0 == s).map(|x| x.1.clone()).unwrap_or_default()),
                    };
                    let mut na = a;
                    egui::ComboBox::from_id_salt(("cust", k)).selected_text(label).width(220.0).show_ui(ui, |ui| {
                        crate::theme::sel_value(ui, &mut na, env::CustomAction::Keep, tx("Mantieni", "Keep"));
                        crate::theme::sel_value(ui, &mut na, env::CustomAction::Delete, tx("Elimina", "Delete"));
                        for (sid, sn) in &srcs {
                            crate::theme::sel_value(ui, &mut na, env::CustomAction::Replace(*sid), format!("→ {sn}"));
                        }
                    });
                    if na != a {
                        // La scelta vale per tutti gli elementi selezionati.
                        let targets: Vec<usize> = if st.sel.contains(&k) { st.sel.clone() } else { vec![k] };
                        for t in targets {
                            st.actions[t].1 = na;
                        }
                    }
                    ui.end_row();
                }
            });
        });
        if crate::theme::btn(ui, tx("Importa", "Import")).clicked() {
            apply = true;
        }
    });
    if apply {
        let acts = st.actions.clone();
        app.project.environment.apply_custom(&st.src, &acts);
        open = false;
    }
    if open {
        app.env.custom = Some(st);
    }
}

/// Voci dell'Environment nel menu Riassegna traccia (livelli → oggetti assegnabili, sottocanali).
pub fn reassign_menu(app: &mut SonoraApp, ui: &mut Ui, track: u64) {
    let e = &app.project.environment;
    let cur = e.assigned(track).map(|a| (a.obj, a.sub));
    let layers: Vec<(u32, String)> = e.layers.iter().filter(|l| l.id > LAYER_ALL).map(|l| (l.id, layer_label(e, l.id))).collect();
    let mut pick: Option<Option<(ObjId, u8)>> = None;
    crate::theme::menu_btn(ui, tx("Ambiente", "Environment"), |ui| {
        if crate::theme::sel_label(ui, cur.is_none(), tx("Channel strip della traccia", "Track's own channel strip")).clicked() {
            pick = Some(None);
        }
        for (lid, ln) in layers {
            let objs: Vec<&env::Object> = e.objects.iter().filter(|o| o.layer == lid && o.assignable && o.parent.is_none()).collect();
            if objs.is_empty() {
                continue;
            }
            crate::theme::menu_btn(ui, ln, |ui| {
                for o in objs {
                    if let Kind::Multi(m) = &o.kind {
                        crate::theme::menu_btn(ui, &o.name, |ui| {
                            for (k, s) in m.subs.iter().enumerate().filter(|(_, s)| s.assignable) {
                                let sub = k as u8 + 1;
                                let label = format!("{} {} {}", m.short_name, sub, if s.p.program_on { m.program_name(s.p.bank, s.p.program, sub) } else { String::new() });
                                if crate::theme::sel_label(ui, cur == Some((o.id, sub)), label).clicked() {
                                    pick = Some(Some((o.id, sub)));
                                }
                            }
                        });
                    } else if crate::theme::sel_label(ui, cur.is_some_and(|c| c.0 == o.id), &o.name).clicked() {
                        pick = Some(Some((o.id, 0)));
                    }
                }
            });
        }
    });
    if let Some(p) = pick {
        app.project.environment.set_assign(track, p);
        // Alt alla selezione: si inviano Programma/Volume/Pan.
        if let Some((o, sub)) = p {
            send_setup(app, o, sub);
        }
        ui.close();
    }
}

/// Programma/Volume/Pan attivi dell'oggetto (selezione della traccia con Alt).
pub fn send_setup(app: &mut SonoraApp, obj: ObjId, sub: u8) {
    let evs = match app.project.environment.obj(obj).map(|o| &o.kind) {
        Some(Kind::Instrument(p)) => env::inst_setup(p, p.channel),
        Some(Kind::Mapped(m)) => env::inst_setup(&m.base, m.base.channel),
        Some(Kind::Multi(m)) if sub > 0 => env::inst_setup(&m.subs[sub as usize - 1].p, sub),
        _ => Vec::new(),
    };
    if !evs.is_empty() {
        send(app, EnvCmd::Emit { obj, evs });
    }
}

/// Nomi delle note dello strumento mappato assegnato alla traccia (tastiera del Piano Roll).
pub fn mapped_note_name(app: &SonoraApp, track: u64, pitch: u8) -> Option<String> {
    let a = app.project.environment.assigned(track)?;
    match &app.project.environment.obj(a.obj)?.kind {
        Kind::Mapped(m) => m.notes.get(pitch as usize).map(|n| n.name.clone()),
        _ => None,
    }
}

#[allow(dead_code)]
fn _unused(_: &Cable) {}
