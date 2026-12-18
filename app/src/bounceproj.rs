//! File ▸ Esegui il bounce ▸ Progetto o sezione… (⌘B / Ctrl+B): finestra
//! "Esegui il bounce di "Output 1-2"" come in Logic, con le destinazioni Non compresso, MP3 e
//! M4A: AAC (codificatori di Windows), l'intervallo Inizio/Fine e la normalizzazione.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText};
use engine::lang::tx;
use engine::render::{FileFormat, RenderOpts};
use std::path::{Path, PathBuf};

pub const RATES: [u32; 6] = [44100, 48000, 88200, 96000, 176400, 192000];
const MP3_MONO: [u32; 8] = [32, 40, 48, 56, 64, 80, 96, 112];

#[derive(Clone, Debug)]
pub struct ProjectBounce {
    /// Riga selezionata nella lista Destinazione: 0 Non compresso, 1 MP3, 2 M4A, 3 CD/DVD.
    pub row: u8,
    pub pcm: bool,
    pub mp3: bool,
    pub aac: bool,
    pub start: u64,
    pub end: u64,
    pub start_txt: String,
    pub end_txt: String,
    /// 0 Automatica, 1 Offline, 2 In tempo reale.
    pub mode: u8,
    pub second_cycle: bool,
    pub tail: bool,
    pub tempo_info: bool,
    /// 0 Non attiva, 1 Solo protezione contro sovraccarico, 2 Attiva.
    pub normalize: u8,
    pub file_type: FileFormat,
    pub bits: u16,
    pub rate: u32,
    /// Formato: false Interlacciato, true Diviso.
    pub split: bool,
    pub dither: u8,
    pub add_to_project: bool,
    pub mp3_mono: u32,
    pub mp3_stereo: u32,
    pub mp3_vbr: bool,
    pub mp3_quality: u8,
    pub mp3_best: bool,
    pub mp3_filter: bool,
    /// 0 Stereo compatto (joint), 1 Stereo normale.
    pub mp3_stereo_mode: u8,
    pub mp3_id3: bool,
    pub id3_open: bool,
    pub id3: [String; 4],
    pub aac_rate: u32,
    pub aac_vbr: bool,
    /// Bounce surround: un file multicanale (o diviso) con i canali del canale surround master.
    pub surround: bool,
    /// Il progetto è surround (casella attiva).
    pub surround_ok: bool,
}

impl ProjectBounce {
    pub fn new(app: &SonoraApp) -> Self {
        let p = &app.project;
        let (start, end) = if p.loop_enabled && p.loop_end > p.loop_start { (p.loop_start, p.loop_end) } else { (0, p.song_end.max(p.end_tick()).max(engine::PPQ)) };
        ProjectBounce {
            row: 0,
            pcm: true,
            mp3: false,
            aac: false,
            start,
            end,
            start_txt: p.format_position(start),
            end_txt: p.format_position(end),
            mode: 0,
            second_cycle: false,
            tail: false,
            tempo_info: true,
            normalize: 2,
            // Logic propone AIFF; su Windows il formato di riferimento è WAVE.
            file_type: FileFormat::Wav,
            bits: 24,
            rate: if RATES.contains(&app.audio.sample_rate) { app.audio.sample_rate } else { 48000 },
            split: false,
            dither: 0,
            add_to_project: false,
            mp3_mono: 80,
            mp3_stereo: 160,
            mp3_vbr: false,
            mp3_quality: 4,
            mp3_best: true,
            mp3_filter: true,
            mp3_stereo_mode: 0,
            mp3_id3: false,
            id3_open: false,
            // Artista e album da Impostazioni ▸ Informazioni personali.
            id3: [p.name.clone(), app.prefs.artist.clone(), app.prefs.album.clone(), String::new()],
            aac_rate: 128,
            aac_vbr: false,
            surround: engine::surround::is_surround(p) && engine::surround::output_layout(p).len() > 2,
            surround_ok: engine::surround::is_surround(p),
        }
    }

    fn secs(&self, app: &SonoraApp) -> f64 {
        (app.project.tick_to_seconds(self.end as f64) - app.project.tick_to_seconds(self.start as f64)).max(0.0)
    }

