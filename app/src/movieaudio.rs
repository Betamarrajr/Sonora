//! Fase 18 (agente C): audio del filmato e marcatori di taglio scena.
//!
//! - File ▸ Filmato ▸ Importa audio dal filmato: le tracce audio del filmato diventano file audio
//!   (con il nome del filmato) e regioni allineate all'inizio del filmato; l'audio incorporato
//!   viene silenziato (la riproduzione avviene dall'area Tracce).
//! - File ▸ Filmato ▸ Esporta audio nel filmato: bounce del progetto (tra i localizzatori se il
//!   ciclo è attivo, altrimenti tra inizio e fine del filmato) e nuovo filmato con il video
//!   originale, le tracce audio originali abilitate e il nuovo audio.
//! - Vai ▸ Altro ▸ Crea/Rimuovi marcatori scena filmato, set di marcatori, conversioni nella
//!   lista dei marcatori, richiesta alla rimozione del filmato.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Color32, Pos2, RichText, Stroke, Ui};
use engine::lang::tx;
use engine::movmux::{self, PcmFormat};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, mpsc};

/// Intervallo del filmato per i marcatori di scena (sottomenu di Vai ▸ Altro).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    /// Selezione a cornice, poi ciclo, poi regioni selezionate, altrimenti tutto.
    Auto,
    All,
    Cycle,
    Marquee,
    Regions,
}

impl Range {
    pub const MENU: [Range; 5] = [Range::Auto, Range::All, Range::Cycle, Range::Marquee, Range::Regions];

    pub fn label(self) -> &'static str {
        match self {
            Range::Auto => tx("Intervallo automatico", "Auto Range"),
            Range::All => tx("Intero filmato", "Entire Movie"),
            Range::Cycle => tx("Area ciclo", "Cycle Area"),
            Range::Marquee => tx("Selezione a cornice", "Marquee Selection"),
            Range::Regions => tx("Regioni selezionate", "Selected Regions"),
        }
    }
}

/// Una traccia audio del filmato nei dialoghi (`n` = ordine tra le tracce audio).
#[derive(Clone, Debug)]
struct AudioRow {
    n: usize,
    /// Indice in `movmux::Movie::tracks` (None se il file non è ISO/QuickTime).
    iso: Option<usize>,
    label: String,
    on: bool,
}

struct ImportDlg {
    path: PathBuf,
    rows: Vec<AudioRow>,
    separate: bool,
}

struct ExportDlg {
    src: PathBuf,
    out: String,
    aac: bool,
    rate: u32,
    bits: u16,
    rows: Vec<AudioRow>,
    /// Il filmato si riscrive senza ricodifica (ISO/QuickTime).
    iso: bool,
    /// Intervallo nel progetto (tick) e nel filmato (s).
    ticks: (u64, u64),
    secs: (f64, f64),
}

struct Scan {
    progress: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<Result<Vec<f64>, String>>,
    range: (u64, u64),
}

enum JobKind {
    /// File scritti per le tracce audio del filmato; posizione e tracce di destinazione.
    Import { separate: bool, at: u64, tracks: Vec<u64> },
    Export,
}

struct Job {
    kind: JobKind,
    rx: mpsc::Receiver<Result<Vec<PathBuf>, String>>,
}

/// Stato della fase in `SonoraApp::movie_audio`.
#[derive(Default)]
pub struct MovieAudioState {
    import: Option<ImportDlg>,
    export: Option<ExportDlg>,
    scan: Option<Scan>,
    job: Option<Job>,
    /// Rimozione del filmato con marcatori di scena: chiede se toglierli.
    ask_remove_scene: bool,
    /// Nome per "Nuovo set" (false) o "Rinomina set" (true).
    set_name: Option<(bool, String)>,
    /// Appunti della lista dei marcatori (Taglia/Incolla), con il flag "di scena".
    clip: Option<(engine::Marker, bool)>,
}

// ---------------------------------------------------------------------------------------------
// Tracce audio del filmato
// ---------------------------------------------------------------------------------------------

/// Tracce audio del filmato con la descrizione per i dialoghi.
fn audio_rows(path: &Path) -> Result<(Vec<AudioRow>, bool), String> {
    match movmux::read(path) {
        Ok(m) => {
            let rows = m
                .audio_tracks()
                .into_iter()
                .enumerate()
                .map(|(n, i)| {
                    let t = m.tracks[i].info(i, m.timescale);
                    AudioRow { n, iso: Some(i), label: describe(n, &t.codec, t.sample_rate, t.channels, &t.language), on: true }
                })
                .collect();
            Ok((rows, true))
        }
        Err(e) => {
            let rows = mf::list_audio(path).map_err(|e2| if e2.is_empty() { e } else { e2 })?;
            Ok((rows.into_iter().enumerate().map(|(n, (codec, rate, ch))| AudioRow { n, iso: None, label: describe(n, &codec, rate, ch, ""), on: true }).collect(), false))
        }
    }
}

fn describe(n: usize, codec: &str, rate: u32, ch: u16, lang: &str) -> String {
    let chs = match ch {
        1 => tx("mono", "mono").to_string(),
        2 => tx("stereo", "stereo").to_string(),
        c => engine::tf!("{} canali", "{} channels", c),
    };
    let mut s = engine::tf!("Traccia audio {}: {}, {} Hz, {}", "Audio track {}: {}, {} Hz, {}", n + 1, codec, rate, chs);
    if !lang.is_empty() && lang != "und" {
        s.push_str(&format!(" ({lang})"));
    }
    s
}

/// Decodifica la traccia audio `n` del filmato (Windows: Media Foundation, poi symphonia).
fn decode_track(path: &Path, n: usize) -> Result<engine::AudioData, String> {
    match mf::extract_audio(path, n) {
        Ok(d) => Ok(d),
        Err(e) => movmux::decode_audio_track(path, n).map_err(|e2| if e.is_empty() { e2 } else { format!("{e}; {e2}") }),
    }
}

/// Nome libero nella cartella: "<nome>.wav", poi "<nome> 2.wav"…
fn free_name(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let mut p = dir.join(format!("{base}.{ext}"));
    let mut k = 2;
    while p.exists() {
        p = dir.join(format!("{base} {k}.{ext}"));
        k += 1;
    }
    p
}

/// Nomi dei file importati: il nome del filmato (con il numero della traccia se più d'una).
pub fn import_names(stem: &str, picked: &[usize], total: usize) -> Vec<String> {
    picked.iter().map(|&n| if total > 1 && picked.len() > 1 { format!("{stem} #{}", n + 1) } else { stem.to_string() }).collect()
}

/// Posizione (tick) dell'inizio del filmato.
fn movie_start_tick(app: &SonoraApp) -> u64 {
    engine::movie::tick_at(&app.project, app.project.movie.movie_pos).round().max(0.0) as u64
}

