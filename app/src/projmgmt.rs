//! Gestione dei progetti come in Logic (User Guide 78–115): Project Chooser e modelli, alternative
//! del progetto, backup (Revert to), salvataggio automatico, Clean Up, Consolidate, Rename,
//! Save a Copy As, Close Project, impostazioni del progetto, importazione di tracce e impostazioni.
//!
//! Struttura su disco: `Nome.sonora` contiene l'alternativa attiva; accanto, nella cartella
//! `Nome - Project Data`, ci sono `Alternatives/` (le altre alternative), `Backups/<alternativa>/`
//! (fino a 10 versioni per alternativa) e `Autosave.sonora`.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Color32, RichText};
use engine::lang::tx;
use engine::{InstrumentKind, Project};
use std::path::{Path, PathBuf};


pub fn data_dir(project_file: &Path) -> PathBuf {
    let stem = project_file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Sonora".into());
    project_file.with_file_name(format!("{stem} - Project Data"))
}

fn safe(s: &str) -> String {
    s.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect::<String>().trim().to_string()
}

fn alt_dir(p: &Path) -> PathBuf {
    data_dir(p).join("Alternatives")
}

fn backup_dir(p: &Path, alt: &str) -> PathBuf {
    data_dir(p).join("Backups").join(safe(alt))
}

/// Data e ora attuali come "AAAAMMGG-HHMMSS" (UTC).
fn stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = (secs / 86400) as i64;
    let (y, m, d) = civil(days);
    let t = secs % 86400;
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", t / 3600, t / 60 % 60, t % 60)
}

fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// "AAAAMMGG-HHMMSS" → "GG/MM/AAAA HH:MM:SS" (ora UTC).
fn pretty_stamp(s: &str) -> String {
    if s.len() >= 15 { format!("{}/{}/{} {}:{}:{} UTC", &s[6..8], &s[4..6], &s[0..4], &s[9..11], &s[11..13], &s[13..15]) } else { s.to_string() }
}

/// Scrive il progetto; la versione precedente dell'alternativa diventa un backup (quanti, lo dice
/// Impostazioni ▸ Generali ▸ Gestione progetti ▸ Backup automatico; 0 = nessuno).
pub fn write_project(path: &Path, p: &Project) -> std::io::Result<()> {
    let max_backups = crate::settings::prefs().auto_backup as usize;
    if path.exists() && max_backups > 0 {
        let dir = backup_dir(path, &p.alternative);
        std::fs::create_dir_all(&dir)?;
        let _ = std::fs::copy(path, dir.join(format!("{}.sonora", stamp())));
        let mut list = backups(path, &p.alternative);
        while list.len() > max_backups {
            if let Some(old) = list.pop() {
                let _ = std::fs::remove_file(old);
            }
        }
    }
    std::fs::write(path, p.to_json())?;
    // Il salvataggio automatico non serve più.
    let _ = std::fs::remove_file(data_dir(path).join("Autosave.sonora"));
    Ok(())
}

/// Backup dell'alternativa, dal più recente.
pub fn backups(path: &Path, alt: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(backup_dir(path, alt)).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "sonora")).collect()).unwrap_or_default();
    v.sort();
    v.reverse();
    v
}

/// Alternative salvate accanto al progetto (quelle non attive).
pub fn alternatives(path: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(alt_dir(path)).map(|rd| rd.flatten().filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().into_owned())).collect()).unwrap_or_default();
    v.sort();
    v
}

/// Salvataggio automatico più recente del progetto, se esiste.
pub fn newer_autosave(path: &Path) -> Option<PathBuf> {
    let a = data_dir(path).join("Autosave.sonora");
    let am = std::fs::metadata(&a).and_then(|m| m.modified()).ok()?;
    let pm = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    (am > pm).then_some(a)
}

fn untitled_autosave() -> PathBuf {
    let base = std::env::var("APPDATA").or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config"))).unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Sonora").join("Autosave").join("Untitled.sonora")
}

pub fn templates_dir() -> PathBuf {
    let base = std::env::var("APPDATA").or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config"))).unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Sonora").join("Templates")
}

/// Modelli dell'utente: (cartella, nome, file).
pub fn templates() -> Vec<(String, String, PathBuf)> {
    let mut out = Vec::new();
    fn walk(dir: &Path, folder: &str, out: &mut Vec<(String, String, PathBuf)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && folder.is_empty() {
                let f = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                walk(&p, &f, out);
            } else if p.extension().is_some_and(|x| x == "sonora") {
                out.push((folder.to_string(), p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), p));
            }
        }
    }
    walk(&templates_dir(), "", &mut out);
    out.sort();
    out
}

/// Stato delle finestre di gestione del progetto.
#[derive(Default)]
pub struct ProjectWindows {
    pub chooser: Option<Chooser>,
    pub new_alt: Option<String>,
    pub edit_alts: bool,
    pub alt_rename: Option<(String, String)>,
    pub cleanup: Option<Cleanup>,
    pub rename_project: Option<String>,
    pub template_save: Option<(String, String)>,
    pub settings: bool,
    pub settings_tab: u8,
    /// Impostazioni progetto ▸ Audio: 0 Generali, 1 Channel strip.
    pub audio_sub: u8,
    pub import: Option<TrackImport>,
    pub import_settings: Option<(PathBuf, [bool; 6])>,
    pub last_autosave: Option<std::time::Instant>,
    pub recovery_checked: bool,
}

/// Project Chooser (File → Nuovo da modello, Ctrl+N).
pub struct Chooser {
    /// 0 = Nuovo progetto, 1 = Recenti, 2 = I miei modelli.
    pub tab: u8,
    pub bpm: f64,
    pub key_root: u8,
    pub key_minor: bool,
    pub beats: u32,
    pub unit: u32,
    pub musical_grid: bool,
    pub sample_rate: u32,
    pub details: bool,
    /// Elemento selezionato: None = Progetto vuoto; Some = progetto recente o modello.
    pub selected: Option<PathBuf>,
    pub flex_imported: bool,
    pub frame_rate: f32,
    /// Nuovo progetto: riquadro Live Loops scelto al posto di Progetto vuoto.
    pub live_loops: bool,
    /// Dettagli: Formato surround e Spatial Audio (Fase 17).
    pub sur_format: engine::surround::SurroundFormat,
    pub spatial: engine::surround::SpatialAudio,
}

impl Default for Chooser {
    fn default() -> Self {
        Chooser { tab: 0, bpm: 120.0, key_root: 0, key_minor: false, beats: 4, unit: 4, musical_grid: true, sample_rate: 0, details: false, selected: None, flex_imported: false, frame_rate: 25.0, live_loops: false, sur_format: Default::default(), spatial: Default::default() }
    }
}

pub struct Cleanup {
    pub unused_audio: bool,
    pub backups: bool,
    /// Secondo passo: file da eliminare con la loro casella.
    pub files: Option<Vec<(PathBuf, bool)>>,
}

/// Importazione di tracce da un altro progetto (Track Import view).
pub struct TrackImport {
    pub source: Project,
    pub path: PathBuf,
    /// Per traccia: [contenuto, plug-in, mandate, I/O, automazione, note, celle Live Loops].
    pub rows: Vec<(u64, [bool; 7])>,
    pub keep_bus: bool,
}

impl SonoraApp {
    /// File → Nuovo da modello (Ctrl+N): Project Chooser.
    pub fn open_chooser(&mut self) {
        self.pm.chooser = Some(Chooser::default());
    }

    /// File → Nuovo (Ctrl+Shift+N): progetto vuoto e finestra Nuove tracce.
    pub fn file_new_empty(&mut self) {
        self.confirm_discard_then(|a| {
            let mut p = Project { name: tx("Senza nome", "Untitled").into(), ..Project::default() };
            new_project_defaults(&mut p);
            a.replace_project(p, None);
            a.open_new_tracks();
        });
    }

    /// File → Chiudi progetto (Ctrl+Alt+W): chiede di salvare, poi apre il Project Chooser.
    pub fn close_project(&mut self) {
        if self.dirty() {
            let q = tx("Vuoi salvare le modifiche al progetto prima di chiuderlo?", "Do you want to save the changes to the project before closing?");
            crate::msgbox::ask(self, q, &[tx("Non salvare", "Don't Save"), tx("Annulla", "Cancel"), tx("Salva", "Save")], 2, Some(1), |a, k| {
                if k == 2 {
                    a.file_save(false);
                    if a.dirty() && a.path.is_none() {
                        return;
                    }
                }
                if k != 1 {
                    a.close_project_now();
                }
            });
            return;
        }
        self.close_project_now();
    }

    fn close_project_now(&mut self) {
        self.saved = self.project.clone();
        self.replace_project(Project::default(), None);
        self.open_chooser();
    }

    pub fn save_as_template_dialog(&mut self) {
        self.pm.template_save = Some((self.project.name.clone(), String::new()));
    }

    /// File → Importa (Ctrl+I): file audio, MIDI o progetti Sonora.
    pub fn import_dialog(&mut self) {
        self.import_other();
    }

