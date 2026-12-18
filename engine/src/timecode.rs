//! Timecode SMPTE, MIDI Time Code (MTC), MIDI Clock / Song Position Pointer e MIDI Machine
//! Control (MMC): codifica e decodifica pure, senza dipendenze dal motore (Logic, Video e
//! sincronizzazione).

use serde::{Deserialize, Serialize};

/// Sottofotogrammi per fotogramma (bit SMPTE, come nell'LCD di Logic).
pub const SUBFRAMES: u32 = 80;

/// Frequenze fotogrammi di Impostazioni progetto > Sincronizzazione > Generali (12, come Logic).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FrameRate {
    F23_976,
    F24,
    #[default]
    F25,
    F29_97D,
    F29_97,
    F30D,
    F30,
    F50,
    F59_94D,
    F59_94,
    F60D,
    F60,
}

impl FrameRate {
    pub const ALL: [FrameRate; 12] = [
        FrameRate::F23_976,
        FrameRate::F24,
        FrameRate::F25,
        FrameRate::F29_97D,
        FrameRate::F29_97,
        FrameRate::F30D,
        FrameRate::F30,
        FrameRate::F50,
        FrameRate::F59_94D,
        FrameRate::F59_94,
        FrameRate::F60D,
        FrameRate::F60,
    ];

    /// Fotogrammi reali al secondo.
    pub fn fps(self) -> f64 {
        use FrameRate::*;
        match self {
            F23_976 => 24000.0 / 1001.0,
            F24 => 24.0,
            F25 => 25.0,
            F29_97D | F29_97 => 30000.0 / 1001.0,
            F30D | F30 => 30.0,
            F50 => 50.0,
            F59_94D | F59_94 => 60000.0 / 1001.0,
            F60D | F60 => 60.0,
        }
    }

    /// Fotogrammi contati per secondo di timecode (etichette 00…n-1).
    pub fn nominal(self) -> u32 {
        use FrameRate::*;
        match self {
            F23_976 | F24 => 24,
            F25 => 25,
            F29_97D | F29_97 | F30D | F30 => 30,
            F50 => 50,
            F59_94D | F59_94 | F60D | F60 => 60,
        }
    }

    /// Formato drop frame (punto e virgola prima dei fotogrammi).
    pub fn drop(self) -> bool {
        matches!(self, FrameRate::F29_97D | FrameRate::F30D | FrameRate::F59_94D | FrameRate::F60D)
    }

    pub fn label(self) -> &'static str {
        use FrameRate::*;
        match self {
            F23_976 => "23.976 fps",
            F24 => "24 fps",
            F25 => "25 fps",
            F29_97D => "29.97d fps",
            F29_97 => "29.97 fps",
            F30D => "30d fps",
            F30 => "30 fps",
            F50 => "50 fps",
            F59_94D => "59.94d fps",
            F59_94 => "59.94 fps",
            F60D => "60d fps",
            F60 => "60 fps",
        }
    }

    /// Valore numerico salvato nel campo storico `Project::frame_rate`.
    pub fn as_f32(self) -> f32 {
        use FrameRate::*;
        match self {
            F23_976 => 23.976,
            F24 => 24.0,
            F25 => 25.0,
            F29_97D | F29_97 => 29.97,
            F30D | F30 => 30.0,
            F50 => 50.0,
            F59_94D | F59_94 => 59.94,
            F60D | F60 => 60.0,
        }
    }

    /// Dal campo storico `frame_rate` più l'indicazione drop frame.
    pub fn from_f32(f: f32, drop: bool) -> FrameRate {
        let near = |x: f32| (f - x).abs() < 0.01;
        use FrameRate::*;
        if near(23.976) {
            F23_976
        } else if near(24.0) {
            F24
        } else if near(25.0) {
            F25
        } else if near(29.97) {
            if drop { F29_97D } else { F29_97 }
        } else if near(30.0) {
            if drop { F30D } else { F30 }
        } else if near(50.0) {
            F50
        } else if near(59.94) {
            if drop { F59_94D } else { F59_94 }
        } else if near(60.0) {
            if drop { F60D } else { F60 }
        } else {
            F25
        }
    }

    /// Fotogrammi saltati a ogni minuto non multiplo di 10 (drop frame).
    fn dropped(self) -> i64 {
        if !self.drop() { 0 } else if self.nominal() == 60 { 4 } else { 2 }
    }

    /// Codice di frequenza MTC (bit 5-6 delle ore): 0 = 24, 1 = 25, 2 = 30 drop, 3 = 30.
    pub fn mtc_code(self) -> u8 {
        use FrameRate::*;
        match self {
            F23_976 | F24 => 0,
            F25 | F50 => 1,
            F29_97D | F30D | F59_94D | F60D => 2,
            F29_97 | F30 | F59_94 | F60 => 3,
        }
    }

    /// Frequenza con cui si trasmette l'MTC (il MIDI conosce solo 24, 25, 29.97/30 e 30 drop):
    /// le frequenze doppie si trasmettono alla metà.
    pub fn mtc_base(self) -> FrameRate {
        use FrameRate::*;
        match self {
            F50 => F25,
            F59_94D => F29_97D,
            F59_94 => F29_97,
            F60D => F30D,
            F60 => F30,
            r => r,
        }
    }

    /// Interpretazione dell'MTC ricevuto (manuale, «MTC interpretation»): 23.976 → 24,
    /// 30 drop → 29.97 drop, 30 → 29.97. Se la frequenza attuale è già compatibile con il
    /// codice ricevuto (es. 30 fps impostato a mano) resta invariata: l'MTC non distingue
    /// 29.97 da 30.
    pub fn interpret_mtc(code: u8, current: FrameRate) -> FrameRate {
        if current.mtc_base().mtc_code() == code & 3 && current.nominal() <= 30 {
            return current;
        }
        match code & 3 {
            0 => FrameRate::F24,
            1 => FrameRate::F25,
            2 => FrameRate::F29_97D,
            _ => FrameRate::F29_97,
        }
    }
}