pub fn open_import(app: &mut SonoraApp) {
    let Some(path) = crate::movie::movie_path(app).filter(|_| app.project.movie.loaded()) else {
        app.status = tx("Nessun filmato aperto nel progetto", "No movie open in the project").into();
        return;
    };
    match audio_rows(&path) {
        Ok((rows, _)) if rows.is_empty() => app.status = tx("Il filmato non contiene tracce audio", "The movie contains no audio tracks").into(),
        Ok((rows, _)) => app.movie_audio.import = Some(ImportDlg { path, rows, separate: true }),
        Err(e) => app.status = engine::tf!("Importa audio dal filmato: {}", "Import Audio from Movie: {}", e),
    }
}

fn start_import(app: &mut SonoraApp, d: ImportDlg) {
    let picked: Vec<usize> = d.rows.iter().filter(|r| r.on).map(|r| r.n).collect();
    if picked.is_empty() {
        return;
    }
    let stem = d.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Movie".into());
    let names = import_names(&stem, &picked, d.rows.len());
    let dir = crate::audiopool::record_dir(app.path.as_deref());
    let path = d.path.clone();
    let (txc, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let r = (|| {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            for (n, name) in picked.iter().zip(&names) {
                let data = decode_track(&path, *n)?;
                let p = free_name(&dir, name, "wav");
                engine::render::write_audio(&p, &data, engine::render::FileFormat::Wav, 24)?;
                out.push(p);
            }
            Ok(out)
        })();
        let _ = txc.send(r);
    });
    // Tracce audio selezionate (senza "Su tracce separate" l'audio va su queste).
    let tracks: Vec<u64> = app.selected_tracks().into_iter().filter(|t| app.project.track(*t).is_some_and(|t| t.is_audio())).collect();
    app.movie_audio.job = Some(Job { kind: JobKind::Import { separate: d.separate, at: movie_start_tick(app), tracks }, rx });
    app.status = tx("Importazione dell'audio dal filmato…", "Importing audio from movie…").into();
}

/// Mette i file importati nel progetto: una traccia nuova per traccia del filmato ("Su tracce
/// separate") o le tracce audio selezionate, nell'ordine. L'audio incorporato viene silenziato.
fn finish_import(app: &mut SonoraApp, files: &[PathBuf], separate: bool, at: u64, tracks: &[u64]) {
    for (k, f) in files.iter().enumerate() {
        let t = if separate { None } else { tracks.get(k).copied() };
        app.import_audio_files_ext(std::slice::from_ref(f), t, at, None);
    }
    app.project.movie.mute = true;
    app.status = engine::tf!("Audio importato dal filmato: {} file (audio del filmato silenziato)", "Audio imported from movie: {} file(s) (movie audio muted)", files.len());
}

// ---------------------------------------------------------------------------------------------
// Esporta audio nel filmato
// ---------------------------------------------------------------------------------------------

/// Intervallo dell'esportazione: tra i localizzatori con il ciclo, altrimenti l'intero filmato.
/// Restituisce i tick del progetto e i secondi del filmato.
pub fn export_range(p: &engine::Project) -> ((u64, u64), (f64, f64)) {
    let m = &p.movie;
    let (t0, t1) = if p.loop_enabled && p.loop_end > p.loop_start {
        (p.loop_start, p.loop_end)
    } else {
        let a = engine::movie::tick_at(p, m.movie_pos).max(0.0).round() as u64;
        let b = engine::movie::tick_at(p, m.movie_pos + m.duration).max(0.0).round() as u64;
        (a, b.max(a + 1))
    };
    let a = (engine::movie::abs_at(p, t0 as f64) - m.movie_pos).clamp(0.0, m.duration);
    let b = (engine::movie::abs_at(p, t1 as f64) - m.movie_pos).clamp(a, m.duration);
    ((t0, t1), (a, b))
}

pub fn open_export(app: &mut SonoraApp) {
    let Some(src) = crate::movie::movie_path(app).filter(|_| app.project.movie.loaded()) else {
        app.status = tx("Nessun filmato aperto nel progetto", "No movie open in the project").into();
        return;
    };
    let (mut rows, iso) = match audio_rows(&src) {
        Ok(r) => r,
        Err(_) if cfg!(windows) => (Vec::new(), false),
        Err(e) => {
            app.status = engine::tf!("Esporta audio nel filmato: {}", "Export Audio to Movie: {}", e);
            return;
        }
    };
    // Le tracce originali restano fuori finché non si abilitano: il nuovo audio le sostituisce.
    for r in rows.iter_mut() {
        r.on = false;
    }
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Movie".into());
    let aac = mf::AAC_AVAILABLE;
    let ext = if aac && !src.extension().is_some_and(|e| e.eq_ignore_ascii_case("mov")) { "mp4" } else { "mov" };
    let out = src.with_file_name(format!("{stem} Sonora.{ext}")).to_string_lossy().into_owned();
    let (ticks, secs) = export_range(&app.project);
    app.movie_audio.export = Some(ExportDlg { src, out, aac: aac || !iso, rate: 48000, bits: 24, rows, iso, ticks, secs });
}

/// Contenitore e nome del file in uscita: PCM solo nei .mov; AAC nei .mov o .mp4/.m4v.
pub fn output_path(out: &str, aac: bool, iso: bool) -> (PathBuf, bool) {
    let p = PathBuf::from(out);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !iso {
        return (p.with_extension("mp4"), false);
    }
    if !aac {
        return (if ext == "mov" { p } else { p.with_extension("mov") }, true);
    }
    match ext.as_str() {
        "mov" => (p, true),
        "mp4" | "m4v" => (p, false),
        _ => (p.with_extension("mp4"), false),
    }
}

