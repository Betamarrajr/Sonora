//! Libreria loop di Sonora, equivalente degli Apple Loops con i loop dell'utente:
//! - loop con etichette (tempo, tonalità, scala, metro, genere, strumento, stati d'animo), creati con
//!   "Aggiungi regione alla libreria loop" e salvati in %APPDATA%\Sonora\Loops;
//! - loop senza tag (cartelle aggiunte e "Untagged Loops"): tempo dal nome o rilevato;
//! - anteprima nel tempo e nella tonalità del progetto, aggiunta al progetto che segue tempo e tonalità.
//!
//! I loop e i contenuti di Apple non sono usati: i loop di Sonora sono nella parte Extra.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText};
use engine::lang::tx;
use engine::{AudioClip, AudioData, InstrumentKind, Note, PPQ, Region};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

/// Tipi di loop (i colori come in Logic: blu audio, verde MIDI).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoopKind {
    #[default]
    Audio,
    Midi,
    Pattern,
    SessionPlayer,
}

impl LoopKind {
    pub fn label(self) -> &'static str {
        match self {
            LoopKind::Audio => tx("Loop audio", "Audio Loops"),
            LoopKind::Midi => tx("Loop MIDI", "MIDI Loops"),
            LoopKind::Pattern => tx("Loop pattern", "Pattern Loops"),
            LoopKind::SessionPlayer => tx("Loop Session Player", "Session Player Loops"),
        }
    }
    pub fn color(self) -> egui::Color32 {
        match self {
            LoopKind::Audio => egui::Color32::from_rgb(0x4a, 0x90, 0xe2),
            LoopKind::Midi => egui::Color32::from_rgb(0x5c, 0xc0, 0x5c),
            LoopKind::Pattern => egui::Color32::from_rgb(0x9b, 0x6c, 0xe0),
            LoopKind::SessionPlayer => egui::Color32::from_rgb(0xe8, 0xc2, 0x3a),
        }
    }
}

/// Scala del loop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoopScale {
    #[default]
    Major,
    Minor,
    Neither,
    Both,
}

impl LoopScale {
    pub const ALL: [LoopScale; 4] = [LoopScale::Major, LoopScale::Minor, LoopScale::Neither, LoopScale::Both];
    pub fn label(self) -> &'static str {
        match self {
            LoopScale::Major => tx("Maggiore", "Major"),
            LoopScale::Minor => tx("Minore", "Minor"),
            LoopScale::Neither => tx("Nessuna", "Neither"),
            LoopScale::Both => tx("Entrambe", "Both"),
        }
    }
}

/// Un loop della libreria.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LoopEntry {
    pub path: PathBuf,
    pub name: String,
    #[serde(default)]
    pub kind: LoopKind,
    #[serde(default)]
    pub one_shot: bool,
    /// Durata in battiti (unità del metro).
    #[serde(default)]
    pub beats: u32,
    #[serde(default)]
    pub tempo: f64,
    /// Tonica 0–11 (None = senza tonalità).
    #[serde(default)]
    pub key: Option<u8>,
    #[serde(default)]
    pub scale: LoopScale,
    #[serde(default = "four_four")]
    pub sig: (u32, u32),
    #[serde(default)]
    pub genre: String,
    #[serde(default)]
    pub instrument: String,
    #[serde(default)]
    pub moods: Vec<String>,
    #[serde(default)]
    pub favorite: bool,
    /// Loop senza tag (tempo ricavato dal nome o rilevato).
    #[serde(default)]
    pub untagged: bool,
    #[serde(default)]
    pub secs: f64,
    /// Cartella di provenienza (per il menu Pacchetti di suoni).
    #[serde(default)]
    pub pack: String,
}

fn four_four() -> (u32, u32) {
    (4, 4)
}

// ---------------------------------------------------------------- parole chiave

/// Generi (id, italiano, inglese) nell'ordine della griglia di Logic (s4_041).
pub const GENRES: &[(&str, &str, &str)] = &[
    ("rock", "Rock/Blues", "Rock/Blues"),
    ("electronic", "Elettronica", "Electronic"),
    ("experimental", "Sperimentale", "Experimental"),
    ("orchestral", "Orchestrale", "Orchestral"),
    ("country", "Country", "Country/Folk"),
    ("house", "House", "House"),
    ("hiphop", "Hip Hop", "Hip Hop"),
    ("cinematic", "Cinema", "Cinematic"),
    ("jazz", "Jazz", "Jazz"),
    ("urban", "Metropolitano", "Urban"),
    ("other", "Altro genere", "Other Genre"),
    ("world", "World", "World/Ethnic"),
    ("funk", "Funk", "Funk"),
    ("deephouse", "Deep House", "Deep House"),
    ("vintagebreaks", "Ritmi vintage", "Vintage Breaks"),
    ("chinese", "Cinese tradizionale", "Traditional Chinese"),
    ("indie", "Indie", "Indie Disco"),
    ("electrohouse", "Electro House", "Electro House"),
    ("hiphoprnb", "Hip Hop/R&B", "Hip Hop/R&B"),
    ("dubstep", "Dubstep", "Dubstep"),
    ("chillwave", "Chillwave", "Chillwave"),
    ("techhouse", "Tech house", "Tech House"),
    ("modernrnb", "R&B moderno", "Modern RnB"),
    ("reggaeton", "Pop reggaeton", "Reggaeton Pop"),
    ("futurebass", "Future Bass", "Future Bass"),
    ("basshouse", "Bass House", "Bass House"),
    ("electropop", "Pop elettronico", "Electro Pop"),
    ("techno", "Techno", "Techno"),
];

