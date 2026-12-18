//! File audio del progetto: decodifica in background, cache, forme d'onda,
//! invio al motore e copia nella cartella del progetto al salvataggio.

use crate::audio::Audio;
use engine::{AudioData, AudioFileRef, Command, Project};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// Fotogrammi per punto della forma d'onda.
pub const PEAK_BUCKET: usize = 256;

/// Estensioni importabili.
pub const EXTENSIONS: &[&str] = &["wav", "wave", "mp3", "flac", "ogg", "oga", "aif", "aiff", "aifc", "m4a", "aac", "caf", "mp4"];

pub struct Loaded {
    pub data: Arc<AudioData>,
    pub peaks: Arc<Vec<(f32, f32)>>,
}

type Decoded = (u64, Result<Loaded, String>);

/// Risultati dei lavori in background (elaborazioni Flex e analisi).
enum Job {
    Derived(u64, Arc<AudioData>),
    Pitch(u64, Arc<(engine::flex::PitchTrack, Vec<engine::flex::PitchNote>)>),
    Transients(u64, Vec<usize>),
    Tempo(u64, Option<engine::flex::TempoEstimate>),
    Loop(u64, Option<engine::flex::LoopEstimate>),
}

/// Tutti i clip audio del progetto (regioni, take, alternative di traccia).
pub fn all_clips(project: &Project) -> Vec<&engine::AudioClip> {
    fn region<'a>(r: &'a engine::Region, v: &mut Vec<&'a engine::AudioClip>) {
        v.extend(r.clips());
        // Contenuto delle cartelle.
        if let Some(f) = &r.folder {
            for l in &f.lanes {
                for x in &l.regions {
                    region(x, v);
                }
            }
        }
    }
    let mut v = Vec::new();
    // Tracce del livello visualizzato e dei livelli superiori (cartelle aperte).
    let outer = project.folder_stack.iter().flat_map(|f| f.outer.iter());
    for t in project.tracks.iter().chain(outer) {
        let alt = t.alternatives.iter().flat_map(|a| a.regions.iter());
        for r in t.regions.iter().chain(alt) {
            region(r, &mut v);
        }
    }
    v
}

/// File usati dal progetto (regioni, take, alternative, tracce congelate).
pub fn used_files(project: &Project) -> HashSet<u64> {
    let mut s: HashSet<u64> = all_clips(project).iter().map(|c| c.file).collect();
    s.extend(project.tracks.iter().filter_map(|t| t.frozen));
    s
}

pub struct AudioPool {
    pub files: HashMap<u64, Loaded>,
    pub errors: HashMap<u64, String>,
    pending: HashSet<u64>,
    /// File già inviati al motore attuale.
    sent: HashSet<u64>,
    tx: Sender<Decoded>,
    rx: Receiver<Decoded>,
    /// Audio elaborato (Flex Time/Pitch), per chiave di rendering.
    pub derived: HashMap<u64, Arc<AudioData>>,
    derived_pending: HashSet<u64>,
    /// Note rilevate per il Flex Pitch, per file.
    pub pitch: HashMap<u64, Arc<(engine::flex::PitchTrack, Vec<engine::flex::PitchNote>)>>,
    pub transients: HashMap<u64, Vec<usize>>,
    transients_pending: HashSet<u64>,
    pitch_pending: HashSet<u64>,
    /// Tempo rilevato (Smart Tempo), per file.
    pub tempo: HashMap<u64, Option<engine::flex::TempoEstimate>>,
    tempo_pending: HashSet<u64>,
    /// Rilevamento loop all'importazione, per file.
    pub loops: HashMap<u64, Option<engine::flex::LoopEstimate>>,
    loops_pending: HashSet<u64>,
    job_tx: Sender<Job>,
    job_rx: Receiver<Job>,
}

