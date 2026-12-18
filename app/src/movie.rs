//! Filmato (Fase 18): File ▸ Filmato ▸ Apri/Rimuovi filmato, finestra Filmato mobile, area
//! Filmato dell'inspector, traccia globale Filmato con le miniature, Impostazioni ▸ Filmato e
//! Impostazioni progetto ▸ Filmato. Il fotogramma segue la posizione di riproduzione e viceversa.
//! La logica pura (posizione → fotogramma, regione, miniature) è in `engine::movie`; la
//! decodifica in `moviedec` (Media Foundation su Windows), in due thread con cache di texture.

use crate::app::SonoraApp;
use crate::moviedec::{Frame, Probe, Reader};
use crate::theme;
use crate::timeline::View;
use crossbeam_channel::{Receiver, Sender, unbounded};
use eframe::egui::{self, Align2, Color32, FontId, Id, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use engine::lang::tx;
use engine::movie::{self as mv, MovieInfo};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Scheda Filmato delle impostazioni del progetto (`ProjectWindows::settings_tab`).
pub const TAB_MOVIE: u8 = 18;

/// Estensioni proposte nella finestra Apri filmato (quelle lette da Media Foundation).
pub const EXTENSIONS: [&str; 8] = ["mov", "mp4", "m4v", "avi", "wmv", "mkv", "mpg", "3gp"];

/// Altezza (px) delle miniature in cache per Risoluzione cache (Bassa, Media, Alta).
const CACHE_RES_H: [u32; 3] = [40, 80, 160];

/// Impostazioni ▸ Filmato (globali, in movie.json).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MoviePrefs {
    /// «Da filmato a progetto»: regolazione fine dell'inizio del filmato (fotogrammi).
    pub fine_frames: f32,
    /// Risoluzione cache: 0 Bassa, 1 Media, 2 Alta.
    pub cache_res: u8,
    /// Dimensione massima cache (MB).
    pub cache_mb: u32,
    /// Usa l'uscita audio di Sonora per la traccia audio del filmato.
    pub use_app_output: bool,
    /// Blocca la finestra Filmato al cambio di screenset.
    pub lock_screenset: bool,
}

impl Default for MoviePrefs {
    fn default() -> Self {
        MoviePrefs { fine_frames: 0.0, cache_res: 1, cache_mb: 40, use_app_output: true, lock_screenset: false }
    }
}

fn prefs_path() -> PathBuf {
    crate::settings::dir().join("movie.json")
}

/// Richiesta di un fotogramma: (indice, tempo nel filmato, altezza massima; 0 = originale).
type Req = (u64, f64, u32);

enum Out {
    Main(u64, Frame),
    Thumb(u64, Frame),
    Error(String),
}

/// Due lettori in due thread: uno per il fotogramma corrente, uno per le miniature.
struct Decoder {
    path: String,
    main_tx: Sender<Req>,
    thumb_tx: Sender<Req>,
    rx: Receiver<Out>,
}

impl Decoder {
    fn open(path: &Path) -> Result<(Decoder, Probe), String> {
        let (out_tx, rx) = unbounded::<Out>();
        let (main_tx, main_rx) = unbounded::<Req>();
        let (thumb_tx, thumb_rx) = unbounded::<Req>();
        let (ptx, prx) = crossbeam_channel::bounded::<Result<Probe, String>>(1);
        let p = path.to_path_buf();
        let o = out_tx.clone();
        std::thread::Builder::new().name("movie-main".into()).spawn(move || {
            let mut reader = match Reader::open(&p) {
                Ok((r, probe)) => {
                    let _ = ptx.send(Ok(probe));
                    r
                }
                Err(e) => {
                    let _ = ptx.send(Err(e));
                    return;
                }
            };
            // Solo l'ultima richiesta conta (la posizione è già andata avanti).
            while let Ok(mut req) = main_rx.recv() {
                while let Ok(r) = main_rx.try_recv() {
                    req = r;
                }
                match reader.frame_at(req.1) {
                    Ok(f) => {
                        let f = if req.2 > 0 { f.downscale(req.2 * 4, req.2) } else { f };
                        if o.send(Out::Main(req.0, f)).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = o.send(Out::Error(e));
                    }
                }
            }
        }).map_err(|e| e.to_string())?;
        let probe = prx.recv_timeout(std::time::Duration::from_secs(20)).map_err(|_| tx("Il filmato non risponde.", "The movie doesn't respond.").to_string())??;
        let p = path.to_path_buf();
        std::thread::Builder::new().name("movie-thumbs".into()).spawn(move || {
            let Ok((mut reader, _)) = Reader::open(&p) else { return };
            let mut queue: Vec<Req> = Vec::new();
            loop {
                if queue.is_empty() {
                    match thumb_rx.recv() {
                        Ok(r) => queue.push(r),
                        Err(_) => break,
                    }
                }
                while let Ok(r) = thumb_rx.try_recv() {
                    queue.push(r);
                }
                // Prima le richieste più recenti (la parte visibile ora).
                let Some(req) = queue.pop() else { continue };
                if let Ok(f) = reader.frame_at(req.1) {
                    if out_tx.send(Out::Thumb(req.0, f.downscale(req.2 * 4, req.2))).is_err() {
                        break;
                    }
                }
            }
        }).map_err(|e| e.to_string())?;
        Ok((Decoder { path: path.to_string_lossy().into_owned(), main_tx, thumb_tx, rx }, probe))
    }
}

