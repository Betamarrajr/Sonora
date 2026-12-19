//! Superfici di controllo nell'interfaccia (Fase 20, User Guide 1182–1223): presa dei messaggi
//! MIDI, collegamento e scansione delle superfici, Mackie Control / HUI / OSC / spia di
//! registrazione / controller USB con assegnazione automatica, finestra Configurazione,
//! Assegnazioni controller (vista semplice ed esperto), menu Superfici di controllo.
//! I protocolli e la logica delle assegnazioni sono in `engine::ctlsurf` (testati).

use crate::app::SonoraApp;
use crate::keys::Action;
use crate::theme;
use eframe::egui::{self, RichText, Ui};
use engine::ctlsurf::{self as cs, hui, mcu, osc, Assignment, Class, Device, Feedback, GlobalParam, GroupParam, ModeHow, Protocol, StripParam, StripSel, Tok, ValueMode, VPotMode};
use engine::dawctl as cs_daw;
use engine::lang::tx;
use engine::{AutoMode, AutoParam, Instrument, PPQ};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

// =====================================================================================
// Presa dei messaggi (thread d'ingresso MIDI)
// =====================================================================================

#[derive(Default)]
pub struct TapInner {
    /// (porta d'ingresso, byte) da elaborare nell'interfaccia.
    pub inbox: Vec<(u8, Vec<u8>)>,
    /// Porte delle superfici: i loro messaggi non arrivano alle tracce.
    pub ports: Vec<u8>,
    /// Messaggi assegnati: (porta o tutte, stato, primo byte).
    pub sigs: Vec<(Option<u8>, u8, Option<u8>)>,
    pub learning: bool,
    pub ignore_notes: bool,
    /// Copia anche i messaggi non assegnati (finestra aperta, scansione, Collega).
    pub monitor: bool,
    pub bypass: bool,
}
pub type Tap = Arc<Mutex<TapInner>>;

fn norm(bytes: &[u8]) -> Vec<u8> {
    // Note Off → Note On con velocity 0 (come le superfici Mackie).
    if bytes.len() == 3 && bytes[0] & 0xF0 == 0x80 {
        return vec![0x90 | (bytes[0] & 0x0F), bytes[1], 0];
    }
    bytes.to_vec()
}

/// Messaggio di canale in arrivo; true = consumato (non va alle tracce).
pub fn tap_push(tap: &Tap, port: u8, bytes: &[u8]) -> bool {
    let Ok(mut t) = tap.lock() else { return false };
    if t.bypass || bytes.is_empty() {
        return false;
    }
    let b = norm(bytes);
    let note = b[0] & 0xF0 == 0x90;
    if t.learning {
        if note && t.ignore_notes {
            return false;
        }
        push(&mut t, port, b);
        return true;
    }
    let consumed = t.ports.contains(&port) || t.sigs.iter().any(|(p, s, d)| p.is_none_or(|p| p == port) && *s == b[0] && d.is_none_or(|d| b.get(1) == Some(&d)));
    if consumed || t.monitor {
        push(&mut t, port, b);
    }
    consumed
}

/// SysEx Mackie/HUI in arrivo (risposte alla scansione, versione).
pub fn tap_sys(tap: &Tap, port: u8, bytes: &[u8]) {
    if bytes.len() > 4 && bytes[..4] == mcu::HDR {
        if let Ok(mut t) = tap.lock() {
            push(&mut t, port, bytes.to_vec());
        }
    }
}

fn push(t: &mut TapInner, port: u8, b: Vec<u8>) {
    if t.inbox.len() > 4096 {
        t.inbox.drain(..2048);
    }
    t.inbox.push((port, b));
}

// =====================================================================================
// Stato
// =====================================================================================

#[derive(Default)]
pub struct DevRt {
    hui: hui::Decoder,
    /// Ultimo messaggio inviato per ogni elemento (si manda solo ciò che cambia).
    sent: HashMap<String, Vec<u8>>,
    touched: [bool; 9],
    online: bool,
    last_ping: f64,
    last_pong: f64,
    mods: [bool; 4],
    zoom: bool,
    scrub: bool,
    sock: Option<std::net::UdpSocket>,
    sock_port: u16,
}

/// Scansione in corso (Nuovo ▸ Cerca tutto / Cerca).
pub struct Scan {
    queue: Vec<(Protocol, usize)>,
    cur: Option<(Protocol, usize, f64)>,
    found: usize,
}

/// Parametro selezionato per «Apprendi assegnazione per …».
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub track: u64,
    pub param: StripParam,
}

#[derive(Default)]
/// Finestra di dialogo modale riportata sul display delle superfici.
#[derive(Clone, Debug, PartialEq)]
pub struct LcdModal {
    pub key: String,
    pub text: String,
    pub buttons: Vec<String>,
    pub default: usize,
    pub cancel: Option<usize>,
    since: f64,
    scroll: usize,
    manual: bool,
}

#[derive(Default)]
pub struct CtlState {
    pub setup_open: bool,
    pub install_open: bool,
    /// Porte MIDI d'uscita viste l'ultima volta (Installazione automatica).
    pub ports_seen: Option<Vec<String>>,
    pub install_sel: Vec<Protocol>,
    pub assign_open: bool,
    pub expert: bool,
    pub sel_device: Option<u64>,
    scan: Option<Scan>,
    /// Aggiunta manuale di un tipo già presente: si chiede conferma.
    dup_warn: Option<Protocol>,
    pub learning: bool,
    learn_mod: bool,
    learn_values: Vec<u8>,
    /// Assegnazione dell'apprendimento in corso e quella precedente (serie).
    learn_cur: Option<usize>,
    learn_prev: Option<usize>,
    fill_ask: Option<(usize, usize)>,
    conflict: Option<(usize, Vec<usize>)>,
    pub last_touched: Option<Target>,
    /// Selezione nella lista Controllo/Parametro (indici nella lista unita globale + fisse).
    pub sel: Vec<usize>,
    pub sel_zone: String,
    pub link: bool,
    last_msg: Option<(String, Vec<u8>)>,
    rt: HashMap<u64, DevRt>,
    auto_ask: Option<String>,
    pub link_mixer: bool,
    last_bank: i32,
    locked_track: Option<u64>,
    held: Vec<(usize, f64)>,
    moved: Vec<(u64, AutoParam)>,
    /// Barre delle superfici: colori dei dispositivi che controllano ogni traccia.
    bars: HashMap<u64, Vec<[u8; 3]>>,
    /// Finestra di dialogo mostrata sull'LCD e risposta data dalla superficie.
    modal: Option<LcdModal>,
    modal_seen: bool,
    modal_answer: Option<(String, usize)>,
    touch_until: Vec<((u64, AutoParam), f64)>,
    game_prev: u16,
    clutch: Option<Vec<(u8, bool)>>,
    /// Comando da tastiera in attesa di un messaggio (finestra Comandi da tastiera).
    pub key_learn: Option<Action>,
    last_feedback: f64,
    rename: Option<(bool, String, String)>,
    cmd_search: String,
    /// Fumetto con nome e valore del parametro mosso dalla superficie (Impostazioni ▸ Superfici
    /// di controllo ▸ Visualizzazione): (bersaglio, istante, nome, valore).
    info: Option<((u64, StripParam), f64, String, String)>,
    /// Ultima traccia selezionata vista (la superficie segue la selezione).
    last_sel: Option<u64>,
    /// Finestra di plug-in aperta seguendo il modo Plug-in/Strumento della superficie.
    follow_win: Option<crate::pluginwin::PluginWin>,
    /// Modalità Ripresa: per ogni controllo assoluto, ultimo valore in arrivo e valore agganciato.
    pickup: HashMap<usize, (f32, Option<f32>)>,
}

fn now() -> f64 {
    crate::syncio::now()
}

// =====================================================================================
// Azioni e menu
// =====================================================================================

pub fn handles(a: Action) -> bool {
    matches!(a, Action::OpenControllerAssignments | Action::LearnControllerAssignment | Action::OpenControlSurfaceSetup | Action::BypassControlSurfaces)
}

pub fn run_action(app: &mut SonoraApp, a: Action) {
    match a {
        Action::OpenControllerAssignments => {
            app.ctl.assign_open = true;
            if app.ctl.last_touched.is_none() {
                app.ctl.expert = true;
            }
        }
        Action::LearnControllerAssignment => start_learn(app),
        Action::OpenControlSurfaceSetup => app.ctl.setup_open = true,
        Action::BypassControlSurfaces => {
            app.cs.bypass_all = !app.cs.bypass_all;
            app.cs.save();
        }
        _ => {}
    }
}

/// Avvia l'apprendimento (vista semplice), con o senza un tasto modificatore premuto.
pub fn start_learn(app: &mut SonoraApp) {
    app.ctl.assign_open = true;
    app.ctl.expert = false;
    app.ctl.learning = true;
    app.ctl.learn_cur = None;
    app.ctl.learn_values.clear();
}

fn sc(app: &SonoraApp, a: Action) -> String {
    app.keys.text(a)
}

/// Nome del parametro selezionato.
pub fn target_name(app: &SonoraApp, t: &Target) -> String {
    let tn = app.project.track(t.track).map(|x| x.name.clone()).unwrap_or_default();
    format!("{tn}: {}", param_label(app, t.track, t.param))
}

/// Menu Sonora ▸ Superfici di controllo (s4_095 e AX): stesso ordine di Logic. La prima voce
/// (Apprendi assegnazione…) nel dump AX ha il titolo vuoto perché cambia col controllo toccato.
pub fn menu(app: &mut SonoraApp, m: &mut crate::menumodel::Mb) {
    let learn_label = match app.ctl.last_touched {
        Some(t) => engine::tf!("Apprendi assegnazione per \"{}\"…", "Learn Assignment for “{}”…", target_name(app, &t)),
        None => tx("Apprendi assegnazione…", "Learn Assignment…").to_string(),
    };
    if m.cmd(app, true, &learn_label, Action::LearnControllerAssignment) {
        start_learn(app);
        app.ctl.learn_mod = m.mods().command || m.mods().alt || m.mods().shift;
    }
    if m.cmd(app, true, tx("Assegnazioni controller…", "Controller Assignments…"), Action::OpenControllerAssignments) {
        run_action(app, Action::OpenControllerAssignments);
    }
    m.sep();
    if m.cmd(app, true, tx("Configurazione…", "Setup…"), Action::OpenControlSurfaceSetup) {
        app.ctl.setup_open = true;
    }
    if m.item(true, tx("Impostazioni…", "Settings…"), "") {
        app.prefswin.open_at(crate::prefswin::Tab::ControlSurfaces, 0);
    }
    m.sep();
    // Ripristina default: reinizializza superfici e script (prima «Ricostruisci predefiniti»).
    if m.item(true, tx("Ripristina default", "Rebuild Defaults"), "") {
        rebuild_defaults(app);
    }
    let by = app.cs.bypass_all;
    if m.cmd_check(app, true, by, tx("Ignora tutte le superfici di controllo", "Bypass All Control Surfaces"), Action::BypassControlSurfaces) {
        app.cs.bypass_all = !by;
        app.cs.save();
    }
}

/// Ricostruisci predefiniti: reinizializza tutte le superfici collegate e gli script.
pub fn rebuild_defaults(app: &mut SonoraApp) {
    app.ctl.rt.clear();
    let devs = app.cs.setup.devices.clone();
    for d in &devs {
        init_device(app, d);
        if d.protocol == Protocol::Generic {
            install_script(app, d);
        }
    }
    app.cs.defaults_built = true;
    app.cs.save();
    app.status = tx("Superfici di controllo reinizializzate", "Control surfaces reinitialized").into();
}

fn install_script(app: &mut SonoraApp, d: &Device) {
    let name = d.model.clone();
    app.cs.assign.zones.retain(|z| z.name != name);
    app.cs.assign.items.retain(|a| a.zone != name);
    let (z, v) = cs::generic_script(&name, &d.in_port);
    app.cs.assign.zones.push(z);
    app.cs.assign.items.extend(v);
}

// =====================================================================================
// Porte
// =====================================================================================

fn in_index(app: &SonoraApp, name: &str) -> Option<u8> {
    app.midi.port_names.iter().position(|p| p == name).map(|k| k as u8)
}
fn out_index(app: &SonoraApp, name: &str) -> Option<u16> {
    app.midi_out.port_names.iter().position(|p| p == name).map(|k| k as u16)
}
/// Porta d'uscita che corrisponde a quella d'ingresso (stesso nome o nome simile).
fn matching_out(app: &SonoraApp, inp: &str) -> String {
    let key = |s: &str| s.to_lowercase().replace("midiin", "").replace("midiout", "").replace(" in", "").replace(" out", "").replace("input", "").replace("output", "");
    app.midi_out.port_names.iter().find(|o| *o == inp).or_else(|| app.midi_out.port_names.iter().find(|o| key(o) == key(inp))).cloned().unwrap_or_default()
}

fn send(app: &SonoraApp, out: &str, b: Vec<u8>) {
    if let Some(k) = out_index(app, out) {
        app.midi_out.send_sysex(k, b);
    }
}

/// Invia solo se l'elemento `key` è cambiato.
fn send_cached(app: &mut SonoraApp, dev: &Device, key: String, b: Vec<u8>) {
    let rt = app.ctl.rt.entry(dev.id).or_default();
    if rt.sent.get(&key) == Some(&b) {
        return;
    }
    rt.sent.insert(key, b.clone());
    send(app, &dev.out_port, b);
}

/// Inizializzazione del dispositivo (dopo l'aggiunta o con Ricostruisci predefiniti).
fn init_device(app: &mut SonoraApp, d: &Device) {
    if let Some(id) = d.protocol.mcu_id() {
        send(app, &d.out_port, mcu::query(id));
        send(app, &d.out_port, mcu::version_request(id));
        send(app, &d.out_port, mcu::transport_click(id, d.special.transport_click));
        send(app, &d.out_port, mcu::touchless(id, d.special.touchless));
        send(app, &d.out_port, mcu::backlight(id, d.special.backlight_min));
        for ch in 0..9 {
            send(app, &d.out_port, mcu::touch_sensitivity(id, ch, d.special.touch_sensitivity));
        }
    } else if d.protocol == Protocol::Hui {
        send(app, &d.out_port, hui::ping());
    } else if let Some(k) = d.protocol.daw_kind() {
        for m in cs_daw::init(k) {
            send(app, &d.out_port, m);
        }
    }
    app.ctl.rt.entry(d.id).or_default().sent.clear();
}

// =====================================================================================
// Strisce di canale e parametri
// =====================================================================================

/// Strisce controllate dal gruppo nella sua vista (id delle tracce).
fn strips(app: &SonoraApp, g: &cs::GroupParams) -> Vec<u64> {
    let base = app.project.tracks.iter().filter(|t| !t.folder && t.channel_of.is_none());
    match g.view {
        cs::StripView::Single => app.selected_track.into_iter().collect(),
        cs::StripView::All => {
            let mut v: Vec<u64> = base.filter(|t| g.all_filter & (1 << strip_kind(t)) != 0).map(|t| t.id).collect();
            // Ingressi: le strisce d'ingresso del mixer (una per coppia di ingressi).
            if g.all_filter & (1 << 1) != 0 {
                v.extend((0..input_pairs(app)).map(|k| INPUT_BASE + k as u64));
            }
            // Uscite e Master: la striscia Stereo Out.
            if g.all_filter & (1 << 6 | 1 << 7) != 0 {
                v.push(MASTER);
            }
            v
        }
        _ => base.map(|t| t.id).collect(),
    }
}

/// Striscia del master (Stereo Out) nelle viste della superficie.
pub const MASTER: u64 = u64::MAX;
/// Strisce d'ingresso: INPUT_BASE + indice della coppia.
pub const INPUT_BASE: u64 = u64::MAX - 64;

fn input_index(tid: u64) -> Option<usize> {
    (INPUT_BASE..MASTER).contains(&tid).then(|| (tid - INPUT_BASE) as usize)
}
/// Coppie d'ingresso dell'interfaccia audio.
pub fn input_pairs(app: &SonoraApp) -> usize {
    app.audio.input_channels.min(engine::MAX_INPUTS).div_ceil(2)
}
/// Striscia d'ingresso `k` (valori predefiniti se mai modificata).
pub fn input_strip(app: &SonoraApp, k: usize) -> engine::inputs::InputStrip {
    app.project.input_strips.get(k).cloned().unwrap_or_default()
}
pub fn input_strip_mut(app: &mut SonoraApp, k: usize) -> &mut engine::inputs::InputStrip {
    while app.project.input_strips.len() <= k {
        app.project.input_strips.push(Default::default());
    }
    &mut app.project.input_strips[k]
}

/// Tipo di striscia per la vista Tutti: 0 MIDI, 1 Ingresso, 2 Audio, 3 Strumento, 4 Aux, 5 Bus.
/// In Sonora i bus sono i canali aux che ricevono un bus; gli aux delle uscite multiple dei
/// plug-in sono Aux.
fn strip_kind(t: &engine::Track) -> u8 {
    if t.aux_input.is_some() {
        5
    } else if t.is_aux_channel() {
        4
    } else if t.is_audio() {
        2
    } else if t.ext_midi.is_some() {
        0
    } else {
        3
    }
}

/// Traccia indirizzata da una selezione di striscia.
fn resolve(app: &SonoraApp, sel: StripSel, number: u32, g: &cs::GroupParams) -> Option<u64> {
    let all: Vec<&engine::Track> = app.project.tracks.iter().filter(|t| !t.folder && t.channel_of.is_none()).collect();
    let nth = |f: &dyn Fn(&engine::Track) -> bool| all.iter().filter(|t| f(t)).nth(number as usize).map(|t| t.id);
    match sel {
        StripSel::Selected => {
            if g.track_lock {
                app.ctl.locked_track.or(app.selected_track)
            } else {
                app.selected_track
            }
        }
        StripSel::FaderBank => strips(app, g).get((g.current_bank().max(0) as u32 + number) as usize).copied(),
        StripSel::Index => all.get(number as usize).map(|t| t.id),
        StripSel::Audio => nth(&|t| t.is_audio() && !t.is_aux_channel()),
        StripSel::Instrument => nth(&|t| !t.is_audio() && !t.is_aux_channel()),
        StripSel::Aux => nth(&|t| strip_kind(t) == 4),
        StripSel::Bus => nth(&|t| strip_kind(t) == 5),
        StripSel::Output | StripSel::Master => Some(MASTER),
        StripSel::Pinned(id) => app.project.track(id).map(|t| t.id),
    }
}

/// Parametro automatizzabile corrispondente (None per Solo, Rec, Seleziona, Smart, Modo).
fn auto_param(app: &SonoraApp, tid: u64, p: StripParam) -> Option<AutoParam> {
    let t = app.project.track(tid)?;
    Some(match p {
        StripParam::Volume => AutoParam::Volume,
        StripParam::Pan => AutoParam::Pan,
        StripParam::Mute => AutoParam::Mute,
        StripParam::Send(k) => AutoParam::Send(t.sends.get(k as usize)?.bus),
        StripParam::Builtin(k) => AutoParam::Builtin(k),
        StripParam::Fx(k) => AutoParam::Fx(k),
        StripParam::Plugin(slot, k) => {
            let uid = crate::automation::track_plugins(t).get(slot as usize)?.0;
            let id = app.plugins.params(uid).get(k as usize)?.id;
            AutoParam::Plugin { uid, id }
        }
        _ => return None,
    })
}

pub fn param_label(app: &SonoraApp, tid: u64, p: StripParam) -> String {
    match (app.project.track(tid), auto_param(app, tid, p)) {
        (Some(t), Some(ap)) => crate::automation::param_name(app, t, ap),
        _ => p.label(),
    }
}

/// Valore normalizzato (0..1) di un parametro della striscia e testo.
fn get_frac(app: &mut SonoraApp, tid: u64, p: StripParam) -> Option<(f32, String)> {
    if tid == MASTER {
        return (p == StripParam::Volume).then(|| (master_frac(app), format!("{:+.1} dB", app.project.master_volume_db)));
    }
    if let Some(k) = input_index(tid) {
        let s = input_strip(app, k);
        return match p {
            StripParam::Volume => Some((master_frac_of(s.volume_db), format!("{:+.1} dB", s.volume_db))),
            StripParam::Pan => Some(((s.pan + 1.0) / 2.0, crate::mixer::pan_label(s.pan))),
            StripParam::Mute => Some((s.mute as u8 as f32, String::new())),
            StripParam::RecArm => Some((s.monitor as u8 as f32, String::new())),
            _ => None,
        };
    }
    let t = app.project.track(tid)?.clone();
    match p {
        StripParam::Solo => Some((t.solo as u8 as f32, String::new())),
        StripParam::RecArm => Some((t.rec_armed as u8 as f32, String::new())),
        StripParam::Select => Some(((app.selected_track == Some(tid)) as u8 as f32, String::new())),
        StripParam::SendMute(k) => t.sends.get(k as usize).map(|s| ((s.level_db <= -60.0) as u8 as f32, String::new())),
        StripParam::SendPre(k) => t.sends.get(k as usize).map(|s| (s.pre as u8 as f32, if s.pre { "Pre".into() } else { "Post".into() })),
        StripParam::Eq(b, q) => {
            let e = t.fx.eq();
            e.get_norm(b as usize, q as usize).map(|v| (v, e.text(b as usize, q as usize)))
        }
        StripParam::SendBus(k) => t.sends.get(k as usize).map(|s| (s.bus as f32 / 63.0, format!("Bus {}", s.bus as u32 + 1))),
        StripParam::AutoMode => {
            let k = AutoMode::ALL.iter().position(|m| *m == t.auto_mode).unwrap_or(1);
            Some((k as f32 / 4.0, format!("{:?}", t.auto_mode)))
        }
        StripParam::Smart(k) => {
            let controls = if t.smart.is_empty() { crate::smart::auto_map(app, &t) } else { t.smart.clone() };
            let c = controls.get(k as usize)?;
            let ap = c.target?;
            let v = crate::automation::current_value(app, &t, ap);
            let f = match ap {
                AutoParam::Plugin { .. } => v,
                _ => crate::automation::frac_of(&t, ap, v),
            };
            let span = (c.max - c.min).abs().max(1e-6);
            let g = ((f - c.min.min(c.max)) / span).clamp(0.0, 1.0);
            Some((if c.invert { 1.0 - g } else { g }, crate::automation::value_text(app, &t, ap, v)))
        }
        _ => {
            let ap = auto_param(app, tid, p)?;
            let v = crate::automation::current_value(app, &t, ap);
            let f = match ap {
                AutoParam::Plugin { .. } => v,
                _ => crate::automation::frac_of(&t, ap, v),
            };
            Some((f, crate::automation::value_text(app, &t, ap, v)))
        }
    }
}

fn set_frac(app: &mut SonoraApp, tid: u64, p: StripParam, f: f32) {
    set_frac_raw(app, tid, p, f);
    note_info(app, tid, p);
}

/// Parametri di mix (volume, pan, mandate…) contro parametri di strumenti e plug-in.
fn is_mix_param(p: StripParam) -> bool {
    !matches!(p, StripParam::Plugin(..) | StripParam::Builtin(_) | StripParam::Fx(_) | StripParam::Smart(_))
}

/// Valore senza unità («-6.0 dB» → «-6.0») quando `keep` è falso.
pub fn with_units(s: &str, keep: bool) -> String {
    if keep {
        return s.to_string();
    }
    match s.rsplit_once(' ') {
        Some((n, u)) if n.trim().parse::<f32>().is_ok() && !u.is_empty() && !u.chars().any(|c| c.is_ascii_digit()) => n.to_string(),
        _ => s.to_string(),
    }
}

/// Fumetto del parametro mosso dalla superficie (Visualizzazione: nomi completi, durata, volume,
/// più parametri, unità).
fn note_info(app: &mut SonoraApp, tid: u64, p: StripParam) {
    let c = &app.cs;
    if !(c.long_param_name || c.long_param_value) || (p == StripParam::Volume && !c.info_volume) || p.is_switch() {
        return;
    }
    let t = now();
    // Più parametri mossi insieme: senza «Mostra informazioni per più parametri» resta il primo.
    if let Some(i) = &app.ctl.info {
        if i.0 != (tid, p) && t - i.1 < 0.15 && !c.info_multiple {
            return;
        }
    }
    let keep = if is_mix_param(p) { c.tag_units_volume } else { c.tag_units_plugins };
    let track = if tid == MASTER { tx("Uscita stereo", "Stereo Out").to_string() } else { app.project.track(tid).map(|t| t.name.clone()).unwrap_or_default() };
    let name = format!("{track}: {}", param_label(app, tid, p));
    let value = get_frac(app, tid, p).map(|x| with_units(&x.1, keep)).unwrap_or_default();
    app.ctl.info = Some(((tid, p), t, name, value));
}