/// Strumenti per categoria: (categoria, [(id, italiano, inglese)]).
pub const INSTRUMENTS: &[(&str, &str, &[(&str, &str, &str)])] = &[
    ("Percussioni", "Drums", &[("drums/kits", "Kit", "Kits"), ("drums/beats", "Ritmi", "Beats"), ("drums/percussion", "Percussioni", "Percussion"), ("drums/shaker", "Shaker", "Shaker"), ("drums/tambourine", "Tamburello", "Tambourine"), ("drums/conga", "Conga", "Conga")]),
    ("Basso", "Bass", &[("bass/electric", "Basso elettrico", "Electric Bass"), ("bass/acoustic", "Contrabbasso", "Upright Bass"), ("bass/synth", "Basso synth", "Synth Bass")]),
    ("Chitarre", "Guitars", &[("guitar/electric", "Chitarra elettrica", "Electric Guitar"), ("guitar/acoustic", "Chitarra acustica", "Acoustic Guitar"), ("guitar/slide", "Slide", "Slide Guitar")]),
    ("Tastiere", "Keyboards", &[("keys/piano", "Pianoforte", "Piano"), ("keys/epiano", "Piano elettrico", "Elec Piano"), ("keys/organ", "Organo", "Organ"), ("keys/clavinet", "Clavinet", "Clavinet"), ("keys/harpsichord", "Clavicembalo", "Harpsichord"), ("keys/synth", "Synth", "Synths")]),
    ("Archi", "Strings", &[("strings/violin", "Violino", "Violin"), ("strings/cello", "Violoncello", "Cello"), ("strings/ensemble", "Sezione archi", "String Ensemble")]),
    ("Fiati", "Horns/Wind", &[("horns/brass", "Ottoni", "Brass"), ("horns/sax", "Sassofono", "Saxophone"), ("horns/woodwind", "Legni", "Woodwind")]),
    ("Mallet", "Mallets", &[("mallets/vibes", "Vibrafono", "Vibes"), ("mallets/marimba", "Marimba", "Marimba"), ("mallets/bell", "Campane", "Bell")]),
    ("Voci", "Vocals", &[("vocals/male", "Voce maschile", "Male"), ("vocals/female", "Voce femminile", "Female"), ("vocals/choir", "Coro", "Choir")]),
    ("Texture", "Textures", &[("textures/pad", "Pad", "Pad"), ("textures/ambient", "Ambientale", "Ambient")]),
    ("Effetti sonori", "Sound Effects", &[("fx/riser", "Riser", "Riser"), ("fx/impact", "Impatto", "Impact"), ("fx/noise", "Rumore", "Noise")]),
    ("Altro", "Other Inst", &[("other/world", "Strumenti etnici", "World"), ("other/jingle", "Jingle", "Jingles"), ("other/misc", "Altro", "Other")]),
];

/// Descrittori a coppie (id, italiano, inglese) nell'ordine della griglia di Logic (s4_042).
pub const MOODS: &[[(&str, &str, &str); 2]] = &[
    [("single", "Singolo", "Single"), ("ensemble", "Ensemble", "Ensemble")],
    [("dry", "Semplice", "Dry"), ("processed", "Processato", "Processed")],
    [("clean", "Pulito", "Clean"), ("distorted", "Distorto", "Distorted")],
    [("grooving", "Grooving", "Grooving"), ("arrhythmic", "Aritmico", "Arrhythmic")],
    [("acoustic", "Acustica", "Acoustic"), ("electric", "Elettrico", "Electric")],
    [("melodic", "Melodico", "Melodic"), ("dissonant", "Dissonante", "Dissonant")],
    [("relaxed", "Rilassante", "Relaxed"), ("intense", "Intenso", "Intense")],
    [("part", "Parte", "Part"), ("fill", "Stacco", "Fill")],
    [("cheerful", "Allegro", "Cheerful"), ("dark", "Scuro", "Dark")],
];