/// Miniatura in cache (LRU).
struct Thumb {
    tex: egui::TextureHandle,
    bytes: usize,
    used: u64,
}

/// Cache delle miniature: limite in byte (Dimensione massima cache), si toglie la meno usata.
#[derive(Default)]
pub struct ThumbCache {
    map: HashMap<u64, Thumb>,
    bytes: usize,
    clock: u64,
    pending: HashSet<u64>,
}

impl ThumbCache {
    fn get(&mut self, f: u64) -> Option<egui::TextureId> {
        self.clock += 1;
        let c = self.clock;
        self.map.get_mut(&f).map(|t| {
            t.used = c;
            t.tex.id()
        })
    }

    fn insert(&mut self, f: u64, tex: egui::TextureHandle, bytes: usize, limit: usize) {
        self.pending.remove(&f);
        self.clock += 1;
        if let Some(old) = self.map.insert(f, Thumb { tex, bytes, used: self.clock }) {
            self.bytes -= old.bytes;
        }
        self.bytes += bytes;
        while self.bytes > limit && self.map.len() > 1 {
            let Some((&k, _)) = self.map.iter().min_by_key(|(_, t)| t.used) else { break };
            if let Some(t) = self.map.remove(&k) {
                self.bytes -= t.bytes;
            }
        }
    }

    fn clear(&mut self) {
        self.map.clear();
        self.bytes = 0;
        self.pending.clear();
    }
}

/// Finestra Filmato: dimensioni, proporzioni, schermo intero.
pub struct MovieWin {
    pub keep_aspect: bool,
    pub fullscreen: bool,
    /// Dimensione dell'immagine richiesta dal menu (0,25×…3×): applicata al fotogramma dopo.
    size_req: Option<egui::Vec2>,
    center_req: bool,
}

impl Default for MovieWin {
    fn default() -> Self {
        MovieWin { keep_aspect: true, fullscreen: false, size_req: None, center_req: false }
    }
}

#[derive(Default)]
pub struct MovieState {
    pub prefs: MoviePrefs,
    loaded: bool,
    /// Finestra Filmato aperta (Mostra finestra filmato).
    pub window_open: bool,
    pub win: MovieWin,
    /// Impostazioni ▸ Filmato.
    pub settings_open: bool,
    /// Traccia globale Filmato visibile e altezza.
    pub show_track: bool,
    pub track_h: f32,
    /// Area Filmato dell'inspector aperta (l'audio del filmato si sente solo con l'area o la
    /// finestra aperte).
    pub inspector_open: bool,
    dec: Option<Decoder>,
    /// Percorso che non si è riusciti ad aprire (non si riprova a ogni fotogramma).
    failed: Option<String>,
    main_tex: Option<(u64, egui::TextureHandle)>,
    main_req: Option<u64>,
    thumbs: ThumbCache,
    thumb_res: u32,
    /// Finestra Filmato aperta per screenset (se non è bloccata).
    screensets: BTreeMap<u8, bool>,
}

impl MovieState {
    pub fn ensure_loaded(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Ok(s) = std::fs::read_to_string(prefs_path()) {
            if let Ok(p) = serde_json::from_str(&s) {
                self.prefs = p;
            }
        }
    }

    pub fn save(&self) {
        let p = prefs_path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(&self.prefs) {
            let _ = std::fs::write(p, s);
        }
    }

    fn reset_frames(&mut self) {
        self.main_tex = None;
        self.main_req = None;
        self.thumbs.clear();
    }
}

// ---------------------------------------------------------------- API (anche per l'agente C)

/// Percorso del file del filmato (risolto rispetto alla cartella del progetto), se c'è.
pub fn movie_path(app: &SonoraApp) -> Option<PathBuf> {
    app.project.movie.path.as_deref().map(|p| crate::audiopool::resolve(p, app.path.as_deref()))
}

/// Fotogramma visibile alla posizione `tick` del progetto (con «Da filmato a progetto»).
#[allow(dead_code)] // API per l'audio del filmato (agente C)
pub fn frame_at_tick(app: &SonoraApp, tick: f64) -> Option<u64> {
    app.project.movie.frame_at(mv::abs_at(&app.project, tick), app.movie.prefs.fine_frames as f64)
}

/// Tempo del filmato (s) alla posizione `tick` del progetto.
pub fn movie_time_at_tick(app: &SonoraApp, tick: f64) -> Option<f64> {
    app.project.movie.movie_time_at(mv::abs_at(&app.project, tick), app.movie.prefs.fine_frames as f64)
}

