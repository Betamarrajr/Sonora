//! File ▸ Esporta ▸ Progetto come file AAF… (Advanced Authoring Format, standard aperto).
//!
//! Come in Logic: si esportano solo le regioni audio; i file vanno in una cartella "Audio Files"
//! accanto al file .AAF, divisi in WAVE mono .L/.R, e l'AAF li richiama con un NetworkLocator.
//! Il file parte da un modello vuoto (`assets/aaf_template.aaf`, generato con pyaaf2: contiene
//! solo le definizioni standard del formato) a cui si aggiungono i mob del progetto.

use crate::app::SonoraApp;
use eframe::egui::{self, RichText};
use engine::lang::tx;
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

const TEMPLATE: &[u8] = include_bytes!("../assets/aaf_template.aaf");

/// Indici della tabella "referenced properties" del modello (riferimenti deboli).
const TAG_DATADEFS: u16 = 2;
const TAG_CONTAINERDEFS: u16 = 3;
/// Definizione dei dati "Sound" e contenitore "AAF" (chiavi AUID come memorizzate nel file).
const DATADEF_SOUND: [u8; 16] = [0x02, 0x02, 0x03, 0x01, 0x00, 0x02, 0x00, 0x00, 0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x01];
const CONTAINER_AAF: [u8; 16] = [0x71, 0xb5, 0x13, 0x43, 0xba, 0xd8, 0xd2, 0x11, 0x80, 0x9b, 0x00, 0x60, 0x08, 0x14, 0x3e, 0x6f];

// Classi (byte alto del terzo campo dell'AUID 0D010101-0101-xx00-060E-2B3402060101).
const C_COMPOSITION: u8 = 0x35;
const C_MASTER: u8 = 0x36;
const C_SOURCE: u8 = 0x37;
const C_SLOT: u8 = 0x3B;
const C_SEQUENCE: u8 = 0x0F;
const C_FILLER: u8 = 0x09;
const C_CLIP: u8 = 0x11;
const C_WAVE: u8 = 0x2C;
const C_NETLOC: u8 = 0x32;

/// Un file esportato (mono).
#[derive(Clone, Debug)]
pub struct AafFile {
    pub name: String,
    pub url: String,
    pub frames: u64,
    pub summary: Vec<u8>,
}

/// Una clip su una traccia della composizione (tutti i valori in campioni).
#[derive(Clone, Debug)]
pub struct AafClip {
    pub file: usize,
    pub start: u64,
    pub offset: u64,
    pub len: u64,
}

#[derive(Clone, Debug)]
pub struct AafSlot {
    pub name: String,
    pub clips: Vec<AafClip>,
}

fn u16s(s: &str) -> Vec<u8> {
    s.encode_utf16().chain(std::iter::once(0)).flat_map(|c| c.to_le_bytes()).collect()
}

fn weak(tag: u16, key: &[u8; 16]) -> Vec<u8> {
    let mut v = tag.to_le_bytes().to_vec();
    v.extend_from_slice(&0x1b01u16.to_le_bytes());
    v.push(16);
    v.extend_from_slice(key);
    v
}

fn rational(n: i32, d: i32) -> Vec<u8> {
    [n.to_le_bytes(), d.to_le_bytes()].concat()
}

fn timestamp() -> Vec<u8> {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let z = (secs / 86400) as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    let s = secs % 86400;
    let mut v = (year as u16).to_le_bytes().to_vec();
    v.extend_from_slice(&[month as u8, day as u8, (s / 3600) as u8, (s / 60 % 60) as u8, (s % 60) as u8, 0]);
    v
}

/// Identificatore unico di un mob (UMID SMPTE con 16 byte casuali).
fn umid() -> Vec<u8> {
    let mut v = vec![0x06, 0x0a, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x05, 0x01, 0x01, 0x0f, 0x20, 0x13, 0x00, 0x00, 0x00];
    v.extend((0..16).map(|_| rand::random::<u8>()));
    v
}