    /// Spazio richiesto in byte.
    fn bytes(&self, app: &SonoraApp) -> f64 {
        let s = self.secs(app);
        let mut b = 0.0;
        if self.pcm {
            let ch = if self.surround && self.surround_ok { engine::surround::output_layout(&app.project).len().max(2) } else { 2 };
            b += s * self.rate as f64 * ch as f64 * (self.bits as f64 / 8.0);
        }
        if self.mp3 {
            b += s * self.mp3_stereo as f64 * 125.0;
        }
        if self.aac {
            b += s * self.aac_rate as f64 * 125.0;
        }
        b
    }
}

pub fn dither_labels() -> [&'static str; 4] {
    [tx("Nessuno", "None"), tx("POW-R #1 (dithering)", "POW-r #1 (Dithering)"), tx("POW-R #2 (noise shaping)", "POW-r #2 (Noise Shaping)"), tx("POW-R #3 (noise shaping)", "POW-r #3 (Noise Shaping)")]
}

fn combo<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, v: &mut T, items: &[(T, String)], width: f32) {
    let cur = items.iter().find(|i| i.0 == *v).map(|i| i.1.clone()).unwrap_or_default();
    egui::ComboBox::from_id_salt(id).width(width).selected_text(cur).show_ui(ui, |ui| {
        for (val, l) in items {
            crate::theme::sel_value(ui, v, *val, l);
        }
    });
}

/// Campo posizione (battuta battito divisione tick) con le frecce per spostarsi di una battuta.
fn pos_field(ui: &mut egui::Ui, app: &SonoraApp, txt: &mut String, tick: &mut u64) {
    ui.horizontal(|ui| {
        if ui.small_button("⌄").clicked() {
            let b = app.project.bar_at(tick.saturating_sub(1));
            *tick = if b.start < *tick { b.start } else { 0 };
            *txt = app.project.format_position(*tick);
        }
        let r = ui.add(egui::TextEdit::singleline(txt).desired_width(110.0).align(egui::Align2::CENTER_CENTER).font(egui::TextStyle::Monospace));
        if r.lost_focus() {
            if let Some(t) = crate::windows::parse_position(&app.project, txt) {
                *tick = t;
            }
            *txt = app.project.format_position(*tick);
        }
        if ui.small_button("▴").clicked() {
            *tick = app.project.bar_at(*tick).end();
            *txt = app.project.format_position(*tick);
        }
    });
}

impl SonoraApp {
    pub fn open_project_bounce(&mut self) {
        let mut d = match self.proj_bounce_last.clone() {
            Some(prev) => prev,
            None => ProjectBounce::new(self),
        };
        // Intervallo: il ciclo se attivo, altrimenti tutto il progetto (come in Logic).
        let fresh = ProjectBounce::new(self);
        d.start = fresh.start;
        d.end = fresh.end;
        d.start_txt = fresh.start_txt;
        d.end_txt = fresh.end_txt;
        d.id3_open = false;
        d.surround_ok = fresh.surround_ok;
        if !d.surround_ok {
            d.surround = false;
        }
        self.proj_bounce = Some(d);
    }