    pub fn start_track_import(&mut self, path: &Path) {
        match std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|s| Project::from_json(&s).map_err(|e| e.to_string())) {
            Ok(p) => {
                let rows = p.tracks.iter().map(|t| (t.id, [true; 7])).collect();
                self.pm.import = Some(TrackImport { source: p, path: path.to_path_buf(), rows, keep_bus: false });
            }
            Err(e) => self.status = engine::tf!("Impossibile leggere il progetto: {e}", "Couldn't read the project: {e}"),
        }
    }

    /// File ▸ Importa ▸ Griglia Live Loops (manuale 13 «Import a Live Loops grid from another
    /// project»): le tracce dell'altro progetto con le loro impostazioni e le celle arrivano sotto
    /// quelle del progetto (senza le regioni dell'area tracce), senza la finestra delle tracce.
    pub fn import_live_loops_grid_from(&mut self, path: &Path) -> bool {
        let p = match std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|s| Project::from_json(&s).map_err(|e| e.to_string())) {
            Ok(p) => p,
            Err(e) => {
                self.status = engine::tf!("Impossibile leggere il progetto: {e}", "Couldn't read the project: {e}");
                return false;
            }
        };
        let rows = p.tracks.iter().filter(|t| t.channel_of.is_none()).map(|t| (t.id, [false, true, true, true, false, false, true])).collect();
        let imp = TrackImport { source: p, path: path.to_path_buf(), rows, keep_bus: false };
        // In fondo, sotto le tracce del progetto.
        self.selected_track = self.project.tracks.last().map(|t| t.id);
        self.apply_track_import(&imp, false);
        self.show_live_loops = true;
        true
    }

    /// Nuova alternativa: lo stato attuale resta nell'alternativa corrente, quella nuova ne è una copia.
    pub fn new_alternative(&mut self, name: &str) {
        let Some(path) = self.path.clone() else {
            self.status = tx("Salva il progetto prima di creare alternative", "Save the project before creating alternatives").into();
            return;
        };
        let name = safe(name);
        if name.is_empty() || name == self.project.alternative || alternatives(&path).contains(&name) {
            self.status = tx("Nome di alternativa non valido o già usato", "Alternative name invalid or already used").into();
            return;
        }
        self.plugins.store_states(&mut self.project);
        let dir = alt_dir(&path);
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(format!("{}.sonora", safe(&self.project.alternative))), self.project.to_json());
        self.project.alternative = name;
        self.file_save(false);
    }

    /// Passa a un'altra alternativa (chiede di salvare quella corrente se è cambiata).
    pub fn switch_alternative(&mut self, name: &str) {
        let Some(path) = self.path.clone() else { return };
        if name == self.project.alternative {
            return;
        }
        if self.dirty() {
            let name = name.to_string();
            let q = tx("Salvare le modifiche nell'alternativa corrente?", "Save the changes to the current alternative?");
            crate::msgbox::ask(self, q, &[tx("No", "No"), tx("Annulla", "Cancel"), tx("Sì", "Yes")], 2, Some(1), move |a, k| {
                if k == 2 {
                    a.file_save(false);
                }
                if k != 1 {
                    a.switch_alternative_now(&name);
                }
            });
            return;
        }
        self.switch_alternative_now(name);
    }

    fn switch_alternative_now(&mut self, name: &str) {
        let Some(path) = self.path.clone() else { return };
        let dir = alt_dir(&path);
        let target = dir.join(format!("{}.sonora", safe(name)));
        let Ok(text) = std::fs::read_to_string(&target) else { return };
        let Ok(mut p) = Project::from_json(&text) else { return };
        p.alternative = name.to_string();
        // L'alternativa corrente (come salvata) va nella cartella delle alternative.
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(cur) = std::fs::read_to_string(&path) {
            let _ = std::fs::write(dir.join(format!("{}.sonora", safe(&self.saved.alternative))), cur);
        }
        let _ = std::fs::remove_file(&target);
        let _ = std::fs::write(&path, p.to_json());
        self.replace_project(p, Some(path));
        self.status = engine::tf!("Alternativa «{name}»", "Alternative “{name}”");
    }

    pub fn revert_to(&mut self, file: &Path) {
        let Some(path) = self.path.clone() else { return };
        if let Ok(p) = std::fs::read_to_string(file).map_err(|e| e.to_string()).and_then(|s| Project::from_json(&s).map_err(|e| e.to_string())) {
            self.replace_project(p, Some(path));
            // Il progetto ripristinato va salvato per sostituire quello attuale.
            self.saved = Project::default();
            self.status = tx("Ripristinato il backup", "Reverted to backup").into();
        }
    }

    /// File → Gestione progetto → Consolida: copia nel progetto i file audio esterni.
    pub fn consolidate_project(&mut self) {
        let Some(path) = self.path.clone() else {
            self.file_save(true);
            return;
        };
        match crate::audiopool::consolidate(&mut self.project, Some(&path), &path) {
            Ok(()) => {
                self.file_save(false);
                self.status = tx("File audio consolidati nel progetto", "Audio files consolidated into the project").into();
            }
            Err(e) => self.status = e,
        }
    }

    /// Rinomina il progetto: file, cartelle dei file audio e dei dati, riferimenti.
    pub fn rename_project(&mut self, name: &str) {
        let name = safe(name);
        if name.is_empty() {
            return;
        }
        let Some(old) = self.path.clone() else {
            self.project.name = name;
            return;
        };
        let new = old.with_file_name(format!("{name}.sonora"));
        if new.exists() {
            self.status = tx("Esiste già un progetto con quel nome", "A project with that name already exists").into();
            return;
        }
        let (oa, na) = (crate::audiopool::audio_dir(&old), crate::audiopool::audio_dir(&new));
        let old_rel = oa.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let new_rel = na.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if oa.exists() {
            let _ = std::fs::rename(&oa, &na);
            for f in self.project.audio_files.iter_mut() {
                if let Some(rest) = f.path.strip_prefix(&old_rel) {
                    f.path = format!("{new_rel}{rest}");
                }
            }
        }
        let _ = std::fs::rename(data_dir(&old), data_dir(&new));
        let _ = std::fs::rename(&old, &new);
        self.project.name = name;
        self.path = Some(new);
        self.file_save(false);
    }

    /// File → Salva una copia: progetto e file audio copiati nella nuova posizione.
    pub fn save_copy_as(&mut self) {
        let Some(mut dst) = crate::ctlsurf::file_dialog().add_filter(tx("Progetto Sonora", "Sonora Project"), &["sonora"]).set_file_name(format!("{} copia.sonora", self.project.name)).save_file() else {
            return;
        };
        if dst.extension().is_none() {
            dst.set_extension("sonora");
        }
        self.plugins.store_states(&mut self.project);
        let mut copy = self.project.clone();
        copy.name = dst.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        // I file audio vengono copiati accanto alla copia (non spostati).
        let tmp = crate::audiopool::consolidate(&mut copy, self.path.as_deref(), &dst);
        self.status = match tmp.and_then(|_| std::fs::write(&dst, copy.to_json()).map_err(|e| e.to_string())) {
            Ok(()) => engine::tf!("Copia salvata in {}", "Copy saved to {}", dst.display()),
            Err(e) => engine::tf!("Copia non riuscita: {e}", "Copy failed: {e}"),
        };
    }

    /// Salvataggio automatico ogni 2 minuti quando ci sono modifiche.
    pub fn autosave_tick(&mut self) {
        let now = std::time::Instant::now();
        let due = self.pm.last_autosave.is_none_or(|t| now.duration_since(t).as_secs() >= 120);
        if !due {
            return;
        }
        self.pm.last_autosave = Some(now);
        if !self.dirty() || self.recording() {
            return;
        }
        let file = match &self.path {
            Some(p) => data_dir(p).join("Autosave.sonora"),
            None => untitled_autosave(),
        };
        if let Some(d) = file.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(file, self.project.to_json());
    }

    /// All'avvio: un progetto senza nome salvato automaticamente può essere recuperato.
    pub fn check_untitled_recovery(&mut self) {
        if self.pm.recovery_checked {
            return;
        }
        self.pm.recovery_checked = true;
        let f = untitled_autosave();
        if !f.exists() {
            return;
        }
        let q = tx("Sonora si è chiuso con un progetto non salvato. Vuoi recuperarlo?", "Sonora quit with an unsaved project. Do you want to recover it?");
        crate::msgbox::yes_no(self, q, move |a, yes| {
            if yes {
                if let Ok(p) = std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|s| Project::from_json(&s).map_err(|e| e.to_string())) {
                    a.replace_project(p, None);
                    a.saved = Project::default();
                }
            }
            let _ = std::fs::remove_file(f);
        });
    }

    /// Applica il modello o le impostazioni del Project Chooser.
    pub fn choose(&mut self, template: Option<PathBuf>) {
        let c = self.pm.chooser.take().unwrap_or_default();
        let mut p = match &template {
            Some(t) => std::fs::read_to_string(t).ok().and_then(|s| Project::from_json(&s).ok()).unwrap_or_default(),
            None => Project::default(),
        };
        p.name = tx("Senza nome", "Untitled").into();
        p.alternative = "Main".into();
        if template.is_none() {
            new_project_defaults(&mut p);
        }
        if template.is_none() || c.details {
            p.bpm = c.bpm;
            p.beats_per_bar = c.beats;
            p.beat_unit = c.unit;
            p.key_changes.retain(|k| k.tick > 0);
            if c.key_root != 0 || c.key_minor {
                p.key_changes.insert(0, engine::KeyChange { tick: 0, root: c.key_root, minor: c.key_minor });
            }
            p.settings.musical_grid = c.musical_grid;
            p.settings.sample_rate = c.sample_rate;
            p.settings.flex_imported = c.flex_imported;
            p.frame_rate = c.frame_rate;
            crate::surpan::apply_new_project(&mut p, c.sur_format, c.spatial);
            p.frame_rate = c.frame_rate;
        }
        self.replace_project(p, None);
        if template.is_none() {
            self.open_new_tracks();
        }
    }
}

/// Disegna le finestre di gestione dei progetti.
pub fn show(app: &mut SonoraApp, ctx: &egui::Context) {
    app.autosave_tick();
    chooser(app, ctx);
    alternatives_windows(app, ctx);
    cleanup(app, ctx);
    small_dialogs(app, ctx);
    project_settings(app, ctx);
    track_import(app, ctx);
    import_settings(app, ctx);
}

/// Geometria di "Scegli un progetto" (AX dialogo_scegli_progetto_{nuovo_dettagli,recenti}_IT.json,
/// in punti relativi all'angolo della finestra, barra del titolo di 28 pt compresa).
pub const CH_W: f32 = 1042.0;
/// Altezza senza Dettagli (Recenti) e con i Dettagli aperti (Nuovo progetto).
pub const CH_H: f32 = 626.0;
pub const CH_H_DETAILS: f32 = 932.0;
const CH_TITLE: f32 = 28.0;
const CH_SIDE: f32 = 220.0;
/// Fondo della raccolta dei riquadri (y 223 + 495 − 195).
const CH_GRID_BOTTOM: f32 = 523.0;

/// Altezza della finestra per la scheda e lo stato dei Dettagli.
pub fn chooser_height(c: &Chooser) -> f32 {
    if c.details && c.tab != 1 { CH_H_DETAILS } else { CH_H }
}

/// Armatura nel formato del menu di Logic («C Maggiore», AX).
fn chooser_key_label(root: u8, minor: bool) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
    format!("{} {}", N[(root % 12) as usize], if minor { tx("minore", "Minor") } else { tx("Maggiore", "Major") })
}

/// Riquadro della raccolta (AX: gruppo 188 × 134, immagine 152 × 100 a +18,−1, nome a +109).
fn ch_tile(ui: &mut egui::Ui, at: egui::Pos2, sel: bool, name: &str, kind: u8, seed: usize, pal: crate::newtrack::SheetPal) -> egui::Response {
    let group = egui::Rect::from_min_size(at, egui::vec2(188.0, 134.0));
    let resp = ui.interact(group, egui::Id::new(("ch_tile", at.x as i32, at.y as i32, name)), egui::Sense::click());
    let img = egui::Rect::from_min_size(at + egui::vec2(18.0, -1.0), egui::vec2(152.0, 100.0));
    let p = ui.painter();
    if kind == 3 {
        // Griglia Live Loop: copertina astratta disegnata.
        p.rect_filled(img, 6.0, if seed % 2 == 0 { Color32::from_gray(225) } else { Color32::from_gray(52) });
        let cols = [Color32::from_rgb(0xd8, 0xa4, 0x1c), Color32::from_rgb(0x22, 0xc0, 0x5c), Color32::from_rgb(0x1e, 0x8c, 0xb4), Color32::from_rgb(0x78, 0x3c, 0xc4), Color32::from_rgb(0xc0, 0x28, 0xa0)];
        for y in 0..5 {
            for x in 0..8 {
                if (x * 7 + y * 3 + seed * 5) % 4 == 0 {
                    continue;
                }
                let r = egui::Rect::from_min_size(img.min + egui::vec2(9.0 + x as f32 * 17.0, 6.0 + y as f32 * 18.0), egui::vec2(14.0, 15.0));
                p.rect_filled(r, 2.0, cols[(y + seed) % cols.len()].gamma_multiply(0.85));
            }
        }
    } else {
        p.rect_filled(img, 7.0, Color32::from_gray(0x6e));
        let w = Color32::from_gray(0xf4);
        let c = img.center();
        match kind {
            0 => {
                // Tracce stilizzate (s4_003: tre righe di barre bianche).
                for (i, row) in [[34.0, 44.0], [44.0, 34.0], [62.0, 0.0]].iter().enumerate() {
                    let y = img.top() + 22.0 + i as f32 * 19.0;
                    let mut x = img.left() + 34.0;
                    for wdt in row.iter().filter(|w| **w > 0.0) {
                        p.rect_filled(egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(*wdt, 14.0)), 2.0, w);
                        x += wdt + 5.0;
                    }
                }
            }
            1 => {
                for i in 0..4 {
                    for j in 0..3 {
                        p.rect_filled(egui::Rect::from_center_size(c + egui::vec2((i as f32 - 1.5) * 18.0, (j as f32 - 1.0) * 17.0), egui::vec2(14.0, 13.0)), 2.5, w);
                    }
                }
            }
            _ => {
                p.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(60.0, 44.0)), 4.0, egui::Stroke::new(2.0, w), egui::StrokeKind::Middle);
                p.line_segment([c + egui::vec2(-22.0, -8.0), c + egui::vec2(22.0, -8.0)], egui::Stroke::new(2.0, w));
                p.line_segment([c + egui::vec2(-22.0, 4.0), c + egui::vec2(12.0, 4.0)], egui::Stroke::new(2.0, w));
            }
        }
        if kind <= 1 {
            let pc = img.right_bottom() - egui::vec2(18.0, 18.0);
            p.circle_filled(pc, 11.0, Color32::from_gray(0x9a));
            p.line_segment([pc + egui::vec2(-5.5, 0.0), pc + egui::vec2(5.5, 0.0)], egui::Stroke::new(2.0, w));
            p.line_segment([pc + egui::vec2(0.0, -5.5), pc + egui::vec2(0.0, 5.5)], egui::Stroke::new(2.0, w));
        }
    }
    if sel {
        p.rect_stroke(img.expand(2.0), 8.0, egui::Stroke::new(3.0, pal.accent), egui::StrokeKind::Outside);
    }
    let font = crate::newtrack::bold(13.0);
    let g = ui.fonts_mut(|f| f.layout_no_wrap(name.to_string(), font.clone(), Color32::WHITE));
    let tw = g.size().x.min(180.0);
    let tr = egui::Rect::from_center_size(egui::pos2(group.center().x, at.y + 118.0), egui::vec2(tw + 10.0, 18.0));
    if sel {
        p.rect_filled(tr, 5.0, pal.accent);
    }
    p.text(tr.center(), egui::Align2::CENTER_CENTER, name, font, if sel { Color32::WHITE } else { pal.text });
    resp
}

