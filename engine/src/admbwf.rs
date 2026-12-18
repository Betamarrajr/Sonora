//! File master ADM BWF (Audio Definition Model Broadcast Wave Format): WAVE interlacciato con
//! i canali del letto surround e degli oggetti, chunk `chna` (tracce ↔ formati) e `axml`
//! (metadati ADM, ITU-R BS.2076) con l'automazione delle posizioni degli oggetti.
//! Esportazione (File ▸ Esporta ▸ Progetto come audio spaziale…) e importazione
//! (File ▸ Importa ▸ Crea progetto da ADM BWF…), in Rust puro.

use crate::mix::{AutoParam, Output};
use crate::model::Project;
use crate::surround::{AtmosSettings, BinauralMode, ObjPos, SpatialCapture, Spk, SurroundFormat, TrackSurround};
use std::io::Write;
use std::path::Path;

/// Blocco di posizione di un oggetto (audioBlockFormat).
#[derive(Clone, Debug, PartialEq)]
pub struct AdmBlock {
    /// Inizio e durata in secondi.
    pub rtime: f64,
    pub duration: f64,
    pub pos: [f32; 3],
    pub size: f32,
    pub jump: bool,
}

/// Oggetto dell'ADM (una traccia mono).
#[derive(Clone, Debug, PartialEq)]
pub struct AdmObject {
    pub name: String,
    pub samples: Vec<f32>,
    pub blocks: Vec<AdmBlock>,
    pub binaural: BinauralMode,
}

/// Contenuto di un file ADM BWF.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AdmFile {
    pub sample_rate: u32,
    pub name: String,
    /// Canali del letto (altoparlante, campioni).
    pub bed: Vec<(Spk, Vec<f32>)>,
    pub objects: Vec<AdmObject>,
    /// Impostazioni di downmix e trim (e modalità binaurali) del plug-in Dolby Atmos.
    pub atmos: Option<AtmosSettings>,
}

impl AdmFile {
    /// Formato surround del letto (quello del progetto d'origine).
    pub fn bed_format(&self) -> SurroundFormat {
        let spks: Vec<Spk> = self.bed.iter().map(|b| b.0).collect();
        let mut sorted = spks.clone();
        sorted.sort();
        SurroundFormat::ALL
            .iter()
            .copied()
            .find(|f| {
                let mut s = f.speakers().to_vec();
                s.sort();
                s == sorted
            })
            .unwrap_or(SurroundFormat::F712)
    }
}

fn tc(secs: f64) -> String {
    let s = secs.max(0.0);
    let h = (s / 3600.0) as u64;
    let m = ((s - h as f64 * 3600.0) / 60.0) as u64;
    let r = s - h as f64 * 3600.0 - m as f64 * 60.0;
    format!("{h:02}:{m:02}:{r:08.5}")
}