/// Parole chiave «Strumento» della griglia di Logic (s4_040), riga per riga: (id, italiano, inglese).
/// Gli id delle categorie ("drums", "keys"…) valgono per tutti gli strumenti della categoria.
pub const INSTRUMENT_KW: &[(&str, &str, &str)] = &[
    ("drums", "Batteria", "All Drums"),
    ("keys/piano", "Piano", "Piano"),
    ("guitar", "Chitarre", "Guitars"),
    ("strings", "Archi", "Strings"),
    ("drums/kits", "Kit", "Kits"),
    ("keys/synth", "Sintetizzatori", "Synths"),
    ("guitar/acoustic", "Chitarra acustica", "Acoustic Guitar"),
    ("horns/woodwind", "Legni", "Woodwind"),
    ("drums/beats", "Battiti", "Beats"),
    ("keys/epiano", "Piano elett.", "Elec Piano"),
    ("guitar/electric", "Chitarra elettrica", "Electric Guitar"),
    ("horns/brass", "Ottoni", "Brass"),
    ("drums/percussion", "Percussione", "Percussion"),
    ("keys/organ", "Organo", "Organ"),
    ("guitar/slide", "Chitarra slide", "Slide Guitar"),
    ("vocals", "Voce", "Vocals"),
    ("drums/tambourine", "Tamburello basso", "Tambourine"),
    ("keys/harpsichord", "Clavicembalo", "Harpsichord"),
    ("bass", "Basso", "Bass"),
    ("fx/impact", "Impatti", "Impacts"),
    ("drums/shaker", "Shaker", "Shaker"),
    ("mallets", "Mallet", "Mallets"),
    ("bass/synth", "Basso sintetizzato", "Synth Bass"),
    ("fx", "Effetti sonori", "Sound Effects"),
    ("drums/conga", "Conga", "Conga"),
    ("mallets/vibes", "Vibrafono", "Vibes"),
    ("bass/electric", "Basso elettrico", "Electric Bass"),
    ("other/jingle", "Jingle", "Jingles"),
];


/// Nome mostrato di una parola chiave.
pub fn keyword_label(id: &str) -> String {
    if let Some(g) = GENRES.iter().find(|g| g.0 == id) {
        return tx(g.1, g.2).to_string();
    }
    for (_, _, list) in INSTRUMENTS {
        if let Some(i) = list.iter().find(|i| i.0 == id) {
            return tx(i.1, i.2).to_string();
        }
    }
    for pair in MOODS {
        if let Some(m) = pair.iter().find(|m| m.0 == id) {
            return tx(m.1, m.2).to_string();
        }
    }
    if let Some(k) = INSTRUMENT_KW.iter().find(|k| k.0 == id) {
        return tx(k.1, k.2).to_string();
    }
    id.to_string()
}

const KEYS_IT: [&str; 12] = ["Do", "Do#", "Re", "Mib", "Mi", "Fa", "Fa#", "Sol", "Lab", "La", "Sib", "Si"];
const KEYS_EN: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

pub fn key_label(k: u8) -> &'static str {
    tx(KEYS_IT[(k % 12) as usize], KEYS_EN[(k % 12) as usize])
}

// ---------------------------------------------------------------- cartelle e indice

fn base_dir() -> PathBuf {
    let base = std::env::var("APPDATA").or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config"))).unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Sonora")
}

/// Cartella dei loop dell'utente ("I miei loop").
pub fn user_loops_dir() -> PathBuf {
    base_dir().join("Loops")
}

/// Cartella dei loop senza tag.
pub fn untagged_dir() -> PathBuf {
    base_dir().join("Untagged Loops")
}

fn index_file() -> PathBuf {
    user_loops_dir().join("index.json")
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    loops: Vec<LoopEntry>,
    /// Cartelle aggiunte ai loop senza tag (alias, i file restano dove sono).
    #[serde(default)]
    untagged_folders: Vec<PathBuf>,
    /// Preferiti dei loop senza tag (per percorso).
    #[serde(default)]
    favorites: Vec<PathBuf>,
    #[serde(default)]
    recent_searches: Vec<String>,
}