/// Icone della barra laterale (AX: documento, orologio, griglia, cartella), azzurre.
fn ch_side_icon(p: &egui::Painter, ic: egui::Pos2, k: u8) {
    let col = Color32::from_rgb(0x1a, 0x82, 0xfb);
    let st = egui::Stroke::new(1.3, col);
    match k {
        0 => {
            let r = egui::Rect::from_center_size(ic, egui::vec2(10.0, 13.0));
            p.rect_stroke(r, 1.5, st, egui::StrokeKind::Middle);
            p.line_segment([r.right_top() + egui::vec2(-4.0, 0.0), r.right_top() + egui::vec2(0.0, 4.0)], st);
        }
        1 => {
            p.circle_stroke(ic, 6.5, st);
            p.line_segment([ic, ic + egui::vec2(0.0, -4.0)], st);
            p.line_segment([ic, ic + egui::vec2(3.0, 1.5)], st);
        }
        3 => {
            for i in 0..3 {
                for j in 0..2 {
                    p.rect_filled(egui::Rect::from_center_size(ic + egui::vec2((i as f32 - 1.0) * 5.5, (j as f32 - 0.5) * 5.5), egui::vec2(4.3, 4.3)), 1.0, col);
                }
            }
        }
        _ => {
            let r2 = egui::Rect::from_center_size(ic + egui::vec2(0.0, 1.0), egui::vec2(15.0, 10.0));
            p.rect_stroke(r2, 1.5, st, egui::StrokeKind::Middle);
            p.line_segment([r2.left_top() + egui::vec2(0.0, -2.0), r2.left_top() + egui::vec2(6.0, -2.0)], st);
        }
    }
}

/// Campo a frecce «⌄ valore ⌃» dei Dettagli (AX: gruppo 46 × 18 con le frecce ai lati).
/// Restituisce il passo (−1, +1, o il trascinamento verticale).
fn ch_stepper(ui: &mut egui::Ui, id: &str, val: egui::Rect, text: &str, pal: crate::newtrack::SheetPal) -> i32 {
    let full = egui::Rect::from_min_max(val.min - egui::vec2(20.0, 2.0), val.max + egui::vec2(20.0, 2.0));
    let resp = ui.interact(full, egui::Id::new(("ch_step", id)), egui::Sense::click_and_drag());
    let p = ui.painter();
    p.rect_filled(full, 5.0, pal.button);
    p.rect_stroke(full, 5.0, egui::Stroke::new(1.0, pal.field_border), egui::StrokeKind::Inside);
    p.text(val.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(13.0), pal.text);
    let st = egui::Stroke::new(1.2, pal.dim);
    let (a, b) = (egui::pos2(full.left() + 10.0, full.center().y), egui::pos2(full.right() - 10.0, full.center().y));
    p.add(egui::Shape::line(vec![a + egui::vec2(-3.5, -1.8), a + egui::vec2(0.0, 1.8), a + egui::vec2(3.5, -1.8)], st));
    p.add(egui::Shape::line(vec![b + egui::vec2(-3.5, 1.8), b + egui::vec2(0.0, -1.8), b + egui::vec2(3.5, 1.8)], st));
    let mut out = 0;
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if pos.x < val.left() {
                out = -1;
            } else if pos.x > val.right() {
                out = 1;
            }
        }
    }
    if resp.dragged() {
        let acc = ui.data_mut(|d| {
            let a = d.get_temp_mut_or(egui::Id::new(("ch_step_acc", id)), 0.0f32);
            *a -= resp.drag_delta().y;
            let n = (*a / 4.0).trunc();
            *a -= n * 4.0;
            n as i32
        });
        out += acc;
    }
    out
}

