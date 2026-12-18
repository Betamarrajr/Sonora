//! Gestione dei plug-in VST3 nell'app: catalogo (scansione in un processo
//! separato, così un plug-in difettoso non fa chiudere Sonora), istanze attive
//! collegate al motore, interfacce grafiche e salvataggio dello stato.

use crate::audio::Audio;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use engine::lang::tx;
use engine::{BLOCK, Command, PluginProcessor, PluginRef, Project};
use plughost::PluginInstance;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use vst3host::PluginInfo;

pub enum ScanMsg {
    Progress { done: usize, total: usize, current: String },
    Found(Vec<PluginInfo>),
    Failed { path: String, error: String },
    Finished,
}

pub struct PluginHost {
    pub catalog: Vec<PluginInfo>,
    pub failed_scans: Vec<(String, String)>,
    instances: HashMap<u64, Box<dyn PluginInstance>>,
    /// Plug-in che non è stato possibile caricare: uid → messaggio.
    pub errors: HashMap<u64, String>,
    scan_rx: Option<Receiver<ScanMsg>>,
    pub scan_progress: Option<(usize, usize, String)>,
}

fn config_dir() -> PathBuf {
    let base = std::env::var("APPDATA").or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config"))).unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Sonora")
}

fn catalog_file() -> PathBuf {
    config_dir().join("plugins.json")
}

impl PluginHost {
    pub fn new() -> Self {
        let catalog = std::fs::read_to_string(catalog_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        PluginHost { catalog, failed_scans: Vec::new(), instances: HashMap::new(), errors: HashMap::new(), scan_rx: None, scan_progress: None }
    }

    pub fn instruments(&self) -> Vec<&PluginInfo> {
        // Plug-In Manager: Hide/Ignore tolgono il plug-in dai menu.
        self.catalog.iter().filter(|p| p.is_instrument && crate::pluginmgr::visible(p)).collect()
    }

    pub fn effects(&self) -> Vec<&PluginInfo> {
        self.catalog.iter().filter(|p| !p.is_instrument && crate::pluginmgr::visible(p)).collect()
    }

    pub fn scanning(&self) -> bool {
        self.scan_rx.is_some()
    }

    /// Avvia la scansione delle cartelle VST3 in background.
    pub fn start_scan(&mut self, extra_dirs: Vec<PathBuf>) {
        if self.scanning() {
            return;
        }
        let (tx, rx) = channel();
        self.scan_rx = Some(rx);
        self.failed_scans.clear();
        std::thread::spawn(move || {
            let files = plughost::find_all(&extra_dirs);
            let total = files.len();
            let exe = std::env::current_exe().ok();
            for (i, (fmt, f)) in files.iter().enumerate() {
                let name = format!("{} ({})", f.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), fmt.label());
                let _ = tx.send(ScanMsg::Progress { done: i, total, current: name });
                match scan_in_subprocess(exe.as_ref(), *fmt, f) {
                    Ok(v) => {
                        let _ = tx.send(ScanMsg::Found(v));
                    }
                    Err(e) => {
                        let _ = tx.send(ScanMsg::Failed { path: f.to_string_lossy().into_owned(), error: e });
                    }
                }
            }
            let _ = tx.send(ScanMsg::Finished);
        });
        self.catalog.clear();
    }

    fn poll_scan(&mut self) -> Option<String> {
        let rx = self.scan_rx.as_ref()?;
        let mut done = None;
        while let Ok(m) = rx.try_recv() {
            match m {
                ScanMsg::Progress { done, total, current } => self.scan_progress = Some((done, total, current)),
                ScanMsg::Found(v) => self.catalog.extend(v),
                ScanMsg::Failed { path, error } => self.failed_scans.push((path, error)),
                ScanMsg::Finished => {
                    self.catalog.sort_by(|a, b| (a.vendor.to_lowercase(), a.name.to_lowercase()).cmp(&(b.vendor.to_lowercase(), b.name.to_lowercase())));
                    self.catalog.dedup_by(|a, b| a.class_id == b.class_id && a.path == b.path && a.format == b.format);
                    let _ = std::fs::create_dir_all(config_dir());
                    let _ = std::fs::write(catalog_file(), serde_json::to_string_pretty(&self.catalog).unwrap_or_default());
                    done = Some(engine::tf!(
                        "Scansione completata: {} strumenti, {} effetti{}",
                        "Scan complete: {} instruments, {} effects{}",
                        self.instruments().len(),
                        self.effects().len(),
                        if self.failed_scans.is_empty() { String::new() } else { engine::tf!(", {} file non caricabili", ", {} files could not be loaded", self.failed_scans.len()) }
                    ));
                }
            }
        }
        if done.is_some() {
            self.scan_rx = None;
            self.scan_progress = None;
        }
        done
    }