/// Posizione SMPTE: ore, minuti, secondi, fotogrammi e sottofotogrammi (0…79).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Timecode {
    #[serde(default)]
    pub neg: bool,
    pub h: u32,
    pub m: u32,
    pub s: u32,
    pub f: u32,
    #[serde(default)]
    pub sub: u32,
}

impl Timecode {
    pub const fn new(h: u32, m: u32, s: u32, f: u32) -> Self {
        Timecode { neg: false, h, m, s, f, sub: 0 }
    }

    /// Dal numero di fotogrammi reali dall'ora zero (drop frame compreso).
    pub fn from_frames(n: i64, rate: FrameRate) -> Self {
        let neg = n < 0;
        let mut n = n.unsigned_abs() as i64;
        let fps = rate.nominal() as i64;
        let d = rate.dropped();
        if d > 0 {
            // Algoritmo standard: ogni 10 minuti si saltano 9·d etichette.
            let per10 = fps * 600 - 9 * d;
            let per1 = fps * 60 - d;
            let tens = n / per10;
            let rem = n % per10;
            n += 9 * d * tens;
            if rem > d {
                n += d * ((rem - d) / per1);
            }
        }
        let f = (n % fps) as u32;
        let total_s = n / fps;
        Timecode { neg, h: (total_s / 3600) as u32, m: (total_s / 60 % 60) as u32, s: (total_s % 60) as u32, f, sub: 0 }
    }

    /// Numero di fotogrammi reali dall'ora zero.
    pub fn to_frames(&self, rate: FrameRate) -> i64 {
        let fps = rate.nominal() as i64;
        let total_m = self.h as i64 * 60 + self.m as i64;
        let mut n = ((total_m * 60) + self.s as i64) * fps + self.f as i64;
        let d = rate.dropped();
        if d > 0 {
            n -= d * (total_m - total_m / 10);
        }
        if self.neg { -n } else { n }
    }

    /// Da secondi (tempo reale) con sottofotogrammi.
    pub fn from_secs(secs: f64, rate: FrameRate) -> Self {
        // Piccola tolleranza contro gli errori di arrotondamento (x.39999 → x.40).
        let fr = secs * rate.fps() + 1e-7;
        let whole = fr.floor();
        let mut tc = Timecode::from_frames(whole as i64, rate);
        if secs < 0.0 {
            // Valori negativi: modulo come ampiezza, con segno.
            let a = -secs * rate.fps();
            tc = Timecode::from_frames(a.floor() as i64, rate);
            tc.neg = true;
            tc.sub = ((a - a.floor()) * SUBFRAMES as f64) as u32;
            return tc;
        }
        tc.sub = (((fr - whole) * SUBFRAMES as f64) as u32).min(SUBFRAMES - 1);
        tc
    }

