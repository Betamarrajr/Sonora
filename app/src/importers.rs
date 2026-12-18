//! Importazione di altri formati, come File > Importa di Logic Pro:
//! - Final Cut Pro XML (FCPXML e il vecchio XML di Final Cut Pro 7): tracce audio, posizioni,
//!   volume e pan;
//! - AAF: tracce audio con posizioni, riferimenti ai file (esterni o incorporati) e volume;
//! - progetti di Logic Pro (.logicx): lettura di base di tempo, metro, tonalità e frequenza dal
//!   pacchetto e dei file audio della cartella Media (posizione dal riferimento temporale BWF);
//! - file MIDI, file audio (anche più file come tracce, per "Esporta tutte le tracce come file audio").
//!
//! Il formato interno degli arrangiamenti di Logic (ProjectData) non è documentato: per tutto il
//! resto si passa dalle esportazioni ufficiali di Logic.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText};
use engine::lang::tx;
use engine::{AudioClip, InstrumentKind, Region};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Clip di una timeline importata (secondi).
#[derive(Clone, Debug, PartialEq)]
pub struct ImpClip {
    pub path: PathBuf,
    pub start: f64,
    pub src_offset: f64,
    pub dur: f64,
    pub gain_db: f32,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImpTrack {
    pub name: String,
    pub clips: Vec<ImpClip>,
    /// Volume costante (dB) e pan (-1..1) della traccia.
    pub volume_db: Option<f32>,
    pub pan: Option<f32>,
    /// Punti di automazione del volume (secondi, dB).
    pub volume_auto: Vec<(f64, f32)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImpTimeline {
    pub name: String,
    pub tracks: Vec<ImpTrack>,
    pub sample_rate: Option<u32>,
}

// ================================================================ tempi

/// Tempo FCPXML: "1001/30000s", "10s", "0s".
fn fcp_time(s: &str) -> f64 {
    let s = s.trim().trim_end_matches('s');
    match s.split_once('/') {
        Some((a, b)) => a.parse::<f64>().unwrap_or(0.0) / b.parse::<f64>().unwrap_or(1.0).max(1e-9),
        None => s.parse().unwrap_or(0.0),
    }
}

fn url_to_path(url: &str, base: &Path) -> PathBuf {
    let u = url.trim();
    let raw = u.strip_prefix("file://localhost").or_else(|| u.strip_prefix("file://")).unwrap_or(u);
    let mut s = percent_decode(raw);
    // "file:///C:/..." → "C:/..."
    if s.len() > 3 && s.starts_with('/') && s.as_bytes()[2] == b':' {
        s.remove(0);
    }
    let p = PathBuf::from(&s);
    if p.exists() {
        return p;
    }
    // Progetto spostato da un Mac: si cerca il file accanto all'XML o nelle sottocartelle.
    let name = p.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    find_file(base, &name, 3).unwrap_or(p)
}

fn find_file(dir: &Path, name: &std::ffi::OsStr, depth: usize) -> Option<PathBuf> {
    let direct = dir.join(name);
    if direct.exists() {
        return Some(direct);
    }
    if depth == 0 {
        return None;
    }
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name, depth - 1) {
                return Some(f);
            }
        }
    }
    None
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn db_attr(s: &str) -> f32 {
    s.trim().trim_end_matches("dB").trim().parse().unwrap_or(0.0)
}

// ================================================================ Final Cut Pro XML

