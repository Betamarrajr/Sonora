//! Browser (tasto F), come in Logic Pro:
//! - Audio del progetto: file e regioni (quelle non usate in rosso), informazioni dei file,
//!   menu Modifica / File audio / Vista, gruppi, rinomina, ottimizza, copia/converti, sposta,
//!   salva regioni come file, anteprima (anche dal punto cliccato);
//! - Tutti i file: vista elenco o colonne, Computer / Home / Progetto, avanti/indietro, percorso,
//!   ricerca con le ricerche recenti e fino a dieci condizioni, segnalibri delle cartelle.
//! Il Browser Loop (tasto O) è in `loopbrowser`.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Color32, RichText, Sense, Ui, vec2};
use engine::lang::tx;
use engine::{AudioData, PoolRegion};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

/// Oggetto trascinato dal browser nell'area delle tracce.
#[derive(Clone, Debug)]
pub struct BrowserDrop {
    pub path: PathBuf,
    /// Tempo originale (loop): la regione seguirà il tempo del progetto.
    pub bpm: Option<f64>,
    /// Loop della libreria (tempo, tonalità e tipo).
    pub entry: Option<crate::looplib::LoopEntry>,
}

/// Ordinamento dei file nel Browser Audio del progetto (Vista > File).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileSort {
    #[default]
    None,
    Name,
    Size,
    Drive,
    BitDepth,
    FileType,
}

/// Condizione di ricerca del Browser Tutti i file.
#[derive(Clone, Debug, PartialEq)]
pub struct Cond {
    pub field: u8,
    pub op: u8,
    pub value: String,
    pub unit: u8,
}

const FIELDS: [(&str, &str); 9] = [
    ("Commento", "Comment"),
    ("Tipo di file", "File Type"),
    ("Formato", "Format"),
    ("Durata", "Length"),
    ("Data di modifica", "Modified Date"),
    ("Nome", "Name"),
    ("Frequenza di campionamento", "Sample Rate"),
    ("Dimensione", "Size"),
    ("Profondità bit", "Bit Depth"),
];

fn ops(field: u8) -> Vec<(&'static str, &'static str)> {
    match field {
        0 | 5 => vec![("contiene", "contains"), ("non contiene", "does not contain"), ("è", "is"), ("non è", "is not"), ("inizia con", "starts with"), ("finisce con", "ends with")],
        1 | 2 => vec![("è", "is"), ("non è", "is not")],
        4 => vec![("è", "is"), ("non è", "is not"), ("dopo", "after"), ("prima", "before")],
        _ => vec![("è", "is"), ("non è", "is not"), ("minore di", "less than"), ("maggiore di", "greater than")],
    }
}

#[derive(Clone, Debug)]
struct FileHit {
    path: PathBuf,
    size: u64,
    modified: Option<std::time::SystemTime>,
    info: Option<engine::audiofile::FileInfo>,
}

pub struct BrowserState {
    pub tab: u8,
    pub dir: Option<PathBuf>,
    pub filter: String,
    preview_rx: Option<Receiver<Result<(PathBuf, Arc<AudioData>), String>>>,
    pub previewing: Option<PathBuf>,
    pub loop_dirs: Vec<PathBuf>,
    loaded_prefs: bool,
    preview_idle: u32,
    // Tutti i file.
    pub column_view: bool,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    pub bookmarks: Vec<PathBuf>,
    pub show_bookmarks: bool,
    pub searches: Vec<String>,
    pub conds: Vec<Cond>,
    pub show_conds: bool,
    search_rx: Option<Receiver<Option<FileHit>>>,
    hits: Vec<FileHit>,
    searching: bool,
    pub selected_file: Option<PathBuf>,
    sort_col: u8,
    // Audio del progetto.
    pub expanded: HashSet<u64>,
    pub sel_files: HashSet<u64>,
    pub sel_regions: HashSet<(u64, usize)>,
    pub show_info: bool,
    pub sort: FileSort,
    pub rename: Option<(u64, String)>,
    pub group_name: Option<String>,
    pub preview_channel_strip: bool,
    pub optimize: Option<f32>,
    pub convert: Option<ConvertDialog>,
}

impl Default for BrowserState {
    fn default() -> Self {
        BrowserState {
            tab: 0,
            dir: None,
            filter: String::new(),
            preview_rx: None,
            previewing: None,
            loop_dirs: Vec::new(),
            loaded_prefs: false,
            preview_idle: 0,
            column_view: false,
            back: Vec::new(),
            forward: Vec::new(),
            bookmarks: Vec::new(),
            show_bookmarks: false,
            searches: Vec::new(),
            conds: Vec::new(),
            show_conds: false,
            search_rx: None,
            hits: Vec::new(),
            searching: false,
            selected_file: None,
            sort_col: 0,
            expanded: HashSet::new(),
            sel_files: HashSet::new(),
            sel_regions: HashSet::new(),
            show_info: true,
            sort: FileSort::None,
            rename: None,
            group_name: None,
            preview_channel_strip: false,
            optimize: None,
            convert: None,
        }
    }
}

/// Finestra Copia/Converti file.
#[derive(Clone, Debug)]
pub struct ConvertDialog {
    pub files: Vec<u64>,
    pub sample_rate: u32,
    pub bits: u16,
    pub kind: engine::RecFileType,
    /// 0 = invariato, 1 = mono, 2 = stereo.
    pub stereo: u8,
    pub name: String,
    pub change_ref: bool,
    /// Salva regioni come file (invece dei file interi).
    pub regions: bool,
}

fn home() -> PathBuf {
    std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."))
}

/// Tempo scritto nel nome del file ("Batteria 120 bpm", "loop_95_Am").
pub fn bpm_from_name(name: &str) -> Option<f64> {
    let lower = name.to_lowercase();
    let bytes: Vec<char> = lower.chars().collect();
    let mut nums: Vec<(f64, bool)> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let s = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == '.') {
                i += 1;
            }
            let txt: String = bytes[s..i].iter().collect();
            let rest: String = bytes[i..].iter().collect();
            let tagged = rest.trim_start_matches([' ', '_', '-']).starts_with("bpm");
            if let Ok(v) = txt.parse::<f64>() {
                nums.push((v, tagged));
            }
        } else {
            i += 1;
        }
    }
    nums.iter().find(|(v, t)| *t && (40.0..=250.0).contains(v)).or_else(|| nums.iter().find(|(v, _)| (60.0..=200.0).contains(v) && v.fract() == 0.0)).map(|(v, _)| *v)
}

fn is_media(p: &Path) -> bool {
    crate::audiopool::is_audio_path(p)
        || p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_lowercase().as_str(), "mid" | "midi" | "sonora" | "xml" | "fcpxml" | "aaf" | "logicx"))
        || p.is_dir() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("logicx"))
}

impl BrowserState {
    fn load_prefs(&mut self) {
        if self.loaded_prefs {
            return;
        }
        self.loaded_prefs = true;
        let (dir, loops) = crate::settings::browser_prefs();
        self.dir = dir.filter(|d| d.is_dir()).or_else(|| Some(home().join("Music")).filter(|d| d.is_dir())).or_else(|| Some(home()));
        self.loop_dirs = loops;
        let (b, s) = crate::settings::file_browser_prefs();
        self.bookmarks = b;
        self.searches = s;
    }

    fn save_prefs(&self) {
        crate::settings::set_browser_prefs(self.dir.clone(), self.loop_dirs.clone());
        crate::settings::set_file_browser_prefs(&self.bookmarks, &self.searches);
    }

    fn go(&mut self, p: PathBuf) {
        if let Some(cur) = self.dir.take() {
            if cur != p {
                self.back.push(cur);
            }
        }
        self.forward.clear();
        self.dir = Some(p);
        self.hits.clear();
        self.save_prefs();
    }