fn parse_tc(t: &str) -> f64 {
    let t = t.split('S').next().unwrap_or(t);
    let p: Vec<&str> = t.split(':').collect();
    if p.len() == 3 {
        p[0].parse::<f64>().unwrap_or(0.0) * 3600.0 + p[1].parse::<f64>().unwrap_or(0.0) * 60.0 + p[2].parse::<f64>().unwrap_or(0.0)
    } else {
        t.parse().unwrap_or(0.0)
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Metadati ADM (chunk axml).
fn axml(f: &AdmFile, dur: f64) -> String {
    let mut x = String::new();
    x.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ebuCoreMain xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns=\"urn:ebu:metadata-schema:ebuCore_2016\" schema=\"EBU_CORE_20140201.xsd\" xml:lang=\"en\">\n<coreMetadata><format><audioFormatExtended version=\"ITU-R_BS.2076-2\">\n");
    let n_obj = f.objects.len();
    x.push_str(&format!("<audioProgramme audioProgrammeID=\"APR_1001\" audioProgrammeName=\"{}\" start=\"{}\" end=\"{}\">\n", esc(&f.name), tc(0.0), tc(dur)));
    if !f.bed.is_empty() {
        x.push_str("<audioContentIDRef>ACO_1001</audioContentIDRef>\n");
    }
    for j in 0..n_obj {
        x.push_str(&format!("<audioContentIDRef>ACO_{:04X}</audioContentIDRef>\n", 0x1002 + j));
    }
    x.push_str("</audioProgramme>\n");
    let mut uid = 1usize;
    // Letto.
    if !f.bed.is_empty() {
        x.push_str("<audioContent audioContentID=\"ACO_1001\" audioContentName=\"Bed\"><audioObjectIDRef>AO_1001</audioObjectIDRef></audioContent>\n");
        x.push_str(&format!("<audioObject audioObjectID=\"AO_1001\" audioObjectName=\"Bed\" start=\"{}\" duration=\"{}\"><audioPackFormatIDRef>AP_00011001</audioPackFormatIDRef>", tc(0.0), tc(dur)));
        for _ in &f.bed {
            x.push_str(&format!("<audioTrackUIDRef>ATU_{uid:08X}</audioTrackUIDRef>"));
            uid += 1;
        }
        x.push_str("</audioObject>\n");
        x.push_str(&format!("<audioPackFormat audioPackFormatID=\"AP_00011001\" audioPackFormatName=\"Bed {}\" typeLabel=\"0001\" typeDefinition=\"DirectSpeakers\">", f.bed_format().short()));
        for k in 0..f.bed.len() {
            x.push_str(&format!("<audioChannelFormatIDRef>AC_{:08X}</audioChannelFormatIDRef>", 0x11001 + k));
        }
        x.push_str("</audioPackFormat>\n");
        for (k, (s, _)) in f.bed.iter().enumerate() {
            let (az, el) = s.real_angle();
            let id = 0x11001 + k;
            x.push_str(&format!(
                "<audioChannelFormat audioChannelFormatID=\"AC_{id:08X}\" audioChannelFormatName=\"{l}\" typeLabel=\"0001\" typeDefinition=\"DirectSpeakers\"><audioBlockFormat audioBlockFormatID=\"AB_{id:08X}_00000001\"><speakerLabel>{l}</speakerLabel><position coordinate=\"azimuth\">{a}</position><position coordinate=\"elevation\">{e}</position><position coordinate=\"distance\">1</position></audioBlockFormat></audioChannelFormat>\n",
                l = s.adm_label(),
                a = -az,
                e = el
            ));
        }
    }
    // Oggetti.
    for (j, o) in f.objects.iter().enumerate() {
        let id = 0x31001 + j;
        x.push_str(&format!("<audioContent audioContentID=\"ACO_{:04X}\" audioContentName=\"{}\"><audioObjectIDRef>AO_{:04X}</audioObjectIDRef></audioContent>\n", 0x1002 + j, esc(&o.name), 0x1002 + j));
        x.push_str(&format!("<audioObject audioObjectID=\"AO_{:04X}\" audioObjectName=\"{}\" start=\"{}\" duration=\"{}\"><audioPackFormatIDRef>AP_{id:08X}</audioPackFormatIDRef><audioTrackUIDRef>ATU_{uid:08X}</audioTrackUIDRef></audioObject>\n", 0x1002 + j, esc(&o.name), tc(0.0), tc(dur)));
        uid += 1;
        x.push_str(&format!("<audioPackFormat audioPackFormatID=\"AP_{id:08X}\" audioPackFormatName=\"{}\" typeLabel=\"0003\" typeDefinition=\"Objects\"><audioChannelFormatIDRef>AC_{id:08X}</audioChannelFormatIDRef></audioPackFormat>\n", esc(&o.name)));
        x.push_str(&format!("<audioChannelFormat audioChannelFormatID=\"AC_{id:08X}\" audioChannelFormatName=\"{}\" typeLabel=\"0003\" typeDefinition=\"Objects\">", esc(&o.name)));
        for (b, bl) in o.blocks.iter().enumerate() {
            x.push_str(&format!(
                "<audioBlockFormat audioBlockFormatID=\"AB_{id:08X}_{:08X}\" rtime=\"{}\" duration=\"{}\"><cartesian>1</cartesian><position coordinate=\"X\">{:.5}</position><position coordinate=\"Y\">{:.5}</position><position coordinate=\"Z\">{:.5}</position><width>{:.5}</width><depth>{:.5}</depth><height>{:.5}</height>{}</audioBlockFormat>",
                b + 1,
                tc(bl.rtime),
                tc(bl.duration),
                bl.pos[0],
                bl.pos[1],
                bl.pos[2],
                bl.size,
                bl.size,
                bl.size,
                if bl.jump { "<jumpPosition>1</jumpPosition>" } else { "" }
            ));
        }
        x.push_str("</audioChannelFormat>\n");
    }
    // Formati di stream e di traccia (PCM) per ogni canale.
    let chans: Vec<usize> = (0..f.bed.len()).map(|k| 0x11001 + k).chain((0..n_obj).map(|j| 0x31001 + j)).collect();
    for id in &chans {
        x.push_str(&format!("<audioStreamFormat audioStreamFormatID=\"AS_{id:08X}\" audioStreamFormatName=\"PCM_{id:08X}\" formatLabel=\"0001\" formatDefinition=\"PCM\"><audioChannelFormatIDRef>AC_{id:08X}</audioChannelFormatIDRef><audioTrackFormatIDRef>AT_{id:08X}_01</audioTrackFormatIDRef></audioStreamFormat>\n"));
        x.push_str(&format!("<audioTrackFormat audioTrackFormatID=\"AT_{id:08X}_01\" audioTrackFormatName=\"PCM_{id:08X}\" formatLabel=\"0001\" formatDefinition=\"PCM\"><audioStreamFormatIDRef>AS_{id:08X}</audioStreamFormatIDRef></audioTrackFormat>\n"));
    }
    for (k, _) in chans.iter().enumerate() {
        x.push_str(&format!("<audioTrackUID UID=\"ATU_{:08X}\" sampleRate=\"{}\" bitDepth=\"24\"/>\n", k + 1, f.sample_rate));
    }
    // Downmix, trim e modalità binaurali (metadati di Sonora).
    if let Some(a) = &f.atmos {
        let modes: Vec<u8> = f.objects.iter().map(|o| o.binaural as u8).collect();
        let json = serde_json::json!({ "atmos": a, "objectBinaural": modes });
        x.push_str(&format!("<sonoraSpatial xmlns=\"urn:sonora:spatial\">{}</sonoraSpatial>\n", esc(&json.to_string())));
    }
    x.push_str("</audioFormatExtended></format></coreMetadata></ebuCoreMain>\n");
    x
}

/// Scrive il file ADM BWF (PCM 24 bit; BW64 se supera 4 GB).
pub fn write(path: &Path, f: &AdmFile) -> Result<(), String> {
    let frames = f.bed.iter().map(|b| b.1.len()).chain(f.objects.iter().map(|o| o.samples.len())).max().unwrap_or(0);
    let nch = f.bed.len() + f.objects.len();
    if nch == 0 {
        return Err(crate::lang::tx("Niente da esportare", "Nothing to export").into());
    }
    let dur = frames as f64 / f.sample_rate.max(1) as f64;
    let ax = axml(f, dur).into_bytes();
    // chna
    let mut chna = Vec::new();
    chna.extend_from_slice(&(nch as u16).to_le_bytes());
    chna.extend_from_slice(&(nch as u16).to_le_bytes());
    let ids: Vec<(usize, usize)> = (0..f.bed.len()).map(|k| (0x11001 + k, 0x11001)).chain((0..f.objects.len()).map(|j| (0x31001 + j, 0x31001 + j))).collect();
    for (k, (ch, pack)) in ids.iter().enumerate() {
        chna.extend_from_slice(&((k + 1) as u16).to_le_bytes());
        chna.extend_from_slice(format!("ATU_{:08X}", k + 1).as_bytes());
        chna.extend_from_slice(format!("AT_{ch:08X}_01").as_bytes());
        chna.extend_from_slice(format!("AP_{pack:08X}").as_bytes());
        chna.push(0);
    }
    let block_align = nch * 3;
    let data_len = frames as u64 * block_align as u64;
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&1u16.to_le_bytes());
    fmt.extend_from_slice(&(nch as u16).to_le_bytes());
    fmt.extend_from_slice(&f.sample_rate.to_le_bytes());
    fmt.extend_from_slice(&((f.sample_rate as u64 * block_align as u64) as u32).to_le_bytes());
    fmt.extend_from_slice(&(block_align as u16).to_le_bytes());
    fmt.extend_from_slice(&24u16.to_le_bytes());
    let mut bext = vec![0u8; 602];
    let desc = format!("{} - Sonora", f.name);
    bext[..desc.len().min(256)].copy_from_slice(&desc.as_bytes()[..desc.len().min(256)]);
    let orig = b"Sonora";
    bext[256..256 + orig.len()].copy_from_slice(orig);
    bext[346..348].copy_from_slice(&2u16.to_le_bytes());
    let chunk = |id: &[u8], body: &[u8], out: &mut Vec<u8>| {
        out.extend_from_slice(id);
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(body);
        if body.len() % 2 == 1 {
            out.push(0);
        }
    };
    let big = data_len + 4096 + ax.len() as u64 > u32::MAX as u64;
    let mut head = Vec::new();
    // ds64 (o JUNK della stessa misura) subito dopo l'intestazione.
    let mut ds64 = vec![0u8; 28];
    let total = 4 + 36 + (8 + fmt.len()) + (8 + bext.len()) + (8 + chna.len() + chna.len() % 2) + 8 + data_len as usize + data_len as usize % 2 + (8 + ax.len() + ax.len() % 2);
    if big {
        ds64[0..8].copy_from_slice(&(total as u64).to_le_bytes());
        ds64[8..16].copy_from_slice(&data_len.to_le_bytes());
        ds64[16..24].copy_from_slice(&(frames as u64).to_le_bytes());
    }
    chunk(if big { b"ds64" } else { b"JUNK" }, &ds64, &mut head);
    chunk(b"fmt ", &fmt, &mut head);
    chunk(b"bext", &bext, &mut head);
    chunk(b"chna", &chna, &mut head);
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut w = std::io::BufWriter::new(file);
    let riff_size = if big { u32::MAX } else { total as u32 };
    w.write_all(if big { b"BW64" } else { b"RIFF" }).map_err(|e| e.to_string())?;
    w.write_all(&riff_size.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(b"WAVE").map_err(|e| e.to_string())?;
    w.write_all(&head).map_err(|e| e.to_string())?;
    w.write_all(b"data").map_err(|e| e.to_string())?;
    w.write_all(&(if big { u32::MAX } else { data_len as u32 }).to_le_bytes()).map_err(|e| e.to_string())?;
    let chans: Vec<&Vec<f32>> = f.bed.iter().map(|b| &b.1).chain(f.objects.iter().map(|o| &o.samples)).collect();
    let mut row = vec![0u8; block_align];
    for i in 0..frames {
        for (c, ch) in chans.iter().enumerate() {
            let v = ch.get(i).copied().unwrap_or(0.0).clamp(-1.0, 1.0);
            let s = (v * 8_388_607.0) as i32;
            row[c * 3..c * 3 + 3].copy_from_slice(&s.to_le_bytes()[..3]);
        }
        w.write_all(&row).map_err(|e| e.to_string())?;
    }
    if data_len % 2 == 1 {
        w.write_all(&[0]).map_err(|e| e.to_string())?;
    }
    let mut tail = Vec::new();
    chunk(b"axml", &ax, &mut tail);
    w.write_all(&tail).map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())
}