/// Legge un file Final Cut Pro XML (FCPXML 1.x o XML di Final Cut Pro 7).
pub fn parse_fcpxml(text: &str, base: &Path) -> Result<ImpTimeline, String> {
    let doc = roxmltree::Document::parse_with_options(text, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    match root.tag_name().name() {
        "fcpxml" => parse_fcpx(&doc, base),
        "xmeml" => parse_xmeml(&doc, base),
        other => Err(engine::tf!("XML non riconosciuto ({other})", "Unrecognized XML ({other})")),
    }
}

fn parse_fcpx(doc: &roxmltree::Document, base: &Path) -> Result<ImpTimeline, String> {
    // Risorse: asset id → (file, inizio del media, frequenza).
    let mut assets: HashMap<String, (PathBuf, f64, Option<u32>, String)> = HashMap::new();
    for a in doc.descendants().filter(|n| n.has_tag_name("asset")) {
        let id = a.attribute("id").unwrap_or_default().to_string();
        let src = a.attribute("src").map(str::to_string).or_else(|| a.children().find(|c| c.has_tag_name("media-rep")).and_then(|m| m.attribute("src").map(str::to_string)));
        let Some(src) = src else { continue };
        let start = a.attribute("start").map(fcp_time).unwrap_or(0.0);
        let rate = a.attribute("audioRate").and_then(|r| r.trim_end_matches('k').parse::<f64>().ok()).map(|r| if r < 1000.0 { (r * 1000.0) as u32 } else { r as u32 });
        assets.insert(id, (url_to_path(&src, base), start, rate, a.attribute("name").unwrap_or_default().to_string()));
    }
    let seq = doc.descendants().find(|n| n.has_tag_name("sequence")).ok_or_else(|| tx("Nessuna sequenza nel file", "No sequence in the file").to_string())?;
    let project_name = doc.descendants().find(|n| n.has_tag_name("project")).and_then(|p| p.attribute("name")).unwrap_or("FCPXML").to_string();
    let spine = seq.children().find(|n| n.has_tag_name("spine")).ok_or_else(|| tx("Sequenza vuota", "Empty sequence").to_string())?;
    let mut tracks: Vec<(String, ImpTrack)> = Vec::new();
    let mut sr = None;
    // Elementi della spina e delle corsie collegate: tempo della timeline = offset del genitore +
    // (offset del figlio - start del genitore).
    fn walk(node: roxmltree::Node, parent_tl: f64, parent_start: f64, lane: i32, assets: &HashMap<String, (PathBuf, f64, Option<u32>, String)>, tracks: &mut Vec<(String, ImpTrack)>, sr: &mut Option<u32>) {
        let mut cursor = parent_tl;
        for c in node.children().filter(|c| c.is_element()) {
            let name = c.tag_name().name();
            if !matches!(name, "asset-clip" | "clip" | "audio" | "gap" | "ref-clip" | "sync-clip" | "spine") {
                continue;
            }
            let dur = c.attribute("duration").map(fcp_time).unwrap_or(0.0);
            let start = c.attribute("start").map(fcp_time).unwrap_or(0.0);
            let in_spine = c.attribute("lane").is_none();
            let tl = match c.attribute("offset") {
                Some(o) if !in_spine || node.has_tag_name("spine") => parent_tl + fcp_time(o) - parent_start,
                _ => cursor,
            };
            let lane_here = c.attribute("lane").and_then(|l| l.parse::<i32>().ok()).unwrap_or(lane);
            if let Some(r) = c.attribute("ref").filter(|_| matches!(name, "asset-clip" | "audio")) {
                if let Some((path, astart, rate, aname)) = assets.get(r) {
                    if sr.is_none() {
                        *sr = *rate;
                    }
                    let role = c.attribute("audioRole").or(c.attribute("role")).unwrap_or("");
                    let key = if role.is_empty() { format!("lane{lane_here}") } else { role.to_string() };
                    let gain = c.children().find(|x| x.has_tag_name("adjust-volume")).and_then(|v| v.attribute("amount")).map(db_attr).unwrap_or(0.0);
                    let pan = c.children().find(|x| x.has_tag_name("adjust-panner")).and_then(|v| v.attribute("amount")).and_then(|a| a.parse::<f32>().ok()).map(|a| (a / 100.0).clamp(-1.0, 1.0));
                    let clip = ImpClip { path: path.clone(), start: tl, src_offset: (start - astart).max(0.0), dur, gain_db: gain, name: c.attribute("name").map(str::to_string).unwrap_or_else(|| aname.clone()) };
                    let tn = if role.is_empty() { aname.clone() } else { role.split('.').next_back().unwrap_or(role).to_string() };
                    match tracks.iter_mut().find(|(k, _)| *k == key) {
                        Some((_, t)) => t.clips.push(clip),
                        None => tracks.push((key, ImpTrack { name: tn, clips: vec![clip], pan, ..Default::default() })),
                    }
                    // Automazione del volume (keyframe).
                    if let Some(p) = c.descendants().find(|x| x.has_tag_name("param") && x.attribute("name") == Some("amount") && x.parent().is_some_and(|pp| pp.has_tag_name("adjust-volume"))) {
                        if let Some((_, t)) = tracks.iter_mut().last() {
                            for k in p.children().filter(|k| k.has_tag_name("keyframe")) {
                                let kt = k.attribute("time").map(fcp_time).unwrap_or(0.0);
                                t.volume_auto.push((tl + kt - start, k.attribute("value").map(db_attr).unwrap_or(0.0)));
                            }
                        }
                    }
                }
            }
            // Elementi annidati (corsie collegate, compound clip).
            walk(c, tl, start, lane_here, assets, tracks, sr);
            if in_spine {
                cursor = tl + dur;
            }
        }
    }
    walk(spine, 0.0, 0.0, 0, &assets, &mut tracks, &mut sr);
    Ok(ImpTimeline { name: project_name, tracks: tracks.into_iter().map(|(_, t)| t).collect(), sample_rate: sr })
}

fn parse_xmeml(doc: &roxmltree::Document, base: &Path) -> Result<ImpTimeline, String> {
    let seq = doc.descendants().find(|n| n.has_tag_name("sequence")).ok_or_else(|| tx("Nessuna sequenza nel file", "No sequence in the file").to_string())?;
    let text = |n: roxmltree::Node, tag: &str| -> Option<String> { n.children().find(|c| c.has_tag_name(tag)).and_then(|c| c.text()).map(|s| s.trim().to_string()) };
    let tb = seq.descendants().find(|n| n.has_tag_name("timebase")).and_then(|n| n.text()).and_then(|t| t.trim().parse::<f64>().ok()).unwrap_or(25.0);
    let mut files: HashMap<String, PathBuf> = HashMap::new();
    for f in doc.descendants().filter(|n| n.has_tag_name("file")) {
        if let (Some(id), Some(url)) = (f.attribute("id"), text(f, "pathurl")) {
            files.insert(id.to_string(), url_to_path(&url, base));
        }
    }
    let mut tracks = Vec::new();
    let audio = seq.descendants().find(|n| n.has_tag_name("audio"));
    for (k, t) in audio.into_iter().flat_map(|a| a.children().filter(|c| c.has_tag_name("track"))).enumerate() {
        let mut it = ImpTrack { name: engine::tf!("Traccia {}", "Track {}", k + 1), ..Default::default() };
        for ci in t.children().filter(|c| c.has_tag_name("clipitem")) {
            let num = |tag: &str| text(ci, tag).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            let (start, end, inp, out) = (num("start"), num("end"), num("in"), num("out"));
            let Some(file) = ci.children().find(|c| c.has_tag_name("file")).and_then(|f| f.attribute("id")) else { continue };
            let Some(path) = files.get(file) else { continue };
            let dur = if end > start { end - start } else { out - inp };
            it.clips.push(ImpClip { path: path.clone(), start: start / tb, src_offset: inp / tb, dur: dur / tb, gain_db: 0.0, name: text(ci, "name").unwrap_or_default() });
        }
        if !it.clips.is_empty() {
            tracks.push(it);
        }
    }
    Ok(ImpTimeline { name: text(seq, "name").unwrap_or_else(|| "XML".into()), tracks, sample_rate: None })
}

// ================================================================ AAF

/// Un oggetto AAF: proprietà (pid → valore grezzo) e figli per riferimento forte.
#[derive(Debug, Default, Clone)]
struct AafObj {
    props: HashMap<u16, Vec<u8>>,
    /// Riferimenti forti singoli (pid → oggetto) e insiemi/vettori (pid → oggetti).
    one: HashMap<u16, Box<AafObj>>,
    many: HashMap<u16, Vec<AafObj>>,
    /// Flussi dati (pid → percorso dello stream).
    streams: HashMap<u16, String>,
}

impl AafObj {
    fn i64(&self, pid: u16) -> Option<i64> {
        self.props.get(&pid).filter(|v| v.len() >= 8).map(|v| i64::from_le_bytes(v[..8].try_into().unwrap()))
    }
    fn u32(&self, pid: u16) -> Option<u32> {
        self.props.get(&pid).filter(|v| v.len() >= 4).map(|v| u32::from_le_bytes(v[..4].try_into().unwrap()))
    }
    fn rational(&self, pid: u16) -> Option<f64> {
        let v = self.props.get(&pid).filter(|v| v.len() >= 8)?;
        let n = i32::from_le_bytes(v[..4].try_into().unwrap()) as f64;
        let d = i32::from_le_bytes(v[4..8].try_into().unwrap()) as f64;
        (d != 0.0).then_some(n / d)
    }
    fn string(&self, pid: u16) -> Option<String> {
        self.props.get(&pid).map(|v| utf16(v))
    }
    fn bytes(&self, pid: u16) -> Option<&[u8]> {
        self.props.get(&pid).map(|v| v.as_slice())
    }
}

fn utf16(v: &[u8]) -> String {
    let u: Vec<u16> = v.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    String::from_utf16_lossy(&u)
}

/// Legge ricorsivamente l'oggetto memorizzato nello storage `path`.
fn aaf_read_obj<F: std::io::Read + std::io::Seek>(cf: &mut cfb::CompoundFile<F>, path: &str, depth: usize) -> Option<AafObj> {
    use std::io::Read;
    if depth > 40 {
        return None;
    }
    let mut data = Vec::new();
    cf.open_stream(format!("{path}/properties")).ok()?.read_to_end(&mut data).ok()?;
    if data.len() < 4 {
        return None;
    }
    let count = u16::from_le_bytes([data[2], data[3]]) as usize;
    let mut entries = Vec::with_capacity(count);
    let mut i = 4;
    for _ in 0..count {
        if i + 6 > data.len() {
            return None;
        }
        let pid = u16::from_le_bytes([data[i], data[i + 1]]);
        let form = u16::from_le_bytes([data[i + 2], data[i + 3]]);
        let len = u16::from_le_bytes([data[i + 4], data[i + 5]]) as usize;
        entries.push((pid, form, len));
        i += 6;
    }
    let mut obj = AafObj::default();
    for (pid, form, len) in entries {
        let v = data.get(i..i + len)?.to_vec();
        i += len;
        let name = || utf16(&v);
        match form {
            // Riferimento forte singolo: il valore è il nome dello storage figlio.
            0x22 => {
                if let Some(child) = aaf_read_obj(cf, &format!("{path}/{}", name()), depth + 1) {
                    obj.one.insert(pid, Box::new(child));
                }
            }
            // Vettore e insieme di riferimenti forti: indice "<nome> index" e figli "<nome>{chiave}".
            0x32 | 0x3a => {
                let coll = name();
                let mut idx = Vec::new();
                if let Ok(mut s) = cf.open_stream(format!("{path}/{coll} index")) {
                    let _ = s.read_to_end(&mut idx);
                }
                if idx.len() < 12 {
                    continue;
                }
                let n = u32::from_le_bytes(idx[0..4].try_into().unwrap()) as usize;
                let (mut j, step) = if form == 0x3a {
                    let key_size = *idx.get(14).unwrap_or(&0) as usize;
                    (15, 8 + key_size)
                } else {
                    (12, 4)
                };
                let mut kids = Vec::new();
                for _ in 0..n {
                    let Some(k) = idx.get(j..j + 4) else { break };
                    let key = u32::from_le_bytes(k.try_into().unwrap());
                    if let Some(child) = aaf_read_obj(cf, &format!("{path}/{coll}{{{key:x}}}"), depth + 1) {
                        kids.push(child);
                    }
                    j += step;
                }
                obj.many.insert(pid, kids);
            }
            // Flusso di dati (essenza incorporata): nome dello stream.
            0x42 => {
                let s = if v.first().is_some_and(|b| *b == 0x4c || *b == 0x42) && v.len() % 2 == 1 { utf16(&v[1..]) } else { name() };
                obj.streams.insert(pid, format!("{path}/{s}"));
            }
            _ => {
                obj.props.insert(pid, v);
            }
        }
    }
    Some(obj)
}

// PID delle proprietà AAF usate.
const PID_HEADER: u16 = 0x0002;
const PID_CONTENT: u16 = 0x3B03;
const PID_MOBS: u16 = 0x1901;
const PID_ESSENCE_DATA: u16 = 0x1902;
const PID_MOB_ID: u16 = 0x4401;
const PID_MOB_NAME: u16 = 0x4402;
const PID_SLOTS: u16 = 0x4403;
const PID_ESSENCE_DESC: u16 = 0x4701;
const PID_SLOT_ID: u16 = 0x4801;
const PID_SLOT_NAME: u16 = 0x4802;
const PID_SEGMENT: u16 = 0x4803;
const PID_EDIT_RATE: u16 = 0x4B01;
const PID_LENGTH: u16 = 0x0202;
const PID_COMPONENTS: u16 = 0x1001;
const PID_SOURCE_ID: u16 = 0x1101;
const PID_SOURCE_SLOT: u16 = 0x1102;
const PID_START_TIME: u16 = 0x1201;
const PID_LOCATOR: u16 = 0x2F01;
const PID_URL: u16 = 0x4001;
const PID_SAMPLE_RATE: u16 = 0x3001;
const PID_AUDIO_RATE: u16 = 0x3D03;
const PID_ED_MOB_ID: u16 = 0x2701;
const PID_ED_DATA: u16 = 0x2702;
const PID_INPUT_SEGMENTS: u16 = 0x0B02;
const PID_PARAMETERS: u16 = 0x0B03;
const PID_CONST_VALUE: u16 = 0x4D01;

/// Legge un file AAF: le tracce della composizione con le clip audio.
pub fn parse_aaf(path: &Path) -> Result<ImpTimeline, String> {
    let mut cf = cfb::open(path).map_err(|e| e.to_string())?;
    let root = aaf_read_obj(&mut cf, "", 0).ok_or_else(|| tx("File AAF non leggibile", "Unreadable AAF file").to_string())?;
    let header = root.one.get(&PID_HEADER).ok_or_else(|| tx("AAF senza intestazione", "AAF without header").to_string())?;
    let content = header.one.get(&PID_CONTENT).ok_or_else(|| tx("AAF senza contenuto", "AAF without content").to_string())?;
    let mobs = content.many.get(&PID_MOBS).cloned().unwrap_or_default();
    let essence: Vec<AafObj> = content.many.get(&PID_ESSENCE_DATA).cloned().unwrap_or_default();
    let by_id: HashMap<Vec<u8>, &AafObj> = mobs.iter().filter_map(|m| Some((m.bytes(PID_MOB_ID)?.to_vec(), m))).collect();
    // Mob referenziati da altri: la composizione è quella che nessuno referenzia.
    let mut referenced = std::collections::HashSet::new();
    fn refs(o: &AafObj, out: &mut std::collections::HashSet<Vec<u8>>) {
        if let Some(id) = o.bytes(PID_SOURCE_ID) {
            out.insert(id.to_vec());
        }
        for c in o.one.values() {
            refs(c, out);
        }
        for v in o.many.values() {
            for c in v {
                refs(c, out);
            }
        }
    }
    for m in &mobs {
        refs(m, &mut referenced);
    }
    let comp = mobs
        .iter()
        .filter(|m| m.bytes(PID_MOB_ID).is_some_and(|id| !referenced.contains(id)) && m.one.get(&PID_ESSENCE_DESC).is_none())
        .max_by_key(|m| m.many.get(&PID_SLOTS).map(|s| s.len()).unwrap_or(0))
        .ok_or_else(|| tx("AAF senza composizione", "AAF without composition").to_string())?;
    let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let tmp = std::env::temp_dir().join("sonora_aaf");
    let mut timeline = ImpTimeline { name: comp.string(PID_MOB_NAME).unwrap_or_else(|| "AAF".into()), ..Default::default() };
    // Risolve una SourceClip fino al file: (percorso, inizio nel file in secondi).
    let mut extracted: HashMap<Vec<u8>, PathBuf> = HashMap::new();
    let mut resolve = |cf: &mut cfb::CompoundFile<std::fs::File>, id: &[u8], slot: u32, start_s: f64, depth: usize| -> Option<(PathBuf, f64)> {
        let mut id = id.to_vec();
        let mut slot = slot;
        let mut off = start_s;
        for _ in 0..depth.max(8) {
            let m = by_id.get(&id)?;
            if let Some(desc) = m.one.get(&PID_ESSENCE_DESC) {
                // Mob sorgente: file esterno (Locator) o essenza incorporata.
                if let Some(url) = desc.many.get(&PID_LOCATOR).and_then(|l| l.iter().find_map(|x| x.string(PID_URL))) {
                    return Some((url_to_path(&url, &base), off));
                }
                if let Some(p) = extracted.get(&id) {
                    return Some((p.clone(), off));
                }
                let ed = essence.iter().find(|e| e.bytes(PID_ED_MOB_ID) == Some(id.as_slice()))?;
                let stream = ed.streams.get(&PID_ED_DATA)?;
                let mut bytes = Vec::new();
                use std::io::Read;
                cf.open_stream(stream).ok()?.read_to_end(&mut bytes).ok()?;
                let ext = if bytes.starts_with(b"FORM") { "aif" } else { "wav" };
                let _ = std::fs::create_dir_all(&tmp);
                let p = tmp.join(format!("{}.{ext}", id.iter().map(|b| format!("{b:02x}")).collect::<String>().get(..16).unwrap_or("essence")));
                std::fs::write(&p, &bytes).ok()?;
                extracted.insert(id.clone(), p.clone());
                return Some((p, off));
            }
            // Mob master: si segue la clip della traccia indicata.
            let slots = m.many.get(&PID_SLOTS)?;
            let s = slots.iter().find(|s| s.u32(PID_SLOT_ID) == Some(slot)).or_else(|| slots.first())?;
            let rate = s.rational(PID_EDIT_RATE).unwrap_or(1.0);
            let mut seg = s.one.get(&PID_SEGMENT)?.as_ref().clone();
            if let Some(c) = seg.many.get(&PID_COMPONENTS).and_then(|c| c.iter().find(|x| x.bytes(PID_SOURCE_ID).is_some()).cloned()) {
                seg = c;
            }
            let next = seg.bytes(PID_SOURCE_ID)?.to_vec();
            if next.iter().all(|b| *b == 0) {
                return None;
            }
            off += seg.i64(PID_START_TIME).unwrap_or(0) as f64 / rate;
            slot = seg.u32(PID_SOURCE_SLOT).unwrap_or(1);
            id = next;
        }
        None
    };
    for (k, s) in comp.many.get(&PID_SLOTS).cloned().unwrap_or_default().iter().enumerate() {
        let rate = s.rational(PID_EDIT_RATE).unwrap_or(48000.0);
        let Some(seg) = s.one.get(&PID_SEGMENT) else { continue };
        let comps: Vec<AafObj> = match seg.many.get(&PID_COMPONENTS) {
            Some(c) => c.clone(),
            None => vec![seg.as_ref().clone()],
        };
        let mut t = ImpTrack { name: s.string(PID_SLOT_NAME).filter(|n| !n.is_empty()).unwrap_or_else(|| engine::tf!("Traccia {}", "Track {}", k + 1)), ..Default::default() };
        let mut pos = 0i64;
        for c in comps {
            let len = c.i64(PID_LENGTH).unwrap_or(0);
            // Gruppo di operazioni (es. guadagno): si guarda dentro.
            let (clip, gain) = if let Some(inp) = c.many.get(&PID_INPUT_SEGMENTS).and_then(|v| v.first()) {
                let g = c.many.get(&PID_PARAMETERS).and_then(|ps| ps.iter().find_map(|p| p.props.get(&PID_CONST_VALUE).filter(|v| v.len() >= 8).map(|v| {
                    // Valore indiretto: ordine dei byte + identificatore del tipo (17 byte) e poi il razionale.
                    let v = if v.len() >= 25 { &v[17..] } else { &v[..] };
                    let n = i32::from_le_bytes(v[..4].try_into().unwrap()) as f64;
                    let d = i32::from_le_bytes(v[4..8].try_into().unwrap()) as f64;
                    if d != 0.0 { (20.0 * (n / d).max(1e-6).log10()) as f32 } else { 0.0 }
                })));
                (inp.clone(), g.unwrap_or(0.0))
            } else {
                (c.clone(), 0.0)
            };
            if let Some(src) = clip.bytes(PID_SOURCE_ID).filter(|b| !b.iter().all(|x| *x == 0)) {
                let st = clip.i64(PID_START_TIME).unwrap_or(0) as f64 / rate;
                let slot = clip.u32(PID_SOURCE_SLOT).unwrap_or(1);
                if let Some((p, off)) = resolve(&mut cf, src, slot, st, 8) {
                    let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    t.clips.push(ImpClip { path: p, start: pos as f64 / rate, src_offset: off, dur: len as f64 / rate, gain_db: gain, name });
                }
            }
            pos += len;
        }
        if !t.clips.is_empty() {
            timeline.tracks.push(t);
        }
        let _ = (PID_SAMPLE_RATE, PID_AUDIO_RATE);
    }
    Ok(timeline)
}

// ================================================================ progetti Logic (.logicx)

/// Dati di base letti dal pacchetto di un progetto Logic.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LogicInfo {
    pub name: String,
    pub bpm: Option<f64>,
    pub sig: Option<(u32, u32)>,
    pub key: Option<(u8, bool)>,
    pub sample_rate: Option<u32>,
    pub tracks: Option<u32>,
    pub audio_files: Vec<PathBuf>,
    /// Arrangiamento completo letto da `ProjectData` (tracce, regioni, note, marcatori, sezioni).
    pub project: Option<crate::logicproj::LogicProject>,
}

