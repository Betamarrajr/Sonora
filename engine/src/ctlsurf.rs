//! Superfici di controllo (Fase 20, User Guide 1182–1223), parte pura e testata:
//! - protocolli Mackie Control / Logic Control (+ XT) e HUI: decodifica dei messaggi della
//!   superficie e codifica di fader, LED, anelli dei V-Pot, LCD, display a 7 segmenti;
//! - messaggi OSC (UDP) minimi;
//! - configurazione (dispositivi, gruppi di superfici, parametri del gruppo);
//! - assegnazioni dei controller (vista esperto): zone, modalità, classi, messaggi con Lo7/Hi7,
//!   formati dei valori negativi, modalità dei valori, feedback, etichette dinamiche, serie.

use crate::lang::tx;
use serde::{Deserialize, Serialize};

// =====================================================================================
// Mackie Control / Logic Control
// =====================================================================================

pub mod mcu {
    /// Intestazione SysEx Mackie.
    pub const HDR: [u8; 4] = [0xF0, 0x00, 0x00, 0x66];
    /// Identificativi dei modelli: Mackie Control, Mackie Control XT, Logic Control, Logic Control XT.
    pub const ID_MAIN: u8 = 0x14;
    pub const ID_XT: u8 = 0x15;
    pub const ID_LC: u8 = 0x10;
    pub const ID_LC_XT: u8 = 0x11;

    // Note dei pulsanti (Note On, velocity 7F = premuto, 00 = rilasciato).
    pub const REC: u8 = 0x00;
    pub const SOLO: u8 = 0x08;
    pub const MUTE: u8 = 0x10;
    pub const SELECT: u8 = 0x18;
    pub const VPOT_PUSH: u8 = 0x20;
    pub const ASSIGN_TRACK: u8 = 0x28;
    pub const ASSIGN_SEND: u8 = 0x29;
    pub const ASSIGN_PAN: u8 = 0x2A;
    pub const ASSIGN_PLUGIN: u8 = 0x2B;
    pub const ASSIGN_EQ: u8 = 0x2C;
    pub const ASSIGN_INSTRUMENT: u8 = 0x2D;
    pub const BANK_LEFT: u8 = 0x2E;
    pub const BANK_RIGHT: u8 = 0x2F;
    pub const CHANNEL_LEFT: u8 = 0x30;
    pub const CHANNEL_RIGHT: u8 = 0x31;
    pub const FLIP: u8 = 0x32;
    pub const GLOBAL_VIEW: u8 = 0x33;
    pub const NAME_VALUE: u8 = 0x34;
    pub const SMPTE_BEATS: u8 = 0x35;
    pub const F1: u8 = 0x36;
    pub const VIEW_MIDI: u8 = 0x3E;
    pub const SHIFT: u8 = 0x46;
    pub const OPTION: u8 = 0x47;
    pub const CONTROL: u8 = 0x48;
    pub const CMD_ALT: u8 = 0x49;
    pub const READ_OFF: u8 = 0x4A;
    pub const WRITE: u8 = 0x4B;
    pub const TRIM: u8 = 0x4C;
    pub const TOUCH: u8 = 0x4D;
    pub const LATCH: u8 = 0x4E;
    pub const GROUP: u8 = 0x4F;
    pub const SAVE: u8 = 0x50;
    pub const UNDO: u8 = 0x51;
    pub const CANCEL: u8 = 0x52;
    pub const ENTER: u8 = 0x53;
    pub const MARKER: u8 = 0x54;
    pub const NUDGE: u8 = 0x55;
    pub const CYCLE: u8 = 0x56;
    pub const DROP: u8 = 0x57;
    pub const REPLACE: u8 = 0x58;
    pub const CLICK: u8 = 0x59;
    pub const SOLO_GLOBAL: u8 = 0x5A;
    pub const REWIND: u8 = 0x5B;
    pub const FAST_FWD: u8 = 0x5C;
    pub const STOP: u8 = 0x5D;
    pub const PLAY: u8 = 0x5E;
    pub const RECORD: u8 = 0x5F;
    pub const UP: u8 = 0x60;
    pub const DOWN: u8 = 0x61;
    pub const LEFT: u8 = 0x62;
    pub const RIGHT: u8 = 0x63;
    pub const ZOOM: u8 = 0x64;
    pub const SCRUB: u8 = 0x65;
    pub const USER_A: u8 = 0x66;
    pub const USER_B: u8 = 0x67;
    /// Tocco dei fader 1–8 (0x68–0x6F) e del master (0x70).
    pub const FADER_TOUCH: u8 = 0x68;
    pub const LED_SMPTE: u8 = 0x71;
    pub const LED_BEATS: u8 = 0x72;
    pub const LED_RUDE_SOLO: u8 = 0x73;
    pub const LED_RELAY: u8 = 0x76;

    /// Messaggio ricevuto dalla superficie.
    #[derive(Clone, Debug, PartialEq)]
    pub enum In {
        Button { note: u8, down: bool },
        /// Fader 0–7, 8 = master; valore a 14 bit.
        Fader { ch: u8, value: u16 },
        /// Rotazione di un V-Pot (scatti, + = orario).
        VPot { ch: u8, delta: i32 },
        Jog(i32),
        /// Risposta all'interrogazione: numero di serie e sfida.
        Query { serial: [u8; 7], challenge: [u8; 4] },
        /// Conferma del collegamento.
        Confirmed { serial: [u8; 7] },
        Version(String),
        Error,
    }

    /// Valore relativo Mackie (bit 6 = antiorario, bit 0–5 = scatti).
    pub fn rel(v: u8) -> i32 {
        let n = (v & 0x3F) as i32;
        if v & 0x40 != 0 { -n } else { n }
    }

    /// Decodifica un messaggio della superficie `id` (Mackie, XT, Logic Control).
    pub fn decode(b: &[u8], id: u8) -> Option<In> {
        let st = *b.first()?;
        match st & 0xF0 {
            0x90 | 0x80 if b.len() >= 3 => Some(In::Button { note: b[1], down: st & 0xF0 == 0x90 && b[2] > 0 }),
            0xE0 if b.len() >= 3 => Some(In::Fader { ch: st & 0x0F, value: (b[1] as u16 & 0x7F) | ((b[2] as u16 & 0x7F) << 7) }),
            0xB0 if b.len() >= 3 && (0x10..0x18).contains(&b[1]) => Some(In::VPot { ch: b[1] - 0x10, delta: rel(b[2]) }),
            0xB0 if b.len() >= 3 && b[1] == 0x3C => Some(In::Jog(rel(b[2]))),
            0xF0 if b.len() >= 7 && b[..4] == HDR && b[4] == id => match b[5] {
                0x01 if b.len() >= 18 => Some(In::Query { serial: b[6..13].try_into().ok()?, challenge: b[13..17].try_into().ok()? }),
                0x03 if b.len() >= 14 => Some(In::Confirmed { serial: b[6..13].try_into().ok()? }),
                0x04 => Some(In::Error),
                0x14 => Some(In::Version(b[6..b.len() - 1].iter().map(|c| *c as char).collect())),
                _ => None,
            },
            _ => None,
        }
    }

    /// Interrogazione del dispositivo (Device Query).
    pub fn query(id: u8) -> Vec<u8> {
        sysex(id, &[0x00])
    }
    pub fn version_request(id: u8) -> Vec<u8> {
        sysex(id, &[0x13, 0x00])
    }
    /// Messa fuori linea (alla chiusura o con Ignora tutte le superfici).
    pub fn go_offline(id: u8) -> Vec<u8> {
        sysex(id, &[0x0F, 0x7F])
    }
    /// Risposta alla sfida del dispositivo (Host Connection Reply).
    pub fn reply(id: u8, serial: &[u8; 7], c: &[u8; 4]) -> Vec<u8> {
        let (c1, c2, c3, c4) = (c[0] as i32, c[1] as i32, c[2] as i32, c[3] as i32);
        let l1 = 0x7F & (c1 + (c2 ^ 0x0A) - c4);
        let l2 = 0x7F & ((c3 >> 4) ^ (c1 + c4));
        let l3 = 0x7F & ((c4 - (c3 << 2)) ^ (c1 | c2));
        let l4 = 0x7F & (c2 - c3 + (0xF0 ^ (c4 << 4)));
        let mut d = vec![0x02];
        d.extend_from_slice(serial);
        d.extend([l1 as u8, l2 as u8, l3 as u8, l4 as u8]);
        sysex(id, &d)
    }
    /// Clic dei pulsanti del trasporto.
    pub fn transport_click(id: u8, on: bool) -> Vec<u8> {
        sysex(id, &[0x0A, on as u8])
    }
    /// Spegnimento dell'LCD dopo `min` minuti.
    pub fn backlight(id: u8, min: u8) -> Vec<u8> {
        sysex(id, &[0x0B, min.min(0x7F)])
    }
    /// Fader mobili senza tocco.
    pub fn touchless(id: u8, on: bool) -> Vec<u8> {
        sysex(id, &[0x0C, on as u8])
    }
    /// Sensibilità al tocco di un fader (0–4).
    pub fn touch_sensitivity(id: u8, ch: u8, v: u8) -> Vec<u8> {
        sysex(id, &[0x0E, ch, v.min(4)])
    }
    pub fn sysex(id: u8, data: &[u8]) -> Vec<u8> {
        let mut v = HDR.to_vec();
        v.push(id);
        v.extend_from_slice(data);
        v.push(0xF7);
        v
    }

    /// Posizione di un fader (pitch bend a 14 bit).
    pub fn fader(ch: u8, v: u16) -> Vec<u8> {
        let v = v.min(0x3FFF);
        vec![0xE0 | (ch & 0x0F), (v & 0x7F) as u8, (v >> 7) as u8]
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Led {
        Off,
        On,
        Blink,
    }
    pub fn led(note: u8, s: Led) -> Vec<u8> {
        vec![0x90, note, match s {
            Led::Off => 0,
            Led::On => 0x7F,
            Led::Blink => 0x01,
        }]
    }

    /// Modo dell'anello di LED del V-Pot: punto singolo, barra dal centro, barra da sinistra, ampiezza.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Ring {
        Dot = 0,
        BoostCut = 1,
        Wrap = 2,
        Spread = 3,
    }
    /// Anello del V-Pot: `frac` 0..1 (None = spento).
    pub fn ring(ch: u8, mode: Ring, frac: Option<f32>, center: bool) -> Vec<u8> {
        let pos = match frac {
            None => 0,
            Some(f) => match mode {
                Ring::Spread => 1 + (f.clamp(0.0, 1.0) * 5.0).round() as u8,
                _ => 1 + (f.clamp(0.0, 1.0) * 10.0).round() as u8,
            },
        };
        vec![0xB0, 0x30 + (ch & 7), ((center as u8) << 6) | ((mode as u8) << 4) | pos]
    }

    /// LCD a 2 righe × 56 caratteri: testo dalla posizione `offset` (0–111).
    pub fn lcd(id: u8, offset: u8, text: &str) -> Vec<u8> {
        let mut d = vec![0x12, offset.min(111)];
        d.extend(text.chars().take(112 - offset.min(111) as usize).map(|c| if c.is_ascii() && !c.is_ascii_control() { c as u8 } else { b'?' }));
        sysex(id, &d)
    }

    /// Strisce dell'LCD: 8 campi di 7 caratteri (6 + spazio).
    pub fn strip_line(cells: &[String]) -> String {
        let mut s = String::new();
        for k in 0..8 {
            let c: String = cells.get(k).map(|c| c.chars().filter(|c| c.is_ascii()).take(6).collect()).unwrap_or_default();
            s.push_str(&format!("{c:<6} "));
        }
        s
    }

    /// Carattere del display a 7 segmenti.
    pub fn seg_char(c: char) -> u8 {
        let u = c.to_ascii_uppercase() as u32;
        match u {
            0x40..=0x5F => (u - 0x40) as u8,
            0x20..=0x3F => u as u8,
            _ => 0x20,
        }
    }
    /// Display del tempo (10 cifre, da sinistra): CC 0x49 … 0x40. `dots` = cifre con il punto.
    pub fn timecode(digits: &str, dots: &[usize]) -> Vec<Vec<u8>> {
        let ch: Vec<char> = format!("{digits:>10}").chars().rev().take(10).collect();
        let n = ch.len();
        (0..n)
            .map(|k| {
                let from_left = n - 1 - k;
                let dot = if dots.contains(&from_left) { 0x40 } else { 0 };
                vec![0xB0, 0x40 + k as u8, seg_char(ch[k]) | dot]
            })
            .collect()
    }
    /// Display dell'assegnazione (2 caratteri).
    pub fn assignment(text: &str) -> Vec<Vec<u8>> {
        let c: Vec<char> = format!("{text:>2}").chars().collect();
        vec![vec![0xB0, 0x4B, seg_char(c[0])], vec![0xB0, 0x4A, seg_char(c[1])]]
    }
    /// Misuratore del canale (livello 0–12, aftertouch di canale).
    pub fn meter(ch: u8, level: u8) -> Vec<u8> {
        vec![0xD0, ((ch & 7) << 4) | level.min(0x0C)]
    }
    /// Livello 0–12 per un valore in dB.
    pub fn meter_level(db: f32) -> u8 {
        if db <= -60.0 { 0 } else { (((db + 60.0) / 60.0) * 12.0).round().clamp(0.0, 12.0) as u8 }
    }

    /// Nome del controllo (campo Nome controllo delle assegnazioni).
    pub fn control_name(note: u8) -> String {
        const G: [&str; 6] = ["Rec/Rdy", "Solo", "Mute", "Select", "V-Pot", "Touch"];
        match note {
            0x00..=0x27 => format!("{} {}", G[(note / 8) as usize], note % 8 + 1),
            0x36..=0x3D => format!("F{}", note - 0x35),
            0x68..=0x6F => format!("Fader {} Touch", note - 0x67),
            0x70 => "Master Touch".into(),
            _ => {
                const N: [&str; 64] = [
                    "Track", "Send", "Pan/Surround", "Plug-in", "EQ", "Instrument", "Bank Left", "Bank Right", "Channel Left", "Channel Right", "Flip", "Global View", "Name/Value", "SMPTE/Beats", "", "", "", "", "", "", "", "", "MIDI Tracks", "Inputs", "Audio Tracks", "Audio Instrument", "Aux", "Busses", "Outputs", "User", "Shift", "Option", "Control", "Cmd/Alt", "Read/Off", "Write", "Trim", "Touch", "Latch", "Group", "Save", "Undo", "Cancel", "Enter", "Marker", "Nudge", "Cycle", "Drop", "Replace", "Click", "Solo", "Rewind", "Fast Fwd", "Stop", "Play", "Record", "Cursor Up", "Cursor Down", "Cursor Left", "Cursor Right", "Zoom", "Scrub", "User A", "User B",
                ];
                N.get((note as usize).wrapping_sub(0x28)).filter(|s| !s.is_empty()).map(|s| s.to_string()).unwrap_or_else(|| format!("Button {note:02X}"))
            }
        }
    }
}

// =====================================================================================
// HUI
// =====================================================================================