/// Legge un file ADM BWF.
pub fn read(path: &Path) -> Result<AdmFile, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    parse(&bytes)
}

pub fn parse(b: &[u8]) -> Result<AdmFile, String> {
    let bad = || crate::lang::tx("Il file non è un ADM BWF valido", "The file is not a valid ADM BWF file").to_string();
    if b.len() < 12 || !(b[0..4] == *b"RIFF" || b[0..4] == *b"BW64" || b[0..4] == *b"RF64") || b[8..12] != *b"WAVE" {
        return Err(bad());
    }
    let mut pos = 12;
    let (mut nch, mut sr, mut bits, mut float) = (0usize, 48000u32, 24u16, false);
    let mut data: Option<(usize, usize)> = None;
    let mut ds64_data: Option<u64> = None;
    let mut chna: Vec<(u16, String, String, String)> = Vec::new();
    let mut xml = String::new();
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let mut len = u32::from_le_bytes(b[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = pos + 8;
        if id == b"data" && len == u32::MAX as usize {
            len = ds64_data.unwrap_or((b.len() - body) as u64) as usize;
        }
        let end = (body + len).min(b.len());
        let c = &b[body..end];
        match id {
            b"ds64" if c.len() >= 16 => ds64_data = Some(u64::from_le_bytes(c[8..16].try_into().unwrap())),
            b"fmt " if c.len() >= 16 => {
                let tag = u16::from_le_bytes([c[0], c[1]]);
                nch = u16::from_le_bytes([c[2], c[3]]) as usize;
                sr = u32::from_le_bytes(c[4..8].try_into().unwrap());
                bits = u16::from_le_bytes([c[14], c[15]]);
                float = tag == 3 || (tag == 0xFFFE && c.len() >= 26 && c[24] == 3);
            }
            b"data" => data = Some((body, end)),
            b"chna" if c.len() >= 4 => {
                let n = u16::from_le_bytes([c[2], c[3]]) as usize;
                for k in 0..n {
                    let o = 4 + k * 40;
                    if o + 40 > c.len() {
                        break;
                    }
                    let idx = u16::from_le_bytes([c[o], c[o + 1]]);
                    let s = |a: usize, l: usize| String::from_utf8_lossy(&c[o + a..o + a + l]).trim_end_matches('\0').to_string();
                    chna.push((idx, s(2, 12), s(14, 14), s(28, 11)));
                }
            }
            b"axml" => xml = String::from_utf8_lossy(c).into_owned(),
            _ => {}
        }
        pos = body + len + (len % 2);
    }
    let (ds, de) = data.ok_or_else(bad)?;
    if nch == 0 {
        return Err(bad());
    }
    let bps = (bits as usize / 8).max(1);
    let frames = (de - ds) / (bps * nch);
    let mut tracks: Vec<Vec<f32>> = vec![Vec::with_capacity(frames); nch];
    for i in 0..frames {
        for (c, t) in tracks.iter_mut().enumerate() {
            let o = ds + (i * nch + c) * bps;
            let v = match (bps, float) {
                (4, true) => f32::from_le_bytes(b[o..o + 4].try_into().unwrap()),
                (4, false) => i32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as f32 / 2_147_483_648.0,
                (3, _) => (i32::from_le_bytes([0, b[o], b[o + 1], b[o + 2]]) >> 8) as f32 / 8_388_608.0,
                (2, _) => i16::from_le_bytes([b[o], b[o + 1]]) as f32 / 32768.0,
                _ => (b[o] as f32 - 128.0) / 128.0,
            };
            t.push(v);
        }
    }
    let mut f = AdmFile { sample_rate: sr, ..Default::default() };
    let doc = roxmltree::Document::parse(&xml).map_err(|_| bad())?;
    let attr = |n: &roxmltree::Node, a: &str| n.attribute(a).unwrap_or("").to_string();
    let find = |tag: &str, a: &str, v: &str| doc.descendants().find(|n| n.tag_name().name() == tag && n.attribute(a) == Some(v));
    let child_text = |n: &roxmltree::Node, tag: &str| n.children().find(|c| c.tag_name().name() == tag).and_then(|c| c.text()).map(|t| t.trim().to_string());
    if let Some(p) = doc.descendants().find(|n| n.tag_name().name() == "audioProgramme") {
        f.name = attr(&p, "audioProgrammeName");
    }
    // Traccia → canale: AT → AS → AC (o definizione comune).
    let channel_of = |at: &str| -> String {
        if let Some(t) = find("audioTrackFormat", "audioTrackFormatID", at) {
            if let Some(asr) = child_text(&t, "audioStreamFormatIDRef") {
                if let Some(s) = find("audioStreamFormat", "audioStreamFormatID", &asr) {
                    if let Some(ac) = child_text(&s, "audioChannelFormatIDRef") {
                        return ac;
                    }
                }
            }
        }
        // AT_xxxxxxxx_01 → AC_xxxxxxxx
        at.get(3..11).map(|h| format!("AC_{h}")).unwrap_or_default()
    };
    let common = |ac: &str| -> Option<Spk> {
        Some(match ac {
            "AC_00010001" => Spk::L,
            "AC_00010002" => Spk::R,
            "AC_00010003" => Spk::C,
            "AC_00010004" => Spk::Lfe,
            "AC_00010005" => Spk::Ls,
            "AC_00010006" => Spk::Rs,
            "AC_00010007" => Spk::Lc,
            "AC_00010008" => Spk::Rc,
            "AC_00010009" => Spk::S,
            "AC_0001000A" => Spk::Lm,
            "AC_0001000B" => Spk::Rm,
            _ => return None,
        })
    };
    let mut entries = chna.clone();
    entries.sort_by_key(|e| e.0);
    let extra = doc.descendants().find(|n| n.tag_name().name() == "sonoraSpatial").and_then(|n| n.text()).and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok());
    let modes: Vec<u8> = extra.as_ref().and_then(|v| v.get("objectBinaural")).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    f.atmos = extra.as_ref().and_then(|v| v.get("atmos")).and_then(|v| serde_json::from_value(v.clone()).ok());
    for (idx, uid, at, _ap) in entries {
        let Some(samples) = tracks.get((idx as usize).saturating_sub(1)).cloned() else { continue };
        let ac = channel_of(&at);
        let node = find("audioChannelFormat", "audioChannelFormatID", &ac);
        let type_label = node.as_ref().map(|n| attr(n, "typeLabel")).unwrap_or_else(|| "0001".into());
        if type_label == "0003" || node.as_ref().is_some_and(|n| n.attribute("typeDefinition") == Some("Objects")) {
            let n = node.unwrap();
            // Nome: quello dell'audioObject che usa la traccia.
            let name = doc
                .descendants()
                .find(|o| o.tag_name().name() == "audioObject" && o.children().any(|c| c.tag_name().name() == "audioTrackUIDRef" && c.text().map(str::trim) == Some(uid.as_str())))
                .map(|o| attr(&o, "audioObjectName"))
                .unwrap_or_else(|| attr(&n, "audioChannelFormatName"));
            let mut blocks = Vec::new();
            for bl in n.children().filter(|c| c.tag_name().name() == "audioBlockFormat") {
                let mut pos = [0f32, 1.0, 0.0];
                let cart = child_text(&bl, "cartesian").as_deref() == Some("1");
                let (mut az, mut el) = (0f32, 0f32);
                for p in bl.children().filter(|c| c.tag_name().name() == "position") {
                    let v: f32 = p.text().and_then(|t| t.trim().parse().ok()).unwrap_or(0.0);
                    match p.attribute("coordinate") {
                        Some("X") => pos[0] = v,
                        Some("Y") => pos[1] = v,
                        Some("Z") => pos[2] = v,
                        Some("azimuth") => az = v,
                        Some("elevation") => el = v,
                        _ => {}
                    }
                }
                if !cart {
                    // Polare → cubo (azimut ADM positivo a sinistra).
                    let (a, e) = (az.to_radians(), el.to_radians());
                    pos = [(-a.sin() * e.cos()).clamp(-1.0, 1.0), (a.cos() * e.cos()).clamp(-1.0, 1.0), e.sin().clamp(0.0, 1.0)];
                }
                let size = child_text(&bl, "width").and_then(|t| t.parse().ok()).unwrap_or(0.0);
                blocks.push(AdmBlock { rtime: bl.attribute("rtime").map(parse_tc).unwrap_or(0.0), duration: bl.attribute("duration").map(parse_tc).unwrap_or(0.0), pos, size, jump: child_text(&bl, "jumpPosition").as_deref() == Some("1") });
            }
            let k = f.objects.len();
            let binaural = match modes.get(k) {
                Some(0) => BinauralMode::Off,
                Some(1) => BinauralMode::Near,
                Some(3) => BinauralMode::Far,
                _ => BinauralMode::Mid,
            };
            f.objects.push(AdmObject { name, samples, blocks, binaural });
        } else {
            let label = node.as_ref().and_then(|n| n.descendants().find(|c| c.tag_name().name() == "speakerLabel").and_then(|c| c.text()).map(str::to_string)).or_else(|| node.as_ref().map(|n| attr(n, "audioChannelFormatName")));
            let spk = label.as_deref().and_then(Spk::from_adm_label).or_else(|| common(&ac));
            let spk = spk.or_else(|| SurroundFormat::F712.speakers().iter().copied().find(|s| !f.bed.iter().any(|b| b.0 == *s)));
            if let Some(s) = spk {
                if !f.bed.iter().any(|b| b.0 == s) {
                    f.bed.push((s, samples));
                }
            }
        }
    }
    Ok(f)
}