fn set_frac_raw(app: &mut SonoraApp, tid: u64, p: StripParam, f: f32) {
    let f = f.clamp(0.0, 1.0);
    let on = f > 0.5;
    if tid == MASTER {
        if p == StripParam::Volume {
            app.project.master_volume_db = (f.sqrt() * 66.0 - 60.0).clamp(-60.0, 6.0);
        }
        return;
    }
    if let Some(k) = input_index(tid) {
        let s = input_strip_mut(app, k);
        match p {
            StripParam::Volume => s.volume_db = (f.sqrt() * 66.0 - 60.0).clamp(-60.0, 6.0),
            StripParam::Pan => s.pan = f * 2.0 - 1.0,
            StripParam::Mute => s.mute = on,
            // Il pulsante Rec delle strisce d'ingresso è il monitoraggio.
            StripParam::RecArm => s.monitor = on,
            _ => {}
        }
        return;
    }
    // Parametro mosso dalla superficie: per la scrittura dell'automazione (Touch/Latch/Write).
    if let Some(ap) = auto_param(app, tid, p) {
        touch_param(app, tid, ap, 0.5);
    }
    match p {
        StripParam::Eq(b, q) => {
            if let Some(t) = app.project.track_mut(tid) {
                let mut e = t.fx.eq();
                e.set_norm(b as usize, q as usize, f);
                t.fx.set_eq(e);
            }
        }
        StripParam::SendPre(k) => {
            if let Some(s) = app.project.track_mut(tid).and_then(|t| t.sends.get_mut(k as usize)) {
                s.pre = on;
            }
        }
        StripParam::SendBus(k) => {
            if let Some(s) = app.project.track_mut(tid).and_then(|t| t.sends.get_mut(k as usize)) {
                s.bus = (f * 63.0).round() as u8;
            }
        }
        StripParam::Solo => {
            if let Some(t) = app.project.track_mut(tid) {
                t.solo = on;
            }
        }
        StripParam::RecArm => {
            if let Some(t) = app.project.track_mut(tid) {
                t.rec_armed = on;
            }
        }
        StripParam::Select => {
            if on {
                app.selected_track = Some(tid);
            }
        }
        StripParam::SendMute(k) => {
            if let Some(s) = app.project.track_mut(tid).and_then(|t| t.sends.get_mut(k as usize)) {
                s.level_db = if on { -60.0 } else { 0.0 };
            }
        }
        StripParam::AutoMode => {
            if let Some(t) = app.project.track_mut(tid) {
                t.auto_mode = AutoMode::ALL[(f * 4.0).round() as usize];
            }
        }
        StripParam::Smart(k) => {
            let Some(t) = app.project.track(tid).cloned() else { return };
            let controls = if t.smart.is_empty() { crate::smart::auto_map(app, &t) } else { t.smart.clone() };
            let Some(c) = controls.get(k as usize) else { return };
            for m in c.mappings() {
                let n2 = m.apply(f);
                match m.target {
                    AutoParam::Plugin { uid, id } => app.plugins.set_parameter(uid, id, n2 as f64),
                    ap => {
                        let v = crate::automation::value_of(&t, ap, n2);
                        if let Some(tr) = app.project.track_mut(tid) {
                            tr.set_param_value(ap, v);
                        }
                    }
                }
            }
        }
        _ => {
            let Some(ap) = auto_param(app, tid, p) else { return };
            match ap {
                AutoParam::Plugin { uid, id } => app.plugins.set_parameter(uid, id, f as f64),
                _ => {
                    let Some(t) = app.project.track(tid) else { return };
                    let v = crate::automation::value_of(t, ap, f);
                    if let Some(t) = app.project.track_mut(tid) {
                        t.set_param_value(ap, v);
                    }
                }
            }
        }
    }
}

fn default_frac(app: &SonoraApp, tid: u64, p: StripParam) -> f32 {
    if tid == MASTER {
        return master_frac_of(0.0);
    }
    let Some(t) = app.project.track(tid) else { return 0.0 };
    match auto_param(app, tid, p) {
        Some(AutoParam::Plugin { uid, id }) => app.plugins.params(uid).iter().find(|x| x.id == id).map(|x| x.default as f32).unwrap_or(0.5),
        Some(ap) => crate::automation::frac_of(t, ap, engine::param_range(ap, Some(&t.instrument), Some(&t.sfx)).2),
        None => 0.0,
    }
}

fn master_frac(app: &SonoraApp) -> f32 {
    master_frac_of(app.project.master_volume_db)
}
fn master_frac_of(db: f32) -> f32 {
    ((db.clamp(-60.0, 6.0) + 60.0) / 66.0).powf(2.0)
}

// ---- Automazione dalla superficie

/// Parametro toccato dalla superficie fino a `secs` da ora (encoder e fader senza tocco);
/// i fader con il tocco restano toccati fino al rilascio.
fn touch_param(app: &mut SonoraApp, tid: u64, ap: AutoParam, secs: f64) {
    app.ctl.touch(tid, ap, now() + secs);
}

impl CtlState {
    fn touch(&mut self, tid: u64, ap: AutoParam, until: f64) {
        if !self.moved.contains(&(tid, ap)) {
            self.moved.push((tid, ap));
        }
        match self.touch_until.iter_mut().find(|x| x.0 == (tid, ap)) {
            Some(x) => x.1 = x.1.max(until),
            None => self.touch_until.push(((tid, ap), until)),
        }
    }
    fn release(&mut self, tid: u64, ap: AutoParam, at: f64) {
        if let Some(x) = self.touch_until.iter_mut().find(|x| x.0 == (tid, ap)) {
            x.1 = at;
        }
    }
    fn held_at(&mut self, t: f64) -> Vec<(u64, AutoParam)> {
        self.touch_until.retain(|x| x.1 > t);
        self.touch_until.iter().map(|x| x.0).collect()
    }
}

/// Parametri mossi dalla superficie dall'ultima chiamata (inizio del tocco per `automation::record`).
pub fn take_moved(app: &mut SonoraApp) -> Vec<(u64, AutoParam)> {
    std::mem::take(&mut app.ctl.moved)
}

/// Parametri ancora toccati sulla superficie (il tocco non è finito).
pub fn held_params(app: &mut SonoraApp) -> Vec<(u64, AutoParam)> {
    app.ctl.held_at(now())
}

// =====================================================================================
// Ciclo per fotogramma
// =====================================================================================

pub fn after_frame(app: &mut SonoraApp, ctx: &egui::Context, before: &engine::Project) {
    detect_touched(app, ctx, before);
    configure_tap(app, ctx);
    auto_controllers(app);
    let msgs: Vec<(u8, Vec<u8>)> = app.midi.cs_tap.lock().map(|mut t| std::mem::take(&mut t.inbox)).unwrap_or_default();
    for (port, b) in msgs {
        let name = app.midi.port_names.get(port as usize).cloned().unwrap_or_default();
        handle(app, ctx, &name, &b);
    }
    if !bypassed(app, ctx) {
        poll_osc(app, ctx);
        poll_game(app, ctx);
        key_repeat(app, ctx);
        let t = now();
        // Larghezza di banda MIDI massima: 100 % = un aggiornamento ogni 20 ms.
        if t - app.ctl.last_feedback > 0.02 * 100.0 / app.cs.max_bandwidth.max(1) as f64 {
            app.ctl.last_feedback = t;
            feedback(app);
        }
    }
    // Installazione automatica: una porta MIDI nuova avvia la ricerca delle superfici.
    let ports = app.midi_out.port_names.clone();
    if app.ctl.ports_seen.as_ref() != Some(&ports) {
        let fresh = app.ctl.ports_seen.as_ref().is_some_and(|old| ports.iter().any(|p| !old.contains(p)));
        app.ctl.ports_seen = Some(ports);
        if fresh && app.cs.auto_install && app.ctl.scan.is_none() {
            start_scan(app, &Protocol::ALL);
        }
    }
    scan_step(app);
    // Il modificatore tenuto durante l'apprendimento: al rilascio l'apprendimento finisce.
    if app.ctl.learning && app.ctl.learn_mod && !ctx.input(|i| i.modifiers.command || i.modifiers.alt || i.modifiers.shift) && app.ctl.learn_cur.is_some() {
        app.ctl.learning = false;
        app.ctl.learn_mod = false;
    }
    // Blocco traccia: la traccia resta quella scelta all'attivazione.
    let g0 = app.cs.setup.group(0);
    if g0.track_lock {
        if app.ctl.locked_track.is_none() {
            app.ctl.locked_track = app.selected_track;
        }
    } else {
        app.ctl.locked_track = None;
    }
    // Vista ▸ Collega superfici di controllo: il mixer segue il banco dei fader.
    if app.ctl.link_mixer && g0.current_bank() != app.ctl.last_bank {
        app.ctl.last_bank = g0.current_bank();
        app.mixer_scroll_to = strips(app, &g0).get(g0.current_bank().max(0) as usize).copied();
    }
    surface_follow(app);
    windows(app, ctx);
    info_tag(app, ctx);
    if app.cs.show_bars {
        compute_bars(app);
    }
    // Dialogo non più mostrato in questo fotogramma: l'LCD torna normale.
    if !app.ctl.modal_seen && app.ctl.modal.take().is_some() {
        for rt in app.ctl.rt.values_mut() {
            rt.sent.clear();
        }
    }
    app.ctl.modal_seen = false;
    update_lcd_out(app);
    // Dopo una finestra nativa l'LCD si ridisegna.
    if LCD_DIRTY.swap(false, std::sync::atomic::Ordering::Relaxed) {
        for rt in app.ctl.rt.values_mut() {
            rt.sent.clear();
        }
    }
    if app.ctl.learning || app.ctl.scan.is_some() || app.cs.setup.devices.iter().any(|d| d.protocol == Protocol::Hui) {
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    } else if !app.cs.setup.devices.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// Impostazioni ▸ Superfici di controllo ▸ Generali: la superficie segue la selezione della
/// traccia; la finestra del plug-in si apre e si chiude col modo Plug-in/Strumento del gruppo.
fn surface_follow(app: &mut SonoraApp) {
    if app.selected_track != app.ctl.last_sel {
        app.ctl.last_sel = app.selected_track;
        if app.cs.follows_track_selection {
            let devs = app.cs.setup.devices.clone();
            for d in &devs {
                daw_follow_selection(app, d);
            }
        }
    }
    if !app.cs.plugin_window_follows {
        app.ctl.follow_win = None;
        return;
    }
    let want = app.cs.setup.devices.first().cloned().and_then(|d| {
        let g = app.cs.setup.group(group_of(app, &d));
        if !g.open_plugin_window || !matches!(g.vpot_mode, VPotMode::Plugin | VPotMode::Instrument) {
            return None;
        }
        let (tid, p) = vpot_target(app, &d, 0)?;
        match p {
            StripParam::Plugin(slot, _) => {
                let t = app.project.track(tid)?;
                Some(crate::pluginwin::PluginWin::Ext(crate::automation::track_plugins(t).get(slot as usize)?.0))
            }
            StripParam::Builtin(_) => Some(crate::pluginwin::PluginWin::Inst(tid)),
            _ => None,
        }
    });
    if want == app.ctl.follow_win {
        return;
    }
    use crate::pluginwin::PluginWin;
    match app.ctl.follow_win.take() {
        Some(PluginWin::Ext(u)) if app.plugin_editor_shown(u) => app.toggle_plugin_editor(u),
        Some(w) if app.plugin_win == Some(w) => crate::pluginwin::close(app),
        _ => {}
    }
    match want {
        Some(PluginWin::Ext(u)) if !app.plugin_editor_shown(u) => app.toggle_plugin_editor(u),
        Some(w @ (PluginWin::Inst(_) | PluginWin::Fx(..) | PluginWin::Eq(_))) if app.plugin_win != Some(w) => crate::pluginwin::open(app, w),
        _ => {}
    }
    app.ctl.follow_win = want;
}

/// Fumetto in alto al centro con nome e valore del parametro mosso dalla superficie.
fn info_tag(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some((_, at, name, value)) = app.ctl.info.clone() else { return };
    let left = app.cs.display_duration as f64 - (now() - at);
    if left <= 0.0 {
        app.ctl.info = None;
        return;
    }
    let text = match (app.cs.long_param_name, app.cs.long_param_value && !value.is_empty()) {
        (true, true) => format!("{name}  {value}"),
        (true, false) => name,
        (false, true) => value,
        _ => return,
    };
    egui::Area::new(egui::Id::unique("cs_info_tag")).order(egui::Order::Tooltip).anchor(egui::Align2::CENTER_TOP, [0.0, 60.0]).interactable(false).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.label(text);
        });
    });
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.min(0.2)));
}

fn bypassed(app: &SonoraApp, ctx: &egui::Context) -> bool {
    app.cs.bypass_all || (app.cs.bypass_in_background && ctx.input(|i| i.viewport().focused) == Some(false))
}

/// Parametro toccato dall'utente (mixer, inspector, finestre dei plug-in).
fn detect_touched(app: &mut SonoraApp, ctx: &egui::Context, before: &engine::Project) {
    let user = ctx.input(|i| i.pointer.any_down() || i.events.iter().any(|e| matches!(e, egui::Event::Key { .. })));
    for (uid, id) in app.plugins.touched() {
        for t in &app.project.tracks {
            if let Some(slot) = crate::automation::track_plugins(t).iter().position(|(u, _)| *u == uid) {
                if let Some(k) = app.plugins.params(uid).iter().position(|p| p.id == id) {
                    app.ctl.last_touched = Some(Target { track: t.id, param: StripParam::Plugin(slot as u8, k as u16) });
                }
            }
        }
    }
    if !user {
        return;
    }
    for t in &app.project.tracks {
        let Some(old) = before.track(t.id) else { continue };
        let p = if old.solo != t.solo {
            Some(StripParam::Solo)
        } else if old.rec_armed != t.rec_armed {
            Some(StripParam::RecArm)
        } else if old.auto_mode != t.auto_mode {
            Some(StripParam::AutoMode)
        } else {
            crate::automation::changed_params(old, t).first().and_then(|ap| match *ap {
                AutoParam::Volume => Some(StripParam::Volume),
                AutoParam::Pan => Some(StripParam::Pan),
                AutoParam::Mute => Some(StripParam::Mute),
                AutoParam::Send(b) => t.sends.iter().position(|s| s.bus == b).map(|k| StripParam::Send(k as u8)),
                AutoParam::Builtin(k) => Some(StripParam::Builtin(k)),
                AutoParam::Fx(k) => Some(StripParam::Fx(k)),
                _ => None,
            })
        };
        if let Some(param) = p {
            app.ctl.last_touched = Some(Target { track: t.id, param });
        }
    }
}

/// Aggiorna le regole della presa (porte delle superfici, messaggi assegnati, apprendimento).
fn configure_tap(app: &mut SonoraApp, ctx: &egui::Context) {
    let by = bypassed(app, ctx);
    let ports: Vec<u8> = app.cs.setup.devices.iter().filter(|d| d.protocol.mcu_id().is_some() || d.protocol.daw_kind().is_some() || matches!(d.protocol, Protocol::Hui | Protocol::Grid)).filter_map(|d| in_index(app, &d.in_port)).collect();
    let mut sigs = Vec::new();
    for a in app.cs.assign.items.iter().chain(app.project.ctl_pinned.iter()) {
        if let Some((s, d)) = a.signature() {
            let p = if a.input.is_empty() { None } else { in_index(app, &a.input) };
            if a.input.is_empty() || p.is_some() {
                sigs.push((p, s, d));
            }
        }
    }
    let monitor = app.ctl.assign_open || app.ctl.scan.is_some() || app.ctl.key_learn.is_some();
    let learning = app.ctl.learning || app.ctl.key_learn.is_some();
    let ignore = app.cs.ignore_notes_learning && app.ctl.key_learn.is_none();
    if let Ok(mut t) = app.midi.cs_tap.lock() {
        t.ports = ports;
        t.sigs = sigs;
        t.learning = learning && !by;
        t.ignore_notes = ignore;
        t.monitor = monitor;
        t.bypass = by;
    }
}

/// Controller USB MIDI: la prima volta si chiede se usarlo come superficie (Assegna automaticamente / No);
/// la casella Auto delle Impostazioni crea o toglie la zona dello script.
fn auto_controllers(app: &mut SonoraApp) {
    if app.ctl.auto_ask.is_none() {
        let used: Vec<String> = app.cs.setup.devices.iter().map(|d| d.in_port.clone()).collect();
        if let Some(p) = app.midi.port_names.iter().find(|p| !used.contains(p) && !app.cs.controllers.iter().any(|c| c.model == **p)).cloned() {
            // Porte DAW dei controller supportati: si installano direttamente (come in Logic).
            match Protocol::from_port_name(&p) {
                Some(proto) if scan_by_name(app, &[proto]) > 0 => {}
                _ => app.ctl.auto_ask = Some(p),
            }
        }
    }
    let mut changed = false;
    for c in app.cs.controllers.clone() {
        let online = app.midi.port_names.contains(&c.model);
        let has = app.cs.setup.devices.iter().any(|d| d.protocol == Protocol::Generic && d.in_port == c.model);
        if c.auto && !has {
            let d = Device { protocol: Protocol::Generic, model: c.model.clone(), in_port: c.model.clone(), out_port: matching_out(app, &c.model), ..Default::default() };
            install_script(app, &d);
            app.cs.setup.add(d);
            changed = true;
        } else if !c.auto && has {
            app.cs.setup.devices.retain(|d| !(d.protocol == Protocol::Generic && d.in_port == c.model));
            app.cs.setup.compact();
            app.cs.assign.zones.retain(|z| z.name != c.model);
            app.cs.assign.items.retain(|a| a.zone != c.model);
            changed = true;
        }
        if let Some(x) = app.cs.controllers.iter_mut().find(|x| x.model == c.model) {
            if x.online != online {
                x.online = online;
            }
        }
    }
    if changed {
        app.cs.save();
    }
}

// =====================================================================================
// Messaggi in arrivo
// =====================================================================================

fn handle(app: &mut SonoraApp, ctx: &egui::Context, port: &str, b: &[u8]) {
    app.ctl.last_msg = Some((port.to_string(), b.to_vec()));
    // Comandi da tastiera ▸ Apprendi nuova assegnazione.
    if let Some(a) = app.ctl.key_learn {
        if b[0] < 0xF0 {
            let down = b.len() < 3 || b[2] > 0;
            let msg: Vec<Tok> = if down { cs::learn_pattern(b).unwrap_or_default() } else { b.iter().map(|x| Tok::B(*x)).collect() };
            let mut x = Assignment { control: tx("Appreso", "Learned").into(), input: port.into(), msg, class: Class::KeyCommand { command: format!("{a:?}") }, vmode: ValueMode::Direct, ..Default::default() };
            if let Some(d) = app.cs.setup.devices.iter().find(|d| d.in_port == port) {
                x.control = control_name(d.protocol, b);
            }
            app.cs.assign.items.push(x);
            app.cs.save();
            app.ctl.key_learn = None;
            app.status = engine::tf!("Assegnato a «{}»", "Assigned to “{}”", a.label());
            return;
        }
    }
    // Scansione: risposte dei dispositivi.
    if scan_reply(app, port, b) {
        return;
    }
    if app.ctl.learning && b[0] < 0xF0 && learn(app, port, b) {
        return;
    }
    // Link: si seleziona l'assegnazione del messaggio ricevuto.
    let hits = active_hits(app, port, b);
    if app.ctl.link {
        if let Some(k) = hits.first() {
            app.ctl.sel = vec![*k];
        }
    }
    if !hits.is_empty() && !bypassed(app, ctx) {
        for k in hits {
            run_assignment(app, ctx, k, b, None);
        }
        return;
    }
    if bypassed(app, ctx) {
        return;
    }
    let Some(dev) = app.cs.setup.devices.iter().find(|d| d.in_port == port).cloned() else { return };
    match dev.protocol {
        Protocol::Hui => {
            let ev = app.ctl.rt.entry(dev.id).or_default().hui.decode(b);
            for e in ev {
                hui_event(app, ctx, &dev, e);
            }
        }
        Protocol::Grid => {
            if let Some(e) = cs::grid::decode(b) {
                grid_event(app, &dev, e);
            }
        }
        p if p.daw_kind().is_some() => {
            for c in cs_daw::decode(p.daw_kind().unwrap_or(cs_daw::Kind::Kontrol), b) {
                daw_event(app, ctx, &dev, c);
            }
        }
        p if p.mcu_id().is_some() => {
            if let Some(e) = mcu::decode(b, p.mcu_id().unwrap_or(mcu::ID_MAIN)) {
                mcu_event(app, ctx, &dev, e);
            }
        }
        _ => {}
    }
}

fn control_name(p: Protocol, b: &[u8]) -> String {
    match (p, b.first().map(|s| s & 0xF0)) {
        (Protocol::Hui, _) => tx("Appreso", "Learned").into(),
        (_, Some(0x90)) if p.mcu_id().is_some() => mcu::control_name(b[1]),
        (_, Some(0xE0)) if p.mcu_id().is_some() => format!("Fader {}", (b[0] & 0x0F) + 1),
        (_, Some(0xB0)) if p.mcu_id().is_some() && (0x10..0x18).contains(&b[1]) => format!("V-Pot {}", b[1] - 0x0F),
        _ => tx("Appreso", "Learned").into(),
    }
}

/// Numero di assegnazioni globali (le fisse alla traccia seguono nella lista unita).
fn n_global(app: &SonoraApp) -> usize {
    app.cs.assign.items.len()
}
fn item(app: &SonoraApp, k: usize) -> Option<&Assignment> {
    let n = n_global(app);
    if k < n { app.cs.assign.items.get(k) } else { app.project.ctl_pinned.get(k - n) }
}
fn item_mut(app: &mut SonoraApp, k: usize) -> Option<&mut Assignment> {
    let n = n_global(app);
    if k < n { app.cs.assign.items.get_mut(k) } else { app.project.ctl_pinned.get_mut(k - n) }
}
fn remove_items(app: &mut SonoraApp, mut ks: Vec<usize>) {
    ks.sort();
    ks.dedup();
    let n = n_global(app);
    for k in ks.into_iter().rev() {
        if k < n {
            app.cs.assign.items.remove(k);
        } else if k - n < app.project.ctl_pinned.len() {
            app.project.ctl_pinned.remove(k - n);
        }
    }
    app.ctl.sel.clear();
    app.ctl.learn_cur = None;
    app.ctl.learn_prev = None;
    app.cs.save();
}

fn active_hits(app: &SonoraApp, port: &str, b: &[u8]) -> Vec<usize> {
    let mut v = app.cs.assign.active_indices(port, b);
    let n = n_global(app);
    for (k, a) in app.project.ctl_pinned.iter().enumerate() {
        if (a.input.is_empty() || a.input == port) && cs::match_msg(&a.msg, b).is_some() {
            v.push(n + k);
        }
    }
    v
}

/// Apprendimento: un messaggio di un controller. true = consumato.
fn learn(app: &mut SonoraApp, port: &str, b: &[u8]) -> bool {
    let Some(pat) = cs::learn_pattern(b) else { return false };
    let value = *b.last().unwrap_or(&0);
    // Vista esperto: il messaggio va nell'assegnazione selezionata.
    if app.ctl.expert {
        let Some(k) = app.ctl.sel.first().copied() else { return true };
        let ctl = app.cs.setup.devices.iter().find(|d| d.in_port == port).map(|d| control_name(d.protocol, b));
        if let Some(a) = item_mut(app, k) {
            if a.msg != pat {
                a.msg = pat;
                a.input = port.into();
                if let Some(c) = ctl {
                    a.control = c;
                }
            }
        }
        app.cs.save();
        return true;
    }
    // Stesso controllo mosso di nuovo: si raccolgono i valori (riconoscimento degli encoder).
    if let Some(k) = app.ctl.learn_cur {
        if item(app, k).is_some_and(|a| a.msg == pat && a.input == port) {
            app.ctl.learn_values.push(value);
            let vals = app.ctl.learn_values.clone();
            if let (Some((m, f)), Some(a)) = (cs::guess_encoder(&vals), item_mut(app, k)) {
                a.vmode = m;
                a.format = f;
            }
            return true;
        }
    }
    let Some(tgt) = app.ctl.last_touched else {
        app.status = tx("Seleziona prima un parametro nel mixer o in un plug-in", "Select a parameter in the Mixer or a plug-in first").into();
        return true;
    };
    let pinned = app.cs.new_pinned;
    let strip = if pinned { StripSel::Pinned(tgt.track) } else { StripSel::Selected };
    let mut a = Assignment { input: port.into(), msg: pat, class: Class::ChannelStrip { strip, number: 0, param: tgt.param }, ..Default::default() };
    if let Some(d) = app.cs.setup.devices.iter().find(|d| d.in_port == port) {
        a.control = control_name(d.protocol, b);
    }
    a.label = param_label(app, tgt.track, tgt.param);
    if tgt.param.is_switch() {
        a.vmode = ValueMode::Toggle;
    }
    // Parametri senza traccia selezionata: si indirizza la striscia per indice.
    if !pinned && app.selected_track != Some(tgt.track) {
        if let Some(ix) = app.project.tracks.iter().filter(|t| !t.folder && t.channel_of.is_none()).position(|t| t.id == tgt.track) {
            a.class = Class::ChannelStrip { strip: StripSel::Index, number: ix as u32, param: tgt.param };
        }
    }
    // Riassegnazione di un controllo attivo / in una modalità inattiva.
    let conflicts = app.cs.assign.active_conflicts(&a);
    if let Some((z, m)) = app.cs.assign.inactive_zone_for(&a) {
        a.zone = z;
        a.mode = m;
    }
    let k = if pinned {
        app.project.ctl_pinned.push(a);
        n_global(app) + app.project.ctl_pinned.len() - 1
    } else {
        app.cs.assign.items.push(a);
        app.cs.assign.items.len() - 1
    };
    if !conflicts.is_empty() && !pinned {
        app.ctl.conflict = Some((k, conflicts));
    }
    app.ctl.learn_values = vec![value];
    // Serie: la prima e l'ultima di una serie propongono di riempire gli intermedi.
    if let (Some(p), true) = (app.ctl.learn_cur, k < n_global(app)) {
        if let (Some(fa), Some(la)) = (item(app, p), item(app, k)) {
            if cs::fill_series(fa, la).is_some_and(|v| !v.is_empty()) {
                app.ctl.fill_ask = Some((p, k));
            }
        }
    }
    app.ctl.learn_prev = app.ctl.learn_cur;
    app.ctl.learn_cur = Some(k);
    app.ctl.sel = vec![k];
    app.cs.save();
    true
}