fn start_export(app: &mut SonoraApp, d: &ExportDlg) -> Result<(), String> {
    let (out, mov) = output_path(&d.out, d.aac, d.iso);
    if out == d.src {
        return Err(tx("Il nuovo filmato deve essere un file diverso dall'originale", "The new movie must be a different file from the original").into());
    }
    // Bounce del progetto nell'intervallo, alla frequenza scelta.
    let rate = if d.aac { if d.rate == 44100 { 44100 } else { 48000 } } else { d.rate };
    let o = engine::render::RenderOpts {
        tracks: app.project.tracks.iter().map(|t| t.id).collect(),
        start: d.ticks.0,
        end: d.ticks.1.max(d.ticks.0 + 1),
        tail: false,
        bypass_fx: false,
        vol_pan: true,
        multi_out: true,
        with_sends: true,
        regions: Vec::new(),
        master: true,
    };
    let mut data = app.render_opts_sr(&o, rate);
    // Il filmato inizia prima del progetto: silenzio davanti.
    let pad = engine::movie::abs_at(&app.project, d.ticks.0 as f64) - (app.project.movie.movie_pos + d.secs.0);
    if pad > 0.0 {
        let n = (pad * rate as f64).round() as usize;
        for c in data.channels.iter_mut() {
            c.splice(0..0, std::iter::repeat_n(0.0, n));
        }
    }
    let want = ((d.secs.1 - d.secs.0) * rate as f64).round() as usize;
    for c in data.channels.iter_mut() {
        c.resize(want.max(1), 0.0);
    }
    let keep_iso: Vec<usize> = d.rows.iter().filter(|r| r.on).filter_map(|r| r.iso).collect();
    let keep_n: Vec<usize> = d.rows.iter().filter(|r| r.on).map(|r| r.n).collect();
    let (src, aac, iso, range) = (d.src.clone(), d.aac, d.iso, d.secs);
    let fmt = match d.bits {
        16 => PcmFormat::Int16,
        32 => PcmFormat::Float32,
        _ => PcmFormat::Int24,
    };
    let (txc, rx) = mpsc::channel();
    let outp = out.clone();
    std::thread::spawn(move || {
        let r = (|| -> Result<(), String> {
            if !iso {
                return mf::transcode(&src, &outp, &keep_n, range, &data);
            }
            if aac {
                let tmp = std::env::temp_dir().join(format!("sonora_movie_audio_{}.m4a", std::process::id()));
                crate::mfenc::encode(&tmp, &data, crate::mfenc::Codec::Aac, 192)?;
                let r = movmux::export_audio_to_movie(&src, &outp, &keep_iso, range, movmux::NewAudio::Aac(&tmp), mov);
                let _ = std::fs::remove_file(&tmp);
                r
            } else {
                movmux::export_audio_to_movie(&src, &outp, &keep_iso, range, movmux::NewAudio::Pcm(&data, fmt), mov)
            }
        })();
        let _ = txc.send(r.map(|_| vec![outp]));
    });
    app.movie_audio.job = Some(Job { kind: JobKind::Export, rx });
    app.status = tx("Esportazione dell'audio nel filmato…", "Exporting audio to movie…").into();
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Marcatori di scena
// ---------------------------------------------------------------------------------------------

/// Intervallo (tick) del comando; None se manca ciò che serve (es. nessuna cornice).
pub fn range_ticks(app: &SonoraApp, r: Range) -> Option<(u64, u64)> {
    let p = &app.project;
    let marquee = app.marquee.as_ref().filter(|m| m.end > m.start).map(|m| (m.start, m.end));
    let cycle = (p.loop_enabled && p.loop_end > p.loop_start).then_some((p.loop_start, p.loop_end));
    let regs: Vec<(u64, u64)> = app.selected_region_ids().into_iter().filter_map(|id| app.region_ref(id).map(|r| (r.start, r.start + r.length))).collect();
    let regions = (!regs.is_empty()).then(|| (regs.iter().map(|r| r.0).min().unwrap_or(0), regs.iter().map(|r| r.1).max().unwrap_or(0)));
    match r {
        Range::Auto => Some(engine::moviecut::auto_range(marquee, cycle, regions)),
        Range::All => Some((0, u64::MAX)),
        Range::Cycle => cycle,
        Range::Marquee => marquee,
        Range::Regions => regions,
    }
}

/// Vai ▸ Altro ▸ Crea marcatori scena filmato: cerca i tagli nell'intervallo (in sottofondo).
pub fn create_scene_markers(app: &mut SonoraApp, r: Range) {
    let Some(path) = crate::movie::movie_path(app).filter(|_| app.project.movie.loaded()) else {
        app.status = tx("Nessun filmato aperto nel progetto", "No movie open in the project").into();
        return;
    };
    if app.movie_audio.scan.is_some() {
        return;
    }
    let Some(range) = range_ticks(app, r) else {
        app.status = tx("Nessun intervallo per i marcatori di scena", "No range for the scene markers").into();
        return;
    };
    let m = app.project.movie.clone();
    let abs = |t: u64| if t == u64::MAX { f64::INFINITY } else { engine::movie::abs_at(&app.project, t as f64) };
    // Tempo del filmato nella regione del filmato.
    let t0 = (abs(range.0).max(m.border_start) - m.movie_pos).max(0.0);
    let t1 = (abs(range.1).min(m.border_end) - m.movie_pos).min(m.duration);
    if t1 <= t0 {
        app.status = tx("L'intervallo non contiene il filmato", "The range does not contain the movie").into();
        return;
    }
    let fps = m.fps.max(1.0);
    let progress = Arc::new(AtomicU32::new(0));
    let cancel = Arc::new(AtomicBool::new(false));
    let (txc, rx) = mpsc::channel();
    let (pg, cc) = (progress.clone(), cancel.clone());
    std::thread::spawn(move || {
        let _ = txc.send(scan_cuts(&path, t0, t1, fps, &pg, &cc));
    });
    app.movie_audio.scan = Some(Scan { progress, cancel, rx, range });
}

/// Legge i fotogrammi in ordine e cerca i tagli di scena (secondi del filmato).
fn scan_cuts(path: &Path, t0: f64, t1: f64, fps: f64, progress: &AtomicU32, cancel: &AtomicBool) -> Result<Vec<f64>, String> {
    let (mut reader, _) = crate::moviedec::Reader::open(path)?;
    let fd = 1.0 / fps;
    let n0 = (t0 * fps).floor() as u64;
    let n1 = ((t1 * fps).ceil() as u64).max(n0 + 1);
    let mut det = engine::moviecut::CutDetector::new();
    for n in n0..n1 {
        if cancel.load(Ordering::Relaxed) {
            return Err(tx("Ricerca dei tagli annullata", "Scene cut search cancelled").into());
        }
        let f = reader.frame_at(n as f64 * fd + 1e-4)?.downscale(160, 90);
        det.push(n as f64 * fd, &rgb(&f));
        progress.store(((n - n0 + 1) * 1000 / (n1 - n0)) as u32, Ordering::Relaxed);
    }
    Ok(det.finish())
}

fn rgb(f: &crate::moviedec::Frame) -> engine::moviecut::Frame {
    let rgb = f.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    engine::moviecut::Frame { w: f.w as usize, h: f.h as usize, rgb }
}

/// Mette nel progetto i marcatori per i tagli trovati (bloccati SMPTE).
pub fn apply_cuts(p: &mut engine::Project, cuts: &[f64], range: (u64, u64)) -> usize {
    let m = p.movie.clone();
    engine::moviecut::create_scene_markers(p, cuts, &|p, c| engine::movie::tick_at(p, m.abs_for_movie_time(c, 0.0)), range)
}

/// Vai ▸ Altro ▸ Rimuovi marcatori scena filmato.
pub fn remove_scene_markers(app: &mut SonoraApp, r: Range) {
    let Some(range) = range_ticks(app, r) else {
        app.status = tx("Nessun intervallo per i marcatori di scena", "No range for the scene markers").into();
        return;
    };
    let n = engine::moviecut::remove_scene_markers(&mut app.project, range);
    app.status = engine::tf!("Marcatori di scena rimossi: {}", "Scene markers removed: {}", n);
}

/// Traccia Filmato ▸ menu Filmato ▸ Crea set di marcatori dai tagli di scena: un set nuovo con i
/// marcatori di scena dell'intervallo automatico.
pub fn create_marker_set_from_cuts(app: &mut SonoraApp) {
    if !app.project.movie.loaded() || app.movie_audio.scan.is_some() {
        return;
    }
    engine::moviecut::new_set(&mut app.project, tx("Tagli di scena", "Scene Cuts"));
    create_scene_markers(app, Range::Auto);
}

/// Prima di "Rimuovi filmato": con marcatori di scena chiede se toglierli o lasciarli.
pub fn on_remove_movie(app: &mut SonoraApp) {
    engine::moviecut::prune(&mut app.project);
    if !app.project.movie_cut.scene.is_empty() {
        app.movie_audio.ask_remove_scene = true;
    }
}

pub fn is_scene(app: &SonoraApp, id: u64) -> bool {
    engine::moviecut::is_scene(&app.project, id)
}

/// Icona dell'orologio dei marcatori di scena (disegnata: non serve un glifo del font).
pub fn clock(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    p.circle_stroke(c, r, Stroke::new(1.0, col));
    p.line_segment([c, c + egui::vec2(0.0, -r * 0.7)], Stroke::new(1.0, col));
    p.line_segment([c, c + egui::vec2(r * 0.55, 0.0)], Stroke::new(1.0, col));
}

// ---------------------------------------------------------------------------------------------
// Menu
// ---------------------------------------------------------------------------------------------

/// File ▸ Filmato: Importa audio da filmato / Esporta audio su filmato.
pub fn file_menu_items(app: &mut SonoraApp, m: &mut crate::menumodel::Mb) {
    let on = app.project.movie.loaded() && app.movie_audio.job.is_none();
    if m.cmd(app, on, tx("Importa audio da filmato", "Import Audio from Movie"), crate::keys::Action::ImportMovieAudio) {
        open_import(app);
    }
    if m.cmd(app, on, tx("Esporta audio su filmato…", "Export Audio to Movie…"), crate::keys::Action::ExportMovieAudio) {
        open_export(app);
    }
}

/// Navigazione ▸ Altro: sottomenu Crea / Rimuovi marcatori di taglio scena filmato (ordine di Logic).
pub fn navigate_menu(app: &mut SonoraApp, m: &mut crate::menumodel::Mb) {
    let loaded = app.project.movie.loaded();
    const ORDER: [Option<Range>; 7] = [Some(Range::Auto), None, Some(Range::Marquee), Some(Range::Cycle), Some(Range::Regions), None, Some(Range::All)];
    m.sub(loaded && app.movie_audio.scan.is_none(), tx("Crea marcatori di taglio scena filmato", "Create Movie Scene Cut Markers"), |m| {
        for r in ORDER {
            let Some(r) = r else {
                m.sep();
                continue;
            };
            let en = range_ticks(app, r).is_some();
            let hit = if r == Range::Auto { m.cmd(app, en, r.label(), crate::keys::Action::CreateSceneMarkersAuto) } else { m.item(en, r.label(), "") };
            if hit {
                create_scene_markers(app, r);
            }
        }
    });
    let any = !app.project.movie_cut.scene.is_empty();
    m.sub(any, tx("Rimuovi marcatori di taglio scena filmato", "Remove Movie Scene Cut Markers"), |m| {
        for r in ORDER {
            let Some(r) = r else {
                m.sep();
                continue;
            };
            let label = if r == Range::All { tx("Tutti i marcatori scena", "All Scene Markers") } else { r.label() };
            let en = range_ticks(app, r).is_some();
            let hit = if r == Range::Auto { m.cmd(app, en, label, crate::keys::Action::RemoveSceneMarkersAuto) } else { m.item(en, label, "") };
            if hit {
                remove_scene_markers(app, r);
            }
        }
    });
}

/// Menu contestuale della traccia Filmato.
pub fn movie_context_items(app: &mut SonoraApp, ui: &mut Ui) {
    let on = app.project.movie.loaded() && app.movie_audio.job.is_none();
    if ui.add_enabled(on, crate::theme::btnw(ui, tx("Importa audio dal filmato", "Import Audio from Movie"))).clicked() {
        ui.close();
        open_import(app);
    }
    if ui.add_enabled(on, crate::theme::btnw(ui, tx("Esporta audio nel filmato…", "Export Audio to Movie…"))).clicked() {
        ui.close();
        open_export(app);
    }
}

/// Menu Filmato dell'intestazione della traccia Filmato.
pub fn movie_header_items(app: &mut SonoraApp, ui: &mut Ui) {
    if ui.add_enabled(app.project.movie.loaded() && app.movie_audio.scan.is_none(), crate::theme::btnw(ui, tx("Crea set di marcatori dai tagli di scena", "Create Marker Set from Scene Cuts"))).clicked() {
        ui.close();
        create_marker_set_from_cuts(app);
    }
}

/// Menu "Set di marcatori" (lista dei marcatori e intestazione della traccia Marcatori).
pub fn marker_set_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let name = engine::moviecut::active_set_name(&app.project);
    crate::theme::menu_btn(ui, engine::tf!("Set di marcatori: {}", "Marker Set: {}", name), |ui| marker_set_items(app, ui));
}