/// Intestazione WAVE (riassunto del formato nel descrittore).
fn wave_summary(rate: u32, bits: u16, frames: u64) -> Vec<u8> {
    let bps = bits as u32 / 8;
    let data = frames as u32 * bps;
    let mut v = b"RIFF".to_vec();
    v.extend_from_slice(&(36 + data).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&(if bits == 32 { 3u16 } else { 1 }).to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&rate.to_le_bytes());
    v.extend_from_slice(&(rate * bps).to_le_bytes());
    v.extend_from_slice(&(bps as u16).to_le_bytes());
    v.extend_from_slice(&bits.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data.to_le_bytes());
    v
}

pub fn file_url(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let enc: String = s
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"/-_.~:".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    if enc.starts_with('/') { format!("file://{enc}") } else { format!("file:///{enc}") }
}

struct W {
    cf: cfb::CompoundFile<std::fs::File>,
}

type Props = Vec<(u16, u16, Vec<u8>)>;

impl W {
    fn obj(&mut self, path: &str, class: u8, props: &Props) -> Result<(), String> {
        let e = |e: std::io::Error| e.to_string();
        self.cf.create_storage(path).map_err(e)?;
        let clsid = uuid::Uuid::from_fields(0x0D010101, 0x0101, (class as u16) << 8, &[0x06, 0x0e, 0x2b, 0x34, 0x02, 0x06, 0x01, 0x01]);
        self.cf.set_storage_clsid(path, clsid).map_err(e)?;
        self.props(path, props)
    }

    fn props(&mut self, path: &str, props: &Props) -> Result<(), String> {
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
        self.stream(&format!("{path}/properties"), &b)
    }

    fn stream(&mut self, path: &str, data: &[u8]) -> Result<(), String> {
        let mut s = self.cf.create_stream(path).map_err(|e| e.to_string())?;
        s.write_all(data).map_err(|e| e.to_string())
    }

    fn vec_index(&mut self, path: &str, n: u32) -> Result<(), String> {
        let mut b = Vec::new();
        b.extend(n.to_le_bytes());
        b.extend(n.to_le_bytes());
        b.extend(u32::MAX.to_le_bytes());
        for k in 0..n {
            b.extend(k.to_le_bytes());
        }
        self.stream(&format!("{path} index"), &b)
    }

    /// Slot di un mob con una sequenza (o una sola clip) di dati audio.
    fn slot(&mut self, path: &str, id: u32, name: &str, rate: u32, comps: &[(u64, Option<(Vec<u8>, u32, u64)>)]) -> Result<(), String> {
        let mut p: Props = vec![(0x4801, 0x82, id.to_le_bytes().to_vec())];
        if !name.is_empty() {
            p.push((0x4802, 0x82, u16s(name)));
        }
        p.extend([(0x4b02, 0x82, 0i64.to_le_bytes().to_vec()), (0x4b01, 0x82, rational(rate as i32, 1)), (0x4803, 0x22, u16s("Segment-4803"))]);
        self.obj(path, C_SLOT, &p)?;
        let seg = format!("{path}/Segment-4803");
        let total: u64 = comps.iter().map(|c| c.0).sum();
        self.obj(&seg, C_SEQUENCE, &vec![(0x0201, 0x02, weak(TAG_DATADEFS, &DATADEF_SOUND)), (0x0202, 0x82, (total as i64).to_le_bytes().to_vec()), (0x1001, 0x32, u16s("Components-1001"))])?;
        self.vec_index(&format!("{seg}/Components-1001"), comps.len() as u32)?;
        for (k, (len, src)) in comps.iter().enumerate() {
            let cp = format!("{seg}/Components-1001{{{k:x}}}");
            let mut p: Props = vec![(0x0201, 0x02, weak(TAG_DATADEFS, &DATADEF_SOUND)), (0x0202, 0x82, (*len as i64).to_le_bytes().to_vec())];
            match src {
                Some((sid, sslot, start)) => {
                    p.push((0x1201, 0x82, (*start as i64).to_le_bytes().to_vec()));
                    p.push((0x1101, 0x82, sid.clone()));
                    p.push((0x1102, 0x82, sslot.to_le_bytes().to_vec()));
                    self.obj(&cp, C_CLIP, &p)?;
                }
                None => self.obj(&cp, C_FILLER, &p)?,
            }
        }
        Ok(())
    }