/// Posizione del progetto (tick) in cui si vede il tempo del filmato `t`.
pub fn tick_at_movie_time(app: &SonoraApp, t: f64) -> f64 {
    mv::tick_at(&app.project, app.project.movie.abs_for_movie_time(t, app.movie.prefs.fine_frames as f64))
}

/// L'audio del filmato si sente solo con l'area Filmato dell'inspector o la finestra aperte.
#[allow(dead_code)] // API per l'audio del filmato (agente C)
pub fn audio_audible(app: &SonoraApp) -> bool {
    app.project.movie.loaded() && (app.movie.window_open || (app.movie.inspector_open && app.show_inspector))
}

// ---------------------------------------------------------------- comandi

/// File ▸ Filmato ▸ Apri filmato… Un solo filmato per progetto: se c'è già, si riapre la
/// finestra con lo stesso filmato; se la finestra è già aperta si sceglie un altro file.
pub fn open_movie(app: &mut SonoraApp) {
    if app.project.movie.loaded() && !app.movie.window_open {
        app.movie.window_open = true;
        return;
    }
    let mut d = crate::ctlsurf::file_dialog().add_filter(tx("Filmato", "Movie"), &EXTENSIONS);
    if let Some(p) = movie_path(app).and_then(|p| p.parent().map(Path::to_path_buf)) {
        d = d.set_directory(p);
    }
    if let Some(p) = d.pick_file() {
        load_movie(app, &p);
    }
}

/// Apre il file `path` come filmato del progetto (sostituisce quello attuale).
pub fn load_movie(app: &mut SonoraApp, path: &Path) {
    match Decoder::open(path) {
        Ok((dec, pr)) => {
            let start = mv::abs_at(&app.project, 0.0);
            let info = MovieInfo { duration: pr.duration, fps: pr.fps, width: pr.width, height: pr.height };
            app.project.movie.open(&path.to_string_lossy(), info, start);
            app.movie.dec = Some(dec);
            app.movie.failed = None;
            app.movie.reset_frames();
            app.movie.window_open = true;
            if app.project.movie.copy_into_project {
                copy_into_project(&mut app.project, app.path.as_deref());
            }
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            app.status = engine::tf!("Filmato aperto: {name}", "Movie opened: {name}");
        }
        Err(e) => app.status = engine::tf!("Impossibile aprire il filmato: {e}", "Couldn't open the movie: {e}"),
    }
}

/// File ▸ Filmato ▸ Rimuovi filmato: tutti i riferimenti al filmato spariscono dal progetto.
/// Con marcatori di scena chiede se toglierli o lasciarli nella traccia Marcatori (agente C).
pub fn remove_movie(app: &mut SonoraApp) {
    crate::movieaudio::on_remove_movie(app);
    app.project.movie.remove();
    app.movie.dec = None;
    app.movie.failed = None;
    app.movie.reset_frames();
    app.movie.window_open = false;
}

/// Vista ▸ Mostra traccia filmato (apre anche le tracce globali).
pub fn toggle_track(app: &mut SonoraApp) {
    if !app.show_global {
        app.show_global = true;
        app.movie.show_track = true;
    } else {
        app.movie.show_track = !app.movie.show_track;
    }
}

/// Finestra ▸ Mostra finestra filmato.
pub fn toggle_window(app: &mut SonoraApp) {
    if app.movie.window_open {
        app.movie.window_open = false;
    } else if app.project.movie.loaded() {
        app.movie.window_open = true;
    } else {
        open_movie(app);
    }
}

/// Cambio di screenset: senza «Blocca la finestra filmato» la finestra segue lo screenset.
pub fn screenset_switched(app: &mut SonoraApp, from: u8, to: u8) {
    app.movie.ensure_loaded();
    if app.movie.prefs.lock_screenset {
        return;
    }
    app.movie.screensets.insert(from, app.movie.window_open);
    app.movie.window_open = app.movie.screensets.get(&to).copied().unwrap_or(false) && app.project.movie.loaded();
}

/// Impostazioni progetto ▸ Risorse ▸ Copia il file del filmato nel progetto: il file va nella
/// cartella «<progetto> - Movie Files» accanto al progetto e il percorso diventa relativo.
pub fn copy_into_project(p: &mut engine::Project, project_file: Option<&Path>) -> Option<String> {
    let (Some(src), Some(pf)) = (p.movie.path.clone(), project_file) else { return None };
    let src_abs = crate::audiopool::resolve(&src, Some(pf));
    let stem = pf.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Sonora".into());
    let dir_name = format!("{stem} - Movie Files");
    let dir = pf.with_file_name(&dir_name);
    let name = src_abs.file_name()?.to_string_lossy().into_owned();
    let dst = dir.join(&name);
    if src_abs != dst {
        if !src_abs.exists() {
            return Some(engine::tf!("File del filmato mancante: {}", "Movie file missing: {}", src_abs.display()));
        }
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::copy(&src_abs, &dst)) {
            return Some(e.to_string());
        }
    }
    p.movie.path = Some(PathBuf::from(dir_name).join(name).to_string_lossy().into_owned());
    None
}