impl Default for AudioPool {
    fn default() -> Self {
        let (tx, rx) = channel();
        let (job_tx, job_rx) = channel();
        AudioPool {
            files: HashMap::new(),
            errors: HashMap::new(),
            pending: HashSet::new(),
            sent: HashSet::new(),
            tx,
            rx,
            derived: HashMap::new(),
            derived_pending: HashSet::new(),
            pitch: HashMap::new(),
            transients: HashMap::new(),
            transients_pending: HashSet::new(),
            pitch_pending: HashSet::new(),
            tempo: HashMap::new(),
            tempo_pending: HashSet::new(),
            loops: HashMap::new(),
            loops_pending: HashSet::new(),
            job_tx,
            job_rx,
        }
    }
}

pub fn is_audio_path(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Percorso assoluto di un file del progetto (i percorsi relativi partono dalla cartella del progetto).
pub fn resolve(path: &str, project_path: Option<&Path>) -> PathBuf {
    let p = PathBuf::from(path);
    if p.is_absolute() {
        return p;
    }
    match project_path.and_then(|f| f.parent()) {
        Some(dir) => dir.join(p),
        None => p,
    }
}

fn load(path: &Path) -> Result<Loaded, String> {
    let data = engine::audiofile::decode_file(path)?;
    let peaks = data.peaks(PEAK_BUCKET);
    Ok(Loaded { data: Arc::new(data), peaks: Arc::new(peaks) })
}

impl AudioPool {
    /// Aggiunge al pool un file già decodificato (importazione o registrazione).
    pub fn insert(&mut self, id: u64, data: AudioData) {
        let peaks = data.peaks(PEAK_BUCKET);
        self.files.insert(id, Loaded { data: Arc::new(data), peaks: Arc::new(peaks) });
        self.errors.remove(&id);
        self.sent.remove(&id);
    }

    /// Decodifica subito un file e restituisce il riferimento da aggiungere al progetto.
    pub fn import(&mut self, project: &mut Project, path: &Path) -> Result<AudioFileRef, String> {
        let l = load(path)?;
        let id = project.alloc_id();
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Audio".into());
        let r = AudioFileRef { id, path: path.to_string_lossy().into_owned(), name, sample_rate: l.data.sample_rate, channels: l.data.channels.len() as u16, frames: l.data.frames() as u64 };
        self.files.insert(id, l);
        project.audio_files.push(r.clone());
        Ok(r)
    }

    /// Il motore audio è stato ricreato: tutti i file vanno inviati di nuovo.
    pub fn engine_restarted(&mut self) {
        self.sent.clear();
    }

    /// Avvia la lettura dei file mancanti, raccoglie quelli pronti e li invia al motore.
    pub fn sync(&mut self, project: &Project, project_path: Option<&Path>, audio: &Audio) -> Option<String> {
        let mut msg = None;
        while let Ok((id, res)) = self.rx.try_recv() {
            self.pending.remove(&id);
            match res {
                Ok(l) => {
                    self.files.insert(id, l);
                    self.errors.remove(&id);
                }
                Err(e) => {
                    let name = project.audio_file(id).map(|f| f.name.clone()).unwrap_or_default();
                    msg = Some(engine::tf!("File audio «{name}» non disponibile: {e}", "Audio file “{name}” not available: {e}"));
                    self.errors.insert(id, e);
                }
            }
        }
        for f in &project.audio_files {
            if self.files.contains_key(&f.id) || self.pending.contains(&f.id) || self.errors.contains_key(&f.id) {
                continue;
            }
            self.pending.insert(f.id);
            let path = resolve(&f.path, project_path);
            let tx = self.tx.clone();
            let id = f.id;
            std::thread::spawn(move || {
                let res = if path.exists() { load(&path) } else { Err(engine::tf!("file non trovato: {}", "file not found: {}", path.display())) };
                let _ = tx.send((id, res));
            });
        }
        for (id, l) in &self.files {
            if !self.sent.contains(id) {
                audio.send(Command::SetAudio { id: *id, data: Some(l.data.clone()) });
                self.sent.insert(*id);
            }
        }
        // Lavori in background terminati.
        while let Ok(j) = self.job_rx.try_recv() {
            match j {
                Job::Derived(k, d) => {
                    self.derived_pending.remove(&k);
                    self.derived.insert(k, d);
                    self.sent.remove(&k);
                }
                Job::Pitch(f, notes) => {
                    self.pitch_pending.remove(&f);
                    self.pitch.insert(f, notes);
                }
                Job::Transients(f, t) => {
                    self.transients_pending.remove(&f);
                    self.transients.insert(f, t);
                }
                Job::Tempo(f, t) => {
                    self.tempo_pending.remove(&f);
                    self.tempo.insert(f, t);
                }
                Job::Loop(f, l) => {
                    self.loops_pending.remove(&f);
                    self.loops.insert(f, l);
                }
            }
        }
        // Elaborazioni Flex richieste dal progetto.
        // Stessa vista del motore (cartelle, Flex della traccia).
        let view;
        let src_proj = if project.needs_engine_view() {
            view = project.engine_view();
            &view
        } else {
            project
        };
        let clips: Vec<engine::AudioClip> = all_clips(src_proj).into_iter().filter(|c| c.is_flexed()).cloned().collect();
        let wanted: HashSet<u64> = clips.iter().map(|c| c.render_key()).collect();
        for c in clips {
            let key = c.render_key();
            if self.derived.contains_key(&key) || self.derived_pending.contains(&key) {
                continue;
            }
            let Some(src) = self.files.get(&c.file).map(|l| l.data.clone()) else { continue };
            self.derived_pending.insert(key);
            let tx = self.job_tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Job::Derived(key, Arc::new(process_flex(&src, &c))));
            });
        }
        for (k, d) in &self.derived {
            if !self.sent.contains(k) {
                audio.send(Command::SetAudio { id: *k, data: Some(d.clone()) });
                self.sent.insert(*k);
            }
        }
        // Le versioni elaborate non più usate vengono liberate (resta un po' di cache per l'annulla).
        if self.derived.len() > 24 {
            let old: Vec<u64> = self.derived.keys().filter(|k| !wanted.contains(k)).copied().collect();
            for k in old {
                self.derived.remove(&k);
                self.sent.remove(&k);
                audio.send(Command::SetAudio { id: k, data: None });
            }
        }
        msg
    }

    /// Elaborazioni Flex ancora in corso.
    pub fn flex_busy(&self) -> usize {
        self.derived_pending.len()
    }

    /// Chiede l'analisi delle note (Flex Pitch) di un file; `None` finché non è pronta.
    pub fn request_pitch(&mut self, file: u64) -> Option<Arc<(engine::flex::PitchTrack, Vec<engine::flex::PitchNote>)>> {
        if !self.pitch.contains_key(&file) && !self.pitch_pending.contains(&file) {
            if let Some(d) = self.files.get(&file).map(|l| l.data.clone()) {
                self.pitch_pending.insert(file);
                let tx = self.job_tx.clone();
                std::thread::spawn(move || {
                    let m = engine::flex::mono(&d);
                    let t = engine::flex::detect_pitch(&m, d.sample_rate);
                    let notes = engine::flex::segment_notes(&t, 70.0, d.sample_rate);
                    let _ = tx.send(Job::Pitch(file, Arc::new((t, notes))));
                });
            }
        }
        self.pitch.get(&file).cloned()
    }

    /// Attacchi di un file (marcatori Flex); `None` finché l'analisi non è pronta.
    pub fn request_transients(&mut self, file: u64) -> Option<&Vec<usize>> {
        if !self.transients.contains_key(&file) && !self.transients_pending.contains(&file) {
            if let Some(d) = self.files.get(&file).map(|l| l.data.clone()) {
                self.transients_pending.insert(file);
                let tx = self.job_tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Job::Transients(file, engine::flex::detect_transients(&d)));
                });
            }
        }
        self.transients.get(&file)
    }

    /// Chiede il rilevamento del tempo di un file (Smart Tempo).
    pub fn request_tempo(&mut self, file: u64) -> Option<Option<engine::flex::TempoEstimate>> {
        if !self.tempo.contains_key(&file) && !self.tempo_pending.contains(&file) {
            if let Some(d) = self.files.get(&file).map(|l| l.data.clone()) {
                self.tempo_pending.insert(file);
                let tx = self.job_tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Job::Tempo(file, engine::flex::detect_tempo(&d)));
                });
            }
        }
        self.tempo.get(&file).copied()
    }

    /// Chiede il rilevamento loop di un file importato; `None` finché non è pronto.
    pub fn request_loop(&mut self, file: u64) -> Option<Option<engine::flex::LoopEstimate>> {
        if !self.loops.contains_key(&file) && !self.loops_pending.contains(&file) {
            if let Some(d) = self.files.get(&file).map(|l| l.data.clone()) {
                self.loops_pending.insert(file);
                let tx = self.job_tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Job::Loop(file, engine::flex::detect_loop(&d)));
                });
            }
        }
        self.loops.get(&file).copied()
    }

    /// Riprova a leggere i file non trovati (es. dopo averli ricopiati).
    pub fn retry_missing(&mut self) {
        self.errors.clear();
    }

    /// Dati per il rendering offline (esportazione).
    pub fn render_list(&self, project: &Project) -> Vec<(u64, Arc<AudioData>)> {
        let mut v: Vec<(u64, Arc<AudioData>)> = project.audio_files.iter().filter_map(|f| self.files.get(&f.id).map(|l| (f.id, l.data.clone()))).collect();
        v.extend(self.derived.iter().map(|(k, d)| (*k, d.clone())));
        v
    }

    /// Libera i file non più usati da nessuna regione, né nell'annulla (chiamata al cambio di progetto).
    pub fn clear(&mut self, audio: &Audio) {
        for id in self.files.keys() {
            audio.send(Command::SetAudio { id: *id, data: None });
        }
        for id in self.derived.keys() {
            audio.send(Command::SetAudio { id: *id, data: None });
        }
        self.files.clear();
        self.errors.clear();
        self.pending.clear();
        self.sent.clear();
        self.derived.clear();
        self.pitch.clear();
        self.tempo.clear();
        self.transients.clear();
    }
}