/// Contenuto di "Scegli un progetto" disegnato alle misure dell'AX: barra laterale di 220 pt,
/// raccolta dei riquadri, riga Dettagli, Dettagli e pulsanti in fondo.
fn chooser_body(app: &mut SonoraApp, ui: &mut egui::Ui, c: &mut Chooser, pick: &mut Option<Option<PathBuf>>, open_file: &mut Option<PathBuf>, open: &mut bool) {
    let light = crate::prefswin::light(app, ui.ctx());
    let pal = crate::newtrack::sheet_pal(light);
    // Menu e campi bianchi come i controlli di macOS chiaro.
    let fpal = crate::newtrack::SheetPal { field: pal.button, ..pal };
    let h = chooser_height(c);
    let full = ui.max_rect();
    let (win, _) = ui.allocate_exact_size(egui::vec2(full.width().max(CH_W), full.height().max(h)), egui::Sense::hover());
    // All'avvio la finestra è tutta di Sonora: il contenuto sta in alto a sinistra a 1042 × h.
    let o = win.min;
    let p = ui.painter().clone();
    let at = |x: f32, y: f32| o + egui::vec2(x, y);
    let rect = |x: f32, y: f32, w: f32, hh: f32| egui::Rect::from_min_size(o + egui::vec2(x, y), egui::vec2(w, hh));
    p.rect_filled(win, 0.0, pal.sheet);
    // Barra del titolo (AX: testo 569,5 123 × 16, centrato sulla finestra).
    let title_bg = if light { Color32::from_gray(0xf0) } else { Color32::from_gray(0x2f) };
    p.rect_filled(rect(0.0, 0.0, CH_W, CH_TITLE), 0.0, title_bg);
    p.text(at(CH_W / 2.0, 13.0), egui::Align2::CENTER_CENTER, tx("Scegli un progetto", "Choose a Project"), crate::newtrack::bold(13.0), pal.text);
    // Barra laterale a tutta altezza (AX: righe di 28 pt da y 32, celle 11…209).
    let side_bg = if light { Color32::from_rgb(0xe4, 0xe8, 0xec) } else { Color32::from_gray(0x26) };
    p.rect_filled(rect(0.0, CH_TITLE, CH_SIDE, h - CH_TITLE), 0.0, side_bg);
    p.line_segment([at(CH_SIDE + 0.5, CH_TITLE), at(CH_SIDE + 0.5, h)], egui::Stroke::new(1.0, pal.tile_border));
    // B-075: con i modelli di griglia, «Griglie Live Loop» compare tra Recenti e I miei modelli.
    for (i, (k, l)) in [(0u8, tx("Nuovo progetto", "New Project")), (1, tx("Recenti", "Recent")), (3, tx("Griglie Live Loop", "Live Loop Grids")), (2, tx("I miei modelli", "My Templates"))].into_iter().enumerate() {
        let r = rect(11.0, 32.0 + 28.0 * i as f32, 198.0, 28.0);
        let resp = ui.interact(r, egui::Id::new(("ch_side", k)), egui::Sense::click());
        if c.tab == k {
            p.rect_filled(r, 6.0, if light { Color32::from_black_alpha(26) } else { Color32::from_white_alpha(28) });
        }
        ch_side_icon(&p, egui::pos2(r.left() + 16.5, r.center().y), k);
        crate::newtrack::label_at(&p, egui::pos2(r.left() + 29.0, r.center().y - 9.0), l, pal.text);
        if resp.clicked() {
            c.tab = k;
            c.selected = None;
        }
    }
    // «Ottieni altri suoni» (AX: 35, h − 41, 150 × 20): in Sonora apre la posizione della libreria suoni.
    let gr = rect(35.0, h - 41.0, 150.0, 20.0);
    if crate::newtrack::push_btn(ui, "ch_more", gr, tx("Ottieni altri suoni", "Get More Sounds"), false, true, pal).clicked() {
        app.prefswin.open = true;
        app.prefswin.tab = crate::prefswin::Tab::General;
    }

    // --- Raccolta dei riquadri (AX: 821 × 495, riquadri da 253,45 a passo 200) ---------------
    let grid = rect(CH_SIDE + 1.0, CH_TITLE, CH_W - CH_SIDE - 1.0, CH_GRID_BOTTOM - CH_TITLE);
    let tile_at = |i: usize| at(253.0 + 200.0 * (i % 4) as f32, 45.0 + 150.0 * (i / 4) as f32);
    let mut clicked_any = false;
    let mut summary = String::new();
    ui.scope_builder(egui::UiBuilder::new().max_rect(grid), |ui| {
        ui.set_clip_rect(grid);
        match c.tab {
            0 => {
                let e = ch_tile(ui, tile_at(0), c.selected.is_none() && !c.live_loops, tx("Progetto vuoto", "Empty Project"), 0, 0, pal);
                let l = ch_tile(ui, tile_at(1), c.selected.is_none() && c.live_loops, "Live Loops", 1, 0, pal);
                for (r, ll) in [(e, false), (l, true)] {
                    if r.clicked() || r.double_clicked() {
                        c.selected = None;
                        c.live_loops = ll;
                        clicked_any = true;
                    }
                    if r.double_clicked() {
                        *pick = Some(None);
                    }
                }
                summary = if c.live_loops { tx("Crea un progetto vuoto per Live Loops", "Create an empty project for Live Loops").to_string() } else { tx("Crea un progetto vuoto", "Create an empty project").to_string() };
            }
            1 => {
                let rec: Vec<_> = crate::settings::recent().into_iter().take(crate::settings::prefs().recent_count()).collect();
                if rec.is_empty() {
                    p.text(grid.center(), egui::Align2::CENTER_CENTER, tx("Nessun progetto recente", "No recent projects"), egui::FontId::proportional(13.0), pal.dim);
                }
                // Come nel dump: il primo progetto recente è già selezionato.
                if c.selected.is_none() {
                    c.selected = rec.first().cloned();
                }
                for (i, path) in rec.iter().enumerate() {
                    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let r = ch_tile(ui, tile_at(i), c.selected.as_ref() == Some(path), &name, 2, i, pal).on_hover_text(path.display().to_string());
                    if r.clicked() {
                        c.selected = Some(path.clone());
                        clicked_any = true;
                    }
                    if r.double_clicked() {
                        *open_file = Some(path.clone());
                    }
                }
                summary = c.selected.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            }
            3 => {
                for (i, t) in crate::llgrids::TEMPLATES.iter().enumerate() {
                    let path = PathBuf::from(format!("llgrid:{i}"));
                    let r = ch_tile(ui, tile_at(i), c.selected.as_ref() == Some(&path), t.name, 3, i, pal);
                    if r.clicked() || r.double_clicked() {
                        c.selected = Some(path.clone());
                        c.bpm = t.bpm;
                        c.key_root = t.root;
                        c.key_minor = t.minor;
                        c.beats = 4;
                        c.unit = 4;
                        clicked_any = true;
                    }
                    if r.double_clicked() {
                        *pick = Some(Some(path));
                    }
                }
                summary = c.selected.as_ref().and_then(ll_grid_index).and_then(|i| crate::llgrids::TEMPLATES.get(i)).map(|t| t.pack().to_string()).unwrap_or_default();
            }
            _ => {
                let t = templates();
                if t.is_empty() {
                    p.text(grid.center(), egui::Align2::CENTER_CENTER, tx("Nessun modello: usa File → Salva come modello.", "No templates: use File → Save As Template."), egui::FontId::proportional(13.0), pal.dim);
                }
                for (i, (_folder, name, path)) in t.into_iter().enumerate() {
                    let r = ch_tile(ui, tile_at(i), c.selected.as_ref() == Some(&path), &name, 2, i, pal);
                    if r.clicked() {
                        c.selected = Some(path.clone());
                        clicked_any = true;
                    }
                    if r.double_clicked() {
                        *pick = Some(Some(path.clone()));
                    }
                }
                if let Some(p) = &c.selected {
                    summary = engine::tf!("Nuovo progetto dal modello {}", "New project from template {}", p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
                }
            }
        }
    });
    let _ = clicked_any;
    p.line_segment([at(CH_SIDE + 1.0, CH_GRID_BOTTOM + 0.5), at(CH_W, CH_GRID_BOTTOM + 0.5)], egui::Stroke::new(1.0, pal.tile_border));

    // --- Riga Dettagli (AX: triangolo 230,536; «Dettagli» 253,534; riassunto centrato) -------
    if c.tab != 1 {
        let tri = rect(230.0, 536.0, 15.0, 15.0);
        let dresp = ui.interact(rect(226.0, 532.0, 90.0, 22.0), egui::Id::new("ch_details"), egui::Sense::click());
        crate::widgets::paint_glyph(&p, tri.center(), if c.details { crate::widgets::Glyph::ChevronDown } else { crate::widgets::Glyph::ChevronRight }, pal.dim);
        crate::newtrack::label_at(&p, at(253.0, 534.0), tx("Dettagli", "Details"), pal.text);
        if dresp.clicked() {
            c.details = !c.details;
        }
    }
    p.text(at(CH_SIDE + 1.0 + (CH_W - CH_SIDE - 1.0) / 2.0, 543.0), egui::Align2::CENTER_CENTER, &summary, egui::FontId::proportional(13.0), if c.tab == 1 { pal.text } else { pal.dim });

    if c.details && c.tab != 1 {
        let ll = c.tab == 0 && c.live_loops;
        let lab = |y: f32, t: &str| {
            p.text(at(425.0, y + 11.0), egui::Align2::RIGHT_CENTER, t, egui::FontId::proportional(13.0), pal.text);
        };
        crate::newtrack::chk(ui, "ch_grid", at(431.0, 585.0), &mut c.musical_grid, tx("Usa griglia musicale", "Use musical grid"), true, fpal);
        // Nel progetto Live Loops l'opzione non è disponibile, come in Logic.
        crate::newtrack::chk(ui, "ch_flex", at(585.0, 585.0), &mut c.flex_imported, tx("Usa Flex Time per l’audio importato", "Use Flex Time for imported audio"), !ll, fpal);
        lab(612.0, tx("Ritmo:", "Tempo:"));
        let d = ch_stepper(ui, "bpm", rect(451.0, 614.0, 46.0, 18.0), &format!("{}", (c.bpm * 100.0).round() / 100.0), fpal);
        if d != 0 {
            c.bpm = (c.bpm.round() + d as f64).clamp(40.0, 250.0);
        }
        if crate::newtrack::push_btn(ui, "ch_tap", rect(528.0, 612.0, 112.0, 22.0), tx("Ritmo manuale", "Tap Tempo"), false, true, fpal).clicked() {
            app.tap_tempo_into(&mut c.bpm);
            c.bpm = c.bpm.clamp(40.0, 250.0);
        }
        lab(640.0, tx("Armatura:", "Key Signature:"));
        let r = crate::newtrack::popup_field(ui, "ch_key", rect(431.0, 640.0, 111.0, 22.0), &chooser_key_label(c.key_root, c.key_minor), true, fpal);
        egui::Popup::menu(&r).show(|ui| {
            for minor in [false, true] {
                for root in 0..12u8 {
                    if crate::theme::sel_label(ui, c.key_root == root && c.key_minor == minor, chooser_key_label(root, minor)).clicked() {
                        c.key_root = root;
                        c.key_minor = minor;
                    }
                }
                if !minor {
                    ui.separator();
                }
            }
        });
        lab(668.0, tx("Metro:", "Time Signature:"));
        let d = ch_stepper(ui, "sig", rect(451.0, 670.0, 46.0, 18.0), &format!("{}/{}", c.beats, c.unit), fpal);
        if d != 0 {
            c.beats = (c.beats as i32 + d).clamp(1, 32) as u32;
        }
        lab(706.0, tx("Dispositivo di ingresso:", "Input Device:"));
        let ins = crate::audio::input_devices();
        let in_name = device_shown(&ins, &app.audio_prefs.input, app.audio.input_name.is_some());
        let r = crate::newtrack::popup_field(ui, "ch_in", rect(431.0, 706.0, 202.0, 22.0), &in_name, true, fpal);
        let mut new_in = None;
        egui::Popup::menu(&r).show(|ui| new_in = device_items(ui, &ins, &app.audio_prefs.input, app.audio.input_name.is_some()));
        if let Some(ch) = new_in {
            app.audio_prefs.input = ch;
            app.restart_audio();
        }
        p.text(at(772.0, 717.0), egui::Align2::RIGHT_CENTER, tx("Dispositivo di uscita:", "Output Device:"), egui::FontId::proportional(13.0), pal.text);
        let outs = crate::audio::output_devices();
        let out_name = device_shown(&outs, &app.audio_prefs.output, app.audio.has_output());
        let r = crate::newtrack::popup_field(ui, "ch_out", rect(778.0, 706.0, 202.0, 22.0), &out_name, true, fpal);
        let mut new_out = None;
        egui::Popup::menu(&r).show(|ui| new_out = device_items(ui, &outs, &app.audio_prefs.output, app.audio.has_output()));
        if let Some(ch) = new_out {
            app.audio_prefs.output = ch;
            app.restart_audio();
        }
        lab(744.0, tx("Freq. campionamento:", "Sample Rate:"));
        let cur = if c.sample_rate == 0 { app.audio.sample_rate } else { c.sample_rate };
        let r = crate::newtrack::popup_field(ui, "ch_sr", rect(431.0, 744.0, 86.0, 22.0), &khz(cur), true, fpal);
        egui::Popup::menu(&r).show(|ui| {
            for sr in [44100u32, 48000, 88200, 96000, 176400, 192000] {
                crate::theme::sel_value(ui, &mut c.sample_rate, sr, khz(sr));
            }
        });
        crate::newtrack::label_at(&p, at(525.0, 745.0), "kHz", pal.text);
        lab(772.0, tx("Frequenza:", "Frame Rate:"));
        let r = crate::newtrack::popup_field(ui, "ch_fps", rect(431.0, 772.0, 86.0, 22.0), fps_label(c.frame_rate).trim_end_matches(" fps"), true, fpal);
        egui::Popup::menu(&r).show(|ui| {
            for f in FRAME_RATES {
                crate::theme::sel_value(ui, &mut c.frame_rate, f, fps_label(f).trim_end_matches(" fps").to_string());
            }
        });
        crate::newtrack::label_at(&p, at(525.0, 773.0), "fps", pal.text);
        lab(800.0, tx("Audio spaziale:", "Spatial Audio:"));
        let sp_name = |s: engine::surround::SpatialAudio| match s {
            engine::surround::SpatialAudio::Off => tx("Non attivo", "Off"),
            engine::surround::SpatialAudio::DolbyAtmos => "Dolby Atmos",
        };
        let r = crate::newtrack::popup_field(ui, "ch_spatial", rect(431.0, 800.0, 177.0, 22.0), sp_name(c.spatial), true, fpal);
        let sp = c.spatial;
        egui::Popup::menu(&r).show(|ui| {
            for x in [engine::surround::SpatialAudio::Off, engine::surround::SpatialAudio::DolbyAtmos] {
                crate::theme::sel_value(ui, &mut c.spatial, x, sp_name(x));
            }
        });
        if sp != c.spatial {
            crate::surpan::chooser_spatial_changed(c.spatial, &mut c.sur_format, &mut c.frame_rate);
        }
        lab(828.0, tx("Formato surround:", "Surround Format:"));
        let r = crate::newtrack::popup_field(ui, "ch_surfmt", rect(431.0, 828.0, 177.0, 22.0), c.sur_format.name(), true, fpal);
        let atmos = c.spatial == engine::surround::SpatialAudio::DolbyAtmos;
        egui::Popup::menu(&r).show(|ui| {
            let list: &[engine::surround::SurroundFormat] = if atmos { &engine::surround::SurroundFormat::ATMOS } else { &engine::surround::SurroundFormat::ALL };
            for x in list {
                crate::theme::sel_value(ui, &mut c.sur_format, *x, x.name());
            }
        });
    }

    // --- Pulsanti (AX: 240, h − 42; Annulla 841; Scegli 936; 87 × 22) --------------------------
    let fy = h - 42.0;
    p.line_segment([at(CH_SIDE + 1.0, fy - 18.5), at(CH_W, fy - 18.5)], egui::Stroke::new(1.0, pal.tile_border));
    if crate::newtrack::push_btn(ui, "ch_open", rect(240.0, fy, 191.0, 22.0), tx("Apri un progetto esistente…", "Open an existing project…"), false, true, fpal).clicked() {
        *open_file = crate::ctlsurf::file_dialog().add_filter(tx("Progetto Sonora", "Sonora Project"), &["sonora"]).pick_file();
    }
    let can = c.tab == 0 || c.selected.is_some();
    if crate::newtrack::push_btn(ui, "ch_cancel", rect(841.0, fy, 87.0, 22.0), tx("Annulla", "Cancel"), false, true, fpal).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        *open = false;
    }
    if crate::newtrack::push_btn(ui, "ch_choose", rect(936.0, fy, 87.0, 22.0), tx("Scegli", "Choose"), true, can, fpal).clicked() || (can && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
        match (c.tab, c.selected.clone()) {
            (1, Some(p)) => *open_file = Some(p),
            (3, Some(p)) | (2, Some(p)) => *pick = Some(Some(p)),
            _ => *pick = Some(None),
        }
    }
}

/// Nome del dispositivo nel menu (tra parentesi se assente, B-060).
fn device_shown(devices: &[String], cur: &Option<String>, available: bool) -> String {
    let name = cur.clone().unwrap_or_else(|| tx("Impostazione di sistema", "System Setting").into());
    let missing = !available || cur.as_ref().is_some_and(|c| !devices.contains(c));
    if missing { format!("({name})") } else { name }
}

/// Voci del menu dei dispositivi: Impostazione di sistema, dispositivi presenti e quello scelto
/// ma assente con la spunta.
fn device_items(ui: &mut egui::Ui, devices: &[String], cur: &Option<String>, available: bool) -> Option<Option<String>> {
    let shown = device_shown(devices, cur, available);
    let missing = shown.starts_with('(');
    let mut out = None;
    if crate::theme::sel_label(ui, cur.is_none() && !missing, tx("Impostazione di sistema", "System Setting")).clicked() {
        out = Some(None);
    }
    if !devices.is_empty() {
        ui.separator();
    }
    for d in devices {
        if crate::theme::sel_label(ui, cur.as_ref() == Some(d), d).clicked() {
            out = Some(Some(d.clone()));
        }
    }
    if missing {
        let _ = crate::theme::sel_label(ui, true, &shown);
    }
    out
}

/// Indice del modello di griglia Live Loop scelto ("llgrid:N").
fn ll_grid_index(p: &PathBuf) -> Option<usize> {
    p.to_str()?.strip_prefix("llgrid:")?.parse().ok()
}