/// Al salvataggio (Salva / Salva come): copia il filmato nel progetto se richiesto, altrimenti
/// rende assoluto un percorso relativo alla vecchia posizione del progetto.
pub fn on_save(p: &mut engine::Project, old: Option<&Path>, new: &Path) -> Option<String> {
    let path = p.movie.path.clone()?;
    if p.movie.copy_into_project {
        // Prima il percorso assoluto rispetto al vecchio progetto, poi la copia nel nuovo.
        p.movie.path = Some(crate::audiopool::resolve(&path, old).to_string_lossy().into_owned());
        return copy_into_project(p, Some(new));
    }
    if !Path::new(&path).is_absolute() {
        p.movie.path = Some(crate::audiopool::resolve(&path, old).to_string_lossy().into_owned());
    }
    None
}

// ---------------------------------------------------------------- fotogrammi

/// Ogni fotogramma dell'interfaccia: apre il lettore del filmato del progetto e raccoglie i
/// fotogrammi decodificati.
fn pump(app: &mut SonoraApp, ctx: &egui::Context) {
    let want = movie_path(app).map(|p| p.to_string_lossy().into_owned());
    let have = app.movie.dec.as_ref().map(|d| d.path.clone());
    if want != have {
        app.movie.dec = None;
        app.movie.reset_frames();
        if let Some(w) = want.filter(|w| app.movie.failed.as_ref() != Some(w)) {
            match Decoder::open(Path::new(&w)) {
                Ok((d, _)) => app.movie.dec = Some(d),
                Err(e) => {
                    app.status = engine::tf!("Impossibile aprire il filmato: {e}", "Couldn't open the movie: {e}");
                    app.movie.failed = Some(w);
                }
            }
        }
    }
    let res = CACHE_RES_H[app.movie.prefs.cache_res.min(2) as usize];
    if res != app.movie.thumb_res {
        app.movie.thumb_res = res;
        app.movie.thumbs.clear();
    }
    let limit = app.movie.prefs.cache_mb.max(1) as usize * 1024 * 1024;
    let Some(dec) = &app.movie.dec else { return };
    let mut got = false;
    while let Ok(o) = dec.rx.try_recv() {
        got = true;
        match o {
            Out::Main(n, f) => {
                let tex = ctx.load_texture("movie_frame", egui::ColorImage::from_rgba_unmultiplied([f.w as usize, f.h as usize], &f.rgba), egui::TextureOptions::LINEAR);
                app.movie.main_tex = Some((n, tex));
            }
            Out::Thumb(n, f) => {
                let bytes = f.rgba.len();
                let tex = ctx.load_texture(format!("movie_thumb_{n}"), egui::ColorImage::from_rgba_unmultiplied([f.w as usize, f.h as usize], &f.rgba), egui::TextureOptions::LINEAR);
                app.movie.thumbs.insert(n, tex, bytes, limit);
            }
            Out::Error(e) => app.status = e,
        }
    }
    if got {
        ctx.request_repaint();
    }
}

/// Fotogramma corrente (segue la posizione di riproduzione): chiede quello giusto al lettore.
fn current_frame(app: &mut SonoraApp) -> Option<(u64, Option<egui::TextureId>)> {
    let pos = app.position();
    let m = &app.project.movie;
    let t = m.movie_time_at(mv::abs_at(&app.project, pos), app.movie.prefs.fine_frames as f64)?;
    let n = m.frame_index(t);
    if app.movie.main_req != Some(n) {
        if let Some(d) = &app.movie.dec {
            let _ = d.main_tx.send((n, m.frame_time(n), 0));
            app.movie.main_req = Some(n);
        }
    }
    Some((n, app.movie.main_tex.as_ref().map(|(_, t)| t.id())))
}

/// Rettangolo dell'immagine dentro `area` (con le proporzioni, al centro, se richiesto).
fn fit(area: Rect, aspect: f32, keep: bool) -> Rect {
    if !keep {
        return area;
    }
    let w = area.width().min(area.height() * aspect);
    Rect::from_center_size(area.center(), vec2(w, w / aspect))
}