/// Esegue un'assegnazione (messaggio MIDI `b`, oppure valore OSC/game controller `val`).
fn run_assignment(app: &mut SonoraApp, ctx: &egui::Context, k: usize, b: &[u8], val: Option<(f32, f32, f32)>) {
    let Some(a) = item(app, k).cloned() else { return };
    // (valore, min d'ingresso, max d'ingresso)
    let (inc, imin, imax, bits) = match val {
        Some((v, lo, hi)) => (v, lo, hi, 7),
        None => {
            let Some((v, bits)) = a.incoming(b) else { return };
            let (lo, hi) = a.in_range(bits);
            (v, lo, hi, bits)
        }
    };
    let pressed = bits == 0 || inc > imin;
    let g = app.cs.setup.group(0);
    let res = if a.global_res { app.cs.relative_resolution } else { a.resolution }.max(1);
    match a.class.clone() {
        Class::KeyCommand { command } => {
            let Some(act) = Action::from_name(&command) else { return };
            if pressed || bits == 0 {
                app.run_action(ctx, act);
                if a.key_repeat && bits > 0 {
                    app.ctl.held.retain(|(x, _)| *x != k);
                    app.ctl.held.push((k, now() + 0.5));
                }
            } else {
                app.ctl.held.retain(|(x, _)| *x != k);
            }
        }
        Class::Key { key } => {
            if !pressed {
                app.ctl.held.retain(|(x, _)| *x != k);
                return;
            }
            let found = app.keys.map.iter().find(|(_, b)| b.as_ref().is_some_and(|b| b.key.eq_ignore_ascii_case(&key) && !b.ctrl && !b.alt && !b.shift)).map(|(a, _)| *a);
            if let Some(act) = found {
                app.run_action(ctx, act);
                if a.key_repeat {
                    app.ctl.held.push((k, now() + 0.5));
                }
            }
        }
        Class::ModeChange { mode, how } => {
            if !pressed && how != ModeHow::Relative {
                return;
            }
            let delta = if how == ModeHow::Relative { (inc * a.multiply).round() as i32 } else { 1 };
            if let Some(m) = app.cs.assign.change_mode(&a.zone, &mode, how, delta) {
                app.status = engine::tf!("Modalità: {}", "Mode: {}", m);
                app.cs.save();
            }
        }
        Class::ChannelStrip { strip, number, param } => {
            let Some(tid) = resolve(app, strip, number, &g) else {
                if strip == StripSel::Master && param == StripParam::Volume {
                    let cur = master_frac(app);
                    let f = cs::apply_value(a.vmode, inc, imin, imax, a.multiply, cur, a.min, a.max, 1.0 / res as f32);
                    app.project.master_volume_db = (f.sqrt() * 66.0 - 60.0).clamp(-60.0, 6.0);
                }
                return;
            };
            if a.vmode != ValueMode::Relative && a.vmode != ValueMode::Scaled && !pressed && bits > 0 && a.vmode != ValueMode::Direct {
                return;
            }
            let cur = get_frac(app, tid, param).map(|x| x.0).unwrap_or(0.0);
            let new = if a.vmode == ValueMode::Relative {
                let def = default_frac(app, tid, param);
                let d = (inc * a.multiply).round() as i32;
                cs::relative_change(g.relative, d, cur, def, res).clamp(a.min.min(a.max), a.max.max(a.min))
            } else if param.is_switch() && matches!(a.vmode, ValueMode::Direct) {
                (inc * a.multiply).clamp(0.0, 1.0)
            } else if param == StripParam::AutoMode && a.vmode != ValueMode::Scaled {
                // Modo automazione: valori 0–4 (Diretto con Moltiplica 4 = Write).
                cs::apply_value(a.vmode, inc, imin, imax, a.multiply, (cur * 4.0).round(), 0.0, 4.0, 1.0) / 4.0
            } else {
                cs::apply_value(a.vmode, inc, imin, imax, a.multiply, cur, a.min, a.max, 1.0 / res as f32)
            };
            // Modalità Ripresa: un controllo assoluto agisce solo dopo aver raggiunto il valore attuale.
            let absolute = a.vmode != ValueMode::Relative && !param.is_switch() && param != StripParam::AutoMode;
            if absolute && app.cs.pickup_mode {
                let st = app.ctl.pickup.entry(k).or_insert((new, None));
                let caught = st.1.is_some_and(|v| (v - cur).abs() < 0.01);
                let crossed = (st.0 - cur) * (new - cur) <= 0.0 || (new - cur).abs() < 0.02;
                st.0 = new;
                if !caught && !crossed {
                    return;
                }
            }
            set_frac(app, tid, param, new);
            if absolute && app.cs.pickup_mode {
                let v = get_frac(app, tid, param).map(|x| x.0);
                if let Some(st) = app.ctl.pickup.get_mut(&k) {
                    st.1 = v;
                }
            }
        }
        Class::CsGroup { param, bank } => {
            let gi = 0;
            let cur = app.cs.setup.group(gi).get(param);
            let (lo, hi) = param.range();
            let is_bank = matches!(param, GroupParam::FaderBankTracks | GroupParam::FaderBankAll | GroupParam::FaderBankCurrentView | GroupParam::FaderBankFor(_) | GroupParam::PluginPage | GroupParam::InstrumentPage | GroupParam::EqPage | GroupParam::SendPage | GroupParam::GroupPage);
            let mult = if is_bank {
                match bank {
                    cs::BankType::ByOne => 1.0,
                    cs::BankType::ByBank => 8.0,
                    cs::BankType::GroupSetting => {
                        if g.page_shift_param { 1.0 } else { 8.0 }
                    }
                }
            } else {
                1.0
            };
            if !pressed && a.vmode != ValueMode::Relative {
                return;
            }
            let v = cs::apply_value(a.vmode, inc, imin, imax, a.multiply * mult, cur as f32, lo as f32, hi as f32, 1.0);
            app.cs.setup.group_mut(gi).set(param, v.round() as i32);
            app.cs.save();
        }
        Class::Global { param, marker } => {
            let delta = if a.vmode == ValueMode::Relative { (inc * a.multiply).round() as i32 } else if pressed { a.multiply.round() as i32 } else { 0 };
            global(app, ctx, param, marker, delta, pressed, inc, imin, imax);
        }
        Class::AutomationGroup { group, param } => {
            if !pressed {
                return;
            }
            let gid = if group == 0 { (g.mix_group.max(1) - 1) as u8 } else { group - 1 };
            if let Some(gr) = app.project.groups.iter_mut().find(|x| x.id == gid) {
                match param {
                    1 => gr.volume = !gr.volume,
                    2 => gr.pan = !gr.pan,
                    _ => gr.enabled = !gr.enabled,
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn global(app: &mut SonoraApp, ctx: &egui::Context, p: GlobalParam, marker: u32, delta: i32, pressed: bool, inc: f32, imin: f32, imax: f32) {
    let beat = PPQ as i64;
    let pos = app.position().max(0.0) as i64;
    let step = |d: i32| d as i64 * beat;
    match p {
        GlobalParam::Playhead | GlobalParam::PlayheadBeats | GlobalParam::PlayheadTimecode | GlobalParam::PlayheadScrub | GlobalParam::ShuttleSpeed => {
            if delta != 0 {
                app.seek((pos + step(delta)).max(0) as u64);
            }
        }
        GlobalParam::MoveLocators => {
            let d = step(delta);
            app.project.loop_start = (app.project.loop_start as i64 + d).max(0) as u64;
            app.project.loop_end = (app.project.loop_end as i64 + d).max(0) as u64;
        }
        GlobalParam::LeftLocator => app.project.loop_start = (app.project.loop_start as i64 + step(delta)).clamp(0, app.project.loop_end as i64) as u64,
        GlobalParam::RightLocator => app.project.loop_end = (app.project.loop_end as i64 + step(delta)).max(app.project.loop_start as i64) as u64,
        GlobalParam::MovePunch => {
            let d = step(delta);
            app.project.punch_start = (app.project.punch_start as i64 + d).max(0) as u64;
            app.project.punch_end = (app.project.punch_end as i64 + d).max(0) as u64;
        }
        GlobalParam::PunchIn => app.project.punch_start = (app.project.punch_start as i64 + step(delta)).clamp(0, app.project.punch_end as i64) as u64,
        GlobalParam::PunchOut => app.project.punch_end = (app.project.punch_end as i64 + step(delta)).max(app.project.punch_start as i64) as u64,
        GlobalParam::MarkerPosition | GlobalParam::MarkerLength => {
            let p0 = pos as u64;
            if let Some(m) = app.project.markers.iter_mut().filter(|m| m.tick <= p0).max_by_key(|m| m.tick) {
                if p == GlobalParam::MarkerPosition {
                    m.tick = (m.tick as i64 + step(delta)).max(0) as u64;
                } else {
                    m.length = (m.length as i64 + step(delta)).max(0) as u64;
                }
            }
        }
        GlobalParam::NudgeSelected => {
            if delta > 0 {
                app.run_action(ctx, Action::NudgeRight);
            } else if delta < 0 {
                app.run_action(ctx, Action::NudgeLeft);
            }
        }
        GlobalParam::NudgeValue => {
            const N: [Action; 6] = [Action::NudgeTick, Action::NudgeDivision, Action::NudgeBeat, Action::NudgeBar, Action::NudgeFrame, Action::NudgeHalfFrame];
            if pressed {
                app.run_action(ctx, N[(inc.max(0.0) as usize).min(5)]);
            }
        }
        GlobalParam::AutomationAll => {
            if pressed {
                let k = (inc * 1.0).round().clamp(0.0, 4.0) as usize;
                for t in app.project.tracks.iter_mut() {
                    t.auto_mode = AutoMode::ALL[k];
                }
            }
        }
        GlobalParam::Cycle if pressed => app.run_action(ctx, Action::Cycle),
        GlobalParam::Autopunch if pressed => app.run_action(ctx, Action::Punch),
        GlobalParam::GoToMarker if pressed => {
            let mut m: Vec<u64> = app.project.markers.iter().map(|m| m.tick).collect();
            m.sort();
            if let Some(t) = m.get(marker.max(1) as usize - 1) {
                app.seek(*t);
            }
        }
        GlobalParam::GroupClutch => {
            if pressed && app.ctl.clutch.is_none() {
                app.ctl.clutch = Some(app.project.groups.iter().map(|g| (g.id, g.enabled)).collect());
                for g in app.project.groups.iter_mut() {
                    g.enabled = false;
                }
            } else if !pressed {
                if let Some(v) = app.ctl.clutch.take() {
                    for (id, on) in v {
                        if let Some(g) = app.project.groups.iter_mut().find(|g| g.id == id) {
                            g.enabled = on;
                        }
                    }
                }
            }
        }
        GlobalParam::HorizontalZoom | GlobalParam::WaveformZoom | GlobalParam::VerticalZoom => {
            if delta > 0 {
                app.run_action(ctx, Action::ZoomIn);
            } else if delta < 0 {
                app.run_action(ctx, Action::ZoomOut);
            }
        }
        GlobalParam::Division => {
            const D: [u32; 6] = [4, 8, 16, 32, 64, 128];
            let k = D.iter().position(|d| *d == app.project.division).unwrap_or(2) as i32;
            app.project.division = D[(k + delta.signum()).clamp(0, 5) as usize];
        }
        GlobalParam::QuantizeValue if pressed => app.run_action(ctx, Action::Quantize),
        GlobalParam::ScrubStatus => {
            let _ = (inc, imin, imax);
        }
        // Solo feedback, avvisi dei plug-in, Fittizio (con Esclusivo) e Active Sense: nessuna azione.
        _ => {}
    }
}

fn key_repeat(app: &mut SonoraApp, ctx: &egui::Context) {
    let t = now();
    let due: Vec<usize> = app.ctl.held.iter().filter(|(_, at)| *at <= t).map(|(k, _)| *k).collect();
    for k in due {
        if let Some(a) = item(app, k).cloned() {
            match &a.class {
                Class::KeyCommand { command } => {
                    if let Some(act) = Action::from_name(command) {
                        app.run_action(ctx, act);
                    }
                }
                Class::Key { .. } => {}
                _ => {}
            }
        }
        for h in app.ctl.held.iter_mut().filter(|h| h.0 == k) {
            h.1 = t + 0.05;
        }
    }
}

// ---- Mackie Control

fn group_of(app: &SonoraApp, d: &Device) -> usize {
    app.cs.setup.group_of(d.id)
}

/// Traccia della striscia `ch` del dispositivo.
fn strip_track(app: &SonoraApp, d: &Device, ch: u8) -> Option<u64> {
    let g = app.cs.setup.group(group_of(app, d));
    strips(app, &g).get((g.current_bank().max(0) as u32 + d.fader_bank_offset + ch as u32) as usize).copied()
}

/// Parametro dei V-Pot per la striscia `ch` (traccia, parametro).
fn vpot_target(app: &SonoraApp, d: &Device, ch: u8) -> Option<(u64, StripParam)> {
    let g = app.cs.setup.group(group_of(app, d));
    // Split: i primi «n. parametri superiori» encoder sono la parte superiore, gli altri l'inferiore,
    // ognuna con la sua pagina, il suo slot insert e la sua traccia.
    let (pl_page, in_page, ins_slot, ins_midi, strip_tr, kk) = g.split_part(d.fader_bank_offset + ch as u32);
    let split_lower = g.split_upper > 0 && d.fader_bank_offset + ch as u32 >= g.split_upper as u32;
    let all: Vec<u64> = app.project.tracks.iter().filter(|t| !t.folder && t.channel_of.is_none()).map(|t| t.id).collect();
    let sel = if split_lower || g.track_lock {
        all.get(strip_tr.max(0) as usize).copied().or(app.ctl.locked_track).or(app.selected_track)
    } else {
        app.selected_track
    };
    let page = |p: i32| (p.max(0) as u32 + kk) as u16;
    match g.vpot_mode {
        VPotMode::Pan => Some((strip_track(app, d, ch)?, StripParam::Pan)),
        VPotMode::Send => {
            let k = (g.send_slot.max(1) - 1) as u8;
            let p = match g.send_param {
                0 => StripParam::SendBus(k),
                2 => StripParam::SendPre(k),
                3 => StripParam::SendMute(k),
                _ => StripParam::Send(k),
            };
            Some((strip_track(app, d, ch)?, p))
        }
        VPotMode::Track => {
            let p = match g.strip_param {
                cs::StripParamSel::Volume => StripParam::Volume,
                cs::StripParamSel::Automation => StripParam::AutoMode,
                _ => StripParam::Pan,
            };
            Some((strip_track(app, d, ch)?, p))
        }
        VPotMode::Plugin => {
            let t = app.project.track(sel?)?;
            let has_inst = matches!(t.instrument, Instrument::Plugin(_));
            // Tipo di insert MIDI = plug-in dello strumento; Audio = effetto nello slot.
            let slot = if ins_midi { 0 } else if has_inst { ins_slot.max(1) as u8 } else { (ins_slot.max(1) - 1) as u8 };
            Some((t.id, StripParam::Plugin(slot, page(if ins_midi { in_page } else { pl_page }))))
        }
        VPotMode::Eq => {
            if g.eq_strip_view {
                // Vista EQ della striscia: 8 bande × 4 parametri della traccia, a pagine.
                let idx = (g.eq_page.max(0) as u32 + kk) as usize;
                (idx < 8 * engine::chaneq::PARAMS).then_some(())?;
                Some((sel?, StripParam::Eq((idx / engine::chaneq::PARAMS) as u8, (idx % engine::chaneq::PARAMS) as u8)))
            } else {
                // Vista EQ multicanale: la banda e il parametro scelti, su tutte le strisce.
                Some((strip_track(app, d, ch)?, StripParam::Eq((g.eq_band.clamp(1, 8) - 1) as u8, g.eq_param.min(3))))
            }
        }
        VPotMode::Instrument => {
            let t = app.project.track(sel?)?;
            if let Instrument::Plugin(_) = t.instrument {
                Some((t.id, StripParam::Plugin(0, page(in_page))))
            } else {
                Some((t.id, StripParam::Builtin(page(in_page) as u8)))
            }
        }
    }
}

/// Fader della striscia: volume, o il parametro del V-Pot con Flip.
fn fader_target(app: &SonoraApp, d: &Device, ch: u8) -> Option<(u64, StripParam)> {
    let g = app.cs.setup.group(group_of(app, d));
    match g.flip {
        cs::Flip::Off => Some((strip_track(app, d, ch)?, StripParam::Volume)),
        cs::Flip::Swap | cs::Flip::Duplicate => vpot_target(app, d, ch),
        cs::Flip::Mute => None,
    }
}

fn select_track(app: &mut SonoraApp, tid: u64) {
    app.selected_track = Some(tid);
    // «Mostra informazioni quando selezioni le tracce».
    if app.cs.info_select_track && app.cs.long_param_name {
        let name = app.project.track(tid).map(|t| t.name.clone()).unwrap_or_default();
        app.ctl.info = Some(((tid, StripParam::Select), now(), name, String::new()));
    }
}

fn mcu_event(app: &mut SonoraApp, ctx: &egui::Context, d: &Device, e: mcu::In) {
    let gi = group_of(app, d);
    let res = app.cs.relative_resolution.max(1);
    match e {
        mcu::In::Query { serial, challenge } => {
            let id = d.protocol.mcu_id().unwrap_or(mcu::ID_MAIN);
            send(app, &d.out_port, mcu::reply(id, &serial, &challenge));
            set_serial(app, d.id, &serial);
        }
        mcu::In::Confirmed { serial } => {
            set_serial(app, d.id, &serial);
            app.ctl.rt.entry(d.id).or_default().online = true;
        }
        mcu::In::Version(v) => {
            if let Some(x) = app.cs.setup.devices.iter_mut().find(|x| x.id == d.id) {
                x.version = v;
            }
            app.ctl.rt.entry(d.id).or_default().online = true;
        }
        mcu::In::Error => app.status = engine::tf!("{}: errore di collegamento", "{}: connection error", d.model),
        mcu::In::Fader { ch, value } => {
            let f = value as f32 / 16383.0;
            if ch == 8 {
                app.project.master_volume_db = (f.sqrt() * 66.0 - 60.0).clamp(-60.0, 6.0);
            } else if let Some((tid, p)) = fader_target(app, d, ch) {
                set_frac(app, tid, p, f);
            }
        }
        mcu::In::VPot { ch, delta } => {
            let g = app.cs.setup.group(gi);
            if g.flip == cs::Flip::Swap {
                // Con Swap gli encoder controllano il volume.
                if let Some(tid) = strip_track(app, d, ch) {
                    let cur = get_frac(app, tid, StripParam::Volume).map(|x| x.0).unwrap_or(0.0);
                    set_frac(app, tid, StripParam::Volume, cs::relative_change(g.relative, delta, cur, default_frac(app, tid, StripParam::Volume), res));
                }
            } else if let Some((tid, p)) = vpot_target(app, d, ch) {
                let cur = get_frac(app, tid, p).map(|x| x.0).unwrap_or(0.0);
                let new = if p == StripParam::AutoMode { (cur + delta.signum() as f32 * 0.25).clamp(0.0, 1.0) } else { cs::relative_change(g.relative, delta, cur, default_frac(app, tid, p), res) };
                set_frac(app, tid, p, new);
            }
        }
        mcu::In::Jog(delta) => {
            let rt = app.ctl.rt.entry(d.id).or_default();
            let scrub = rt.scrub;
            let div = (PPQ * 4 / app.project.division.max(1) as u64) as i64;
            let mut step = if scrub { div } else { PPQ as i64 };
            // La risoluzione della manopola dipende dallo zoom orizzontale (40 px/battito = passo base).
            if app.cs.jog_depends_on_zoom {
                step = ((step as f32 * 40.0 / app.px_per_beat.max(1.0)).round() as i64).max(1);
            }
            let pos = app.position().max(0.0) as i64;
            app.seek((pos + delta as i64 * step).max(0) as u64);
        }
        mcu::In::Button { note, down } => mcu_button(app, ctx, d, note, down),
    }
}

fn set_serial(app: &mut SonoraApp, id: u64, s: &[u8; 7]) {
    if let Some(x) = app.cs.setup.devices.iter_mut().find(|x| x.id == id) {
        x.serial = s.iter().map(|c| *c as char).collect();
    }
}

fn mcu_button(app: &mut SonoraApp, ctx: &egui::Context, d: &Device, note: u8, down: bool) {
    // Finestra di dialogo sull'LCD: Invio = pulsante predefinito, Annulla = Annulla, i pulsanti
    // sotto il display (V-Pot e Select) i pulsanti del dialogo, canale ←/→ scorre il testo.
    if let Some(m) = app.ctl.modal.clone() {
        if down {
            let pick = match note {
                mcu::ENTER => Some(m.default),
                mcu::CANCEL => m.cancel,
                0x18..=0x27 => Some((note % 8) as usize).filter(|k| *k < m.buttons.len()),
                mcu::CHANNEL_LEFT | mcu::CHANNEL_RIGHT => {
                    if let Some(x) = app.ctl.modal.as_mut() {
                        x.manual = true;
                        x.scroll = if note == mcu::CHANNEL_LEFT { x.scroll.saturating_sub(1) } else { (x.scroll + 1).min(x.text.chars().count().saturating_sub(1)) };
                    }
                    None
                }
                _ => None,
            };
            if let Some(k) = pick {
                app.ctl.modal_answer = Some((m.key, k));
            }
        }
        if !(mcu::FADER_TOUCH..=mcu::FADER_TOUCH + 8).contains(&note) {
            return;
        }
    }
    let gi = group_of(app, d);
    let ch = note % 8;
    {
        let rt = app.ctl.rt.entry(d.id).or_default();
        if (mcu::SHIFT..=mcu::CMD_ALT).contains(&note) {
            rt.mods[(note - mcu::SHIFT) as usize] = down;
            return;
        }
        if (mcu::FADER_TOUCH..=mcu::FADER_TOUCH + 8).contains(&note) {
            rt.touched[(note - mcu::FADER_TOUCH) as usize] = down;
            let ch = note - mcu::FADER_TOUCH;
            if let Some((tid, ap)) = fader_target(app, d, ch).filter(|_| ch < 8).and_then(|(t, p)| Some((t, auto_param(app, t, p)?))) {
                if down {
                    touch_param(app, tid, ap, f64::INFINITY);
                } else {
                    app.ctl.release(tid, ap, now());
                }
            }
            if down && app.cs.touch_selects_track && note < mcu::FADER_TOUCH + 8 {
                if let Some(tid) = strip_track(app, d, note - mcu::FADER_TOUCH) {
                    select_track(app, tid);
                }
            }
            return;
        }
    }
    if !down {
        return;
    }
    let shift = app.ctl.rt.get(&d.id).is_some_and(|r| r.mods[0]);
    let option = app.ctl.rt.get(&d.id).is_some_and(|r| r.mods[1]);
    let toggle = |app: &mut SonoraApp, p: StripParam| {
        if let Some(tid) = strip_track(app, d, ch) {
            // Opzione: stesso stato su tutte le tracce.
            let cur = get_frac(app, tid, p).map(|x| x.0).unwrap_or(0.0);
            let new = if cur > 0.5 { 0.0 } else { 1.0 };
            if option {
                let ids: Vec<u64> = app.project.tracks.iter().map(|t| t.id).collect();
                for id in ids {
                    set_frac(app, id, p, new);
                }
            } else {
                set_frac(app, tid, p, new);
            }
        }
    };
    let g = app.cs.setup.group(gi);
    let n = strips(app, &g).len() as i32;
    let bank = |app: &mut SonoraApp, delta: i32| {
        let gm = app.cs.setup.group_mut(gi);
        let v = (gm.current_bank() + delta).clamp(0, (n - 1).max(0));
        gm.set_current_bank(v);
    };
    let auto = |app: &mut SonoraApp, m: AutoMode| {
        if let Some(t) = app.selected_track.and_then(|id| app.project.track_mut(id)) {
            t.auto_mode = if t.auto_mode == m && m == AutoMode::Read { AutoMode::Off } else { m };
        }
    };
    match note {
        0x00..=0x07 => toggle(app, StripParam::RecArm),
        0x08..=0x0F => toggle(app, StripParam::Solo),
        0x10..=0x17 => toggle(app, StripParam::Mute),
        0x18..=0x1F => {
            if let Some(tid) = strip_track(app, d, ch) {
                select_track(app, tid);
            }
        }
        0x20..=0x27 => {
            // Pressione del V-Pot: valore predefinito.
            if let Some((tid, p)) = vpot_target(app, d, ch) {
                let def = default_frac(app, tid, p);
                set_frac(app, tid, p, def);
            }
        }
        mcu::ASSIGN_EQ if app.cs.setup.group(gi).vpot_mode == VPotMode::Eq => {
            // EQ di nuovo: tra vista multicanale e vista della striscia.
            let gm = app.cs.setup.group_mut(gi);
            gm.eq_strip_view = !gm.eq_strip_view;
            app.cs.save();
        }
        mcu::ASSIGN_TRACK..=mcu::ASSIGN_INSTRUMENT => {
            const M: [VPotMode; 6] = [VPotMode::Track, VPotMode::Send, VPotMode::Pan, VPotMode::Plugin, VPotMode::Eq, VPotMode::Instrument];
            app.cs.setup.group_mut(gi).vpot_mode = M[(note - mcu::ASSIGN_TRACK) as usize];
            app.cs.save();
        }
        mcu::BANK_LEFT => bank(app, -8),
        mcu::BANK_RIGHT => bank(app, 8),
        mcu::CHANNEL_LEFT => bank(app, -1),
        mcu::CHANNEL_RIGHT => bank(app, 1),
        mcu::FLIP => {
            let gm = app.cs.setup.group_mut(gi);
            gm.flip = if gm.flip == cs::Flip::Off { if shift { cs::Flip::Duplicate } else { cs::Flip::Swap } } else { cs::Flip::Off };
        }
        mcu::GLOBAL_VIEW => {
            let gm = app.cs.setup.group_mut(gi);
            gm.view = if gm.view == cs::StripView::All { cs::StripView::Arrange } else { cs::StripView::All };
        }
        mcu::NAME_VALUE => {
            let gm = app.cs.setup.group_mut(gi);
            gm.display_value = !gm.display_value;
        }
        mcu::SMPTE_BEATS => {
            let gm = app.cs.setup.group_mut(gi);
            gm.clock_smpte = !gm.clock_smpte;
        }
        0x36..=0x3C => app.run_action(ctx, Action::Screenset(note - 0x35)),
        0x3E..=0x45 => {
            // Vista Tutti filtrata per tipo di striscia.
            let gm = app.cs.setup.group_mut(gi);
            gm.view = cs::StripView::All;
            gm.all_filter = if note == 0x45 { 0xFF } else { 1 << (note - 0x3E) };
        }
        mcu::READ_OFF => auto(app, AutoMode::Read),
        mcu::WRITE => auto(app, AutoMode::Write),
        mcu::TOUCH => auto(app, AutoMode::Touch),
        mcu::LATCH => auto(app, AutoMode::Latch),
        mcu::TRIM => {
            if let Some(t) = app.selected_track.and_then(|id| app.project.track_mut(id)) {
                t.auto_trim = !t.auto_trim;
            }
        }
        mcu::GROUP => app.group_settings = app.selected_track.and_then(|t| app.project.track(t)).and_then(|t| t.group).or_else(|| app.project.groups.first().map(|g| g.id)),
        mcu::SAVE => app.run_action(ctx, Action::Save),
        mcu::UNDO => app.run_action(ctx, if shift { Action::Redo } else { Action::Undo }),
        mcu::MARKER => app.run_action(ctx, Action::AddMarker),
        mcu::NUDGE => app.run_action(ctx, Action::NudgeRight),
        mcu::CYCLE => app.run_action(ctx, Action::Cycle),
        mcu::DROP => app.run_action(ctx, Action::Punch),
        mcu::REPLACE => app.run_action(ctx, Action::ReplaceToggle),
        mcu::CLICK => app.run_action(ctx, Action::Metronome),
        mcu::SOLO_GLOBAL => {
            for t in app.project.tracks.iter_mut() {
                t.solo = false;
            }
        }
        mcu::REWIND => app.run_action(ctx, Action::PrevBar),
        mcu::FAST_FWD => app.run_action(ctx, Action::NextBar),
        mcu::STOP => app.stop(),
        mcu::PLAY => {
            if !app.playing() {
                app.toggle_play();
            }
        }
        mcu::RECORD => app.toggle_record(),
        mcu::UP | mcu::DOWN | mcu::LEFT | mcu::RIGHT => {
            let zoom = app.ctl.rt.get(&d.id).is_some_and(|r| r.zoom);
            if zoom {
                app.run_action(ctx, if matches!(note, mcu::UP | mcu::RIGHT) { Action::ZoomIn } else { Action::ZoomOut });
            } else if matches!(note, mcu::UP | mcu::DOWN) {
                let ids: Vec<u64> = app.project.tracks.iter().filter(|t| !t.folder && t.channel_of.is_none()).map(|t| t.id).collect();
                let k = app.selected_track.and_then(|s| ids.iter().position(|x| *x == s)).unwrap_or(0) as i32;
                let k = (k + if note == mcu::UP { -1 } else { 1 }).clamp(0, ids.len() as i32 - 1);
                if let Some(id) = ids.get(k as usize) {
                    select_track(app, *id);
                }
            } else {
                bank(app, if note == mcu::LEFT { -1 } else { 1 });
            }
        }
        mcu::ZOOM => {
            let rt = app.ctl.rt.entry(d.id).or_default();
            rt.zoom = !rt.zoom;
        }
        mcu::SCRUB => {
            let rt = app.ctl.rt.entry(d.id).or_default();
            rt.scrub = !rt.scrub;
        }
        _ => {}
    }
    app.cs.save();
}

// ---- HUI

fn hui_event(app: &mut SonoraApp, ctx: &egui::Context, d: &Device, e: hui::In) {
    match e {
        hui::In::Ping => {
            let rt = app.ctl.rt.entry(d.id).or_default();
            rt.online = true;
            rt.last_pong = now();
        }
        hui::In::Fader { ch, value } => {
            if let Some((tid, p)) = fader_target(app, d, ch) {
                set_frac(app, tid, p, value as f32 / 16383.0);
            }
        }
        hui::In::VPot { ch, delta } => mcu_event(app, ctx, d, mcu::In::VPot { ch, delta }),
        hui::In::Jog(delta) => mcu_event(app, ctx, d, mcu::In::Jog(delta)),
        hui::In::Switch { zone, port, down } => {
            let note = match (zone, port) {
                (0..=7, hui::P_TOUCH) => Some(mcu::FADER_TOUCH + zone),
                (0..=7, hui::P_SELECT) => Some(mcu::SELECT + zone),
                (0..=7, hui::P_MUTE) => Some(mcu::MUTE + zone),
                (0..=7, hui::P_SOLO) => Some(mcu::SOLO + zone),
                (0..=7, hui::P_REC) => Some(mcu::REC + zone),
                (0..=7, hui::P_VSEL) => Some(mcu::VPOT_PUSH + zone),
                (hui::Z_BANK, 0) => Some(mcu::CHANNEL_LEFT),
                (hui::Z_BANK, 1) => Some(mcu::BANK_LEFT),
                (hui::Z_BANK, 2) => Some(mcu::CHANNEL_RIGHT),
                (hui::Z_BANK, 3) => Some(mcu::BANK_RIGHT),
                (hui::Z_TRANSPORT, 1) => Some(mcu::REWIND),
                (hui::Z_TRANSPORT, 2) => Some(mcu::FAST_FWD),
                (hui::Z_TRANSPORT, 3) => Some(mcu::STOP),
                (hui::Z_TRANSPORT, 4) => Some(mcu::PLAY),
                (hui::Z_TRANSPORT, 5) => Some(mcu::RECORD),
                _ => None,
            };
            if let Some(n) = note {
                mcu_button(app, ctx, d, n, down);
            }
        }
    }
}

// ---- OSC e game controller

fn poll_osc(app: &mut SonoraApp, ctx: &egui::Context) {
    let devs: Vec<Device> = app.cs.setup.devices.iter().filter(|d| d.protocol == Protocol::Osc).cloned().collect();
    for d in devs {
        let rt = app.ctl.rt.entry(d.id).or_default();
        if rt.sock.is_none() || rt.sock_port != d.special.osc_in {
            rt.sock = std::net::UdpSocket::bind(("0.0.0.0", d.special.osc_in)).ok();
            if let Some(s) = &rt.sock {
                let _ = s.set_nonblocking(true);
            }
            rt.sock_port = d.special.osc_in;
        }
        let mut got = Vec::new();
        if let Some(s) = &rt.sock {
            let mut buf = [0u8; 2048];
            while let Ok((n, _)) = s.recv_from(&mut buf) {
                if let Some(m) = osc::decode(&buf[..n]) {
                    got.push(m);
                }
            }
        }
        if !got.is_empty() {
            rt.online = true;
        }
        for (addr, args) in got {
            let v = osc::number(&args).unwrap_or(1.0);
            // Apprendimento: il percorso va nell'assegnazione selezionata.
            if app.ctl.learning {
                if let Some(k) = app.ctl.sel.first().copied() {
                    if let Some(a) = item_mut(app, k) {
                        a.osc_value = addr.clone();
                        app.cs.save();
                    }
                }
                continue;
            }
            let ks: Vec<usize> = (0..n_global(app) + app.project.ctl_pinned.len()).filter(|k| item(app, *k).is_some_and(|a| a.osc_value == addr && app.cs.assign.in_active_mode(a))).collect();
            if ks.is_empty() {
                if let Some(c) = cs::oscmap::parse(&addr) {
                    osc_default(app, ctx, &d, c, v);
                }
            }
            for k in ks {
                run_assignment(app, ctx, k, &[], Some((v, 0.0, 1.0)));
            }
        }
    }
}

#[cfg(windows)]
fn game_buttons() -> u16 {
    use windows_sys::Win32::UI::Input::XboxController::{XINPUT_STATE, XInputGetState};
    let mut st: XINPUT_STATE = unsafe { std::mem::zeroed() };
    if unsafe { XInputGetState(0, &mut st) } == 0 { st.Gamepad.wButtons } else { 0 }
}
#[cfg(not(windows))]
fn game_buttons() -> u16 {
    0
}

fn poll_game(app: &mut SonoraApp, ctx: &egui::Context) {
    let has = (0..n_global(app) + app.project.ctl_pinned.len()).any(|k| item(app, k).is_some_and(|a| !a.game_button.is_empty())) || (app.ctl.learning && app.ctl.expert);
    if !has {
        return;
    }
    let now_b = game_buttons();
    let ch = cs::game_changes(app.ctl.game_prev, now_b);
    app.ctl.game_prev = now_b;
    for (name, down) in ch {
        if app.ctl.learning && app.ctl.expert && down {
            if let Some(k) = app.ctl.sel.first().copied() {
                if let Some(a) = item_mut(app, k) {
                    a.game_button = name.into();
                }
            }
            continue;
        }
        let ks: Vec<usize> = (0..n_global(app) + app.project.ctl_pinned.len()).filter(|k| item(app, *k).is_some_and(|a| a.game_button == name && app.cs.assign.in_active_mode(a))).collect();
        for k in ks {
            run_assignment(app, ctx, k, &[], Some((if down { 1.0 } else { 0.0 }, 0.0, 1.0)));
        }
    }
}

// =====================================================================================
// Scansione
// =====================================================================================

pub fn start_scan(app: &mut SonoraApp, protos: &[Protocol]) {
    let mut queue = Vec::new();
    for p in protos.iter().filter(|p| p.scannable()) {
        for k in 0..app.midi_out.port_names.len() {
            queue.push((*p, k));
        }
    }
    app.status = tx("Ricerca delle superfici di controllo…", "Scanning for control surfaces…").into();
    let found = scan_by_name(app, protos);
    app.ctl.scan = Some(Scan { queue, cur: None, found });
}

fn scan_step(app: &mut SonoraApp) {
    let Some(mut s) = app.ctl.scan.take() else { return };
    let t = now();
    if let Some((_, _, at)) = s.cur {
        if t - at < 0.4 {
            app.ctl.scan = Some(s);
            return;
        }
        s.cur = None;
    }
    if s.queue.is_empty() {
        app.status = engine::tf!("Ricerca terminata: {} superfici trovate", "Scan finished: {} surfaces found", s.found);
        return;
    }
    let (p, k) = s.queue.remove(0);
    let out = app.midi_out.port_names.get(k).cloned().unwrap_or_default();
    if let Some(id) = p.mcu_id() {
        send(app, &out, mcu::query(id));
    } else {
        send(app, &out, hui::ping());
    }
    s.cur = Some((p, k, t));
    app.ctl.scan = Some(s);
}

fn scan_reply(app: &mut SonoraApp, port: &str, b: &[u8]) -> bool {
    let Some((p, k, _)) = app.ctl.scan.as_ref().and_then(|s| s.cur) else { return false };
    let ok = match p.mcu_id() {
        Some(id) => matches!(mcu::decode(b, id), Some(mcu::In::Query { .. }) | Some(mcu::In::Confirmed { .. })),
        None => b == [0x90, 0x00, 0x7F],
    };
    if !ok {
        return false;
    }
    let out = app.midi_out.port_names.get(k).cloned().unwrap_or_default();
    if !app.cs.setup.devices.iter().any(|d| d.in_port == port && d.out_port == out) {
        let d = Device { protocol: p, in_port: port.into(), out_port: out, ..Default::default() };
        let id = app.cs.setup.add(d);
        if let Some(d) = app.cs.setup.devices.iter().find(|d| d.id == id).cloned() {
            app.ctl.sel_device = Some(id);
            if let Some(mid) = p.mcu_id() {
                if let Some(mcu::In::Query { serial, challenge }) = mcu::decode(b, mid) {
                    send(app, &d.out_port, mcu::reply(mid, &serial, &challenge));
                    set_serial(app, id, &serial);
                }
            }
            init_device(app, &d);
        }
        if let Some(s) = app.ctl.scan.as_mut() {
            s.found += 1;
            s.cur = None;
        }
        app.cs.save();
    }
    true
}

/// Aggiunta manuale (pulsante Aggiungi della finestra Installa).
pub fn add_manual(app: &mut SonoraApp, p: Protocol) {
    let (inp, out) = (app.midi.port_names.first().cloned().unwrap_or_default(), app.midi_out.port_names.first().cloned().unwrap_or_default());
    let d = Device { protocol: p, in_port: if p.uses_midi() { inp } else { String::new() }, out_port: if p.uses_midi() { out } else { String::new() }, ..Default::default() };
    let id = app.cs.setup.add(d);
    app.ctl.sel_device = Some(id);
    if let Some(d) = app.cs.setup.devices.iter().find(|d| d.id == id).cloned() {
        if p == Protocol::Generic {
            install_script(app, &d);
        }
        init_device(app, &d);
    }
    app.cs.save();
}

// =====================================================================================
// Feedback verso le superfici
// =====================================================================================

fn short(s: &str, n: usize) -> String {
    let s: String = s.chars().filter(|c| c.is_ascii()).collect();
    if s.len() <= n {
        return s;
    }
    // Abbreviazione: prima si tolgono le vocali interne.
    let mut v: Vec<char> = s.chars().collect();
    let mut k = v.len().saturating_sub(1);
    while v.len() > n && k > 0 {
        if "aeiouAEIOU ".contains(v[k]) {
            v.remove(k);
        }
        k -= 1;
    }
    v.into_iter().take(n).collect()
}

fn digits_position(app: &SonoraApp, smpte: bool) -> (String, Vec<usize>) {
    let pos = app.position().max(0.0);
    if smpte {
        let t: String = crate::syncui::smpte_text(&app.project, pos, true).chars().filter(|c| c.is_ascii_digit()).collect();
        (format!("{t:0>10}").chars().rev().take(10).collect::<Vec<_>>().into_iter().rev().collect(), vec![2, 4, 6])
    } else {
        let s = app.project.format_position(pos as u64);
        let n: Vec<u64> = s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
        let g = |k: usize| n.get(k).copied().unwrap_or(1);
        (format!("{:>3}{:>2}{:>2}{:>3}", g(0) % 1000, g(1) % 100, g(2) % 100, g(3) % 1000), vec![2, 4, 6])
    }
}

fn track_label(app: &SonoraApp, tid: u64, with_number: bool) -> String {
    if tid == MASTER {
        return "Master".into();
    }
    if let Some(k) = input_index(tid) {
        return engine::inputs::name(k, input_strip(app, k).stereo);
    }
    let Some(t) = app.project.track(tid) else { return String::new() };
    if with_number {
        let n = app.project.tracks.iter().position(|x| x.id == tid).unwrap_or(0) + 1;
        format!("{n}{}", short(&t.name, 4))
    } else {
        t.name.clone()
    }
}

fn feedback(app: &mut SonoraApp) {
    let devs = app.cs.setup.devices.clone();
    for d in devs {
        if d.protocol.uses_midi() && (d.out_port.is_empty() || out_index(app, &d.out_port).is_none()) {
            continue;
        }
        match d.protocol {
            Protocol::Hui => hui_feedback(app, &d),
            Protocol::RecLight => {
                let ready = app.project.tracks.iter().any(|t| t.rec_armed);
                let rec = app.recording();
                for (k, m) in cs::rec_light(&d.special, ready, rec).into_iter().enumerate() {
                    send_cached(app, &d, format!("rl{k}"), m);
                }
            }
            Protocol::Osc => osc_feedback(app, &d),
            Protocol::Generic => generic_feedback(app, &d),
            Protocol::Grid => grid_feedback(app, &d),
            p if p.daw_kind().is_some() => daw_feedback(app, &d, p.daw_kind().unwrap_or(cs_daw::Kind::Kontrol)),
            _ => mcu_feedback(app, &d),
        }
    }
}

fn mcu_feedback(app: &mut SonoraApp, d: &Device) {
    let id = d.protocol.mcu_id().unwrap_or(mcu::ID_MAIN);
    if let Some((top, bottom)) = modal_lines(app) {
        send_cached(app, d, "lcd0".into(), mcu::lcd(id, 0, &top));
        send_cached(app, d, "lcd1".into(), mcu::lcd(id, 56, &bottom));
        return;
    }
    let g = app.cs.setup.group(group_of(app, d));
    let rt_touch = app.ctl.rt.get(&d.id).map(|r| r.touched).unwrap_or_default();
    let mut top = Vec::new();
    let mut bottom = Vec::new();
    let page_mode = matches!(g.vpot_mode, VPotMode::Plugin | VPotMode::Eq | VPotMode::Instrument);
    for ch in 0..8u8 {
        let tid = strip_track(app, d, ch);
        // Fader (con il tocco e Feedback locale non si muove).
        if !rt_touch[ch as usize] {
            let v = match fader_target(app, d, ch) {
                Some((t, p)) => get_frac(app, t, p).map(|x| x.0).unwrap_or(0.0),
                None => 0.0,
            };
            send_cached(app, d, format!("f{ch}"), mcu::fader(ch, (v * 16383.0) as u16));
        }
        let led = |on: bool| if on { mcu::Led::On } else { mcu::Led::Off };
        let (rec, solo, mute, sel) = tid.and_then(|t| app.project.track(t)).map(|t| (t.rec_armed, t.solo, t.mute, app.selected_track == Some(t.id))).unwrap_or_default();
        send_cached(app, d, format!("r{ch}"), mcu::led(mcu::REC + ch, led(rec)));
        send_cached(app, d, format!("s{ch}"), mcu::led(mcu::SOLO + ch, if solo && app.cs.flash_mute_solo { mcu::Led::Blink } else { led(solo) }));
        send_cached(app, d, format!("m{ch}"), mcu::led(mcu::MUTE + ch, led(mute)));
        send_cached(app, d, format!("e{ch}"), mcu::led(mcu::SELECT + ch, led(sel)));
        // V-Pot.
        let vt = vpot_target(app, d, ch);
        let val = vt.and_then(|(t, p)| get_frac(app, t, p));
        let mode = match vt.map(|x| x.1) {
            Some(StripParam::Pan) => mcu::Ring::Dot,
            _ => mcu::Ring::Wrap,
        };
        send_cached(app, d, format!("v{ch}"), mcu::ring(ch, mode, val.as_ref().map(|x| x.0), vt.is_some_and(|x| x.1 == StripParam::Pan)));
        // LCD.
        if page_mode {
            top.push(vt.map(|(t, p)| short(&param_label(app, t, p), 6)).unwrap_or_default());
        } else {
            top.push(tid.map(|t| short(&track_label(app, t, g.name_with_number), 6)).unwrap_or_default());
        }
        let keep = vt.is_none_or(|(_, p)| if is_mix_param(p) { app.cs.units_volume } else { app.cs.units_plugins });
        bottom.push(if g.display_value || page_mode { val.map(|x| short(&with_units(&x.1, keep), 6)).unwrap_or_default() } else { vt.map(|(t, p)| short(&param_label(app, t, p), 6)).unwrap_or_default() });
        // Misuratori.
        if let Some(k) = tid.and_then(|t| app.project.tracks.iter().position(|x| x.id == t)) {
            let m = app.meters.get(k).map(|m| m.0.max(m.1)).unwrap_or(0.0);
            let db = if m > 0.0 { 20.0 * m.log10() } else { -100.0 };
            send_cached(app, d, format!("mt{ch}"), mcu::meter(ch, mcu::meter_level(db)));
        }
    }
    // Master (solo sul dispositivo principale).
    if matches!(d.protocol, Protocol::Mackie | Protocol::LogicControl) && !rt_touch[8] {
        let v = master_frac(app);
        send_cached(app, d, "f8".into(), mcu::fader(8, (v * 16383.0) as u16));
    }
    send_cached(app, d, "lcd0".into(), mcu::lcd(id, 0, &mcu::strip_line(&top)));
    send_cached(app, d, "lcd1".into(), mcu::lcd(id, 56, &mcu::strip_line(&bottom)));
    if matches!(d.protocol, Protocol::Mackie | Protocol::LogicControl) {
        let (dg, dots) = digits_position(app, g.clock_smpte);
        for (k, m) in mcu::timecode(&dg, &dots).into_iter().enumerate() {
            send_cached(app, d, format!("tc{k}"), m);
        }
        let asg = match g.vpot_mode {
            VPotMode::Track => "TR",
            VPotMode::Send => "SE",
            VPotMode::Pan => "PN",
            VPotMode::Plugin => "PI",
            VPotMode::Eq => "EQ",
            VPotMode::Instrument => "IN",
        };
        for (k, m) in mcu::assignment(asg).into_iter().enumerate() {
            send_cached(app, d, format!("as{k}"), m);
        }
        let led = |on: bool| if on { mcu::Led::On } else { mcu::Led::Off };
        let sel_auto = app.selected_track.and_then(|t| app.project.track(t)).map(|t| t.auto_mode);
        let rt = app.ctl.rt.get(&d.id);
        let (zoom, scrub) = rt.map(|r| (r.zoom, r.scrub)).unwrap_or_default();
        let any_solo = app.project.tracks.iter().any(|t| t.solo);
        let lights = [
            (mcu::PLAY, app.playing()),
            (mcu::STOP, !app.playing()),
            (mcu::RECORD, app.recording()),
            (mcu::CYCLE, app.project.loop_enabled),
            (mcu::DROP, app.project.punch_enabled),
            (mcu::FLIP, g.flip != cs::Flip::Off),
            (mcu::GLOBAL_VIEW, g.view == cs::StripView::All),
            (mcu::NAME_VALUE, g.display_value),
            (mcu::LED_SMPTE, g.clock_smpte),
            (mcu::LED_BEATS, !g.clock_smpte),
            (mcu::LED_RUDE_SOLO, any_solo),
            (mcu::SOLO_GLOBAL, any_solo),
            (mcu::READ_OFF, sel_auto == Some(AutoMode::Read)),
            (mcu::WRITE, sel_auto == Some(AutoMode::Write)),
            (mcu::TOUCH, sel_auto == Some(AutoMode::Touch)),
            (mcu::LATCH, sel_auto == Some(AutoMode::Latch)),
            (mcu::ZOOM, zoom),
            (mcu::SCRUB, scrub),
            (mcu::ASSIGN_TRACK, g.vpot_mode == VPotMode::Track),
            (mcu::ASSIGN_SEND, g.vpot_mode == VPotMode::Send),
            (mcu::ASSIGN_PAN, g.vpot_mode == VPotMode::Pan),
            (mcu::ASSIGN_PLUGIN, g.vpot_mode == VPotMode::Plugin),
            (mcu::ASSIGN_EQ, g.vpot_mode == VPotMode::Eq),
            (mcu::ASSIGN_INSTRUMENT, g.vpot_mode == VPotMode::Instrument),
        ];
        for (n, on) in lights {
            send_cached(app, d, format!("l{n}"), mcu::led(n, led(on)));
        }
    }
}

fn hui_feedback(app: &mut SonoraApp, d: &Device) {
    // Ping ogni secondo; senza risposta per 3 s il dispositivo è fuori linea.
    let t = now();
    let ping = {
        let rt = app.ctl.rt.entry(d.id).or_default();
        if rt.online && t - rt.last_pong > 3.0 {
            rt.online = false;
        }
        if t - rt.last_ping > 1.0 {
            rt.last_ping = t;
            true
        } else {
            false
        }
    };
    if ping {
        send(app, &d.out_port, hui::ping());
    }
    let g = app.cs.setup.group(group_of(app, d));
    let touch = app.ctl.rt.get(&d.id).map(|r| r.touched).unwrap_or_default();
    for ch in 0..8u8 {
        let tid = strip_track(app, d, ch);
        if !touch[ch as usize] {
            let v = fader_target(app, d, ch).and_then(|(t, p)| get_frac(app, t, p)).map(|x| x.0).unwrap_or(0.0);
            send_cached(app, d, format!("f{ch}"), hui::fader(ch, (v * 16383.0) as u16));
        }
        let (rec, solo, mute, sel) = tid.and_then(|t| app.project.track(t)).map(|t| (t.rec_armed, t.solo, t.mute, app.selected_track == Some(t.id))).unwrap_or_default();
        for (p, on) in [(hui::P_REC, rec), (hui::P_SOLO, solo), (hui::P_MUTE, mute), (hui::P_SELECT, sel)] {
            send_cached(app, d, format!("l{ch}.{p}"), hui::led(ch, p, on));
        }
        let val = vpot_target(app, d, ch).and_then(|(t, p)| get_frac(app, t, p)).map(|x| x.0);
        send_cached(app, d, format!("v{ch}"), hui::ring(ch, val));
        send_cached(app, d, format!("n{ch}"), hui::strip(ch, &tid.map(|t| short(&track_label(app, t, g.name_with_number), 4)).unwrap_or_default()));
    }
    let (dg, dots) = digits_position(app, g.clock_smpte);
    send_cached(app, d, "tc".into(), hui::timecode(&dg[2..], &dots.iter().map(|x| x - 2).collect::<Vec<_>>()));
    for (port, on) in [(3u8, !app.playing()), (4, app.playing()), (5, app.recording())] {
        send_cached(app, d, format!("t{port}"), hui::led(hui::Z_TRANSPORT, port, on));
    }
}

/// Valore normalizzato e testo della destinazione di un'assegnazione (per il feedback).
fn assignment_value(app: &mut SonoraApp, a: &Assignment) -> Option<(f32, String, String, bool)> {
    let g = app.cs.setup.group(0);
    match &a.class {
        Class::ChannelStrip { strip, number, param } => {
            if *strip == StripSel::Master {
                return Some((master_frac(app), format!("{:+.1} dB", app.project.master_volume_db), "Master".into(), false));
            }
            let tid = resolve(app, *strip, *number, &g)?;
            let (f, s) = get_frac(app, tid, *param)?;
            Some((f, s, param_label(app, tid, *param), *param == StripParam::Pan))
        }
        Class::CsGroup { param, .. } => {
            let (lo, hi) = param.range();
            let v = g.get(*param);
            Some(((v - lo) as f32 / (hi - lo).max(1) as f32, v.to_string(), param.label(), false))
        }
        Class::Global { param, .. } => {
            let on = match param {
                GlobalParam::Cycle => app.project.loop_enabled,
                GlobalParam::Autopunch => app.project.punch_enabled,
                GlobalParam::AnySolo => app.project.tracks.iter().any(|t| t.solo),
                _ => return None,
            };
            Some((on as u8 as f32, String::new(), param.label().into(), false))
        }
        Class::KeyCommand { command } => {
            let on = match Action::from_name(command)? {
                Action::PlayStop => app.playing(),
                Action::Record => app.recording(),
                Action::Cycle => app.project.loop_enabled,
                Action::Punch => app.project.punch_enabled,
                _ => return None,
            };
            Some((on as u8 as f32, String::new(), command.clone(), false))
        }
        _ => None,
    }
}

/// Messaggio di feedback: il messaggio d'ingresso con il valore (0–127, assoluto).
fn feedback_msg(a: &Assignment, f: f32) -> Vec<u8> {
    let v14 = (f.clamp(0.0, 1.0) * 16383.0) as u32;
    let v7 = (f.clamp(0.0, 1.0) * 127.0).round() as u8;
    let both = a.msg.contains(&Tok::Hi7) && a.msg.contains(&Tok::Lo7);
    a.msg
        .iter()
        .map(|t| match t {
            Tok::B(b) => *b,
            Tok::Lo7 => if both { (v14 & 0x7F) as u8 } else { v7 },
            Tok::Hi7 => (v14 >> 7) as u8,
        })
        .collect()
}

fn generic_feedback(app: &mut SonoraApp, d: &Device) {
    let ks: Vec<usize> = (0..n_global(app) + app.project.ctl_pinned.len()).filter(|k| item(app, *k).is_some_and(|a| a.input == d.in_port && a.feedback != Feedback::None && a.feedback != Feedback::TextOnly && !a.msg.is_empty() && app.cs.assign.in_active_mode(a))).collect();
    for k in ks {
        let Some(a) = item(app, k).cloned() else { continue };
        if let Some((f, ..)) = assignment_value(app, &a) {
            send_cached(app, d, format!("a{k}"), feedback_msg(&a, f));
        }
    }
}

fn osc_feedback(app: &mut SonoraApp, d: &Device) {
    osc_default_feedback(app, d);
    let ks: Vec<usize> = (0..n_global(app) + app.project.ctl_pinned.len()).filter(|k| item(app, *k).is_some_and(|a| !a.osc_value.is_empty() && a.feedback != Feedback::None)).collect();
    for k in ks {
        let Some(a) = item(app, k).cloned() else { continue };
        let Some((f, text, label, _)) = assignment_value(app, &a) else { continue };
        // Gruppo e globali: valore non normalizzato.
        let val = match &a.class {
            Class::CsGroup { param, .. } => app.cs.setup.group(0).get(*param) as f32,
            _ => f,
        };
        let mut msgs = vec![(format!("v{k}"), osc::encode(&a.osc_value, &[osc::Arg::F(val)]))];
        if !a.osc_label.is_empty() {
            msgs.push((format!("l{k}"), osc::encode(&a.osc_label, &[osc::Arg::S(label)])));
        }
        if !a.osc_value_str.is_empty() && a.text_feedback {
            msgs.push((format!("s{k}"), osc::encode(&a.osc_value_str, &[osc::Arg::S(text)])));
        }
        for (key, m) in msgs {
            let rt = app.ctl.rt.entry(d.id).or_default();
            if rt.sent.get(&key) == Some(&m) {
                continue;
            }
            rt.sent.insert(key, m.clone());
            if let Some(s) = &rt.sock {
                let _ = s.send_to(&m, (d.special.host.as_str(), d.special.osc_out));
            }
        }
    }
}

// =====================================================================================
// Finestre
// =====================================================================================

fn windows(app: &mut SonoraApp, ctx: &egui::Context) {
    if app.ctl.setup_open {
        setup_window(app, ctx);
    }
    if app.ctl.install_open {
        install_window(app, ctx);
    }
    if app.ctl.assign_open {
        assign_window(app, ctx);
    }
    dialogs(app, ctx);
}

fn dialogs(app: &mut SonoraApp, ctx: &egui::Context) {
    if let Some(port) = app.ctl.auto_ask.clone() {
        let mut ans = None;
        egui::Window::new(tx("Controller USB MIDI", "USB MIDI Controller")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(engine::tf!("Vuoi usare «{}» come superficie di controllo?", "Do you want to use “{}” as a control surface?", port));
            ui.label(RichText::new(tx("Assegna automaticamente collega manopole, fader e pulsanti a Smart Control e comandi.", "Auto Assign maps knobs, faders and buttons to Smart Controls and key commands.")).size(10.5).color(theme::TEXT_DIM));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, "No").clicked() {
                    ans = Some(false);
                }
                if crate::theme::btn(ui, tx("Assegna automaticamente", "Auto Assign")).clicked() {
                    ans = Some(true);
                }
            });
        });
        if ans.is_none() {
            ans = modal(app, "auto", &engine::tf!("Usare {} come superficie di controllo?", "Use {} as a control surface?", port), &["No", tx("Auto", "Auto Assign")], 1, Some(0)).map(|k| k == 1);
        }
        if let Some(auto) = ans {
            app.cs.controllers.push(crate::csprefs::MidiController { manufacturer: "USB MIDI".into(), model: port, auto, online: true });
            app.cs.save();
            app.ctl.auto_ask = None;
        }
    }
    if let Some(p) = app.ctl.dup_warn {
        let mut done = None;
        egui::Window::new(tx("Aggiungi superficie", "Add Control Surface")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(engine::tf!("Nella configurazione c'è già un dispositivo «{}». Aggiungerne un altro?", "A “{}” device already exists in the setup. Add another one?", p.model()));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    done = Some(false);
                }
                if crate::theme::btn(ui, tx("Aggiungi", "Add")).clicked() {
                    done = Some(true);
                }
            });
        });
        if done.is_none() {
            done = modal(app, "dup", &engine::tf!("Aggiungere un altro «{}»?", "Add another “{}”?", p.model()), &[tx("Annulla", "Cancel"), tx("Aggiungi", "Add")], 1, Some(0)).map(|k| k == 1);
        }
        if let Some(ok) = done {
            if ok {
                add_manual(app, p);
            }
            app.ctl.dup_warn = None;
        }
    }
    if let Some((first, last)) = app.ctl.fill_ask {
        let mut done = None;
        egui::Window::new(tx("Assegnazioni controller", "Controller Assignments")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(tx("Vuoi riempire gli intermedi?", "Do you want to fill up in between?"));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    done = Some(false);
                }
                if crate::theme::btn(ui, "OK").clicked() {
                    done = Some(true);
                }
            });
        });
        if done.is_none() {
            done = modal(app, "fill", tx("Vuoi riempire gli intermedi?", "Do you want to fill up in between?"), &[tx("Annulla", "Cancel"), "OK"], 1, Some(0)).map(|k| k == 1);
        }
        if let Some(ok) = done {
            if ok {
                if let (Some(a), Some(b)) = (item(app, first).cloned(), item(app, last).cloned()) {
                    if let Some(v) = cs::fill_series(&a, &b) {
                        app.cs.assign.items.extend(v);
                        app.cs.save();
                    }
                }
            }
            app.ctl.fill_ask = None;
        }
    }
    if let Some((k, others)) = app.ctl.conflict.clone() {
        let mut done = None;
        egui::Window::new(tx("Controllo già assegnato", "Control Already Assigned")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(tx("Il controllo ha già un'assegnazione nella modalità attiva.", "The control already has an assignment in the active mode."));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    done = Some(0);
                }
                if crate::theme::btn(ui, tx("Mantieni entrambi", "Keep both")).clicked() {
                    done = Some(1);
                }
                if crate::theme::btn(ui, tx("Riassegna", "Reassign")).clicked() {
                    done = Some(2);
                }
            });
        });
        if done.is_none() {
            done = modal(app, "conflict", tx("Il controllo ha già un'assegnazione nella modalità attiva.", "The control already has an assignment in the active mode."), &[tx("Annulla", "Cancel"), tx("Entrambi", "Both"), tx("Riass.", "Reasgn")], 2, Some(0));
        }
        match done {
            Some(0) => {
                remove_items(app, vec![k]);
                app.ctl.conflict = None;
            }
            Some(1) => app.ctl.conflict = None,
            Some(_) => {
                remove_items(app, others);
                app.ctl.conflict = None;
            }
            None => {}
        }
    }
}