fn load_index() -> Index {
    std::fs::read_to_string(index_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_index(i: &Index) {
    let _ = std::fs::create_dir_all(user_loops_dir());
    let _ = std::fs::write(index_file(), serde_json::to_string_pretty(i).unwrap_or_default());
}

fn is_loop_file(p: &Path) -> bool {
    crate::audiopool::is_audio_path(p) || p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mid") || e.eq_ignore_ascii_case("midi"))
}

fn list_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut v: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    v.sort();
    for p in v {
        if p.is_dir() {
            if depth > 0 {
                list_files(&p, depth - 1, out);
            }
        } else if is_loop_file(&p) {
            out.push(p);
        }
    }
}

/// Tempo scritto nel nome del file ("Batteria 120 bpm", "loop_95_Am").
pub fn bpm_from_name(name: &str) -> Option<f64> {
    crate::browser::bpm_from_name(name)
}

/// Tonalità scritta nel nome ("_Am", " C#m ", "in D").
pub fn key_from_name(name: &str) -> Option<(u8, bool)> {
    for tok in name.split(|c: char| c == '_' || c == ' ' || c == '-' || c == '.') {
        let t = tok.trim();
        if t.is_empty() || t.len() > 4 {
            continue;
        }
        let mut cs = t.chars();
        let Some(l) = cs.next() else { continue };
        let base = match l {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => continue,
        };
        let rest: String = cs.collect();
        let (acc, rest) = if let Some(r) = rest.strip_prefix('#') { (1i32, r) } else if let Some(r) = rest.strip_prefix('b') { (-1, r) } else { (0, rest.as_str()) };
        let minor = match rest {
            "" | "maj" | "M" => false,
            "m" | "min" => true,
            _ => continue,
        };
        return Some((((base + acc + 12) % 12) as u8, minor));
    }
    None
}

/// Stato della libreria nel browser.
#[derive(Default)]
pub struct LoopLibrary {
    pub loops: Vec<LoopEntry>,
    pub untagged_folders: Vec<PathBuf>,
    pub recent_searches: Vec<String>,
    pub scanning: bool,
    scan: Option<Receiver<Option<LoopEntry>>>,
    pub loaded: bool,
}

impl LoopLibrary {
    /// Rilegge l'indice e analizza in background i loop senza tag.
    pub fn reload(&mut self, extra_dirs: &[PathBuf]) {
        let idx = load_index();
        self.loops = idx.loops.into_iter().filter(|l| l.path.exists()).collect();
        self.untagged_folders = idx.untagged_folders;
        self.recent_searches = idx.recent_searches;
        let favs = idx.favorites;
        self.loaded = true;
        let mut dirs: Vec<PathBuf> = vec![untagged_dir()];
        dirs.extend(self.untagged_folders.iter().cloned());
        dirs.extend(extra_dirs.iter().cloned());
        let known: Vec<PathBuf> = self.loops.iter().map(|l| l.path.clone()).collect();
        let (txs, rx) = channel();
        self.scan = Some(rx);
        self.scanning = true;
        std::thread::spawn(move || {
            for d in dirs {
                let mut files = Vec::new();
                list_files(&d, 4, &mut files);
                let pack = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                for p in files {
                    if known.contains(&p) {
                        continue;
                    }
                    let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let midi = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mid") || e.eq_ignore_ascii_case("midi"));
                    let mut e = LoopEntry {
                        path: p.clone(),
                        name: name.clone(),
                        kind: if midi { LoopKind::Midi } else { LoopKind::Audio },
                        one_shot: false,
                        beats: 0,
                        tempo: 0.0,
                        key: None,
                        scale: LoopScale::Neither,
                        sig: (4, 4),
                        genre: String::new(),
                        instrument: String::new(),
                        moods: Vec::new(),
                        favorite: favs.contains(&p),
                        untagged: true,
                        secs: 0.0,
                        pack: pack.clone(),
                    };
                    if let Some((k, m)) = key_from_name(&name) {
                        e.key = Some(k);
                        e.scale = if m { LoopScale::Minor } else { LoopScale::Major };
                    }
                    if midi {
                        if let Ok(imp) = std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| engine::smf::read(&b)) {
                            e.tempo = imp.tempo.unwrap_or(120.0);
                            let end = imp.tracks.iter().flat_map(|t| t.2.iter().map(|n| n.start + n.length)).max().unwrap_or(PPQ * 4);
                            e.beats = (end.div_ceil(PPQ) as u32).max(1);
                            e.secs = e.beats as f64 * 60.0 / e.tempo.max(1.0);
                        }
                    } else if let Ok(d) = engine::audiofile::decode_file(&p) {
                        e.secs = d.duration_secs();
                        let bpm = bpm_from_name(&name).or_else(|| if e.secs <= 60.0 { engine::flex::detect_tempo(&d).filter(|t| t.confidence > 0.2).map(|t| t.bpm) } else { None });
                        match bpm {
                            Some(b) => {
                                e.tempo = b;
                                e.beats = (e.secs * b / 60.0).round().max(1.0) as u32;
                            }
                            None => e.one_shot = true,
                        }
                    }
                    if txs.send(Some(e)).is_err() {
                        return;
                    }
                }
            }
            let _ = txs.send(None);
        });
    }

    pub fn poll(&mut self) {
        let Some(rx) = &self.scan else { return };
        while let Ok(m) = rx.try_recv() {
            match m {
                Some(e) => self.loops.push(e),
                None => self.scanning = false,
            }
        }
        if !self.scanning {
            self.scan = None;
        }
    }

    /// Salva preferiti, cartelle e ricerche recenti.
    pub fn save(&self) {
        let mut idx = load_index();
        idx.loops = self.loops.iter().filter(|l| !l.untagged).cloned().collect();
        idx.favorites = self.loops.iter().filter(|l| l.untagged && l.favorite).map(|l| l.path.clone()).collect();
        idx.untagged_folders = self.untagged_folders.clone();
        idx.recent_searches = self.recent_searches.clone();
        save_index(&idx);
    }

    /// Loop della stessa famiglia (stesso nome senza il numero finale).
    pub fn family(&self, name: &str) -> Vec<LoopEntry> {
        let stem = family_stem(name);
        let mut v: Vec<LoopEntry> = self.loops.iter().filter(|l| family_stem(&l.name) == stem).cloned().collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }
}