    pub fn to_secs(&self, rate: FrameRate) -> f64 {
        let n = self.to_frames(rate).unsigned_abs() as f64 + self.sub as f64 / SUBFRAMES as f64;
        let s = n / rate.fps();
        if self.neg { -s } else { s }
    }

    /// «01:00:04:16» (o «01:00:04;16» in drop frame); con `sub` aggiunge «.40».
    pub fn format(&self, rate: FrameRate, sub: bool) -> String {
        let sep = if rate.drop() { ';' } else { ':' };
        let sign = if self.neg { "-" } else { "" };
        let mut s = format!("{sign}{:02}:{:02}:{:02}{sep}{:02}", self.h, self.m, self.s, self.f);
        if sub {
            s.push_str(&format!(".{:02}", self.sub));
        }
        s
    }

    /// Legge «hh:mm:ss:ff[.sub]» (separatori «:», «;», «.», spazio); campi mancanti a sinistra = 0.
    pub fn parse(text: &str, rate: FrameRate) -> Option<Timecode> {
        let t = text.trim();
        let neg = t.starts_with('-');
        let t = t.trim_start_matches('-');
        let parts: Vec<&str> = t.split(|c: char| c == ':' || c == ';' || c == '.' || c == ' ').filter(|p| !p.is_empty()).collect();
        if parts.is_empty() || parts.len() > 5 {
            return None;
        }
        let nums: Vec<u32> = parts.iter().map(|p| p.parse().ok()).collect::<Option<_>>()?;
        let mut v = [0u32; 5];
        if nums.len() == 5 {
            v.copy_from_slice(&nums);
        } else {
            // Senza sottofotogrammi: allineato a destra su h:m:s:f.
            let off = 4 - nums.len();
            v[off..4].copy_from_slice(&nums);
        }
        let tc = Timecode { neg, h: v[0], m: v[1], s: v[2], f: v[3], sub: v[4] };
        if tc.m > 59 || tc.s > 59 || tc.f >= rate.nominal() || tc.sub >= SUBFRAMES || tc.h > 23 {
            return None;
        }
        // In drop frame le etichette 00 e 01 (00…03 a 60) dei minuti non decimali non esistono.
        if rate.drop() && tc.s == 0 && tc.m % 10 != 0 && (tc.f as i64) < rate.dropped() {
            return None;
        }
        Some(tc)
    }
}

// ---------------------------------------------------------------- MTC

/// Messaggio quarter frame (F1 nd) del pezzo `piece` (0…7) per il timecode `tc`.
pub fn quarter_frame(tc: &Timecode, rate: FrameRate, piece: u8) -> [u8; 2] {
    let code = rate.mtc_code();
    let d = match piece & 7 {
        0 => tc.f & 0x0f,
        1 => (tc.f >> 4) & 0x01,
        2 => tc.s & 0x0f,
        3 => (tc.s >> 4) & 0x03,
        4 => tc.m & 0x0f,
        5 => (tc.m >> 4) & 0x03,
        6 => tc.h & 0x0f,
        _ => ((tc.h >> 4) & 0x01) | ((code as u32) << 1),
    } as u8;
    [0xF1, ((piece & 7) << 4) | d]
}

/// Full Frame Message (SysEx in tempo reale): F0 7F 7F 01 01 hr mn sc fr F7.
pub fn full_frame(tc: &Timecode, rate: FrameRate) -> [u8; 10] {
    [0xF0, 0x7F, 0x7F, 0x01, 0x01, ((rate.mtc_code() << 5) | (tc.h as u8 & 0x1f)), tc.m as u8, tc.s as u8, tc.f as u8, 0xF7]
}

/// Legge un Full Frame Message: (timecode, codice di frequenza).
pub fn parse_full_frame(b: &[u8]) -> Option<(Timecode, u8)> {
    if b.len() >= 10 && b[0] == 0xF0 && b[1] == 0x7F && b[3] == 0x01 && b[4] == 0x01 && b[9] == 0xF7 {
        return Some((Timecode::new((b[5] & 0x1f) as u32, b[6] as u32, b[7] as u32, b[8] as u32), (b[5] >> 5) & 3));
    }
    None
}