    fn run_project_bounce(&mut self, d: &ProjectBounce) -> Result<String, String> {
        if !(d.pcm || d.mp3 || d.aac) {
            return Err(tx("Nessuna destinazione selezionata", "No destination selected").into());
        }
        if d.surround && d.surround_ok {
            if d.mp3 || d.aac {
                return Err(tx("Un bounce surround compresso (o stereo diviso) non è possibile.", "A compressed surround (or split stereo) bounce is not possible.").into());
            }
            let name = format!("{}.{}", crate::bounce::safe(&self.project.name), d.file_type.ext());
            let Some(path) = crate::ctlsurf::file_dialog().set_title(tx("Esegui il bounce", "Bounce")).set_file_name(name).save_file() else { return Ok(String::new()) };
            let path = path.with_extension(d.file_type.ext());
            let written = self.surround_bounce(&path, d.start, d.end.max(d.start + 1), d.tail, d.rate, d.split, d.file_type, d.bits, d.normalize, d.dither)?;
            if d.add_to_project {
                for f in &written {
                    self.pool.import(&mut self.project, f)?;
                }
            }
            let names: Vec<String> = written.iter().filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned())).collect();
            return Ok(engine::tf!("Bounce eseguito: {}", "Bounced: {}", names.join(", ")));
        }
        let first_ext = if d.pcm {
            d.file_type.ext()
        } else if d.mp3 {
            "mp3"
        } else {
            "m4a"
        };
        let name = format!("{}.{first_ext}", crate::bounce::safe(&self.project.name));
        let Some(path) = crate::ctlsurf::file_dialog().set_title(tx("Esegui il bounce", "Bounce")).set_file_name(name).save_file() else { return Ok(String::new()) };
        let base = path.with_extension("");
        // Rendering del mix all'uscita principale alla frequenza scelta.
        let cycle = self.project.loop_enabled && self.project.loop_end > self.project.loop_start;
        let second = d.second_cycle && cycle;
        let o = RenderOpts {
            tracks: self.project.tracks.iter().map(|t| t.id).collect(),
            start: d.start,
            end: d.end.max(d.start + 1),
            tail: d.tail || second,
            bypass_fx: false,
            vol_pan: true,
            multi_out: true,
            with_sends: true,
            regions: Vec::new(),
            master: true,
        };
        let rate = if d.pcm { d.rate } else { 48000 };
        let mut data = self.render_opts_sr(&o, rate);
        let body = ((self.project.tick_to_seconds(o.end as f64) - self.project.tick_to_seconds(o.start as f64)) * rate as f64).round() as usize;
        if second {
            // Secondo passaggio del ciclo: la coda del primo si somma all'inizio.
            for c in data.channels.iter_mut() {
                let tail: Vec<f32> = c.get(body..).map(|s| s.to_vec()).unwrap_or_default();
                for (i, v) in tail.iter().enumerate().take(body) {
                    c[i] += v;
                }
                if !d.tail {
                    c.truncate(body);
                }
            }
        }
        engine::render::normalize(&mut data, d.normalize);
        let mut done: Vec<PathBuf> = Vec::new();
        if d.pcm {
            let p = base.with_extension(d.file_type.ext());
            let mut out = data.clone();
            engine::render::dither(&mut out, d.bits, d.dither);
            let written = if d.split { engine::render::write_audio_split_ext(&p, &out, d.file_type, d.bits, [self.prefs.stereo_ext[0].as_str(), self.prefs.stereo_ext[1].as_str()])? } else {
                engine::render::write_audio(&p, &out, d.file_type, d.bits)?;
                vec![p.clone()]
            };
            if d.tempo_info && d.file_type == FileFormat::Wav {
                let beats = (o.end - o.start) as f64 / engine::PPQ as f64;
                for f in &written {
                    let _ = write_acid(f, self.project.bpm as f32, beats, self.project.beats_per_bar as u16, self.project.beat_unit as u16);
                }
            }
            if d.add_to_project {
                for f in &written {
                    self.pool.import(&mut self.project, f)?;
                }
            }
            done.extend(written);
        }
        if d.mp3 || d.aac {
            // I codificatori accettano 44,1 e 48 kHz.
            let mut c = data.clone();
            if c.sample_rate != 44100 && c.sample_rate != 48000 {
                let f = c.sample_rate as f64 / 48000.0;
                c.channels = c.channels.iter().map(|ch| engine::flex::resample(ch, f)).collect();
                c.sample_rate = 48000;
            }
            if d.mp3 {
                let mut m = c.clone();
                if d.mp3_filter {
                    highpass_10hz(&mut m);
                }
                let p = base.with_extension("mp3");
                let kbps = if m.channels.len() > 1 { d.mp3_stereo } else { d.mp3_mono };
                crate::mfenc::encode(&p, &m, crate::mfenc::Codec::Mp3, kbps)?;
                if d.mp3_id3 {
                    crate::mfenc::write_id3(&p, &d.id3[0], &d.id3[1], &d.id3[2], &d.id3[3])?;
                }
                done.push(p);
            }
            if d.aac {
                let p = base.with_extension("m4a");
                crate::mfenc::encode(&p, &c, crate::mfenc::Codec::Aac, d.aac_rate)?;
                done.push(p);
            }
        }
        let names: Vec<String> = done.iter().filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned())).collect();
        Ok(engine::tf!("Bounce eseguito: {}", "Bounced: {}", names.join(", ")))
    }
}