/// Nome della famiglia: senza il numero finale ("Mod Beat 02" → "Mod Beat").
pub fn family_stem(name: &str) -> String {
    name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end().to_string()
}

// ---------------------------------------------------------------- tempo e tonalità

/// Semitoni per portare il loop nella tonalità scelta (dentro ±6, la relativa per maggiore/minore).
pub fn key_shift(e: &LoopEntry, target_root: u8, target_minor: bool) -> i32 {
    let Some(k) = e.key else { return 0 };
    if matches!(e.scale, LoopScale::Neither) && e.untagged {
        return 0;
    }
    let loop_minor = e.scale == LoopScale::Minor;
    // Loop minore in un brano maggiore: si segue la relativa minore (e viceversa).
    let target = if loop_minor && !target_minor {
        (target_root + 9) % 12
    } else if !loop_minor && target_minor && e.scale == LoopScale::Major {
        (target_root + 3) % 12
    } else {
        target_root
    };
    let mut d = (target as i32 - k as i32).rem_euclid(12);
    if d > 6 {
        d -= 12;
    }
    d
}

/// Riproduzione nel browser: tonalità del progetto, originale o una tonalità precisa.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlayKey {
    #[default]
    Project,
    Original,
    Key(u8),
}

impl SonoraApp {
    /// Trasposizione (semitoni) del loop secondo "Riproduci in tonalità".
    pub fn loop_shift(&self, e: &LoopEntry, play: PlayKey) -> i32 {
        let pos = self.position().max(0.0) as u64;
        match play {
            PlayKey::Original => 0,
            PlayKey::Key(k) => key_shift(e, k, e.scale == LoopScale::Minor),
            PlayKey::Project => {
                let k = self.project.key_at(pos);
                key_shift(e, k.root, k.minor)
            }
        }
    }

    /// Prepara in background l'anteprima del loop al tempo del progetto e nella tonalità scelta.
    pub fn loop_preview(&mut self, e: &LoopEntry, play: PlayKey, volume: f32, at_project_tempo: bool) -> Receiver<Result<Arc<AudioData>, String>> {
        let (txs, rx) = channel();
        let e = e.clone();
        let bpm = self.project.bpm_at(self.position().max(0.0) as u64);
        let shift = self.loop_shift(&e, play);
        let sr = self.audio.sample_rate.max(8000);
        std::thread::spawn(move || {
            let res = (|| -> Result<AudioData, String> {
                let mut d = if e.kind == LoopKind::Midi {
                    render_midi_loop(&e, bpm, shift, sr)?
                } else {
                    let src = engine::audiofile::decode_file(&e.path)?;
                    let stretch = if !e.one_shot && e.tempo > 0.0 && at_project_tempo { e.tempo / bpm } else { 1.0 };
                    let clip = AudioClip { file: 0, offset: 0, frames: src.frames() as u64, stretch, pitch_cents: shift as f32 * 100.0, ..Default::default() };
                    if (stretch - 1.0).abs() > 1e-4 || shift != 0 { crate::audiopool::process_flex(&src, &clip) } else { src }
                };
                let g = volume.clamp(0.0, 2.0);
                for c in &mut d.channels {
                    for v in c.iter_mut() {
                        *v *= g;
                    }
                }
                Ok(d)
            })();
            let _ = txs.send(res.map(Arc::new));
        });
        rx
    }

    /// Aggiunge il loop al progetto in `at` (su `track` se compatibile, altrimenti su una nuova traccia).
    pub fn add_loop(&mut self, e: &LoopEntry, track: Option<u64>, at: u64, play: PlayKey, auto_level: bool) {
        // Primo contenuto del progetto: il progetto prende tempo e tonalità del loop.
        let empty = self.project.tracks.iter().all(|t| t.regions.is_empty());
        if empty && !e.one_shot && e.tempo > 0.0 {
            self.project.bpm = e.tempo;
            self.project.tempo_changes.clear();
            if let Some(k) = e.key {
                self.project.key_changes.retain(|c| c.tick != 0);
                self.project.key_changes.push(engine::KeyChange { tick: 0, root: k, minor: e.scale == LoopScale::Minor });
            }
        }
        let shift = self.loop_shift(e, play);
        match e.kind {
            LoopKind::Midi => {
                let Ok(imp) = std::fs::read(&e.path).map_err(|x| x.to_string()).and_then(|b| engine::smf::read(&b)) else {
                    self.status = tx("Loop MIDI non leggibile", "MIDI loop not readable").into();
                    return;
                };
                let tid = match track.filter(|t| self.project.track(*t).is_some_and(|x| !x.is_audio())) {
                    Some(t) => t,
                    None => {
                        let t = self.project.add_track(InstrumentKind::Synth);
                        if let Some(tr) = self.project.track_mut(t) {
                            tr.name = e.name.clone();
                        }
                        t
                    }
                };
                let notes: Vec<Note> = imp.tracks.iter().flat_map(|t| t.2.clone()).collect();
                let beats = e.beats.max(1) as u64;
                let beat_len = PPQ * 4 / e.sig.1.max(1) as u64;
                let id = self.project.alloc_id();
                let mut r = Region::new(id, e.name.clone(), at, beats * beat_len, notes);
                r.transpose = shift as i8;
                r.loop_src = Some(e.path.to_string_lossy().into_owned());
                if let Some(t) = self.project.track_mut(tid) {
                    t.regions.push(r);
                }
                self.select_region(tid, id);
                self.selected_track = Some(tid);
            }
            _ => {
                let follow = (!e.one_shot && e.tempo > 0.0).then_some(e.tempo);
                self.import_audio_files_ext(std::slice::from_ref(&e.path), track, at, follow);
                if let Some((_, rid)) = self.selected_region {
                    let lvl = if auto_level { auto_level_db(&e.path) } else { 0.0 };
                    if let Some(r) = self.region_mut(rid) {
                        r.name = e.name.clone();
                        r.loop_src = Some(e.path.to_string_lossy().into_owned());
                        if let Some(c) = r.audio.as_mut() {
                            c.pitch_cents = shift as f32 * 100.0;
                            c.gain_db = lvl;
                        }
                    }
                }
            }
        }
        self.status = engine::tf!("Loop aggiunto: {}", "Loop added: {}", e.name);
    }