pub fn marker_set_items(app: &mut SonoraApp, ui: &mut Ui) {
    if crate::theme::btn(ui, tx("Nuovo set…", "New Set…")).clicked() {
        ui.close();
        app.movie_audio.set_name = Some((false, tx("Set di marcatori", "Marker Set").into()));
    }
    if crate::theme::btn(ui, tx("Duplica set", "Duplicate Set")).clicked() {
        ui.close();
        engine::moviecut::duplicate_set(&mut app.project);
    }
    if crate::theme::btn(ui, tx("Rinomina set…", "Rename Set…")).clicked() {
        ui.close();
        app.movie_audio.set_name = Some((true, engine::moviecut::active_set_name(&app.project)));
    }
    if crate::theme::btn(ui, tx("Elimina set", "Delete Set")).clicked() {
        ui.close();
        engine::moviecut::delete_set(&mut app.project);
    }
    ui.separator();
    let _ = crate::theme::sel_label(ui, true, engine::moviecut::active_set_name(&app.project));
    let names: Vec<String> = app.project.movie_cut.sets.iter().map(|s| s.name.clone()).collect();
    for (i, n) in names.iter().enumerate() {
        if crate::theme::sel_label(ui, false, n).clicked() {
            ui.close();
            engine::moviecut::switch_set(&mut app.project, i);
        }
    }
}

/// Lista dei marcatori ▸ Modifica: Taglia / Incolla (anche i marcatori di scena).
pub fn marker_list_edit(app: &mut SonoraApp, ui: &mut Ui, sel: Option<u64>) {
    if ui.add_enabled(sel.is_some(), crate::theme::btnw(ui, tx("Taglia", "Cut"))).clicked() {
        ui.close();
        if let Some(id) = sel {
            if let Some(m) = app.project.markers.iter().find(|m| m.id == id).cloned() {
                app.movie_audio.clip = Some((m, is_scene(app, id)));
                app.project.markers.retain(|m| m.id != id);
                engine::moviecut::prune(&mut app.project);
                app.win.selected_marker_row = None;
            }
        }
    }
    if ui.add_enabled(app.movie_audio.clip.is_some(), crate::theme::btnw(ui, tx("Incolla", "Paste"))).clicked() {
        ui.close();
        if let Some((mut m, scene)) = app.movie_audio.clip.clone() {
            m.id = app.project.alloc_id();
            m.tick = app.position().max(0.0) as u64;
            app.project.markers.retain(|x| x.tick != m.tick);
            let id = m.id;
            app.project.markers.push(m);
            app.project.normalize_markers();
            engine::moviecut::set_scene(&mut app.project, id, scene);
        }
    }
}