/// Filtro passa-alto del secondo ordine a 10 Hz (Butterworth).
fn highpass_10hz(d: &mut engine::AudioData) {
    let w = std::f64::consts::TAU * 10.0 / d.sample_rate.max(1) as f64;
    let (s, c) = w.sin_cos();
    let a = s / std::f64::consts::SQRT_2;
    let (b0, b1, b2) = ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0);
    let (a0, a1, a2) = (1.0 + a, -2.0 * c, 1.0 - a);
    for ch in d.channels.iter_mut() {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0f64, 0.0, 0.0, 0.0);
        for v in ch.iter_mut() {
            let x = *v as f64;
            let y = (b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2) / a0;
            x2 = x1;
            x1 = x;
            y2 = y1;
            y1 = y;
            *v = y as f32;
        }
    }
}

/// Informazioni sul ritmo nel file WAVE (chunk "acid": tempo, battiti, metrica).
fn write_acid(path: &Path, bpm: f32, beats: f64, num: u16, den: u16) -> Result<(), String> {
    let mut b = std::fs::read(path).map_err(|e| e.to_string())?;
    if b.len() < 12 || &b[0..4] != b"RIFF" {
        return Ok(());
    }
    let mut chunk = b"acid".to_vec();
    chunk.extend_from_slice(&24u32.to_le_bytes());
    chunk.extend_from_slice(&0x02u32.to_le_bytes()); // flag: radice non impostata
    chunk.extend_from_slice(&60u16.to_le_bytes());
    chunk.extend_from_slice(&0x8000u16.to_le_bytes());
    chunk.extend_from_slice(&0f32.to_le_bytes());
    chunk.extend_from_slice(&(beats.round() as u32).to_le_bytes());
    chunk.extend_from_slice(&den.to_le_bytes());
    chunk.extend_from_slice(&num.to_le_bytes());
    chunk.extend_from_slice(&bpm.to_le_bytes());
    b.extend_from_slice(&chunk);
    let size = (b.len() - 8) as u32;
    b[4..8].copy_from_slice(&size.to_le_bytes());
    std::fs::write(path, b).map_err(|e| e.to_string())
}