/// Versione elaborata di un file per un clip: Flex Pitch per nota, trasposizione, poi Flex Time.
pub fn process_flex(src: &AudioData, c: &engine::AudioClip) -> AudioData {
    use engine::flex::FlexMode;
    let mut d = src.clone();
    // Al contrario: la porzione usata dalla regione si capovolge sul posto (le posizioni restano).
    if c.reverse {
        let a = (c.offset as usize).min(d.frames());
        let b = (c.offset + c.frames).min(d.frames() as u64) as usize;
        for ch in &mut d.channels {
            ch[a..b].reverse();
        }
    }
    // Flex Pitch (PSOLA: mantiene le formanti) per le note modificate, la correzione dell'intonazione
    // e, in modalità Monofonica, anche la trasposizione della regione.
    let edits: Vec<engine::flex::NoteEdit> = c
        .flex_notes
        .iter()
        .filter(|n| !n.is_neutral())
        .map(|n| engine::flex::NoteEdit { start: n.start as usize, end: n.end as usize, cents: n.cents, drift: n.drift, drift_end: n.end_drift(), vibrato: n.vibrato, gain_db: n.gain_db, formant: n.formant })
        .collect();
    let mono = matches!(c.flex_mode, FlexMode::Monophonic | FlexMode::Pitch);
    let psola_cents = if mono { c.pitch_cents } else { 0.0 };
    let fp = &c.flex_params;
    let pitch_params = c.flex_mode == FlexMode::Pitch && (fp.formant_shift.abs() > 0.5 || fp.formant_track > 0.0) || c.pitch_scale.is_some() && c.pitch_correction > 1e-3;
    if !edits.is_empty() || c.pitch_correction > 1e-3 || psola_cents.abs() > 0.5 || pitch_params {
        let opts = engine::flex::PitchOpts {
            correction: c.pitch_correction,
            global_cents: psola_cents,
            scale: c.pitch_scale,
            formant_shift: if c.flex_mode == FlexMode::Pitch { fp.formant_shift } else { 0.0 },
            formant_track: if c.flex_mode == FlexMode::Pitch { fp.formant_track } else { 0.0 },
            process_unvoiced: c.flex_mode == FlexMode::Pitch && fp.formants == engine::flex::Formants::ProcessAlways,
            cuts: c.pitch_cuts.clone(),
            merges: c.pitch_merges.clone(),
        };
        d = engine::flex::psola_opts(&d, &edits, &opts);
    }
    if !mono && c.pitch_cents.abs() > 0.5 && c.flex_mode != FlexMode::Speed {
        d = engine::flex::pitch_shift(&d, c.pitch_cents as f64);
    }
    // Flex Time: marcatori e durata, con l'algoritmo della modalità scelta.
    if (c.stretch - 1.0).abs() > 1e-6 || !c.flex_markers.is_empty() {
        let anchors: Vec<(usize, f64)> = c.anchors().iter().map(|a| (a.0 as usize, a.1)).collect();
        d = engine::flex::time_map_p(&d, &anchors, c.stretch, c.flex_mode, &c.flex_params);
    }
    d
}