pub mod hui {
    pub const HDR: [u8; 6] = [0xF0, 0x00, 0x00, 0x66, 0x05, 0x00];
    // Porte delle zone delle strisce 0–7.
    pub const P_TOUCH: u8 = 0;
    pub const P_SELECT: u8 = 1;
    pub const P_MUTE: u8 = 2;
    pub const P_SOLO: u8 = 3;
    pub const P_AUTO: u8 = 4;
    pub const P_VSEL: u8 = 5;
    pub const P_INSERT: u8 = 6;
    pub const P_REC: u8 = 7;
    /// Zona banchi: canale ←, banco ←, canale →, banco →.
    pub const Z_BANK: u8 = 0x0A;
    /// Zona del trasporto: 1 riavvolgi, 2 avanti veloce, 3 stop, 4 play, 5 registra.
    pub const Z_TRANSPORT: u8 = 0x0E;

    #[derive(Clone, Debug, PartialEq)]
    pub enum In {
        /// Risposta al ping (90 00 7F).
        Ping,
        Switch { zone: u8, port: u8, down: bool },
        Fader { ch: u8, value: u16 },
        VPot { ch: u8, delta: i32 },
        Jog(i32),
    }

    /// Decodificatore con stato (la zona selezionata e la parte alta dei fader).
    #[derive(Clone, Debug, Default)]
    pub struct Decoder {
        zone: u8,
        msb: [u8; 8],
    }

    impl Decoder {
        pub fn decode(&mut self, b: &[u8]) -> Vec<In> {
            let mut out = Vec::new();
            if b.len() < 3 {
                return out;
            }
            let st = b[0] & 0xF0;
            if st == 0x90 && b[1] == 0 && b[2] == 0x7F {
                out.push(In::Ping);
                return out;
            }
            if st != 0xB0 {
                return out;
            }
            // Messaggi consecutivi (running status) nello stesso pacchetto.
            let mut k = 1;
            while k + 1 < b.len() {
                let (c, v) = (b[k], b[k + 1]);
                match c {
                    0x0F => self.zone = v,
                    0x2F => out.push(In::Switch { zone: self.zone, port: v & 0x0F, down: v & 0x40 != 0 }),
                    0x00..=0x07 => self.msb[c as usize] = v,
                    0x20..=0x27 => out.push(In::Fader { ch: c - 0x20, value: ((self.msb[(c - 0x20) as usize] as u16) << 7) | v as u16 }),
                    0x40..=0x47 => out.push(In::VPot { ch: c - 0x40, delta: rel(v) }),
                    0x0D => out.push(In::Jog(rel(v))),
                    _ => {}
                }
                k += 2;
                if k < b.len() && b[k] & 0x80 != 0 {
                    k += 1;
                }
            }
            out
        }
    }

    /// Valore relativo HUI (bit 6 = orario).
    pub fn rel(v: u8) -> i32 {
        let n = (v & 0x3F) as i32;
        if v & 0x40 != 0 { n } else { -n }
    }

    /// Ping dell'host (ogni secondo).
    pub fn ping() -> Vec<u8> {
        vec![0x90, 0x00, 0x00]
    }
    pub fn led(zone: u8, port: u8, on: bool) -> Vec<u8> {
        vec![0xB0, 0x0C, zone, 0x2C, port | if on { 0x40 } else { 0 }]
    }
    pub fn fader(ch: u8, v: u16) -> Vec<u8> {
        let v = v.min(0x3FFF);
        vec![0xB0, ch & 7, (v >> 7) as u8, 0x20 + (ch & 7), (v & 0x7F) as u8]
    }
    /// Anello del V-Pot: valore 0x00–0x0B (punto) + 0x40 per il LED centrale.
    pub fn ring(ch: u8, frac: Option<f32>) -> Vec<u8> {
        let v = frac.map(|f| 1 + (f.clamp(0.0, 1.0) * 10.0).round() as u8).unwrap_or(0);
        vec![0xB0, 0x10 + (ch & 7), v]
    }
    /// Striscia (4 caratteri) del canale `ch`.
    pub fn strip(ch: u8, text: &str) -> Vec<u8> {
        let mut v = HDR.to_vec();
        v.extend([0x10, ch & 7]);
        let t: String = format!("{:<4}", text.chars().filter(|c| c.is_ascii()).take(4).collect::<String>());
        v.extend(t.bytes());
        v.push(0xF7);
        v
    }
    /// Display principale: zona 0–7 di 10 caratteri.
    pub fn main_display(zone: u8, text: &str) -> Vec<u8> {
        let mut v = HDR.to_vec();
        v.extend([0x12, zone & 7]);
        let t: String = format!("{:<10}", text.chars().filter(|c| c.is_ascii()).take(10).collect::<String>());
        v.extend(t.bytes());
        v.push(0xF7);
        v
    }
    /// Display del tempo: 8 cifre (da sinistra), 0x10 = con il punto.
    pub fn timecode(digits: &str, dots: &[usize]) -> Vec<u8> {
        let ch: Vec<char> = format!("{digits:>8}").chars().rev().take(8).collect();
        let n = ch.len();
        let mut v = HDR.to_vec();
        v.push(0x11);
        for (k, c) in ch.iter().enumerate() {
            let d = c.to_digit(10).map(|d| d as u8).unwrap_or(0);
            v.push(d | if dots.contains(&(n - 1 - k)) { 0x10 } else { 0 });
        }
        v.push(0xF7);
        v
    }
    pub fn control_name(zone: u8, port: u8) -> String {
        match zone {
            0..=7 => format!("{} {}", ["Touch", "Select", "Mute", "Solo", "Auto", "V-Sel", "Insert", "Rec/Rdy"][(port & 7) as usize], zone + 1),
            Z_BANK => ["Channel Left", "Bank Left", "Channel Right", "Bank Right"].get(port as usize).map(|s| s.to_string()).unwrap_or_else(|| format!("Bank {port}")),
            Z_TRANSPORT => ["Talkback", "Rewind", "Fast Fwd", "Stop", "Play", "Record"].get(port as usize).map(|s| s.to_string()).unwrap_or_else(|| format!("Transport {port}")),
            _ => format!("Zone {zone:02X} Port {port}"),
        }
    }
}

// =====================================================================================
// OSC
// =====================================================================================

pub mod osc {
    #[derive(Clone, Debug, PartialEq)]
    pub enum Arg {
        F(f32),
        I(i32),
        S(String),
    }

    fn pad(v: &mut Vec<u8>) {
        while v.len() % 4 != 0 {
            v.push(0);
        }
    }
    fn put_str(v: &mut Vec<u8>, s: &str) {
        v.extend(s.bytes());
        v.push(0);
        pad(v);
    }

    pub fn encode(addr: &str, args: &[Arg]) -> Vec<u8> {
        let mut v = Vec::new();
        put_str(&mut v, addr);
        let mut tags = String::from(",");
        for a in args {
            tags.push(match a {
                Arg::F(_) => 'f',
                Arg::I(_) => 'i',
                Arg::S(_) => 's',
            });
        }
        put_str(&mut v, &tags);
        for a in args {
            match a {
                Arg::F(f) => v.extend(f.to_be_bytes()),
                Arg::I(i) => v.extend(i.to_be_bytes()),
                Arg::S(s) => put_str(&mut v, s),
            }
        }
        v
    }

    fn get_str(b: &[u8], pos: &mut usize) -> Option<String> {
        let start = *pos;
        let end = start + b.get(start..)?.iter().position(|c| *c == 0)?;
        let s = String::from_utf8(b[start..end].to_vec()).ok()?;
        *pos = (end + 4) & !3;
        Some(s)
    }

    pub fn decode(b: &[u8]) -> Option<(String, Vec<Arg>)> {
        let mut pos = 0;
        let addr = get_str(b, &mut pos)?;
        if !addr.starts_with('/') {
            return None;
        }
        let mut args = Vec::new();
        if pos >= b.len() {
            return Some((addr, args));
        }
        let tags = get_str(b, &mut pos)?;
        for t in tags.chars().skip(1) {
            match t {
                'f' => {
                    args.push(Arg::F(f32::from_be_bytes(b.get(pos..pos + 4)?.try_into().ok()?)));
                    pos += 4;
                }
                'i' => {
                    args.push(Arg::I(i32::from_be_bytes(b.get(pos..pos + 4)?.try_into().ok()?)));
                    pos += 4;
                }
                's' => args.push(Arg::S(get_str(b, &mut pos)?)),
                _ => return None,
            }
        }
        Some((addr, args))
    }

    /// Primo argomento numerico.
    pub fn number(args: &[Arg]) -> Option<f32> {
        args.iter().find_map(|a| match a {
            Arg::F(f) => Some(*f),
            Arg::I(i) => Some(*i as f32),
            Arg::S(_) => None,
        })
    }
}

// =====================================================================================
// Controller a griglia per Live Loops (layout «programmer» dei Launchpad: note 11–88)
// =====================================================================================

pub mod grid {
    /// Messaggio dalla griglia: pad (x 0–7 da sinistra, y 0–7 dall'alto), pulsanti laterali
    /// (riga 0–7), superiori (0–7) e inferiori (0–7).
    #[derive(Clone, Debug, PartialEq)]
    pub enum In {
        Pad { x: u8, y: u8, down: bool },
        Side { row: u8, down: bool },
        Top { k: u8, down: bool },
        Bottom { k: u8, down: bool },
    }

    /// Nota del pad (riga 1 = in basso).
    pub fn pad_note(x: u8, y: u8) -> u8 {
        (8 - y.min(7)) * 10 + x.min(7) + 1
    }

    pub fn decode(b: &[u8]) -> Option<In> {
        if b.len() < 3 {
            return None;
        }
        let down = b[2] > 0 && b[0] & 0xF0 != 0x80;
        let n = b[1];
        match b[0] & 0xF0 {
            0x90 | 0x80 | 0xA0 if (11..=88).contains(&n) && (1..=8).contains(&(n % 10)) => Some(In::Pad { x: n % 10 - 1, y: 8 - n / 10, down }),
            0xB0 if (19..=89).contains(&n) && n % 10 == 9 => Some(In::Side { row: 8 - n / 10, down }),
            0xB0 if (91..=98).contains(&n) => Some(In::Top { k: n - 91, down }),
            0xB0 if (1..=8).contains(&n) => Some(In::Bottom { k: n - 1, down }),
            _ => None,
        }
    }

    /// Stato di una cella per i LED.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Cell {
        Empty,
        Stopped,
        Playing,
        Queued,
        Recording,
    }

    /// LED del pad: colore della tavolozza (0 spento, 45 blu, 21 verde, 5 rosso); in coda
    /// lampeggia (canale 2).
    pub fn pad_led(x: u8, y: u8, c: Cell) -> Vec<u8> {
        let (ch, col) = match c {
            Cell::Empty => (0, 0),
            Cell::Stopped => (0, 45),
            Cell::Playing => (0, 21),
            Cell::Queued => (1, 21),
            Cell::Recording => (0, 5),
        };
        vec![0x90 | ch, pad_note(x, y), col]
    }
    /// LED di un pulsante (CC): acceso con colore `col`.
    pub fn button_led(cc: u8, col: u8) -> Vec<u8> {
        vec![0xB0, cc, col]
    }
    pub fn side_cc(row: u8) -> u8 {
        (8 - row.min(7)) * 10 + 9
    }

    /// Cella (indice traccia, indice scena) di un pad con l'orientamento del dispositivo:
    /// 0 = 90° a sinistra (colonne = tracce, righe = scene), 1 = 90° a destra (colonne = scene, righe = tracce).
    pub fn cell_of(x: u8, y: u8, orientation: u8, track_off: u32, scene_off: u32) -> (u32, u32) {
        if orientation == 0 { (track_off + x as u32, scene_off + y as u32) } else { (track_off + y as u32, scene_off + x as u32) }
    }
}

// =====================================================================================
// Mappa OSC predefinita
// =====================================================================================

pub mod oscmap {
    /// Comando della mappa OSC predefinita (N = striscia 1–8 del banco).
    #[derive(Clone, Debug, PartialEq)]
    pub enum Cmd {
        Play,
        Stop,
        Record,
        Cycle,
        Rewind,
        Forward,
        BankLeft,
        BankRight,
        MasterVolume,
        Strip { n: u8, what: Strip },
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Strip {
        Volume,
        Pan,
        Mute,
        Solo,
        Rec,
        Select,
        Send(u8),
    }

    /// Percorsi documentati (percorso, descrizione IT, EN).
    pub const PATHS: [(&str, &str, &str); 18] = [
        ("/transport/play", "Riproduci (1)", "Play (1)"),
        ("/transport/stop", "Stop (1)", "Stop (1)"),
        ("/transport/record", "Registra (1)", "Record (1)"),
        ("/transport/cycle", "Ciclo (1)", "Cycle (1)"),
        ("/transport/rewind", "Indietro di una battuta (1)", "Back one bar (1)"),
        ("/transport/forward", "Avanti di una battuta (1)", "Forward one bar (1)"),
        ("/bank/left", "Banco precedente (1)", "Previous bank (1)"),
        ("/bank/right", "Banco successivo (1)", "Next bank (1)"),
        ("/master/volume", "Volume master 0.0–1.0", "Master volume 0.0–1.0"),
        ("/track/N/volume", "Volume della striscia N (1–8) 0.0–1.0", "Strip N (1–8) volume 0.0–1.0"),
        ("/track/N/pan", "Pan 0.0–1.0 (0.5 = centro)", "Pan 0.0–1.0 (0.5 = center)"),
        ("/track/N/mute", "Mute 0/1", "Mute 0/1"),
        ("/track/N/solo", "Solo 0/1", "Solo 0/1"),
        ("/track/N/rec", "Abilita registrazione 0/1", "Record enable 0/1"),
        ("/track/N/select", "Seleziona la traccia (1)", "Select track (1)"),
        ("/track/N/send/K", "Livello mandata K 0.0–1.0", "Send K level 0.0–1.0"),
        ("/track/N/name", "Uscita: nome della traccia (stringa)", "Out: track name (string)"),
        ("/time/beats, /time/smpte", "Uscita: posizione (stringa)", "Out: position (string)"),
    ];