fn dest_row(ui: &mut egui::Ui, row: &mut u8, k: u8, on: Option<&mut bool>, label: &str) {
    let selected = *row == k;
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 22.0), egui::Sense::click());
    if selected {
        ui.painter().rect_filled(rect, 0.0, theme::ACCENT);
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(6.0, 1.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    match on {
        Some(v) => {
            child.checkbox(v, "");
        }
        None => {
            child.add_enabled(false, egui::Checkbox::new(&mut false, ""));
        }
    }
    let col = if selected { egui::Color32::WHITE } else { theme::TEXT };
    child.label(RichText::new(label).color(col));
    if resp.clicked() {
        *row = k;
    }
}

pub fn dialog(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut d) = app.proj_bounce.take() else { return };
    let mut keep = true;
    let mut go = false;
    let cycle = app.project.loop_enabled && app.project.loop_end > app.project.loop_start;
    egui::Window::new(tx("Esegui il bounce di \"Output 1-2\"", "Bounce \"Output 1-2\"")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.horizontal_top(|ui| {
            // Colonna sinistra.
            ui.vertical(|ui| {
                ui.set_width(320.0);
                egui::Frame::new().stroke(egui::Stroke::new(1.0, theme::GRID_BAR)).show(ui, |ui| {
                    ui.set_width(318.0);
                    ui.vertical_centered(|ui| ui.label(RichText::new(tx("Destinazione", "Destination")).size(11.0).color(theme::TEXT_DIM)));
                    ui.spacing_mut().item_spacing.y = 0.0;
                    dest_row(ui, &mut d.row, 0, Some(&mut d.pcm), tx("Non compresso", "Uncompressed"));
                    dest_row(ui, &mut d.row, 1, Some(&mut d.mp3), "MP3");
                    dest_row(ui, &mut d.row, 2, Some(&mut d.aac), "M4A: AAC");
                    dest_row(ui, &mut d.row, 3, None, tx("Masterizza su CD/DVD", "Burn to CD / DVD"));
                });
                ui.add_space(8.0);
                egui::Grid::new("pb_left").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label(tx("Inizio:", "Start:"));
                    pos_field(ui, app, &mut d.start_txt, &mut d.start);
                    ui.end_row();
                    ui.label(tx("Fine:", "End:"));
                    pos_field(ui, app, &mut d.end_txt, &mut d.end);
                    ui.end_row();
                    ui.label(tx("Modalità:", "Mode:"));
                    combo(ui, "pb_mode", &mut d.mode, &[(0, tx("Automatica", "Automatic").into()), (1, "Offline".into()), (2, tx("In tempo reale", "Realtime").into())], 150.0);
                    ui.end_row();
                    ui.label("");
                    ui.vertical(|ui| {
                        if !cycle {
                            d.second_cycle = false;
                        }
                        ui.add_enabled(cycle, egui::Checkbox::new(&mut d.second_cycle, tx("Esegui il bounce del passaggio del 2° ciclo", "Bounce 2nd Cycle Pass")));
                        crate::theme::check_box(ui, &mut d.tail, tx("Includi coda audio", "Include Audio Tail"));
                        crate::theme::check_box(ui, &mut d.tempo_info, tx("Includi informazioni sul ritmo", "Include Tempo Information"));
                    });
                    ui.end_row();
                    ui.label(tx("Normalizzazione:", "Normalize:"));
                    combo(ui, "pb_norm", &mut d.normalize, &[(0, tx("Non attiva", "Off").into()), (1, tx("Solo protezione contro sovraccarico", "Overload Protection Only").into()), (2, tx("Attiva", "On").into())], 150.0);
                    ui.end_row();
                });
            });
            ui.add_space(12.0);
            // Colonna destra: impostazioni della riga selezionata.
            ui.vertical(|ui| {
                ui.set_width(370.0);
                match d.row {
                    0 => pcm_panel(ui, &mut d),
                    1 => mp3_panel(ui, &mut d),
                    2 => aac_panel(ui, &mut d),
                    _ => {
                        ui.add_enabled(false, egui::Label::new(tx("La masterizzazione su CD/DVD non è disponibile.", "Burning to CD/DVD is not available.")));
                    }
                }
            });
        });
        ui.add_space(10.0);
        let mb = d.bytes(app) / 1_048_576.0;
        let secs = d.secs(app).round() as u64;
        let mb_s = if engine::lang::english() { format!("{mb:.1}") } else { format!("{mb:.1}").replace('.', ",") };
        ui.label(engine::tf!("Richiede {} MB di spazio libero sul disco (durata {}:{:02})", "Requires {} MB of free disk space (Time {}:{:02})", mb_s, secs / 60, secs % 60));
        ui.add_space(6.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add_enabled(d.pcm || d.mp3 || d.aac, crate::theme::btnw(ui, RichText::new("OK").strong()).fill(theme::ACCENT)).clicked() {
                go = true;
            }
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                keep = false;
            }
        });
    });
    if d.id3_open {
        let mut open = true;
        egui::Window::new(tx("Impostazioni ID3", "ID3 Settings")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("id3").num_columns(2).show(ui, |ui| {
                for (k, l) in [tx("Titolo", "Title"), tx("Artista", "Artist"), tx("Album", "Album"), tx("Anno", "Year")].iter().enumerate() {
                    ui.label(*l);
                    ui.text_edit_singleline(&mut d.id3[k]);
                    ui.end_row();
                }
            });
        });
        d.id3_open = open;
    }
    if go {
        app.proj_bounce_last = Some(d.clone());
        match app.run_project_bounce(&d) {
            Ok(s) if s.is_empty() => {
                app.proj_bounce = Some(d);
            }
            Ok(s) => app.status = s,
            Err(e) => app.status = engine::tf!("Operazione non riuscita: {e}", "Operation failed: {e}"),
        }
        return;
    }
    if keep {
        app.proj_bounce = Some(d);
    }
}