/// Cartella dei file audio accanto al progetto, come la cartella "Audio Files" di un progetto.
pub fn audio_dir(project_file: &Path) -> PathBuf {
    let stem = project_file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Sonora".into());
    project_file.with_file_name(format!("{stem} - Audio Files"))
}

/// Copia nella cartella del progetto i file che si trovano altrove e rende i percorsi relativi.
/// I file non usati da nessuna regione vengono tolti dall'elenco.
pub fn consolidate(project: &mut Project, old_path: Option<&Path>, new_path: &Path) -> Result<(), String> {
    let used = used_files(project);
    project.audio_files.retain(|f| used.contains(&f.id));
    if project.audio_files.is_empty() {
        return Ok(());
    }
    let dir = audio_dir(new_path);
    let rel_dir = dir.file_name().map(PathBuf::from).unwrap_or_default();
    let mut taken: HashSet<String> = HashSet::new();
    for f in &project.audio_files {
        let src = resolve(&f.path, old_path);
        if src.parent() == Some(dir.as_path()) {
            if let Some(n) = src.file_name() {
                taken.insert(n.to_string_lossy().to_lowercase());
            }
        }
    }
    for f in &mut project.audio_files {
        let src = resolve(&f.path, old_path);
        if src.parent() == Some(dir.as_path()) {
            let name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            f.path = rel_dir.join(name).to_string_lossy().into_owned();
            continue;
        }
        if !src.exists() {
            continue; // resta il percorso originale: il file mancante viene segnalato all'apertura
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let ext = src.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "wav".into());
        let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Audio".into());
        let mut name = format!("{stem}.{ext}");
        let mut n = 2;
        while taken.contains(&name.to_lowercase()) || dir.join(&name).exists() {
            name = format!("{stem} {n}.{ext}");
            n += 1;
        }
        let dst = dir.join(&name);
        std::fs::copy(&src, &dst).map_err(|e| engine::tf!("copia di {} non riuscita: {e}", "couldn't copy {}: {e}", src.display()))?;
        taken.insert(name.to_lowercase());
        f.path = rel_dir.join(&name).to_string_lossy().into_owned();
        // Le registrazioni temporanee vengono spostate, non lasciate in giro.
        if src.starts_with(temp_rec_dir()) {
            let _ = std::fs::remove_file(&src);
        }
    }
    Ok(())
}

/// Cartella delle registrazioni di un progetto non ancora salvato.
pub fn temp_rec_dir() -> PathBuf {
    std::env::temp_dir().join("Sonora Recordings")
}

/// Cartella dove scrivere una nuova registrazione.
pub fn record_dir(project_file: Option<&Path>) -> PathBuf {
    match project_file {
        Some(p) => audio_dir(p),
        None => temp_rec_dir(),
    }
}