/// Lista dei marcatori ▸ Opzioni: Converti in marcatore standard / di scena.
pub fn marker_list_options(app: &mut SonoraApp, ui: &mut Ui, sel: Option<u64>) {
    let scene = sel.is_some_and(|id| is_scene(app, id));
    if ui.add_enabled(scene, crate::theme::btnw(ui, tx("Converti in marcatore standard", "Convert to Standard Marker"))).clicked() {
        ui.close();
        if let Some(id) = sel {
            engine::moviecut::set_scene(&mut app.project, id, false);
        }
    }
    if ui.add_enabled(sel.is_some() && !scene, crate::theme::btnw(ui, tx("Converti in marcatore di scena", "Convert to Scene Marker"))).clicked() {
        ui.close();
        if let Some(id) = sel {
            engine::moviecut::set_scene(&mut app.project, id, true);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Finestre e lavori in sottofondo
// ---------------------------------------------------------------------------------------------

pub fn windows(app: &mut SonoraApp, ctx: &egui::Context) {
    // Marcatori di scena eliminati altrove (traccia, lista): l'elenco si aggiorna.
    if !app.project.movie_cut.scene.is_empty() {
        engine::moviecut::prune(&mut app.project);
    }
    poll(app, ctx);
    import_window(app, ctx);
    export_window(app, ctx);
    scan_window(app, ctx);
    set_name_window(app, ctx);
    if app.movie_audio.ask_remove_scene {
        let mut close = None;
        egui::Window::new(tx("Rimuovi filmato", "Remove Movie")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(tx("Il progetto contiene marcatori di scena del filmato. Vuoi rimuoverli o lasciarli nella traccia Marcatori?", "The project contains movie scene markers. Do you want to remove them or leave them in the Marker track?"));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Lascia", "Leave")).clicked() {
                    close = Some(false);
                }
                if crate::theme::btn(ui, tx("Rimuovi", "Remove")).clicked() {
                    close = Some(true);
                }
            });
        });
        if let Some(rm) = close {
            if rm {
                engine::moviecut::remove_all_scene_markers(&mut app.project);
            }
            app.movie_audio.ask_remove_scene = false;
        }
    }
}

fn poll(app: &mut SonoraApp, ctx: &egui::Context) {
    if let Some(s) = &app.movie_audio.scan {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        if let Ok(r) = s.rx.try_recv() {
            let range = s.range;
            app.movie_audio.scan = None;
            match r {
                Ok(cuts) => {
                    let n = apply_cuts(&mut app.project, &cuts, range);
                    app.show_global = true;
                    app.status = engine::tf!("Marcatori di scena creati: {}", "Scene markers created: {}", n);
                }
                Err(e) => app.status = e,
            }
        }
    }
    if let Some(j) = &app.movie_audio.job {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        if let Ok(r) = j.rx.try_recv() {
            let job = app.movie_audio.job.take().unwrap();
            match (r, job.kind) {
                (Ok(files), JobKind::Import { separate, at, tracks }) => finish_import(app, &files, separate, at, &tracks),
                (Ok(files), JobKind::Export) => {
                    let name = files.first().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    app.status = engine::tf!("Filmato esportato: {}", "Movie exported: {}", name);
                }
                (Err(e), JobKind::Import { .. }) => app.status = engine::tf!("Importa audio dal filmato: {}", "Import Audio from Movie: {}", e),
                (Err(e), JobKind::Export) => app.status = engine::tf!("Esporta audio nel filmato: {}", "Export Audio to Movie: {}", e),
            }
        }
    }
}

fn import_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut d) = app.movie_audio.import.take() else { return };
    let mut keep = true;
    let mut ok = false;
    egui::Window::new(tx("Importa audio dal filmato", "Import Audio from Movie")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.label(RichText::new(d.path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()).strong());
        ui.label(RichText::new(tx("Tracce audio del filmato da importare:", "Movie audio tracks to import:")).color(theme::TEXT_DIM));
        for r in d.rows.iter_mut() {
            crate::theme::check_box(ui, &mut r.on, &r.label);
        }
        ui.separator();
        crate::theme::check_box(ui, &mut d.separate, tx("Su tracce separate", "On separate tracks"));
        if !d.separate {
            ui.label(RichText::new(tx("L'audio va sulle tracce audio selezionate, nell'ordine.", "The audio goes to the selected audio tracks, in order.")).size(11.0).color(theme::TEXT_DIM));
        }
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                keep = false;
            }
            if ui.add_enabled(d.rows.iter().any(|r| r.on), crate::theme::btnw(ui, "OK")).clicked() {
                ok = true;
            }
        });
    });
    if ok {
        start_import(app, d);
    } else if keep {
        app.movie_audio.import = Some(d);
    }
}