fn draw_frame(ui: &Ui, area: Rect, tex: Option<egui::TextureId>, aspect: f32, keep: bool) {
    ui.painter().rect_filled(area, 0.0, Color32::BLACK);
    if let Some(t) = tex {
        ui.painter().image(t, fit(area, aspect, keep), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
    }
}

// ---------------------------------------------------------------- finestre

/// Da chiamare ogni fotogramma (finestra Filmato, Impostazioni ▸ Filmato, schermo intero).
pub fn windows(app: &mut SonoraApp, ctx: &egui::Context) {
    app.movie.ensure_loaded();
    pump(app, ctx);
    movie_window(app, ctx);
}

fn movie_name(app: &SonoraApp) -> String {
    app.project.movie.path.as_deref().and_then(|p| Path::new(p).file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| tx("Filmato", "Movie").into())
}

fn movie_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.movie.window_open || !app.project.movie.loaded() {
        return;
    }
    let cur = current_frame(app);
    let tex = cur.and_then(|c| c.1);
    let aspect = app.project.movie.aspect();
    let keep = app.movie.win.keep_aspect;
    // Schermo intero: l'immagine copre tutto lo schermo (Esc o il menu per uscire).
    if app.movie.win.fullscreen {
        let screen = ctx.content_rect();
        egui::Area::new(Id::unique("movie_fullscreen")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            draw_frame(ui, rect, tex, aspect, keep);
            resp.context_menu(|ui| context_menu(app, ui));
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.movie.win.fullscreen = false;
        }
        return;
    }
    let (w, h) = (app.project.movie.width.max(16) as f32, app.project.movie.height.max(9) as f32);
    let slider_h = 26.0;
    let mut open = true;
    let mut win = egui::Window::new(movie_name(app)).id(Id::unique("movie_window")).open(&mut open).collapsible(false).default_size(vec2(w.min(640.0), w.min(640.0) / aspect + slider_h));
    if let Some(s) = app.movie.win.size_req.take() {
        win = win.fixed_size(s + vec2(0.0, slider_h));
    } else {
        win = win.resizable(true).min_size(vec2(120.0, 90.0));
    }
    if std::mem::take(&mut app.movie.win.center_req) {
        let sz = ctx.memory(|m| m.area_rect(Id::unique("movie_window")).map(|r| r.size())).unwrap_or(vec2(w, h));
        win = win.current_pos(ctx.content_rect().center() - sz / 2.0);
    }
    win.show(ctx, |ui| {
        let avail = ui.available_size();
        let (rect, resp) = ui.allocate_exact_size(vec2(avail.x, (avail.y - slider_h).max(40.0)), Sense::click());
        draw_frame(ui, rect, tex, aspect, keep);
        resp.context_menu(|ui| context_menu(app, ui));
        // Cursore in basso: si va a una posizione del filmato, il cursore di riproduzione insegue.
        ui.horizontal(|ui| {
            let m = app.project.movie.clone();
            let mut t = movie_time_at_tick(app, app.position()).unwrap_or(0.0);
            let rate = engine::sync::rate(&app.project);
            ui.label(RichText::new(mv::format_smpte(m.movie_pos + t, rate)).monospace().size(11.0));
            ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(40.0);
            let r = ui.add(egui::Slider::new(&mut t, 0.0..=m.duration.max(0.001)).show_value(false));
            if r.changed() {
                let tick = tick_at_movie_time(app, t).max(0.0);
                app.seek(tick as u64);
            }
        });
    });
    if !open {
        app.movie.window_open = false;
    }
}

/// Menu contestuale del filmato (finestra, schermo intero).
fn context_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let (w, h) = (app.project.movie.width.max(16) as f32, app.project.movie.height.max(9) as f32);
    for (k, l) in [(0.25f32, tx("Dimensione 0,25", "0.25 Size")), (0.5, tx("Dimensione 0,5", "0.5 Size")), (1.0, tx("Dimensione originale", "Original Size")), (2.0, tx("Dimensione 2x", "2x Size")), (3.0, tx("Dimensione 3x", "3x Size"))] {
        if crate::theme::btn(ui, l).clicked() {
            app.movie.win.fullscreen = false;
            app.movie.win.size_req = Some(vec2(w * k, h * k));
            ui.close();
        }
    }
    ui.separator();
    let fs = app.movie.win.fullscreen;
    if crate::theme::btn(ui, if fs { tx("Esci da schermo intero", "Exit Full Screen") } else { tx("Attiva modalità a tutto schermo", "Enter Full Screen") }).clicked() {
        app.movie.win.fullscreen = !fs;
        ui.close();
    }
    if ui.add(crate::theme::selb(ui, app.movie.win.keep_aspect, tx("Mantieni proporzioni", "Keep Aspect Ratio"))).clicked() {
        app.movie.win.keep_aspect = !app.movie.win.keep_aspect;
        ui.close();
    }
    if crate::theme::btn(ui, tx("Centra", "Center")).clicked() {
        app.movie.win.fullscreen = false;
        app.movie.win.center_req = true;
        ui.close();
    }
}

/// Area Filmato in cima all'inspector (chiusa all'inizio), solo con un filmato aperto.
pub fn inspector_area(app: &mut SonoraApp, ui: &mut Ui) {
    if !app.project.movie.loaded() {
        app.movie.inspector_open = false;
        return;
    }
    let r = egui::CollapsingHeader::new(RichText::new(tx("Filmato", "Movie")).strong()).id_salt("movie_inspector").default_open(false).show(ui, |ui| {
        let cur = current_frame(app);
        let aspect = app.project.movie.aspect();
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, w / aspect), Sense::click());
        draw_frame(ui, rect, cur.and_then(|c| c.1), aspect, true);
        resp.context_menu(|ui| {
            if crate::theme::btn(ui, tx("Mostra finestra filmato", "Show Movie Window")).clicked() {
                app.movie.window_open = true;
                ui.close();
            }
        });
    });
    app.movie.inspector_open = r.openness > 0.0;
}