    fn mob(&mut self, path: &str, class: u8, id: &[u8], name: &str, extra: Props) -> Result<(), String> {
        let ts = timestamp();
        let mut p: Props = vec![(0x4402, 0x82, u16s(name)), (0x4401, 0x82, id.to_vec()), (0x4405, 0x82, ts.clone()), (0x4404, 0x82, ts), (0x4403, 0x32, u16s("Slots-4403"))];
        p.extend(extra);
        self.obj(path, class, &p)?;
        self.vec_index(&format!("{path}/Slots-4403"), 1)
    }
}

/// Scrive il file AAF: composizione con le tracce, un master mob e un source mob per ogni file.
pub fn write_aaf(path: &Path, name: &str, rate: u32, files: &[AafFile], slots: &[AafSlot]) -> Result<(), String> {
    std::fs::write(path, TEMPLATE).map_err(|e| e.to_string())?;
    let cf = cfb::open_rw(path).map_err(|e| e.to_string())?;
    let mut w = W { cf };
    let mobs = "/Header-2/Content-3b03/Mobs-1901";
    // Il modello non deve contenere mob: si tolgono eventuali resti.
    let old: Vec<String> = w.cf.read_storage("/Header-2/Content-3b03").map_err(|e| e.to_string())?.filter(|e| e.is_storage() && e.name().starts_with("Mobs-1901{")).map(|e| e.path().to_string_lossy().into_owned()).collect();
    for p in old {
        w.cf.remove_storage_all(&p).map_err(|e| e.to_string())?;
    }
    let mut keys: Vec<Vec<u8>> = Vec::new();
    let mut masters = Vec::new();
    for f in files {
        // Source mob del file.
        let sid = umid();
        let sp = format!("{mobs}{{{:x}}}", keys.len());
        w.mob(&sp, C_SOURCE, &sid, &f.name, vec![(0x4701, 0x22, u16s("EssenceDescription-4701"))])?;
        let dp = format!("{sp}/EssenceDescription-4701");
        w.obj(
            &dp,
            C_WAVE,
            &vec![
                (0x3001, 0x82, rational(rate as i32, 1)),
                (0x3002, 0x82, (f.frames as i64).to_le_bytes().to_vec()),
                (0x3801, 0x82, f.summary.clone()),
                (0x3004, 0x02, weak(TAG_CONTAINERDEFS, &CONTAINER_AAF)),
                (0x2f01, 0x32, u16s("Locator-2f01")),
            ],
        )?;
        w.vec_index(&format!("{dp}/Locator-2f01"), 1)?;
        w.obj(&format!("{dp}/Locator-2f01{{0}}"), C_NETLOC, &vec![(0x4001, 0x82, u16s(&f.url))])?;
        w.slot(&format!("{sp}/Slots-4403{{0}}"), 1, "", rate, &[(f.frames, Some((vec![0u8; 32], 0, 0)))])?;
        keys.push(sid.clone());
        // Master mob che rimanda al file.
        let mid = umid();
        let mp = format!("{mobs}{{{:x}}}", keys.len());
        w.mob(&mp, C_MASTER, &mid, &f.name, Vec::new())?;
        w.slot(&format!("{mp}/Slots-4403{{0}}"), 1, "", rate, &[(f.frames, Some((sid, 1, 0)))])?;
        keys.push(mid.clone());
        masters.push(mid);
    }
    // Composizione.
    let cid = umid();
    let cp = format!("{mobs}{{{:x}}}", keys.len());
    let ts = timestamp();
    w.obj(&cp, C_COMPOSITION, &vec![(0x4402, 0x82, u16s(name)), (0x4401, 0x82, cid.clone()), (0x4405, 0x82, ts.clone()), (0x4404, 0x82, ts), (0x4403, 0x32, u16s("Slots-4403"))])?;
    w.vec_index(&format!("{cp}/Slots-4403"), slots.len() as u32)?;
    for (k, s) in slots.iter().enumerate() {
        let mut comps = Vec::new();
        let mut pos = 0u64;
        let mut clips = s.clips.clone();
        clips.sort_by_key(|c| c.start);
        for c in clips {
            if c.start < pos || c.len == 0 {
                continue;
            }
            if c.start > pos {
                comps.push((c.start - pos, None));
            }
            comps.push((c.len, Some((masters[c.file].clone(), 1, c.offset))));
            pos = c.start + c.len;
        }
        w.slot(&format!("{cp}/Slots-4403{{{k:x}}}"), k as u32 + 1, &s.name, rate, &comps)?;
    }
    keys.push(cid);
    // Indice dell'insieme dei mob (chiave: MobID).
    let mut idx = Vec::new();
    idx.extend((keys.len() as u32).to_le_bytes());
    idx.extend((keys.len() as u32).to_le_bytes());
    idx.extend(u32::MAX.to_le_bytes());
    idx.extend(0x4401u16.to_le_bytes());
    idx.push(32);
    for (k, key) in keys.iter().enumerate() {
        idx.extend((k as u32).to_le_bytes());
        idx.extend(1u32.to_le_bytes());
        idx.extend(key);
    }
    w.stream(&format!("{mobs} index"), &idx)?;
    w.cf.flush().map_err(|e| e.to_string())
}