fn export_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut d) = app.movie_audio.export.take() else { return };
    let mut keep = true;
    let mut ok = false;
    let fps = engine::sync::rate(&app.project);
    egui::Window::new(tx("Esporta audio nel filmato", "Export Audio to Movie")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        egui::Grid::new("mvexp").num_columns(2).show(ui, |ui| {
            ui.label(tx("Salva come:", "Save As:"));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut d.out).desired_width(300.0));
                if crate::theme::btn(ui, tx("Scegli…", "Choose…")).clicked() {
                    let p = PathBuf::from(&d.out);
                    let mut fd = crate::ctlsurf::file_dialog().set_title(tx("Esporta audio nel filmato", "Export Audio to Movie")).add_filter(tx("Filmato", "Movie"), &["mov", "mp4", "m4v"]);
                    if let Some(n) = p.file_name() {
                        fd = fd.set_file_name(n.to_string_lossy());
                    }
                    if let Some(dir) = p.parent() {
                        fd = fd.set_directory(dir);
                    }
                    if let Some(f) = fd.save_file() {
                        d.out = f.to_string_lossy().into_owned();
                    }
                }
            });
            ui.end_row();
            ui.label(tx("Formato:", "Format:"));
            egui::ComboBox::from_id_salt("mvexp_fmt").selected_text(if d.aac { "AAC" } else { tx("PCM lineare", "Linear PCM") }).show_ui(ui, |ui| {
                if d.iso {
                    crate::theme::sel_value(ui, &mut d.aac, false, tx("PCM lineare", "Linear PCM"));
                }
                ui.add_enabled_ui(mf::AAC_AVAILABLE, |ui| {
                    crate::theme::sel_value(ui, &mut d.aac, true, "AAC");
                });
            });
            ui.end_row();
            ui.label(tx("Frequenza di campionamento:", "Sample Rate:"));
            let rates: &[u32] = if d.aac { &[44100, 48000] } else { &[44100, 48000, 88200, 96000] };
            if !rates.contains(&d.rate) {
                d.rate = 48000;
            }
            egui::ComboBox::from_id_salt("mvexp_sr").selected_text(format!("{:.1} kHz", d.rate as f64 / 1000.0)).show_ui(ui, |ui| {
                for &r in rates {
                    crate::theme::sel_value(ui, &mut d.rate, r, format!("{:.1} kHz", r as f64 / 1000.0));
                }
            });
            ui.end_row();
            ui.label(tx("Risoluzione:", "Bit Depth:"));
            ui.add_enabled_ui(!d.aac, |ui| {
                egui::ComboBox::from_id_salt("mvexp_bits").selected_text(bits_label(d.bits)).show_ui(ui, |ui| {
                    for b in [16u16, 24, 32] {
                        crate::theme::sel_value(ui, &mut d.bits, b, bits_label(b));
                    }
                });
            });
            ui.end_row();
        });
        ui.separator();
        let cyc = app.project.loop_enabled && app.project.loop_end > app.project.loop_start;
        ui.label(RichText::new(if cyc { tx("Ciclo attivo: si esporta il tratto tra i localizzatori.", "Cycle on: the section between the locators is exported.") } else { tx("Si esporta l'intero filmato.", "The entire movie is exported.") }).size(11.0).color(theme::TEXT_DIM));
        ui.label(RichText::new(format!("{} – {}", engine::movie::format_smpte(app.project.movie.movie_pos + d.secs.0, fps), engine::movie::format_smpte(app.project.movie.movie_pos + d.secs.1, fps))).size(11.0).color(theme::TEXT_DIM));
        ui.separator();
        egui::Grid::new("mvexp_tracks").striped(true).num_columns(2).show(ui, |ui| {
            ui.label(RichText::new(tx("Abilita", "Enable")).size(11.0).color(theme::TEXT_DIM));
            ui.label(RichText::new(tx("Traccia", "Track")).size(11.0).color(theme::TEXT_DIM));
            ui.end_row();
            for r in d.rows.iter_mut() {
                crate::theme::check_box(ui, &mut r.on, "");
                ui.label(&r.label);
                ui.end_row();
            }
            ui.add_enabled(false, egui::Checkbox::new(&mut true, ""));
            ui.label(engine::tf!("Audio del progetto ({})", "Project audio ({})", app.project.name));
            ui.end_row();
        });
        if !d.iso {
            ui.label(RichText::new(tx("Il filmato non è QuickTime/MPEG-4: il video viene ricodificato in H.264 (MP4).", "The movie is not QuickTime/MPEG-4: the video is re-encoded to H.264 (MP4).")).size(11.0).color(theme::TEXT_DIM));
        }
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                keep = false;
            }
            if ui.add_enabled(app.movie_audio.job.is_none() && !d.out.trim().is_empty(), crate::theme::btnw(ui, "OK")).clicked() {
                ok = true;
            }
        });
    });
    if ok {
        match start_export(app, &d) {
            Ok(()) => keep = false,
            Err(e) => app.status = e,
        }
    }
    if keep {
        app.movie_audio.export = Some(d);
    }
}

fn bits_label(b: u16) -> &'static str {
    match b {
        16 => "16 bit",
        24 => "24 bit",
        _ => tx("32 bit (virgola mobile)", "32-bit Float"),
    }
}

fn scan_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(s) = &app.movie_audio.scan else { return };
    let p = s.progress.load(Ordering::Relaxed) as f32 / 1000.0;
    let cancel = s.cancel.clone();
    egui::Window::new(tx("Crea marcatori scena filmato", "Create Movie Scene Markers")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.label(tx("Ricerca dei tagli di scena nel filmato…", "Searching the movie for scene cuts…"));
        ui.add(egui::ProgressBar::new(p).show_percentage().desired_width(260.0));
        if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
            cancel.store(true, Ordering::Relaxed);
        }
    });
}

fn set_name_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some((rename, mut name)) = app.movie_audio.set_name.take() else { return };
    let mut keep = true;
    let mut ok = false;
    let title = if rename { tx("Rinomina set", "Rename Set") } else { tx("Nuovo set", "New Set") };
    egui::Window::new(title).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        let r = ui.text_edit_singleline(&mut name);
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            ok = true;
        }
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                keep = false;
            }
            if crate::theme::btn(ui, "OK").clicked() {
                ok = true;
            }
        });
    });
    if ok && !name.trim().is_empty() {
        if rename {
            app.project.movie_cut.set_name = name.trim().to_string();
        } else {
            engine::moviecut::new_set(&mut app.project, name.trim());
        }
    } else if keep && !ok {
        app.movie_audio.set_name = Some((rename, name));
    }
}

// ---------------------------------------------------------------------------------------------
// Media Foundation (Windows): tracce audio, estrazione e ricodifica dei filmati non ISO
// ---------------------------------------------------------------------------------------------

#[cfg(windows)]
mod mf {
    use engine::AudioData;
    use std::path::Path;
    use ::windows::Win32::Media::MediaFoundation::*;
    use ::windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use ::windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    use ::windows::core::{GUID, HSTRING};

    pub const AAC_AVAILABLE: bool = true;

    fn e(x: ::windows::core::Error) -> String {
        format!("Media Foundation: {}", x.message())
    }