    /// Ricerca nella cartella corrente (e sottocartelle) per nome e condizioni.
    fn start_search(&mut self) {
        let dir = self.dir.clone().unwrap_or_else(home);
        let q = self.filter.to_lowercase();
        let conds = if self.show_conds { self.conds.clone() } else { Vec::new() };
        let (txs, rx) = channel();
        self.search_rx = Some(rx);
        self.hits.clear();
        self.searching = true;
        std::thread::spawn(move || {
            let mut stack = vec![(dir, 0usize)];
            let mut found = 0;
            while let Some((d, depth)) = stack.pop() {
                let Ok(rd) = std::fs::read_dir(&d) else { continue };
                for e in rd.flatten() {
                    let p = e.path();
                    let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if name.starts_with('.') {
                        continue;
                    }
                    if p.is_dir() && !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("logicx")) {
                        if depth < 6 {
                            stack.push((p, depth + 1));
                        }
                        continue;
                    }
                    if !is_media(&p) || (!q.is_empty() && !name.contains(&q)) {
                        continue;
                    }
                    let meta = e.metadata().ok();
                    let mut hit = FileHit { size: meta.as_ref().map(|m| m.len()).unwrap_or(0), modified: meta.and_then(|m| m.modified().ok()), info: None, path: p };
                    if !conds.is_empty() && crate::audiopool::is_audio_path(&hit.path) {
                        hit.info = engine::audiofile::probe(&hit.path);
                    }
                    if conds.iter().all(|c| cond_ok(c, &hit)) {
                        found += 1;
                        if txs.send(Some(hit)).is_err() || found > 5000 {
                            return;
                        }
                    }
                }
            }
            let _ = txs.send(None);
        });
    }

    fn poll(&mut self) {
        if let Some(rx) = &self.search_rx {
            while let Ok(m) = rx.try_recv() {
                match m {
                    Some(h) => self.hits.push(h),
                    None => self.searching = false,
                }
            }
            if !self.searching {
                self.search_rx = None;
            }
        }
    }
}

fn cond_ok(c: &Cond, h: &FileHit) -> bool {
    let name = h.path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let v = c.value.to_lowercase();
    let text = |s: &str| match c.op {
        0 => s.contains(&v),
        1 => !s.contains(&v),
        2 => s == v,
        3 => s != v,
        4 => s.starts_with(&v),
        _ => s.ends_with(&v),
    };
    let num = |x: f64, y: f64| match c.op {
        0 => (x - y).abs() < 1e-6,
        1 => (x - y).abs() >= 1e-6,
        2 => x < y,
        _ => x > y,
    };
    let ext = h.path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match c.field {
        0 => c.op == 1 || v.is_empty(),
        1 => {
            let kind = if crate::audiopool::is_audio_path(&h.path) { "audio" } else if ext.starts_with("mid") { "midi" } else { "project" };
            (kind == v) == (c.op == 0)
        }
        2 => (h.info.as_ref().map(|i| i.format.to_lowercase()).unwrap_or(ext) == v) == (c.op == 0),
        3 => {
            let secs = h.info.as_ref().map(|i| i.frames as f64 / i.sample_rate.max(1) as f64).unwrap_or(0.0);
            let mul = [1.0, 60.0, 3600.0][c.unit.min(2) as usize];
            num(secs, c.value.parse::<f64>().unwrap_or(0.0) * mul)
        }
        4 => {
            // Data come AAAA-MM-GG.
            let days = h.modified.and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() / 86400).unwrap_or(0);
            let want = parse_date(&c.value).unwrap_or(0);
            match c.op {
                0 => days == want,
                1 => days != want,
                2 => days > want,
                _ => days < want,
            }
        }
        5 => text(&name),
        6 => num(h.info.as_ref().map(|i| i.sample_rate as f64).unwrap_or(0.0), c.value.parse().unwrap_or(0.0)),
        7 => {
            let mul = [1.0, 1024.0, 1048576.0, 1073741824.0][c.unit.min(3) as usize];
            num(h.size as f64, c.value.parse::<f64>().unwrap_or(0.0) * mul)
        }
        _ => num(h.info.as_ref().map(|i| i.bits as f64).unwrap_or(0.0), c.value.parse().unwrap_or(0.0)),
    }
}

/// Giorni dal 1970 di una data AAAA-MM-GG.
fn parse_date(s: &str) -> Option<u64> {
    let mut it = s.split(['-', '/', '.']);
    let (y, m, d): (i64, i64, i64) = (it.next()?.trim().parse().ok()?, it.next()?.trim().parse().ok()?, it.next()?.trim().parse().ok()?);
    // Algoritmo dei giorni civili.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146097 + doe - 719468).max(0) as u64)
}

/// Avvia o ferma l'anteprima di un file.
fn toggle_preview(app: &mut SonoraApp, path: &Path) {
    if app.browser.previewing.as_deref() == Some(path) {
        app.audio.send(engine::Command::Preview(None));
        app.browser.previewing = None;
        return;
    }
    app.browser.previewing = Some(path.to_path_buf());
    let (txs, rx) = channel();
    app.browser.preview_rx = Some(rx);
    let p = path.to_path_buf();
    std::thread::spawn(move || {
        let _ = txs.send(engine::audiofile::decode_file(&p).map(|d| (p, Arc::new(d))));
    });
}

/// Anteprima di una parte di un file (regioni del Browser Audio del progetto, da un punto).
fn preview_part(app: &mut SonoraApp, file: u64, offset: u64, frames: u64) {
    let Some(l) = app.pool.files.get(&file) else { return };
    let d = &l.data;
    let a = (offset as usize).min(d.frames());
    let b = ((offset + frames) as usize).min(d.frames());
    let chans: Vec<Vec<f32>> = d.channels.iter().map(|c| c[a..b].to_vec()).collect();
    app.audio.send(engine::Command::Preview(Some(Arc::new(AudioData { sample_rate: d.sample_rate, channels: chans }))));
    app.browser.previewing = app.project.audio_file(file).map(|f| PathBuf::from(&f.path));
}

/// Da chiamare a ogni fotogramma (anche a pannello chiuso) per l'anteprima e la ricerca.
pub fn poll(app: &mut SonoraApp) {
    app.browser.poll();
    crate::loopbrowser::poll(app);
    if let Some(rx) = &app.browser.preview_rx {
        if let Ok(r) = rx.try_recv() {
            app.browser.preview_rx = None;
            match r {
                Ok((p, d)) if app.browser.previewing.as_deref() == Some(p.as_path()) => app.audio.send(engine::Command::Preview(Some(d))),
                Ok(_) => {}
                Err(e) => {
                    app.status = e;
                    app.browser.previewing = None;
                }
            }
        }
    }
    if app.browser.previewing.is_some() && app.browser.preview_rx.is_none() && !app.audio.shared.previewing.load(std::sync::atomic::Ordering::Relaxed) {
        app.browser.preview_idle += 1;
        if app.browser.preview_idle > 30 {
            app.browser.previewing = None;
        }
    } else {
        app.browser.preview_idle = 0;
    }
}

pub fn show(app: &mut SonoraApp, ui: &mut Ui) {
    app.browser.load_prefs();
    if app.browser.tab == 2 {
        return crate::loopbrowser::show(app, ui);
    }
    ui.horizontal(|ui| {
        for (k, l) in [(0u8, tx("Progetto", "Project")), (1, tx("Tutti i file", "All Files"))] {
            if crate::theme::sel_label(ui, app.browser.tab == k, RichText::new(l).strong()).clicked() {
                app.browser.tab = k;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("x").on_hover_text(tx("Chiudi (F)", "Close (F)")).clicked() {
                app.show_browser = false;
            }
        });
    });
    ui.separator();
    match app.browser.tab {
        0 => project_audio(app, ui),
        _ => all_files(app, ui),
    }
}

// ================================================================ Audio del progetto

/// Regioni elencate sotto un file: quelle nelle tracce (usate) e quelle aggiunte al browser.
fn file_regions(app: &SonoraApp, file: u64) -> Vec<(String, u64, u64, bool, Option<usize>)> {
    let mut v = Vec::new();
    for t in &app.project.tracks {
        for r in &t.regions {
            for c in r.clips().filter(|c| c.file == file) {
                v.push((r.name.clone(), c.offset, c.frames, true, None));
            }
        }
    }
    for (k, pr) in app.project.pool_regions.iter().enumerate().filter(|(_, p)| p.file == file) {
        let used = v.iter().any(|x| x.1 == pr.offset && x.2 == pr.frames);
        if !used {
            v.push((pr.name.clone(), pr.offset, pr.frames, false, Some(k)));
        }
    }
    if v.is_empty() {
        if let Some(f) = app.project.audio_file(file) {
            v.push((f.name.clone(), 0, f.frames, false, None));
        }
    }
    v
}