/// Contenuto di Impostazioni ▸ Filmato; true = pulsante Impostazioni progetto Filmato.
pub fn settings_ui(ui: &mut Ui, p: &mut MoviePrefs) -> bool {
    let mut proj = false;
    egui::Grid::new("movie_prefs").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label(tx("Da filmato a progetto:", "Movie to Project:"));
        ui.add(egui::Slider::new(&mut p.fine_frames, -10.0..=10.0).step_by(0.01).suffix(tx(" fot.", " fr.")));
        ui.end_row();
        ui.label(tx("Risoluzione cache:", "Cache Resolution:"));
        let names = [tx("Bassa", "Low"), tx("Media", "Medium"), tx("Alta", "High")];
        egui::ComboBox::from_id_salt("movie_cache_res").selected_text(names[p.cache_res.min(2) as usize]).show_ui(ui, |ui| {
            for (i, n) in names.iter().enumerate() {
                crate::theme::sel_value(ui, &mut p.cache_res, i as u8, *n);
            }
        });
        ui.end_row();
        ui.label(tx("Dimensione massima cache:", "Maximum Cache Size:"));
        ui.add(egui::Slider::new(&mut p.cache_mb, 10..=1000).logarithmic(true).suffix(" MB"));
        ui.end_row();
    });
    crate::theme::check_box(ui, &mut p.use_app_output, tx("Usa l'uscita audio di Sonora", "Use Sonora audio output"));
    crate::theme::check_box(ui, &mut p.lock_screenset, tx("Blocca la finestra filmato quando cambi screenset", "Lock movie window when changing screensets"));
    ui.add_space(6.0);
    if crate::theme::btn(ui, tx("Impostazioni progetto Filmato…", "Movie Project Settings…")).clicked() {
        proj = true;
    }
    proj
}

/// Campo SMPTE modificabile: restituisce il nuovo tempo (s) quando si conferma.
fn smpte_field(ui: &mut Ui, id: &str, secs: f64, rate: engine::timecode::FrameRate, enabled: bool) -> Option<f64> {
    let key = Id::unique(("movie_smpte", id));
    let shown = mv::format_smpte(secs, rate);
    let mut text = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| shown.clone());
    let r = ui.add_enabled(enabled, egui::TextEdit::singleline(&mut text).font(FontId::monospace(12.0)).desired_width(110.0));
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, text.clone()));
        None
    } else {
        ui.data_mut(|d| d.remove::<String>(key));
        if r.lost_focus() { mv::parse_smpte(&text, rate).filter(|v| (v - secs).abs() > 1e-9) } else { None }
    }
}

/// Impostazioni progetto ▸ Filmato.
pub fn project_settings_tab(app: &mut SonoraApp, ui: &mut Ui) {
    let rate = engine::sync::rate(&app.project);
    let on = app.project.movie.loaded();
    let m = &mut app.project.movie;
    egui::Grid::new("movie_proj").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label(tx("Posizione filmato:", "Movie Position:"));
        if let Some(v) = smpte_field(ui, "pos", m.movie_pos, rate, on) {
            m.set_movie_pos(v);
        }
        ui.end_row();
        ui.label(tx("Posizione regione:", "Region Position:"));
        if let Some(v) = smpte_field(ui, "rpos", m.border_start, rate, on) {
            m.set_region_pos(v);
        }
        ui.end_row();
        ui.label(RichText::new(tx("Bordi regione", "Region Borders")).strong());
        ui.end_row();
        ui.label(tx("Inizio:", "Start:"));
        if let Some(v) = smpte_field(ui, "bs", m.border_start, rate, on) {
            m.set_border_start(v);
        }
        ui.end_row();
        ui.label(tx("Fine:", "End:"));
        if let Some(v) = smpte_field(ui, "be", m.border_end, rate, on) {
            m.set_border_end(v);
        }
        ui.end_row();
        ui.label(tx("Lunghezza:", "Length:"));
        ui.label(RichText::new(mv::format_smpte(m.region_len(), rate)).monospace());
        ui.end_row();
        ui.label(tx("Volume filmato:", "Movie Volume:"));
        ui.horizontal(|ui| {
            ui.add(egui::Slider::new(&mut m.volume_db, mv::MIN_DB..=6.0).suffix(" dB").max_decimals(1));
            let mute = m.mute;
            if ui.add(crate::theme::selb(ui, mute, "M")).on_hover_text(tx("Silenzia la traccia audio del filmato", "Mute the movie audio track")).clicked() {
                m.mute = !mute;
            }
        });
        ui.end_row();
    });
    ui.add_space(6.0);
    if crate::theme::btn(ui, tx("Impostazioni Filmato…", "Movie Settings…")).clicked() {
        app.movie.settings_open = true;
    }
}