fn key_root(s: &str) -> Option<u8> {
    let s = s.trim();
    let base = match s.chars().next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let acc = if s.contains('#') || s.contains('♯') { 1 } else if s.len() > 1 && (s[1..].starts_with('b') || s.contains('♭')) { -1 } else { 0 };
    Some(((base + acc + 12) % 12) as u8)
}

/// Colore di una sezione di arrangiamento in base al tipo di Logic (0…4).
fn section_color(kind: u32) -> [u8; 3] {
    match kind {
        1 => [92, 201, 120],
        2 => [74, 158, 255],
        3 => [176, 120, 230],
        4 => [240, 176, 64],
        _ => [120, 128, 140],
    }
}

/// Legge MetaData.plist (e i file audio) di un pacchetto .logicx.
pub fn read_logicx(pkg: &Path) -> Result<LogicInfo, String> {
    let alt = pkg.join("Alternatives").join("000");
    let meta = [alt.join("MetaData.plist"), pkg.join("Resources").join("MetaData.plist")].into_iter().find(|p| p.exists()).ok_or_else(|| tx("MetaData.plist non trovato: non è un progetto Logic Pro", "MetaData.plist not found: not a Logic Pro project").to_string())?;
    let v = plist::Value::from_file(&meta).map_err(|e| e.to_string())?;
    let d = v.as_dictionary().ok_or_else(|| tx("MetaData.plist non valido", "Invalid MetaData.plist").to_string())?;
    let num = |k: &str| -> Option<f64> { d.get(k).and_then(|x| x.as_real().or_else(|| x.as_signed_integer().map(|i| i as f64)).or_else(|| x.as_string().and_then(|s| s.parse().ok()))) };
    let mut info = LogicInfo { name: pkg.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), ..Default::default() };
    info.bpm = num("BeatsPerMinute");
    info.sample_rate = num("SampleRate").map(|x| x as u32);
    info.tracks = num("NumberOfTracks").map(|x| x as u32);
    if let (Some(n), Some(dn)) = (num("SongSignatureNumerator"), num("SongSignatureDenominator")) {
        info.sig = Some((n as u32, dn as u32));
    }
    if let Some(k) = d.get("SongKey").and_then(|x| x.as_string()).and_then(key_root) {
        let minor = d.get("SongGenderKey").and_then(|x| x.as_string()).is_some_and(|g| g.to_lowercase().starts_with("min"));
        info.key = Some((k, minor));
    }
    // File audio: quelli elencati nel plist e quelli della cartella Media/Audio Files.
    let mut files: Vec<PathBuf> = Vec::new();
    if let Some(arr) = d.get("AudioFiles").and_then(|x| x.as_array()) {
        for f in arr.iter().filter_map(|x| x.as_string()) {
            let p = [pkg.join("Media").join(f), pkg.join(f), alt.join(f)].into_iter().find(|p| p.exists());
            if let Some(p) = p {
                files.push(p);
            }
        }
    }
    for dir in [pkg.join("Media").join("Audio Files"), pkg.join("Audio Files")] {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| crate::audiopool::is_audio_path(p)).collect();
            v.sort();
            for p in v {
                if !files.contains(&p) {
                    files.push(p);
                }
            }
        }
    }
    info.audio_files = files;
    // L'arrangiamento vero e proprio è in Alternatives/000/ProjectData; se manca o è di un
    // formato non riconosciuto restano i soli dati di MetaData.plist.
    info.project = crate::logicproj::read_project(pkg).ok();
    Ok(info)
}