fn file_size(app: &SonoraApp, file: u64) -> u64 {
    app.project.audio_file(file).map(|f| crate::audiopool::resolve(&f.path, app.path.as_deref())).and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len()).unwrap_or(0)
}

fn human_size(b: u64) -> String {
    if b > 1 << 30 {
        format!("{:.1} GB", b as f64 / (1u64 << 30) as f64)
    } else if b > 1 << 20 {
        format!("{:.1} MB", b as f64 / (1u64 << 20) as f64)
    } else {
        format!("{:.0} kB", b as f64 / 1024.0)
    }
}

fn project_audio(app: &mut SonoraApp, ui: &mut Ui) {
    project_audio_menus(app, ui);
    ui.separator();
    let used = crate::audiopool::used_files(&app.project);
    let mut files = app.project.audio_files.clone();
    match app.browser.sort {
        FileSort::None => {}
        FileSort::Name => files.sort_by_key(|f| f.name.to_lowercase()),
        FileSort::Size => files.sort_by_key(|f| std::cmp::Reverse(file_size(app, f.id))),
        FileSort::Drive => files.sort_by_key(|f| f.path.chars().take(3).collect::<String>()),
        FileSort::BitDepth => files.sort_by_key(|f| std::cmp::Reverse(engine::audiofile::probe(&crate::audiopool::resolve(&f.path, app.path.as_deref())).map(|i| i.bits).unwrap_or(0))),
        FileSort::FileType => files.sort_by_key(|f| Path::new(&f.path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()),
    }
    if files.is_empty() {
        ui.label(RichText::new(tx("Il progetto non contiene file audio", "The project has no audio files")).color(theme::TEXT_DIM));
    }
    let grouped: HashSet<u64> = app.project.audio_groups.iter().flat_map(|g| g.files.iter().copied()).collect();
    egui::ScrollArea::vertical().id_salt("br_proj").auto_shrink([false, false]).max_height(ui.available_height() - 34.0).show(ui, |ui| {
        for (gi, g) in app.project.audio_groups.clone().into_iter().enumerate() {
            egui::CollapsingHeader::new(RichText::new(&g.name).strong()).id_salt(("pa_group", gi)).default_open(true).show(ui, |ui| {
                for f in files.iter().filter(|f| g.files.contains(&f.id)) {
                    file_row_pa(app, ui, f, used.contains(&f.id));
                }
            });
        }
        for f in files.iter().filter(|f| !grouped.contains(&f.id)) {
            file_row_pa(app, ui, f, used.contains(&f.id));
        }
    });
    ui.horizontal(|ui| {
        let r = crate::theme::btn(ui, if app.browser.previewing.is_some() { "■" } else { "▶" }).on_hover_text(tx("Anteprima (Spazio)", "Preview (Space)"));
        if r.clicked() {
            if app.browser.previewing.is_some() {
                app.audio.send(engine::Command::Preview(None));
                app.browser.previewing = None;
            } else if let Some(&(f, k)) = app.browser.sel_regions.iter().next() {
                let regs = file_regions(app, f);
                if let Some(x) = regs.get(k) {
                    preview_part(app, f, x.1, x.2);
                }
            } else if let Some(&f) = app.browser.sel_files.iter().next() {
                let frames = app.project.audio_file(f).map(|x| x.frames).unwrap_or(0);
                preview_part(app, f, 0, frames);
            }
        }
        r.context_menu(|ui| {
            if crate::theme::sel_label(ui, !app.browser.preview_channel_strip, tx("Seleziona automaticamente il channel strip", "Auto-select Channel Strip")).clicked() {
                app.browser.preview_channel_strip = false;
            }
            if crate::theme::sel_label(ui, app.browser.preview_channel_strip, tx("Channel strip di anteprima", "Preview Channel Strip")).clicked() {
                app.browser.preview_channel_strip = true;
            }
        });
        let unused = app.project.audio_files.iter().filter(|f| !used.contains(&f.id)).count();
        if unused > 0 {
            ui.label(RichText::new(engine::tf!("{unused} file non usati", "{unused} unused files")).size(10.5).color(theme::METER_RED));
        }
    });
    pa_dialogs(app, ui.ctx());
}

fn file_row_pa(app: &mut SonoraApp, ui: &mut Ui, f: &engine::AudioFileRef, used: bool) {
    let id = f.id;
    let open = app.browser.expanded.contains(&id);
    let sel = app.browser.sel_files.contains(&id);
    let path = crate::audiopool::resolve(&f.path, app.path.as_deref());
    let compressed = engine::audiofile::probe(&path).is_some_and(|i| i.compressed);
    ui.horizontal(|ui| {
        if ui.small_button(if open { "⌄" } else { "›" }).clicked() {
            if open {
                app.browser.expanded.remove(&id);
            } else {
                app.browser.expanded.insert(id);
            }
        }
        let mut label = f.name.clone();
        if compressed {
            label = format!("{label}  🗗");
        }
        let col = if used { theme::TEXT } else { theme::METER_RED };
        if let Some((rid, name)) = app.browser.rename.clone().filter(|(r, _)| *r == id) {
            let mut n = name;
            let r = ui.text_edit_singleline(&mut n);
            if r.lost_focus() {
                if let Some(x) = app.project.audio_files.iter_mut().find(|x| x.id == rid) {
                    x.name = n.clone();
                }
                app.browser.rename = None;
            } else {
                app.browser.rename = Some((rid, n));
            }
            r.request_focus();
        } else {
            let r = ui.add(crate::theme::selb(ui, sel, RichText::new(label).color(col)).sense(Sense::click_and_drag()));
            if r.clicked() {
                if !ui.input(|i| i.modifiers.command || i.modifiers.shift) {
                    app.browser.sel_files.clear();
                    app.browser.sel_regions.clear();
                }
                app.browser.sel_files.insert(id);
            }
            if r.double_clicked() {
                app.browser.rename = Some((id, f.name.clone()));
            }
            if r.drag_started() {
                egui::DragAndDrop::set_payload(ui.ctx(), BrowserDrop { path: path.clone(), bpm: None, entry: None });
            }
        }
        if app.browser.show_info {
            let info = format!("{} kHz  {}  {}", f.sample_rate as f32 / 1000.0, if f.channels > 1 { tx("Stereo", "Stereo") } else { "Mono" }, human_size(file_size(app, id)));
            ui.label(RichText::new(info).size(10.0).color(theme::TEXT_DIM));
        }
    });
    if open {
        for (k, (name, off, frames, in_use, _)) in file_regions(app, id).into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                let sel = app.browser.sel_regions.contains(&(id, k));
                let col = if in_use { theme::TEXT } else { theme::METER_RED };
                let r = ui.add(crate::theme::selb(ui, sel, RichText::new(&name).size(11.0).color(col)).sense(Sense::click_and_drag()));
                if r.clicked() {
                    app.browser.sel_regions.clear();
                    app.browser.sel_regions.insert((id, k));
                }
                // Forma d'onda: tenendo premuto suona dal punto cliccato.
                let (wr, wresp) = ui.allocate_exact_size(vec2(120.0, 16.0), Sense::click_and_drag());
                ui.painter().rect_filled(wr, 2.0, Color32::from_gray(40));
                if let Some(l) = app.pool.files.get(&id) {
                    let peaks = &l.peaks;
                    let a = off as usize / crate::audiopool::PEAK_BUCKET;
                    let b = ((off + frames) as usize / crate::audiopool::PEAK_BUCKET).min(peaks.len());
                    if b > a {
                        for x in 0..120 {
                            let i = a + (b - a) * x / 120;
                            let (lo, hi) = peaks[i.min(peaks.len() - 1)];
                            let cx = wr.left() + x as f32;
                            ui.painter().line_segment([egui::pos2(cx, wr.center().y - hi * 7.0), egui::pos2(cx, wr.center().y - lo * 7.0)], egui::Stroke::new(1.0, theme::ACCENT));
                        }
                    }
                }
                if wresp.is_pointer_button_down_on() && app.browser.previewing.is_none() {
                    if let Some(p) = wresp.interact_pointer_pos() {
                        let frac = ((p.x - wr.left()) / wr.width()).clamp(0.0, 1.0) as f64;
                        let start = off + (frames as f64 * frac) as u64;
                        preview_part(app, id, start, frames - (start - off));
                    }
                } else if wresp.drag_stopped() || (app.browser.previewing.is_some() && !ui.input(|i| i.pointer.any_down()) && wresp.hovered()) {
                    app.audio.send(engine::Command::Preview(None));
                    app.browser.previewing = None;
                }
                if r.drag_started() {
                    egui::DragAndDrop::set_payload(ui.ctx(), BrowserDrop { path: crate::audiopool::resolve(&app.project.audio_file(id).map(|f| f.path.clone()).unwrap_or_default(), app.path.as_deref()), bpm: None, entry: None });
                }
            });
        }
    }
}