    pub fn parse(addr: &str) -> Option<Cmd> {
        let p: Vec<&str> = addr.trim_matches('/').split('/').collect();
        Some(match p.as_slice() {
            ["transport", "play"] => Cmd::Play,
            ["transport", "stop"] => Cmd::Stop,
            ["transport", "record"] => Cmd::Record,
            ["transport", "cycle"] => Cmd::Cycle,
            ["transport", "rewind"] => Cmd::Rewind,
            ["transport", "forward"] => Cmd::Forward,
            ["bank", "left"] => Cmd::BankLeft,
            ["bank", "right"] => Cmd::BankRight,
            ["master", "volume"] => Cmd::MasterVolume,
            ["track", n, rest @ ..] => {
                let n: u8 = n.parse().ok().filter(|n| (1..=8).contains(n))?;
                let what = match rest {
                    ["volume"] => Strip::Volume,
                    ["pan"] => Strip::Pan,
                    ["mute"] => Strip::Mute,
                    ["solo"] => Strip::Solo,
                    ["rec"] => Strip::Rec,
                    ["select"] => Strip::Select,
                    ["send", k] => Strip::Send(k.parse::<u8>().ok().filter(|k| *k >= 1)? - 1),
                    _ => return None,
                };
                Cmd::Strip { n: n - 1, what }
            }
            _ => return None,
        })
    }
    /// Percorso di una striscia (per il feedback).
    pub fn strip_path(n: u8, what: Strip) -> String {
        let w = match what {
            Strip::Volume => "volume".to_string(),
            Strip::Pan => "pan".into(),
            Strip::Mute => "mute".into(),
            Strip::Solo => "solo".into(),
            Strip::Rec => "rec".into(),
            Strip::Select => "select".into(),
            Strip::Send(k) => format!("send/{}", k + 1),
        };
        format!("/track/{}/{w}", n + 1)
    }
}

// =====================================================================================
// Game controller (pulsanti)
// =====================================================================================

/// Nomi dei pulsanti di un game controller standard (bit della maschera XInput).
pub const GAME_BUTTONS: [(u16, &str); 14] = [
    (0x0001, "D-Pad Up"),
    (0x0002, "D-Pad Down"),
    (0x0004, "D-Pad Left"),
    (0x0008, "D-Pad Right"),
    (0x0010, "Start"),
    (0x0020, "Back"),
    (0x0040, "Left Stick"),
    (0x0080, "Right Stick"),
    (0x0100, "Left Shoulder"),
    (0x0200, "Right Shoulder"),
    (0x1000, "A"),
    (0x2000, "B"),
    (0x4000, "X"),
    (0x8000, "Y"),
];

/// Pulsanti cambiati tra due maschere: (nome, premuto).
pub fn game_changes(old: u16, new: u16) -> Vec<(&'static str, bool)> {
    GAME_BUTTONS.iter().filter(|(m, _)| (old ^ new) & m != 0).map(|(m, n)| (*n, new & m != 0)).collect()
}

// =====================================================================================
// Configurazione: dispositivi e gruppi
// =====================================================================================

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Protocol {
    #[default]
    Mackie,
    MackieXt,
    LogicControl,
    LogicControlXt,
    Hui,
    Osc,
    /// Controller USB MIDI con assegnazione automatica (script generico).
    Generic,
    /// Spia di registrazione.
    RecLight,
    /// Controller a griglia per Live Loops (Novation Launchpad, modo programmer).
    Grid,
    /// Controller con integrazione DAW dei produttori (`dawctl`).
    KompleteKontrol,
    Launchkey,
    Launchkey4,
    Apc40,
    ApcMini,
    ApcMini2,
    /// Arturia KeyLab / MiniLab e Akai MPK in modo DAW (Mackie Control sulla porta DAW).
    KeyLab,
    MiniLab,
    Mpk,
}

impl Protocol {
    pub const ALL: [Protocol; 18] = [
        Protocol::Mackie,
        Protocol::MackieXt,
        Protocol::LogicControl,
        Protocol::LogicControlXt,
        Protocol::Hui,
        Protocol::Grid,
        Protocol::KompleteKontrol,
        Protocol::Launchkey,
        Protocol::Launchkey4,
        Protocol::Apc40,
        Protocol::ApcMini,
        Protocol::ApcMini2,
        Protocol::KeyLab,
        Protocol::MiniLab,
        Protocol::Mpk,
        Protocol::Osc,
        Protocol::Generic,
        Protocol::RecLight,
    ];
    /// Protocollo DAW del produttore (codifica in `dawctl`).
    pub fn daw_kind(self) -> Option<crate::dawctl::Kind> {
        use crate::dawctl::Kind;
        match self {
            Protocol::KompleteKontrol => Some(Kind::Kontrol),
            Protocol::Launchkey => Some(Kind::Launchkey3),
            Protocol::Launchkey4 => Some(Kind::Launchkey4),
            Protocol::Apc40 => Some(Kind::Apc40),
            Protocol::ApcMini => Some(Kind::ApcMini),
            Protocol::ApcMini2 => Some(Kind::ApcMini2),
            _ => None,
        }
    }
    /// Riconoscimento dal nome della porta MIDI (porte DAW dei controller dei produttori).
    pub fn from_port_name(port: &str) -> Option<Protocol> {
        use crate::dawctl::Kind;
        if let Some(k) = crate::dawctl::detect(port) {
            return Some(match k {
                Kind::Kontrol => Protocol::KompleteKontrol,
                Kind::Launchkey3 => Protocol::Launchkey,
                Kind::Launchkey4 => Protocol::Launchkey4,
                Kind::Apc40 => Protocol::Apc40,
                Kind::ApcMini => Protocol::ApcMini,
                Kind::ApcMini2 => Protocol::ApcMini2,
            });
        }
        let l = port.to_lowercase();
        let daw = l.contains("daw") || l.contains("mcu") || l.starts_with("midiin2") || l.starts_with("midiout2");
        if l.contains("keylab") && daw {
            return Some(Protocol::KeyLab);
        }
        if l.contains("minilab") && daw {
            return Some(Protocol::MiniLab);
        }
        if l.contains("mpk") && (l.contains("remote") || daw) {
            return Some(Protocol::Mpk);
        }
        None
    }
    /// Modello (elenco della finestra Installa).
    pub fn model(self) -> &'static str {
        match self {
            Protocol::Mackie => "Mackie Control",
            Protocol::MackieXt => "Mackie Control XT",
            Protocol::LogicControl => "Emagic LC",
            Protocol::LogicControlXt => "Emagic LC XT",
            Protocol::Hui => "HUI",
            Protocol::Osc => tx("Dispositivo OSC", "OSC Device"),
            Protocol::Generic => tx("Controller USB MIDI generico", "Generic USB MIDI Controller"),
            Protocol::RecLight => tx("Spia di registrazione", "Recording Light"),
            Protocol::Grid => "Launchpad",
            Protocol::KompleteKontrol => "Komplete Kontrol S MK2/MK3, A, M",
            Protocol::Launchkey => "Launchkey MK3",
            Protocol::Launchkey4 => "Launchkey MK4",
            Protocol::Apc40 => "APC40 MKII",
            Protocol::ApcMini => "APC mini",
            Protocol::ApcMini2 => "APC mini MK2",
            Protocol::KeyLab => "KeyLab (DAW)",
            Protocol::MiniLab => "MiniLab (DAW)",
            Protocol::Mpk => "MPK (DAW)",
        }
    }
    pub fn manufacturer(self) -> &'static str {
        match self {
            Protocol::Mackie | Protocol::MackieXt | Protocol::Hui => "Mackie",
            Protocol::LogicControl | Protocol::LogicControlXt => "Mackie / Emagic",
            Protocol::Grid | Protocol::Launchkey | Protocol::Launchkey4 => "Novation",
            Protocol::KompleteKontrol => "Native Instruments",
            Protocol::Apc40 | Protocol::ApcMini | Protocol::ApcMini2 | Protocol::Mpk => "Akai",
            Protocol::KeyLab | Protocol::MiniLab => "Arturia",
            _ => tx("Generico", "Generic"),
        }
    }
    /// Modulo interno di supporto.
    pub fn module(self) -> &'static str {
        match self {
            Protocol::Mackie | Protocol::LogicControl => "Mackie Control",
            Protocol::MackieXt | Protocol::LogicControlXt => "Mackie Control XT",
            Protocol::Hui => "HUI",
            Protocol::Osc => "OSC",
            Protocol::Generic => tx("Script generico", "Generic Script"),
            Protocol::RecLight => tx("Spia di registrazione", "Recording Light"),
            Protocol::Grid => tx("Griglia Live Loops", "Live Loops Grid"),
            Protocol::KompleteKontrol => "NI Host Integration",
            Protocol::Launchkey | Protocol::Launchkey4 => tx("Launchkey (modo DAW)", "Launchkey (DAW mode)"),
            Protocol::Apc40 | Protocol::ApcMini | Protocol::ApcMini2 => tx("APC (Live Loops)", "APC (Live Loops)"),
            Protocol::KeyLab | Protocol::MiniLab | Protocol::Mpk => "Mackie Control",
        }
    }
    /// Identificativo SysEx Mackie.
    pub fn mcu_id(self) -> Option<u8> {
        match self {
            Protocol::Mackie => Some(mcu::ID_MAIN),
            Protocol::MackieXt => Some(mcu::ID_XT),
            Protocol::LogicControl => Some(mcu::ID_LC),
            Protocol::LogicControlXt => Some(mcu::ID_LC_XT),
            Protocol::KeyLab | Protocol::MiniLab | Protocol::Mpk => Some(mcu::ID_MAIN),
            _ => None,
        }
    }
    /// Fader della striscia (senza il master).
    pub fn faders(self) -> u32 {
        match self {
            Protocol::Mackie | Protocol::MackieXt | Protocol::LogicControl | Protocol::LogicControlXt | Protocol::Hui | Protocol::Osc => 8,
            Protocol::Generic => 1,
            Protocol::RecLight => 0,
            Protocol::Grid => 8,
            Protocol::KompleteKontrol | Protocol::Launchkey | Protocol::Launchkey4 | Protocol::Apc40 | Protocol::ApcMini | Protocol::ApcMini2 => 8,
            Protocol::KeyLab | Protocol::Mpk => 8,
            Protocol::MiniLab => 4,
        }
    }
    /// Si trova con la scansione (risponde all'interrogazione).
    pub fn scannable(self) -> bool {
        (self.mcu_id().is_some() && !self.by_name()) || self == Protocol::Hui
    }
    /// Si trova alla scansione dal nome della porta MIDI.
    pub fn by_name(self) -> bool {
        self.daw_kind().is_some() || matches!(self, Protocol::KeyLab | Protocol::MiniLab | Protocol::Mpk)
    }
    /// Usa la griglia di Live Loops (pad = celle).
    pub fn live_grid(self) -> bool {
        self == Protocol::Grid || self.daw_kind().is_some_and(|k| crate::dawctl::grid_rows(k) > 0)
    }
    pub fn uses_midi(self) -> bool {
        self != Protocol::Osc
    }
}

/// Parametri speciali del dispositivo.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Special {
    // Logic Control / Mackie Control
    pub transport_click: bool,
    pub touchless: bool,
    pub touch_sensitivity: u8,
    pub backlight_min: u8,
    // OSC
    pub host: String,
    pub osc_out: u16,
    pub osc_in: u16,
    // Spia di registrazione
    pub rec_status: u8,
    pub rec_channel: u8,
    /// Data 1 per «Qualsiasi traccia pronta» e «In registrazione».
    pub rec_ready_data: u8,
    pub rec_recording_data: u8,
    pub rec_on_value: u8,
    /// Orientamento della griglia (controller a griglia): 0 = 90° a sinistra, 1 = 90° a destra.
    pub orientation: u8,
}

