//! Controller con integrazione DAW dei produttori (codice puro, testato):
//! - Native Instruments Komplete Kontrol S MK2/MK3, A, M: porta «Komplete Kontrol DAW», protocollo di
//!   host integration NI come descritto pubblicamente dal progetto open source ReaKontrol
//!   (CC sul canale 16 + SysEx `F0 00 21 09 00 00 44 43 01 00 cmd valore traccia testo F7`);
//! - Novation Launchkey MK3 / MK4 (modo DAW: nota 0x0C sul canale 16, pot/fader/pulsanti sul canale 16,
//!   pad di sessione sul canale 1, display SysEx), dalla Programmer's Reference di Novation;
//! - Akai APC40 MKII (modo Ableton Live via SysEx), APC mini e APC mini MK2 (griglia per Live Loops),
//!   dalle tabelle MIDI pubblicate da Akai.
//! Arturia KeyLab/MiniLab e Akai MPK in modo DAW usano Mackie Control (vedi `ctlsurf::Protocol`).

/// Tipo di protocollo DAW.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Kontrol,
    Launchkey3,
    Launchkey4,
    Apc40,
    ApcMini,
    ApcMini2,
}

/// Valore di un controllo: assoluto (0–1) o relativo (variazione della frazione).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Val {
    Abs(f32),
    Rel(f32),
}

/// Comandi verso Sonora decodificati dai messaggi del controller.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// Risposta all'handshake (versione del protocollo).
    Hello(u8),
    Goodbye,
    Play,
    Restart,
    Record,
    CountIn,
    Stop,
    Loop,
    Metronome,
    TapTempo,
    SetTempo(f64),
    Undo,
    Redo,
    Quantize,
    Capture,
    /// Traccia selezionata precedente/successiva.
    NavTrack(i8),
    /// Banco di 8 tracce.
    NavBank(i8),
    /// Marcatore precedente/successivo (4D encoder sinistra/destra in modo Kontrol).
    NavMarker(i8),
    /// Sposta la testina di una divisione della griglia.
    MoveTransport(i8),
    /// Scene (Live Loops) su/giù.
    NavScene(i8),
    StripVolume(u8, Val),
    StripPan(u8, Val),
    StripMute(u8),
    StripSolo(u8),
    StripSelect(u8),
    StripArm(u8),
    StripStop(u8),
    SelVolume(Val),
    SelPan(Val),
    SelMute,
    SelSolo,
    MasterVolume(Val),
    /// Pad della griglia (x da sinistra, y dall'alto).
    Pad(u8, u8),
    SceneLaunch(u8),
    StopAll,
}

/// Stato di una striscia per il feedback.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StripFb {
    pub name: String,
    pub vol: f32,
    pub vol_text: String,
    pub pan: f32,
    pub pan_text: String,
    pub mute: bool,
    pub solo: bool,
    pub sel: bool,
    pub arm: bool,
}

/// Cella della griglia per i LED.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cell {
    #[default]
    Empty,
    Stopped,
    Playing,
    Queued,
    Recording,
}

/// Stato di Sonora da riportare sul controller.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fb {
    pub playing: bool,
    pub recording: bool,
    pub cycle: bool,
    pub metronome: bool,
    pub count_in: bool,
    pub strips: Vec<Option<StripFb>>,
    pub bank_prev: bool,
    pub bank_next: bool,
    pub track_prev: bool,
    pub track_next: bool,
    /// Righe del display (Launchkey).
    pub line1: String,
    pub line2: String,
    /// Griglia [y][x] (8 colonne).
    pub grid: Vec<[Cell; 8]>,
    /// Scene esistenti / attiva (pulsanti di scena).
    pub scenes: Vec<bool>,
    pub active_scene: Option<usize>,
}

fn ascii(s: &str) -> Vec<u8> {
    s.chars().map(|c| if c.is_ascii() && !c.is_ascii_control() { c as u8 } else { b'?' }).collect()
}

/// Valore MIDI con segno a 7 bit (127 = -1).
pub fn signed7(v: u8) -> i32 {
    if v <= 63 { v as i32 } else { v as i32 - 128 }
}

fn cc7(f: f32) -> u8 {
    (f.clamp(0.0, 1.0) * 127.0).round() as u8
}

/// Riconosce il controller dal nome della porta MIDI (solo le porte DAW).
pub fn detect(port: &str) -> Option<Kind> {
    let l = port.to_lowercase();
    let daw = l.contains("daw") || l.starts_with("midiin2") || l.starts_with("midiout2");
    if (l.contains("komplete kontrol") || l.contains("kontrol s")) && l.contains("daw") {
        return Some(Kind::Kontrol);
    }
    if l.contains("launchkey") && daw {
        return Some(if l.contains("mk4") { Kind::Launchkey4 } else { Kind::Launchkey3 });
    }
    let apc = l.replace(['_', '-'], " ");
    if apc.contains("apc40") || apc.contains("apc 40") {
        return Some(Kind::Apc40);
    }
    if apc.contains("apc mini mk2") || apc.contains("apc mini mk 2") {
        return Some(Kind::ApcMini2);
    }
    if apc.contains("apc mini") {
        return Some(Kind::ApcMini);
    }
    None
}