fn project_audio_menus(app: &mut SonoraApp, ui: &mut Ui) {
    egui::MenuBar::new().ui(ui, |ui| {
        crate::theme::menu_btn(ui, tx("Modifica", "Edit"), |ui| {
            let used = crate::audiopool::used_files(&app.project);
            if crate::theme::btn(ui, tx("Seleziona usati", "Select Used")).clicked() {
                app.browser.sel_files = app.project.audio_files.iter().filter(|f| used.contains(&f.id)).map(|f| f.id).collect();
                ui.close();
            }
            if crate::theme::btn(ui, tx("Seleziona non usati", "Select Unused")).clicked() {
                app.browser.sel_files = app.project.audio_files.iter().filter(|f| !used.contains(&f.id)).map(|f| f.id).collect();
                ui.close();
            }
            if crate::theme::btn(ui, tx("Seleziona tutto", "Select All")).clicked() {
                app.browser.sel_files = app.project.audio_files.iter().map(|f| f.id).collect();
                ui.close();
            }
            ui.separator();
            if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
                delete_selection(app, false);
                ui.close();
            }
        });
        crate::theme::menu_btn(ui, tx("File audio", "Audio File"), |ui| {
            if crate::theme::btn(ui, tx("Aggiungi file audio…", "Add Audio File…")).clicked() {
                if let Some(files) = crate::ctlsurf::file_dialog().add_filter(tx("File audio", "Audio Files"), crate::audiopool::EXTENSIONS).pick_files() {
                    for p in files {
                        let _ = app.pool.import(&mut app.project, &p);
                    }
                }
                ui.close();
            }
            let one = app.browser.sel_files.iter().next().copied();
            if ui.add_enabled(one.is_some(), crate::theme::btnw(ui, tx("Aggiungi regione", "Add Region"))).clicked() {
                if let Some(f) = one.and_then(|f| app.project.audio_file(f).cloned()) {
                    let n = app.project.pool_regions.iter().filter(|p| p.file == f.id).count() + 1;
                    app.project.pool_regions.push(PoolRegion { file: f.id, name: format!("{}.{}", f.name, n), offset: 0, frames: f.frames });
                    app.browser.expanded.insert(f.id);
                }
                ui.close();
            }
            ui.separator();
            let n = app.browser.sel_files.len();
            if ui.add_enabled(n > 0, crate::theme::btnw(ui, if n > 1 { tx("Elimina file…", "Delete Files…") } else { tx("Elimina file", "Delete File") })).clicked() {
                delete_selection(app, true);
                ui.close();
            }
            if ui.add_enabled(n > 0, crate::theme::btnw(ui, tx("Ottimizza file…", "Optimize File(s)…")).shortcut_text("Ctrl+Alt+O")).clicked() {
                app.browser.optimize = Some(100.0);
                ui.close();
            }
            if ui.add_enabled(n > 0, crate::theme::btnw(ui, if n > 1 { tx("Copia/Converti file…", "Copy/Convert Files…") } else { tx("Copia/Converti file…", "Copy/Convert File…") })).clicked() {
                let name = app.browser.sel_files.iter().next().and_then(|f| app.project.audio_file(*f)).map(|f| f.name.clone()).unwrap_or_default();
                app.browser.convert = Some(ConvertDialog { files: app.browser.sel_files.iter().copied().collect(), sample_rate: 0, bits: 24, kind: engine::RecFileType::Wave, stereo: 0, name, change_ref: false, regions: false });
                ui.close();
            }
            if ui.add_enabled(n > 0, crate::theme::btnw(ui, if n > 1 { tx("Sposta file…", "Move Files…") } else { tx("Sposta file…", "Move File…") })).clicked() {
                move_files(app);
                ui.close();
            }
            if ui.add_enabled(!app.browser.sel_regions.is_empty() || app.selected_region.is_some(), crate::theme::btnw(ui, tx("Salva regioni come…", "Save Region(s) As…"))).clicked() {
                app.browser.convert = Some(ConvertDialog { files: Vec::new(), sample_rate: 0, bits: 24, kind: engine::RecFileType::Wave, stereo: 0, name: String::new(), change_ref: false, regions: true });
                ui.close();
            }
            ui.separator();
            if ui.add_enabled(one.is_some(), crate::theme::btnw(ui, tx("Esporta informazioni regione", "Export Region Information"))).clicked() {
                if let Some(f) = one {
                    export_region_info(app, f);
                }
                ui.close();
            }
            if ui.add_enabled(one.is_some(), crate::theme::btnw(ui, tx("Importa informazioni regione", "Import Region Information"))).clicked() {
                if let Some(f) = one {
                    import_region_info(app, f);
                }
                ui.close();
            }
            if ui.add_enabled(one.is_some(), crate::theme::btnw(ui, tx("Individua…", "Locate…"))).clicked() {
                if let (Some(f), Some(p)) = (one, crate::ctlsurf::file_dialog().add_filter(tx("File audio", "Audio Files"), crate::audiopool::EXTENSIONS).pick_file()) {
                    if let Some(x) = app.project.audio_files.iter_mut().find(|x| x.id == f) {
                        x.path = p.to_string_lossy().into_owned();
                    }
                    app.pool.retry_missing();
                }
                ui.close();
            }
        });
        crate::theme::menu_btn(ui, tx("Vista", "View"), |ui| {
            if crate::theme::sel_label(ui, app.browser.show_info, tx("Mostra informazioni file", "Show File Info")).clicked() {
                app.browser.show_info = !app.browser.show_info;
            }
            crate::theme::menu_btn(ui, tx("File", "Files"), |ui| {
                for (s, l) in [(FileSort::None, tx("Nessuno", "None")), (FileSort::Name, tx("Nome", "Name")), (FileSort::Size, tx("Dimensione", "Size")), (FileSort::Drive, tx("Unità", "Drive")), (FileSort::BitDepth, tx("Profondità bit", "Bit Depth")), (FileSort::FileType, tx("Tipo di file", "File Type"))] {
                    if crate::theme::sel_label(ui, app.browser.sort == s, l).clicked() {
                        app.browser.sort = s;
                    }
                }
            });
            ui.separator();
            if ui.add_enabled(!app.browser.sel_files.is_empty(), crate::theme::btnw(ui, tx("Crea gruppo", "Create Group"))).clicked() {
                app.browser.group_name = Some(tx("Gruppo", "Group").into());
                ui.close();
            }
            crate::theme::menu_btn(ui, tx("Raggruppa file per", "Group Files by"), |ui| {
                if crate::theme::btn(ui, tx("Posizione", "Location")).clicked() {
                    group_by(app, 0);
                    ui.close();
                }
                if crate::theme::btn(ui, tx("Attributi file", "File Attributes")).clicked() {
                    group_by(app, 1);
                    ui.close();
                }
                if crate::theme::btn(ui, tx("Selezione nelle tracce", "Selection in Tracks")).clicked() {
                    group_by(app, 2);
                    ui.close();
                }
            });
            if ui.add_enabled(!app.project.audio_groups.is_empty(), crate::theme::btnw(ui, tx("Elimina gruppi selezionati", "Delete Selected Groups"))).clicked() {
                // I gruppi che contengono file selezionati spariscono; i file tornano in cima.
                let sel = app.browser.sel_files.clone();
                app.project.audio_groups.retain(|g| !g.files.iter().any(|f| sel.contains(f)));
                ui.close();
            }
        });
    });
}