    /// Sostituisce il loop di una regione con un altro della stessa famiglia.
    pub fn replace_loop(&mut self, rid: u64, e: &LoopEntry) {
        let Some(track) = self.track_of_region(rid) else { return };
        let Some(start) = self.region_ref(rid).map(|r| r.start) else { return };
        if let Some(t) = self.project.track_mut(track) {
            t.regions.retain(|r| r.id != rid);
        }
        self.add_loop(e, Some(track), start, PlayKey::Project, false);
    }
}

/// Guadagno (dB) per portare il loop a un livello ottimale (circa -18 dBFS RMS).
fn auto_level_db(path: &Path) -> f32 {
    let Ok(d) = engine::audiofile::decode_file(path) else { return 0.0 };
    let n: usize = d.channels.iter().map(|c| c.len()).sum();
    if n == 0 {
        return 0.0;
    }
    let sum: f64 = d.channels.iter().flat_map(|c| c.iter()).map(|v| (*v as f64) * (*v as f64)).sum();
    let rms = (sum / n as f64).sqrt().max(1e-6);
    let db = 20.0 * rms.log10();
    (-18.0 - db).clamp(-12.0, 12.0) as f32
}

/// Anteprima di un loop MIDI con il synth interno.
fn render_midi_loop(e: &LoopEntry, bpm: f64, shift: i32, sr: u32) -> Result<AudioData, String> {
    let imp = engine::smf::read(&std::fs::read(&e.path).map_err(|x| x.to_string())?)?;
    let mut p = engine::Project { bpm, ..Default::default() };
    let t = p.add_track(InstrumentKind::Synth);
    let notes: Vec<Note> = imp.tracks.iter().flat_map(|t| t.2.clone()).collect();
    let end = notes.iter().map(|n| n.start + n.length).max().unwrap_or(PPQ * 4);
    let id = p.alloc_id();
    let mut r = Region::new(id, "loop", 0, end, notes);
    r.transpose = shift as i8;
    if let Some(tr) = p.track_mut(t) {
        tr.regions.push(r);
    }
    let secs = p.tick_to_seconds(end as f64) as f32;
    let out = engine::render::render_project(&p, sr, 0.5);
    let n = ((secs + 0.5) * sr as f32) as usize;
    let mut l = Vec::with_capacity(n);
    let mut rr = Vec::with_capacity(n);
    for f in out.chunks(2).take(n) {
        l.push(f[0]);
        rr.push(*f.get(1).unwrap_or(&f[0]));
    }
    Ok(AudioData { sample_rate: sr, channels: vec![l, rr] })
}

// ---------------------------------------------------------------- Aggiungi alla libreria loop

/// Finestra "Aggiungi regione alla libreria loop di Apple Loops" (qui: alla libreria loop).
#[derive(Clone, Debug)]
pub struct AddLoopDialog {
    pub regions: Vec<u64>,
    pub name: String,
    pub one_shot: bool,
    pub can_loop: bool,
    pub scale: LoopScale,
    pub genre: String,
    pub key: u8,
    pub tempo: f64,
    pub category: usize,
    pub instrument: String,
    pub moods: Vec<String>,
}