/// Coppie (ingresso, uscita) della stessa porta: stesso riconoscimento e nome più simile
/// («MIDIIN2 (X)» ↔ «MIDIOUT2 (X)», «… In» ↔ «… Out»).
pub fn pair_ports<F: Fn(&str) -> bool>(ins: &[String], outs: &[String], accept: F) -> Vec<(String, String)> {
    fn norm(s: &str) -> String {
        s.to_lowercase().replace("midiin", "midi").replace("midiout", "midi").replace(" in", "").replace(" out", "")
    }
    let mut v = Vec::new();
    for i in ins.iter().filter(|i| accept(i)) {
        let best = outs.iter().filter(|o| accept(o)).max_by_key(|o| {
            let (a, b) = (norm(i), norm(o));
            if a == b { usize::MAX } else { a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count() }
        });
        if let Some(o) = best {
            v.push((i.clone(), o.clone()));
        }
    }
    v
}

// =====================================================================================
// Native Instruments Komplete Kontrol
// =====================================================================================

pub mod kk {
    use super::*;
    pub const CC: u8 = 0xBF;
    pub const SYSEX: [u8; 10] = [0xF0, 0x00, 0x21, 0x09, 0x00, 0x00, 0x44, 0x43, 0x01, 0x00];
    pub const HELLO: u8 = 0x01;
    pub const GOODBYE: u8 = 0x02;
    pub const SURFACE_CONFIG: u8 = 0x03;
    pub const BANK_MAPPING: u8 = 0x05;
    pub const PLAY: u8 = 0x10;
    pub const RESTART: u8 = 0x11;
    pub const REC: u8 = 0x12;
    pub const COUNT: u8 = 0x13;
    pub const STOP: u8 = 0x14;
    pub const LOOP: u8 = 0x16;
    pub const METRO: u8 = 0x17;
    pub const TEMPO: u8 = 0x18;
    pub const SET_TEMPO: u8 = 0x19;
    pub const UNDO: u8 = 0x20;
    pub const REDO: u8 = 0x21;
    pub const QUANTIZE: u8 = 0x22;
    pub const NAV_TRACKS: u8 = 0x30;
    pub const NAV_BANKS: u8 = 0x31;
    pub const NAV_CLIPS: u8 = 0x32;
    pub const MOVE_TRANSPORT: u8 = 0x34;
    pub const TRACK_AVAIL: u8 = 0x40;
    pub const SEL_TRACK_PARAMS: u8 = 0x41;
    pub const TRACK_SELECTED: u8 = 0x42;
    pub const TRACK_MUTED: u8 = 0x43;
    pub const TRACK_SOLOED: u8 = 0x44;
    pub const TRACK_ARMED: u8 = 0x45;
    pub const TRACK_VOLUME_TEXT: u8 = 0x46;
    pub const TRACK_PAN_TEXT: u8 = 0x47;
    pub const TRACK_NAME: u8 = 0x48;
    pub const KNOB_VOLUME: u8 = 0x50;
    pub const KNOB_PAN: u8 = 0x58;
    pub const CHANGE_VOLUME: u8 = 0x64;
    pub const CHANGE_PAN: u8 = 0x65;
    pub const TOGGLE_MUTE: u8 = 0x66;
    pub const TOGGLE_SOLO: u8 = 0x67;
    /// Tipo di traccia «non specificato» per TRACK_AVAIL.
    pub const TRTYPE_UNSPEC: u8 = 1;

    pub fn cc(cmd: u8, v: u8) -> Vec<u8> {
        vec![CC, cmd, v & 0x7F]
    }
    pub fn sysex(cmd: u8, value: u8, track: u8, info: &str) -> Vec<u8> {
        let mut v = SYSEX.to_vec();
        v.extend([cmd, value & 0x7F, track & 0x7F]);
        v.extend(ascii(info));
        v.push(0xF7);
        v
    }
    /// Handshake: Hello con la versione del protocollo dell'host.
    pub fn hello() -> Vec<u8> {
        cc(HELLO, 4)
    }
    pub fn goodbye() -> Vec<u8> {
        cc(GOODBYE, 0)
    }
    /// Messaggi dopo la risposta Hello: quantizza e tempo disponibili, navigazione dei marcatori,
    /// tracce in verticale.
    pub fn after_hello() -> Vec<Vec<u8>> {
        vec![cc(QUANTIZE, 1), cc(TEMPO, 1), cc(NAV_CLIPS, 3), sysex(SURFACE_CONFIG, 1, 0, "track_orientation")]
    }
    /// Tempo del SysEx SET_TEMPO: durata della semiminima in multipli di 10 ns, 5 gruppi di 7 bit LSB prima.
    pub fn tempo_bytes(bpm: f64) -> [u8; 5] {
        let k = (60.0 / bpm.max(1.0) / 10e-9).round() as u64;
        let mut b = [0u8; 5];
        for (i, x) in b.iter_mut().enumerate() {
            *x = ((k >> (7 * i)) & 0x7F) as u8;
        }
        b
    }
    pub fn tempo_of(b: &[u8]) -> Option<f64> {
        if b.len() < 5 {
            return None;
        }
        let k: u64 = (0..5).map(|i| (b[i] as u64) << (7 * i)).sum();
        (k > 0).then(|| 60.0 / (k as f64 * 10e-9))
    }