/// Riferimento temporale BWF (campioni dalla mezzanotte) di un file WAV.
pub fn bwf_time_ref(path: &Path) -> Option<u64> {
    let b = std::fs::read(path).ok()?;
    if b.get(0..4)? != b"RIFF" || b.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32::from_le_bytes(b[i + 4..i + 8].try_into().ok()?) as usize;
        if id == b"bext" && i + 8 + 346 <= b.len() {
            let lo = u32::from_le_bytes(b[i + 8 + 338..i + 8 + 342].try_into().ok()?) as u64;
            let hi = u32::from_le_bytes(b[i + 8 + 342..i + 8 + 346].try_into().ok()?) as u64;
            return Some(lo | (hi << 32));
        }
        i += 8 + len + (len & 1);
    }
    None
}

// ================================================================ applicazione al progetto

/// Finestra di importazione in attesa di conferma.
#[derive(Clone, Debug)]
pub enum PendingImport {
    Timeline(ImpTimeline, PathBuf),
    Logic(LogicInfo, PathBuf),
    /// Più file audio: come tracce (dalla misura 1) o in fila sulla traccia selezionata.
    AudioFiles(Vec<PathBuf>),
}

impl SonoraApp {
    /// File > Importa > Altro…
    pub fn import_other(&mut self) {
        let mut exts: Vec<&str> = vec!["aaf", "xml", "fcpxml", "mid", "midi", "sonora"];
        exts.extend(crate::audiopool::EXTENSIONS.iter().copied());
        let Some(p) = crate::ctlsurf::file_dialog()
            .add_filter(tx("Tutti i formati supportati", "All supported formats"), &exts)
            .add_filter("AAF", &["aaf"])
            .add_filter("Final Cut Pro XML", &["xml", "fcpxml"])
            .add_filter(tx("File MIDI", "MIDI Files"), &["mid", "midi"])
            .pick_file()
        else {
            return;
        };
        self.import_path(&p);
    }

    /// File > Importa > Progetto Logic Pro (.logicx).
    pub fn import_logic_project(&mut self) {
        if let Some(p) = crate::ctlsurf::file_dialog().pick_folder() {
            self.import_path(&p);
        }
    }

    pub fn import_files_as_tracks(&mut self, files: &[PathBuf], at: u64) {
        for f in files {
            self.import_audio_files_ext(std::slice::from_ref(f), None, at, None);
        }
    }