    /// COM e Media Foundation per la durata della chiamata (nel thread corrente).
    fn with_mf<T>(f: impl FnOnce() -> ::windows::core::Result<T>) -> Result<T, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            if let Err(x) = MFStartup((MF_SDK_VERSION << 16) | MF_API_VERSION, MFSTARTUP_FULL) {
                CoUninitialize();
                return Err(e(x));
            }
            let r = f();
            let _ = MFShutdown();
            CoUninitialize();
            r.map_err(e)
        }
    }

    fn reader(path: &Path, video_processing: bool) -> ::windows::core::Result<IMFSourceReader> {
        unsafe {
            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 1)?;
            let attrs = attrs.ok_or_else(::windows::core::Error::empty)?;
            attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, video_processing as u32)?;
            MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &attrs)
        }
    }

    /// Indici dei flussi audio del file.
    fn audio_streams(r: &IMFSourceReader) -> Vec<u32> {
        let mut v = Vec::new();
        for i in 0..64u32 {
            let Ok(t) = (unsafe { r.GetNativeMediaType(i, 0) }) else { break };
            if unsafe { t.GetGUID(&MF_MT_MAJOR_TYPE) }.is_ok_and(|g| g == MFMediaType_Audio) {
                v.push(i);
            }
        }
        v
    }

    fn subtype_name(g: GUID) -> String {
        let n = [
            (MFAudioFormat_AAC, "AAC"),
            (MFAudioFormat_PCM, "PCM"),
            (MFAudioFormat_Float, "PCM float"),
            (MFAudioFormat_MP3, "MP3"),
            (MFAudioFormat_Dolby_AC3, "AC-3"),
            (MFAudioFormat_WMAudioV8, "WMA"),
            (MFAudioFormat_WMAudioV9, "WMA"),
            (MFAudioFormat_ALAC, "ALAC"),
            (MFAudioFormat_FLAC, "FLAC"),
        ];
        n.iter().find(|x| x.0 == g).map(|x| x.1.to_string()).unwrap_or_else(|| "audio".into())
    }

    /// (formato, frequenza, canali) dei flussi audio.
    pub fn list_audio(path: &Path) -> Result<Vec<(String, u32, u16)>, String> {
        with_mf(|| unsafe {
            let r = reader(path, false)?;
            let mut out = Vec::new();
            for s in audio_streams(&r) {
                let t = r.GetNativeMediaType(s, 0)?;
                let sub = t.GetGUID(&MF_MT_SUBTYPE).unwrap_or(GUID::zeroed());
                out.push((subtype_name(sub), t.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).unwrap_or(0), t.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).unwrap_or(0) as u16));
            }
            Ok(out)
        })
    }

    /// Decodifica il flusso audio `n` (in ordine tra i flussi audio) in PCM float.
    pub fn extract_audio(path: &Path, n: usize) -> Result<AudioData, String> {
        with_mf(|| unsafe {
            let r = reader(path, false)?;
            let Some(&s) = audio_streams(&r).get(n) else { return Err(::windows::core::Error::empty()) };
            r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            r.SetStreamSelection(s, true)?;
            let mt = MFCreateMediaType()?;
            mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            mt.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
            r.SetCurrentMediaType(s, None, &mt)?;
            let cur = r.GetCurrentMediaType(s)?;
            let ch = cur.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?.max(1) as usize;
            let rate = cur.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?;
            let mut out: Vec<Vec<f32>> = vec![Vec::new(); ch.min(2)];
            loop {
                let mut flags = 0u32;
                let mut sample: Option<IMFSample> = None;
                r.ReadSample(s, 0, None, Some(&mut flags), None, Some(&mut sample))?;
                if let Some(sample) = sample {
                    let buf = sample.ConvertToContiguousBuffer()?;
                    let mut p: *mut u8 = std::ptr::null_mut();
                    let mut len = 0u32;
                    buf.Lock(&mut p, None, Some(&mut len))?;
                    let data = std::slice::from_raw_parts(p as *const f32, len as usize / 4);
                    for f in data.chunks_exact(ch) {
                        for (c, v) in out.iter_mut().enumerate() {
                            v.push(f[c]);
                        }
                    }
                    let _ = buf.Unlock();
                }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    break;
                }
            }
            Ok(AudioData { sample_rate: rate, channels: out })
        })
    }

    fn aac_type(rate: u32, ch: u32) -> ::windows::core::Result<IMFMediaType> {
        unsafe {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC)?;
            t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
            t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, ch)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24000)?;
            Ok(t)
        }
    }

    fn pcm_type(rate: u32, ch: u32) -> ::windows::core::Result<IMFMediaType> {
        unsafe {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
            t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
            t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, ch)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, ch * 2)?;
            t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, rate * ch * 2)?;
            Ok(t)
        }
    }

    /// Filmati non QuickTime/MPEG-4 (AVI, WMV…): video ricodificato in H.264, tracce audio
    /// abilitate e audio del progetto in AAC, contenitore MP4. `range` in secondi del filmato.
    pub fn transcode(input: &Path, output: &Path, keep: &[usize], range: (f64, f64), new: &AudioData) -> Result<(), String> {
        let mut new = new.clone();
        if new.sample_rate != 44100 && new.sample_rate != 48000 {
            let f = new.sample_rate as f64 / 48000.0;
            new.channels = new.channels.iter().map(|c| engine::flex::resample(c, f)).collect();
            new.sample_rate = 48000;
        }
        let (a, b) = ((range.0 * 1e7) as i64, (range.1 * 1e7) as i64);
        with_mf(|| unsafe {
            let r = reader(input, true)?;
            let vstream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            r.SetStreamSelection(vstream, true)?;
            let native = r.GetNativeMediaType(vstream, 0)?;
            let size = native.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let rate = native.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or((25u64 << 32) | 1);
            let vin = MFCreateMediaType()?;
            vin.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            vin.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            r.SetCurrentMediaType(vstream, None, &vin)?;
            let mut wattrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut wattrs, 2)?;
            let wattrs = wattrs.ok_or_else(::windows::core::Error::empty)?;
            wattrs.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
            wattrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            let w = MFCreateSinkWriterFromURL(&HSTRING::from(output.as_os_str()), None, &wattrs)?;
            let vout = MFCreateMediaType()?;
            vout.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            vout.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            let (fw, fh) = ((size >> 32) as u32, size as u32);
            let fps = ((rate >> 32) as f64 / (rate as u32).max(1) as f64).max(1.0);
            vout.SetUINT32(&MF_MT_AVG_BITRATE, ((fw as f64 * fh as f64 * fps * 0.15) as u32).max(500_000))?;
            vout.SetUINT64(&MF_MT_FRAME_SIZE, size)?;
            vout.SetUINT64(&MF_MT_FRAME_RATE, rate)?;
            vout.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)?;
            vout.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            let vs = w.AddStream(&vout)?;
            w.SetInputMediaType(vs, &r.GetCurrentMediaType(vstream)?, None)?;
            // Tracce audio originali abilitate (AAC: 44,1 o 48 kHz, mono o stereo).
            let mut map: Vec<(u32, u32)> = vec![(vstream, vs)];
            let streams = audio_streams(&r);
            for &n in keep {
                let Some(&s) = streams.get(n) else { continue };
                let nt = r.GetNativeMediaType(s, 0)?;
                let sr = nt.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).unwrap_or(48000);
                let ch = nt.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).unwrap_or(2).clamp(1, 2);
                if sr != 44100 && sr != 48000 {
                    continue;
                }
                r.SetStreamSelection(s, true)?;
                r.SetCurrentMediaType(s, None, &pcm_type(sr, ch)?)?;
                let ws = w.AddStream(&aac_type(sr, ch)?)?;
                w.SetInputMediaType(ws, &r.GetCurrentMediaType(s)?, None)?;
                map.push((s, ws));
            }
            let nch = new.channels.len().clamp(1, 2) as u32;
            let ns = w.AddStream(&aac_type(new.sample_rate, nch)?)?;
            w.SetInputMediaType(ns, &pcm_type(new.sample_rate, nch)?, None)?;
            w.BeginWriting()?;
            if a > 0 {
                let pv = PROPVARIANT::from(a);
                r.SetCurrentPosition(&GUID::zeroed(), &pv)?;
            }
            let mut open = map.len();
            let mut done = vec![false; map.len()];
            while open > 0 {
                let mut idx = 0u32;
                let mut flags = 0u32;
                let mut ts = 0i64;
                let mut sample: Option<IMFSample> = None;
                r.ReadSample(MF_SOURCE_READER_ANY_STREAM.0 as u32, 0, Some(&mut idx), Some(&mut flags), Some(&mut ts), Some(&mut sample))?;
                let Some(k) = map.iter().position(|m| m.0 == idx) else { continue };
                let end = flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0;
                if let Some(s) = sample {
                    if ts >= a && ts < b {
                        s.SetSampleTime(ts - a)?;
                        w.WriteSample(map[k].1, &s)?;
                    }
                }
                if (end || ts >= b) && !done[k] {
                    done[k] = true;
                    open -= 1;
                    let _ = r.SetStreamSelection(idx, false);
                }
            }
            // Audio del progetto.
            let sr = new.sample_rate;
            let frames = new.frames();
            let chunk = (sr as usize / 10).max(1);
            let mut pos = 0usize;
            while pos < frames {
                let n = chunk.min(frames - pos);
                let bytes = (n * nch as usize * 2) as u32;
                let buf = MFCreateMemoryBuffer(bytes)?;
                let mut p: *mut u8 = std::ptr::null_mut();
                buf.Lock(&mut p, None, None)?;
                let out = std::slice::from_raw_parts_mut(p as *mut i16, n * nch as usize);
                for i in 0..n {
                    for c in 0..nch as usize {
                        let v = new.channels.get(c).or(new.channels.first()).map(|x| x[pos + i]).unwrap_or(0.0);
                        out[i * nch as usize + c] = (v.clamp(-1.0, 1.0) * 32767.0) as i16;
                    }
                }
                buf.Unlock()?;
                buf.SetCurrentLength(bytes)?;
                let s = MFCreateSample()?;
                s.AddBuffer(&buf)?;
                s.SetSampleTime((pos as i64 * 10_000_000) / sr as i64)?;
                s.SetSampleDuration((n as i64 * 10_000_000) / sr as i64)?;
                w.WriteSample(ns, &s)?;
                pos += n;
            }
            w.Finalize()
        })
    }
}