fn pcm_panel(ui: &mut egui::Ui, d: &mut ProjectBounce) {
    ui.add_enabled_ui(d.pcm, |ui| {
        egui::Grid::new("pb_pcm").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label(tx("Tipo di file:", "File Type:"));
            combo(ui, "pb_type", &mut d.file_type, &[(FileFormat::Aiff, "AIFF".into()), (FileFormat::Wav, "WAVE".into()), (FileFormat::Caf, "CAF".into())], 180.0);
            ui.end_row();
            ui.label(tx("Profondità bit:", "Bit Depth:"));
            combo(ui, "pb_bits", &mut d.bits, &[(8, "8 bit".into()), (16, "16 bit".into()), (24, "24 bit".into()), (32, tx("32 bit (virgola mobile)", "32-bit Float").into())], 180.0);
            if d.file_type == FileFormat::Aiff && d.bits == 32 {
                d.bits = 24;
            }
            ui.end_row();
            ui.label(tx("Campionamento:", "Sample Rate:"));
            let rates: Vec<(u32, String)> = RATES.iter().map(|r| (*r, format!("{} kHz", (*r as f32 / 1000.0).to_string().replace('.', if engine::lang::english() { "." } else { "," })))).collect();
            combo(ui, "pb_rate", &mut d.rate, &rates, 180.0);
            ui.end_row();
            ui.label(tx("Formato:", "Format:"));
            combo(ui, "pb_split", &mut d.split, &[(false, tx("Interlacciato", "Interleaved").into()), (true, tx("Diviso", "Split").into())], 180.0);
            ui.end_row();
            ui.label(tx("Dithering:", "Dithering:"));
            let labels = dither_labels();
            let items: Vec<(u8, String)> = labels.iter().enumerate().map(|(k, l)| (k as u8, l.to_string())).collect();
            combo(ui, "pb_dither", &mut d.dither, &items, 180.0);
            ui.end_row();
            ui.label("");
            ui.vertical(|ui| {
                if ui.add_enabled(d.surround_ok, egui::Checkbox::new(&mut d.surround, tx("Bounce surround", "Surround Bounce"))).changed() && d.surround {
                    // I file surround non vanno nei formati compressi.
                    d.mp3 = false;
                    d.aac = false;
                }
                crate::theme::check_box(ui, &mut d.add_to_project, tx("Aggiungi al progetto", "Add to Project"));
            });
            ui.end_row();
        });
    });
}