    /// "Aggiungi file selezionati": 0 = nuove tracce, 1 = tracce esistenti (dalla selezionata in giù),
    /// 2 = tutti in fila su una traccia.
    pub fn add_selected_files(&mut self, files: &[PathBuf], track: Option<u64>, at: u64, mode: u8) {
        match mode {
            0 => self.import_files_as_tracks(files, at),
            1 => {
                let audio: Vec<u64> = self.project.tracks.iter().filter(|t| t.is_audio()).map(|t| t.id).collect();
                let from = track.and_then(|t| audio.iter().position(|x| *x == t)).unwrap_or(0);
                for (k, f) in files.iter().enumerate() {
                    let t = audio.get(from + k).copied();
                    self.import_audio_files_ext(std::slice::from_ref(f), t, at, None);
                }
            }
            _ => {
                let mut t = track;
                let mut pos = at;
                for f in files {
                    self.import_audio_files_ext(std::slice::from_ref(f), t, pos, None);
                    let last = self.project.tracks.iter().filter(|x| x.is_audio()).flat_map(|x| x.regions.iter().map(move |r| (x.id, r))).max_by_key(|(_, r)| r.id).map(|(tid, r)| (tid, r.start + r.length));
                    if let Some((tid, end)) = last {
                        t = Some(tid);
                        pos = end;
                    }
                }
            }
        }
    }

    /// Importa un file o un pacchetto in base al tipo.
    pub fn import_path(&mut self, p: &Path) {
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let at = self.project.snap_bar_floor(self.position().max(0.0) as u64);
        let res: Result<(), String> = (|| {
            match ext.as_str() {
                "logicx" => {
                    let info = read_logicx(p)?;
                    self.pending_import = Some(PendingImport::Logic(info, p.to_path_buf()));
                }
                "aaf" => {
                    let t = parse_aaf(p)?;
                    self.pending_import = Some(PendingImport::Timeline(t, p.to_path_buf()));
                }
                "xml" | "fcpxml" => {
                    let text = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
                    let t = parse_fcpxml(&text, p.parent().unwrap_or(Path::new(".")))?;
                    self.pending_import = Some(PendingImport::Timeline(t, p.to_path_buf()));
                }
                "fcpxmld" => {
                    let inner = p.join("Info.fcpxml");
                    let text = std::fs::read_to_string(&inner).map_err(|e| e.to_string())?;
                    let t = parse_fcpxml(&text, p)?;
                    self.pending_import = Some(PendingImport::Timeline(t, p.to_path_buf()));
                }
                "mid" | "midi" => self.import_midi_file(p),
                "sonora" => self.start_track_import(p),
                _ if crate::audiopool::is_audio_path(p) => {
                    let track = self.selected_track.filter(|t| self.project.track(*t).is_some_and(|x| x.is_audio()));
                    self.import_audio_files_ext(&[p.to_path_buf()], track, at, None);
                }
                _ if p.is_dir() && p.join("Alternatives").exists() => {
                    let info = read_logicx(p)?;
                    self.pending_import = Some(PendingImport::Logic(info, p.to_path_buf()));
                }
                _ => return Err(engine::tf!("{}: formato non supportato", "{}: unsupported format", p.display())),
            }
            Ok(())
        })();
        if let Err(e) = res {
            self.status = engine::tf!("Importazione non riuscita: {e}", "Import failed: {e}");
        }
    }

    /// Crea le tracce di una timeline importata (FCPXML o AAF).
    pub fn apply_timeline(&mut self, t: &ImpTimeline, set_rate: bool) {
        if set_rate {
            if let Some(sr) = t.sample_rate {
                self.project.settings.sample_rate = sr;
            }
        }
        let mut ids: HashMap<PathBuf, engine::AudioFileRef> = HashMap::new();
        let mut missing = 0;
        let mut made = 0;
        for tr in &t.tracks {
            let tid = self.project.add_track(InstrumentKind::Audio);
            if let Some(x) = self.project.track_mut(tid) {
                x.name = tr.name.clone();
                if let Some(v) = tr.volume_db {
                    x.volume_db = v;
                }
                if let Some(p) = tr.pan {
                    x.pan = p;
                }
            }
            for c in &tr.clips {
                let f = match ids.get(&c.path) {
                    Some(f) => f.clone(),
                    None => match self.pool.import(&mut self.project, &c.path) {
                        Ok(f) => {
                            ids.insert(c.path.clone(), f.clone());
                            f
                        }
                        Err(_) => {
                            missing += 1;
                            continue;
                        }
                    },
                };
                let sr = f.sample_rate.max(1) as f64;
                let offset = ((c.src_offset * sr).round() as u64).min(f.frames.saturating_sub(1));
                let frames = ((c.dur * sr).round() as u64).min(f.frames - offset).max(1);
                let start = self.project.seconds_to_tick(c.start).max(0.0).round() as u64;
                let len = self.project.audio_len_ticks(start, frames, f.sample_rate);
                let rid = self.project.alloc_id();
                let mut r = Region::new(rid, if c.name.is_empty() { f.name.clone() } else { c.name.clone() }, start, len.max(1), Vec::new());
                r.audio = Some(AudioClip { file: f.id, offset, frames, gain_db: c.gain_db, ..Default::default() });
                if let Some(x) = self.project.track_mut(tid) {
                    x.regions.push(r);
                }
                made += 1;
            }
            // Automazione del volume.
            if !tr.volume_auto.is_empty() {
                let pts: Vec<(u64, f32)> = tr.volume_auto.iter().map(|(s, db)| (self.project.seconds_to_tick(*s).max(0.0) as u64, *db)).collect();
                if let Some(x) = self.project.track_mut(tid) {
                    x.lane_mut(engine::AutoParam::Volume).points = pts.into_iter().map(|(tk, db)| engine::AutoPoint::new(tk, db)).collect();
                }
            }
        }
        self.status = if missing > 0 {
            engine::tf!("Importate {made} regioni; {missing} file non trovati", "Imported {made} regions; {missing} files not found")
        } else {
            engine::tf!("Importate {made} regioni su {} tracce", "Imported {made} regions on {} tracks", t.tracks.len())
        };
    }