/// Finestra "Salva il file AAF come:" con le impostazioni dei file audio.
#[derive(Clone, Debug)]
pub struct AafDialog {
    pub name: String,
    pub rate: u32,
    pub bits: u16,
    pub dither: u8,
    /// Nessuna regione audio: solo l'avviso.
    pub nothing: bool,
}

const RATES: [u32; 6] = [44100, 48000, 88200, 96000, 176400, 192000];

impl SonoraApp {
    pub fn open_aaf_export(&mut self) {
        let any = self.project.tracks.iter().any(|t| t.regions.iter().any(|r| r.audio.is_some()));
        self.aaf_dialog = Some(AafDialog { name: self.project.name.clone(), rate: 48000, bits: 16, dither: 0, nothing: !any });
    }

    /// Esporta: file audio divisi in "Audio Files" e il file .AAF.
    pub fn export_aaf(&mut self, d: &AafDialog, path: &Path) -> Result<usize, String> {
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default().join("Audio Files");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let rate = d.rate;
        let mut files: Vec<AafFile> = Vec::new();
        // Per ogni file sorgente: indici dei file mono scritti (uno o due canali).
        let mut written: HashMap<u64, Vec<usize>> = HashMap::new();
        let mut slots: Vec<AafSlot> = Vec::new();
        let project_path = self.path.clone();
        for t in &self.project.tracks {
            let regions: Vec<&engine::Region> = t.regions.iter().filter(|r| r.audio.is_some() && !r.muted).collect();
            if regions.is_empty() {
                continue;
            }
            let mut track_slots: Vec<AafSlot> = Vec::new();
            for r in regions {
                let c = r.audio.as_ref().unwrap();
                let Some(fref) = self.project.audio_file(c.file).cloned() else { continue };
                if !written.contains_key(&c.file) {
                    let data = match self.pool.files.get(&c.file) {
                        Some(l) => (*l.data).clone(),
                        None => engine::audiofile::decode_file(&crate::audiopool::resolve(&fref.path, project_path.as_deref()))?,
                    };
                    let factor = data.sample_rate as f64 / rate as f64;
                    let stem = crate::bounce::safe(Path::new(&fref.name).file_stem().map(|s| s.to_string_lossy().into_owned()).as_deref().unwrap_or("Audio"));
                    let suffixes: &[&str] = if data.channels.len() > 1 { &[".L", ".R"] } else { &[""] };
                    let mut ids = Vec::new();
                    for (ch, suf) in suffixes.iter().enumerate() {
                        let samples = if (factor - 1.0).abs() > 1e-9 { engine::flex::resample(&data.channels[ch], factor) } else { data.channels[ch].clone() };
                        let mut mono = engine::AudioData { sample_rate: rate, channels: vec![samples] };
                        engine::render::dither(&mut mono, d.bits, d.dither);
                        let fname = format!("{stem}{suf}.wav");
                        let fp = dir.join(&fname);
                        engine::render::write_audio(&fp, &mono, engine::render::FileFormat::Wav, d.bits)?;
                        let frames = mono.frames() as u64;
                        ids.push(files.len());
                        files.push(AafFile { name: fname, url: file_url(&fp), frames, summary: wave_summary(rate, d.bits, frames) });
                    }
                    written.insert(c.file, ids);
                }
                let ids = written[&c.file].clone();
                let factor = fref.sample_rate.max(1) as f64 / rate as f64;
                let start = (self.project.tick_to_seconds(r.start as f64) * rate as f64).round() as u64;
                let end = (self.project.tick_to_seconds(r.end() as f64) * rate as f64).round() as u64;
                let offset = (c.offset as f64 / factor).round() as u64;
                let len = ((c.frames as f64 / factor).round() as u64).min(end.saturating_sub(start)).max(1);
                while track_slots.len() < ids.len() {
                    let suf = match (ids.len(), track_slots.len()) {
                        (1, _) => String::new(),
                        (_, 0) => " -L".into(),
                        _ => " -R".into(),
                    };
                    track_slots.push(AafSlot { name: format!("{}{suf}", t.name), clips: Vec::new() });
                }
                for (k, id) in ids.iter().enumerate() {
                    track_slots[k].clips.push(AafClip { file: *id, start, offset, len });
                }
            }
            slots.extend(track_slots);
        }
        if files.is_empty() {
            return Err(tx("Niente da esportare", "Nothing to export").into());
        }
        write_aaf(path, &d.name, rate, &files, &slots)?;
        Ok(files.len())
    }
}