/// Riquadro di un modello di griglia: copertina astratta disegnata (nessuna immagine esterna).
fn grid_tile(ui: &mut egui::Ui, sel: bool, name: &str, seed: usize) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(170.0, 140.0), egui::Sense::click());
    let p = ui.painter();
    let art = egui::Rect::from_min_size(rect.min + egui::vec2(4.0, 4.0), egui::vec2(162.0, 104.0));
    if sel {
        p.rect_stroke(art.expand(3.0), 6.0, egui::Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Middle);
    }
    let bg = if seed % 2 == 0 { Color32::from_gray(225) } else { Color32::from_gray(52) };
    p.rect_filled(art, 4.0, bg);
    // Motivo a celle colorate (come una griglia Live Loops vista dall'alto).
    let cols = [Color32::from_rgb(0xd8, 0xa4, 0x1c), Color32::from_rgb(0x22, 0xc0, 0x5c), Color32::from_rgb(0x1e, 0x8c, 0xb4), Color32::from_rgb(0x78, 0x3c, 0xc4), Color32::from_rgb(0xc0, 0x28, 0xa0)];
    for y in 0..5 {
        for x in 0..8 {
            if (x * 7 + y * 3 + seed * 5) % 4 == 0 {
                continue;
            }
            let r = egui::Rect::from_min_size(art.min + egui::vec2(10.0 + x as f32 * 18.0, 9.0 + y as f32 * 18.0), egui::vec2(15.0, 15.0));
            p.rect_filled(r, 2.0, cols[(y + seed) % cols.len()].gamma_multiply(0.85));
        }
    }
    let label = egui::RichText::new(name).strong().size(12.0).color(if sel { Color32::WHITE } else { theme::TEXT });
    let g = egui::WidgetText::from(label).into_galley(ui, Some(egui::TextWrapMode::Truncate), 160.0, egui::TextStyle::Body);
    let tr = egui::Rect::from_center_size(egui::pos2(rect.center().x, art.bottom() + 16.0), g.size() + egui::vec2(10.0, 2.0));
    if sel {
        ui.painter().rect_filled(tr, 3.0, theme::ACCENT);
    }
    ui.painter().galley(tr.min + egui::vec2(5.0, 1.0), g, theme::TEXT);
    resp
}

/// All'avvio: "Scegli un progetto" occupa tutta la finestra (una finestra sola, come in Logic).
pub fn chooser_window(app: &mut SonoraApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let Some(mut c) = app.pm.chooser.take() else { return };
    let (mut pick, mut open_file, mut open) = (None, None, true);
    // La finestra di avvio prende la misura di "Scegli un progetto" (1042 × 626, 932 con i
    // Dettagli aperti): si ridimensiona quando i Dettagli si aprono o si chiudono.
    let want = egui::vec2(CH_W, chooser_height(&c));
    let last = ctx.data(|d| d.get_temp::<egui::Vec2>(egui::Id::new("chooser_win_size")));
    if last != Some(want) && std::env::var("SONORA_NO_RESIZE").is_err() {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("chooser_win_size"), want));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(want));
    }
    chooser_body(app, ui, &mut c, &mut pick, &mut open_file, &mut open);
    chooser_result(app, ctx, c, pick, open_file, open);
}

fn chooser(app: &mut SonoraApp, ctx: &egui::Context) {
    if app.startup {
        return; // disegnata a tutta finestra da chooser_window
    }
    let Some(mut c) = app.pm.chooser.take() else { return };
    let (mut pick, mut open_file, mut open) = (None, None, true);
    // Finestra 1042 × 626 (932 con i Dettagli) centrata, come in Logic.
    let h = chooser_height(&c);
    let screen = ctx.content_rect();
    let pos = egui::pos2((screen.center().x - CH_W / 2.0).round().max(screen.left()), (screen.center().y - h / 2.0).round().max(screen.top()));
    let area = egui::Area::new(egui::Id::new("project_chooser_area")).fixed_pos(pos).order(egui::Order::Foreground);
    egui::Modal::new(egui::Id::new("project_chooser")).area(area).frame(egui::Frame::NONE).backdrop_color(Color32::TRANSPARENT).show(ctx, |ui| {
        ui.allocate_ui(egui::vec2(CH_W, h), |ui| {
            ui.set_min_size(egui::vec2(CH_W, h));
            ui.set_max_size(egui::vec2(CH_W, h));
            chooser_body(app, ui, &mut c, &mut pick, &mut open_file, &mut open);
        });
    });
    chooser_result(app, ctx, c, pick, open_file, open);
}

fn chooser_result(app: &mut SonoraApp, ctx: &egui::Context, c: Chooser, pick: Option<Option<PathBuf>>, open_file: Option<PathBuf>, open: bool) {
    if let Some(f) = open_file {
        app.pm.chooser = None;
        app.confirm_discard_then(move |a| a.open_path(&f));
        return;
    }
    if let Some(t) = pick {
        app.confirm_discard_then(move |app| {
            let grid = t.as_ref().and_then(ll_grid_index);
            let live = (c.live_loops && c.tab == 0 && t.is_none()) || grid.is_some();
            app.pm.chooser = Some(c);
            app.choose(if grid.is_some() { None } else { t });
            if let Some(i) = grid {
                // Griglia Live Loop: tracce, scene e celle del modello.
                app.new_tracks = None;
                crate::llgrids::build(app, i);
            }
            if live {
                setup_live_loops_project(app, grid.is_none());
            }
        });
        return;
    }
    if open {
        app.pm.chooser = Some(c);
    } else if app.startup {
        // Annulla all'avvio: non c'è un progetto da mostrare, Sonora si chiude.
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

/// Progetto Live Loops (B-001, come in Logic): niente finestra Nuove tracce, Audio 1 e una traccia
/// di strumento software (in Logic Audio 1 + Deluxe Classic), la griglia a tutta larghezza con
/// 8 scene e il Browser Loop aperto. `tracks` falso per le griglie già pronte (hanno le loro tracce).
pub fn setup_live_loops_project(app: &mut SonoraApp, tracks: bool) {
    app.new_tracks = None;
    if tracks {
        app.add_track(engine::InstrumentKind::Audio);
        app.add_track(engine::InstrumentKind::Synth);
        app.selected_track = app.project.tracks.first().map(|t| t.id);
    }
    if app.project.live_grid.scenes.is_empty() {
        for k in 1..=8 {
            app.project.live_grid.scenes.push(engine::LiveScene::new(k.to_string()));
        }
    }
    app.show_live_loops = true;
    app.ll_full_width = true;
    app.ll.focus = true;
    app.show_browser = true;
    app.browser.tab = 2;
    app.saved = app.project.clone();
    app.undo.clear();
}

#[cfg(test)]
mod ll_project_tests {
    #[test]
    fn progetto_live_loops_come_logic() {
        let mut app = crate::menumodel::parity::base_app();
        app.project = engine::Project::default();
        super::setup_live_loops_project(&mut app, true);
        let kinds: Vec<bool> = app.project.tracks.iter().map(|t| t.is_audio()).collect();
        assert_eq!(kinds, [true, false], "Audio 1 + strumento");
        assert_eq!(app.project.live_grid.scenes.len(), 8);
        assert!(app.show_live_loops && app.ll_full_width, "griglia a tutta larghezza");
        assert!(app.show_browser && app.browser.tab == 2, "Browser Loop aperto");
        assert!(app.new_tracks.is_none() && app.undo.is_empty());
    }
}

impl SonoraApp {
    /// Tap Tempo: media degli intervalli tra i tocchi recenti.
    pub fn tap_tempo_into(&mut self, bpm: &mut f64) {
        let now = std::time::Instant::now();
        self.taps.retain(|t| now.duration_since(*t).as_secs_f64() < 3.0);
        self.taps.push(now);
        if self.taps.len() >= 2 {
            let n = self.taps.len() - 1;
            let total = self.taps[n].duration_since(self.taps[0]).as_secs_f64();
            if total > 0.0 {
                *bpm = (60.0 * n as f64 / total).clamp(5.0, 990.0);
                *bpm = (*bpm * 100.0).round() / 100.0;
            }
        }
    }
}

fn alternatives_windows(app: &mut SonoraApp, ctx: &egui::Context) {
    if let Some(mut name) = app.pm.new_alt.clone() {
        let mut close = false;
        egui::Window::new(tx("Nuova alternativa", "New Alternative")).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(tx("Nome dell'alternativa:", "Alternative name:"));
            let r = ui.text_edit_singleline(&mut name);
            r.request_focus();
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    close = true;
                }
                if crate::theme::btn(ui, tx("Fine", "Done")).clicked() || enter {
                    app.new_alternative(&name);
                    close = true;
                }
            });
        });
        app.pm.new_alt = if close { None } else { Some(name) };
    }
    if app.pm.edit_alts {
        let mut open = true;
        let Some(path) = app.path.clone() else {
            app.pm.edit_alts = false;
            return;
        };
        egui::Window::new(tx("Modifica alternative", "Edit Alternatives")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(RichText::new(engine::tf!("{} (attiva)", "{} (active)", app.project.alternative)).strong());
            for a in alternatives(&path) {
                ui.horizontal(|ui| {
                    ui.label(&a);
                    if ui.small_button(tx("Rinomina", "Rename")).clicked() {
                        app.pm.alt_rename = Some((a.clone(), a.clone()));
                    }
                    if a != "Main" && ui.small_button(tx("Rimuovi", "Remove")).clicked() {
                        let _ = std::fs::remove_file(alt_dir(&path).join(format!("{a}.sonora")));
                        let _ = std::fs::remove_dir_all(backup_dir(&path, &a));
                    }
                });
            }
        });
        if let Some((old, mut new)) = app.pm.alt_rename.clone() {
            let mut close = false;
            egui::Window::new(tx("Rinomina alternativa", "Rename Alternative")).collapsible(false).resizable(false).show(ctx, |ui| {
                ui.text_edit_singleline(&mut new);
                if crate::theme::btn(ui, "OK").clicked() {
                    let n = safe(&new);
                    if !n.is_empty() && !alternatives(&path).contains(&n) {
                        let _ = std::fs::rename(alt_dir(&path).join(format!("{old}.sonora")), alt_dir(&path).join(format!("{n}.sonora")));
                        let _ = std::fs::rename(backup_dir(&path, &old), backup_dir(&path, &n));
                    }
                    close = true;
                }
            });
            app.pm.alt_rename = if close { None } else { Some((old, new)) };
        }
        app.pm.edit_alts = open;
    }
}

fn cleanup(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut c) = app.pm.cleanup.take() else { return };
    let Some(path) = app.path.clone() else { return };
    let mut keep = true;
    egui::Window::new(tx("Pulisci progetto", "Clean Up Project")).collapsible(false).resizable(true).show(ctx, |ui| {
        match &mut c.files {
            None => {
                crate::theme::check_box(ui, &mut c.unused_audio, tx("Elimina i file audio inutilizzati", "Delete Unused Audio Files"));
                crate::theme::check_box(ui, &mut c.backups, tx("Elimina i backup", "Delete Backups"));
                ui.horizontal(|ui| {
                    if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                        keep = false;
                    }
                    if crate::theme::btn(ui, "OK").clicked() {
                        let mut files: Vec<(PathBuf, bool)> = Vec::new();
                        if c.unused_audio {
                            // File nella cartella audio non usati da nessuna alternativa.
                            let mut used: Vec<String> = app.project.audio_files.iter().map(|f| f.path.to_lowercase()).collect();
                            for a in alternatives(&path) {
                                if let Some(p) = std::fs::read_to_string(alt_dir(&path).join(format!("{a}.sonora"))).ok().and_then(|s| Project::from_json(&s).ok()) {
                                    used.extend(p.audio_files.iter().map(|f| f.path.to_lowercase()));
                                }
                            }
                            let dir = crate::audiopool::audio_dir(&path);
                            let rel = dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                            if let Ok(rd) = std::fs::read_dir(&dir) {
                                for e in rd.flatten() {
                                    let name = e.file_name().to_string_lossy().into_owned();
                                    let relp = PathBuf::from(&rel).join(&name).to_string_lossy().to_lowercase();
                                    if !used.iter().any(|u| *u == relp || u.ends_with(&name.to_lowercase())) {
                                        files.push((e.path(), true));
                                    }
                                }
                            }
                        }
                        if c.backups {
                            let bdir = data_dir(&path).join("Backups");
                            if let Ok(rd) = std::fs::read_dir(&bdir) {
                                for alt in rd.flatten() {
                                    if let Ok(rd2) = std::fs::read_dir(alt.path()) {
                                        files.extend(rd2.flatten().map(|e| (e.path(), true)));
                                    }
                                }
                            }
                        }
                        c.files = Some(files);
                    }
                });
            }
            Some(files) => {
                if files.is_empty() {
                    ui.label(tx("Niente da eliminare.", "Nothing to delete."));
                } else {
                    ui.label(tx("File che verranno eliminati (togli la spunta per tenerli):", "Files to be deleted (uncheck to keep):"));
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for (p, del) in files.iter_mut() {
                            crate::theme::check_box(ui, del, p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                        keep = false;
                    }
                    if crate::theme::btn(ui, "OK").clicked() {
                        let n = files.iter().filter(|f| f.1).filter(|f| std::fs::remove_file(&f.0).is_ok()).count();
                        app.status = engine::tf!("Eliminati {n} file", "Deleted {n} files");
                        keep = false;
                    }
                });
            }
        }
    });
    if keep {
        app.pm.cleanup = Some(c);
    }
}