impl Default for Special {
    fn default() -> Self {
        Special { transport_click: true, touchless: false, touch_sensitivity: 3, backlight_min: 15, host: "127.0.0.1".into(), osc_out: 8000, osc_in: 7000, rec_status: 0x90, rec_channel: 0, rec_ready_data: 0, rec_recording_data: 1, rec_on_value: 127, orientation: 0 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Device {
    pub id: u64,
    pub protocol: Protocol,
    pub model: String,
    pub in_port: String,
    pub out_port: String,
    pub version: String,
    pub serial: String,
    pub color: [u8; 3],
    pub fader_bank_offset: u32,
    pub scene_offset: u32,
    /// Posizione nell'area Dispositivo: riga = gruppo, colonna = ordine nel gruppo.
    pub row: u32,
    pub col: u32,
    pub special: Special,
}

impl Default for Device {
    fn default() -> Self {
        Device { id: 0, protocol: Protocol::Mackie, model: String::new(), in_port: String::new(), out_port: String::new(), version: String::new(), serial: String::new(), color: [70, 140, 230], fader_bank_offset: 0, scene_offset: 0, row: 0, col: 0, special: Special::default() }
    }
}

// ---- Parametri del gruppo di superfici

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Flip {
    #[default]
    Off,
    Duplicate,
    Swap,
    Mute,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum StripView {
    #[default]
    Arrange,
    All,
    Tracks,
    Single,
}
/// Funzione dei V-Pot nelle strisce (Parametro striscia di canale).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum StripParamSel {
    Volume,
    #[default]
    Pan,
    Format,
    Input,
    Output,
    Automation,
    Group,
    Displayed,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum RelMode {
    #[default]
    Coarse,
    Full,
    Fine,
}
/// Modo dei V-Pot scelto dai pulsanti di assegnazione (Mackie): Traccia, Mandata, Pan, Plug-in, EQ, Strumento.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum VPotMode {
    Track,
    Send,
    #[default]
    Pan,
    Plugin,
    Eq,
    Instrument,
}

/// Parametri del gruppo di superfici (display, mandate e plug-in, altri).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GroupParams {
    // Display
    pub open_plugin_window: bool,
    pub follows_focused_view: bool,
    pub flip: Flip,
    /// Modo del display: false = nome, true = valore.
    pub display_value: bool,
    /// Visualizzazione orologio: false = battute, true = SMPTE.
    pub clock_smpte: bool,
    pub view: StripView,
    pub bank_tracks: i32,
    pub bank_all: i32,
    pub ll_column: i32,
    pub strip_param: StripParamSel,
    /// Parametro surround: Angolo, Diversità, LFE, Spread, X, Y, Centro, Elevazione.
    pub surround_param: u8,
    pub eq_band: i32,
    /// Parametro EQ: Frequenza, Guadagno, Q, Bypass.
    pub eq_param: u8,
    pub eq_page: i32,
    // Mandate e plug-in
    pub send_slot: i32,
    /// Parametro mandata: Destinazione, Livello, Posizione, Mute.
    pub send_param: u8,
    pub send_page: i32,
    pub split_upper: i32,
    pub inst_page: i32,
    pub inst_page_lower: i32,
    pub insert_midi: bool,
    pub insert_slot: i32,
    pub insert_midi_lower: bool,
    pub insert_slot_lower: i32,
    pub plugin_page: i32,
    pub plugin_page_lower: i32,
    pub strip_track: i32,
    pub strip_track_lower: i32,
    pub track_lock: bool,
    // Altri
    pub name_with_number: bool,
    /// Spostamento della pagina: false = di una pagina, true = di un parametro.
    pub page_shift_param: bool,
    pub relative: RelMode,
    pub mix_group: i32,
    pub group_page: i32,
    // Stato modificabile dalla superficie
    pub vpot_mode: VPotMode,
    /// Filtro della vista Tutti (8 tipi di striscia: MIDI, Ingresso, Audio, Strumento, Aux, Bus, Uscita, Master).
    pub all_filter: u8,
    /// Vista EQ della striscia di canale (true) o EQ multicanale (false).
    pub eq_strip_view: bool,
    /// Banchi dei fader per tipo nella vista Tutti con un solo tipo.
    pub bank_for: [i32; 7],
}

impl Default for GroupParams {
    fn default() -> Self {
        GroupParams {
            open_plugin_window: true,
            follows_focused_view: false,
            flip: Flip::Off,
            display_value: false,
            clock_smpte: false,
            view: StripView::Arrange,
            bank_tracks: 0,
            bank_all: 0,
            ll_column: 0,
            strip_param: StripParamSel::Pan,
            surround_param: 0,
            eq_band: 1,
            eq_param: 0,
            eq_page: 0,
            send_slot: 1,
            send_param: 1,
            send_page: 0,
            split_upper: 0,
            inst_page: 0,
            inst_page_lower: 0,
            insert_midi: false,
            insert_slot: 1,
            insert_midi_lower: false,
            insert_slot_lower: 1,
            plugin_page: 0,
            plugin_page_lower: 0,
            strip_track: 0,
            strip_track_lower: 0,
            track_lock: false,
            name_with_number: false,
            page_shift_param: false,
            relative: RelMode::Coarse,
            mix_group: 1,
            group_page: 0,
            vpot_mode: VPotMode::Pan,
            all_filter: 0xFF,
            eq_strip_view: false,
            bank_for: [0; 7],
        }
    }
}

/// Parametro del gruppo indirizzabile da un'assegnazione (classe Gruppo superfici di controllo).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum GroupParam {
    OpenPluginWindow,
    FollowsFocusedView,
    FlipMode,
    DisplayMode,
    ClockDisplay,
    ViewMode,
    FaderBankTracks,
    FaderBankAll,
    FaderBankCurrentView,
    LiveLoopsColumn,
    StripParameter,
    SurroundParameter,
    EqBand,
    EqParameter,
    EqPage,
    SendSlot,
    SendParameter,
    SendPage,
    SplitUpper,
    InstrumentPage,
    InstrumentPageLower,
    InsertType,
    InsertSlot,
    PluginPage,
    PluginPageLower,
    StripTrack,
    TrackLock,
    TrackNameFormat,
    PageShiftMode,
    RelativeMode,
    MixGroup,
    GroupPage,
    VPotMode,
    FilterAllView,
    FaderBankFor(u8),
}

impl GroupParam {
    pub const LIST: [GroupParam; 34] = [
        GroupParam::OpenPluginWindow,
        GroupParam::FollowsFocusedView,
        GroupParam::FlipMode,
        GroupParam::DisplayMode,
        GroupParam::ClockDisplay,
        GroupParam::ViewMode,
        GroupParam::FaderBankTracks,
        GroupParam::FaderBankAll,
        GroupParam::FaderBankCurrentView,
        GroupParam::LiveLoopsColumn,
        GroupParam::StripParameter,
        GroupParam::SurroundParameter,
        GroupParam::EqBand,
        GroupParam::EqParameter,
        GroupParam::EqPage,
        GroupParam::SendSlot,
        GroupParam::SendParameter,
        GroupParam::SendPage,
        GroupParam::SplitUpper,
        GroupParam::InstrumentPage,
        GroupParam::InstrumentPageLower,
        GroupParam::InsertType,
        GroupParam::InsertSlot,
        GroupParam::PluginPage,
        GroupParam::PluginPageLower,
        GroupParam::StripTrack,
        GroupParam::TrackLock,
        GroupParam::TrackNameFormat,
        GroupParam::PageShiftMode,
        GroupParam::RelativeMode,
        GroupParam::MixGroup,
        GroupParam::GroupPage,
        GroupParam::VPotMode,
        GroupParam::FilterAllView,
    ];
    pub fn label(self) -> String {
        match self {
            GroupParam::OpenPluginWindow => tx("Apri/Chiudi finestra plug-in", "Open/Close Plug-in Window").into(),
            GroupParam::FollowsFocusedView => tx("Segue la vista attiva", "Follows Focused View").into(),
            GroupParam::FlipMode => tx("Modalità Scambio", "Flip Mode").into(),
            GroupParam::DisplayMode => tx("Modo display", "Display Mode").into(),
            GroupParam::ClockDisplay => tx("Visualizzazione orologio", "Clock Display").into(),
            GroupParam::ViewMode => tx("Modo vista strisce di canale", "Channel Strip View Mode").into(),
            GroupParam::FaderBankTracks => tx("Banco fader per vista Tracce", "Fader Bank for Tracks View").into(),
            GroupParam::FaderBankAll => tx("Banco fader per vista Tutti", "Fader Bank for All View").into(),
            GroupParam::FaderBankCurrentView => tx("Banco fader per la vista attuale", "Fader Bank for Current View").into(),
            GroupParam::LiveLoopsColumn => tx("Banco colonne Live Loops", "Live Loops Column Bank").into(),
            GroupParam::StripParameter => tx("Parametro striscia di canale", "Channel Strip Parameter").into(),
            GroupParam::SurroundParameter => tx("Parametro surround", "Surround Parameter").into(),
            GroupParam::EqBand => tx("Banda EQ", "EQ Band").into(),
            GroupParam::EqParameter => tx("Parametro EQ", "EQ Parameter").into(),
            GroupParam::EqPage => tx("Pagina parametri di tutti gli EQ", "All EQs Parameter Page").into(),
            GroupParam::SendSlot => tx("Slot mandata", "Send Slot").into(),
            GroupParam::SendParameter => tx("Parametro mandata", "Send Parameter").into(),
            GroupParam::SendPage => tx("Pagina parametri di tutte le mandate", "All Sends Parameter Page").into(),
            GroupParam::SplitUpper => tx("Split: n. di parametri superiori", "Split: no. of upper parameters").into(),
            GroupParam::InstrumentPage => tx("Pagina parametri strumento", "Instrument Parameter Page").into(),
            GroupParam::InstrumentPageLower => tx("Pagina param. strum. (split inferiore)", "Inst Param Page (Split Lower)").into(),
            GroupParam::InsertType => tx("Tipo di insert", "Insert Type").into(),
            GroupParam::InsertSlot => tx("Slot insert", "Insert Slot").into(),
            GroupParam::PluginPage => tx("Pagina parametri plug-in", "Plug-in Parameter Page").into(),
            GroupParam::PluginPageLower => tx("Pagina param. plug-in (split inferiore)", "Plug-in Param Page (Split Lower)").into(),
            GroupParam::StripTrack => tx("Traccia striscia di canale", "Channel Strip Track").into(),
            GroupParam::TrackLock => tx("Blocco traccia", "Track Lock").into(),
            GroupParam::TrackNameFormat => tx("Formato nome traccia", "Track Name Format").into(),
            GroupParam::PageShiftMode => tx("Modo spostamento pagina parametri", "Parameter Page Shift Mode").into(),
            GroupParam::RelativeMode => tx("Modo modifica relativa", "Relative Change Mode").into(),
            GroupParam::MixGroup => tx("Gruppo mix", "Mix Group").into(),
            GroupParam::GroupPage => tx("Pagina parametri gruppo", "Group Parameter Page").into(),
            GroupParam::VPotMode => tx("Assegnazione V-Pot", "V-Pot Assignment").into(),
            GroupParam::FilterAllView => tx("Filtro per vista Tutti", "Filter for All View").into(),
            GroupParam::FaderBankFor(k) => crate::tf!("Banco fader per: {}", "Fader Bank for: {}", ALL_KINDS.get(k as usize).copied().unwrap_or("?")),
        }
    }
    /// Intervallo (min, max) del valore intero.
    pub fn range(self) -> (i32, i32) {
        match self {
            GroupParam::OpenPluginWindow | GroupParam::FollowsFocusedView | GroupParam::DisplayMode | GroupParam::ClockDisplay | GroupParam::InsertType | GroupParam::TrackLock | GroupParam::TrackNameFormat | GroupParam::PageShiftMode => (0, 1),
            GroupParam::FlipMode | GroupParam::ViewMode | GroupParam::EqParameter | GroupParam::SendParameter => (0, 3),
            GroupParam::StripParameter | GroupParam::SurroundParameter => (0, 7),
            GroupParam::RelativeMode => (0, 2),
            GroupParam::VPotMode => (0, 5),
            GroupParam::EqBand => (1, 8),
            GroupParam::SendSlot | GroupParam::InsertSlot => (1, 15),
            GroupParam::FilterAllView => (0, 255),
            GroupParam::MixGroup => (1, 32),
            _ => (0, 1023),
        }
    }
}

/// Tipi di striscia per i banchi della vista Tutti.
pub const ALL_KINDS: [&str; 7] = ["MIDI", "Input", "Audio", "Instrument", "Aux", "Bus", "Output"];

impl GroupParams {
    pub fn get(&self, p: GroupParam) -> i32 {
        match p {
            GroupParam::OpenPluginWindow => self.open_plugin_window as i32,
            GroupParam::FollowsFocusedView => self.follows_focused_view as i32,
            GroupParam::FlipMode => self.flip as i32,
            GroupParam::DisplayMode => self.display_value as i32,
            GroupParam::ClockDisplay => self.clock_smpte as i32,
            GroupParam::ViewMode => self.view as i32,
            GroupParam::FaderBankTracks => self.bank_tracks,
            GroupParam::FaderBankAll => self.bank_all,
            GroupParam::FaderBankCurrentView => self.current_bank(),
            GroupParam::LiveLoopsColumn => self.ll_column,
            GroupParam::StripParameter => self.strip_param as i32,
            GroupParam::SurroundParameter => self.surround_param as i32,
            GroupParam::EqBand => self.eq_band,
            GroupParam::EqParameter => self.eq_param as i32,
            GroupParam::EqPage => self.eq_page,
            GroupParam::SendSlot => self.send_slot,
            GroupParam::SendParameter => self.send_param as i32,
            GroupParam::SendPage => self.send_page,
            GroupParam::SplitUpper => self.split_upper,
            GroupParam::InstrumentPage => self.inst_page,
            GroupParam::InstrumentPageLower => self.inst_page_lower,
            GroupParam::InsertType => self.insert_midi as i32,
            GroupParam::InsertSlot => self.insert_slot,
            GroupParam::PluginPage => self.plugin_page,
            GroupParam::PluginPageLower => self.plugin_page_lower,
            GroupParam::StripTrack => self.strip_track,
            GroupParam::TrackLock => self.track_lock as i32,
            GroupParam::TrackNameFormat => self.name_with_number as i32,
            GroupParam::PageShiftMode => self.page_shift_param as i32,
            GroupParam::RelativeMode => self.relative as i32,
            GroupParam::MixGroup => self.mix_group,
            GroupParam::GroupPage => self.group_page,
            GroupParam::VPotMode => self.vpot_mode as i32,
            GroupParam::FilterAllView => self.all_filter as i32,
            GroupParam::FaderBankFor(k) => self.bank_for.get(k as usize).copied().unwrap_or(0),
        }
    }
    pub fn set(&mut self, p: GroupParam, v: i32) {
        let (lo, hi) = p.range();
        let v = v.clamp(lo, hi);
        const FL: [Flip; 4] = [Flip::Off, Flip::Duplicate, Flip::Swap, Flip::Mute];
        const VW: [StripView; 4] = [StripView::Arrange, StripView::All, StripView::Tracks, StripView::Single];
        const SP: [StripParamSel; 8] = [StripParamSel::Volume, StripParamSel::Pan, StripParamSel::Format, StripParamSel::Input, StripParamSel::Output, StripParamSel::Automation, StripParamSel::Group, StripParamSel::Displayed];
        const RM: [RelMode; 3] = [RelMode::Coarse, RelMode::Full, RelMode::Fine];
        const VM: [VPotMode; 6] = [VPotMode::Track, VPotMode::Send, VPotMode::Pan, VPotMode::Plugin, VPotMode::Eq, VPotMode::Instrument];
        let u = v as usize;
        match p {
            GroupParam::OpenPluginWindow => self.open_plugin_window = v != 0,
            GroupParam::FollowsFocusedView => self.follows_focused_view = v != 0,
            GroupParam::FlipMode => self.flip = FL[u],
            GroupParam::DisplayMode => self.display_value = v != 0,
            GroupParam::ClockDisplay => self.clock_smpte = v != 0,
            GroupParam::ViewMode => self.view = VW[u],
            GroupParam::FaderBankTracks => self.bank_tracks = v,
            GroupParam::FaderBankAll => self.bank_all = v,
            GroupParam::FaderBankCurrentView => self.set_current_bank(v),
            GroupParam::LiveLoopsColumn => self.ll_column = v,
            GroupParam::StripParameter => self.strip_param = SP[u],
            GroupParam::SurroundParameter => self.surround_param = v as u8,
            GroupParam::EqBand => self.eq_band = v,
            GroupParam::EqParameter => self.eq_param = v as u8,
            GroupParam::EqPage => self.eq_page = v,
            GroupParam::SendSlot => self.send_slot = v,
            GroupParam::SendParameter => self.send_param = v as u8,
            GroupParam::SendPage => self.send_page = v,
            GroupParam::SplitUpper => self.split_upper = v,
            GroupParam::InstrumentPage => self.inst_page = v,
            GroupParam::InstrumentPageLower => self.inst_page_lower = v,
            GroupParam::InsertType => self.insert_midi = v != 0,
            GroupParam::InsertSlot => self.insert_slot = v,
            GroupParam::PluginPage => self.plugin_page = v,
            GroupParam::PluginPageLower => self.plugin_page_lower = v,
            GroupParam::StripTrack => self.strip_track = v,
            GroupParam::TrackLock => self.track_lock = v != 0,
            GroupParam::TrackNameFormat => self.name_with_number = v != 0,
            GroupParam::PageShiftMode => self.page_shift_param = v != 0,
            GroupParam::RelativeMode => self.relative = RM[u],
            GroupParam::MixGroup => self.mix_group = v,
            GroupParam::GroupPage => self.group_page = v,
            GroupParam::VPotMode => self.vpot_mode = VM[u],
            GroupParam::FilterAllView => self.all_filter = v as u8,
            GroupParam::FaderBankFor(k) => {
                if let Some(b) = self.bank_for.get_mut(k as usize) {
                    *b = v;
                }
            }
        }
    }
    /// Banco dei fader della vista attuale (Arrangiamento e Tracce usano il banco Tracce).
    pub fn current_bank(&self) -> i32 {
        match (self.view, self.single_kind()) {
            (StripView::All, Some(k)) => self.bank_for[k],
            (StripView::All, None) => self.bank_all,
            _ => self.bank_tracks,
        }
    }
    pub fn set_current_bank(&mut self, v: i32) {
        match (self.view, self.single_kind()) {
            (StripView::All, Some(k)) => self.bank_for[k] = v.max(0),
            (StripView::All, None) => self.bank_all = v.max(0),
            _ => self.bank_tracks = v.max(0),
        }
    }
    /// Vista Tutti con un solo tipo di striscia: il suo indice (banco separato per tipo).
    pub fn single_kind(&self) -> Option<usize> {
        let f = self.all_filter & 0x7F;
        (f.count_ones() == 1).then(|| f.trailing_zeros() as usize)
    }
    /// Pagina, slot e traccia della parte (superiore/inferiore) che contiene l'encoder `k`
    /// con il modo Split: (pagina plug-in, pagina strumento, slot insert, insert MIDI, traccia, indice nella parte).
    pub fn split_part(&self, k: u32) -> (i32, i32, i32, bool, i32, u32) {
        let up = self.split_upper.max(0) as u32;
        if up == 0 || k < up {
            (self.plugin_page, self.inst_page, self.insert_slot, self.insert_midi, self.strip_track, k)
        } else {
            (self.plugin_page_lower, self.inst_page_lower, self.insert_slot_lower, self.insert_midi_lower, self.strip_track_lower, k - up)
        }
    }
}

/// Configurazione delle superfici (finestra Configurazione).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Setup {
    pub devices: Vec<Device>,
    /// Parametri dei gruppi (indice = riga nell'area Dispositivo), al massimo 20.
    pub groups: Vec<GroupParams>,
    pub next_id: u64,
}

pub const MAX_GROUPS: usize = 20;