pub fn dialog(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut d) = app.aaf_dialog.take() else { return };
    let mut keep = true;
    let mut go = false;
    if d.nothing {
        egui::Window::new("Sonora").collapsible(false).resizable(false).title_bar(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(tx(
                "Niente da esportare. Il progetto non contiene regioni audio oppure non è attivo alcun driver audio.",
                "There's nothing to export. Either the project contains no audio regions, or no audio driver is active!",
            ));
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    keep = false;
                }
            });
        });
        if keep {
            app.aaf_dialog = Some(d);
        }
        return;
    }
    egui::Window::new(tx("Salva il file AAF come:", "Save AAF file as:")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(tx("Salva come:", "Save As:"));
            ui.text_edit_singleline(&mut d.name);
        });
        ui.add_space(6.0);
        ui.label(RichText::new(tx("Impostazioni esportazione file audio:", "Audio File Export Settings:")).strong());
        egui::Grid::new("aaf_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label(tx("Frequenza di campionamento:", "Sample Rate:"));
            egui::ComboBox::from_id_salt("aaf_rate").selected_text(format!("{} kHz", d.rate as f32 / 1000.0)).show_ui(ui, |ui| {
                for r in RATES {
                    crate::theme::sel_value(ui, &mut d.rate, r, format!("{} kHz", r as f32 / 1000.0));
                }
            });
            ui.end_row();
            ui.label(tx("Profondità bit:", "Bit Depth:"));
            egui::ComboBox::from_id_salt("aaf_bits").selected_text(format!("{}-bit", d.bits)).show_ui(ui, |ui| {
                for b in [16u16, 24] {
                    crate::theme::sel_value(ui, &mut d.bits, b, format!("{b}-bit"));
                }
            });
            ui.end_row();
            ui.label(tx("Tipo di file:", "File Type:"));
            egui::ComboBox::from_id_salt("aaf_type").selected_text("WAVE").show_ui(ui, |ui| {
                let _ = crate::theme::sel_label(ui, true, "WAVE");
            });
            ui.end_row();
            ui.label(tx("Tipo di dithering:", "Dither Type:"));
            let labels = crate::bounceproj::dither_labels();
            egui::ComboBox::from_id_salt("aaf_dither").selected_text(labels[d.dither as usize % 4]).show_ui(ui, |ui| {
                for (k, l) in labels.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut d.dither, k as u8, *l);
                }
            });
            ui.end_row();
        });
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::theme::btn(ui, RichText::new(tx("Salva", "Save")).strong()).clicked() {
                go = true;
            }
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                keep = false;
            }
        });
    });
    if go {
        let name = format!("{}.AAF", crate::bounce::safe(&d.name));
        if let Some(mut p) = crate::ctlsurf::file_dialog().add_filter("AAF", &["AAF", "aaf"]).set_file_name(name).save_file() {
            if p.extension().is_none() {
                p.set_extension("AAF");
            }
            app.status = match app.export_aaf(&d, &p) {
                Ok(n) => engine::tf!("Esportato {} ({n} file audio)", "Exported {} ({n} audio files)", p.display()),
                Err(e) => engine::tf!("Operazione non riuscita: {e}", "Operation failed: {e}"),
            };
        }
        return;
    }
    if keep {
        app.aaf_dialog = Some(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'AAF scritto si rilegge con l'importatore di Sonora e riporta tracce e clip.
    #[test]
    fn aaf_export_round_trip() {
        let dir = std::env::temp_dir().join("sonora_aaf_export");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("a.L.wav");
        let mono = engine::AudioData { sample_rate: 48000, channels: vec![vec![0.1; 96000]] };
        engine::render::write_audio(&wav, &mono, engine::render::FileFormat::Wav, 16).unwrap();
        let files = vec![AafFile { name: "a.L.wav".into(), url: file_url(&wav), frames: 96000, summary: wave_summary(48000, 16, 96000) }];
        let slots = vec![AafSlot { name: "Voce -L".into(), clips: vec![AafClip { file: 0, start: 48000, offset: 24000, len: 48000 }] }];
        let path = dir.join("Test.AAF");
        write_aaf(&path, "Test", 48000, &files, &slots).unwrap();
        let t = crate::importers::parse_aaf(&path).unwrap();
        assert_eq!(t.name, "Test");
        assert_eq!(t.tracks.len(), 1);
        assert_eq!(t.tracks[0].name, "Voce -L");
        let c = &t.tracks[0].clips[0];
        assert!((c.start - 1.0).abs() < 1e-9 && (c.src_offset - 0.5).abs() < 1e-9 && (c.dur - 1.0).abs() < 1e-9);
        assert_eq!(c.path, wav);
        if let Ok(out) = std::env::var("SONORA_AAF_OUT") {
            std::fs::copy(&path, out).unwrap();
        }
    }

    /// Le tabelle dei riferimenti deboli del modello sono quelle usate dal writer.
    #[test]
    fn template_reference_table() {
        let mut cf = cfb::CompoundFile::open(std::io::Cursor::new(TEMPLATE.to_vec())).unwrap();
        let mut b = Vec::new();
        use std::io::Read;
        cf.open_stream("/referenced properties").unwrap().read_to_end(&mut b).unwrap();
        let pids: Vec<u16> = b[7..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let paths: Vec<&[u16]> = pids.split(|p| *p == 0).collect();
        assert_eq!(paths[TAG_DATADEFS as usize], &[0x0002, 0x3b04, 0x2605]);
        assert_eq!(paths[TAG_CONTAINERDEFS as usize], &[0x0002, 0x3b04, 0x2608]);
    }
}