fn port_combo(ui: &mut Ui, id: &str, val: &mut String, ports: &[String]) -> bool {
    let mut ch = false;
    egui::ComboBox::from_id_salt(id).width(190.0).selected_text(if val.is_empty() { "—".to_string() } else { val.clone() }).show_ui(ui, |ui| {
        ch |= crate::theme::sel_value(ui, val, String::new(), "—").changed();
        for p in ports {
            ch |= crate::theme::sel_value(ui, val, p.clone(), p).changed();
        }
    });
    ch
}

fn combo<T: PartialEq + Copy>(ui: &mut Ui, id: &str, val: &mut T, items: &[(T, &str)]) -> bool {
    let cur = items.iter().find(|x| x.0 == *val).map(|x| x.1).unwrap_or("?");
    let mut ch = false;
    egui::ComboBox::from_id_salt(id).width(170.0).selected_text(cur).show_ui(ui, |ui| {
        for (v, l) in items {
            ch |= crate::theme::sel_value(ui, val, *v, *l).changed();
        }
    });
    ch
}

fn num(ui: &mut Ui, v: &mut i32, lo: i32, hi: i32) -> bool {
    ui.add(egui::DragValue::new(v).range(lo..=hi)).changed()
}

fn setup_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new(tx("Configurazione superfici di controllo", "Control Surfaces Setup")).open(&mut open).default_size([860.0, 560.0]).show(ctx, |ui| {
        ui.horizontal(|ui| {
            crate::theme::menu_btn(ui, tx("Modifica", "Edit"), |ui| {
                if ui.add_enabled(app.ctl.sel_device.is_some(), crate::theme::btnw(ui, tx("Elimina", "Delete"))).clicked() {
                    if let Some(id) = app.ctl.sel_device.take() {
                        app.cs.setup.remove(id);
                        app.ctl.rt.remove(&id);
                        app.cs.save();
                    }
                    ui.close();
                }
            });
            crate::theme::menu_btn(ui, tx("Nuovo", "New"), |ui| {
                if crate::theme::btn(ui, tx("Installa…", "Install…")).clicked() {
                    app.ctl.install_open = true;
                    ui.close();
                }
                if crate::theme::btn(ui, tx("Scansiona tutti i modelli", "Scan All Models")).clicked() {
                    start_scan(app, &Protocol::ALL);
                    ui.close();
                }
                ui.separator();
                if ui.add(crate::theme::selb(ui, app.cs.auto_install, tx("Installazione automatica", "Automatic Installation"))).clicked() {
                    app.cs.auto_install = !app.cs.auto_install;
                    app.cs.save();
                    ui.close();
                }
            });
            if app.ctl.scan.is_some() {
                ui.label(RichText::new(tx("Ricerca in corso…", "Scanning…")).color(theme::ACCENT));
            }
        });
        ui.separator();
        ui.columns(2, |cols| {
            egui::ScrollArea::vertical().id_salt("csinsp").show(&mut cols[0], |ui| inspector(app, ui));
            device_area(app, &mut cols[1]);
        });
    });
    if !open {
        app.ctl.setup_open = false;
    }
}