impl SonoraApp {
    /// File > Esporta > Regione nella libreria loop (Ctrl+Maiusc+Alt+O).
    pub fn add_to_loop_library_dialog(&mut self) {
        let ids = self.selected_region_ids();
        let Some(&first) = ids.first() else {
            self.status = tx("Seleziona una o più regioni", "Select one or more regions").into();
            return;
        };
        let Some(r) = self.region_ref(first).or_else(|| self.project.cell_region(first)).cloned() else { return };
        let bar = self.project.bar_at(r.start);
        let beat = bar.beat_len().max(1);
        // Si può creare un "Loop" solo se la regione dura un numero intero di battiti.
        let can_loop = ids.iter().filter_map(|&i| self.region_ref(i).or_else(|| self.project.cell_region(i))).all(|g| g.length % beat == 0);
        let k = self.project.key_at(r.start);
        self.add_loop_dialog = Some(AddLoopDialog {
            regions: ids,
            name: r.name.clone(),
            one_shot: !can_loop,
            can_loop,
            scale: if k.minor { LoopScale::Minor } else { LoopScale::Major },
            genre: String::new(),
            key: k.root,
            tempo: self.project.bpm_at(r.start),
            category: 0,
            instrument: String::new(),
            moods: Vec::new(),
        });
    }

    /// Crea i loop dalle regioni.
    fn create_loops(&mut self, d: &AddLoopDialog) {
        let dir = user_loops_dir();
        let _ = std::fs::create_dir_all(dir.join("Audio"));
        let _ = std::fs::create_dir_all(dir.join("MIDI"));
        let mut made = 0;
        for (k, &rid) in d.regions.iter().enumerate() {
            let Some(r) = self.region_ref(rid).or_else(|| self.project.cell_region(rid)).cloned() else { continue };
            let name = if d.regions.len() == 1 { d.name.clone() } else { r.name.clone() };
            let safe: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
            let bar = self.project.bar_at(r.start);
            let beats = (r.length / bar.beat_len().max(1)) as u32;
            let tempo = self.project.bpm_at(r.start);
            let (path, kind) = if let Some(c) = &r.audio {
                // Il contenuto della regione (anche con Flex e guadagno) diventa un file WAV.
                let Some(src) = self.pool.files.get(&c.file).map(|l| l.data.clone()) else { continue };
                let processed = if c.render_key() != c.file { crate::audiopool::process_flex(&src, c) } else { (*src).clone() };
                let (a, b) = if c.render_key() != c.file {
                    let a = c.to_play(c.offset as f64) as usize;
                    (a, a + c.play_frames() as usize)
                } else {
                    (c.offset as usize, (c.offset + c.frames) as usize)
                };
                let g = engine::db_to_gain(c.gain_db);
                let chans: Vec<Vec<f32>> = processed.channels.iter().map(|ch| ch[a.min(ch.len())..b.min(ch.len())].iter().map(|v| v * g).collect()).collect();
                let data = AudioData { sample_rate: processed.sample_rate, channels: chans };
                let p = unique(&dir.join("Audio"), &safe, "wav");
                if engine::audiofile::write_audio(&p, &data, engine::RecFileType::Wave, 24, 0).is_err() {
                    continue;
                }
                (p, LoopKind::Audio)
            } else {
                let notes: Vec<Note> = r.notes.iter().filter(|n| n.start < r.length).map(|n| r.playback_note(n)).collect();
                let tmp = engine::Project { bpm: tempo, ..Default::default() };
                let bytes = engine::smf::write(&tmp, &[engine::smf::SmfTrack { name: name.clone(), channel: 0, notes }], true);
                let p = unique(&dir.join("MIDI"), &safe, "mid");
                if std::fs::write(&p, bytes).is_err() {
                    continue;
                }
                (p, LoopKind::Midi)
            };
            let secs = self.project.tick_to_seconds(r.end() as f64) - self.project.tick_to_seconds(r.start as f64);
            let _ = k;
            self.loops.loops.push(LoopEntry {
                path,
                name,
                kind,
                one_shot: d.one_shot,
                beats,
                tempo,
                key: (!d.one_shot).then_some(d.key),
                scale: d.scale,
                sig: (bar.beats, bar.unit),
                genre: d.genre.clone(),
                instrument: d.instrument.clone(),
                moods: d.moods.clone(),
                favorite: false,
                untagged: false,
                secs,
                pack: tx("I miei loop", "My Loops").into(),
            });
            made += 1;
        }
        self.loops.save();
        self.status = engine::tf!("{made} loop aggiunti alla libreria", "{made} loops added to the library");
    }