/// Blocchi di posizione di un oggetto dal panner (statico o automatizzato) nell'intervallo.
pub fn object_blocks(p: &Project, t: &crate::model::Track, k: usize, stereo: bool, start: u64, end: u64) -> Vec<AdmBlock> {
    let t0 = p.tick_to_seconds(start as f64);
    let t1 = p.tick_to_seconds(end as f64);
    let at = |tick: f64| -> TrackSurround {
        let mut s = t.surround.clone();
        for i in 9..14u8 {
            if let Some(v) = t.auto_at(AutoParam::Spatial(i), tick) {
                s.set(i, v);
            }
        }
        s
    };
    // Confini: inizio e ogni punto di automazione degli oggetti nell'intervallo.
    let mut ticks: Vec<u64> = vec![start];
    for l in t.automation.iter().filter(|l| matches!(l.param, AutoParam::Spatial(9..=13))) {
        ticks.extend(l.points.iter().map(|p| p.tick).filter(|&x| x > start && x < end));
    }
    ticks.sort();
    ticks.dedup();
    let mut out = Vec::new();
    let pt_at = |tick: u64| {
        let s = at(tick as f64);
        (s.object_points(stereo)[if stereo { k.min(1) } else { 0 }], s.obj.size)
    };
    // Primo blocco: salto alla posizione iniziale; poi un blocco per tratto, con la posizione
    // raggiunta alla fine del tratto (interpolazione dell'ADM).
    let (p0, s0) = pt_at(start);
    out.push(AdmBlock { rtime: 0.0, duration: 0.0, pos: p0, size: s0, jump: true });
    ticks.push(end);
    for w in ticks.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b <= a {
            continue;
        }
        let (pt, sz) = pt_at(b);
        let rt = p.tick_to_seconds(a as f64) - t0;
        let du = (p.tick_to_seconds(b as f64) - t0 - rt).max(0.0).min(t1 - t0 - rt);
        out.push(AdmBlock { rtime: rt, duration: du, pos: pt, size: sz, jump: false });
    }
    out
}