    pub fn decode(b: &[u8]) -> Vec<Cmd> {
        if b.starts_with(&SYSEX) && b.len() >= SYSEX.len() + 3 {
            let (cmd, data) = (b[SYSEX.len()], &b[SYSEX.len() + 3..]);
            return match cmd {
                SET_TEMPO => tempo_of(data).map(Cmd::SetTempo).into_iter().collect(),
                _ => vec![],
            };
        }
        if b.len() < 3 || b[0] != CC {
            return vec![];
        }
        let (c, v) = (b[1], b[2]);
        let dir = if signed7(v) < 0 { -1 } else { 1 };
        let one = |x| vec![x];
        match c {
            HELLO => one(Cmd::Hello(v)),
            GOODBYE => one(Cmd::Goodbye),
            PLAY => one(Cmd::Play),
            RESTART => one(Cmd::Restart),
            REC => one(Cmd::Record),
            COUNT => one(Cmd::CountIn),
            STOP => one(Cmd::Stop),
            LOOP => one(Cmd::Loop),
            METRO => one(Cmd::Metronome),
            TEMPO => one(Cmd::TapTempo),
            UNDO => one(Cmd::Undo),
            REDO => one(Cmd::Redo),
            QUANTIZE => one(Cmd::Quantize),
            NAV_TRACKS => one(Cmd::NavTrack(dir)),
            NAV_BANKS => one(Cmd::NavBank(dir)),
            NAV_CLIPS => one(Cmd::NavMarker(dir)),
            MOVE_TRANSPORT => one(Cmd::MoveTransport(dir)),
            TRACK_SELECTED => one(Cmd::StripSelect(v.min(7))),
            TRACK_MUTED => one(Cmd::StripMute(v.min(7))),
            TRACK_SOLOED => one(Cmd::StripSolo(v.min(7))),
            0x50..=0x57 => one(Cmd::StripVolume(c - KNOB_VOLUME, Val::Rel(signed7(v) as f32 / 127.0))),
            0x58..=0x5F => one(Cmd::StripPan(c - KNOB_PAN, Val::Rel(signed7(v) as f32 / (127.0 * 4.0)))),
            CHANGE_VOLUME => one(Cmd::SelVolume(Val::Rel(signed7(v) as f32 / 127.0))),
            CHANGE_PAN => one(Cmd::SelPan(Val::Rel(signed7(v) as f32 / (127.0 * 4.0)))),
            TOGGLE_MUTE => one(Cmd::SelMute),
            TOGGLE_SOLO => one(Cmd::SelSolo),
            _ => vec![],
        }
    }

    /// Feedback (chiave, messaggio) per la cache di invio.
    pub fn feedback(f: &Fb) -> Vec<(String, Vec<u8>)> {
        let mut v = vec![
            ("rec".into(), cc(REC, f.recording as u8)),
            ("play".into(), cc(PLAY, f.playing as u8)),
            ("stop".into(), cc(STOP, !f.playing as u8)),
            ("loop".into(), cc(LOOP, f.cycle as u8)),
            ("metro".into(), cc(METRO, f.metronome as u8)),
            ("count".into(), cc(COUNT, f.count_in as u8)),
            ("navb".into(), cc(NAV_BANKS, f.bank_prev as u8 | (f.bank_next as u8) << 1)),
            ("navt".into(), cc(NAV_TRACKS, f.track_prev as u8 | (f.track_next as u8) << 1)),
        ];
        for n in 0..8u8 {
            let k = |s: &str| format!("{s}{n}");
            match f.strips.get(n as usize).cloned().flatten() {
                None => v.push((k("av"), sysex(TRACK_AVAIL, 0, n, ""))),
                Some(s) => {
                    v.push((k("av"), sysex(TRACK_AVAIL, TRTYPE_UNSPEC, n, "")));
                    v.push((k("nm"), sysex(TRACK_NAME, 0, n, &s.name)));
                    v.push((k("se"), sysex(TRACK_SELECTED, s.sel as u8, n, "")));
                    v.push((k("mu"), sysex(TRACK_MUTED, s.mute as u8, n, "")));
                    v.push((k("so"), sysex(TRACK_SOLOED, s.solo as u8, n, "")));
                    v.push((k("ar"), sysex(TRACK_ARMED, s.arm as u8, n, "")));
                    v.push((k("vt"), sysex(TRACK_VOLUME_TEXT, 0, n, &s.vol_text)));
                    v.push((k("pt"), sysex(TRACK_PAN_TEXT, 0, n, &s.pan_text)));
                    v.push((k("vk"), cc(KNOB_VOLUME + n, cc7(s.vol))));
                    v.push((k("pk"), cc(KNOB_PAN + n, cc7(s.pan))));
                }
            }
        }
        v
    }
}