impl Setup {
    /// Righe usate, in ordine: ogni riga è un gruppo.
    pub fn rows(&self) -> Vec<u32> {
        let mut r: Vec<u32> = self.devices.iter().map(|d| d.row).collect();
        r.sort();
        r.dedup();
        r
    }
    /// Gruppo (0-based) del dispositivo.
    pub fn group_of(&self, id: u64) -> usize {
        let Some(d) = self.devices.iter().find(|d| d.id == id) else { return 0 };
        self.rows().iter().position(|r| *r == d.row).unwrap_or(0)
    }
    /// Dispositivi di un gruppo, da sinistra a destra.
    pub fn group_devices(&self, g: usize) -> Vec<&Device> {
        let Some(row) = self.rows().get(g).copied() else { return Vec::new() };
        let mut v: Vec<&Device> = self.devices.iter().filter(|d| d.row == row).collect();
        v.sort_by_key(|d| d.col);
        v
    }
    pub fn group_mut(&mut self, g: usize) -> &mut GroupParams {
        while self.groups.len() <= g {
            self.groups.push(GroupParams::default());
        }
        &mut self.groups[g]
    }
    pub fn group(&self, g: usize) -> GroupParams {
        self.groups.get(g).cloned().unwrap_or_default()
    }
    /// Aggiunge un dispositivo a destra del primo gruppo (come in Logic); restituisce l'id.
    pub fn add(&mut self, mut d: Device) -> u64 {
        self.next_id = self.next_id.max(self.devices.iter().map(|d| d.id).max().unwrap_or(0)) + 1;
        d.id = self.next_id;
        let row = self.rows().first().copied().unwrap_or(0);
        d.row = row;
        d.col = self.devices.iter().filter(|x| x.row == row).map(|x| x.col + 1).max().unwrap_or(0);
        if d.model.is_empty() {
            d.model = d.protocol.model().into();
        }
        self.devices.push(d);
        self.compact();
        self.next_id
    }
    pub fn remove(&mut self, id: u64) {
        self.devices.retain(|d| d.id != id);
        self.compact();
    }
    /// Sposta un dispositivo (trascinamento dell'icona): riga e colonna di destinazione.
    pub fn move_to(&mut self, id: u64, row: u32, col: u32) {
        let row = row.min(MAX_GROUPS as u32 - 1);
        for d in self.devices.iter_mut() {
            if d.id != id && d.row == row && d.col >= col {
                d.col += 1;
            }
        }
        if let Some(d) = self.devices.iter_mut().find(|d| d.id == id) {
            d.row = row;
            d.col = col;
        }
        self.compact();
    }
    /// Riordina colonne e ricalcola gli offset dei banchi dei fader e delle scene (somma dei
    /// fader dei dispositivi a sinistra nello stesso gruppo).
    pub fn compact(&mut self) {
        for row in self.rows() {
            let mut ids: Vec<(u32, u64)> = self.devices.iter().filter(|d| d.row == row).map(|d| (d.col, d.id)).collect();
            ids.sort();
            let mut off = 0;
            for (k, (_, id)) in ids.into_iter().enumerate() {
                if let Some(d) = self.devices.iter_mut().find(|d| d.id == id) {
                    d.col = k as u32;
                    d.fader_bank_offset = off;
                    d.scene_offset = off;
                    off += d.protocol.faders();
                }
            }
        }
        let n = self.rows().len().max(1);
        while self.groups.len() < n {
            self.groups.push(GroupParams::default());
        }
    }
    /// Esiste già un dispositivo dello stesso tipo (avviso dell'aggiunta manuale).
    pub fn has_protocol(&self, p: Protocol) -> bool {
        self.devices.iter().any(|d| d.protocol == p)
    }
}

// =====================================================================================
// Assegnazioni dei controller
// =====================================================================================

/// Byte di un messaggio d'ingresso: costante o segnaposto del valore.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Tok {
    B(u8),
    Lo7,
    Hi7,
}

/// Testo esadecimale con segnaposto, es. «B0 07 Lo7».
pub fn parse_msg(s: &str) -> Option<Vec<Tok>> {
    let mut v = Vec::new();
    for w in s.split_whitespace() {
        v.push(match w.to_ascii_lowercase().as_str() {
            "lo7" => Tok::Lo7,
            "hi7" => Tok::Hi7,
            h => Tok::B(u8::from_str_radix(h, 16).ok()?),
        });
    }
    Some(v)
}
pub fn format_msg(m: &[Tok]) -> String {
    m.iter()
        .map(|t| match t {
            Tok::B(b) => format!("{b:02X}"),
            Tok::Lo7 => "Lo7".into(),
            Tok::Hi7 => "Hi7".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Significato in parole del messaggio (sotto il campo Cambio valore).
pub fn describe_msg(m: &[Tok]) -> String {
    let Some(Tok::B(st)) = m.first() else { return String::new() };
    let ch = (st & 0x0F) + 1;
    let d1 = match m.get(1) {
        Some(Tok::B(b)) => b.to_string(),
        Some(_) => tx("valore", "value").into(),
        None => String::new(),
    };
    let bits = if m.contains(&Tok::Hi7) && m.contains(&Tok::Lo7) { " (14 bit)" } else { "" };
    match st & 0xF0 {
        0x80 => crate::tf!("Note Off, canale {}, nota {}", "Note Off, channel {}, note {}", ch, d1),
        0x90 => crate::tf!("Note On, canale {}, nota {}", "Note On, channel {}, note {}", ch, d1),
        0xA0 => crate::tf!("Aftertouch polifonico, canale {}, nota {}", "Poly Aftertouch, channel {}, note {}", ch, d1),
        0xB0 => format!("{}{bits}", crate::tf!("Control Change, canale {}, numero {}", "Control Change, channel {}, number {}", ch, d1)),
        0xC0 => crate::tf!("Program Change, canale {}", "Program Change, channel {}", ch),
        0xD0 => crate::tf!("Aftertouch, canale {}", "Channel Pressure, channel {}", ch),
        0xE0 => crate::tf!("Pitch Bend, canale {}", "Pitch Bend, channel {}", ch),
        0xF0 => "SysEx".into(),
        _ => String::new(),
    }
}

/// Valore estratto da un messaggio che corrisponde: (valore grezzo, bit).
pub fn match_msg(pat: &[Tok], b: &[u8]) -> Option<(u32, u8)> {
    if pat.is_empty() || pat.len() != b.len() {
        return None;
    }
    let (mut lo, mut hi) = (None, None);
    for (t, x) in pat.iter().zip(b) {
        match t {
            Tok::B(c) if c != x => return None,
            Tok::B(_) => {}
            Tok::Lo7 => lo = Some((*x & 0x7F) as u32),
            Tok::Hi7 => hi = Some((*x & 0x7F) as u32),
        }
    }
    Some(match (lo, hi) {
        (Some(l), Some(h)) => ((h << 7) | l, 14),
        (Some(l), None) => (l, 7),
        (None, Some(h)) => (h, 7),
        // Senza segnaposto il valore vale 1 (pulsante).
        (None, None) => (1, 0),
    })
}

/// Formato dei valori negativi.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum NegFormat {
    #[default]
    Unsigned,
    TwosComplement,
    OnesComplement,
    SignMagnitude,
}

/// Decodifica con il formato scelto (7 o 14 bit).
pub fn decode_signed(raw: u32, bits: u8, f: NegFormat) -> i32 {
    if bits == 0 {
        return raw as i32;
    }
    let full = 1u32 << bits;
    let msb = full >> 1;
    let r = raw & (full - 1);
    if r & msb == 0 || f == NegFormat::Unsigned {
        return r as i32;
    }
    match f {
        NegFormat::Unsigned => r as i32,
        NegFormat::TwosComplement => r as i32 - full as i32,
        NegFormat::OnesComplement => -(((!r) & (full - 1)) as i32),
        NegFormat::SignMagnitude => -((r & (msb - 1)) as i32),
    }
}

/// Modalità del valore.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ValueMode {
    Direct,
    Toggle,
    #[default]
    Scaled,
    Relative,
    Rotate,
    XOr,
}

impl ValueMode {
    pub const ALL: [ValueMode; 6] = [ValueMode::Direct, ValueMode::Toggle, ValueMode::Scaled, ValueMode::Relative, ValueMode::Rotate, ValueMode::XOr];
    pub fn label(self) -> &'static str {
        match self {
            ValueMode::Direct => tx("Diretto", "Direct"),
            ValueMode::Toggle => tx("Alterna", "Toggle"),
            ValueMode::Scaled => tx("Scalato", "Scaled"),
            ValueMode::Relative => tx("Relativo", "Relative"),
            ValueMode::Rotate => tx("Ruota", "Rotate"),
            ValueMode::XOr => "X-OR",
        }
    }
}

/// Nuovo valore della destinazione (nelle sue unità, intervallo `dmin..=dmax`).
/// `inc` è il valore in arrivo già decodificato; `in_min..in_max` l'intervallo d'ingresso;
/// `step` il passo dei modi relativi.
#[allow(clippy::too_many_arguments)]
pub fn apply_value(mode: ValueMode, inc: f32, in_min: f32, in_max: f32, multiply: f32, cur: f32, dmin: f32, dmax: f32, step: f32) -> f32 {
    let (lo, hi) = if dmin <= dmax { (dmin, dmax) } else { (dmax, dmin) };
    match mode {
        ValueMode::Direct => (inc * multiply).clamp(lo, hi),
        ValueMode::Toggle => {
            if (cur - lo).abs() < 1e-6 {
                let v = inc * multiply;
                if v.abs() < 1e-6 { hi } else { v.clamp(lo, hi) }
            } else {
                lo
            }
        }
        ValueMode::Scaled => {
            let span = (in_max - in_min).max(1e-6);
            let t = ((inc - in_min) / span).clamp(0.0, 1.0);
            dmin + t * (dmax - dmin)
        }
        ValueMode::Relative => (cur + inc * multiply * step).clamp(lo, hi),
        ValueMode::Rotate => {
            let span = hi - lo + step;
            let mut v = cur + inc * multiply * step - lo;
            if span > 0.0 {
                v = v.rem_euclid(span);
            }
            (lo + v).min(hi)
        }
        ValueMode::XOr => ((cur.round() as i32) ^ ((inc * multiply).round() as i32)) as f32,
    }
}

/// Modifica relativa secondo il Modo modifica relativa del gruppo (valori normalizzati 0..1).
pub fn relative_change(mode: RelMode, delta: i32, cur: f32, default: f32, resolution: u32) -> f32 {
    match mode {
        RelMode::Coarse => (cur + delta as f32 / resolution.max(1) as f32).clamp(0.0, 1.0),
        RelMode::Fine => (cur + delta as f32 / (resolution.max(1) as f32 * 16.0)).clamp(0.0, 1.0),
        RelMode::Full => {
            // Si ferma al valore predefinito prima di andare all'estremo.
            if delta > 0 {
                if cur < default - 1e-4 { default } else { 1.0 }
            } else if delta < 0 {
                if cur > default + 1e-4 { default } else { 0.0 }
            } else {
                cur
            }
        }
    }
}

/// Formato del feedback.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Feedback {
    None,
    SingleDot,
    LeftRight,
    FromCenter,
    RightLeft,
    Spread,
    Ascending,
    Descending,
    TextOnly,
    #[default]
    Automatic,
}

impl Feedback {
    pub const ALL: [Feedback; 10] = [Feedback::None, Feedback::SingleDot, Feedback::LeftRight, Feedback::FromCenter, Feedback::RightLeft, Feedback::Spread, Feedback::Ascending, Feedback::Descending, Feedback::TextOnly, Feedback::Automatic];
    pub fn label(self) -> &'static str {
        match self {
            Feedback::None => tx("Nessuno", "None"),
            Feedback::SingleDot => tx("Punto/linea singola", "Single Dot/Line"),
            Feedback::LeftRight => tx("Barra da sinistra a destra", "Left to Right Bar"),
            Feedback::FromCenter => tx("Barra dal centro", "Bar from Center"),
            Feedback::RightLeft => tx("Barra da destra a sinistra", "Right to Left Bar"),
            Feedback::Spread => "Q/Spread",
            Feedback::Ascending => tx("Barra ascendente", "Ascending Bar"),
            Feedback::Descending => tx("Barra discendente", "Descending Bar"),
            Feedback::TextOnly => tx("Solo testo", "Text Only"),
            Feedback::Automatic => tx("Automatico", "Automatic"),
        }
    }
    /// Formato effettivo: Automatico = punto per il pan, barra da sinistra per il resto.
    pub fn resolve(self, is_pan: bool) -> Feedback {
        match self {
            Feedback::Automatic if is_pan => Feedback::SingleDot,
            Feedback::Automatic => Feedback::LeftRight,
            f => f,
        }
    }
    /// LED accesi di un anello di `n` LED per il valore `f` (0..1).
    pub fn leds(self, f: f32, n: usize) -> Vec<bool> {
        let f = f.clamp(0.0, 1.0);
        let pos = (f * (n.max(1) - 1) as f32).round() as usize;
        let c = (n.max(1) - 1) / 2;
        (0..n)
            .map(|k| match self {
                Feedback::None | Feedback::TextOnly | Feedback::Automatic => false,
                Feedback::SingleDot => k == pos,
                Feedback::LeftRight | Feedback::Ascending => k <= pos,
                Feedback::RightLeft | Feedback::Descending => k >= pos,
                Feedback::FromCenter => (pos.min(c)..=pos.max(c)).contains(&k),
                Feedback::Spread => {
                    let w = (f * c as f32).round() as usize;
                    k + w >= c && k <= c + w
                }
            })
            .collect()
    }
    /// Modo dell'anello Mackie corrispondente.
    pub fn mcu_ring(self) -> Option<mcu::Ring> {
        match self {
            Feedback::SingleDot => Some(mcu::Ring::Dot),
            Feedback::FromCenter => Some(mcu::Ring::BoostCut),
            Feedback::LeftRight | Feedback::Ascending | Feedback::RightLeft | Feedback::Descending | Feedback::Automatic => Some(mcu::Ring::Wrap),
            Feedback::Spread => Some(mcu::Ring::Spread),
            Feedback::None | Feedback::TextOnly => None,
        }
    }
}

/// Modo del cambio di modalità.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ModeHow {
    #[default]
    Direct,
    Toggle,
    Relative,
    Rotate,
}

/// Parametri globali.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum GlobalParam {
    Playhead,
    PlayheadBeats,
    PlayheadTimecode,
    PlayheadScrub,
    MoveLocators,
    LeftLocator,
    RightLocator,
    MovePunch,
    PunchIn,
    PunchOut,
    MarkerPosition,
    MarkerLength,
    NudgeSelected,
    AnySolo,
    NudgeValue,
    ScrubStatus,
    AutomationAll,
    Alert,
    Dummy,
    Cycle,
    Autopunch,
    GoToMarker,
    GroupClutch,
    ActiveSense,
    ShuttleSpeed,
    WaveformZoom,
    QuantizeValue,
    Division,
    HorizontalZoom,
    VerticalZoom,
}