fn device_area(app: &mut SonoraApp, ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 420.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, theme::PANEL_DARK);
    let cell = egui::vec2(92.0, 64.0);
    let pos_of = |row: u32, col: u32| rect.min + egui::vec2(10.0 + col as f32 * (cell.x + 8.0), 10.0 + row as f32 * (cell.y + 10.0));
    let devs = app.cs.setup.devices.clone();
    let mut drop: Option<(u64, u32, u32)> = None;
    for d in &devs {
        let r = egui::Rect::from_min_size(pos_of(d.row, d.col), cell);
        let resp = ui.interact(r, ui.scope_id().with(("csdev", d.id)), egui::Sense::click_and_drag());
        let sel = app.ctl.sel_device == Some(d.id);
        let online = app.ctl.rt.get(&d.id).is_some_and(|r| r.online);
        let r2 = if resp.dragged() { r.translate(ui.input(|i| i.pointer.interact_pos()).unwrap_or(r.center()) - r.center()) } else { r };
        p.rect_filled(r2, 4.0, if sel { theme::ACCENT.gamma_multiply(0.35) } else { theme::PANEL });
        p.rect_stroke(r2, 4.0, egui::Stroke::new(1.0, egui::Color32::from_rgb(d.color[0], d.color[1], d.color[2])), egui::StrokeKind::Inside);
        // Icona: fader stilizzati.
        for k in 0..d.protocol.faders().min(8) {
            let x = r2.min.x + 10.0 + k as f32 * 9.0;
            p.line_segment([egui::pos2(x, r2.min.y + 10.0), egui::pos2(x, r2.min.y + 34.0)], egui::Stroke::new(1.0, theme::TEXT_DIM));
            p.rect_filled(egui::Rect::from_center_size(egui::pos2(x, r2.min.y + 24.0), egui::vec2(6.0, 4.0)), 1.0, theme::TEXT);
        }
        p.circle_filled(egui::pos2(r2.max.x - 8.0, r2.min.y + 8.0), 3.0, if online { egui::Color32::GREEN } else { egui::Color32::GRAY });
        p.text(egui::pos2(r2.center().x, r2.max.y - 12.0), egui::Align2::CENTER_CENTER, short(&d.model, 14), egui::FontId::proportional(10.0), theme::TEXT);
        if resp.clicked() || resp.drag_started() {
            app.ctl.sel_device = Some(d.id);
        }
        if resp.drag_stopped() {
            if let Some(pt) = ui.input(|i| i.pointer.interact_pos()) {
                let rel = pt - rect.min;
                let row = ((rel.y - 10.0) / (cell.y + 10.0)).floor().max(0.0) as u32;
                let col = ((rel.x - 10.0) / (cell.x + 8.0)).round().max(0.0) as u32;
                drop = Some((d.id, row, col));
            }
        }
    }
    if let Some((id, row, col)) = drop {
        app.cs.setup.move_to(id, row, col);
        app.cs.save();
    }
    if devs.is_empty() {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, tx("Nessuna superficie: Nuovo ▸ Installa… o Scansiona tutti i modelli", "No surfaces: New ▸ Install… or Scan All Models"), egui::FontId::proportional(12.0), theme::TEXT_DIM);
    }
    ui.label(RichText::new(tx("Trascina le icone: sulla stessa riga formano un gruppo (ordine da sinistra), su righe diverse sono indipendenti.", "Drag the icons: on the same row they form a group (left to right order), on separate rows they work independently.")).size(10.0).color(theme::TEXT_DIM));
}

fn inspector(app: &mut SonoraApp, ui: &mut Ui) {
    let Some(id) = app.ctl.sel_device else {
        ui.label(RichText::new(tx("Seleziona un dispositivo", "Select a device")).color(theme::TEXT_DIM));
        return;
    };
    let Some(mut d) = app.cs.setup.devices.iter().find(|d| d.id == id).cloned() else { return };
    let gi = app.cs.setup.group_of(id);
    let mut g = app.cs.setup.group(gi);
    let ins = app.midi.port_names.clone();
    let outs = app.midi_out.port_names.clone();
    let mut ch = false;
    egui::CollapsingHeader::new(RichText::new(tx("Dispositivo", "Device")).strong()).default_open(true).show(ui, |ui| {
        egui::Grid::new("csdev").num_columns(2).show(ui, |ui| {
            if d.protocol.uses_midi() {
                ui.label(tx("Porta d'uscita", "Output Port"));
                ch |= port_combo(ui, "csout", &mut d.out_port, &outs);
                ui.end_row();
                ui.label(tx("Porta d'ingresso", "Input Port"));
                ch |= port_combo(ui, "csin", &mut d.in_port, &ins);
                ui.end_row();
            }
            ui.label(tx("Modulo", "Module"));
            ui.label(d.protocol.module());
            ui.end_row();
            ui.label(tx("Modello", "Model"));
            ui.label(&d.model);
            ui.end_row();
            ui.label(tx("Versione", "Version"));
            ui.label(&d.version);
            ui.end_row();
            ui.label(tx("Colore", "Color"));
            ch |= ui.color_edit_button_srgb(&mut d.color).changed();
            ui.end_row();
            ui.label(tx("Offset banco fader", "Fader Bank Offset"));
            ch |= ui.add(egui::DragValue::new(&mut d.fader_bank_offset).range(0..=999)).changed();
            ui.end_row();
            ui.label(tx("Offset scene Live Loops", "Live Loops Scene Offset"));
            ch |= ui.add(egui::DragValue::new(&mut d.scene_offset).range(0..=999)).changed();
            ui.end_row();
        });
    });
    let mut reinit = false;
    egui::CollapsingHeader::new(RichText::new(tx("Parametri speciali", "Special Parameters")).strong()).default_open(true).show(ui, |ui| {
        let s = &mut d.special;
        egui::Grid::new("csspec").num_columns(2).show(ui, |ui| match d.protocol {
            Protocol::Osc => {
                ui.label(tx("Nome host", "Host Name"));
                ch |= ui.text_edit_singleline(&mut s.host).changed();
                ui.end_row();
                ui.label(tx("Porta d'uscita", "Output Port"));
                ch |= ui.add(egui::DragValue::new(&mut s.osc_out).range(1..=65535)).changed();
                ui.end_row();
                ui.label(tx("Porta d'ingresso", "Input Port"));
                ch |= ui.add(egui::DragValue::new(&mut s.osc_in).range(1..=65535)).changed();
                ui.end_row();
                ui.label(RichText::new(tx("Mappa OSC predefinita", "Default OSC Map")).strong());
                ui.label(RichText::new(tx("(UDP/IPv4; valori float, anche in uscita come feedback)", "(UDP/IPv4; float values, also sent back as feedback)")).size(10.0).color(theme::TEXT_DIM));
                ui.end_row();
                for (path, it, en) in cs::oscmap::PATHS {
                    ui.label(RichText::new(path).monospace().size(10.5));
                    ui.label(RichText::new(tx(it, en)).size(10.5));
                    ui.end_row();
                }
            }
            Protocol::RecLight => {
                ui.label(tx("Stato MIDI", "MIDI Status"));
                ch |= combo(ui, "rlst", &mut s.rec_status, &[(0x90, "Note On"), (0xB0, "Control Change"), (0xC0, "Program Change"), (0xA0, "Poly Aftertouch")]);
                ui.end_row();
                ui.label(tx("Canale MIDI", "MIDI Channel"));
                let mut c = s.rec_channel as i32 + 1;
                if num(ui, &mut c, 1, 16) {
                    s.rec_channel = (c - 1) as u8;
                    ch = true;
                }
                ui.end_row();
                ui.label(tx("Data 1: qualsiasi LED Pronto a registrare", "Data 1: Any Record Ready LED"));
                ch |= ui.add(egui::DragValue::new(&mut s.rec_ready_data).range(0..=127)).changed();
                ui.end_row();
                ui.label(tx("Data 1: in registrazione", "Data 1: Recording"));
                ch |= ui.add(egui::DragValue::new(&mut s.rec_recording_data).range(0..=127)).changed();
                ui.end_row();
                ui.label(tx("Data 2: valore acceso", "Data 2: On Value"));
                ch |= ui.add(egui::DragValue::new(&mut s.rec_on_value).range(0..=127)).changed();
                ui.end_row();
            }
            p if p.mcu_id().is_some() => {
                ui.label("");
                if crate::theme::check_box(ui, &mut s.transport_click, tx("Clic dei pulsanti di trasporto", "Transport button click")).changed() {
                    ch = true;
                    reinit = true;
                }
                ui.end_row();
                ui.label("");
                if crate::theme::check_box(ui, &mut s.touchless, tx("Fader mobili senza tocco", "Touchless moveable faders")).changed() {
                    ch = true;
                    reinit = true;
                }
                ui.end_row();
                ui.label(tx("Sensibilità al tocco dei fader", "Fader Touch Sensitivity"));
                if ui.add(egui::DragValue::new(&mut s.touch_sensitivity).range(0..=4)).changed() {
                    ch = true;
                    reinit = true;
                }
                ui.end_row();
                ui.label(tx("Timeout salvaschermo (min)", "Backlight Saver Timeout (min)"));
                if ui.add(egui::DragValue::new(&mut s.backlight_min).range(0..=127)).changed() {
                    ch = true;
                    reinit = true;
                }
                ui.end_row();
                ui.label(tx("N. di serie", "Serial No."));
                ui.label(&d.serial);
                ui.end_row();
            }
            Protocol::Generic => {
                ui.label(tx("Orientamento", "Orientation"));
                ch |= combo(ui, "csor", &mut s.orientation, &[(0, tx("90° a sinistra", "90° Left")), (1, tx("90° a destra", "90° Right"))]);
                ui.end_row();
            }
            _ => {
                ui.label(RichText::new(tx("Nessun parametro speciale", "No special parameters")).color(theme::TEXT_DIM));
                ui.end_row();
            }
        });
    });
    let mut gch = false;
    egui::CollapsingHeader::new(RichText::new(engine::tf!("Gruppo CS: Gruppo superfici di controllo {}", "CS Group: Control Surface Group {}", gi + 1)).strong()).default_open(true).show(ui, |ui| {
        ui.label(RichText::new(tx("Display", "Display")).strong().size(11.0));
        egui::Grid::new("csgd").num_columns(2).show(ui, |ui| {
            ui.label("");
            gch |= crate::theme::check_box(ui, &mut g.open_plugin_window, tx("Apri/chiudi finestra plugin", "Open/Close Plug-in Window")).changed();
            ui.end_row();
            ui.label("");
            gch |= crate::theme::check_box(ui, &mut g.follows_focused_view, tx("Segue la vista in evidenza", "Follows Focused View")).changed();
            ui.end_row();
            ui.label(tx("Modalità Scambio", "Flip Mode"));
            gch |= combo(ui, "gflip", &mut g.flip, &[(cs::Flip::Off, tx("No", "Off")), (cs::Flip::Duplicate, tx("Duplica", "Duplicate")), (cs::Flip::Swap, tx("Scambia", "Swap")), (cs::Flip::Mute, "Mute")]);
            ui.end_row();
            ui.label(tx("Modalità di visualizzazione", "Display Mode"));
            gch |= combo(ui, "gdisp", &mut g.display_value, &[(false, tx("Nome", "Name")), (true, tx("Valore", "Value"))]);
            ui.end_row();
            ui.label(tx("Visualizzazione orologio", "Clock Display"));
            gch |= combo(ui, "gclk", &mut g.clock_smpte, &[(false, tx("Battiti", "Beats")), (true, "SMPTE")]);
            ui.end_row();
            ui.label(tx("Modalità visualizzazione channel strip", "Channel Strip View Mode"));
            gch |= combo(ui, "gview", &mut g.view, &[(cs::StripView::Arrange, tx("Disponi", "Arrange")), (cs::StripView::All, tx("Tutti", "All")), (cs::StripView::Tracks, tx("Tracce", "Tracks")), (cs::StripView::Single, tx("Singolo", "Single"))]);
            ui.end_row();
            for (l, v) in [(tx("Banco fader per la vista Tracce", "Fader Bank for Tracks View"), &mut g.bank_tracks), (tx("Banco fader per tutte le viste", "Fader Bank for All View"), &mut g.bank_all), (tx("Banco colonne Live Loops", "Live Loops Column Bank"), &mut g.ll_column)] {
                ui.label(l);
                gch |= num(ui, v, 0, 999);
                ui.end_row();
            }
            ui.label(tx("Parametro channel strip", "Channel Strip Parameter"));
            use cs::StripParamSel as S;
            gch |= combo(ui, "gsp", &mut g.strip_param, &[(S::Volume, "Volume"), (S::Pan, "Pan"), (S::Format, tx("Formato", "Format")), (S::Input, tx("Ingresso", "Input")), (S::Output, tx("Uscita", "Output")), (S::Automation, tx("Automazione", "Automation")), (S::Group, tx("Gruppo", "Group")), (S::Displayed, tx("Par. visualizzato", "Displayed Par."))]);
            ui.end_row();
            ui.label(tx("Parametro surround", "Surround Parameter"));
            gch |= combo(ui, "gsur", &mut g.surround_param, &[(0, tx("Angolo", "Angle")), (1, tx("Diversità", "Diversity")), (2, "LFE"), (3, "Spread"), (4, "X"), (5, "Y"), (6, tx("Centro", "Center")), (7, tx("Elevazione", "Elevation"))]);
            ui.end_row();
            ui.label(tx("Banda EQ", "EQ Band"));
            gch |= num(ui, &mut g.eq_band, 1, 8);
            ui.end_row();
            ui.label(tx("Parametro EQ", "EQ Parameter"));
            gch |= combo(ui, "geqp", &mut g.eq_param, &[(0, tx("Frequenza", "Frequency")), (1, tx("Guadagno", "Gain")), (2, "Q"), (3, "Bypass")]);
            ui.end_row();
            ui.label(tx("Pagina dei parametri di tutti gli EQ", "All EQs Parameter Page"));
            gch |= num(ui, &mut g.eq_page, 0, 999);
            ui.end_row();
        });
        ui.label(RichText::new(tx("Mandate e plug-in", "Send and Plug-in")).strong().size(11.0));
        egui::Grid::new("csgs").num_columns(2).show(ui, |ui| {
            ui.label(tx("Slot mandata", "Send Slot"));
            gch |= num(ui, &mut g.send_slot, 1, 15);
            ui.end_row();
            ui.label(tx("Parametro mandata", "Send Parameter"));
            gch |= combo(ui, "gsnd", &mut g.send_param, &[(0, tx("Destinazione", "Destination")), (1, tx("Livello", "Level")), (2, tx("Posizione", "Position")), (3, "Mute")]);
            ui.end_row();
            for (l, v, lo, hi) in [
                (tx("Pagina dei parametri di tutte le mandate", "All Sends Parameter Page"), &mut g.send_page, 0, 999),
                (tx("Suddividi: numero di parametri superiori", "Split: no. of upper parameters"), &mut g.split_upper, 0, 64),
                (tx("Pagina dei parametri dello strumento", "Instrument Parameter Page"), &mut g.inst_page, 0, 999),
                (tx("Pagina parametri strumento (suddivisione inferiore)", "Inst Param Page (Split Lower)"), &mut g.inst_page_lower, 0, 999),
            ] {
                ui.label(l);
                gch |= num(ui, v, lo, hi);
                ui.end_row();
            }
            ui.label(tx("Tipo di inserimento", "Insert Type"));
            gch |= combo(ui, "gity", &mut g.insert_midi, &[(false, "Audio"), (true, "MIDI")]);
            ui.end_row();
            ui.label(tx("Slot di inserimento", "Insert Slot"));
            gch |= num(ui, &mut g.insert_slot, 1, 15);
            ui.end_row();
            ui.label(tx("Tipo di inserimento (suddivisione inferiore)", "Insert Type (Split Lower)"));
            gch |= combo(ui, "gityl", &mut g.insert_midi_lower, &[(false, "Audio"), (true, "MIDI")]);
            ui.end_row();
            for (l, v, lo, hi) in [
                (tx("Slot di inserimento (suddivisione inferiore)", "Insert Slot (Split Lower)"), &mut g.insert_slot_lower, 1, 15),
                (tx("Pagina dei parametri del plugin", "Plug-in Parameter Page"), &mut g.plugin_page, 0, 999),
                (tx("Pagina dei parametri del plugin (suddivisione inferiore)", "Plug-in Param Page (Split Lower)"), &mut g.plugin_page_lower, 0, 999),
                (tx("Traccia channel strip", "Channel Strip Track"), &mut g.strip_track, 0, 999),
                (tx("Traccia channel strip (suddivisione inferiore)", "Channel Strip Track (Split Lower)"), &mut g.strip_track_lower, 0, 999),
            ] {
                ui.label(l);
                gch |= num(ui, v, lo, hi);
                ui.end_row();
            }
            ui.label("");
            gch |= crate::theme::check_box(ui, &mut g.track_lock, tx("Blocco traccia", "Track Lock")).changed();
            ui.end_row();
        });
        ui.label(RichText::new(tx("Altri", "Other")).strong().size(11.0));
        egui::Grid::new("csgo").num_columns(2).show(ui, |ui| {
            ui.label(tx("Formato nome traccia", "Track Name Format"));
            gch |= combo(ui, "gtnf", &mut g.name_with_number, &[(false, tx("Nome", "Name")), (true, tx("Numero e nome", "Number and Name"))]);
            ui.end_row();
            ui.label(tx("Modo spostamento pagina parametri", "Parameter Page Shift Mode"));
            gch |= combo(ui, "gpsm", &mut g.page_shift_param, &[(false, tx("Di una pagina", "By Page")), (true, tx("Di un parametro", "By Parameter"))]);
            ui.end_row();
            ui.label(tx("Modo modifica relativa", "Relative Change Mode"));
            gch |= combo(ui, "grel", &mut g.relative, &[(cs::RelMode::Coarse, tx("Grossolano", "Coarse")), (cs::RelMode::Full, tx("Completo", "Full")), (cs::RelMode::Fine, tx("Fine", "Fine"))]);
            ui.end_row();
            ui.label(tx("Gruppo mix", "Mix Group"));
            gch |= num(ui, &mut g.mix_group, 1, 32);
            ui.end_row();
            ui.label(tx("Pagina parametri gruppo", "Group Parameter Page"));
            gch |= num(ui, &mut g.group_page, 0, 999);
            ui.end_row();
        });
    });
    if ch {
        if let Some(x) = app.cs.setup.devices.iter_mut().find(|x| x.id == id) {
            *x = d.clone();
        }
        app.ctl.rt.entry(id).or_default().sent.clear();
        if reinit {
            init_device(app, &d);
        }
        app.cs.save();
    }
    if gch {
        *app.cs.setup.group_mut(gi) = g;
        app.cs.save();
    }
}