// =====================================================================================
// Novation Launchkey MK3 / MK4 (modo DAW)
// =====================================================================================

pub mod lk {
    use super::*;
    /// Attiva / disattiva il modo DAW (nota 0x0C sul canale 16).
    pub fn daw_mode(on: bool) -> Vec<u8> {
        vec![0x9F, 0x0C, if on { 0x7F } else { 0 }]
    }
    pub const POT_MODE: u8 = 0x09;
    pub const FADER_MODE: u8 = 0x0A;
    pub const PAD_MODE: u8 = 0x03;
    pub const POT: u8 = 0x15;
    pub const FADER: u8 = 0x35;
    pub const MASTER: u8 = 0x3D;
    pub const FADER_BTN: u8 = 0x25;
    pub const ARM_SELECT: u8 = 0x2D;
    pub const CAPTURE: u8 = 0x4A;
    pub const QUANTISE: u8 = 0x4B;
    pub const CLICK: u8 = 0x4C;
    pub const UNDO: u8 = 0x4D;
    pub const TRACK_RIGHT: u8 = 0x66;
    pub const TRACK_LEFT: u8 = 0x67;
    pub const SCENE_UP: u8 = 0x68;
    pub const SCENE_DOWN: u8 = 0x69;
    pub const SCENE_LAUNCH: u8 = 0x6A;
    pub const PLAY: u8 = 0x73;
    pub const STOP: u8 = 0x74;
    pub const RECORD: u8 = 0x75;
    pub const LOOP: u8 = 0x76;
    /// Note dei pad di sessione (canale 1): riga superiore 0x60–0x67, inferiore 0x70–0x77.
    pub fn pad_note(x: u8, y: u8) -> u8 {
        if y == 0 { 0x60 + x.min(7) } else { 0x70 + x.min(7) }
    }
    /// Header SysEx del display: MK3 (25–61: 0x0F, 88: 0x12), MK4: 0x14.
    pub fn header(kind: Kind, model88: bool) -> [u8; 6] {
        let id = match kind {
            Kind::Launchkey4 => 0x14,
            _ if model88 => 0x12,
            _ => 0x0F,
        };
        [0xF0, 0x00, 0x20, 0x29, 0x02, id]
    }
    /// Testo di una riga del display (16 caratteri).
    pub fn display(kind: Kind, model88: bool, row: u8, text: &str) -> Vec<u8> {
        let mut v = header(kind, model88).to_vec();
        let mut t = ascii(text);
        t.resize(16, b' ');
        if kind == Kind::Launchkey4 {
            // MK4: imposta il testo del display stazionario (destinazione 0x20, campo = riga).
            v.extend([0x06, 0x20, row]);
        } else {
            v.extend([0x04, row]);
        }
        v.extend(t);
        v.push(0xF7);
        v
    }
    /// Pot e fader in modo Volume/Pan, pad in modo Sessione.
    pub fn init() -> Vec<Vec<u8>> {
        vec![daw_mode(true), vec![0xBF, PAD_MODE, 2], vec![0xBF, POT_MODE, 3], vec![0xBF, FADER_MODE, 1]]
    }

    pub fn decode(b: &[u8]) -> Vec<Cmd> {
        if b.len() < 3 {
            return vec![];
        }
        let (st, n, v) = (b[0], b[1], b[2]);
        let down = v > 0;
        match st {
            0x90 if down && (0x60..=0x67).contains(&n) => vec![Cmd::Pad(n - 0x60, 0)],
            0x90 if down && (0x70..=0x77).contains(&n) => vec![Cmd::Pad(n - 0x70, 1)],
            0xBF => match n {
                0x15..=0x1C => vec![Cmd::StripPan(n - POT, Val::Abs(v as f32 / 127.0))],
                0x35..=0x3C => vec![Cmd::StripVolume(n - FADER, Val::Abs(v as f32 / 127.0))],
                MASTER => vec![Cmd::MasterVolume(Val::Abs(v as f32 / 127.0))],
                0x25..=0x2C if down => vec![Cmd::StripSelect(n - FADER_BTN)],
                _ if !down => vec![],
                PLAY => vec![Cmd::Play],
                STOP => vec![Cmd::Stop],
                RECORD => vec![Cmd::Record],
                LOOP => vec![Cmd::Loop],
                CAPTURE => vec![Cmd::Capture],
                QUANTISE => vec![Cmd::Quantize],
                CLICK => vec![Cmd::Metronome],
                UNDO => vec![Cmd::Undo],
                TRACK_LEFT => vec![Cmd::NavTrack(-1)],
                TRACK_RIGHT => vec![Cmd::NavTrack(1)],
                SCENE_UP => vec![Cmd::NavScene(-1)],
                SCENE_DOWN => vec![Cmd::NavScene(1)],
                SCENE_LAUNCH => vec![Cmd::SceneLaunch(0)],
                _ => vec![],
            },
            _ => vec![],
        }
    }

    /// Colore della tavolozza Novation per una cella (canale 1 fisso, 2 lampeggiante).
    pub fn cell_led(c: Cell) -> (u8, u8) {
        match c {
            Cell::Empty => (0, 0),
            Cell::Stopped => (0, 45),
            Cell::Playing => (0, 21),
            Cell::Queued => (1, 21),
            Cell::Recording => (0, 5),
        }
    }