/// Generatore di quarter frame: dati i fotogrammi reali (MTC base) all'inizio e alla fine di un
/// intervallo, restituisce (fotogrammi dall'inizio, messaggio) per ogni quarto di fotogramma.
/// Il pezzo 0 cade sempre sui fotogrammi pari, come prescrive lo standard.
pub fn quarter_frames_between(f0: f64, f1: f64, rate: FrameRate, out: &mut Vec<(f64, [u8; 2])>) {
    let rate = rate.mtc_base();
    if f1 <= f0 {
        return;
    }
    let mut k = (f0 * 4.0).ceil() as i64;
    while (k as f64) < f1 * 4.0 {
        let piece = k.rem_euclid(8) as u8;
        // Il timecode codificato è quello del fotogramma del pezzo 0 del ciclo.
        let base = (k - piece as i64) / 4;
        let tc = Timecode::from_frames(base.max(0), rate);
        out.push((k as f64 / 4.0 - f0, quarter_frame(&tc, rate, piece)));
        k += 1;
    }
}

/// Stato del ricevitore MTC.
#[derive(Clone, Debug, Default)]
pub struct MtcDecoder {
    pieces: [u8; 8],
    have: u8,
    last_piece: Option<u8>,
    /// Fotogrammi (MTC base) e istante dell'ultimo aggiornamento.
    pub frames: Option<f64>,
    pub at: f64,
    /// Codice di frequenza dell'ultimo ciclo completo.
    pub code: u8,
    /// Quarter frame al secondo misurati (media mobile), per la deviazione dell'MTC.
    pub qf_rate: f64,
    last_qf: Option<f64>,
    /// Istante del primo quarter frame dell'attuale flusso (ritardo di aggancio).
    pub started: Option<f64>,
    /// Ultimo Full Frame ricevuto (posizionamento senza riproduzione).
    pub full_frame: Option<(Timecode, u8)>,
}

impl MtcDecoder {
    /// Elabora un quarter frame ricevuto all'istante `t` (secondi).
    pub fn quarter(&mut self, data: u8, t: f64) {
        let piece = data >> 4 & 7;
        let nib = data & 0x0f;
        if let Some(lq) = self.last_qf {
            let dt = t - lq;
            if dt > 0.0 && dt < 0.25 {
                let r = 1.0 / dt;
                self.qf_rate = if self.qf_rate == 0.0 { r } else { self.qf_rate * 0.9 + r * 0.1 };
            } else if dt >= 0.25 {
                self.started = None;
                self.qf_rate = 0.0;
            }
        }
        if self.started.is_none() {
            self.started = Some(t);
        }
        self.last_qf = Some(t);
        // Sequenza in avanti: ogni pezzo segue il precedente.
        let in_order = match self.last_piece {
            Some(p) => (p + 1) & 7 == piece,
            None => piece == 0,
        };
        if !in_order {
            self.have = 0;
            self.last_piece = if piece == 0 { Some(0) } else { None };
            if piece == 0 {
                self.pieces[0] = nib;
                self.have = 1;
            }
            return;
        }
        self.pieces[piece as usize] = nib;
        self.have = self.have.saturating_add(1);
        self.last_piece = Some(piece);
        if let Some(fr) = self.frames.as_mut() {
            *fr += 0.25;
            self.at = t;
        }
        if piece == 7 && self.have >= 8 {
            let p = &self.pieces;
            let code = (p[7] >> 1) & 3;
            let tc = Timecode::new((p[6] | ((p[7] & 1) << 4)) as u32, (p[4] | ((p[5] & 3) << 4)) as u32, (p[2] | ((p[3] & 3) << 4)) as u32, (p[0] | ((p[1] & 1) << 4)) as u32);
            let rate = match code {
                0 => FrameRate::F24,
                1 => FrameRate::F25,
                2 => FrameRate::F29_97D,
                _ => FrameRate::F29_97,
            };
            // Il pezzo 7 arriva 1¾ fotogrammi dopo il fotogramma codificato.
            self.frames = Some(tc.to_frames(rate) as f64 + 1.75);
            self.at = t;
            self.code = code;
            self.have = 0;
            self.last_piece = Some(7);
        }
    }