/// Righe della finestra Installa (s4_098/099): produttore, modello, plug-in/profilo e protocollo.
fn install_rows() -> Vec<(&'static str, &'static str, &'static str, Protocol)> {
    use Protocol as P;
    let mut v = vec![
        (tx("(altro)", "(other)"), tx("Spia di registrazione", "Recording Light"), tx("Spia di registrazione", "Recording Light"), P::RecLight),
        ("Akai", "APC40 MKII", "APC", P::Apc40),
        ("Akai", "APC mini", "APC", P::ApcMini),
        ("Akai", "APC mini MK2", "APC", P::ApcMini2),
        ("Akai", "MPK", "Mackie Control", P::Mpk),
        ("Arturia", "KeyLab", "Mackie Control", P::KeyLab),
        ("Arturia", "MiniLab", "Mackie Control", P::MiniLab),
        (tx("(altro)", "(other)"), tx("Controller USB MIDI generico", "Generic USB MIDI Controller"), tx("Script generico", "Generic Script"), P::Generic),
        ("Loud Technologies / Mackie", "Baby HUI", "HUI", P::Hui),
        ("Loud Technologies / Mackie", "HUI", "HUI", P::Hui),
        ("Loud Technologies / Mackie", "HUI Channel Strips only", "HUI", P::Hui),
        ("Loud Technologies / Mackie", "Mackie Control", "Logic Control", P::Mackie),
        ("Loud Technologies / Mackie", "Mackie Control Extender", "Logic Control", P::MackieXt),
        ("Loud Technologies / Mackie", "Mackie Control Extender Pro", "Logic Control", P::MackieXt),
        ("Loud Technologies / Mackie", "MCU Pro", "Logic Control", P::Mackie),
        ("Emagic", "Logic Control", "Logic Control", P::LogicControl),
        ("Emagic", "Logic Control XT", "Logic Control", P::LogicControlXt),
        ("Native Instruments", "Komplete Kontrol S MK2/MK3, A, M", "NI Host Integration", P::KompleteKontrol),
        ("Novation", "Launchkey MK3", "Launchkey", P::Launchkey),
        ("Novation", "Launchkey MK4", "Launchkey", P::Launchkey4),
        ("Novation", "Launchpad", tx("Griglia Live Loops", "Live Loops Grid"), P::Grid),
        ("OSC", tx("Dispositivo OSC", "OSC Device"), "OSC", P::Osc),
    ];
    v.sort_by(|a, b| (a.0 != tx("(altro)", "(other)"), a.0.to_lowercase(), a.1.to_lowercase()).cmp(&(b.0 != tx("(altro)", "(other)"), b.0.to_lowercase(), b.1.to_lowercase())));
    v
}

/// Immagine del modello (disegnata): spia rossa o superficie con fader.
fn install_picture(ui: &mut Ui, p: Option<Protocol>) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(84.0, 48.0), egui::Sense::hover());
    let pt = ui.painter();
    match p {
        None => {}
        Some(Protocol::RecLight) => {
            pt.rect_filled(r, 3.0, egui::Color32::from_gray(40));
            pt.rect_filled(r.shrink(6.0), 2.0, egui::Color32::from_rgb(150, 20, 20));
            pt.text(r.center(), egui::Align2::CENTER_CENTER, "REC", egui::FontId::proportional(14.0), egui::Color32::from_rgb(255, 210, 200));
        }
        Some(_) => {
            pt.rect_filled(r, 3.0, egui::Color32::from_gray(70));
            for k in 0..8 {
                let x = r.left() + 8.0 + k as f32 * 8.5;
                pt.line_segment([egui::pos2(x, r.top() + 14.0), egui::pos2(x, r.bottom() - 6.0)], egui::Stroke::new(1.0, egui::Color32::from_gray(20)));
                pt.rect_filled(egui::Rect::from_center_size(egui::pos2(x, r.top() + 22.0 + (k % 3) as f32 * 5.0), egui::vec2(5.0, 3.0)), 0.5, egui::Color32::from_gray(210));
                pt.circle_filled(egui::pos2(x, r.top() + 7.0), 2.0, egui::Color32::from_gray(150));
            }
        }
    }
}

fn install_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let mut open = true;
    let rows = install_rows();
    let fid = egui::Id::unique("cs_install_filter");
    let mut filter: String = ctx.data(|d| d.get_temp(fid)).unwrap_or_default();
    egui::Window::new(tx("Installa", "Install")).open(&mut open).collapsible(false).default_size([610.0, 300.0]).show(ctx, |ui| {
        let q = filter.to_lowercase();
        let vis: Vec<_> = rows.iter().filter(|r| q.is_empty() || r.0.to_lowercase().contains(&q) || r.1.to_lowercase().contains(&q) || r.2.to_lowercase().contains(&q)).collect();
        let version = env!("CARGO_PKG_VERSION");
        ui.horizontal_top(|ui| {
            install_picture(ui, app.ctl.install_sel.first().copied());
            ui.vertical(|ui| {
                let w = [180.0, 190.0, 120.0, 60.0];
                ui.horizontal(|ui| {
                    for (i, h) in [tx("Produttore", "Manufacturer"), tx("Modello", "Model"), tx("Plugin/profilo", "Plug-in/Profile"), tx("Versione", "Version")].iter().enumerate() {
                        ui.add_sized([w[i], 16.0], egui::Label::new(RichText::new(*h).strong().size(11.0)));
                    }
                });
                egui::ScrollArea::vertical().max_height(190.0).auto_shrink([false, false]).show(ui, |ui| {
                    for (k, r) in vis.iter().enumerate() {
                        let key = (r.3, k);
                        let on = app.ctl.install_sel.contains(&r.3) && ui.data(|d| d.get_temp::<usize>(egui::Id::unique("cs_inst_row"))).is_none_or(|x| x == k || app.ctl.install_sel.len() > 1);
                        let resp = ui.horizontal(|ui| {
                            let a = ui.add_sized([w[0], 18.0], crate::theme::selb(ui, on, r.0).truncate());
                            let b = ui.add_sized([w[1], 18.0], crate::theme::selb(ui, on, r.1).truncate());
                            let c = ui.add_sized([w[2], 18.0], crate::theme::selb(ui, on, r.2).truncate());
                            let d = ui.add_sized([w[3], 18.0], crate::theme::selb(ui, on, version));
                            a.union(b).union(c).union(d)
                        }).inner;
                        let _ = key;
                        if resp.clicked() {
                            ui.data_mut(|d| d.insert_temp(egui::Id::unique("cs_inst_row"), k));
                            if ui.input(|i| i.modifiers.command) {
                                if on {
                                    app.ctl.install_sel.retain(|x| *x != r.3);
                                } else {
                                    app.ctl.install_sel.push(r.3);
                                }
                            } else {
                                app.ctl.install_sel = vec![r.3];
                            }
                        }
                        if resp.double_clicked() {
                            start_scan(app, &[r.3]);
                        }
                    }
                });
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.add_space(90.0);
            ui.add(egui::TextEdit::singleline(&mut filter).hint_text(tx("Filtra", "Filter")).desired_width(150.0));
            let sel = app.ctl.install_sel.clone();
            let can_scan = sel.iter().any(|p| p.scannable());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Scansiona (pulsante predefinito, Invio).
                if ui.add_enabled(can_scan, crate::theme::btnw(ui, RichText::new(tx("Scansiona", "Scan")).color(egui::Color32::WHITE)).fill(theme::ACCENT)).clicked() || (can_scan && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                    start_scan(app, &sel);
                }
                if ui.add_enabled(!sel.is_empty(), crate::theme::btnw(ui, tx("Aggiungi", "Add"))).clicked() {
                    for p in sel {
                        if app.cs.setup.has_protocol(p) {
                            app.ctl.dup_warn = Some(p);
                        } else {
                            add_manual(app, p);
                        }
                    }
                }
                if crate::theme::btn(ui, tx("Scansiona tutto", "Scan All")).clicked() {
                    start_scan(app, &Protocol::ALL);
                }
            });
        });
    });
    ctx.data_mut(|d| d.insert_temp(fid, filter));
    if !open {
        app.ctl.install_open = false;
    }
}

// ---- Assegnazioni controller

fn assign_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new(tx("Assegnazioni controller", "Controller Assignments")).open(&mut open).default_size(if app.ctl.expert { [900.0, 560.0] } else { [460.0, 260.0] }).show(ctx, |ui| {
        ui.horizontal(|ui| {
            let can_easy = app.ctl.sel.first().and_then(|k| item(app, *k)).is_some_and(|a| matches!(a.class, Class::ChannelStrip { .. })) || app.ctl.last_touched.is_some();
            if ui.add(crate::theme::selb(ui, !app.ctl.expert, tx("Vista semplice", "Easy View"))).clicked() && can_easy {
                app.ctl.expert = false;
            }
            if ui.add(crate::theme::selb(ui, app.ctl.expert, tx("Vista esperto", "Expert View"))).clicked() {
                app.ctl.expert = true;
            }
            ui.separator();
            let total = n_global(app) + app.project.ctl_pinned.len();
            let cur = app.ctl.sel.first().copied();
            if crate::theme::btn(ui, "◀").on_hover_text(tx("Assegnazione precedente", "Previous assignment")).clicked() && total > 0 {
                app.ctl.sel = vec![cur.map(|k| k.saturating_sub(1)).unwrap_or(0)];
            }
            if crate::theme::btn(ui, "▶").on_hover_text(tx("Assegnazione successiva", "Next assignment")).clicked() && total > 0 {
                app.ctl.sel = vec![cur.map(|k| (k + 1).min(total - 1)).unwrap_or(0)];
            }
            ui.toggle_value(&mut app.ctl.link, tx("Collega", "Link")).on_hover_text(tx("Seleziona l'assegnazione dell'ultimo messaggio ricevuto", "Select the assignment matching the last received message"));
            let lm = app.ctl.learning;
            if ui.add(crate::theme::selb(ui, lm, tx("Modalità Apprendi", "Learn Mode")).shortcut_text(sc(app, Action::LearnControllerAssignment))).clicked() {
                if lm {
                    app.ctl.learning = false;
                } else {
                    start_learn_keep_view(app);
                }
            }
            if ui.add_enabled(!app.ctl.sel.is_empty(), crate::theme::btnw(ui, tx("Elimina", "Delete"))).clicked() {
                let s = app.ctl.sel.clone();
                remove_items(app, s);
            }
            crate::theme::menu_btn(ui, tx("Azioni", "Actions"), |ui| {
                let mut v = app.cs.ignore_notes_learning;
                if crate::theme::check_box(ui, &mut v, tx("Ignora le note MIDI durante l'apprendimento", "Ignore MIDI Notes While Learning")).changed() {
                    app.cs.ignore_notes_learning = v;
                    app.cs.save();
                }
                let mut p = app.cs.new_pinned;
                if crate::theme::check_box(ui, &mut p, tx("Le nuove assegnazioni delle tracce sono fisse alla traccia", "New Track Assignments Are Pinned to Track")).changed() {
                    app.cs.new_pinned = p;
                    app.cs.save();
                }
            });
        });
        if app.ctl.learning {
            ui.label(RichText::new(tx("Apprendi: seleziona un parametro e muovi il controllo sulla superficie.", "Learn: select a parameter and move the control on the surface.")).size(10.5).color(theme::ACCENT));
        }
        ui.separator();
        if app.ctl.expert {
            expert_view(app, ui);
        } else {
            easy_view(app, ui);
        }
    });
    if !open {
        app.ctl.assign_open = false;
        app.ctl.learning = false;
    }
    // Ctrl+L / Canc nella finestra.
    if app.ctl.assign_open && ctx.input(|i| i.key_pressed(egui::Key::Delete)) && !ctx.egui_wants_keyboard_input() && !app.ctl.sel.is_empty() {
        let s = app.ctl.sel.clone();
        remove_items(app, s);
    }
}

fn start_learn_keep_view(app: &mut SonoraApp) {
    let e = app.ctl.expert;
    start_learn(app);
    app.ctl.expert = e;
}

fn msg_text(app: &SonoraApp, a: &Assignment) -> String {
    let _ = app;
    if a.msg.is_empty() {
        if !a.osc_value.is_empty() {
            return format!("OSC {}", a.osc_value);
        }
        if !a.game_button.is_empty() {
            return format!("Game: {}", a.game_button);
        }
        return "—".into();
    }
    format!("{}  ({})", cs::format_msg(&a.msg), cs::describe_msg(&a.msg))
}

fn easy_view(app: &mut SonoraApp, ui: &mut Ui) {
    let Some(k) = app.ctl.sel.first().copied().filter(|k| item(app, *k).is_some()) else {
        ui.label(engine::tf!("Parametro: {}", "Parameter: {}", app.ctl.last_touched.map(|t| target_name(app, &t)).unwrap_or_else(|| "—".into())));
        ui.label(RichText::new(tx("Nessuna assegnazione selezionata.", "No assignment selected.")).color(theme::TEXT_DIM));
        return;
    };
    let Some(mut a) = item(app, k).cloned() else { return };
    let mut ch = false;
    egui::Grid::new("caeasy").num_columns(2).show(ui, |ui| {
        ui.label(tx("Parametro", "Parameter"));
        let pname = match &a.class {
            Class::ChannelStrip { param, strip, number } => {
                let g = app.cs.setup.group(0);
                resolve(app, *strip, *number, &g).map(|t| param_label(app, t, *param)).unwrap_or_else(|| param.label())
            }
            c => c.kind_label().to_string(),
        };
        ui.label(RichText::new(pname).strong());
        ui.end_row();
        if let Class::ChannelStrip { strip, number, .. } = &mut a.class {
            ui.label(tx("Striscia di canale", "Channel Strip"));
            ui.horizontal(|ui| {
                let mut s = if matches!(strip, StripSel::Selected) { 0 } else { 1 };
                if combo(ui, "easysel", &mut s, &[(0, tx("Traccia selezionata", "Selected track")), (1, tx("Numero", "Number"))]) {
                    *strip = if s == 0 { StripSel::Selected } else { StripSel::Index };
                    ch = true;
                }
                if *strip != StripSel::Selected {
                    let mut n = *number as i32 + 1;
                    if num(ui, &mut n, 1, 999) {
                        *number = (n - 1) as u32;
                        ch = true;
                    }
                }
            });
            ui.end_row();
        }
        ui.label(tx("Messaggio in ingresso", "Input message"));
        ui.label(RichText::new(msg_text(app, &a)).monospace());
        ui.end_row();
    });
    if ch {
        if let Some(x) = item_mut(app, k) {
            *x = a;
        }
        app.cs.save();
    }
}

fn class_menu(ui: &mut Ui, a: &mut Assignment) -> bool {
    let mut ch = false;
    let kinds: [(u8, &str); 7] = [(0, tx("Cambio di modalità", "Mode Change")), (1, tx("Globale", "Global")), (2, tx("Striscia di canale", "Channel Strip")), (3, tx("Tasto", "Key")), (4, tx("Comando da tastiera", "Key Command")), (5, tx("Gruppo superfici di controllo", "Control Surface Group")), (6, tx("Gruppo di automazione", "Automation Group"))];
    let mut cur = match a.class {
        Class::ModeChange { .. } => 0,
        Class::Global { .. } => 1,
        Class::ChannelStrip { .. } => 2,
        Class::Key { .. } => 3,
        Class::KeyCommand { .. } => 4,
        Class::CsGroup { .. } => 5,
        Class::AutomationGroup { .. } => 6,
    };
    if combo(ui, "cacls", &mut cur, &kinds) {
        a.class = match cur {
            0 => Class::ModeChange { mode: String::new(), how: ModeHow::Direct },
            1 => Class::Global { param: GlobalParam::Cycle, marker: 1 },
            2 => Class::default(),
            3 => Class::Key { key: String::new() },
            4 => Class::KeyCommand { command: String::new() },
            5 => Class::CsGroup { param: GroupParam::FaderBankCurrentView, bank: cs::BankType::GroupSetting },
            _ => Class::AutomationGroup { group: 0, param: 0 },
        };
        ch = true;
    }
    ch
}

fn strip_param_items(app: &SonoraApp, tid: Option<u64>) -> Vec<StripParam> {
    let mut v = vec![StripParam::Volume, StripParam::Pan, StripParam::Mute, StripParam::Solo, StripParam::RecArm, StripParam::Select, StripParam::AutoMode];
    let t = tid.and_then(|t| app.project.track(t));
    let ns = t.map(|t| t.sends.len()).unwrap_or(0).max(2);
    for k in 0..ns as u8 {
        v.push(StripParam::Send(k));
        v.push(StripParam::SendMute(k));
    }
    for k in 0..8 {
        v.push(StripParam::Smart(k));
    }
    if let Some(t) = t {
        for k in 0..engine::builtin_params(&t.instrument).len() as u8 {
            v.push(StripParam::Builtin(k));
        }
        for (slot, (uid, _)) in crate::automation::track_plugins(t).iter().enumerate() {
            for k in 0..app.plugins.params(*uid).len().min(64) as u16 {
                v.push(StripParam::Plugin(slot as u8, k));
            }
        }
    }
    for k in 0..engine::FX_PARAMS.len() as u8 {
        v.push(StripParam::Fx(k));
    }
    for b in 0..8 {
        for q in 0..engine::chaneq::PARAMS as u8 {
            v.push(StripParam::Eq(b, q));
        }
    }
    v
}