#[cfg(not(windows))]
mod mf {
    use engine::AudioData;
    use std::path::Path;

    /// La codifica AAC usa i codificatori di Windows.
    pub const AAC_AVAILABLE: bool = false;

    /// Fuori da Windows si leggono solo i filmati QuickTime/MPEG-4 (parser e symphonia).
    pub fn list_audio(_path: &Path) -> Result<Vec<(String, u32, u16)>, String> {
        Err(String::new())
    }

    pub fn extract_audio(_path: &Path, _n: usize) -> Result<AudioData, String> {
        Err(String::new())
    }

    pub fn transcode(_input: &Path, _output: &Path, _keep: &[usize], _range: (f64, f64), _new: &AudioData) -> Result<(), String> {
        Err(engine::lang::tx("Solo i filmati QuickTime/MPEG-4 si possono riscrivere su questo sistema", "Only QuickTime/MPEG-4 movies can be rewritten on this system").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomi_dei_file_importati() {
        assert_eq!(import_names("Clip", &[0], 1), vec!["Clip"]);
        assert_eq!(import_names("Clip", &[1], 3), vec!["Clip"]);
        assert_eq!(import_names("Clip", &[0, 2], 3), vec!["Clip #1", "Clip #3"]);
    }

    #[test]
    fn contenitore_in_uscita() {
        assert_eq!(output_path("a/x.mp4", false, true), (PathBuf::from("a/x.mov"), true));
        assert_eq!(output_path("a/x.mov", false, true), (PathBuf::from("a/x.mov"), true));
        assert_eq!(output_path("a/x.mp4", true, true), (PathBuf::from("a/x.mp4"), false));
        assert_eq!(output_path("a/x.mov", true, true), (PathBuf::from("a/x.mov"), true));
        assert_eq!(output_path("a/x", true, true), (PathBuf::from("a/x.mp4"), false));
        assert_eq!(output_path("a/x.mov", true, false), (PathBuf::from("a/x.mp4"), false));
    }

    #[test]
    fn intervallo_di_esportazione() {
        let mut p = engine::Project::default();
        p.bpm = 120.0;
        let base = engine::movie::abs_at(&p, 0.0);
        p.movie.open("m.mov", engine::movie::MovieInfo { duration: 10.0, fps: 25.0, width: 320, height: 240 }, base + 2.0);
        // Senza ciclo: l'intero filmato (2 s = 4 battiti a 120 BPM).
        let ((t0, t1), (a, b)) = export_range(&p);
        assert_eq!(t0, engine::PPQ * 4);
        assert_eq!(t1, engine::PPQ * 24);
        assert!((a - 0.0).abs() < 1e-6 && (b - 10.0).abs() < 1e-6);
        // Con il ciclo: tra i localizzatori (3–5 s del progetto = 1–3 s del filmato).
        p.loop_enabled = true;
        p.loop_start = engine::PPQ * 6;
        p.loop_end = engine::PPQ * 10;
        let ((t0, _), (a, b)) = export_range(&p);
        assert_eq!(t0, engine::PPQ * 6);
        assert!((a - 1.0).abs() < 1e-6 && (b - 3.0).abs() < 1e-6, "{a} {b}");
    }

    #[test]
    fn tagli_diventano_marcatori_bloccati() {
        let mut p = engine::Project::default();
        p.bpm = 120.0;
        let base = engine::movie::abs_at(&p, 0.0);
        p.movie.open("m.mov", engine::movie::MovieInfo { duration: 10.0, fps: 25.0, width: 320, height: 240 }, base + 1.0);
        let n = apply_cuts(&mut p, &[1.0, 2.5], (0, u64::MAX));
        assert_eq!(n, 2);
        // Taglio a 1 s del filmato = 2 s del progetto = 4 battiti.
        assert_eq!(p.markers[0].tick, engine::PPQ * 4);
        assert!(engine::moviecut::is_scene(&p, p.markers[1].id));
        // Solo nell'intervallo dato.
        let mut q = p.clone();
        q.markers.clear();
        q.movie_cut.scene.clear();
        assert_eq!(apply_cuts(&mut q, &[1.0, 2.5], (0, engine::PPQ * 5)), 1);
    }

    #[test]
    fn ricerca_sul_filmato_sintetico() {
        // Il lettore sintetico (fuori da Windows) richiede SONORA_FAKE_MOVIE e un file esistente.
        if cfg!(windows) {
            return;
        }
        // SAFETY: test a thread singolo per questa variabile.
        unsafe { std::env::set_var("SONORA_FAKE_MOVIE", "1") };
        let f = std::env::temp_dir().join("sonora_fake_movie.mov");
        std::fs::write(&f, b"x").unwrap();
        let (p, c) = (AtomicU32::new(0), AtomicBool::new(false));
        let cuts = scan_cuts(&f, 0.0, 4.0, 25.0, &p, &c).unwrap();
        assert_eq!(p.load(Ordering::Relaxed), 1000);
        // I tagli trovati sono sui fotogrammi.
        for t in &cuts {
            assert!(((t * 25.0) - (t * 25.0).round()).abs() < 1e-6);
        }
        c.store(true, Ordering::Relaxed);
        assert!(scan_cuts(&f, 0.0, 4.0, 25.0, &p, &c).is_err());
    }
}