/// File ADM del progetto dai segnali catturati (letto e oggetti) e dall'automazione.
pub fn from_capture(p: &Project, cap: &SpatialCapture, sr: u32, start: u64, end: u64) -> AdmFile {
    let bed_fmt = crate::surround::bed_format(p);
    let bed: Vec<(Spk, Vec<f32>)> = bed_fmt.speakers().iter().copied().zip(cap.bed.iter().cloned().chain(std::iter::repeat(Vec::new()))).collect();
    let mut objects = Vec::new();
    // Ordine delle tracce nell'area delle tracce; gli stereo diventano due oggetti.
    for t in p.tracks.iter().filter(|t| t.output == Output::Object) {
        let stereo = crate::surround::source_kind(t) == crate::surround::SrcKind::Stereo;
        for k in 0..if stereo { 2 } else { 1 } {
            let samples = cap.objects.iter().find(|o| o.0 == t.id && o.1 == k).map(|o| o.2.clone()).unwrap_or_default();
            let name = if stereo { format!("{} {}", t.name, if k == 0 { "L" } else { "R" }) } else { t.name.clone() };
            objects.push(AdmObject { name, samples, blocks: object_blocks(p, t, k, stereo, start, end), binaural: t.surround.binaural });
        }
    }
    AdmFile { sample_rate: sr, name: p.name.clone(), bed, objects, atmos: Some(p.surround.atmos.clone()) }
}