    pub fn feedback(kind: Kind, model88: bool, f: &Fb) -> Vec<(String, Vec<u8>)> {
        let mut v = vec![
            ("d0".into(), display(kind, model88, 0, &f.line1)),
            ("d1".into(), display(kind, model88, 1, &f.line2)),
            ("play".into(), vec![0xBF, PLAY, if f.playing { 127 } else { 0 }]),
            ("rec".into(), vec![0xBF, RECORD, if f.recording { 127 } else { 0 }]),
            ("loop".into(), vec![0xBF, LOOP, if f.cycle { 127 } else { 0 }]),
            ("click".into(), vec![0xBF, CLICK, if f.metronome { 127 } else { 0 }]),
        ];
        for y in 0..2u8 {
            for x in 0..8u8 {
                let c = f.grid.get(y as usize).map(|r| r[x as usize]).unwrap_or_default();
                let (ch, col) = cell_led(c);
                v.push((format!("p{x}.{y}"), vec![0x90 | ch, pad_note(x, y), col]));
            }
        }
        // Pulsanti dei fader: selezione della traccia (luminosità sul canale 16).
        for n in 0..8u8 {
            let sel = f.strips.get(n as usize).cloned().flatten().is_some_and(|s| s.sel);
            v.push((format!("fb{n}"), vec![0xBF, FADER_BTN + n, if sel { 127 } else { 0 }]));
        }
        v
    }
}

// =====================================================================================
// Akai APC40 MKII, APC mini, APC mini MK2
// =====================================================================================

pub mod apc {
    use super::*;
    /// APC40 MKII: modo Ableton Live (0x41) con l'identificativo dell'host.
    pub fn apc40_init() -> Vec<Vec<u8>> {
        vec![vec![0xF0, 0x47, 0x7F, 0x29, 0x60, 0x00, 0x04, 0x41, 0x01, 0x00, 0x00, 0xF7]]
    }
    pub const APC40_PLAY: u8 = 0x5B;
    pub const APC40_STOP: u8 = 0x5C;
    pub const APC40_RECORD: u8 = 0x5D;
    pub const APC40_STOP_ALL: u8 = 0x51;
    pub const APC40_SCENE: u8 = 0x52;
    pub const APC40_UP: u8 = 0x5E;
    pub const APC40_DOWN: u8 = 0x5F;
    pub const APC40_RIGHT: u8 = 0x60;
    pub const APC40_LEFT: u8 = 0x61;
    pub const APC40_METRO: u8 = 0x5A;
    pub const APC40_TAP: u8 = 0x63;
    /// Pulsanti della striscia (nota, canale = striscia): rec arm, solo, attivatore (mute), selezione, arresto clip.
    pub const APC40_ARM: u8 = 0x30;
    pub const APC40_SOLO: u8 = 0x31;
    pub const APC40_ACTIVATOR: u8 = 0x32;
    pub const APC40_SELECT: u8 = 0x33;
    pub const APC40_CLIP_STOP: u8 = 0x34;

    /// Nota del pad: APC40 5×8 (riga superiore 0x20–0x27), APC mini 8×8 (riga inferiore 0x00).
    pub fn pad_note(kind: Kind, x: u8, y: u8) -> u8 {
        let rows = if kind == Kind::Apc40 { 5 } else { 8 };
        (rows - 1 - y.min(rows - 1)) * 8 + x.min(7)
    }
    pub fn rows(kind: Kind) -> u8 {
        if kind == Kind::Apc40 { 5 } else { 8 }
    }