    /// Full Frame Message ricevuto.
    pub fn full(&mut self, tc: Timecode, code: u8) {
        self.full_frame = Some((tc, code));
    }

    /// Fotogrammi stimati all'istante `t`, se l'MTC scorre (ultimo quarter frame entro `freewheel` s).
    pub fn frames_at(&self, t: f64, freewheel: f64) -> Option<f64> {
        let lq = self.last_qf?;
        if t - lq > freewheel {
            return None;
        }
        let fr = self.frames?;
        Some(fr + (t - self.at).max(0.0) * self.qf_rate.max(1.0) / 4.0)
    }

    /// Deviazione relativa tra la frequenza misurata e quella nominale (0 = esatta).
    pub fn deviation(&self, rate: FrameRate) -> f64 {
        if self.qf_rate <= 0.0 { 0.0 } else { self.qf_rate / (rate.mtc_base().fps() * 4.0) - 1.0 }
    }
}

// ---------------------------------------------------------------- MIDI Clock

pub const CLOCK: u8 = 0xF8;
pub const START: u8 = 0xFA;
pub const CONTINUE: u8 = 0xFB;
pub const STOP: u8 = 0xFC;
/// Impulsi di clock per semiminima.
pub const CLOCKS_PER_QUARTER: u64 = 24;

/// Song Position Pointer (in sedicesimi = 6 clock).
pub fn spp(sixteenths: u32) -> [u8; 3] {
    let v = sixteenths.min(0x3fff);
    [0xF2, (v & 0x7f) as u8, (v >> 7) as u8]
}

pub fn parse_spp(b: &[u8]) -> Option<u32> {
    (b.len() >= 3 && b[0] == 0xF2).then(|| b[1] as u32 | ((b[2] as u32) << 7))
}

/// Segue un MIDI Clock in ingresso (Sincronizzazione manuale): ritmo misurato dagli impulsi,
/// posizione da SPP e comandi Start/Continue/Stop.
#[derive(Clone, Debug, Default)]
pub struct ClockFollower {
    last: Option<f64>,
    /// Intervallo medio tra due impulsi (s).
    pub interval: f64,
    /// Posizione in impulsi dall'inizio (SPP·6 + impulsi ricevuti).
    pub clocks: u64,
    pub running: bool,
    /// Eventi in attesa per l'interfaccia.
    pub events: Vec<ClockEvent>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClockEvent {
    Start,
    Continue,
    Stop,
    /// Posizione in sedicesimi.
    Position(u32),
}

impl ClockFollower {
    pub fn byte(&mut self, b: &[u8], t: f64) {
        match b.first() {
            Some(&CLOCK) => {
                if let Some(l) = self.last {
                    let dt = t - l;
                    if dt > 0.0 && dt < 0.5 {
                        self.interval = if self.interval == 0.0 { dt } else { self.interval * 0.9 + dt * 0.1 };
                    }
                }
                self.last = Some(t);
                if self.running {
                    self.clocks += 1;
                }
            }
            Some(&START) => {
                self.clocks = 0;
                self.running = true;
                self.events.push(ClockEvent::Start);
            }
            Some(&CONTINUE) => {
                self.running = true;
                self.events.push(ClockEvent::Continue);
            }
            Some(&STOP) => {
                self.running = false;
                self.events.push(ClockEvent::Stop);
            }
            Some(0xF2) => {
                if let Some(p) = parse_spp(b) {
                    self.clocks = p as u64 * 6;
                    self.events.push(ClockEvent::Position(p));
                }
            }
            _ => {}
        }
    }

    /// Ritmo in BPM dagli impulsi ricevuti.
    pub fn bpm(&self) -> Option<f64> {
        (self.interval > 0.0).then(|| 60.0 / (self.interval * CLOCKS_PER_QUARTER as f64))
    }

    /// Istante dell'ultimo impulso.
    pub fn last_at(&self) -> Option<f64> {
        self.last
    }