fn delete_selection(app: &mut SonoraApp, trash: bool) {
    // Regioni del browser: si tolgono quelle aggiunte; file: escono dal progetto (non dal disco),
    // con "Elimina file" vanno anche nel cestino.
    if !app.browser.sel_regions.is_empty() && !trash {
        let sel: Vec<(u64, usize)> = app.browser.sel_regions.drain().collect();
        for (f, k) in sel {
            let regs = file_regions(app, f);
            if let Some((_, _, _, false, Some(pi))) = regs.get(k).cloned() {
                if pi < app.project.pool_regions.len() {
                    app.project.pool_regions.remove(pi);
                }
            }
        }
        return;
    }
    let used = crate::audiopool::used_files(&app.project);
    let sel: Vec<u64> = app.browser.sel_files.drain().collect();
    let mut kept = 0;
    for f in sel {
        if used.contains(&f) {
            kept += 1;
            continue;
        }
        if trash {
            if let Some(x) = app.project.audio_file(f) {
                let p = crate::audiopool::resolve(&x.path, app.path.as_deref());
                let to_delete = p.with_file_name("_cestino_sonora").join(p.file_name().unwrap_or_default());
                let _ = std::fs::create_dir_all(to_delete.parent().unwrap());
                let _ = std::fs::rename(&p, &to_delete);
            }
        }
        app.project.audio_files.retain(|x| x.id != f);
        app.project.pool_regions.retain(|x| x.file != f);
    }
    if kept > 0 {
        app.status = engine::tf!("{kept} file usati nelle tracce non sono stati eliminati", "{kept} files used in the tracks were not deleted");
    }
}

fn move_files(app: &mut SonoraApp) {
    let Some(dir) = crate::ctlsurf::file_dialog().pick_folder() else { return };
    let sel: Vec<u64> = app.browser.sel_files.iter().copied().collect();
    let mut moved = 0;
    for f in sel {
        let Some(x) = app.project.audio_file(f).cloned() else { continue };
        let src = crate::audiopool::resolve(&x.path, app.path.as_deref());
        let dst = dir.join(src.file_name().unwrap_or_default());
        if std::fs::rename(&src, &dst).or_else(|_| std::fs::copy(&src, &dst).map(|_| ()).and_then(|_| std::fs::remove_file(&src))).is_ok() {
            if let Some(y) = app.project.audio_files.iter_mut().find(|y| y.id == f) {
                y.path = dst.to_string_lossy().into_owned();
            }
            moved += 1;
        }
    }
    app.status = engine::tf!("{moved} file spostati: salva il progetto per aggiornare i riferimenti", "{moved} files moved: save the project to update the references");
}

fn group_by(app: &mut SonoraApp, how: u8) {
    let files: Vec<engine::AudioFileRef> = if app.browser.sel_files.is_empty() { app.project.audio_files.clone() } else { app.project.audio_files.iter().filter(|f| app.browser.sel_files.contains(&f.id)).cloned().collect() };
    let mut groups: Vec<engine::AudioGroup> = Vec::new();
    for f in files {
        let key = match how {
            0 => Path::new(&f.path).parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            1 => {
                let p = crate::audiopool::resolve(&f.path, app.path.as_deref());
                let i = engine::audiofile::probe(&p);
                format!("{} bit {} {}", i.as_ref().map(|i| i.bits).unwrap_or(0), if f.channels > 1 { "Stereo" } else { "Mono" }, i.map(|i| i.format).unwrap_or_default())
            }
            _ => {
                let sel = app.selected_region_ids();
                let in_sel = sel.iter().filter_map(|&r| app.region_ref(r)).any(|r| r.clips().any(|c| c.file == f.id));
                if !in_sel {
                    continue;
                }
                sel.first().and_then(|&r| app.region_ref(r)).map(|r| r.name.clone()).unwrap_or_default()
            }
        };
        match groups.iter_mut().find(|g| g.name == key) {
            Some(g) => g.files.push(f.id),
            None => groups.push(engine::AudioGroup { name: key, files: vec![f.id] }),
        }
    }
    for g in &groups {
        for gg in &mut app.project.audio_groups {
            gg.files.retain(|f| !g.files.contains(f));
        }
    }
    app.project.audio_groups.retain(|g| !g.files.is_empty());
    groups.sort_by(|a, b| a.name.cmp(&b.name));
    app.project.audio_groups.extend(groups);
}

/// Informazioni delle regioni salvate accanto al file (in un file .regions.json).
fn region_info_path(app: &SonoraApp, f: u64) -> Option<PathBuf> {
    let x = app.project.audio_file(f)?;
    let p = crate::audiopool::resolve(&x.path, app.path.as_deref());
    Some(p.with_extension(format!("{}.regions.json", p.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default())))
}

fn export_region_info(app: &mut SonoraApp, f: u64) {
    let Some(path) = region_info_path(app, f) else { return };
    let regs: Vec<PoolRegion> = file_regions(app, f).into_iter().map(|(name, offset, frames, _, _)| PoolRegion { file: f, name, offset, frames }).collect();
    app.status = match std::fs::write(&path, serde_json::to_string_pretty(&regs).unwrap_or_default()) {
        Ok(_) => tx("Informazioni delle regioni esportate", "Region information exported").into(),
        Err(e) => e.to_string(),
    };
}

fn import_region_info(app: &mut SonoraApp, f: u64) {
    let Some(path) = region_info_path(app, f) else { return };
    match std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<Vec<PoolRegion>>(&s).ok()) {
        Some(regs) => {
            for mut r in regs {
                r.file = f;
                if !app.project.pool_regions.contains(&r) {
                    app.project.pool_regions.push(r);
                }
            }
            app.browser.expanded.insert(f);
            app.status = tx("Informazioni delle regioni importate", "Region information imported").into();
        }
        None => app.status = tx("Il file non contiene informazioni delle regioni", "The file has no region information").into(),
    }
}