    /// Applica i dati di un progetto Logic: impostazioni, arrangiamento e file audio.
    pub fn apply_logic(&mut self, info: &LogicInfo, pkg: &Path, settings: bool, arrangement: bool, audio: bool) {
        if settings {
            if let Some(lp) = &info.project {
                if let Some(b) = lp.bpm.or(info.bpm) {
                    self.project.bpm = b;
                }
                if let Some(first) = lp.signatures.first() {
                    self.project.beats_per_bar = first.beats.max(1);
                    self.project.beat_unit = first.unit.max(1);
                    self.project.signature_changes = lp
                        .signatures
                        .iter()
                        .skip(1)
                        .map(|s| engine::SignatureChange { tick: s.tick, beats: s.beats.max(1), unit: s.unit.max(1), sym: 0 })
                        .collect();
                    self.project.normalize_signatures();
                } else if let Some((n, d)) = info.sig {
                    self.project.beats_per_bar = n.max(1);
                    self.project.beat_unit = d.max(1);
                    self.project.normalize_signatures();
                }
                if !lp.keys.is_empty() {
                    self.project.key_changes = lp
                        .keys
                        .iter()
                        .map(|k| engine::KeyChange { tick: k.tick, root: k.root, minor: k.minor })
                        .collect();
                } else if let Some((k, m)) = info.key {
                    self.project.key_changes.retain(|c| c.tick != 0);
                    self.project.key_changes.push(engine::KeyChange { tick: 0, root: k, minor: m });
                }
                self.project.tempo_changes = lp
                    .tempo_changes
                    .iter()
                    .filter(|t| t.tick > 0)
                    .map(|t| engine::TempoChange { tick: t.tick, bpm: t.bpm })
                    .collect();
                self.project.markers = lp
                    .markers
                    .iter()
                    .map(|m| engine::Marker {
                        id: self.project.alloc_id(),
                        tick: m.tick,
                        name: m.name.clone(),
                        length: m.length,
                        text: String::new(),
                        color: None,
                    })
                    .collect();
                self.project.sections = lp
                    .sections
                    .iter()
                    .map(|s| engine::Section {
                        id: self.project.alloc_id(),
                        start: s.tick,
                        length: s.length,
                        name: s.name.clone(),
                        color: section_color(s.kind),
                    })
                    .collect();
            } else {
                if let Some(b) = info.bpm {
                    self.project.bpm = b;
                    self.project.tempo_changes.clear();
                }
                if let Some((n, d)) = info.sig {
                    self.project.beats_per_bar = n.max(1);
                    self.project.beat_unit = d.max(1);
                    self.project.normalize_signatures();
                }
                if let Some((k, m)) = info.key {
                    self.project.key_changes.retain(|c| c.tick != 0);
                    self.project.key_changes.push(engine::KeyChange { tick: 0, root: k, minor: m });
                }
            }
            if let Some(sr) = info.sample_rate {
                self.project.settings.sample_rate = sr;
            }
            if self.project.name.is_empty() || self.project.tracks.is_empty() {
                self.project.name = info.name.clone();
            }
        }
        if arrangement {
            if let Some(lp) = &info.project {
                self.apply_logic_arrangement(lp, pkg);
            }
        }
        if audio {
            // Posizione: dal riferimento temporale BWF (Logic parte da 01:00:00:00), altrimenti battuta 1.
            for f in &info.audio_files {
                let mut at = 0u64;
                if let (Some(tr), Some(pi)) = (bwf_time_ref(f), engine::audiofile::probe(f)) {
                    let mut secs = tr as f64 / pi.sample_rate.max(1) as f64;
                    if secs >= 3600.0 {
                        secs -= 3600.0;
                    }
                    at = self.project.seconds_to_tick(secs).max(0.0).round() as u64;
                }
                self.import_audio_files_ext(std::slice::from_ref(f), None, at, None);
            }
        }
        if !arrangement || info.project.is_none() {
            self.status = engine::tf!("Progetto Logic «{}» importato", "Logic project “{}” imported", info.name);
        }
    }

    /// Crea tracce, regioni MIDI/audio, note, controller e riferimenti ai file del progetto Logic.
    fn apply_logic_arrangement(&mut self, lp: &crate::logicproj::LogicProject, pkg: &Path) {
        use crate::logicproj::LogicRegion;
        let mut files: HashMap<usize, engine::AudioFileRef> = HashMap::new();
        let mut missing = 0usize;
        let mut made = 0usize;
        let mut notes = 0usize;
        for tr in &lp.tracks {
            let tid = self.project.add_track(match tr.kind {
                crate::logicproj::LogicTrackKind::Audio => InstrumentKind::Audio,
                crate::logicproj::LogicTrackKind::Instrument => InstrumentKind::Synth,
            });
            if let Some(x) = self.project.track_mut(tid) {
                x.name = tr.name.clone();
                x.color = tr.color;
                if let Some(v) = tr.volume_db {
                    x.volume_db = v;
                }
                if let Some(p) = tr.pan {
                    x.pan = p;
                }
                x.mute = tr.mute;
                x.solo = tr.solo;
            }
            for r in &tr.regions {
                match r {
                    LogicRegion::Midi(m) => {
                        let region_notes: Vec<engine::Note> = m
                            .notes
                            .iter()
                            .map(|n| {
                                let mut note = engine::Note::new(n.pitch, n.start, n.length, n.velocity);
                                note.channel = n.channel;
                                note
                            })
                            .collect();
                        notes += region_notes.len();
                        let rid = self.project.alloc_id();
                        let mut region = Region::new(rid, m.name.clone(), m.start, m.length.max(1), region_notes);
                        region.muted = m.muted;
                        region.looped = m.looped;
                        if m.looped {
                            region.loop_len = m.length.max(1);
                        }
                        region.ctrl = m.ctrl.clone();
                        if let Some(x) = self.project.track_mut(tid) {
                            x.regions.push(region);
                        }
                        made += 1;
                    }
                    LogicRegion::Audio(a) => {
                        let f = match files.get(&a.file) {
                            Some(f) => f.clone(),
                            None => {
                                let Some(path) = crate::logicproj::resolve_audio_path(pkg, &lp.audio_files[a.file]) else {
                                    missing += 1;
                                    continue;
                                };
                                match self.pool.import(&mut self.project, &path) {
                                    Ok(f) => {
                                        files.insert(a.file, f.clone());
                                        f
                                    }
                                    Err(_) => {
                                        missing += 1;
                                        continue;
                                    }
                                }
                            }
                        };
                        let len = self.project.audio_len_ticks(a.start, a.frames, f.sample_rate).max(1);
                        let rid = self.project.alloc_id();
                        let name = if a.name.is_empty() { f.name.clone() } else { a.name.clone() };
                        let mut region = Region::new(rid, name, a.start, len, Vec::new());
                        region.audio = Some(AudioClip {
                            file: f.id,
                            offset: a.offset,
                            frames: a.frames.max(1),
                            gain_db: 0.0,
                            ..Default::default()
                        });
                        region.muted = a.muted;
                        region.looped = a.looped;
                        if a.looped {
                            region.loop_len = len;
                        }
                        if let Some(x) = self.project.track_mut(tid) {
                            x.regions.push(region);
                        }
                        made += 1;
                    }
                }
            }
        }
        self.status = if missing > 0 {
            engine::tf!(
                "Importate {} tracce, {made} regioni e {notes} note; {missing} file audio non trovati",
                "Imported {} tracks, {made} regions and {notes} notes; {missing} audio files not found",
                lp.tracks.len()
            )
        } else {
            engine::tf!(
                "Importate {} tracce, {made} regioni e {notes} note",
                "Imported {} tracks, {made} regions and {notes} notes",
                lp.tracks.len()
            )
        };
    }