    /// Posizione stimata in tick (PPQ 960) all'istante `t`: impulsi contati più la frazione
    /// trascorsa dall'ultimo (al massimo un impulso).
    pub fn ticks_at(&self, t: f64) -> f64 {
        let step = (crate::model::PPQ / CLOCKS_PER_QUARTER) as f64;
        let frac = match self.last {
            Some(l) if self.running && self.interval > 0.0 => ((t - l) / self.interval).clamp(0.0, 1.0),
            _ => 0.0,
        };
        (self.clocks as f64 + frac) * step
    }
}

// ---------------------------------------------------------------- MMC

/// Comandi MMC riconosciuti/trasmessi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mmc {
    Stop,
    Play,
    DeferredPlay,
    FastForward,
    Rewind,
    RecordStrobe,
    RecordExit,
    Pause,
    Locate(Timecode),
}

impl Mmc {
    /// SysEx MMC per l'ID dispositivo `id` (127 = tutti).
    pub fn bytes(&self, id: u8, rate: FrameRate) -> Vec<u8> {
        let mut v = vec![0xF0, 0x7F, id & 0x7f, 0x06];
        match self {
            Mmc::Stop => v.push(0x01),
            Mmc::Play => v.push(0x02),
            Mmc::DeferredPlay => v.push(0x03),
            Mmc::FastForward => v.push(0x04),
            Mmc::Rewind => v.push(0x05),
            Mmc::RecordStrobe => v.push(0x06),
            Mmc::RecordExit => v.push(0x07),
            Mmc::Pause => v.push(0x09),
            Mmc::Locate(tc) => v.extend_from_slice(&[0x44, 0x06, 0x01, (rate.mtc_code() << 5) | (tc.h as u8 & 0x1f), tc.m as u8, tc.s as u8, tc.f as u8, tc.sub.min(99) as u8]),
        }
        v.push(0xF7);
        v
    }