    pub fn decode(kind: Kind, b: &[u8]) -> Vec<Cmd> {
        if b.len() < 3 {
            return vec![];
        }
        let (st, n, v) = (b[0] & 0xF0, b[1], b[2]);
        let ch = b[0] & 0x0F;
        let down = st == 0x90 && v > 0;
        let rows = rows(kind);
        if down && n < rows * 8 {
            return vec![Cmd::Pad(n % 8, rows - 1 - n / 8)];
        }
        match kind {
            Kind::Apc40 => match (st, n) {
                (0xB0, 0x07) => vec![Cmd::StripVolume(ch.min(7), Val::Abs(v as f32 / 127.0))],
                (0xB0, 0x0E) => vec![Cmd::MasterVolume(Val::Abs(v as f32 / 127.0))],
                // Manopole della traccia (pan): assolute 0–127.
                (0xB0, 0x30..=0x37) => vec![Cmd::StripPan(n - 0x30, Val::Abs(v as f32 / 127.0))],
                (0x90, _) if !down => vec![],
                (0x90, APC40_ARM) => vec![Cmd::StripArm(ch.min(7))],
                (0x90, APC40_SOLO) => vec![Cmd::StripSolo(ch.min(7))],
                (0x90, APC40_ACTIVATOR) => vec![Cmd::StripMute(ch.min(7))],
                (0x90, APC40_SELECT) => vec![Cmd::StripSelect(ch.min(7))],
                (0x90, APC40_CLIP_STOP) => vec![Cmd::StripStop(ch.min(7))],
                (0x90, 0x52..=0x56) => vec![Cmd::SceneLaunch(n - APC40_SCENE)],
                (0x90, APC40_STOP_ALL) => vec![Cmd::StopAll],
                (0x90, APC40_PLAY) => vec![Cmd::Play],
                (0x90, APC40_STOP) => vec![Cmd::Stop],
                (0x90, APC40_RECORD) => vec![Cmd::Record],
                (0x90, APC40_METRO) => vec![Cmd::Metronome],
                (0x90, APC40_TAP) => vec![Cmd::TapTempo],
                (0x90, APC40_UP) => vec![Cmd::NavScene(-1)],
                (0x90, APC40_DOWN) => vec![Cmd::NavScene(1)],
                (0x90, APC40_LEFT) => vec![Cmd::NavBank(-1)],
                (0x90, APC40_RIGHT) => vec![Cmd::NavBank(1)],
                _ => vec![],
            },
            _ => {
                // APC mini (mk1: tracce 0x40–0x47, scene 0x52–0x59; mk2: tracce 0x64–0x6B, scene 0x70–0x77);
                // fader CC 0x30–0x37, master 0x38.
                let (tr, sc) = if kind == Kind::ApcMini2 { (0x64, 0x70) } else { (0x40, 0x52) };
                match st {
                    0xB0 if (0x30..=0x37).contains(&n) => vec![Cmd::StripVolume(n - 0x30, Val::Abs(v as f32 / 127.0))],
                    0xB0 if n == 0x38 => vec![Cmd::MasterVolume(Val::Abs(v as f32 / 127.0))],
                    0x90 if down && (tr..tr + 8).contains(&n) => vec![Cmd::StripStop(n - tr)],
                    0x90 if down && (sc..sc + 8).contains(&n) => vec![Cmd::SceneLaunch(n - sc)],
                    0x90 if down && n == 0x62 => vec![Cmd::StopAll],
                    _ => vec![],
                }
            }
        }
    }

    /// LED di una cella: APC40 MKII / mini MK2 tavolozza RGB (canale 0 fisso, 0x0B lampeggio);
    /// APC mini mk1: 0 spento, 1 verde, 2 verde lampeggiante, 3 rosso, 5 giallo.
    pub fn cell_led(kind: Kind, c: Cell) -> (u8, u8) {
        if kind == Kind::ApcMini {
            return (0, match c {
                Cell::Empty => 0,
                Cell::Stopped => 5,
                Cell::Playing => 1,
                Cell::Queued => 2,
                Cell::Recording => 3,
            });
        }
        match c {
            Cell::Empty => (0, 0),
            Cell::Stopped => (if kind == Kind::ApcMini2 { 6 } else { 0 }, 45),
            Cell::Playing => (if kind == Kind::ApcMini2 { 6 } else { 0 }, 21),
            Cell::Queued => (if kind == Kind::ApcMini2 { 0x0B } else { 0x0A }, 21),
            Cell::Recording => (if kind == Kind::ApcMini2 { 6 } else { 0 }, 5),
        }
    }

    pub fn feedback(kind: Kind, f: &Fb) -> Vec<(String, Vec<u8>)> {
        let mut v = Vec::new();
        for y in 0..rows(kind) {
            for x in 0..8u8 {
                let c = f.grid.get(y as usize).map(|r| r[x as usize]).unwrap_or_default();
                let (ch, col) = cell_led(kind, c);
                v.push((format!("p{x}.{y}"), vec![0x90 | ch, pad_note(kind, x, y), col]));
            }
        }
        if kind == Kind::Apc40 {
            v.push(("play".into(), vec![0x90, APC40_PLAY, f.playing as u8]));
            v.push(("rec".into(), vec![0x90, APC40_RECORD, f.recording as u8]));
            v.push(("metro".into(), vec![0x90, APC40_METRO, f.metronome as u8]));
            for n in 0..8u8 {
                let s = f.strips.get(n as usize).cloned().flatten().unwrap_or_default();
                v.push((format!("ar{n}"), vec![0x90 | n, APC40_ARM, s.arm as u8]));
                v.push((format!("so{n}"), vec![0x90 | n, APC40_SOLO, s.solo as u8]));
                v.push((format!("mu{n}"), vec![0x90 | n, APC40_ACTIVATOR, !s.mute as u8]));
                v.push((format!("se{n}"), vec![0x90 | n, APC40_SELECT, s.sel as u8]));
            }
            for k in 0..5u8 {
                v.push((format!("sc{k}"), vec![0x90, APC40_SCENE + k, scene_led(f, k)]));
            }
        } else {
            let sc = if kind == Kind::ApcMini2 { 0x70 } else { 0x52 };
            for k in 0..8u8 {
                v.push((format!("sc{k}"), vec![0x90, sc + k, (scene_led(f, k) > 0) as u8]));
            }
        }
        v
    }

    fn scene_led(f: &Fb, k: u8) -> u8 {
        match f.scenes.get(k as usize) {
            Some(true) if f.active_scene == Some(k as usize) => 21,
            Some(true) => 13,
            _ => 0,
        }
    }
}