/// Impostazioni progetto ▸ Risorse: «Copia il file del filmato nel progetto».
pub fn assets_checkbox(app: &mut SonoraApp, ui: &mut Ui) {
    if crate::theme::check_box(ui, &mut app.project.movie.copy_into_project, tx("Copia il file del filmato nel progetto", "Copy movie file into project")).changed() && app.project.movie.copy_into_project {
        if let Some(e) = copy_into_project(&mut app.project, app.path.as_deref()) {
            app.status = e;
        }
    }
}

// ---------------------------------------------------------------- traccia globale Filmato

/// Altezza predefinita della traccia Filmato.
pub const TRACK_H: f32 = 44.0;

/// Disegna la traccia globale Filmato a partire da `y`; restituisce la nuova `y`.
pub fn track_row(app: &mut SonoraApp, ui: &mut Ui, left: f32, lanes_left: f32, right: f32, y: f32, view: View) -> f32 {
    if !app.movie.show_track {
        return y;
    }
    let h = if app.movie.track_h > 0.0 { app.movie.track_h } else { TRACK_H };
    let head = Rect::from_min_max(pos2(left, y), pos2(lanes_left, y + h));
    let lane = Rect::from_min_max(pos2(lanes_left, y), pos2(right, y + h));
    ui.painter().rect_filled(head, 0.0, theme::PANEL);
    // Menu Filmato dell'intestazione.
    let lr = Rect::from_min_size(head.min, vec2(head.width().min(140.0), h));
    let hr = ui.interact(lr, Id::unique("movie_track_head"), Sense::click());
    ui.painter().text(head.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, format!("{} ⌄", tx("Filmato", "Movie")), FontId::proportional(11.0), if hr.hovered() { theme::TEXT } else { theme::TEXT_DIM });
    egui::Popup::menu(&hr).show(|ui| header_menu(app, ui));
    ui.painter().rect_filled(lane, 0.0, theme::LANE_ALT);
    ui.painter().line_segment([head.left_bottom(), lane.right_bottom()], Stroke::new(1.0, Color32::BLACK));
    let grip = Rect::from_min_max(pos2(head.left(), head.bottom() - 3.0), pos2(head.right(), head.bottom() + 2.0));
    let gr = ui.interact(grip, Id::unique("movie_track_h"), Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical);
    if gr.dragged() {
        app.movie.track_h = (h + gr.drag_delta().y).clamp(20.0, 160.0);
    }
    lane_ui(app, ui, lane, view);
    y + h
}

/// Menu Filmato dell'intestazione della traccia Filmato.
fn header_menu(app: &mut SonoraApp, ui: &mut Ui) {
    if crate::theme::btn(ui, tx("Apri filmato…", "Open Movie…")).clicked() {
        ui.close();
        open_movie(app);
    }
    if ui.add_enabled(app.project.movie.loaded(), crate::theme::btnw(ui, tx("Rimuovi filmato", "Remove Movie"))).clicked() {
        ui.close();
        remove_movie(app);
    }
    ui.separator();
    crate::movieaudio::movie_header_items(app, ui);
}