    /// Legge un comando MMC (qualsiasi ID se `id` è 127).
    pub fn parse(b: &[u8], id: u8) -> Option<Mmc> {
        if b.len() < 6 || b[0] != 0xF0 || b[1] != 0x7F || b[3] != 0x06 {
            return None;
        }
        if id != 0x7f && b[2] != 0x7f && b[2] != id {
            return None;
        }
        Some(match b[4] {
            0x01 => Mmc::Stop,
            0x02 => Mmc::Play,
            0x03 => Mmc::DeferredPlay,
            0x04 => Mmc::FastForward,
            0x05 => Mmc::Rewind,
            0x06 => Mmc::RecordStrobe,
            0x07 => Mmc::RecordExit,
            0x09 => Mmc::Pause,
            0x44 if b.len() >= 13 && b[5] == 0x06 && b[6] == 0x01 => {
                let mut tc = Timecode::new((b[7] & 0x1f) as u32, b[8] as u32, b[9] as u32, b[10] as u32);
                tc.sub = b[11] as u32;
                Mmc::Locate(tc)
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_frame_roundtrip() {
        let r = FrameRate::F29_97D;
        // 1 minuto: 00:01:00;02 è il primo fotogramma (00 e 01 saltati).
        assert_eq!(Timecode::from_frames(1800, r), Timecode::new(0, 1, 0, 2));
        assert_eq!(Timecode::from_frames(17982, r), Timecode::new(0, 10, 0, 0));
        for n in [0i64, 1, 1799, 1800, 1801, 17981, 17982, 107892, 2589407] {
            assert_eq!(Timecode::from_frames(n, r).to_frames(r), n, "{n}");
        }
        assert_eq!(Timecode::new(1, 0, 0, 0).to_frames(r), 107892);
        assert_eq!(Timecode::from_frames(3600, FrameRate::F59_94D), Timecode::new(0, 1, 0, 4));
        for n in [0i64, 3599, 3600, 35964, 1_000_003] {
            assert_eq!(Timecode::from_frames(n, FrameRate::F59_94D).to_frames(FrameRate::F59_94D), n);
        }
    }

    #[test]
    fn format_parse() {
        let tc = Timecode::new(1, 0, 4, 16);
        assert_eq!(tc.format(FrameRate::F29_97D, false), "01:00:04;16");
        assert_eq!(tc.format(FrameRate::F25, true), "01:00:04:16.00");
        assert_eq!(Timecode::parse("01:00:04:16", FrameRate::F25), Some(tc));
        assert_eq!(Timecode::parse("1 0 4 16", FrameRate::F25), Some(tc));
        assert_eq!(Timecode::parse("4:16", FrameRate::F25), Some(Timecode::new(0, 0, 4, 16)));
        assert_eq!(Timecode::parse("00:00:00:25", FrameRate::F25), None);
        assert_eq!(Timecode::parse("00:01:00;00", FrameRate::F29_97D), None);
        assert!(Timecode::parse("00:10:00;00", FrameRate::F29_97D).is_some());
        let s = tc.to_secs(FrameRate::F25);
        assert!((s - 3604.64).abs() < 1e-9);
        assert_eq!(Timecode::from_secs(s + 0.02, FrameRate::F25).sub, 40);
        assert!(Timecode::from_secs(-1.0, FrameRate::F25).neg);
    }

    #[test]
    fn rates_and_interpretation() {
        assert_eq!(FrameRate::ALL.len(), 12);
        for r in FrameRate::ALL {
            assert_eq!(FrameRate::from_f32(r.as_f32(), r.drop()), r);
        }
        assert_eq!(FrameRate::interpret_mtc(0, FrameRate::F25), FrameRate::F24);
        assert_eq!(FrameRate::interpret_mtc(3, FrameRate::F25), FrameRate::F29_97);
        assert_eq!(FrameRate::interpret_mtc(2, FrameRate::F25), FrameRate::F29_97D);
        // 30 fps impostato a mano resta 30.
        assert_eq!(FrameRate::interpret_mtc(3, FrameRate::F30), FrameRate::F30);
        assert_eq!(FrameRate::interpret_mtc(0, FrameRate::F23_976), FrameRate::F23_976);
    }

    #[test]
    fn mtc_encode_decode() {
        let r = FrameRate::F25;
        let start = Timecode::new(1, 2, 3, 5).to_frames(r) as f64;
        let mut msgs = Vec::new();
        quarter_frames_between(start, start + 10.0, r, &mut msgs);
        assert_eq!(msgs.len(), 40);
        assert_eq!(msgs[0].1, [0xF1, 0x05]);
        let mut dec = MtcDecoder::default();
        for (dt, m) in &msgs {
            dec.quarter(m[1], dt / 25.0);
        }
        let got = dec.frames.unwrap();
        // Ultimo pezzo 7 a start + 9.75 fotogrammi.
        assert!((got - (start + 9.75)).abs() < 1e-9, "{got}");
        assert_eq!(dec.code, 1);
        assert!(dec.deviation(r).abs() < 1e-6);
        assert!(dec.frames_at(10.0 / 25.0, 0.2).is_some());
        assert!(dec.frames_at(5.0, 0.2).is_none());
        let ff = full_frame(&Timecode::new(1, 2, 3, 4), r);
        assert_eq!(parse_full_frame(&ff), Some((Timecode::new(1, 2, 3, 4), 1)));
    }

    #[test]
    fn clock_spp_mmc() {
        assert_eq!(spp(300), [0xF2, (300 & 0x7f) as u8, 2]);
        assert_eq!(parse_spp(&spp(300)), Some(300));
        let mut c = ClockFollower::default();
        c.byte(&spp(16), 0.0);
        c.byte(&[CONTINUE], 0.0);
        for i in 0..48 {
            c.byte(&[CLOCK], i as f64 * 0.5 / 24.0);
        }
        assert_eq!(c.clocks, 96 + 48);
        assert!((c.bpm().unwrap() - 120.0).abs() < 1e-6);
        assert_eq!(c.events, vec![ClockEvent::Position(16), ClockEvent::Continue]);
        let r = FrameRate::F25;
        let loc = Mmc::Locate(Timecode::new(1, 0, 0, 5));
        let b = loc.bytes(127, r);
        assert_eq!(Mmc::parse(&b, 127), Some(Mmc::Locate(Timecode::new(1, 0, 0, 5))));
        assert_eq!(Mmc::parse(&Mmc::Play.bytes(3, r), 5), None);
        assert_eq!(Mmc::parse(&Mmc::Play.bytes(5, r), 5), Some(Mmc::Play));
        assert_eq!(Mmc::Stop.bytes(127, r), vec![0xF0, 0x7F, 0x7F, 0x06, 0x01, 0xF7]);
    }
}