/// Messaggi iniziali di un protocollo.
pub fn init(kind: Kind) -> Vec<Vec<u8>> {
    match kind {
        Kind::Kontrol => vec![kk::hello()],
        Kind::Launchkey3 | Kind::Launchkey4 => lk::init(),
        Kind::Apc40 => apc::apc40_init(),
        Kind::ApcMini | Kind::ApcMini2 => vec![],
    }
}

/// Messaggi di chiusura (il controller torna al suo modo autonomo).
pub fn goodbye(kind: Kind) -> Vec<Vec<u8>> {
    match kind {
        Kind::Kontrol => vec![kk::goodbye()],
        Kind::Launchkey3 | Kind::Launchkey4 => vec![lk::daw_mode(false)],
        _ => vec![],
    }
}

pub fn decode(kind: Kind, b: &[u8]) -> Vec<Cmd> {
    match kind {
        Kind::Kontrol => kk::decode(b),
        Kind::Launchkey3 | Kind::Launchkey4 => lk::decode(b),
        _ => apc::decode(kind, b),
    }
}

/// Righe della griglia usate per i LED (Live Loops).
pub fn grid_rows(kind: Kind) -> u8 {
    match kind {
        Kind::Kontrol => 0,
        Kind::Launchkey3 | Kind::Launchkey4 => 2,
        _ => apc::rows(kind),
    }
}