    /// Allinea le istanze ai plug-in presenti nel progetto. Restituisce eventuali messaggi di stato.
    pub fn sync(&mut self, project: &Project, audio: &Audio) -> Option<String> {
        let mut status = self.poll_scan();
        // Processori restituiti dal motore: distrutti qui, fuori dal thread audio.
        while let Ok(p) = audio.trash.try_recv() {
            drop(p);
        }
        // Le tracce spente (pulsante On/Off senza Alt) scaricano i loro plug-in, come in Logic.
        let refs: Vec<(u64, PluginRef)> = project.plugin_refs().into_iter().filter(|(t, _)| !project.track(*t).is_some_and(|t| t.off && !t.off_keep)).map(|(t, p)| (t, p.clone())).collect();
        // Rimozioni.
        let live: Vec<u64> = self.instances.keys().copied().collect();
        for uid in live {
            if !refs.iter().any(|(_, p)| p.uid == uid) {
                audio.send(Command::SetPlugin { uid, processor: None });
                self.instances.remove(&uid);
            }
        }
        self.errors.retain(|uid, _| refs.iter().any(|(_, p)| p.uid == *uid));
        // Aggiunte.
        for (_, p) in &refs {
            if self.instances.contains_key(&p.uid) || self.errors.contains_key(&p.uid) {
                continue;
            }
            match plughost::load(p, audio.sample_rate as f64, BLOCK, false) {
                Ok((inst, proc_)) => {
                    audio.send(Command::SetPlugin { uid: p.uid, processor: Some(proc_) });
                    self.instances.insert(p.uid, inst);
                    status = Some(engine::tf!("Caricato {}", "Loaded {}", p.name));
                }
                Err(e) => {
                    status = Some(format!("{}: {e}", p.name));
                    self.errors.insert(p.uid, e);
                }
            }
        }
        for inst in self.instances.values_mut() {
            inst.poll();
        }
        status
    }

    pub fn is_loaded(&self, uid: u64) -> bool {
        self.instances.contains_key(&uid)
    }

    pub fn editor_open(&self, uid: u64) -> bool {
        self.instances.get(&uid).is_some_and(|i| i.editor_open())
    }

    pub fn toggle_editor(&mut self, uid: u64, title: &str) -> Result<(), String> {
        let inst = self.instances.get_mut(&uid).ok_or_else(|| self.errors.get(&uid).cloned().unwrap_or_else(|| tx("plug-in non caricato", "plug-in not loaded").into()))?;
        if inst.editor_open() {
            inst.close_editor();
            Ok(())
        } else {
            inst.open_editor(title)
        }
    }

    /// Parametri del plug-in (per automazione e Smart Controls).
    pub fn params(&self, uid: u64) -> Vec<plughost::ParamInfo> {
        self.instances.get(&uid).map(|i| i.params()).unwrap_or_default()
    }

    pub fn param_value(&self, uid: u64, id: u32) -> Option<f64> {
        self.instances.get(&uid).map(|i| i.param_value(id))
    }

    pub fn param_text(&self, uid: u64, id: u32, v: f64) -> String {
        self.instances.get(&uid).map(|i| i.param_text(id, v)).unwrap_or_default()
    }

    /// Imposta un parametro come se l'utente l'avesse mosso (Smart Controls).
    pub fn set_parameter(&self, uid: u64, id: u32, v: f64) {
        if let Some(i) = self.instances.get(&uid) {
            i.set_parameter(id, v);
        }
    }

    /// Aggiorna l'interfaccia del plug-in con un valore letto dall'automazione.
    pub fn show_value(&self, uid: u64, id: u32, v: f64) {
        if let Some(i) = self.instances.get(&uid) {
            i.show_value(id, v);
        }
    }

    /// Modifiche fatte dall'utente nelle interfacce dei plug-in: (uid, parametro, valore).
    pub fn take_edits(&self) -> Vec<(u64, u32, f64)> {
        let mut v = Vec::new();
        for (uid, i) in &self.instances {
            v.extend(i.take_edits().into_iter().map(|(id, x)| (*uid, id, x)));
        }
        v
    }

    /// Parametri che l'utente sta muovendo nelle interfacce dei plug-in.
    pub fn touched(&self) -> Vec<(u64, u32)> {
        let mut v = Vec::new();
        for (uid, i) in &self.instances {
            v.extend(i.touched().into_iter().map(|id| (*uid, id)));
        }
        v
    }