fn small_dialogs(app: &mut SonoraApp, ctx: &egui::Context) {
    if let Some(mut name) = app.pm.rename_project.clone() {
        let mut close = false;
        egui::Window::new(tx("Rinomina progetto", "Rename Project")).collapsible(false).resizable(false).show(ctx, |ui| {
            let r = ui.text_edit_singleline(&mut name);
            r.request_focus();
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    close = true;
                }
                if crate::theme::btn(ui, "OK").clicked() || enter {
                    app.rename_project(&name);
                    close = true;
                }
            });
        });
        app.pm.rename_project = if close { None } else { Some(name) };
    }
    if let Some((mut name, mut folder)) = app.pm.template_save.clone() {
        let mut close = false;
        egui::Window::new(tx("Salva come modello", "Save As Template")).collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("tpl").num_columns(2).show(ui, |ui| {
                ui.label(tx("Nome", "Name"));
                ui.text_edit_singleline(&mut name);
                ui.end_row();
                ui.label(tx("Cartella (facoltativa)", "Folder (optional)"));
                ui.text_edit_singleline(&mut folder);
                ui.end_row();
            });
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    close = true;
                }
                if crate::theme::btn(ui, tx("Salva", "Save")).clicked() && !safe(&name).is_empty() {
                    app.plugins.store_states(&mut app.project);
                    let mut dir = templates_dir();
                    if !safe(&folder).is_empty() {
                        dir = dir.join(safe(&folder));
                    }
                    let _ = std::fs::create_dir_all(&dir);
                    let mut t = app.project.clone();
                    t.name = name.clone();
                    // I file audio del modello restano dove sono (percorsi assoluti).
                    for f in t.audio_files.iter_mut() {
                        f.path = crate::audiopool::resolve(&f.path, app.path.as_deref()).to_string_lossy().into_owned();
                    }
                    app.status = match std::fs::write(dir.join(format!("{}.sonora", safe(&name))), t.to_json()) {
                        Ok(()) => tx("Modello salvato", "Template saved").into(),
                        Err(e) => e.to_string(),
                    };
                    close = true;
                }
            });
        });
        app.pm.template_save = if close { None } else { Some((name, folder)) };
    }
}

/// Scheda Metronomo delle impostazioni del progetto.
pub const TAB_METRONOME: u8 = 7;
/// Partitura: apre Impostazioni progetto ▸ Partitura (finestra con le sue schede).
pub const TAB_SCORE: u8 = 21;

fn project_settings(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.pm.settings {
        return;
    }
    let mut open = true;
    let mut s = app.project.settings.clone();
    let mut click = app.project.click.clone();
    let mut fps = app.project.frame_rate;
    let mut division = app.project.division;
    // Stessa veste della finestra Impostazioni (s4_105–115): barra con icone, titolo con il nome del progetto.
    let light = crate::prefswin::light(app, ctx);
    let mut style = (*ctx.global_style()).clone();
    if light {
        style.visuals = egui::Visuals::light();
    }
    style.visuals.window_fill = if light { egui::Color32::from_gray(236) } else { egui::Color32::from_gray(40) };
    let title = format!("{} - {}", if app.project.name.is_empty() { tx("Senza nome", "Untitled").to_string() } else { app.project.name.clone() }, tx("Impostazioni progetto", "Project Settings"));
    let w = match app.pm.settings_tab {
        0 => 1230.0,
        3 => 1170.0,
        _ => 1100.0,
    };
    egui::Window::new(title).id(egui::Id::new("proj_settings_win")).open(&mut open).collapsible(false).resizable(false).min_width(w).max_width(w).frame(egui::Frame::window(&style).inner_margin(egui::Margin::symmetric(14, 8))).show(ctx, |ui| {
        if light {
            ui.style_mut().visuals = egui::Visuals::light();
        }
        crate::prefsui::apply_style(ui);
        // Schede nell'ordine di Logic (Partitura apre la sua finestra con le sottoschede).
        let tabs = [
            (0u8, tx("Generali", "General"), 0usize),
            (3, tx("Audio", "Audio"), 1),
            (1, tx("Registrazione", "Recording"), 2),
            (6, tx("Ritmo smart", "Smart Tempo"), 10),
            (2, "MIDI", 3),
            (TAB_SCORE, tx("Partitura", "Score"), 4),
            (crate::movie::TAB_MOVIE, tx("Filmato", "Movie"), 5),
            (5, tx("Sincronizzazione", "Synchronization"), 11),
            (TAB_METRONOME, tx("Metronomo", "Metronome"), 12),
            (crate::projprefs::TAB_TUNING, tx("Accordatura", "Tuning"), 13),
            (4, tx("Risorse", "Assets"), 14),
        ];
        let labels: Vec<&str> = tabs.iter().map(|t| t.1).collect();
        let icons: Vec<usize> = tabs.iter().map(|t| t.2).collect();
        let cur = tabs.iter().position(|t| t.0 == app.pm.settings_tab).unwrap_or(0);
        if let Some(i) = crate::prefsui::icon_tabs(ui, &labels, &icons, cur) {
            if tabs[i].0 == TAB_SCORE {
                app.show_score_settings = true;
            } else {
                app.pm.settings_tab = tabs[i].0;
            }
        }
        ui.separator();
        match app.pm.settings_tab {
            0 => crate::projprefs::general(&mut s, &mut division, ui),
            1 => {
                if crate::recwin::recording_project_settings(ui, &mut s.recording) {
                    app.show_rec_settings = true;
                }
            }
            TAB_METRONOME => crate::recwin::metronome_settings(ui, &mut click, &app.midi_out_ports),
            crate::movie::TAB_MOVIE => crate::movie::project_settings_tab(app, ui),
            2 => crate::projprefs::midi(app, &mut s, ui),
            crate::projprefs::TAB_TUNING => crate::projprefs::tuning(&mut s, ui),
            3 => {
                // Audio: Generali · Channel strip (s4_106/107).
                let mut sub = app.pm.audio_sub;
                let cur_sub = sub;
                crate::prefsui::tabbed_panel(ui, &[tx("Generali", "General"), tx("Channel strip", "Channel Strip")], &mut sub, "ps_audio", |ui| {
                    if cur_sub == 0 {
                        let lw = 230.0;
                        crate::prefsui::row(ui, lw, tx("Campionamento:", "Sample Rate:"), |ui| {
                            let cur = if s.sample_rate == 0 { tx("Del dispositivo", "Device").to_string() } else { format!("{} kHz", (s.sample_rate as f32 / 1000.0).to_string().replace('.', if engine::lang::english() { "." } else { "," })) };
                            crate::prefsui::popup_with(ui, "ps_sr", 235.0, &cur, |ui| {
                                crate::theme::sel_value(ui, &mut s.sample_rate, 0, tx("Del dispositivo", "Device"));
                                for sr in [44100u32, 48000, 88200, 96000, 176400, 192000] {
                                    crate::theme::sel_value(ui, &mut s.sample_rate, sr, format!("{} kHz", (sr as f32 / 1000.0).to_string().replace('.', if engine::lang::english() { "." } else { "," })));
                                }
                            });
                        });
                        // Audio spaziale e formato surround (Fase 17).
                        if let Some(f) = crate::projprefs::spatial_rows(ui, &mut app.project) {
                            fps = f;
                        }
                        crate::projprefs::audio_extra(&mut s, ui);
                    } else {
                        crate::projprefs::channel_strips(&mut s, ui);
                    }
                });
                app.pm.audio_sub = sub;
            }
            5 => {
                // Fase 18: Generali, Audio e MIDI (frequenza fotogrammi compresa).
                app.project.frame_rate = fps;
                crate::syncui::project_tab(app, ui);
                fps = app.project.frame_rate;
            }
            4 => {
                crate::theme::check_box(ui, &mut s.copy_audio, tx("Copia file audio nel progetto", "Copy audio files into project"));
                crate::theme::check_box(ui, &mut s.convert_rate, tx("Converti la frequenza di campionamento durante l'importazione", "Convert audio file sample rate when importing"));
                crate::movie::assets_checkbox(app, ui);
                crate::projprefs::assets_extra(&mut s, ui);
            }
            _ => crate::projprefs::smart_tempo(app, &mut s, ui),
        }
    });
    if s != app.project.settings {
        app.project.settings = s;
    }
    if click != app.project.click {
        app.project.click = click;
    }
    if fps != app.project.frame_rate {
        app.project.frame_rate = fps;
    }
    if division != app.project.division {
        app.project.division = division;
    }
    app.pm.settings = open;
}

fn track_import(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut imp) = app.pm.import.take() else { return };
    let mut keep = true;
    let mut action: Option<bool> = None;
    egui::Window::new(engine::tf!("Importa tracce da «{}»", "Import Tracks from “{}”", imp.source.name)).collapsible(false).default_size([620.0, 380.0]).show(ctx, |ui| {
        let cols = [tx("Contenuto", "Content"), tx("Plug-in", "Plug-ins"), tx("Mandate", "Sends"), "I/O", tx("Automazione", "Automation"), tx("Note", "Notes"), tx("Celle", "Cells")];
        egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
            egui::Grid::new("timport").striped(true).num_columns(10).show(ui, |ui| {
                ui.label("");
                ui.label(RichText::new(tx("Num", "Num")).color(theme::TEXT_DIM));
                ui.label(RichText::new(tx("Nome", "Name")).color(theme::TEXT_DIM));
                for c in cols {
                    ui.label(RichText::new(c).color(theme::TEXT_DIM));
                }
                ui.end_row();
                for (k, (tid, flags)) in imp.rows.iter_mut().enumerate() {
                    let Some(t) = imp.source.track(*tid) else { continue };
                    let mut any = flags.iter().any(|f| *f);
                    if crate::theme::check_box(ui, &mut any, "").changed() {
                        *flags = [any; 7];
                    }
                    ui.label(if t.channel_only { String::new() } else { (k + 1).to_string() });
                    ui.label(&t.name);
                    for f in flags.iter_mut() {
                        crate::theme::check_box(ui, f, "");
                    }
                    ui.end_row();
                }
            });
        });
        crate::theme::check_box(ui, &mut imp.keep_bus, tx("Mantieni i numeri dei bus", "Keep Bus Number"));
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                keep = false;
            }
            if crate::theme::btn(ui, tx("Aggiungi", "Add")).clicked() {
                action = Some(false);
            }
            let one = imp.rows.iter().filter(|r| r.1.iter().any(|f| *f)).count() == 1;
            if ui
                .add_enabled(one, egui::Button::new(tx("Sostituisci", "Replace")))
                .on_hover_text(tx("Sostituisce i dati della traccia selezionata (una sola riga)", "Replaces the selected track's data (single row only)"))
                .clicked()
            {
                action = Some(true);
            }
        });
    });
    if let Some(replace) = action {
        app.apply_track_import(&imp, replace);
        keep = false;
    }
    if keep {
        app.pm.import = Some(imp);
    }
}