impl GlobalParam {
    pub const ALL: [GlobalParam; 30] = [
        GlobalParam::Playhead,
        GlobalParam::PlayheadBeats,
        GlobalParam::PlayheadTimecode,
        GlobalParam::PlayheadScrub,
        GlobalParam::MoveLocators,
        GlobalParam::LeftLocator,
        GlobalParam::RightLocator,
        GlobalParam::MovePunch,
        GlobalParam::PunchIn,
        GlobalParam::PunchOut,
        GlobalParam::MarkerPosition,
        GlobalParam::MarkerLength,
        GlobalParam::NudgeSelected,
        GlobalParam::AnySolo,
        GlobalParam::NudgeValue,
        GlobalParam::ScrubStatus,
        GlobalParam::AutomationAll,
        GlobalParam::Alert,
        GlobalParam::Dummy,
        GlobalParam::Cycle,
        GlobalParam::Autopunch,
        GlobalParam::GoToMarker,
        GlobalParam::GroupClutch,
        GlobalParam::ActiveSense,
        GlobalParam::ShuttleSpeed,
        GlobalParam::WaveformZoom,
        GlobalParam::QuantizeValue,
        GlobalParam::Division,
        GlobalParam::HorizontalZoom,
        GlobalParam::VerticalZoom,
    ];
    pub fn label(self) -> &'static str {
        match self {
            GlobalParam::Playhead => tx("Testina di riproduzione", "Playhead"),
            GlobalParam::PlayheadBeats => tx("Testina (battute)", "Playhead (Beats)"),
            GlobalParam::PlayheadTimecode => tx("Testina (timecode)", "Playhead (Time Code)"),
            GlobalParam::PlayheadScrub => tx("Testina (battute, scrubbing)", "Playhead (Beats, Scrubbing)"),
            GlobalParam::MoveLocators => tx("Sposta locatori", "Move Locators"),
            GlobalParam::LeftLocator => tx("Localizzatore sinistro", "Left Locator"),
            GlobalParam::RightLocator => tx("Localizzatore destro", "Right Locator"),
            GlobalParam::MovePunch => tx("Sposta locatori punch", "Move Punch Locators"),
            GlobalParam::PunchIn => tx("Locatore punch in", "Punch In Locator"),
            GlobalParam::PunchOut => tx("Locatore punch out", "Punch Out Locator"),
            GlobalParam::MarkerPosition => tx("Posizione marcatore", "Marker Position"),
            GlobalParam::MarkerLength => tx("Lunghezza marcatore", "Marker Length"),
            GlobalParam::NudgeSelected => tx("Sposta di poco regioni/eventi selezionati", "Nudge selected Regions/Events"),
            GlobalParam::AnySolo => tx("Qualsiasi solo", "Any Solo"),
            GlobalParam::NudgeValue => tx("Valore spostamento", "Nudge Value"),
            GlobalParam::ScrubStatus => tx("Stato scrubbing", "Scrub Status"),
            GlobalParam::AutomationAll => tx("Automazione di tutte le tracce", "Automation of all tracks"),
            GlobalParam::Alert => tx("Testo/pulsante/icona di avviso", "Alert Text, Alert Button, Alert Icon"),
            GlobalParam::Dummy => tx("Fittizio", "Dummy"),
            GlobalParam::Cycle => tx("Ciclo", "Cycle"),
            GlobalParam::Autopunch => "Autopunch",
            GlobalParam::GoToMarker => tx("Vai al marcatore", "Go to Marker"),
            GlobalParam::GroupClutch => tx("Frizione gruppi", "Group Clutch"),
            GlobalParam::ActiveSense => "Active Sense",
            GlobalParam::ShuttleSpeed => tx("Velocità shuttle", "Shuttle Speed"),
            GlobalParam::WaveformZoom => tx("Zoom forma d'onda", "Waveform Zoom"),
            GlobalParam::QuantizeValue => tx("Valore di quantizzazione", "Quantize Value"),
            GlobalParam::Division => tx("Divisione", "Division"),
            GlobalParam::HorizontalZoom => tx("Zoom orizzontale", "Horizontal Zoom"),
            GlobalParam::VerticalZoom => tx("Zoom verticale", "Vertical Zoom"),
        }
    }
}

/// Selezione della striscia di canale.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum StripSel {
    #[default]
    Selected,
    FaderBank,
    Index,
    Audio,
    Instrument,
    Bus,
    Aux,
    Output,
    Master,
    /// Fissa alla traccia (id della traccia nel progetto).
    Pinned(u64),
}

impl StripSel {
    pub const LIST: [StripSel; 10] = [StripSel::Selected, StripSel::FaderBank, StripSel::Index, StripSel::Audio, StripSel::Instrument, StripSel::Bus, StripSel::Aux, StripSel::Output, StripSel::Master, StripSel::Pinned(0)];
    pub fn label(self) -> &'static str {
        match self {
            StripSel::Selected => tx("Traccia selezionata", "Selected track"),
            StripSel::FaderBank => tx("Banco fader", "Fader Bank"),
            StripSel::Index => tx("Indice", "Index"),
            StripSel::Audio => "Audio",
            StripSel::Instrument => tx("Strumento software", "Software Instrument"),
            StripSel::Bus => "Bus",
            StripSel::Aux => tx("Ausiliario", "Auxiliary"),
            StripSel::Output => tx("Uscita", "Output"),
            StripSel::Master => "Master",
            StripSel::Pinned(_) => tx("Fissa alla traccia", "Pinned to Track"),
        }
    }
}

/// Parametro della striscia di canale.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum StripParam {
    #[default]
    Volume,
    Pan,
    Mute,
    Solo,
    RecArm,
    Select,
    /// Livello della mandata nello slot (0-based).
    Send(u8),
    SendMute(u8),
    /// Posizione della mandata (pre/post fader) e destinazione (bus).
    SendPre(u8),
    SendBus(u8),
    /// Parametro dello strumento interno.
    Builtin(u8),
    /// Parametro degli effetti del canale.
    Fx(u8),
    /// Parametro di un plug-in: slot (0 = strumento, 1.. = insert), indice del parametro.
    Plugin(u8, u16),
    /// Manopola Smart Control (0-based).
    Smart(u8),
    /// Channel EQ: banda (0–7) e parametro (Frequenza, Guadagno, Q, Bypass).
    Eq(u8, u8),
    AutoMode,
}

impl StripParam {
    /// Valore acceso/spento (feedback dei LED, modo Alterna predefinito).
    pub fn is_switch(self) -> bool {
        matches!(self, StripParam::Mute | StripParam::Solo | StripParam::RecArm | StripParam::Select | StripParam::SendMute(_) | StripParam::SendPre(_))
    }
    pub fn label(self) -> String {
        match self {
            StripParam::Volume => tx("Volume", "Volume").into(),
            StripParam::Pan => "Pan".into(),
            StripParam::Mute => "Mute".into(),
            StripParam::Solo => "Solo".into(),
            StripParam::RecArm => tx("Abilita registrazione", "Record Enable").into(),
            StripParam::Select => tx("Seleziona", "Select").into(),
            StripParam::Send(k) => crate::tf!("Mandata {}", "Send {}", k + 1),
            StripParam::SendMute(k) => crate::tf!("Mute mandata {}", "Send {} Mute", k + 1),
            StripParam::SendPre(k) => crate::tf!("Posizione mandata {}", "Send {} Position", k + 1),
            StripParam::SendBus(k) => crate::tf!("Destinazione mandata {}", "Send {} Destination", k + 1),
            StripParam::Builtin(k) => crate::tf!("Strumento: parametro {}", "Instrument: parameter {}", k + 1),
            StripParam::Fx(k) => crate::tf!("Effetti: parametro {}", "Effects: parameter {}", k + 1),
            StripParam::Plugin(s, k) => crate::tf!("Plug-in {}: parametro {}", "Plug-in {}: parameter {}", s, k + 1),
            StripParam::Smart(k) => crate::tf!("Smart Control {}", "Smart Control {}", k + 1),
            StripParam::Eq(b, p) => format!("EQ {} {}", b + 1, [tx("Frequenza", "Frequency"), tx("Guadagno", "Gain"), "Q", "Bypass"][(p as usize).min(3)]),
            StripParam::AutoMode => tx("Modo automazione", "Automation Mode").into(),
        }
    }
    /// Stesso parametro con indice spostato di `d` (serie di controller).
    pub fn shifted(self, d: i32) -> Option<StripParam> {
        let s = |k: u8| u8::try_from(k as i32 + d).ok();
        Some(match self {
            StripParam::Send(k) => StripParam::Send(s(k)?),
            StripParam::SendMute(k) => StripParam::SendMute(s(k)?),
            StripParam::Builtin(k) => StripParam::Builtin(s(k)?),
            StripParam::Fx(k) => StripParam::Fx(s(k)?),
            StripParam::Smart(k) => StripParam::Smart(s(k)?),
            StripParam::Plugin(sl, k) => StripParam::Plugin(sl, u16::try_from(k as i32 + d).ok()?),
            _ => return None,
        })
    }
}

/// Tipo di banco.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum BankType {
    #[default]
    GroupSetting,
    ByOne,
    ByBank,
}

/// Classe dell'assegnazione.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Class {
    ModeChange { mode: String, how: ModeHow },
    Global { param: GlobalParam, marker: u32 },
    ChannelStrip { strip: StripSel, number: u32, param: StripParam },
    /// Emula un tasto della tastiera del computer.
    Key { key: String },
    /// Comando da tastiera (nome dell'azione).
    KeyCommand { command: String },
    CsGroup { param: GroupParam, bank: BankType },
    AutomationGroup { group: u8, param: u8 },
}

impl Default for Class {
    fn default() -> Self {
        Class::ChannelStrip { strip: StripSel::Selected, number: 0, param: StripParam::Volume }
    }
}

impl Class {
    pub fn kind_label(&self) -> &'static str {
        match self {
            Class::ModeChange { .. } => tx("Cambio di modalità", "Mode Change"),
            Class::Global { .. } => tx("Globale", "Global"),
            Class::ChannelStrip { .. } => tx("Striscia di canale", "Channel Strip"),
            Class::Key { .. } => tx("Tasto", "Key"),
            Class::KeyCommand { .. } => tx("Comando da tastiera", "Key Command"),
            Class::CsGroup { .. } => tx("Gruppo superfici di controllo", "Control Surface Group"),
            Class::AutomationGroup { .. } => tx("Gruppo di automazione", "Automation Group"),
        }
    }
    /// Il tasto Ripetizione è disponibile solo per comandi, tasti e modifiche relative.
    pub fn allows_repeat(&self, mode: ValueMode) -> bool {
        matches!(self, Class::Key { .. } | Class::KeyCommand { .. }) || mode == ValueMode::Relative
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Assignment {
    pub control: String,
    pub label: String,
    pub flip_group: u32,
    pub exclusive: bool,
    /// Zona e modalità (vuote = Nessuna zona / Nessuna modalità).
    pub zone: String,
    pub mode: String,
    pub class: Class,
    pub bank: BankType,
    // ---- MIDI
    /// Porta d'ingresso (vuota = tutte; «Caps Lock Keyboard» = tastiera del computer).
    pub input: String,
    pub msg: Vec<Tok>,
    pub lo_min: u32,
    pub lo_max: u32,
    pub only_minmax: bool,
    pub format: NegFormat,
    pub touch: Vec<Tok>,
    // ---- OSC
    pub osc_value: String,
    pub osc_touch: String,
    pub osc_label: String,
    pub osc_value_str: String,
    // ---- Game controller
    pub game_button: String,
    // ---- Valori
    /// Minimo e massimo della destinazione (frazione 0..1 per i parametri continui).
    pub min: f32,
    pub max: f32,
    pub multiply: f32,
    pub vmode: ValueMode,
    pub resolution: u32,
    pub global_res: bool,
    pub key_repeat: bool,
    // ---- Feedback
    pub feedback: Feedback,
    pub text_feedback: bool,
    pub local_feedback: bool,
}

impl Default for Assignment {
    fn default() -> Self {
        Assignment {
            control: "Learned".into(),
            label: String::new(),
            flip_group: 0,
            exclusive: false,
            zone: String::new(),
            mode: String::new(),
            class: Class::default(),
            bank: BankType::GroupSetting,
            input: String::new(),
            msg: Vec::new(),
            lo_min: 0,
            lo_max: 127,
            only_minmax: false,
            format: NegFormat::Unsigned,
            touch: Vec::new(),
            osc_value: String::new(),
            osc_touch: String::new(),
            osc_label: String::new(),
            osc_value_str: String::new(),
            game_button: String::new(),
            min: 0.0,
            max: 1.0,
            multiply: 1.0,
            vmode: ValueMode::Scaled,
            resolution: 128,
            global_res: true,
            key_repeat: false,
            feedback: Feedback::Automatic,
            text_feedback: false,
            local_feedback: true,
        }
    }
}

impl Assignment {
    /// Valore in arrivo dal messaggio, se corrisponde (già decodificato e filtrato da Solo min/max).
    pub fn incoming(&self, b: &[u8]) -> Option<(f32, u8)> {
        let (raw, bits) = match_msg(&self.msg, b)?;
        if bits > 0 && self.only_minmax && raw != self.lo_min && raw != self.lo_max {
            return None;
        }
        Some((decode_signed(raw, bits, self.format) as f32, bits))
    }
    /// Intervallo d'ingresso: Lo7 min/max (×128 per i 14 bit).
    pub fn in_range(&self, bits: u8) -> (f32, f32) {
        if bits == 14 && self.lo_max <= 127 {
            (self.lo_min as f32 * 128.0, (self.lo_max as f32 * 128.0 + 127.0).min(16383.0))
        } else {
            (self.lo_min as f32, self.lo_max as f32)
        }
    }
    /// Firma (stato, primo byte) per riconoscere velocemente i messaggi assegnati.
    pub fn signature(&self) -> Option<(u8, Option<u8>)> {
        match (self.msg.first(), self.msg.get(1)) {
            (Some(Tok::B(s)), Some(Tok::B(d))) => Some((*s, Some(*d))),
            (Some(Tok::B(s)), _) => Some((*s, None)),
            _ => None,
        }
    }
}

/// Pattern di un messaggio appreso (Apprendi).
pub fn learn_pattern(b: &[u8]) -> Option<Vec<Tok>> {
    let st = *b.first()?;
    let ch = st & 0x0F;
    Some(match st & 0xF0 {
        0x80 | 0x90 if b.len() >= 3 => vec![Tok::B(0x90 | ch), Tok::B(b[1]), Tok::Lo7],
        0xA0 | 0xB0 if b.len() >= 3 => vec![Tok::B(st), Tok::B(b[1]), Tok::Lo7],
        0xC0 | 0xD0 if b.len() >= 2 => vec![Tok::B(st), Tok::Lo7],
        0xE0 if b.len() >= 3 => vec![Tok::B(st), Tok::Lo7, Tok::Hi7],
        _ => return None,
    })
}

/// Riconosce un encoder relativo dai valori appresi: (modo, formato).
pub fn guess_encoder(values: &[u8]) -> Option<(ValueMode, NegFormat)> {
    if values.len() < 2 {
        return None;
    }
    let small = |v: u8| (1..=15).contains(&v);
    if values.iter().all(|v| small(*v) || (113..=127).contains(v)) && values.iter().any(|v| small(*v)) && values.iter().any(|v| *v >= 113) {
        return Some((ValueMode::Relative, NegFormat::TwosComplement));
    }
    if values.iter().all(|v| small(*v) || (65..=79).contains(v)) && values.iter().any(|v| small(*v)) && values.iter().any(|v| *v >= 65) {
        return Some((ValueMode::Relative, NegFormat::SignMagnitude));
    }
    None
}

/// Zona con le sue modalità.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Zone {
    pub name: String,
    pub modes: Vec<String>,
    /// Modalità attiva (nome; vuoto = la prima).
    pub active: String,
}