    /// Coppie di uscite supplementari di uno strumento multi-uscita.
    pub fn output_buses(&self, uid: u64) -> usize {
        self.instances.get(&uid).map(|i| i.output_buses()).unwrap_or(0)
    }

    /// Riprova a caricare un plug-in andato in errore.
    pub fn retry(&mut self, uid: u64) {
        self.errors.remove(&uid);
    }

    /// Copia lo stato attuale di tutti i plug-in nel progetto (prima di salvare).
    pub fn store_states(&self, project: &mut Project) {
        for (uid, inst) in &self.instances {
            if let Some(p) = project.plugin_ref_mut(*uid) {
                let (s, c) = inst.get_state();
                p.state = s.map(|b| B64.encode(b));
                p.controller_state = c.map(|b| B64.encode(b));
            }
        }
    }

    /// Istanze nuove, in modalità offline, per l'esportazione.
    pub fn offline_processors(&self, project: &Project, sample_rate: u32) -> (Vec<(u64, Box<dyn PluginProcessor>)>, Vec<Box<dyn PluginInstance>>) {
        let mut procs: Vec<(u64, Box<dyn PluginProcessor>)> = Vec::new();
        let mut keep = Vec::new();
        for (_, p) in project.plugin_refs() {
            if let Ok((i, pr)) = plughost::load(p, sample_rate as f64, BLOCK, true) {
                procs.push((p.uid, pr));
                keep.push(i);
            }
        }
        (procs, keep)
    }

    /// Distrugge tutte le istanze (dopo il riavvio dell'audio vengono ricaricate da `sync`).
    pub fn unload_all(&mut self) {
        self.close_all_editors();
        self.instances.clear();
        self.errors.clear();
    }

    pub fn close_all_editors(&mut self) {
        for i in self.instances.values_mut() {
            i.close_editor();
        }
    }
}

/// Esegue `Sonora.exe --scan-plugin <formato> <file>` e legge l'elenco dei plug-in in JSON.
/// Un plug-in difettoso fa chiudere solo il sottoprocesso.
fn scan_in_subprocess(exe: Option<&PathBuf>, format: engine::PluginFormat, path: &std::path::Path) -> Result<Vec<PluginInfo>, String> {
    let Some(exe) = exe else {
        return plughost::scan(format, path);
    };
    let mut child = std::process::Command::new(exe).arg("--scan-plugin").arg(format.label()).arg(path).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed().as_secs() > 90 => {
                let _ = child.kill();
                return Err(tx("tempo scaduto durante il caricamento", "timed out while loading").into());
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(e) => return Err(e.to_string()),
        }
    }
    let mut out = String::new();
    use std::io::Read;
    if let Some(mut so) = child.stdout.take() {
        let _ = so.read_to_string(&mut out);
    }
    let line = out.lines().rev().find(|l| l.starts_with("SONORA_SCAN ")).ok_or(tx("il plug-in si è chiuso in modo anomalo durante la scansione", "the plug-in crashed during the scan"))?;
    let json = &line["SONORA_SCAN ".len()..];
    let r: Result<Vec<PluginInfo>, String> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    r
}

/// Punto d'ingresso del sottoprocesso di scansione.
pub fn run_scan_subprocess(format: &str, path: &str) {
    let f = match format {
        "VST2" => engine::PluginFormat::Vst2,
        "CLAP" => engine::PluginFormat::Clap,
        _ => engine::PluginFormat::Vst3,
    };
    let r = plughost::scan(f, std::path::Path::new(path));
    println!("SONORA_SCAN {}", serde_json::to_string(&r).unwrap_or_else(|_| "{\"Err\":\"json\"}".into()));
}

pub fn plugin_ref_from(info: &PluginInfo) -> PluginRef {
    PluginRef {
        uid: 0,
        name: info.name.clone(),
        vendor: info.vendor.clone(),
        path: info.path.clone(),
        class_id: info.class_id.clone(),
        is_instrument: info.is_instrument,
        state: None,
        controller_state: None,
        bypass: false,
        format: info.format,
    }
}

/// Nome per i menu: il formato si indica solo se non è VST3.
pub fn display_name(info: &PluginInfo) -> String {
    // Plug-In Manager ▸ Custom Name.
    if let Some(n) = crate::pluginmgr::custom_name(info) {
        return n;
    }
    match info.format {
        engine::PluginFormat::Vst3 => info.name.clone(),
        f => format!("{} ({})", info.name, f.label()),
    }
}