/// Automazione 3D Object Panner ricavata dai blocchi (Crea progetto da ADM BWF).
pub fn blocks_to_automation(p: &Project, blocks: &[AdmBlock]) -> (ObjPos, Vec<crate::mix::AutoLane>) {
    let mut pos = ObjPos::default();
    if let Some(b) = blocks.first() {
        pos.x = b.pos[0];
        pos.y = b.pos[1];
        pos.z = b.pos[2];
        pos.size = b.size;
    }
    if blocks.len() < 2 {
        return (pos, Vec::new());
    }
    let mut lanes: Vec<crate::mix::AutoLane> = (9..13u8).map(|i| crate::mix::AutoLane { param: AutoParam::Spatial(i), points: Vec::new() }).collect();
    for b in blocks {
        // La posizione del blocco si raggiunge alla fine della sua durata (o subito con jumpPosition).
        let at = if b.jump { b.rtime } else { b.rtime + b.duration };
        let tick = p.seconds_to_tick(at).round().max(0.0) as u64;
        for (l, v) in lanes.iter_mut().zip([b.pos[0], b.pos[1], b.pos[2], b.size]) {
            l.points.push(crate::mix::AutoPoint { tick, value: v, curve: 0.0, step: false });
        }
    }
    for l in lanes.iter_mut() {
        l.points.sort_by_key(|p| p.tick);
        l.points.dedup_by_key(|p| p.tick);
    }
    (pos, lanes)
}