/// Insieme delle assegnazioni (salvate con le superfici; quelle fisse alla traccia nel progetto).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AssignSet {
    pub zones: Vec<Zone>,
    pub items: Vec<Assignment>,
}

impl AssignSet {
    pub fn zone(&self, name: &str) -> Option<&Zone> {
        self.zones.iter().find(|z| z.name == name)
    }
    /// Modalità attiva di una zona.
    pub fn active_mode(&self, zone: &str) -> String {
        self.zone(zone).map(|z| if z.active.is_empty() { z.modes.first().cloned().unwrap_or_default() } else { z.active.clone() }).unwrap_or_default()
    }
    /// L'assegnazione appartiene alla modalità attiva (o è senza zona/modalità).
    pub fn in_active_mode(&self, a: &Assignment) -> bool {
        a.zone.is_empty() || a.mode.is_empty() || self.active_mode(&a.zone) == a.mode
    }
    /// Assegnazioni attive per un messaggio, con Esclusivo: se tra le attive dello stesso controllo
    /// ce n'è una esclusiva, le altre non esclusive sono disattivate.
    pub fn active_indices(&self, port: &str, b: &[u8]) -> Vec<usize> {
        let hits: Vec<usize> = (0..self.items.len())
            .filter(|&k| {
                let a = &self.items[k];
                (a.input.is_empty() || a.input == port) && self.in_active_mode(a) && match_msg(&a.msg, b).is_some()
            })
            .collect();
        if hits.iter().any(|&k| self.items[k].exclusive) {
            hits.into_iter().filter(|&k| self.items[k].exclusive).collect()
        } else {
            hits
        }
    }
    /// Esegue un cambio di modalità; restituisce la nuova modalità attiva.
    pub fn change_mode(&mut self, zone: &str, target: &str, how: ModeHow, delta: i32) -> Option<String> {
        let cur = self.active_mode(zone);
        let z = self.zones.iter_mut().find(|z| z.name == zone)?;
        if z.modes.is_empty() {
            return None;
        }
        let pos = z.modes.iter().position(|m| *m == cur).unwrap_or(0) as i32;
        let n = z.modes.len() as i32;
        let new = match how {
            ModeHow::Direct => target.to_string(),
            ModeHow::Toggle => {
                if cur == target { z.modes[0].clone() } else { target.to_string() }
            }
            ModeHow::Relative => z.modes[(pos + delta).clamp(0, n - 1) as usize].clone(),
            ModeHow::Rotate => z.modes[(pos + delta.signum().max(1)).rem_euclid(n) as usize].clone(),
        };
        if !z.modes.contains(&new) {
            return None;
        }
        z.active = new.clone();
        Some(new)
    }
    /// Controllo con un'assegnazione nella modalità attiva (riassegnazione: Riassegna / Mantieni entrambi / Annulla).
    pub fn active_conflicts(&self, a: &Assignment) -> Vec<usize> {
        (0..self.items.len()).filter(|&k| self.items[k].msg == a.msg && self.items[k].input == a.input && self.in_active_mode(&self.items[k])).collect()
    }
    /// Assegnazione nello stesso controllo ma in una modalità inattiva: la nuova va nella modalità
    /// attiva della stessa zona.
    pub fn inactive_zone_for(&self, a: &Assignment) -> Option<(String, String)> {
        self.items.iter().find(|x| x.msg == a.msg && x.input == a.input && !self.in_active_mode(x)).map(|x| (x.zone.clone(), self.active_mode(&x.zone)))
    }
}

/// Riempie una serie di controller tra la prima e l'ultima assegnazione («Vuoi riempire
/// gli intermedi?»): il messaggio deve differire in un solo byte costante (numero del controller
/// o canale MIDI) e la destinazione nel numero della striscia o nell'indice del parametro, con la
/// stessa distanza.
pub fn fill_series(first: &Assignment, last: &Assignment) -> Option<Vec<Assignment>> {
    if first.msg.len() != last.msg.len() || first.msg.len() < 2 {
        return None;
    }
    let diff: Vec<usize> = (0..first.msg.len()).filter(|&k| first.msg[k] != last.msg[k]).collect();
    if diff.len() != 1 {
        return None;
    }
    let k = diff[0];
    let (Tok::B(a), Tok::B(b)) = (first.msg[k], last.msg[k]) else { return None };
    // Nel byte di stato varia solo il canale.
    if k == 0 && (a & 0xF0 != b & 0xF0) {
        return None;
    }
    let (va, vb) = if k == 0 { ((a & 0x0F) as i32, (b & 0x0F) as i32) } else { (a as i32, b as i32) };
    let span = vb - va;
    if span.abs() < 2 {
        return None;
    }
    let dest_shift = |c: &Class, d: i32| -> Option<Class> {
        match c {
            Class::ChannelStrip { strip, number, param } => {
                if let Class::ChannelStrip { number: n2, param: p2, .. } = &last.class {
                    if n2 != number {
                        return Some(Class::ChannelStrip { strip: *strip, number: u32::try_from(*number as i32 + d).ok()?, param: *param });
                    }
                    if p2 != param {
                        return Some(Class::ChannelStrip { strip: *strip, number: *number, param: param.shifted(d)? });
                    }
                }
                None
            }
            _ => None,
        }
    };
    // La distanza della destinazione deve coincidere.
    let end = dest_shift(&first.class, span)?;
    if end != last.class {
        return None;
    }
    let step = span.signum();
    let mut out = Vec::new();
    let mut d = step;
    while d != span {
        let mut x = first.clone();
        let v = va + d;
        x.msg[k] = Tok::B(if k == 0 { (a & 0xF0) | v as u8 } else { v as u8 });
        x.class = dest_shift(&first.class, d)?;
        out.push(x);
        d += step;
    }
    Some(out)
}

/// Contesto per le etichette dinamiche.
#[derive(Clone, Debug, Default)]
pub struct LabelCtx {
    pub track_no: u32,
    pub track_name: String,
    pub send_slot: u32,
    pub sends: u32,
    pub eq_band: u32,
    pub eqs: u32,
    pub insert_slot: u32,
    pub inst_slot: u32,
    pub surround: String,
    pub param: String,
    pub first_param: String,
    pub offset: u32,
    pub max_offset: u32,
    pub bank: u32,
    pub banks: u32,
}

/// Espande i segnaposto «@xy» dell'etichetta (es. «Send@s#» → «Send1»).
pub fn expand_label(label: &str, c: &LabelCtx) -> String {
    let ch: Vec<char> = label.chars().collect();
    let mut out = String::new();
    let mut k = 0;
    while k < ch.len() {
        if ch[k] == '@' && k + 2 < ch.len() {
            let (ty, val) = (ch[k + 1], ch[k + 2]);
            let num = match ty {
                't' => c.track_no,
                's' => c.send_slot,
                'S' => c.sends,
                'e' => c.eq_band,
                'E' => c.eqs,
                'p' => c.insert_slot,
                'i' => c.inst_slot,
                _ => 0,
            };
            let s = match val {
                '#' => num.to_string(),
                'n' if ty == 't' => c.track_name.clone(),
                'n' if ty == 'r' => c.surround.clone(),
                'n' => num.to_string(),
                'p' => c.param.clone(),
                'P' => c.first_param.clone(),
                'o' => c.offset.to_string(),
                'O' => c.max_offset.to_string(),
                'b' => c.bank.to_string(),
                'B' => c.banks.to_string(),
                _ => String::new(),
            };
            out.push_str(&s);
            k += 3;
        } else {
            out.push(ch[k]);
            k += 1;
        }
    }
    out
}

/// Messaggio della spia di registrazione: (in attesa, in registrazione).
pub fn rec_light(s: &Special, any_ready: bool, recording: bool) -> Vec<Vec<u8>> {
    let st = (s.rec_status & 0xF0) | (s.rec_channel & 0x0F);
    vec![vec![st, s.rec_ready_data & 0x7F, if any_ready { s.rec_on_value & 0x7F } else { 0 }], vec![st, s.rec_recording_data & 0x7F, if recording { s.rec_on_value & 0x7F } else { 0 }]]
}