/// Finestre del Browser Audio del progetto: nome del gruppo, ottimizza, copia/converti.
fn pa_dialogs(app: &mut SonoraApp, ctx: &egui::Context) {
    if let Some(mut name) = app.browser.group_name.clone() {
        let mut done = None;
        egui::Modal::new(egui::Id::unique("pa_group")).show(ctx, |ui| {
            ui.label(tx("Nome del gruppo:", "Group name:"));
            ui.text_edit_singleline(&mut name).request_focus();
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    done = Some(false);
                }
                if crate::theme::btn(ui, "OK").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = Some(true);
                }
            });
        });
        match done {
            Some(true) => {
                let files: Vec<u64> = app.browser.sel_files.iter().copied().collect();
                for g in &mut app.project.audio_groups {
                    g.files.retain(|f| !files.contains(f));
                }
                app.project.audio_groups.retain(|g| !g.files.is_empty());
                app.project.audio_groups.push(engine::AudioGroup { name, files });
                app.browser.group_name = None;
            }
            Some(false) => app.browser.group_name = None,
            None => app.browser.group_name = Some(name),
        }
    }
    if let Some(mut ms) = app.browser.optimize {
        let mut done = None;
        egui::Modal::new(egui::Id::unique("pa_opt")).show(ctx, |ui| {
            ui.label(RichText::new(tx("Ottimizza file", "Optimize Files")).strong());
            ui.label(RichText::new(tx("ATTENZIONE: modifica i file in modo definitivo (non si può annullare). Le parti non usate da nessuna regione vengono eliminate.", "WARNING: this permanently alters the files (it can't be undone). Parts not used by any region are deleted.")).color(theme::METER_RED));
            ui.horizontal(|ui| {
                ui.label(tx("Conservazione aggiuntiva", "Additional Preservation"));
                ui.add(egui::Slider::new(&mut ms, 0.0..=10000.0).suffix(" ms").logarithmic(true));
            });
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    done = Some(false);
                }
                if crate::theme::btn(ui, tx("Rimuovi", "Remove")).clicked() {
                    done = Some(true);
                }
            });
        });
        match done {
            Some(true) => {
                optimize_files(app, ms);
                app.browser.optimize = None;
            }
            Some(false) => app.browser.optimize = None,
            None => app.browser.optimize = Some(ms),
        }
    }
    if let Some(mut d) = app.browser.convert.clone() {
        let mut done = None;
        egui::Modal::new(egui::Id::unique("pa_conv")).show(ctx, |ui| {
            ui.label(RichText::new(if d.regions { tx("Salva regioni come file", "Save Regions As Files") } else { tx("Copia/Converti file", "Copy/Convert Files") }).strong());
            egui::Grid::new("conv").num_columns(2).show(ui, |ui| {
                ui.label(tx("Frequenza di campionamento", "Sample Rate"));
                egui::ComboBox::from_id_salt("cv_sr").selected_text(if d.sample_rate == 0 { tx("Invariata", "Unchanged").to_string() } else { format!("{} kHz", d.sample_rate as f32 / 1000.0) }).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut d.sample_rate, 0, tx("Invariata", "Unchanged"));
                    for sr in [44100u32, 48000, 88200, 96000, 176400, 192000] {
                        crate::theme::sel_value(ui, &mut d.sample_rate, sr, format!("{} kHz", sr as f32 / 1000.0));
                    }
                });
                ui.end_row();
                ui.label(tx("Profondità bit", "Bit Depth"));
                egui::ComboBox::from_id_salt("cv_bd").selected_text(format!("{} bit", d.bits)).show_ui(ui, |ui| {
                    for b in [16u16, 24, 32] {
                        crate::theme::sel_value(ui, &mut d.bits, b, if b == 32 { tx("32 bit (virgola mobile)", "32-bit float").to_string() } else { format!("{b} bit") });
                    }
                });
                ui.end_row();
                ui.label(tx("Formato", "File Format"));
                egui::ComboBox::from_id_salt("cv_ft").selected_text(d.kind.label()).show_ui(ui, |ui| {
                    for k in engine::RecFileType::ALL {
                        crate::theme::sel_value(ui, &mut d.kind, k, k.label());
                    }
                });
                ui.end_row();
                ui.label(tx("Conversione stereo", "Stereo Conversion"));
                egui::ComboBox::from_id_salt("cv_st").selected_text([tx("Invariata", "Unchanged"), tx("In mono", "To Mono"), tx("In stereo", "To Stereo")][d.stereo as usize]).show_ui(ui, |ui| {
                    for (k, l) in [tx("Invariata", "Unchanged"), tx("In mono", "To Mono"), tx("In stereo", "To Stereo")].into_iter().enumerate() {
                        crate::theme::sel_value(ui, &mut d.stereo, k as u8, l);
                    }
                });
                ui.end_row();
                if d.files.len() == 1 || d.regions {
                    ui.label(tx("Nome", "Name"));
                    ui.text_edit_singleline(&mut d.name);
                    ui.end_row();
                }
            });
            if !d.regions {
                crate::theme::check_box(ui, &mut d.change_ref, tx("Cambia il riferimento del file nell'audio del progetto", "Change file reference in Project Audio"));
            }
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    done = Some(false);
                }
                if crate::theme::btn(ui, tx("Salva…", "Save…")).clicked() {
                    done = Some(true);
                }
            });
        });
        match done {
            Some(true) => {
                convert_files(app, &d);
                app.browser.convert = None;
            }
            Some(false) => app.browser.convert = None,
            None => app.browser.convert = Some(d),
        }
    }
}

/// Converte i dati (frequenza e canali).
fn convert_data(src: &AudioData, sr: u32, stereo: u8) -> AudioData {
    let mut chans = src.channels.clone();
    match stereo {
        1 if chans.len() > 1 => {
            let n = chans[0].len();
            let mono: Vec<f32> = (0..n).map(|i| chans.iter().map(|c| c[i]).sum::<f32>() / chans.len() as f32).collect();
            chans = vec![mono];
        }
        2 if chans.len() == 1 => chans = vec![chans[0].clone(), chans[0].clone()],
        _ => {}
    }
    let rate = if sr == 0 { src.sample_rate } else { sr };
    if rate != src.sample_rate {
        let f = rate as f64 / src.sample_rate as f64;
        chans = chans.iter().map(|c| engine::flex::resample(c, f)).collect();
    }
    AudioData { sample_rate: rate, channels: chans }
}

fn convert_files(app: &mut SonoraApp, d: &ConvertDialog) {
    let Some(dir) = crate::ctlsurf::file_dialog().pick_folder() else { return };
    let mut made = 0;
    // (file, offset, frames, nome)
    let jobs: Vec<(u64, u64, u64, String)> = if d.regions {
        let mut v: Vec<(u64, u64, u64, String)> = app.browser.sel_regions.iter().filter_map(|&(f, k)| file_regions(app, f).get(k).map(|x| (f, x.1, x.2, x.0.clone()))).collect();
        if v.is_empty() {
            for id in app.selected_region_ids() {
                if let Some(r) = app.region_ref(id) {
                    if let Some(c) = &r.audio {
                        v.push((c.file, c.offset, c.frames, r.name.clone()));
                    }
                }
            }
        }
        v
    } else {
        d.files.iter().filter_map(|&f| app.project.audio_file(f).map(|x| (f, 0, x.frames, x.name.clone()))).collect()
    };
    let single = jobs.len() == 1;
    for (f, off, frames, name) in jobs {
        let Some(l) = app.pool.files.get(&f) else { continue };
        let a = (off as usize).min(l.data.frames());
        let b = ((off + frames) as usize).min(l.data.frames());
        let part = AudioData { sample_rate: l.data.sample_rate, channels: l.data.channels.iter().map(|c| c[a..b].to_vec()).collect() };
        let out = convert_data(&part, d.sample_rate, d.stereo);
        let stem = if single && !d.name.is_empty() { d.name.clone() } else { name };
        let safe: String = stem.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
        let path = dir.join(format!("{safe}.{}", d.kind.ext()));
        if engine::audiofile::write_audio(&path, &out, d.kind, d.bits, 0).is_err() {
            continue;
        }
        made += 1;
        if d.regions || !d.change_ref {
            // La copia compare nel Browser Audio del progetto accanto all'originale.
            let _ = app.pool.import(&mut app.project, &path);
        } else if let Some(x) = app.project.audio_files.iter_mut().find(|x| x.id == f) {
            x.path = path.to_string_lossy().into_owned();
            x.sample_rate = out.sample_rate;
            x.channels = out.channels.len() as u16;
            x.frames = out.frames() as u64;
            app.pool.insert(f, out);
        }
    }
    app.status = engine::tf!("{made} file creati", "{made} files created");
}

/// Ottimizza: dai file si tolgono le parti non usate da nessuna regione (più la conservazione).
fn optimize_files(app: &mut SonoraApp, preserve_ms: f32) {
    let sel: Vec<u64> = app.browser.sel_files.iter().copied().collect();
    let mut done = 0;
    for f in sel {
        let Some(x) = app.project.audio_file(f).cloned() else { continue };
        let Some(data) = app.pool.files.get(&f).map(|l| l.data.clone()) else { continue };
        let pad = (preserve_ms as f64 / 1000.0 * x.sample_rate as f64) as u64;
        let mut ranges: Vec<(u64, u64)> = Vec::new();
        for t in &app.project.tracks {
            let alts = t.alternatives.iter().flat_map(|a| a.regions.iter());
            for r in t.regions.iter().chain(alts) {
                for c in r.clips().filter(|c| c.file == f) {
                    ranges.push((c.offset.saturating_sub(pad), (c.offset + c.frames + pad).min(x.frames)));
                }
            }
        }
        for pr in app.project.pool_regions.iter().filter(|p| p.file == f) {
            ranges.push((pr.offset.saturating_sub(pad), (pr.offset + pr.frames + pad).min(x.frames)));
        }
        if ranges.is_empty() {
            continue;
        }
        ranges.sort();
        let mut merged: Vec<(u64, u64)> = Vec::new();
        for r in ranges {
            match merged.last_mut() {
                Some(m) if r.0 <= m.1 => m.1 = m.1.max(r.1),
                _ => merged.push(r),
            }
        }
        // Nuova posizione di ogni fotogramma conservato.
        let map = |o: u64| -> u64 {
            let mut acc = 0;
            for (a, b) in &merged {
                if o >= *a && o <= *b {
                    return acc + (o - a);
                }
                acc += b - a;
            }
            acc
        };
        let chans: Vec<Vec<f32>> = data.channels.iter().map(|c| merged.iter().flat_map(|(a, b)| c[*a as usize..(*b as usize).min(c.len())].iter().copied()).collect()).collect();
        let out = AudioData { sample_rate: data.sample_rate, channels: chans };
        let path = crate::audiopool::resolve(&x.path, app.path.as_deref());
        let kind = match path.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
            Some("aif") | Some("aiff") => engine::RecFileType::Aiff,
            Some("caf") => engine::RecFileType::Caf,
            _ => engine::RecFileType::Wave,
        };
        let bits = engine::audiofile::probe(&path).map(|i| i.bits as u16).filter(|b| *b > 0).unwrap_or(24);
        if engine::audiofile::write_audio(&path, &out, kind, bits, 0).is_err() {
            continue;
        }
        for t in &mut app.project.tracks {
            for r in t.regions.iter_mut().chain(t.alternatives.iter_mut().flat_map(|a| a.regions.iter_mut())) {
                for c in r.clips_mut().filter(|c| c.file == f) {
                    c.offset = map(c.offset);
                }
            }
        }
        for pr in app.project.pool_regions.iter_mut().filter(|p| p.file == f) {
            pr.offset = map(pr.offset);
        }
        if let Some(y) = app.project.audio_files.iter_mut().find(|y| y.id == f) {
            y.frames = out.frames() as u64;
        }
        app.pool.insert(f, out);
        done += 1;
    }
    app.status = engine::tf!("{done} file ottimizzati", "{done} files optimized");
}

