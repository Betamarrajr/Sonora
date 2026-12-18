//! Lettura del formato interno dei progetti Logic Pro (`.logicx`).
//!
//! Un progetto Logic è un pacchetto con `Alternatives/000/ProjectData`: un flusso di record
//! binari (36 byte di intestazione + payload) che contiene tutto l'arrangiamento — tracce,
//! regioni MIDI e audio, note, tempo, metro, tonalità, marcatori e sezioni.
//!
//! Gli offset sono quelli misurati su progetti Logic 11/12/13 reali; le unità di Logic sono
//! 960 tick per quarto con la battuta 1 a 38400 tick, mentre Sonora usa la battuta 1 a 0, quindi
//! `tick Sonora = tick Logic − 38400`. Gli entry delle regioni partono invece da 34560 tick.

use engine::model::TRACK_COLORS;
use engine::{CtrlEvent, CtrlKind};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Battuta 1 nello spazio tick di Logic.
pub const BAR_ONE: i64 = 38400;
/// Base degli entry del contenitore delle regioni (la battuta 1 vale 34560 lì).
pub const REGION_BAR_ONE: i64 = 34560;

const HEADER: usize = 36;
const ENTRY: usize = 80;
const TAIL: usize = 16;
const MAGIC: [u8; 4] = [0x23, 0x47, 0xC0, 0xAB];

fn u16_at(d: &[u8], o: usize) -> u16 {
    d.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).unwrap_or(0)
}

fn u32_at(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0)
}

fn utf8_at(d: &[u8], o: usize, n: usize) -> String {
    d.get(o..o.saturating_add(n)).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default()
}

fn utf16_at(d: &[u8], o: usize, units: usize) -> String {
    let Some(bytes) = d.get(o..o.saturating_add(units * 2)) else { return String::new() };
    let words: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&words)
}

fn cstr(d: &[u8], o: usize, n: usize) -> String {
    let end = o.saturating_add(n).min(d.len());
    let Some(bytes) = d.get(o..end) else { return String::new() };
    let cut = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..cut]).into_owned()
}

/// Tick di Logic → tick di Sonora (battuta 1 = 0).
fn sonora_tick(tick: i64) -> u64 {
    (tick - BAR_ONE).max(0) as u64
}

// ================================================================ record

struct Rec<'a> {
    tag: [u8; 4],
    ver: u16,
    owner: u16,
    key: u16,
    slot: u16,
    payload: &'a [u8],
}

fn records(data: &[u8]) -> Result<Vec<Rec<'_>>, String> {
    if data.len() < 24 || data[0..4] != MAGIC {
        return Err("ProjectData non valido: intestazione mancante".into());
    }
    let mut out = Vec::new();
    let mut pos = 24usize;
    while pos + HEADER <= data.len() {
        let size = u32_at(data, pos + 28) as usize;
        let start = pos + HEADER;
        let end = start.checked_add(size).ok_or("ProjectData non valido: record troppo grande")?;
        if end > data.len() {
            return Err("ProjectData troncato: record incompleto".into());
        }
        out.push(Rec {
            tag: [data[pos], data[pos + 1], data[pos + 2], data[pos + 3]],
            ver: u16_at(data, pos + 4),
            owner: u16_at(data, pos + 14),
            key: u16_at(data, pos + 18),
            slot: u16_at(data, pos + 10),
            payload: &data[start..end],
        });
        pos = end;
    }
    Ok(out)
}

/// Triple `qeSM` + `qSvE`: il record di testa e quello degli eventi condividono lo slot.
#[derive(Clone, Copy)]
struct Triple {
    start: usize,
    end: usize,
    slot: u16,
}

fn sequences(recs: &[Rec<'_>]) -> Vec<Triple> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, r) in recs.iter().enumerate() {
        if &r.tag == b"qeSM" {
            start = Some(i);
        } else if &r.tag == b"qSvE" {
            if let Some(s) = start.take() {
                out.push(Triple { start: s, end: i, slot: recs[s].slot });
            }
        }
    }
    out
}

fn first_type(recs: &[Rec<'_>], t: Triple) -> Option<u16> {
    recs[t.end].payload.get(0..2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

// ================================================================ eventi

struct Ev<'a> {
    kind: u16,
    tick: u32,
    head: &'a [u8],
    lines: Vec<&'a [u8]>,
}

impl Ev<'_> {
    /// La riga dati (byte 7 = 0x88): tempo, metro, marcatori, sezioni.
    fn data(&self) -> Option<&[u8]> {
        self.lines.iter().copied().find(|l| l.get(7) == Some(&0x88))
    }

    fn length_line(&self) -> Option<&[u8]> {
        self.lines.iter().copied().find(|l| l.get(7) == Some(&0x89))
    }
}

/// Eventi di una sequenza: righe da 16 byte, la continuazione ha il bit 7 del byte 7.
fn events(payload: &[u8]) -> Vec<Ev<'_>> {
    let mut out = Vec::new();
    let mut head: Option<&[u8]> = None;
    let mut lines: Vec<&[u8]> = Vec::new();
    let mut off = 0usize;
    while off + 16 <= payload.len() {
        let ln = &payload[off..off + 16];
        if ln[7] & 0x80 != 0 {
            if head.is_some() {
                lines.push(ln);
            }
            off += 16;
            continue;
        }
        if let Some(h) = head.take() {
            out.push(Ev { kind: u16_at(h, 0), tick: u32_at(h, 4), head: h, lines: std::mem::take(&mut lines) });
        }
        if u16_at(ln, 0) == 0xF1 {
            return out;
        }
        head = Some(ln);
        off += 16;
    }
    if let Some(h) = head {
        out.push(Ev { kind: u16_at(h, 0), tick: u32_at(h, 4), head: h, lines });
    }
    out
}