impl SonoraApp {
    fn apply_track_import(&mut self, imp: &TrackImport, replace: bool) {
        // Bus della sorgente già usati qui: si spostano su bus liberi.
        let mut bus_map: Vec<(u8, u8)> = Vec::new();
        let mut map_bus = |b: u8, p: &mut Project| -> u8 {
            if imp.keep_bus {
                return b;
            }
            if let Some(m) = bus_map.iter().find(|m| m.0 == b) {
                return m.1;
            }
            let used = p.tracks.iter().any(|t| t.aux_input == Some(b) || t.sends.iter().any(|s| s.bus == b) || t.output == engine::Output::Bus(b));
            let nb = if used { p.free_bus() } else { b };
            bus_map.push((b, nb));
            nb
        };
        let mut added = Vec::new();
        for (tid, flags) in &imp.rows {
            if !flags.iter().any(|f| *f) {
                continue;
            }
            let Some(src) = imp.source.track(*tid).cloned() else { continue };
            let [content, plugins, sends, io, automation, notes, cells] = *flags;
            let mut t = if replace { self.selected_track.and_then(|s| self.project.track(s).cloned()).unwrap_or_else(|| src.clone()) } else { src.clone() };
            if !replace {
                t.id = self.project.alloc_id();
                t.parent = None;
                t.channel_of = None;
                t.regions.clear();
                t.alternatives.clear();
                t.automation.clear();
                t.notes.clear();
                t.sends.clear();
                t.output = engine::Output::Master;
                if !plugins {
                    t.inserts.clear();
                    if matches!(t.instrument, engine::Instrument::Plugin(_)) {
                        t.instrument = engine::Instrument::Synth(Default::default());
                    }
                }
            }
            if content {
                t.regions = src.regions.clone();
                for r in t.regions.iter_mut() {
                    r.id = self.project.alloc_id();
                }
                // I file audio della sorgente vengono aggiunti (percorsi assoluti).
                for r in &t.regions {
                    if let Some(c) = &r.audio {
                        if let Some(f) = imp.source.audio_files.iter().find(|f| f.id == c.file) {
                            if !self.project.audio_files.iter().any(|x| x.id == f.id) {
                                let mut f = f.clone();
                                f.path = crate::audiopool::resolve(&f.path, Some(&imp.path)).to_string_lossy().into_owned();
                                self.project.audio_files.push(f);
                            }
                        }
                    }
                }
            }
            if plugins {
                t.inserts = src.inserts.clone();
                if replace || !matches!(src.instrument, engine::Instrument::Aux) {
                    t.instrument = src.instrument.clone();
                }
                t.midi_fx = src.midi_fx.clone();
                if let engine::Instrument::Plugin(p) = &mut t.instrument {
                    p.uid = self.project.alloc_id();
                }
                for p in t.inserts.iter_mut() {
                    p.uid = self.project.alloc_id();
                }
            }
            if sends {
                t.sends = src
                    .sends
                    .iter()
                    .cloned()
                    .map(|mut s| {
                        s.bus = map_bus(s.bus, &mut self.project);
                        s
                    })
                    .collect();
            }
            if io {
                t.output = match src.output {
                    engine::Output::Bus(b) => engine::Output::Bus(map_bus(b, &mut self.project)),
                    o => o,
                };
                t.aux_input = src.aux_input.map(|b| map_bus(b, &mut self.project));
                t.volume_db = src.volume_db;
                t.pan = src.pan;
            }
            if automation {
                t.automation = src.automation.clone();
                t.auto_mode = src.auto_mode;
            }
            if notes {
                t.notes = src.notes.clone();
            }
            // Colonna Celle (manuale 13 «Import a Live Loops grid»): le celle Live Loops della
            // traccia d'origine nelle stesse scene.
            let dest_id = if replace { self.selected_track.unwrap_or(t.id) } else { t.id };
            if cells {
                for (k, sc) in imp.source.live_grid.scenes.iter().enumerate() {
                    let Some(c) = sc.cells.get(tid).filter(|c| c.content.is_some()).cloned() else { continue };
                    while self.project.live_grid.scenes.len() <= k {
                        let n = self.project.live_grid.scenes.len() + 1;
                        self.project.live_grid.scenes.push(engine::LiveScene::new(n.to_string()));
                    }
                    let mut c = c;
                    if let Some(r) = c.content.as_deref_mut() {
                        r.id = self.project.alloc_id();
                    }
                    for r in c.takes.iter_mut() {
                        r.id = self.project.alloc_id();
                    }
                    c.playing = false;
                    c.queued = false;
                    self.project.live_grid.scenes[k].cells.insert(dest_id, c);
                }
            }
            if replace {
                if let Some(cur) = self.selected_track.and_then(|s| self.project.track_mut(s)) {
                    let id = cur.id;
                    *cur = t;
                    cur.id = id;
                }
                break;
            }
            added.push(t);
        }
        // Le tracce aggiunte vanno sotto la traccia selezionata, con le mandate verso aux che esistono.
        let mut at = self.selected_track.and_then(|s| self.project.tracks.iter().position(|t| t.id == s)).map(|i| i + 1).unwrap_or(self.project.tracks.len());
        for t in added {
            self.project.tracks.insert(at.min(self.project.tracks.len()), t);
            at += 1;
        }
        for (_, nb) in &bus_map {
            self.project.ensure_aux(*nb);
        }
        self.status = tx("Tracce importate", "Tracks imported").into();
    }

    /// File → Impostazioni progetto → Importa impostazioni progetto.
    pub fn import_project_settings_dialog(&mut self) {
        if let Some(p) = crate::ctlsurf::file_dialog().add_filter(tx("Progetto Sonora", "Sonora Project"), &["sonora"]).pick_file() {
            self.pm.import_settings = Some((p, [true; 6]));
        }
    }
}

fn import_settings(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some((path, mut f)) = app.pm.import_settings.clone() else { return };
    let mut close = false;
    egui::Window::new(tx("Importa impostazioni", "Import Settings")).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.label(path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
        let labels = [
            tx("Impostazioni di registrazione e metronomo", "Record and Metronome Settings"),
            tx("Impostazioni MIDI (Chase)", "MIDI Settings (Chase)"),
            tx("Impostazioni audio", "Audio Settings"),
            tx("Impostazioni delle risorse", "Asset Settings"),
            tx("Intestazioni delle tracce", "Track Header Configuration"),
            tx("Gruppi", "Groups"),
        ];
        for (k, l) in labels.iter().enumerate() {
            crate::theme::check_box(ui, &mut f[k], *l);
        }
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                close = true;
            }
            if crate::theme::btn(ui, tx("Importa", "Import")).clicked() {
                if let Some(src) = std::fs::read_to_string(&path).ok().and_then(|s| Project::from_json(&s).ok()) {
                    let p = &mut app.project;
                    if f[0] {
                        p.count_in_on = src.count_in_on;
                        p.click = src.click.clone();
                        p.metronome = src.metronome;
                        p.settings.recording = src.settings.recording.clone();
                    }
                    if f[1] {
                        p.settings.chase_notes = src.settings.chase_notes;
                        p.settings.chase_no_transpose = src.settings.chase_no_transpose;
                    }
                    if f[2] {
                        p.settings.sample_rate = src.settings.sample_rate;
                    }
                    if f[3] {
                        p.settings.copy_audio = src.settings.copy_audio;
                        p.settings.convert_rate = src.settings.convert_rate;
                    }
                    if f[4] {
                        p.settings.header = src.settings.header.clone();
                    }
                    if f[5] {
                        p.groups = src.groups.clone();
                    }
                    app.status = tx("Impostazioni importate", "Settings imported").into();
                }
                close = true;
            }
        });
    });
    app.pm.import_settings = if close { None } else { Some((path, f)) };
}

/// File ▸ Apri recenti.
pub fn recent_menu(app: &mut SonoraApp, m: &mut crate::menumodel::Mb) {
    m.sub(true, tx("Apri recenti", "Open Recent"), |m| {
        let rec: Vec<_> = crate::settings::recent().into_iter().take(crate::settings::prefs().recent_count()).collect();
        for p in rec {
            let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if m.item(true, &name, "") {
                app.confirm_discard_then(move |a| a.open_path(&p));
            }
        }
        m.sep();
        if m.item(true, tx("Cancella menu", "Clear Menu"), "") {
            crate::settings::clear_recent();
        }
    });
}

/// Mostra un file in Esplora file (Windows; «Mostra nel Finder» di Logic).
pub fn reveal_in_explorer(p: Option<&Path>) {
    if let Some(p) = p {
        #[cfg(windows)]
        let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
        let _ = p;
    }
}

pub fn project_menus(app: &mut SonoraApp, m: &mut crate::menumodel::Mb) {
    let saved = app.path.is_some();
    let backups_list = app.path.as_ref().map(|p| backups(p, &app.project.alternative)).unwrap_or_default();
    m.sub(saved, tx("Ripristina a", "Revert to"), |m| {
        let Some(p) = app.path.clone() else { return };
        if m.item(true, tx("Ultima versione salvata", "Last Saved Version"), "") {
            app.revert_to(&p);
        }
        for b in backups_list {
            let label = b.file_stem().map(|s| pretty_stamp(&s.to_string_lossy())).unwrap_or_default();
            if m.item(true, &label, "") {
                crate::msgbox::ok_cancel(app, tx("Ripristinare questo backup? Le modifiche non salvate andranno perse.", "Revert to this backup? Unsaved changes will be lost."), move |a| a.revert_to(&b));
            }
        }
    });
    m.sep();
    // Logic 13: comandi in alto, poi l'elenco delle alternative; attivo anche su un progetto non
    // salvato (Nuova alternativa chiede prima di salvare).
    m.sub(true, tx("Alternative di progetto", "Project Alternatives"), |m| {
        if m.item(true, tx("Nuova alternativa…", "New Alternative…"), "") {
            if saved {
                app.pm.new_alt = Some(format!("{} #{}", app.project.name, app.path.as_ref().map(|p| alternatives(p).len() + 2).unwrap_or(2)));
            } else {
                app.file_save(true);
            }
        }
        if m.item(true, tx("Modifica alternative…", "Edit Alternatives…"), "") {
            app.pm.edit_alts = true;
        }
        // Esporta alternativa come progetto: copia l'alternativa corrente in un progetto nuovo.
        if m.item(true, tx("Esporta alternativa come progetto…", "Export Alternative as Project…"), "") {
            app.file_save(true);
        }
        m.sep();
        let cur = if app.project.alternative.is_empty() { app.project.name.clone() } else { app.project.alternative.clone() };
        m.check(true, true, &cur, "");
        if let Some(p) = app.path.clone() {
            for a in alternatives(&p) {
                if a != cur && m.item(true, &a, "") {
                    app.switch_alternative(&a);
                }
            }
        }
    });
    m.sub(true, tx("Gestione progetti", "Project Management"), |m| {
        if m.item(true, tx("Ripulisci…", "Clean Up…"), "") {
            app.pm.cleanup = Some(Cleanup { unused_audio: true, backups: false, files: None });
        }
        if m.item(true, tx("Consolida…", "Consolidate…"), "") {
            app.consolidate_project();
        }
        if m.item(true, tx("Rinomina…", "Rename…"), "") {
            app.pm.rename_project = Some(app.project.name.clone());
        }
        if m.item(true, tx("Mostra in Esplora file…", "Show in File Explorer…"), "") {
            // Progetto non salvato: si apre la cartella dell'utente.
            let p = app.path.clone().unwrap_or_else(|| PathBuf::from(std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_else(|_| ".".into())));
            reveal_in_explorer(Some(&p));
        }
    });
    m.sub(true, tx("Impostazioni progetto", "Project Settings"), |m| {
        if m.cmd(app, true, tx("Generali…", "General…"), crate::keys::Action::ProjectSettings) {
            app.pm.settings = true;
            app.pm.settings_tab = 0;
        }
        // Ordine di Logic.
        for (k, l) in [
            (3u8, tx("Audio…", "Audio…")),
            (1, tx("Registrazione…", "Recording…")),
            (6, tx("Ritmo smart…", "Smart Tempo…")),
            (2, "MIDI…"),
            (TAB_SCORE, tx("Partitura…", "Score…")),
            (crate::movie::TAB_MOVIE, tx("Filmato…", "Movie…")),
            (5, tx("Sincronizzazione…", "Synchronization…")),
            (TAB_METRONOME, tx("Metronomo…", "Metronome…")),
            (crate::projprefs::TAB_TUNING, tx("Accordatura…", "Tuning…")),
            (4, tx("Risorse…", "Assets…")),
        ] {
            if m.item(true, l, "") {
                if k == TAB_SCORE {
                    app.show_score_settings = true;
                } else {
                    app.pm.settings = true;
                    app.pm.settings_tab = k;
                }
            }
        }
        m.sep();
        if m.item(true, tx("Impostazioni progetto Importazione…", "Import Project Settings…"), "") {
            app.import_project_settings_dialog();
        }
    });
}