// ================================================================ Tutti i file

fn all_files(app: &mut SonoraApp, ui: &mut Ui) {
    let dir = app.browser.dir.clone().unwrap_or_else(home);
    ui.horizontal(|ui| {
        let computer = if cfg!(windows) { PathBuf::from("C:\\") } else { PathBuf::from("/") };
        if crate::theme::btn(ui, "🖳").on_hover_text(tx("Computer", "Computer")).clicked() {
            app.browser.go(computer);
        }
        if crate::theme::btn(ui, "🏠").on_hover_text(tx("Home", "Home")).clicked() {
            app.browser.go(home());
        }
        if ui.add_enabled(app.path.is_some(), crate::theme::btnw(ui, "▣")).on_hover_text(tx("Progetto", "Project")).clicked() {
            if let Some(p) = app.path.as_ref().map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone())).and_then(|p| p.parent().map(|d| d.to_path_buf())) {
                app.browser.go(p);
            }
        }
        if crate::theme::sel_label(ui, app.browser.show_bookmarks, "★").on_hover_text(tx("Segnalibri", "Bookmarks")).clicked() {
            app.browser.show_bookmarks = !app.browser.show_bookmarks;
        }
        ui.separator();
        if ui.add_enabled(!app.browser.back.is_empty(), crate::theme::btnw(ui, "‹")).on_hover_text(tx("Indietro", "Back")).clicked() {
            if let Some(p) = app.browser.back.pop() {
                if let Some(cur) = app.browser.dir.replace(p) {
                    app.browser.forward.push(cur);
                }
            }
        }
        if ui.add_enabled(!app.browser.forward.is_empty(), crate::theme::btnw(ui, "›")).on_hover_text(tx("Avanti", "Forward")).clicked() {
            if let Some(p) = app.browser.forward.pop() {
                if let Some(cur) = app.browser.dir.replace(p) {
                    app.browser.back.push(cur);
                }
            }
        }
        ui.separator();
        if crate::theme::sel_label(ui, !app.browser.column_view, "≡").on_hover_text(tx("Vista elenco", "List View")).clicked() {
            app.browser.column_view = false;
        }
        if crate::theme::sel_label(ui, app.browser.column_view, "▥").on_hover_text(tx("Vista colonne", "Column View")).clicked() {
            app.browser.column_view = true;
        }
    });
    // Percorso: si torna indietro cliccando le cartelle.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let mut acc = PathBuf::new();
        let comps: Vec<_> = dir.components().collect();
        for (k, c) in comps.iter().enumerate() {
            acc.push(c.as_os_str());
            let name = c.as_os_str().to_string_lossy().into_owned();
            if ui.small_button(RichText::new(name).size(10.5)).clicked() {
                app.browser.go(acc.clone());
            }
            if k + 1 < comps.len() {
                ui.label(RichText::new("›").size(10.5).color(theme::TEXT_DIM));
            }
        }
    });
    // Ricerca e condizioni.
    ui.horizontal(|ui| {
        let r = ui.add(egui::TextEdit::singleline(&mut app.browser.filter).hint_text(tx("Cerca", "Search")).desired_width(ui.available_width() - 76.0));
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            if !app.browser.filter.is_empty() {
                let q = app.browser.filter.clone();
                app.browser.searches.retain(|s| *s != q);
                app.browser.searches.insert(0, q);
                app.browser.searches.truncate(10);
                app.browser.save_prefs();
            }
            app.browser.start_search();
        }
        let m = ui.small_button("🔍").on_hover_text(tx("Ricerche recenti", "Recent searches"));
        egui::Popup::menu(&m).show(|ui| {
            for s in app.browser.searches.clone() {
                if crate::theme::btn(ui, &s).clicked() {
                    app.browser.filter = s;
                    app.browser.start_search();
                }
            }
            ui.separator();
            if crate::theme::btn(ui, tx("Cancella cronologia ricerche", "Clear Search History")).clicked() {
                app.browser.searches.clear();
                app.browser.save_prefs();
            }
        });
        if !app.browser.filter.is_empty() && ui.small_button("x").clicked() {
            app.browser.filter.clear();
            app.browser.hits.clear();
        }
        if ui.small_button(if app.browser.show_conds { "−" } else { "+" }).on_hover_text(tx("Condizioni di ricerca", "Search conditions")).clicked() {
            app.browser.show_conds = !app.browser.show_conds;
            if app.browser.show_conds && app.browser.conds.is_empty() {
                app.browser.conds.push(Cond { field: 5, op: 0, value: String::new(), unit: 0 });
            }
        }
    });
    if app.browser.show_conds {
        let mut remove = None;
        let mut add = None;
        let n = app.browser.conds.len();
        for (k, c) in app.browser.conds.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt(("cf", k)).width(110.0).selected_text(tx(FIELDS[c.field as usize].0, FIELDS[c.field as usize].1)).show_ui(ui, |ui| {
                    for (i, f) in FIELDS.iter().enumerate() {
                        if crate::theme::sel_value(ui, &mut c.field, i as u8, tx(f.0, f.1)).changed() {
                            c.op = 0;
                        }
                    }
                });
                let os = ops(c.field);
                egui::ComboBox::from_id_salt(("co", k)).width(80.0).selected_text(tx(os[(c.op as usize).min(os.len() - 1)].0, os[(c.op as usize).min(os.len() - 1)].1)).show_ui(ui, |ui| {
                    for (i, o) in os.iter().enumerate() {
                        crate::theme::sel_value(ui, &mut c.op, i as u8, tx(o.0, o.1));
                    }
                });
                ui.add(egui::TextEdit::singleline(&mut c.value).desired_width(60.0).hint_text(if c.field == 4 { "2026-01-31" } else { "" }));
                if c.field == 3 {
                    egui::ComboBox::from_id_salt(("cu", k)).width(50.0).selected_text([tx("secondi", "seconds"), tx("minuti", "minutes"), tx("ore", "hours")][c.unit.min(2) as usize]).show_ui(ui, |ui| {
                        for (i, l) in [tx("secondi", "seconds"), tx("minuti", "minutes"), tx("ore", "hours")].into_iter().enumerate() {
                            crate::theme::sel_value(ui, &mut c.unit, i as u8, l);
                        }
                    });
                }
                if c.field == 7 {
                    egui::ComboBox::from_id_salt(("cu", k)).width(40.0).selected_text(["byte", "kB", "MB", "GB"][c.unit.min(3) as usize]).show_ui(ui, |ui| {
                        for (i, l) in ["byte", "kB", "MB", "GB"].into_iter().enumerate() {
                            crate::theme::sel_value(ui, &mut c.unit, i as u8, l);
                        }
                    });
                }
                if ui.small_button("−").clicked() {
                    remove = Some(k);
                }
                if n < 10 && ui.small_button("+").clicked() {
                    add = Some(k + 1);
                }
            });
        }
        if let Some(k) = remove {
            app.browser.conds.remove(k);
        }
        if let Some(k) = add {
            app.browser.conds.insert(k, Cond { field: 5, op: 0, value: String::new(), unit: 0 });
        }
        if ui.small_button(tx("Cerca", "Search")).clicked() {
            app.browser.start_search();
        }
    }
    ui.separator();
    if app.browser.show_bookmarks {
        ui.label(RichText::new(tx("Segnalibri", "Bookmarks")).strong());
        let mut go = None;
        let mut del = None;
        for (k, b) in app.browser.bookmarks.iter().enumerate() {
            let name = b.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| b.display().to_string());
            let r = crate::theme::sel_label(ui, false, format!("★ {name}"));
            if r.double_clicked() {
                go = Some(b.clone());
            }
            r.context_menu(|ui| {
                if crate::theme::btn(ui, engine::tf!("Togli segnalibro «{name}»", "Remove Bookmark “{name}”")).clicked() {
                    del = Some(k);
                    ui.close();
                }
            });
        }
        if let Some(p) = go {
            app.browser.go(p);
            app.browser.show_bookmarks = false;
        }
        if let Some(k) = del {
            app.browser.bookmarks.remove(k);
            app.browser.save_prefs();
        }
        ui.separator();
    }
    if !app.browser.hits.is_empty() || app.browser.searching {
        search_results(app, ui);
    } else if app.browser.column_view {
        column_view(app, ui, &dir);
    } else {
        list_view(app, ui, &dir);
    }
    if let Some(sel) = app.browser.selected_file.clone() {
        ui.horizontal(|ui| {
            let can_import = !sel.is_dir() || sel.extension().is_some_and(|e| e.eq_ignore_ascii_case("logicx"));
            if ui.add_enabled(can_import, crate::theme::btnw(ui, tx("Importa", "Import"))).clicked() {
                app.import_path(&sel);
            }
            if crate::audiopool::is_audio_path(&sel) && crate::theme::btn(ui, if app.browser.previewing.as_ref() == Some(&sel) { "■" } else { "▶" }).clicked() {
                toggle_preview(app, &sel);
            }
        });
    }
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default();
    v.retain(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')));
    v.retain(|p| p.is_dir() || is_media(p));
    v.sort_by_key(|p| (!p.is_dir() || p.extension().is_some_and(|e| e.eq_ignore_ascii_case("logicx")), p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()));
    v
}