fn lane_ui(app: &mut SonoraApp, ui: &mut Ui, lane: Rect, view: View) {
    let resp = ui.interact(lane, Id::unique("movie_track_lane"), Sense::click());
    // Matita: un clic in un punto qualsiasi della traccia apre un filmato.
    if resp.clicked() && app.tool == crate::app::Tool::Pencil {
        open_movie(app);
    }
    resp.context_menu(|ui| {
        crate::movieaudio::movie_context_items(app, ui);
    });
    if !app.project.movie.loaded() {
        return;
    }
    let m = app.project.movie.clone();
    let p = &app.project;
    let x_of = |s: f64| view.x(mv::tick_at(p, s));
    let abs_of = |x: f32| mv::abs_at(p, view.tick(x));
    let inner = lane.shrink2(vec2(0.0, 2.0));
    let tw = inner.height() * m.aspect();
    let x0 = x_of(m.border_start).max(lane.left());
    let x1 = x_of(m.border_end).min(lane.right());
    if x1 <= x0 {
        return;
    }
    let region = Rect::from_min_max(pos2(x0, inner.top()), pos2(x1, inner.bottom()));
    let painter = ui.painter().with_clip_rect(lane.intersect(ui.clip_rect()));
    painter.rect_filled(region, 2.0, Color32::from_gray(20));
    let slots = m.thumbnails(tw, &x_of, &abs_of, (lane.left(), lane.right()));
    let res = app.movie.thumb_res.max(1);
    for (i, &(x, f)) in slots.iter().enumerate() {
        // Ogni miniatura si ferma dove inizia la successiva.
        let end = slots.get(i + 1).map(|s| s.0).unwrap_or(f32::MAX).min(x + tw).min(x1);
        let r = Rect::from_min_max(pos2(x, inner.top()), pos2(end, inner.bottom()));
        match app.movie.thumbs.get(f) {
            Some(t) => {
                let u1 = ((end - x) / tw).clamp(0.0, 1.0);
                painter.image(t, r, Rect::from_min_max(Pos2::ZERO, pos2(u1, 1.0)), Color32::WHITE);
            }
            None => {
                if !app.movie.thumbs.pending.contains(&f) {
                    if let Some(d) = &app.movie.dec {
                        let _ = d.thumb_tx.send((f, m.frame_time(f), res));
                        app.movie.thumbs.pending.insert(f);
                    }
                }
                painter.rect_filled(r.shrink(1.0), 0.0, Color32::from_gray(45));
            }
        }
        painter.line_segment([r.left_top(), r.left_bottom()], Stroke::new(1.0, Color32::from_gray(10)));
    }
    painter.rect_stroke(region, 2.0, Stroke::new(1.0, Color32::from_gray(90)), egui::StrokeKind::Inside);
    resp.on_hover_text(movie_name(app));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_lru_rispetta_il_limite() {
        let ctx = egui::Context::default();
        let mut c = ThumbCache::default();
        let img = || egui::ColorImage::new([4, 4], vec![Color32::BLACK; 16]);
        for f in 0..5u64 {
            let t = ctx.load_texture(format!("t{f}"), img(), Default::default());
            c.pending.insert(f);
            c.insert(f, t, 100, 300);
        }
        assert_eq!(c.map.len(), 3);
        assert!(c.bytes <= 300);
        assert!(c.pending.is_empty());
        // Le più vecchie sono uscite; usarne una la tiene in cache.
        assert!(c.get(0).is_none() && c.get(2).is_some());
        let t = ctx.load_texture("t9", img(), Default::default());
        c.insert(9, t, 100, 300);
        assert!(c.get(2).is_some() && c.get(3).is_none());
    }

    #[test]
    fn proporzioni_dell_immagine() {
        let r = fit(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0)), 2.0, true);
        assert_eq!(r.size(), vec2(400.0, 200.0));
        assert_eq!(r.center(), pos2(200.0, 200.0));
        let r = fit(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 100.0)), 2.0, true);
        assert_eq!(r.size(), vec2(200.0, 100.0));
        assert_eq!(fit(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 100.0)), 2.0, false).size(), vec2(400.0, 100.0));
    }

    #[test]
    fn copia_nel_progetto_e_percorsi() {
        let dir = std::env::temp_dir().join(format!("sonora_movie_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let src = dir.join("clip.mov");
        std::fs::write(&src, b"x").unwrap();
        let pf = dir.join("Brano.sonora");
        let mut p = engine::Project::default();
        p.movie.open(&src.to_string_lossy(), MovieInfo { duration: 1.0, fps: 25.0, width: 2, height: 2 }, 0.0);
        // Senza copia: il percorso resta assoluto.
        assert!(on_save(&mut p, None, &pf).is_none());
        assert_eq!(p.movie.path.as_deref(), Some(&*src.to_string_lossy()));
        // Con copia: file nella cartella del progetto, percorso relativo.
        p.movie.copy_into_project = true;
        assert!(on_save(&mut p, None, &pf).is_none());
        let rel = p.movie.path.clone().unwrap();
        assert!(!Path::new(&rel).is_absolute());
        assert!(crate::audiopool::resolve(&rel, Some(&pf)).exists());
        // Salva come altrove: copiato di nuovo accanto al nuovo progetto.
        let pf2 = dir.join("sub").join("Altro.sonora");
        std::fs::create_dir_all(pf2.parent().unwrap()).unwrap();
        assert!(on_save(&mut p, Some(&pf), &pf2).is_none());
        assert!(crate::audiopool::resolve(p.movie.path.as_deref().unwrap(), Some(&pf2)).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lettore_di_prova_e_sincronia() {
        // Fuori da Windows il lettore apre solo il filmato di prova.
        if cfg!(windows) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("sonora_movie_dec_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("prova.mp4");
        std::fs::write(&f, b"x").unwrap();
        unsafe { std::env::set_var("SONORA_FAKE_MOVIE", "1") };
        let (d, probe) = Decoder::open(&f).expect("filmato di prova");
        assert_eq!((probe.fps, probe.width), (25.0, 320));
        d.main_tx.send((50, 2.0, 0)).unwrap();
        d.thumb_tx.send((75, 3.0, 40)).unwrap();
        let mut got = (false, false);
        for _ in 0..2 {
            match d.rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap() {
                Out::Main(n, fr) => {
                    assert_eq!(n, 50);
                    assert_eq!(fr.rgba, crate::moviedec::synthetic_frame(50, 320, 180).rgba);
                    got.0 = true;
                }
                Out::Thumb(n, fr) => {
                    assert_eq!((n, fr.h), (75, 40));
                    got.1 = true;
                }
                Out::Error(e) => panic!("{e}"),
            }
        }
        assert_eq!(got, (true, true));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