/// Traccia da creare importando un ADM BWF.
#[derive(Clone, Debug)]
pub struct AdmTrack {
    pub name: String,
    pub samples: Vec<f32>,
    pub output: Output,
    pub surround: TrackSurround,
    pub automation: Vec<crate::mix::AutoLane>,
}

/// Configurazione del nuovo progetto (File ▸ Importa ▸ Crea progetto da ADM BWF…): Spatial
/// Audio Dolby Atmos con il formato del letto d'origine, solo il plug-in Dolby Atmos sul master,
/// downmix e trim del file; il letto diventa una traccia mono per canale (uscita Surround,
/// puntata sul proprio altoparlante; LFE solo sull'LFE), ogni oggetto una traccia mono Object
/// con l'automazione delle posizioni; volumi a 0 dB. I file audio li scrive l'interfaccia.
pub fn import_plan(p: &mut Project, f: &AdmFile) -> Vec<AdmTrack> {
    crate::surround::set_spatial(p, crate::surround::SpatialAudio::DolbyAtmos);
    p.surround.format = f.bed_format();
    p.surround.master_inserts = vec![crate::surround::SurInsert { fx: crate::surround::SurFx::DolbyAtmos, bypass: false }];
    if let Some(a) = &f.atmos {
        p.surround.atmos = a.clone();
    }
    if f.sample_rate > 0 {
        p.settings.sample_rate = f.sample_rate;
    }
    if !f.name.is_empty() {
        p.name = f.name.clone();
    }
    let bed = crate::lang::tx("Letto", "Bed");
    let mut out = Vec::new();
    for (s, samples) in &f.bed {
        let mut ts = TrackSurround::default();
        if *s == Spk::Lfe {
            for x in crate::surround::ALL_SPK {
                if x != Spk::Lfe {
                    ts.toggle_speaker(x);
                }
            }
            ts.lfe_db = 0.0;
        } else {
            ts.angle = s.az();
            ts.elevation = if s.is_top() { 90.0 } else { 0.0 };
        }
        out.push(AdmTrack { name: format!("{bed} {}", s.label()), samples: samples.clone(), output: Output::Surround, surround: ts, automation: Vec::new() });
    }
    for o in &f.objects {
        let (pos, lanes) = blocks_to_automation(p, &o.blocks);
        let ts = TrackSurround { obj: pos, binaural: o.binaural, ..Default::default() };
        out.push(AdmTrack { name: o.name.clone(), samples: o.samples.clone(), output: Output::Object, surround: ts, automation: lanes });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn andata_e_ritorno() {
        let n = 4800;
        let sine: Vec<f32> = (0..n).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
        let mut atmos = AtmosSettings::default();
        atmos.downmix51 = crate::surround::Downmix51::ProLogicIIx;
        atmos.trims[2].manual = true;
        atmos.trims[2].height_db = -6.0;
        let f = AdmFile {
            sample_rate: 48000,
            name: "Prova".into(),
            bed: SurroundFormat::F712.speakers().iter().map(|s| (*s, if *s == Spk::C { sine.clone() } else { vec![0.0; n] })).collect(),
            objects: vec![AdmObject { name: "Voce".into(), samples: sine.clone(), blocks: vec![AdmBlock { rtime: 0.0, duration: 0.05, pos: [-0.5, 0.2, 0.7], size: 0.3, jump: true }, AdmBlock { rtime: 0.05, duration: 0.05, pos: [0.5, -1.0, 0.0], size: 0.0, jump: false }], binaural: BinauralMode::Far }],
            atmos: Some(atmos.clone()),
        };
        let dir = std::env::temp_dir().join(format!("sonora_adm_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.wav");
        write(&path, &f).unwrap();
        let g = read(&path).unwrap();
        assert_eq!(g.sample_rate, 48000);
        assert_eq!(g.name, "Prova");
        assert_eq!(g.bed.len(), 10);
        assert_eq!(g.bed_format(), SurroundFormat::F712);
        let c = &g.bed.iter().find(|b| b.0 == Spk::C).unwrap().1;
        assert!((c[100] - sine[100]).abs() < 1e-4);
        assert_eq!(g.objects.len(), 1);
        assert_eq!(g.objects[0].name, "Voce");
        assert_eq!(g.objects[0].binaural, BinauralMode::Far);
        assert_eq!(g.objects[0].blocks.len(), 2);
        assert!((g.objects[0].blocks[0].pos[2] - 0.7).abs() < 1e-4);
        assert!((g.objects[0].blocks[1].rtime - 0.05).abs() < 1e-4);
        assert_eq!(g.atmos.as_ref().unwrap(), &atmos);
        // Hound legge i primi canali (file WAVE normale).
        let r = hound::WavReader::open(&path).unwrap();
        assert_eq!(r.spec().channels, 11);
        // Piano d'importazione: 10 tracce letto + 1 oggetto.
        let mut p = Project::default();
        let plan = import_plan(&mut p, &g);
        assert_eq!(plan.len(), 11);
        assert_eq!(p.surround.format, SurroundFormat::F712);
        assert_eq!(p.surround.atmos.downmix51, crate::surround::Downmix51::ProLogicIIx);
        let lfe = plan.iter().find(|t| t.name.ends_with("LFE")).unwrap();
        assert!(!lfe.surround.speaker_on(Spk::C) && lfe.surround.lfe_db == 0.0);
        assert_eq!(plan[10].output, Output::Object);
        assert!((plan[10].surround.obj.z - 0.7).abs() < 1e-4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tempi() {
        assert_eq!(tc(3723.25), "01:02:03.25000");
        assert!((parse_tc("01:02:03.25000") - 3723.25).abs() < 1e-9);
        assert!((parse_tc("00:00:01.00000S48000") - 1.0).abs() < 1e-9);
    }

    #[test]
    fn automazione_degli_oggetti() {
        let mut p = Project::default();
        let id = p.add_track(crate::model::InstrumentKind::Audio);
        let t = p.track_mut(id).unwrap();
        t.output = Output::Object;
        t.automation.push(crate::mix::AutoLane { param: AutoParam::Spatial(9), points: vec![crate::mix::AutoPoint { tick: 0, value: -1.0, curve: 0.0, step: false }, crate::mix::AutoPoint { tick: crate::PPQ * 4, value: 1.0, curve: 0.0, step: false }] });
        let t = p.track(id).unwrap().clone();
        let b = object_blocks(&p, &t, 0, false, 0, crate::PPQ * 8);
        assert_eq!(b.len(), 3);
        assert!((b[0].pos[0] + 1.0).abs() < 1e-4);
        assert!((b[1].pos[0] - 1.0).abs() < 1e-4);
        assert!((b[2].pos[0] - 1.0).abs() < 1e-4);
        let (pos, lanes) = blocks_to_automation(&p, &b);
        assert!((pos.x + 1.0).abs() < 1e-4);
        assert_eq!(lanes.len(), 4);
        assert_eq!(lanes[0].points.len(), 3);
        assert_eq!(lanes[0].points[1].tick, crate::PPQ * 4);
    }
}