fn entry_row(app: &mut SonoraApp, ui: &mut Ui, p: &Path, w: f32) {
    let is_dir = p.is_dir() && !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("logicx"));
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let sel = app.browser.selected_file.as_deref() == Some(p);
    let playing = app.browser.previewing.as_deref() == Some(p);
    let label = if is_dir { format!("▸ {name}") } else if playing { format!("▶ {name}") } else { name.clone() };
    // Riga allineata a sinistra (nome) con la selezione evidenziata.
    let (rect, r) = ui.allocate_exact_size(vec2(w, 18.0), Sense::click_and_drag());
    if sel {
        ui.painter().rect_filled(rect, 2.0, theme::ACCENT.gamma_multiply(0.6));
    } else if r.hovered() {
        ui.painter().rect_filled(rect, 2.0, egui::Color32::from_white_alpha(14));
    }
    ui.painter().with_clip_rect(rect).text(rect.left_center() + vec2(4.0, 0.0), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(11.5), if is_dir { theme::TEXT } else { theme::TEXT });
    if r.clicked() {
        app.browser.selected_file = Some(p.to_path_buf());
        if !is_dir && crate::audiopool::is_audio_path(p) && !app.browser.column_view {
            toggle_preview(app, p);
        }
    }
    if r.double_clicked() {
        if is_dir {
            app.browser.go(p.to_path_buf());
        } else {
            app.import_path(p);
        }
    }
    if r.drag_started() && !is_dir {
        egui::DragAndDrop::set_payload(ui.ctx(), BrowserDrop { path: p.to_path_buf(), bpm: bpm_from_name(&name), entry: None });
    }
    r.context_menu(|ui| {
        if is_dir {
            let marked = app.browser.bookmarks.iter().any(|b| b == p);
            let l = if marked { engine::tf!("Togli segnalibro «{name}»", "Remove Bookmark “{name}”") } else { engine::tf!("Segnalibro «{name}»", "Bookmark “{name}”") };
            if crate::theme::btn(ui, l).clicked() {
                if marked {
                    app.browser.bookmarks.retain(|b| b != p);
                } else {
                    app.browser.bookmarks.push(p.to_path_buf());
                }
                app.browser.save_prefs();
                ui.close();
            }
            if crate::theme::btn(ui, tx("Aggiungi alla libreria dei loop senza tag", "Add to Untagged Loops Library")).clicked() {
                if !app.loops.untagged_folders.iter().any(|x| x == p) {
                    app.loops.untagged_folders.push(p.to_path_buf());
                    app.loops.save();
                    app.loops.loaded = false;
                }
                ui.close();
            }
        } else if crate::theme::btn(ui, tx("Importa", "Import")).clicked() {
            app.import_path(p);
            ui.close();
        }
    });
}

fn list_view(app: &mut SonoraApp, ui: &mut Ui, dir: &Path) {
    // Intestazioni: nome, data di creazione, dimensione, tipo (clic = ordina).
    ui.horizontal(|ui| {
        for (k, l) in [tx("Nome", "Name"), tx("Data", "Date"), tx("Dimensione", "Size"), tx("Tipo", "Type")].into_iter().enumerate() {
            if crate::theme::sel_label(ui, app.browser.sort_col == k as u8, RichText::new(l).size(10.5)).clicked() {
                app.browser.sort_col = k as u8;
            }
        }
    });
    let mut list = entries(dir);
    match app.browser.sort_col {
        1 => list.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok())),
        2 => list.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))),
        3 => list.sort_by_key(|p| p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()),
        _ => {}
    }
    egui::ScrollArea::vertical().id_salt("br_files").auto_shrink([false, false]).max_height(ui.available_height() - 28.0).show(ui, |ui| {
        for p in list {
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 120.0).max(80.0);
                entry_row(app, ui, &p, w);
                if let Ok(m) = std::fs::metadata(&p) {
                    if m.is_file() {
                        ui.label(RichText::new(human_size(m.len())).size(10.0).color(theme::TEXT_DIM));
                    }
                }
            });
        }
    });
}

fn column_view(app: &mut SonoraApp, ui: &mut Ui, dir: &Path) {
    // Colonne: la cartella corrente e, se selezionata, la sottocartella.
    egui::ScrollArea::horizontal().id_salt("br_cols").max_height(ui.available_height() - 28.0).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            let mut cols = vec![dir.to_path_buf()];
            if let Some(s) = app.browser.selected_file.clone().filter(|s| s.is_dir() && s.parent() == Some(dir)) {
                cols.push(s);
            }
            for c in cols {
                ui.vertical(|ui| {
                    ui.set_width(170.0);
                    egui::ScrollArea::vertical().id_salt(("col", c.to_string_lossy().to_string())).show(ui, |ui| {
                        for p in entries(&c) {
                            entry_row(app, ui, &p, 165.0);
                        }
                    });
                });
                ui.separator();
            }
        });
    });
}

fn search_results(app: &mut SonoraApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(engine::tf!("{} risultati", "{} results", app.browser.hits.len())).size(10.5).color(theme::TEXT_DIM));
        if app.browser.searching {
            ui.spinner();
            ui.ctx().request_repaint();
        }
    });
    let hits = app.browser.hits.clone();
    egui::ScrollArea::vertical().id_salt("br_hits").auto_shrink([false, false]).max_height(ui.available_height() - 28.0).show(ui, |ui| {
        for h in hits {
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 90.0).max(80.0);
                entry_row(app, ui, &h.path, w);
                ui.label(RichText::new(human_size(h.size)).size(10.0).color(theme::TEXT_DIM));
            });
        }
    });
}

/// Finestra separata Audio del progetto (Finestra > Apri audio progetto, Ctrl+8).
pub fn project_audio_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_project_audio {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Audio progetto", "Project Audio")).open(&mut open).default_size([520.0, 420.0]).show(ctx, |ui| {
        project_audio(app, ui);
    });
    app.show_project_audio = open;
}