pub fn feedback(kind: Kind, model88: bool, f: &Fb) -> Vec<(String, Vec<u8>)> {
    match kind {
        Kind::Kontrol => kk::feedback(f),
        Kind::Launchkey3 | Kind::Launchkey4 => lk::feedback(kind, model88, f),
        _ => apc::feedback(kind, f),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riconoscimento_porte() {
        assert_eq!(detect("Komplete Kontrol DAW - 1"), Some(Kind::Kontrol));
        assert_eq!(detect("Komplete Kontrol A DAW"), Some(Kind::Kontrol));
        assert_eq!(detect("Native Instruments - KONTROL S61 MK3 - DAW"), Some(Kind::Kontrol));
        assert_eq!(detect("Komplete Kontrol A49 MIDI"), None);
        assert_eq!(detect("MIDIIN2 (Launchkey MK3 49)"), Some(Kind::Launchkey3));
        assert_eq!(detect("Launchkey MK4 61 DAW Out"), Some(Kind::Launchkey4));
        assert_eq!(detect("Launchkey MK3 49"), None);
        assert_eq!(detect("APC40 mkII"), Some(Kind::Apc40));
        assert_eq!(detect("APC mini mk2 Control"), Some(Kind::ApcMini2));
        assert_eq!(detect("APC MINI"), Some(Kind::ApcMini));
        use crate::ctlsurf::Protocol;
        assert_eq!(Protocol::from_port_name("MIDIIN2 (KeyLab mkII 61)"), Some(Protocol::KeyLab));
        assert_eq!(Protocol::from_port_name("Minilab3 MIDI DAW"), Some(Protocol::MiniLab));
        assert_eq!(Protocol::from_port_name("MPK249 Remote"), Some(Protocol::Mpk));
        assert_eq!(Protocol::from_port_name("Komplete Kontrol DAW - 1"), Some(Protocol::KompleteKontrol));
        assert_eq!(Protocol::from_port_name("KeyLab mkII 61"), None);
        assert!(Protocol::KeyLab.mcu_id().is_some() && !Protocol::KeyLab.scannable() && Protocol::KeyLab.by_name());
        assert!(Protocol::ApcMini.live_grid() && !Protocol::KompleteKontrol.live_grid());
        let ins = vec!["MIDIIN2 (Launchkey MK3 49)".to_string(), "Launchkey MK3 49".into()];
        let outs = vec!["Launchkey MK3 49".to_string(), "MIDIOUT2 (Launchkey MK3 49)".into()];
        assert_eq!(pair_ports(&ins, &outs, |p| detect(p).is_some()), vec![("MIDIIN2 (Launchkey MK3 49)".into(), "MIDIOUT2 (Launchkey MK3 49)".into())]);
    }

    #[test]
    fn kontrol_codifica_e_decodifica() {
        assert_eq!(kk::hello(), vec![0xBF, 0x01, 4]);
        assert_eq!(kk::sysex(kk::TRACK_NAME, 0, 2, "Bass"), vec![0xF0, 0, 0x21, 9, 0, 0, 0x44, 0x43, 1, 0, 0x48, 0, 2, b'B', b'a', b's', b's', 0xF7]);
        assert_eq!(kk::decode(&[0xBF, 0x01, 3]), vec![Cmd::Hello(3)]);
        assert_eq!(kk::decode(&[0xBF, 0x10, 1]), vec![Cmd::Play]);
        assert_eq!(kk::decode(&[0xBF, 0x30, 127]), vec![Cmd::NavTrack(-1)]);
        assert_eq!(kk::decode(&[0xBF, 0x31, 1]), vec![Cmd::NavBank(1)]);
        assert_eq!(kk::decode(&[0xBF, 0x32, 127]), vec![Cmd::NavMarker(-1)]);
        assert_eq!(kk::decode(&[0xBF, 0x22, 1]), vec![Cmd::Quantize]);
        assert_eq!(kk::decode(&[0xBF, 0x17, 1]), vec![Cmd::Metronome]);
        assert_eq!(kk::decode(&[0xBF, 0x43, 5]), vec![Cmd::StripMute(5)]);
        match kk::decode(&[0xBF, 0x52, 126])[0] {
            Cmd::StripVolume(2, Val::Rel(d)) => assert!((d + 2.0 / 127.0).abs() < 1e-6),
            ref c => panic!("{c:?}"),
        }
        let b = kk::tempo_bytes(120.0);
        let mut m = kk::sysex(kk::SET_TEMPO, 0, 0, "");
        m.pop();
        m.extend(b);
        m.push(0xF7);
        match kk::decode(&m)[0] {
            Cmd::SetTempo(t) => assert!((t - 120.0).abs() < 1e-6),
            ref c => panic!("{c:?}"),
        }
        let mut f = Fb { playing: true, ..Default::default() };
        f.strips = vec![Some(StripFb { name: "Kick".into(), vol: 1.0, mute: true, ..Default::default() })];
        let fb = kk::feedback(&f);
        assert!(fb.contains(&("play".into(), vec![0xBF, 0x10, 1])));
        assert!(fb.contains(&("stop".into(), vec![0xBF, 0x14, 0])));
        assert!(fb.contains(&("vk0".into(), vec![0xBF, 0x50, 127])));
        assert!(fb.contains(&("mu0".into(), kk::sysex(kk::TRACK_MUTED, 1, 0, ""))));
        assert!(fb.contains(&("av1".into(), kk::sysex(kk::TRACK_AVAIL, 0, 1, ""))));
    }

    #[test]
    fn launchkey() {
        assert_eq!(lk::daw_mode(true), vec![0x9F, 0x0C, 0x7F]);
        assert_eq!(lk::decode(&[0x90, 0x71, 100]), vec![Cmd::Pad(1, 1)]);
        assert_eq!(lk::decode(&[0xBF, 0x73, 127]), vec![Cmd::Play]);
        assert_eq!(lk::decode(&[0xBF, 0x73, 0]), vec![]);
        assert_eq!(lk::decode(&[0xBF, 0x36, 127]), vec![Cmd::StripVolume(1, Val::Abs(1.0))]);
        assert_eq!(lk::decode(&[0xBF, 0x67, 127]), vec![Cmd::NavTrack(-1)]);
        let d = lk::display(Kind::Launchkey3, false, 1, "Hi");
        assert_eq!(&d[..8], &[0xF0, 0, 0x20, 0x29, 2, 0x0F, 0x04, 1]);
        assert_eq!(d.len(), 8 + 16 + 1);
        assert_eq!(lk::header(Kind::Launchkey3, true)[5], 0x12);
        let mut f = Fb::default();
        f.grid = vec![[Cell::Playing; 8], [Cell::Queued; 8]];
        let fb = lk::feedback(Kind::Launchkey3, false, &f);
        assert!(fb.contains(&("p0.0".into(), vec![0x90, 0x60, 21])));
        assert!(fb.contains(&("p7.1".into(), vec![0x91, 0x77, 21])));
    }

    #[test]
    fn apc() {
        assert_eq!(apc::pad_note(Kind::Apc40, 0, 0), 0x20);
        assert_eq!(apc::decode(Kind::Apc40, &[0x90, 0x20, 127]), vec![Cmd::Pad(0, 0)]);
        assert_eq!(apc::decode(Kind::Apc40, &[0x93, 0x32, 127]), vec![Cmd::StripMute(3)]);
        assert_eq!(apc::decode(Kind::Apc40, &[0xB2, 0x07, 0]), vec![Cmd::StripVolume(2, Val::Abs(0.0))]);
        assert_eq!(apc::decode(Kind::Apc40, &[0x90, 0x52, 127]), vec![Cmd::SceneLaunch(0)]);
        assert_eq!(apc::decode(Kind::ApcMini, &[0x90, 0x00, 127]), vec![Cmd::Pad(0, 7)]);
        assert_eq!(apc::decode(Kind::ApcMini, &[0x90, 0x52, 127]), vec![Cmd::SceneLaunch(0)]);
        assert_eq!(apc::decode(Kind::ApcMini2, &[0x90, 0x70, 127]), vec![Cmd::SceneLaunch(0)]);
        assert_eq!(apc::decode(Kind::ApcMini2, &[0xB0, 0x38, 64]), vec![Cmd::MasterVolume(Val::Abs(64.0 / 127.0))]);
        assert_eq!(apc::apc40_init()[0][7], 0x41);
        let mut f = Fb::default();
        f.grid = vec![[Cell::Playing; 8]; 8];
        let fb = apc::feedback(Kind::ApcMini, &f);
        assert!(fb.contains(&("p0.7".into(), vec![0x90, 0x00, 1])));
    }
}