/// Nuovo progetto predefinito con due tracce (usato all'avvio senza progetto).
pub fn default_project() -> Project {
    let mut p = Project::default();
    p.add_track(InstrumentKind::Drums);
    p.add_track(InstrumentKind::Synth);
    p
}

/// Riquadro del Project Chooser (icona originale disegnata + nome sotto, evidenziato se scelto).
fn tile(ui: &mut egui::Ui, selected: bool, name: &str, kind: u8, enabled: bool) -> egui::Response {
    tile_ex(ui, selected, name, kind, enabled, enabled)
}

/// Come `tile`, con il clic gestito altrove (`clickable` falso) senza aspetto disattivato.
fn tile_ex(ui: &mut egui::Ui, selected: bool, name: &str, kind: u8, enabled: bool, clickable: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(170.0, 140.0), if clickable { egui::Sense::click() } else { egui::Sense::hover() });
    let p = ui.painter();
    let img = egui::Rect::from_min_size(rect.min + egui::vec2(10.0, 4.0), egui::vec2(150.0, 98.0));
    p.rect_filled(img, 6.0, Color32::from_gray(if enabled { 110 } else { 80 }));
    if selected {
        p.rect_stroke(img.expand(2.0), 7.0, egui::Stroke::new(2.5, theme::ACCENT), egui::StrokeKind::Outside);
    }
    let w = Color32::from_gray(245);
    let c = img.center();
    match kind {
        0 => {
            // Tracce stilizzate (rettangoli) con il segno +.
            for (i, row) in [[34.0, 54.0], [54.0, 30.0], [70.0, 0.0]].iter().enumerate() {
                let y = img.top() + 22.0 + i as f32 * 20.0;
                let mut x = img.left() + 28.0;
                for wdt in row.iter().filter(|w| **w > 0.0) {
                    p.rect_filled(egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(*wdt, 14.0)), 3.0, w);
                    x += wdt + 6.0;
                }
            }
        }
        1 => {
            for i in 0..4 {
                for j in 0..3 {
                    p.rect_filled(egui::Rect::from_center_size(c + egui::vec2((i as f32 - 1.5) * 20.0, (j as f32 - 1.0) * 20.0), egui::vec2(15.0, 15.0)), 3.0, w);
                }
            }
        }
        _ => {
            p.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(60.0, 44.0)), 4.0, egui::Stroke::new(2.0, w), egui::StrokeKind::Middle);
            p.line_segment([c + egui::vec2(-22.0, -8.0), c + egui::vec2(22.0, -8.0)], egui::Stroke::new(2.0, w));
            p.line_segment([c + egui::vec2(-22.0, 4.0), c + egui::vec2(12.0, 4.0)], egui::Stroke::new(2.0, w));
        }
    }
    if kind <= 1 {
        let pc = img.right_bottom() - egui::vec2(24.0, 24.0);
        p.circle_filled(pc, 14.0, Color32::from_gray(150));
        p.line_segment([pc + egui::vec2(-7.0, 0.0), pc + egui::vec2(7.0, 0.0)], egui::Stroke::new(2.2, w));
        p.line_segment([pc + egui::vec2(0.0, -7.0), pc + egui::vec2(0.0, 7.0)], egui::Stroke::new(2.2, w));
    }
    let label_c = egui::pos2(rect.center().x, rect.bottom() - 22.0);
    let font = egui::FontId::proportional(13.0);
    if selected {
        let g = ui.fonts_mut(|f| f.layout_no_wrap(name.to_string(), font.clone(), Color32::WHITE));
        ui.painter().rect_filled(egui::Rect::from_center_size(label_c, g.size() + egui::vec2(12.0, 4.0)), 4.0, theme::ACCENT);
    }
    ui.painter().text(label_c, egui::Align2::CENTER_CENTER, name, font, if enabled { theme::TEXT } else { theme::TEXT_DIM });
    resp
}

/// Frequenze fotogrammi SMPTE di Logic (Impostazioni progetto > Sincronizzazione).
pub const FRAME_RATES: [f32; 8] = [23.976, 24.0, 25.0, 29.97, 30.0, 50.0, 59.94, 60.0];

/// Campo con le frecce ∨ valore ∧ di Logic (Ritmo, Metro): clic sulle frecce o trascinamento verticale.
fn stepper(ui: &mut egui::Ui, id: &str, text: &str, mut step: impl FnMut(i32)) {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(78.0, 20.0), egui::Sense::click_and_drag());
        let p = ui.painter();
    p.rect_filled(r, 4.0, Color32::from_gray(52));
    p.text(r.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(12.5), theme::TEXT);
    let l = egui::Rect::from_min_size(r.min, egui::vec2(18.0, r.height()));
    let rr = egui::Rect::from_min_size(egui::pos2(r.right() - 18.0, r.top()), egui::vec2(18.0, r.height()));
    let st = egui::Stroke::new(1.2, theme::TEXT_DIM);
    let (a, b) = (l.center(), rr.center());
    p.line_segment([a + egui::vec2(-3.0, -1.5), a + egui::vec2(0.0, 1.5)], st);
    p.line_segment([a + egui::vec2(0.0, 1.5), a + egui::vec2(3.0, -1.5)], st);
    p.line_segment([b + egui::vec2(-3.0, 1.5), b + egui::vec2(0.0, -1.5)], st);
    p.line_segment([b + egui::vec2(0.0, -1.5), b + egui::vec2(3.0, 1.5)], st);
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if l.contains(pos) {
                step(-1);
            } else if rr.contains(pos) {
                step(1);
            }
        }
    }
    if resp.dragged() {
        let acc = ui.data_mut(|d| {
            let a = d.get_temp_mut_or(egui::Id::new(id), 0.0f32);
            *a -= resp.drag_delta().y;
            let n = (*a / 4.0).trunc();
            *a -= n * 4.0;
            n as i32
        });
        if acc != 0 {
            step(acc);
        }
    }
}

/// "48", "44,1": frequenza in kHz come nel menu di Logic.
fn khz(sr: u32) -> String {
    let k = sr as f32 / 1000.0;
    if (k - k.round()).abs() < 0.01 { format!("{}", k as u32) } else { format!("{k:.1}").replace('.', if !engine::lang::english() { "," } else { "." }) }
}

/// "Do Maggiore", "La minore" (EN "C Major").
pub fn key_label(root: u8, minor: bool) -> String {
    const IT: [&str; 12] = ["Do", "Do#", "Re", "Mib", "Mi", "Fa", "Fa#", "Sol", "Lab", "La", "Sib", "Si"];
    const EN: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
    let n = if !engine::lang::english() { IT[(root % 12) as usize] } else { EN[(root % 12) as usize] };
    format!("{n} {}", if minor { tx("minore", "Minor") } else { tx("Maggiore", "Major") })
}

/// Menu Dispositivo di ingresso/uscita (B-060): Impostazione di sistema, separatore, dispositivi
/// presenti; il dispositivo scelto ma assente compare tra parentesi con la spunta. Restituisce la scelta.
pub fn device_menu(ui: &mut egui::Ui, id: &str, devices: &[String], cur: &Option<String>, available: bool) -> Option<Option<String>> {
    let name = cur.clone().unwrap_or_else(|| tx("Impostazione di sistema", "System Setting").into());
    let missing = !available || cur.as_ref().is_some_and(|c| !devices.contains(c));
    let shown = if missing { format!("({name})") } else { name };
    let mut out = None;
    egui::ComboBox::from_id_salt(id).width(190.0).selected_text(shown.clone()).show_ui(ui, |ui| {
        if crate::theme::sel_label(ui, cur.is_none() && !missing, tx("Impostazione di sistema", "System Setting")).clicked() {
            out = Some(None);
        }
        for d in devices {
            if crate::theme::sel_label(ui, cur.as_ref() == Some(d), d).clicked() {
                out = Some(Some(d.clone()));
            }
        }
        if missing {
            let _ = crate::theme::sel_label(ui, true, &shown);
        }
    });
    out
}

/// Etichetta del dispositivo di uscita: tra parentesi se non disponibile (B-060).
pub fn out_device_label(app: &SonoraApp) -> String {
    if app.audio.has_output() {
        app.audio.device_name.clone()
    } else {
        format!("({})", app.audio_prefs.output.clone().unwrap_or_else(|| tx("Impostazione di sistema", "System Setting").into()))
    }
}

pub fn fps_label(f: f32) -> String {
    if (f - f.round()).abs() < 0.001 { format!("{} fps", f as u32) } else { format!("{f:.3} fps").replace(".000", "").replace("29.970", "29.97").replace("59.940", "59.94") }
}

/// Stato di un progetto nuovo come in Logic (ax/finestre/base_principale_1440x900_IT.json):
/// «Clic metronomo» attivo (dialogo_crea_nuova_traccia_*_IT.json: Precount spento finché non si
/// crea una traccia audio, vedi newtrack).
pub fn new_project_defaults(p: &mut Project) {
    p.metronome = true;
}

#[cfg(test)]
mod chooser_tests {
    use super::*;

    /// Misure AX: finestra 1042 × 626 (Recenti, Dettagli chiusi) e 1042 × 932 con i Dettagli.
    #[test]
    fn misure_e_valori_come_ax() {
        let mut c = Chooser::default();
        assert_eq!(chooser_height(&c), CH_H);
        c.details = true;
        assert_eq!(chooser_height(&c), CH_H_DETAILS);
        c.tab = 1;
        assert_eq!(chooser_height(&c), CH_H, "Recenti non ha Dettagli");
        // AX: Ritmo 120 (40…250), Armatura «C Maggiore», Metro 4/4, 25 fps, griglia musicale accesa,
        // Flex spento, formato surround 5.1 (ITU 775).
        let c = Chooser::default();
        assert_eq!((c.bpm, c.beats, c.unit, c.frame_rate, c.musical_grid, c.flex_imported), (120.0, 4, 4, 25.0, true, false));
        assert_eq!(chooser_key_label(c.key_root, c.key_minor), "C Maggiore");
        assert_eq!(c.sur_format.name(), "5.1 (ITU 775)");
    }

    /// La finestra modale si disegna centrata a 1042 × h e Annulla (Esc) la chiude; i Dettagli
    /// cambiano l'altezza.
    #[test]
    fn finestra_centrata_e_dettagli() {
        let mut app = crate::menumodel::parity::base_app();
        app.startup = false;
        app.pm.chooser = Some(Chooser::default());
        let ctx = egui::Context::default();
        let raw = || egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0))), ..Default::default() };
        ctx.run_ui(raw(), |ui| chooser(&mut app, ui.ctx())).textures_delta.clear();
        let r = ctx.memory(|m| m.area_rect(egui::Id::new("project_chooser_area"))).unwrap();
        assert_eq!((r.left(), r.top(), r.width(), r.height()), (199.0, 137.0, CH_W, CH_H));
        app.pm.chooser.as_mut().unwrap().details = true;
        ctx.run_ui(raw(), |ui| chooser(&mut app, ui.ctx())).textures_delta.clear();
        ctx.run_ui(raw(), |ui| chooser(&mut app, ui.ctx())).textures_delta.clear();
        let r = ctx.memory(|m| m.area_rect(egui::Id::new("project_chooser_area"))).unwrap();
        assert_eq!(r.height(), CH_H_DETAILS);
        let mut ev = raw();
        ev.events.push(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
        ctx.run_ui(ev, |ui| chooser(&mut app, ui.ctx())).textures_delta.clear();
        assert!(app.pm.chooser.is_none());
    }
}