    /// Finestra "Aggiungi regione alla libreria loop".
    pub fn add_loop_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.add_loop_dialog.clone() else { return };
        let mut close = false;
        let mut create = false;
        egui::Modal::new(egui::Id::unique("add_loop")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(RichText::new(tx("Aggiungi regione alla libreria loop", "Add Region to Loop Library")).strong().size(14.0));
            ui.add_space(4.0);
            egui::Grid::new("al_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label(tx("Nome:", "Name:"));
                ui.add_enabled(d.regions.len() == 1, egui::TextEdit::singleline(&mut d.name));
                ui.end_row();
                ui.label(tx("Tipo:", "Type:"));
                ui.horizontal(|ui| {
                    if ui.add_enabled(d.can_loop, egui::RadioButton::new(!d.one_shot, tx("Loop", "Loop"))).on_hover_text(tx("Segue ritmo, scala e tonalità del progetto", "Follows project tempo, scale and key")).clicked() {
                        d.one_shot = false;
                    }
                    if ui.radio(d.one_shot, tx("One-shot", "One-shot")).on_hover_text(tx("Durata fissa: ignora ritmo e tonalità", "Fixed duration: ignores tempo and key")).clicked() {
                        d.one_shot = true;
                    }
                });
                ui.end_row();
                ui.label(tx("Scala:", "Scale:"));
                egui::ComboBox::from_id_salt("al_scale").selected_text(d.scale.label()).show_ui(ui, |ui| {
                    for s in LoopScale::ALL {
                        crate::theme::sel_value(ui, &mut d.scale, s, s.label());
                    }
                });
                ui.end_row();
                ui.label(tx("Genere:", "Genre:"));
                egui::ComboBox::from_id_salt("al_genre").selected_text(if d.genre.is_empty() { tx("Nessuno", "None").to_string() } else { keyword_label(&d.genre) }).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut d.genre, String::new(), tx("Nessuno", "None"));
                    for g in GENRES {
                        crate::theme::sel_value(ui, &mut d.genre, g.0.to_string(), tx(g.1, g.2));
                    }
                });
                ui.end_row();
                ui.label(tx("Tonalità:", "Key:"));
                egui::ComboBox::from_id_salt("al_key").selected_text(key_label(d.key)).show_ui(ui, |ui| {
                    for k in 0..12u8 {
                        crate::theme::sel_value(ui, &mut d.key, k, key_label(k));
                    }
                });
                ui.end_row();
                ui.label(tx("Ritmo:", "Tempo:"));
                ui.label(format!("{:.2} BPM", d.tempo));
                ui.end_row();
            });
            ui.separator();
            ui.label(RichText::new(tx("Descrittori dello strumento", "Instrument Descriptors")).strong());
            ui.horizontal_top(|ui| {
                egui::ScrollArea::vertical().id_salt("al_cat").max_height(150.0).max_width(150.0).show(ui, |ui| {
                    for (k, (it, en, _)) in INSTRUMENTS.iter().enumerate() {
                        if crate::theme::sel_label(ui, d.category == k, tx(it, en)).clicked() {
                            d.category = k;
                        }
                    }
                });
                egui::ScrollArea::vertical().id_salt("al_inst").max_height(150.0).max_width(170.0).show(ui, |ui| {
                    for (id, it, en) in INSTRUMENTS[d.category.min(INSTRUMENTS.len() - 1)].2 {
                        if crate::theme::sel_label(ui, d.instrument == *id, tx(it, en)).clicked() {
                            d.instrument = id.to_string();
                        }
                    }
                });
                ui.vertical(|ui| {
                    for pair in MOODS {
                        ui.horizontal(|ui| {
                            for (id, it, en) in pair {
                                let on = d.moods.iter().any(|m| m == id);
                                if crate::theme::sel_label(ui, on, tx(it, en)).clicked() {
                                    // Le coppie si escludono a vicenda.
                                    d.moods.retain(|m| !pair.iter().any(|p| p.0 == m));
                                    if !on {
                                        d.moods.push(id.to_string());
                                    }
                                }
                            }
                        });
                    }
                });
            });
            if !d.can_loop {
                ui.label(RichText::new(tx("La regione non dura un numero intero di battiti: è possibile solo One-shot.", "The region isn't a whole number of beats long: only One-shot is available.")).size(10.5).color(theme::TEXT_DIM));
            }
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    close = true;
                }
                if crate::theme::btn(ui, tx("Crea", "Create")).clicked() {
                    create = true;
                }
            });
        });
        if create {
            self.create_loops(&d);
            close = true;
        }
        self.add_loop_dialog = if close { None } else { Some(d) };
    }
}

fn unique(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut p = dir.join(format!("{stem}.{ext}"));
    let mut k = 2;
    while p.exists() {
        p = dir.join(format!("{stem} {k:02}.{ext}"));
        k += 1;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_families() {
        assert_eq!(key_from_name("Funky Bass 120 Am"), Some((9, true)));
        assert_eq!(key_from_name("loop_C#_95"), Some((1, false)));
        assert_eq!(key_from_name("Drums 01"), None);
        assert_eq!(family_stem("Mod Beat 02"), "Mod Beat");
        let mut e = LoopEntry { path: "x".into(), name: "x".into(), kind: LoopKind::Audio, one_shot: false, beats: 8, tempo: 100.0, key: Some(2), scale: LoopScale::Major, sig: (4, 4), genre: String::new(), instrument: String::new(), moods: vec![], favorite: false, untagged: false, secs: 0.0, pack: String::new() };
        // Re maggiore verso Do maggiore: -2 semitoni.
        assert_eq!(key_shift(&e, 0, false), -2);
        // La minore in un brano in Do maggiore: resta in La minore (relativa).
        e.key = Some(9);
        e.scale = LoopScale::Minor;
        assert_eq!(key_shift(&e, 0, false), 0);
    }
}