/// Assegnazioni dello script generico per un controller USB MIDI (zona senza modalità con il
/// nome del dispositivo): manopole → Smart Control, fader Volume → volume della traccia
/// selezionata, pulsanti di trasporto e marcatori → comandi da tastiera.
pub fn generic_script(device: &str, port: &str) -> (Zone, Vec<Assignment>) {
    let zone = Zone { name: device.to_string(), modes: Vec::new(), active: String::new() };
    let mut v = Vec::new();
    let mk = |control: String, msg: Vec<Tok>, class: Class, vmode: ValueMode| Assignment { control, zone: device.to_string(), input: port.to_string(), msg, class, vmode, ..Default::default() };
    for k in 0..8u8 {
        v.push(mk(format!("Knob {}", k + 1), vec![Tok::B(0xB0), Tok::B(21 + k), Tok::Lo7], Class::ChannelStrip { strip: StripSel::Selected, number: 0, param: StripParam::Smart(k) }, ValueMode::Scaled));
    }
    v.push(mk("Volume".into(), vec![Tok::B(0xB0), Tok::B(7), Tok::Lo7], Class::ChannelStrip { strip: StripSel::Selected, number: 0, param: StripParam::Volume }, ValueMode::Scaled));
    for (cc, name, cmd) in [(115u8, "Rewind", "PrevBar"), (116, "Fast Fwd", "NextBar"), (117, "Stop", "Stop"), (118, "Play", "PlayStop"), (119, "Record", "Record"), (114, "Cycle", "Cycle"), (112, "Previous Marker", "PrevMarker"), (113, "Next Marker", "NextMarker"), (111, "Add Marker", "AddMarker")] {
        let mut a = mk(name.into(), vec![Tok::B(0xB0), Tok::B(cc), Tok::Lo7], Class::KeyCommand { command: cmd.into() }, ValueMode::Direct);
        a.lo_min = 0;
        a.lo_max = 127;
        v.push(a);
    }
    (zone, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mackie_decode_and_encode() {
        assert_eq!(mcu::decode(&[0x90, mcu::PLAY, 0x7F], mcu::ID_MAIN), Some(mcu::In::Button { note: mcu::PLAY, down: true }));
        assert_eq!(mcu::decode(&[0x90, mcu::PLAY, 0x00], mcu::ID_MAIN), Some(mcu::In::Button { note: mcu::PLAY, down: false }));
        assert_eq!(mcu::decode(&[0xE3, 0x7F, 0x7F], mcu::ID_MAIN), Some(mcu::In::Fader { ch: 3, value: 0x3FFF }));
        assert_eq!(mcu::decode(&[0xB0, 0x12, 0x41], mcu::ID_MAIN), Some(mcu::In::VPot { ch: 2, delta: -1 }));
        assert_eq!(mcu::decode(&[0xB0, 0x3C, 0x03], mcu::ID_MAIN), Some(mcu::In::Jog(3)));
        assert_eq!(mcu::fader(2, 0x2000), vec![0xE2, 0x00, 0x40]);
        assert_eq!(mcu::led(mcu::MUTE + 1, mcu::Led::On), vec![0x90, 0x11, 0x7F]);
        assert_eq!(mcu::ring(0, mcu::Ring::Dot, Some(0.5), false), vec![0xB0, 0x30, 0x06]);
        assert_eq!(mcu::ring(1, mcu::Ring::BoostCut, None, true), vec![0xB0, 0x31, 0x50]);
        let l = mcu::lcd(mcu::ID_MAIN, 56, "Hi");
        assert_eq!(l, vec![0xF0, 0, 0, 0x66, 0x14, 0x12, 56, b'H', b'i', 0xF7]);
        assert_eq!(mcu::strip_line(&["Kick drum".into(), "Sn".into()]).len(), 56);
        // Display del tempo: «  1. 1. 1.  1» → la cifra più a destra è CC 0x40.
        let tc = mcu::timecode("0010101001", &[2, 4, 6]);
        assert_eq!(tc[0], vec![0xB0, 0x40, b'1']);
        assert_eq!(tc[7][2], b'1' | 0x40);
        assert_eq!(mcu::seg_char('A'), 1);
        assert_eq!(mcu::assignment("PN"), vec![vec![0xB0, 0x4B, 0x10], vec![0xB0, 0x4A, 0x0E]]);
        assert_eq!(mcu::meter(3, 20), vec![0xD0, 0x3C]);
        assert_eq!(mcu::meter_level(0.0), 12);
        assert_eq!(mcu::control_name(mcu::PLAY), "Play");
        assert_eq!(mcu::control_name(0x09), "Solo 2");
    }

    #[test]
    fn mackie_handshake() {
        let q = mcu::query(mcu::ID_MAIN);
        assert_eq!(q, vec![0xF0, 0, 0, 0x66, 0x14, 0x00, 0xF7]);
        let mut msg = vec![0xF0, 0, 0, 0x66, 0x14, 0x01];
        msg.extend(b"ABC1234");
        msg.extend([1, 2, 3, 4, 0xF7]);
        let Some(mcu::In::Query { serial, challenge }) = mcu::decode(&msg, mcu::ID_MAIN) else { panic!() };
        assert_eq!(&serial, b"ABC1234");
        let r = mcu::reply(mcu::ID_MAIN, &serial, &challenge);
        assert_eq!(r.len(), 6 + 7 + 4 + 1);
        assert_eq!(r[5], 0x02);
        assert!(r[13..17].iter().all(|b| *b < 0x80));
        // Un XT non risponde come Mackie Control principale.
        assert!(mcu::decode(&msg, mcu::ID_XT).is_none());
        let v = [0xF0, 0, 0, 0x66, 0x14, 0x14, b'V', b'1', b'.', b'0', 0xF7];
        assert_eq!(mcu::decode(&v, mcu::ID_MAIN), Some(mcu::In::Version("V1.0".into())));
    }

    #[test]
    fn hui_protocol() {
        let mut d = hui::Decoder::default();
        assert_eq!(d.decode(&[0x90, 0, 0x7F]), vec![hui::In::Ping]);
        assert_eq!(d.decode(&[0xB0, 0x0F, 0x0E, 0x2F, 0x44]), vec![hui::In::Switch { zone: 0x0E, port: 4, down: true }]);
        assert_eq!(d.decode(&[0xB0, 0x2F, 0x04]), vec![hui::In::Switch { zone: 0x0E, port: 4, down: false }]);
        assert!(d.decode(&[0xB0, 0x02, 0x40]).is_empty());
        assert_eq!(d.decode(&[0xB0, 0x22, 0x10]), vec![hui::In::Fader { ch: 2, value: (0x40 << 7) | 0x10 }]);
        assert_eq!(d.decode(&[0xB0, 0x41, 0x41]), vec![hui::In::VPot { ch: 1, delta: 1 }]);
        assert_eq!(d.decode(&[0xB0, 0x41, 0x02]), vec![hui::In::VPot { ch: 1, delta: -2 }]);
        assert_eq!(hui::led(3, hui::P_MUTE, true), vec![0xB0, 0x0C, 3, 0x2C, 0x42]);
        assert_eq!(hui::fader(1, 0x3FFF), vec![0xB0, 1, 0x7F, 0x21, 0x7F]);
        assert_eq!(hui::strip(0, "Kick drum"), vec![0xF0, 0, 0, 0x66, 5, 0, 0x10, 0, b'K', b'i', b'c', b'k', 0xF7]);
        assert_eq!(hui::timecode("12", &[]).len(), 6 + 1 + 8 + 1);
        assert_eq!(hui::control_name(hui::Z_TRANSPORT, 4), "Play");
    }

    #[test]
    fn osc_roundtrip() {
        let b = osc::encode("/track/1/volume", &[osc::Arg::F(0.5), osc::Arg::S("Kick".into()), osc::Arg::I(3)]);
        assert_eq!(b.len() % 4, 0);
        let (a, args) = osc::decode(&b).unwrap();
        assert_eq!(a, "/track/1/volume");
        assert_eq!(args, vec![osc::Arg::F(0.5), osc::Arg::S("Kick".into()), osc::Arg::I(3)]);
        assert_eq!(osc::number(&args), Some(0.5));
        assert!(osc::decode(b"nope\0\0\0\0").is_none());
    }

    #[test]
    fn messages_and_formats() {
        let m = parse_msg("B0 08 Hi7 B0 28 Lo7").unwrap();
        assert_eq!(format_msg(&m), "B0 08 Hi7 B0 28 Lo7");
        assert_eq!(match_msg(&m, &[0xB0, 8, 0x01, 0xB0, 0x28, 0x02]), Some(((1 << 7) | 2, 14)));
        assert_eq!(match_msg(&m, &[0xB0, 9, 0x01, 0xB0, 0x28, 0x02]), None);
        assert_eq!(match_msg(&parse_msg("90 3C").unwrap(), &[0x90, 0x3C]), Some((1, 0)));
        assert!(describe_msg(&parse_msg("B1 07 Lo7").unwrap()).contains('2'));
        assert_eq!(decode_signed(0x7F, 7, NegFormat::TwosComplement), -1);
        assert_eq!(decode_signed(0x7F, 7, NegFormat::OnesComplement), 0);
        assert_eq!(decode_signed(0x41, 7, NegFormat::SignMagnitude), -1);
        assert_eq!(decode_signed(0x7F, 7, NegFormat::Unsigned), 127);
        assert_eq!(decode_signed(0x2000, 14, NegFormat::TwosComplement), -8192);
        assert_eq!(learn_pattern(&[0xE1, 0, 0x40]), Some(vec![Tok::B(0xE1), Tok::Lo7, Tok::Hi7]));
        assert_eq!(learn_pattern(&[0x80, 60, 0]), Some(vec![Tok::B(0x90), Tok::B(60), Tok::Lo7]));
        assert_eq!(guess_encoder(&[1, 1, 127, 2]), Some((ValueMode::Relative, NegFormat::TwosComplement)));
        assert_eq!(guess_encoder(&[1, 0x41]), Some((ValueMode::Relative, NegFormat::SignMagnitude)));
        assert_eq!(guess_encoder(&[0, 40, 90, 127]), None);
        // Solo min/max.
        let mut a = Assignment { msg: parse_msg("B0 40 Lo7").unwrap(), only_minmax: true, ..Default::default() };
        assert!(a.incoming(&[0xB0, 0x40, 64]).is_none());
        assert_eq!(a.incoming(&[0xB0, 0x40, 127]).map(|x| x.0), Some(127.0));
        a.only_minmax = false;
        assert_eq!(a.in_range(14), (0.0, 16383.0));
    }

    #[test]
    fn value_modes() {
        // Scalato: 64/127 su 0..1.
        assert!((apply_value(ValueMode::Scaled, 127.0, 0.0, 127.0, 1.0, 0.0, 0.0, 1.0, 0.01) - 1.0).abs() < 1e-6);
        // Diretto con Moltiplica 4 → modo automazione Write.
        assert_eq!(apply_value(ValueMode::Direct, 1.0, 0.0, 127.0, 4.0, 0.0, 0.0, 4.0, 1.0), 4.0);
        // Alterna (Mute).
        assert_eq!(apply_value(ValueMode::Toggle, 1.0, 0.0, 127.0, 1.0, 0.0, 0.0, 1.0, 1.0), 1.0);
        assert_eq!(apply_value(ValueMode::Toggle, 1.0, 0.0, 127.0, 1.0, 1.0, 0.0, 1.0, 1.0), 0.0);
        // Relativo con Moltiplica −1: decrementa di 1.
        assert_eq!(apply_value(ValueMode::Relative, 1.0, 0.0, 127.0, -1.0, 3.0, 0.0, 10.0, 1.0), 2.0);
        // Ruota: dopo il massimo torna al minimo.
        assert_eq!(apply_value(ValueMode::Rotate, 1.0, 0.0, 127.0, 1.0, 4.0, 0.0, 4.0, 1.0), 0.0);
        // X-OR: bit mask.
        assert_eq!(apply_value(ValueMode::XOr, 4.0, 0.0, 127.0, 1.0, 5.0, 0.0, 255.0, 1.0), 1.0);
        // Modo relativo del gruppo «Completo»: si ferma al predefinito.
        assert_eq!(relative_change(RelMode::Full, 1, 0.2, 0.5, 128), 0.5);
        assert_eq!(relative_change(RelMode::Full, 1, 0.5, 0.5, 128), 1.0);
        assert!(relative_change(RelMode::Fine, 1, 0.5, 0.5, 128) < relative_change(RelMode::Coarse, 1, 0.5, 0.5, 128));
    }

    #[test]
    fn feedback_rings() {
        assert_eq!(Feedback::SingleDot.leds(0.5, 11).iter().filter(|x| **x).count(), 1);
        assert_eq!(Feedback::LeftRight.leds(1.0, 11).iter().filter(|x| **x).count(), 11);
        assert_eq!(Feedback::FromCenter.leds(0.5, 11).iter().filter(|x| **x).count(), 1);
        assert_eq!(Feedback::RightLeft.leds(0.0, 11).iter().filter(|x| **x).count(), 11);
        assert_eq!(Feedback::Spread.leds(1.0, 11).iter().filter(|x| **x).count(), 11);
        assert_eq!(Feedback::Automatic.resolve(true), Feedback::SingleDot);
        assert_eq!(Feedback::Automatic.resolve(false), Feedback::LeftRight);
        assert!(Feedback::TextOnly.mcu_ring().is_none());
    }

    #[test]
    fn zones_modes_exclusive() {
        let mut s = AssignSet::default();
        s.zones.push(Zone { name: "Enc".into(), modes: vec!["Pan".into(), "Send".into(), "EQ".into()], active: String::new() });
        let msg = parse_msg("B0 10 Lo7").unwrap();
        let mut pan = Assignment { msg: msg.clone(), zone: "Enc".into(), mode: "Pan".into(), ..Default::default() };
        let send = Assignment { msg: msg.clone(), zone: "Enc".into(), mode: "Send".into(), ..Default::default() };
        let free = Assignment { msg: msg.clone(), ..Default::default() };
        pan.class = Class::ChannelStrip { strip: StripSel::FaderBank, number: 0, param: StripParam::Pan };
        s.items = vec![pan, send, free];
        assert_eq!(s.active_indices("", &[0xB0, 0x10, 1]), vec![0, 2]);
        assert_eq!(s.change_mode("Enc", "Send", ModeHow::Direct, 0).as_deref(), Some("Send"));
        assert_eq!(s.active_indices("", &[0xB0, 0x10, 1]), vec![1, 2]);
        // Esclusivo: la modeless non esclusiva viene disattivata.
        s.items[1].exclusive = true;
        assert_eq!(s.active_indices("", &[0xB0, 0x10, 1]), vec![1]);
        assert_eq!(s.change_mode("Enc", "Send", ModeHow::Toggle, 0).as_deref(), Some("Pan"));
        assert_eq!(s.change_mode("Enc", "", ModeHow::Rotate, 1).as_deref(), Some("Send"));
        assert_eq!(s.change_mode("Enc", "", ModeHow::Relative, 5).as_deref(), Some("EQ"));
        // Porta diversa: nessuna corrispondenza.
        s.items[2].input = "Altro".into();
        assert!(!s.active_indices("Porta", &[0xB0, 0x10, 1]).contains(&2));
        // Riassegnazione: conflitto nella modalità attiva / zona dell'inattiva.
        let n = Assignment { msg: msg.clone(), ..Default::default() };
        s.items[2].input.clear();
        assert_eq!(s.active_conflicts(&n), vec![2]);
        assert_eq!(s.inactive_zone_for(&n), Some(("Enc".into(), "EQ".into())));
    }

    #[test]
    fn series_fill() {
        let mk = |cc: u8, n: u32| Assignment { msg: vec![Tok::B(0xB0), Tok::B(cc), Tok::Lo7], class: Class::ChannelStrip { strip: StripSel::Index, number: n, param: StripParam::Volume }, ..Default::default() };
        let v = fill_series(&mk(1, 0), &mk(16, 15)).unwrap();
        assert_eq!(v.len(), 14);
        assert_eq!(v[0].msg[1], Tok::B(2));
        assert_eq!(v[13].class, Class::ChannelStrip { strip: StripSel::Index, number: 14, param: StripParam::Volume });
        // Distanze diverse: niente riempimento.
        assert!(fill_series(&mk(1, 0), &mk(16, 10)).is_none());
        // Canale codificato nello stato, parametri dei plug-in in serie.
        let pk = |ch: u8, k: u16| Assignment { msg: vec![Tok::B(0xB0 | ch), Tok::B(7), Tok::Lo7], class: Class::ChannelStrip { strip: StripSel::Selected, number: 0, param: StripParam::Plugin(1, k) }, ..Default::default() };
        let v = fill_series(&pk(0, 0), &pk(3, 3)).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].msg[0], Tok::B(0xB2));
    }

    #[test]
    fn labels_setup_group() {
        let c = LabelCtx { track_no: 3, track_name: "Bass".into(), send_slot: 2, param: "Cutoff".into(), ..Default::default() };
        assert_eq!(expand_label("Send@s#", &c), "Send2");
        assert_eq!(expand_label("@tn", &c), "Bass");
        assert_eq!(expand_label("T@t# @sp", &c), "T3 Cutoff");
        let mut s = Setup::default();
        let a = s.add(Device { protocol: Protocol::Mackie, ..Default::default() });
        let b = s.add(Device { protocol: Protocol::MackieXt, ..Default::default() });
        let c2 = s.add(Device { protocol: Protocol::Hui, ..Default::default() });
        assert_eq!(s.devices.iter().find(|d| d.id == c2).unwrap().fader_bank_offset, 16);
        assert_eq!(s.group_of(b), 0);
        // Superficie indipendente: una riga sotto → secondo gruppo, offset 0.
        s.move_to(c2, 1, 0);
        assert_eq!(s.group_of(c2), 1);
        assert_eq!(s.devices.iter().find(|d| d.id == c2).unwrap().fader_bank_offset, 0);
        assert_eq!(s.groups.len(), 2);
        // Riordino: l'XT prima del Mackie.
        s.move_to(b, 0, 0);
        assert_eq!(s.group_devices(0)[0].id, b);
        assert_eq!(s.devices.iter().find(|d| d.id == a).unwrap().fader_bank_offset, 8);
        assert!(s.has_protocol(Protocol::Hui));
        s.remove(c2);
        assert_eq!(s.rows().len(), 1);
        // Parametri del gruppo.
        let mut g = GroupParams::default();
        g.set(GroupParam::FlipMode, 2);
        assert_eq!(g.flip, Flip::Swap);
        g.set(GroupParam::FaderBankCurrentView, 8);
        assert_eq!(g.bank_tracks, 8);
        g.set(GroupParam::ViewMode, 1);
        g.set(GroupParam::FaderBankCurrentView, 3);
        assert_eq!((g.bank_all, g.get(GroupParam::FaderBankCurrentView)), (3, 3));
        g.set(GroupParam::EqBand, 99);
        assert_eq!(g.eq_band, 8);
        for p in GroupParam::LIST {
            let (lo, _) = p.range();
            g.set(p, lo);
            assert_eq!(g.get(p), lo, "{p:?}");
        }
    }

    #[test]
    fn grid_osc_split() {
        assert_eq!(grid::pad_note(0, 0), 81);
        assert_eq!(grid::pad_note(7, 7), 18);
        assert_eq!(grid::decode(&[0x90, 81, 127]), Some(grid::In::Pad { x: 0, y: 0, down: true }));
        assert_eq!(grid::decode(&[0x90, 18, 0]), Some(grid::In::Pad { x: 7, y: 7, down: false }));
        assert_eq!(grid::decode(&[0xB0, 89, 127]), Some(grid::In::Side { row: 0, down: true }));
        assert_eq!(grid::decode(&[0xB0, 91, 127]), Some(grid::In::Top { k: 0, down: true }));
        assert_eq!(grid::decode(&[0xB0, 3, 127]), Some(grid::In::Bottom { k: 2, down: true }));
        assert_eq!(grid::side_cc(7), 19);
        assert_eq!(grid::pad_led(1, 0, grid::Cell::Queued), vec![0x91, 82, 21]);
        assert_eq!(grid::cell_of(2, 3, 0, 8, 16), (10, 19));
        assert_eq!(grid::cell_of(2, 3, 1, 8, 16), (11, 18));
        assert_eq!(oscmap::parse("/track/3/send/2"), Some(oscmap::Cmd::Strip { n: 2, what: oscmap::Strip::Send(1) }));
        assert_eq!(oscmap::parse("/transport/play"), Some(oscmap::Cmd::Play));
        assert_eq!(oscmap::parse("/track/9/volume"), None);
        assert_eq!(oscmap::strip_path(0, oscmap::Strip::Pan), "/track/1/pan");
        for (p, ..) in oscmap::PATHS.iter().take(16) {
            assert!(oscmap::parse(&p.replace('N', "1").replace('K', "1")).is_some(), "{p}");
        }
        let mut g = GroupParams { split_upper: 4, plugin_page: 0, plugin_page_lower: 8, insert_slot_lower: 2, ..Default::default() };
        assert_eq!(g.split_part(2).0, 0);
        assert_eq!(g.split_part(5), (8, 0, 2, false, 0, 1));
        g.split_upper = 0;
        assert_eq!(g.split_part(5).5, 5);
        // Vista Tutti con un solo tipo: banco separato.
        g.view = StripView::All;
        g.all_filter = 1 << 4;
        g.set_current_bank(3);
        assert_eq!((g.bank_for[4], g.bank_all), (3, 0));
        g.all_filter = 0xFF;
        assert_eq!(g.current_bank(), 0);
    }

    #[test]
    fn rec_light_and_script_and_game() {
        let s = Special::default();
        assert_eq!(rec_light(&s, true, false), vec![vec![0x90, 0, 127], vec![0x90, 1, 0]]);
        let (z, v) = generic_script("Pad 25", "Pad 25 In");
        assert_eq!(z.name, "Pad 25");
        assert!(v.iter().all(|a| a.zone == "Pad 25" && a.mode.is_empty()));
        assert!(v.iter().any(|a| matches!(a.class, Class::KeyCommand { ref command } if command == "PlayStop")));
        assert_eq!(game_changes(0, 0x1001), vec![("D-Pad Up", true), ("A", true)]);
        assert!(Class::KeyCommand { command: String::new() }.allows_repeat(ValueMode::Direct));
        assert!(!Class::default().allows_repeat(ValueMode::Scaled));
    }
}