fn mp3_panel(ui: &mut egui::Ui, d: &mut ProjectBounce) {
    let kb = |v: &[u32]| -> Vec<(u32, String)> { v.iter().map(|r| (*r, format!("{r} kbit/s"))).collect() };
    ui.add_enabled_ui(d.mp3, |ui| {
        egui::Grid::new("pb_mp3").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label(tx("Frequenza bit mono:", "Bit Rate Mono:"));
            combo(ui, "pb_mono", &mut d.mp3_mono, &kb(&MP3_MONO), 180.0);
            ui.end_row();
            ui.label(tx("Frequenza bit stereo:", "Bit Rate Stereo:"));
            combo(ui, "pb_stereo", &mut d.mp3_stereo, &kb(&crate::mfenc::MP3_RATES), 180.0);
            ui.end_row();
            ui.label("");
            crate::theme::check_box(ui, &mut d.mp3_vbr, tx("Usa codifica VBR (Variable Bit Rate)", "Use Variable Bit Rate Encoding (VBR)"))
                .on_hover_text(tx("Il codificatore MP3 di Windows lavora a frequenza costante: il file usa la frequenza stereo scelta", "The Windows MP3 encoder works at a constant rate: the file uses the chosen stereo bit rate"));
            ui.end_row();
            ui.label(tx("Qualità:", "Quality:"));
            ui.add_enabled_ui(d.mp3_vbr, |ui| {
                combo(
                    ui,
                    "pb_q",
                    &mut d.mp3_quality,
                    &[(0, tx("Più bassa", "Lowest").into()), (1, tx("Bassa", "Low").into()), (2, tx("Media", "Medium").into()), (3, tx("Alta", "High").into()), (4, tx("Più alta", "Highest").into())],
                    180.0,
                );
            });
            ui.end_row();
            ui.label("");
            ui.vertical(|ui| {
                crate::theme::check_box(ui, &mut d.mp3_best, tx("Usa la codifica migliore", "Use best encoding"));
                crate::theme::check_box(ui, &mut d.mp3_filter, tx("Filtra frequenze inferiori a 10 Hz", "Filter frequencies below 10 Hz"));
            });
            ui.end_row();
            ui.label(tx("Modalità stereo:", "Stereo Mode:"));
            combo(ui, "pb_sm", &mut d.mp3_stereo_mode, &[(0, tx("Stereo compatto", "Joint Stereo").into()), (1, tx("Stereo normale", "Normal Stereo").into())], 180.0);
            ui.end_row();
            ui.label("");
            ui.vertical(|ui| {
                crate::theme::check_box(ui, &mut d.mp3_id3, tx("Scrivi tag ID3", "Write ID3 tags"));
                if ui.add_enabled(d.mp3_id3, crate::theme::btnw(ui, tx("Impostazioni ID3…", "ID3 Settings…")).min_size(egui::vec2(180.0, 0.0))).clicked() {
                    d.id3_open = true;
                }
            });
            ui.end_row();
        });
    });
}

fn aac_panel(ui: &mut egui::Ui, d: &mut ProjectBounce) {
    ui.add_enabled_ui(d.aac, |ui| {
        egui::Grid::new("pb_aac").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label(tx("Codifica:", "Encoding:"));
            egui::ComboBox::from_id_salt("pb_codec").width(180.0).selected_text("Advanced Audio Codec (AAC)").show_ui(ui, |ui| {
                let _ = crate::theme::sel_label(ui, true, "Advanced Audio Codec (AAC)");
            });
            ui.end_row();
            ui.label(tx("Frequenza bit:", "Bit Rate:"));
            let items: Vec<(u32, String)> = crate::mfenc::AAC_RATES.iter().map(|r| (*r, format!("{r} kbit/s"))).collect();
            combo(ui, "pb_aacr", &mut d.aac_rate, &items, 180.0);
            ui.end_row();
            ui.label("");
            crate::theme::check_box(ui, &mut d.aac_vbr, tx("Codifica con frequenza di bit variabile (VBR)", "Encode with variable bit rate (VBR)"))
                .on_hover_text(tx("Il codificatore AAC di Windows lavora a frequenza costante", "The Windows AAC encoder works at a constant rate"));
            ui.end_row();
        });
    });
}

impl SonoraApp {
    /// Bounce surround: rendering dei canali del canale surround master (formato del progetto,
    /// o formato di monitoraggio del plug-in Dolby Atmos) e scrittura interlacciata o divisa con
    /// le estensioni delle assegnazioni I/O. Restituisce i file scritti.
    #[allow(clippy::too_many_arguments)]
    pub fn surround_bounce(&mut self, path: &Path, start: u64, end: u64, tail: bool, rate: u32, split: bool, ff: FileFormat, bits: u16, normalize: u8, dither: u8) -> Result<Vec<PathBuf>, String> {
        self.plugins.store_states(&mut self.project);
        let (procs, _keep) = self.plugins.offline_processors(&self.project, rate);
        let audio = self.pool.render_list(&self.project);
        let (mut data, lay, _) = engine::surround::render_surround(&self.project, start, end, tail, rate, procs, audio, false);
        engine::render::normalize(&mut data, normalize);
        engine::render::dither(&mut data, bits, dither);
        engine::surround::write_surround(path, &data, &lay, split, &self.project.surround.io, ff, bits)
    }
}