// ================================================================ modello

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogicTrackKind {
    Audio,
    Instrument,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicTempoChange {
    pub tick: u64,
    pub bpm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicSignature {
    pub tick: u64,
    pub beats: u32,
    pub unit: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicKey {
    pub tick: u64,
    pub root: u8,
    pub minor: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogicMarker {
    pub tick: u64,
    /// 0 = fino al marker successivo (Logic mostra ∞).
    pub length: u64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogicSection {
    pub tick: u64,
    pub length: u64,
    pub name: String,
    /// 0 personalizzata, 1 strofa, 2 ritornello, 3 bridge, 4 outro.
    pub kind: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogicNote {
    pub pitch: u8,
    pub start: u64,
    pub length: u64,
    pub velocity: u8,
    pub channel: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogicMidiRegion {
    pub name: String,
    pub start: u64,
    pub length: u64,
    pub muted: bool,
    pub looped: bool,
    pub notes: Vec<LogicNote>,
    pub ctrl: Vec<CtrlEvent>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogicAudioRegion {
    pub name: String,
    pub start: u64,
    /// Indice in `LogicProject::audio_files`.
    pub file: usize,
    pub offset: u64,
    pub frames: u64,
    pub muted: bool,
    pub looped: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LogicRegion {
    Midi(LogicMidiRegion),
    Audio(LogicAudioRegion),
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogicTrack {
    pub name: String,
    pub color: [u8; 3],
    pub kind: LogicTrackKind,
    pub volume_db: Option<f32>,
    pub pan: Option<f32>,
    pub mute: bool,
    pub solo: bool,
    pub regions: Vec<LogicRegion>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogicAudioFile {
    pub slot: u16,
    pub name: String,
    pub folder: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub frames: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LogicProject {
    pub bpm: Option<f64>,
    pub tempo_changes: Vec<LogicTempoChange>,
    pub signatures: Vec<LogicSignature>,
    pub keys: Vec<LogicKey>,
    pub markers: Vec<LogicMarker>,
    pub sections: Vec<LogicSection>,
    pub tracks: Vec<LogicTrack>,
    pub audio_files: Vec<LogicAudioFile>,
}

// ================================================================ testo

/// Testo di un record `qSxT`: UTF-8 semplice oppure RTF (quello che scrive Logic).
fn text_record(payload: &[u8]) -> String {
    let raw = cstr(payload, 98, payload.len().saturating_sub(98));
    if raw.starts_with("{\\rtf") {
        rtf_to_text(&raw)
    } else {
        raw
    }
}

/// Estrae il testo da un documento RTF minimo: comandi e gruppi di controllo ignorati.
fn rtf_to_text(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::new();
    let mut depth = 0usize;
    let mut skip_from = 0usize;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' {
            depth += 1;
            i += 1;
            continue;
        }
        if c == '}' {
            depth = depth.saturating_sub(1);
            if skip_from > 0 && depth < skip_from {
                skip_from = 0;
            }
            i += 1;
            continue;
        }
        if skip_from > 0 {
            i += 1;
            continue;
        }
        if c != '\\' {
            if c == '\n' || c == '\r' {
                out.push(' ');
            } else {
                out.push(c);
            }
            i += 1;
            continue;
        }
        i += 1;
        let Some(&n) = chars.get(i) else { break };
        match n {
            '\\' | '{' | '}' => {
                out.push(n);
                i += 1;
            }
            '\'' => {
                let hex: String = chars.iter().skip(i + 1).take(2).collect();
                if let Ok(b) = u8::from_str_radix(&hex, 16) {
                    out.push(b as char);
                }
                i += 3;
            }
            'u' => {
                i += 1;
                let mut num = String::new();
                while i < chars.len() && (chars[i] == '-' || chars[i].is_ascii_digit()) {
                    num.push(chars[i]);
                    i += 1;
                }
                if let Ok(v) = num.parse::<i32>() {
                    let cp = if v < 0 { (v + 65536) as u32 } else { v as u32 };
                    if let Some(ch) = char::from_u32(cp) {
                        out.push(ch);
                    }
                }
                if i < chars.len() && !matches!(chars[i], ' ' | '\\' | '}') {
                    i += 1;
                }
            }
            '*' => {
                skip_from = depth;
                i += 1;
            }
            _ => {
                let mut word = String::new();
                while i < chars.len() && chars[i].is_ascii_alphabetic() {
                    word.push(chars[i]);
                    i += 1;
                }
                while i < chars.len() && (chars[i] == '-' || chars[i].is_ascii_digit()) {
                    i += 1;
                }
                if i < chars.len() && chars[i] == ' ' {
                    i += 1;
                }
                if matches!(
                    word.as_str(),
                    "fonttbl"
                        | "colortbl"
                        | "expandedcolortbl"
                        | "stylesheet"
                        | "info"
                        | "pict"
                        | "header"
                        | "footer"
                        | "object"
                        | "themedata"
                        | "colorschememapping"
                        | "latentstyles"
                        | "datastore"
                ) {
                    skip_from = depth;
                }
                if word == "par" || word == "line" {
                    out.push(' ');
                }
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ================================================================ ambiente e mixer

struct EnvObject {
    name: String,
    /// Il nome è quello scritto dall'utente; se spento Logic mostra quello del channel strip.
    named: bool,
    kind: u8,
    colour: u8,
    uuid: [u8; 16],
}

fn env_objects(recs: &[Rec<'_>]) -> HashMap<u32, EnvObject> {
    let mut out = HashMap::new();
    for r in recs {
        if &r.tag != b"ivnE" {
            continue;
        }
        let p = r.payload;
        let n = u16_at(p, 158) as usize;
        if n == 0 || 160 + n + 16 > p.len() {
            continue;
        }
        let uuid: [u8; 16] = p[p.len() - 16..].try_into().unwrap_or([0; 16]);
        out.insert(
            u32_at(p, 16),
            EnvObject {
                name: utf8_at(p, 160, n),
                named: p.get(45).is_some_and(|b| b & 1 != 0),
                kind: p[154],
                colour: p[155],
                uuid,
            },
        );
    }
    out
}

#[derive(Clone)]
struct Levels {
    fader: f64,
    pan: i32,
    mute: bool,
    solo: bool,
    /// Nome del channel strip (`Inst 1`, `Audio 2`…), usato quando la traccia non è stata rinominata.
    label: String,
}

fn mixer_levels(recs: &[Rec<'_>]) -> HashMap<[u8; 16], Levels> {
    let mut best: HashMap<[u8; 16], &[u8]> = HashMap::new();
    for r in recs {
        if &r.tag != b"OCuA" || r.key != 0xFFFF || r.payload.len() < 150 {
            continue;
        }
        let p = r.payload;
        let uuid = if r.ver >= 7 && p.len() >= 48 {
            &p[p.len() - 48..p.len() - 32]
        } else {
            &p[p.len() - 16..]
        };
        let key: [u8; 16] = uuid.try_into().unwrap_or([0; 16]);
        if best.get(&key).is_none_or(|old| p.len() > old.len()) {
            best.insert(key, p);
        }
    }
    let mut out = HashMap::new();
    for (key, p) in best {
        let pos = u32_at(p, 116) as f64 / 16_777_216.0;
        let fader = if pos <= 0.0 { -60.0 } else { (40.0 * (pos / 90.0).log10()).clamp(-60.0, 6.0) };
        out.insert(
            key,
            Levels {
                fader,
                pan: (p.get(89).copied().unwrap_or(64) as i32 - 64).clamp(-64, 63),
                mute: p.get(90).is_some_and(|b| b & 1 != 0),
                solo: p.get(88).is_some_and(|b| b & 1 != 0),
                label: cstr(p, 60, 32).trim().to_string(),
            },
        );
    }
    out
}

// ================================================================ tracce e regioni

fn row_object(payload: &[u8]) -> Option<u32> {
    (payload.len() >= 12).then(|| u32_at(payload, 8))
}

fn track_runs(recs: &[Rec<'_>]) -> Vec<Vec<usize>> {
    let mut runs = Vec::new();
    let mut cur = Vec::new();
    for (i, r) in recs.iter().enumerate() {
        if &r.tag != b"karT" {
            continue;
        }
        if r.payload.is_empty() {
            if !cur.is_empty() {
                runs.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(i);
        }
    }
    if !cur.is_empty() {
        runs.push(cur);
    }
    runs
}

/// La lista dell'arrangiamento: il run i cui oggetti stanno tutti in un run più lungo
/// (quello in ordine di mixer); senza indizi, il run più lungo.
fn arrange_run(recs: &[Rec<'_>]) -> Vec<usize> {
    let runs = track_runs(recs);
    if runs.is_empty() {
        return Vec::new();
    }
    let sets: Vec<std::collections::HashSet<u32>> = runs
        .iter()
        .map(|run| run.iter().filter_map(|&i| row_object(recs[i].payload)).collect())
        .collect();
    let mut best: Option<usize> = None;
    for (i, run) in runs.iter().enumerate() {
        let inside_longer = sets
            .iter()
            .enumerate()
            .any(|(j, s)| j != i && s.len() > sets[i].len() && sets[i].is_subset(s));
        if inside_longer && best.is_none_or(|b| run.len() > runs[b].len()) {
            best = Some(i);
        }
    }
    let idx = best.unwrap_or_else(|| {
        runs.iter().enumerate().max_by_key(|(_, r)| r.len()).map(|(i, _)| i).unwrap_or(0)
    });
    runs[idx].clone()
}

/// Offset degli entry da 80 byte; un entry flessibile è seguito da blocchi marker.
fn entry_offsets(payload: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let end = payload.len().saturating_sub(TAIL);
    let mut off = 0usize;
    while off + ENTRY <= end {
        out.push(off);
        off += ENTRY;
        while off + 16 <= end && payload[off + 7] & 0x80 != 0 {
            if payload[off + 7] == 0xAA && off + ENTRY <= end {
                off += ENTRY;
            } else {
                off += 16;
            }
        }
    }
    out
}

fn audio_files(recs: &[Rec<'_>]) -> Vec<LogicAudioFile> {
    let mut out = Vec::new();
    for r in recs {
        if &r.tag != b"lFuA" {
            continue;
        }
        let p = r.payload;
        let units = u16_at(p, 8) as usize;
        let magic = 10 + units * 2;
        if units == 0 || p.get(magic..magic + 4) != Some(&b"LFUA"[..]) {
            continue;
        }
        out.push(LogicAudioFile {
            slot: r.slot,
            name: utf16_at(p, 10, units),
            folder: cstr(p, magic + 138, 256),
            sample_rate: u32_at(p, magic + 476),
            channels: u16_at(p, magic + 480),
            frames: u32_at(p, magic + 468) as u64,
        });
    }
    out
}

fn midi_region(recs: &[Rec<'_>], t: Triple, entry: &[u8]) -> Option<LogicMidiRegion> {
    let evs = events(recs[t.end].payload);
    let qesm = recs[t.start].payload;
    let n = u16_at(qesm, 16) as usize;
    let name = utf8_at(qesm, 18, n);
    let name_end = 16 + 2 + n + (n & 1);
    let offset = u32_at(qesm, name_end + 4) as i64;
    let mut length = u32_at(qesm, name_end + 60) as u64;

    let mut notes = Vec::new();
    let mut ctrl = Vec::new();
    for e in &evs {
        let status = (e.kind & 0xFF) as u8;
        let channel = (status & 0x0F) + 1;
        let rel = e.tick as i64 - BAR_ONE - offset;
        if length > 0 && rel >= length as i64 {
            continue;
        }
        match status & 0xF0 {
            0x90 => {
                let len = e.length_line().map(|l| u32_at(l, 12) as u64).unwrap_or(0).max(1);
                // Una regione divisa può iniziare in mezzo a una nota: la si taglia al bordo.
                let (start, len) = if rel < 0 {
                    let trimmed = len as i64 + rel;
                    if trimmed <= 0 {
                        continue;
                    }
                    (0u64, trimmed as u64)
                } else {
                    (rel as u64, len)
                };
                let len = if length > 0 { len.min(length - start).max(1) } else { len };
                notes.push(LogicNote {
                    pitch: e.head[12],
                    start,
                    length: len,
                    velocity: e.head[11],
                    channel,
                });
            }
            _ if rel < 0 => {}
            0xB0 => ctrl.push(CtrlEvent {
                tick: rel as u64,
                kind: CtrlKind::Control,
                num: e.head[12],
                value: e.head[11] as i32,
                channel,
            }),
            0xC0 => ctrl.push(CtrlEvent {
                tick: rel as u64,
                kind: CtrlKind::Program,
                num: 0,
                value: e.head[12] as i32,
                channel,
            }),
            0xE0 => ctrl.push(CtrlEvent {
                tick: rel as u64,
                kind: CtrlKind::PitchBend,
                num: 0,
                value: ((e.head[11] as i32) << 7 | e.head[12] as i32) - 8192,
                channel,
            }),
            0xA0 => ctrl.push(CtrlEvent {
                tick: rel as u64,
                kind: CtrlKind::PolyAftertouch,
                num: e.head[12],
                value: e.head[11] as i32,
                channel,
            }),
            0xD0 => ctrl.push(CtrlEvent {
                tick: rel as u64,
                kind: CtrlKind::Aftertouch,
                num: 0,
                value: e.head[12] as i32,
                channel,
            }),
            _ => {}
        }
    }
    if length == 0 {
        let end = notes.iter().map(|n| n.start + n.length).chain(ctrl.iter().map(|c| c.tick + 1)).max().unwrap_or(1);
        length = end.max(1);
    }
    Some(LogicMidiRegion {
        name,
        start: (u32_at(entry, 4) as i64 - REGION_BAR_ONE).max(0) as u64,
        length,
        muted: entry[12] & 1 != 0,
        looped: entry[13] & 2 != 0,
        notes,
        ctrl,
    })
}

// ================================================================ lettura

/// Legge `Alternatives/000/ProjectData` dal pacchetto di un progetto Logic.
pub fn read_project(pkg: &Path) -> Result<LogicProject, String> {
    let p = pkg.join("Alternatives").join("000").join("ProjectData");
    let data = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    parse(&data)
}

/// Trova il file audio di una regione: prima nel pacchetto, poi nel percorso salvato da Logic.
pub fn resolve_audio_path(pkg: &Path, f: &LogicAudioFile) -> Option<PathBuf> {
    let candidates = [
        pkg.join("Media").join("Audio Files").join(&f.name),
        pkg.join("Media").join(&f.name),
        pkg.join(&f.name),
    ];
    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }
    if !f.folder.is_empty() {
        let c = PathBuf::from(&f.folder).join(&f.name);
        if c.is_file() {
            return Some(c);
        }
    }
    find_in(&pkg.join("Media"), &f.name, 4)
}

fn find_in(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let rd = std::fs::read_dir(dir).ok()?;
    let mut dirs = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_file() {
            if p.file_name().map(|n| n.to_string_lossy() == name).unwrap_or(false) {
                return Some(p);
            }
        } else if p.is_dir() {
            dirs.push(p);
        }
    }
    dirs.into_iter().find_map(|d| find_in(&d, name, depth - 1))
}

/// Interpreta il contenuto di un `ProjectData`.
pub fn parse(data: &[u8]) -> Result<LogicProject, String> {
    let recs = records(data)?;
    let seqs = sequences(&recs);
    let mut out = LogicProject::default();

    // Tempo iniziale dal record della canzone (il tempo alla battuta 1).
    out.bpm = recs.iter().find(|r| &r.tag == b"gnoS").and_then(|r| {
        let v = if u32_at(r.payload, 114) > 0 { u32_at(r.payload, 114) } else { u32_at(r.payload, 110) };
        (v > 0).then(|| v as f64 / 10_000.0)
    });

    // Metro e tonalità: la prima triple con eventi 0x30/0x32.
    if let Some(t) = seqs
        .iter()
        .take(6)
        .copied()
        .find(|t| events(recs[t.end].payload).iter().any(|e| e.kind == 0x30 || e.kind == 0x32))
    {
        for e in events(recs[t.end].payload) {
            if e.kind == 0x30 {
                out.signatures.push(LogicSignature {
                    tick: sonora_tick(e.tick as i64),
                    beats: e.head[12] as u32,
                    unit: 1u32 << e.head[11].min(6),
                });
            } else if e.kind == 0x32 {
                let number = e.head[12];
                let idx = (number & 0x0F) as usize;
                let minor = number & 0x10 != 0;
                let roots = if minor { MINOR_ROOTS } else { MAJOR_ROOTS };
                if let Some(&root) = roots.get(idx) {
                    out.keys.push(LogicKey { tick: sonora_tick(e.tick as i64), root, minor });
                }
            }
        }
    }
    out.signatures.sort_by_key(|s| s.tick);
    out.keys.sort_by_key(|k| k.tick);

    // Traccia tempo: la prima triple il cui primo evento è 0x60 con un BPM plausibile.
    if let Some(t) = seqs.iter().copied().find(|t| {
        let p = recs[t.end].payload;
        p.len() >= 32 && u32_at(p, 0) == 0x60 && (50_000..=9_900_000).contains(&u32_at(p, 16))
    }) {
        for e in events(recs[t.end].payload) {
            if e.kind != 0x60 {
                continue;
            }
            let Some(d) = e.data() else { continue };
            let bpm = u32_at(d, 0) as f64 / 10_000.0;
            if bpm > 0.0 {
                out.tempo_changes.push(LogicTempoChange { tick: sonora_tick(e.tick as i64), bpm });
            }
        }
        out.tempo_changes.sort_by_key(|t| t.tick);
        out.tempo_changes.dedup_by_key(|t| t.tick);
    }

    // Testi (nomi di sezioni e marcatori).
    let mut texts: HashMap<u16, String> = HashMap::new();
    for r in &recs {
        if &r.tag == b"qSxT" {
            texts.insert(r.slot, text_record(r.payload));
        }
    }

    // Sezioni: la prima triple con eventi 0x12 che non è la traccia marker.
    let marker_seq = seqs.iter().enumerate().find_map(|(k, t)| {
        (k + 1 < seqs.len() && first_type(&recs, *t) == Some(0x11)).then(|| seqs[k + 1])
    });
    if let Some(t) = seqs
        .iter()
        .copied()
        .find(|t| first_type(&recs, *t) == Some(0x12) && marker_seq.is_none_or(|m| m.end != t.end))
    {
        for e in events(recs[t.end].payload) {
            if e.kind != 0x12 {
                continue;
            }
            let Some(d) = e.data() else { continue };
            let slot = u32_at(d, 0) as u16;
            out.sections.push(LogicSection {
                tick: sonora_tick(e.tick as i64),
                length: u32_at(d, 12) as u64,
                name: texts.get(&slot).cloned().unwrap_or_default(),
                kind: u32_at(d, 8),
            });
        }
        out.sections.sort_by_key(|s| s.tick);
    }

    // Marcatori: la triple subito dopo quella con eventi 0x11.
    if let Some(t) = marker_seq {
        for e in events(recs[t.end].payload) {
            if e.kind != 0x12 {
                continue;
            }
            let Some(d) = e.data() else { continue };
            let slot = u32_at(d, 0) as u16;
            let mut length = u32_at(d, 12) as u64;
            if length <= 1 {
                length = 0;
            }
            out.markers.push(LogicMarker {
                tick: sonora_tick(e.tick as i64),
                length,
                name: texts.get(&slot).cloned().unwrap_or_default(),
            });
        }
        out.markers.sort_by_key(|m| m.tick);
        let mut n = 0;
        for m in &mut out.markers {
            n += 1;
            if m.name.contains("##") {
                m.name = m.name.replace("##", &n.to_string());
            }
        }
    }

    // File audio.
    out.audio_files = audio_files(&recs);
    let file_by_slot: HashMap<u16, usize> =
        out.audio_files.iter().enumerate().map(|(i, f)| (f.slot, i)).collect();

    // Regioni: record `gRuA` per (slot, pezzo).
    let mut audio_regions: HashMap<(u16, u16), &[u8]> = HashMap::new();
    for r in &recs {
        if &r.tag == b"gRuA" {
            audio_regions.insert((r.slot, r.owner), r.payload);
        }
    }

    // Contenitore delle regioni: la triple che racchiude la lista dell'arrangiamento.
    let run = arrange_run(&recs);
    let song = run
        .first()
        .and_then(|&first| seqs.iter().copied().find(|t| t.start < first && first < t.end));

    // Regioni per oggetto della traccia.
    let mut regions_by_object: HashMap<u32, Vec<LogicRegion>> = HashMap::new();
    if let Some(song) = song {
        let payload = recs[song.end].payload;
        for off in entry_offsets(payload) {
            let entry = &payload[off..off + ENTRY];
            let oid = u32_at(entry, 16);
            match u16_at(entry, 0) {
                0x20 => {
                    let slot = u32_at(entry, 32) as u16;
                    let Some(t) = seqs.iter().copied().find(|t| t.slot == slot) else { continue };
                    if let Some(r) = midi_region(&recs, t, entry) {
                        regions_by_object.entry(oid).or_default().push(LogicRegion::Midi(r));
                    }
                }
                0x24 => {
                    let slot = u32_at(entry, 44) as u16;
                    let piece = u16_at(entry, 40);
                    let Some(rec) = audio_regions.get(&(slot, piece)) else { continue };
                    let Some(&file) = file_by_slot.get(&slot) else { continue };
                    let n = u16_at(rec, 74) as usize;
                    regions_by_object.entry(oid).or_default().push(LogicRegion::Audio(LogicAudioRegion {
                        name: utf8_at(rec, 76, n),
                        start: (u32_at(entry, 4) as i64 - REGION_BAR_ONE).max(0) as u64,
                        file,
                        offset: u32_at(rec, 6) as u64,
                        frames: u32_at(rec, 22) as u64,
                        muted: entry[12] & 1 != 0,
                        looped: entry[13] & 2 != 0,
                    }));
                }
                _ => {}
            }
        }
    }

    // Tracce: le righe della lista dell'arrangiamento, in ordine di visualizzazione.
    let objects = env_objects(&recs);
    let levels = mixer_levels(&recs);
    for &i in &run {
        let p = recs[i].payload;
        if p.len() < 52 {
            continue;
        }
        let Some(oid) = row_object(p) else { continue };
        let Some(obj) = objects.get(&oid) else { continue };
        if obj.kind == 0 {
            continue; // oggetto di raggruppamento (Stereo Out, Master, Sub…)
        }
        let kind = match p[51] {
            0x07 => LogicTrackKind::Audio,
            0x85 => LogicTrackKind::Instrument,
            _ => continue,
        };
        let lv = levels.get(&obj.uuid);
        let label = lv.map(|l| l.label.as_str()).unwrap_or("");
        let name = if !obj.named && !label.is_empty() { label.to_string() } else { obj.name.clone() };
        out.tracks.push(LogicTrack {
            name: if name.is_empty() { format!("Traccia {}", out.tracks.len() + 1) } else { name },
            color: TRACK_COLORS[(obj.colour as usize) % TRACK_COLORS.len()],
            kind,
            volume_db: lv.map(|l| l.fader as f32),
            pan: lv.map(|l| l.pan as f32 / 64.0),
            mute: lv.is_some_and(|l| l.mute),
            solo: lv.is_some_and(|l| l.solo),
            regions: regions_by_object.remove(&oid).unwrap_or_default(),
        });
    }
    Ok(out)
}

/// Toni delle tonalità maggiori per indice di armatura (da Cb a C#).
const MAJOR_ROOTS: [u8; 15] = [11, 6, 1, 8, 3, 10, 5, 0, 7, 2, 9, 4, 11, 6, 1];
/// Toni delle tonalità minori per indice di armatura (da Ab a A#).
const MINOR_ROOTS: [u8; 15] = [8, 3, 10, 5, 0, 7, 2, 9, 4, 11, 6, 1, 8, 3, 10];

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(tag: &[u8; 4], slot: u16, owner: u16, key: u16, ver: u16, payload: &[u8]) -> Vec<u8> {
        let mut v = vec![0u8; HEADER + payload.len()];
        v[0..4].copy_from_slice(tag);
        v[4..6].copy_from_slice(&ver.to_le_bytes());
        v[10..12].copy_from_slice(&slot.to_le_bytes());
        v[14..16].copy_from_slice(&owner.to_le_bytes());
        v[18..20].copy_from_slice(&key.to_le_bytes());
        v[28..32].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        v[HEADER..].copy_from_slice(payload);
        v
    }

    fn kar_marker() -> Vec<u8> {
        rec(b"karT", 0xFFFF, 0xFFFF, 0xFFFF, 6, &[])
    }

    fn row(object: u32, kind: u8) -> Vec<u8> {
        let mut p = vec![0u8; 58];
        p[8..12].copy_from_slice(&object.to_le_bytes());
        p[51] = kind;
        rec(b"karT", 0xFFFF, 0xFFFF, 0, 6, &p)
    }

    fn qesm(slot: u16, name: &str, offset: u32, length: u32) -> Vec<u8> {
        let mut p = vec![0u8; 305];
        p[16..18].copy_from_slice(&(name.len() as u16).to_le_bytes());
        p[18..18 + name.len()].copy_from_slice(name.as_bytes());
        let ne = 16 + 2 + name.len() + (name.len() & 1);
        p[ne + 4..ne + 8].copy_from_slice(&offset.to_le_bytes());
        p[ne + 60..ne + 64].copy_from_slice(&length.to_le_bytes());
        rec(b"qeSM", slot, 0xFFFF, 0xFFFF, 5, &p)
    }

    fn qsve(slot: u16, events: &[u8]) -> Vec<u8> {
        rec(b"qSvE", slot, 0xFFFF, 0xFFFF, 1, events)
    }

    fn line(kind: u16, tick: u32, f: impl FnOnce(&mut [u8])) -> Vec<u8> {
        let mut l = vec![0u8; 16];
        l[0..2].copy_from_slice(&kind.to_le_bytes());
        l[4..8].copy_from_slice(&tick.to_le_bytes());
        f(&mut l);
        l
    }

    fn cont(kind: u8, f: impl FnOnce(&mut [u8])) -> Vec<u8> {
        let mut l = vec![0u8; 16];
        l[7] = kind;
        f(&mut l);
        l
    }

    fn end() -> Vec<u8> {
        line(0xF1, 0x3FFF_FFFF, |_| {})
    }

    fn triple(slot: u16, name: &str, offset: u32, length: u32, events: &[u8]) -> Vec<Vec<u8>> {
        vec![qesm(slot, name, offset, length), kar_marker(), qsve(slot, events)]
    }

    fn ivne_named(object: u32, name: &str, kind: u8, colour: u8, uuid: [u8; 16], named: bool) -> Vec<u8> {
        let mut p = vec![0u8; 200];
        p[16..20].copy_from_slice(&object.to_le_bytes());
        p[45] = named as u8;
        p[154] = kind;
        p[155] = colour;
        p[158..160].copy_from_slice(&(name.len() as u16).to_le_bytes());
        p[160..160 + name.len()].copy_from_slice(name.as_bytes());
        p[184..200].copy_from_slice(&uuid);
        rec(b"ivnE", 0xFFFF, 0xFFFF, 0xFFFF, 12, &p)
    }

    fn ivne(object: u32, name: &str, kind: u8, colour: u8, uuid: [u8; 16]) -> Vec<u8> {
        ivne_named(object, name, kind, colour, uuid, true)
    }

    fn channel(uuid: [u8; 16], label: &str) -> Vec<u8> {
        let mut p = vec![0u8; 237];
        p[88] = 0;
        p[89] = 64;
        p[90] = 0;
        p[60..60 + label.len()].copy_from_slice(label.as_bytes());
        p[116..120].copy_from_slice(&(90u32 << 24).to_le_bytes());
        p[189..205].copy_from_slice(&uuid);
        rec(b"OCuA", 0xFFFF, 0xFFFF, 0xFFFF, 7, &p)
    }

    fn qsxt(slot: u16, text: &str) -> Vec<u8> {
        let mut p = vec![0u8; 98 + text.len() + 1];
        p[98..98 + text.len()].copy_from_slice(text.as_bytes());
        rec(b"qSxT", slot, 0xFFFF, 0xFFFF, 1, &p)
    }

    fn lfua(slot: u16, name: &str) -> Vec<u8> {
        let units: Vec<u16> = name.encode_utf16().collect();
        let mut p = vec![0u8; 10 + units.len() * 2 + 520];
        p[8..10].copy_from_slice(&(units.len() as u16).to_le_bytes());
        for (i, u) in units.iter().enumerate() {
            p[10 + i * 2..12 + i * 2].copy_from_slice(&u.to_le_bytes());
        }
        let magic = 10 + units.len() * 2;
        p[magic..magic + 4].copy_from_slice(b"LFUA");
        p[magic + 138..magic + 138 + 8].copy_from_slice(b"/Media/A");
        p[magic + 468..magic + 472].copy_from_slice(&44100u32.to_le_bytes());
        p[magic + 476..magic + 480].copy_from_slice(&48000u32.to_le_bytes());
        p[magic + 480..magic + 482].copy_from_slice(&1u16.to_le_bytes());
        rec(b"lFuA", slot, 0xFFFF, 0xFFFF, 1, &p)
    }

    fn grua(slot: u16, name: &str, offset: u32, frames: u32) -> Vec<u8> {
        let mut p = vec![0u8; 120];
        p[6..10].copy_from_slice(&offset.to_le_bytes());
        p[22..26].copy_from_slice(&frames.to_le_bytes());
        p[74..76].copy_from_slice(&(name.len() as u16).to_le_bytes());
        p[76..76 + name.len()].copy_from_slice(name.as_bytes());
        rec(b"gRuA", slot, 0, 0xFFFF, 1, &p)
    }

    fn entry_midi(tick: u32, object: u32, row: u16, slot: u32) -> Vec<u8> {
        let mut e = vec![0u8; 80];
        e[0..2].copy_from_slice(&0x20u16.to_le_bytes());
        e[4..8].copy_from_slice(&tick.to_le_bytes());
        e[16..20].copy_from_slice(&object.to_le_bytes());
        e[20..22].copy_from_slice(&row.to_le_bytes());
        e[32..36].copy_from_slice(&slot.to_le_bytes());
        e
    }

    fn entry_audio(tick: u32, object: u32, row: u16, piece: u16, file_slot: u32) -> Vec<u8> {
        let mut e = vec![0u8; 80];
        e[0..2].copy_from_slice(&0x24u16.to_le_bytes());
        e[4..8].copy_from_slice(&tick.to_le_bytes());
        e[16..20].copy_from_slice(&object.to_le_bytes());
        e[20..22].copy_from_slice(&row.to_le_bytes());
        e[40..42].copy_from_slice(&piece.to_le_bytes());
        e[44..48].copy_from_slice(&file_slot.to_le_bytes());
        e
    }

    fn sample_project() -> Vec<u8> {
        let uuid_inst = [0x11u8; 16];
        let uuid_audio = [0x22u8; 16];
        let mut records: Vec<Vec<u8>> = Vec::new();

        // Tempo iniziale.
        let mut g = vec![0u8; 200];
        g[114..118].copy_from_slice(&1_200_000u32.to_le_bytes());
        records.push(rec(b"gnoS", 0, 0xFFFF, 0xFFFF, 1, &g));

        // Metro 3/4 e tonalità La minore.
        let sig_events: Vec<u8> = [
            line(0x30, 0, |l| {
                l[11] = 2;
                l[12] = 3;
            }),
            cont(0x88, |_| {}),
            line(0x32, 0, |l| l[12] = 0x17),
            cont(0x88, |_| {}),
            end(),
        ]
        .concat();
        records.extend(triple(0, "", 0, 0, &sig_events));

        // Traccia tempo: 120 alla battuta 1, 140 alla battuta 2.
        let tempo_events: Vec<u8> = [
            line(0x60, 38400, |_| {}),
            cont(0x88, |d| d[0..4].copy_from_slice(&1_200_000u32.to_le_bytes())),
            line(0x60, 42240, |_| {}),
            cont(0x88, |d| d[0..4].copy_from_slice(&1_400_000u32.to_le_bytes())),
            end(),
        ]
        .concat();
        records.extend(triple(4, "", 0, 0, &tempo_events));

        // Sezione "Verse" di 2 battute.
        let section_events: Vec<u8> = [
            line(0x12, 38400, |_| {}),
            cont(0x88, |d| {
                d[0..4].copy_from_slice(&12u32.to_le_bytes());
                d[8..12].copy_from_slice(&1u32.to_le_bytes());
                d[12..16].copy_from_slice(&7680u32.to_le_bytes());
            }),
            end(),
        ]
        .concat();
        records.extend(triple(8, "", 0, 0, &section_events));

        // Traccia arrangiamento (0x11) e traccia marker.
        let arr_events: Vec<u8> = [line(0x11, 38400, |_| {}), cont(0x88, |_| {}), end()].concat();
        records.extend(triple(12, "", 0, 0, &arr_events));
        let marker_events: Vec<u8> = [
            line(0x12, 42240, |_| {}),
            cont(0x88, |d| {
                d[0..4].copy_from_slice(&14u32.to_le_bytes());
                d[12..16].copy_from_slice(&1u32.to_le_bytes());
            }),
            end(),
        ]
        .concat();
        records.extend(triple(16, "", 0, 0, &marker_events));

        // Regione MIDI con una nota.
        let note_events: Vec<u8> = [
            line(0x90, 38400, |l| {
                l[11] = 100;
                l[12] = 60;
            }),
            cont(0x89, |d| d[12..16].copy_from_slice(&960u32.to_le_bytes())),
            end(),
        ]
        .concat();
        records.extend(triple(52, "Battuta", 0, 3840, &note_events));

        // Regione divisa: inizia a metà di una nota (offset 960), che va tagliata al bordo.
        let split_events: Vec<u8> = [
            line(0x90, 38400, |l| {
                l[11] = 90;
                l[12] = 64;
            }),
            cont(0x89, |d| d[12..16].copy_from_slice(&1920u32.to_le_bytes())),
            line(0x90, 40320, |l| {
                l[11] = 80;
                l[12] = 67;
            }),
            cont(0x89, |d| d[12..16].copy_from_slice(&480u32.to_le_bytes())),
            end(),
        ]
        .concat();
        records.extend(triple(56, "Divisa", 960, 2880, &split_events));

        // Oggetti dell'ambiente e canali del mixer.
        // Nome dell'oggetto mai rinominato: la traccia mostra quello del channel strip.
        records.push(ivne_named(104, "Untitled", 128, 9, uuid_inst, false));
        records.push(ivne(88, "Audio 1", 128, 16, uuid_audio));
        records.push(ivne(80, "Stereo Out", 0, 24, [0x33u8; 16]));
        records.push(channel(uuid_inst, "Inst 1"));

        // File audio e regione audio.
        records.push(lfua(8, "tone.wav"));
        records.push(grua(8, "tone", 100, 44100));

        // Testi di sezione e marker.
        records.push(qsxt(12, "Verse"));
        records.push(qsxt(14, "Marker ##"));

        // Contenitore delle regioni: la lista dell'arrangiamento sta fra qeSM e qSvE.
        records.push(qesm(44, "", 0, 0));
        records.push(kar_marker());
        records.push(row(104, 0x85));
        records.push(row(88, 0x07));
        records.push(kar_marker());
        records.push(row(104, 0x85));
        records.push(row(88, 0x07));
        records.push(row(80, 0x07));
        let mut entries = entry_midi(34560, 104, 1, 52);
        entries.extend(entry_midi(39360, 104, 1, 56));
        entries.extend(entry_audio(35520, 88, 2, 0, 8));
        entries.extend(vec![0u8; TAIL]);
        records.push(qsve(44, &entries));

        let body: Vec<u8> = records.concat();
        let mut out = vec![0u8; 24];
        out[0..4].copy_from_slice(&MAGIC);
        out[4..6].copy_from_slice(&2513u16.to_le_bytes());
        out[16..20].copy_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn legge_arrangiamento_completo() {
        let p = parse(&sample_project()).unwrap();
        assert_eq!(p.bpm, Some(120.0));
        assert_eq!(p.signatures, vec![LogicSignature { tick: 0, beats: 3, unit: 4 }]);
        assert_eq!(p.keys, vec![LogicKey { tick: 0, root: 9, minor: true }]);
        assert_eq!(
            p.tempo_changes,
            vec![LogicTempoChange { tick: 0, bpm: 120.0 }, LogicTempoChange { tick: 3840, bpm: 140.0 }]
        );
        assert_eq!(p.sections.len(), 1);
        assert_eq!(p.sections[0].name, "Verse");
        assert_eq!(p.sections[0].tick, 0);
        assert_eq!(p.sections[0].length, 7680);
        assert_eq!(p.sections[0].kind, 1);
        assert_eq!(p.markers.len(), 1);
        assert_eq!(p.markers[0].name, "Marker 1");
        assert_eq!(p.markers[0].tick, 3840);
        assert_eq!(p.markers[0].length, 0);

        assert_eq!(p.tracks.len(), 2);
        let inst = &p.tracks[0];
        assert_eq!(inst.name, "Inst 1");
        assert_eq!(inst.kind, LogicTrackKind::Instrument);
        assert!((inst.volume_db.unwrap() - 0.0).abs() < 0.01);
        assert_eq!(inst.pan, Some(0.0));
        assert_eq!(inst.regions.len(), 2);
        let LogicRegion::Midi(m) = &inst.regions[0] else { panic!("regione MIDI attesa") };
        assert_eq!(m.name, "Battuta");
        assert_eq!(m.start, 0);
        assert_eq!(m.length, 3840);
        assert_eq!(m.notes.len(), 1);
        assert_eq!(m.notes[0].pitch, 60);
        assert_eq!(m.notes[0].start, 0);
        assert_eq!(m.notes[0].length, 960);
        assert_eq!(m.notes[0].velocity, 100);
        assert_eq!(m.notes[0].channel, 1);

        let LogicRegion::Midi(split) = &inst.regions[1] else { panic!("regione MIDI attesa") };
        assert_eq!(split.name, "Divisa");
        assert_eq!(split.start, 4800);
        assert_eq!(split.length, 2880);
        assert_eq!(split.notes.len(), 2);
        assert_eq!(split.notes[0].pitch, 64);
        assert_eq!(split.notes[0].start, 0);
        assert_eq!(split.notes[0].length, 960);
        assert_eq!(split.notes[1].start, 960);
        assert_eq!(split.notes[1].length, 480);

        let audio = &p.tracks[1];
        assert_eq!(audio.name, "Audio 1");
        assert_eq!(audio.kind, LogicTrackKind::Audio);
        let LogicRegion::Audio(a) = &audio.regions[0] else { panic!("regione audio attesa") };
        assert_eq!(a.name, "tone");
        assert_eq!(a.start, 960);
        assert_eq!(a.offset, 100);
        assert_eq!(a.frames, 44100);
        assert_eq!(p.audio_files[a.file].name, "tone.wav");
        assert_eq!(p.audio_files[a.file].sample_rate, 48000);
    }

    #[test]
    fn testo_rtf_diventa_il_nome() {
        let rtf = "{\\rtf1\\ansi\\ansicpg1252\\cocoartf2870\n{\\fonttbl\\f0\\fnil HelveticaNeue;}\n{\\colortbl;\\red255\\green255\\blue255;}\n{\\*\\expandedcolortbl;;\\cssrgb\\c100000\\c100000\\c100000\\c67000;}\n\\pard\\tx560\\pardirnatural\n\\f0\\fs24 \\cf2 Chorus}";
        assert_eq!(rtf_to_text(rtf), "Chorus");
    }

    #[test]
    fn dati_non_validi_danno_errore() {
        assert!(parse(&[0u8; 8]).is_err());
        let mut bad = sample_project();
        bad[0] = 0;
        assert!(parse(&bad).is_err());
    }

}