    /// Finestre di conferma dell'importazione.
    pub fn import_window(&mut self, ctx: &egui::Context) {
        let Some(p) = self.pending_import.clone() else { return };
        let mut close = false;
        egui::Modal::new(egui::Id::unique("import_dialog")).show(ctx, |ui| {
            ui.set_width(460.0);
            match &p {
                PendingImport::Timeline(t, path) => {
                    ui.label(RichText::new(engine::tf!("Importa «{}»", "Import “{}”", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())).strong());
                    let clips: usize = t.tracks.iter().map(|x| x.clips.len()).sum();
                    ui.label(engine::tf!("{} tracce, {} regioni audio", "{} tracks, {} audio regions", t.tracks.len(), clips));
                    let missing = t.tracks.iter().flat_map(|x| x.clips.iter()).filter(|c| !c.path.exists()).count();
                    if missing > 0 {
                        ui.label(RichText::new(engine::tf!("{missing} file audio non trovati (si cercano accanto al file importato)", "{missing} audio files not found (searched next to the imported file)")).color(theme::METER_RED));
                    }
                    let mut set_rate = self.import_set_rate;
                    if let Some(sr) = t.sample_rate {
                        ui.radio_value(&mut set_rate, true, engine::tf!("Usa la frequenza della sequenza ({} kHz)", "Change the project sample rate to the sequence's ({} kHz)", sr as f32 / 1000.0));
                        ui.radio_value(&mut set_rate, false, tx("Mantieni la frequenza del progetto (i file con frequenza diversa vengono convertiti)", "Keep the project sample rate (files with a different rate are converted)"));
                    }
                    self.import_set_rate = set_rate;
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                            close = true;
                        }
                        if crate::theme::btn(ui, tx("Importa", "Import")).clicked() {
                            self.apply_timeline(t, set_rate);
                            close = true;
                        }
                    });
                }
                PendingImport::Logic(info, path) => {
                    ui.label(RichText::new(engine::tf!("Progetto Logic Pro «{}»", "Logic Pro project “{}”", info.name)).strong());
                    let regions = info.project.as_ref().map(|p| p.tracks.iter().map(|t| t.regions.len()).sum::<usize>());
                    let notes = info.project.as_ref().map(|p| {
                        p.tracks
                            .iter()
                            .flat_map(|t| t.regions.iter())
                            .map(|r| match r {
                                crate::logicproj::LogicRegion::Midi(m) => m.notes.len(),
                                crate::logicproj::LogicRegion::Audio(_) => 0,
                            })
                            .sum::<usize>()
                    });
                    egui::Grid::new("lgx").num_columns(2).show(ui, |ui| {
                        ui.label(tx("Ritmo", "Tempo"));
                        ui.label(info.bpm.map(|b| format!("{b:.2} BPM")).unwrap_or_else(|| "—".into()));
                        ui.end_row();
                        ui.label(tx("Metro", "Signature"));
                        ui.label(info.sig.map(|s| format!("{}/{}", s.0, s.1)).unwrap_or_else(|| "—".into()));
                        ui.end_row();
                        ui.label(tx("Tonalità", "Key"));
                        ui.label(info.key.map(|(k, m)| crate::transport::short_key(k, m)).unwrap_or_else(|| "—".into()));
                        ui.end_row();
                        ui.label(tx("Frequenza", "Sample Rate"));
                        ui.label(info.sample_rate.map(|s| format!("{} kHz", s as f32 / 1000.0)).unwrap_or_else(|| "—".into()));
                        ui.end_row();
                        if let Some(p) = &info.project {
                            ui.label(tx("Tracce", "Tracks"));
                            ui.label(p.tracks.len().to_string());
                            ui.end_row();
                            ui.label(tx("Regioni", "Regions"));
                            ui.label(regions.unwrap_or(0).to_string());
                            ui.end_row();
                            ui.label(tx("Note", "Notes"));
                            ui.label(notes.unwrap_or(0).to_string());
                            ui.end_row();
                            ui.label(tx("Marcatori / sezioni", "Markers / sections"));
                            ui.label(format!("{} / {}", p.markers.len(), p.sections.len()));
                            ui.end_row();
                        } else {
                            ui.label(tx("Tracce in Logic", "Tracks in Logic"));
                            ui.label(info.tracks.map(|t| t.to_string()).unwrap_or_else(|| "—".into()));
                            ui.end_row();
                        }
                        ui.label(tx("File audio", "Audio files"));
                        ui.label(info.audio_files.len().to_string());
                        ui.end_row();
                    });
                    crate::theme::check_box(ui, &mut self.import_logic_opts.0, tx("Applica ritmo, metro, tonalità e frequenza", "Apply tempo, signature, key and sample rate"));
                    ui.add_enabled_ui(info.project.is_some(), |ui| {
                        crate::theme::check_box(ui, &mut self.import_logic_opts.1, tx("Importa tracce, regioni, note, marcatori e sezioni", "Import tracks, regions, notes, markers and sections"));
                    });
                    crate::theme::check_box(ui, &mut self.import_logic_opts.2, tx("Importa anche i file audio della cartella Media (una traccia per file)", "Also import the audio files from the Media folder (one track per file)"));
                    ui.label(
                        RichText::new(tx(
                            "Volume, pan, mute e solo delle tracce vengono letti dal mixer del progetto; plug-in, invii, automazioni, patch degli strumenti e stack di tracce non vengono ricreati.",
                            "Track volume, pan, mute and solo are read from the project's mixer; plug-ins, sends, automation, instrument patches and track stacks aren't recreated.",
                        ))
                        .size(10.5)
                        .color(theme::TEXT_DIM),
                    );
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                            close = true;
                        }
                        if crate::theme::btn(ui, tx("Importa", "Import")).clicked() {
                            let (a, b, c) = self.import_logic_opts;
                            self.apply_logic(info, path, a, b, c);
                            close = true;
                        }
                    });
                }
                PendingImport::AudioFiles(files) => {
                    ui.label(RichText::new(tx("Aggiungi file selezionati", "Add Selected Files")).strong());
                    ui.label(engine::tf!("{} file audio", "{} audio files", files.len()));
                    let (track, at) = self.import_target;
                    ui.radio_value(&mut self.import_audio_mode, 0, tx("Crea nuove tracce", "Create new tracks"));
                    ui.radio_value(&mut self.import_audio_mode, 1, tx("Usa tracce esistenti", "Use existing tracks"));
                    ui.radio_value(&mut self.import_audio_mode, 2, tx("Posiziona tutti i file su una traccia", "Place all files on one track"));
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                            close = true;
                        }
                        if crate::theme::btn(ui, tx("OK", "OK")).clicked() {
                            self.add_selected_files(files, track, at, self.import_audio_mode);
                            close = true;
                        }
                    });
                }
            }
        });
        if close {
            self.pending_import = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fcpxml_timeline() {
        let xml = r#"<?xml version="1.0"?>
<fcpxml version="1.10">
 <resources>
  <format id="r1" frameDuration="100/2500s"/>
  <asset id="r2" name="Voce" start="0s" duration="20s" hasAudio="1" audioRate="48k"><media-rep kind="original-media" src="file:///tmp/sonora_none/Voce.wav"/></asset>
  <asset id="r3" name="Basso" start="0s" duration="20s" hasAudio="1" audioRate="48k"><media-rep kind="original-media" src="file:///tmp/sonora_none/Basso.wav"/></asset>
 </resources>
 <library><event><project name="Brano"><sequence format="r1"><spine>
  <gap offset="0s" duration="30s" start="0s">
   <asset-clip ref="r2" lane="-1" offset="2s" start="1s" duration="5s" audioRole="dialogue.Voce"><adjust-volume amount="-6dB"/></asset-clip>
   <asset-clip ref="r3" lane="-2" offset="0s" duration="10s" audioRole="music.Basso"/>
   <asset-clip ref="r2" lane="-1" offset="10s" start="0s" duration="2s" audioRole="dialogue.Voce"/>
  </gap>
 </spine></sequence></project></event></library>
</fcpxml>"#;
        let t = parse_fcpxml(xml, Path::new("/tmp")).unwrap();
        assert_eq!(t.name, "Brano");
        assert_eq!(t.sample_rate, Some(48000));
        assert_eq!(t.tracks.len(), 2);
        let voce = t.tracks.iter().find(|x| x.name == "Voce").unwrap();
        assert_eq!(voce.clips.len(), 2);
        assert!((voce.clips[0].start - 2.0).abs() < 1e-9);
        assert!((voce.clips[0].src_offset - 1.0).abs() < 1e-9);
        assert!((voce.clips[0].gain_db + 6.0).abs() < 1e-6);
        assert!((voce.clips[1].start - 10.0).abs() < 1e-9);
    }

    #[test]
    fn xmeml_timeline() {
        let xml = r#"<?xml version="1.0"?><xmeml version="4"><sequence><name>Seq</name><rate><timebase>25</timebase></rate>
<media><audio><track><clipitem><name>A</name><start>50</start><end>100</end><in>25</in><out>75</out>
<file id="f1"><pathurl>file://localhost/tmp/x/A.wav</pathurl></file></clipitem></track></audio></media></sequence></xmeml>"#;
        let t = parse_fcpxml(xml, Path::new("/tmp")).unwrap();
        assert_eq!(t.tracks.len(), 1);
        let c = &t.tracks[0].clips[0];
        assert!((c.start - 2.0).abs() < 1e-9 && (c.src_offset - 1.0).abs() < 1e-9 && (c.dur - 2.0).abs() < 1e-9);
    }

    /// Scrive un AAF minimo con la struttura degli oggetti memorizzati (come quelli veri) e lo rilegge.
    #[test]
    fn aaf_round_trip() {
        use std::io::Write;
        let dir = std::env::temp_dir().join("sonora_aaf_test");
        let _ = std::fs::create_dir_all(&dir);
        let wav = dir.join("clip.wav");
        let d = engine::AudioData { sample_rate: 48000, channels: vec![vec![0.1; 48000]] };
        engine::audiofile::write_wav_f32(&wav, &d).unwrap();
        let path = dir.join("test.aaf");
        let _ = std::fs::remove_file(&path);
        let mut cf = cfb::create(&path).unwrap();
        fn u16s(s: &str) -> Vec<u8> {
            s.encode_utf16().chain(std::iter::once(0)).flat_map(|c| c.to_le_bytes()).collect()
        }
        // (pid, forma, valore)
        let write_props = |cf: &mut cfb::CompoundFile<std::fs::File>, path: &str, props: &[(u16, u16, Vec<u8>)]| {
            if !path.is_empty() {
                cf.create_storage_all(path).unwrap();
            }
            let mut b = vec![0x4c, 0x20];
            b.extend((props.len() as u16).to_le_bytes());
            for (pid, form, v) in props {
                b.extend(pid.to_le_bytes());
                b.extend(form.to_le_bytes());
                b.extend((v.len() as u16).to_le_bytes());
            }
            for (_, _, v) in props {
                b.extend(v);
            }
            let mut s = cf.create_stream(format!("{path}/properties")).unwrap();
            s.write_all(&b).unwrap();
        };
        let index = |cf: &mut cfb::CompoundFile<std::fs::File>, path: &str, n: u32| {
            let mut b = Vec::new();
            b.extend(n.to_le_bytes());
            b.extend(n.to_le_bytes());
            b.extend(0u32.to_le_bytes());
            for k in 0..n {
                b.extend(k.to_le_bytes());
            }
            let mut s = cf.create_stream(path).unwrap();
            s.write_all(&b).unwrap();
        };
        let rat = |n: i32, d: i32| [n.to_le_bytes(), d.to_le_bytes()].concat();
        let comp_id = vec![1u8; 32];
        let master_id = vec![2u8; 32];
        let src_id = vec![3u8; 32];
        write_props(&mut cf, "", &[(PID_HEADER, 0x22, u16s("Header"))]);
        write_props(&mut cf, "/Header", &[(PID_CONTENT, 0x22, u16s("Content"))]);
        write_props(&mut cf, "/Header/Content", &[(PID_MOBS, 0x32, u16s("Mobs"))]);
        index(&mut cf, "/Header/Content/Mobs index", 3);
        // Composizione: una traccia con Filler (1 s) e SourceClip (0,5 s dal secondo 0,25).
        write_props(&mut cf, "/Header/Content/Mobs{0}", &[(PID_MOB_ID, 0x82, comp_id.clone()), (PID_MOB_NAME, 0x82, u16s("Mix")), (PID_SLOTS, 0x32, u16s("Slots"))]);
        index(&mut cf, "/Header/Content/Mobs{0}/Slots index", 1);
        write_props(&mut cf, "/Header/Content/Mobs{0}/Slots{0}", &[(PID_SLOT_ID, 0x82, 1u32.to_le_bytes().to_vec()), (PID_SLOT_NAME, 0x82, u16s("Voce")), (PID_EDIT_RATE, 0x82, rat(48000, 1)), (PID_SEGMENT, 0x22, u16s("Seg"))]);
        write_props(&mut cf, "/Header/Content/Mobs{0}/Slots{0}/Seg", &[(PID_LENGTH, 0x82, 72000i64.to_le_bytes().to_vec()), (PID_COMPONENTS, 0x32, u16s("C"))]);
        index(&mut cf, "/Header/Content/Mobs{0}/Slots{0}/Seg/C index", 2);
        write_props(&mut cf, "/Header/Content/Mobs{0}/Slots{0}/Seg/C{0}", &[(PID_LENGTH, 0x82, 48000i64.to_le_bytes().to_vec())]);
        write_props(&mut cf, "/Header/Content/Mobs{0}/Slots{0}/Seg/C{1}", &[(PID_LENGTH, 0x82, 24000i64.to_le_bytes().to_vec()), (PID_SOURCE_ID, 0x82, master_id.clone()), (PID_SOURCE_SLOT, 0x82, 1u32.to_le_bytes().to_vec()), (PID_START_TIME, 0x82, 12000i64.to_le_bytes().to_vec())]);
        // Master: rimanda alla sorgente.
        write_props(&mut cf, "/Header/Content/Mobs{1}", &[(PID_MOB_ID, 0x82, master_id.clone()), (PID_SLOTS, 0x32, u16s("Slots"))]);
        index(&mut cf, "/Header/Content/Mobs{1}/Slots index", 1);
        write_props(&mut cf, "/Header/Content/Mobs{1}/Slots{0}", &[(PID_SLOT_ID, 0x82, 1u32.to_le_bytes().to_vec()), (PID_EDIT_RATE, 0x82, rat(48000, 1)), (PID_SEGMENT, 0x22, u16s("Seg"))]);
        write_props(&mut cf, "/Header/Content/Mobs{1}/Slots{0}/Seg", &[(PID_LENGTH, 0x82, 48000i64.to_le_bytes().to_vec()), (PID_SOURCE_ID, 0x82, src_id.clone()), (PID_SOURCE_SLOT, 0x82, 1u32.to_le_bytes().to_vec()), (PID_START_TIME, 0x82, 0i64.to_le_bytes().to_vec())]);
        // Sorgente: file esterno.
        write_props(&mut cf, "/Header/Content/Mobs{2}", &[(PID_MOB_ID, 0x82, src_id.clone()), (PID_ESSENCE_DESC, 0x22, u16s("Desc"))]);
        write_props(&mut cf, "/Header/Content/Mobs{2}/Desc", &[(PID_LOCATOR, 0x32, u16s("Loc"))]);
        index(&mut cf, "/Header/Content/Mobs{2}/Desc/Loc index", 1);
        write_props(&mut cf, "/Header/Content/Mobs{2}/Desc/Loc{0}", &[(PID_URL, 0x82, u16s(&format!("file:///missing/folder/{}", "clip.wav")))]);
        cf.flush().unwrap();
        drop(cf);
        let t = parse_aaf(&path).unwrap();
        assert_eq!(t.name, "Mix");
        assert_eq!(t.tracks.len(), 1);
        assert_eq!(t.tracks[0].name, "Voce");
        let c = &t.tracks[0].clips[0];
        assert!((c.start - 1.0).abs() < 1e-9);
        assert!((c.src_offset - 0.25).abs() < 1e-9);
        assert!((c.dur - 0.5).abs() < 1e-9);
        assert_eq!(c.path, wav, "il file mancante si trova accanto all'AAF");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn logicx_metadata() {
        let dir = std::env::temp_dir().join("sonora_lgx_test").join("Brano.logicx");
        let alt = dir.join("Alternatives").join("000");
        let media = dir.join("Media").join("Audio Files");
        std::fs::create_dir_all(&alt).unwrap();
        std::fs::create_dir_all(&media).unwrap();
        let mut d = plist::Dictionary::new();
        d.insert("BeatsPerMinute".into(), plist::Value::Real(98.0));
        d.insert("SampleRate".into(), plist::Value::Integer(48000.into()));
        d.insert("SongKey".into(), plist::Value::String("F#".into()));
        d.insert("SongGenderKey".into(), plist::Value::String("minor".into()));
        d.insert("SongSignatureNumerator".into(), plist::Value::Integer(6.into()));
        d.insert("SongSignatureDenominator".into(), plist::Value::Integer(8.into()));
        plist::Value::Dictionary(d).to_file_binary(alt.join("MetaData.plist")).unwrap();
        let wav = media.join("Voce#01.wav");
        let data = engine::AudioData { sample_rate: 48000, channels: vec![vec![0.0; 100]] };
        engine::audiofile::write_audio(&wav, &data, engine::RecFileType::Wave, 24, 48000 * 3602).unwrap();
        let info = read_logicx(&dir).unwrap();
        assert_eq!(info.bpm, Some(98.0));
        assert_eq!(info.sig, Some((6, 8)));
        assert_eq!(info.key, Some((6, true)));
        assert_eq!(info.sample_rate, Some(48000));
        assert_eq!(info.audio_files, vec![wav.clone()]);
        assert_eq!(bwf_time_ref(&wav), Some(48000 * 3602));
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }
}