fn expert_view(app: &mut SonoraApp, ui: &mut Ui) {
    ui.columns(4, |cols| {
        // Zone.
        cols[0].label(RichText::new(tx("Zona", "Zone")).strong());
        let zones: Vec<String> = std::iter::once(String::new()).chain(app.cs.assign.zones.iter().map(|z| z.name.clone())).collect();
        egui::ScrollArea::vertical().id_salt("cazones").max_height(380.0).show(&mut cols[0], |ui| {
            for z in &zones {
                let label = if z.is_empty() { tx("Nessuna zona", "No Zone").to_string() } else { z.clone() };
                let r = crate::theme::sel_label(ui, app.ctl.sel_zone == *z, label);
                if r.clicked() {
                    app.ctl.sel_zone = z.clone();
                }
                if r.double_clicked() && !z.is_empty() {
                    app.ctl.rename = Some((true, z.clone(), z.clone()));
                }
            }
        });
        if cols[0].button("+").on_hover_text(tx("Nuova zona", "New zone")).clicked() {
            let n = (1..).map(|k| engine::tf!("Zona {}", "Zone {}", k)).find(|n| !app.cs.assign.zones.iter().any(|z| z.name == *n)).unwrap_or_default();
            app.cs.assign.zones.push(cs::Zone { name: n.clone(), ..Default::default() });
            app.ctl.sel_zone = n.clone();
            app.ctl.rename = Some((true, n.clone(), n));
            app.cs.save();
        }
        // Modalità.
        cols[1].label(RichText::new(tx("Modalità", "Mode")).strong());
        let zname = app.ctl.sel_zone.clone();
        let modes: Vec<String> = std::iter::once(String::new()).chain(app.cs.assign.zone(&zname).map(|z| z.modes.clone()).unwrap_or_default()).collect();
        let active = app.cs.assign.active_mode(&zname);
        egui::ScrollArea::vertical().id_salt("camodes").max_height(380.0).show(&mut cols[1], |ui| {
            for m in &modes {
                let label = if m.is_empty() { tx("Nessuna modalità", "No Mode").to_string() } else if *m == active { format!("● {m}") } else { m.clone() };
                let r = crate::theme::sel_label(ui, false, label);
                if r.clicked() && !m.is_empty() {
                    app.cs.assign.change_mode(&zname, m, ModeHow::Direct, 0);
                    app.cs.save();
                }
                if r.double_clicked() && !m.is_empty() {
                    app.ctl.rename = Some((false, m.clone(), m.clone()));
                }
            }
        });
        if cols[1].add_enabled(!zname.is_empty(), egui::Button::new("+")).on_hover_text(tx("Nuova modalità", "New mode")).clicked() {
            if let Some(z) = app.cs.assign.zones.iter_mut().find(|z| z.name == zname) {
                let n = (1..).map(|k| engine::tf!("Modalità {}", "Mode {}", k)).find(|n| !z.modes.contains(n)).unwrap_or_default();
                z.modes.push(n.clone());
                app.ctl.rename = Some((false, n.clone(), n));
            }
            app.cs.save();
        }
        // Rinomina (doppio clic).
        if let Some((is_zone, old, mut new)) = app.ctl.rename.clone() {
            let ui = &mut cols[1];
            let r = ui.text_edit_singleline(&mut new);
            if r.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if !new.is_empty() && new != old {
                    if is_zone {
                        for z in app.cs.assign.zones.iter_mut().filter(|z| z.name == old) {
                            z.name = new.clone();
                        }
                        for a in app.cs.assign.items.iter_mut().filter(|a| a.zone == old) {
                            a.zone = new.clone();
                        }
                        app.ctl.sel_zone = new.clone();
                    } else {
                        for z in app.cs.assign.zones.iter_mut().filter(|z| z.name == zname) {
                            for m in z.modes.iter_mut().filter(|m| **m == old) {
                                *m = new.clone();
                            }
                            if z.active == old {
                                z.active = new.clone();
                            }
                        }
                        for a in app.cs.assign.items.iter_mut().filter(|a| a.zone == zname && a.mode == old) {
                            a.mode = new.clone();
                        }
                    }
                    app.cs.save();
                }
                app.ctl.rename = None;
            } else {
                app.ctl.rename = Some((is_zone, old, new));
                r.request_focus();
            }
        }
        // Controllo/Parametro.
        cols[2].label(RichText::new(tx("Controllo / Parametro", "Control / Parameter")).strong());
        let total = n_global(app) + app.project.ctl_pinned.len();
        let g = app.cs.setup.group(0);
        egui::ScrollArea::vertical().id_salt("caitems").max_height(380.0).show(&mut cols[2], |ui| {
            for k in 0..total {
                let Some(a) = item(app, k).cloned() else { continue };
                if a.zone != zname && k < n_global(app) {
                    continue;
                }
                let pname = match &a.class {
                    Class::ChannelStrip { strip, number, param } => resolve(app, *strip, *number, &g).map(|t| param_label(app, t, *param)).unwrap_or_else(|| param.label()),
                    Class::KeyCommand { command } => Action::from_name(command).map(|x| x.label()).unwrap_or_default(),
                    Class::Global { param, .. } => param.label().into(),
                    Class::CsGroup { param, .. } => param.label(),
                    Class::ModeChange { mode, .. } => mode.clone(),
                    c => c.kind_label().into(),
                };
                let pin = if k >= n_global(app) { "📌 " } else { "" };
                let mode = if a.mode.is_empty() { String::new() } else { format!(" [{}]", a.mode) };
                let r = crate::theme::sel_label(ui, app.ctl.sel.contains(&k), format!("{pin}{}{mode} — {}", a.control, short(&pname, 22)));
                if r.clicked() {
                    if ui.input(|i| i.modifiers.command) {
                        if let Some(p) = app.ctl.sel.iter().position(|x| *x == k) {
                            app.ctl.sel.remove(p);
                        } else {
                            app.ctl.sel.push(k);
                        }
                    } else {
                        app.ctl.sel = vec![k];
                    }
                }
            }
        });
        if cols[2].button("+").on_hover_text(tx("Nuova assegnazione", "New assignment")).clicked() {
            let a = Assignment { zone: zname.clone(), mode: app.cs.assign.active_mode(&zname), ..Default::default() };
            app.cs.assign.items.push(a);
            app.ctl.sel = vec![app.cs.assign.items.len() - 1];
            app.cs.save();
        }
        // Parametri.
        egui::ScrollArea::vertical().id_salt("caparams").max_height(480.0).show(&mut cols[3], |ui| params_panel(app, ui));
    });
}

fn params_panel(app: &mut SonoraApp, ui: &mut Ui) {
    let Some(k) = app.ctl.sel.first().copied() else {
        ui.label(RichText::new(tx("Seleziona un'assegnazione", "Select an assignment")).color(theme::TEXT_DIM));
        return;
    };
    let Some(mut a) = item(app, k).cloned() else { return };
    let mut ch = false;
    let zname = a.zone.clone();
    let modes: Vec<String> = app.cs.assign.zone(&zname).map(|z| z.modes.clone()).unwrap_or_default();
    egui::Grid::new("caexp").num_columns(2).show(ui, |ui| {
        ui.label(tx("Nome controllo", "Control Name"));
        ch |= ui.text_edit_singleline(&mut a.control).changed();
        ui.end_row();
        ui.label(tx("Etichetta", "Label"));
        ch |= ui.text_edit_singleline(&mut a.label).on_hover_text(tx("@ + tipo + valore, es. Send@s# → Send1", "@ + type + value, e.g. Send@s# → Send1")).changed();
        ui.end_row();
        ui.label(tx("Gruppo Flip", "Flip Group"));
        ch |= ui.add(egui::DragValue::new(&mut a.flip_group).range(0..=99)).changed();
        ui.end_row();
        ui.label("");
        ch |= crate::theme::check_box(ui, &mut a.exclusive, tx("Esclusivo", "Exclusive")).changed();
        ui.end_row();
        ui.label(tx("Modalità", "Mode"));
        egui::ComboBox::from_id_salt("camode").selected_text(if a.mode.is_empty() { tx("Nessuna modalità", "No Mode").to_string() } else { a.mode.clone() }).show_ui(ui, |ui| {
            ch |= crate::theme::sel_value(ui, &mut a.mode, String::new(), tx("Nessuna modalità", "No Mode")).changed();
            for m in &modes {
                ch |= crate::theme::sel_value(ui, &mut a.mode, m.clone(), m).changed();
            }
        });
        ui.end_row();
        ui.label(tx("Classe", "Class"));
        ch |= class_menu(ui, &mut a);
        ui.end_row();
        let g = app.cs.setup.group(0);
        match &mut a.class {
            Class::ModeChange { mode, how } => {
                ui.label(tx("Modalità", "Mode"));
                egui::ComboBox::from_id_salt("camc").selected_text(mode.clone()).show_ui(ui, |ui| {
                    for m in &modes {
                        ch |= crate::theme::sel_value(ui, mode, m.clone(), m).changed();
                    }
                });
                ui.end_row();
                ui.label("");
                ch |= combo(ui, "camch", how, &[(ModeHow::Direct, tx("Diretto", "Direct")), (ModeHow::Toggle, tx("Alterna", "Toggle")), (ModeHow::Relative, tx("Relativo", "Relative")), (ModeHow::Rotate, tx("Ruota", "Rotate"))]);
                ui.end_row();
            }
            Class::Global { param, marker } => {
                ui.label(tx("Parametro", "Parameter"));
                let items: Vec<(GlobalParam, &str)> = GlobalParam::ALL.iter().map(|p| (*p, p.label())).collect();
                ch |= combo(ui, "cagp", param, &items);
                ui.end_row();
                if *param == GlobalParam::GoToMarker {
                    ui.label(tx("Marcatore", "Marker"));
                    ch |= ui.add(egui::DragValue::new(marker).range(1..=999)).changed();
                    ui.end_row();
                }
            }
            Class::ChannelStrip { strip, number, param } => {
                ui.label(tx("Striscia di canale", "Channel Strip"));
                let items: Vec<(StripSel, &str)> = StripSel::LIST.iter().map(|s| (*s, s.label())).collect();
                let mut s0 = if matches!(strip, StripSel::Pinned(_)) { StripSel::Pinned(0) } else { *strip };
                if combo(ui, "cass", &mut s0, &items) {
                    *strip = if let StripSel::Pinned(_) = s0 { StripSel::Pinned(app.selected_track.unwrap_or(0)) } else { s0 };
                    ch = true;
                }
                ui.end_row();
                if !matches!(strip, StripSel::Selected | StripSel::Pinned(_) | StripSel::Master) {
                    ui.label(tx("Numero", "Number"));
                    ch |= ui.add(egui::DragValue::new(number).range(0..=999)).changed();
                    ui.end_row();
                }
                let tid = resolve(app, *strip, *number, &g).or(app.selected_track);
                ui.label(tx("Parametro", "Parameter"));
                let items = strip_param_items(app, tid);
                let cur = tid.map(|t| param_label(app, t, *param)).unwrap_or_else(|| param.label());
                egui::ComboBox::from_id_salt("casp").width(190.0).selected_text(short(&cur, 28)).show_ui(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for p in items {
                            let l = tid.map(|t| param_label(app, t, p)).unwrap_or_else(|| p.label());
                            ch |= crate::theme::sel_value(ui, param, p, l).changed();
                        }
                    });
                });
                ui.end_row();
            }
            Class::Key { key } => {
                ui.label(tx("Tasto", "Key"));
                ch |= ui.text_edit_singleline(key).changed();
                ui.end_row();
            }
            Class::KeyCommand { command } => {
                ui.label(tx("Comando", "Command"));
                let cur = Action::from_name(command).map(|x| x.label()).unwrap_or_else(|| "—".into());
                let search = &mut app.ctl.cmd_search;
                egui::ComboBox::from_id_salt("cakc").width(220.0).selected_text(short(&cur, 30)).show_ui(ui, |ui| {
                    ui.text_edit_singleline(search);
                    let q = search.to_lowercase();
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for x in Action::all() {
                            let l = x.label();
                            if !q.is_empty() && !l.to_lowercase().contains(&q) {
                                continue;
                            }
                            if crate::theme::sel_label(ui, *command == format!("{x:?}"), l).clicked() {
                                *command = format!("{x:?}");
                                ch = true;
                            }
                        }
                    });
                });
                ui.end_row();
                ui.label("");
                if crate::theme::btn(ui, tx("Mostra", "Show")).clicked() {
                    if let Some(x) = Action::from_name(command) {
                        crate::keywin::request_select(ui.ctx(), x);
                        app.keys.open = true;
                    }
                }
                ui.end_row();
            }
            Class::CsGroup { param, bank } => {
                ui.label(tx("Parametro", "Parameter"));
                let mut list: Vec<GroupParam> = GroupParam::LIST.to_vec();
                list.extend((0..7).map(GroupParam::FaderBankFor));
                let labels: Vec<String> = list.iter().map(|p| p.label()).collect();
                let items: Vec<(GroupParam, &str)> = list.iter().zip(labels.iter()).map(|(p, l)| (*p, l.as_str())).collect();
                ch |= combo(ui, "cacg", param, &items);
                ui.end_row();
                ui.label(tx("Tipo di banco", "Bank Type"));
                ch |= combo(ui, "cabt", bank, &[(cs::BankType::GroupSetting, tx("Impostazione gruppo", "CS Group Setting")), (cs::BankType::ByOne, tx("Di uno", "By One")), (cs::BankType::ByBank, tx("Di un banco", "By Bank"))]);
                ui.end_row();
            }
            Class::AutomationGroup { group, param } => {
                ui.label(tx("Gruppo", "Group"));
                ch |= ui.add(egui::DragValue::new(group).range(0..=32)).changed();
                ui.end_row();
                ui.label(tx("Parametro", "Parameter"));
                ch |= combo(ui, "caag", param, &[(0, tx("Attivo", "Enabled")), (1, "Volume"), (2, "Pan")]);
                ui.end_row();
            }
        }
    });
    ui.separator();
    // Schede MIDI / OSC / Game controller.
    let tab_id = ui.scope_id().with("catab");
    let mut tab: u8 = ui.data(|d| d.get_temp(tab_id)).unwrap_or(0);
    ui.horizontal(|ui| {
        for (k, l) in [(0u8, "MIDI"), (1, "OSC"), (2, tx("Game controller", "Game Controller"))] {
            if ui.add(crate::theme::selb(ui, tab == k, l)).clicked() {
                tab = k;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(tab_id, tab));
    egui::Grid::new("catabg").num_columns(2).show(ui, |ui| match tab {
        0 => {
            ui.label(tx("Ingresso", "Input"));
            let mut ports = app.midi.port_names.clone();
            ports.push("Caps Lock Keyboard".into());
            if port_combo(ui, "cain", &mut a.input, &ports) {
                // Cambia la porta di tutte le assegnazioni con la stessa porta (e del dispositivo).
                let old = item(app, k).map(|x| x.input.clone()).unwrap_or_default();
                if !old.is_empty() {
                    for x in app.cs.assign.items.iter_mut().filter(|x| x.input == old) {
                        x.input = a.input.clone();
                    }
                    for d in app.cs.setup.devices.iter_mut().filter(|d| d.in_port == old) {
                        d.in_port = a.input.clone();
                    }
                }
                ch = true;
            }
            ui.end_row();
            ui.label(tx("Cambio valore", "Value Change"));
            let id = ui.scope_id().with(("camsg", k));
            let mut txt: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| cs::format_msg(&a.msg));
            let r = ui.text_edit_singleline(&mut txt);
            if r.changed() {
                if let Some(m) = cs::parse_msg(&txt) {
                    a.msg = m;
                    ch = true;
                }
            }
            if r.has_focus() {
                ui.data_mut(|d| d.insert_temp(id, txt));
            } else {
                ui.data_mut(|d| d.remove::<String>(id));
            }
            ui.end_row();
            ui.label("");
            ui.label(RichText::new(cs::describe_msg(&a.msg)).size(10.0).color(theme::TEXT_DIM));
            ui.end_row();
            ui.label(tx("Lo7 min/max", "Lo7 Min/Max"));
            ui.horizontal(|ui| {
                ch |= ui.add(egui::DragValue::new(&mut a.lo_min).range(0..=16383)).changed();
                ch |= ui.add(egui::DragValue::new(&mut a.lo_max).range(0..=16383)).changed();
                ch |= crate::theme::check_box(ui, &mut a.only_minmax, tx("Solo", "Only")).changed();
            });
            ui.end_row();
            ui.label(tx("Formato", "Format"));
            ch |= combo(ui, "cafmt", &mut a.format, &[(cs::NegFormat::Unsigned, tx("Senza segno", "Unsigned")), (cs::NegFormat::TwosComplement, tx("Complemento a 2", "2's complement")), (cs::NegFormat::OnesComplement, tx("Complemento a 1", "1's complement")), (cs::NegFormat::SignMagnitude, tx("Segno e modulo", "Sign Magnitude"))]);
            ui.end_row();
            ui.label(tx("Tocco/Rilascio", "Touch/Release"));
            let mut t = cs::format_msg(&a.touch);
            if ui.text_edit_singleline(&mut t).changed() {
                if let Some(m) = cs::parse_msg(&t) {
                    a.touch = m;
                    ch = true;
                }
            }
            ui.end_row();
        }
        1 => {
            for (l, v) in [(tx("Valore", "Value"), &mut a.osc_value), (tx("Tocco/Rilascio", "Touch/Release"), &mut a.osc_touch), (tx("Etichetta", "Label"), &mut a.osc_label), (tx("Testo del valore", "Value String"), &mut a.osc_value_str)] {
                ui.label(l);
                ch |= ui.text_edit_singleline(v).changed();
                ui.end_row();
            }
        }
        _ => {
            ui.label(tx("Pulsante", "Button"));
            egui::ComboBox::from_id_salt("cagb").selected_text(if a.game_button.is_empty() { "—".to_string() } else { a.game_button.clone() }).show_ui(ui, |ui| {
                ch |= crate::theme::sel_value(ui, &mut a.game_button, String::new(), "—").changed();
                for (_, n) in cs::GAME_BUTTONS {
                    ch |= crate::theme::sel_value(ui, &mut a.game_button, n.to_string(), n).changed();
                }
            });
            ui.end_row();
            if !cfg!(windows) {
                ui.label("");
                ui.label(RichText::new(tx("Game controller disponibile solo su Windows (XInput).", "Game controller available on Windows only (XInput).")).size(10.0).color(theme::TEXT_DIM));
                ui.end_row();
            }
        }
    });
    ui.separator();
    ui.label(RichText::new(tx("Valore", "Value")).strong());
    egui::Grid::new("caval").num_columns(2).show(ui, |ui| {
        ui.label(tx("Minimo", "Minimum"));
        ch |= ui.add(egui::Slider::new(&mut a.min, 0.0..=1.0)).changed();
        ui.end_row();
        ui.label(tx("Massimo", "Maximum"));
        ch |= ui.add(egui::Slider::new(&mut a.max, 0.0..=1.0)).changed();
        ui.end_row();
        ui.label(tx("Moltiplica", "Multiply"));
        ch |= ui.add(egui::DragValue::new(&mut a.multiply).speed(0.01).range(-100.0..=100.0)).changed();
        ui.end_row();
        ui.label(tx("Modalità", "Mode"));
        let items: Vec<(ValueMode, &str)> = ValueMode::ALL.iter().map(|m| (*m, m.label())).collect();
        ch |= combo(ui, "cavm", &mut a.vmode, &items);
        ui.end_row();
        ui.label(tx("Risoluzione", "Resolution"));
        ui.horizontal(|ui| {
            ch |= ui.add_enabled(!a.global_res, egui::DragValue::new(&mut a.resolution).range(1..=16384)).changed();
            ch |= crate::theme::check_box(ui, &mut a.global_res, tx("Usa risoluzione globale", "Use Global Resolution")).changed();
        });
        ui.end_row();
        ui.label("");
        let rep_ok = a.class.allows_repeat(a.vmode);
        ch |= ui.add_enabled(rep_ok, egui::Checkbox::new(&mut a.key_repeat, tx("Ripetizione tasto", "Key Repeat"))).changed();
        ui.end_row();
    });
    ui.label(RichText::new("Feedback").strong());
    egui::Grid::new("cafb").num_columns(2).show(ui, |ui| {
        ui.label(tx("Formato", "Format"));
        let items: Vec<(Feedback, &str)> = Feedback::ALL.iter().map(|f| (*f, f.label())).collect();
        ch |= combo(ui, "cafbf", &mut a.feedback, &items);
        ui.end_row();
        ui.label("");
        ch |= crate::theme::check_box(ui, &mut a.text_feedback, tx("Feedback testo", "Text Feedback")).changed();
        ui.end_row();
        ui.label("");
        ch |= crate::theme::check_box(ui, &mut a.local_feedback, tx("Feedback locale (fader/manopola)", "Local Feedback (Fader/Knob)")).changed();
        ui.end_row();
    });
    if ch {
        // Le modifiche con più assegnazioni selezionate valgono per la prima.
        let pinned_target = matches!(a.class, Class::ChannelStrip { strip: StripSel::Pinned(_), .. });
        if k < n_global(app) && pinned_target {
            app.cs.assign.items.remove(k);
            app.project.ctl_pinned.push(a);
            app.ctl.sel = vec![n_global(app) + app.project.ctl_pinned.len() - 1];
        } else if let Some(x) = item_mut(app, k) {
            *x = a;
        }
        app.cs.save();
    }
}

/// Finestra Comandi da tastiera ▸ Superficie di controllo: Apprendi nuova assegnazione / Elimina.
/// Colonna «Superficie di controllo» della finestra Comandi da tastiera (Logic 13): controlli della
/// superficie assegnati al comando, separati da virgole.
pub fn key_assignment_label(app: &SonoraApp, a: Action) -> String {
    let name = format!("{a:?}");
    app.cs.assign.items.iter().filter(|x| matches!(&x.class, Class::KeyCommand { command } if *command == name)).map(|x| x.control.clone()).collect::<Vec<_>>().join(", ")
}

pub fn keywin_section(app: &mut SonoraApp, ui: &mut Ui, sel: &[Action]) {
    let first = sel.first().copied();
    let learning = app.ctl.key_learn.is_some();
    if ui.add_enabled(first.is_some() || learning, crate::theme::selb(ui, learning, tx("Impara nuova assegnazione", "Learn New Assignment"))).clicked() {
        app.ctl.key_learn = if learning { None } else { first };
    }
    if learning {
        ui.label(RichText::new(tx("Premi (o rilascia) il pulsante sulla superficie.", "Press (or release) the button on the surface.")).size(10.5).color(theme::ACCENT));
    }
    let names: Vec<String> = sel.iter().map(|a| format!("{a:?}")).collect();
    let assigned: Vec<usize> = (0..app.cs.assign.items.len()).filter(|k| matches!(&app.cs.assign.items[*k].class, Class::KeyCommand { command } if names.contains(command))).collect();
    for k in &assigned {
        let a = &app.cs.assign.items[*k];
        ui.label(RichText::new(format!("{} — {}", a.control, cs::format_msg(&a.msg))).monospace().size(10.5));
    }
    if ui.add_enabled(!assigned.is_empty(), crate::theme::btnw(ui, tx("Elimina assegnazione", "Delete Assignment"))).clicked() {
        remove_items(app, assigned);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_routes_messages() {
        let tap: Tap = Default::default();
        // Nessuna regola: passa alle tracce.
        assert!(!tap_push(&tap, 0, &[0xB0, 7, 100]));
        // Porta di una superficie: consumato e accodato.
        tap.lock().unwrap().ports = vec![1];
        assert!(tap_push(&tap, 1, &[0x80, 0x5E, 0]));
        assert_eq!(tap.lock().unwrap().inbox.last().unwrap().1, vec![0x90, 0x5E, 0]);
        // Messaggio assegnato.
        tap.lock().unwrap().sigs = vec![(None, 0xB0, Some(7))];
        assert!(tap_push(&tap, 0, &[0xB0, 7, 1]));
        assert!(!tap_push(&tap, 0, &[0xB0, 8, 1]));
        // Apprendimento: le note passano se ignorate.
        {
            let mut t = tap.lock().unwrap();
            t.learning = true;
            t.ignore_notes = true;
        }
        assert!(!tap_push(&tap, 0, &[0x90, 60, 100]));
        assert!(tap_push(&tap, 0, &[0xB0, 20, 1]));
        // Ignora tutte le superfici.
        tap.lock().unwrap().bypass = true;
        assert!(!tap_push(&tap, 1, &[0x90, 0x5E, 0x7F]));
        // SysEx Mackie in coda, altri no.
        let n = tap.lock().unwrap().inbox.len();
        tap_sys(&tap, 0, &[0xF0, 0, 0, 0x66, 0x14, 0x01, 0xF7]);
        tap_sys(&tap, 0, &[0xF0, 0x7F, 0x7F, 0x06, 0x02, 0xF7]);
        assert_eq!(tap.lock().unwrap().inbox.len(), n + 1);
    }

    #[test]
    fn surface_touch_for_automation() {
        let mut c = CtlState::default();
        // Encoder: toccato per 0,5 s dall'ultimo movimento.
        c.touch(1, AutoParam::Pan, 10.5);
        c.touch(1, AutoParam::Pan, 10.7);
        assert_eq!(c.moved, vec![(1, AutoParam::Pan)]);
        assert_eq!(c.held_at(10.6), vec![(1, AutoParam::Pan)]);
        assert!(c.held_at(10.8).is_empty());
        // Fader con il tocco: fino al rilascio.
        c.touch(2, AutoParam::Volume, f64::INFINITY);
        assert_eq!(c.held_at(1e9), vec![(2, AutoParam::Volume)]);
        c.release(2, AutoParam::Volume, 5.0);
        assert!(c.held_at(6.0).is_empty());
    }

    #[test]
    fn lcd_modal_text() {
        let c: Vec<char> = "Hello".chars().collect();
        assert_eq!(modal_top(&c, 0).len(), 56);
        assert!(modal_top(&c, 1).starts_with("ello"));
    }

    #[test]
    fn feedback_message_and_short_names() {
        let a = Assignment { msg: vec![Tok::B(0xB0), Tok::B(7), Tok::Lo7], ..Default::default() };
        assert_eq!(feedback_msg(&a, 1.0), vec![0xB0, 7, 127]);
        let p = Assignment { msg: vec![Tok::B(0xE0), Tok::Lo7, Tok::Hi7], ..Default::default() };
        assert_eq!(feedback_msg(&p, 1.0), vec![0xE0, 0x7F, 0x7F]);
        assert_eq!(short("Kick", 6), "Kick");
        assert!(short("Electric Piano", 6).len() <= 6);
    }
}

// =====================================================================================
// Controller a griglia (Live Loops)
// =====================================================================================

/// Tracce e scene controllate dalla griglia: offset tracce = banco dei fader del gruppo,
/// offset scene = Offset scene Live Loops del dispositivo + Banco colonne Live Loops del gruppo.
fn grid_offsets(app: &SonoraApp, d: &Device) -> (Vec<u64>, u32, u32) {
    let g = app.cs.setup.group(group_of(app, d));
    let tracks: Vec<u64> = app.project.tracks.iter().filter(|t| !t.folder && t.channel_of.is_none()).map(|t| t.id).collect();
    (tracks, g.bank_tracks.max(0) as u32, d.scene_offset + g.ll_column.max(0) as u32)
}

fn grid_event(app: &mut SonoraApp, d: &Device, e: cs::grid::In) {
    use cs::grid::In;
    let (tracks, toff, soff) = grid_offsets(app, d);
    let gi = group_of(app, d);
    let orient = d.special.orientation;
    match e {
        In::Pad { x, y, down: true } => {
            let (ti, si) = cs::grid::cell_of(x, y, orient, toff, soff);
            if let Some(tid) = tracks.get(ti as usize).copied() {
                crate::liveloops::ensure_scenes(app);
                if (si as usize) < app.project.live_grid.scenes.len() {
                    crate::liveloops::trigger_cell(app, si as usize, tid);
                }
            }
        }
        In::Side { row, down: true } => {
            // Orientamento 0: pulsanti laterali = scene; 1: arresto della traccia della riga.
            if orient == 0 {
                let s = (soff + row as u32) as usize;
                if s < app.project.live_grid.scenes.len() {
                    crate::liveloops::trigger_scene(app, s);
                }
            } else if let Some(tid) = tracks.get((toff + row as u32) as usize).copied() {
                crate::liveloops::stop_track(app, tid);
            }
        }
        In::Bottom { k, down: true } => {
            if orient == 0 {
                if let Some(tid) = tracks.get((toff + k as u32) as usize).copied() {
                    crate::liveloops::stop_track(app, tid);
                }
            } else {
                let s = (soff + k as u32) as usize;
                if s < app.project.live_grid.scenes.len() {
                    crate::liveloops::trigger_scene(app, s);
                }
            }
        }
        In::Top { k, down: true } => {
            // Frecce: su/giù/sinistra/destra spostano scene e tracce di uno; l'ultimo ferma tutto.
            let g = app.cs.setup.group_mut(gi);
            // Orientamento 0: su/giù = scene, sinistra/destra = tracce; 1: il contrario.
            let (scene_keys, track_keys) = if orient == 0 { ((0, 1), (2, 3)) } else { ((2, 3), (0, 1)) };
            match k {
                k if k == scene_keys.0 => g.ll_column = (g.ll_column - 1).max(0),
                k if k == scene_keys.1 => g.ll_column += 1,
                k if k == track_keys.0 => g.bank_tracks = (g.bank_tracks - 1).max(0),
                k if k == track_keys.1 => g.bank_tracks += 1,
                7 => crate::liveloops::stop_all(app),
                _ => {}
            }
            app.cs.save();
        }
        _ => {}
    }
}

/// Stato della cella per i LED della griglia.
fn cell_state(app: &SonoraApp, scene: usize, tid: u64) -> cs::grid::Cell {
    use cs::grid::Cell;
    let has = app.project.live_grid.scenes.get(scene).and_then(|s| s.cells.get(&tid)).is_some_and(|c| c.content.is_some());
    if app.ll_rec.is_some_and(|r| r.0 == scene && r.1 == tid) {
        return Cell::Recording;
    }
    let lp = app.ll_play.get(&tid);
    if app.ll_queue.contains(&(scene, tid)) || lp.is_some_and(|lp| lp.next.is_some_and(|n| n.0 == scene)) {
        return Cell::Queued;
    }
    if lp.is_some_and(|lp| lp.scene == scene && lp.stop.is_none()) {
        return Cell::Playing;
    }
    if has { Cell::Stopped } else { Cell::Empty }
}

fn grid_feedback(app: &mut SonoraApp, d: &Device) {
    let (tracks, toff, soff) = grid_offsets(app, d);
    let ns = app.project.live_grid.scenes.len();
    for y in 0..8u8 {
        for x in 0..8u8 {
            let (ti, si) = cs::grid::cell_of(x, y, d.special.orientation, toff, soff);
            let st = match tracks.get(ti as usize) {
                Some(tid) if (si as usize) < ns => cell_state(app, si as usize, *tid),
                _ => cs::grid::Cell::Empty,
            };
            send_cached(app, d, format!("g{x}.{y}"), cs::grid::pad_led(x, y, st));
        }
        // Pulsanti delle scene accesi se la scena esiste (verdi se attiva).
        let s = (soff + y as u32) as usize;
        let col = if d.special.orientation != 0 { 5 } else if s >= ns { 0 } else if app.project.live_grid.active_scene == s { 21 } else { 13 };
        send_cached(app, d, format!("gs{y}"), cs::grid::button_led(cs::grid::side_cc(y), col));
    }
}

// =====================================================================================
// Mappa OSC predefinita
// =====================================================================================

fn osc_default(app: &mut SonoraApp, ctx: &egui::Context, d: &Device, c: cs::oscmap::Cmd, v: f32) {
    use cs::oscmap::{Cmd, Strip};
    let on = v > 0.5;
    let gi = group_of(app, d);
    match c {
        Cmd::Play if on => {
            if !app.playing() {
                app.toggle_play();
            }
        }
        Cmd::Stop if on => app.stop(),
        Cmd::Record if on => app.toggle_record(),
        Cmd::Cycle if on => app.run_action(ctx, Action::Cycle),
        Cmd::Rewind if on => app.run_action(ctx, Action::PrevBar),
        Cmd::Forward if on => app.run_action(ctx, Action::NextBar),
        Cmd::BankLeft | Cmd::BankRight if on => {
            let g = app.cs.setup.group_mut(gi);
            let b = g.current_bank() + if matches!(c, Cmd::BankLeft) { -8 } else { 8 };
            g.set_current_bank(b.max(0));
            app.cs.save();
        }
        Cmd::MasterVolume => set_frac(app, MASTER, StripParam::Volume, v),
        Cmd::Strip { n, what } => {
            let Some(tid) = strip_track(app, d, n) else { return };
            let p = match what {
                Strip::Volume => StripParam::Volume,
                Strip::Pan => StripParam::Pan,
                Strip::Mute => StripParam::Mute,
                Strip::Solo => StripParam::Solo,
                Strip::Rec => StripParam::RecArm,
                Strip::Select => StripParam::Select,
                Strip::Send(k) => StripParam::Send(k),
            };
            set_frac(app, tid, p, v);
        }
        _ => {}
    }
}

fn osc_send(app: &mut SonoraApp, d: &Device, key: String, m: Vec<u8>) {
    let rt = app.ctl.rt.entry(d.id).or_default();
    if rt.sent.get(&key) == Some(&m) {
        return;
    }
    rt.sent.insert(key, m.clone());
    if let Some(s) = &rt.sock {
        let _ = s.send_to(&m, (d.special.host.as_str(), d.special.osc_out));
    }
}

fn osc_default_feedback(app: &mut SonoraApp, d: &Device) {
    use cs::oscmap::{strip_path, Strip};
    use osc::Arg;
    let g = app.cs.setup.group(group_of(app, d));
    for n in 0..8u8 {
        let tid = strip_track(app, d, n);
        let name = tid.map(|t| track_label(app, t, g.name_with_number)).unwrap_or_default();
        osc_send(app, d, format!("on{n}"), osc::encode(&format!("/track/{}/name", n + 1), &[Arg::S(name)]));
        for what in [Strip::Volume, Strip::Pan, Strip::Mute, Strip::Solo, Strip::Rec, Strip::Select] {
            let p = match what {
                Strip::Volume => StripParam::Volume,
                Strip::Pan => StripParam::Pan,
                Strip::Mute => StripParam::Mute,
                Strip::Solo => StripParam::Solo,
                Strip::Rec => StripParam::RecArm,
                _ => StripParam::Select,
            };
            let (f, text) = tid.and_then(|t| get_frac(app, t, p)).unwrap_or_default();
            let path = strip_path(n, what);
            osc_send(app, d, format!("o{path}"), osc::encode(&path, &[Arg::F(f)]));
            if matches!(what, Strip::Volume | Strip::Pan) {
                osc_send(app, d, format!("o{path}/str"), osc::encode(&format!("{path}/str"), &[Arg::S(text)]));
            }
        }
    }
    let mv = master_frac(app);
    osc_send(app, d, "omaster".into(), osc::encode("/master/volume", &[Arg::F(mv)]));
    let (play, rec, cyc) = (app.playing(), app.recording(), app.project.loop_enabled);
    for (path, on) in [("/transport/play", play), ("/transport/record", rec), ("/transport/cycle", cyc)] {
        osc_send(app, d, format!("o{path}"), osc::encode(path, &[Arg::F(on as u8 as f32)]));
    }
    let pos = app.position().max(0.0);
    let beats = app.project.format_position(pos as u64);
    let smpte = crate::syncui::smpte_text(&app.project, pos, true);
    osc_send(app, d, "obeats".into(), osc::encode("/time/beats", &[Arg::S(beats)]));
    osc_send(app, d, "osmpte".into(), osc::encode("/time/smpte", &[Arg::S(smpte)]));
}

// =====================================================================================
// Barre delle superfici e dialoghi sull'LCD
// =====================================================================================

/// Tracce controllate da ogni dispositivo (strisce del banco), con il colore del dispositivo.
fn compute_bars(app: &mut SonoraApp) {
    let mut m: HashMap<u64, Vec<[u8; 3]>> = HashMap::new();
    for d in app.cs.setup.devices.clone() {
        let ids: Vec<u64> = match d.protocol {
            Protocol::Generic | Protocol::RecLight => app.selected_track.into_iter().filter(|_| d.protocol == Protocol::Generic).collect(),
            Protocol::Grid => {
                let (t, off, _) = grid_offsets(app, &d);
                t.into_iter().skip(off as usize).take(8).collect()
            }
            _ => (0..d.protocol.faders().min(8) as u8).filter_map(|ch| strip_track(app, &d, ch)).collect(),
        };
        for id in ids {
            let v = m.entry(id).or_default();
            if !v.contains(&d.color) {
                v.push(d.color);
            }
        }
    }
    app.ctl.bars = m;
}

/// Disegna le barre colorate delle superfici: verticale a sinistra (tracce) o orizzontale in alto (mixer).
pub fn paint_bar(app: &SonoraApp, p: &egui::Painter, tid: u64, rect: egui::Rect, horizontal: bool) {
    if !app.cs.show_bars {
        return;
    }
    let Some(cols) = app.ctl.bars.get(&tid) else { return };
    for (k, c) in cols.iter().enumerate() {
        let col = egui::Color32::from_rgb(c[0], c[1], c[2]);
        let r = if horizontal {
            egui::Rect::from_min_size(rect.min + egui::vec2(0.0, k as f32 * 3.0), egui::vec2(rect.width(), 3.0))
        } else {
            egui::Rect::from_min_size(rect.min + egui::vec2(k as f32 * 3.0, 0.0), egui::vec2(3.0, rect.height()))
        };
        p.rect_filled(r, 0.0, col);
    }
}

/// Voce di menu Vista ▸ Barre superfici di controllo.
pub fn bars_menu_item(app: &mut SonoraApp, ui: &mut Ui) {
    let on = app.cs.show_bars;
    if ui.add(crate::theme::selb(ui, on, tx("Barre superfici di controllo", "Control Surface Bars"))).clicked() {
        app.cs.show_bars = !on;
        app.cs.save();
        ui.close();
    }
}

/// Pubblica una finestra di dialogo modale sull'LCD delle superfici; restituisce il pulsante
/// premuto sulla superficie (indice in `buttons`). Da chiamare a ogni fotogramma in cui il dialogo è visibile.
pub fn modal(app: &mut SonoraApp, key: &str, text: &str, buttons: &[&str], default: usize, cancel: Option<usize>) -> Option<usize> {
    app.ctl.modal_seen = true;
    let same = app.ctl.modal.as_ref().is_some_and(|m| m.key == key && m.text == text);
    if !same {
        app.ctl.modal = Some(LcdModal { key: key.into(), text: text.into(), buttons: buttons.iter().map(|b| b.to_string()).collect(), default, cancel, since: now(), scroll: 0, manual: false });
    }
    match app.ctl.modal_answer.take() {
        Some((k, b)) if k == key => Some(b),
        other => {
            app.ctl.modal_answer = other;
            None
        }
    }
}

/// Righe dell'LCD per il dialogo: il testo in alto (scorre dopo 3 s se non entra), i pulsanti in basso.
fn modal_lines(app: &mut SonoraApp) -> Option<(String, String)> {
    let m = app.ctl.modal.as_mut()?;
    let chars: Vec<char> = m.text.chars().map(|c| if c.is_ascii() { c } else { '?' }).collect();
    if !m.manual && chars.len() > 56 {
        let t = now() - m.since;
        if t > 3.0 {
            m.scroll = (((t - 3.0) / 0.25) as usize) % (chars.len() - 55);
        }
    }
    Some((modal_top(&chars, m.scroll), mcu::strip_line(&m.buttons)))
}

fn modal_top(chars: &[char], scroll: usize) -> String {
    let s: String = chars.iter().skip(scroll).take(56).collect();
    format!("{s:<56}")
}

// ---- Finestre native (bloccanti): avviso sull'LCD

/// Uscite delle superfici con LCD (coda SysEx, porta, id Mackie) aggiornate a ogni fotogramma,
/// per avvisare quando si apre una finestra nativa che blocca l'interfaccia.
static LCD_OUT: std::sync::Mutex<Vec<(Arc<Mutex<Vec<(u16, Vec<u8>)>>>, u16, u8)>> = std::sync::Mutex::new(Vec::new());
static LCD_DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn update_lcd_out(app: &SonoraApp) {
    let v: Vec<_> = app.cs.setup.devices.iter().filter_map(|d| Some((app.midi_out.sysex.clone(), out_index(app, &d.out_port)?, d.protocol.mcu_id()?))).collect();
    if let Ok(mut g) = LCD_OUT.lock() {
        *g = v;
    }
}

fn lcd_notice(text: &str) {
    if let Ok(g) = LCD_OUT.lock() {
        for (q, port, id) in g.iter() {
            if let Ok(mut q) = q.lock() {
                q.push((*port, mcu::lcd(*id, 0, &format!("{text:<56}"))));
                q.push((*port, mcu::lcd(*id, 56, &format!("{:<56}", ""))));
            }
        }
        if !g.is_empty() {
            LCD_DIRTY.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

/// `rfd::FileDialog::new()` con l'avviso sull'LCD (come in Logic: le finestre di selezione file
/// si usano con mouse e tastiera).
pub fn file_dialog() -> rfd::FileDialog {
    lcd_notice("There is a file select dialog on the screen");
    rfd::FileDialog::new()
}

// =====================================================================================
// Controller con integrazione DAW dei produttori (Komplete Kontrol, Launchkey, APC)
// =====================================================================================

fn daw_rel(app: &mut SonoraApp, tid: u64, p: StripParam, v: cs_daw::Val) {
    let f = match v {
        cs_daw::Val::Abs(f) => f,
        cs_daw::Val::Rel(d) => get_frac(app, tid, p).map(|x| x.0).unwrap_or(0.0) + d,
    };
    set_frac(app, tid, p, f.clamp(0.0, 1.0));
}

fn daw_toggle(app: &mut SonoraApp, tid: u64, p: StripParam) {
    let on = get_frac(app, tid, p).is_some_and(|x| x.0 > 0.5);
    set_frac(app, tid, p, if on { 0.0 } else { 1.0 });
}

/// Banco del gruppo spostato in modo da contenere la traccia selezionata (come in ReaKontrol).
fn daw_follow_selection(app: &mut SonoraApp, d: &Device) {
    let gi = group_of(app, d);
    let g = app.cs.setup.group(gi);
    let Some(sel) = app.selected_track else { return };
    if let Some(i) = strips(app, &g).iter().position(|t| *t == sel) {
        let b = (i as i32 / 8) * 8 - d.fader_bank_offset as i32;
        if b.max(0) != g.current_bank() {
            app.cs.setup.group_mut(gi).set_current_bank(b.max(0));
        }
    }
}

fn daw_event(app: &mut SonoraApp, ctx: &egui::Context, d: &Device, c: cs_daw::Cmd) {
    use cs_daw::Cmd;
    let gi = group_of(app, d);
    match c {
        Cmd::Hello(_) => {
            for m in cs_daw::kk::after_hello() {
                send(app, &d.out_port, m);
            }
            app.ctl.rt.entry(d.id).or_default().sent.clear();
        }
        Cmd::Goodbye => {}
        Cmd::Play => app.toggle_play(),
        Cmd::Restart => {
            app.run_action(ctx, Action::ToStart);
            if !app.playing() {
                app.toggle_play();
            }
        }
        Cmd::Record => app.toggle_record(),
        Cmd::CountIn => app.run_action(ctx, Action::CountIn),
        Cmd::Stop => app.stop(),
        Cmd::Loop => app.run_action(ctx, Action::Cycle),
        Cmd::Metronome => app.run_action(ctx, Action::Metronome),
        Cmd::TapTempo => {
            let mut b = app.project.bpm;
            app.tap_tempo_into(&mut b);
            app.project.bpm = b;
        }
        Cmd::SetTempo(b) => app.project.bpm = b.clamp(5.0, 990.0),
        Cmd::Undo => app.run_action(ctx, Action::Undo),
        Cmd::Redo => app.run_action(ctx, Action::Redo),
        Cmd::Quantize => app.run_action(ctx, Action::Quantize),
        Cmd::Capture => app.run_action(ctx, Action::CaptureRecording),
        Cmd::NavTrack(k) => {
            app.run_action(ctx, if k < 0 { Action::PrevTrack } else { Action::NextTrack });
            daw_follow_selection(app, d);
        }
        Cmd::NavBank(k) => {
            if d.protocol.live_grid() && d.protocol != Protocol::KompleteKontrol {
                let g = app.cs.setup.group_mut(gi);
                g.bank_tracks = (g.bank_tracks + k as i32).max(0);
            } else {
                let g = app.cs.setup.group_mut(gi);
                let b = g.current_bank() + 8 * k as i32;
                g.set_current_bank(b.max(0));
            }
            app.cs.save();
        }
        Cmd::NavMarker(k) => app.run_action(ctx, if k < 0 { Action::PrevMarker } else { Action::NextMarker }),
        Cmd::MoveTransport(k) => app.run_action(ctx, if k < 0 { Action::PrevBar } else { Action::NextBar }),
        Cmd::NavScene(k) => {
            let g = app.cs.setup.group_mut(gi);
            g.ll_column = (g.ll_column + k as i32).max(0);
            app.cs.save();
        }
        Cmd::StripVolume(n, v) => {
            if let Some(t) = strip_track(app, d, n) {
                daw_rel(app, t, StripParam::Volume, v);
            }
        }
        Cmd::StripPan(n, v) => {
            if let Some(t) = strip_track(app, d, n) {
                daw_rel(app, t, StripParam::Pan, v);
            }
        }
        Cmd::StripMute(n) | Cmd::StripSolo(n) | Cmd::StripArm(n) => {
            let p = match c {
                Cmd::StripMute(_) => StripParam::Mute,
                Cmd::StripSolo(_) => StripParam::Solo,
                _ => StripParam::RecArm,
            };
            if let Some(t) = strip_track(app, d, n) {
                daw_toggle(app, t, p);
            }
        }
        Cmd::StripSelect(n) => {
            if let Some(t) = strip_track(app, d, n) {
                set_frac(app, t, StripParam::Select, 1.0);
            }
        }
        Cmd::StripStop(n) => {
            let (tracks, toff, _) = grid_offsets(app, d);
            if let Some(t) = tracks.get((toff + n as u32) as usize).copied() {
                crate::liveloops::stop_track(app, t);
            }
        }
        Cmd::SelVolume(v) | Cmd::SelPan(v) => {
            let p = if matches!(c, Cmd::SelVolume(_)) { StripParam::Volume } else { StripParam::Pan };
            if let Some(t) = app.selected_track {
                daw_rel(app, t, p, v);
            }
        }
        Cmd::SelMute | Cmd::SelSolo => {
            let p = if c == Cmd::SelMute { StripParam::Mute } else { StripParam::Solo };
            if let Some(t) = app.selected_track {
                daw_toggle(app, t, p);
            }
        }
        Cmd::MasterVolume(v) => daw_rel(app, MASTER, StripParam::Volume, v),
        Cmd::Pad(x, y) => {
            let (tracks, toff, soff) = grid_offsets(app, d);
            if let Some(tid) = tracks.get((toff + x as u32) as usize).copied() {
                crate::liveloops::ensure_scenes(app);
                let si = (soff + y as u32) as usize;
                if si < app.project.live_grid.scenes.len() {
                    crate::liveloops::trigger_cell(app, si, tid);
                }
            }
        }
        Cmd::SceneLaunch(k) => {
            let (_, _, soff) = grid_offsets(app, d);
            let s = (soff + k as u32) as usize;
            if s < app.project.live_grid.scenes.len() {
                crate::liveloops::trigger_scene(app, s);
            }
        }
        Cmd::StopAll => crate::liveloops::stop_all(app),
    }
}

/// Stato di Sonora per il feedback dei controller DAW.
fn daw_state(app: &mut SonoraApp, d: &Device, kind: cs_daw::Kind) -> cs_daw::Fb {
    use cs_daw::{Cell, StripFb};
    let g = app.cs.setup.group(group_of(app, d));
    let all = strips(app, &g);
    let start = g.current_bank().max(0) as usize + d.fader_bank_offset as usize;
    let mut f = cs_daw::Fb { playing: app.playing(), recording: app.recording(), cycle: app.project.loop_enabled, metronome: app.project.metronome, count_in: app.project.count_in_on, ..Default::default() };
    for n in 0..8u8 {
        let s = strip_track(app, d, n).map(|t| {
            let (vol, vol_text) = get_frac(app, t, StripParam::Volume).unwrap_or_default();
            let (pan, pan_text) = get_frac(app, t, StripParam::Pan).unwrap_or_default();
            let on = |app: &mut SonoraApp, p| get_frac(app, t, p).is_some_and(|x| x.0 > 0.5);
            StripFb { name: track_label(app, t, g.name_with_number), vol, vol_text, pan, pan_text, mute: on(app, StripParam::Mute), solo: on(app, StripParam::Solo), sel: app.selected_track == Some(t), arm: on(app, StripParam::RecArm) }
        });
        f.strips.push(s);
    }
    f.bank_prev = start > 0;
    f.bank_next = start + 8 < all.len();
    let si = app.selected_track.and_then(|s| all.iter().position(|t| *t == s));
    f.track_prev = si.is_some_and(|i| i > 0);
    f.track_next = si.is_some_and(|i| i + 1 < all.len());
    f.line1 = app.selected_track.map(|t| track_label(app, t, false)).unwrap_or_else(|| "Sonora".into());
    f.line2 = app.project.format_position(app.position().max(0.0) as u64);
    let rows = cs_daw::grid_rows(kind);
    if rows > 0 {
        let (tracks, toff, soff) = grid_offsets(app, d);
        let ns = app.project.live_grid.scenes.len();
        for y in 0..rows as u32 {
            let mut r = [Cell::Empty; 8];
            for (x, c) in r.iter_mut().enumerate() {
                let si = (soff + y) as usize;
                if let Some(tid) = tracks.get(toff as usize + x).copied().filter(|_| si < ns) {
                    *c = match cell_state(app, si, tid) {
                        cs::grid::Cell::Empty => Cell::Empty,
                        cs::grid::Cell::Stopped => Cell::Stopped,
                        cs::grid::Cell::Playing => Cell::Playing,
                        cs::grid::Cell::Queued => Cell::Queued,
                        cs::grid::Cell::Recording => Cell::Recording,
                    };
                }
            }
            f.grid.push(r);
        }
        f.scenes = (0..8).map(|k| (soff as usize + k) < ns).collect();
        f.active_scene = app.project.live_grid.active_scene.checked_sub(soff as usize);
    }
    f
}

fn daw_feedback(app: &mut SonoraApp, d: &Device, kind: cs_daw::Kind) {
    let f = daw_state(app, d, kind);
    let m88 = d.model.contains("88") || d.in_port.contains("88");
    for (k, m) in cs_daw::feedback(kind, m88, &f) {
        send_cached(app, d, k, m);
    }
}

/// Scansione per nome: le porte DAW dei controller dei produttori tra i protocolli scelti.
fn scan_by_name(app: &mut SonoraApp, protos: &[Protocol]) -> usize {
    let (ins, outs) = (app.midi.port_names.clone(), app.midi_out.port_names.clone());
    let mut found = 0;
    for p in protos.iter().copied().filter(|p| p.by_name()) {
        for (i, o) in cs_daw::pair_ports(&ins, &outs, |n| Protocol::from_port_name(n) == Some(p)) {
            if app.cs.setup.devices.iter().any(|d| d.in_port == i && d.out_port == o) {
                continue;
            }
            let id = app.cs.setup.add(Device { protocol: p, model: p.model().into(), in_port: i, out_port: o, ..Default::default() });
            app.ctl.sel_device = Some(id);
            if let Some(d) = app.cs.setup.devices.iter().find(|d| d.id == id).cloned() {
                init_device(app, &d);
            }
            found += 1;
        }
    }
    if found > 0 {
        app.cs.save();
    }
    found
}
